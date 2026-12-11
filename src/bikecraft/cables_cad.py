"""One-wall cable ports and nominal solid housings from resolved routes."""
import math

from .geometry import add, cross, norm, scale, sub, unit
from .rear_triangle_cad import arc_path_commands
from .steering import dot


MAX_HOUSING_SEGMENTS = 64
MIN_SEGMENT_MM = .01


def housing_plan(cables, command):
    """Preserve the source routes and avoid unioning their potentially intersecting segments."""
    routes, primitives = [], []
    for route in cables['routes']:
        segments = route['segments']
        diameter = route['diameter_mm']
        row = {'id': route['id'], 'status': route['status'], 'bodies': []}
        routes.append(row)
        if route['status'] != 'feasible':
            continue
        if any(segment['radius_mm'] <= diameter / 2 + MIN_SEGMENT_MM
               for segment in segments if segment['kind'] == 'arc'):
            row['status'] = 'bend_too_tight_for_solid'
            continue
        if not segments or any(_segment_length(segment) < MIN_SEGMENT_MM for segment in segments):
            row['status'] = 'segment_below_cad_resolution'
            continue
        for i, segment in enumerate(segments, 1):
            item_id = f"{route['id']}_{i}"
            kind = 'arc_pipe' if segment['kind'] == 'arc' else 'cylinder'
            primitives.append({**segment, 'kind': kind, 'id': item_id, 'diameter_mm': diameter})
            row['bodies'].append('cable_housing_' + item_id)
        row['status'] = 'modeled'

    if len(primitives) > MAX_HOUSING_SEGMENTS:
        for row in routes:
            if row['status'] == 'modeled':
                row.update(status='cad_segment_limit', bodies=[])
        primitives.clear()

    commands = []
    for item in primitives:
        name = 'cable_housing_' + item['id']
        options = {'diameter': item['diameter_mm'], 'operation': 'new', 'body_name': name, 'name': name}
        if item['kind'] == 'arc_pipe':
            path = name + '_path'
            commands.extend(arc_path_commands(path, item))
            commands.append(command('solid.pipe', path_sketch=path, path=['a1'], **options))
        else:
            delta = sub(item['end_mm'], item['start_mm'])
            commands.append(command('solid.cylinder', base=item['start_mm'], axis=unit(delta),
                                    height=norm(delta), **options))
        commands.append(command('appearance.assign', bodies=[name], color='#343a36'))
    return commands, {'routes': routes, 'primitives': primitives}


def _segment_length(segment):
    if segment['kind'] == 'arc':
        return segment['radius_mm'] * segment['angle_rad']
    return math.dist(segment['start_mm'], segment['end_mm'])


def arc_housing_bounds(item):
    """Exact extrema of the round cross-section swept along this circular arc."""
    center, normal = item['center_mm'], item['normal']
    start_axis = unit(sub(item['start_mm'], center))
    tangent = cross(normal, start_axis)
    bend_radius, angle = item['radius_mm'], item['angle_rad']
    housing_radius = item['diameter_mm'] / 2
    lower, upper = [], []
    for origin, n, u, v in zip(center, normal, start_axis, tangent, strict=True):
        stationary = math.atan2(v, u)
        angles = [0., angle, *(a for a in (stationary, stationary + math.pi)
                               if 0 < a < angle)]
        projections = [u * math.cos(a) + v * math.sin(a) for a in angles]
        lo, hi = min(projections), max(projections)
        # Each coordinate of both supporting surfaces increases with the
        # radial projection because the bend radius exceeds the housing radius.
        lower.append(origin + bend_radius * lo - housing_radius * math.hypot(lo, n))
        upper.append(origin + bend_radius * hi + housing_radius * math.hypot(hi, n))
    return lower, upper, math.pi * housing_radius**2 * bend_radius * angle


def _simpson(function, low, high, count):
    step = (high - low) / count
    total = function(low) + function(high)
    total += sum((4 if index % 2 else 2) * function(low + index * step) for index in range(1, count))
    return total * step / 3


def _removed_volume(tube, port):
    """Integrate the radial wall thickness across the projected capsule."""
    profile = tube['profile']
    radius = tube['stock']['od'] / 2
    station = port['station_mm']
    half_width = port['width_mm'] / 2
    straight = (port['length_mm'] - port['width_mm']) / 2

    def slice_area(theta):
        y = half_width * math.sin(theta)
        cap = half_width * math.cos(theta)
        lo, hi = station - straight - cap, station + straight + cap
        outer = math.sqrt(radius * radius - y * y)
        volume = 0.
        for (start, a), (end, b) in zip(profile, profile[1:]):
            left, right = max(start, lo), min(end, hi)
            if right <= left:
                continue

            def thickness(x):
                wall = a + (b - a) * (x - start) / (end - start)
                return outer - math.sqrt((radius - wall) ** 2 - y * y)

            volume += _simpson(thickness, left, right, 12)
        return volume * cap

    return _simpson(slice_area, -math.pi / 2, math.pi / 2, 128)


def _radial_round(port):
    """This reference cuts a radial stadium on a round top or down tube. The
    core's `cad_cut` (#231) covers more hosts, tool angles and slot shapes;
    those stay to the native plan."""
    if port['port_status'] == 'straight_round_host':
        return True
    tool = port.get('tool') or {}
    return (port['port_status'] == 'cad_cut' and port['tube'] in ('top_tube', 'down_tube')
            and tool.get('section_kind') == 'round' and tool.get('tool_angle_deg', 0) < 1e-3
            and not tool.get('slot_angle_deg') and tool.get('end_radius_mm', 0) >= port['width_mm'] / 2 - 1e-9)


def compile_cuts(cables, geometry, command):
    cuts = {}
    commands = []
    footprints = {}
    for port in cables['guides']:
        if not _radial_round(port):
            continue
        host = port['tube']
        tube = geometry['tubes'][host]
        radius = tube['stock']['od'] / 2
        inner = radius - max(wall for _, wall in tube['profile'])
        if port['width_mm'] / 2 >= inner:
            raise ValueError(f"Cable port {port['id']} is too wide for a one-wall cut.")
        station = port['station_mm']
        half = port['length_mm'] / 2
        outward = port['outward']
        spread = math.asin(port['width_mm'] / (2 * inner))
        previous = footprints.setdefault(host, [])
        for prior, prior_half, axis, prior_spread in previous:
            angle = math.atan2(norm(cross(axis, outward)), sum(a * b for a, b in zip(axis, outward)))
            if abs(station - prior) < half + prior_half and angle < spread + prior_spread:
                raise ValueError(f"Cable port {port['id']} may overlap another cut on the same tube.")
        previous.append((station, half, outward, spread))
        tangent = port['tangent']
        height = norm(sub(port['surface_mm'], port['axis_origin_mm'])) + 2
        name = 'cable_port_' + port['id']
        sketch = name + '_profile'
        width = port['width_mm']
        straight = (port['length_mm'] - width) / 2
        if straight > 1e-7:
            outline = command('sketch.slot.center_to_center', p0=[-straight, 0], p1=[straight, 0], width=width)
            entities = ['l1', 'a1', 'l2', 'a2']
        else:
            outline = command('sketch.circle.center', center=[0, 0], radius=width / 2)
            entities = ['c1']
        commands.extend([
            command('sketch.create', name=sketch, plane={
                'origin': add(port['axis_origin_mm'], scale(outward, height)),
                'x_dir': tangent, 'y_dir': cross(outward, tangent)}),
            outline, command('sketch.constraint.fix', entities=entities, fixed=True), command('sketch.finish'),
            command('solid.extrude', sketch=sketch, profiles=[0], distance=height,
                    direction='negative', operation='cut', targets=[host], name=name),
        ])
        cuts.setdefault(host, []).append({'guide': port['id'], 'removed_volume_mm3': _removed_volume(tube, port),
            'centerline_mm': port['axis_origin_mm'], 'tangent': tangent, 'outward': outward,
            'round_end_offset_mm': straight, 'radius_mm': width / 2})
    return commands, cuts


def validate_topology(tube, cuts, topology):
    outer = tube['stock']['od'] / 2
    min_wall = min(wall for _, wall in tube['profile'])
    for cut in cuts:
        outward = cut['outward']
        half = cut['round_end_offset_mm']
        for offset in sorted({-half, half}):
            center = add(cut['centerline_mm'], scale(cut['tangent'], offset))
            found = False
            for face in topology['cylinders']:
                origin, axis = face['origin'], face['axis']
                radial = sub(origin, center)
                shift = dot(radial, outward)
                alignment = abs(dot(axis, outward))
                if (abs(face['radius'] - cut['radius_mm']) > .01 or alignment < 1 - 1e-6
                        or norm(sub(radial, scale(outward, shift))) > .01):
                    continue
                lo, hi = sorted(shift + dot(axis, outward) * t for t in face['extent'])
                if lo > 0 and outer - min_wall - .01 < hi <= outer + .01 and hi - lo >= min_wall - .01:
                    found = True
                    break
            if not found:
                return cut['guide']
    return None
