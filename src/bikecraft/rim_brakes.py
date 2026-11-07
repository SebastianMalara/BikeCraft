"""Generic rim-brake datums, shoes and mount/arm envelopes."""
import math
from typing import Literal

from pydantic import Field, field_validator, model_validator

from .geometry import add, cross, norm, scale, sub, unit
from .models import StrictModel


class RimBrake(StrictModel):
    kind: Literal["rim"]
    mount_family: Literal["central", "cantilever"] = "central"
    angle_deg: float = Field(default=90, ge=-180, le=180)
    mount_radius_mm: float = Field(default=366, ge=120, le=450)
    mount_setback_mm: float = Field(default=0, ge=-60, le=60)
    boss_spacing_mm: float = Field(default=80, ge=40, le=130)
    pad_drop_mm: float = Field(default=5, ge=0, le=35)
    pad_gap_mm: float = Field(default=1.5, ge=0, le=12)
    pad_height_mm: float = Field(default=7, ge=3, le=16)
    pad_length_mm: float = Field(default=42, ge=20, le=70)

    @model_validator(mode="before")
    @classmethod
    def cantilever_default_radius(cls, data):
        if isinstance(data, dict) and data.get("mount_family") == "cantilever" and "mount_radius_mm" not in data:
            return {**data, "mount_radius_mm": 280}
        return data

    @field_validator("angle_deg", "mount_radius_mm", "mount_setback_mm", "boss_spacing_mm",
                     "pad_drop_mm", "pad_gap_mm", "pad_height_mm", "pad_length_mm", mode="before")
    @classmethod
    def reject_boolean(cls, value):
        if isinstance(value, bool):
            raise ValueError("Rim brake dimensions must not be boolean")
        return value


def resolve_rim_brake(brake, side, axle, wheel, primitives):
    a = math.radians(brake.angle_deg)
    radial, lateral, tangent = [math.cos(a), 0, math.sin(a)], [0, 1, 0], [-math.sin(a), 0, math.cos(a)]
    bead = wheel.rim_bsd_mm / 2
    pad_r = bead - brake.pad_drop_mm
    pad_y = wheel.rim_width_mm / 2 + brake.pad_gap_mm + 2.5

    def point(r, y=0, t=0):
        return add(add(add(axle, scale(radial, r)), [0, y, 0]), scale(tangent, t))

    def box(role, center, dimensions, axes=(radial, lateral, tangent)):
        primitives.append(dict(id=f"{side}_{role}", kind="oriented_box", center_mm=center,
                               x_axis=axes[0], y_axis=axes[1], z_axis=axes[2], dimensions_mm=dimensions))

    def arm(role, start, end):
        delta = sub(end, start)
        length = norm(delta)
        if length <= 1e-8:
            return
        x = scale(delta, 1 / length)
        normal = cross(x, tangent)
        y = unit(normal if norm(normal) > 1e-8 else cross(x, lateral))
        box(role, scale(add(start, end), .5), [length, 6, 10], (x, y, cross(x, y)))

    mount = point(brake.mount_radius_mm, t=brake.mount_setback_mm)
    mounts = []
    pads = []
    paired = brake.mount_family == "cantilever"
    arm_y = brake.boss_spacing_mm / 2 if paired else max(wheel.tire_width_mm / 2 + 6, pad_y + 4)
    for sign, name in ((1, "left"), (-1, "right")):
        pad = point(pad_r, sign * pad_y)
        pads.append(pad)
        box("rim_pad_" + name, pad, [brake.pad_height_mm, 5, brake.pad_length_mm])
        start = point(brake.mount_radius_mm, sign * arm_y, brake.mount_setback_mm)
        arm("rim_arm_" + name, start, pad)
        if paired:
            mounts.append(start)
            primitives.append(dict(id=f"{side}_rim_boss_{name}", kind="cylinder",
                                   start_mm=add(start, scale(tangent, -6)), end_mm=add(start, scale(tangent, 6)),
                                   diameter_mm=8))
    if not paired:
        mounts.append(mount)
        box("rim_bridge", mount, [8, 2 * arm_y + 6, 14])
    track_inner = bead - wheel.rim_depth_mm
    pad_inner = pad_r - brake.pad_height_mm / 2
    pad_outer = math.hypot(pad_r + brake.pad_height_mm / 2, brake.pad_length_mm / 2)
    return {
        "kind": "rim", "mount_center_mm": mount, "bolt_centers_mm": mounts,
        "mount_axis": tangent, "bolt_spacing_mm": brake.boss_spacing_mm if paired else None,
        "pad_centers_mm": pads, "pad_radius_mm": pad_r, "rim_radial_band_mm": [track_inner, bead],
        "signed_radial_reach_mm": brake.mount_radius_mm - pad_r,
        "pad_rim_alignment": "within_envelope" if track_inner <= pad_inner + 1e-8 and pad_outer <= bead + 1e-8 else "overhang",
        "fit": "not_evaluated",
    }
