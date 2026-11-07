"""Pedal contact datums and generic shoe and cleat envelopes."""
import math
from typing import Literal

from pydantic import Field, field_validator, model_validator

from .geometry import add, cross, scale
from .models import StrictModel

# Convex top-view study profile, from heel to toe with fractions of half width.
OUTLINE = ((0, 0), (.04, .41), (.12, .59), (.23, .70), (.54, .90),
           (.71, 1), (.81, .96), (.89, .81), (.96, .49), (1, 0))


class ShoeSpec(StrictModel):
    mounting: Literal["platform", "clipless"] = "clipless"
    length_mm: float = Field(default=270, ge=120, le=400)
    width_mm: float = Field(default=100, ge=40, le=170)
    height_mm: float = Field(default=48, ge=15, le=130)
    fore_aft_reference: Literal["toe", "heel"] = "toe"
    fore_aft_mm: float = Field(default=95, ge=0, le=400)
    lateral_offset_mm: float = Field(default=0, ge=-30, le=30)
    pitch_deg: float = Field(default=0, ge=-45, le=45)
    yaw_deg: float = Field(default=0, ge=-30, le=30)
    cleat_length_mm: float = Field(default=35, ge=15, le=95)
    cleat_width_mm: float = Field(default=35, ge=15, le=90)
    cleat_stack_mm: float = Field(default=6, ge=1, le=30)

    @field_validator("*", mode="before")
    @classmethod
    def reject_booleans(cls, value):
        if isinstance(value, bool):
            raise ValueError("Shoe and cleat dimensions must not be boolean")
        return value

    @model_validator(mode="after")
    def check_reference(self):
        if not 0 < self.fore_aft_mm < self.length_mm:
            raise ValueError("Axle reference must be between heel and toe")
        return self


class PedalFit(StrictModel):
    left: ShoeSpec | None = None
    right: ShoeSpec | None = None


def resolve_pedal_fit(fit, mounts, width, thickness):
    feet = {}
    primitives = []
    for side, sign in (("left", 1), ("right", -1)):
        shoe = getattr(fit, side)
        if shoe is None:
            continue
        pitch, yaw = math.radians(shoe.pitch_deg), math.radians(sign * shoe.yaw_deg)
        x = [math.cos(pitch)*math.cos(yaw), math.cos(pitch)*math.sin(yaw), math.sin(pitch)]
        y = [-math.sin(yaw), math.cos(yaw), 0]
        z = cross(x, y)
        axle = add(mounts[side], [0, sign * (width / 2 + shoe.lateral_offset_mm), 0])
        contact = add(axle, [0, 0, thickness / 2])
        stack = shoe.cleat_stack_mm if shoe.mounting == "clipless" else 0
        sole = add(contact, scale(z, stack))
        heel = shoe.fore_aft_mm if shoe.fore_aft_reference == "heel" else shoe.length_mm - shoe.fore_aft_mm
        toe = shoe.length_mm - heel
        axes = {"x_axis": x, "y_axis": y, "z_axis": z}
        if stack:
            primitives.append({"id": f"cleat_{side}", "kind": "oriented_box",
                               "center_mm": add(contact, scale(z, stack / 2)), **axes,
                               "dimensions_mm": [shoe.cleat_length_mm, shoe.cleat_width_mm, stack]})
        outline = [[t * shoe.length_mm - heel, -w * shoe.width_mm / 2] for t, w in OUTLINE]
        outline.extend([t * shoe.length_mm - heel, w * shoe.width_mm / 2] for t, w in reversed(OUTLINE[1:-1]))
        primitives.append({"id": f"shoe_{side}", "kind": "extruded_outline", "origin_mm": sole,
                           **axes, "outline_mm": outline, "height_mm": shoe.height_mm})
        feet[side] = {"pedal_axis_point_mm": axle, "pedal_contact_mm": contact, "sole_reference_mm": sole,
                      "toe_mm": add(sole, scale(x, toe)), "heel_mm": add(sole, scale(x, -heel)),
                      "axle_to_toe_mm": toe, "axle_to_heel_mm": heel}
    return {"feet": feet}, primitives
