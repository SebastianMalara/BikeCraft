"""Annotation document contract shared by host tools and the reference adapter."""
import unicodedata
from typing import Annotated, Literal

from pydantic import AfterValidator, Field, StrictFloat, model_validator

from .models import StrictModel

Datum = Literal[
    'bb', 'head_top', 'head_bottom', 'seat_top', 'seat_bend', 'rear_axle',
    'front_axle', 'fork_crown', 'top_head_joint', 'down_head_joint',
    'top_seat_joint', 'handlebar_center', 'saddle_reference',
]


class DatumAnchor(StrictModel):
    kind: Literal['datum']
    datum: Datum


class PointAnchor(StrictModel):
    kind: Literal['point']
    x_mm: StrictFloat = Field(ge=-3000, le=3000)
    z_mm: StrictFloat = Field(ge=-3000, le=3000)


Anchor = Annotated[DatumAnchor | PointAnchor, Field(discriminator='kind')]


class DrawingAnnotation(StrictModel):
    id: str = Field(pattern=r'^[A-Za-z0-9_-]{1,40}$')
    kind: Literal['aligned', 'horizontal', 'vertical', 'angle', 'inclination', 'note']
    label: str = Field(max_length=80)
    anchors: list[Anchor] = Field(min_length=1, max_length=3)
    offset_mm: StrictFloat = Field(ge=-2000, le=2000)

    @model_validator(mode='after')
    def compatible_anchors(self):
        if any(unicodedata.category(c) == 'Cc' for c in self.label) or (
            self.kind == 'note' and not self.label.strip()
        ):
            raise ValueError('Annotation labels must be single-line, with text for notes')
        count = {'note': 1, 'angle': 3}.get(self.kind, 2)
        if len(self.anchors) != count or (
            self.kind in {'angle', 'inclination'} and not 15 <= self.offset_mm <= 500
        ):
            raise ValueError('Invalid anchor count or annotation offset')
        if any(anchor in self.anchors[:i] for i, anchor in enumerate(self.anchors)):
            raise ValueError('Choose distinct annotation anchors')
        return self


def unique_ids(rows):
    if len({row.id for row in rows}) != len(rows):
        raise ValueError('Annotation IDs must be unique')
    return rows


AnnotationList = Annotated[list[DrawingAnnotation], Field(max_length=40), AfterValidator(unique_ids)]


def preview_datums(geometry, resolved=None):
    """Reference projection used by the cross-engine preview tests."""
    resolved = resolved or {}
    points = {key: point for key, point in geometry['points'].items() if key != 'seat_stay_joint'}
    if 'top_tube' in geometry['tubes']:
        points['top_seat_joint'] = geometry['tubes']['top_tube']['start']
    for role, datum in (('front_end','handlebar_center'), ('seating','saddle_reference')):
        if resolved.get(role):
            points[datum] = resolved[role]['datums'][datum]
    return {key:[p[0],p[2]] for key,p in points.items()}
