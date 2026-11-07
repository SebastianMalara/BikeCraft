"""Wheel-relative fender shells, stays and tire section clearance."""
import math
from typing import Literal

from pydantic import Field

from .models import StrictModel


class FenderStay(StrictModel):
    angle_deg: float = Field(default=140, ge=-180, le=180, strict=True)
    eyelet_x_mm: float = Field(default=0, ge=-40, le=40, strict=True)
    eyelet_z_mm: float = Field(default=0, ge=-40, le=40, strict=True)
    eyelet_outboard_mm: float = Field(default=5, ge=0, le=30, strict=True)
    diameter_mm: float = Field(default=4, ge=2, le=8, strict=True)


class Fender(StrictModel):
    start_deg: float = Field(default=35, ge=-180, le=180, strict=True)
    sweep_deg: float = Field(default=150, ge=20, le=270, strict=True)
    gap_mm: float = Field(default=10, ge=-12, le=75, strict=True)
    fixed_inner_radius_mm: float | None = Field(default=None, ge=50, le=800, strict=True)
    inner_width_mm: float = Field(default=60, ge=20, le=180, strict=True)
    lip_depth_mm: float = Field(default=12, ge=0, le=45, strict=True)
    thickness_mm: float = Field(default=1.5, ge=.5, le=5, strict=True)
    stay: FenderStay | None = None


class Fenders(StrictModel):
    front: Fender | None = None
    rear: Fender | None = None


def apply_fender_changes(previous, changes):
    next_sides = previous.model_dump(mode='json') if previous else {}
    for side, patch in changes.items():
        if side not in ('front', 'rear') or patch is not None and not isinstance(patch, dict):
            raise ValueError('Expected front and/or rear fender changes.')
        next_sides[side] = None if patch is None else {**(next_sides.get(side) or {}), **patch}
    return Fenders.model_validate(next_sides) if any(value is not None for value in next_sides.values()) else None


def clip(poly, axis, bound, sign):
    clipped = []
    for a, b in zip(poly, poly[1:] + poly[:1]):
        da, db = sign * (a[axis] - bound), sign * (b[axis] - bound)
        if da >= 0:
            clipped.append(a)
        if (da >= 0) != (db >= 0):
            t = da / (da - db)
            clipped.append([a[i] + t * (b[i] - a[i]) for i in range(2)])
    return clipped


def segment_distance(point, a, b):
    dx, dy = b[0] - a[0], b[1] - a[1]
    denom = dx * dx + dy * dy
    t = min(1, max(0, ((point[0] - a[0]) * dx + (point[1] - a[1]) * dy) / denom)) if denom else 0
    return math.hypot(point[0] - a[0] - t * dx, point[1] - a[1] - t * dy)


def rectangle_clearance(poly, left, right, bottom, top):
    intersection = poly
    for axis, bound, sign in ((0, left, 1), (0, right, -1), (1, bottom, 1), (1, top, -1)):
        intersection = clip(intersection, axis, bound, sign)
    if intersection:
        # Shift to a local origin so exact edge tangencies stay numerically stable.
        x0, y0 = intersection[0]
        area2 = abs(sum((a[0] - x0) * (b[1] - y0) - (b[0] - x0) * (a[1] - y0)
                        for a, b in zip(intersection, intersection[1:] + intersection[:1])))
        return (0., 'overlap' if area2 > 1e-8 else 'touching')
    edge_gap = min(math.hypot(max(left - x, x - right, 0), max(bottom - r, r - top, 0)) for x, r in poly)
    corner_gap = min(segment_distance((x, r), a, b) for x in (left, right) for r in (bottom, top)
                     for a, b in zip(poly, poly[1:] + poly[:1]))
    distance = min(edge_gap, corner_gap)
    return (0., 'touching') if distance <= 1e-8 else (distance, 'separated')


def resolve_side(name: Literal['front', 'rear'], fender, wheel):
    center = wheel['center_mm']
    tire = wheel['profiles']['tire']
    tire_radius = max(r for _, r in tire)
    inner = fender.fixed_inner_radius_mm if fender.fixed_inner_radius_mm is not None else tire_radius + fender.gap_mm
    outer = inner + fender.thickness_mm
    low = inner - fender.lip_depth_mm
    half = fender.inner_width_mm / 2
    width = half + fender.thickness_mm
    profile = [[-width, inner], [width, inner], [width, outer], [-width, outer]]
    rectangles = [(-width, width, inner, outer)]
    if fender.lip_depth_mm > 0:
        profile = [[-width, low], [-half, low], [-half, inner], [half, inner], [half, low],
                   [width, low], [width, outer], [-width, outer]]
        rectangles.extend([(-width, -half, low, inner), (half, width, low, inner)])
    reports = [rectangle_clearance(tire, *rect) for rect in rectangles]
    status = ('overlap' if any(s == 'overlap' for _, s in reports) else
              'touching' if any(s == 'touching' for _, s in reports) else 'separated')
    shell = {'id': f'{name}_shell', 'kind': 'fender_shell', 'center_mm': center,
             'profile_mm': profile, 'start_deg': fender.start_deg, 'sweep_deg': fender.sweep_deg}
    primitives = [shell]
    stays = []
    if fender.stay:
        cfg = fender.stay
        if (cfg.angle_deg - fender.start_deg) % 360 > fender.sweep_deg:
            raise ValueError(f'{name} fender stay must meet the shell within its angular span.')
        angle = math.radians(cfg.angle_deg)
        eyelet = wheel['parameters']['hub_old_mm'] / 2 + cfg.eyelet_outboard_mm
        for side, sign in (('left', 1), ('right', -1)):
            start = [center[0] + cfg.eyelet_x_mm, center[1] + sign * eyelet, center[2] + cfg.eyelet_z_mm]
            end = [center[0] + inner * math.cos(angle), center[1] + sign * width, center[2] + inner * math.sin(angle)]
            if math.dist(start, end) <= 1e-6:
                raise ValueError(f'{name} fender stay needs a nonzero length.')
            stays.append({'side': side, 'eyelet_mm': start, 'shell_contact_mm': end})
            primitives.append({'id': f'{name}_stay_{side}', 'kind': 'cylinder', 'start_mm': start,
                               'end_mm': end, 'diameter_mm': cfg.diameter_mm})
    return {'shell_clearance': {'status': status, 'minimum_mm': min(d for d, _ in reports)},
            'tire_radius_mm': tire_radius, 'inner_radius_mm': inner, 'crown_clearance_mm': inner - tire_radius, 'outer_width_mm': 2 * width,
            'mount_fit': 'not_evaluated', 'stays': stays, 'primitives': primitives}


def resolve_fenders(fenders, wheels):
    sides = {name: resolve_side(name, fender, wheels[name]) for name in ('front', 'rear')
             if (fender := getattr(fenders, name)) is not None}
    return {'sides': sides, 'primitives': [p for side in sides.values() for p in side['primitives']]}


def shell_bounds(primitive):
    """Exact envelope and volume of the partial revolution for CAD verification."""
    profile = primitive['profile_mm']
    center = primitive['center_mm']
    start, sweep = primitive['start_deg'], primitive['sweep_deg']
    end = start + sweep
    angles = [start, end, *(90 * i for i in range(-2, 6) if start <= 90 * i <= end)]
    r_min, r_max = min(p[1] for p in profile), max(p[1] for p in profile)
    points = [(r * math.cos(math.radians(a)), r * math.sin(math.radians(a)))
              for a in angles for r in (r_min, r_max)]
    xs, zs = zip(*points)
    lower = [center[0] + min(xs), center[1] + min(y for y, _ in profile), center[2] + min(zs)]
    upper = [center[0] + max(xs), center[1] + max(y for y, _ in profile), center[2] + max(zs)]
    moment = abs(sum((a[1] + b[1]) * (a[0] * b[1] - b[0] * a[1])
                     for a, b in zip(profile, profile[1:] + profile[:1]))) / 6
    return lower, upper, moment * math.radians(sweep)
