"""Ground tangency and first crank/pedal contact for a rigid roll."""
import math
from itertools import combinations, product

LIMIT_DEG = 80
MAX_T = math.tan(math.radians(LIMIT_DEG))
EPSILON = 1e-9


def support(lines, t):
    return max(lines, key=lambda line: line[0] + line[1] * t)


def line_crossings(lines):
    for (a, b), (c, d) in combinations(lines, 2):
        if b != d:
            t = (c - a) / (b - d)
            if 0 < t < MAX_T:
                yield t


def bisect_crossing(start, end, value):
    """Find the first non-positive end of a monotone crossing bracket."""
    for _ in range(45):
        mid = (start + end) / 2
        if value(mid) > 0:
            start = mid
        else:
            end = mid
    return end


class Ground:
    def __init__(self, wheels, sign):
        self.rear = wheels['rear']['center_mm']
        front = wheels['front']['center_mm']
        dx, dz = front[0] - self.rear[0], front[2] - self.rear[2]
        self.length = math.hypot(dx, dz)
        self.axis = dx / self.length, dz / self.length
        self.sign = sign
        self.lines = {key: [(r, sign * y) for y, r in wheel['profiles']['tire']]
                      for key, wheel in wheels.items()}

    def tangency(self, t):
        rear = support(self.lines['rear'], t)
        front = support(self.lines['front'], t)
        return rear, (front[0] - rear[0]) / self.length, (front[1] - rear[1]) / self.length

    def point(self, vertex):
        x, y, z = vertex
        x, z = x - self.rear[0], z - self.rear[2]
        ax, az = self.axis
        return x * ax + z * az, z * ax - x * az, self.sign * y

    def normal_xz(self, k):
        ax, az = self.axis
        s = math.sqrt(1 - k * k)
        return ax * k - az * s, az * k + ax * s

    def intervals(self):
        cuts = sorted({0., MAX_T, *line_crossings(self.lines['rear']), *line_crossings(self.lines['front'])})
        for start, end in zip(cuts, cuts[1:]):
            rear, k0, k1 = self.tangency((start + end) / 2)
            if max(abs(k0 + k1 * start), abs(k0 + k1 * end)) >= 1:
                raise ValueError('Both tires cannot be tangent over the lean study range.')
            yield start, end, rear, k0, k1


def part_vertices(drivetrain, side, phase, upright_pitch):
    primitives = {p['id']: p for p in drivetrain['primitives'] if p['id'].startswith(('crank_', 'pedal_'))}
    delta = 0.
    if phase == 'lowest':
        x, _, z = primitives[f'crank_{side}']['x_axis']
        delta = -math.pi / 2 - upright_pitch - math.atan2(z, x)
    c, s = math.cos(delta), math.sin(delta)

    def rotate(vector):
        x, y, z = vector
        return [c * x - s * z, y, s * x + c * z]

    parts = {}
    for key in ('crank_left', 'crank_right', 'pedal_left', 'pedal_right'):
        p = primitives[key]
        center = rotate(p['center_mm'])
        axes = [p[f'{a}_axis'] for a in 'xyz']
        if key.startswith('crank'):
            axes = [rotate(axis) for axis in axes]
        parts[key] = [[center[i] + sum(d * axis[i] * half / 2
                                     for d, axis, half in zip(directions, axes, p['dimensions_mm']))
                       for i in range(3)] for directions in product((-1, 1), repeat=3)]
    return parts


def first_contact(ground, parts):
    if not parts:
        return None
    points = [(key, ground.point(v)) for key, vertices in parts.items() for v in vertices]
    for start, end, (r, slope), k0, k1 in ground.intervals():
        first = None
        for key, (u, v, y) in points:
            a, b = r + u * k0, slope + u * k1 - y

            def height(t):
                k = k0 + k1 * t
                return a + b * t + v * math.sqrt(1 - k * k)

            if height(start) <= EPSILON:
                crossing = start
            else:
                # Positive v gives a concave height, so the endpoint suffices.
                # Negative v gives a convex height with a possible interior minimum.
                candidate = end
                if v < 0 and k1 != 0:
                    def negative_derivative(t):
                        k = k0 + k1 * t
                        return v * k * k1 / math.sqrt(1 - k * k) - b

                    if negative_derivative(start) <= 0:
                        continue
                    if negative_derivative(end) < 0:
                        candidate = bisect_crossing(start, end, negative_derivative)
                if height(candidate) > EPSILON:
                    continue
                crossing = bisect_crossing(start, candidate, lambda t: height(t) - EPSILON)
            if first is None or crossing < first[0] - EPSILON:
                first = crossing, key
        if first is not None:
            return {'angle_deg': math.degrees(math.atan(first[0])), 'part': first[1]}
    return None


def analyze(solved, side, angle, phase):
    wheels = solved['wheels']
    ground = Ground(wheels, 1 if side == 'left' else -1)
    t = math.tan(math.radians(angle))
    (r, slope), k0, k1 = ground.tangency(t)
    k = k0 + k1 * t
    if abs(k) >= 1:
        raise ValueError('Both tires cannot be tangent at this lean angle.')
    nx, nz = ground.normal_xz(k)
    c = 1 / math.hypot(1, t)
    s = ground.sign * t * c
    offset = c * (r + slope * t)

    def project(y, z):
        return [c * y + s * z, c * z - s * y + offset]

    def view(point):
        x, y, z = point
        return project(y, nx * (x - ground.rear[0]) + nz * (z - ground.rear[2]))

    tires = {}
    for key, wheel in wheels.items():
        center = wheel['center_mm']
        z = nx * (center[0] - ground.rear[0]) + nz * (center[2] - ground.rear[2])
        tires[key] = [project(y, z - radial) for y, radial in wheel['profiles']['tire']]
    parts = {}
    if solved['drivetrain'] is not None:
        parts = part_vertices(solved['drivetrain'], side, phase, math.radians(solved['ground']['pitch_deg']))
    pose = {key: [view(vertex) for vertex in vertices] for key, vertices in parts.items()}
    bb = view([0, 0, 0])
    return {'side': side, 'phase': phase, 'angle_deg': angle, 'limit_deg': LIMIT_DEG,
            'pitch_deg': math.degrees(math.atan2(nx, nz)), 'bb_height_mm': bb[1], 'bb_point_yz_mm': bb,
            'tire_sections_yz_mm': tires, 'part_vertices_yz_mm': pose,
            'part_clearances_mm': {key: min(v[1] for v in vertices) for key, vertices in pose.items()},
            'has_drivetrain': bool(parts), 'first_contact': first_contact(ground, parts)}
