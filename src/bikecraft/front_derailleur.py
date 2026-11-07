"""Front derailleur cage and seat-tube mounting envelopes."""
import math
from typing import Literal

from pydantic import Field, StrictBool, field_validator

from .geometry import add, norm, scale, sub, unit
from .models import StrictModel


class FrontDerailleurSpec(StrictModel):
    mount_family: Literal['braze_on', 'clamp', 'direct'] = 'braze_on'
    mount_height_mm: float = Field(default=105, ge=25, le=300)
    direct_spacing_mm: float = Field(default=22, ge=12, le=50)
    show_cage: StrictBool = True
    swing: Literal['radial_and_lateral', 'lateral'] = 'radial_and_lateral'
    pitch_gap_mm: float = Field(default=4, ge=0, le=40)
    cage_length_mm: float = Field(default=65, ge=25, le=120)
    cage_width_mm: float = Field(default=12, ge=5, le=35)
    cage_angle_deg: float = Field(default=20, ge=-15, le=60)
    cage_yaw_deg: float = Field(default=0, ge=-20, le=20)

    @field_validator('mount_height_mm', 'direct_spacing_mm', 'pitch_gap_mm',
                     'cage_length_mm', 'cage_width_mm', 'cage_angle_deg', 'cage_yaw_deg',
                     mode='before')
    @classmethod
    def no_boolean_numbers(cls, value):
        if isinstance(value, bool):
            raise ValueError('Front derailleur dimensions must not be boolean')
        return value


def _seat_samples(geometry, seat_od):
    custom = geometry.get('tubing', {}).get('seat_tube')
    if not custom:
        return [(origin, seat_od / 2, True) for origin in geometry['seat_curve']['samples']]
    return [
        (item['origin_mm'],
         item['section']['width_mm'] / 2 if item['section']['kind'] == 'round' else
         max(-(u * item['axis_u'][1] + v * item['axis_v'][1]) for u, v in item['section']['outer']),
         item['section']['kind'] == 'round')
        for item in custom['sections']
    ]


def _at_height(samples, height):
    matches = []
    for a, b in zip(samples, samples[1:]):
        if min(a[0][2], b[0][2]) <= height < max(a[0][2], b[0][2]):
            delta = sub(b[0], a[0])
            fraction = (height - a[0][2]) / delta[2]
            matches.append((add(a[0], scale(delta, fraction)), unit(delta),
                            a[1] + fraction * (b[1] - a[1]), a[2] and b[2]))
    return matches[0] if len(matches) == 1 else None


def _box(identifier, center, axes, dimensions):
    return {'id': 'front_derailleur_' + identifier, 'kind': 'oriented_box',
            'center_mm': center, 'x_axis': axes[0], 'y_axis': axes[1], 'z_axis': axes[2],
            'dimensions_mm': dimensions}


def _mount(spec, samples):
    height = spec.mount_height_mm
    anchor = _at_height(samples, height)
    result = {'status': 'outside_seat_tube', 'center_mm': None, 'clamp_diameter_mm': None}
    if anchor is None:
        return result, []
    origin, axis, radius, round_tube = anchor
    result.update(status='resolved', center_mm=origin)
    if spec.mount_family == 'clamp':
        # Sample the whole 12 mm collar footprint, including any tube-section breaks.
        lo, hi = height - 6 * abs(axis[2]), height + 6 * abs(axis[2])
        bounds = [_at_height(samples, h) for h in (lo, hi)]
        if any(point is None for point in bounds):
            result['status'] = 'outside_seat_tube'
            return result, []
        stations = [(p, r, circle) for p, r, circle in samples if lo < p[2] < hi]
        stations.extend((p, r, circle) for p, _, r, circle in bounds)
        if not round_tube or any(not circle or abs(r - radius) > .01
                                or norm(sub(p, add(origin, scale(axis, (p[2] - height) / axis[2])))) > .02
                                for p, r, circle in stations):
            result['status'] = 'clamp_requires_straight_round_tube'
            return result, []
        result['clamp_diameter_mm'] = 2 * radius
        return result, [{'id': 'front_derailleur_clamp', 'kind': 'annulus', 'center_mm': origin,
                         'axis': axis, 'outer_radius_mm': radius + 3, 'inner_radius_mm': radius,
                         'thickness_mm': 12}]

    heights = [height] if spec.mount_family == 'braze_on' else [
        height - spec.direct_spacing_mm / 2, height + spec.direct_spacing_mm / 2]
    contacts = [_at_height(samples, z) for z in heights]
    if any(point is None for point in contacts):
        result['status'] = 'outside_seat_tube'
        return result, []
    dimensions = [16, 4, 36] if spec.mount_family == 'braze_on' else [14, 6, 10]
    pads = []
    for index, (point, tangent, half_width, _) in enumerate(contacts):
        x = [tangent[2], 0, -tangent[0]]
        center = add(point, [0, -half_width - dimensions[1] / 2, 0])
        pads.append(_box(f'{spec.mount_family}_{index}', center, [x, [0, 1, 0], tangent], dimensions))
    return result, pads


def resolve_front_derailleur(spec, geometry, seat_od, chainrings, selected, pitch_radius):
    mount, primitives = _mount(spec, _seat_samples(geometry, seat_od))
    largest = max(range(len(chainrings)), key=lambda i: chainrings[i].teeth)
    result = {'mount': mount, 'largest_chainring_index': largest, 'active_chainring_index': selected,
              'cage_status': 'hidden', 'cage_center_mm': None, 'active_pitch_gap_mm': None}
    if not spec.show_cage:
        return result, primitives
    if len(chainrings) < 2:
        result['cage_status'] = 'requires_multiple_chainrings'
        return result, primitives
    active = chainrings[selected]
    active_radius = pitch_radius(active.teeth)
    base_radius = active_radius if spec.swing == 'radial_and_lateral' else pitch_radius(chainrings[largest].teeth)
    angle, yaw = math.radians(spec.cage_angle_deg), math.radians(spec.cage_yaw_deg)
    forward = [math.cos(angle), 0, math.sin(angle)]
    lateral = [0, 1, 0]
    radial = [-math.sin(angle), 0, math.cos(angle)]
    axes = [add(scale(forward, math.cos(yaw)), scale(lateral, math.sin(yaw))),
            add(scale(lateral, math.cos(yaw)), scale(forward, -math.sin(yaw))), radial]
    # Two plates with a 14 mm radial height, joined by a short bridge.
    center = add(scale(radial, base_radius + spec.pitch_gap_mm + 7), [0, -active.chainline_mm, 0])
    for name, sign in [('inner', 1), ('outer', -1)]:
        plate = add(center, scale(axes[1], sign * (spec.cage_width_mm / 2 + .75)))
        primitives.append(_box(name, plate, axes, [spec.cage_length_mm, 1.5, 14]))
    primitives.append(_box('bridge', add(center, scale(radial, 6.25)), axes, [10, spec.cage_width_mm, 1.5]))
    result.update(cage_status='resolved', cage_center_mm=center,
                  active_pitch_gap_mm=base_radius - active_radius + spec.pitch_gap_mm)
    return result, primitives
