"""Study-envelope distances for a rigid fork and the down tube."""
import math

from .geometry import add, cross, norm, scale, sub
from .steering import EPSILON, classify, dot, prism_clearance, prism_vertices


def elliptical_prism(start, end, u, v, a, b):
    axis = sub(end, start)
    length = norm(axis)
    return {
        'origin_mm': start, 'x_axis': u, 'y_axis': v, 'z_axis': scale(axis, 1/length), 'height_mm': length,
        'outline_mm': [[a*math.cos(i*math.tau/24), b*math.sin(i*math.tau/24)] for i in range(24)],
    }


def capsule_distance(start, end, radius):
    delta = sub(end, start)
    length_squared = dot(delta, delta)

    def distance(point):
        offset = sub(point, start)
        station = max(0, min(1, dot(offset, delta) / length_squared)) if length_squared > 0 else 0
        return norm(sub(offset, scale(delta, station))) - radius

    return distance


def box_distance(point, center, axes, dimensions):
    delta = sub(point, center)
    distances = [abs(dot(delta, axis)) - size / 2 for axis, size in zip(axes, dimensions)]
    return math.hypot(*(max(0., value) for value in distances)) + min(0., max(distances))


def cylinder_distance(point, start, axis, length, radius):
    v = sub(point, start)
    longitudinal = dot(v, axis)
    radial = norm(sub(v, scale(axis, longitudinal))) - radius
    cap = max(-longitudinal, longitudinal-length)
    return math.hypot(max(radial, 0), max(cap, 0)) + min(max(radial, cap), 0)


def bounded_prism(prism, distance, tolerance, radius):
    result = prism_clearance(prism, distance, tolerance)
    error = radius*(1-math.cos(math.pi/24))
    lower, upper = result['lower_mm']-error, result['upper_mm']
    return {**result, 'lower_mm': lower, 'status': classify(lower, upper),
            'within_tolerance': upper-lower <= tolerance+2*EPSILON}


class FixedTube:
    def __init__(self, geometry, tube_id):
        custom = geometry.get('tubing', {}).get(tube_id)
        self.prism = None
        if custom is None:
            tube = geometry['tubes'][tube_id]
            start, end = tube['start'], tube['end']
            tangent = scale(sub(end, start), 1/norm(sub(end, start)))
            self.set_prism(start, end, [0,1,0], cross(tangent, [0,1,0]),
                           tube['stock']['od']/2, tube['stock']['od']/2)
            return
        sections = custom['sections']
        segments = custom['path']['segments']
        first, last = sections[0], sections[-1]
        profile = first['section']
        if len(segments) == 1 and segments[0]['kind'] == 'line' and profile['kind'] in ('round', 'oval') and all(
                all(s['section'][key] == profile[key] for key in ('width_mm', 'height_mm'))
                for s in sections):
            self.set_prism(first['origin_mm'], last['origin_mm'], first['axis_u'], first['axis_v'],
                           profile['width_mm']/2, profile['height_mm']/2)
            return

        self.basis = 'bounded_profile_envelope'
        self.vertices = [add(s['origin_mm'], add(scale(s['axis_u'], u), scale(s['axis_v'], v)))
                         for s in sections for u,v in s['section']['outer']]
        self.witnesses = self.vertices + [s['origin_mm'] for s in sections]
        curvature = max((1/p['radius_mm'] for p in segments if p['kind'] == 'arc'), default=0)
        self.spans = []
        for a,b in zip(sections, sections[1:]):
            length = b['s_mm'] - a['s_mm']
            width, height = [max(a['section'][key], b['section'][key])/2 for key in ('width_mm','height_mm')]
            profile_radius = max(width,height) if profile['kind'] in ('round','oval') else math.hypot(width,height)
            radius = profile_radius + curvature*length**2/8
            start, end = a['origin_mm'], b['origin_mm']
            n = max(1, math.ceil(norm(sub(end,start))/8))
            grid = [add(start, scale(sub(end,start), i/n)) for i in range(n+1)]
            self.spans.append((grid, norm(sub(end,start))/n, radius))

    @classmethod
    def frame(cls, geometry, head_diameters):
        tubes = {role: cls(geometry, role) for role in ('top_tube', 'down_tube')
                 if geometry['tubes'].get(role) is not None}
        tubes['head_tube'] = cls.head(geometry, *head_diameters)
        return tubes

    @classmethod
    def seat(cls, geometry, diameter):
        if geometry.get('tubing', {}).get('seat_tube'):
            return cls(geometry, 'seat_tube')
        if geometry['seat_curve']['radius'] is not None:
            return None
        tube = cls.__new__(cls)
        start, end = geometry['points']['bb'], geometry['points']['seat_top']
        axis = scale(sub(end,start),1/norm(sub(end,start)))
        lateral = [0,1,0]
        tube.set_prism(start,end,lateral,cross(axis,lateral),diameter/2,diameter/2)
        return tube

    @classmethod
    def head(cls, geometry, lower_od, upper_od):
        tube = cls.__new__(cls)
        start, end = geometry['points']['head_bottom'], geometry['points']['head_top']
        delta = sub(end, start)
        length = norm(delta)
        axis = scale(delta, 1 / length)
        u, v = [0, 1, 0], cross(axis, [0, 1, 0])
        lower, upper = lower_od / 2, upper_od / 2
        if lower == upper:
            tube.set_prism(start, end, u, v, lower, lower)
            return tube
        tube.prism = None
        tube.basis = 'bounded_profile_envelope'
        n = max(1, math.ceil(length / 8))
        centers = [add(start, scale(delta, i / n)) for i in range(n + 1)]
        radii = [lower + i / n * (upper - lower) for i in range(n + 1)]
        tube.vertices = [add(center, add(scale(u, radius * math.cos(i * math.tau / 24)),
                                                scale(v, radius * math.sin(i * math.tau / 24))))
                         for center, radius in zip(centers, radii) for i in range(24)]
        tube.witnesses = tube.vertices + centers
        tube.spans = [([centers[i-1], centers[i]], length / n, max(radii[i-1], radii[i]))
                      for i in range(1, n + 1)]
        return tube

    def set_prism(self, start, end, u, v, a, b):
        self.prism = elliptical_prism(start, end, u, v, a, b)
        self.radius = max(a,b)
        self.vertices = prism_vertices(self.prism)
        self.basis = 'straight_ellipse'

    def motion_radius(self, origin, axis):
        def perpendicular(point):
            return norm(cross(sub(point, origin), axis))
        if self.prism:
            return max(perpendicular(self.prism['origin_mm']),
                       perpendicular(add(self.prism['origin_mm'], scale(self.prism['z_axis'], self.prism['height_mm'])))) + self.radius
        return max(max(perpendicular(grid[0]), perpendicular(grid[-1]))+r for grid, _, r in self.spans)

    def clearance(self, distance, tolerance):
        if self.prism:
            return bounded_prism(self.prism, distance, tolerance, self.radius)
        witness = min(self.witnesses, key=lambda p: round(distance(p),8))
        upper = distance(witness) + EPSILON
        lower = math.inf
        for grid, length, radius in self.spans:
            values = [distance(p) for p in grid]
            bound = min(max(a-length,b-length,(a+b-length)/2) for a,b in zip(values, values[1:]))
            lower = min(lower, bound-radius-EPSILON)
        return {'lower_mm': lower, 'upper_mm': upper, 'status': classify(lower, upper),
                'witness_mm': witness, 'within_tolerance': upper-lower <= tolerance+2*EPSILON}


class FrontClearances:
    def __init__(self, solved, origin, axis):
        if 'down_tube' not in solved['geometry']['tubes']:
            raise ValueError('Down tube clearance study requires a present down tube')
        self.tube = FixedTube(solved['geometry'], 'down_tube')
        self.crown = next((p for p in (solved['front_end'] or {}).get('primitives', [])
                           if p['id'] == 'fork_crown'), None)
        radius = self.tube.motion_radius(origin, axis)
        self.radii = {'tire_to_down_tube': radius}
        if self.crown:
            self.radii['crown_to_down_tube'] = radius
            start, end = self.crown['start_mm'], self.crown['end_mm']
            self.crown_length = norm(sub(end,start))
            self.crown_axis = scale(sub(end,start), 1/self.crown_length)
            self.crown_radius = self.crown['diameter_mm']/2
            u = [1,0,0]
            self.crown_prism = elliptical_prism(start, end, u, cross(self.crown_axis,u),
                                                self.crown_radius, self.crown_radius)

    def at(self, tire_distance, inverse, tolerance):
        result = {'tire_to_down_tube': self.tube.clearance(tire_distance,tolerance)}
        if self.crown:
            result['crown_to_down_tube'] = self.tube.clearance(
                lambda p: cylinder_distance(inverse(p), self.crown['start_mm'], self.crown_axis,
                                            self.crown_length, self.crown_radius), tolerance)
        return result

    def scene(self, rotate, tire_distance, tolerance):
        vertices = {'down_tube': self.tube.vertices}
        extra = {}
        if self.crown:
            vertices['crown'] = [rotate(p) for p in prism_vertices(self.crown_prism)]
            extra['crown_to_tire'] = bounded_prism(self.crown_prism, tire_distance, tolerance, self.crown_radius)
            extra['crown_to_tire']['witness_mm'] = rotate(extra['crown_to_tire']['witness_mm'])
        return vertices, extra
