"""Persistence model for rider study settings shared with the native core."""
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

    @model_validator(mode='after')
    def foot_landmarks(self):
        if (self.nominal_heel_to_pedal_mm > self.nominal_foot_mm - 1
                or self.ankle_from_heel_mm > self.nominal_foot_mm):
            raise ValueError('Foot landmarks must lie within the nominal foot')
        return self
