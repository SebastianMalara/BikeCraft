"""Portable inputs for the existing nominal tandem CAD study.

The envelope is deliberately separate from frame/assembly document v1. It
contains an entire normalized frame and every resolved tandem parameter; CAD
artifacts are regenerated and remain nominal study geometry.
"""
import math
from typing import Any, Literal

from pydantic import Field, field_validator, model_validator

from .diagnostics import PublicInputError
from .assembly import load_project
from .models import StrictModel
from .specifications import SpecDocument
from .solidcraft import compile_tandem


class TandemRearBB(StrictModel):
    """Explicit rear bottom-bracket shell, independent from the captain shell."""
    width_mm: float = Field(gt=0, strict=True)
    outer_diameter_mm: float = Field(gt=0, strict=True)
    bore_diameter_mm: float = Field(gt=0, strict=True)

    @model_validator(mode='after')
    def valid_shell(self):
        if self.bore_diameter_mm >= self.outer_diameter_mm:
            raise PublicInputError('Rear bottom-bracket bore must be smaller than its outer diameter')
        return self


class TandemStudyDocument(StrictModel):
    study_document_version: Literal[1]
    kind: Literal['tandem']
    cad_profile: Literal['nominal-planar-v1', 'nominal-planar-tandem-rear-bb-v1']
    document: SpecDocument
    configuration: dict[str, Any]
    rear_bb: TandemRearBB | None = Field(default=None, exclude_if=lambda value: value is None)

    @model_validator(mode='after')
    def profile_matches_rear_bb(self):
        if (self.cad_profile == 'nominal-planar-tandem-rear-bb-v1') != (self.rear_bb is not None):
            raise PublicInputError('Rear bottom-bracket profile and dimensions must be specified together')
        return self

    @field_validator('study_document_version', mode='before')
    @classmethod
    def strict_version(cls, value):
        if type(value) is not int or value != 1:
            raise PublicInputError('Unsupported tandem study document version')
        return value


def create_tandem_document(document, configuration=None, rear_bb=None):
    """Capture all resolved settings, including defaults, and preflight CAD support."""
    frame = load_project(document)
    if not isinstance(frame, SpecDocument):
        raise PublicInputError('Tandem CAD study requires a frame document, not an assembly')
    raw = frame.model_dump(mode='json')
    result = compile_tandem(raw, configuration)['tandem']
    profile = 'nominal-planar-tandem-rear-bb-v1' if rear_bb is not None else 'nominal-planar-v1'
    return TandemStudyDocument(study_document_version=1, kind='tandem', cad_profile=profile,
                               document=frame, configuration=result['configuration'],
                               rear_bb=rear_bb)


def load_tandem_document(payload):
    """Reject incomplete settings instead of substituting future defaults."""
    source = TandemStudyDocument.model_validate(payload)
    result = compile_tandem(source.document.model_dump(mode='json'), source.configuration)['tandem']
    if set(source.configuration) != set(result['configuration']):
        raise PublicInputError('Tandem study configuration must contain every resolved field')
    return source.model_copy(update={'configuration':result['configuration']}), result


def start_tandem_document_job(payload, *, idempotency_key=None, root=None):
    """Hand immutable inputs to the existing verified, persistent CAD job."""
    from .build_jobs import BuildJobs
    source, result = load_tandem_document(payload)
    return BuildJobs(root).start(source.document.model_dump(mode='json'), idempotency_key,
        study={'kind':'tandem', 'configuration':result['configuration']})
