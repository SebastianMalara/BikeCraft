"""Preliminary discrete chain and belt sizing in the frame reference."""
import math
from typing import Literal

from pydantic import Field, StrictInt, field_validator, model_validator

from .models import StrictModel


class GatesBeltConfig(StrictModel):
    product_line: Literal["CDX", "CDX:BLACK", "CDX:EXP", "CDX:SL", "CDC", "CDN", "ST"]
    belt_part_number: str | None = Field(default=None, exclude_if=lambda value: value is None)
    front_sprocket_part_number: str | None = Field(default=None, exclude_if=lambda value: value is None)
    rear_sprocket_part_number: str | None = Field(default=None, exclude_if=lambda value: value is None)
    front_mount: str | None = Field(default=None, exclude_if=lambda value: value is None)
    rear_mount: str | None = Field(default=None, exclude_if=lambda value: value is None)
    frame_test_passed: bool | None = Field(default=None, exclude_if=lambda value: value is None)
    frame_opening: Literal["none", "frame_split", "splittable_stay", "elevated_chainstay", "unknown"] | None = Field(
        default=None, exclude_if=lambda value: value is None
    )
    tensioner_kind: Literal["none", "sliding_dropout", "horizontal_dropout", "eccentric_bb", "eccentric_hub", "unknown"] | None = Field(
        default=None, exclude_if=lambda value: value is None
    )
    adjustment_shorter_mm: float | None = Field(default=None, ge=0, le=200, exclude_if=lambda value: value is None)
    adjustment_longer_mm: float | None = Field(default=None, ge=0, le=200, exclude_if=lambda value: value is None)
    application: Literal[
        "urban", "commuter", "mtb", "gravel", "trekking", "cargo",
        "tandem", "single_speed", "igh", "gearbox", "mid_motor_ebike", "hub_motor_ebike"
    ] | None = Field(default=None, exclude_if=lambda value: value is None)
    motor_torque_nm: float | None = Field(default=None, ge=0, le=300, exclude_if=lambda value: value is None)

    @field_validator("adjustment_shorter_mm", "adjustment_longer_mm", "motor_torque_nm", mode="before")
    @classmethod
    def reject_boolean_numbers(cls, value):
        if isinstance(value, bool):
            raise ValueError("Gates belt numeric parameters must not be boolean")
        return value


class DriveSizing(StrictModel):
    mode: Literal["derailleur", "single_speed", "belt"] = "derailleur"
    extra_pairs: StrictInt | None = Field(default=None, ge=-10, le=10)
    belt_pitch_mm: float = Field(default=11, gt=5, lt=30)
    belt_teeth: list[StrictInt] = Field(default_factory=list, max_length=30)
    gates: GatesBeltConfig | None = Field(default=None, exclude_if=lambda value: value is None)

    @field_validator("belt_pitch_mm", mode="before")
    @classmethod
    def reject_boolean_pitch(cls, value):
        if isinstance(value, bool):
            raise ValueError("Belt pitch must be numeric")
        return value

    @field_validator("belt_teeth")
    @classmethod
    def valid_belts(cls, teeth):
        if any(not 8 <= n <= 1000 for n in teeth) or len(set(teeth)) != len(teeth):
            raise ValueError("Belt tooth counts must be distinct integers from 8 to 1000")
        return teeth

    @model_validator(mode="after")
    def gates_requires_belt_mode(self):
        if self.gates and self.mode != "belt":
            raise ValueError("Gates selection requires belt sizing mode")
        return self


def _travel(frame, rear):
    distance = math.hypot(rear[0], rear[2])
    if frame.rear_triangle and frame.rear_triangle.dropouts.mode == "slider":
        dropout = frame.rear_triangle.dropouts
        lo = -rear[0] + dropout.slider_min_mm - dropout.slider_position_mm
        hi = -rear[0] + dropout.slider_max_mm - dropout.slider_position_mm
        if lo > 0:
            return {"kind": "slider", "min_mm": math.hypot(lo, rear[2]), "max_mm": math.hypot(hi, rear[2])}
    return {"kind": "fixed", "min_mm": distance, "max_mm": distance}


def _pitches(distance, front, rear, r1, r2, pitch, offset=0):
    difference = r1 - r2
    angle = math.asin(difference / distance)
    tangent = math.sqrt((distance - difference) * (distance + difference))
    return 2 * math.hypot(tangent, offset) / pitch + (front + rear) / 2 + (front - rear) * angle / math.pi


def _fit(count, pitch, minimum_center, at, distance, travel):
    lo, hi = minimum_center, count * pitch
    target = None
    if count > at(lo):
        for _ in range(60):
            mid = (lo + hi) / 2
            if at(mid) < count:
                lo = mid
            else:
                hi = mid
        target = (lo + hi) / 2
    return {
        "center_distance_mm": target,
        "delta_mm": None if target is None else target-distance,
        "within_travel": target is not None and travel["min_mm"]-1e-7 <= target <= travel["max_mm"]+1e-7,
        "shorter_travel_mm": None if target is None else target-travel["min_mm"],
        "longer_travel_mm": None if target is None else travel["max_mm"]-target,
    }


def resolve_sizing(spec, frame, rear_axle):
    settings = spec.sizing or DriveSizing()
    mode = settings.mode
    if mode == "derailleur":
        front = max(range(len(spec.chainrings)), key=lambda i: spec.chainrings[i].teeth)
        rear = max(range(len(spec.cassette)), key=lambda i: spec.cassette[i].teeth)
    else:
        front, rear = spec.selected_chainring, spec.selected_cog
    ring, cog = spec.chainrings[front], spec.cassette[rear]
    f, r = ring.teeth, cog.teeth
    offset = ring.chainline_mm - cog.chainline_mm
    distance = math.hypot(rear_axle[0], rear_axle[2])
    travel = _travel(frame, rear_axle)
    base = dict(mode=mode, chainring_index=front, cog_index=rear, front_teeth=f, rear_teeth=r,
                center_distance_mm=distance, chainline_offset_mm=offset, travel=travel)
    if mode != "belt":
        pitch = spec.chain_pitch_mm
        r1, r2 = (pitch / (2 * math.sin(math.pi / n)) for n in (f, r))
        if distance <= r1 + r2:
            return {**base, "status": "overlapping_sprockets"}
        def at(c):
            return _pitches(c, f, r, r1, r2, pitch, offset)

        estimate = at(distance)
        minimum = 2 * math.ceil((estimate - 1e-10) / 2)
        extra = settings.extra_pairs if settings.extra_pairs is not None else int(mode == "derailleur")
        count = minimum + 2 * extra
        result = {**base, "status": "below_minimum" if count < minimum else "estimate",
                  "pitch_mm": pitch, "estimated_pitches": estimate, "minimum_links": minimum,
                  "extra_pairs": extra, "links": count, "length_mm": count * pitch}
        if mode == "single_speed":
            result["fixed_chain_fit"] = _fit(count, pitch, r1+r2, at, distance, travel) if abs(offset) <= 1e-6 else None
        return result

    if settings.gates:
        return _resolve_gates(settings.gates, frame, base)

    pitch = settings.belt_pitch_mm
    if abs(offset) > 1e-6:
        return {**base, "status": "not_coplanar", "candidates": []}
    r1, r2 = (n * pitch / math.tau for n in (f, r))
    if distance <= r1 + r2:
        return {**base, "status": "overlapping_sprockets", "candidates": []}

    def at(c):
        return _pitches(c, f, r, r1, r2, pitch)

    nominal = at(distance)
    rounded = round(nominal)
    theoretical = [rounded] if abs(nominal-rounded) <= 1e-10 else [math.floor(nominal), math.ceil(nominal)]
    teeth = settings.belt_teeth or theoretical
    candidates = [
        {"teeth": n, "length_mm": n*pitch, **_fit(n, pitch, r1+r2, at, distance, travel)}
        for n in sorted(teeth)
    ]
    return {**base, "status": "estimate", "pitch_mm": pitch, "nominal_teeth": nominal,
            "candidate_basis": "supplied" if settings.belt_teeth else "theoretical",
            "candidates": candidates}


def _gates_application(config, rear_teeth, uses_cdn_sprocket):
    app, line = config.application, config.product_line
    pedal = ("urban", "commuter", "single_speed", "igh", "hub_motor_ebike")
    if app is None:
        return None
    if app in ("gravel", "tandem", "cargo"):
        return None  # The exact Gates application category is required.
    if line in ("CDN", "ST") or uses_cdn_sprocket:
        return app in pedal and rear_teeth >= 22
    if line == "CDC":
        if rear_teeth < 20:
            return False
        if app == "mid_motor_ebike":
            if config.motor_torque_nm is not None and config.motor_torque_nm > 75:
                return False
            if config.frame_test_passed is False:
                return False
            return None if config.motor_torque_nm is None else config.frame_test_passed
        return app in (*pedal, "gearbox")
    if rear_teeth < 19:
        return False
    if app == "mid_motor_ebike":
        # Gates can approve drives above 100 Nm case by case.
        return True if config.motor_torque_nm is not None and config.motor_torque_nm <= 100 else None
    return True


def _resolve_gates(config, frame, base):
    from .catalog import load_catalog

    line = config.product_line
    belt_line = "CDX" if line.startswith("CDX") else line
    supported_lines = {
        "CDX": {"CDX", "CDN"},
        "CDN": {"CDN", "CDX"},
        "CDC": {"CDC"},
        "ST": {"ST"},
    }[belt_line] | {line}
    profile = "side_track" if line == "ST" else "center_track"
    distance, offset = base["center_distance_mm"], base["chainline_offset_mm"]
    f, r = base["front_teeth"], base["rear_teeth"]
    travel = base["travel"]
    checks = {}

    def check(key, passed, reason):
        status = "unknown" if passed is None else "compatible" if passed else "incompatible"
        checks[key] = {"status": status, "reason": reason}

    def aggregate():
        statuses = {check["status"] for check in checks.values()}
        if "incompatible" in statuses:
            return "incompatible"
        return "unknown" if "unknown" in statuses else "verified"

    catalog = [record for record in load_catalog()["components"] if record["brand"] == "Gates"]
    belts = [row for row in catalog if row["kind"] == "belt"
             and row["drivetrain"]["product_line"] == belt_line
             and (config.belt_part_number is None or config.belt_part_number == row["sku"])]
    check("belt", bool(belts), "Belt part number must belong to the selected line.")
    selected = {}
    uses_cdn_sprocket = False
    for position, sku, observed, teeth in (
        ("front", config.front_sprocket_part_number, config.front_mount, f),
        ("rear", config.rear_sprocket_part_number, config.rear_mount, r),
    ):
        row = next((row for row in catalog if row["kind"] == "belt_sprocket"
                    and row["sku"] == sku and row["interfaces"]["position"] == position), None)
        passed = None
        if row:
            selected[position] = row["id"]
            metadata = row["drivetrain"]
            uses_cdn_sprocket |= metadata["product_line"] == "CDN"
            published_width = row.get("dimensions_mm", {}).get("bb_width")
            if (metadata["product_line"] not in supported_lines or metadata["tracking_profile"] != profile
                    or metadata["teeth"] != teeth or (published_width is not None and frame.bb_width != published_width)):
                passed = False
            elif observed is not None:
                passed = observed == row["interfaces"].get("mount")
        elif sku is not None:
            passed = False
        check(position + "_sprocket", passed, "Confirm the Gates sprocket, modeled tooth count and mounting interface.")

    opening = config.frame_opening
    check("frame_opening", True if opening in ("frame_split", "splittable_stay") else False if opening == "none" else None,
          "The continuous belt requires a confirmed opening in the rear triangle.")
    check("beltline", abs(offset) <= 1e-6, "Modeled front and rear beltlines must be coplanar.")
    check("application", _gates_application(config, r, uses_cdn_sprocket), "Check the selected product line against Gates application limits.")

    mechanism = config.tensioner_kind
    if mechanism is None and travel["kind"] == "slider":
        mechanism = "sliding_dropout"
    lo = hi = None
    if mechanism == "none":
        lo = hi = distance
    elif mechanism == "sliding_dropout" and travel["kind"] == "slider":
        lo, hi = travel["min_mm"], travel["max_mm"]
    elif mechanism not in (None, "unknown") and config.adjustment_shorter_mm is not None and config.adjustment_longer_mm is not None:
        lo, hi = (distance - config.adjustment_shorter_mm, distance + config.adjustment_longer_mm)
    check("tensioner", None if lo is None else mechanism != "none",
          "Confirm a tensioning mechanism and its usable center-distance range.")

    pitch = 11
    radii = [n * pitch / math.tau for n in (f, r)]
    candidates = []
    geometry_ok = abs(offset) <= 1e-6 and distance > sum(radii)
    if geometry_ok:
        def at(center):
            return _pitches(center, f, r, *radii, pitch)

        for row in sorted(belts, key=lambda row: row["drivetrain"]["teeth"]):
            n = row["drivetrain"]["teeth"]
            bounds = travel if lo is None else {"min_mm": lo, "max_mm": hi}
            candidate = _fit(n, pitch, sum(radii), at, distance, bounds)
            target = candidate["center_distance_mm"]
            adequate = None if lo is None else target is not None and lo <= target - 10 + 1e-7 and hi >= target + 2 - 1e-7
            candidates.append({**candidate, "teeth": n, "length_mm": row["dimensions_mm"]["pitch_length"],
                               "id": row["id"], "part_number": row["sku"],
                               "within_travel": None if lo is None else candidate["within_travel"],
                               "shorter_travel_mm": None if lo is None else candidate["shorter_travel_mm"],
                               "longer_travel_mm": None if lo is None else candidate["longer_travel_mm"],
                               "tensioning_range_ok": adequate})
    travel_fit = any(c["tensioning_range_ok"] for c in candidates) if lo is not None and candidates else None
    check("center_distance_and_travel", False if distance <= sum(radii) else travel_fit,
          "At nominal center distance, allow 10 mm shorter for installation and 2 mm longer for tensioning.")
    return {**base, "status": aggregate(), "pitch_mm": pitch, "candidate_basis": "gates_catalog",
            "candidates": candidates, "gates": {"product_line": line, "belt_line": belt_line,
                                               "sprockets": selected, "checks": checks}}
