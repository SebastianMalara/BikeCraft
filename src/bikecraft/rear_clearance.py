"""Conservative sampled stay-centerline clearance to explicit study solids.

Bounds apply to the modeled solids and a capsule around each stay centerline;
they do not certify manufactured parts, tooth envelopes or loaded motion.
"""
import math


def _polygon_distance(point, polygon):
    x, y = point
    inside = False
    best = math.inf
    for a, b in zip(polygon, polygon[1:] + polygon[:1]):
        dx, dy = b[0]-a[0], b[1]-a[1]
        denominator = dx*dx + dy*dy
        if denominator == 0:
            continue
        t = max(0, min(1, ((x-a[0])*dx+(y-a[1])*dy)/denominator))
        best = min(best, math.hypot(x-a[0]-t*dx, y-a[1]-t*dy))
        if (a[1] > y) != (b[1] > y) and x < a[0] + (y-a[1])*dx/dy:
            inside = not inside
    return -best if inside else best


def _distance(point, target):
    center = target['center_mm']
    delta = [a-b for a,b in zip(point, center)]
    if target['kind'] == 'tire':
        return _polygon_distance((delta[1], math.hypot(delta[0], delta[2])), target['profile'])
    if target['kind'] == 'annulus':
        h = target['thickness_mm']/2
        inner, outer = target['inner_radius_mm'], target['outer_radius_mm']
        return _polygon_distance((delta[1], math.hypot(delta[0], delta[2])),
                                 [(-h,inner),(-h,outer),(h,outer),(h,inner)])
    if target['kind'] == 'axial_cylinder':
        radial = math.hypot(delta[0], delta[2])-target['radius_mm']
        lateral = abs(delta[1])-target['thickness_mm']/2
        return math.hypot(max(radial, 0), max(lateral, 0)) + min(max(radial, lateral), 0)
    axes = [target['x_axis'], target['y_axis'], target['z_axis']]
    q = [abs(sum(x*y for x,y in zip(delta, axis)))-size/2
         for axis,size in zip(axes,target['dimensions_mm'])]
    return math.sqrt(sum(max(x,0)**2 for x in q)) + min(max(q),0)


def crank_sweep_envelope(box):
    # The generic crank starts at the BB axis and extends one arm length.
    # The farthest corner is half an arm width beyond the centerline.
    length, thickness, width = box['dimensions_mm']
    return {'kind':'axial_cylinder', 'center_mm':[0,box['center_mm'][1],0],
            'thickness_mm':thickness, 'radius_mm':math.hypot(length, width/2)}


def outline_world(plane, a, b):
    """Outer outline points of a non-round plane in world coordinates."""
    from .stay_deformation import ellipse
    section = plane['section']
    points = section['outer'] if section['kind'] == 'outline' else ellipse(a, b)
    origin, u, v = plane['origin_mm'], plane['axis_u'], plane['axis_v']
    return [[origin[k] + p[0] * u[k] + p[1] * v[k] for k in range(3)] for p in points]


def _outline_reach(plane, a, b, target):
    """Nearest outline point (an upper bound) and, less half the largest point
    spacing, a lower bound (1-Lipschitz)."""
    points = outline_world(plane, a, b)
    nearest = min(_distance(p, target) for p in points)
    spacing = max(math.sqrt((p[0]-q[0])**2 + (p[1]-q[1])**2 + (p[2]-q[2])**2)
                  for p, q in zip(points, points[1:] + points[:1]))
    return nearest - spacing / 2, nearest


def _sampled_plane(plane, a, b):
    section = plane.get('section')
    return isinstance(section, dict) and (section['kind'] == 'outline' or a != b)


def _row(stay, stay_id, target_id, kind, target, basis, pose):
    base = {'stay_id':stay_id, 'target_id':target_id, 'target_kind':kind,
            'basis':basis, 'pose':pose}
    if target is None:
        return {**base,'status':'unknown','lower_mm':None,'upper_mm':None,
                     'witness_center_mm':None,'sample_max_interval_mm':None}
    from .stay_section import semi_axes
    samples = stay['sections']
    # Each plane bounds its own section (#166): a round one by its radius, a
    # non-round or pressed one (#167) on the points of its outer outline.
    axes = [semi_axes(stay, s) for s in samples]
    distances = [_distance(s['origin_mm'], target)-max(a, b) for s, (a, b) in zip(samples, axes)]
    lowers = list(distances)
    uppers = [d + (max(a, b) - min(a, b)) for d, (a, b) in zip(distances, axes)]
    sampled = [_sampled_plane(s, a, b) for s, (a, b) in zip(samples, axes)]
    best = min((d for d, flag in zip(distances, sampled) if not flag), default=math.inf)

    def reach(i):
        return distances[i] - max(axes[i])
    for i in sorted((i for i, flag in enumerate(sampled) if flag), key=reach):
        if reach(i) > best + 1e-8:
            break
        lowers[i], uppers[i] = _outline_reach(samples[i], *axes[i], target)
        best = min(best, lowers[i])
    index = next(i for i, value in enumerate(lowers) if value <= best + 1e-8)
    upper = uppers[index]
    interval = max((b['s_mm']-a['s_mm'] for a,b in zip(samples,samples[1:])), default=0)
    lower = best-interval/2
    status = 'clear' if lower > 1e-9 else 'overlap' if upper < -1e-9 else 'inconclusive'
    return {**base,'status':status,'lower_mm':lower,'upper_mm':upper,
                 'witness_center_mm':samples[index]['origin_mm'], 'sample_max_interval_mm':interval}


def seat_tire(stays, wheel):
    tire = {'kind':'tire', 'center_mm':wheel['center_mm'], 'profile':wheel['profiles']['tire']}
    return {'rows':[_row(stays[role], role, 'rear_tire', 'tire', tire,
                        'Nominal seat stay and tire envelopes.', 'current rear wheel pose')
                    for role in ('seat_left', 'seat_drive')]}


def analyze(rear_triangle_resolved, rear_wheel_resolved_or_none, drivetrain_resolved_or_none):
    bridges = rear_triangle_resolved.get('bridges', {})
    stays = {**rear_triangle_resolved['stays'], **bridges}
    rows = []
    def row(stay_id, target_id, kind, target, basis, pose):
        rows.append(_row(stays[stay_id], stay_id, target_id, kind, target, basis, pose))

    wheel = rear_wheel_resolved_or_none
    tire = None if wheel is None else {'kind':'tire','center_mm':wheel['center_mm'],
                                        'profile':[list(v) for v in wheel['profiles']['tire']]}
    tire_basis = 'Tire revolved study profile; not a measured or dynamic envelope.'
    for name in ('chain_left','chain_drive','seat_left','seat_drive',*sorted(bridges)):
        row(name,'rear_tire','tire',tire,tire_basis,'current rear wheel pose')
    drive = drivetrain_resolved_or_none
    rings = [] if drive is None else [p for p in drive['primitives'] if p['kind']=='annulus' and p['id'].startswith('chainring_')]
    cranks = [] if drive is None else [p for p in drive['primitives'] if p['kind']=='oriented_box' and p['id'] in ('crank_left','crank_right')]
    sweeps = [(target['id']+'_sweep', crank_sweep_envelope(target)) for target in cranks]
    sweep_basis = 'Complete rotation of the generic crank box about the bottom bracket.'
    for name in ('chain_left','chain_drive'):
        if not rings:
            row(name,'chainrings','chainring_pitch_proxy',None,'Pitch-circle proxy; actual tooth envelope unknown.','current drivetrain pose')
        for target in rings:
            row(name,target['id'],'chainring_pitch_proxy',target,'Pitch-circle proxy; actual tooth envelope unknown.','current drivetrain pose')
        if not cranks:
            row(name,'cranks','crank_proxy',None,'Generic box, not a certified crank profile.','current crank phase only')
        for target in cranks:
            row(name,target['id'],'crank_proxy',target,'Generic box, not a certified crank profile.','current crank phase only')
        if not sweeps:
            row(name,'cranks_sweep','crank_sweep',None,sweep_basis,'full crank revolution')
        for target_id, target in sweeps:
            row(name,target_id,'crank_sweep',target,sweep_basis,'full crank revolution')
    for target in (drive or {}).get('sprocket_outer_envelopes', []):
        names = ('chain_left','chain_drive') if target['id'].startswith('chainring_') else (
            'chain_left','chain_drive','seat_left','seat_drive')
        for name in names:
            row(name,target['id'],'sprocket_outer_envelope',target,
                'Declared outside diameter and axial thickness; full rotational envelope.',
                'current sprocket axis and chainline')
    for target in (drive or {}).get('chainring_bolt_sweeps', []):
        for name in ('chain_left','chain_drive'):
            row(name,target['id'],'chainring_bolt_sweep',target,
                'Annular sweep of the declared cylindrical heads on the inboard chainring face.',
                'full crank revolution')
    return {'metric':'stay_centerline_to_modeled_solid_minus_stay_radius',
            'method':'Sampled centerline; interval bounds use 1-Lipschitz distance and half the maximum arc-length gap.',
            'limitations':'A clear result applies only to these study solids; overlap is between conservative envelopes, not proof of wall collision. Rotation checks cover the modeled crank arms and declared bolt heads. Tooth shape and other motion are not evaluated.',
            'rows':rows}
