"""Tube-relative cable fittings and explicit centerlines with circular bends."""
import math
from typing import Annotated, Literal

from pydantic import Field, StrictInt, model_validator

from .accessories import dot, section_radius, tube_path
from .geometry import add, cross, norm, scale, sub, unit
from .models import StrictModel
from .placement import FeaturePlacement, reject_in_reference_engine
from .tubing import _at, sample_section


Identifier = Annotated[str, Field(pattern=r'^[a-z][a-z0-9-]{0,31}$')]
Coordinate = Annotated[float, Field(strict=True, ge=-2000, le=2000)]
EPSILON = 1e-7


class PortTool(StrictModel):
    """How a port is drilled (#227); resolved by the native core."""
    axis: Literal['normal', 'radial'] = 'normal'
    tilt_along_deg: float = Field(default=0, ge=-60, le=60, strict=True)
    tilt_side_deg: float = Field(default=0, ge=-60, le=60, strict=True)
    slot_angle_deg: float = Field(default=0, ge=-90, le=90, strict=True)
    end_radius_mm: float | None = Field(default=None, ge=0, strict=True, exclude_if=lambda v: v is None)


class CableGuide(StrictModel):
    id: Identifier
    tube: Literal['down_tube', 'top_tube', 'seat_tube', 'head_tube',
                  'chain_left', 'chain_drive', 'seat_left', 'seat_drive', 'bb_shell'] = 'down_tube'
    reference: Literal['start', 'end'] = 'start'
    distance_mm: float = Field(default=130, ge=0, le=2000, strict=True)
    clock_deg: float = Field(default=0, ge=-180, le=180, strict=True)
    placement: FeaturePlacement | None = Field(default=None, exclude_if=lambda v: v is None)
    kind: Literal['guide', 'stop', 'port', 'clip'] = 'guide'
    length_mm: float = Field(default=12, ge=2, le=60, strict=True)
    width_mm: float = Field(default=5, ge=2, le=15, strict=True)
    opening_mm: float | None = Field(default=None, gt=0, strict=True, exclude_if=lambda v: v is None)
    channels: StrictInt = Field(default=1, ge=1, le=4)
    stand_off_mm: float = Field(default=1, ge=0, le=20, strict=True)
    fitting: Literal['cable', 'grommet', 'electronic', 'vent', 'drain'] | None = Field(
        default=None, exclude_if=lambda v: v is None)
    preset: str | None = Field(default=None, pattern=r'^[a-z0-9-]{1,64}$', exclude_if=lambda v: v is None)
    tool: PortTool | None = Field(default=None, exclude_if=lambda v: v is None)

    @model_validator(mode='after')
    def validate_port(self):
        if ((self.kind == 'clip') != (self.opening_mm is not None)
                or self.opening_mm is not None and self.opening_mm >= self.width_mm):
            raise ValueError('A clip needs an opening smaller than its bore; only clips have openings.')
        if self.kind == 'port' and (self.channels != 1 or self.length_mm < self.width_mm):
            raise ValueError('A cable port needs one channel and a length at least its width.')
        if self.kind != 'port' and self.fitting not in (None, 'cable'):
            raise ValueError('Only ports take a grommet, electronic, vent or drain fitting.')
        if self.tool is not None and (self.kind != 'port' or (self.tool.end_radius_mm or 0) > self.width_mm / 2):
            raise ValueError('Only ports take a tool: normal or radial axis, tilts within ±60°, '
                             'slot angle within ±90° and an end radius up to half the width.')
        if self.length_mm < 3 and self.fitting not in ('vent', 'drain'):
            raise ValueError('Invalid cable guide parameters: only a vent or drain is shorter than 3 mm.')
        if self.tube == 'bb_shell' and self.placement is None:
            raise ValueError('A feature on the bottom bracket shell needs a placement: clock angle and offset from the centre plane.')
        return self


class GuidePoint(StrictModel):
    guide: Identifier
    channel: StrictInt = Field(default=1, ge=1, le=4)


class InternalSpan(StrictModel):
    entry: Identifier
    exit: Identifier


class CableRoute(StrictModel):
    id: Identifier
    purpose: Literal['front_shift', 'rear_shift', 'dropper', 'rear_brake', 'front_brake', 'motor', 'other'] = 'other'
    routing: Literal['unspecified', 'external', 'internal', 'mixed', 'clip_on'] = Field(
        default='unspecified', exclude_if=lambda v: v == 'unspecified')
    internal_spans: list[InternalSpan] = Field(default_factory=list, max_length=15, exclude_if=lambda v: not v)
    diameter_mm: float = Field(default=4, ge=1, le=12, strict=True)
    bend_radius_mm: float = Field(default=30, ge=5, le=200, strict=True)
    waypoints: list[GuidePoint | tuple[Coordinate, Coordinate, Coordinate]] = Field(min_length=2, max_length=32)


class CableLayout(StrictModel):
    guides: list[CableGuide] = Field(default_factory=list, max_length=32)
    routes: list[CableRoute] = Field(default_factory=list, max_length=12)
    # Venting marks (#229): a tube sealed (True) or open (False), overriding the inference.
    sealed_tubes: dict[Literal['top_tube', 'down_tube', 'seat_tube', 'head_tube', 'chain_left', 'chain_drive',
                               'seat_left', 'seat_drive'], bool] = Field(default_factory=dict, exclude_if=lambda v: not v)

    @model_validator(mode='after')
    def validate_ids(self):
        for items in (self.guides, self.routes):
            if len({item.id for item in items}) != len(items):
                raise ValueError('Cable guides and routes require unique IDs within each list.')
        ports = {g.id for g in self.guides if g.kind == 'port'}
        kinds = {g.id: g.kind for g in self.guides}
        for route in self.routes:
            if route.routing == 'mixed' or route.internal_spans:
                span_indices(route, ports)
            # A clip-on line runs outside the tubes on bolt-on clips: no port, no brazed fitting.
            if route.routing == 'clip_on' and any(
                    isinstance(w, GuidePoint) and kinds.get(w.guide, 'clip') != 'clip' for w in route.waypoints):
                raise ValueError('A clip-on line can reference only clips.')
        return self


def span_indices(route, ports):
    """Bindings use port IDs so inserting a free waypoint preserves the transition."""
    if route.routing != 'mixed' or not route.internal_spans:
        raise ValueError('Only mixed routing requires internal spans.')
    refs = [w.guide if isinstance(w, GuidePoint) else None for w in route.waypoints]
    spans = []
    for span in route.internal_spans:
        if any(port not in ports or refs.count(port) != 1 for port in (span.entry, span.exit)):
            raise ValueError('Each transition must reference one unique port waypoint.')
        start, end = refs.index(span.entry), refs.index(span.exit)
        if start >= end or spans and start <= spans[-1][1]:
            raise ValueError('Internal spans must be ordered, separate and nonempty.')
        spans.append((start, end))
    if spans == [(0, len(refs) - 1)]:
        raise ValueError('Mixed routing needs an external section.')
    return spans


def clip_outline(guide, center, tangent, outward):
    # Faceted nominal C profile. Its two inner tips have the specified clear opening.
    bore = guide.width_mm / 2
    half_gap = math.asin(guide.opening_mm / guide.width_mm)
    angles = [half_gap + (math.tau - 2 * half_gap) * i / 48 for i in range(49)]
    def vertex(radius, angle):
        return [radius * math.cos(angle), radius * math.sin(angle)]
    # Tangent flats leave the entire declared bore clear, including between vertices.
    corner = bore / math.cos((angles[1] - angles[0]) / 2)
    outline = [vertex(bore + 1, a) for a in angles] + [vertex(bore, angles[-1])]
    outline.extend(vertex(corner, (a + b) / 2) for a, b in reversed(list(zip(angles, angles[1:]))))
    outline.append(vertex(bore, angles[0]))
    return {'kind': 'extruded_outline', 'outline_mm': outline, 'height_mm': guide.length_mm,
            'origin_mm': sub(center, scale(tangent, guide.length_mm / 2)),
            'x_axis': outward, 'y_axis': cross(tangent, outward), 'z_axis': tangent}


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
        if guide.kind == 'clip':
            primitives.append({'id': f'{guide.id}_{channel}_clip', 'guide_id': guide.id,
                               **clip_outline(guide, center, tangent, outward)})
        elif guide.kind != 'port':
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
    result = route_geometry(route, guides)
    if route.routing == 'unspecified':
        return result
    result['routing'] = route.routing
    # The fittings a classified line passes through, once each, in waypoint order.
    result['fittings'] = list(dict.fromkeys(w.guide for w in route.waypoints if isinstance(w, GuidePoint)))
    if route.routing == 'mixed' and result['status'] == 'feasible':
        ports = {key for key, guide in guides.items() if guide['kind'] == 'port'}
        sections, cursor = [], 0
        def section(start, end, mode):
            if end > start:
                part = route.model_copy(update={'waypoints': route.waypoints[start:end + 1]})
                sections.append({'routing': mode, 'points_mm': route_geometry(part, guides)['points_mm']})
        for start, end in span_indices(route, ports):
            section(cursor, start, 'external')
            section(start, end, 'internal')
            cursor = end
        section(cursor, len(route.waypoints) - 1, 'external')
        result['sections'] = sections
    return result


def route_geometry(route, guides):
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
    reject_in_reference_engine(layout.guides)
    guides = {guide.id: resolve_guide(guide, geometry, spec) for guide in layout.guides}
    drillings = []
    for port in layout.guides:
        if port.kind == 'port':
            refs = [{'id': r.id, 'purpose': r.purpose, 'routing': r.routing} for r in layout.routes
                    if any(isinstance(w, GuidePoint) and w.guide == port.id for w in r.waypoints)]
            g = guides[port.id]
            drillings.append({**{k: g[k] for k in ('id', 'tube', 'station_mm', 'width_mm', 'length_mm', 'port_status')},
                              'clock_deg': port.clock_deg, 'routes': refs})
    return {'drillings': drillings, 'guides': list(guides.values()), 'routes': [resolve_route(route, guides) for route in layout.routes],
            'primitives': [p for guide in guides.values() for p in guide['primitives']]}


class CableSweepError(ValueError):
    """Invalid steering-study configuration."""


class CableSweep(StrictModel):
    moving_waypoints: dict[str, list[StrictInt]]
    from_deg: float = Field(default=-70, ge=-70, le=70, strict=True)
    to_deg: float = Field(default=70, ge=-70, le=70, strict=True)
    step_deg: float = Field(default=10, ge=1, le=35, strict=True)
    include_frame_bottles: bool = False


def steering_sweep(layout, solved, study, accessories=()):
    from .steering import rotation

    if layout is None:
        raise ValueError('Cable steering requires a declared cable layout.')
    if study.from_deg >= study.to_deg or not study.moving_waypoints:
        raise CableSweepError('Cable steering requires an increasing interval in ±70°, a 1–35° step and moving waypoints.')
    routes_by_id = {route.id: route for route in layout.routes}
    for route_id, indices in sorted(study.moving_waypoints.items()):
        if route_id not in routes_by_id:
            raise CableSweepError(f'Unknown moving cable route {route_id}.')
        waypoints = routes_by_id[route_id].waypoints
        if (not indices or len(set(indices)) != len(indices) or
                any(not 1 <= i <= len(waypoints) or isinstance(waypoints[i - 1], GuidePoint) for i in indices)):
            raise CableSweepError(f'Cable route {route_id} requires distinct one-based indices of free waypoints.')

    geometry = solved['geometry']
    origin, axis = geometry['points']['head_top'], geometry['steering_axis']
    guides = {guide['id']: guide for guide in solved['cables']['guides']}
    span = study.to_deg - study.from_deg
    count = max(1, math.ceil(span / study.step_deg))
    spacing = span / count
    angles = [study.from_deg + i * spacing for i in range(count)] + [study.to_deg]
    fixed_ids = {m.id for m in accessories if m.tube in {'down_tube', 'top_tube', 'seat_tube', 'head_tube'}}
    bottles = [p for p in (solved.get('accessories') or {}).get('primitives', [])
               if study.include_frame_bottles and p['kind'] == 'cylinder' and p['mount_id'] in fixed_ids]
    workload = sum(len(route.waypoints) * 2 * 33 for route in layout.routes
                   if route.id in study.moving_waypoints) * len(angles) * len(bottles)
    if workload > 1_000_000:
        raise CableSweepError('Bottle clearance study exceeds 1000000 distance evaluations; reduce routes, poses or bottles.')
    routes = []
    for route in layout.routes:
        if route.id not in study.moving_waypoints:
            continue
        indices = study.moving_waypoints[route.id]
        poses = []
        bounds = None
        feasible = 0
        for angle in angles:
            rotate = rotation(origin, axis, angle)
            points = list(route.waypoints)
            for index in indices:
                points[index - 1] = rotate(points[index - 1])
            try:
                result = resolve_route(route.model_copy(update={'waypoints': points}), guides)
            except ValueError as error:
                pose = {'angle_deg': angle, 'status': 'unresolved', 'error': str(error)}
                if study.include_frame_bottles:
                    pose['bottle_clearances'] = None
                poses.append(pose)
                continue
            pose = {'angle_deg': angle, **{key:result[key] for key in
                    ('status', 'length_mm', 'available_radius_mm', 'sharp_waypoints')}}
            if study.include_frame_bottles:
                pose['bottle_clearances'] = bottle_clearances(result, route, bottles) if result['status'] == 'feasible' else None
            poses.append(pose)
            if result['status'] == 'feasible':
                current = housing_bounds(result, route)
                bounds = current if bounds is None else {
                    'min': list(map(min, bounds['min'], current['min'])),
                    'max': list(map(max, bounds['max'], current['max'])),
                }
                feasible += 1
        routes.append({'id':route.id, 'diameter_mm':route.diameter_mm, 'moving_waypoints':indices,
                       'feasible_pose_count':feasible, 'failed_pose_count':len(poses) - feasible,
                       'sampled_envelope_mm':bounds,
                       'continuous_outer_envelope_mm':continuous_outer_envelope(route, indices, guides, origin, axis,
                                                                                 study.from_deg, study.to_deg),
                       'poses':poses})
    return {'axis_origin_mm':origin, 'axis':axis, 'step_deg':spacing,
            'coverage':'sampled_poses_only', 'routes':routes}


def continuous_outer_envelope(route, indices, guides, origin, axis, from_deg, to_deg):
    """Outer AABB for all feasible curves; it does not establish feasibility."""
    lo, hi = [math.inf]*3, [-math.inf]*3
    low, high = map(math.radians, (from_deg,to_deg))
    for i, waypoint in enumerate(route.waypoints,1):
        if isinstance(waypoint, GuidePoint):
            guide = guides.get(waypoint.guide)
            if guide is None or waypoint.channel > len(guide['channels']):
                return None
            point = guide['channels'][waypoint.channel-1]['center_mm']
        else:
            point = waypoint
        if i in indices:
            delta = sub(point,origin)
            axial = scale(axis,dot(axis,delta))
            cosine, sine, center = sub(delta,axial), cross(axis,delta), add(origin,axial)
            for dimension,(a,b,c) in enumerate(zip(cosine,sine,center)):
                candidates = [low,high]
                candidates += [theta for k in range(-2,3)
                               if low <= (theta := math.atan2(b,a)+k*math.pi) <= high]
                values = [c+a*math.cos(theta)+b*math.sin(theta) for theta in candidates]
                lo[dimension], hi[dimension] = min(lo[dimension],*values), max(hi[dimension],*values)
        else:
            lo,hi = list(map(min,lo,point)),list(map(max,hi,point))
    span = math.dist(lo,hi)
    margin = route.diameter_mm/2 + EPSILON + 2*EPSILON*span/(route.bend_radius_mm-EPSILON)
    return {'min':[x-margin for x in lo], 'max':[x+margin for x in hi]}


def bottle_clearances(result, route, bottles):
    from .front_clearance import cylinder_distance
    from .steering import rotation, classify
    rows = {}
    for bottle in bottles:
        base, end = bottle['start_mm'], bottle['end_mm']
        delta = sub(end,base)
        height = norm(delta)
        direction = scale(delta,1/height)
        lower, upper, witness = math.inf, math.inf, None
        for segment in result['segments']:
            start, end = segment['start_mm'], segment['end_mm']
            arc = segment['kind'] == 'arc'
            length = segment['radius_mm'] * segment['angle_rad'] if arc else math.dist(start,end)
            count = max(1, min(32, math.ceil(length/5)))
            best = math.inf
            for i in range(count+1):
                fraction = i/count
                point = (rotation(segment['center_mm'], segment['normal'], math.degrees(segment['angle_rad'])*fraction)(start)
                         if arc else add(start,scale(sub(end,start),fraction)))
                d = cylinder_distance(point,base,direction,height,bottle['diameter_mm']/2) - route.diameter_mm/2
                best = min(best,d)
                if d < upper:
                    upper, witness = d, point
            lower = min(lower,best-length/(2*count))
        lower, upper = lower-EPSILON, upper+EPSILON
        rows[bottle['id']] = {'lower_mm':lower,'upper_mm':upper,'status':classify(lower,upper),
            'witness_center_mm':witness,'witness_radius_mm':route.diameter_mm/2,'fixed_basis':'cylinder'}
    return rows


def housing_bounds(result, route):
    # Match the route sampler's conservative 11° chord sagitta allowance.
    padding = route.diameter_mm / 2
    if any(segment['kind'] == 'arc' for segment in result['segments']):
        padding += route.bend_radius_mm * (1 - math.cos(math.radians(5.5)))
    axes = tuple(zip(*result['points_mm']))
    return {'min':[min(axis) - padding for axis in axes],
            'max':[max(axis) + padding for axis in axes]}


def cable_parts(layout):
    """One inventory key per mounted fitting or line, independent of waypoint use."""
    if layout:
        for guide in layout['guides']:
            if guide['kind'] != 'port':
                yield 'cable_' + guide['kind'] + ':' + guide['id'], guide
        for route in layout['routes']:
            yield 'cable_route:' + route['id'], route


def cable_snapshot(data, identifier):
    part = dict(cable_parts(data['cables'])).get(identifier)
    if part is None:
        return None
    hosts = {w['guide'] for w in part.get('waypoints', []) if isinstance(w, dict)}
    return {'part': part, 'guides': [g for g in data['cables']['guides'] if g['id'] in hosts],
            'preset': data.get('component_presets', {}).get(identifier)}


def cable_inventory(inventory, document, cables):
    routes = {r['id']: r for r in cables['routes']}
    for row in inventory:
        family, sep, key = row['id'].partition(':')
        if sep and family.startswith('cable_'):
            preset = document.component_presets.get(row['id']) or {}
            row.update(preset_id=preset.get('id'), preset_revision=preset.get('revision'))
            if isinstance(row['preset_id'], str) and type(row['preset_revision']) is int and row['preset_revision'] >= 0:
                row['label'] += f" · {preset['id']} r{preset['revision']}"
            if family == 'cable_route':
                length = routes[key]['length_mm']
                row['label'] += ' · ' + (f'{length:.1f} mm' if length is not None else '—') + ' · ' + routes[key]['status']
                row.update(nominal_length_mm=routes[key]['length_mm'], route_status=routes[key]['status'],
                           routing=routes[key].get('routing', 'unspecified'))
