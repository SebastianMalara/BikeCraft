"""Shared feature placement (#225); resolved by the native core.

Angles are 0 at the projected top of the section and positive by the
right-hand rule around the member's start-to-end tangent. See
docs/specs/feature-placement.md.
"""
from typing import Literal

from pydantic import Field, model_validator

from .models import StrictModel


class FeaturePlacement(StrictModel):
    reference: Literal['start', 'end', 'percent', 'joint', 'miter_start', 'miter_end'] = 'start'
    offset_mm: float = Field(default=0, ge=-2000, le=2000, strict=True)
    joint: str | None = Field(default=None, pattern=r'^[a-z][a-z0-9_]{0,39}$', exclude_if=lambda v: v is None)
    percent: float | None = Field(default=None, ge=0, le=100, strict=True, exclude_if=lambda v: v is None)
    around: Literal['angle', 'perimeter', 'face'] = 'angle'
    angle_deg: float | None = Field(default=None, ge=-180, le=180, strict=True, exclude_if=lambda v: v is None)
    perimeter_mm: float | None = Field(default=None, ge=-2000, le=2000, strict=True, exclude_if=lambda v: v is None)
    face: Literal['top', 'bottom', 'left', 'right'] | None = Field(default=None, exclude_if=lambda v: v is None)
    face_offset_mm: float | None = Field(default=None, ge=-200, le=200, strict=True, exclude_if=lambda v: v is None)

    @model_validator(mode='after')
    def check_modes(self):
        face = self.face is not None or self.face_offset_mm is not None
        valid = ((self.reference == 'joint') == (self.joint is not None)
                 and (self.reference == 'percent') == (self.percent is not None)
                 and {'angle': self.perimeter_mm is None and not face,
                      'perimeter': self.angle_deg is None and not face and self.perimeter_mm is not None,
                      'face': self.angle_deg is None and self.perimeter_mm is None and self.face is not None}[self.around])
        if not valid:
            raise ValueError('Invalid feature placement: check the reference, its joint or percent, '
                             'and the angle, perimeter or face fields.')
        return self


def reject_in_reference_engine(features):
    if any(getattr(f, 'tool', None) is not None for f in features):
        raise ValueError('A port tool (#227) needs the native core.')
    if any(getattr(f, 'placement', None) is not None for f in features):
        raise ValueError('The Python reference engine resolves only legacy reference/clock positions; '
                         'the shared placement needs the native core.')
