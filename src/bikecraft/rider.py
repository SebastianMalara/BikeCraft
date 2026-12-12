"""Persistence model and ANSUR II anthropometry helpers shared with the native core."""
import json
import math
from pathlib import Path
from typing import Literal

from pydantic import Field, model_validator

from .models import StrictModel

_ANTHROPOMETRY_PATH = Path(__file__).resolve().parent / 'data' / 'rider_anthropometry.json'
ANTHROPOMETRY_DATA = json.loads(_ANTHROPOMETRY_PATH.read_text(encoding='utf-8'))
PREFILL_METHOD = ANTHROPOMETRY_DATA['prefill_method']
AVATAR_MAPPING_METHOD = ANTHROPOMETRY_DATA['avatar_mapping_method']
AVATAR_DEFAULTS = {
    'thigh_mm': 450.0,
    'shank_mm': 430.0,
    'torso_mm': 490.0,
    'upper_arm_mm': 310.0,
    'forearm_mm': 295.0,
    'nominal_foot_mm': 270.0,
    'nominal_heel_to_pedal_mm': 170.0,
    'ankle_above_sole_mm': 65.0,
}


def _round_mm(value: float) -> float:
    """Positive half-up rounding to whole mm matching Rust and JS."""
    return float(math.floor(value + 0.5))


def _group_data(reference_group: str | None) -> dict:
    groups = ANTHROPOMETRY_DATA['groups']
    if reference_group in ('male', 'female'):
        return groups[reference_group]
    return groups['unspecified']


def estimate_body_from_height(height_mm: float, reference_group: Literal['male', 'female']) -> dict:
    """Estimate BikeCraft body measurements from stature and ANSUR II M/F reference group."""
    if reference_group not in ('male', 'female'):
        raise ValueError('Reference group must be "male" or "female".')
    group = _group_data(reference_group)
    lo, hi = float(group['stature_min_mm']), float(group['stature_max_mm'])
    if not math.isfinite(height_mm) or height_mm < lo or height_mm > hi:
        raise ValueError(
            f"Stature must be within the ANSUR II {group['code']} reference range ({lo:.0f}-{hi:.0f} mm)."
        )
    models = group['from_height']
    return {
        'reference_group': reference_group,
        'prefill_method': PREFILL_METHOD,
        'height_mm': float(height_mm),
        'inseam_mm': _round_mm(models['inseam_mm']['intercept_mm'] + models['inseam_mm']['slope'] * height_mm),
        'torso_mm': _round_mm(models['torso_mm']['intercept_mm'] + models['torso_mm']['slope'] * height_mm),
        'arm_mm': _round_mm(models['arm_mm']['intercept_mm'] + models['arm_mm']['slope'] * height_mm),
        'foot_mm': _round_mm(models['foot_mm']['intercept_mm'] + models['foot_mm']['slope'] * height_mm),
    }


def estimate_avatar_from_body(body: dict | None) -> dict:
    """Derive sagittal avatar segment lengths from saved BikeCraft body measurements via ANSUR II."""
    body = body or {}
    reference_group = body.get('reference_group') if body.get('reference_group') in ('male', 'female') else None
    group = _group_data(reference_group)
    height = body.get('height_mm')
    lo, hi = float(group['stature_min_mm']), float(group['stature_max_mm'])
    valid_height = float(height) if isinstance(height, (int, float)) and not isinstance(height, bool) and math.isfinite(height) and lo <= height <= hi else None
    height_out_of_range = height is not None and valid_height is None

    values: dict[str, float] = {}
    derived_fields: dict[str, str] = {}
    example_fields: list[str] = []
    ab = group['avatar_from_body']
    fh = group['from_height']

    def eval_m(model: dict, x: float) -> float:
        return _round_mm(model['intercept_mm'] + model['slope'] * x)

    inseam = body.get('inseam_mm')
    if body.get('thigh_mm') is not None and body.get('shank_mm') is not None:
        for key in ('thigh_mm', 'shank_mm'):
            values[key] = body[key]
            derived_fields[key] = key
    elif inseam is not None:
        values['thigh_mm'] = eval_m(ab['thigh_mm'], float(inseam))
        values['shank_mm'] = eval_m(ab['shank_mm'], float(inseam))
        derived_fields['thigh_mm'] = 'inseam_mm'
        derived_fields['shank_mm'] = 'inseam_mm'
    elif valid_height is not None:
        values['thigh_mm'] = eval_m(fh['avatar_thigh_mm'], valid_height)
        values['shank_mm'] = eval_m(fh['avatar_shank_mm'], valid_height)
        derived_fields['thigh_mm'] = 'height_mm'
        derived_fields['shank_mm'] = 'height_mm'
    else:
        example_fields.extend(['thigh_mm', 'shank_mm'])

    torso = body.get('torso_mm')
    if torso is not None:
        values['torso_mm'] = eval_m(ab['torso_mm'], float(torso))
        derived_fields['torso_mm'] = 'torso_mm'
    elif valid_height is not None:
        values['torso_mm'] = eval_m(fh['avatar_torso_mm'], valid_height)
        derived_fields['torso_mm'] = 'height_mm'
    else:
        example_fields.append('torso_mm')

    arm = body.get('arm_mm')
    if arm is not None:
        upper = eval_m(ab['upper_arm_mm'], float(arm))
        values['upper_arm_mm'] = upper
        values['forearm_mm'] = _round_mm(float(arm) - upper)
        derived_fields['upper_arm_mm'] = 'arm_mm'
        derived_fields['forearm_mm'] = 'arm_mm'
    elif valid_height is not None:
        values['upper_arm_mm'] = eval_m(fh['avatar_upper_arm_mm'], valid_height)
        values['forearm_mm'] = eval_m(fh['avatar_forearm_mm'], valid_height)
        derived_fields['upper_arm_mm'] = 'height_mm'
        derived_fields['forearm_mm'] = 'height_mm'
    else:
        example_fields.extend(['upper_arm_mm', 'forearm_mm'])

    foot = body.get('foot_mm')
    if foot is not None:
        foot_rounded = _round_mm(float(foot))
        values['nominal_foot_mm'] = foot_rounded
        values['nominal_heel_to_pedal_mm'] = max(1.0, min(foot_rounded - 1.0, eval_m(ab['nominal_heel_to_pedal_mm'], float(foot))))
        values['ankle_above_sole_mm'] = eval_m(ab['ankle_above_sole_mm'], float(foot))
        derived_fields['nominal_foot_mm'] = 'foot_mm'
        derived_fields['nominal_heel_to_pedal_mm'] = 'foot_mm'
        derived_fields['ankle_above_sole_mm'] = 'foot_mm'
    elif valid_height is not None:
        foot_est = eval_m(fh['nominal_foot_mm'], valid_height)
        values['nominal_foot_mm'] = foot_est
        values['nominal_heel_to_pedal_mm'] = max(1.0, min(foot_est - 1.0, eval_m(fh['nominal_heel_to_pedal_mm'], valid_height)))
        values['ankle_above_sole_mm'] = eval_m(fh['ankle_above_sole_mm'], valid_height)
        derived_fields['nominal_foot_mm'] = 'height_mm'
        derived_fields['nominal_heel_to_pedal_mm'] = 'height_mm'
        derived_fields['ankle_above_sole_mm'] = 'height_mm'
    else:
        example_fields.extend(['nominal_foot_mm', 'nominal_heel_to_pedal_mm', 'ankle_above_sole_mm'])

    return {
        'method': AVATAR_MAPPING_METHOD,
        'reference_group': reference_group,
        'values': values,
        'derived_fields': derived_fields,
        'example_fields': example_fields,
        'height_out_of_range': height_out_of_range,
    }


class FootMotion(StrictModel):
    phase_a_deg: float = Field(strict=True, ge=0, lt=360)
    pitch_a_deg: float = Field(strict=True, ge=-45, le=45)
    phase_b_deg: float = Field(strict=True, ge=0, lt=360)
    pitch_b_deg: float = Field(strict=True, ge=-45, le=45)

    @model_validator(mode='after')
    def distinct_phases(self):
        if self.phase_a_deg == self.phase_b_deg:
            raise ValueError('Foot motion phases must be distinct')
        return self


BODY_PROTOCOL = 'bikecraft-body-v1'
BODY_V2 = 'bikecraft-body-v2'
MEASURED_FIELDS = ('thigh_mm', 'shank_mm', 'shoulder_width_mm')
Provenance = Literal['self_measured', 'assisted', 'fitter']

# Method of each body measurement under BODY_PROTOCOL. BikeCraft's own wording, not yet validated
# against a published fitting protocol; kept with the profile so the origin of each value stays known.
BODY_METHODS = {
    'height_mm': 'Standing barefoot against a wall, heels together; floor to top of head.',
    'inseam_mm': 'Standing barefoot, feet 15-20 cm apart; a level or book pressed up firmly into the crotch; floor to its top edge.',
    'torso_mm': 'From the crotch reference used for the inseam to the sternal notch, standing upright.',
    'arm_mm': 'Arm straight out to the side; acromion (shoulder tip) to the centre of the closed fist.',
    'foot_mm': 'Standing barefoot with weight on the foot; back of the heel to the tip of the longest toe.',
}


EstimatedBodyField = Literal['inseam_mm', 'torso_mm', 'arm_mm', 'foot_mm']


class BodyMeasurements(StrictModel):
    """Optional body measurements of the person, in mm, with optional ANSUR II prefill provenance."""
    protocol: Literal['bikecraft-body-v1', 'bikecraft-body-v2']
    provenance: Provenance
    thigh_mm: float | None = Field(default=None, strict=True, ge=150, le=700, exclude_if=lambda value: value is None)
    shank_mm: float | None = Field(default=None, strict=True, ge=150, le=700, exclude_if=lambda value: value is None)
    shoulder_width_mm: float | None = Field(default=None, strict=True, ge=200, le=600, exclude_if=lambda value: value is None)
    leg_provenance: Provenance | None = Field(default=None, exclude_if=lambda value: value is None)
    shoulder_provenance: Provenance | None = Field(default=None, exclude_if=lambda value: value is None)
    height_mm: float | None = Field(default=None, strict=True, ge=900, le=2300, exclude_if=lambda value: value is None)
    inseam_mm: float | None = Field(default=None, strict=True, ge=450, le=1100, exclude_if=lambda value: value is None)
    torso_mm: float | None = Field(default=None, strict=True, ge=350, le=850, exclude_if=lambda value: value is None)
    arm_mm: float | None = Field(default=None, strict=True, ge=450, le=950, exclude_if=lambda value: value is None)
    foot_mm: float | None = Field(default=None, strict=True, ge=150, le=350, exclude_if=lambda value: value is None)
    reference_group: Literal['male', 'female'] | None = Field(default=None, exclude_if=lambda value: value is None)
    prefill_method: Literal['ansur2-height-quantile-p50-v1'] | None = Field(default=None, exclude_if=lambda value: value is None)
    estimated_fields: list[EstimatedBodyField] | None = Field(default=None, exclude_if=lambda value: value is None)

    @model_validator(mode='after')
    def some_value(self):
        for field in (*MEASURED_FIELDS, 'leg_provenance', 'shoulder_provenance'):
            if field in self.model_fields_set and (self.protocol != BODY_V2 or getattr(self, field) is None):
                raise ValueError(f'Use {BODY_V2} and a non-null value for {field}')
        if (self.thigh_mm is None) != (self.shank_mm is None):
            raise ValueError('Enter both thigh_mm and shank_mm or clear both.')
        if self.leg_provenance and self.thigh_mm is None:
            raise ValueError('leg_provenance requires both leg segments')
        if self.shoulder_provenance and self.shoulder_width_mm is None:
            raise ValueError('shoulder_provenance requires shoulder_width_mm')
        if all(getattr(self, key) is None for key in (*BODY_METHODS, *MEASURED_FIELDS)):
            raise ValueError('Enter at least one body measurement or remove the profile')
        if self.estimated_fields is not None:
            if len(set(self.estimated_fields)) != len(self.estimated_fields):
                raise ValueError('Duplicate estimated body fields')
            if self.estimated_fields:
                if self.reference_group is None or self.prefill_method != PREFILL_METHOD or self.height_mm is None:
                    raise ValueError('Estimated fields require height_mm, reference_group and prefill_method')
                for field in self.estimated_fields:
                    if getattr(self, field) is None:
                        raise ValueError(f'Estimated field {field} must have a value')
        return self


class RiderConfiguration(StrictModel):
    thigh_mm: float = Field(default=450, strict=True, ge=100, le=800)
    shank_mm: float = Field(default=430, strict=True, ge=100, le=800)
    torso_mm: float = Field(default=490, strict=True, ge=120, le=950)
    upper_arm_mm: float = Field(default=310, strict=True, ge=80, le=650)
    forearm_mm: float = Field(default=295, strict=True, ge=80, le=650)
    hip_x_mm: float = Field(default=-18, strict=True, ge=-150, le=150)
    hip_z_mm: float = Field(default=90, strict=True, ge=0, le=250)
    torso_deg: float = Field(default=40, strict=True, ge=0, le=100)
    ankle_from_heel_mm: float = Field(default=65, strict=True, ge=0, le=400)
    ankle_above_sole_mm: float = Field(default=65, strict=True, ge=0, le=150)
    nominal_foot_mm: float = Field(default=270, strict=True, ge=120, le=400)
    nominal_heel_to_pedal_mm: float = Field(default=170, strict=True, ge=1, le=399)
    foot_motion: FootMotion | None = None
    # Whether the avatar lengths are the mannequin example, derived from the body profile via
    # ANSUR II (`profile_estimated`), or entered directly; absent in older files.
    avatar_basis: Literal['example', 'profile_estimated', 'entered'] | None = Field(
        default=None, exclude_if=lambda value: value is None)
    body_measurements: BodyMeasurements | None = Field(default=None, exclude_if=lambda value: value is None)
    # Declared preference only: it sets no torso angle and changes no geometry.
    posture_preference: Literal['aero', 'sport', 'endurance', 'upright'] | None = Field(
        default=None, exclude_if=lambda value: value is None)

    @model_validator(mode='after')
    def foot_landmarks(self):
        body = self.body_measurements
        if body and body.protocol == BODY_V2 and self.avatar_basis in ('example', 'profile_estimated'):
            values = estimate_avatar_from_body(body.model_dump())['values']
            if values or self.avatar_basis == 'profile_estimated':
                for key, default in AVATAR_DEFAULTS.items():
                    setattr(self, key, values.get(key, default))
                self.avatar_basis = 'profile_estimated' if values else 'example'
        if (self.nominal_heel_to_pedal_mm > self.nominal_foot_mm - 1
                or self.ankle_from_heel_mm > self.nominal_foot_mm):
            raise ValueError('Foot landmarks must lie within the nominal foot')
        return self
