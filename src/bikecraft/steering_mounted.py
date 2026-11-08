"""Cockpit-attached study shapes against fixed frame tubes and bottles."""
import math

from pydantic import BaseModel, ConfigDict, Field

from .cargo import shape_distance
from .front_clearance import FixedTube, cylinder_distance
from .geometry import add, cross, norm, scale, sub
from .steering import EPSILON, classify, dot, rotation, sample_sweep


class MountedClearanceError(ValueError):
    """Invalid inputs for the declared mounted clearance study."""


class Lever(BaseModel):
    model_config = ConfigDict(extra='forbid', strict=True)
    start_offset_mm: tuple[float, float, float] = Field(strict=False)
    end_offset_mm: tuple[float, float, float] = Field(strict=False)
    radius_mm: float = Field(ge=1, le=50)


class Side(BaseModel):
    model_config = ConfigDict(extra='forbid', strict=True)
    hand_radius_mm: float | None = Field(default=None, ge=5, le=100)
    lever: Lever | None = None


class MountedClearance(BaseModel):
    model_config = ConfigDict(extra='forbid', strict=True)
    left: Side | None = None
    right: Side | None = None
    include_frame_tubes: bool = False
    include_frame_bag: bool = False


def analyze(solved, document, angle, step, tolerance, config, head_diameters):
    if config is None:
        raise MountedClearanceError('Configure at least one hand or lever capsule')
    origin = solved['geometry']['points']['head_top']
    axis = solved['geometry']['steering_axis']
    datums = (solved['front_end'] or {}).get('datums', {})
    shapes = []
    for side, model in [('left', config.left), ('right', config.right)]:
        if model is None:
            continue
        if model.hand_radius_mm is None and model.lever is None:
            raise MountedClearanceError('Each configured side requires a hand radius or lever capsule')
        datum = datums.get(f'hand_{side}')
        if datum is None:
            raise MountedClearanceError('Mounted clearance requires a fitted cockpit')
        if model.hand_radius_mm is not None:
            shapes.append((f'hand_{side}', datum, datum, model.hand_radius_mm))
        if model.lever is not None:
            lever = model.lever
            offsets = (*lever.start_offset_mm, *lever.end_offset_mm)
            if (any(not -250 <= value <= 250 for value in offsets)
                    or not 1 <= math.dist(lever.start_offset_mm, lever.end_offset_mm) <= 250):
                raise MountedClearanceError('Lever offsets must be within ±250 mm and centerline length 1–250 mm')
            shapes.append((f'lever_{side}', add(datum, lever.start_offset_mm),
                           add(datum, lever.end_offset_mm), lever.radius_mm))
    if not shapes:
        raise MountedClearanceError('Configure at least one hand or lever capsule')

    fixed = {m['id'] for m in document.get('accessories', [])
             if m.get('tube', 'down_tube') in {'down_tube', 'top_tube', 'seat_tube', 'head_tube'}}
    bottles = []
    for part in solved.get('accessories', {}).get('primitives', []):
        if part['kind'] == 'cylinder' and part['mount_id'] in fixed:
            start = part['start_mm']
            delta = sub(part['end_mm'], start)
            length = norm(delta)
            bottles.append((part['id'], start, scale(delta, 1 / length), length, part['diameter_mm'] / 2))

    tube_ids = ('top_tube', 'down_tube') if config.include_frame_tubes else ()
    tubes = {tube: FixedTube(solved['geometry'], tube) for tube in tube_ids
             if solved['geometry']['tubes'].get(tube) is not None}
    if config.include_frame_tubes:
        tubes['head_tube'] = FixedTube.head(solved['geometry'], *head_diameters)
    bag = (solved.get('cargo') or {}).get('frame_bag') if config.include_frame_bag else None
    bag = bag['primitives'][0] if bag else None
    fixed_ids = (*tubes, *(bottle[0] for bottle in bottles), *(['frame_bag'] if bag else []))

    def at(deg):
        rotate = rotation(origin, axis, deg)
        rows = {}
        for shape, start, end, radius in shapes:
            length = math.dist(start, end)
            segments = max(1, min(64, math.ceil(length / (2 * tolerance))))
            start, end = rotate(start), rotate(end)
            delta = sub(end, start)
            length_squared = dot(delta, delta)

            def capsule_distance(point):
                offset = sub(point, start)
                station = max(0, min(1, dot(offset, delta) / length_squared)) if length_squared > 0 else 0
                return math.dist(offset, scale(delta, station)) - radius

            for tube_id, tube in tubes.items():
                rows[f'{shape}:{tube_id}'] = {
                    **tube.clearance(capsule_distance, tolerance),
                    'moving_id': shape, 'fixed_id': tube_id, 'fixed_basis': tube.basis,
                }
            points = [add(start, scale(delta, i / segments)) for i in range(segments + 1)]
            if bag is not None:
                best, witness = min(((shape_distance(point, bag) - radius, point) for point in points),
                                    key=lambda row: row[0])
                lower, upper = best - length / (2 * segments) - EPSILON, best + EPSILON
                rows[f'{shape}:frame_bag'] = {
                    'moving_id': shape, 'fixed_id': 'frame_bag', 'lower_mm': lower, 'upper_mm': upper,
                    'status': classify(lower, upper), 'witness_center_mm': witness, 'witness_radius_mm': radius,
                    'fixed_basis': 'extruded_outline',
                }
            for bottle, base, direction, height, bottle_radius in bottles:
                def clearance(point):
                    return cylinder_distance(point, base, direction, height, bottle_radius) - radius

                best, witness = min(((clearance(point), point) for point in points), key=lambda row: row[0])
                lower, upper = best - length / (2 * segments) - EPSILON, best + EPSILON
                rows[f'{shape}:{bottle}'] = {
                    'moving_id': shape, 'fixed_id': bottle, 'lower_mm': lower, 'upper_mm': upper,
                    'status': classify(lower, upper), 'witness_center_mm': witness, 'witness_radius_mm': radius,
                }
        return rows

    selected = at(angle)
    sweep = None
    if step is not None:
        radii = {}
        for shape, start, end, _ in shapes:
            radius = max(norm(cross(sub(point, origin), axis)) for point in (start, end))
            for fixed_id in fixed_ids:
                radii[f'{shape}:{fixed_id}'] = radius
        sweep = sample_sweep(70, step, 'mounted_clearances', radii,
                             lambda a: selected if a == angle else at(a))
    rotate = rotation(origin, axis, angle)
    return {'analysis': 'mounted', 'angle_deg': angle, 'axis_origin_mm': origin, 'axis': axis,
            'tolerance_mm': tolerance, 'moving_shapes': [
                {'id': shape, 'start_mm': rotate(start), 'end_mm': rotate(end), 'radius_mm': radius}
                for shape, start, end, radius in shapes
            ], 'mounted_clearances': selected, 'sweep': sweep}
