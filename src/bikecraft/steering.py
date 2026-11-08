"""Rigid steering and bounded shoe-to-tire study geometry."""
import heapq
import math

from .geometry import add, cross, norm, scale, sub

NODE_LIMIT = 1600
EPSILON = 1e-7


def dot(a, b):
    return sum(x*y for x, y in zip(a, b))


def rotation(origin, axis, angle):
    sn, cs = math.sin(math.radians(angle)), math.cos(math.radians(angle))

    def rotate(point):
        v = sub(point, origin)
        return add(origin, add(add(scale(v, cs), scale(cross(axis, v), sn)),
                               scale(axis, dot(axis, v) * (1 - cs))))
    return rotate


def signed_section_distance(point, profile):
    """Exact point distance to a solid of revolution with a polygonal section."""
    x, y = point
    inside = False
    closest = math.inf
    for (ax, ay), (bx, by) in zip(profile, profile[1:] + profile[:1]):
        dx, dy = bx - ax, by - ay
        fraction = max(0, min(1, ((x-ax)*dx + (y-ay)*dy) / (dx*dx + dy*dy)))
        closest = min(closest, math.hypot(x-ax-fraction*dx, y-ay-fraction*dy))
        if (ay > y) != (by > y) and x < ax + (y-ay)*dx/dy:
            inside = not inside
    return -closest if inside else closest


def prism_point(shoe, u, v, h):
    return [o + u*x + v*y + h*z for o,x,y,z in zip(
        shoe['origin_mm'], shoe['x_axis'], shoe['y_axis'], shoe['z_axis'])]


def prism_vertices(shoe):
    return [prism_point(shoe, x, y, z)
            for x, y in shoe['outline_mm'] for z in (0, shoe['height_mm'])]


def classify(lower, upper):
    if lower > 0:
        return 'separated'
    if upper < 0:
        return 'overlap'
    return 'indeterminate'


def prism_clearance(shoe, distance, tolerance):
    outline = shoe['outline_mm']
    center = [sum(p[i] for p in outline)/len(outline) for i in (0, 1)]
    queue = []
    best = math.inf
    witness = None
    count = 0

    def insert(triangle, lo, hi):
        nonlocal best, count, witness
        u, v = [sum(p[i] for p in triangle)/3 for i in (0, 1)]
        point = prism_point(shoe, u, v, (lo+hi)/2)
        value = distance(point)
        if value < best - 1e-9:
            best, witness = value, point
        radius = math.hypot(max(math.hypot(u-x, v-y) for x, y in triangle), (hi-lo)/2)
        lower = math.floor((value-radius-EPSILON)*1e8) / 1e8
        heapq.heappush(queue, (lower, count, triangle, lo, hi))
        count += 1

    for a, b in zip(outline, outline[1:] + outline[:1]):
        insert((center, a, b), 0, shoe['height_mm'])
    while count + 2 <= NODE_LIMIT and best - queue[0][0] > tolerance:
        _, _, t, lo, hi = heapq.heappop(queue)
        edges = [math.hypot(t[i][0]-t[j][0], t[i][1]-t[j][1]) for i,j in ((0,1),(1,2),(2,0))]
        k = max(range(3), key=lambda i: round(edges[i], 8))
        if hi-lo >= edges[k]:
            mid = (lo+hi)/2
            insert(t, lo, mid)
            insert(t, mid, hi)
        else:
            a, b, c = t[k], t[(k+1)%3], t[(k+2)%3]
            mid = [(a[i]+b[i])/2 for i in (0,1)]
            insert((a, mid, c), lo, hi)
            insert((mid, b, c), lo, hi)
    lower, upper = queue[0][0], best + EPSILON
    return {'lower_mm': lower, 'upper_mm': upper, 'status': classify(lower, upper),
            'witness_mm': witness, 'within_tolerance': upper-lower <= tolerance+2*EPSILON}


def sample_sweep(limit, step, key, radii, at):
    n = math.ceil(limit/step)
    spacing = limit/n
    angles = [limit*i/n for i in range(-n, n+1)]
    rows = [{'angle_deg': a, key: at(a)} for a in angles] if radii else []
    metrics = {}
    for side, radius in radii.items():
        worst = min(rows, key=lambda r: round(r[key][side]['upper_mm'], 8))
        upper = worst[key][side]['upper_mm']
        samples = [row[key][side]['lower_mm'] for row in rows]
        drift = radius * math.radians(spacing)
        lower = min(max(a-drift, b-drift, (a+b-drift)/2)
                    for a, b in zip(samples, samples[1:]))
        metrics[side] = {'lower_mm': lower, 'upper_mm': upper, 'status': classify(lower, upper),
                         'worst_sample_deg': worst['angle_deg']}
    return {'step_deg': spacing, 'samples': rows, key: metrics}


def analyze(solved, angle, step, tolerance, analysis="toe"):
    geometry = solved['geometry']
    origin, axis = geometry['points']['head_top'], geometry['steering_axis']
    wheel = solved['wheels']['front']
    center, profile = wheel['center_mm'], wheel['profiles']['tire']
    front = None
    limit = 70
    key = 'feet'
    if analysis == 'front':
        from .front_clearance import FrontClearances
        front = FrontClearances(solved, origin, axis)
        limit, key = 110, 'front_clearances'
    shoes = {p['id'].removeprefix('shoe_'): p for p in (solved['drivetrain'] or {}).get('primitives', [])
             if front is None and p['kind'] == 'extruded_outline' and p['id'].startswith('shoe_')}
    vertices = {side: prism_vertices(shoe) for side, shoe in shoes.items()}
    radii = front.radii if front else {side: max(norm(cross(sub(p, origin), axis)) for p in points)
                                     for side, points in vertices.items()}

    def tire_distance(point):
        x,y,z = sub(point, center)
        return signed_section_distance((y,math.hypot(x,z)),profile)

    def at(deg):
        inverse = rotation(origin, axis, -deg)
        def distance(point):
            return tire_distance(inverse(point))
        if front:
            return front.at(distance, inverse, tolerance)
        return {side: prism_clearance(shoe, distance, tolerance) for side, shoe in shoes.items()}

    rotate = rotation(origin, axis, angle)
    tire = [rotate(add(center, [r*math.cos(i*math.tau/32), y, r*math.sin(i*math.tau/32)]))
            for y, r in profile for i in range(32)]
    selected = at(angle)
    sweep = None if step is None else sample_sweep(
        limit, step, key, radii, lambda a: selected if a == angle else at(a))

    extra = {}
    if front:
        solids, static = front.scene(rotate,tire_distance,tolerance)
        extra = {'front_vertices_mm': solids, 'front_clearances': {**selected, **static},
                 'down_tube_basis': front.tube.basis}
    front_end = solved['front_end'] or {}
    cylinders = [{**p, 'start_mm': rotate(p['start_mm']), 'end_mm': rotate(p['end_mm'])}
                 for p in front_end.get('primitives', [])]
    return {**extra,
        'axis_origin_mm': origin, 'axis': axis, 'angle_deg': angle, 'tolerance_mm': tolerance,
        'front_axle_mm': rotate(center), 'front_axis': sub(rotate(add(center, [0,1,0])), rotate(center)),
        'fork_crown_mm': rotate(geometry['points']['fork_crown']),
        'front_end_datums_mm': {key: rotate(p) for key, p in front_end.get('datums', {}).items()},
        'front_end_primitives': cylinders, 'rear_axle_mm': geometry['points']['rear_axle'],
        'tire_vertices_mm': tire, 'shoe_vertices_mm': vertices, 'feet': {} if front else selected, 'sweep': sweep,
    }
