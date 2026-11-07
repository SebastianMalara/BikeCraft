"""Tube-relative cable fittings and explicit centerlines with circular bends."""
import math
from typing import Annotated, Literal

from pydantic import Field, StrictInt, model_validator

from .accessories import dot, section_radius, tube_path
from .geometry import add, cross, norm, scale, sub, unit
from .models import StrictModel
from .tubing import _at, sample_section


Identifier = Annotated[str, Field(pattern=r'^[a-z][a-z0-9-]{0,31}$')]
Coordinate = Annotated[float, Field(strict=True, ge=-2000, le=2000)]
EPSILON = 1e-7


class CableGuide(StrictModel):
    id: Identifier
    tube: Literal['down_tube', 'top_tube', 'seat_tube', 'head_tube',
                  'chain_left', 'chain_drive', 'seat_left', 'seat_drive'] = 'down_tube'
    reference: Literal['start', 'end'] = 'start'
    distance_mm: float = Field(default=130, ge=0, le=2000, strict=True)
    clock_deg: float = Field(default=0, ge=-180, le=180, strict=True)
    kind: Literal['guide', 'stop', 'port'] = 'guide'
    length_mm: float = Field(default=12, ge=3, le=60, strict=True)
    width_mm: float = Field(default=5, ge=2, le=15, strict=True)
    channels: StrictInt = Field(default=1, ge=1, le=4)
    stand_off_mm: float = Field(default=1, ge=0, le=20, strict=True)

    @model_validator(mode='after')
    def validate_port(self):
        if self.kind == 'port' and (self.channels != 1 or self.length_mm < self.width_mm):
            raise ValueError('A cable port needs one channel and a length at least its width.')
        return self


class GuidePoint(StrictModel):
    guide: Identifier
    channel: StrictInt = Field(default=1, ge=1, le=4)


class CableRoute(StrictModel):
    id: Identifier
    purpose: Literal['front_shift', 'rear_shift', 'dropper', 'rear_brake', 'front_brake', 'other'] = 'other'
    diameter_mm: float = Field(default=4, ge=1, le=12, strict=True)
    bend_radius_mm: float = Field(default=30, ge=5, le=200, strict=True)
    waypoints: list[GuidePoint | tuple[Coordinate, Coordinate, Coordinate]] = Field(min_length=2, max_length=32)


class CableLayout(StrictModel):
    guides: list[CableGuide] = Field(default_factory=list, max_length=32)
    routes: list[CableRoute] = Field(default_factory=list, max_length=12)

    @model_validator(mode='after')
    def validate_ids(self):
        for items in (self.guides, self.routes):
            if len({item.id for item in items}) != len(items):
                raise ValueError('Cable guides and routes require unique IDs within each list.')
        return self


def guide_path(geometry, spec, guide):
    if guide.tube in ('top_tube', 'down_tube', 'seat_tube', 'head_tube'):
        return tube_path(geometry, spec, None, guide.tube)
    stay = (geometry.get('rear_triangle') or {}).get('stays', {}).get(guide.tube)
    if stay is None:
        raise ValueError(f'Cable guide {guide.id} requires a modeled rear triangle.')
    return stay['segments'], stay['diameter_mm'] / 2, None


def resolve_guide(guide, geometry, spec):
    path, radius, stock = guide_path(geometry, spec, guide)
    length = path[-1]['s1_mm']
    station = guide.distance_mm if guide.reference == 'start' else length - guide.distance_mm
    half = guide.length_mm / 2
    if station < half or station > length - half:
        raise ValueError(f'Cable guide {guide.id} exceeds the usable tube length.')
    origin, tangent = _at(path, station)
    drive = [0, -1, 0]
    drive = unit(sub(drive, scale(tangent, dot(tangent, drive))))
    upper = cross(tangent, drive)
    if upper[2] < 0:
        upper = scale(upper, -1)
    angle = math.radians(guide.clock_deg)
    outward = add(scale(drive, math.cos(angle)), scale(upper, math.sin(angle)))
    if stock is not None:
        end = geometry['points']['seat_top'] if guide.tube == 'seat_tube' else geometry['tubes'][guide.tube]['end']
        radius = section_radius(sample_section(stock, path[0]['start_mm'], end, station), outward)
    surface = add(origin, scale(outward, radius))
    across = cross(outward, tangent)
    channels, primitives = [], []
    bore = guide.width_mm / 2
    for i in range(guide.channels):
        shift = (i - (guide.channels - 1) / 2) * (guide.width_mm + 3)
        axis = outward if guide.kind == 'port' else tangent
        center = surface if guide.kind == 'port' else add(
            add(surface, scale(outward, bore + 1 + guide.stand_off_mm)), scale(across, shift))
        channel = i + 1
        channels.append({'channel': channel, 'center_mm': center, 'axis': axis, 'width_mm': guide.width_mm})
        if guide.kind != 'port':
            primitives.append({'id': f'{guide.id}_{channel}_sleeve', 'guide_id': guide.id,
                               'kind': 'annulus', 'center_mm': center, 'axis': axis, 'inner_radius_mm': bore,
                               'outer_radius_mm': bore + 1, 'thickness_mm': guide.length_mm})
            if guide.kind == 'stop':
                thickness = min(1., guide.length_mm / 3)
                primitives.append({'id': f'{guide.id}_{channel}_stop', 'guide_id': guide.id,
                                   'kind': 'annulus', 'center_mm': add(center, scale(axis, (guide.length_mm + thickness) / 2)),
                                   'axis': axis, 'inner_radius_mm': .8, 'outer_radius_mm': bore + 1,
                                   'thickness_mm': thickness})
    if guide.kind != 'port':
        thickness = guide.stand_off_mm + .8
        primitives.append({'id': f'{guide.id}_base', 'guide_id': guide.id, 'kind': 'oriented_box',
                           'center_mm': add(surface, scale(outward, thickness / 2 - .6)),
                           'x_axis': tangent, 'y_axis': across, 'z_axis': outward,
                           'dimensions_mm': [guide.length_mm, guide.channels * (guide.width_mm + 3) - 1, thickness]})
    cut = guide.kind == 'port' and stock is None and guide.tube in ('top_tube', 'down_tube')
    return {'id': guide.id, 'kind': guide.kind, 'tube': guide.tube, 'station_mm': station, 'tube_length_mm': length,
            'axis_origin_mm': origin, 'surface_mm': surface, 'tangent': tangent, 'outward': outward,
            'length_mm': guide.length_mm, 'width_mm': guide.width_mm, 'channels': channels,
            'port_status': ('straight_round_host' if cut else 'marker_only') if guide.kind == 'port' else None,
            'primitives': primitives}


def resolve_route(route, guides):
    points = []
    references = []
    for index, waypoint in enumerate(route.waypoints):
        if not isinstance(waypoint, GuidePoint):
            points.append(list(waypoint))
            references.append(None)
            continue
        guide = guides.get(waypoint.guide)
        if guide is None or waypoint.channel > len(guide['channels']):
            raise ValueError(f'Cable route {route.id} references a missing guide or channel.')
        channel = guide['channels'][waypoint.channel - 1]
        width = 1.6 if guide['kind'] == 'stop' and 0 < index < len(route.waypoints) - 1 else channel['width_mm']
        if route.diameter_mm > width:
            raise ValueError(f'Cable route {route.id} is wider than its guide channel.')
        points.append(channel['center_mm'])
        references.append(waypoint.guide)

    vectors = [sub(b, a) for a, b in zip(points, points[1:])]
    lengths = list(map(norm, vectors))
    if min(lengths) < EPSILON:
        raise ValueError(f'Cable route {route.id} has coincident consecutive waypoints.')
    tangents = [scale(v, 1 / length) for v, length in zip(vectors, lengths)]
    bends = []
    blocked = []
    for index, (incoming, outgoing) in enumerate(zip(tangents, tangents[1:]), 1):
        normal = cross(incoming, outgoing)
        angle = math.atan2(norm(normal), dot(incoming, outgoing))
        if angle < EPSILON:
            bends.append(None)
        elif references[index] is not None or math.pi - angle < EPSILON:
            blocked.append(index + 1)
            bends.append(None)
        else:
            bends.append((unit(normal), angle, math.tan(angle / 2)))
    factors = [0.] + [bend[2] if bend else 0. for bend in bends] + [0.]
    capacity = min((length / (a + b) for length, a, b in zip(lengths, factors, factors[1:]) if a + b > 0), default=None)
    radius = route.bend_radius_mm
    status = ('sharp_waypoint' if blocked else 'insufficient_length' if capacity is not None and
              radius > capacity + EPSILON else 'feasible')
    segments, samples, total = [], [points[0]], 0.
    if status == 'feasible':
        current = points[0]
        for index, bend in enumerate(bends, 1):
            if bend is None:
                continue
            normal, angle, factor = bend
            incoming, outgoing = tangents[index - 1:index + 1]
            entry = sub(points[index], scale(incoming, factor * radius))
            exit = add(points[index], scale(outgoing, factor * radius))
            length = norm(sub(entry, current))
            if length > EPSILON:
                segments.append({'kind': 'line', 'start_mm': current, 'end_mm': entry})
                samples.append(entry)
                total += length
            center = add(entry, scale(cross(normal, incoming), radius))
            radial = sub(entry, center)
            count = max(2, math.ceil(round(angle / math.radians(10), 8)))
            for i in range(1, count):
                theta = angle * i / count
                samples.append(add(center, add(scale(radial, math.cos(theta)), scale(cross(normal, radial), math.sin(theta)))))
            samples.append(exit)
            segments.append({'kind': 'arc', 'start_mm': entry, 'end_mm': exit, 'center_mm': center,
                             'normal': normal, 'radius_mm': radius, 'angle_rad': angle})
            total += radius * angle
            current = exit
        length = norm(sub(points[-1], current))
        if length > EPSILON:
            segments.append({'kind': 'line', 'start_mm': current, 'end_mm': points[-1]})
            samples.append(points[-1])
            total += length
    return {'id': route.id, 'purpose': route.purpose, 'diameter_mm': route.diameter_mm, 'status': status,
            'requested_radius_mm': radius, 'available_radius_mm': capacity, 'sharp_waypoints': blocked,
            'length_mm': total if status == 'feasible' else None, 'segments': segments,
            'points_mm': samples if status == 'feasible' else points}


def resolve_cables(layout, geometry, spec):
    guides = {guide.id: resolve_guide(guide, geometry, spec) for guide in layout.guides}
    return {'guides': list(guides.values()), 'routes': [resolve_route(route, guides) for route in layout.routes],
            'primitives': [p for guide in guides.values() for p in guide['primitives']]}
