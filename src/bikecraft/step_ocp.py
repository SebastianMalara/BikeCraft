"""Direct, optional STEP export of BikeCraft CAD plans with OCP (Open CASCADE).

This backend is deliberately independent of FreeCAD, SolidCraft and the Studio
UI.  It consumes the resolved body inventory already used by the FreeCAD
exporter (``make_freecad_plan``) or a saved document, which is resolved with
that same pure Python/JSON adapter.  Every body must be one of the ordinary
shapes OCP represents exactly:

* ``revolution``: any simple closed ``[station, radius]`` polygon revolved
  about a straight axis (uniform or butted tubes, tapered head tubes, shells,
  wheel and front-end proxies);
* ``bb_shell``: an annular bottom-bracket shell on the Y axis;
* ``bent_tube``: a constant round annulus swept along line/arc/line;
* ``custom_fillet``: a constant round or oval annulus swept along declared
  line and circular-arc segments;
* ``oval_loft``: a straight ruled loft of coaxial elliptic annuli;
* ``section_loft``: round, oval, rectangular, teardrop or outline sections
  lofted between resolved planes: ruled along straights and revolved along
  constant bends (exact), smoothly lofted along a bend whose section changes
  (a sampled approximation checked to 0.1 % of volume);
* ``dropout_plate`` / ``mounting_plate``: rectangular plates with through
  holes;
* ``open_bucket``: an open rectangular box with a constant wall.

Anything else, or a body whose declared data is not self-consistent, is
refused explicitly with :class:`UnsupportedStepData`.  Nothing is skipped,
approximated or delegated to another CAD runtime.

For every body an expectation is computed independently from the plan data
(analytic volume, analytic or bounded bounding box and, where it has a closed
form, the centre of mass).  The OCP solid must be valid and match it before
anything is written.  The STEP file is written in a temporary directory next
to the destination, reopened with ``STEPControl_Reader`` and its solids are
assigned one to one to the declared bodies by a bipartite matching, so
duplicate or ambiguous bodies cannot be double counted.  Only then is the file
hard-linked atomically into place; an existing destination is never
overwritten.
"""
from __future__ import annotations

import argparse
from collections import Counter
from contextlib import contextmanager
from dataclasses import dataclass, field
from functools import lru_cache
import hashlib
import json
import math
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from .diagnostics import PublicInputError
from .step_omissions import mark_partial_step

SUPPORTED_PLAN_PROFILES = frozenset({
    'frame', 'frame_and_wheels', 'frame_wheels_and_front_end',
    'explicit-general-graph-v1',
    'explicit-beam-graph-v1', 'explicit-beam-graph-rear-v1',
    'nominal-planar-tandem-v1', 'nominal-planar-tandem-rear-bb-v1',
    'nominal-long-john-v1', 'nominal-long-john-bucket-v1', 'nominal-long-john-tie-v1',
    'power-unit-mount-plate-v1',
    'seat-tube-less-frame-members-v1', 'seat-tube-less-frame-explicit-rear-v1',
})
# Kept for callers of the first version of this module.
SUPPORTED_PLAN_PROFILE = 'explicit-general-graph-v1'
SUPPORTED_BODY_KINDS = ('revolution', 'fitted_tube', 'drilled', 'bb_shell', 'bent_tube', 'custom_fillet',
                        'oval_loft', 'section_loft', 'dropout_plate', 'mounting_plate', 'open_bucket')
SUPPORTED_SUFFIXES = ('.step', '.stp')

_geometry_tolerance_mm = 1e-6
_measure_tolerance_mm = 1e-6
_centre_tolerance_mm = 1e-5
_volume_relative_tolerance = 1e-7
_declared_volume_relative_tolerance = 1e-6
_arc_samples = 2048

_LIMITATIONS = (
    'Direct OCP export writes one separate valid B-rep solid per declared body; '
    'it does not fuse, weld, trim or validate joints.',
    'Solids are matched to declared bodies by geometry (volume, bounds and, where analytic, '
    'centre of mass); STEP entity names are not used as identities.',
)


class StepOcpError(ValueError):
    """The direct STEP request is invalid or its output fails verification."""


class UnsupportedStepData(StepOcpError):
    """The supplied plan contains a shape the direct STEP backend cannot represent.

    ``reason`` is a stable code for a cause Studio can explain in its own words
    and link to the controls involved (``chainstay_yoke``); ``None`` otherwise.
    """

    def __init__(self, message: str, reason: str | None = None):
        super().__init__(message)
        self.reason = reason


class StepBackendUnavailable(RuntimeError):
    """The optional OCP dependency is not installed or cannot be loaded."""


INSTALL_HINT = 'pip install "bikecraft[step-ocp]"'


# --------------------------------------------------------------------------- vectors

def _add(a, b):
    return tuple(x + y for x, y in zip(a, b))


def _sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def _scale(a, k):
    return tuple(x * k for x in a)


def _dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def _cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def _norm(a):
    return math.sqrt(_dot(a, a))


def _rotate(vector, axis, angle):
    """Rodrigues rotation of ``vector`` about the unit ``axis``."""
    cos, sin = math.cos(angle), math.sin(angle)
    return _add(_add(_scale(vector, cos), _scale(_cross(axis, vector), sin)),
                _scale(axis, _dot(axis, vector) * (1 - cos)))


def _sinc(angle):
    half = angle / 2
    return math.sin(half) / half if half else 1.0


# --------------------------------------------------------------------- validation

def _unsupported(message: str):
    raise UnsupportedStepData(message)


def _number(value, label, *, positive=False):
    if type(value) not in (int, float) or not math.isfinite(value):
        _unsupported(f'{label}: expected a finite number of millimetres.')
    if positive and value <= 0:
        _unsupported(f'{label}: expected a positive value.')
    return float(value)


def _point(value: object, label: str) -> tuple[float, float, float]:
    if (not isinstance(value, (list, tuple)) or len(value) != 3
            or any(type(item) not in (int, float) or not math.isfinite(item) for item in value)):
        _unsupported(f'{label}: expected three finite millimetre coordinates.')
    return float(value[0]), float(value[1]), float(value[2])


def _direction(value: object, label: str) -> tuple[float, float, float]:
    vector = _point(value, label)
    length = _norm(vector)
    if length <= 1e-12:
        _unsupported(f'{label}: expected a non-zero direction.')
    return _scale(vector, 1 / length)


def _unit_direction(value: object, label: str) -> tuple[float, float, float]:
    """A direction that the plan already declares as a unit vector."""
    vector = _point(value, label)
    if abs(_norm(vector) - 1) > 1e-9:
        _unsupported(f'{label}: expected a unit vector.')
    return _scale(vector, 1 / _norm(vector))


def _profile_point(value: object, label: str) -> tuple[float, float]:
    if (not isinstance(value, (list, tuple)) or len(value) != 2
            or any(type(item) not in (int, float) or not math.isfinite(item) for item in value)):
        _unsupported(f'{label}: expected a finite [station_mm, radius_mm] pair.')
    return float(value[0]), float(value[1])


def _close_points(a, b, tolerance=_geometry_tolerance_mm):
    return _norm(_sub(a, b)) <= tolerance


@dataclass
class SolidSpec:
    """One declared body and its independently computed expectation."""

    name: str
    kind: str
    data: dict
    volume_mm3: float
    bbox_mm: list[list[float]]
    bbox_tolerance_mm: float = _measure_tolerance_mm
    center_mm: tuple[float, float, float] | None = None
    volume_tolerance: float = _volume_relative_tolerance
    notes: list[str] = field(default_factory=list)

    def matches(self, measured: dict) -> bool:
        if not math.isclose(measured['volume_mm3'], self.volume_mm3,
                            rel_tol=self.volume_tolerance, abs_tol=_measure_tolerance_mm):
            return False
        if not all(abs(value - target) <= self.bbox_tolerance_mm
                   for corner, expected in zip(measured['bbox_mm'], self.bbox_mm)
                   for value, target in zip(corner, expected)):
            return False
        return (self.center_mm is None
                or math.dist(measured['center_mm'], self.center_mm) <= _centre_tolerance_mm)


def _segment_intersects(p1, p2, q1, q2):
    def orient(a, b, c):
        value = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        return 0 if abs(value) <= 1e-12 else (1 if value > 0 else -1)

    def on_segment(a, b, c):
        return (min(a[0], b[0]) - 1e-12 <= c[0] <= max(a[0], b[0]) + 1e-12
                and min(a[1], b[1]) - 1e-12 <= c[1] <= max(a[1], b[1]) + 1e-12)

    o1, o2, o3, o4 = orient(p1, p2, q1), orient(p1, p2, q2), orient(q1, q2, p1), orient(q1, q2, p2)
    if o1 != o2 and o3 != o4:
        return True
    return ((o1 == 0 and on_segment(p1, p2, q1)) or (o2 == 0 and on_segment(p1, p2, q2))
            or (o3 == 0 and on_segment(q1, q2, p1)) or (o4 == 0 and on_segment(q1, q2, p2)))


def _radial_seed(axis):
    seed = (1.0, 0.0, 0.0) if abs(axis[0]) < .9 else (0.0, 1.0, 0.0)
    return _scale(_sub(seed, _scale(axis, _dot(seed, axis))),
                  1 / _norm(_sub(seed, _scale(axis, _dot(seed, axis)))))


def _revolution_spec(name, label, origin, axis, profile):
    if not isinstance(profile, list) or len(profile) < 3:
        _unsupported(f'{label}: a revolution profile needs at least three [station, radius] points.')
    points = [_profile_point(point, f'{label} profile point {index}')
              for index, point in enumerate(profile)]
    if any(radius < 0 for _, radius in points):
        _unsupported(f'{label}: a revolution profile cannot cross its axis (negative radius).')
    edges = list(zip(points, points[1:] + points[:1]))
    if any(math.dist(a, b) <= 1e-9 for a, b in edges):
        _unsupported(f'{label}: the revolution profile repeats a point.')
    count = len(edges)
    for i in range(count):
        for j in range(i + 1, count):
            if j == i + 1 or (i == 0 and j == count - 1):
                continue
            if _segment_intersects(*edges[i], *edges[j]):
                _unsupported(f'{label}: the revolution profile intersects itself.')
    area2 = sum(s0 * r1 - s1 * r0 for (s0, r0), (s1, r1) in edges)
    if abs(area2) <= 1e-9:
        _unsupported(f'{label}: the revolution profile encloses no area.')
    first = sum((s0 * r1 - s1 * r0) * (r0 + r1) for (s0, r0), (s1, r1) in edges) / 6
    moment = sum((s0 * r1 - s1 * r0) * (2 * s0 * r0 + s0 * r1 + s1 * r0 + 2 * s1 * r1)
                 for (s0, r0), (s1, r1) in edges) / 24
    if abs(first) <= 1e-12:
        _unsupported(f'{label}: the revolution profile lies on its axis.')
    volume = 2 * math.pi * abs(first)
    station = moment / first
    lower, upper = [], []
    for coordinate, component in zip(origin, axis):
        radial = math.sqrt(max(0.0, 1 - component ** 2))
        lower.append(min(coordinate + component * s - radial * r for s, r in points))
        upper.append(max(coordinate + component * s + radial * r for s, r in points))
    data = {'origin': origin, 'axis': axis, 'profile': points}
    return SolidSpec(name, 'revolution', data, volume, [lower, upper],
                     center_mm=_add(origin, _scale(axis, station)))


def _validate_revolution(name, label, body):
    origin = _point(body.get('start'), f'{label} start')
    if ('axis' in body) == ('end' in body):
        _unsupported(f'{label}: a revolution declares exactly one of end or axis.')
    if 'axis' in body:
        axis = _direction(body['axis'], f'{label} axis')
    else:
        end = _point(body['end'], f'{label} end')
        if math.dist(origin, end) <= 1e-8:
            _unsupported(f'{label}: start and end must be distinct and finite.')
        axis = _scale(_sub(end, origin), 1 / math.dist(origin, end))
    return _revolution_spec(name, label, origin, axis, body.get('profile'))


def _validate_fitted_tube(name, label, body):
    stock = _validate_revolution(name, label, body)
    cuts = body.get('cuts')
    if not isinstance(cuts, list) or not cuts:
        _unsupported(f'{label}: fitted stock requires finite mating envelopes.')
    envelopes = []
    for cut in cuts:
        if not isinstance(cut, dict):
            _unsupported(f'{label}: invalid mating envelope.')
        start, end = [_point(cut.get(key), label) for key in ('start_mm', 'end_mm')]
        diameters = cut.get('outside_diameters_mm')
        if math.dist(start, end) <= _geometry_tolerance_mm or not isinstance(diameters, list) or len(diameters) != 2:
            _unsupported(f'{label}: invalid mating envelope dimensions.')
        envelopes.append((start, end, *[_number(d, label, positive=True)/2 for d in diameters]))
    volume = _number(body.get('volume_mm3'), label, positive=True)
    bounds = body.get('bbox_mm')
    if volume >= stock.volume_mm3 or not isinstance(bounds, list) or len(bounds) != 2:
        _unsupported(f'{label}: invalid finished stock measurements.')
    return SolidSpec(name, 'fitted_tube', {**stock.data, 'cuts': envelopes}, volume,
                     [_point(v, label) for v in bounds], bbox_tolerance_mm=.06, volume_tolerance=.001)


def _validate_bb_shell(name, label, body):
    width = _number(body.get('width'), f'{label} width', positive=True)
    diameter = _number(body.get('diameter'), f'{label} diameter', positive=True)
    bore = _number(body.get('bore'), f'{label} bore', positive=True)
    if bore >= diameter:
        _unsupported(f'{label}: the bottom-bracket bore must be smaller than its diameter.')
    spec = _revolution_spec(name, label, (0.0, -width / 2, 0.0), (0.0, 1.0, 0.0),
                            [[0, diameter / 2], [width, diameter / 2], [width, bore / 2], [0, bore / 2]])
    spec.kind = 'bb_shell'
    return spec


def _annulus_area(section):
    """Area of a round or elliptic annulus with constant wall."""
    a, b, wall = section['a'], section['b'], section['wall']
    return math.pi * (a * b - (a - wall) * (b - wall))


def _section(value, label, major):
    if not isinstance(value, dict):
        _unsupported(f'{label}: expected a section object.')
    kind = value.get('kind')
    width = _number(value.get('width_mm'), f'{label} width_mm', positive=True)
    height = _number(value.get('height_mm'), f'{label} height_mm', positive=True)
    wall = _number(value.get('wall_mm'), f'{label} wall_mm', positive=True)
    if kind == 'round':
        if major is not None or abs(width - height) > 1e-9:
            _unsupported(f'{label}: a round section has equal width and height and no major axis.')
    elif kind == 'oval':
        if major not in ('u', 'v') or (width > height) != (major == 'u') or abs(width - height) <= 1e-9:
            _unsupported(f'{label}: an oval section needs a distinct major axis matching its width and height.')
    else:
        _unsupported(f'{label}: unsupported section kind {kind!r}; only round and oval annuli are exported.')
    if wall >= min(width, height) / 2:
        _unsupported(f'{label}: the wall leaves no bore.')
    return {'kind': kind, 'a': width / 2, 'b': height / 2, 'wall': wall}


def _section_extent(section, u, v, inner=False):
    """Half extent along each world axis of an ellipse spanned by ``u`` and ``v``."""
    wall = section['wall'] if inner else 0
    a, b = section['a'] - wall, section['b'] - wall
    return [math.hypot(a * u[i], b * v[i]) for i in range(3)]


def _frame_from_tangent(tangent):
    u = _radial_seed(tangent)
    return u, _cross(tangent, u)


class _Sweep:
    """Accumulates the expectation of a constant section swept along lines and arcs."""

    def __init__(self, section):
        self.section = section
        self.area = _annulus_area(section)
        self.length = 0.0
        self.lower = [math.inf] * 3
        self.upper = [-math.inf] * 3
        self.tolerance = _measure_tolerance_mm
        self.weighted_centre = (0.0, 0.0, 0.0)
        self.round = section['kind'] == 'round'

    def _extend(self, origin, u, v):
        extent = _section_extent(self.section, u, v)
        for i in range(3):
            self.lower[i] = min(self.lower[i], origin[i] - extent[i])
            self.upper[i] = max(self.upper[i], origin[i] + extent[i])

    def line(self, start, end, u, v):
        length = math.dist(start, end)
        self._extend(start, u, v)
        self._extend(end, u, v)
        self.length += length
        self.weighted_centre = _add(self.weighted_centre,
                                    _scale(_scale(_add(start, end), .5), length))

    def arc(self, centre, normal, origin, angle, u, v):
        radial = _sub(origin, centre)
        radius = _norm(radial)
        for index in range(_arc_samples + 1):
            phi = angle * index / _arc_samples
            self._extend(_add(centre, _rotate(radial, normal, phi)),
                         _rotate(u, normal, phi), _rotate(v, normal, phi))
        # Between two samples a section point can move outward by at most the
        # chord sagitta of the outermost circle it travels on.
        reach = radius + max(self.section['a'], self.section['b'])
        self.tolerance = max(self.tolerance,
                             reach * (1 - math.cos(angle / _arc_samples / 2)) + _measure_tolerance_mm)
        self.length += radius * angle
        if self.round:
            outer, inner = self.section['a'], self.section['a'] - self.section['wall']
            distance = (radius + (outer ** 2 + inner ** 2) / (4 * radius)) * _sinc(angle)
            bisector = _rotate(_scale(radial, 1 / radius), normal, angle / 2)
            self.weighted_centre = _add(self.weighted_centre,
                                        _scale(_add(centre, _scale(bisector, distance)),
                                               radius * angle))

    def spec(self, name, kind, data):
        centre = (_scale(self.weighted_centre, 1 / self.length) if self.round else None)
        return SolidSpec(name, kind, data, self.area * self.length, [self.lower, self.upper],
                         bbox_tolerance_mm=self.tolerance, center_mm=centre)


def _validate_bent_tube(name, label, body):
    samples = body.get('samples')
    if not isinstance(samples, list) or len(samples) < 4:
        _unsupported(f'{label}: a bent tube needs at least four samples (line, arc, line).')
    start, entry, exit_, end = (_point(samples[index], f'{label} sample {index}')
                                for index in (0, 1, -2, -1))
    radius = _number(body.get('radius'), f'{label} radius', positive=True)
    diameter = _number(body.get('diameter'), f'{label} diameter', positive=True)
    wall = _number(body.get('wall'), f'{label} wall', positive=True)
    if wall >= diameter / 2:
        _unsupported(f'{label}: the wall leaves no bore.')
    if radius <= diameter / 2:
        _unsupported(f'{label}: the bend radius must exceed the tube radius.')
    first, last = math.dist(start, entry), math.dist(exit_, end)
    if first <= 1e-9 or last <= 1e-9:
        _unsupported(f'{label}: the straight legs of a bent tube must have positive length.')
    incoming, outgoing = _scale(_sub(entry, start), 1 / first), _scale(_sub(end, exit_), 1 / last)
    turn = _cross(incoming, outgoing)
    angle = math.atan2(_norm(turn), _dot(incoming, outgoing))
    if not 1e-9 < angle < math.pi - 1e-9:
        _unsupported(f'{label}: the bend angle must lie strictly between 0 and 180 degrees.')
    normal = _scale(turn, 1 / _norm(turn))
    centre = _add(entry, _scale(_cross(normal, incoming), radius))
    if not _close_points(_add(centre, _rotate(_sub(entry, centre), normal, angle)), exit_):
        _unsupported(f'{label}: the samples are not a tangent line/arc/line path with the declared radius.')
    # Every interior sample must lie on that arc, in order: a sample that is
    # off the plane, off the radius or out of sequence is refused, never
    # silently replaced by the ideal arc.
    radial0 = _scale(_sub(entry, centre), 1 / radius)
    binormal = _cross(normal, radial0)
    previous = 0.0
    for index in range(2, len(samples) - 2):
        point = _point(samples[index], f'{label} sample {index}')
        offset = _sub(point, centre)
        if abs(_dot(offset, normal)) > _geometry_tolerance_mm:
            _unsupported(f'{label}: sample {index} is off the bend plane.')
        if abs(_norm(offset) - radius) > _geometry_tolerance_mm:
            _unsupported(f'{label}: sample {index} is off the declared bend radius.')
        phi = math.atan2(_dot(offset, binormal), _dot(offset, radial0))
        if not previous + 1e-12 < phi < angle - 1e-12:
            _unsupported(f'{label}: sample {index} is out of order along the bend.')
        previous = phi
    section = {'kind': 'round', 'a': diameter / 2, 'b': diameter / 2, 'wall': wall}
    sweep = _Sweep(section)
    u, v = _frame_from_tangent(incoming)
    sweep.line(start, entry, u, v)
    sweep.arc(centre, normal, entry, angle, u, v)
    u2, v2 = _rotate(u, normal, angle), _rotate(v, normal, angle)
    sweep.line(exit_, end, u2, v2)
    data = {'section': section, 'segments': [
        {'kind': 'line', 'start': start, 'end': entry, 'origin': start, 'tangent': incoming, 'u': u, 'v': v},
        {'kind': 'arc', 'centre': centre, 'normal': normal, 'angle': angle,
         'origin': entry, 'tangent': incoming, 'u': u, 'v': v},
        {'kind': 'line', 'start': exit_, 'end': end, 'origin': exit_, 'tangent': outgoing, 'u': u2, 'v': v2},
    ]}
    return sweep.spec(name, 'bent_tube', data)


def _station_frame(station, label):
    if not isinstance(station, dict):
        _unsupported(f'{label}: expected a station object.')
    origin = _point(station.get('origin_mm'), f'{label} origin_mm')
    u = _unit_direction(station.get('axis_u'), f'{label} axis_u')
    v = _unit_direction(station.get('axis_v'), f'{label} axis_v')
    if abs(_dot(u, v)) > 1e-9:
        _unsupported(f'{label}: section axes must be orthogonal.')
    return origin, u, v


def _validate_custom_fillet(name, label, body):
    major = body.get('major')
    segments = body.get('segments')
    if not isinstance(segments, list) or not segments:
        _unsupported(f'{label}: a swept profile needs at least one segment.')
    sweep, section, previous_end, modeled = None, None, None, []
    previous_frame = None
    for index, segment in enumerate(segments):
        slabel = f'{label} segment {index}'
        if not isinstance(segment, dict):
            _unsupported(f'{slabel}: expected an object.')
        station = segment.get('station')
        origin, u, v = _station_frame(station, f'{slabel} station')
        tangent = _unit_direction(station.get('tangent'), f'{slabel} station tangent')
        if abs(_dot(tangent, u)) > 1e-9 or abs(_dot(tangent, v)) > 1e-9:
            _unsupported(f'{slabel}: the section plane is not perpendicular to the path.')
        current = _section(station.get('section'), f'{slabel} section', major)
        if section is None:
            section, sweep = current, _Sweep(current)
        elif any(abs(current[key] - section[key]) > 1e-9 for key in ('a', 'b', 'wall')):
            _unsupported(f'{label}: only a constant section can be swept along a curved path.')
        if previous_end is not None and not _close_points(previous_end, origin):
            _unsupported(f'{slabel}: the path is not continuous.')
        if previous_frame is not None and not all(
                _close_points(expected, actual, 1e-7)
                for expected, actual in zip(previous_frame, (tangent, u, v))):
            _unsupported(f'{slabel}: the tangent or section orientation is discontinuous '
                         'with the previous segment.')
        kind = segment.get('kind')
        if kind == 'line':
            start = _point(segment.get('start_mm'), f'{slabel} start_mm')
            end = _point(segment.get('end_mm'), f'{slabel} end_mm')
            length = math.dist(start, end)
            if length <= 1e-9 or not _close_points(start, origin):
                _unsupported(f'{slabel}: a line segment must start at its station and have positive length.')
            if not _close_points(_scale(_sub(end, start), 1 / length), tangent, 1e-7):
                _unsupported(f'{slabel}: the station tangent does not follow the line.')
            sweep.line(start, end, u, v)
            modeled.append({'kind': 'line', 'start': start, 'end': end, 'origin': origin,
                            'tangent': tangent, 'u': u, 'v': v})
            previous_end, previous_frame = end, (tangent, u, v)
        elif kind == 'arc':
            centre = _point(segment.get('center_mm'), f'{slabel} center_mm')
            normal = _unit_direction(segment.get('normal'), f'{slabel} normal')
            angle = _number(segment.get('angle_rad'), f'{slabel} angle_rad', positive=True)
            if angle >= math.pi:
                _unsupported(f'{slabel}: an arc must turn by less than 180 degrees.')
            radial = _sub(origin, centre)
            radius = _norm(radial)
            if radius <= max(current['a'], current['b']) or abs(_dot(radial, normal)) > 1e-7:
                _unsupported(f'{slabel}: the arc radius must exceed the section and lie in the arc plane.')
            if 'radius_mm' in segment and abs(_number(segment['radius_mm'], f'{slabel} radius_mm') - radius) > 1e-6:
                _unsupported(f'{slabel}: the station does not lie on the declared arc radius.')
            if not _close_points(_cross(normal, _scale(radial, 1 / radius)), tangent, 1e-7):
                _unsupported(f'{slabel}: the station tangent does not follow the arc.')
            sweep.arc(centre, normal, origin, angle, u, v)
            modeled.append({'kind': 'arc', 'centre': centre, 'normal': normal, 'angle': angle,
                            'origin': origin, 'tangent': tangent, 'u': u, 'v': v})
            previous_end = _add(centre, _rotate(radial, normal, angle))
            for key, expected in (('start_mm', origin), ('end_mm', previous_end)):
                if key in segment and not _close_points(_point(segment[key], f'{slabel} {key}'), expected):
                    _unsupported(f'{slabel}: {key} is not on the declared arc.')
            previous_frame = tuple(_rotate(vector, normal, angle) for vector in (tangent, u, v))
        else:
            _unsupported(f'{slabel}: unsupported path segment {kind!r}; only line and arc are exported.')
    spec = sweep.spec(name, 'custom_fillet', {'section': section, 'segments': modeled, 'major': major})
    if 'volume_mm3' in body:
        declared = _number(body['volume_mm3'], f'{label} volume_mm3', positive=True)
        if not math.isclose(declared, spec.volume_mm3, rel_tol=_declared_volume_relative_tolerance):
            _unsupported(f'{label}: the declared volume differs from the swept section.')
    return spec


def _validate_oval_loft(name, label, body):
    major = body.get('major')
    stations = body.get('stations')
    if not isinstance(stations, list) or len(stations) < 2:
        _unsupported(f'{label}: an oval loft needs at least two stations.')
    frames, sections = [], []
    for index, station in enumerate(stations):
        slabel = f'{label} station {index}'
        frames.append(_station_frame(station, slabel))
        sections.append(_section(station.get('section'), f'{slabel} section', major))
    origin0, u0, v0 = frames[0]
    axis = _cross(u0, v0)
    distances = []
    for index, (origin, u, v) in enumerate(frames):
        if not _close_points(u, u0, 1e-9) or not _close_points(v, v0, 1e-9):
            _unsupported(f'{label}: an oval loft must keep the same section orientation.')
        offset = _sub(origin, origin0)
        along = _dot(offset, axis)
        if not _close_points(offset, _scale(axis, along)):
            _unsupported(f'{label}: oval loft stations must be on a straight axis normal to the section.')
        if index and along <= distances[-1] + 1e-9:
            _unsupported(f'{label}: oval loft stations must advance along the section normal.')
        distances.append(along)

    def area(section, inner):
        wall = section['wall'] if inner else 0
        return math.pi * (section['a'] - wall) * (section['b'] - wall)

    volume = 0.0
    for left, right, d0, d1 in zip(sections, sections[1:], distances, distances[1:]):
        middle = {key: (left[key] + right[key]) / 2 for key in ('a', 'b', 'wall')}
        for inner, sign in ((False, 1), (True, -1)):
            volume += sign * (d1 - d0) / 6 * (area(left, inner) + 4 * area(middle, inner) + area(right, inner))
    lower, upper = [math.inf] * 3, [-math.inf] * 3
    for (origin, u, v), section in zip(frames, sections):
        extent = _section_extent(section, u, v)
        for i in range(3):
            lower[i] = min(lower[i], origin[i] - extent[i])
            upper[i] = max(upper[i], origin[i] + extent[i])
    spec = SolidSpec(name, 'oval_loft', {'major': major, 'frames': frames, 'sections': sections},
                     volume, [lower, upper])
    if 'volume_mm3' in body:
        declared = _number(body['volume_mm3'], f'{label} volume_mm3', positive=True)
        if not math.isclose(declared, volume, rel_tol=_declared_volume_relative_tolerance):
            _unsupported(f'{label}: the declared volume differs from the ruled elliptic loft.')
    if 'bbox_mm' in body:
        declared = body['bbox_mm']
        if (not isinstance(declared, list) or len(declared) != 2
                or any(abs(_point(corner, f'{label} bbox_mm')[i] - target[i]) > 1e-6
                       for corner, target in zip(declared, (lower, upper)) for i in range(3))):
            _unsupported(f'{label}: the declared bounds differ from the elliptic stations.')
    return spec


def _outline_closed(edges, label):
    from .section_loft import edge_points

    def ends(edge):
        if edge['kind'] in ('ellipse', 'spline'):
            return None
        if edge['kind'] == 'line':
            return edge['start'], edge['end']
        cx, cy = edge['center']
        a0 = math.radians(edge['start_deg'])
        a1 = math.radians(edge['start_deg'] + edge['sweep_deg'])
        return ((cx + edge['radius'] * math.cos(a0), cy + edge['radius'] * math.sin(a0)),
                (cx + edge['radius'] * math.cos(a1), cy + edge['radius'] * math.sin(a1)))

    if not isinstance(edges, list) or not edges:
        _unsupported(f'{label}: expected a list of outline edges.')
    for edge in edges:
        if not isinstance(edge, dict) or edge.get('kind') not in ('ellipse', 'line', 'arc', 'spline'):
            _unsupported(f'{label}: unsupported outline edge.')
        if edge['kind'] == 'ellipse':
            if len(edges) != 1 or min(_number(edge.get('a'), label, positive=True),
                                      _number(edge.get('b'), label, positive=True)) <= 0:
                _unsupported(f'{label}: an ellipse outline is one closed edge.')
        elif edge['kind'] == 'spline':
            points = edge.get('points')
            if len(edges) != 1 or not isinstance(points, list) or len(points) < 8:
                _unsupported(f'{label}: a spline outline is one closed edge through at least 8 points.')
        elif edge['kind'] == 'arc':
            _number(edge.get('radius'), label, positive=True)
    if len(edges) > 1:
        for first, second in zip(edges, edges[1:] + edges[:1]):
            if math.dist(ends(first)[1], ends(second)[0]) > 1e-6:
                _unsupported(f'{label}: the outline is not closed.')
    from .section_loft import area_centroid
    area, _ = area_centroid([point for edge in edges for point in edge_points(edge)])
    if area <= 0:
        _unsupported(f'{label}: the outline must enclose a positive, counter-clockwise area.')
    return area


def _validate_section_loft(name, label, body):
    from .section_loft import sampled_volume

    planes = body.get('sections')
    pieces = body.get('pieces')
    if not isinstance(planes, list) or len(planes) < 2 or not isinstance(pieces, list) or not pieces:
        _unsupported(f'{label}: a section loft needs planes and pieces.')
    frames = []
    for index, plane in enumerate(planes):
        plabel = f'{label} plane {index}'
        origin, u, v = _station_frame(plane, plabel)
        tangent = _unit_direction(plane.get('tangent'), f'{plabel} tangent')
        if abs(_dot(tangent, u)) > 1e-9 or abs(_dot(tangent, v)) > 1e-9 or \
                not _close_points(_cross(u, v), tangent, 1e-7):
            _unsupported(f'{plabel}: the section axes must be a right-handed frame normal to the path.')
        outer = _outline_closed(plane.get('outer'), f'{plabel} outer')
        inner = _outline_closed(plane.get('inner'), f'{plabel} inner')
        if inner >= outer:
            _unsupported(f'{plabel}: the wall leaves no material.')
        frames.append((origin, u, v, tangent))
    expected = 0
    for index, piece in enumerate(pieces):
        plabel = f'{label} piece {index}'
        if not isinstance(piece, dict) or piece.get('first') != expected or \
                not isinstance(piece.get('last'), int) or piece['last'] <= piece['first'] or \
                piece['last'] >= len(planes):
            _unsupported(f'{plabel}: pieces must cover the planes in order.')
        mode = piece.get('mode')
        if mode == 'revolve':
            if any(planes[i][key] != planes[piece['first']][key]
                   for i in range(piece['first'], piece['last'] + 1) for key in ('outer', 'inner')):
                _unsupported(f'{plabel}: a revolved piece keeps one section.')
            angle = _number(piece.get('angle_rad'), f'{plabel} angle_rad', positive=True)
            if angle >= math.pi:
                _unsupported(f'{plabel}: a bend must turn by less than 180 degrees.')
            _point(piece.get('center_mm'), f'{plabel} center_mm')
            _unit_direction(piece.get('normal'), f'{plabel} normal')
        elif mode not in ('ruled', 'smooth'):
            _unsupported(f'{plabel}: unsupported piece mode {mode!r}.')
        if piece.get('linear') and (mode != 'ruled' or any(
                planes[i].get('kind') != 'blend' for i in range(piece['first'], piece['last'] + 1))):
            _unsupported(f'{plabel}: only a ruled shape change is lofted between its end planes.')
        expected = piece['last']
    if expected != len(planes) - 1:
        _unsupported(f'{label}: pieces must reach the last plane.')
    volume = _number(body.get('volume_mm3'), f'{label} volume_mm3', positive=True)
    tolerance = _number(body.get('volume_tolerance'), f'{label} volume_tolerance', positive=True)
    bbox_tolerance = _number(body.get('bbox_tolerance_mm'), f'{label} bbox_tolerance_mm', positive=True)
    if tolerance > 1e-3 or bbox_tolerance > .25:
        _unsupported(f'{label}: section loft tolerances exceed 0.1 % of volume or 0.25 mm.')
    estimate = sampled_volume(body)
    if not math.isclose(estimate, volume, rel_tol=tolerance):
        _unsupported(f'{label}: the declared volume differs from the sampled sections '
                     f'({volume:.3f} vs {estimate:.3f} mm3).')
    bbox = body.get('bbox_mm')
    if not isinstance(bbox, list) or len(bbox) != 2:
        _unsupported(f'{label}: expected declared bounds.')
    lower, upper = (_point(corner, f'{label} bbox_mm') for corner in bbox)
    return SolidSpec(name, 'section_loft', {'planes': planes, 'pieces': pieces}, volume,
                     [list(lower), list(upper)], bbox_tolerance_mm=bbox_tolerance,
                     volume_tolerance=tolerance,
                     notes=['Sampled loft: volume and bounds are checked against the resolved sections '
                            'within the declared tolerances.'])


def _box_corners(origin, x, y, normal, half_x, half_y, thickness):
    return [_add(_add(_add(origin, _scale(x, sx * half_x)), _scale(y, sy * half_y)), _scale(normal, t))
            for sx in (-1, 1) for sy in (-1, 1) for t in (0, thickness)]


def _bounds(points):
    return [[min(point[i] for point in points) for i in range(3)],
            [max(point[i] for point in points) for i in range(3)]]


def _orthonormal_pair(x_value, y_value, label, names=('x_axis', 'y_axis')):
    x = _direction(x_value, f'{label} {names[0]}')
    y = _direction(y_value, f'{label} {names[1]}')
    if abs(_dot(x, y)) > 1e-9:
        _unsupported(f'{label}: {names[0]} and {names[1]} must be orthogonal.')
    return x, y


def _plate_spec(name, kind, label, origin, x, y, normal, length, height, thickness, holes):
    half_x, half_y = length / 2, height / 2
    for index, (hx, hy, diameter) in enumerate(holes):
        radius = diameter / 2
        if abs(hx) + radius >= half_x - 1e-9 or abs(hy) + radius >= half_y - 1e-9:
            _unsupported(f'{label}: hole {index} does not lie strictly inside the plate.')
    for i, (ax, ay, ad) in enumerate(holes):
        for bx, by, bd in holes[i + 1:]:
            if math.dist((ax, ay), (bx, by)) <= (ad + bd) / 2 + 1e-9:
                _unsupported(f'{label}: plate holes touch or overlap.')
    box = length * height * thickness
    volume = box - sum(math.pi * (d / 2) ** 2 * thickness for _, _, d in holes)
    if volume <= 0:
        _unsupported(f'{label}: the holes leave no plate material.')
    moment_x = -sum(math.pi * (d / 2) ** 2 * thickness * hx for hx, _, d in holes)
    moment_y = -sum(math.pi * (d / 2) ** 2 * thickness * hy for _, hy, d in holes)
    centre = _add(_add(_add(origin, _scale(normal, thickness / 2)), _scale(x, moment_x / volume)),
                  _scale(y, moment_y / volume))
    data = {'origin': origin, 'x': x, 'y': y, 'normal': normal, 'length': length,
            'height': height, 'thickness': thickness, 'holes': holes}
    return SolidSpec(name, kind, data, volume,
                     _bounds(_box_corners(origin, x, y, normal, half_x, half_y, thickness)),
                     center_mm=centre)


def _validate_dropout_plate(name, label, body):
    origin = _point(body.get('origin'), f'{label} origin')
    x, y = _orthonormal_pair(body.get('x_axis'), body.get('y_axis'), label)
    normal = _cross(x, y)
    length = _number(body.get('length'), f'{label} length', positive=True)
    height = _number(body.get('height'), f'{label} height', positive=True)
    thickness = _number(body.get('thickness'), f'{label} thickness', positive=True)
    hole = _number(body.get('hole_diameter'), f'{label} hole_diameter', positive=True)
    return _plate_spec(name, 'dropout_plate', label, origin, x, y, normal, length, height,
                       thickness, [(0.0, 0.0, hole)])


def _validate_mounting_plate(name, label, body):
    origin = _point(body.get('origin_mm'), f'{label} origin_mm')
    x, y = _orthonormal_pair(body.get('x_axis'), body.get('y_axis'), label)
    normal = _direction(body.get('normal_axis'), f'{label} normal_axis')
    if abs(abs(_dot(normal, _cross(x, y))) - 1) > 1e-9:
        _unsupported(f'{label}: normal_axis must be perpendicular to the plate plane.')
    length = _number(body.get('length_mm'), f'{label} length_mm', positive=True)
    height = _number(body.get('height_mm'), f'{label} height_mm', positive=True)
    thickness = _number(body.get('thickness_mm'), f'{label} thickness_mm', positive=True)
    holes = body.get('holes')
    if not isinstance(holes, list):
        _unsupported(f'{label}: holes must be a list.')
    parsed = []
    for index, hole in enumerate(holes):
        if not isinstance(hole, dict):
            _unsupported(f'{label} hole {index}: expected an object.')
        parsed.append((_number(hole.get('x_mm'), f'{label} hole {index} x_mm'),
                       _number(hole.get('y_mm'), f'{label} hole {index} y_mm'),
                       _number(hole.get('diameter_mm'), f'{label} hole {index} diameter_mm',
                               positive=True)))
    return _plate_spec(name, 'mounting_plate', label, origin, x, y, normal, length, height,
                       thickness, parsed)


def _validate_open_bucket(name, label, body):
    lower = _point(body.get('min_mm'), f'{label} min_mm')
    upper = _point(body.get('max_mm'), f'{label} max_mm')
    wall = _number(body.get('wall_mm'), f'{label} wall_mm', positive=True)
    length, width, height = _sub(upper, lower)
    if min(length, width, height) <= 0:
        _unsupported(f'{label}: max_mm must exceed min_mm on every axis.')
    if 2 * wall >= min(length, width) or wall >= height:
        _unsupported(f'{label}: the bucket wall leaves no interior.')
    outer = length * width * height
    cavity = (length - 2 * wall) * (width - 2 * wall) * (height - wall)
    volume = outer - cavity
    outer_centre = _scale(_add(lower, upper), .5)
    cavity_centre = (outer_centre[0], outer_centre[1], lower[2] + wall + (height - wall) / 2)
    centre = _scale(_sub(_scale(outer_centre, outer), _scale(cavity_centre, cavity)), 1 / volume)
    data = {'lower': lower, 'upper': upper, 'wall': wall}
    return SolidSpec(name, 'open_bucket', data, volume, [list(lower), list(upper)], center_mm=centre)


def _validate_drilled(name, label, body):
    base, holes = body.get('base'), body.get('holes')
    if not isinstance(base, dict) or base.get('kind') not in (
            'revolution', 'bb_shell', 'bent_tube', 'custom_fillet', 'oval_loft', 'section_loft'):
        _unsupported(f'{label}: unsupported port host.')
    stock = _VALIDATORS[base['kind']](name, label, base)
    if not isinstance(holes, list) or not holes:
        _unsupported(f'{label}: missing port holes.')
    for hole in holes:
        if not isinstance(hole, dict):
            _unsupported(f'{label}: invalid port.')
        _point(hole.get('center_mm'), label)
        axis = _unit_direction(hole.get('axis'), label)
        long = _unit_direction(hole.get('long_axis'), label)
        if abs(_dot(axis, long)) > 1e-9:
            _unsupported(f'{label}: slot direction must be perpendicular to the tool.')
        for key in ('length_mm', 'width_mm', 'depth_mm'):
            _number(hole.get(key), label, positive=True)
        if not 0 <= _number(hole.get('end_radius_mm'), label) <= min(hole['length_mm'], hole['width_mm']) / 2:
            _unsupported(f'{label}: invalid port corner radius.')
    return SolidSpec(name, 'drilled', {'stock': stock, 'holes': holes}, stock.volume_mm3, stock.bbox_mm,
                     bbox_tolerance_mm=max(.001, stock.bbox_tolerance_mm),
                     volume_tolerance=max(1e-5, stock.volume_tolerance))


_VALIDATORS = {
    'fitted_tube': _validate_fitted_tube,
    'drilled': _validate_drilled,
    'revolution': _validate_revolution,
    'bb_shell': _validate_bb_shell,
    'bent_tube': _validate_bent_tube,
    'custom_fillet': _validate_custom_fillet,
    'oval_loft': _validate_oval_loft,
    'section_loft': _validate_section_loft,
    'dropout_plate': _validate_dropout_plate,
    'mounting_plate': _validate_mounting_plate,
    'open_bucket': _validate_open_bucket,
}


def validate_plan(plan: object) -> list[SolidSpec]:
    """Return one :class:`SolidSpec` per declared body, or refuse the plan.

    The plan must declare version 1, millimetres, a known BikeCraft CAD
    profile and at least one body.  Each body must be one of
    :data:`SUPPORTED_BODY_KINDS` with self-consistent data; any other kind,
    profile, unit or plan version is rejected instead of being approximated or
    silently skipped.
    """
    if not isinstance(plan, dict):
        _unsupported('The STEP plan must be a JSON object.')
    if type(plan.get('version')) is not int or plan['version'] != 1:
        _unsupported('The STEP plan must declare version 1.')
    if plan.get('units') != 'mm':
        _unsupported(f"The STEP plan must declare millimetres, not {plan.get('units')!r}.")
    if plan.get('profile') not in SUPPORTED_PLAN_PROFILES:
        _unsupported(
            f"Unsupported plan profile {plan.get('profile')!r}; direct STEP accepts only the "
            'BikeCraft CAD profiles: ' + ', '.join(sorted(SUPPORTED_PLAN_PROFILES)) + '.')
    bodies = plan.get('bodies')
    if not isinstance(bodies, list) or not bodies:
        _unsupported('The STEP plan must contain at least one body.')

    specs, names = [], set()
    for index, body in enumerate(bodies):
        if not isinstance(body, dict):
            _unsupported(f'body {index}: expected a JSON object.')
        name = body.get('name')
        if not isinstance(name, str) or not name.strip():
            _unsupported(f'body {index}: expected a non-empty name.')
        label = f'body {index} ({name!r})'
        if name in names:
            _unsupported(f'{label}: duplicate body name.')
        names.add(name)
        kind = body.get('kind')
        if kind not in _VALIDATORS:
            _unsupported(
                f'{label}: unsupported kind {kind!r}; direct STEP supports only '
                + ', '.join(SUPPORTED_BODY_KINDS) + '.')
        specs.append(_VALIDATORS[kind](name, label, body))
    return specs


# ------------------------------------------------------------------------------ OCP

@lru_cache(maxsize=1)
def _load_ocp():
    try:
        import OCP
        from OCP.Bnd import Bnd_Box
        from OCP.BRep import BRep_Builder
        from OCP.BRepAlgoAPI import BRepAlgoAPI_Common, BRepAlgoAPI_Cut, BRepAlgoAPI_Fuse
        from OCP.BRepBndLib import BRepBndLib
        from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace,
                                        BRepBuilderAPI_MakePolygon, BRepBuilderAPI_MakeWire)
        from OCP.BRepCheck import BRepCheck_Analyzer
        from OCP.BRepGProp import BRepGProp
        from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
        from OCP.BRepPrimAPI import (BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCone, BRepPrimAPI_MakeCylinder,
                                     BRepPrimAPI_MakePrism, BRepPrimAPI_MakeRevol)
        from OCP.GProp import GProp_GProps
        from OCP.gp import gp_Ax1, gp_Ax2, gp_Circ, gp_Dir, gp_Elips, gp_Pnt, gp_Vec
        from OCP.IFSelect import IFSelect_RetDone
        from OCP.Message import Message, Message_PrinterOStream
        from OCP.ShapeUpgrade import ShapeUpgrade_UnifySameDomain
        from OCP.STEPControl import STEPControl_AsIs, STEPControl_Reader, STEPControl_Writer
        from OCP.TopAbs import TopAbs_SOLID
        from OCP.TopExp import TopExp_Explorer
        from OCP.TopoDS import TopoDS, TopoDS_Compound
    except (ImportError, OSError) as exc:
        raise StepBackendUnavailable(
            'The optional OCP dependency is unavailable. Install the direct STEP backend with '
            f'`{INSTALL_HINT}`.') from exc
    names = dict(locals())
    names.pop('exc', None)
    names['version'] = str(getattr(OCP, '__version__', 'unknown'))
    return names


def backend_available() -> bool:
    """True when the optional OCP dependency can be imported."""
    try:
        _load_ocp()
    except StepBackendUnavailable:
        return False
    return True


@contextmanager
def _quiet_ocp(ocp):
    """Temporarily detach OCP's console printers, then restore them.

    ``STEPControl_Writer`` prints transfer statistics to the process stdout from
    C++.  A library or JSON CLI must keep stdout clean, so the printers are
    removed only for the duration of the export.
    """
    messenger = ocp['Message'].DefaultMessenger_s()
    printers = messenger.Printers()
    original = [printers.Value(index) for index in range(1, printers.Length() + 1)]
    messenger.RemovePrinters(ocp['Message_PrinterOStream']().DynamicType())
    try:
        yield
    finally:
        for printer in original:
            messenger.AddPrinter(printer)


def _solids(ocp, shape):
    explorer = ocp['TopExp_Explorer'](shape, ocp['TopAbs_SOLID'])
    found = []
    while explorer.More():
        found.append(ocp['TopoDS'].Solid(explorer.Current()))
        explorer.Next()
    return found


def _measure(ocp, shape, label: str, precise: bool = False) -> dict:
    if not ocp['BRepCheck_Analyzer'](shape).IsValid():
        raise StepOcpError(f'{label}: OCP produced an invalid B-rep.')
    props = ocp['GProp_GProps']()
    if precise:
        # Smooth B-spline lofts (#167) need adaptive integration: the default
        # Gauss rule overestimates their volume by a few tenths of a percent.
        ocp['BRepGProp'].VolumeProperties_s(shape, props, 1e-7)
    else:
        ocp['BRepGProp'].VolumeProperties_s(shape, props)
    bounds = ocp['Bnd_Box']()
    ocp['BRepBndLib'].AddOptimal_s(shape, bounds, False, False)
    if bounds.IsVoid():
        raise StepOcpError(f'{label}: OCP produced a solid without finite bounds.')
    return {'volume_mm3': props.Mass(),
            'bbox_mm': [[*bounds.CornerMin().Coord()], [*bounds.CornerMax().Coord()]],
            'center_mm': [*props.CentreOfMass().Coord()]}


def _pnt(ocp, point):
    return ocp['gp_Pnt'](*point)


def _dir(ocp, vector):
    return ocp['gp_Dir'](*vector)


def _checked(algorithm, label, action):
    if not algorithm.IsDone():
        raise StepOcpError(f'{label}: OCP could not {action}.')
    return algorithm.Shape()


def _wire_from_edge(ocp, edge):
    return ocp['BRepBuilderAPI_MakeWire'](edge).Wire()


def _ellipse(ocp, origin, normal, u, v, a, b):
    """Ellipse with semi-axis ``a`` along ``u`` and ``b`` along ``v``."""
    major, minor, x_axis = (a, b, u) if a >= b else (b, a, v)
    axes = ocp['gp_Ax2'](_pnt(ocp, origin), _dir(ocp, normal), _dir(ocp, x_axis))
    return ocp['gp_Elips'](axes, major, minor)


def _section_face(ocp, section, origin, tangent, u, v, label):
    """Planar annulus face (round or elliptic) centred on ``origin``."""
    def wire(inner):
        wall = section['wall'] if inner else 0
        a, b = section['a'] - wall, section['b'] - wall
        if section['kind'] == 'round':
            axes = ocp['gp_Ax2'](_pnt(ocp, origin), _dir(ocp, tangent), _dir(ocp, u))
            curve = ocp['gp_Circ'](axes, a)
        else:
            curve = _ellipse(ocp, origin, tangent, u, v, a, b)
        return _wire_from_edge(ocp, ocp['BRepBuilderAPI_MakeEdge'](curve).Edge())

    maker = ocp['BRepBuilderAPI_MakeFace'](wire(False), True)
    inner = wire(True)
    inner.Reverse()
    maker.Add(inner)
    return _checked(maker, label, 'build the section face')


def _single_solid(ocp, shape, label):
    unify = ocp['ShapeUpgrade_UnifySameDomain'](shape, True, True, False)
    unify.Build()
    solids = _solids(ocp, unify.Shape())
    if len(solids) != 1:
        raise StepOcpError(f'{label}: OCP produced {len(solids)} solids instead of one.')
    return solids[0]


def _make_revolution(ocp, spec):
    data = spec.data
    origin, axis = data['origin'], data['axis']
    radial = _radial_seed(axis)
    polygon = ocp['BRepBuilderAPI_MakePolygon']()
    for station, radius in data['profile']:
        polygon.Add(_pnt(ocp, _add(_add(origin, _scale(axis, station)), _scale(radial, radius))))
    polygon.Close()
    _checked(polygon, spec.name, 'close the revolution profile')
    face = _checked(ocp['BRepBuilderAPI_MakeFace'](polygon.Wire(), True), spec.name,
                    'build the revolution profile face')
    revolve = ocp['BRepPrimAPI_MakeRevol'](face, ocp['gp_Ax1'](_pnt(ocp, origin), _dir(ocp, axis)),
                                           2 * math.pi)
    return _single_solid(ocp, _checked(revolve, spec.name, 'revolve the profile'), spec.name)


def _make_sweep(ocp, spec):
    section = spec.data['section']
    pieces = []
    for segment in spec.data['segments']:
        face = _section_face(ocp, section, segment['origin'], segment['tangent'],
                             segment['u'], segment['v'], spec.name)
        if segment['kind'] == 'line':
            vector = ocp['gp_Vec'](*_sub(segment['end'], segment['start']))
            piece = ocp['BRepPrimAPI_MakePrism'](face, vector)
        else:
            axis = ocp['gp_Ax1'](_pnt(ocp, segment['centre']), _dir(ocp, segment['normal']))
            piece = ocp['BRepPrimAPI_MakeRevol'](face, axis, segment['angle'])
        pieces.append(_checked(piece, spec.name, f"sweep a {segment['kind']} segment"))
    shape = pieces[0]
    for piece in pieces[1:]:
        shape = _checked(ocp['BRepAlgoAPI_Fuse'](shape, piece), spec.name, 'join the swept segments')
    return _single_solid(ocp, shape, spec.name)


def _make_oval_loft(ocp, spec):
    def loft(inner):
        maker = ocp['BRepOffsetAPI_ThruSections'](True, True)
        for (origin, u, v), section in zip(spec.data['frames'], spec.data['sections']):
            wall = section['wall'] if inner else 0
            curve = _ellipse(ocp, origin, _cross(u, v), u, v, section['a'] - wall, section['b'] - wall)
            edge = ocp['BRepBuilderAPI_MakeEdge'](curve).Edge()
            maker.AddWire(_wire_from_edge(ocp, edge))
        maker.Build()
        return _checked(maker, spec.name, 'loft the elliptic stations')

    cut = ocp['BRepAlgoAPI_Cut'](loft(False), loft(True))
    return _single_solid(ocp, _checked(cut, spec.name, 'hollow the elliptic loft'), spec.name)


def _outline_wire(ocp, plane, key):
    origin, u, v, tangent = (plane[k] for k in ('origin_mm', 'axis_u', 'axis_v', 'tangent'))

    def world(point):
        return _add(_add(origin, _scale(u, point[0])), _scale(v, point[1]))

    wire = ocp['BRepBuilderAPI_MakeWire']()
    for edge in plane[key]:
        if edge['kind'] == 'ellipse':
            a, b = edge['a'], edge['b']
            # Keep the seam at +u and the direction u to v for every plane.
            if a >= b:
                curve, first = _ellipse(ocp, origin, tangent, u, v, a, b), 0.
            else:
                curve, first = _ellipse(ocp, origin, tangent, u, v, a, b), -math.pi / 2
            made = ocp['BRepBuilderAPI_MakeEdge'](curve, first, first + 2 * math.pi)
        elif edge['kind'] == 'line':
            made = ocp['BRepBuilderAPI_MakeEdge'](_pnt(ocp, world(edge['start'])), _pnt(ocp, world(edge['end'])))
        elif edge['kind'] == 'arc':
            axes = ocp['gp_Ax2'](_pnt(ocp, world(edge['center'])), _dir(ocp, tangent), _dir(ocp, u))
            circle = ocp['gp_Circ'](axes, edge['radius'])
            start = math.radians(edge['start_deg'])
            made = ocp['BRepBuilderAPI_MakeEdge'](circle, start, start + math.radians(edge['sweep_deg']))
        else:
            from OCP.GeomAPI import GeomAPI_Interpolate
            try:  # OCP 7.8+ exposes NCollection arrays under OCP.OCP.collections.
                from OCP.OCP.collections import HArray1_gp_Pnt as TColgp_HArray1OfPnt
            except ImportError:
                from OCP.TColgp import TColgp_HArray1OfPnt
            points = edge['points']
            array = TColgp_HArray1OfPnt(1, len(points))
            for index, point in enumerate(points, start=1):
                array.SetValue(index, _pnt(ocp, world(point)))
            interpolate = GeomAPI_Interpolate(array, True, 1e-7)
            interpolate.Perform()
            if not interpolate.IsDone():
                raise StepOcpError('OCP could not interpolate a section outline.')
            made = ocp['BRepBuilderAPI_MakeEdge'](interpolate.Curve())
        if not made.IsDone():
            raise StepOcpError('OCP could not build a section outline edge.')
        wire.Add(made.Edge())
    if not wire.IsDone():
        raise StepOcpError('OCP could not close a section outline.')
    return wire.Wire()


def _make_section_loft(ocp, spec):
    planes = spec.data['planes']

    def face(plane):
        maker = ocp['BRepBuilderAPI_MakeFace'](_outline_wire(ocp, plane, 'outer'), True)
        inner = _outline_wire(ocp, plane, 'inner')
        inner.Reverse()
        maker.Add(inner)
        return _checked(maker, spec.name, 'build a section face')

    # Sew the lateral surfaces of every piece and the two end faces into one
    # shell: hollowing and joining B-spline lofts by Boolean operations takes
    # minutes on pressed outlines (#167), sewing takes seconds.
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeSolid, BRepBuilderAPI_Sewing
    from OCP.ShapeFix import ShapeFix_Solid
    from OCP.TopAbs import TopAbs_FACE, TopAbs_SHELL
    from OCP.TopExp import TopExp_Explorer

    sewing = BRepBuilderAPI_Sewing(1e-6)

    def add(shape):
        explorer = TopExp_Explorer(shape, TopAbs_FACE)
        while explorer.More():
            sewing.Add(explorer.Current())
            explorer.Next()

    for piece in spec.data['pieces']:
        chain = planes[piece['first']:piece['last'] + 1]
        for key in ('outer', 'inner'):
            if piece['mode'] == 'revolve':
                axis = ocp['gp_Ax1'](_pnt(ocp, piece['center_mm']), _dir(ocp, piece['normal']))
                add(_checked(ocp['BRepPrimAPI_MakeRevol'](_outline_wire(ocp, chain[0], key), axis,
                                                          piece['angle_rad']),
                             spec.name, 'revolve a constant bend'))
            else:
                maker = ocp['BRepOffsetAPI_ThruSections'](False, piece['mode'] == 'ruled')
                maker.CheckCompatibility(False)
                for plane in (chain[0], chain[-1]) if piece.get('linear') else chain:
                    maker.AddWire(_outline_wire(ocp, plane, key))
                maker.Build()
                add(_checked(maker, spec.name, 'loft the section planes'))
    add(face(planes[0]))
    add(face(planes[-1]))
    sewing.Perform()
    explorer = TopExp_Explorer(sewing.SewedShape(), TopAbs_SHELL)
    if not explorer.More():
        raise StepOcpError(f'{spec.name}: OCP could not sew the lofted surfaces into a shell.')
    shell = ocp['TopoDS'].Shell(explorer.Current())
    explorer.Next()
    if explorer.More():
        raise StepOcpError(f'{spec.name}: the lofted surfaces do not close into one shell.')
    made = BRepBuilderAPI_MakeSolid(shell)
    if not made.IsDone():
        raise StepOcpError(f'{spec.name}: OCP could not close the sewn shell into a solid.')
    fix = ShapeFix_Solid(made.Solid())
    fix.Perform()
    return _single_solid(ocp, fix.Solid(), spec.name)


def _make_plate(ocp, spec):
    data = spec.data
    corners = [_add(_add(data['origin'], _scale(data['x'], sx * data['length'] / 2)),
                    _scale(data['y'], sy * data['height'] / 2))
               for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    polygon = ocp['BRepBuilderAPI_MakePolygon']()
    for corner in corners:
        polygon.Add(_pnt(ocp, corner))
    polygon.Close()
    face = _checked(ocp['BRepBuilderAPI_MakeFace'](polygon.Wire(), True), spec.name, 'build the plate face')
    plate = _checked(ocp['BRepPrimAPI_MakePrism'](
        face, ocp['gp_Vec'](*_scale(data['normal'], data['thickness']))), spec.name, 'extrude the plate')
    for hx, hy, diameter in data['holes']:
        centre = _add(_add(data['origin'], _scale(data['x'], hx)), _scale(data['y'], hy))
        axes = ocp['gp_Ax2'](_pnt(ocp, _sub(centre, data['normal'])), _dir(ocp, data['normal']))
        cutter = ocp['BRepPrimAPI_MakeCylinder'](axes, diameter / 2, data['thickness'] + 2).Shape()
        plate = _checked(ocp['BRepAlgoAPI_Cut'](plate, cutter), spec.name, 'drill a plate hole')
    return _single_solid(ocp, plate, spec.name)


def _make_open_bucket(ocp, spec):
    lower, upper, wall = spec.data['lower'], spec.data['upper'], spec.data['wall']
    length, width, height = _sub(upper, lower)
    outer = ocp['BRepPrimAPI_MakeBox'](_pnt(ocp, lower), length, width, height).Shape()
    cavity = ocp['BRepPrimAPI_MakeBox'](
        _pnt(ocp, (lower[0] + wall, lower[1] + wall, lower[2] + wall)),
        length - 2 * wall, width - 2 * wall, height - wall + 1).Shape()
    cut = ocp['BRepAlgoAPI_Cut'](outer, cavity)
    return _single_solid(ocp, _checked(cut, spec.name, 'hollow the bucket'), spec.name)


def _port_tool(ocp, hole, label):
    # Same finite inward sweep as bikecraft-cad's hole_tool, including tool tilt and slot rotation.
    axis, long = hole['axis'], hole['long_axis']
    a, b, r = hole['length_mm'] / 2, hole['width_mm'] / 2, hole['end_radius_mm']
    lead = 1 + 2 * max(a, b)
    top = _add(hole['center_mm'], _scale(axis, lead))
    edges = []
    for i, (sx, sy) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
        x, y = sx * (a - r), sy * (b - r)
        if r:
            edges.append(dict(kind='arc', center=(x, y), radius=r, start_deg=90 * i, sweep_deg=90))
        if i % 2 == 0 and x:
            edges.append(dict(kind='line', start=(x, sy * b), end=(-x, sy * b)))
        if i % 2 and y:
            edges.append(dict(kind='line', start=(sx * a, y), end=(sx * a, -y)))
    plane = dict(origin_mm=top, tangent=axis, axis_u=long, axis_v=_cross(axis, long), edges=edges)
    wire = _outline_wire(ocp, plane, 'edges')
    face = _checked(ocp['BRepBuilderAPI_MakeFace'](wire, True), label, 'build port face')
    sweep = ocp['gp_Vec'](*_scale(axis, -lead - hole['depth_mm']))
    return _checked(ocp['BRepPrimAPI_MakePrism'](face, sweep), label, 'extrude port')


def _make_drilled(ocp, spec):
    stock = spec.data['stock']
    shape = make_solid(ocp, stock)
    if not stock.matches(_measure(ocp, shape, stock.name, True)):
        raise StepOcpError(f'{stock.name}: invalid stock before drilling.')
    # Check each finite tool crosses exactly one wall. Subtract the measured plug
    # from the independent stock estimate before matching the reopened STEP.
    spec.volume_mm3 = stock.volume_mm3
    for hole in spec.data['holes']:
        label = f"{spec.name} port {hole.get('id', '')}"
        tool = _port_tool(ocp, hole, label)
        plug = _checked(ocp['BRepAlgoAPI_Common'](shape, tool), label, 'intersect port')
        if len(_solids(ocp, plug)) != 1:
            _unsupported(f'{label}: expected a single wall crossing.')
        spec.volume_mm3 -= _measure(ocp, plug, label, True)['volume_mm3']
        shape = _single_solid(ocp, _checked(ocp['BRepAlgoAPI_Cut'](shape, tool), label, 'cut port'), label)
    return shape


def _make_fitted_tube(ocp, spec):
    solid = _make_revolution(ocp, spec)
    for start, end, r1, r2 in spec.data['cuts']:
        axis = ocp['gp_Ax2'](_pnt(ocp, start), _dir(ocp, _sub(end, start)))
        length = math.dist(start, end)
        cutter = (ocp['BRepPrimAPI_MakeCylinder'](axis, r1, length) if r1 == r2 else
                  ocp['BRepPrimAPI_MakeCone'](axis, r1, r2, length))
        solid = _single_solid(ocp, _checked(ocp['BRepAlgoAPI_Cut'](solid, cutter.Shape()),
                                            spec.name, 'cut tube end'), spec.name)
    return solid


_BUILDERS = {
    'fitted_tube': _make_fitted_tube,
    'drilled': _make_drilled,
    'revolution': _make_revolution,
    'bb_shell': _make_revolution,
    'bent_tube': _make_sweep,
    'custom_fillet': _make_sweep,
    'oval_loft': _make_oval_loft,
    'section_loft': _make_section_loft,
    'dropout_plate': _make_plate,
    'mounting_plate': _make_plate,
    'open_bucket': _make_open_bucket,
}


def make_solid(ocp, spec: SolidSpec):
    """Build the OCP solid of one validated body."""
    return _BUILDERS[spec.kind](ocp, spec)


# ----------------------------------------------------------------------- matching

def match_solids(specs: list[SolidSpec], measured: list[dict]) -> list[int] | None:
    """Assign every declared body to a distinct measured solid, or return ``None``.

    Uses augmenting paths (bipartite matching), so duplicate or ambiguous bodies
    with identical geometry are still assigned one to one.
    """
    if len(specs) != len(measured):
        return None
    candidates = [[index for index, solid in enumerate(measured) if spec.matches(solid)]
                  for spec in specs]
    owner: dict[int, int] = {}

    def assign(spec_index, seen):
        for solid_index in candidates[spec_index]:
            if solid_index in seen:
                continue
            seen.add(solid_index)
            if solid_index not in owner or assign(owner[solid_index], seen):
                owner[solid_index] = spec_index
                return True
        return False

    if not all(assign(index, set()) for index in range(len(specs))):
        return None
    result = [0] * len(specs)
    for solid_index, spec_index in owner.items():
        result[spec_index] = solid_index
    return result


# ------------------------------------------------------------------------- export

def _canonical_digest(value: object) -> str:
    try:
        encoded = json.dumps(value, sort_keys=True, separators=(',', ':'), allow_nan=False)
    except (TypeError, ValueError) as exc:
        raise StepOcpError('The STEP source is not JSON-serializable.') from exc
    return hashlib.sha256(encoded.encode('utf-8')).hexdigest()


def _check_destination(destination: Path) -> None:
    if destination.suffix.casefold() not in SUPPORTED_SUFFIXES:
        raise StepOcpError('Choose an output filename ending in .step or .stp.')
    if destination.exists() or destination.is_symlink():
        raise FileExistsError(f'Output already exists: {destination}')


def _read_step(ocp, path: Path, precise: bool = False) -> list[dict]:
    reader = ocp['STEPControl_Reader']()
    if reader.ReadFile(str(path)) != ocp['IFSelect_RetDone']:
        raise StepOcpError('The written STEP file could not be reopened.')
    if not reader.TransferRoots():
        raise StepOcpError('The written STEP file contains no transferable root.')
    return [_measure(ocp, solid, 'reopened STEP solid', precise) for solid in _solids(ocp, reader.OneShape())]


def build_step(plan: object, destination: str | os.PathLike[str], *,
               source_kind: str = 'plan', source_sha256: str | None = None) -> dict:
    """Export a validated BikeCraft CAD plan atomically.

    The plan and destination are checked before any OCP work.  The file is
    written and reopened in a temporary directory beside the destination; only
    a verified file is hard-linked to the final name, so an existing file is
    never overwritten and a failed export leaves no output.
    """
    specs = validate_plan(plan)
    plan_digest = _canonical_digest(plan)
    destination = Path(destination).absolute()
    _check_destination(destination)

    ocp = _load_ocp()
    with _quiet_ocp(ocp):
        return _build_verified(ocp, plan, specs, destination, plan_digest,
                               source_kind, source_sha256 or plan_digest)


def _build_verified(ocp, plan, specs, destination, plan_digest, source_kind, source_sha256):
    shapes = []
    precise = any(spec.kind == 'drilled' or (spec.kind == 'section_loft' and any(
                      piece['mode'] == 'smooth' for piece in spec.data['pieces']))
                  for spec in specs)
    for spec in specs:
        shape = make_solid(ocp, spec)
        measured = _measure(ocp, shape, spec.name, precise)
        if not spec.matches(measured):
            raise StepOcpError(
                f'{spec.name}: OCP geometry differs from the declared {spec.kind} '
                f"(volume {measured['volume_mm3']:.6f} vs {spec.volume_mm3:.6f} mm3).")
        shapes.append(shape)

    with TemporaryDirectory(prefix='.bikecraft-step-ocp-', dir=destination.parent) as temporary:
        output = Path(temporary) / 'model.step'
        compound = ocp['TopoDS_Compound']()
        builder = ocp['BRep_Builder']()
        builder.MakeCompound(compound)
        for shape in shapes:
            builder.Add(compound, shape)
        writer = ocp['STEPControl_Writer']()
        if writer.Transfer(compound, ocp['STEPControl_AsIs']) != ocp['IFSelect_RetDone']:
            raise StepOcpError('OCP could not transfer the solid inventory to STEP.')
        if writer.Write(str(output)) != ocp['IFSelect_RetDone']:
            raise StepOcpError('OCP could not write the STEP file.')

        mark_partial_step(output, plan.get('omitted'))
        data = output.read_bytes()
        if not data.startswith(b'ISO-10303-21;') or b'END-ISO-10303-21;' not in data[-128:]:
            raise StepOcpError('The written STEP file is not a complete ISO-10303-21 exchange file.')
        if b'SI_UNIT(.MILLI.,.METRE.)' not in data:
            raise StepOcpError('The written STEP file does not declare millimetre units.')

        actual = _read_step(ocp, output, precise) if precise else _read_step(ocp, output)
        if len(actual) != len(specs):
            raise StepOcpError(
                f'The reopened STEP file contains {len(actual)} solids instead of {len(specs)}.')
        assignment = match_solids(specs, actual)
        if assignment is None:
            raise StepOcpError(
                'The reopened STEP solids cannot be matched one to one with the declared bodies.')
        bodies = {spec.name: {'kind': spec.kind, **actual[index]}
                  for spec, index in zip(specs, assignment)}

        digest = hashlib.sha256(data).hexdigest()
        try:
            os.link(output, destination)
        except FileExistsError:
            raise FileExistsError(f'Output already exists: {destination}') from None

    declared_limitations = plan.get('limitations')
    limitations = list(declared_limitations) if isinstance(declared_limitations, list) else []
    limitations.extend(item for item in _LIMITATIONS if item not in limitations)
    return {
        'backend': 'ocp',
        'ocp_version': ocp['version'],
        'units': 'mm',
        'profile': plan['profile'],
        'solid_count': len(actual),
        'validated_bodies': len(bodies),
        'body_kinds': dict(sorted(Counter(spec.kind for spec in specs).items())),
        'matching': 'geometry_bipartite',
        'scope': 'solid_geometry_only',
        'bodies': bodies,
        'path': str(destination),
        'sha256': digest,
        'plan_sha256': plan_digest,
        'source_kind': source_kind,
        'source_sha256': source_sha256,
        **({'document_sha256': source_sha256} if source_kind == 'document' else {}),
        'limitations': limitations,
        **({'omitted': plan['omitted']} if plan.get('omitted') else {}),
    }


def plan_from_document(document: object, cope_tube_ends: bool = False) -> dict:
    """Resolve a saved BikeCraft document to its CAD plan.

    Port guides and requested copes use the native CAD plan, which supplies the
    finite cutting tools. Plain exports retain the shared FreeCAD adapter.
    """
    if not isinstance(document, dict):
        _unsupported('Direct STEP document input must be a JSON object.')
    frame = document.get('frame') if 'assembly_version' in document else document
    geometry = frame.get('geometry', frame) if isinstance(frame, dict) else None
    if isinstance(geometry, dict):
        labels = {'seat_slot': 'the seat tube slot (geometry.seat_slot)',
                  'gussets': 'the gussets (geometry.gussets)'}
        unsupported = [label for field, label in labels.items() if geometry.get(field)]
        if unsupported:
            _unsupported('Direct STEP cannot export ' + ' and '.join(unsupported) + '.')
    cables = document.get('cables') if 'assembly_version' in document else None
    if cables or cope_tube_ends:
        from . import native_runtime
        guides = []
        if cables:
            if not isinstance(cables, dict) or cables.get('routes'):
                _unsupported('Direct STEP supports cable ports without routes only.')
            guides = cables.get('guides')
            if not isinstance(guides, list) or not guides:
                _unsupported('Direct STEP needs port guides in cables.guides.')
            for guide in guides:
                if not isinstance(guide, dict) or guide.get('kind') != 'port':
                    _unsupported('Direct STEP supports only port guides in cables.guides.')

        if document.get('accessories'):
            _unsupported('Direct STEP does not support attached accessories.')
        try:
            plan = native_runtime.run('project.cad_plan', {'document': document, 'cope_tube_ends': cope_tube_ends})
        except native_runtime.NativeCoreError as exc:
            raise UnsupportedStepData(f'Cannot apply the requested STEP cuts: {exc}') from exc
        if guides:
            for marker in plan.get('features', {}).get('markers', []):
                _unsupported(f"Port {marker['id']}: {marker['reason']}")
            drilled = {h['id'] for b in plan['bodies'] if b['kind'] == 'drilled' for h in b['holes']}
            for guide in guides:
                if guide.get('id') not in drilled:
                    _unsupported(f"Port {guide.get('id')} cannot be cut on this host.")
        if cope_tube_ends:
            tubes = [body for body in plan['bodies'] if body['name'] in ('top_tube', 'down_tube')]
            if not tubes or any(body['kind'] != 'fitted_tube' for body in tubes):
                _unsupported('Cannot cope tube ends for this project. ' + ' '.join(plan.get('limitations', [])))
        return plan
    from .freecad_plan import make_freecad_plan

    try:
        return make_freecad_plan(document)
    except UnsupportedStepData:
        raise
    except PublicInputError as exc:
        detail, reason = _diagnose(document, exc)
        raise UnsupportedStepData(
            'This project cannot be exported directly to STEP: ' + detail, reason) from exc


def _neutral(message: str) -> str:
    """Drop the shared plan adapter's backend name from a user-facing reason."""
    for prefix in ('FreeCAD currently supports', 'FreeCAD requires', 'FreeCAD does not support'):
        if message.startswith(prefix):
            message = 'Direct STEP' + message[len('FreeCAD'):]
    return message.replace('FreeCAD ', '').replace('Power-unit export', 'Power-unit STEP export')


def _diagnose(document: dict, error: ValueError) -> tuple[str, str | None]:
    """Name the field to change when the shared adapter refuses a frame.

    The adapter reports one generic scope sentence for several frame cases;
    re-reading the normalized document gives the user the concrete cause, with
    a reason code when Studio explains it itself.  No geometry is changed here.
    """
    reason = _neutral(str(error))
    if document.get('kind') not in (None, 'frame', 'assembly') and 'assembly_version' not in document:
        return reason, None
    try:
        from . import native_runtime
        from .freecad_plan import _custom_tube

        normalized = native_runtime.run('document.normalize', {'document': document})['document']
        assembly = 'assembly_version' in normalized
        frame = normalized['frame'] if assembly else normalized
        geometry = frame['geometry']
        layout = geometry.get('chainstay_layout')
        if layout != 'tubular' and not geometry.get('rear_triangle'):
            # The builder decides: two tubular stays are a different rear triangle.
            return (f'the rear triangle uses the schematic yoke (geometry.chainstay_layout "{layout}"), '
                    'which has no solid definition for STEP. Choosing two tubular stays '
                    '(geometry.chainstay_layout "tubular") exports the frame but replaces the yoke '
                    'with two separate stays; the project is unchanged.', 'chainstay_yoke')
        if assembly:
            attached = [key for key in ('seating', 'drivetrain', 'brakes', 'accessories', 'fenders',
                                        'pump', 'rack', 'cables', 'cargo') if normalized.get(key)]
            if attached:
                return ('remove ' + ', '.join(attached) + ' in a study copy; only frame, wheels and '
                        'nominal front end are exported to STEP.'), None
        overrides = geometry.get('tube_overrides') or {}
        if overrides:
            solved = native_runtime.run('frame.solve', {'document': frame})
            for name, tube in sorted((solved.get('tubing') or {}).items()):
                try:
                    _custom_tube(name, tube, overrides[name])
                except (ValueError, KeyError):
                    return (f'custom profile geometry.tube_overrides.{name} is not exportable: round or '
                            'oval stations must be distinct, ovals need a fixed major axis, and a curved '
                            'tube needs a constant section with certified planar bends.'), None
    except Exception:  # The diagnosis is best effort; the original reason stands.
        return reason, None
    return reason, None


def build_step_from_document(document: object, destination: str | os.PathLike[str]) -> dict:
    """Resolve a saved document with the existing plan adapter, then export STEP."""
    plan = plan_from_document(document)
    return build_step(plan, destination, source_kind='document',
                      source_sha256=_canonical_digest(document))


def _is_plan(source):
    return isinstance(source, dict) and 'bodies' in source and 'profile' in source and 'units' in source


def export_step(source: object, destination: str | os.PathLike[str]) -> dict:
    """Export either a resolved plan or a saved BikeCraft document."""
    if _is_plan(source):
        return build_step(source, destination)
    if isinstance(source, dict):
        return build_step_from_document(source, destination)
    raise UnsupportedStepData('Direct STEP accepts a BikeCraft CAD plan or a saved project document.')


def build_new_step(document: object, root: str | os.PathLike[str], cope_tube_ends: bool = False) -> dict:
    """Export ``document`` into a fresh private folder under ``root``."""
    from tempfile import mkdtemp

    plan = plan_from_document(document, cope_tube_ends)
    validate_plan(plan)
    root = Path(root)
    root.mkdir(parents=True, exist_ok=True)
    folder = Path(mkdtemp(prefix='step-ocp-', dir=root))
    try:
        return build_step(plan, folder / 'model.step', source_kind='document',
                          source_sha256=_canonical_digest(document))
    except BaseException:
        try:
            folder.rmdir()
        except OSError:
            pass
        raise


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        prog='bikecraft-step-ocp',
        description='Export a BikeCraft CAD plan or project directly to STEP with OCP, '
                    'without FreeCAD or SolidCraft.')
    parser.add_argument('source', type=Path,
                        help='BikeCraft CAD plan JSON or saved project document')
    parser.add_argument('output', type=Path, help='new .step or .stp destination')
    args = parser.parse_args(argv)
    try:
        source = json.loads(args.source.read_text(encoding='utf-8'))
        result = export_step(source, args.output)
    except StepBackendUnavailable as exc:
        print(f'Direct STEP backend unavailable: {exc}', file=sys.stderr)
        return 2
    except FileExistsError as exc:
        print(str(exc), file=sys.stderr)
        return 2
    except (StepOcpError, ValueError, OSError) as exc:
        print(f'Invalid input: {exc}', file=sys.stderr)
        return 2
    print(json.dumps(result, indent=2, allow_nan=False))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
