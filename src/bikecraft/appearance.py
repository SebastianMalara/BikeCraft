"""Portable paint and bounded, inert vector artwork."""
from typing import Annotated, Literal

from pydantic import Field, field_validator, model_validator

from .models import StrictModel

PaintPart = Literal['top_tube', 'down_tube', 'seat_tube', 'head_tube', 'seat_stays', 'chain_stays', 'bb_shell', 'fork']
MarkTube = Literal['top_tube', 'down_tube', 'seat_tube', 'head_tube']
Color = Annotated[str, Field(pattern=r'^#[0-9a-fA-F]{6}$')]
Coordinate = Annotated[float, Field(strict=True, ge=-.5, le=.5)]
Polygon = Annotated[list[tuple[Coordinate, Coordinate]], Field(min_length=3, max_length=64)]


class TextArt(StrictModel):
    kind: Literal['text']
    text: str = Field(min_length=1, max_length=40)

    @field_validator('text')
    @classmethod
    def single_line(cls, text):
        if not text.strip() or any(ord(c) < 32 or 127 <= ord(c) <= 159 for c in text):
            raise ValueError('Text decals require a single line')
        return text


class VectorArt(StrictModel):
    kind: Literal['vector']
    polygons: list[Polygon] = Field(min_length=1, max_length=24)


class Mark(StrictModel):
    id: str = Field(pattern=r'^[a-zA-Z0-9-]{1,32}$')
    tube: MarkTube
    station_pct: float = Field(strict=True, ge=0, le=100)
    offset_mm: float = Field(strict=True, ge=-60, le=60)
    size_mm: float = Field(strict=True, ge=4, le=120)
    rotation_deg: float = Field(strict=True, ge=-180, le=180)
    color: Color
    art: TextArt | VectorArt = Field(discriminator='kind')

    @field_validator('color')
    @classmethod
    def lowercase_color(cls, value):
        return value.lower()


class Appearance(StrictModel):
    base: Color | None = Field(default=None, exclude_if=lambda v: v is None)
    colors: dict[PaintPart, Color] = Field(default_factory=dict, exclude_if=lambda v: not v)
    marks: list[Mark] = Field(default_factory=list, max_length=12, exclude_if=lambda v: not v)

    @field_validator('base')
    @classmethod
    def lowercase_base(cls, value):
        return value.lower() if value else None

    @field_validator('colors')
    @classmethod
    def lowercase_colors(cls, value):
        return {key: color.lower() for key, color in value.items()}

    @model_validator(mode='after')
    def unique_marks(self):
        if len({mark.id for mark in self.marks}) != len(self.marks):
            raise ValueError('Decal IDs must be unique')
        return self

    def empty(self):
        return self.base is None and not self.colors and not self.marks
