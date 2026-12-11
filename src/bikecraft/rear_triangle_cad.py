"""Line/arc pipes, generic dropout plates and measured flange solids."""
import math

from .geometry import add, sub, scale, unit, cross, norm
from .steering import dot
from .rear_triangle import plate_holes


def _command(command_id, **params):
    return {'command': command_id, 'params': params}


def circular_edge_span(a, middle, b):
    return math.atan2(norm(cross(a, middle)), dot(a, middle)) + math.atan2(norm(cross(middle, b)), dot(middle, b))


def straight_seatstay_volume(stay, topology):
    """Certify the volume of a reopened, uncut annulus from exact STEP faces and rims."""
    tolerance = .001  # mm, for analytic surface and edge witnesses
    start, end = stay['start'], stay['end']
    length = math.dist(start, end)
    axis = unit(sub(end, start))
    outer = stay['od'] / 2
    inner = outer - stay['wall']

    def near(a, b):
        return math.isclose(a, b, rel_tol=0, abs_tol=tolerance)

    def local(point):
        relative = sub(point, start)
        along = dot(relative, axis)
        return along, sub(relative, scale(axis, along))

    faces = topology.get('faces', [])
    if len(faces) != 4 or not all(face.get('exact') is True for face in faces):
        return None
    cylinders = sorted((face['cylinder'] for face in faces if face.get('cylinder')),
                       key=lambda cylinder: cylinder['radius'])
    caps = sorted((local(face['point'])[0], dot(face['plane_normal'], axis))
                  for face in faces if face.get('plane_normal'))
    if len(cylinders) != 2 or len(caps) != 2:
        return None
    radii = [cylinder['radius'] for cylinder in cylinders]
    for cylinder, expected_radius in zip(cylinders, (inner, outer)):
        if (not near(cylinder['radius'], expected_radius)
                or not math.isclose(abs(dot(cylinder['axis'], axis)), 1, rel_tol=0, abs_tol=1e-6)
                or not near(norm(local(cylinder['origin'])[1]), 0)):
            return None
    (lo, lower_normal), (hi, upper_normal) = caps
    if (not near(lo, 0) or not near(hi, length)
            or not math.isclose(lower_normal, -1, rel_tol=0, abs_tol=1e-6)
            or not math.isclose(upper_normal, 1, rel_tol=0, abs_tol=1e-6)):
        return None

    rims = {(cap, radius): 0. for cap in (lo, hi) for radius in radii}
    for edge in topology.get('edges', []):
        points = [local(edge[key]) for key in ('start', 'mid', 'end')]
        rim = next((key for key in rims
                    if all(near(along, key[0]) and near(norm(radial), key[1]) for along, radial in points)), None)
        if rim is not None:
            # Edge length is sampled by the kernel too. The three points on
            # each analytic circle give its angular span without that estimate.
            rims[rim] += circular_edge_span(*(point[1] for point in points))
            continue
        # A periodic cylindrical face can expose a straight seam from cap to cap.
        (a, u), (middle, v), (b, w) = points
        if (not near(min(a, b), lo) or not near(max(a, b), hi)
                or not near(middle, (lo + hi) / 2) or not near(edge['length'], hi - lo)
                or not near(norm(sub(u, v)), 0) or not near(norm(sub(u, w)), 0)
                or not any(near(norm(u), radius) for radius in radii)):
            return None
    if not all(near(sweep * radius, math.tau * radius) for (_, radius), sweep in rims.items()):
        return None
    return {'volume_mm3': math.pi * (radii[1]**2 - radii[0]**2) * (hi - lo),
            'inner_radius_mm': radii[0], 'outer_radius_mm': radii[1], 'length_mm': hi - lo,
            'geometry_tolerance_mm': tolerance}


def arc_path_commands(name, segment, line=None):
    origin = segment['center_mm']
    x = unit(sub(segment['start_mm'], origin))
    y = cross(segment['normal'], x)
    path = [_command('sketch.arc.center_point', center=[0, 0], start=[segment['radius_mm'], 0],
                     sweep=math.degrees(segment['angle_rad']), connect=False)]
    entities = ['a1']
    if line is not None:
        points = [[dot(sub(line[key], origin), axis) for axis in (x, y)]
                  for key in ('start_mm', 'end_mm')]
        path.append(_command('sketch.line', points=points, ids=['line'], infer=False, connect=False))
        entities.append('line')
    return [
        _command('sketch.create', name=name, plane={'origin':origin, 'x_dir':x, 'y_dir':y}),
        *path,
        _command('sketch.constraint.fix', entities=entities, fixed=True),
        _command('sketch.finish'),
    ]

def stay_commands(role, stay):
    name = 'rear_' + role
    if stay.get('section_profile'):
        # A non-round or tapered stay (#166): loft its resolved section planes.
        from .tubing_cad import loft_commands
        return loft_commands(role, stay['section_profile']['loft'], name=name)
    if 'normal_diameter_mm' in stay and stay['normal_diameter_mm'] != stay['diameter_mm']:
        return oval_bridge_commands(name, stay)
    commands = []
    for index, segment in enumerate(stay['segments']):
        sketch = f'{name}_path_{index}'
        if segment['kind'] == 'line':
            origin = segment['start_mm']
            x = unit(sub(segment['end_mm'], origin))
            reference = [0, 1, 0] if abs(x[1]) < .9 else [0, 0, 1]
            y = unit(cross(reference, x))
            geometry = _command('sketch.line', points=[[0, 0], [norm(sub(segment['end_mm'], origin)), 0]],
                                ids=['path'], infer=False)
            entities = ['path']
            commands += [_command('sketch.create', name=sketch,
                                 plane={'origin': origin, 'x_dir': x, 'y_dir': y}),
                         geometry, _command('sketch.constraint.fix', entities=entities, fixed=True),
                         _command('sketch.finish')]
        else:
            entities = ['a1']
            commands.extend(arc_path_commands(sketch, segment))
        options = {'body_name': name} if index == 0 else {'targets': [name]}
        commands.append(_command('solid.pipe', name=f'{name}_pipe_{index}', path_sketch=sketch,
                                 path=entities, diameter=stay['diameter_mm'], wall=stay['wall_mm'],
                                 operation='new' if index == 0 else 'join', **options))
    return commands


def oval_bridge_commands(name, bridge):
    section = bridge['sections'][0]
    segment, = bridge['segments']
    a, b = bridge['diameter_mm']/2, bridge['normal_diameter_mm']/2
    wall = bridge['wall_mm']
    arc = segment['kind'] == 'arc'
    origin = segment['center_mm'] if arc else section['origin_mm']
    radial_station = segment['radius_mm'] if arc else 0
    sketch = name + '_section'
    commands = [_command('sketch.create', name=sketch, plane={
        'origin': origin, 'x_dir': section['axis_u'], 'y_dir': section['axis_v']})]
    for radial, normal in ((a, b), (a-wall, b-wall)):
        commands.append(_command('sketch.ellipse', center=[radial_station, 0],
            major=[radial_station+radial, 0] if radial >= normal else [radial_station, normal],
            minor_radius=min(radial, normal)))
    commands += [_command('sketch.constraint.fix', entities=['e1', 'e2'], fixed=True),
                 _command('sketch.finish')]
    profile = [{'point': [radial_station+a-wall/2, 0]}]
    if arc:
        # SolidCraft's sketch-normal convention turns toward the forward tangent.
        commands.append(_command('solid.revolve', sketch=sketch, profiles=profile, axis='y',
            angle=math.degrees(segment['angle_rad']), operation='new', body_name=name, name=name+'_revolve'))
    else:
        commands.append(_command('solid.extrude', sketch=sketch, profiles=profile,
            distance=bridge['length_mm'], direction='positive', operation='new',
            body_name=name, name=name+'_extrude'))
    return commands


def _opening(dropouts, diameter):
    lo, hi = dropouts['slider_min_mm'], dropouts['slider_max_mm']
    if lo == hi:
        return [_command('sketch.circle.center', center=[-lo, 0], radius=diameter/2)], ['c1']
    return [_command('sketch.slot.center_to_center', p0=[-hi, 0], p1=[-lo, 0], width=diameter)], ['l1', 'a1', 'l2', 'a2']


def dropout_commands(side, data):
    sign = 1 if side == 'left' else -1
    name = 'rear_dropout_' + side
    ref = data[side + '_reference_y_mm']
    carrier = data['carrier_origin_mm']
    plane = {'origin': [carrier[0], ref, carrier[2]], 'x_dir': data.get('plate_x_axis', [1, 0, 0]),
             'y_dir': scale(data.get('plate_z_axis', [0, 0, 1]), -sign)}
    length, height = data['plate_length_mm'], data['plate_height_mm']
    opening, entities = _opening(data, data['axle_diameter_mm'])
    sketch = name + '_profile'
    outlines = ['outer_0', 'outer_1', 'outer_2', 'outer_3']
    # A point in material selects the annular region regardless of profile order.
    slot_extent = max(abs(data['slider_min_mm']), abs(data['slider_max_mm'])) + data['axle_diameter_mm']/2
    material_point = [(length/2 + slot_extent)/2, 0]
    fittings = plate_holes(data, side)[1:]
    if fittings:
        # Fitting holes (#239) keep a web from every edge, so a point 1 mm in
        # from a corner is always material. Sketch y is the plate z times -sign.
        opening = opening + [_command('sketch.circle.center', center=[h['x_mm'], -sign*h['z_mm']],
                                      radius=h['diameter_mm']/2) for h in fittings]
        entities = entities + [f'c{i + 2}' for i in range(len(fittings))]
        material_point = [length/2 - 1, height/2 - 1]
    commands = [_command('sketch.create', plane=plane, name=sketch), *opening,
                _command('sketch.line', points=[[-length/2, -height/2], [length/2, -height/2],
                         [length/2, height/2], [-length/2, height/2]], closed=True, ids=outlines, infer=False),
                _command('sketch.constraint.fix', entities=entities + outlines, fixed=True),
                _command('sketch.finish'),
                _command('solid.extrude', sketch=sketch, profiles=[{'point': material_point}],
                         distance=data['plate_thickness_mm'], direction='positive', operation='new',
                         body_name=name, name=name + '_extrude')]
    depth = data['hub_seat_recess_depth_mm'][side]
    diameter = data['hub_seat_diameter_mm']
    if depth and diameter is not None and diameter > data['axle_diameter_mm']:
        sketch = name + '_seat_profile'
        opening, entities = _opening(data, diameter)
        commands += [_command('sketch.create', plane=plane, name=sketch), *opening,
                     _command('sketch.constraint.fix', entities=entities, fixed=True), _command('sketch.finish'),
                     _command('solid.extrude', sketch=sketch, profiles=[0], distance=depth,
                              direction='positive', operation='cut', targets=[name], name=name + '_seat_cut')]
    return commands


def flange_commands(role, flange):
    name = 'rear_flange_' + role
    sketch = name + '_profile'
    origin, end = flange['start_mm'], flange['end_mm']
    sign = 1 if end[1] > origin[1] else -1
    outer = flange['diameter_mm'] / 2
    inner = outer - flange['wall_mm']
    center, sweep = flange['center_angle_deg'], flange['sweep_deg']
    start, finish = center - sweep / 2, center + sweep / 2

    def point(radius, bearing):
        angle = math.radians(bearing)
        return [radius * math.cos(angle), -sign * radius * math.sin(angle)]

    if sweep == 360:
        profile = [_command('sketch.circle.center', center=[0, 0], radius=radius)
                   for radius in (outer, inner)]
        entities = ['c1', 'c2']
    else:
        profile = [
            _command('sketch.arc.center_point', center=[0, 0], start=point(outer, start),
                     sweep=-sign*sweep, connect=False),
            _command('sketch.arc.center_point', center=[0, 0], start=point(inner, finish),
                     sweep=sign*sweep, connect=False),
            _command('sketch.line', points=[point(outer, finish), point(inner, finish)],
                     ids=['edge_end'], infer=False, connect=False),
            _command('sketch.line', points=[point(inner, start), point(outer, start)],
                     ids=['edge_start'], infer=False, connect=False),
        ]
        entities = ['a1', 'a2', 'edge_end', 'edge_start']
    return [
        _command('sketch.create', name=sketch,
                 plane={'origin':origin, 'x_dir':[1, 0, 0], 'y_dir':[0, 0, -sign]}),
        *profile,
        _command('sketch.constraint.fix', entities=entities, fixed=True),
        _command('sketch.finish'),
        _command('solid.extrude', sketch=sketch, profiles=[{'point':point((inner+outer)/2,center)}],
                 distance=abs(end[1]-origin[1]), direction='positive', operation='new',
                 body_name=name, name=name+'_extrude'),
    ]


def compile_rear(rear):
    commands = []
    for role, stay in {**rear['stays'], **rear.get('bridges', {})}.items():
        commands.extend(stay_commands(role, stay))
        if hole := stay.get('brake_hole'):
            axis = hole['axis']
            commands.append(_command('solid.cylinder', base=sub(hole['start_face_mm'], axis),
                axis=axis, diameter=hole['diameter_mm'],
                height=math.dist(hole['start_face_mm'], hole['end_face_mm']) + 2,
                operation='cut', targets=['rear_'+role], name='rear_'+role+'_brake_hole'))
            if recess := hole.get('nut_recess'):
                commands.append(_command('solid.cylinder', base=recess['floor_center_mm'],
                    axis=recess['axis'], diameter=recess['diameter_mm'], height=recess['depth_mm']+1,
                    operation='cut', targets=['rear_'+role], name='rear_'+role+'_brake_nut_recess'))
        flange = stay.get('dropout_flange')
        if flange and 'wall_mm' in flange:
            commands.extend(flange_commands(role, flange))
    for side in ('left', 'drive'):
        commands.extend(dropout_commands(side, rear['dropouts']))
    if plate := rear.get('kickstand_plate'):
        commands.extend(kickstand_plate_commands(plate))
    return commands


def kickstand_plate_commands(plate):
    """The kickstand plate (#246): its outline and hole pair sketched half a
    thickness below the mid-plane, extruded along the plate normal."""
    name = 'rear_kickstand_plate'
    sketch = name + '_profile'
    half_l, half_w = plate['length_mm']/2, plate['width_mm']/2
    plane = {'origin': sub(plate['center_mm'], scale(plate['normal'], plate['thickness_mm']/2)),
             'x_dir': plate['x_axis'], 'y_dir': plate['y_axis']}
    outlines = ['outer_0', 'outer_1', 'outer_2', 'outer_3']
    holes = [_command('sketch.circle.center', center=[h['x_mm'], h['y_mm']], radius=h['diameter_mm']/2)
             for h in plate['holes']]
    # The holes sit on the centreline with a web to every edge: a point 1 mm in
    # from a corner is always material.
    return [_command('sketch.create', plane=plane, name=sketch), *holes,
            _command('sketch.line', points=[[-half_l, -half_w], [half_l, -half_w], [half_l, half_w], [-half_l, half_w]],
                     closed=True, ids=outlines, infer=False),
            _command('sketch.constraint.fix', entities=[f'c{i + 1}' for i in range(len(holes))] + outlines, fixed=True),
            _command('sketch.finish'),
            _command('solid.extrude', sketch=sketch, profiles=[{'point': [half_l - 1, half_w - 1]}],
                     distance=plate['thickness_mm'], direction='positive', operation='new',
                     body_name=name, name=name + '_extrude')]


def kickstand_plate_expected(plate):
    """Volume of the plate less its holes, and the bounding box of its corners."""
    holes = sum(math.pi*(h['diameter_mm']/2)**2 for h in plate['holes'])
    volume = (plate['length_mm']*plate['width_mm'] - holes)*plate['thickness_mm']
    half = [plate['length_mm']/2, plate['width_mm']/2, plate['thickness_mm']/2]
    axes = [plate['x_axis'], plate['y_axis'], plate['normal']]
    reach = [sum(abs(axis[k])*h for axis, h in zip(axes, half)) for k in range(3)]
    center = plate['center_mm']
    return {'volume_mm3': volume, 'bbox': {'min': [c - r for c, r in zip(center, reach)],
                                           'max': [c + r for c, r in zip(center, reach)]}}


def bridge_drill_radial(bend, u, t):
    # Difference of radii, rationalized to retain precision for shallow bends.
    return (2*bend*u + u*u + t*t)/(math.hypot(bend+u, t) + bend) if bend else u


def bridge_hole_volume(bridge):
    """Integrate both walls over the drill disk in the midsection coordinates."""
    a = bridge['diameter_mm']/2
    b = bridge.get('normal_diameter_mm', bridge['diameter_mm'])/2
    wall = bridge['wall_mm']
    radius = bridge['brake_hole']['diameter_mm']/2
    bend = bridge['segments'][0].get('radius_mm')

    def half_walls(u, t):
        radial = bridge_drill_radial(bend, u, t)
        return b*math.sqrt(1-(radial/a)**2) - (b-wall)*math.sqrt(1-(radial/(a-wall))**2)

    # u = r*sin(angle) removes the disk boundary singularity. t is symmetric.
    count = 96
    weights = [1] + [4 if i % 2 else 2 for i in range(1, count)] + [1]
    total = 0.
    for i, weight in enumerate(weights):
        angle = math.pi*(i/count - .5)
        u, span = radius*math.sin(angle), radius*math.cos(angle)
        slice_integral = sum(w*half_walls(u, span*j/count) for j,w in enumerate(weights))
        total += weight*span**2*slice_integral
    return 4*math.pi*total/(9*count**2)


def bridge_nut_recess_volume(bridge, recess):
    """Extra material between the through-hole and the recess diameters."""
    a = bridge['diameter_mm']/2
    b = bridge.get('normal_diameter_mm', bridge['diameter_mm'])/2
    floor = b - recess['depth_mm']
    bend = bridge['segments'][0].get('radius_mm')
    inner, outer = bridge['brake_hole']['diameter_mm']/2, recess['diameter_mm']/2
    count = 96
    weights = [1] + [4 if i % 2 else 2 for i in range(1, count)] + [1]
    step = (outer-inner)/count
    total = 0.
    for i, weight in enumerate(weights):
        angle = math.pi*i/count
        cos, sin = math.cos(angle), math.sin(angle)
        for j, radial_weight in enumerate(weights):
            rho = inner + step*j
            u = bridge_drill_radial(bend, rho*cos, rho*sin)
            height = b*math.sqrt(1-(u/a)**2) - floor
            total += weight*radial_weight*rho*height
    return total * 2*math.pi/count * step/9


def cylinder_extents(topology, center, axis, radius):
    extents = []
    for cylinder in topology.get('cylinders', []):
        relative = sub(cylinder['origin'], center)
        along = dot(relative, axis)
        alignment = dot(cylinder['axis'], axis)
        if (abs(cylinder['radius']-radius) <= .01 and abs(alignment) >= 1-1e-6
                and norm(sub(relative, scale(axis, along))) <= .01):
            extents.extend(along + t*alignment for t in cylinder['extent'])
    return extents


def bridge_hole_matches(hole, topology):
    """Recognize the coaxial cylindrical cuts at both walls."""
    center, axis = hole['center_mm'], hole['axis']
    extents = cylinder_extents(topology, center, axis, hole['diameter_mm']/2)
    if not extents:
        return False
    half = math.dist(center, hole['end_face_mm'])
    low = hole['minimum_outer_extent_mm'] - .05
    bounds = {'positive':(low, half+.05), 'negative':(low, half+.05)}
    if recess := hole.get('nut_recess'):
        floor = half - recess['depth_mm']
        bounds[recess['side']] = (floor-.03, floor+.03)
    positive, negative = bounds['positive'], bounds['negative']
    return positive[0] <= max(extents) <= positive[1] and negative[0] <= -min(extents) <= negative[1]


def bridge_nut_recess_matches(hole, topology):
    recess = hole['nut_recess']
    floor, axis = recess['floor_center_mm'], recess['axis']
    radius = recess['diameter_mm']/2
    extents = cylinder_extents(topology, floor, axis, radius)
    if (not extents or abs(min(extents)) > .03
            or not recess['minimum_outer_extent_mm']-.05 <= max(extents) <= recess['depth_mm']+.05):
        return False
    plane_found = any(face.get('plane_normal') and face.get('point')
                      and abs(dot(face['plane_normal'], axis)) >= 1-1e-6
                      and abs(dot(sub(face['point'], floor), axis)) <= .02
                      and norm(sub(face['point'], floor)) <= radius+.02
                      for face in topology.get('faces', []))
    if not plane_found:
        return False

    # Use the circular rims rather than the kernel's approximate face area.
    rims = {hole['diameter_mm']/2:0., radius:0.}
    for edge in topology.get('edges', []):
        points = [sub(edge[key], floor) for key in ('start','mid','end')]
        if any(abs(dot(point, axis)) > .02 for point in points):
            continue
        for r in rims:
            if all(abs(norm(point)-r) <= .02 for point in points):
                rims[r] += circular_edge_span(*points)
                break
    return all(abs(sweep-math.tau)*r <= .02 for r,sweep in rims.items())


def bridge_end_bounds(bridge):
    radial = bridge['diameter_mm']/2
    normal = bridge.get('normal_diameter_mm', bridge['diameter_mm'])/2
    ends = [bridge['sections'][0], bridge['sections'][-1]]
    extents = [[math.hypot(radial*u, normal*v) for u,v in zip(section['axis_u'],section['axis_v'])] for section in ends]
    lower = [sub(section['origin_mm'], extent) for section, extent in zip(ends, extents)]
    upper = [add(section['origin_mm'], extent) for section, extent in zip(ends, extents)]
    return {'min': list(map(min, zip(*lower))), 'max': list(map(max, zip(*upper)))}


def stay_bounds(stay):
    """Analytic circular or elliptical sweep extrema, including flat ends."""
    radius = stay['diameter_mm']/2
    normal_radius = stay.get('normal_diameter_mm', stay['diameter_mm'])/2
    lower, upper = [math.inf]*3, [-math.inf]*3
    for segment in stay['segments']:
        if segment['kind'] == 'line':
            tangent = unit(sub(segment['end_mm'], segment['start_mm']))
            for k in range(3):
                if 'normal_diameter_mm' in stay:
                    section = stay['sections'][0]
                    extent = math.hypot(radius * section['axis_u'][k], normal_radius * section['axis_v'][k])
                else:
                    extent = radius * math.sqrt(max(0, 1-tangent[k]**2))
                lower[k] = min(lower[k], min(segment['start_mm'][k], segment['end_mm'][k])-extent)
                upper[k] = max(upper[k], max(segment['start_mm'][k], segment['end_mm'][k])+extent)
        else:
            a = unit(sub(segment['start_mm'], segment['center_mm']))
            n = segment['normal']; b = cross(n, a)
            angle, bend_radius = segment['angle_rad'], segment['radius_mm']
            for k in range(3):
                phase = math.atan2(b[k], a[k])
                candidates = [0, angle] + [phase+i*math.pi for i in range(-2, 4) if 0 < phase+i*math.pi < angle]
                values = [a[k]*math.cos(t)+b[k]*math.sin(t) for t in candidates]
                lo, hi = min(values), max(values)
                # R > tube radius makes both support functions monotonic in w.
                lower[k] = min(lower[k], segment['center_mm'][k]+bend_radius*lo-math.hypot(radius*lo, normal_radius*n[k]))
                upper[k] = max(upper[k], segment['center_mm'][k]+bend_radius*hi+math.hypot(radius*hi, normal_radius*n[k]))
    return {'min': lower, 'max': upper}


def clear_beyond_terminal_segment(stay, target, *, at_end=False):
    segment = stay['segments'][-1 if at_end else 0]
    return clear_outside_span(stay, target, segment['s0_mm'], segment['s1_mm'])


def clear_outside_span(stay, target, lo, hi):
    """Prove remaining segments clear of a straight or swept circular envelope."""
    from .rear_triangle import _path_point

    start, end = target['start_mm'], target['end_mm']
    cutter_radius = target['outside_diameters_mm'][0] / 2
    radius = stay['diameter_mm'] / 2

    if target.get('kind') == 'arc':
        center, normal = target['center_mm'], target['normal']
        bend = target['radius_mm']
        start_tangent = cross(normal, sub(start, center))
        end_tangent = cross(normal, sub(end, center))

        def distance(point):
            if dot(sub(point, start), start_tangent) >= 0 and dot(sub(point, end), end_tangent) <= 0:
                q = sub(point, center)
                axial = dot(q, normal)
                radial = norm(sub(q, scale(normal, axial)))
                centerline = math.hypot(radial-bend, axial)
            else:
                centerline = min(math.dist(point, start), math.dist(point, end))
            return max(0., centerline-cutter_radius)
    else:
        length = norm(sub(end, start))
        axis = unit(sub(end, start))

        def distance(point):
            relative = sub(point, start)
            axial = dot(relative, axis)
            radial = norm(sub(relative, scale(axis, axial)))
            return math.hypot(max(0, -axial, axial-length), max(0, radial-cutter_radius))

    def clear_segment(segment):
        length = segment['s1_mm'] - segment['s0_mm']
        limit = radius + 1e-6

        def clear(a, b, gap_a, gap_b):
            half_span = (b - a) * length / 2
            # Distance to the cutter envelope is 1-Lipschitz. If the endpoint
            # distances cannot prove clearance, refine along the exact path.
            nearest = min(gap_a, gap_b)
            if nearest > limit + half_span:
                return True
            if nearest <= limit or half_span <= 1e-3:
                return False
            midpoint = (a + b) / 2
            gap_mid = distance(_path_point(segment, midpoint))
            return clear(a, midpoint, gap_a, gap_mid) and clear(midpoint, b, gap_mid, gap_b)

        return clear(0., 1., distance(segment['start_mm']), distance(segment['end_mm']))

    return all(clear_segment(segment) for segment in stay['segments']
               if segment['s1_mm'] <= lo + 1e-8 or segment['s0_mm'] >= hi - 1e-8)


def miter_bounds(stay, cuts):
    if stay.get('section_profile'):
        # A profiled stay (#166) is checked against its uncut envelope only.
        from .section_loft import profiled_stay_bounds
        bounds = profiled_stay_bounds(stay)
        return {**bounds, 'min_anchored': [False] * 3, 'max_anchored': [False] * 3}
    bounds = stay_bounds(stay)
    lo, hi = 0., stay['length_mm']
    for cut in cuts:
        start, end = cut['source_axis_interval_mm']
        if cut.get('at_end', cut['joint'].endswith('_dropout')):
            hi = min(hi, start)
        else:
            lo = max(lo, end)
    remaining = []
    for segment in stay['segments']:
        start, end = max(lo, segment['s0_mm']), min(hi, segment['s1_mm'])
        if end - start <= 1e-8:
            continue
        if start > segment['s0_mm'] + 1e-8 or end < segment['s1_mm'] - 1e-8:
            if segment['kind'] == 'arc':
                radius = segment['radius_mm']
                center = segment['center_mm']
                radial = sub(segment['start_mm'], center)
                tangent = cross(segment['normal'], radial)

                def point(station):
                    angle = (station - segment['s0_mm']) / radius
                    radial_change = -2 * math.sin(angle/2)**2
                    return add(segment['start_mm'], add(scale(radial, radial_change), scale(tangent, math.sin(angle))))

                segment = {**segment, 'start_mm':point(start), 'end_mm':point(end), 'angle_rad':(end-start)/radius}
            else:
                axis = unit(sub(segment['end_mm'], segment['start_mm']))
                point = lambda s: add(segment['start_mm'], scale(axis, s-segment['s0_mm']))
                segment = {**segment, 'start_mm':point(start), 'end_mm':point(end)}
        remaining.append(segment)
    intact = stay_bounds({**stay, 'segments':remaining}) if remaining else None
    for side in ('min','max'):
        bounds[side+'_anchored'] = ([abs(a-b) <= 1e-6 for a,b in zip(bounds[side], intact[side])]
                                    if intact else [False]*3)
    return bounds


def expected_bodies(rear):
    result = {}
    for role, stay in {**rear['stays'], **rear.get('bridges', {})}.items():
        radius, wall = stay['diameter_mm']/2, stay['wall_mm']
        normal = stay.get('normal_diameter_mm', stay['diameter_mm'])/2
        if profile := stay.get('section_profile'):
            from .section_loft import profiled_stay_bounds
            expected = {'volume_mm3': profile['volume_mm3'], 'bbox': profiled_stay_bounds(stay),
                        'section_profile': True}
        else:
            expected = {'volume_mm3': math.pi*(radius*normal-(radius-wall)*(normal-wall))*stay['length_mm'],
                        'bbox': stay_bounds(stay)}
        if hole := stay.get('brake_hole'):
            removed = bridge_hole_volume(stay)
            edge = normal * math.sqrt(1 - (hole['diameter_mm'] / (2*radius))**2)
            drill = {**hole, 'minimum_outer_extent_mm':edge}
            if recess := hole.get('nut_recess'):
                floor = normal - recess['depth_mm']
                opening = normal * math.sqrt(1 - (recess['diameter_mm'] / (2*radius))**2)
                recess_volume = bridge_nut_recess_volume(stay, recess)
                drill['nut_recess'] = {**recess, 'minimum_outer_extent_mm':opening-floor,
                                       'removed_volume_mm3':recess_volume}
                removed += recess_volume
            expected['volume_mm3'] -= removed
            expected.update(brake_hole=drill, removed_volume_mm3=removed, intact_end_bbox=bridge_end_bounds(stay))
        result['rear_'+role] = expected
        flange = stay.get('dropout_flange')
        if flange and 'wall_mm' in flange:
            result['rear_flange_'+role] = flange_expected(flange)
    d = rear['dropouts']; origin = d['carrier_origin_mm']
    travel = d['slider_max_mm']-d['slider_min_mm']
    def area(diameter): return travel*diameter+math.pi*(diameter/2)**2
    for side, sign in [('left', 1), ('drive', -1)]:
        ref, thickness = d[side+'_reference_y_mm'], d['plate_thickness_mm']
        volume = (d['plate_length_mm']*d['plate_height_mm']-area(d['axle_diameter_mm']))*thickness
        volume -= sum(math.pi*(h['diameter_mm']/2)**2 for h in plate_holes(d, side)[1:])*thickness
        depth = d['hub_seat_recess_depth_mm'][side]
        if depth and d['hub_seat_diameter_mm'] is not None:
            volume -= depth*(area(d['hub_seat_diameter_mm'])-area(d['axle_diameter_mm']))
        along, up = d.get('plate_x_axis', [1, 0, 0]), d.get('plate_z_axis', [0, 0, 1])
        half = [(abs(u)*d['plate_length_mm'] + abs(v)*d['plate_height_mm'])/2 for u,v in zip(along,up)]
        result['rear_dropout_'+side] = {'volume_mm3': volume, 'bbox': {
            'min': [origin[0]-half[0], min(ref, ref+sign*thickness), origin[2]-half[2]],
            'max': [origin[0]+half[0], max(ref, ref+sign*thickness), origin[2]+half[2]]}}
    if plate := rear.get('kickstand_plate'):
        result['rear_kickstand_plate'] = kickstand_plate_expected(plate)
    return result


def flange_expected(flange):
    start, end = flange['start_mm'], flange['end_mm']
    outer = flange['diameter_mm'] / 2
    inner = outer - flange['wall_mm']
    sweep = flange['sweep_deg']
    lo, hi = flange['center_angle_deg'] - sweep/2, flange['center_angle_deg'] + sweep/2
    angles = [lo, hi] + [angle for angle in range(-360, 361, 90) if lo < angle < hi]
    angles = [math.radians(angle) for angle in angles]
    xs = [start[0]+radius*math.cos(angle) for radius in (inner,outer) for angle in angles]
    zs = [start[2]+radius*math.sin(angle) for radius in (inner,outer) for angle in angles]
    ymin, ymax = sorted((start[1],end[1]))
    return {
        'volume_mm3':math.radians(sweep)*(outer**2-inner**2)*(ymax-ymin)/2,
        'bbox':{'min':[min(xs),ymin,min(zs)], 'max':[max(xs),ymax,max(zs)]},
    }
