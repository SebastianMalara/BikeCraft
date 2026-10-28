"""Validated catalog records. Published dimensions never imply an exact CAD asset."""
from datetime import date
from typing import Annotated, Literal
from pydantic import Field, field_validator, model_validator
from .models import StrictModel, Tube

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


class ConflictValue(StrictModel):
    value: float
    source_id: Name


class Conflict(StrictModel):
    field: Name
    values: list[ConflictValue] = Field(min_length=2)
    resolution: Name


class Component(StrictModel):
    id: Name
    kind: Literal['frame', 'fork', 'handlebar', 'yoke', 'dropout']
    brand: Name
    name: Name
    source_ids: list[Name] = Field(min_length=1)
    geometry_status: Literal['metadata_only', 'published_dimensions_only', 'published_geometry_only']
    dimensions_mm: dict[Name, float] = Field(default_factory=dict)
    angles_deg: dict[Name, float] = Field(default_factory=dict)
    interfaces: dict[Name, Name] = Field(default_factory=dict)
    material: str | None = None
    mass_g: Annotated[float, Field(gt=0)] | None = None
    mass_conditions: str | None = None
    sku: str | None = None
    conflicts: list[Conflict] = Field(default_factory=list)
    clearance_claims: list[str] = Field(default_factory=list)
    compatibility_conditions: list[str] = Field(default_factory=list)
    notes: list[str] = Field(default_factory=list)
    asset_license: str | None = None


class CatalogUnits(StrictModel):
    length: Literal['mm']
    angle: Literal['deg']
    mass: Literal['g']


class Catalog(StrictModel):
    schema_version: Literal[1]
    units: CatalogUnits
    sources: list[Source]
    tubes: list[Tube]
    components: list[Component]
    curation: dict[str, str]

    @field_validator('schema_version', mode='before')
    @classmethod
    def version(cls, value):
        if type(value) is not int:
            raise ValueError('Version must be an integer')
        return value

    @model_validator(mode='after')
    def references(self):
        sources = [s.id for s in self.sources]
        ids = [t.code for t in self.tubes] + [c.id for c in self.components]
        if len(sources) != len(set(sources)) or len(ids) != len(set(ids)):
            raise ValueError('Duplicate source or catalog record ID')
        known = set(sources)
        for tube in self.tubes:
            if tube.source_id not in known:
                raise ValueError(f'Unknown tube source: {tube.source_id}')
        for component in self.components:
            refs = component.source_ids
            if len(refs) != len(set(refs)) or not set(refs) <= known:
                raise ValueError(f'Invalid sources for {component.id}')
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
