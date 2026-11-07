"""Parametric pulley pose and a tangent chain study on the selected gear."""
import math
from pydantic import Field, StrictInt, field_validator

from .models import StrictModel


class RearDerailleurSpec(StrictModel):
    pitch_gap_mm: float = Field(default=8, ge=0, le=80)
    guide_angle_deg: float = Field(default=20, ge=-60, le=80)
    cage_length_mm: float = Field(default=75, ge=25, le=200)
    cage_angle_deg: float = Field(default=35, ge=-75, le=85)
    guide_teeth: StrictInt = Field(default=11, ge=8, le=30)
    tension_teeth: StrictInt = Field(default=11, ge=8, le=30)

    @field_validator('*', mode='before')
    @classmethod
    def no_boolean_numbers(cls, value):
        if isinstance(value, bool):
            raise ValueError('Derailleur dimensions must not be boolean')
        return value


def _span(a, ra, b, rb):
    """Tangent endpoints, with signed radii encoding direction of wrap."""
    dx, dz = b[0] - a[0], b[2] - a[2]
    distance = math.hypot(dx, dz)
    fraction = (ra - rb) / distance
    normal = math.sqrt(1 - fraction * fraction)
    nx = (fraction * dx + normal * dz) / distance
    nz = (fraction * dz - normal * dx) / distance
    return ([a[0] + ra * nx, a[1], a[2] + ra * nz],
            [b[0] + rb * nx, b[1], b[2] + rb * nz])


def _span_hits_circle(a, b, center, radius):
    dx, dz = b[0] - a[0], b[2] - a[2]
    x, z = center[0] - a[0], center[2] - a[2]
    fraction = max(0, min(1, (x * dx + z * dz) / (dx * dx + dz * dz)))
    return math.hypot(x - fraction * dx, z - fraction * dz) <= radius + 1e-8


def _chain_route(centers, radii):
    for i, a in enumerate(centers):
        for j in range(i + 1, len(centers)):
            b = centers[j]
            if math.hypot(a[0] - b[0], a[2] - b[2]) <= radii[i] + radii[j] + 1e-8:
                return {'status': 'overlapping_pitch_circles', 'length_mm': None, 'points_mm': []}

    winding = (1, 1, -1, 1)
    spans = [_span(centers[i], radii[i] * winding[i], centers[j], radii[j] * winding[j])
             for i, j in ((0, 1), (1, 2), (2, 3), (3, 0))]
    for i, (a, b) in enumerate(spans):
        if any(_span_hits_circle(a, b, center, radii[j])
               for j, center in enumerate(centers) if j not in (i, (i + 1) % 4)):
            return {'status': 'obstructed_projection', 'length_mm': None, 'points_mm': []}
    length = sum(math.dist(a, b) for a, b in spans)
    points = [spans[-1][1]]
    for i, (center, radius, sign) in enumerate(zip(centers, radii, winding)):
        incoming, outgoing = spans[i - 1][1], spans[i][0]
        start = math.atan2(incoming[2] - center[2], incoming[0] - center[0])
        end = math.atan2(outgoing[2] - center[2], outgoing[0] - center[0])
        sweep = sign * ((sign * (end - start)) % math.tau)
        if min(abs(sweep), math.tau - abs(sweep)) < 1e-10:
            sweep = 0
        length += radius * abs(sweep)
        steps = max(1, math.ceil(abs(sweep) / (math.pi / 12) - 1e-10))
        for step in range(1, steps):
            angle = start + sweep * step / steps
            points.append([center[0] + radius * math.cos(angle), center[1],
                           center[2] + radius * math.sin(angle)])
        points.extend(spans[i])
    return {'status': 'resolved', 'length_mm': length, 'points_mm': points}


def resolve_rear_derailleur(spec, ring, cog, ring_radius, cog_radius, pitch_radius):
    guide_r, tension_r = pitch_radius(spec.guide_teeth), pitch_radius(spec.tension_teeth)
    guide_angle = math.radians(spec.guide_angle_deg)
    cage_angle = math.radians(spec.cage_angle_deg)
    distance = cog_radius + guide_r + spec.pitch_gap_mm
    guide = [cog[0] - distance * math.sin(guide_angle), cog[1],
             cog[2] - distance * math.cos(guide_angle)]
    axis = [math.sin(cage_angle), 0, -math.cos(cage_angle)]
    tension = [origin + direction * spec.cage_length_mm for origin, direction in zip(guide, axis)]
    pulleys = [
        {'id': 'derailleur_' + name, 'kind': 'annulus', 'center_mm': center,
         'axis': [0, 1, 0], 'outer_radius_mm': radius, 'inner_radius_mm': .4 * radius,
         'thickness_mm': 6}
        for name, center, radius in (('guide', guide, guide_r), ('tension', tension, tension_r))
    ]
    cage = {'id': 'derailleur_cage', 'kind': 'oriented_box',
            'center_mm': [(guide[0] + tension[0]) / 2, guide[1] - 4.5, (guide[2] + tension[2]) / 2],
            'x_axis': axis, 'y_axis': [0, 1, 0], 'z_axis': [-axis[2], 0, axis[0]],
            'dimensions_mm': [spec.cage_length_mm + 12, 3, 14]}
    return {
        'guide_center_mm': guide,
        'tension_center_mm': tension,
        'pitch_gap_mm': spec.pitch_gap_mm,
        'cage_length_mm': spec.cage_length_mm,
        'route': _chain_route([ring, cog, guide, tension], [ring_radius, cog_radius, guide_r, tension_r]),
    }, [cage, *pulleys]
