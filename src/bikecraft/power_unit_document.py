"""Portable inputs for the crank-referenced power-unit study."""
import math
from typing import Any, Literal

from pydantic import Field, field_validator, model_validator

from .diagnostics import PublicInputError
from . import native_runtime
from .assembly import AssemblyDocument, load_project
from .models import StrictModel
from .specifications import SpecDocument


class MountingSupport(StrictModel):
    """Explicit plate and hole parameters for the resolved motor mount pair."""
    plate_length_mm: float = Field(gt=0, strict=True)
    plate_height_mm: float = Field(gt=0, strict=True)
    plate_thickness_mm: float = Field(gt=0, strict=True)
    hole_diameter_mm: float = Field(gt=0, strict=True)
    hole_axis: tuple[float, float, float] = (0, 1, 0)

    @model_validator(mode='after')
    def valid_support(self):
        if not all(math.isfinite(component) for component in self.hole_axis):
            raise PublicInputError('Mounting hole axis must be finite')
        if not math.sqrt(sum(component * component for component in self.hole_axis)) > 1e-9:
            raise PublicInputError('Mounting hole axis must be non-degenerate')
        if self.hole_diameter_mm >= min(self.plate_length_mm, self.plate_height_mm):
            raise PublicInputError('Mounting hole diameter does not fit the plate')
        return self


class PowerUnitStudyDocument(StrictModel):
    study_document_version: Literal[1]
    kind: Literal['power_unit']
    document: SpecDocument | AssemblyDocument
    configuration: dict[str, Any]
    battery_preset: dict[str, Any] | None = Field(default=None, exclude_if=lambda value: value is None)

    housing_preset: dict[str, Any] | None = Field(default=None, exclude_if=lambda value: value is None)
    mounting_support: MountingSupport | None = Field(default=None, exclude_if=lambda value: value is None)

    @field_validator('study_document_version', mode='before')
    @classmethod
    def strict_version(cls, value):
        if type(value) is not int or value != 1:
            raise PublicInputError('Unsupported power-unit study document version')
        return value


def _validated_battery(preset):
    checked = native_runtime.run('component.validate', {'preset': preset})['preset']
    if checked['family'] != 'battery':
        raise PublicInputError('Expected a battery envelope preset')
    return checked


def _check_battery_binding(configuration, preset):
    if configuration['battery_mount'] == 'none':
        raise PublicInputError('A battery preset requires an active battery mount')
    if any(configuration[key] != value for key, value in preset['parameters'].items()):
        raise PublicInputError('Battery dimensions differ from the preset; remove the binding or reapply the preset')


def _validated_housing(preset):
    checked = native_runtime.run('component.validate', {'preset': preset})['preset']
    if checked['family'] != 'power_housing':
        raise PublicInputError('Expected a power-unit housing envelope preset')
    return checked


def _check_housing_binding(configuration, preset):
    if any(configuration[key] != value for key, value in preset['parameters'].items()):
        raise PublicInputError('Housing dimensions differ from the preset; remove the binding or reapply the preset')


def create_power_unit_document(document, configuration=None, *, battery_preset=None, housing_preset=None,
                               mounting_support=None):
    """Capture the frame or assembly and every resolved study parameter."""
    source = load_project(document)
    payload = {'document': source.model_dump(mode='json')}
    if configuration is not None:
        payload['configuration'] = configuration
    result = native_runtime.run('project.power_unit', payload)
    if battery_preset is not None:
        battery_preset = _validated_battery(battery_preset)
        _check_battery_binding(result['configuration'], battery_preset)
    if housing_preset is not None:
        housing_preset = _validated_housing(housing_preset)
        _check_housing_binding(result['configuration'], housing_preset)
    return PowerUnitStudyDocument(study_document_version=1, kind='power_unit', document=source,
                                  configuration=result['configuration'], battery_preset=battery_preset,
                                  housing_preset=housing_preset, mounting_support=mounting_support)


def load_power_unit_document(payload):
    """Re-solve a stored study while refusing missing or invalid parameters."""
    source = PowerUnitStudyDocument.model_validate(payload)
    result = native_runtime.run('project.power_unit', {
        'document': source.document.model_dump(mode='json'), 'configuration': source.configuration,
    })
    if set(source.configuration) != set(result['configuration']):
        raise PublicInputError('Power-unit study configuration must contain every resolved field')
    if source.battery_preset is not None:
        preset = _validated_battery(source.battery_preset)
        _check_battery_binding(result['configuration'], preset)
        source = source.model_copy(update={'battery_preset': preset})
    if source.housing_preset is not None:
        preset = _validated_housing(source.housing_preset)
        _check_housing_binding(result['configuration'], preset)
        source = source.model_copy(update={'housing_preset': preset})
    return source.model_copy(update={'configuration': result['configuration']}), result


def apply_battery_preset(study, preset):
    """Replace envelope dimensions in a validated portable study and solve the candidate."""
    source, _ = load_power_unit_document(study)
    battery = _validated_battery(preset)
    configuration = {**source.configuration, **battery['parameters']}
    _check_battery_binding(configuration, battery)
    result = native_runtime.run('project.power_unit', {
        'document': source.document.model_dump(mode='json'), 'configuration': configuration,
    })
    return source.model_copy(update={'configuration': result['configuration'], 'battery_preset': battery})


def apply_housing_preset(study, preset):
    """Replace only the nominal housing envelope in a validated portable study."""
    source, _ = load_power_unit_document(study)
    housing = _validated_housing(preset)
    configuration = {**source.configuration, **housing['parameters']}
    result = native_runtime.run('project.power_unit', {
        'document': source.document.model_dump(mode='json'), 'configuration': configuration,
    })
    return source.model_copy(update={'configuration': result['configuration'], 'housing_preset': housing})
