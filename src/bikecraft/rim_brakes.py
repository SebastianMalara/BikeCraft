"""Generic rim-brake datums, shoes and mount/arm envelopes."""
import math
from typing import Literal

from pydantic import Field, field_validator, model_validator

from .caliper_bridge import BridgeMount
from .steering import dot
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
    bridge_mount: BridgeMount | None = Field(default=None, exclude_if=lambda value: value is None)

    @model_validator(mode="after")
    def validate_mount(self):
        if self.bridge_mount and self.mount_family != "central":
            raise ValueError("Bridge mounting is only available on a rear central rim brake")
        return self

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


def resolve_rim_brake(brake, side, axle, wheel, geometry, primitives):
    a = math.radians(brake.angle_deg)
    radial, lateral = [math.cos(a), 0, math.sin(a)], [0, 1, 0]
    attachment, bridge_report = brake.bridge_mount.resolve(geometry, axle, primitives) if brake.bridge_mount else (None, None)
    if attachment:
        x, _, z = attachment[2]
        length = math.hypot(x, z)
        if length > 1e-8:
            radial = [x/length, 0., z/length]
    tangent = cross(radial, lateral)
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
    reach = brake.mount_radius_mm - pad_r
    mount_axis = tangent
    body_center = mount
    body_axes = (radial, lateral, tangent)
    if attachment:
        mount, mount_axis, body_radial = attachment
        body_center = add(mount, scale(mount_axis, 7))
        body_y = cross(mount_axis, body_radial)
        sign = -1 if dot(body_y, lateral) < 0 else 1
        body_axes = (body_radial, scale(body_y, sign), scale(mount_axis, sign))
        reach = dot(sub(mount, axle), radial) - pad_r
    mounts = []
    pads = []
    paired = brake.mount_family == "cantilever"
    arm_y = brake.boss_spacing_mm / 2 if paired else max(wheel.tire_width_mm / 2 + 6, pad_y + 4)
    for sign, name in ((1, "left"), (-1, "right")):
        pad = point(pad_r, sign * pad_y)
        pads.append(pad)
        box("rim_pad_" + name, pad, [brake.pad_height_mm, 5, brake.pad_length_mm])
        start = add(mount, scale(body_axes[1], sign * arm_y))
        arm("rim_arm_" + name, start, pad)
        if paired:
            mounts.append(start)
            primitives.append(dict(id=f"{side}_rim_boss_{name}", kind="cylinder",
                                   start_mm=add(start, scale(tangent, -6)), end_mm=add(start, scale(tangent, 6)),
                                   diameter_mm=8))
    if not paired:
        mounts.append(mount)
        box("rim_bridge", body_center, [8, 2 * arm_y + 6, 14], body_axes)
    track_inner = bead - wheel.rim_depth_mm
    pad_inner = pad_r - brake.pad_height_mm / 2
    pad_outer = math.hypot(pad_r + brake.pad_height_mm / 2, brake.pad_length_mm / 2)
    result = {
        "kind": "rim", "mount_center_mm": mount, "bolt_centers_mm": mounts,
        "mount_axis": mount_axis, "bolt_spacing_mm": brake.boss_spacing_mm if paired else None,
        "pad_centers_mm": pads, "pad_radius_mm": pad_r, "rim_radial_band_mm": [track_inner, bead],
        "signed_radial_reach_mm": reach,
        "pad_rim_alignment": "within_envelope" if track_inner <= pad_inner + 1e-8 and pad_outer <= bead + 1e-8 else "overhang",
        "fit": "not_evaluated",
    }
    if bridge_report is not None:
        result['bridge_mount'] = bridge_report
    return result
