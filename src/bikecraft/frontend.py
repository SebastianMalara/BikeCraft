"""Preliminary parametric fork and cockpit envelopes in frame coordinates.

The stem angle is relative to the forward perpendicular to the steering axis;
positive angles rotate toward steering-up. Cylinders are solid visualization
proxies, not manufacturing-ready hollow parts or clearance verification.
"""
import math
from typing import Literal
from pydantic import Field, model_validator

from .models import StrictModel
from .geometry import add, scale


class SuspensionFork(StrictModel):
    travel_mm: float = Field(gt=0)
    compression_mm: float = Field(default=0, ge=0)

    @model_validator(mode='after')
    def within_travel(self):
        if self.compression_mm > self.travel_mm:
            raise ValueError('Fork compression must be within the declared travel')
        return self

    def mounted_length(self, spec):
        axial = math.sqrt(spec.fork_length**2 - spec.fork_offset**2)
        bottomed = axial - self.travel_mm
        if bottomed <= 0 or math.hypot(bottomed, spec.fork_offset) <= 200:
            raise ValueError('Fork travel exceeds the supported crown-to-axle length at full compression')
        if self.compression_mm == 0:
            return spec.fork_length
        return math.hypot(axial - self.compression_mm, spec.fork_offset)


class FrontEndSpec(StrictModel):
    steerer_diameter_mm: float = Field(default=28.6, gt=15, lt=60)
    stem_steerer_clamp_diameter_mm: float = Field(default=28.6, gt=15, lt=60)
    upper_headset_stack_mm: float = Field(default=10, ge=0, lt=80)
    spacer_stack_mm: float = Field(default=20, ge=0, lt=150)
    stem_clamp_height_mm: float = Field(default=40, gt=5, lt=100)
    stem_length_mm: float = Field(default=80, gt=10, lt=250)
    stem_angle_deg: float = Field(default=6, gt=-60, lt=60)
    stem_bar_clamp_diameter_mm: float = Field(default=31.8, gt=15, lt=50)
    handlebar_clamp_diameter_mm: float = Field(default=31.8, gt=15, lt=50)
    handlebar_kind: Literal['flat', 'drop'] = 'flat'
    drop_hand_position: Literal['tops', 'hoods', 'drops'] = Field(default='hoods', exclude_if=lambda value: value == 'hoods')
    hand_offset_x_mm: float = Field(default=0, ge=-150, le=150, exclude_if=lambda value: value == 0)
    hand_offset_z_mm: float = Field(default=0, ge=-150, le=150, exclude_if=lambda value: value == 0)
    drop_width_mm: float = Field(default=420, gt=200, lt=800)
    drop_reach_mm: float = Field(default=75, gt=10, lt=250)
    drop_depth_mm: float = Field(default=120, gt=20, lt=300)
    drop_flare_deg: float = Field(default=12, ge=0, lt=45)
    drop_tail_mm: float = Field(default=70, gt=10, lt=250)
    handlebar_width_mm: float = Field(default=720, gt=200, lt=1200)
    handlebar_sweep_deg: float = Field(default=9, ge=0, lt=60)
    handlebar_rise_mm: float = Field(default=20, ge=0, lt=150)
    fork_blade_diameter_mm: float = Field(default=22, gt=5, lt=60)
    fork_hub_old_mm: float = Field(default=100, gt=50, lt=200)
    fork_axle_diameter_mm: float | None = Field(default=None, gt=1, lt=50)
    suspension: SuspensionFork | None = Field(default=None, exclude_if=lambda value: value is None)

    @model_validator(mode='after')
    def compatible_clamps(self):
        if not math.isclose(self.steerer_diameter_mm, self.stem_steerer_clamp_diameter_mm, rel_tol=0, abs_tol=1e-6):
            raise ValueError('Stem steerer clamp diameter must match steerer diameter')
        if not math.isclose(self.stem_bar_clamp_diameter_mm, self.handlebar_clamp_diameter_mm, rel_tol=0, abs_tol=1e-6):
            raise ValueError('Stem bar clamp diameter must match handlebar clamp diameter')
        return self


def handlebar_offset(front_end: FrontEndSpec, steering_axis):
    """Offset from the top of the head tube to the handlebar clamp center."""
    u = steering_axis
    height = front_end.upper_headset_stack_mm + front_end.spacer_stack_mm + front_end.stem_clamp_height_mm/2
    forward = [u[2], 0, -u[0]]
    angle = math.radians(front_end.stem_angle_deg)
    direction = add(scale(forward, math.cos(angle)), scale(u, math.sin(angle)))
    return add(scale(u, height), scale(direction, front_end.stem_length_mm))


def handlebar_center(front_end: FrontEndSpec, frame):
    angle = math.radians(frame.head_angle)
    offset = handlebar_offset(front_end, [-math.cos(angle), 0, math.sin(angle)])
    return add([frame.reach, 0, frame.stack], offset)


def flat_grip_offset(front):
    half = front.handlebar_width_mm / 2
    return [-half*math.tan(math.radians(front.handlebar_sweep_deg)), half, front.handlebar_rise_mm]


def drop_contact_offsets(front):
    half = front.drop_width_mm / 2
    x, z = .8 * front.drop_reach_mm, -front.drop_depth_mm
    outward = -z * math.tan(math.radians(front.drop_flare_deg))
    return {'tops': [0, half, 0], 'hoods': [x, half, 0], 'drops': [x, half + outward, z]}


def hand_offset(front):
    contact = flat_grip_offset(front) if front.handlebar_kind == 'flat' else drop_contact_offsets(front)[front.drop_hand_position]
    return add(contact, [front.hand_offset_x_mm, 0, front.hand_offset_z_mm])


def hand_polar(hand):
    return math.hypot(hand[0], hand[2]), math.degrees(math.atan2(hand[2], hand[0]))


def handlebar_distances(bar, saddle):
    return math.hypot(bar[0], bar[2]), math.hypot(bar[0]-saddle[0], bar[2]-saddle[2])


def handlebar_from_distances(previous, old_saddle, saddle, from_bb, from_saddle):
    """Retain the previous side of the line through the BB and saddle."""
    span = math.hypot(saddle[0], saddle[2])
    old_span = math.hypot(old_saddle[0], old_saddle[2])
    error = 'Handlebar distances have no stable solution on the current side of the saddle line'
    if min(span, old_span, from_bb, from_saddle) <= 1e-8:
        raise ValueError(error)
    side = (old_saddle[0]*previous[2] - old_saddle[2]*previous[0])/old_span
    if abs(side) <= 1e-8 or abs(from_bb-from_saddle) >= span or from_bb+from_saddle <= span:
        raise ValueError(error)
    along = ((from_bb-from_saddle)*(from_bb+from_saddle)/span + span)/2
    squared = (from_bb-along)*(from_bb+along)
    if not math.isfinite(squared) or squared <= 1e-16:
        raise ValueError(error)
    normal = math.copysign(math.sqrt(squared), side)
    ux, uz = saddle[0]/span, saddle[2]/span
    return ux*along-uz*normal, uz*along+ux*normal


def resolve_front_end(front_end: FrontEndSpec, geometry: dict):
    """Resolve all proxies once for both drawings and CAD compilers."""
    p = geometry['points']; u = geometry['steering_axis']
    def along(origin, distance): return add(origin, scale(u, distance))
    primitives = []
    def cylinder(name, start, end, diameter):
        if math.dist(start, end) > 1e-9:
            primitives.append({'id':name, 'kind':'cylinder', 'start_mm':start,
                               'end_mm':end, 'diameter_mm':diameter})
    upper = along(p['head_top'], front_end.upper_headset_stack_mm)
    stem_base = along(upper, front_end.spacer_stack_mm)
    steerer_top = along(stem_base, front_end.stem_clamp_height_mm)
    stem_center = along(stem_base, front_end.stem_clamp_height_mm/2)
    bar_center = add(p['head_top'], handlebar_offset(front_end, u))
    crown = p['fork_crown']; axle = p['front_axle']; half_old = front_end.fork_hub_old_mm/2
    cylinder('fork_steerer', crown, steerer_top, front_end.steerer_diameter_mm)
    cylinder('fork_crown', add(crown,[0,-half_old,0]), add(crown,[0,half_old,0]), front_end.fork_blade_diameter_mm*1.4)
    suspension = front_end.suspension
    if suspension:
        delta = add(crown, scale(axle, -1))
        axial = sum(d * axis for d, axis in zip(delta, u))
        offset = math.dist(delta, scale(u, axial))
        extended = axial + suspension.compression_mm
        bottomed = extended - suspension.travel_mm
        exposed = suspension.travel_mm - suspension.compression_mm + bottomed / 4
        slider_top, slider_end = along(crown, -exposed), along(crown, -axial)
    for side, sign in [('left', 1), ('right', -1)]:
        lateral = [0, sign * half_old, 0]
        diameter = front_end.fork_blade_diameter_mm
        if suspension:
            cylinder('fork_stanchion_'+side, add(crown, lateral), add(slider_top, lateral), diameter)
            cylinder('fork_blade_'+side, add(slider_top, lateral), add(slider_end, lateral), diameter * 1.25)
            cylinder('fork_axle_lug_'+side, add(slider_end, lateral), add(axle, lateral), diameter)
        else:
            cylinder('fork_blade_'+side, add(crown, lateral), add(axle, lateral), diameter)
    cylinder('headset_lower', crown, p['head_bottom'], front_end.steerer_diameter_mm+8)
    cylinder('headset_upper', p['head_top'], upper, front_end.steerer_diameter_mm+8)
    cylinder('spacers', upper, stem_base, front_end.steerer_diameter_mm+6)
    cylinder('stem_steerer_clamp', stem_base, steerer_top, front_end.steerer_diameter_mm+10)
    cylinder('stem_extension', stem_center, bar_center, 24)
    cylinder('stem_bar_clamp', add(bar_center,[0,-15,0]), add(bar_center,[0,15,0]), front_end.handlebar_clamp_diameter_mm+8)
    datums = {'fork_crown': crown, 'front_axle': axle, 'stem_center': stem_center,
              'handlebar_center': bar_center, 'steerer_top': steerer_top}
    warnings = ['Generic solid envelopes; steerers, clamps, fork blades and handlebar are not manufacturing geometry.',
                'Fork/tire clearance, steering and component compatibility have not been verified.']
    if front_end.handlebar_kind == 'flat':
        x, y, z = flat_grip_offset(front_end)
        left = add(bar_center, [x, y, z])
        right = add(bar_center, [x, -y, z])
        for side, end in [('left', left), ('right', right)]:
            cylinder('handlebar_'+side, bar_center, end, front_end.handlebar_clamp_diameter_mm)
            datums['handlebar_'+side] = end
    else:
        # Frame axes relative to clamp: X forward, Y rider-left, Z up. Width
        # is between upper shoulders, reach is maximum +X, depth maximum -Z,
        # and flare is the outward angle per unit of vertical drop. The tail
        # goes rearward from the lower front bend, measured along X.
        half = front_end.drop_width_mm/2
        reach = front_end.drop_reach_mm
        depth = front_end.drop_depth_mm
        outward = depth*math.tan(math.radians(front_end.drop_flare_deg))
        contacts = drop_contact_offsets(front_end)
        for side, sign in [('left', 1), ('right', -1)]:
            def point(x, y, z): return add(bar_center, [x, sign*y, z])
            shoulder = point(*contacts['tops'])
            hood = point(*contacts['hoods'])
            # A half ellipse joins the horizontal hood and tail tangentially
            # in the X/Z plane; flare grows with the vertical drop.
            curve = [point(reach*(.8 + .2*math.sin(math.pi*i/8)),
                           half + outward*(1-math.cos(math.pi*i/8))/2,
                           -depth*(1-math.cos(math.pi*i/8))/2) for i in range(9)]
            tail = point(.8*reach-front_end.drop_tail_mm, half+outward, -depth)
            path = [bar_center, shoulder, hood, *curve[1:], tail]
            for i, (a, b) in enumerate(zip(path, path[1:])):
                cylinder(f'handlebar_{side}_{i:02d}', a, b, front_end.handlebar_clamp_diameter_mm)
            datums.update({f'handlebar_{side}': tail, f'handlebar_{side}_shoulder': shoulder,
                           f'handlebar_{side}_hood': hood, f'handlebar_{side}_nose': curve[4],
                           f'handlebar_{side}_drop': curve[-1]})
        warnings.append('Drop handlebar is a generic segmented centerline envelope, not a smooth manufactured tube.')
    x, y, z = hand_offset(front_end)
    datums.update(hand_left=add(bar_center, [x, y, z]), hand_right=add(bar_center, [x, -y, z]))
    result = {'datums': datums, 'primitives': primitives, 'warnings': warnings}
    if suspension:
        result['suspension'] = {
            'travel_mm': suspension.travel_mm, 'compression_mm': suspension.compression_mm,
            'compression_percent': 100 * (suspension.compression_mm / suspension.travel_mm),
            'extended_axial_mm': extended, 'axial_mm': axial,
            'extended_crown_to_axle_mm': math.hypot(extended, offset),
            'crown_to_axle_mm': math.dist(crown, axle),
            'bottomed_crown_to_axle_mm': math.hypot(bottomed, offset),
        }
        warnings.append('Suspension fork uses a static telescopic envelope with assumed slider and axle-lug geometry.')
    return result
