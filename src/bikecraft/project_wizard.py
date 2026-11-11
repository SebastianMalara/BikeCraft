"""Portable drafts for the optional new-project flows shared by Studio and MCP.

Version 1 is the four-step new-project flow (preset, wheels, geometry, review).
Version 2 is the Studio bike wizard (use, topology, rider, posture, review).
"""
from typing import Literal

from pydantic import BaseModel, ConfigDict, Field, StrictFloat, field_validator, model_validator

from . import native_runtime


Step = Literal['preset', 'wheels', 'geometry', 'review']
Move = Literal['stay', 'next', 'back']
Action = Literal['start', 'resume', 'update', 'confirm']
STEPS = ('preset', 'wheels', 'geometry', 'review')
WHEEL_BSD = {'700c': 622, '650b': 584, '26': 559, '406': 406, '451': 451}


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


def wizard_action(action: Action, draft=None, answers=None, move: Move = 'stay', version: Literal[1, 2] = 1):
    """Resolve an immutable draft, with a project returned only after review."""
    if action not in ('start', 'resume', 'update', 'confirm') or move not in ('stay', 'next', 'back'):
        raise ValueError('Unknown wizard action or direction.')
    if action != 'update' and (answers is not None or move != 'stay'):
        raise ValueError('Only an update can change answers or move between steps.')
    if action == 'start' and draft is not None:
        raise ValueError('Start a new draft without an existing draft.')
    if version not in (1, 2) or type(version) is not int:
        raise ValueError('Unknown wizard version.')
    if action == 'start' and version == 2 or action != 'start' and isinstance(draft, dict) and draft.get('wizard_version') == 2:
        return bike_wizard_action(action, draft, answers, move)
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


# --- Version 2: the Studio bike wizard -------------------------------------------------
# Same immutable draft/action contract as version 1, with steps chosen by intended use.
# Nothing is applied to an open project: `confirm` only returns a new document.

Use = Literal['road', 'gravel', 'mtb', 'city', 'minivelo', 'tandem', 'long_john']
USES = ('road', 'gravel', 'mtb', 'city', 'minivelo', 'tandem', 'long_john')
# Listed in Studio as unavailable: BikeCraft has no model for these frames, so the wizard does not offer them.
UNAVAILABLE_USES = ('longtail', 'folding')
MiniveloWheel = Literal['406', '451']
TopologyChoice = Literal['diamond', 'step-through', 'mixte', 'branched']
Posture = Literal['aero', 'sport', 'endurance', 'upright']
BIKE_STEPS = ('use', 'topology', 'rider', 'posture', 'review')
RIDER_FIELDS = ('thigh_mm', 'shank_mm', 'torso_mm', 'upper_arm_mm', 'forearm_mm')
# Torso inclination above horizontal used by the rider study (degrees). Study values, not a fit prescription.
POSTURE_TORSO_DEG = {'aero': 30.0, 'sport': 40.0, 'endurance': 50.0, 'upright': 65.0}
# Starting preset, topology and posture for each use. Tandem and long-john start from a frame
# and hand over to the existing special studies, which read the confirmed frame.
USE_DEFAULTS = {
    'road': ('road', 'diamond', 'sport', None),
    'gravel': ('gravel', 'diamond', 'endurance', None),
    'mtb': ('rigid_mtb', 'diamond', 'endurance', None),
    'city': ('gravel', 'step-through', 'upright', None),
    # Small 20-inch wheels on the Base geometry. A rigid frame: there is no folding model.
    'minivelo': ('blank', 'diamond', 'upright', None),
    'tandem': ('gravel', 'diamond', 'endurance', 'tandem'),
    'long_john': ('gravel', 'diamond', 'upright', 'bakfiets'),
}


def topology_changes(choice):
    """`changes.topology` for a Studio topology preset; kept in parity with topology-presets.js."""
    if choice == 'diamond':
        return None
    if choice == 'step-through':
        return {'omit_top_tube': True}
    if choice == 'mixte':
        return {'omit_top_tube': True, 'extra_tubes': [
            {'id': 'longherone-destro', 'start': {'tube': 'head_tube', 'fraction': 0.45},
             'end': {'tube': 'rear_axle', 'fraction': 0}, 'diameter_mm': 16, 'wall_mm': 0.8},
            {'id': 'longherone-sinistro', 'start': {'tube': 'head_tube', 'fraction': 0.45},
             'end': {'tube': 'rear_axle', 'fraction': 1}, 'diameter_mm': 16, 'wall_mm': 0.8},
        ]}
    if choice == 'branched':
        return {'omit_top_tube': True, 'omit_down_tube': True, 'extra_tubes': [
            {'id': 'montante-ramo', 'start': {'tube': 'bb_shell', 'fraction': 0.5},
             'end': {'tube': 'trave-principale', 'fraction': 0.45}, 'diameter_mm': 25.4, 'wall_mm': 1},
            {'id': 'trave-principale', 'start': {'tube': 'seat_tube', 'fraction': 0.7},
             'end': {'tube': 'head_tube', 'fraction': 0.8}, 'diameter_mm': 31.8, 'wall_mm': 1},
        ]}
    raise ValueError('Unknown topology choice.')


class BikeWizardAnswers(BaseModel):
    model_config = ConfigDict(extra='forbid', allow_inf_nan=False)

    use: Use | None = None
    name: str | None = Field(default=None, max_length=120)
    wheel_format: MiniveloWheel | None = None
    topology: TopologyChoice | None = None
    thigh_mm: StrictFloat | None = Field(default=None, ge=100, le=800)
    shank_mm: StrictFloat | None = Field(default=None, ge=100, le=800)
    torso_mm: StrictFloat | None = Field(default=None, ge=120, le=950)
    upper_arm_mm: StrictFloat | None = Field(default=None, ge=80, le=650)
    forearm_mm: StrictFloat | None = Field(default=None, ge=80, le=650)
    posture: Posture | None = None

    @field_validator('name')
    @classmethod
    def strip_name(cls, value):
        return (value.strip() or None) if value is not None else None

    @model_validator(mode='after')
    def complete_rider(self):
        given = [getattr(self, key) is not None for key in RIDER_FIELDS]
        if any(given) and not all(given):
            raise ValueError('Enter all five rider measurements or leave them all blank.')
        if self.wheel_format is not None and self.use != 'minivelo':
            raise ValueError('406 and 451 mm wheels are offered only for a minivelo.')
        special = USE_DEFAULTS[self.use or 'gravel'][3]
        if special and (any(given) or self.posture is not None):
            raise ValueError('Tandem and long-john studies start from a frame without saved rider settings.')
        return self


class BikeWizardDraft(BaseModel):
    model_config = ConfigDict(extra='forbid')

    wizard_version: Literal[2]
    step: Literal['use', 'topology', 'rider', 'posture', 'review']
    answers: BikeWizardAnswers

    @field_validator('wizard_version', mode='before')
    @classmethod
    def strict_version(cls, value):
        if type(value) is not int:
            raise ValueError('Wizard version must be an integer.')
        return value


def bike_steps(answers):
    """Steps that apply to the chosen use; special studies skip rider and posture."""
    if USE_DEFAULTS[answers.use or 'gravel'][3]:
        return ('use', 'topology', 'review')
    return BIKE_STEPS


def _resolve_bike(answers):
    use = answers.use or 'gravel'
    preset, topology_default, posture_default, special = USE_DEFAULTS[use]
    topology = answers.topology or topology_default
    document = native_runtime.run('project.new', {'preset': preset, 'name': answers.name})['document']
    wheel = (answers.wheel_format or '406') if use == 'minivelo' else None
    if wheel:
        document = native_runtime.run('project.geometry', {'document': document, 'changes': {
            'front_bsd': WHEEL_BSD[wheel], 'rear_bsd': WHEEL_BSD[wheel]}})['document']
    changes = topology_changes(topology)
    if changes is not None:
        document = native_runtime.run('project.geometry', {'document': document,
                                                           'changes': {'topology': changes}})['document']
    measured = answers.thigh_mm is not None
    posture = answers.posture or (None if special else posture_default)
    if measured:
        measurements = {key[:-3]: getattr(answers, key) for key in RIDER_FIELDS}
        document = native_runtime.run('project.fit.apply', {
            'document': document, 'scheme': 'rider-direct', 'measurements': measurements,
            'target': 'rider_anatomy'})['document']
    # The rider is saved only when the user gave measurements or chose a posture explicitly;
    # otherwise the project stays a frame and the rider study keeps its example values.
    saves_rider = measured or answers.posture is not None
    if saves_rider:
        configuration = dict(document.get('rider') or {})
        configuration.pop('foot_motion', None)
        configuration['torso_deg'] = POSTURE_TORSO_DEG[posture]
        document = native_runtime.run('assembly.rider', {'document': document,
                                                         'configuration': configuration})['document']
    frame = document['frame'] if 'assembly_version' in document else document
    geometry = frame['geometry']
    rider = document.get('rider') if saves_rider else None
    summary = {
        'use': use, 'preset': preset, 'wheel_format': wheel, 'name': geometry['name'], 'topology': topology,
        'topology_default': topology_default, 'posture': posture, 'posture_default': None if special else posture_default,
        'torso_deg': POSTURE_TORSO_DEG[posture] if posture else None,
        'rider_measured': measured, 'rider_saved': saves_rider,
        'rider': {key: rider[key] for key in RIDER_FIELDS} if rider else None,
        'document_kind': 'assembly' if 'assembly_version' in document else 'frame',
        'special_study': special,
        'reach_mm': geometry['reach'], 'stack_mm': geometry['stack'],
        'front_bsd_mm': geometry['front_bsd'], 'rear_bsd_mm': geometry['rear_bsd'],
    }
    return document, summary


def bike_wizard_action(action, draft=None, answers=None, move='stay'):
    if action == 'start':
        state = BikeWizardDraft(wizard_version=2, step='use', answers=BikeWizardAnswers())
    else:
        state = BikeWizardDraft.model_validate(draft)
    values = state.answers
    steps = bike_steps(values)
    current = state.step if state.step in steps else steps[-1]
    if action == 'update':
        if answers is not None:
            patch = BikeWizardAnswers.model_validate(answers).model_dump(exclude_unset=True)
            merged = {**values.model_dump(), **patch}
            if 'use' in patch and merged['use'] != 'minivelo':
                merged['wheel_format'] = None
            if 'use' in patch and USE_DEFAULTS[merged['use'] or 'gravel'][3]:
                # Choosing a special study drops rider answers recorded for an ordinary bike.
                merged.update(dict.fromkeys((*RIDER_FIELDS, 'posture')))
            values = BikeWizardAnswers.model_validate(merged)
        steps = bike_steps(values)
        index = steps.index(current) if current in steps else len(steps) - 1
        delta = {'stay': 0, 'next': 1, 'back': -1}[move]
        current = steps[min(len(steps) - 1, max(0, index + delta))]
    if action == 'confirm' and current != 'review':
        raise ValueError('Review the wizard summary before confirming.')
    document, summary = _resolve_bike(values)
    index = steps.index(current)
    result = {
        'draft': BikeWizardDraft(wizard_version=2, step=current, answers=values).model_dump(exclude_none=True),
        'summary': summary,
        'steps': list(steps),
        'uses': list(USES), 'unavailable_uses': list(UNAVAILABLE_USES),
        'next_step': steps[index + 1] if index + 1 < len(steps) else None,
        'previous_step': steps[index - 1] if index else None,
    }
    if action == 'confirm':
        result['document'] = document
    return result
