"""Tube-mounted frame pump with clearance bounds over its full axial stroke."""
import math
from typing import Literal

from pydantic import Field, StrictBool, model_validator

from .accessories import section_radius, tube_path
from .front_clearance import cylinder_distance
from .geometry import add, cross, norm, scale, sub
from .models import StrictModel
from .steering import classify, dot
from .tubing import _at, sample_section

LEFT = [0, 1, 0]
EPSILON = 1e-7


class FramePump(StrictModel):
    tube: Literal['top_tube', 'down_tube', 'seat_tube'] = 'top_tube'
    reference: Literal['start', 'end'] = 'start'
    distance_mm: float = Field(default=40, ge=0, le=1000, strict=True)
    clock_deg: float = Field(default=-90, ge=-180, le=180, strict=True)
    offset_mm: float = Field(default=6, ge=-20, le=80, strict=True)
    tilt_deg: float = Field(default=0, ge=-30, le=30, strict=True)
    head_at_anchor: StrictBool = True
    head_roll_deg: float = Field(default=0, ge=-180, le=180, strict=True)
    extended_length_mm: float = Field(default=390, ge=100, le=650, strict=True)
    travel_mm: float = Field(default=30, ge=0, le=80, strict=True)
    compression_mm: float = Field(default=10, ge=0, le=80, strict=True)
    barrel_diameter_mm: float = Field(default=26, ge=16, le=48, strict=True)

    @model_validator(mode='after')
    def valid_stroke(self):
        if self.compression_mm > self.travel_mm or self.extended_length_mm - self.travel_mm < 80:
            raise ValueError('Pump compression must fit its travel and leave at least 80 mm of length.')
        return self


def tube_samples(geometry, tube, path, radius, stock):
    length = path[-1]['s1_mm']
    n = max(1, math.ceil(length / 4))
    if stock is not None:
        sections = geometry['tubing'][tube]['sections']
        bound = max(max(s['section']['width_mm'], s['section']['height_mm']) / 2
                    if s['section']['kind'] in ('round', 'oval')
                    else math.hypot(s['section']['width_mm'], s['section']['height_mm']) / 2
                    for s in sections)
        end = geometry['points']['seat_top'] if tube == 'seat_tube' else geometry['tubes'][tube]['end']
    else:
        bound = radius
        end = None

    def sample(s):
        if stock is None:
            origin, tangent = _at(path, s)
            return origin, tangent, None
        row = sample_section(stock, path[0]['start_mm'], end, s)
        return row['origin_mm'], row['tangent'], row

    return sample, [sample(i * length / n) for i in range(n + 1)], bound, length / n


def parts(pump, length, minimum, radius, nozzle):
    barrel_end = 14 + .52 * minimum
    segments = [
        ('head', 0., 14., radius + 1., [0, 0, 0]),
        ('barrel', 14., barrel_end, radius, [0, 0, 0]),
        ('shaft', barrel_end, length - 18, .55 * radius, [0, 0, 0]),
        ('handle', length - 18, length, radius + 2, [0, 0, 0]),
        ('nozzle', 2., 10., 4., nozzle),
    ]
    if not pump.head_at_anchor:
        segments = [(name, length - end, length - start, r, shift)
                    for name, start, end, r, shift in segments]
    return segments


def clearance(segments, start, axis, samples, radius, bound, step):
    lower, upper = math.inf, math.inf
    for _, begin, end, diameter_radius, shift in segments:
        base = add(add(start, scale(axis, begin)), shift)
        length = end - begin
        previous = None
        for point, tangent, section in samples:
            value = cylinder_distance(point, base, axis, length, diameter_radius)
            if previous is not None:
                lower = min(lower, max(previous - step, value - step, (previous + value - step) / 2)
                            - bound - EPSILON)
            previous = value
            axial = min(length, max(0, dot(sub(point, base), axis)))
            toward = sub(add(base, scale(axis, axial)), point)
            normal = sub(toward, scale(tangent, dot(toward, tangent)))
            direction = scale(normal, 1 / norm(normal)) if norm(normal) > 1e-9 else LEFT
            outer = radius if section is None else section_radius(section, direction)
            witness = add(point, scale(direction, outer))
            upper = min(upper, value + EPSILON, cylinder_distance(witness, base, axis, length, diameter_radius) + EPSILON)
    return {'lower_mm': lower, 'upper_mm': upper, 'status': classify(lower, upper)}


def resolve_pump(pump, geometry, spec):
    path, tube_radius, stock = tube_path(geometry, spec, None, pump.tube)
    length = path[-1]['s1_mm']
    if pump.distance_mm > length:
        raise ValueError('Pump anchor lies beyond the end of the selected tube.')
    sign = 1 if pump.reference == 'start' else -1
    station = pump.distance_mm if sign == 1 else length - pump.distance_mm
    sample, samples, bound, step = tube_samples(geometry, pump.tube, path, tube_radius, stock)
    origin, tangent, section = sample(station)
    clock, tilt, roll = map(math.radians, (pump.clock_deg, pump.tilt_deg, pump.head_roll_deg))
    outward = add(scale(LEFT, math.cos(clock)), scale(cross(tangent, LEFT), math.sin(clock)))
    surface_radius = tube_radius if section is None else section_radius(section, outward)
    surface = add(origin, scale(outward, surface_radius))
    axis = add(scale(tangent, sign * math.cos(tilt)), scale(outward, math.sin(tilt)))
    barrel_radius = pump.barrel_diameter_mm / 2
    lift = max(barrel_radius + 2, .85 * barrel_radius + 4)
    start = add(surface, scale(outward, lift + pump.offset_mm))
    base = sub(outward, scale(axis, dot(outward, axis)))
    base = scale(base, 1 / norm(base))
    nozzle = scale(add(scale(base, math.cos(roll)), scale(cross(axis, base), math.sin(roll))), .85 * barrel_radius)
    minimum = pump.extended_length_mm - pump.travel_mm
    installed = pump.extended_length_mm - pump.compression_mm
    def at(length):
        return parts(pump, length, minimum, barrel_radius, nozzle)

    current, extended, shortest = at(installed), at(pump.extended_length_mm), at(minimum)
    sweep = [(name, min(a, c), max(b, d), r, shift)
             for (name, a, b, r, shift), (_, c, d, _, _) in zip(extended, shortest)]
    reports = {key: clearance(rows, start, axis, samples, tube_radius, bound, step)
               for key, rows in [('installed', current), ('extended', extended), ('travel', sweep)]}
    primitives = [{'id': name, 'kind': 'cylinder', 'start_mm': add(add(start, scale(axis, a)), shift),
                   'end_mm': add(add(start, scale(axis, b)), shift), 'diameter_mm': 2 * r}
                  for name, a, b, r, shift in current]
    return {'tube': pump.tube, 'tube_length_mm': length, 'station_mm': station,
            'surface_anchor_mm': surface, 'axis_mm': [start, add(start, scale(axis, installed))],
            'extended_length_mm': pump.extended_length_mm, 'installed_length_mm': installed,
            'minimum_length_mm': minimum, 'clearance': reports, 'primitives': primitives}
