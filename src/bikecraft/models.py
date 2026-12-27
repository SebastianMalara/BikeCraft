import json
from functools import lru_cache
from pathlib import Path
from typing import Annotated, Any, Literal
from pydantic import BaseModel, ConfigDict, Field, WithJsonSchema, model_validator


class StrictModel(BaseModel):
    model_config = ConfigDict(extra="forbid", allow_inf_nan=False)


class Tube(StrictModel):
    """Straight circular stock in mm, oriented as declared by its source."""
    code: str
    family: str
    od: float = Field(gt=0)
    length: float = Field(gt=0)
    thickness: tuple[float, float, float]
    lengths: tuple[float, float, float, float, float]
    source_id: str
    source_page: int | None = Field(default=None, gt=0, exclude_if=lambda value: value is None)
    transition_model: Literal["linear_assumption"] = "linear_assumption"

    @model_validator(mode="after")
    def physical(self):
        if any(x <= 0 or 2*x >= self.od for x in self.thickness):
            raise ValueError("Wall thickness must be positive and below outer radius")
        if any(x < 0 for x in self.lengths) or abs(sum(self.lengths)-self.length) > .01:
            raise ValueError("Butt lengths must sum to stock length")
        return self


class TubeAssignment(StrictModel):
    code: str
    trim_start: float = Field(default=0, ge=0)
    reverse: bool = False
    revision: Annotated[
        Annotated[int, Field(strict=True, ge=1, le=2**64 - 1)] | None,
        WithJsonSchema({"type": ["integer", "null"], "minimum": 1}),
    ] = Field(default_factory=lambda: None, title="Library Revision", exclude_if=lambda value: value is None)


# Advertise the portable envelope inline as Rust does. The core validates the
# snapshot contents and their link to the assignment.
PartsUsed = Annotated[
    dict[str, dict[str, Any]],
    WithJsonSchema({
        "type": "object",
        "additionalProperties": {
            "type": "object",
            "additionalProperties": False,
            "required": ["origin", "part"],
            "properties": {
                "origin": {"enum": ["user", "community"]},
                "part": {
                    "type": "object",
                    "required": ["format", "format_version", "record", "sources"],
                    "properties": {
                        "format": {"const": "bikecraft.part"},
                        "format_version": {"const": 1},
                        "record": {"type": "object"},
                        "sources": {"type": "array", "items": {"type": "object"}},
                    },
                },
            },
        },
    }),
]


from .tubing import TubeOverride
from .rear_triangle import RearTriangle
from .frame_topology import FrameTopology
from .longtail_configuration import LongtailConfiguration


class SeatSleeve(StrictModel):
    length_mm: float = Field(ge=5, le=300)
    wall_mm: float = Field(ge=.2, le=10)
    setback_mm: float = Field(default=0, ge=0, le=300)
    radial_gap_mm: float = Field(default=0, ge=0, le=5)


class FrontCargo(StrictModel):
    family: Literal['long_john', 'wheel_deck']
    variant: Literal['diamond', 'step-through', 'mixte', 'branched']


@lru_cache(maxsize=1)
def bb_standards():
    """The sourced bottom bracket shell standards (#228), by id."""
    table = json.loads((Path(__file__).parent / 'data' / 'bb_standards.json').read_text(encoding='utf-8'))
    return {entry['id']: entry for entry in table['standards']}


class FrameSpec(StrictModel):
    name: str = "Albarda 3 M - reference"
    reach: float = Field(default=382, gt=100, lt=2400)
    stack: float = Field(default=600, gt=200, lt=1000)
    head_angle: float = Field(default=69.5, gt=45, lt=90)
    head_length: float = Field(default=155, gt=30, lt=400)
    seat_angle: float = Field(default=74, gt=45, lt=90, description="Legacy BB-to-seat-top chord angle in degrees; differs from upper tangent on a bent tube")
    seat_length: float = Field(default=500, gt=200, lt=800)
    chainstay: float = Field(default=420, gt=200, lt=700)
    bb_drop: float = Field(default=85, ge=-100, le=150)
    rear_old: float = Field(default=142, gt=50, lt=250)
    bb_width: float = Field(default=68, gt=30, lt=150)
    bb_od: float = Field(default=40, gt=20, lt=80)
    bb_bore: float | None = Field(default=None, gt=0, description="Unthreaded CAD bore in mm; default is OD minus 4 mm")
    bb_standard: str | None = Field(default=None, exclude_if=lambda v: v is None,
                                    description="Bottom bracket shell standard id from data/bb_standards.json, or custom; absent for the generic shell (#228)")
    chainstay_layout: Literal["legacy_yoke", "tubular"] = "legacy_yoke"
    head_od: float = Field(default=52, gt=30, lt=90)
    head_upper_od: float | None = Field(default=None, gt=30, lt=90, exclude_if=lambda value: value is None,
                                        description="Upper outside diameter in mm; omitted for a cylindrical head tube")
    head_id: float = Field(default=44, gt=20, lt=80)
    seat_od: float = Field(default=28.6, gt=20, lt=50)
    seat_wall: float = Field(default=0.8, gt=0, lt=5)
    seat_bend_height: float = Field(default=130, gt=20, lt=300)
    seat_bend_offset: float = Field(default=18, gt=-70, lt=70)
    seat_stay_drop: float = Field(default=0, ge=0, allow_inf_nan=False, exclude_if=lambda v: v == 0,
                                 description="Distance along the seat tube below the top tube joint, in mm")
    seat_joint_inset: float = Field(default=40, ge=0, lt=100, description="Distance from the physical seat tube top down its upper straight axis to the top tube joint, in mm")
    top_joint_inset: float = Field(default=25, ge=0, lt=100)
    down_joint_inset: float = Field(default=35, ge=0, lt=100)
    fork_length: float = Field(default=410, gt=200, lt=700)
    fork_offset: float = Field(default=53, ge=0, lt=100)
    lower_headset_stack: float = Field(default=12, ge=0, lt=50)
    front_bsd: float = Field(default=622, gt=100, lt=900)
    front_tire_height: float = Field(default=55.88, gt=10, lt=150)
    rear_bsd: float = Field(default=622, gt=100, lt=900)
    rear_tire_height: float = Field(default=48, gt=10, lt=150)
    rear_tire_width: float | None = Field(default=None, gt=10, lt=150)
    top_tube: TubeAssignment = Field(default_factory=lambda: TubeAssignment(code="ZONL12670", trim_start=15))
    down_tube: TubeAssignment = Field(default_factory=lambda: TubeAssignment(code="ZONA12750", trim_start=10))
    parts_used: PartsUsed = Field(default_factory=dict, exclude_if=lambda value: not value)
    tube_overrides: dict[Literal['top_tube', 'down_tube', 'seat_tube'], TubeOverride] = Field(default_factory=dict, exclude_if=lambda v: not v)
    seat_sleeve: SeatSleeve | None = Field(default=None, exclude_if=lambda v: v is None)
    seat_sleeve_lower: SeatSleeve | None = Field(default=None, exclude_if=lambda v: v is None)
    # #243: validated by the core (seat_slot.rs).
    seat_slot: dict[str, Any] | None = Field(default=None, exclude_if=lambda v: v is None)
    # #244: validated by the core (gusset.rs).
    gussets: list[dict[str, Any]] = Field(default_factory=list, exclude_if=lambda v: not v)
    rear_triangle: RearTriangle | None = Field(default=None, exclude_if=lambda v: v is None)
    topology: FrameTopology | None = Field(default=None, exclude_if=lambda v: v is None)
    tandem_variant: Literal["diamond","step-through","mixte","branched"] | None = Field(default=None, exclude_if=lambda v: v is None)
    front_cargo: FrontCargo | None = Field(default=None, exclude_if=lambda v: v is None)
    longtail: LongtailConfiguration | None = Field(default=None, exclude_if=lambda v: v is None)
    joining: dict[str, Any] | None = Field(default=None, exclude_if=lambda v: v is None,
                                           description="Joining methods per joint; validated by the native core (docs/specs/joining.md)")
    member_materials: dict[Literal['head_tube','chain_left','chain_drive','seat_left','seat_drive','chain_bridge','seat_bridge','steering_column'], Literal['steel','aluminium','titanium','carbon']] = Field(default_factory=dict, exclude_if=lambda v: not v,
                                           description="Per-member material choices for the head tube and the stays; a sparse map outside FIELDS, absent when empty")
    source_id: str = "nordest-albarda3"

    def require_cad(self):
        if self.front_cargo is not None:
            raise ValueError("Front cargo CAD requires modeled steering linkage pivots")

    @property
    def head_diameters(self):
        return self.head_od, self.head_upper_od if self.head_upper_od is not None else self.head_od

    @property
    def has_top_tube(self):
        return self.topology is None or not self.topology.omit_top_tube

    @property
    def has_down_tube(self):
        return self.topology is None or not self.topology.omit_down_tube

    @model_validator(mode="after")
    def physical(self):
        if ((not self.tandem_variant and not self.front_cargo and self.reach >= 700) or
                sum(bool(v) for v in (self.longtail,self.tandem_variant,self.front_cargo)) > 1 or
                (self.tandem_variant and self.topology is None)):
            raise ValueError("Invalid frame family or reach")
        if self.bb_bore is not None and self.bb_bore >= self.bb_od:
            raise ValueError("BB bore must be below shell OD")
        if self.bb_standard not in (None, 'custom'):
            standard = bb_standards().get(self.bb_standard)
            if standard is None:
                raise ValueError(f"Unknown bottom bracket standard {self.bb_standard}.")
            if abs(self.bb_width - standard['width_mm']) > 1e-6 or self.bb_bore is None or abs(self.bb_bore - standard['bore_mm']) > 1e-6:
                raise ValueError(f"A {standard['label']} shell is {standard['width_mm']:g} mm wide with a {standard['bore_mm']:g} mm bore; choose custom to change them.")
        if self.head_id >= min(self.head_diameters):
            raise ValueError("Head tube ID must be below both outside diameters")
        if self.seat_wall*2 >= self.seat_od: raise ValueError("Invalid seat wall")
        if self.chainstay <= abs(self.bb_drop): raise ValueError("Chainstay cannot reach axle height")
        if self.seat_bend_height >= self.seat_length*.7: raise ValueError("Seat bend too high")
        if self.top_joint_inset+self.down_joint_inset >= self.head_length:
            raise ValueError("Head tube junctions cross")
        if self.fork_offset >= self.fork_length: raise ValueError("Fork offset exceeds length")
        if self.topology and self.topology.omit_seat_tube and (
                self.seat_sleeve or self.seat_sleeve_lower or 'seat_tube' in self.tube_overrides):
            raise ValueError("Seat-tube-less topology does not support sleeves or a seat tube override")
        for role, stay in (self.rear_triangle.stays.items() if self.rear_triangle else ()):
            host = stay.start_host
            if host is None:
                continue
            topology = self.topology if self.topology and (self.topology.omit_seat_tube or self.longtail or self.front_cargo or self.tandem_variant) else None
            if topology is None:
                raise ValueError(f"{role}: A stay start host requires a seat-tube-less topology")
            if (host.tube.startswith('rear_') and host.tube != 'rear_axle') or (topology.has_extra_tube(host.tube) and topology.depends_on_rear(host.tube)):
                raise ValueError(f"{role}: A stay start host cannot depend on a declared rear stay")
            if not (host.tube in ('head_tube', 'bb_shell') or (host.tube == 'down_tube' and self.has_down_tube())
                    or (host.tube == 'seat_tube' and (self.longtail or self.front_cargo or self.tandem_variant) and not topology.omit_seat_tube)
                    or topology.has_extra_tube(host.tube)):
                raise ValueError(f"{role}: Stay start host must be head_tube, bb_shell, down_tube or a declared extra tube")
        if self.topology and self.topology.omit_seat_tube and self.seat_stay_drop:
            raise ValueError('Seat stay drop requires a seat tube')
        if 'seat_joint_inset' not in self.model_fields_set and 'seat_tube' in self.tube_overrides:
            from math import dist
            from .geometry import seat_points
            from .tubing import terminal_start
            cap, _ = seat_points(self)
            start = terminal_start(self.tube_overrides['seat_tube'], [0, 0, 0], cap)
            object.__setattr__(self, 'seat_joint_inset', min(self.seat_joint_inset, max(0, dist(cap, start) - .01)))
        if 'seat_joint_inset' not in self.model_fields_set and self.rear_triangle:
            from .geometry import reserve_seat_stays
            object.__setattr__(self, 'rear_triangle', reserve_seat_stays(self))
        if 'seat_joint_inset' not in self.model_fields_set and (self.front_cargo or self.longtail) and self.topology:
            from .geometry import follow_cargo_clamp
            raw = self.model_dump(mode='json')
            follow_cargo_clamp(raw)
            object.__setattr__(self, 'topology', FrameTopology.model_validate(raw['topology']))
        return self
