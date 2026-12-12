"""Portable drafts for the optional new-project flows shared by Studio and MCP.

Version 1 is the four-step new-project flow (preset, wheels, geometry, review).
Version 2 is the Studio bike wizard (use, topology, rider profile, declared posture, review).
"""
from copy import deepcopy
from typing import Literal

from pydantic import BaseModel, ConfigDict, Field, StrictFloat, field_validator, model_validator

from .diagnostics import PublicInputError
from . import native_runtime
from .projects import STARTER_LANGUAGES
from .rider import BODY_PROTOCOL, BODY_V2, MEASURED_FIELDS, PREFILL_METHOD, Provenance, estimate_avatar_from_body
from .special_frames import CATALOG, FAMILIES, VARIANTS, APPLICABLE, STUDY_ONLY, variant_topology, catalog_data


Step = Literal['preset', 'wheels', 'geometry', 'review']
Move = Literal['stay', 'next', 'back']
Action = Literal['start', 'resume', 'update', 'confirm']
STEPS = ('preset', 'wheels', 'geometry', 'review')
WHEEL_BSD = {'700c': 622, '650b': 584, '26': 559, '406': 406, '451': 451}


class WizardAnswers(BaseModel):
    model_config = ConfigDict(extra='forbid', allow_inf_nan=False)

    preset: Literal['blank', 'road', 'gravel', 'rigid_mtb', 'minivelo_406', 'minivelo_451'] | None = None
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
            raise PublicInputError('Wizard version must be an integer.')
        return value


def _resolve(answers, language=None):
    preset = answers.preset or 'blank'
    document = native_runtime.run('project.new', {'preset': preset, 'name': answers.name, 'language': language})['document']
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
    if preset.startswith('minivelo_'):
        if not native_runtime.run('project.crank_sweep', {'document': document})['passes_minimum']:
            raise PublicInputError('Minivelo default fails crank and pedal ground clearance')
    geometry = document['geometry']
    return document, {
        'preset': preset, 'name': geometry['name'],
        'front_bsd_mm': geometry['front_bsd'], 'rear_bsd_mm': geometry['rear_bsd'],
        'reach_mm': geometry['reach'], 'stack_mm': geometry['stack'],
    }


def wizard_action(action: Action, draft=None, answers=None, move: Move = 'stay', version: Literal[1, 2] = 1,
                  language=None):
    """Resolve an immutable draft, with a project returned only after review.

    `language` (it, en, de, fr, es, pt) names a project the user left unnamed."""
    if language is not None and language not in STARTER_LANGUAGES:
        raise PublicInputError('Unknown wizard language.')
    if action not in ('start', 'resume', 'update', 'confirm') or move not in ('stay', 'next', 'back'):
        raise PublicInputError('Unknown wizard action or direction.')
    if action != 'update' and (answers is not None or move != 'stay'):
        raise PublicInputError('Only an update can change answers or move between steps.')
    if action == 'start' and draft is not None:
        raise PublicInputError('Start a new draft without an existing draft.')
    if version not in (1, 2) or type(version) is not int:
        raise PublicInputError('Unknown wizard version.')
    if action == 'start' and version == 2 or action != 'start' and isinstance(draft, dict) and draft.get('wizard_version') == 2:
        return bike_wizard_action(action, draft, answers, move, language)
    if action == 'start':
        if draft is not None:
            raise PublicInputError('Start a new draft without an existing draft.')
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
        raise PublicInputError('Review the wizard summary before confirming.')
    document, summary = _resolve(values, language)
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

USES = ('road', 'gravel', 'mtb', 'city', 'minivelo', *APPLICABLE)
Use = Literal[USES]
UNAVAILABLE_USES = ('folding', *STUDY_ONLY)
MiniveloWheel = Literal['406', '451']
TopologyChoice = Literal[tuple(VARIANTS)]
Posture = Literal['aero', 'sport', 'endurance', 'upright']
BIKE_STEPS = ('use', 'topology', 'rider', 'posture', 'review')
# Avatar joint-centre lengths of the rider study (rider-direct fit scheme). Not body measurements.
AVATAR_FIELDS = ('thigh_mm', 'shank_mm', 'torso_mm', 'upper_arm_mm', 'forearm_mm')
# Body measurements of the person, stored in rider.body_measurements under BODY_PROTOCOL.
BODY_FIELDS = ('height_mm', 'inseam_mm', 'torso_mm', 'arm_mm', 'foot_mm', *MEASURED_FIELDS)
BODY_ANSWERS = tuple('body_' + key for key in BODY_FIELDS)
BODY_PREFILL_ANSWERS = ('body_reference_group', 'body_prefill_method', 'body_estimated_fields')
RIDER_ANSWERS = (*BODY_ANSWERS, 'body_provenance', 'body_leg_provenance', 'body_shoulder_provenance', *BODY_PREFILL_ANSWERS, *AVATAR_FIELDS, 'posture')
# Ordinary presets remain here; special families and variants come from the shared catalog.
USE_DEFAULTS = {
    'road': ('road', 'diamond', None),
    'gravel': ('gravel', 'diamond', None),
    'mtb': ('rigid_mtb', 'diamond', None),
    'city': ('gravel', 'step-through', None),
    # Wheel-specific rigid geometry is selected below; no folding model.
    'minivelo': ('minivelo_406', 'diamond', None),
}

for _family in APPLICABLE:
    _definition = FAMILIES[_family]
    USE_DEFAULTS[_family] = (_definition['base_preset'], _definition['default_variant'],
        None if _definition['capabilities']['supports_rider'] else (_definition.get('study_operation') or _family).split('.')[-1])


def topology_changes(choice):
    definition = VARIANTS[choice]
    return deepcopy(definition.get('ordinary_topology', definition['topology']))


def tandem_topology_changes(choice):
    return variant_topology('tandem', choice)


class BikeWizardAnswers(BaseModel):
    model_config = ConfigDict(extra='forbid', allow_inf_nan=False)

    use: Use | None = None
    road_setup: Literal['frame', 'equipped'] | None = None
    name: str | None = Field(default=None, max_length=120)
    wheel_format: MiniveloWheel | None = None
    topology: TopologyChoice | None = None
    tandem: dict[str, StrictFloat] | None = None
    front_cargo: dict[str, StrictFloat] | None = None
    longtail: dict[str, StrictFloat] | None = None
    # Body measurements (mm), each optional; the method is BikeCraft's body protocol.
    body_height_mm: StrictFloat | None = Field(default=None, ge=900, le=2300)
    body_inseam_mm: StrictFloat | None = Field(default=None, ge=450, le=1100)
    body_torso_mm: StrictFloat | None = Field(default=None, ge=350, le=850)
    body_arm_mm: StrictFloat | None = Field(default=None, ge=450, le=950)
    body_foot_mm: StrictFloat | None = Field(default=None, ge=150, le=350)
    body_thigh_mm: StrictFloat | None = Field(default=None, ge=150, le=700)
    body_shank_mm: StrictFloat | None = Field(default=None, ge=150, le=700)
    body_shoulder_width_mm: StrictFloat | None = Field(default=None, ge=200, le=600)
    body_leg_provenance: Provenance | None = None
    body_shoulder_provenance: Provenance | None = None
    body_provenance: Provenance | None = None
    body_reference_group: Literal['male', 'female'] | None = None
    body_prefill_method: Literal['ansur2-height-quantile-p50-v1'] | None = None
    body_estimated_fields: list[Literal['inseam_mm', 'torso_mm', 'arm_mm', 'foot_mm']] | None = None
    # Advanced: avatar joint-centre lengths for the posture study, all five or none.
    thigh_mm: StrictFloat | None = Field(default=None, ge=100, le=800)
    shank_mm: StrictFloat | None = Field(default=None, ge=100, le=800)
    torso_mm: StrictFloat | None = Field(default=None, ge=120, le=950)
    upper_arm_mm: StrictFloat | None = Field(default=None, ge=80, le=650)
    forearm_mm: StrictFloat | None = Field(default=None, ge=80, le=650)
    # Declared preference only: no angle and no geometry follow from it.
    posture: Posture | None = None

    @field_validator('name')
    @classmethod
    def strip_name(cls, value):
        return (value.strip() or None) if value is not None else None

    @model_validator(mode='after')
    def complete_rider(self):
        avatar = [getattr(self, key) is not None for key in AVATAR_FIELDS]
        if any(avatar) and not all(avatar):
            raise PublicInputError('Enter all five avatar lengths or leave them all blank.')
        body = any(getattr(self, key) is not None for key in BODY_ANSWERS)
        if (self.body_thigh_mm is None) != (self.body_shank_mm is None):
            raise PublicInputError('Enter both leg segments or clear both.')
        if self.body_leg_provenance and self.body_thigh_mm is None:
            raise PublicInputError('Leg provenance requires leg measurements.')
        if self.body_shoulder_provenance and self.body_shoulder_width_mm is None:
            raise PublicInputError('Shoulder provenance requires shoulder width.')
        if body and self.body_provenance is None:
            raise PublicInputError('Say who took the body measurements.')
        if self.body_estimated_fields is not None:
            if len(set(self.body_estimated_fields)) != len(self.body_estimated_fields):
                raise PublicInputError('Duplicate estimated body fields.')
            if self.body_estimated_fields:
                if self.body_reference_group is None or self.body_prefill_method != PREFILL_METHOD or self.body_height_mm is None:
                    raise PublicInputError('Estimated body fields require height, M/F reference group and prefill method.')
                for field in self.body_estimated_fields:
                    if getattr(self, 'body_' + field) is None:
                        raise PublicInputError(f'Estimated body field {field} must have a value.')
        if self.wheel_format is not None and self.use != 'minivelo':
            raise PublicInputError('406 and 451 mm wheels are offered only for a minivelo.')
        if self.road_setup is not None and self.use != 'road':
            raise PublicInputError('The road starter setup requires Road use.')
        if self.tandem is not None and (self.use != 'tandem' or self.tandem.keys() - {f['key'] for f in FAMILIES['tandem']['launch_fields']}):
            raise PublicInputError('Invalid tandem dimensions.')
        if self.front_cargo is not None and not FAMILIES.get(self.use, {}).get('cargo_presets'):
            raise PublicInputError('Cargo inputs require a front cargo frame.')
        if self.longtail is not None and self.use != 'longtail':
            raise PublicInputError('Longtail inputs are offered only for a longtail.')
        special = USE_DEFAULTS[self.use or 'gravel'][2]
        if special and any(getattr(self, key) is not None for key in RIDER_ANSWERS):
            raise PublicInputError('Tandem and long-john studies start from a frame without saved rider settings.')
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
            raise PublicInputError('Wizard version must be an integer.')
        return value


def bike_steps(answers):
    """Steps that apply to the chosen use; special studies skip rider and posture."""
    if USE_DEFAULTS[answers.use or 'gravel'][2]:
        return ('use', 'topology', 'review')
    return BIKE_STEPS


def body_profile(answers):
    """rider.body_measurements from the answers, or None when no body value was given."""
    values = {key: getattr(answers, 'body_' + key) for key in BODY_FIELDS}
    if all(value is None for value in values.values()):
        return None
    profile = {'protocol': BODY_PROTOCOL, 'provenance': answers.body_provenance,
               **{key: value for key, value in values.items() if value is not None}}
    if any(key in profile for key in MEASURED_FIELDS):
        profile['protocol'] = BODY_V2
    if answers.body_leg_provenance:
        profile['leg_provenance'] = answers.body_leg_provenance
    if answers.body_shoulder_provenance:
        profile['shoulder_provenance'] = answers.body_shoulder_provenance
    if answers.body_reference_group is not None:
        profile['reference_group'] = answers.body_reference_group
    if answers.body_prefill_method is not None:
        profile['prefill_method'] = answers.body_prefill_method
    if answers.body_estimated_fields:
        profile['estimated_fields'] = list(answers.body_estimated_fields)
    return profile


def _resolve_bike(answers, language=None):
    use = answers.use or 'gravel'
    preset, topology_default, special = USE_DEFAULTS[use]
    topology = answers.topology or topology_default
    wheel = (answers.wheel_format or '406') if use == 'minivelo' else None
    if wheel:
        preset = 'minivelo_' + wheel
    tandem = front_cargo = longtail = None
    if use in APPLICABLE:
        payload = {'family':use, 'variant':topology}
        if answers.name:
            payload['name'] = answers.name
        if FAMILIES[use].get('cargo_presets'):
            payload['configuration'] = answers.front_cargo or {}
        if use == 'tandem':
            payload['configuration'] = answers.tandem or {}
        if use == 'longtail':
            from .longtail_configuration import LongtailConfiguration
            inputs = answers.longtail or {}
            config_fields = LongtailConfiguration.model_fields
            payload['configuration'] = {k:v for k,v in inputs.items() if k in config_fields}
            payload['geometry'] = {k:v for k,v in inputs.items() if k not in config_fields}
        generated = native_runtime.run('project.special_frame.apply', payload)
        tandem = generated.get('tandem')
        front_cargo = generated.get('front_cargo')
        document, longtail = generated['document'], generated.get('longtail')
    else:
        document = native_runtime.run('project.new', {'preset':preset, 'name':answers.name, 'language':language})['document']
        # City shares the base dimensions of Gravel and keeps its own stay geometry.
        if use == 'city':
            document['geometry'].pop('seat_stay_drop', None)
            document['evidence'].pop('seat_stay_drop', None)
        changes = topology_changes(topology)
        if changes is not None:
            document = native_runtime.run('project.geometry', {'document':document, 'changes':{'topology':changes}})['document']
    equipped = answers.road_setup == 'equipped'
    if equipped:
        # Use the same nominal equipment as the three Studio mounting actions.
        for operation in ('assembly.front_end', 'assembly.seating', 'assembly.drivetrain'):
            document = native_runtime.run(operation, {'document': document})['document']
    avatar = answers.thigh_mm is not None
    body = body_profile(answers)
    saves_rider = avatar or body is not None or answers.posture is not None
    if avatar:
        # Same transaction as Fit assistito → rilievo diretto; the core marks the avatar as entered.
        measurements = {key[:-3]: getattr(answers, key) for key in AVATAR_FIELDS}
        document = native_runtime.run('project.fit.apply', {
            'document': document, 'scheme': 'rider-direct', 'measurements': measurements,
            'target': 'rider_anatomy'})['document']
    if saves_rider:
        # When body measurements are given without explicit avatar lengths, derive the documented
        # ANSUR II avatar segment estimates so the side drawing reflects the saved profile.
        # Explicit avatar lengths (from rider-direct above) are preserved untouched.
        configuration = dict(document.get('rider') or {'avatar_basis': 'example'})
        configuration.pop('body_measurements', None)
        configuration.pop('posture_preference', None)
        if body is not None:
            configuration['body_measurements'] = body
            if not avatar:
                estimate = estimate_avatar_from_body(body)
                if estimate['values']:
                    configuration.update(estimate['values'])
                    configuration['avatar_basis'] = 'profile_estimated'
        if answers.posture is not None:
            configuration['posture_preference'] = answers.posture
        document = native_runtime.run('assembly.rider', {'document': document,
                                                         'configuration': configuration})['document']
    frame = document['frame'] if 'assembly_version' in document else document
    geometry = frame['geometry']
    rider = document.get('rider') if saves_rider else None
    minivelo = None
    if wheel:
        minivelo = native_runtime.run('project.crank_sweep', {'document': document})
        if not minivelo['passes_minimum']:
            raise PublicInputError('Minivelo default fails crank and pedal ground clearance')
    summary = {
        'use': use, 'preset': preset, 'wheel_format': wheel, 'name': geometry['name'], 'topology': topology,
        'topology_default': topology_default,
        'body_measurements': body, 'body_protocol': body['protocol'] if body else BODY_PROTOCOL,
        'posture_preference': answers.posture,
        'avatar_basis': rider.get('avatar_basis') if rider else None,
        'avatar': {key: rider[key] for key in AVATAR_FIELDS} if rider else None,
        'rider_saved': saves_rider,
        'document_kind': 'assembly' if 'assembly_version' in document else 'frame',
        'special_study': None if front_cargo or tandem else special,
        'reach_mm': geometry['reach'], 'stack_mm': geometry['stack'],
        'front_bsd_mm': geometry['front_bsd'], 'rear_bsd_mm': geometry['rear_bsd'],
    }
    if minivelo is not None:
        summary['minivelo'] = minivelo
    if use == 'road':
        summary['road_setup'] = 'equipped' if equipped else 'frame'
    if tandem:
        summary["tandem"] = {k:tandem[k] for k in ("inputs","wheelbase_mm")}
    if front_cargo:
        summary['front_cargo'] = {k:front_cargo[k] for k in ('inputs','wheelbase_mm')}
    if longtail is not None:
        summary['longtail'] = longtail
    return document, summary


def bike_wizard_action(action, draft=None, answers=None, move='stay', language=None):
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
            if 'use' in patch and 'road_setup' not in patch and merged['use'] != 'road':
                merged['road_setup'] = None
            if 'use' in patch and merged['use'] != 'tandem':
                merged['tandem'] = None
            if 'use' in patch and 'front_cargo' not in patch:
                merged['front_cargo'] = None
            if 'use' in patch and merged['use'] != 'longtail':
                merged['longtail'] = None
            if 'use' in patch and USE_DEFAULTS[merged['use'] or 'gravel'][2]:
                # Choosing a special study drops rider answers recorded for an ordinary bike.
                merged.update(dict.fromkeys(RIDER_ANSWERS))
            values = BikeWizardAnswers.model_validate(merged)
        steps = bike_steps(values)
        index = steps.index(current) if current in steps else len(steps) - 1
        delta = {'stay': 0, 'next': 1, 'back': -1}[move]
        current = steps[min(len(steps) - 1, max(0, index + delta))]
    if action == 'confirm' and current != 'review':
        raise PublicInputError('Review the wizard summary before confirming.')
    document, summary = _resolve_bike(values, language)
    index = steps.index(current)
    result = {
        'draft': BikeWizardDraft(wizard_version=2, step=current, answers=values).model_dump(exclude_none=True),
        'summary': summary,
        'steps': list(steps),
        'uses': list(USES), 'unavailable_uses': list(UNAVAILABLE_USES),
        'special_frames': catalog_data(),
        'next_step': steps[index + 1] if index + 1 < len(steps) else None,
        'previous_step': steps[index - 1] if index else None,
    }
    if action == 'confirm':
        result['document'] = document
    return result
