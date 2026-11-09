"""Nominal boss approach capsule against modeled obstructions."""
import math

from pydantic import Field, StrictFloat
from .front_clearance import FixedTube, box_distance, capsule_distance, cylinder_distance
from .geometry import add, norm, scale, sub
from .models import StrictModel
from .steering import classify, dot


class ToolApproach(StrictModel):
    mount_id: str = Field(pattern=r'^[a-z][a-z0-9-]{0,31}$')
    boss_index: int = Field(ge=1, le=3, strict=True)
    outward_direction: tuple[StrictFloat, StrictFloat, StrictFloat]


class BossAccessConfiguration(StrictModel):
    tool_radius_mm: float = Field(ge=1, le=30, strict=True)
    approach_length_mm: float = Field(ge=5, le=300, strict=True)
    include_frame_tubes: bool = Field(default=False, strict=True)
    include_seat_tube: bool = Field(default=False, strict=True)
    include_cage_rings: bool = Field(default=False, strict=True)
    include_rear_rack: bool = Field(default=False, strict=True)
    tool_approach: ToolApproach | None = None


def _ring_distance(point, ring):
    relative = sub(point, ring['center_mm'])
    axis = ring['axis']
    axial = sum(a * b for a, b in zip(relative, axis))
    radial = norm(sub(relative, scale(axis, axial)))
    r = max(ring['inner_radius_mm'] - radial, radial - ring['outer_radius_mm'])
    z = abs(axial) - ring['thickness_mm'] / 2
    return math.hypot(max(r, 0), max(z, 0)) + min(max(r, z), 0)


def _rack_parts(solved):
    for part in (solved.get('rack') or {}).get('primitives', []):
        if part['kind'] == 'oriented_box':
            axes = [part[f'{axis}_axis'] for axis in 'xyz']
            yield part['id'], box_distance, (part['center_mm'], axes, part['dimensions_mm'])
        elif part['kind'] == 'cylinder':
            start = part['start_mm']
            delta = sub(part['end_mm'], start)
            length = norm(delta)
            yield part['id'], cylinder_distance, (start, scale(delta, 1 / length), length, part['diameter_mm'] / 2)
        else:
            raise ValueError('Unsupported rear rack obstruction primitive')


def analyze(solved, config, hosts, head_diameters, seat_diameter=None):
    tubes = FixedTube.frame(solved['geometry'], head_diameters) if config.include_frame_tubes else {}
    seat = FixedTube.seat(solved['geometry'], seat_diameter) if config.include_seat_tube else None
    bottles = []
    rings = []
    rails = []
    for part in solved.get('accessories', {}).get('primitives', []):
        if config.include_cage_rings:
            role = part['id'].removeprefix(part['mount_id'])
            if part['kind'] == 'annulus' and role in ('_cage_1', '_cage_2'):
                rings.append(part)
            if part['kind'] == 'oriented_box' and role == '_rail':
                rails.append({'rail_id': part['id'], 'mount_id': part['mount_id'],
                              'status': 'not_evaluated', 'reason': 'rail_fastener_openings_not_modeled'})
        if part['kind'] != 'cylinder':
            continue
        start = part['start_mm']
        delta = sub(part['end_mm'], start)
        length = norm(delta)
        bottles.append((part['id'], start, scale(delta, 1 / length), length, part['diameter_mm'] / 2))
    rack_parts = list(_rack_parts(solved)) if config.include_rear_rack else []
    numeric_margin_mm = 1e-7
    rows = []
    approach = config.tool_approach
    matched_approach = False
    if approach:
        length = norm(approach.outward_direction)
        if not math.isfinite(length) or abs(length - 1) > 1e-6:
            raise ValueError('Tool approach direction must be a unit vector')
        declared = scale(approach.outward_direction, 1 / length)
    for mount in solved.get('accessories', {}).get('mounts', []):
        for index, boss in enumerate(mount['bosses'], 1):
            face, axis = boss['face_mm'], boss['axis']
            tool_axis = axis
            angle = None
            if approach and (mount['id'], index) == (approach.mount_id, approach.boss_index):
                projection = dot(axis, declared)
                if projection <= 1e-6:
                    raise ValueError('Tool approach direction must point outward from the boss face')
                angle = math.degrees(math.acos(min(1., projection)))
                tool_axis = declared
                matched_approach = True
            end = add(face, scale(tool_axis, config.approach_length_mm))
            points = [add(face, scale(tool_axis, config.approach_length_mm * i / 128)) for i in range(129)]
            def bounds(samples):
                best = min(samples)
                witness_index = next(i for i, value in enumerate(samples) if value <= best + numeric_margin_mm)
                lower = best - config.approach_length_mm / 256 - numeric_margin_mm
                upper = samples[witness_index] + numeric_margin_mm
                return {'lower_mm': lower, 'upper_mm': upper, 'status': classify(lower, upper),
                        'witness_center_mm': points[witness_index]}

            pairs = []
            for bottle, start, direction, length, radius in bottles:
                samples = [cylinder_distance(point, start, direction, length, radius) - config.tool_radius_mm
                           for point in points]
                pairs.append({'bottle_id': bottle, **bounds(samples)})
            row = {'mount_id': mount['id'], 'boss_index': index, 'face_mm': face,
                         'insertion_direction': scale(axis, -1), 'corridor': {'kind': 'capsule',
                         'start_mm': face, 'end_mm': end, 'radius_mm': config.tool_radius_mm,
                         'end_caps': 'hemispherical', 'inward_cap_depth_mm': config.tool_radius_mm},
                         'bottle_status': 'pairs_evaluated' if pairs else 'not_evaluated', 'bottle_pairs': pairs}
            if angle is not None:
                row['tool_approach'] = {'outward_direction': tool_axis, 'angle_from_boss_axis_deg': angle,
                                        'basis': 'declared_world_direction'}
            if config.include_frame_tubes or config.include_seat_tube:
                row['frame_tube_pairs'] = [
                    {**tube.clearance(capsule_distance(face, end, config.tool_radius_mm), 1.), 'tube_id': role, 'tube_basis': tube.basis}
                    for role, tube in tubes.items() if role != hosts.get(mount['id'])
                ]
                if config.include_seat_tube and hosts.get(mount['id']) != 'seat_tube':
                    if seat is None:
                        row['frame_tube_pairs'].append({'tube_id':'seat_tube','status':'not_evaluated',
                                                        'reason':'standard_bent_seat_not_supported'})
                    else:
                        row['frame_tube_pairs'].append({**seat.clearance(capsule_distance(face,end,config.tool_radius_mm),1.),
                                                        'tube_id':'seat_tube','tube_basis':seat.basis})
            if config.include_cage_rings:
                row['cage_ring_pairs'] = [
                    {'ring_id': ring['id'], 'mount_id': ring['mount_id'],
                     **bounds([_ring_distance(point, ring) - config.tool_radius_mm for point in points])}
                    for ring in rings
                ]
                row['cage_rail_pairs'] = rails
            if config.include_rear_rack:
                row['rear_rack_status'] = 'pairs_evaluated' if rack_parts else 'not_evaluated'
                row['rear_rack_pairs'] = [
                    {'part_id': identifier, **bounds([distance(point, *args) - config.tool_radius_mm
                                                     for point in points])}
                    for identifier, distance, args in rack_parts
                ]
            rows.append(row)
    if approach and not matched_approach:
        raise ValueError('Tool approach target boss does not exist')
    scope = {
        (True, True): 'modeled_bottle_frame_tube_and_cage_ring_pairs',
        (True, False): 'modeled_bottle_and_frame_tube_pairs',
        (False, True): 'modeled_bottle_and_cage_ring_pairs',
        (False, False): 'modeled_bottle_pairs_only',
    }[config.include_frame_tubes or config.include_seat_tube, config.include_cage_rings]
    if config.include_rear_rack:
        scope = scope.removesuffix('_only').removesuffix('_pairs') + '_and_rear_rack_pairs'
    return {'scope': scope, 'rows': rows}
