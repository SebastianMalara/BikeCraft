"""Portable inputs for the existing nominal tandem CAD study.

The envelope is deliberately separate from frame/assembly document v1. It
contains an entire normalized frame and every resolved tandem parameter; CAD
artifacts are regenerated and remain nominal study geometry.
"""
from typing import Any, Literal

from pydantic import field_validator

from .assembly import load_project
from .models import StrictModel
from .specifications import SpecDocument
from .solidcraft import compile_tandem


class TandemStudyDocument(StrictModel):
    study_document_version: Literal[1]
    kind: Literal['tandem']
    cad_profile: Literal['nominal-planar-v1']
    document: SpecDocument
    configuration: dict[str, Any]

    @field_validator('study_document_version', mode='before')
    @classmethod
    def strict_version(cls, value):
        if type(value) is not int or value != 1:
            raise ValueError('Unsupported tandem study document version')
        return value


def create_tandem_document(document, configuration=None):
    """Capture all resolved settings, including defaults, and preflight CAD support."""
    frame = load_project(document)
    if not isinstance(frame, SpecDocument):
        raise ValueError('Tandem CAD study requires a frame document, not an assembly')
    raw = frame.model_dump(mode='json')
    result = compile_tandem(raw, configuration)['tandem']
    return TandemStudyDocument(study_document_version=1, kind='tandem', cad_profile='nominal-planar-v1',
                               document=frame, configuration=result['configuration'])


def load_tandem_document(payload):
    """Reject incomplete settings instead of substituting future defaults."""
    source = TandemStudyDocument.model_validate(payload)
    result = compile_tandem(source.document.model_dump(mode='json'), source.configuration)['tandem']
    if set(source.configuration) != set(result['configuration']):
        raise ValueError('Tandem study configuration must contain every resolved field')
    return source.model_copy(update={'configuration':result['configuration']}), result


def start_tandem_document_job(payload, *, idempotency_key=None, root=None):
    """Hand immutable inputs to the existing verified, persistent CAD job."""
    from .build_jobs import BuildJobs
    source, result = load_tandem_document(payload)
    return BuildJobs(root).start(source.document.model_dump(mode='json'), idempotency_key,
        study={'kind':'tandem', 'configuration':result['configuration']})
