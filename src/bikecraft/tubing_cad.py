"""CAD translation of resolved custom tube sections; no second geometry solver."""
import math


def body_name(role):
    return 'seat_tube_CUSTOM' if role == 'seat_tube' else role


def _local_placement(station):
    """An orthonormal sketch frame, and its robust axis-angle placement."""
    origin = station['origin_mm']
    basis = [station[key] for key in ('axis_u', 'axis_v', 'tangent')]
    matrix = [[basis[column][row] for column in range(3)] for row in range(3)]
    # Extract the largest quaternion component; unlike dividing by sin(angle),
    # this also works for identity and half-turn rotations.
    trace = sum(matrix[i][i] for i in range(3))
    if trace > 0:
        scale = 2 * math.sqrt(1 + trace)
        quaternion = [scale / 4,
                      (matrix[2][1] - matrix[1][2]) / scale,
                      (matrix[0][2] - matrix[2][0]) / scale,
                      (matrix[1][0] - matrix[0][1]) / scale]
    else:
        i = max(range(3), key=lambda index: matrix[index][index])
        j, k = (i + 1) % 3, (i + 2) % 3
        scale = 2 * math.sqrt(max(0, 1 + matrix[i][i] - matrix[j][j] - matrix[k][k]))
        quaternion = [(matrix[k][j] - matrix[j][k]) / scale, 0, 0, 0]
        quaternion[i + 1] = scale / 4
        quaternion[j + 1] = (matrix[j][i] + matrix[i][j]) / scale
        quaternion[k + 1] = (matrix[k][i] + matrix[i][k]) / scale
    if quaternion[0] < 0:
        quaternion = [-value for value in quaternion]
    sine = math.sqrt(sum(value * value for value in quaternion[1:]))
    axis = [value / sine for value in quaternion[1:]] if sine > 1e-14 else [0, 0, 1]
    angle = math.degrees(2 * math.atan2(sine, quaternion[0]))

    def local(vector):
        result = [sum(a * b for a, b in zip(vector, direction)) for direction in basis]
        # Remove harmless projection roundoff, so a straight tube has exactly
        # parallel local sketch planes even when its world orientation changes.
        return [round(value) if abs(value - round(value)) < 1e-11 else value for value in result]

    return origin, local, axis, angle


def _rotate(vector, axis, angle):
    """Rodrigues rotation of a vector about a unit axis."""
    c, s = math.cos(angle), math.sin(angle)
    dot = sum(a * b for a, b in zip(axis, vector))
    cross = [axis[1]*vector[2]-axis[2]*vector[1], axis[2]*vector[0]-axis[0]*vector[2],
             axis[0]*vector[1]-axis[1]*vector[0]]
    return [v*c + k*s + a*dot*(1-c) for v, k, a in zip(vector, cross, axis)]


def _dense_blends(tube):
    """The resolved planes, with planes added inside blends (#181).

    A blend is interpolated point by point between its stations, and each
    plane's frame follows the path (a translation on a straight, a rotation
    about the bend axis on an arc), so every added plane is exact. SolidCraft
    pairs the outlines of a two-plane loft by its own matching, which slides
    a teardrop's tip along a round outline, and refuses two-plane lofts across
    part of a bend; through eight or more planes it keeps the vertex order.
    """
    sections = tube['sections']
    segments = tube.get('path', {}).get('segments', [])
    result = [sections[0]]
    for a, b in zip(sections, sections[1:]):
        segment = next((seg for seg in segments
                        if seg['s0_mm'] - 1e-9 <= a['s_mm'] and b['s_mm'] <= seg['s1_mm'] + 1e-9), None)
        if segment is not None and a['section']['kind'] == b['section']['kind'] == 'blend' and \
                a['section']['outer'] != b['section']['outer']:
            count = min(48, max(8, math.ceil((b['s_mm'] - a['s_mm']) / 10)))
            if segment['kind'] == 'arc':
                angle = (b['s_mm'] - a['s_mm']) / segment['radius_mm']
                center, axis = segment['center_mm'], segment['normal']
                offset = [x - c for x, c in zip(a['origin_mm'], center)]
                target = [x - c for x, c in zip(b['origin_mm'], center)]
                if math.dist(_rotate(offset, axis, angle), target) > math.dist(_rotate(offset, axis, -angle), target):
                    angle = -angle
            for j in range(1, count):
                f = j / count
                mix = lambda p, q: [x + (y - x) * f for x, y in zip(p, q)]
                section = dict(a['section'], outer=[mix(p, q) for p, q in zip(a['section']['outer'], b['section']['outer'])],
                               inner=[mix(p, q) for p, q in zip(a['section']['inner'], b['section']['inner'])])
                plane = dict(a, s_mm=a['s_mm'] + (b['s_mm'] - a['s_mm']) * f, section=section)
                if segment['kind'] == 'arc':
                    turn = angle * f
                    plane['origin_mm'] = [c + x for c, x in zip(center, _rotate(offset, axis, turn))]
                    for key in ('tangent', 'axis_u', 'axis_v'):
                        plane[key] = _rotate(a[key], axis, turn)
                else:
                    plane['origin_mm'] = mix(a['origin_mm'], b['origin_mm'])
                result.append(plane)
        result.append(b)
    return result


def loft_commands(role, tube, name=None):
    """Select only the annular profile: selecting both regions fills the bore."""
    name = name or body_name(role)
    sections = _dense_blends(tube)
    if len(sections) < 2:
        raise ValueError('Custom tube requires at least two resolved sections')
    origin, local, axis, angle = _local_placement(sections[0])
    commands = []
    profiles = []
    def emit(command, **params):
        commands.append({'command': command, 'params': params})
    for index, station in enumerate(sections):
        sketch = f'{name}_section_{index}'
        section = station['section']
        emit('sketch.create', name=sketch, plane={
            'origin': local([a-b for a,b in zip(station['origin_mm'], origin)]),
            'x_dir': local(station['axis_u']), 'y_dir': local(station['axis_v'])})
        if section['kind'] in ('circle', 'round', 'oval'):
            width, height, wall = (section[k] for k in ('width_mm', 'height_mm', 'wall_mm'))
            for a, b in ((width/2, height/2), (width/2-wall, height/2-wall)):
                if min(a, b) <= 0:
                    raise ValueError('Custom tube has a collapsed inner section')
                emit('sketch.ellipse', center=[0, 0],
                     major=[a, 0] if a >= b else [0, b], minor_radius=min(a, b))
            entities = ['e1', 'e2']
        elif section['kind'] == 'rectangular':
            entities = []
            width, height, wall, radius = (section[k] for k in ('width_mm','height_mm','wall_mm','corner_radius_mm'))
            arcs = 0
            for label, x, y, r in [('outer',width/2,height/2,radius),
                                  ('inner',width/2-wall,height/2-wall,max(radius-wall,0))]:
                if r >= min(x,y)-1e-8:
                    raise ValueError('Rounded rectangle radius leaves a degenerate straight edge')
                ids = [f'{label}_{i}' for i in range(4)]
                emit('sketch.line', points=[[x,y],[-x,y],[-x,-y],[x,-y]], ids=ids, closed=True, infer=False)
                entities.extend(ids)
                if r > 1e-8:
                    emit('sketch.fillet', points=[f'{entity}.end' for entity in ids], radius=r)
                    entities.extend(f'a{i}' for i in range(arcs+1,arcs+5))
                    arcs += 4
        elif section['kind'] == 'aero':
            entities = []
            for arc_index, label in enumerate(('outer','inner'), start=1):
                profile = section['analytic_profile'][label]
                emit('sketch.arc.center_point', center=profile['center'], start=profile['start'],
                     sweep=profile['sweep_deg'], connect=False)
                ids = [f'{label}_side_0',f'{label}_side_1']
                emit('sketch.line', points=[profile['end'],profile['tip'],profile['start']],
                     ids=ids, infer=False, connect=True)
                entities.extend([f'a{arc_index}',*ids])
        elif section['kind'] == 'outline':
            # A pressed stay plane (#167): periodic cubic splines through the
            # resolved outline points, outer then inner.
            for key in ('outer', 'inner'):
                emit('sketch.spline.fit_point', points=section[key], periodic=True)
            entities = ['s1', 's2']
        elif section['kind'] == 'blend':
            # A shape change between stations (#181): the core's radial
            # polygons, one vertex count on every plane, outer then inner.
            entities = []
            for key in ('outer', 'inner'):
                ids = [f'{key}_{i}' for i in range(len(section[key]))]
                emit('sketch.line', points=section[key], ids=ids, closed=True, infer=False)
                entities.extend(ids)
        else:
            raise ValueError('Unsupported custom tube section')
        emit('sketch.constraint.fix', entities=entities, fixed=True)
        emit('sketch.finish')
        profiles.append({'sketch': sketch, 'profiles': [0]})
    # A single smooth loft overshoots a piecewise-linear thickness schedule.
    # Keep its derivative breaks at separate loft features, joined into one body.
    boundaries = {0, len(sections)-1}
    material = [s['s_mm'] for s in tube.get('stations', [])]
    material += [s[key] for s in tube.get('path', {}).get('segments', []) for key in ('s0_mm', 's1_mm')]
    for position in material:
        matches = [i for i, section in enumerate(sections) if abs(section['s_mm']-position) < 1e-7]
        if not matches:
            raise ValueError('Resolved loft omits a material or path boundary')
        boundaries.add(matches[0])
    # The backend limit is per loft, not per whole tube. Split at an existing
    # resolved plane without moving material stations or changing the profile.
    ordered = sorted(boundaries)
    for first,last in zip(ordered,ordered[1:]):
        boundaries.update(range(first+49,last,49))
    boundaries = sorted(boundaries)
    for interval, (first, last) in enumerate(zip(boundaries, boundaries[1:])):
        if last-first+1 > 50:
            raise ValueError('A custom tube interval exceeds 50 loft sections')
        params = {'sections': profiles[first:last+1], 'operation': 'new' if interval == 0 else 'join',
                  'name': f'{name}_loft_{interval}'}
        params.update({'body_name': name} if interval == 0 else {'targets': [name]})
        emit('solid.loft', **params)
    # Build near the origin before applying one exact rigid placement. This
    # avoids kernel cap failures on rolled profiles in arbitrary world planes.
    emit('solid.move', bodies=[name], axis=axis, angle=angle,
         translate=origin, name=f'{name}_move')
    return commands


def round_taper_profile(tube):
    """Axial section of straight, linearly tapered round stock."""
    if len(tube['path']['segments']) != 1 or tube['path']['segments'][0]['kind'] != 'line':
        return None
    stations = tube['stations']
    length = tube['path']['length_mm']
    first, last = (station['section']['width_mm']/2 for station in (stations[0], stations[-1]))
    if abs(last-first) <= 1e-8:
        return None
    for station in stations:
        section = station['section']
        radius = first + (last-first)*station['s_mm']/length
        if section['kind'] != 'round' or abs(radius-section['width_mm']/2) > 1e-8:
            return None
    inner = [[s['s_mm'], s['section']['width_mm']/2 - s['section']['wall_mm']] for s in reversed(stations)]
    return [[0, first], [length, last], *inner]


def section_envelope(tube):
    """Envelope at the shared resolved planes, including exact ellipse extrema."""
    lower = [math.inf]*3
    upper = [-math.inf]*3
    for station in tube['sections']:
        section = station['section']
        origin, u, v = (station[key] for key in ('origin_mm', 'axis_u', 'axis_v'))
        if section['kind'] in ('circle', 'round', 'oval'):
            a, b = section['width_mm']/2, section['height_mm']/2
            extent = [math.hypot(a*x, b*y) for x, y in zip(u, v)]
            for axis in range(3):
                lower[axis] = min(lower[axis], origin[axis]-extent[axis])
                upper[axis] = max(upper[axis], origin[axis]+extent[axis])
        elif section['kind'] == 'rectangular':
            a,b,r = section['width_mm']/2,section['height_mm']/2,section['corner_radius_mm']
            extent = [abs(x)*(a-r)+abs(y)*(b-r)+r*math.hypot(x,y) for x,y in zip(u,v)]
            for axis in range(3):
                lower[axis] = min(lower[axis],origin[axis]-extent[axis])
                upper[axis] = max(upper[axis],origin[axis]+extent[axis])
        elif section['kind'] == 'aero':
            profile = section['analytic_profile']['outer']
            center, tip = profile['center'],profile['tip']
            radius = math.dist(center,profile['start'])
            for axis in range(3):
                c = origin[axis]+center[0]*u[axis]+center[1]*v[axis]
                t = origin[axis]+tip[0]*u[axis]+tip[1]*v[axis]
                extent = radius*math.hypot(u[axis],v[axis])
                lower[axis] = min(lower[axis],c-extent,t)
                upper[axis] = max(upper[axis],c+extent,t)
        else:
            for x, y in section['outer']:
                for axis in range(3):
                    value = origin[axis]+x*u[axis]+y*v[axis]
                    lower[axis] = min(lower[axis], value)
                    upper[axis] = max(upper[axis], value)
    return {'min': lower, 'max': upper}


async def verify_round_end_sections(call, body, tube):
    """Check the two planar annuli of a straight tapered round CAD body.

    Uses the backend's exact planar faces and measured circular edges. This is
    only an end-section witness; it does not certify the surfaces between ends.
    """
    from .geometry import cross, norm, sub, unit

    if round_taper_profile(tube) is None:
        raise ValueError('End-section checks require straight round tapered stock')
    start, end = tube['path']['points']
    axis = unit(sub(end, start))
    # The datum need only be perpendicular; it defines angular coordinates.
    basis = unit(cross(axis, [0., 1., 0.] if abs(axis[1]) < .9 else [1., 0., 0.]))
    other = cross(axis, basis)
    tolerance = .001
    topology = await call('body_topology', {'body':body, 'faces':'all'})

    def dot(a, b):
        return sum(x*y for x,y in zip(a,b))

    def matches(point, center, radius):
        delta = sub(point,center)
        return abs(dot(delta,axis)) <= tolerance and abs(norm(delta)-radius) <= tolerance

    def angular_coverage(edges, center):
        spans = []
        for edge in edges:
            def angle(point):
                delta = sub(point,center)
                return math.atan2(dot(delta,other), dot(delta,basis)) % math.tau
            a,m,b = (angle(edge[key]) for key in ('start','mid','end'))
            forward = (b-a) % math.tau
            if forward < 1e-9 and abs((m-a) % math.tau) > 1e-6:
                spans.append((0.,math.tau))
                continue
            if (m-a) % math.tau > forward + 1e-8:
                a,b = b,a
                forward = (b-a) % math.tau
            last = a + forward
            spans.append((a,min(last,math.tau)))
            if last > math.tau:
                spans.append((0.,last-math.tau))
        spans.sort()
        covered = 0.
        for lo,hi in spans:
            if lo > covered + 1e-5:
                return False
            covered = max(covered,hi)
        return covered >= math.tau-1e-5

    reports = []
    for index, (center, station, sign) in enumerate(zip((start,end),
            (tube['stations'][0],tube['stations'][-1]),(-1.,1.))):
        section = station['section']
        outer = section['width_mm']/2
        inner = outer-section['wall_mm']
        expected_area = math.pi*(outer*outer-inner*inner)
        faces = [face for face in topology['faces'] if face.get('exact') is True
                 and face.get('plane_normal') is not None
                 and dot(face['plane_normal'],axis)*sign > 1-1e-6
                 and norm(sub(face['centroid'],center)) <= tolerance
                 and abs(dot(sub(face['point'],center),axis)) <= tolerance
                 and inner-tolerance <= norm(sub(face['point'],center)) <= outer+tolerance
                 and face['area'] > 0]
        if len(faces) != 1:
            raise ValueError(f'{body}: end {index} lacks the expected planar annulus')
        radii_report = []
        for radius in (inner,outer):
            edges = [edge for edge in topology['edges']
                     if all(matches(edge[key],center,radius) for key in ('start','mid','end'))]
            if not edges or not angular_coverage(edges,center):
                raise ValueError(f'{body}: end {index} lacks a complete matching rim')
            for edge in edges:
                result = await call('measure', {'items':[{'type':'edge','body':body,
                                                          'index':edge['index'],'point':edge['mid']}]})
                item = result['items'][0]
                if (item.get('round') not in ('circle', 'arc') or abs(item['radius']-radius) > tolerance
                        or norm(sub(item['center'],center)) > tolerance
                        or abs(norm(item['axis'])-1) > 1e-6
                        or abs(dot(item['axis'],axis)) < 1-1e-6):
                    raise ValueError(f'{body}: end {index} rim is not the expected circle')
            radii_report.append(radius)
        reports.append({'end':index,'center_mm':center,'inner_radius_mm':radii_report[0],
                        'outer_radius_mm':radii_report[1], 'wall_mm':outer-inner,
                        'analytic_section_area_mm2':expected_area, 'measured_face_area_mm2':faces[0]['area'],
                        'tolerance_mm':tolerance,'passed':True})
    return reports
