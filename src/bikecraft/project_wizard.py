"""Portable draft for the optional new-project flow shared by Studio and MCP."""
from typing import Literal

from pydantic import BaseModel, ConfigDict, Field, StrictFloat, field_validator

from . import native_runtime


Step = Literal['preset', 'wheels', 'geometry', 'review']
Move = Literal['stay', 'next', 'back']
Action = Literal['start', 'resume', 'update', 'confirm']
STEPS = ('preset', 'wheels', 'geometry', 'review')
WHEEL_BSD = {'700c': 622, '650b': 584, '26': 559}


class WizardAnswers(BaseModel):
    model_config = ConfigDict(extra='forbid', allow_inf_nan=False)

    preset: Literal['blank', 'road', 'gravel', 'rigid_mtb'] | None = None
    name: str | None = Field(default=None, max_length=120)
    wheel_format: Literal['preset', '700c', '650b', '26'] | None = None
    reach_mm: StrictFloat | None = None
    stack_mm: StrictFloat | None = None

    @field_validator('name')
    @classmethod
    def strip_name(cls, value):
        return (value.strip() or None) if value is not None else None


class WizardDraft(BaseModel):
    model_config = ConfigDict(extra='forbid')

    wizard_version: Literal[1]
    step: Step
    answers: WizardAnswers

    @field_validator('wizard_version', mode='before')
    @classmethod
    def strict_version(cls, value):
        if type(value) is not int:
            raise ValueError('Wizard version must be an integer.')
        return value


def _resolve(answers):
    preset = answers.preset or 'blank'
    document = native_runtime.run('project.new', {'preset': preset, 'name': answers.name})['document']
    changes = {}
    for key in ('reach', 'stack'):
        value = getattr(answers, key + '_mm')
        if value is not None:
            changes[key] = value
    if answers.wheel_format in WHEEL_BSD:
        bsd = WHEEL_BSD[answers.wheel_format]
        changes.update(front_bsd=bsd, rear_bsd=bsd)
    if changes:
        document = native_runtime.run('project.geometry', {'document': document, 'changes': changes})['document']
    geometry = document['geometry']
    return document, {
        'preset': preset, 'name': geometry['name'],
        'front_bsd_mm': geometry['front_bsd'], 'rear_bsd_mm': geometry['rear_bsd'],
        'reach_mm': geometry['reach'], 'stack_mm': geometry['stack'],
    }


def wizard_action(action: Action, draft=None, answers=None, move: Move = 'stay'):
    """Resolve an immutable draft, with a project returned only after review."""
    if action not in ('start', 'resume', 'update', 'confirm') or move not in ('stay', 'next', 'back'):
        raise ValueError('Unknown wizard action or direction.')
    if action != 'update' and (answers is not None or move != 'stay'):
        raise ValueError('Only an update can change answers or move between steps.')
    if action == 'start':
        if draft is not None:
            raise ValueError('Start a new draft without an existing draft.')
        state = WizardDraft(wizard_version=1, step='preset', answers=WizardAnswers())
    else:
        state = WizardDraft.model_validate(draft)
    step = STEPS.index(state.step)
    values = state.answers
    if action == 'update':
        if answers is not None:
            patch = WizardAnswers.model_validate(answers).model_dump(exclude_unset=True)
            values = WizardAnswers.model_validate({**values.model_dump(), **patch})
        delta = {'stay': 0, 'next': 1, 'back': -1}[move]
        step = min(len(STEPS) - 1, max(0, step + delta))
    if action == 'confirm' and step != len(STEPS) - 1:
        raise ValueError('Review the wizard summary before confirming.')
    document, summary = _resolve(values)
    result = {
        'draft': WizardDraft(wizard_version=1, step=STEPS[step], answers=values).model_dump(exclude_none=True),
        'summary': summary,
        'next_step': STEPS[step + 1] if step + 1 < len(STEPS) else None,
        'previous_step': STEPS[step - 1] if step else None,
    }
    if action == 'confirm':
        result['document'] = document
    return result
