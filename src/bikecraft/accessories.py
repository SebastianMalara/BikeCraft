"""Tube-relative bosses and generic cage and bottle study envelopes."""
import math
from typing import Literal

from pydantic import Field, StrictInt, model_validator

from .models import StrictModel
from .placement import FeaturePlacement, reject_in_reference_engine
from .tubing import _at, sample_section
from .geometry import add, cross, norm, scale, sub, unit


class ShifterPair(StrictModel):
    style: Literal['flats', 'square'] = 'flats'
    flat_deg: float = Field(default=0, ge=-180, le=180, strict=True)
    hardware: str = Field(default='', max_length=64, pattern=r'^[^\x00-\x1f\x7f]*$')
    routing: Literal['exposed', 'stops', 'adapters', 'continuous'] = 'exposed'
    right_stop: str = Field(default='', max_length=32)
    left_stop: str = Field(default='', max_length=32)
    bar_shifters: bool = Field(default=False, strict=True)
    lever_length_mm: float = Field(default=0, ge=0, le=150, strict=True)
    lever_width_mm: float = Field(default=0, ge=0, le=50, strict=True)
    start_deg: float = Field(default=0, ge=-180, le=180, strict=True)
    end_deg: float = Field(default=0, ge=-180, le=180, strict=True)
    lock_deg: float = Field(default=0, ge=0, le=110, strict=True)


class AccessoryMount(StrictModel):
    id: str = Field(pattern=r'^[a-z][a-z0-9-]{0,31}$')
    tube: Literal['down_tube', 'top_tube', 'seat_tube', 'head_tube', 'fork_left', 'fork_right',
                  'chain_left', 'chain_drive', 'seat_left', 'seat_drive', 'bb_shell'] = 'down_tube'
    reference: Literal['start', 'end'] = 'start'
    distance_mm: float = Field(default=130, ge=0, le=2000, strict=True)
    clock_deg: float = Field(default=90, ge=-180, le=180, strict=True)
    placement: FeaturePlacement | None = Field(default=None, exclude_if=lambda v: v is None)
    count: StrictInt = Field(default=2, ge=1, le=3)
    spacing_mm: float = Field(default=64, ge=20, le=160, strict=True)
    boss_diameter_mm: float = Field(default=10, ge=7, le=20, strict=True)
    boss_height_mm: float = Field(default=6, ge=1, le=30, strict=True)
    thread: Literal['M4', 'M5', 'M5_rivnut', 'plain'] | None = Field(default=None, exclude_if=lambda v: v is None)
    bore_diameter_mm: float | None = Field(default=None, ge=3, le=12, strict=True, exclude_if=lambda v: v is None)
    preset: str | None = Field(default=None, pattern=r'^[a-z0-9-]{1,64}$', exclude_if=lambda v: v is None)
    trunnions: ShifterPair | None = Field(default=None, exclude_if=lambda v: v is None)
    equipment: Literal['bosses', 'cage', 'bottle'] = 'bottle'
    bottle_diameter_mm: float = Field(default=74, ge=35, le=150, strict=True)
    bottle_height_mm: float = Field(default=190, ge=60, le=400, strict=True)
    bottle_offset_mm: float = Field(default=-20, ge=-120, le=120, strict=True)

    @model_validator(mode='after')
    def check_bore(self):
        p = self.placement
        if self.preset == 'down-tube-shifters' and self.trunnions is None:
            raise ValueError('Missing shifter pair parameters')
        if self.trunnions is not None and not (
                self.tube == 'down_tube' and self.count == 2 and self.equipment == 'bosses'
                and self.thread in (None, 'M5') and p and p.joint == 'down_head_joint'
                and p.offset_mm < 0 and p.angle_deg is not None and 1 <= p.angle_deg <= 179):
            raise ValueError('Invalid down tube shifter pair or placement')
        if ((self.thread == 'plain') != (self.bore_diameter_mm is not None)
                or (self.bore_diameter_mm or 0) >= self.boss_diameter_mm):
            raise ValueError('Invalid accessory mount parameters')
        if self.tube == 'bb_shell' and self.placement is None:
            raise ValueError('A feature on the bottom bracket shell needs a placement: clock angle and offset from the centre plane.')
        return self


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def segment(a, b, s):
    return {'kind': 'line', 'start_mm': a, 'end_mm': b, 's0_mm': s, 's1_mm': s + norm(sub(b, a))}


def seat_segments(curve):
    start, corner, end = curve['points']
    radius = curve['radius']
    if radius is None:
        first = segment(start, corner, 0.)
        return [first, segment(corner, end, first['s1_mm'])]
    entry, exit = curve['samples'][1], curve['samples'][-2]
    incoming, outgoing = unit(sub(corner, start)), unit(sub(end, corner))
    normal = unit(cross(incoming, outgoing))
    angle = math.atan2(norm(cross(incoming, outgoing)), dot(incoming, outgoing))
    center = add(entry, scale(cross(normal, incoming), radius))
    line = segment(start, entry, 0.)
    s = line['s1_mm']
    arc = {'kind': 'arc', 'start_mm': entry, 'center_mm': center, 'normal': normal,
           'angle_rad': angle, 's0_mm': s, 's1_mm': s + radius * angle}
    return [line, arc, segment(exit, end, arc['s1_mm'])]


def tube_path(geometry, spec, frontend, tube):
    if tube == 'top_tube' and not spec.has_top_tube:
        raise ValueError('The standard top tube is absent from this topology')
    if tube == 'down_tube' and not spec.has_down_tube:
        raise ValueError('The standard down tube is absent from this topology')
    points = geometry['points']
    custom = geometry.get('tubing', {}).get(tube)
    if custom:
        path = custom['path']['segments']
        return path, None, spec.tube_overrides[tube]
    if tube == 'seat_tube':
        return seat_segments(geometry['seat_curve']), spec.seat_od / 2, None
    if tube == 'head_tube':
        return [segment(points['head_bottom'], points['head_top'], 0.)], spec.head_od / 2, None
    if tube.startswith('fork_'):
        side = tube.removeprefix('fork_')
        blade = next((p for p in (frontend or {}).get('primitives', []) if p['id'] == f'fork_blade_{side}'), None)
        if blade is None:
            raise ValueError('Fork mounts require a mounted fork.')
        return [segment(blade['start_mm'], blade['end_mm'], 0.)], blade['diameter_mm'] / 2, None
    host = geometry['tubes'][tube]
    return [segment(host['start'], host['end'], 0.)], host['stock']['od'] / 2, None


def section_radius(section, direction):
    u, v = (dot(direction, section[key]) for key in ('axis_u', 'axis_v'))
    profile = section['section']
    if profile['kind'] in ('round', 'oval'):
        return 1 / math.hypot(2 * u / profile['width_mm'], 2 * v / profile['height_mm'])
    # The non-elliptical study outlines are convex and contain the tube axis.
    outer = profile['outer']
    for (x, y), (X, Y) in zip(outer, outer[1:] + outer[:1]):
        dx, dy = X - x, Y - y
        denominator = u * dy - v * dx
        if abs(denominator) < 1e-12:
            continue
        edge = (x * v - y * u) / denominator
        distance = (x * dy - y * dx) / denominator
        if -1e-10 <= edge <= 1 + 1e-10 and distance > 0:
            return distance
    raise ValueError('Cannot locate boss on tube section.')


def resolve_mount(mount, geometry, spec, frontend):
    path, radius, stock = tube_path(geometry, spec, frontend, mount.tube)
    length = path[-1]['s1_mm']
    direction = 1 if mount.reference == 'start' else -1
    first = mount.distance_mm if direction == 1 else length - mount.distance_mm
    stations = [first + direction * i * mount.spacing_mm for i in range(mount.count)]
    margin = mount.boss_diameter_mm / 2
    if min(stations) < margin or max(stations) > length - margin:
        raise ValueError(f'Accessory {mount.id} exceeds the usable tube length.')
    angle = math.radians(mount.clock_deg)
    bosses, primitives = [], []
    for i, station in enumerate(stations):
        origin, tangent = _at(path, station)
        outward = add(scale([0, 1, 0], math.cos(angle)), scale(cross(tangent, [0, 1, 0]), math.sin(angle)))
        if mount.tube == "head_tube":
            lower, upper = spec.head_diameters
            radius = (lower + (upper - lower) * station / length) / 2
        radial = radius if stock is None else section_radius(
            sample_section(stock, path[0]['start_mm'], geometry['points']['seat_top']
                           if mount.tube == 'seat_tube' else geometry['tubes'][mount.tube]['end'], station), outward)
        base = add(origin, scale(outward, radial))
        top = add(base, scale(outward, mount.boss_height_mm))
        bosses.append({'station_mm': station, 'base_mm': base, 'face_mm': top, 'axis': outward})
        primitives.append({'id': f'{mount.id}_boss_{i + 1}', 'mount_id': mount.id, 'kind': 'annulus',
                           'center_mm': add(base, scale(outward, mount.boss_height_mm / 2)), 'axis': outward,
                           'outer_radius_mm': margin, 'inner_radius_mm': 2.5, 'thickness_mm': mount.boss_height_mm})
    _, tangent = _at(path, first)
    rail = scale(tangent, direction)
    normal = bosses[0]['axis']
    face = bosses[0]['face_mm']
    center_error = max(norm(sub(b['face_mm'], add(face, scale(rail, i * mount.spacing_mm)))) for i, b in enumerate(bosses))
    axis_error = max(math.degrees(math.atan2(norm(cross(normal, b['axis'])), dot(normal, b['axis']))) for b in bosses)
    status = 'bosses_only'
    if mount.equipment != 'bosses':
        status = 'incompatible' if mount.count < 2 or center_error > .5 or axis_error > 2 else 'aligned'
    if status == 'aligned':
        span = (mount.count - 1) * mount.spacing_mm
        lo = min(-12, mount.bottle_offset_mm + mount.bottle_height_mm * .22 - 3)
        hi = max(span + 12, mount.bottle_offset_mm + mount.bottle_height_mm * .58 + 3)
        center = add(add(face, scale(rail, (lo + hi) / 2)), scale(normal, 2.))
        primitives.append({'id': f'{mount.id}_rail', 'mount_id': mount.id, 'kind': 'oriented_box', 'center_mm': center,
                           'x_axis': rail, 'y_axis': cross(normal, rail), 'z_axis': normal,
                           'dimensions_mm': [hi - lo, 20, 4]})
        bottle_r = mount.bottle_diameter_mm / 2
        bottom = add(add(face, scale(rail, mount.bottle_offset_mm)), scale(normal, 7 + bottle_r))
        for index, position in enumerate((.22, .58), start=1):
            primitives.append({'id': f'{mount.id}_cage_{index}', 'mount_id': mount.id, 'kind': 'annulus',
                               'center_mm': add(bottom, scale(rail, mount.bottle_height_mm * position)),
                               'axis': rail, 'inner_radius_mm': bottle_r + 1,
                               'outer_radius_mm': bottle_r + 3, 'thickness_mm': 6})
        if mount.equipment == 'bottle':
            primitives.append({'id': f'{mount.id}_bottle', 'mount_id': mount.id, 'kind': 'cylinder',
                               'start_mm': bottom, 'end_mm': add(bottom, scale(rail, mount.bottle_height_mm)),
                               'diameter_mm': mount.bottle_diameter_mm})
    return {'id': mount.id, 'tube_length_mm': length, 'bosses': bosses, 'thread': 'M5',
            'equipment_status': status, 'max_center_error_mm': center_error, 'max_axis_error_deg': axis_error,
            'primitives': primitives}


def validate_mounts(mounts):
    if len(mounts) > 24 or len({m.id for m in mounts}) != len(mounts):
        raise ValueError('Accessory mounts require unique IDs and at most 24 patterns.')
    return mounts


def resolve_accessories(mounts, geometry, spec, frontend):
    reject_in_reference_engine(mounts)
    resolved = [resolve_mount(m, geometry, spec, frontend) for m in mounts]
    return {'mounts': resolved, 'primitives': [p for m in resolved for p in m['primitives']]}
