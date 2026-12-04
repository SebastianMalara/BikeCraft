"""Parametric extra frame members and optional standard top tube."""
import math
from typing import Annotated, Literal

from pydantic import Field, model_validator

from .models import StrictModel


STANDARD_HOSTS = {'seat_tube', 'head_tube', 'top_tube', 'down_tube', 'rear_axle', 'bb_shell', 'rear_chain_left', 'rear_chain_drive', 'rear_seat_left', 'rear_seat_drive'}


class Attachment(StrictModel):
    tube: str
    fraction: float = Field(ge=0, le=1, strict=True)


class ExtraTube(StrictModel):
    id: str = Field(pattern=r'^[a-z][a-z0-9-]{0,23}$')
    start: Attachment
    end: Attachment
    diameter_mm: float = Field(ge=6, le=90, strict=True)
    material: Literal["steel", "aluminium", "titanium"] | None = Field(default=None, exclude_if=lambda value: value is None)
    wall_mm: float = Field(ge=.2, le=5, strict=True)


JointCoordinate = Annotated[float, Field(strict=True)]


class NominalJoint(StrictModel):
    id: str = Field(pattern=r'^[a-z][a-z0-9-]{0,23}$')
    position_mm: tuple[JointCoordinate, JointCoordinate, JointCoordinate] | None = Field(default=None, exclude_if=lambda value: value is None)
    host: Attachment | None = Field(default=None, exclude_if=lambda value: value is None)
    reference: Literal["bb", "head_bottom", "head_top", "seat_top", "rear_axle"] = Field(default="bb", exclude_if=lambda value: value == "bb")

    @model_validator(mode="after")
    def bounded_coordinates(self):
        if (self.position_mm is None) == (self.host is None):
            raise ValueError("Nominal joint requires either XYZ coordinates or a member host")
        if self.host is not None and (self.reference != "bb" or self.host.tube == "rear_axle" or self.host.tube.startswith("joint:")):
            raise ValueError("Hosted joint requires a modeled member, without a datum reference")
        if self.position_mm is not None and any(abs(x) > 10000 for x in self.position_mm):
            raise ValueError("Nominal joint coordinates must lie within 10000 mm of BB")
        return self


class StepThrough(StrictModel):
    spacing_diameters: float = Field(default=1.5, ge=.1, le=10, strict=True)
    head_offset_mm: float = Field(default=0, ge=-500, le=500, strict=True)
    seat_offset_mm: float = Field(default=0, ge=-500, le=500, strict=True)


class FrameTopology(StrictModel):
    omit_top_tube: bool = Field(default=False, strict=True)
    step_through: StepThrough | None = Field(default=None, exclude_if=lambda value: value is None)
    omit_down_tube: bool = Field(default=False, strict=True, exclude_if=lambda value: not value)
    omit_seat_tube: bool = Field(default=False, strict=True, exclude_if=lambda value: not value)
    extra_tubes: list[ExtraTube] = Field(default_factory=list, max_length=32)
    joints: list[NominalJoint] = Field(default_factory=list, max_length=32, exclude_if=lambda value: not value)

    @model_validator(mode='after')
    def validate_members(self):
        joint_ids = {joint.id for joint in self.joints}
        if len(joint_ids) != len(self.joints):
            raise ValueError('Nominal joint IDs must be unique lowercase slugs')
        ids = {tube.id for tube in self.extra_tubes}
        if ids & STANDARD_HOSTS or len(ids) != len(self.extra_tubes):
            raise ValueError('Extra tube IDs must be unique lowercase slugs')
        if self.step_through and (self.omit_down_tube or self.omit_seat_tube):
            raise ValueError('Step-through requires down and seat tubes')
        if self.omit_seat_tube and not self.omit_top_tube:
            raise ValueError('A seat-tube-less topology requires omitting the top tube')
        for tube in self.extra_tubes:
            hosts = {tube.start.tube, tube.end.tube}
            if len(hosts) != 2 or tube.wall_mm * 2 >= tube.diameter_mm:
                raise ValueError('Invalid extra tube section or identical host tubes')
            if (self.omit_top_tube and 'top_tube' in hosts) or (self.omit_down_tube and 'down_tube' in hosts):
                raise ValueError('Extra tube requires an available host and a fraction from 0 to 1')
            if self.omit_seat_tube and hosts & {'seat_tube', 'rear_seat_left', 'rear_seat_drive'}:
                raise ValueError('Seat-tube-less topology cannot host material members on the omitted seat tube')
        for joint in self.joints:
            if joint.host and (joint.host.tube not in (STANDARD_HOSTS - {'rear_axle'}) | ids
                    or (self.omit_top_tube and joint.host.tube == 'top_tube')
                    or (self.omit_down_tube and joint.host.tube == 'down_tube')
                    or (self.omit_seat_tube and joint.host.tube == 'seat_tube')):
                raise ValueError('Hosted joint requires an available modeled member')
        self.resolution_order()
        return self

    def has_extra_tube(self, name):
        return any(tube.id == name for tube in self.extra_tubes)

    def depends_on_rear(self, name, _seen=None):
        """Whether a member is attached, through joints and extra tubes, to a declared rear stay."""
        seen = _seen if _seen is not None else set()
        if name.startswith('joint:'):
            joint = next((joint for joint in self.joints if joint.id == name[6:]), None)
            return bool(joint and joint.host and self.depends_on_rear(joint.host.tube, seen))
        if name.startswith('rear_') and name != 'rear_axle':
            return True
        tube = next((tube for tube in self.extra_tubes if tube.id == name), None)
        if tube is None or name in seen:
            return False
        seen.add(name)
        return self.depends_on_rear(tube.start.tube, seen) or self.depends_on_rear(tube.end.tube, seen)

    def resolution_order(self):
        members = {tube.id: tube for tube in self.extra_tubes}
        for tube in self.extra_tubes:
            for anchor in (tube.start, tube.end):
                if anchor.tube.startswith('joint:') and anchor.tube[6:] in {joint.id for joint in self.joints} and anchor.fraction == 0:
                    continue
                if anchor.tube not in STANDARD_HOSTS and anchor.tube not in members:
                    raise ValueError(f'Extra tube {tube.id} references missing host {anchor.tube}')

        ready = set(STANDARD_HOSTS)
        order = []
        while len(order) < len(members):
            ready.update('joint:' + joint.id for joint in self.joints if joint.host is None or joint.host.tube in ready)
            tube = next((tube for tube in self.extra_tubes
                         if tube.id not in ready and {tube.start.tube, tube.end.tube} <= ready), None)
            if tube is None:
                raise ValueError('Extra tube attachments contain a cycle')
            order.append(tube)
            ready.add(tube.id)
        return order


def resolve_extra_tubes(topology, geometry, spec):
    from .accessories import tube_path
    from .geometry import norm, sub
    from .tubing import _at

    members = {}
    joints = {'joint:' + joint.id: joint for joint in topology.joints}

    def position(anchor):
        if anchor.tube in joints:
            joint = joints[anchor.tube]
            return position(joint.host) if joint.host else [a+b for a,b in zip(geometry['points'][joint.reference], joint.position_mm)]
        if anchor.tube in {'rear_chain_left', 'rear_chain_drive', 'rear_seat_left', 'rear_seat_drive'}:
            stay = (geometry.get('rear_triangle') or {}).get('stays', {}).get(anchor.tube.removeprefix('rear_'))
            if stay is None:
                raise ValueError(f'{anchor.tube} requires a declared stay')
            segments = stay['segments']
            if len(segments) == 1 and segments[0]['kind'] == 'line':
                segment = segments[0]
                return [a + (b-a)*anchor.fraction for a, b in zip(segment['start_mm'], segment['end_mm'])]
            return _at(segments, stay['length_mm'] * anchor.fraction)[0]
        if anchor.tube == 'bb_shell':
            bb = geometry['points']['bb']
            return [bb[0], spec.bb_width * (anchor.fraction - .5), bb[2]]
        if anchor.tube == 'rear_axle':
            rear = geometry['points']['rear_axle']
            return [rear[0], spec.rear_old * (anchor.fraction - .5), rear[2]]
        if anchor.tube in members:
            host = members[anchor.tube]
            return [start + (end - start) * anchor.fraction
                    for start, end in zip(host['start'], host['end'])]
        path, _, _ = tube_path(geometry, spec, None, anchor.tube)
        return _at(path, path[-1]['s1_mm'] * anchor.fraction)[0]

    for tube in topology.resolution_order():
        start, end = position(tube.start), position(tube.end)
        length = norm(sub(end, start))
        if length < 1:
            raise ValueError(f'Extra tube {tube.id} has coincident or nearly coincident ends')
        members[tube.id] = {'id': tube.id, 'start': start, 'end': end, 'length_mm': length,
                        'diameter_mm': tube.diameter_mm, 'wall_mm': tube.wall_mm,
                        'volume_mm3': math.pi * tube.wall_mm * (tube.diameter_mm - tube.wall_mm) * length}
    return [members[tube.id] for tube in topology.extra_tubes]
