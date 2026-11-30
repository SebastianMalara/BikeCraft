"""Pre-bent catalogue stays, reference mirror of the Rust core."""
import math
from typing import Literal

from pydantic import BaseModel, ConfigDict, Field, StrictFloat, model_validator


class _Strict(BaseModel):
    model_config = ConfigDict(extra='forbid', allow_inf_nan=False)


class CatalogBend(_Strict):
    from_tip_mm: float = Field(gt=0, strict=True)
    radius_mm: float = Field(gt=0, le=2000, strict=True)
    angle_deg: float = Field(gt=0, lt=90, strict=True)
    turn: Literal[-1, 1]
    angle_label: str | None = Field(default=None, max_length=4, exclude_if=lambda v: v is None)


class PairBend(_Strict):
    station_mm: float = Field(gt=0, le=2000, strict=True)
    radius_mm: float = Field(gt=0, le=2000, strict=True)
    along_tip: bool = Field(default=False, strict=True, exclude_if=lambda v: not v)


class PairLayout(_Strict):
    span_mm: float = Field(gt=0, le=2000, strict=True)
    tip_gap_mm: float = Field(gt=0, le=2000, strict=True)


class PairAxis(_Strict):
    headings_deg: list[tuple[StrictFloat, StrictFloat]]
    bends: list[PairBend] = Field(min_length=1, max_length=3)
    layout: PairLayout | None = Field(default=None, exclude_if=lambda v: v is None)

    @model_validator(mode='after')
    def valid(self):
        if (len(self.headings_deg) != len(self.bends) + 1
                or any(abs(a) >= 75 for h in self.headings_deg for a in h)
                or any(b.along_tip for b in self.bends[1:])
                or any(a.station_mm >= b.station_mm for a, b in zip(self.bends, self.bends[1:]))):
            raise ValueError('Invalid pair-axis catalogue stay dimensions')
        if self.layout and (len(self.bends) != 2 or not self.bends[0].along_tip
                            or any(side or abs(plan) >= 30 for plan, side in self.headings_deg)
                            or self.layout.span_mm <= self.bends[-1].station_mm):
            raise ValueError('Invalid pair-axis catalogue stay dimensions')
        return self


class CatalogTube(_Strict):
    code: str = Field(min_length=1, max_length=40)
    source: str = Field(max_length=160)
    stock_length_mm: float | None = Field(default=None, gt=0, le=2000, strict=True)
    bends: list[CatalogBend] = Field(default_factory=list, max_length=3, exclude_if=lambda v: not v)
    pair_axis: PairAxis | None = Field(default=None, exclude_if=lambda v: v is None)
    tip_cut_mm: float = Field(default=0, ge=-500, strict=True)
    plane_deg: float = Field(default=0, ge=-180, le=180, strict=True)

    @model_validator(mode='after')
    def valid(self):
        if bool(self.bends) == bool(self.pair_axis):
            raise ValueError('Invalid catalogue stay stock')
        last = 0.
        for bend in self.bends:
            if bend.from_tip_mm <= last or (self.stock_length_mm is not None and bend.from_tip_mm >= self.stock_length_mm):
                raise ValueError('Invalid catalogue stay bend')
            last = bend.from_tip_mm
        valid_cut = self.tip_cut_mm == 0 if self.stock_length_mm is None else self.tip_cut_mm <= self.stock_length_mm
        if not self.code.strip() or not valid_cut:
            raise ValueError('Invalid catalogue stay cut or bend plane')
        return self

    def label(self, i):
        return (self.bends[i].angle_label if self.bends else None) or str(i + 1)


def _sub(a, b): return [x - y for x, y in zip(a, b)]
def _add(a, b): return [x + y for x, y in zip(a, b)]
def _mul(a, k): return [x * k for x in a]
def _dot(a, b): return sum(x * y for x, y in zip(a, b))
def _cross(a, b): return [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]


def _unit(a):
    n = math.sqrt(_dot(a, a))
    if n < 1e-8:
        raise ValueError('Degenerate catalogue stay frame')
    return _mul(a, 1 / n)


def _transverse(axis, direction):
    return _unit(_sub(direction, _mul(axis, _dot(direction, axis))))


def _datum_angle(pair):
    if pair.layout is None:
        return 0.
    tip, middle, exit = (math.radians(h[0]) for h in pair.headings_deg)
    first, second = (b.station_mm for b in pair.bends)

    def residual(offset):
        return (pair.layout.tip_gap_mm / 2 + first * math.sin(tip + offset)
                + (second - first * math.cos(tip + offset)) * math.tan(middle + offset)
                + (pair.layout.span_mm - second) * math.tan(exit + offset))

    lo, hi = -math.pi / 4, math.pi / 4
    if residual(lo) > 0 or residual(hi) < 0:
        raise ValueError('Catalogue stay pair dimensions do not close')
    for _ in range(60):
        mid = (lo + hi) / 2
        if residual(mid) < 0:
            lo = mid
        else:
            hi = mid
    return (lo + hi) / 2


def _shape(tube):
    pair = tube.pair_axis
    if pair:
        datum = _datum_angle(pair)
        directions = [_unit([1., math.tan(math.radians(plan) + datum), math.tan(math.radians(side))])
                      for plan, side in pair.headings_deg]
        stations = [b.station_mm * (directions[0][0] if b.along_tip else 1.) for b in pair.bends]
        radii = [b.radius_mm for b in pair.bends]
        angles = [math.atan2(math.hypot(*_cross(a, b)), _dot(a, b))
                  for a, b in zip(directions, directions[1:])]
        if any(not 1e-8 <= a < math.pi / 2 for a in angles):
            raise ValueError('Invalid pair-axis catalogue stay turn')
    else:
        angles = [math.radians(b.angle_deg) for b in tube.bends]
        stations = [b.from_tip_mm for b in tube.bends]
        radii = [b.radius_mm for b in tube.bends]
        heading = 0.
        directions = [[1., 0., 0.]]
        for bend, angle in zip(tube.bends, angles):
            heading += bend.turn * angle
            directions.append([math.cos(heading), math.sin(heading), 0.])
    origin = [0., 0., 0.]
    vertices = []
    for station, direction in zip(stations, directions):
        if direction[0] < 0.2 or station <= origin[0]:
            raise ValueError('Catalogue stay bends turn too far')
        origin = _add(origin, _mul(direction, (station - origin[0]) / direction[0]))
        vertices.append(origin)
    tangents = [r * math.tan(a / 2) for r, a in zip(radii, angles)]
    for k in range(1, len(vertices)):
        if math.dist(vertices[k], vertices[k-1]) <= tangents[k] + tangents[k-1] + 1e-7:
            raise ValueError('Catalogue stay bends overlap')
    saving = sum(2 * t - r * a for r, a, t in zip(radii, angles, tangents))
    return {'vertices': vertices, 'radii': radii, 'tip': directions[0], 'exit': directions[-1],
            'tangents': tangents, 'saving': saving}


def _close(shape, tube, cut, chord):
    last = shape['vertices'][-1]
    a = _sub(last, _mul(shape['tip'], cut))
    b = _dot(a, shape['exit'])
    disc = b * b - _dot(a, a) + chord * chord
    if not math.isfinite(disc) or disc < 0:
        return None
    far_run = -b + math.sqrt(disc)
    if far_run <= 0:
        return None
    first = math.hypot(*shape['vertices'][0]) - cut
    inner = sum(math.dist(p, q) for p, q in zip(shape['vertices'], shape['vertices'][1:]))
    used = first + inner + far_run - shape['saving']
    return {'far_run': far_run, 'tip_straight': first - shape['tangents'][0],
            'far_straight': far_run - shape['tangents'][-1], 'used': used,
            'far_cut': None if tube.stock_length_mm is None else tube.stock_length_mm - cut - used}


def _geometric(p):
    return p is not None and p['tip_straight'] > 1e-6 and p['far_straight'] > 1e-6


def _interval(shape, tube, chord, use_stock):
    if tube.stock_length_mm is None:
        return None
    def ok(cut):
        p = _close(shape, tube, cut, chord)
        if use_stock:
            return _geometric(p) and cut >= 0 and p['far_cut'] >= 0
        return _geometric(p)
    lo, hi, steps = -tube.stock_length_mm, math.hypot(*shape['vertices'][0]), 600
    at = lambda i: lo + (hi - lo) * i / steps
    first = last = None
    for i in range(steps + 1):
        if ok(at(i)):
            if first is None:
                first = i
            last = i
        elif first is not None:
            break
    if first is None:
        return None

    def refine(good, bad):
        for _ in range(60):
            mid = (good + bad) / 2
            if ok(mid):
                good = mid
            else:
                bad = mid
        return good
    a = at(0) if first == 0 else refine(at(first), at(first - 1))
    b = at(steps) if last == steps else refine(at(last), at(last + 1))
    # Bisection toward an exact zero bound leaves round-off; report zero.
    snap = lambda x: 0. if abs(x) < 1e-9 else x
    return [snap(a), snap(b)]


def ranges(tube, start, end):
    shape = _shape(tube)
    chord = math.dist(start, end)
    return _interval(shape, tube, chord, False), _interval(shape, tube, chord, True)


def fit(tube, start, end, side):
    """Return (bends, report): bends ordered from the joint end, as stay vertices."""
    from .rear_triangle import Bend
    shape = _shape(tube)
    chord_vec = _sub(start, end)
    chord = math.sqrt(_dot(chord_vec, chord_vec))
    cut = tube.tip_cut_mm
    p = _close(shape, tube, cut, chord)
    if p is None:
        raise ValueError('The catalogue stay shape cannot span this stay')
    if p['tip_straight'] <= 1e-6:
        if tube.stock_length_mm is None:
            raise ValueError("The catalogue stay's first bend reaches the dropout end")
        raise ValueError(f'The dropout-end cut falls inside catalogue bend {tube.label(0)}')
    if p['far_straight'] <= 1e-6:
        if tube.stock_length_mm is None:
            raise ValueError("The catalogue stay's last bend reaches the joint end")
        raise ValueError(f"The far-end cut falls inside catalogue bend {tube.label(len(shape['vertices']) - 1)}")
    e1 = _unit(chord_vec)
    lateral = _transverse(e1, [0., side, 0.])
    upward = _mul(_cross(e1, lateral), side)
    roll = math.radians(tube.plane_deg)
    e2 = _add(_mul(lateral, math.cos(roll)), _mul(upward, math.sin(roll)))
    e3 = _mul(_cross(e1, e2), side)
    tip = _mul(shape['tip'], cut)
    far = _add(shape['vertices'][-1], _mul(shape['exit'], p['far_run']))
    local_chord = _unit(_sub(far, tip))
    local_lateral = _transverse(local_chord, [0., 1., 0.])
    local_up = _cross(local_chord, local_lateral)

    def place(q):
        d = _sub(q, tip)
        return _add(_add(_add(end, _mul(e1, _dot(d, local_chord))), _mul(e2, _dot(d, local_lateral))),
                    _mul(e3, _dot(d, local_up)))
    span = end[0] - start[0]
    if abs(span) < 1:
        raise ValueError('A catalogue stay needs a longitudinal chord')
    bends = []
    for k in reversed(range(len(shape['vertices']))):
        point = place(shape['vertices'][k])
        fraction = (point[0] - start[0]) / span
        base = _add(start, _mul(_sub(end, start), fraction))
        bends.append({'fraction': fraction, 'offset_y_mm': point[1] - base[1],
                      'offset_z_mm': point[2] - base[2], 'radius_mm': shape['radii'][k]})
    fits = (all(0 < b['fraction'] < 1 and abs(b['offset_y_mm']) <= 200 and abs(b['offset_z_mm']) <= 200 for b in bends)
            and all(a['fraction'] < b['fraction'] for a, b in zip(bends, bends[1:])))
    if not fits:
        raise ValueError('The catalogue stay shape does not fit this stay')
    issues = []
    if cut < 0:
        issues.append({'code': 'stock_short_tip', 'amount_mm': -cut})
    if p['far_cut'] is not None and p['far_cut'] < 0:
        issues.append({'code': 'stock_short_far', 'amount_mm': -p['far_cut']})
    report = {'code': tube.code, 'source': tube.source, 'stock_length_mm': tube.stock_length_mm,
              'tip_cut_mm': None if tube.stock_length_mm is None else cut, 'far_cut_mm': p['far_cut'], 'plane_deg': tube.plane_deg,
              'used_length_mm': p['used'], 'tip_straight_mm': p['tip_straight'],
              'far_straight_mm': p['far_straight'], 'far_run_mm': p['far_run'], 'bends': bends,
              'tip_cut_range_mm': _interval(shape, tube, chord, False),
              'stock_range_mm': _interval(shape, tube, chord, True), 'issues': issues}
    if tube.pair_axis is not None:
        report['angle_reference'] = 'pair_axis'
    return [Bend.model_validate(b) for b in bends], report


def _exit_box(origin, direction, center, hx, hz):
    if abs(origin[0] - center[0]) >= hx or abs(origin[2] - center[2]) >= hz:
        return 0.
    t = math.inf
    for i, h in ((0, hx), (2, hz)):
        if abs(direction[i]) > 1e-12:
            target = center[i] + h * math.copysign(1, direction[i])
            t = min(t, (target - origin[i]) / direction[i])
    return max(t, 0.)


def _exit_cylinder(origin, direction, point, axis, radius):
    rel = _sub(origin, point)
    r = _sub(rel, _mul(axis, _dot(rel, axis)))
    d = _sub(direction, _mul(axis, _dot(direction, axis)))
    c = _dot(r, r) - radius * radius
    if c >= 0:
        return 0.
    a = _dot(d, d)
    if a < 1e-12:
        return math.inf
    b = _dot(r, d)
    return (-b + math.sqrt(b * b - a * c)) / a


def zone_issues(stay, dropouts, joint_point, joint_axis, joint_radius):
    """Flag bends inside the dropout plate outline or the joint cylinder."""
    report = stay.get('catalog_tube')
    if not report or not stay.get('segments'):
        return
    first, last = stay['segments'][0], stay['segments'][-1]
    start, end = first['start_mm'], last['end_mm']
    try:
        start_dir = _unit(_sub(first['end_mm'], start))
        end_dir = _unit(_sub(last['start_mm'], end))
    except ValueError:
        return
    dropout = _exit_box(end, end_dir, dropouts['carrier_origin_mm'],
                        dropouts['plate_length_mm'] / 2, dropouts['plate_height_mm'] / 2)
    joint = _exit_cylinder(start, start_dir, joint_point, joint_axis, joint_radius)
    report['dropout_zone_mm'] = dropout
    report['joint_zone_mm'] = joint
    if report['tip_straight_mm'] < dropout:
        report['issues'].append({'code': 'bend_in_dropout', 'zone_mm': dropout, 'straight_mm': report['tip_straight_mm']})
    if report['far_straight_mm'] < joint:
        report['issues'].append({'code': 'bend_in_joint', 'zone_mm': joint, 'straight_mm': report['far_straight_mm']})
