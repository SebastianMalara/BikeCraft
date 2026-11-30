"""Portable inputs for the existing nominal long-john CAD study."""
import math
from typing import Any, Literal

from pydantic import Field, field_validator, model_validator

from .diagnostics import PublicInputError
from .assembly import load_project
from .models import StrictModel
from .specifications import SpecDocument
from .solidcraft import compile_bakfiets


class TieRodInterfaces(StrictModel):
    """Explicit, simplified articulation eyes around the two tie-rod centres."""
    pin_axis: tuple[float, float, float] = (0, 0, 1)
    outer_diameter_mm: float = Field(gt=0, strict=True)
    bore_diameter_mm: float = Field(gt=0, strict=True)
    width_mm: float = Field(gt=0, strict=True)

    @model_validator(mode='after')
    def valid_eye(self):
        if not all(math.isfinite(component) for component in self.pin_axis):
            raise PublicInputError('Tie-rod pin axis must be finite')
        if not math.sqrt(sum(component * component for component in self.pin_axis)) > 1e-9:
            raise PublicInputError('Tie-rod pin axis must be non-degenerate')
        if self.bore_diameter_mm >= self.outer_diameter_mm:
            raise PublicInputError('Tie-rod eye bore must be smaller than the outer diameter')
        return self


class BakfietsStudyDocument(StrictModel):
    study_document_version: Literal[1]
    kind: Literal['bakfiets']
    cad_profile: Literal['nominal-long-john-v1', 'nominal-long-john-bucket-v1',
                         'nominal-long-john-tie-v1']
    bucket_wall_mm: float | None = Field(default=None, exclude_if=lambda v: v is None)
    tie_rod_interfaces: TieRodInterfaces | None = Field(default=None, exclude_if=lambda v: v is None)
    document: SpecDocument
    configuration: dict[str, Any]
    handlebar_deg: float

    @field_validator('bucket_wall_mm', mode='before')
    @classmethod
    def strict_wall(cls, value):
        if value is not None and (type(value) not in (int, float) or not math.isfinite(value) or not .5 <= value <= 30):
            raise PublicInputError('Invalid bucket wall thickness')
        return value

    @model_validator(mode='after')
    def profile_matches_bucket(self):
        if (self.cad_profile == 'nominal-long-john-bucket-v1') != (self.bucket_wall_mm is not None):
            raise PublicInputError('Cargo profile and bucket wall must be specified together')
        if self.cad_profile == 'nominal-long-john-tie-v1':
            if self.tie_rod_interfaces is None:
                raise PublicInputError('Tie-rod interface profile requires explicit eye parameters')
            if self.bucket_wall_mm is not None:
                raise PublicInputError('Tie-rod interface profile does not support a cargo bucket')
        elif self.tie_rod_interfaces is not None:
            raise PublicInputError('Tie-rod interface parameters require the tie-rod profile')
        return self

    @field_validator('study_document_version', mode='before')
    @classmethod
    def strict_version(cls, value):
        if type(value) is not int or value != 1:
            raise PublicInputError('Unsupported cargo study document version')
        return value

    @field_validator('handlebar_deg', mode='before')
    @classmethod
    def strict_angle(cls, value):
        if type(value) not in (int, float) or not math.isfinite(value):
            raise PublicInputError('Cargo handlebar angle must be a finite number')
        return value


def create_bakfiets_document(document, configuration=None, handlebar_deg=0, bucket_wall_mm=None,
                             tie_rod_interfaces=None):
    """Capture the resolved configuration and solved pose, preflighting CAD support."""
    frame = load_project(document)
    if not isinstance(frame, SpecDocument):
        raise PublicInputError('Cargo CAD study requires a frame document, not an assembly')
    if bucket_wall_mm is not None and tie_rod_interfaces is not None:
        raise PublicInputError('Choose either the cargo bucket or the tie-rod interface profile')
    result = compile_bakfiets(frame.model_dump(mode='json'), configuration, handlebar_deg, bucket_wall_mm)['bakfiets']
    profile = ('nominal-long-john-bucket-v1' if bucket_wall_mm is not None
               else 'nominal-long-john-tie-v1' if tie_rod_interfaces is not None
               else 'nominal-long-john-v1')
    return BakfietsStudyDocument(study_document_version=1, kind='bakfiets', cad_profile=profile,
                                 bucket_wall_mm=bucket_wall_mm, tie_rod_interfaces=tie_rod_interfaces,
                                 document=frame, configuration=result['configuration'],
                                 handlebar_deg=result['handlebar_deg'])


def load_bakfiets_document(payload):
    """Reject incomplete settings rather than substituting future defaults."""
    source = BakfietsStudyDocument.model_validate(payload)
    result = compile_bakfiets(source.document.model_dump(mode='json'), source.configuration, source.handlebar_deg, source.bucket_wall_mm)['bakfiets']
    if set(source.configuration) != set(result['configuration']):
        raise PublicInputError('Cargo study configuration must contain every resolved field')
    return source.model_copy(update={'configuration':result['configuration'], 'handlebar_deg':result['handlebar_deg']}), result


def start_bakfiets_document_job(payload, *, idempotency_key=None, root=None):
    from .build_jobs import BuildJobs
    source, result = load_bakfiets_document(payload)
    return BuildJobs(root).start(source.document.model_dump(mode='json'), idempotency_key,
        study={'kind':'bakfiets', 'configuration':result['configuration'], 'handlebar_deg':result['handlebar_deg'], **({'bucket_wall_mm':source.bucket_wall_mm} if source.bucket_wall_mm is not None else {})})
