"""Nominal boss approach capsule against modeled bottle cylinders only."""
from pydantic import Field
from .front_clearance import cylinder_distance
from .geometry import add, norm, scale, sub
from .models import StrictModel
from .steering import classify


class BossAccessConfiguration(StrictModel):
    tool_radius_mm: float = Field(ge=1, le=30, strict=True)
    approach_length_mm: float = Field(ge=5, le=300, strict=True)


def analyze(solved, config):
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
            rows.append({'mount_id': mount['id'], 'boss_index': index, 'face_mm': face,
                         'insertion_direction': scale(axis, -1), 'corridor': {'kind': 'capsule',
                         'start_mm': face, 'end_mm': end, 'radius_mm': config.tool_radius_mm,
                         'end_caps': 'hemispherical', 'inward_cap_depth_mm': config.tool_radius_mm},
                         'bottle_status': 'pairs_evaluated' if pairs else 'not_evaluated', 'bottle_pairs': pairs})
    return {'scope': 'modeled_bottle_pairs_only', 'rows': rows}
