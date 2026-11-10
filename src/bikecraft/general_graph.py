"""General nominal member/joint graph, independent from the bicycle frame roles."""
from __future__ import annotations

import math
from collections import defaultdict
from typing import Literal

from pydantic import Field, model_validator

from .models import StrictModel


Slug = str
Vector = tuple[float, float, float]


def _vector(value):
    return tuple(float(component) for component in value)


def _finite_vector(value, label):
    vector = _vector(value)
    if not all(math.isfinite(component) for component in vector):
        raise ValueError(f'{label} must contain finite coordinates')
    return vector


def _unit(value):
    value = _vector(value)
    length = math.sqrt(sum(component * component for component in value))
    if not math.isfinite(length) or length < 1e-9:
        raise ValueError('Graph axes must be non-degenerate')
    return tuple(component / length for component in value)


def _cross(a, b):
    return (a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0])


def _dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def _add(a, b):
    return tuple(x + y for x, y in zip(a, b))


def _scale(value, factor):
    return tuple(component * factor for component in value)


class GraphDatum(StrictModel):
    id: str = Field(pattern=r'^[a-z][a-z0-9-]{0,23}$')
    origin_mm: Vector = (0, 0, 0)
    x_axis: Vector = (1, 0, 0)
    z_axis: Vector = (0, 0, 1)

    @model_validator(mode='after')
    def orthonormal(self):
        x, z = _unit(self.x_axis), _unit(self.z_axis)
        if not math.isclose(_dot(x, z), 0, abs_tol=1e-9):
            raise ValueError('Datum axes must be orthogonal')
        return self

    def axes(self):
        x = _unit(self.x_axis)
        z = _unit(self.z_axis)
        return x, _cross(z, x), z


class GraphJoint(StrictModel):
    id: str = Field(pattern=r'^[a-z][a-z0-9-]{0,23}$')
    type: Literal['nominal', 'coaxial_butt'] = 'nominal'
    members: list[str] = Field(default_factory=list, max_length=2)
    position_mm: Vector | None = None
    datum: str | None = None
    offset_mm: Vector | None = None

    @model_validator(mode='after')
    def one_position(self):
        if (self.position_mm is None) == (self.datum is None):
            raise ValueError('Joint requires exactly one of position_mm or datum')
        if self.position_mm is not None and self.offset_mm is not None:
            raise ValueError('Absolute joint position cannot carry an offset')
        if self.datum is not None and self.offset_mm is None:
            self.offset_mm = (0, 0, 0)
        if self.type == 'coaxial_butt':
            if len(self.members) != 2 or len(set(self.members)) != 2:
                raise ValueError('Coaxial butt joint requires exactly two distinct members')
        elif self.members:
            raise ValueError('Nominal joint cannot declare a member pair')
        return self


class GraphAnchor(StrictModel):
    datum: str | None = None
    joint: str | None = None
    offset_mm: Vector = (0, 0, 0)

    @model_validator(mode='after')
    def one_anchor(self):
        if (self.datum is None) == (self.joint is None):
            raise ValueError('Member endpoint requires exactly one datum or joint')
        if self.joint is not None and any(component != 0 for component in self.offset_mm):
            raise ValueError('Joint anchor cannot carry an offset')
        return self


class GraphMember(StrictModel):
    id: str = Field(pattern=r'^[a-z][a-z0-9-]{0,23}$')
    start: GraphAnchor
    end: GraphAnchor
    diameter_mm: float = Field(ge=6, le=90, strict=True)
    wall_mm: float = Field(ge=.2, le=5, strict=True)

    @model_validator(mode='after')
    def section(self):
        if self.wall_mm * 2 >= self.diameter_mm:
            raise ValueError('Member wall leaves no interior')
        return self


class GeneralGraphDocument(StrictModel):
    graph_version: Literal[1]
    kind: Literal['graph']
    name: str = Field(min_length=1, max_length=120)
    datums: list[GraphDatum] = Field(default_factory=list, max_length=32)
    joints: list[GraphJoint] = Field(default_factory=list, max_length=64)
    members: list[GraphMember] = Field(min_length=1, max_length=128)

    @model_validator(mode='after')
    def validate_references(self):
        all_ids = [row.id for row in self.datums] + [row.id for row in self.joints] + [row.id for row in self.members]
        if len(all_ids) != len(set(all_ids)):
            raise ValueError('Graph IDs must be unique across datums, joints and members')
        datums = {row.id for row in self.datums}
        joints = {row.id for row in self.joints}
        for joint in self.joints:
            if joint.datum is not None and joint.datum not in datums:
                raise ValueError(f'Joint {joint.id} references missing datum {joint.datum}')
            for member_id in joint.members:
                if member_id not in {member.id for member in self.members}:
                    raise ValueError(f'Joint {joint.id} references missing member {member_id}')
        for member in self.members:
            for anchor in (member.start, member.end):
                if anchor.datum is not None and anchor.datum not in datums:
                    raise ValueError(f'Member {member.id} references missing datum {anchor.datum}')
                if anchor.joint is not None and anchor.joint not in joints:
                    raise ValueError(f'Member {member.id} references missing joint {anchor.joint}')
        return self


def _datum_position(datum, offset):
    _finite_vector(datum.origin_mm, f'Datum {datum.id} origin')
    _finite_vector(offset, f'Datum {datum.id} anchor offset')
    x, y, z = datum.axes()
    position = _add(_add(_add(_finite_vector(datum.origin_mm, f'Datum {datum.id} origin'),
                             _scale(x, offset[0])),
                         _scale(y, offset[1])), _scale(z, offset[2]))
    return _finite_vector(position, f'Datum {datum.id} resolved position')


def _coaxial_contacts(graph, joints, positions):
    members_by_id = {member.id: member for member in graph.members}
    contacts = {}
    for joint in graph.joints:
        if joint.type != 'coaxial_butt':
            continue
        directions = []
        selected = []
        for member_id in joint.members:
            member = members_by_id[member_id]
            ends = [index for index, anchor in enumerate((member.start, member.end))
                    if anchor.joint == joint.id]
            if len(ends) != 1:
                raise ValueError(
                    f'Coaxial butt joint {joint.id} requires one endpoint of {member_id}')
            selected.append(member)
            connection = joints[joint.id]
            other = positions[member.id][1 - ends[0]]
            direction = _unit(tuple(other[i] - connection[i] for i in range(3)))
            directions.append(direction)
        if not math.isclose(_dot(directions[0], directions[1]), -1, abs_tol=1e-7):
            raise ValueError(
                f'Coaxial butt joint {joint.id} members must leave the joint in opposite directions')
        first, second = selected
        if not (math.isclose(first.diameter_mm, second.diameter_mm, abs_tol=1e-9)
                and math.isclose(first.wall_mm, second.wall_mm, abs_tol=1e-9)):
            raise ValueError(
                f'Coaxial butt joint {joint.id} requires matching outer and inner diameters')
        inner = first.diameter_mm - 2 * first.wall_mm
        contacts[joint.id] = {
            'kind': 'annular_butt',
            'status': 'declared_nominal_contact',
            'basis': 'coaxial_butt',
            'outer_diameter_mm': first.diameter_mm,
            'inner_diameter_mm': inner,
            'annular_area_mm2': math.pi * ((first.diameter_mm / 2) ** 2 - (inner / 2) ** 2),
            'axis': list(directions[1]),
            'position_mm': list(joints[joint.id]),
            'members': list(joint.members),
            'note': 'Matching annular end faces only; no weld, fusion, pressure or strength is asserted.',
        }
    return contacts


def load_general_graph(document):
    """Validate a saved general graph without changing it."""
    if not isinstance(document, dict):
        raise ValueError('General graph document must be an object')
    graph = GeneralGraphDocument.model_validate(document)
    datums = {row.id: row for row in graph.datums}
    for datum in graph.datums:
        _finite_vector(datum.origin_mm, f'Datum {datum.id} origin')
        _finite_vector(datum.x_axis, f'Datum {datum.id} x axis')
        _finite_vector(datum.z_axis, f'Datum {datum.id} z axis')
    joints = {}
    for joint in graph.joints:
        if joint.position_mm is not None:
            joints[joint.id] = _finite_vector(joint.position_mm, f'Joint {joint.id} position')
        else:
            joints[joint.id] = _datum_position(datums[joint.datum], joint.offset_mm)
    positions = {}
    for member in graph.members:
        endpoints = []
        for anchor in (member.start, member.end):
            if anchor.datum is not None:
                endpoint = _datum_position(datums[anchor.datum], anchor.offset_mm)
            else:
                endpoint = joints[anchor.joint]
            endpoints.append(endpoint)
        endpoints = [_finite_vector(endpoint, f'Member {member.id} endpoint')
                     for endpoint in endpoints]
        if endpoints[0] == endpoints[1]:
            raise ValueError(f'Member {member.id} has identical endpoints')
        length = math.dist(endpoints[0], endpoints[1])
        if not math.isfinite(length) or length <= 0:
            raise ValueError(f'Member {member.id} resolved length must be finite and positive')
        positions[member.id] = endpoints
    _coaxial_contacts(graph, joints, positions)
    return graph, datums, joints, positions


def graph_connectivity(document):
    """Return the nominal common graph for a standalone declared graph."""
    graph, datums, joints, positions = load_general_graph(document)
    contacts = _coaxial_contacts(graph, joints, positions)
    members = []
    anchors = []
    for member in graph.members:
        members.append({
            'id': member.id,
            'cad_body': None,
            'kind': 'declared_member',
            'basis': 'declared_member',
            'sources': [{'graph': 'general_graph', 'id': member.id,
                         'basis': 'declared_member'}],
            'start_mm': list(positions[member.id][0]),
            'end_mm': list(positions[member.id][1]),
            'diameter_mm': member.diameter_mm,
            'wall_mm': member.wall_mm,
        })
        for endpoint, anchor in (('start', member.start), ('end', member.end)):
            host = anchor.datum if anchor.datum is not None else anchor.joint
            anchors.append({
                'member': member.id, 'endpoint': endpoint, 'host': host,
                'host_kind': 'datum' if anchor.datum is not None else 'joint',
                'offset_mm': list(anchor.offset_mm),
                'position_mm': list(positions[member.id][0 if endpoint == 'start' else 1]),
            })
    by_joint = defaultdict(set)
    for member in graph.members:
        for anchor in (member.start, member.end):
            if anchor.joint is not None:
                by_joint[anchor.joint].add(member.id)
    connections = []
    declared_joints = []
    for joint in graph.joints:
        attached = sorted(by_joint[joint.id])
        declared_joints.append({'id': joint.id, 'type': joint.type,
                                'members': attached,
                                'basis': 'declared_joint',
                                'position_mm': list(joints[joint.id]),
                                'contact': contacts.get(joint.id)})
        for index, a in enumerate(attached):
            for b in attached[index + 1:]:
                connections.append({'a': a, 'b': b, 'basis': f'declared_joint:{joint.id}'})
    adjacency = defaultdict(set)
    for edge in connections:
        adjacency[edge['a']].add(edge['b'])
        adjacency[edge['b']].add(edge['a'])
    todo = {member.id for member in graph.members}
    components = []
    while todo:
        first = min(todo)
        todo.remove(first)
        stack, component = [first], set()
        while stack:
            node = stack.pop()
            component.add(node)
            for other in sorted(adjacency[node]):
                if other in todo:
                    todo.remove(other)
                    stack.append(other)
        components.append(sorted(component))
    status = 'nominal_connected' if len(components) == 1 else 'nominal_disconnected'
    return {
        'schema_version': 1,
        'topology': 'graph',
        'members': sorted(members, key=lambda row: row['id']),
        'connections': sorted(connections, key=lambda row: (row['a'], row['b'], row['basis'])),
        'anchors': sorted(anchors, key=lambda row: (row['member'], row['endpoint'])),
        'declared_joints': sorted(declared_joints, key=lambda row: row['id']),
        'datums': [{'id': datum.id, 'origin_mm': list(datum.origin_mm),
                    'x_axis': list(datum.x_axis), 'z_axis': list(datum.z_axis)}
                   for datum in graph.datums],
        'abstract_datums': [],
        'shared_cad_bodies': [],
        'non_material_proxies': [],
        'paths': [],
        'components': components,
        'status': status,
        'scope': ('Declared nominal graph only. Datums are coordinate references and joints are '
                  'declared meeting points. A coaxial_butt joint records matching annular end faces '
                  'as nominal geometry; no weld, fusion, contact pressure, fabrication or strength '
                  'is certified.'),
    }
