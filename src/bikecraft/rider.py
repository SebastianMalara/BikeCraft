"""Persistence model for rider study settings shared with the native core."""
from typing import Literal

from pydantic import Field, model_validator

from .models import StrictModel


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
# Method of each body measurement under BODY_PROTOCOL. BikeCraft's own wording, not yet validated
# against a published fitting protocol; kept with the profile so the origin of each value stays known.
BODY_METHODS = {
    'height_mm': 'Standing barefoot against a wall, heels together; floor to top of head.',
    'inseam_mm': 'Standing barefoot, feet 15-20 cm apart; a level or book pressed up firmly into the crotch; floor to its top edge.',
    'torso_mm': 'From the crotch reference used for the inseam to the sternal notch, standing upright.',
    'arm_mm': 'Arm straight out to the side; acromion (shoulder tip) to the centre of the closed fist.',
    'foot_mm': 'Standing barefoot with weight on the foot; back of the heel to the tip of the longest toe.',
}


class BodyMeasurements(StrictModel):
    """Optional body measurements of the person, in mm. Never converted into avatar lengths."""
    protocol: Literal['bikecraft-body-v1']
    provenance: Literal['self_measured', 'assisted', 'fitter']
    height_mm: float | None = Field(default=None, strict=True, ge=900, le=2300, exclude_if=lambda value: value is None)
    inseam_mm: float | None = Field(default=None, strict=True, ge=450, le=1100, exclude_if=lambda value: value is None)
    torso_mm: float | None = Field(default=None, strict=True, ge=350, le=850, exclude_if=lambda value: value is None)
    arm_mm: float | None = Field(default=None, strict=True, ge=450, le=950, exclude_if=lambda value: value is None)
    foot_mm: float | None = Field(default=None, strict=True, ge=150, le=350, exclude_if=lambda value: value is None)

    @model_validator(mode='after')
    def some_value(self):
        if all(getattr(self, key) is None for key in BODY_METHODS):
            raise ValueError('Enter at least one body measurement or remove the profile')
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
    # Whether the avatar lengths are the mannequin example or entered values; absent in older files.
    avatar_basis: Literal['example', 'entered'] | None = Field(default=None, exclude_if=lambda value: value is None)
    body_measurements: BodyMeasurements | None = Field(default=None, exclude_if=lambda value: value is None)
    # Declared preference only: it sets no torso angle and changes no geometry.
    posture_preference: Literal['aero', 'sport', 'endurance', 'upright'] | None = Field(
        default=None, exclude_if=lambda value: value is None)

    @model_validator(mode='after')
    def foot_landmarks(self):
        if (self.nominal_heel_to_pedal_mm > self.nominal_foot_mm - 1
                or self.ankle_from_heel_mm > self.nominal_foot_mm):
            raise ValueError('Foot landmarks must lie within the nominal foot')
        return self
