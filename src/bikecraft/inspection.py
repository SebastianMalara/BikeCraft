"""Finished-frame inspection readings, bound to the measured project revision (#242).

Mirrors the core loader (`crates/bikecraft-core/src/inspection.rs`); see
`docs/specs/frame-inspection.md`.
"""
from typing import Annotated, Literal

from pydantic import Field, field_validator, model_validator

from .models import StrictModel
from .saved_numbers import SavedNumber, SavedRange

UNITS = {'head_angle': 'deg', 'seat_angle': 'deg', 'reach': 'mm', 'stack': 'mm',
         'chainstay': 'mm', 'bb_drop': 'mm', 'rear_left': 'mm', 'rear_right': 'mm'}
ReadingId = Literal['head_angle', 'seat_angle', 'reach', 'stack', 'chainstay', 'bb_drop', 'rear_left', 'rear_right']
Line = Annotated[str, Field(max_length=120)]


class Reading(StrictModel):
    id: ReadingId
    unit: Literal['mm', 'deg']
    design: SavedNumber
    measured: SavedNumber
    tolerance: Annotated[SavedNumber, SavedRange(0, 100)]

    @model_validator(mode='after')
    def matching_unit(self):
        if UNITS[self.id] != self.unit:
            raise ValueError('Unknown, repeated or mis-united inspection reading')
        return self


class Record(StrictModel):
    id: str = Field(pattern=r'^[A-Za-z0-9_]{1,32}$')
    revision: str = Field(pattern=r'^[0-9a-f]{64}$')
    measured_on: Line = Field(default=None, exclude_if=lambda v: v is None)
    note: Line = Field(default=None, exclude_if=lambda v: v is None)
    readings: list[Reading] = Field(min_length=1)

    @field_validator('measured_on', 'note')
    @classmethod
    def single_line(cls, text):
        if any(ord(c) < 32 or 127 <= ord(c) <= 159 for c in text):
            raise ValueError('Inspection dates and notes are single lines up to 120 characters')
        return text

    @model_validator(mode='after')
    def unique_readings(self):
        if len({r.id for r in self.readings}) != len(self.readings):
            raise ValueError('Unknown, repeated or mis-united inspection reading')
        return self


class Inspection(StrictModel):
    records: list[Record] = Field(default_factory=list, max_length=50)

    @model_validator(mode='after')
    def unique_records(self):
        if len({r.id for r in self.records}) != len(self.records):
            raise ValueError('Inspection record ids are unique words of up to 32 letters, digits or _')
        return self

    def empty(self):
        return not self.records
