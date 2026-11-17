"""Wheel-relative brake envelopes and mounting references."""
import math
from typing import Literal

from pydantic import Field, model_validator, model_serializer

from .geometry import add, scale, sub, unit
from .tubing import _at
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
    # None follows the fork/stay. A saved numeric value remains a manual polar angle.
    caliper_angle_deg: float | None = Field(default=None, ge=-180, le=180)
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
                defaults = DiscBrake(adapter=True) if side == "front" else DiscBrake()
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


def disc_mount_host(side, brake, geometry, front_end=None):
    """Mount station is measured from the axle along the fork or left stay.

    Rear flat mounts use the chainstay; post/IS use the seatstay. Follow the
    actual stay centerline when modeled, including bends and slider movement.
    Lateral seating remains the explicitly declared mount inset.
    """
    axle = geometry['points'][side + '_axle']
    if side == 'front':
        host = 'fork_left'
        blade = next((p for p in (front_end or {}).get('primitives', []) if p['id'] == 'fork_blade_left'), None)
        if blade:
            base = blade['end_mm']
            direction = unit(sub(blade['start_mm'], base))
            station = sum(a*b for a,b in zip(sub(axle, base), direction)) + brake.mount_radius_mm
            center = add(base, scale(direction, station))
        else:
            direction = unit(sub(geometry['points']['fork_crown'], axle))
            center = add(axle, scale(direction, brake.mount_radius_mm))
    else:
        host = 'chain_left' if brake.mount_family == 'flat_mount' else 'seat_left'
        stay = (geometry.get('rear_triangle') or {}).get('stays', {}).get(host)
        if stay:
            path = stay['segments']
            center, direction = _at(path, max(0, path[-1]['s1_mm'] - brake.mount_radius_mm))
            direction = scale(direction, -1)
        else:
            target = geometry['points']['bb' if host == 'chain_left' else 'seat_top']
            direction = unit(sub(target, axle))
            center = add(axle, scale(direction, brake.mount_radius_mm))
    # The mount pattern is in the rotor plane, even on a laterally shaped stay.
    axis = unit([direction[0], 0, direction[2]])
    return host, center, axis


def resolve_brakes(brakes, geometry, wheels, front_end=None):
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
        host, host_center, host_axis = disc_mount_host(side, brake, geometry, front_end)
        if side == 'front':
            host_center[1] = hub_left
        # A generic trailing caliper: its long side is 30 degrees from the host,
        # rather than the old near-perpendicular fork default. This is a study
        # envelope, not a standard-specific OEM installation drawing.
        angle = brake.caliper_angle_deg
        if angle is None:
            angle = (math.degrees(math.atan2(host_axis[2], host_axis[0])) + 60 + 180) % 360 - 180
        a = math.radians(angle)
        radial = [math.cos(a), 0, math.sin(a)]
        lateral = [0, 1, 0]
        tangent = [-radial[2], 0, radial[0]]

        def point(r, y):
            return add(add(axle, scale(radial, r)), [0, y, 0])

        def box(role, center, dimensions, x_axis=None, z_axis=None):
            primitives.append(dict(id=f"{side}_{role}", kind="oriented_box", center_mm=center,
                                   x_axis=x_axis or radial, y_axis=lateral, z_axis=z_axis or tangent, dimensions_mm=dimensions))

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
        mount = [host_center[0], mount_y, host_center[2]]
        bolt_centers = [add(mount, scale(host_axis, sign*pitch/2)) for sign in (-1, 1)]
        box("mount", mount, [8, 6, pitch+12], [host_axis[2], 0, -host_axis[0]], host_axis)
        cheek_y = rotor_y + math.copysign(gap/2 + caliper.cheek_thickness_mm/2, mount_y - rotor_y)
        cheek_center = point(radius+5-caliper.radial_length_mm/2, cheek_y)
        order = 1 if sum(a*b for a,b in zip(host_axis, tangent)) >= 0 else -1
        for index, (sign, bolt) in enumerate(zip((-1, 1), bolt_centers)):
            end = add(cheek_center, scale(tangent, sign*order*(caliper.tangential_width_mm/2-3)))
            delta = [end[0]-bolt[0], 0, end[2]-bolt[2]]
            length = math.hypot(delta[0], delta[2])
            axis = scale(delta, 1/length) if length > 1e-9 else radial
            box(f"caliper_ear_{index}", scale(add(bolt, end), .5),
                [length+6, abs(cheek_y-mount_y)+6, 6], axis, [-axis[2], 0, axis[0]])
        if brake.adapter:
            box("adapter", add(mount, scale([host_axis[2], 0, -host_axis[0]], -8)),
                [8, abs(cheek_y-mount_y)+6, pitch+12], [host_axis[2], 0, -host_axis[0]], host_axis)
        parts[side] = {
            "rotor_center_mm": rotor, "mount_center_mm": mount, "bolt_centers_mm": bolt_centers,
            "bolt_spacing_mm": pitch, "pattern_source": PATTERN_SOURCE, "fit": "not_evaluated",
            "mount_host": host, "mount_axis": host_axis, "host_center_mm": host_center,
            "caliper_angle_deg": angle, "placement": "automatic" if brake.caliper_angle_deg is None else "manual",
        }
    return {"sides": parts, "primitives": primitives}
