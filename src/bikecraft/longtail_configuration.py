"""Persisted longtail envelope; material layout is generated and validated by Rust."""
from pydantic import BaseModel, ConfigDict, Field, model_validator


class LongtailConfiguration(BaseModel):
    model_config = ConfigDict(extra='forbid', allow_inf_nan=False, strict=True)
    deck_front_from_axle_mm: float = Field(ge=-300, le=900)
    deck_length_mm: float = Field(ge=200, le=1500)
    deck_width_mm: float = Field(ge=80, le=700)
    deck_thickness_mm: float = Field(ge=6, le=100)
    deck_top_from_axle_mm: float = Field(ge=50, le=700)
    min_tire_clearance_mm: float = Field(default=10, ge=0, le=200)
    load_height_mm: float | None = Field(default=None, ge=0, le=1500, exclude_if=lambda v: v is None)
    load_width_mm: float | None = Field(default=None, ge=50, le=700, exclude_if=lambda v: v is None)

    @model_validator(mode='after')
    def rear_extent(self):
        if self.deck_front_from_axle_mm >= self.deck_length_mm:
            raise ValueError('A longtail deck must extend behind the rear axle')
        return self
