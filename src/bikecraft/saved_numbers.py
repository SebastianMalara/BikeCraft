"""Numeric annotations for values the core stores as JSON."""
from dataclasses import dataclass
from typing import Annotated

from annotated_types import GroupedMetadata, Interval
from pydantic import Field, StrictInt, WithJsonSchema


SavedNumber = Annotated[
    StrictInt | Annotated[float, Field(strict=True, allow_inf_nan=False)],
    WithJsonSchema({'type': 'number'}),
]


@dataclass(frozen=True)
class SavedRange(GroupedMetadata):
    minimum: int | float
    maximum: int | float

    def __iter__(self):
        yield Interval(ge=self.minimum, le=self.maximum)
        yield WithJsonSchema({'type': 'number', 'minimum': self.minimum, 'maximum': self.maximum})
