"""Geometric checks for measured caliper hardware on a rear bridge."""
import math
from typing import Literal

from pydantic import Field, field_validator, model_validator

from .geometry import norm, scale, sub
from .models import StrictModel
from .steering import dot


class CaliperHardware(StrictModel):
    stud_diameter_mm: float = Field(gt=0, le=30)
    stud_length_mm: float = Field(gt=0, le=100)
    stud_threaded_length_mm: float = Field(gt=0, le=100)
    nut_head_diameter_mm: float = Field(gt=0, le=60)
    nut_barrel_diameter_mm: float = Field(gt=0, le=60)
    nut_barrel_length_mm: float = Field(gt=0, le=100)
    nut_thread_depth_mm: float = Field(gt=0, le=100)
    min_engagement_mm: float = Field(gt=0, le=100)
    nut_bore_depth_mm: float | None = Field(default=None, gt=0, le=100, exclude_if=lambda v: v is None)

    @field_validator('stud_diameter_mm', 'stud_length_mm', 'stud_threaded_length_mm',
                     'nut_head_diameter_mm', 'nut_barrel_diameter_mm', 'nut_barrel_length_mm',
                     'nut_thread_depth_mm', 'min_engagement_mm', 'nut_bore_depth_mm', mode='before')
    @classmethod
    def reject_boolean(cls, value):
        if isinstance(value, bool):
            raise ValueError('Invalid rear caliper hardware dimensions')
        return value

    @model_validator(mode='after')
    def dimensions(self):
        if (self.stud_threaded_length_mm > self.stud_length_mm
                or self.nut_barrel_diameter_mm > self.nut_head_diameter_mm
                or self.nut_bore_depth_mm is not None and self.nut_bore_depth_mm < self.nut_thread_depth_mm):
            raise ValueError('Invalid rear caliper hardware dimensions')
        return self

    def study(self, hole, recess, span):
        through = hole['diameter_mm']
        stud = (through - self.stud_diameter_mm) / 2
        barrel = (through - self.nut_barrel_diameter_mm) / 2
        head = (recess['diameter_mm'] - self.nut_head_diameter_mm) / 2
        bearing = (self.nut_head_diameter_mm - through) / 2
        nut_tip = span - self.nut_barrel_length_mm
        nut_end = nut_tip + self.nut_thread_depth_mm
        stud_start = self.stud_length_mm - self.stud_threaded_length_mm
        engagement = max(0., min(self.stud_length_mm, nut_end) - max(stud_start, nut_tip))
        bottom = nut_tip + self.nut_bore_depth_mm - self.stud_length_mm if self.nut_bore_depth_mm is not None else None
        if min(stud, barrel, head, nut_tip) < -1e-8 or bottom is not None and bottom < -1e-8:
            status = 'interference'
        elif bearing <= 1e-8:
            status = 'no_bearing_overlap'
        elif engagement + 1e-8 < self.min_engagement_mm:
            status = 'insufficient_engagement'
        else:
            status = 'within_declared_dimensions'
        return dict(status=status, stud_radial_clearance_mm=stud, nut_barrel_radial_clearance_mm=barrel,
                    nut_head_radial_clearance_mm=head, bearing_overlap_mm=bearing, nut_tip_from_brake_mm=nut_tip,
                    stud_thread_interval_mm=[stud_start, self.stud_length_mm],
                    nut_thread_interval_mm=[nut_tip, nut_end], engagement_mm=engagement,
                    min_engagement_mm=self.min_engagement_mm, blind_bottom_clearance_mm=bottom)


class BridgeMount(StrictModel):
    bridge: Literal['seat_bridge','chain_bridge']
    body_side: Literal['positive','negative']
    hardware: CaliperHardware | None = Field(default=None, exclude_if=lambda value: value is None)

    def resolve(self, geometry, axle):
        report = dict(bridge=self.bridge, body_side=self.body_side, status='missing_bridge')
        bridge = (geometry.get('rear_triangle') or {}).get('bridges', {}).get(self.bridge)
        if not bridge:
            return None, report
        report['status'] = 'missing_hole'
        hole = bridge.get('brake_hole')
        if not hole:
            return None, report
        positive = self.body_side == 'positive'
        face = hole['end_face_mm' if positive else 'start_face_mm']
        axis = scale(hole['axis'], 1 if positive else -1)
        delta = sub(face, axle)
        radial = sub(delta, scale(axis, dot(delta, axis)))
        length = norm(radial)
        if length <= 1e-8:
            report['status'] = 'undefined_orientation'
            return None, report
        report.update(status='attached', axle_to_body_face_xz_mm=math.hypot(delta[0], delta[2]),
                      lateral_offset_mm=delta[1],
                      axis_out_of_wheel_plane_deg=abs(math.degrees(math.asin(max(-1., min(1., axis[1]))))))
        recess = hole.get('nut_recess')
        if not recess:
            fit = dict(status='missing_nut_seat')
        elif recess['side'] == self.body_side:
            fit = dict(status='nut_seat_on_brake_face')
        else:
            span = math.dist(face, recess['floor_center_mm'])
            report['body_face_to_nut_floor_mm'] = span
            fit = self.hardware.study(hole, recess, span) if self.hardware else dict(status='hardware_unknown')
        report['hardware_fit'] = fit
        return (face, axis, scale(radial, 1/length)), report
