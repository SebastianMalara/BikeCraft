"""Versioned documents; legacy migration preserves geometry, not invented provenance."""
from typing import Annotated, Literal

from pydantic import ConfigDict, Field, field_validator, model_validator, with_config
from pydantic.json_schema import SkipJsonSchema
from typing_extensions import NotRequired, TypedDict
from .models import FrameSpec, StrictModel
from .annotations import AnnotationList
from .appearance import Appearance
from .inspection import Inspection
from .saved_numbers import SavedNumber, SavedRange


class Units(StrictModel):
    length: Literal['mm']
    angle: Literal['deg']


class Conventions(StrictModel):
    coordinates: Literal['bb_origin_x_forward_y_left_z_up']
    seat_angle_reference: Literal['bb_to_seat_top_chord']


class FieldEvidence(StrictModel):
    basis: Literal['declared', 'assumed', 'imported', 'measured', 'catalog']
    reference: str | None = None
    note: str = ''

    @model_validator(mode='after')
    def require_reference(self):
        if self.basis in {'imported','measured','catalog'} and not (self.reference or '').strip():
            raise ValueError('Imported, measured and catalog evidence requires a reference')
        return self


# Numeric geometric fields only; names and tube assignments are not scalar locks.
NUMERIC_GEOMETRY_FIELDS = frozenset({
    'reach', 'stack', 'head_angle', 'head_length', 'seat_angle', 'seat_length',
    'chainstay', 'bb_drop', 'rear_old', 'bb_width', 'bb_od', 'bb_bore',
    'head_od', 'head_upper_od', 'head_id', 'seat_od', 'seat_wall', 'seat_bend_height',
    'seat_bend_offset', 'seat_joint_inset', 'seat_stay_drop', 'top_joint_inset', 'down_joint_inset', 'fork_length',
    'fork_offset', 'lower_headset_stack', 'front_bsd', 'front_tire_height',
    'rear_bsd', 'rear_tire_height', 'rear_tire_width',
})


class GeometryConstraints(StrictModel):
    mode: Literal['reach_stack', 'effective_top_tube_stack', 'effective_top_tube_angle',
                  'front_center_head_length', 'handlebar_xy', 'handlebar_distances', 'hand_polar'] = 'reach_stack'
    locked_fields: list[str] = Field(default_factory=list)
    frame_locked: bool = False
    rear_mode: Literal['chainstay', 'rear_horizontal', 'rear_wheel_gap', 'rear_axle_seat_direct', 'rear_axle_seat_horizontal'] = 'chainstay'
    bb_mode: Literal['bb_drop', 'bb_height', 'pedal_axle_height'] = 'bb_drop'

    @field_validator('locked_fields')
    @classmethod
    def valid_locks(cls, fields):
        if len(fields) != len(set(fields)) or set(fields) - NUMERIC_GEOMETRY_FIELDS:
            raise ValueError('Locks must be unique numeric geometry field names')
        return fields


class AppliedSpecialFrame(StrictModel):
    family: Literal['tandem','long_john']
    variant: Literal['diamond','step-through','mixte','branched']
    configuration: dict


DimensionId = Literal[
    'effective_top_tube', 'top_tube', 'stack', 'reach', 'seat_length', 'head_length',
    'lower_headset_stack', 'fork_length', 'fork_offset', 'bb_drop', 'chainstay',
    'wheelbase', 'front_center', 'trail', 'seat_angle', 'head_angle',
]
DimensionStep = Annotated[int, Field(strict=True, ge=-20, le=20)]

# Embedded parts are snapshots rather than fields in the geometry evidence map.
# member_materials is a sparse validated map outside FIELDS: no evidence is written for it.
GEOMETRY_EVIDENCE_FIELDS = tuple(name for name in FrameSpec.model_fields if name not in ('parts_used', 'member_materials'))


StudyDimensions = Annotated[dict[str, SavedNumber], Field(max_length=19)]
ClosedStudy = ConfigDict(extra='forbid', allow_inf_nan=False)


@with_config(ClosedStudy)
class SavedTandem(TypedDict):
    configuration: StudyDimensions


@with_config(ClosedStudy)
class SavedLongJohn(TypedDict):
    configuration: StudyDimensions
    handlebar_deg: Annotated[SavedNumber, SavedRange(-70, 70)]


@with_config(ClosedStudy)
class SavedLongtailInputs(TypedDict):
    configuration: StudyDimensions
    geometry: NotRequired[StudyDimensions]


@with_config(ClosedStudy)
class SavedLongtailPreset(TypedDict):
    source: Literal['preset']
    preset: SavedLongtailInputs
    project: NotRequired[SavedLongtailInputs]


@with_config(ClosedStudy)
class SavedLongtailProject(TypedDict):
    source: Literal['project']
    preset: NotRequired[SavedLongtailInputs]
    project: SavedLongtailInputs


PowerUnitKind = Literal['mid_drive', 'gearbox', 'motor_gearbox']
PowerBatteryMount = Literal['none', 'downtube_inner', 'downtube_outer', 'rear_rack']
MountCoordinate = Annotated[SavedNumber, SavedRange(-1000, 1000)]
MountPoint = Annotated[list[MountCoordinate], Field(min_length=3, max_length=3)]


@with_config(ClosedStudy)
class PowerMountPair(TypedDict):
    unit_mm: MountPoint
    frame_mm: MountPoint


PowerMountPairs = (
    Annotated[list[PowerMountPair], Field(max_length=0)]
    | Annotated[list[PowerMountPair], Field(min_length=2, max_length=8)]
)


@with_config(ClosedStudy)
class PowerUnitConfiguration(TypedDict, total=False):
    kind: PowerUnitKind
    housing_length_mm: Annotated[SavedNumber, SavedRange(60, 500)]
    housing_width_mm: Annotated[SavedNumber, SavedRange(40, 250)]
    housing_height_mm: Annotated[SavedNumber, SavedRange(50, 320)]
    housing_center_x_mm: Annotated[SavedNumber, SavedRange(-150, 150)]
    housing_center_z_mm: Annotated[SavedNumber, SavedRange(-150, 150)]
    rotation_deg: Annotated[SavedNumber, SavedRange(-90, 90)]
    output_x_mm: Annotated[SavedNumber, SavedRange(-180, 180)]
    output_z_mm: Annotated[SavedNumber, SavedRange(-180, 180)]
    output_chainline_mm: Annotated[SavedNumber, SavedRange(15, 120)]
    battery_mount: PowerBatteryMount
    battery_length_mm: Annotated[SavedNumber, SavedRange(80, 650)]
    battery_width_mm: Annotated[SavedNumber, SavedRange(25, 200)]
    battery_height_mm: Annotated[SavedNumber, SavedRange(25, 250)]
    battery_station_pct: Annotated[SavedNumber, SavedRange(0, 100)]
    battery_gap_mm: Annotated[SavedNumber, SavedRange(0, 120)]
    mount_tolerance_mm: Annotated[SavedNumber, SavedRange(0.05, 5)]
    mount_pairs: PowerMountPairs
    source: Annotated[str, Field(max_length=300)]


@with_config(ClosedStudy)
class SavedPowerUnit(TypedDict):
    configuration: PowerUnitConfiguration


@with_config(ClosedStudy)
class SavedStudies(TypedDict, total=False):
    long_john: SavedLongJohn
    longtail: SavedLongtailPreset | SavedLongtailProject
    tandem: SavedTandem
    power_unit: SavedPowerUnit


@with_config(ClosedStudy)
class HeadsetStandard(TypedDict, total=False):
    upper: Literal['IS41/28.6', 'IS42/28.6', 'ZS44/28.6', 'EC34/28.6', 'EC44/28.6', 'ZS56/28.6']
    lower: Literal[
        'IS41/30', 'IS42/30', 'IS47/33', 'IS52/40', 'IS52/30', 'ZS44/30', 'ZS55/40', 'ZS56/40',
        'ZS56/30', 'EC34/30', 'EC44/30', 'EC44/33', 'EC44/40', 'EC49/40', 'EC49/30',
    ]


class SpecDocument(StrictModel):
    schema_version: Literal[1]
    units: Units
    conventions: Conventions
    geometry: FrameSpec
    size_family: dict | None = Field(default=None, exclude_if=lambda value: value is None)
    special_frame: AppliedSpecialFrame | None = Field(default=None, exclude_if=lambda value: value is None)
    appearance: Appearance = Field(default_factory=Appearance, exclude_if=Appearance.empty)
    dimension_layout: dict[DimensionId, DimensionStep] = Field(default_factory=dict, exclude_if=lambda layout: not layout)
    drawing_annotations: AnnotationList = Field(default_factory=list, exclude_if=lambda rows: not rows)
    inspection: Inspection = Field(default_factory=Inspection, exclude_if=Inspection.empty)
    constraints: GeometryConstraints = Field(default_factory=GeometryConstraints)
    evidence: dict[str, FieldEvidence] = Field(default_factory=dict)
    studies: SavedStudies | SkipJsonSchema[None] = Field(default_factory=lambda: None, exclude_if=lambda value: value is None)
    headset_standard: HeadsetStandard | SkipJsonSchema[None] = Field(default_factory=lambda: None, exclude_if=lambda value: not value)
    origin_format: Literal['native_v1', 'legacy_v0.1', 'tabular_csv', 'bikecad_bcad'] = 'native_v1'

    @model_validator(mode='before')
    @classmethod
    def restore_declared_zero_inset(cls, value):
        if isinstance(value, dict) and isinstance(value.get('geometry'), dict):
            fields = value.get('evidence')
            evidence = fields.get('seat_joint_inset') if isinstance(fields, dict) else None
            if ('seat_joint_inset' not in value['geometry'] and isinstance(evidence, dict)
                    and evidence.get('basis') not in (None, 'assumed')):
                return {**value, 'geometry': {**value['geometry'], 'seat_joint_inset': 0}}
        return value

    @field_validator('studies', 'headset_standard', mode='before')
    @classmethod
    def saved_metadata_is_an_object(cls, value):
        if value is None:
            raise ValueError('Saved metadata must be an object')
        return value

    @field_validator('schema_version', mode='before')
    @classmethod
    def strict_version(cls, value):
        if type(value) is not int or value != 1:
            raise ValueError('Unsupported schema_version; expected integer 1')
        return value

    @model_validator(mode='after')
    def complete_evidence(self):
        if not self.geometry.has_down_tube and any(mark.tube == 'down_tube' for mark in self.appearance.marks):
            raise ValueError('The standard down tube is absent from this topology')
        unknown=set(self.evidence)-set(GEOMETRY_EVIDENCE_FIELDS)
        if unknown: raise ValueError(f'Evidence references unknown fields: {sorted(unknown)}')
        # Copy first: never mutate an evidence mapping owned by the caller.
        evidence=dict(self.evidence)
        for name in GEOMETRY_EVIDENCE_FIELDS:
            optional_absent = (
                (name == 'tube_overrides' and not self.geometry.tube_overrides)
                or (name in {'seat_sleeve', 'seat_sleeve_lower', 'seat_slot'} and getattr(self.geometry, name) is None)
                or (name == 'gussets' and not self.geometry.gussets)
                or (name == 'rear_triangle' and self.geometry.rear_triangle is None)
                or (name == 'seat_stay_drop' and not self.geometry.seat_stay_drop)
                or (name == 'head_upper_od' and self.geometry.head_upper_od is None)
                or (name == 'topology' and self.geometry.topology is None)
                or (name == 'longtail' and self.geometry.longtail is None)
                or (name == 'tandem_variant' and self.geometry.tandem_variant is None)
                or (name == 'joining' and self.geometry.joining is None)
                or (name == 'bb_standard' and self.geometry.bb_standard is None)
                or (name == 'front_cargo' and self.geometry.front_cargo is None)
            )
            if optional_absent and name not in evidence:
                continue
            if name not in evidence:
                explicit=name in self.geometry.model_fields_set
                evidence[name]=FieldEvidence(
                    basis='declared' if explicit else 'assumed',
                    note='Provided value; not independently verified.' if explicit else 'Demonstration default; not a measured dimension.')
        self.evidence=evidence
        return self


def from_geometry(geometry: FrameSpec, *, origin_format='native_v1', evidence=None):
    return SpecDocument(schema_version=1,units=Units(length='mm',angle='deg'),
        conventions=Conventions(coordinates='bb_origin_x_forward_y_left_z_up',seat_angle_reference='bb_to_seat_top_chord'),
        geometry=geometry,evidence={key: value for key, value in (evidence or {}).items() if key not in ('parts_used', 'member_materials')},
        origin_format=origin_format)


def load_document(payload: dict) -> SpecDocument:
    if not isinstance(payload,dict): raise ValueError('A specification must be a JSON object')
    if 'schema_version' in payload:
        return SpecDocument.model_validate(payload)
    # Legacy is strict too: unknown wrapper fields cannot silently fall back to defaults.
    return from_geometry(FrameSpec.model_validate(payload),origin_format='legacy_v0.1')


def normalize_document(payload: dict):
    document=load_document(payload)
    return {'document':document.model_dump(),
            'migrated':'schema_version' not in payload,
            'assumed_fields':sorted(k for k,v in document.evidence.items() if v.basis=='assumed'),
            'warnings':['Migration preserves the legacy BB-to-seat-top chord interpretation of seat_angle.',
                        'Evidence is a recorded claim; references are not independently verified by normalization.']}


def compare_documents(before: dict, after: dict):
    a,b=load_document(before),load_document(after)
    ga,gb=a.geometry.model_dump(),b.geometry.model_dump()
    geometry_changes=[{'field':key,'before':ga.get(key),'after':gb.get(key)} for key in GEOMETRY_EVIDENCE_FIELDS if ga.get(key)!=gb.get(key)]
    ma,mb=ga.get('member_materials') or {},gb.get('member_materials') or {}
    material_changes=[{'field':'member_materials','before':ma,'after':mb}] if ma!=mb else []
    evidence_changes=[{'field':key,'before':a.evidence[key].model_dump() if key in a.evidence else None,'after':b.evidence[key].model_dump() if key in b.evidence else None}
                      for key in GEOMETRY_EVIDENCE_FIELDS if a.evidence.get(key)!=b.evidence.get(key)]
    ca,cb=a.constraints.model_dump(),b.constraints.model_dump()
    constraints_changes=[{'field':key,'before':ca[key],'after':cb[key]} for key in ca if ca[key]!=cb[key]]
    return {**({'drawing_annotations_changed':True} if a.drawing_annotations != b.drawing_annotations else {}),
            **({'appearance_changed':True} if a.appearance != b.appearance else {}),
            **({'inspection_changed':True} if a.inspection != b.inspection else {}),
            'geometry_changes':geometry_changes,'material_changes':material_changes,'evidence_changes':evidence_changes,
            'constraints_changes':constraints_changes,
            'requires_geometry_rebuild':bool(geometry_changes),
            'origin_format_changed':a.origin_format!=b.origin_format}
