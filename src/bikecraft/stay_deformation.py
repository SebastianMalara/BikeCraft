"""Local crimps and dimples on stays (#167); reference twin of stay_deformation.rs.

A deformation presses one face of a stay's section inwards over a stretch of
its developed centreline, measured from the uncut tip like a section station:
``from_tip_mm`` is its centre, ``length_mm`` its full length with transitions,
``depth_mm`` the inward displacement of the face. ``flat`` is a crimp by a
plane die, ``dimple`` a round die of ``radius_mm``. ``face_deg`` turns the
face from inboard (towards the frame's centre plane) towards upwards.
"""
import math
from typing import Literal

from pydantic import BaseModel, ConfigDict, Field, field_validator, model_validator

OUTLINE_POINTS = 96
BLEND_MM = 1.5
MIN_BORE_MM = 1.
MAX_DEFORMATIONS = 4
TRANSITION_PLANES = 6
HOLD_INTERVAL_MM = 10.


class Deformation(BaseModel):
    model_config = ConfigDict(extra='forbid')

    from_tip_mm: float
    length_mm: float
    depth_mm: float
    shape: Literal['flat', 'dimple']
    radius_mm: float | None = Field(default=None, exclude_if=lambda value: value is None)
    transition_mm: float | None = Field(default=None, exclude_if=lambda value: value is None)
    face_deg: float = Field(default=0.0, exclude_if=lambda value: value == 0)

    @field_validator('from_tip_mm', 'length_mm', 'depth_mm', 'radius_mm', 'transition_mm', 'face_deg',
                     mode='before')
    @classmethod
    def numeric(cls, value):
        if value is None:
            return value
        if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value):
            raise ValueError('Invalid stay deformation dimensions')
        return value

    @model_validator(mode='after')
    def checked(self):
        if not (0 <= self.from_tip_mm <= 2000 and 4 <= self.length_mm <= 600
                and .05 <= self.depth_mm <= 30 and -180 <= self.face_deg <= 180):
            raise ValueError('Invalid stay deformation dimensions')
        if self.transition_mm is not None and not .5 <= self.transition_mm <= self.length_mm / 2:
            raise ValueError('A deformation transition must lie between 0.5 mm and half its length')
        if self.shape == 'flat' and self.radius_mm is not None:
            raise ValueError('A flat crimp takes no die radius')
        if self.shape == 'dimple':
            if self.radius_mm is None:
                raise ValueError('A dimple needs its die radius')
            if not 1 <= self.radius_mm <= 500:
                raise ValueError('A dimple die radius must lie between 1 and 500 mm')
        return self

    def transition(self):
        return self.length_mm / 4 if self.transition_mm is None else self.transition_mm

    def zone(self):
        return self.from_tip_mm - self.length_mm / 2, self.from_tip_mm + self.length_mm / 2

    def radius(self):
        return math.inf if self.radius_mm is None else self.radius_mm

    def depth_at(self, from_tip):
        start, end = self.zone()
        x = min(from_tip - start, end - from_tip)
        if x <= 0:
            return 0.
        t = self.transition()
        return self.depth_mm if x >= t else self.depth_mm * (1 - math.cos(math.pi * x / t)) / 2


def validate_all(deformations):
    if len(deformations) > MAX_DEFORMATIONS:
        raise ValueError('A stay takes at most four deformations')
    zones = sorted((d.zone() for d in deformations), key=lambda zone: zone[0])
    if any(b[0] < a[1] - 1e-9 for a, b in zip(zones, zones[1:])):
        raise ValueError('Stay deformations must not overlap')


def _soft_positive(x, width):
    if width <= 0 or x >= width:
        return max(x, 0.)
    if x <= -width:
        return 0.
    return (x + width) * (x + width) / (4 * width)


def ellipse(a, b):
    return [[a * math.cos(2 * math.pi * i / OUTLINE_POINTS), b * math.sin(2 * math.pi * i / OUTLINE_POINTS)]
            for i in range(OUTLINE_POINTS)]


def _press(points, level, d, depth, radius):
    e = (-d[1], d[0])
    width = min(BLEND_MM, depth)
    result = []
    for p in points:
        along = p[0] * d[0] + p[1] * d[1]
        across = p[0] * e[0] + p[1] * e[1]
        if math.isinf(radius):
            surface = level
        elif abs(across) >= radius:
            result.append(p)
            continue
        else:
            surface = level + radius - math.sqrt(radius * radius - across * across)
        t = _soft_positive(along - surface, width)
        result.append([p[0] - d[0] * t, p[1] - d[1] * t])
    return result


def polygon_area_moment(points):
    area = mx = my = 0.
    count = len(points)
    for i, p in enumerate(points):
        q = points[(i + 1) % count]
        cross = p[0] * q[1] - q[0] * p[1]
        area += cross
        mx += (p[0] + q[0]) * cross
        my += (p[1] + q[1]) * cross
    return area / 2, [mx / 6, my / 6]


def press_section(a, b, wall, d, depth, radius):
    """Outlines, material area, first moment and bore of a pressed section."""
    ai, bi = a - wall, b - wall
    level = math.hypot(a * d[0], b * d[1]) - depth
    outer0, inner0 = ellipse(a, b), ellipse(ai, bi)
    outer = _press(outer0, level, d, depth, radius)
    inner = _press(inner0, level - wall, d, depth, radius + wall)
    ao0, mo0 = polygon_area_moment(outer0)
    ao, mo = polygon_area_moment(outer)
    ai0, mi0 = polygon_area_moment(inner0)
    ain, mi = polygon_area_moment(inner)
    area = math.pi * (a * b - ai * bi) - (ao0 - ao) + (ai0 - ain)
    moment = [-(mo0[0] - mo[0]) + (mi0[0] - mi[0]), -(mo0[1] - mo[1]) + (mi0[1] - mi[1])]
    r = 1 / math.sqrt((d[0] / ai) ** 2 + (d[1] / bi) ** 2)
    top = r - _soft_positive(r - (level - wall), min(BLEND_MM, depth))
    return {'outer': outer, 'inner': inner, 'area': area, 'moment': moment, 'bore': top + r}


def _orient(p, q, r):
    return (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])


def outlines_cross(outer, inner):
    edges = [(points[i], points[(i + 1) % len(points)], ring, i, len(points))
             for ring, points in enumerate((outer, inner)) for i in range(len(points))]
    for k, (p1, p2, ring, i, n) in enumerate(edges):
        for p3, p4, other, j, _ in edges[k + 1:]:
            if ring == other and (j == i + 1 or (i == 0 and j == n - 1)):
                continue
            if (_orient(p1, p2, p3) * _orient(p1, p2, p4) < 0
                    and _orient(p3, p4, p1) * _orient(p3, p4, p2) < 0):
                return True
    return False


def _dot(a, b): return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
def _sub(a, b): return [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
def _mul(a, k): return [a[0] * k, a[1] * k, a[2] * k]


def _unit(a):
    n = math.sqrt(_dot(a, a))
    return _mul(a, 1 / n) if n > 1e-6 else None


def face_direction(tangent, u, v, inboard, face_deg):
    message = 'A deformation needs a stay that leaves the centre plane'
    y = [0., inboard, 0.]
    w = _unit(_sub(y, _mul(tangent, _dot(y, tangent))))
    if w is None:
        raise ValueError(message)

    def flat(axis):
        return _sub(_sub(axis, _mul(tangent, _dot(axis, tangent))), _mul(w, _dot(axis, w)))
    up = _unit(flat([0., 0., 1.])) or _unit(flat([1., 0., 0.]))
    if up is None:
        raise ValueError(message)
    angle = math.radians(face_deg)
    sin, cos = math.sin(angle), math.cos(angle)
    d = [w[k] * cos + up[k] * sin for k in range(3)]
    x, y = _dot(d, u), _dot(d, v)
    n = math.hypot(x, y)
    return [x / n, y / n]
