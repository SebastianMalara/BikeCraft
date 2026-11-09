"""Portable inputs for the existing nominal long-john CAD study."""
import math
from typing import Any, Literal

from pydantic import field_validator

from .assembly import load_project
from .models import StrictModel
from .specifications import SpecDocument
from .solidcraft import compile_bakfiets


class BakfietsStudyDocument(StrictModel):
    study_document_version: Literal[1]
    kind: Literal['bakfiets']
    cad_profile: Literal['nominal-long-john-v1']
    document: SpecDocument
    configuration: dict[str, Any]
    handlebar_deg: float

    @field_validator('study_document_version', mode='before')
    @classmethod
    def strict_version(cls, value):
        if type(value) is not int or value != 1:
            raise ValueError('Unsupported cargo study document version')
        return value

    @field_validator('handlebar_deg', mode='before')
    @classmethod
    def strict_angle(cls, value):
        if type(value) not in (int, float) or not math.isfinite(value):
            raise ValueError('Cargo handlebar angle must be a finite number')
        return value


def create_bakfiets_document(document, configuration=None, handlebar_deg=0):
    """Capture the resolved configuration and solved pose, preflighting CAD support."""
    frame = load_project(document)
    if not isinstance(frame, SpecDocument):
        raise ValueError('Cargo CAD study requires a frame document, not an assembly')
    result = compile_bakfiets(frame.model_dump(mode='json'), configuration, handlebar_deg)['bakfiets']
    return BakfietsStudyDocument(study_document_version=1, kind='bakfiets', cad_profile='nominal-long-john-v1',
                                 document=frame, configuration=result['configuration'], handlebar_deg=result['handlebar_deg'])


def load_bakfiets_document(payload):
    """Reject incomplete settings rather than substituting future defaults."""
    source = BakfietsStudyDocument.model_validate(payload)
    result = compile_bakfiets(source.document.model_dump(mode='json'), source.configuration, source.handlebar_deg)['bakfiets']
    if set(source.configuration) != set(result['configuration']):
        raise ValueError('Cargo study configuration must contain every resolved field')
    return source.model_copy(update={'configuration':result['configuration'], 'handlebar_deg':result['handlebar_deg']}), result


def start_bakfiets_document_job(payload, *, idempotency_key=None, root=None):
    from .build_jobs import BuildJobs
    source, result = load_bakfiets_document(payload)
    return BuildJobs(root).start(source.document.model_dump(mode='json'), idempotency_key,
        study={'kind':'bakfiets', 'configuration':result['configuration'], 'handlebar_deg':result['handlebar_deg']})
