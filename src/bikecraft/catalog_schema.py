"""Validated catalog records. Published dimensions never imply an exact CAD asset."""
from collections import Counter
from datetime import date
from typing import Annotated, Literal
from pydantic import Field, field_validator, model_validator
from .models import StrictModel, Tube
from .catalog_stay import PairAxis

Name = Annotated[str, Field(min_length=1)]


class Source(StrictModel):
    id: Name
    title: Name
    reviewed_on: date
    url: str | None = None
    sha256: Annotated[str, Field(pattern=r'^[0-9a-f]{64}$')] | None = None
    filename: str | None = None
    page_numbering: str | None = None
    redistribution: str | None = None
    tube_supplier: Literal['generic', 'columbus', 'dedacciai', 'reynolds'] | None = None
    catalog_year: int | None = Field(default=None, ge=1900)
    catalog_status: Literal['current', 'archived'] | None = None
    official: bool | None = None
    publisher: Name | None = None
    published_on: date | None = None

    @model_validator(mode='after')
    def third_party_details(self):
        if self.official is False and not (self.publisher and self.url and self.url.startswith('https://')):
            raise ValueError('Unofficial sources require a publisher and HTTPS URL')
        return self


class PrintedCitation(StrictModel):
    source_id: Name
    printed: Name


class UnofficialValue(StrictModel):
    value: float | list[float]
    note_only: bool
    citations: list[PrintedCitation] = Field(min_length=1)


class ConflictValue(StrictModel):
    value: float
    source_id: Name


class Conflict(StrictModel):
    field: Name
    values: list[ConflictValue] = Field(min_length=2)
    resolution: Name


class AssetDatum(StrictModel):
    """Declared local frame, millimetres; not proof of a physical interface."""
    origin_mm: tuple[float, float, float]
    x_axis: tuple[float, float, float]
    y_axis: tuple[float, float, float]
    z_axis: tuple[float, float, float]

    @model_validator(mode='after')
    def orthonormal(self):
        axes = [self.x_axis, self.y_axis, self.z_axis]
        dot = lambda a, b: sum(x*y for x, y in zip(a, b))
        if any(abs(dot(a, a)-1) > 1e-6 for a in axes) or any(abs(dot(axes[i], axes[j])) > 1e-6 for i, j in ((0,1),(0,2),(1,2))):
            raise ValueError('Asset datum axes must be orthonormal')
        a, b = axes[:2]
        cross = (a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0])
        if dot(cross, axes[2]) < 1-1e-6:
            raise ValueError('Asset datum must be right-handed')
        return self


class AssetProvenance(StrictModel):
    """Metadata describes the file and stated rights, not a vendor accuracy claim."""
    sha256: Annotated[str, Field(pattern=r'^[0-9a-f]{64}$')]
    unit: Literal['mm']
    license_id: Name
    rights_source_id: Name
    attribution: Name
    datum: AssetDatum

    @field_validator('license_id', 'rights_source_id', 'attribution')
    @classmethod
    def nonblank(cls, value):
        if not value.strip():
            raise ValueError('Asset provenance fields must not be blank')
        return value


class InternalDriveFit(StrictModel):
    rear_dropout: list[Name] | None = None
    rear_axle: list[Name] | None = None
    rear_torque_reaction: list[Name] | None = None
    gearbox_mount: list[Name] | None = None
    single_sprocket_pair: bool | None = None
    minimum_primary_ratio: float | None = Field(default=None, gt=0)
    driver_interface: Name | None = None
    compatible_cassette_drivers: list[Name] | None = None
    brake_compatibility: Literal['disc_only', 'disc_or_rim'] | None = None
    min_chainring_teeth: Annotated[int, Field(ge=1, le=255)] | None = None
    max_cassette_teeth: Annotated[int, Field(ge=1, le=255)] | None = None
    max_cassette_teeth_ebike: Annotated[int, Field(ge=1, le=255)] | None = None
    max_rear_sprocket_teeth: Annotated[int, Field(ge=1, le=255)] | None = None
    ebike_supported: bool | None = None
    max_motor_torque_nm: Annotated[float, Field(gt=0)] | None = None
    bb_shell_standard: list[Name] | None = None
    bb_shell_width_mm: tuple[float, float] | None = None
    bb_shell_id_mm: tuple[float, float] | None = None
    bb_shell_id_limit_mm: Annotated[float, Field(gt=0)] | None = None
    bb_chamfer_od_mm: tuple[float, float] | None = None
    bb_chamfer_od_limit_mm: Annotated[float, Field(gt=0)] | None = None
    bb_mount_modes: list[Name] | None = None
    chainring_bcd_mm: Annotated[float, Field(gt=0)] | None = None
    chainring_teeth: Annotated[int, Field(ge=8, le=255)] | None = None
    max_chainrings: Annotated[int, Field(ge=1, le=3)] | None = None


class DrivetrainComponent(StrictModel):
    family: Name
    system_type: Literal['hub', 'cvt_hub', 'gearbox', 'bottom_bracket'] | None = None
    ratio_convention: Literal['output_over_input', 'input_over_output'] | None = None
    ratio_range_percent: float | None = Field(default=None, gt=0)
    first_gear_ratio: float | None = Field(default=None, gt=0, le=100)
    last_gear_ratio: float | None = Field(default=None, gt=0, le=100)
    gear_step_percent: float | None = Field(default=None, gt=0)
    fit: InternalDriveFit | None = None
    ratios: list[Annotated[float, Field(gt=0, le=100)]] | None = Field(default=None, min_length=1, max_length=50)
    gear_count: int | None = Field(default=None, ge=2, le=50)

    mounts: list[Name] | None = None
    rear_speed_options: list[int] | None = None
    clamp_diameters_mm: list[Annotated[float, Field(gt=0)]] | None = None
    cage: Name | None = None
    front_speeds: Annotated[int, Field(ge=0, le=255)] | None = None
    rear_speeds: Annotated[int, Field(ge=0, le=255)] | None = None
    capacity_teeth: Annotated[int, Field(ge=0, le=255)] | None = None
    max_front_difference_teeth: Annotated[int, Field(ge=0, le=255)] | None = None
    largest_ring_min_teeth: Annotated[int, Field(ge=0, le=255)] | None = None
    largest_ring_max_teeth: Annotated[int, Field(ge=0, le=255)] | None = None
    largest_cog_min_teeth: Annotated[int, Field(ge=0, le=255)] | None = None
    largest_cog_max_teeth: Annotated[int, Field(ge=0, le=255)] | None = None
    smallest_cog_min_teeth: Annotated[int, Field(ge=0, le=255)] | None = None
    smallest_cog_max_teeth: Annotated[int, Field(ge=0, le=255)] | None = None
    guide_teeth: Annotated[int, Field(ge=0, le=255)] | None = None
    tension_teeth: Annotated[int, Field(ge=0, le=255)] | None = None
    product_line: Name | None = None
    tracking_profile: Literal['center_track', 'side_track'] | None = None
    teeth: Annotated[int, Field(ge=8, le=1000)] | None = None
    belt_pitch_mm: Annotated[float, Field(gt=0)] | None = None
    belt_teeth_options: list[Annotated[int, Field(ge=8, le=1000)]] | None = None
    min_rear_sprocket_teeth: Annotated[int, Field(ge=8, le=100)] | None = None
    max_motor_torque_nm: Annotated[float, Field(gt=0)] | None = None
    cassette_drivers: list[Name] | None = None
    cassette_teeth: list[Annotated[int, Field(ge=8, le=100)]] | None = None

    @model_validator(mode='after')
    def ratio_count(self):
        if self.ratios and self.gear_count and len(self.ratios) != self.gear_count:
            raise ValueError('Internal ratios must cover every gear')
        return self


class Component(StrictModel):
    id: Name
    kind: Literal['frame', 'fork', 'handlebar', 'headset', 'yoke', 'dropout', 'brake_lever', 'brake_rotor', 'rim_brake_caliper', 'disc_brake_caliper', 'hub', 'crankset', 'bb_shell', 'stem', 'seatpost', 'cassette', 'internal_drive', 'front_derailleur', 'rear_derailleur', 'belt', 'belt_sprocket', 'chain']
    brand: Name
    name: Name
    model: Name | None = None
    variant: Name | None = None
    source_ids: list[Name] = Field(min_length=1)
    geometry_status: Literal['metadata_only', 'published_dimensions_only', 'published_geometry_only']
    # Legacy labels are kept unchanged. None means the new quality is unreviewed.
    geometry_quality: Literal['metadata', 'envelope', 'dimensioned', 'exact_asset'] | None = None
    field_sources: dict[Name, list[Name]] = Field(default_factory=dict)
    unofficial_values: dict[Name, UnofficialValue] = Field(default_factory=dict)
    envelope_mm: tuple[float, float, float] | None = None
    asset: AssetProvenance | None = None
    dimensions_mm: dict[Name, float] = Field(default_factory=dict)
    angles_deg: dict[Name, float] = Field(default_factory=dict)
    interfaces: dict[Name, Name] = Field(default_factory=dict)
    drivetrain: DrivetrainComponent | None = None
    material: str | None = None
    mass_g: Annotated[float, Field(gt=0)] | None = None
    mass_conditions: str | None = None
    sku: str | None = None
    conflicts: list[Conflict] = Field(default_factory=list)
    clearance_claims: list[str] = Field(default_factory=list)
    compatibility_conditions: list[str] = Field(default_factory=list)
    notes: list[str] = Field(default_factory=list)
    asset_license: str | None = None

    @model_validator(mode='after')
    def geometry_evidence(self):
        if self.geometry_quality == 'envelope' and (self.envelope_mm is None or any(x <= 0 for x in self.envelope_mm)):
            raise ValueError('Envelope quality requires positive envelope dimensions')
        if self.geometry_quality == 'dimensioned' and not (self.dimensions_mm or self.angles_deg):
            raise ValueError('Dimensioned quality requires declared dimensions')
        if self.geometry_quality == 'dimensioned':
            fields = {*(f'dimensions_mm.{name}' for name in self.dimensions_mm),
                      *(f'angles_deg.{name}' for name in self.angles_deg)}
            if not fields <= self.field_sources.keys():
                raise ValueError('Every declared dimension requires field provenance')
        if self.geometry_quality == 'envelope' and 'envelope_mm' not in self.field_sources:
            raise ValueError('Envelope quality requires field provenance')
        if (self.geometry_quality == 'exact_asset') != (self.asset is not None):
            raise ValueError('Exact asset quality and asset provenance must be supplied together')
        return self


class CatalogUnits(StrictModel):
    length: Literal['mm']
    angle: Literal['deg']
    mass: Literal['g']


Positive = Annotated[float, Field(gt=0, allow_inf_nan=False)]


class CatalogStayBend(StrictModel):
    """One printed bend: vertex distance from the tip, radius and deflection."""
    from_tip_mm: Positive
    radius_mm: Annotated[float, Field(gt=0, le=2000)]
    angle_deg: Annotated[float, Field(gt=0, lt=90)]
    angle_label: Literal['X', 'Y', 'Z']
    turn: Literal[-1, 1]


class SourcePages(StrictModel):
    source_id: Name
    bend_page: Annotated[int, Field(ge=1)]
    section_page: Annotated[int, Field(ge=1)]


class BentStay(StrictModel):
    """A pre-bent stay as printed by its manufacturer. Absent values stay absent."""
    code: Name
    stay: Literal['chain_stay', 'seat_stay']
    family: Name
    description: Name
    section_code: Name | None = None
    od_mm: Positive | None = None
    length_mm: Positive | None = None
    wall_mm: Positive
    butt_wall_mm: Positive | None = None
    butt_length_mm: Positive | None = None
    oval_mm: tuple[Positive, Positive] | None = None
    # 'side_plan': the drawing prints the first oval dimension in the side view.
    oval_axes: Literal['side_plan'] | None = None
    taper_length_mm: Positive | None = None
    tip_diameter_mm: Positive | None = None
    bends: list[CatalogStayBend] = Field(default_factory=list, max_length=3)
    pair_axis: PairAxis | None = None
    source_id: Name
    bend_page: Annotated[int, Field(ge=1)]
    section_page: Annotated[int, Field(ge=1)]
    # Other official editions re-read and found identical.
    confirmed_by: list[SourcePages] = Field(default_factory=list)
    # Other spellings printed by the sources, for search only.
    aliases: list[Name] = Field(default_factory=list)
    notes: list[str] = Field(default_factory=list)

    @model_validator(mode='after')
    def consistent(self):
        if bool(self.bends) == bool(self.pair_axis):
            raise ValueError(f'{self.code}: exactly one bend reference is required')
        stations = ([b.from_tip_mm for b in self.bends] if self.bends
                    else [b.station_mm for b in self.pair_axis.bends])
        if (any(a >= b for a, b in zip(stations, stations[1:]))
                or (self.length_mm is not None and stations[-1] >= self.length_mm)):
            raise ValueError(f'{self.code}: bends must be ordered from the tip and inside the stock')
        if self.od_mm is None and self.oval_mm is None:
            raise ValueError(f'{self.code}: a published round or oval section is required')
        minor = min(self.oval_mm) if self.od_mm is None else self.od_mm
        if 2 * self.wall_mm >= minor or (self.butt_wall_mm is not None and 2 * self.butt_wall_mm >= minor):
            raise ValueError(f'{self.code}: wall must be below the radius')
        if (self.butt_wall_mm is None) != (self.butt_length_mm is None):
            raise ValueError(f'{self.code}: butt wall and butt length go together')
        if self.bends and self.bends[0].turn != 1:
            raise ValueError(f'{self.code}: the first bend defines the positive turn')
        return self


class BentStays(StrictModel):
    conventions: dict[Name, Name]
    records: list[BentStay]


class Catalog(StrictModel):
    schema_version: Literal[1]
    units: CatalogUnits
    sources: list[Source]
    tubes: list[Tube]
    components: list[Component]
    # Optional section; catalogs without it stay valid.
    bent_stays: BentStays | None = None
    curation: dict[str, str]
    tube_counts_by_source: dict[Name, Annotated[int, Field(gt=0)]] | None = None
    # Same scope check for the pre-bent stays, counted by primary source.
    bent_stay_counts_by_source: dict[Name, Annotated[int, Field(gt=0)]] | None = None

    @field_validator('schema_version', mode='before')
    @classmethod
    def version(cls, value):
        if type(value) is not int:
            raise ValueError('Version must be an integer')
        return value

    @model_validator(mode='after')
    def references(self):
        sources = [s.id for s in self.sources]
        bent = self.bent_stays.records if self.bent_stays else []
        ids = [t.code for t in self.tubes] + [c.id for c in self.components] + [b.code for b in bent]
        if len(sources) != len(set(sources)) or len(ids) != len(set(ids)):
            raise ValueError('Duplicate source or catalog record ID')
        by_source = {source.id: source for source in self.sources}
        known = set(by_source)
        if self.tube_counts_by_source is not None and self.tube_counts_by_source != Counter(
            tube.source_id for tube in self.tubes
        ):
            raise ValueError('Tube counts must match the records grouped by source')
        if self.bent_stay_counts_by_source is not None and self.bent_stay_counts_by_source != Counter(
            record.source_id for record in bent
        ):
            raise ValueError('Bent stay counts must match the records grouped by source')
        for record in bent:
            refs = [record.source_id, *(c.source_id for c in record.confirmed_by)]
            if not set(refs) <= known or len(refs) != len(set(refs)):
                raise ValueError(f'Invalid bent stay sources: {record.code}')
        aliases = [a for record in bent for a in record.aliases]
        if len(aliases) != len(set(aliases)) or set(aliases) & set(ids):
            raise ValueError('Bent stay aliases must be unique and differ from record IDs')
        for tube in self.tubes:
            if tube.source_id not in known:
                raise ValueError(f'Unknown tube source: {tube.source_id}')
            source = by_source[tube.source_id]
            if source.tube_supplier == 'generic':
                if tube.source_page is not None:
                    raise ValueError('Nominal tube values have no manufacturer page')
            elif tube.source_page is None:
                raise ValueError(f'Tube requires a source page: {tube.code}')
            if source.tube_supplier not in (None, 'generic') and not (
                source.url and source.catalog_year and source.catalog_status
            ):
                raise ValueError(f'Incomplete manufacturer source: {source.id}')
        for component in self.components:
            refs = component.source_ids
            if len(refs) != len(set(refs)) or not set(refs) <= known:
                raise ValueError(f'Invalid sources for {component.id}')
            for field, field_refs in component.field_sources.items():
                if not field_refs or len(field_refs) != len(set(field_refs)) or not set(field_refs) <= set(refs):
                    raise ValueError(f'Invalid field provenance for {component.id}: {field}')
            raw = component.model_dump(exclude_none=True)
            for field, evidence in component.unofficial_values.items():
                citations = [citation.source_id for citation in evidence.citations]
                if (len(citations) != len(set(citations)) or not set(citations) <= set(refs) or
                        any(by_source[ref].official is not False for ref in citations)):
                    raise ValueError(f'Invalid unofficial citations for {component.id}: {field}')
                group, _, name = field.partition('.')
                if group not in ('drivetrain', 'dimensions_mm') or not name:
                    raise ValueError(f'Invalid unofficial field for {component.id}: {field}')
                active = raw.get(group, {}).get(name)
                active_refs = component.field_sources.get(field, [])
                if evidence.note_only:
                    if set(citations) & set(active_refs):
                        raise ValueError(f'Unofficial note cannot source an active value: {component.id}: {field}')
                elif evidence.value != active or citations != active_refs:
                    raise ValueError(f'Unofficial value must match the active field and its citations: {component.id}: {field}')
            if component.drivetrain is not None:
                if not component.model or not component.field_sources.get('drivetrain'):
                    raise ValueError(f'Drivetrain records require a model and field sources: {component.id}')
                if any(not (by_source[ref].url and by_source[ref].page_numbering) for ref in refs):
                    raise ValueError(f'Drivetrain sources require a URL and page or section: {component.id}')
            if component.asset and component.asset.rights_source_id not in refs:
                raise ValueError(f'Asset rights source not declared for {component.id}')
            for conflict in component.conflicts:
                if any(v.source_id not in refs for v in conflict.values):
                    raise ValueError(f'Conflict source not declared for {component.id}')
        return self


class DimensionFilter(StrictModel):
    """Inclusive numeric range; missing values never match. Unit is explicit."""
    name: Name
    unit: Literal['mm', 'deg', 'g']
    minimum: float | None = None
    maximum: float | None = None

    @model_validator(mode='after')
    def bounds(self):
        if self.minimum is None and self.maximum is None:
            raise ValueError('Specify at least one bound')
        if self.minimum is not None and self.maximum is not None and self.minimum > self.maximum:
            raise ValueError('Minimum exceeds maximum')
        return self
