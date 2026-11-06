"""Named assembly datums and rigid placements, in millimetres and degrees.

A placement establishes geometry only. It never certifies mating dimensions,
commercial compatibility, collision clearance or a manufacturer's approval.
"""
import math
from typing import Literal
from pydantic import Field, model_validator
from .models import FrameSpec, StrictModel
from .geometry import solve, sub, unit, cross

Vector3 = tuple[float, float, float]
Matrix3 = tuple[Vector3, Vector3, Vector3]
IDENTITY: Matrix3 = ((1., 0., 0.), (0., 1., 0.), (0., 0., 1.))


def dot(a, b):
    return sum(x*y for x, y in zip(a, b))


def transpose(matrix):
    return tuple(zip(*matrix))


def matvec(matrix, vector):
    return tuple(dot(row, vector) for row in matrix)


def matmul(a, b):
    return tuple(tuple(dot(row, col) for col in transpose(b)) for row in a)


class Datum(StrictModel):
    """Right-handed local basis. Y is Z cross X; axes must be unit/perpendicular."""
    name: str = Field(min_length=1, max_length=120)
    origin_mm: Vector3
    x_axis: Vector3 = (1, 0, 0)
    z_axis: Vector3 = (0, 0, 1)
    basis: Literal['derived', 'proxy', 'measured']
    source_ids: list[str] = Field(default_factory=list)
    note: str = ''

    @model_validator(mode='after')
    def valid_axes(self):
        for axis in [self.x_axis, self.z_axis]:
            if abs(dot(axis, axis)-1) > 1e-6:
                raise ValueError('Datum axes must be unit vectors')
        if abs(dot(self.x_axis, self.z_axis)) > 1e-6:
            raise ValueError('Datum X and Z axes must be perpendicular')
        if any(not value.strip() for value in self.source_ids):
            raise ValueError('Source references must not be blank')
        if self.basis == 'measured' and not self.source_ids:
            raise ValueError('A measured datum needs a measurement source reference')
        return self

    def rotation(self):
        """Local-to-parent rotation; columns are local basis vectors."""
        return transpose((self.x_axis, cross(self.z_axis, self.x_axis), self.z_axis))


class RigidTransform(StrictModel):
    rotation: Matrix3 = IDENTITY
    translation_mm: Vector3 = (0, 0, 0)

    @model_validator(mode='after')
    def proper_rotation(self):
        gram = matmul(self.rotation, transpose(self.rotation))
        if any(abs(gram[i][j]-IDENTITY[i][j]) > 1e-6 for i in range(3) for j in range(3)):
            raise ValueError('Rotation must be orthonormal; scaling/shear are unsupported')
        if abs(dot(self.rotation[0], cross(self.rotation[1], self.rotation[2]))-1) > 1e-6:
            raise ValueError('Rotation must have determinant +1; reflections are unsupported')
        return self

    def apply(self, point: Vector3):
        return tuple(a+b for a, b in zip(matvec(self.rotation, point), self.translation_mm))

    def inverse(self):
        r = transpose(self.rotation)
        return RigidTransform(rotation=r, translation_mm=matvec(r, tuple(-x for x in self.translation_mm)))

    def compose(self, other: 'RigidTransform'):
        """Return self(other(point)): apply other first, then self."""
        return RigidTransform(rotation=matmul(self.rotation, other.rotation), translation_mm=self.apply(other.translation_mm))

    def homogeneous(self):
        return [list(row)+[self.translation_mm[i]] for i, row in enumerate(self.rotation)] + [[0, 0, 0, 1]]


class PlacementRequest(StrictModel):
    source: Datum
    target: Datum
    facing: Literal['same', 'opposed'] = 'same'
    roll_deg: float = Field(default=0, ge=-360, le=360)
    offset_mm: float = Field(default=0, ge=-10000, le=10000)


def place_component(request: PlacementRequest):
    """Align source's local datum to target in its parent coordinates."""
    a = math.radians(request.roll_deg)
    roll = ((math.cos(a), -math.sin(a), 0), (math.sin(a), math.cos(a), 0), (0, 0, 1))
    flip = IDENTITY if request.facing == 'same' else ((1, 0, 0), (0, -1, 0), (0, 0, -1))
    target_r = request.target.rotation()
    rotation = matmul(matmul(matmul(target_r, roll), flip), transpose(request.source.rotation()))
    target = tuple(o+request.offset_mm*z for o, z in zip(request.target.origin_mm, request.target.z_axis))
    rotated_origin = matvec(rotation, request.source.origin_mm)
    transform = RigidTransform(rotation=rotation, translation_mm=tuple(t-r for t, r in zip(target, rotated_origin)))
    residual = math.dist(transform.apply(request.source.origin_mm), target)
    return {
        'schema_version': 1,
        'transform': transform.model_dump(),
        'matrix4x4': transform.homogeneous(),
        'source_datum': request.source.model_dump(),
        'target_datum': request.target.model_dump(),
        'facing': request.facing,
        'roll_deg': request.roll_deg,
        'offset_mm': request.offset_mm,
        'origin_residual_mm': residual,
        'compatibility': 'not_evaluated',
        'warnings': ['Rigid placement only: dimensions, standards, interference and asset provenance are not validated.'],
    }


def frame_interfaces(spec: FrameSpec):
    """Return stable names for assembly frames derived from this exact FrameSpec."""
    g = solve(spec)
    p = g['points']
    steering = tuple(g['steering_axis'])
    # A bent seat tube's upper tangent is NOT its BB-to-top chord.
    seat_axis = tuple(unit(sub(p['seat_top'], g['seat_path'][-2])))
    def datum(name, origin, z, x, basis='derived', note=''):
        return Datum(name=name, origin_mm=tuple(origin), z_axis=tuple(z), x_axis=tuple(x),
                     basis=basis, source_ids=[spec.source_id], note=note).model_dump()
    steering_x = unit(cross([0, 1, 0], steering))
    seat_x = unit(cross([0, 1, 0], seat_axis))
    datums = {
        'bb_axis': datum('bb_axis', p['bb'], [0, 1, 0], [1, 0, 0]),
        'head_top': datum('head_top', p['head_top'], steering, steering_x),
        'head_bottom': datum('head_bottom', p['head_bottom'], steering, steering_x),
        'rear_axle': datum('rear_axle', p['rear_axle'], [0, 1, 0], [1, 0, 0]),
        'front_axle': datum('front_axle', p['front_axle'], [0, 1, 0], [1, 0, 0]),
        'seatpost_axis': datum('seatpost_axis', p['seat_top'], seat_axis, seat_x, 'proxy',
                               'Upper tangent of the provisional bent seat tube, not an OEM seat-angle claim.'),
    }
    return {
        'schema_version': 1,
        'coordinate_system': 'right-handed; X forward, Y rider-left, Z up; BB origin',
        'units': {'length': 'mm', 'angle': 'deg'},
        'datums': datums,
        'declared_seat_chord_angle_deg': spec.seat_angle,
        'upper_seat_tangent_angle_deg': math.degrees(math.atan2(seat_axis[2], -seat_axis[0])),
        'warnings': [
            'Datums are derived from input geometry, not independently verified manufacturer interfaces.',
            'head_top/head_bottom are tube ends, not headset bearing or crown-race seating surfaces.',
            'rear_axle is an axis reference: OLD does not locate stay sockets or dropout plate faces.',
            'front_axle locates the resolved fork axle, without specifying fork or hub mounting faces.',
            'Legacy FrameSpec.seat_angle describes the BB-to-top chord; its upper tangent differs when bent.',
        ],
    }
