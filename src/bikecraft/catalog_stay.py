"""Pre-bent catalogue stays (issue #135); reference mirror of the Rust core.

The document keeps a snapshot of the printed shape: bend vertices measured from
the tapered tip parallel to the tip straight, radii, deflections and turn
directions in one plane. Only the tip cut (a rigid slide of the shape along the
stay) and the roll of the bend plane about the chord are free. The fit produces
ordinary vertex bends for the existing stay path.
"""
import math
from typing import Literal

from pydantic import BaseModel, ConfigDict, Field, StrictInt, model_validator


class _Strict(BaseModel):
    model_config = ConfigDict(extra='forbid', allow_inf_nan=False)


class CatalogBend(_Strict):
    from_tip_mm: float = Field(gt=0, strict=True)
    radius_mm: float = Field(gt=0, le=2000, strict=True)
    angle_deg: float = Field(gt=0, lt=90, strict=True)
    turn: Literal[-1, 1]
    angle_label: str | None = Field(default=None, max_length=4, exclude_if=lambda v: v is None)


class CatalogTube(_Strict):
    code: str = Field(min_length=1, max_length=40)
    source: str = Field(max_length=160)
    stock_length_mm: float = Field(gt=0, le=2000, strict=True)
    bends: list[CatalogBend] = Field(min_length=1, max_length=3)
    tip_cut_mm: float = Field(default=0, ge=-500, strict=True)
    plane_deg: float = Field(default=0, ge=-180, le=180, strict=True)

    @model_validator(mode='after')
    def valid(self):
        last = 0.
        for bend in self.bends:
            if bend.from_tip_mm <= last or bend.from_tip_mm >= self.stock_length_mm:
                raise ValueError('Invalid catalogue stay bend')
            last = bend.from_tip_mm
        if not self.code.strip() or self.tip_cut_mm > self.stock_length_mm:
            raise ValueError('Invalid catalogue stay cut or bend plane')
        return self

    def label(self, i):
        return self.bends[i].angle_label or str(i + 1)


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


def _shape(tube):
    angles = [math.radians(b.angle_deg) for b in tube.bends]
    heading = 0.
    vertices = [[tube.bends[0].from_tip_mm, 0.]]
    for k in range(1, len(tube.bends)):
        heading += tube.bends[k-1].turn * angles[k-1]
        c = math.cos(heading)
        if c < 0.2:
            raise ValueError('Catalogue stay bends turn too far')
        run = (tube.bends[k].from_tip_mm - tube.bends[k-1].from_tip_mm) / c
        last = vertices[-1]
        vertices.append([last[0] + run * math.cos(heading), last[1] + run * math.sin(heading)])
    heading += tube.bends[-1].turn * angles[-1]
    tangents = [b.radius_mm * math.tan(a / 2) for b, a in zip(tube.bends, angles)]
    for k in range(1, len(tube.bends)):
        if math.dist(vertices[k], vertices[k-1]) <= tangents[k] + tangents[k-1] + 1e-7:
            raise ValueError('Catalogue stay bends overlap')
    saving = sum(2 * t - b.radius_mm * a for b, a, t in zip(tube.bends, angles, tangents))
    return {'vertices': vertices, 'exit': [math.cos(heading), math.sin(heading)],
            'tangents': tangents, 'saving': saving}


def _planar(shape, tube, cut, chord):
    last = shape['vertices'][-1]
    a = [last[0] - cut, last[1]]
    ex = shape['exit']
    b = a[0] * ex[0] + a[1] * ex[1]
    disc = b * b - (a[0] * a[0] + a[1] * a[1]) + chord * chord
    if not math.isfinite(disc) or disc < 0:
        return None
    far_run = -b + math.sqrt(disc)
    if far_run <= 0:
        return None
    first = tube.bends[0].from_tip_mm - cut
    inner = sum(math.dist(p, q) for p, q in zip(shape['vertices'], shape['vertices'][1:]))
    used = first + inner + far_run - shape['saving']
    return {'far_run': far_run, 'tip_straight': first - shape['tangents'][0],
            'far_straight': far_run - shape['tangents'][-1], 'used': used,
            'far_cut': tube.stock_length_mm - cut - used}


def _geometric(p):
    return p is not None and p['tip_straight'] > 1e-6 and p['far_straight'] > 1e-6


def _interval(shape, tube, chord, use_stock):
    def ok(cut):
        p = _planar(shape, tube, cut, chord)
        if use_stock:
            return _geometric(p) and cut >= 0 and p['far_cut'] >= 0
        return _geometric(p)
    lo, hi, steps = -tube.stock_length_mm, tube.bends[0].from_tip_mm, 600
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
    p = _planar(shape, tube, cut, chord)
    if p is None:
        raise ValueError('The catalogue stay shape cannot span this stay')
    if p['tip_straight'] <= 1e-6:
        raise ValueError(f'The dropout-end cut falls inside catalogue bend {tube.label(0)}')
    if p['far_straight'] <= 1e-6:
        raise ValueError(f'The far-end cut falls inside catalogue bend {tube.label(len(tube.bends) - 1)}')
    e1 = _unit(chord_vec)
    out = [0., side, 0.]
    lateral = _unit(_sub(out, _mul(e1, _dot(out, e1))))
    upward = _mul(_cross(e1, lateral), side)
    roll = math.radians(tube.plane_deg)
    e2 = _add(_mul(lateral, math.cos(roll)), _mul(upward, math.sin(roll)))
    last = shape['vertices'][-1]
    ex = shape['exit']
    far = [last[0] + p['far_run'] * ex[0], last[1] + p['far_run'] * ex[1]]
    w = [far[0] - cut, far[1]]
    wn = math.hypot(*w)
    w = [w[0] / wn, w[1] / wn]

    def place(q):
        d = [q[0] - cut, q[1]]
        return _add(_add(end, _mul(e1, d[0] * w[0] + d[1] * w[1])), _mul(e2, -d[0] * w[1] + d[1] * w[0]))
    span = end[0] - start[0]
    if abs(span) < 1:
        raise ValueError('A catalogue stay needs a longitudinal chord')
    bends = []
    for k in reversed(range(len(tube.bends))):
        point = place(shape['vertices'][k])
        fraction = (point[0] - start[0]) / span
        base = _add(start, _mul(_sub(end, start), fraction))
        bends.append({'fraction': fraction, 'offset_y_mm': point[1] - base[1],
                      'offset_z_mm': point[2] - base[2], 'radius_mm': tube.bends[k].radius_mm})
    fits = (all(0 < b['fraction'] < 1 and abs(b['offset_y_mm']) <= 200 and abs(b['offset_z_mm']) <= 200 for b in bends)
            and all(a['fraction'] < b['fraction'] for a, b in zip(bends, bends[1:])))
    if not fits:
        raise ValueError('The catalogue stay shape does not fit this stay')
    issues = []
    if cut < 0:
        issues.append({'code': 'stock_short_tip', 'amount_mm': -cut})
    if p['far_cut'] < 0:
        issues.append({'code': 'stock_short_far', 'amount_mm': -p['far_cut']})
    report = {'code': tube.code, 'source': tube.source, 'stock_length_mm': tube.stock_length_mm,
              'tip_cut_mm': cut, 'far_cut_mm': p['far_cut'], 'plane_deg': tube.plane_deg,
              'used_length_mm': p['used'], 'tip_straight_mm': p['tip_straight'],
              'far_straight_mm': p['far_straight'], 'far_run_mm': p['far_run'], 'bends': bends,
              'tip_cut_range_mm': _interval(shape, tube, chord, False),
              'stock_range_mm': _interval(shape, tube, chord, True), 'issues': issues}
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
