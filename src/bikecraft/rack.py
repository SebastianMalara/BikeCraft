"""Rear rack geometry with separate axle, dropout and seatstay datums."""
import math
from typing import Literal

from pydantic import Field

from .front_clearance import bounded_prism, elliptical_prism
from .geometry import add, cross, norm, radial_axis, scale, sub, unit
from .models import StrictModel
from .steering import classify, dot, prism_clearance, signed_section_distance
from .tubing import _at

LEFT = [0, 1, 0]


class RearRack(StrictModel):
    deck_length_mm: float = Field(default=300, ge=120, le=500, strict=True)
    deck_width_mm: float = Field(default=125, ge=70, le=250, strict=True)
    deck_height_mm: float = Field(default=380, ge=90, le=650, strict=True)
    deck_offset_mm: float = Field(default=-55, ge=-300, le=200, strict=True)
    deck_pitch_deg: float = Field(default=0, ge=-30, le=30, strict=True)
    deck_thickness_mm: float = Field(default=6, ge=2, le=25, strict=True)
    upper_fraction: float = Field(default=.32, ge=.05, le=.95, strict=True)
    upper_outboard_mm: float = Field(default=5, ge=0, le=35, strict=True)
    lower_reference: Literal['dropout', 'axle'] = 'dropout'
    lower_radius_mm: float = Field(default=16, ge=0, le=70, strict=True)
    lower_angle_deg: float = Field(default=135, ge=-180, le=180, strict=True)
    lower_outboard_mm: float = Field(default=4, ge=0, le=35, strict=True)
    rod_diameter_mm: float = Field(default=10, ge=5, le=18, strict=True)


def upper_anchor(geometry, triangle, side, sign, fraction, offset):
    if triangle:
        stay = triangle['stays'][f'seat_{side}']
        origin, tangent = _at(stay['segments'], stay['length_mm'] * fraction)
        radius = stay['diameter_mm'] / 2
    else:
        stay = geometry['study_proxies']['seatstays'][side.title()]
        delta = sub(stay['end'], stay['start'])
        origin, tangent = add(stay['start'], scale(delta, fraction)), unit(delta)
        radius = stay['od'] / 2
    normal = unit(sub(LEFT, scale(tangent, dot(tangent, LEFT))))
    return add(origin, scale(normal, sign * (radius + offset)))


def fender_distance(point, center, profile, start, sweep):
    x, y, z = sub(point, center)
    radius = math.hypot(x, z)
    angle = math.atan2(z, x)
    delta = (angle - start) % math.tau
    section = signed_section_distance((y, radius), profile)
    if delta <= sweep and section >= 0:
        return section

    def cap(end):
        difference = angle - end
        planar = max(0, signed_section_distance((y, radius * math.cos(difference)), profile))
        return math.hypot(radius * math.sin(difference), planar)

    caps = min(cap(start), cap(start + sweep))
    return max(section, -caps) if delta <= sweep else caps


def report_clearance(prisms, target):
    parts = {}
    for identifier, prism, radius in prisms:
        row = bounded_prism(prism, target, .5, radius) if radius else prism_clearance(prism, target, .5)
        parts[identifier] = {key: row[key] for key in ('lower_mm', 'upper_mm', 'status')}
    lower = min(row['lower_mm'] for row in parts.values())
    upper = min(row['upper_mm'] for row in parts.values())
    return {'lower_mm': lower, 'upper_mm': upper, 'status': classify(lower, upper), 'parts': parts}


def resolve_rack(rack, geometry, wheel, fenders):
    axle = wheel['center_mm']
    triangle = geometry.get('rear_triangle')
    dropout = triangle['dropouts'] if triangle and rack.lower_reference == 'dropout' else None
    carrier = dropout['carrier_origin_mm'] if dropout else axle
    theta = math.radians(geometry['ground_pitch_deg'])
    forward, up = [math.cos(theta), 0, -math.sin(theta)], [math.sin(theta), 0, math.cos(theta)]
    center = add(add(axle, scale(forward, rack.deck_offset_mm)), scale(up, rack.deck_height_mm))
    angle = math.radians(rack.deck_pitch_deg) - theta
    rail = [math.cos(angle), 0, math.sin(angle)]
    normal = cross(rail, LEFT)
    half_l, half_w, half_t = (rack.deck_length_mm / 2, rack.deck_width_mm / 2, rack.deck_thickness_mm / 2)
    underside = sub(center, scale(normal, half_t))
    primitives = [{'id': 'deck', 'kind': 'oriented_box', 'center_mm': center,
                   'x_axis': rail, 'y_axis': LEFT, 'z_axis': normal,
                   'dimensions_mm': [rack.deck_length_mm, rack.deck_width_mm, rack.deck_thickness_mm]}]
    prisms = [('deck', {'origin_mm': underside, 'x_axis': rail, 'y_axis': LEFT, 'z_axis': normal,
                        'outline_mm': [[-half_l, -half_w], [half_l, -half_w], [half_l, half_w], [-half_l, half_w]],
                        'height_mm': rack.deck_thickness_mm}, 0.)]
    anchors = {}
    lower_angle = math.radians(rack.lower_angle_deg)
    lower_x = rack.lower_radius_mm * math.cos(lower_angle)
    lower_z = rack.lower_radius_mm * math.sin(lower_angle)
    plate_site = None
    if dropout:
        edge_margin = min(dropout['plate_length_mm'] / 2 - abs(lower_x), dropout['plate_height_mm'] / 2 - abs(lower_z))
        slot_x = max(-dropout['slider_max_mm'], min(-dropout['slider_min_mm'], lower_x))
        slot_margin = math.hypot(lower_x - slot_x, lower_z) - dropout['axle_diameter_mm'] / 2
        status = 'outside_outline' if edge_margin < 0 else 'inside_axle_opening' if slot_margin <= 0 else 'inside_outline'
        plate_site = {'status': status, 'edge_margin_mm': edge_margin, 'slot_margin_mm': slot_margin}
    r = rack.rod_diameter_mm / 2
    for side, sign in (('left', 1), ('drive', -1)):
        upper = upper_anchor(geometry, triangle, side, sign, rack.upper_fraction, rack.upper_outboard_mm)
        base_y = (dropout[f'{side}_reference_y_mm'] + sign * dropout['plate_thickness_mm']
                  if dropout else axle[1] + sign * wheel['parameters']['hub_old_mm'] / 2)
        lower = [carrier[0] + lower_x,
                 base_y + sign * rack.lower_outboard_mm,
                 carrier[2] + lower_z]
        lateral = scale(LEFT, sign * half_w)
        upper_deck = add(add(underside, lateral), scale(rail, .66 * half_l))
        lower_deck = add(add(underside, lateral), scale(rail, -.5 * half_l))
        anchors[side] = {'upper_mm': upper, 'lower_mm': lower,
                         'upper_deck_mm': upper_deck, 'lower_deck_mm': lower_deck}
        for role, start, end in (('upper', upper, upper_deck), ('lower', lower, lower_deck)):
            delta = sub(end, start)
            if norm(delta) <= 1e-6:
                raise ValueError('Rear rack support needs a nonzero length.')
            identifier = f'{role}_{side}'
            axis = unit(delta)
            u = radial_axis(axis)
            prisms.append((identifier, elliptical_prism(start, end, u, cross(axis, u), r, r), r))
            primitives.append({'id': identifier, 'kind': 'cylinder', 'start_mm': start,
                               'end_mm': end, 'diameter_mm': rack.rod_diameter_mm})

    def tire_distance(point):
        x, y, z = sub(point, axle)
        return signed_section_distance((y, math.hypot(x, z)), wheel['profiles']['tire'])

    clearance = {'tire': report_clearance(prisms, tire_distance)}
    rear_fender = (fenders or {}).get('sides', {}).get('rear')
    if rear_fender:
        shell = rear_fender['primitives'][0]
        start, sweep = map(math.radians, (shell['start_deg'], shell['sweep_deg']))
        clearance['fender'] = report_clearance(prisms, lambda p: fender_distance(
            p, shell['center_mm'], shell['profile_mm'], start, sweep))
    return {'mount_basis': {'lower': 'dropout_carrier' if dropout else 'axle_proxy',
                            'upper': 'resolved_seatstays' if triangle else 'legacy_seatstay_proxy'},
            'deck_center_mm': center, 'anchors': anchors, 'lower_plate_site': plate_site, 'clearance': clearance, 'primitives': primitives}
