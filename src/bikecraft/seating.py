"""Generic saddle and seatpost study geometry in frame coordinates.

The saddle reference is the center of its upper envelope, not a rider-fit point.
Dimensions and the nominal tube bore are not compatibility certification.
"""
import math
from typing import Literal
from pydantic import Field, field_validator, model_validator
from .models import StrictModel
from .geometry import add, scale, sub, unit, norm


class SeatingSpec(StrictModel):
    post_kind: Literal['rigid', 'dropper'] = 'rigid'
    post_diameter_mm: float = Field(default=27.2, gt=10, lt=60)
    insertion_mm: float = Field(default=120, gt=0, lt=1000)
    minimum_insertion_mm: float = Field(default=80, gt=0, lt=1000)
    free_insertion_depth_mm: float | None = Field(default=None, gt=0, lt=1000)
    exposed_length_mm: float = Field(default=220, gt=10, lt=1000)
    dropper_travel_mm: float = Field(default=0, ge=0, lt=500)
    dropper_compression_mm: float = Field(default=0, ge=0, lt=500)
    post_setback_mm: float = Field(default=20, ge=0, lt=100)
    saddle_length_mm: float = Field(default=270, gt=50, lt=500)
    saddle_width_mm: float = Field(default=145, gt=30, lt=400)
    saddle_thickness_mm: float = Field(default=40, gt=1, lt=150)
    rail_to_top_mm: float = Field(default=45, gt=1, lt=200)
    saddle_tilt_deg: float = Field(default=0, gt=-45, lt=45)
    saddle_fore_aft_mm: float = Field(default=0, gt=-150, lt=150)

    @field_validator('*', mode='before')
    @classmethod
    def reject_boolean_dimensions(cls, value, info):
        if info.field_name != 'post_kind' and isinstance(value, bool):
            raise ValueError('Seating dimensions must be numeric, not boolean')
        return value

    @model_validator(mode='after')
    def valid_seating(self):
        if self.insertion_mm < self.minimum_insertion_mm:
            raise ValueError('Insertion is less than the minimum insertion')
        if self.dropper_compression_mm > self.dropper_travel_mm:
            raise ValueError('Dropper compression exceeds travel')
        if self.post_kind == 'rigid' and (self.dropper_travel_mm != 0 or self.dropper_compression_mm != 0):
            raise ValueError('Rigid seatpost cannot have dropper travel or compression')
        if self.exposed_length_mm - self.dropper_travel_mm < 10:
            raise ValueError('Dropper travel leaves less than 10 mm above the collar')
        return self


def resolve_seating(spec, geometry, frame):
    seat_top = geometry['points']['seat_top']
    axis = unit(sub(seat_top, geometry['seat_path'][1]))
    along = lambda distance: add(seat_top, scale(axis, distance))
    post_top = along(spec.exposed_length_mm - spec.dropper_compression_mm)
    clamp = add(post_top, [-spec.post_setback_mm, 0, 0])
    angle = math.radians(spec.saddle_tilt_deg)
    forward = [math.cos(angle), 0, math.sin(angle)]
    normal = [-math.sin(angle), 0, math.cos(angle)]
    reference = add(add(clamp, scale(forward, spec.saddle_fore_aft_mm)), scale(normal, spec.rail_to_top_mm))
    center = sub(reference, scale(normal, spec.saddle_thickness_mm/2))
    primitives = []
    def cylinder(name, start, end, diameter):
        if norm(sub(end,start)) > 1e-9:
            primitives.append({'id':name, 'kind':'cylinder', 'start_mm':start, 'end_mm':end, 'diameter_mm':diameter})
    if spec.post_kind == 'dropper' and spec.dropper_travel_mm > 0:
        shoulder = along(spec.exposed_length_mm - spec.dropper_travel_mm)
        cylinder('seatpost_body', along(-spec.insertion_mm), shoulder, spec.post_diameter_mm)
        cylinder('seatpost_sliding', shoulder, post_top, spec.post_diameter_mm*.85)
    else:
        cylinder('seatpost_body', along(-spec.insertion_mm), post_top, spec.post_diameter_mm)
    cylinder('seatpost_clamp_offset', post_top, clamp, min(spec.post_diameter_mm, 14))
    primitives.append({'id':'saddle','kind':'ellipsoid','center_mm':center,'x_axis':forward,'y_axis':[0,1,0],
                       'z_axis':normal,'length_mm':spec.saddle_length_mm,'width_mm':spec.saddle_width_mm,
                       'thickness_mm':spec.saddle_thickness_mm})
    depth = spec.free_insertion_depth_mm
    return {'parameters':spec.model_dump(mode='json'),
            'datums':{'seat_axis_origin':seat_top,'seat_axis':axis,'post_top':post_top,'clamp':clamp,
                      'saddle_reference':reference,'saddle_top':reference},
            'metrics':{'saddle_height_mm':norm(reference), 'saddle_vertical_mm':reference[2],
                       'saddle_setback_mm':-reference[0], 'total_length_mm':spec.insertion_mm+spec.exposed_length_mm,
                       'available_insertion':'unknown' if depth is None else 'fits' if spec.insertion_mm <= depth else 'exceeds',
                       'nominal_seat_bore_mm':frame.seat_od-2*frame.seat_wall},
            'primitives':primitives,
            'warnings':['Generic saddle and seatpost envelopes are for study, not rider fit or manufacturing.',
                        'Nominal seat-tube bore does not certify seatpost fit; insertion depth is unknown unless supplied.']}
