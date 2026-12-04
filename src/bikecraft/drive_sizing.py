"""Preliminary discrete chain and belt sizing in the frame reference."""
import math
from typing import Literal

from pydantic import Field, StrictInt, field_validator

from .models import StrictModel


class GatesBeltConfig(StrictModel):
    product_line: Literal["CDX", "CDX:BLACK", "CDX:EXP", "CDX:SL", "CDC", "CDN", "ST"]
    belt_part_number: str | None = Field(default=None, exclude_if=lambda value: value is None)
    front_sprocket_part_number: str | None = Field(default=None, exclude_if=lambda value: value is None)
    rear_sprocket_part_number: str | None = Field(default=None, exclude_if=lambda value: value is None)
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
