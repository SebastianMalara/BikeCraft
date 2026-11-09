"""Portable inputs for the crank-referenced power-unit study."""
from typing import Any, Literal

from pydantic import field_validator

from . import native_runtime
from .assembly import AssemblyDocument, load_project
from .models import StrictModel
from .specifications import SpecDocument


class PowerUnitStudyDocument(StrictModel):
    study_document_version: Literal[1]
    kind: Literal['power_unit']
    document: SpecDocument | AssemblyDocument
    configuration: dict[str, Any]

    @field_validator('study_document_version', mode='before')
    @classmethod
    def strict_version(cls, value):
        if type(value) is not int or value != 1:
            raise ValueError('Unsupported power-unit study document version')
        return value


def create_power_unit_document(document, configuration=None):
    """Capture the frame or assembly and every resolved study parameter."""
    source = load_project(document)
    payload = {'document': source.model_dump(mode='json')}
    if configuration is not None:
        payload['configuration'] = configuration
    result = native_runtime.run('project.power_unit', payload)
    return PowerUnitStudyDocument(study_document_version=1, kind='power_unit',
                                  document=source, configuration=result['configuration'])


def load_power_unit_document(payload):
    """Re-solve a stored study while refusing missing or invalid parameters."""
    source = PowerUnitStudyDocument.model_validate(payload)
    result = native_runtime.run('project.power_unit', {
        'document': source.document.model_dump(mode='json'), 'configuration': source.configuration,
    })
    if set(source.configuration) != set(result['configuration']):
        raise ValueError('Power-unit study configuration must contain every resolved field')
    return source.model_copy(update={'configuration': result['configuration']}), result
