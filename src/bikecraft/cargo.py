"""Parametric frame bags and deck loads with bounded study clearances."""
import math
from typing import Annotated

from pydantic import Field, model_validator

from .accessories import dot, seat_segments
from .front_clearance import cylinder_distance
from .geometry import add, norm, scale, sub, unit
from .models import StrictModel
from .rack import fender_distance
from .steering import classify, prism_clearance, signed_section_distance
from .tubing import _at


Coordinate = Annotated[float, Field(strict=True, ge=-1200, le=1200)]
EPSILON = 1e-7


def side(point, a, b):
    return (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0])


def edges(outline):
    return zip(outline, outline[1:] + outline[:1])


def convex(outline):
    for sign in (1, -1):
        if all(sign * side(p, a, b) > EPSILON for a, b in edges(outline)
               for p in outline if p != a and p != b):
            return len(set(map(tuple, outline))) == len(outline)
    return False


class FrameBag(StrictModel):
    width_mm: float = Field(default=64, ge=20, le=220, strict=True)
    gap_mm: float = Field(default=12, ge=0, le=60, strict=True)
    offset_x_mm: float = Field(default=0, ge=-300, le=300, strict=True)
    offset_z_mm: float = Field(default=0, ge=-300, le=300, strict=True)
    outline_mm: list[tuple[Coordinate, Coordinate]] | None = Field(default=None, min_length=3, max_length=12)
    area_percent: float | None = Field(default=None, ge=1, le=100, strict=True, exclude_if=lambda value: value is None)

    @model_validator(mode='after')
    def validate_outline(self):
        if self.outline_mm is not None and self.area_percent is not None:
            raise ValueError('A custom frame bag outline cannot use an area percentage.')
        if self.outline_mm is not None and not convex(self.outline_mm):
            raise ValueError('Frame bag outline must be a strictly convex polygon.')
        return self


class RackLoad(StrictModel):
    length_mm: float = Field(default=240, ge=40, le=550, strict=True)
    width_mm: float = Field(default=100, ge=40, le=380, strict=True)
    height_mm: float = Field(default=120, ge=25, le=400, strict=True)
    offset_mm: float = Field(default=0, ge=-350, le=350, strict=True)
    lateral_mm: float = Field(default=0, ge=-180, le=180, strict=True)


class Pannier(StrictModel):
    length_mm: float = Field(default=260, ge=80, le=450, strict=True)
    width_mm: float = Field(default=110, ge=35, le=250, strict=True)
    height_mm: float = Field(default=300, ge=80, le=450, strict=True)
    offset_mm: float = Field(default=-15, ge=-280, le=240, strict=True)
    drop_mm: float = Field(default=25, ge=-100, le=200, strict=True)
    rail_gap_mm: float = Field(default=12, ge=-30, le=120, strict=True)


class Cargo(StrictModel):
    frame_bag: FrameBag | None = None
    rack_load: RackLoad | None = None
    pannier_left: Pannier | None = Field(default=None, exclude_if=lambda value: value is None)
    pannier_right: Pannier | None = Field(default=None, exclude_if=lambda value: value is None)

    def requires_rack(self):
        return any((self.rack_load, self.pannier_left, self.pannier_right))


def apply_cargo(previous, changes):
    if changes is None:
        return None
    values = previous.model_dump() if previous else {}
    for name, change in changes.items():
        old = values.get(name)
        values[name] = {**(old or {}), **change} if isinstance(change, dict) else change
    updated = Cargo.model_validate(values)
    return updated if updated.frame_bag or updated.requires_rack() else None


def clip(outline, a, b, margin):
    limit = margin * math.dist(a, b)
    result = []
    for p, q in edges(outline):
        x, y = side(p, a, b) - limit, side(q, a, b) - limit
        if x >= -EPSILON:
            result.append(p)
        if x * y < 0 and min(abs(x), abs(y)) > EPSILON:
            result.append([p[i] + (q[i] - p[i]) * x / (x - y) for i in range(2)])
    return result


def compact(report, basis):
    return {**{key: report[key] for key in ('lower_mm', 'upper_mm', 'status')}, 'basis': basis}


def cylinder(prism, start, end, radius):
    axis = unit(sub(end, start))
    length = norm(sub(end, start))
    return compact(prism_clearance(prism, lambda p: cylinder_distance(p, start, axis, length, radius), .5),
                   'finite_cylinder')


def shape_distance(point, prism):
    delta = sub(point, prism['origin_mm'])
    x, z, y = [dot(delta, prism[f'{axis}_axis']) for axis in 'xyz']
    section = signed_section_distance((x, z), prism['outline_mm'])
    cap = max(-y, y - prism['height_mm'])
    return math.hypot(max(0, section), max(0, cap)) + min(0, max(section, cap))


def bounded_tube(prism, stations, vertices=()):
    # Every section is inside a ball at its center. Distances at the endpoint
    # centers and arc length bound the centerline minimum in between.
    centers = [shape_distance(center, prism) for _, center, _ in stations]
    upper = min([*centers, *(shape_distance(v, prism) for v in vertices)]) + EPSILON
    lower = math.inf
    for i, (a, b) in enumerate(zip(stations, stations[1:])):
        span = b[0] - a[0]
        u, v = centers[i:i + 2]
        lower = min(lower, max(u - span, v - span, (u + v - span) / 2) - max(a[2], b[2]))
    lower = math.floor((lower - EPSILON) * 1e8) / 1e8
    return {'lower_mm': lower, 'upper_mm': upper, 'status': classify(lower, upper), 'basis': 'section_envelope'}


def custom_radius(section):
    w, h = section['width_mm'] / 2, section['height_mm'] / 2
    return max(w, h) if section['kind'] in ('round', 'oval') else math.hypot(w, h)


def tube_clearance(prism, role, radius, geometry):
    points = geometry['points']
    custom = geometry.get('tubing', {}).get(role)
    if custom:
        sections = custom['sections']
        stations = [(s['s_mm'], s['origin_mm'], custom_radius(s['section'])) for s in sections]
        vertices = [add(s['origin_mm'], add(scale(s['axis_u'], u), scale(s['axis_v'], v)))
                    for s in sections for u, v in s['section']['outer']]
        return bounded_tube(prism, stations, vertices)
    if role == 'seat_tube':
        path = seat_segments(geometry['seat_curve'])
        if geometry['seat_curve']['radius'] is not None:
            length = path[-1]['s1_mm']
            count = math.ceil(length / 8)
            return bounded_tube(prism, [(s, _at(path, s)[0], radius)
                                       for s in (length * i / count for i in range(count + 1))])
        start, end = points['bb'], points['seat_top']
    elif role == 'head_tube':
        start, end = points['head_bottom'], points['head_top']
    else:
        tube = geometry['tubes'][role]
        start, end = tube['start'], tube['end']
    return cylinder(prism, start, end, radius)


def polygon_area(outline):
    return abs(sum(side(b, outline[0], a) for a, b in edges(outline))) / 2


def resolve_bag(bag, geometry, spec, accessories):
    points = geometry['points']
    reference = [[points[name][0], points[name][2]] for name in
                 ('bb', 'down_head_joint', 'top_head_joint', 'seat_top')]
    auto = bag.outline_mm is None
    if auto and (not spec.has_top_tube or not spec.has_down_tube):
        raise ValueError('An open frame requires a custom frame bag outline.')
    hosts = {}
    if spec.has_down_tube:
        hosts['down_tube'] = geometry['tubes']['down_tube']['stock']['od'] / 2
    hosts['head_tube'] = max(spec.head_diameters) / 2
    if spec.has_top_tube:
        hosts['top_tube'] = geometry['tubes']['top_tube']['stock']['od'] / 2
    hosts['seat_tube'] = spec.seat_od / 2
    outline = reference
    if auto:
        for (role, radius), (a, b) in zip(hosts.items(), edges(reference)):
            custom = geometry.get('tubing', {}).get(role)
            bound = max(custom_radius(s['section']) for s in custom['sections']) if custom else radius
            outline = clip(outline, a, b, bound + bag.gap_mm)
        if len(outline) < 3 or not convex(outline):
            raise ValueError('The requested inset leaves no frame bag outline.')
    else:
        outline = bag.outline_mm
    available_side_area = polygon_area(outline) if auto else None
    if bag.area_percent is not None and bag.area_percent < 100:
        center_x = sum(x for x, _ in outline) / len(outline)
        center_z = sum(z for _, z in outline) / len(outline)
        factor = math.sqrt(bag.area_percent / 100)
        outline = [[center_x + (x - center_x) * factor, center_z + (z - center_z) * factor]
                   for x, z in outline]
        if not convex(outline):
            raise ValueError('The requested inset leaves no frame bag outline.')
    side_area = polygon_area(outline)
    outline = [[x + bag.offset_x_mm, z + bag.offset_z_mm] for x, z in outline]
    placement = 'inside_reference' if all(side(p, a, b) >= -EPSILON for p in outline for a, b in edges(reference)) else 'extends_beyond_reference'
    # The X/Z frame coordinates form a right-handed basis with -Y as extrusion axis.
    prism = {'id': 'frame_bag', 'kind': 'extruded_outline', 'origin_mm': [0, bag.width_mm / 2, 0],
             'x_axis': [1, 0, 0], 'y_axis': [0, 0, 1], 'z_axis': [0, -1, 0],
             'outline_mm': outline, 'height_mm': bag.width_mm}
    clearance = {role: tube_clearance(prism, role, radius, geometry) for role, radius in hosts.items()}
    for tube in geometry.get('extra_tubes', []):
        clearance[f'extra_tube_{tube["id"]}'] = cylinder(prism, tube['start'], tube['end'], tube['diameter_mm'] / 2)
    for body in (accessories or {}).get('primitives', []):
        if body['kind'] == 'cylinder' and body['id'].endswith('_bottle'):
            clearance[body['id']] = cylinder(prism, body['start_mm'], body['end_mm'], body['diameter_mm'] / 2)
    return {'outline_basis': 'generated' if auto else 'custom', 'placement': placement,
            'side_area_mm2': side_area, 'available_side_area_mm2': available_side_area,
            'generated_side_area_percent': 100 * side_area / available_side_area if auto else None,
            'clearance': clearance, 'primitives': [prism]}


def box_prism(identifier, base, axes, dimensions):
    x, y, z = axes
    length, width, height = dimensions
    body = {'id': identifier, 'kind': 'oriented_box', 'center_mm': add(base, scale(z, height / 2)),
            'x_axis': x, 'y_axis': y, 'z_axis': z, 'dimensions_mm': dimensions}
    a, b = length / 2, width / 2
    prism = {**body, 'origin_mm': base, 'outline_mm': [[-a, -b], [a, -b], [a, b], [-a, b]], 'height_mm': height}
    return body, prism


def deck_axes(rack):
    if not rack:
        raise ValueError('Rack cargo requires a configured rear rack.')
    deck = rack['primitives'][0]
    return deck, [deck[f'{axis}_axis'] for axis in 'xyz']


def resolve_load(load, rack, wheel, fenders):
    deck, axes = deck_axes(rack)
    x, y, z = axes
    length, width, thickness = deck['dimensions_mm']
    base = add(add(add(deck['center_mm'], scale(x, load.offset_mm)), scale(y, load.lateral_mm)), scale(z, thickness / 2))
    body, prism = box_prism('rack_load', base, axes, [load.length_mm, load.width_mm, load.height_mm])
    a, b = load.length_mm / 2, load.width_mm / 2
    def coverage(offset, half_load, deck_size):
        return max(0., min(deck_size / 2, offset + half_load) - max(-deck_size / 2, offset - half_load))
    fraction = coverage(load.offset_mm, a, length) * coverage(load.lateral_mm, b, width) / (4 * a * b)
    support = 'contained' if fraction >= 1 - EPSILON else 'overhang' if fraction > EPSILON else 'no_contact'
    return {'deck_coverage_fraction': fraction, 'support': support,
            'clearance': wheel_clearance(prism, wheel, fenders), 'primitives': [body]}


def wheel_clearance(prism, wheel, fenders):
    axle, tire = wheel['center_mm'], wheel['profiles']['tire']
    def tire_distance(p):
        dx, dy, dz = sub(p, axle)
        return signed_section_distance((dy, math.hypot(dx, dz)), tire)
    clearance = {'rear_tire': compact(prism_clearance(prism, tire_distance, .5), 'revolved_tire')}
    rear = (fenders or {}).get('sides', {}).get('rear')
    if rear:
        shell = rear['primitives'][0]
        start, sweep = map(math.radians, (shell['start_deg'], shell['sweep_deg']))
        clearance['rear_fender'] = compact(prism_clearance(prism, lambda p: fender_distance(
            p, shell['center_mm'], shell['profile_mm'], start, sweep), .5), 'fender_shell')
    return clearance


def box_distance(point, center, axes, dimensions):
    delta = sub(point, center)
    distances = [abs(dot(delta, axis)) - size / 2 for axis, size in zip(axes, dimensions)]
    return math.hypot(*(max(0., value) for value in distances)) + min(0., max(distances))


def shoe_sweep(drivetrain, side, body):
    shoe = next((p for p in (drivetrain or {}).get('primitives', []) if p['id'] == f'shoe_{side}'), None)
    if shoe is None:
        return {'status': 'not_evaluated', 'basis': 'missing_shoe'}
    mount = drivetrain['datums'][f'pedal_mount_{side}']
    origin = sub(shoe['origin_mm'], [mount[0], 0, mount[2]])
    radius = drivetrain['parameters']['crank_length_mm']
    sign = -1 if side == 'left' else 1
    center, dimensions = body['center_mm'], body['dimensions_mm']
    axes = [body[f'{axis}_axis'] for axis in 'xyz']

    def at(index, count):
        angle = math.tau * index / count
        pose = {**shoe, 'origin_mm': add(origin, [sign * radius * math.cos(angle), 0, sign * radius * math.sin(angle)])}
        return prism_clearance(pose, lambda p: box_distance(p, center, axes, dimensions), 1.5)

    count = 24
    samples = [at(i, count) for i in range(count)]
    while True:
        travel = radius * math.tau / count
        lower = math.inf
        for a, b in zip(samples, samples[1:] + samples[:1]):
            u, v = a['lower_mm'], b['lower_mm']
            lower = min(lower, max(u - travel, v - travel, (u + v - travel) / 2))
        witness, report = min(enumerate(samples), key=lambda pair: round(pair[1]['upper_mm'] * 1e8))
        upper = report['upper_mm']
        status = classify(lower, upper)
        if status != 'indeterminate' or count >= 96:
            return {'status': status, 'basis': 'fixed_shoe_full_crank', 'lower_mm': lower, 'upper_mm': upper,
                    'sample_count': count, 'witness_angle_deg': 360 * witness / count}
        samples = [item for i, sample in enumerate(samples) for item in (sample, at(2 * i + 1, 2 * count))]
        count *= 2


def resolve_pannier(pannier, side, rack, wheel, fenders, drivetrain, load):
    deck, axes = deck_axes(rack)
    x, y, z = axes
    _, width, thickness = deck['dimensions_mm']
    sign = 1 if side == 'left' else -1
    inner = width / 2 + pannier.rail_gap_mm
    top = add(add(add(deck['center_mm'], scale(x, pannier.offset_mm)),
                  scale(y, sign * (inner + pannier.width_mm / 2))),
              scale(z, thickness / 2 - pannier.drop_mm))
    body, prism = box_prism(f'pannier_{side}', sub(top, scale(z, pannier.height_mm)), axes,
                            [pannier.length_mm, pannier.width_mm, pannier.height_mm])
    clearance = wheel_clearance(prism, wheel, fenders)
    if load:
        box = load['primitives'][0]
        load_axes = [box[f'{axis}_axis'] for axis in 'xyz']
        clearance['rack_load'] = compact(prism_clearance(prism, lambda p: box_distance(
            p, box['center_mm'], load_axes, box['dimensions_mm']), .5), 'oriented_box')
    return {'side': side, 'mount_basis': 'platform_edge', 'inner_y_mm': deck['center_mm'][1] + sign * inner,
            'clearance': clearance, 'shoe_sweep': shoe_sweep(drivetrain, side, body), 'primitives': [body]}


def resolve_cargo(cargo, geometry, spec, accessories, rack, wheel, fenders, drivetrain):
    bag = resolve_bag(cargo.frame_bag, geometry, spec, accessories) if cargo.frame_bag else None
    load = resolve_load(cargo.rack_load, rack, wheel, fenders) if cargo.rack_load else None
    result = {'frame_bag': bag, 'rack_load': load}
    for side in ('left', 'right'):
        key = f'pannier_{side}'
        pannier = getattr(cargo, key)
        if pannier is not None:
            result[key] = resolve_pannier(pannier, side, rack, wheel, fenders, drivetrain, load)
    return {**result, 'primitives': [p for value in result.values() if value for p in value['primitives']]}
