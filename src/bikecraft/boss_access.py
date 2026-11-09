"""Nominal boss approach capsule against modeled obstructions."""
from pydantic import Field
from .front_clearance import FixedTube, capsule_distance, cylinder_distance
from .geometry import add, norm, scale, sub
from .models import StrictModel
from .steering import classify


class BossAccessConfiguration(StrictModel):
    tool_radius_mm: float = Field(ge=1, le=30, strict=True)
    approach_length_mm: float = Field(ge=5, le=300, strict=True)
    include_frame_tubes: bool = Field(default=False, strict=True)
    include_seat_tube: bool = Field(default=False, strict=True)


def analyze(solved, config, hosts, head_diameters, seat_diameter=None):
    tubes = FixedTube.frame(solved['geometry'], head_diameters) if config.include_frame_tubes else {}
    seat = FixedTube.seat(solved['geometry'], seat_diameter) if config.include_seat_tube else None
    bottles = []
    for part in solved.get('accessories', {}).get('primitives', []):
        if part['kind'] != 'cylinder':
            continue
        start = part['start_mm']
        delta = sub(part['end_mm'], start)
        length = norm(delta)
        bottles.append((part['id'], start, scale(delta, 1 / length), length, part['diameter_mm'] / 2))
    numeric_margin_mm = 1e-7
    rows = []
    for mount in solved.get('accessories', {}).get('mounts', []):
        for index, boss in enumerate(mount['bosses'], 1):
            face, axis = boss['face_mm'], boss['axis']
            end = add(face, scale(axis, config.approach_length_mm))
            points = [add(face, scale(axis, config.approach_length_mm * i / 128)) for i in range(129)]
            pairs = []
            for bottle, start, direction, length, radius in bottles:
                samples = [cylinder_distance(point, start, direction, length, radius) - config.tool_radius_mm
                           for point in points]
                best = min(samples)
                witness_index = next(i for i, value in enumerate(samples) if value <= best + numeric_margin_mm)
                witness = points[witness_index]
                lower = best - config.approach_length_mm / 256 - numeric_margin_mm
                upper = samples[witness_index] + numeric_margin_mm
                pairs.append({'bottle_id': bottle, 'lower_mm': lower, 'upper_mm': upper,
                              'status': classify(lower, upper), 'witness_center_mm': witness})
            row = {'mount_id': mount['id'], 'boss_index': index, 'face_mm': face,
                         'insertion_direction': scale(axis, -1), 'corridor': {'kind': 'capsule',
                         'start_mm': face, 'end_mm': end, 'radius_mm': config.tool_radius_mm,
                         'end_caps': 'hemispherical', 'inward_cap_depth_mm': config.tool_radius_mm},
                         'bottle_status': 'pairs_evaluated' if pairs else 'not_evaluated', 'bottle_pairs': pairs}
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
            rows.append(row)
    scope = 'modeled_bottle_and_frame_tube_pairs' if config.include_frame_tubes or config.include_seat_tube else 'modeled_bottle_pairs_only'
    return {'scope': scope, 'rows': rows}
