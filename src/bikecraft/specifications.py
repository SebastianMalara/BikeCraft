"""Versioned documents; legacy migration preserves geometry, not invented provenance."""
from typing import Literal
from pydantic import Field, field_validator, model_validator
from .models import FrameSpec, StrictModel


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


class SpecDocument(StrictModel):
    schema_version: Literal[1]
    units: Units
    conventions: Conventions
    geometry: FrameSpec
    evidence: dict[str, FieldEvidence] = Field(default_factory=dict)
    origin_format: Literal['native_v1', 'legacy_v0.1', 'tabular_csv'] = 'native_v1'

    @field_validator('schema_version', mode='before')
    @classmethod
    def strict_version(cls, value):
        if type(value) is not int or value != 1:
            raise ValueError('Unsupported schema_version; expected integer 1')
        return value

    @model_validator(mode='after')
    def complete_evidence(self):
        unknown=set(self.evidence)-set(FrameSpec.model_fields)
        if unknown: raise ValueError(f'Evidence references unknown fields: {sorted(unknown)}')
        # Copy first: never mutate an evidence mapping owned by the caller.
        evidence=dict(self.evidence)
        for name in FrameSpec.model_fields:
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
        geometry=geometry,evidence=evidence or {},origin_format=origin_format)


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
    geometry_changes=[{'field':key,'before':ga[key],'after':gb[key]} for key in ga if ga[key]!=gb[key]]
    evidence_changes=[{'field':key,'before':a.evidence[key].model_dump(),'after':b.evidence[key].model_dump()}
                      for key in ga if a.evidence[key]!=b.evidence[key]]
    return {'geometry_changes':geometry_changes,'evidence_changes':evidence_changes,
            'requires_geometry_rebuild':bool(geometry_changes),
            'origin_format_changed':a.origin_format!=b.origin_format}
