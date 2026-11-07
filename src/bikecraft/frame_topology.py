"""Parametric extra frame members and optional standard top tube."""
import math
from typing import Literal

from pydantic import Field, model_validator

from .models import StrictModel


class Attachment(StrictModel):
    tube: Literal['seat_tube', 'head_tube', 'top_tube', 'down_tube']
    fraction: float = Field(ge=0, le=1, strict=True)


class ExtraTube(StrictModel):
    id: str = Field(pattern=r'^[a-z][a-z0-9-]{0,23}$')
    start: Attachment
    end: Attachment
    diameter_mm: float = Field(ge=6, le=90, strict=True)
    wall_mm: float = Field(ge=.2, le=5, strict=True)


class FrameTopology(StrictModel):
    omit_top_tube: bool = Field(default=False, strict=True)
    extra_tubes: list[ExtraTube] = Field(default_factory=list, max_length=8)

    @model_validator(mode='after')
    def validate_members(self):
        if len({tube.id for tube in self.extra_tubes}) != len(self.extra_tubes):
            raise ValueError('Extra tube IDs must be unique lowercase slugs')
        for tube in self.extra_tubes:
            hosts = {tube.start.tube, tube.end.tube}
            if len(hosts) != 2 or tube.wall_mm * 2 >= tube.diameter_mm:
                raise ValueError('Invalid extra tube section or identical host tubes')
            if self.omit_top_tube and 'top_tube' in hosts:
                raise ValueError('Extra tube requires an available host and a fraction from 0 to 1')
        return self


def resolve_extra_tubes(topology, geometry, spec):
    from .accessories import tube_path
    from .geometry import norm, sub
    from .tubing import _at

    def position(anchor):
        path, _, _ = tube_path(geometry, spec, None, anchor.tube)
        return _at(path, path[-1]['s1_mm'] * anchor.fraction)[0]

    members = []
    for tube in topology.extra_tubes:
        start, end = position(tube.start), position(tube.end)
        length = norm(sub(end, start))
        if length < 1:
            raise ValueError(f'Extra tube {tube.id} has coincident or nearly coincident ends')
        members.append({'id': tube.id, 'start': start, 'end': end, 'length_mm': length,
                        'diameter_mm': tube.diameter_mm, 'wall_mm': tube.wall_mm,
                        'volume_mm3': math.pi * tube.wall_mm * (tube.diameter_mm - tube.wall_mm) * length})
    return members
