"""Wheel-relative brake envelopes and mounting references."""
import math
from typing import Literal

from pydantic import Field, model_validator, model_serializer

from .geometry import add, scale
from .models import StrictModel
from .rim_brakes import RimBrake, resolve_rim_brake

PATTERN_SOURCE = "SRAM GEN.0000000005232 Rev V, pp. 6–7"


class CaliperEnvelope(StrictModel):
    radial_length_mm: float = Field(default=16, ge=10, le=50)
    cheek_thickness_mm: float = Field(default=6, ge=2, le=20)
    tangential_width_mm: float = Field(default=34, ge=10, le=100)


class DiscBrake(StrictModel):
    rotor_diameter_mm: float = Field(default=160, ge=120, le=240)
    rotor_thickness_mm: float = Field(default=1.8, ge=1, le=4)
    track_width_mm: float = Field(default=14, ge=5, le=30)
    rotor_inset_mm: float = Field(default=13, ge=2, le=40)
    caliper_angle_deg: float = Field(default=55, ge=-180, le=180)
    mount_family: Literal["flat_mount", "flat_thru", "post_mount", "is_mount"] = "flat_mount"
    mount_radius_mm: float = Field(default=65, ge=25, le=180)
    mount_inset_mm: float = Field(default=8, ge=0, le=40)
    adapter: bool = Field(default=False, strict=True)
    caliper_envelope: CaliperEnvelope | None = None

    @model_serializer(mode="wrap")
    def omit_implicit_caliper(self, handler):
        data = handler(self)
        if self.caliper_envelope is None:
            data.pop("caliper_envelope", None)
        return data


class Brakes(StrictModel):
    front: DiscBrake | RimBrake | None = None
    rear: DiscBrake | RimBrake | None = None

    @model_validator(mode="after")
    def validate_sides(self):
        if isinstance(self.front, RimBrake) and self.front.bridge_mount:
            raise ValueError("Bridge mounting is only available on a rear central rim brake")
        if isinstance(self.rear, DiscBrake) and self.rear.mount_family == "flat_thru":
            raise ValueError("Flat thru-bolt is a fork mounting pattern")
        return self


def apply_brake_changes(brakes, changes):
    data = brakes.model_dump(mode="json") if brakes else {"front": None, "rear": None}
    for side, edits in changes.items():
        if side not in data:
            raise ValueError("Brake changes require front or rear")
        if edits is None:
            data[side] = None
        elif isinstance(edits, dict):
            current = data[side]
            current_kind = current.get("kind", "disc") if current else "disc"
            kind = edits.get("kind", current_kind)
            patch = dict(edits)
            if kind == "rim":
                family = patch.get("mount_family", (current or {}).get("mount_family", "central"))
                defaults = RimBrake(kind="rim", angle_deg=110 if side == "front" else 55,
                                    mount_radius_mm=280 if family == "cantilever" else 366)
            elif kind == "disc":
                defaults = DiscBrake(caliper_angle_deg=125, adapter=True) if side == "front" else DiscBrake()
                patch.pop("kind", None)
            else:
                raise ValueError("Brake kind must be disc or rim")
            base = current if current and current_kind == kind else defaults.model_dump()
            # A family change seeds a new mount radius unless the same edit specifies one.
            if kind == "rim" and "mount_family" in patch and patch["mount_family"] != base.get("mount_family"):
                base = {**base, "mount_radius_mm": defaults.mount_radius_mm}
                if patch["mount_family"] == "cantilever":
                    base.pop("bridge_mount", None)
            data[side] = {**base, **patch}
        else:
            raise ValueError("Brake side must be an object or null")
    result = Brakes.model_validate(data)
    return result if result.front or result.rear else None


def resolve_brakes(brakes, geometry, wheels):
    if brakes is None:
        return None
    parts = {}
    primitives = []
    for side in ("front", "rear"):
        brake = getattr(brakes, side)
        if brake is None:
            continue
        axle = geometry["points"][side + "_axle"]
        wheel = getattr(wheels, side)
        if isinstance(brake, RimBrake):
            parts[side] = resolve_rim_brake(brake, side, axle, wheel, geometry, primitives)
            continue
        hub_left = wheel.hub_old_mm / 2
        rotor_y = hub_left - brake.rotor_inset_mm
        mount_y = hub_left - brake.mount_inset_mm
        radius = brake.rotor_diameter_mm / 2
        a = math.radians(brake.caliper_angle_deg)
        radial = [math.cos(a), 0, math.sin(a)]
        lateral = [0, 1, 0]
        tangent = [-radial[2], 0, radial[0]]

        def point(r, y):
            return add(add(axle, scale(radial, r)), [0, y, 0])

        def box(role, center, dimensions):
            primitives.append(dict(id=f"{side}_{role}", kind="oriented_box", center_mm=center,
                                   x_axis=radial, y_axis=lateral, z_axis=tangent, dimensions_mm=dimensions))

        rotor = point(0, rotor_y)
        primitives.append(dict(id=f"{side}_rotor", kind="annulus", center_mm=rotor, axis=lateral,
                               outer_radius_mm=radius, inner_radius_mm=radius-brake.track_width_mm,
                               thickness_mm=brake.rotor_thickness_mm))
        gap = brake.rotor_thickness_mm + 2
        caliper = brake.caliper_envelope or CaliperEnvelope()
        for sign, cheek in ((1, "outboard"), (-1, "inboard")):
            box("caliper_" + cheek, point(radius+5-caliper.radial_length_mm/2, rotor_y + sign*(gap/2 + caliper.cheek_thickness_mm/2)), [caliper.radial_length_mm, caliper.cheek_thickness_mm, caliper.tangential_width_mm])
        box("caliper_bridge", point(radius+5, rotor_y), [6, gap, caliper.tangential_width_mm])

        pitch = {"flat_mount": 70 if side == "front" else 34,
                 "flat_thru": 34, "post_mount": 74, "is_mount": 51}[brake.mount_family]
        mount = point(brake.mount_radius_mm, mount_y)
        bolt_centers = [add(mount, scale(tangent, sign*pitch/2)) for sign in (-1, 1)]
        box("mount", mount, [8, 6, pitch+12])
        if brake.adapter:
            cheek_y = rotor_y + math.copysign(gap/2 + caliper.cheek_thickness_mm/2, mount_y - rotor_y)
            box("adapter", point((radius+5+brake.mount_radius_mm)/2, (cheek_y+mount_y)/2),
                [abs(radius+5-brake.mount_radius_mm)+6, abs(cheek_y-mount_y)+4, 30])
        parts[side] = {
            "rotor_center_mm": rotor, "mount_center_mm": mount, "bolt_centers_mm": bolt_centers,
            "bolt_spacing_mm": pitch, "pattern_source": PATTERN_SOURCE, "fit": "not_evaluated",
        }
    return {"sides": parts, "primitives": primitives}
