"""Compile and validate optional finite-envelope cuts on frame joints."""
import math
from typing import get_args

from .diagnostics import PublicInputError
from . import native_runtime, rear_triangle_cad, tubing_cad
from .core_contract import MiterCadJoint
from .geometry import add, cross, norm, radial_axis, scale, sub, unit
from .steering import dot

# Cut the seat end before the head end. In the reverse order SolidCraft can
# produce a volume outside tolerance on a narrow, variable-wall top tube.
JOINTS = get_args(MiterCadJoint)


def selection(value):
    if value is None:
        return []
    if (not isinstance(value, (list, tuple))
            or any(not isinstance(joint, str) or joint not in JOINTS for joint in value)
            or len(set(value)) != len(value)):
        raise PublicInputError('Seleziona giunzioni di sgolatura valide, senza duplicati.')
    if 'down_bb' in value and 'down_bb_seat' in value:
        raise PublicInputError('Scegli una sola sgolatura per l’estremità inferiore dell’obliquo.')
    return [joint for joint in JOINTS if joint in value]


def apply_to_plan(plan, document, joints, command):
    fitted = [f"extra:{tube['id']}:{end}" for tube in plan['geometry'].get('extra_tubes', ())
              if tube.get('material') for end in ('start', 'end')]
    joints = [*joints, *fitted]
    if not joints:
        return
    cuts = {}
    for joint in joints:
        at_dropout = joint.endswith('_dropout')
        if at_dropout:
            rear = plan['geometry'].get('rear_triangle') or {}
            flange = rear.get('stays', {}).get(joint.removesuffix('_dropout'), {}).get('dropout_flange', {})
            if 'wall_mm' not in flange:
                raise ValueError(f'{joint}: dichiara lo spessore radiale 3D della flangia.')
        report = native_runtime.run('frame.miter', {
            'document': document, 'joint': joint, 'measure_volume': True, 'space': 'ground',
        })
        if report['status'] == 'incomplete':
            raise ValueError(f'{joint}: sgolatura incompleta. Controlla il tubo e la posizione della giunzione.')
        source = report['source']
        scope = source.get('study_scope')
        bridge = scope in ('bridge_start', 'bridge_end')
        rear = bridge or scope in ('start_segment','end_segment')
        role = 'rear_' + source['role'] if rear else source['role']
        if joint.startswith('extra:'):
            role = role.replace('-', '_')
        station = 0.
        if bridge:
            rear_geometry = plan['geometry']['rear_triangle']
            stay = rear_geometry['bridges'][source['role']]
            target = report['target']
            host = rear_geometry['stays'][target['mating_stay_role']]
            indices = target.get('mating_segment_indices')
            if indices is None:
                indices = [target['mating_segment_index']]
            spans = host['segments']
            diameter = max(stay['diameter_mm'], stay.get('normal_diameter_mm', stay['diameter_mm']))
            envelope = {**stay['segments'][0], 'outside_diameters_mm': [diameter]*2}
            if not rear_triangle_cad.clear_outside_span(host, envelope, spans[indices[0]]['s0_mm'], spans[indices[-1]]['s1_mm']):
                raise ValueError(f'{joint}: il ponticello può toccare il fodero anche fuori dal tratto d’innesto.')
        elif rear:
            stay = plan['geometry']['rear_triangle']['stays'][source['role']]
            if not rear_triangle_cad.clear_beyond_terminal_segment(stay, report['target'], at_end=at_dropout):
                terminal = 'finale' if at_dropout else 'iniziale'
                raise ValueError(f'{joint}: il bersaglio può raggiungere il fodero oltre il tratto rettilineo {terminal}.')
            station = stay['segments'][-1]['s0_mm'] if at_dropout else 0.
        overlap = report['cutter_overlap' if at_dropout else 'solid_overlap']
        removed = overlap['volume_mm3']
        delta = overlap['refinement_delta_mm3']
        if removed <= 0 or delta > max(.2, removed * .001):
            raise ValueError(f'{joint}: volume della sgolatura non risolto.')
        lo, hi = (station + offset for offset in overlap['source_axis_interval_mm'])
        previous = [c['source_axis_interval_mm'] for c in cuts.get(role, ())]
        if bridge and (hole := stay.get('brake_hole')):
            center = stay['length_mm'] / 2
            half_span = hole.get('nut_recess', hole)['diameter_mm'] / 2
            if bend := stay['segments'][0].get('radius_mm'):
                # At the innermost radius, the drill disk spans the largest angle.
                half_span = bend * math.asin(half_span / (bend - stay['diameter_mm']/2))
            previous.append([center - half_span, center + half_span])
        for port in plan.get('cable_port_cuts', {}).get(role, ()):
            tube_start = plan['geometry']['tubes'][role]['start']
            station = dot(sub(port['centerline_mm'], tube_start), port['tangent'])
            half = port['round_end_offset_mm'] + port['radius_mm']
            previous.append([station - half, station + half])
        if any(lo <= b and hi >= a for a, b in previous):
            raise ValueError(f'{joint}: possibile sovrapposizione con un altro taglio sul tubo.')
        name = 'miter_' + joint.replace(':', '_').replace('-', '_')
        profile = report.get('cut_profile') or {}
        if profile.get('kind', 'miter') != 'miter':
            # #233: the socket's cutters (square cut, then the seat tube of a partial cut).
            envelopes = [(name + ('_seat' if i else ''), c) for i, c in enumerate(profile['cutters'])]
        elif profile.get('gap_mm', 0) > 0:
            # #233: the gap-offset hosts, only those that leave a face to verify.
            index = {'target': 0, 'additional_target': 1}
            envelopes = [(name + ('_seat' if index[key] else ''), profile['cutters'][index[key]])
                         for key in overlap.get('active_targets', ['target'])]
        else:
            envelopes = [(name + ('_seat' if key == 'additional_target' else ''), report[key])
                         for key in overlap.get('active_targets', ['target'])]
        cutters = [append_cutter(plan, command, label, {**source, "role":role}, envelope)
                   for label, envelope in envelopes]
        for cutter, (_, envelope) in zip(cutters, envelopes):
            if envelope.get('diameter_basis') == 'socket_square_cut':
                # A square socket cut leaves a plane end, not a cutter cylinder face;
                # the removed volume and the stock bounds verify it.
                cutter['cutter_square'] = True
        cut = {
            'joint':joint, 'status':report['status'],
            'removed_volume_mm3':removed, 'volume_refinement_delta_mm3':delta,
            'source_axis_interval_mm':[lo, hi],
        }
        if bridge:
            cut['at_end'] = scope == 'bridge_end'
        if len(cutters) == 1:
            cut.update(cutters[0])
        else:
            cut['cutters'] = cutters
        cuts.setdefault(role, []).append(cut)
    plan['miter_cuts'] = cuts
    plan['miter_joints'] = joints
    plan['limitations'][0] = (
        'Selected study miters use finite solid mating envelopes. Other joints are uncut. '
        'No welds, threads or manufacturing qualification.'
    )
    if plan.get('assembly', {}).get('mass_properties') is not None:
        plan['limitations'].append('The mass inventory follows the saved design and does not subtract optional CAD miter cuts.')


def cutter_envelope(name, target):
    radius, end_radius = (d / 2 for d in target['outside_diameters_mm'])
    if target.get('path_kind') == 'arc':
        arc = {key:target[key] for key in ('center_mm','start_mm','end_mm','normal','radius_mm')}
        return {'feature':name, 'cutter_arc':arc, 'cutter_radius_mm':radius}
    start, end = target['start_mm'], target['end_mm']
    direction = sub(end, start)
    return {'feature':name, 'cutter_origin_mm':start, 'cutter_axis':unit(direction),
            'cutter_length_mm':norm(direction), 'cutter_radius_mm':radius,
            **({'cutter_end_radius_mm':end_radius} if radius != end_radius else {})}


def append_cutter(plan, command, name, source, target):
    kind = target.get('path_kind')
    if kind in ('arc', 'blend'):
        sketch = name + '_path'
        if kind == 'blend':
            parts = target['segments']
            arc = next(part for part in parts if part.get('path_kind') == 'arc')
            line = next(part for part in parts if part is not arc)
            path = ['a1' if part is arc else 'line' for part in parts]
            witnesses = [cutter_envelope(name, part) for part in parts]
            witnesses[parts.index(line)]['cutter_seam'] = 'end' if line is parts[0] else 'start'
            envelope = {'feature':name, 'cutters':witnesses}
        else:
            arc, line, path = target, None, ['a1']
            envelope = cutter_envelope(name, target)
        plan['commands'].extend(rear_triangle_cad.arc_path_commands(sketch, arc, line))
        plan['commands'].append(command('solid.pipe', name=name, path_sketch=sketch,
            path=path, diameter=target['outside_diameters_mm'][0], operation='cut', targets=[source['role']]))
        return envelope
    cutter = cutter_envelope(name, target)
    start, axis, length = (cutter[key] for key in ('cutter_origin_mm','cutter_axis','cutter_length_mm'))
    radius = cutter['cutter_radius_mm']
    upper_radius = cutter.get('cutter_end_radius_mm', radius)
    tapered = radius != upper_radius
    if source.get('study_scope') == 'end_segment':
        plan['commands'].append(command('solid.cylinder', base=start, axis=axis,
            radius=radius, height=length, operation='cut', targets=[source['role']], name=name))
        return cutter
    sketch = name + '_profile'
    x_axis = radial_axis(axis)
    source_kind = source.get('outside_section', {}).get('kind')
    if tapered or source_kind in ('oval', 'round_taper') or source.get('study_scope') in ('start_segment', 'bridge_start', 'bridge_end'):
        # Put the cylinder seam away from the near-side contact. A seam
        # through that contact can degrade the boolean and STEP round-trip.
        inward = source['inward_axis']
        away = sub(scale(axis, dot(axis, inward)), inward)
        if norm(away) > 1e-8:
            x_axis = unit(away)
    if source_kind == 'round_taper' and not tapered:
        # Keep the cylindrical cutter seam off the stock's reference plane.
        # Coincident trim seams can leave a self-intersecting wire in STEP.
        angle = math.pi / 4
        x_axis = add(scale(x_axis, math.cos(angle)), scale(cross(axis, x_axis), math.sin(angle)))
    taper = math.degrees(math.atan2(upper_radius - radius, length))
    taper_option = {'taper':f'{taper} deg'} if tapered else {}
    plan['commands'].extend([
        command('sketch.create', name=sketch, plane={
            'origin':start, 'x_dir':x_axis, 'y_dir':cross(axis, x_axis),
        }),
        command('sketch.circle.center', center=[0, 0], radius=radius),
        command('sketch.constraint.fix', entities=['c1'], fixed=True),
        command('sketch.finish'),
        command('solid.extrude', sketch=sketch, profiles=[0], distance=length,
                direction='positive', operation='cut', targets=[source['role']], name=name, **taper_option),
    ])
    return cutter


def cutter_faces(cuts):
    return [item for group in cuts for item in group.get('cutters', [group])]


async def topology_for_cuts(call, body, cuts, *, include_cylinders=False):
    cutters = cutter_faces(cuts)
    topology = {}
    if include_cylinders or any('cutter_end_radius_mm' not in cut and 'cutter_arc' not in cut for cut in cutters):
        topology.update(await call('body_topology', {'body':body, 'faces':'cylinders'}))
    collapsed = any(lo == hi for lo, hi in (face['extent'] for face in topology.get('cylinders', ())))
    if collapsed or any('cutter_end_radius_mm' in cut or 'cutter_arc' in cut for cut in cutters):
        topology.update(await call('body_topology', {'body':body, 'faces':'all'}))
    return topology


def has_cut_faces(cuts, topology):
    for cut in cutter_faces(cuts):
        if cut.get('cutter_square'):
            continue
        if 'cutter_arc' in cut:
            if not has_arc_face(topology, cut['cutter_arc'], cut['cutter_radius_mm']):
                return False
            continue
        axis = cut['cutter_axis']
        length = cut['cutter_length_mm']
        origin = cut['cutter_origin_mm']
        if 'cutter_end_radius_mm' in cut:
            if not has_cone_face(topology, origin, axis, length, cut['cutter_radius_mm'], cut['cutter_end_radius_mm']):
                return False
            continue
        for face in topology.get('cylinders', []):
            relative = sub(face['origin'], origin)
            along = dot(relative, axis)
            alignment = dot(face['axis'], axis)
            if (abs(face['radius'] - cut['cutter_radius_mm']) > .01
                    or abs(alignment) < 1 - 1e-6
                    or norm(sub(relative, scale(axis, along))) > .01):
                continue
            lo, hi = sorted(along + t * alignment for t in face['extent'])
            if -.02 <= lo < hi <= length + .02:
                break
            if -.02 <= lo == hi <= length + .02 and has_trimmed_cylinder_face(cut, topology, face):
                break
            if cut.get('cutter_seam') and has_blend_cylinder_witness(cut, topology, face, lo, hi):
                break
        else:
            return False
    return True


def boundary_edges(topology, face_name):
    # SolidCraft labels an edge by its adjoining faces, with ~n when a
    # pair shares multiple edges.
    return [edge for edge in topology.get('edges', ())
            if face_name in edge['name'].split('~')[0].split('|')]


def has_trimmed_cylinder_face(cut, topology, cylinder):
    # A trimmed cylinder can report only its surface point in extent.
    # Recover an axial span from the trim of the identified analytic face.
    origin, axis, radius = (cut[key] for key in ('cutter_origin_mm', 'cutter_axis', 'cutter_radius_mm'))
    length = cut['cutter_length_mm']

    def coordinates(point):
        relative = sub(point, origin)
        station = dot(relative, axis)
        return station, norm(sub(relative, scale(axis, station)))

    for face in topology.get('faces', ()):
        if face['name'] not in cylinder['names'] or not face.get('cylinder') or face['area'] <= 0:
            continue
        station, radial = coordinates(face['point'])
        if not (-.02 <= station <= length + .02 and abs(radial - radius) <= .015):
            continue
        samples = [[coordinates(edge[key]) for key in ('start', 'mid', 'end')]
                   for edge in boundary_edges(topology, face['name'])]
        if not all(-.02 <= s <= length + .02 for edge in samples for s, _ in edge):
            continue
        for edge in samples:
            stations = [s for s, _ in edge]
            if max(stations) - min(stations) > .02 and all(abs(r - radius) <= .015 for _, r in edge):
                return True
    return False


def has_blend_cylinder_witness(cut, topology, cylinder, lo, hi):
    # A tangent continuation can extend the merged kernel extent past the
    # internal seam. Keep the outer limit and verify an interior face point
    # and edge on the finite cylindrical side.
    start_seam = cut['cutter_seam'] == 'start'
    length = cut['cutter_length_mm']
    if lo >= hi or (hi > length + .02 if start_seam else lo < -.02):
        return False
    origin, axis, radius = (cut[key] for key in ('cutter_origin_mm','cutter_axis','cutter_radius_mm'))

    def on_cylinder(point, inset):
        q = sub(point, origin)
        s = dot(q, axis)
        return inset <= s <= length - inset and abs(norm(sub(q, scale(axis, s))) - radius) <= .015

    return (any(face.get('point') and face.get('name') in cylinder['names'] and on_cylinder(face['point'], .02)
                for face in topology.get('faces', ()))
            and any(edge['length'] > .05 and on_cylinder(edge['mid'], .02)
                    and all(on_cylinder(edge[key], -.02) for key in ('start','end'))
                    for edge in topology.get('edges', ())))


def has_arc_face(topology, arc, radius):
    center, normal, major = arc['center_mm'], arc['normal'], arc['radius_mm']
    start, end = arc['start_mm'], arc['end_mm']
    tangent_start = unit(cross(normal, sub(start, center)))
    tangent_end = unit(cross(normal, sub(end, center)))

    def on_cutter(point, inset):
        q = sub(point, center)
        z = dot(q, normal)
        radial = norm(sub(q, scale(normal, z)))
        return (abs(math.hypot(radial-major, z) - radius) <= .015
                and dot(sub(point, start), tangent_start) >= inset
                and dot(sub(point, end), tangent_end) <= -inset)

    # The STEP kernel can report a swept surface as a spline. Check an
    # interior face point plus a boundary edge on the same analytical torus.
    for face in topology.get('faces', ()):
        if not face.get('point') or face.get('plane_normal') or face.get('cylinder') or not on_cutter(face['point'], .02):
            continue
        # A trim can terminate exactly on the arc/line seam. Its middle
        # and the sampled face point must still lie inside the finite arc.
        if any(edge['length'] > .05 and on_cutter(edge['mid'], .02)
               and all(on_cutter(edge[key], -.02) for key in ('start', 'end'))
               for edge in boundary_edges(topology, face['name'])):
            return True
    return False


def has_cone_face(topology, origin, axis, length, start_radius, end_radius):
    # SolidCraft exposes a surface point even when it imports the cone as a spline.
    for face in topology.get('faces', []):
        if face.get('plane_normal') or face.get('cylinder') or not face.get('point'):
            continue
        relative = sub(face['point'], origin)
        along = dot(relative, axis)
        radius = start_radius + (end_radius - start_radius) * along / length
        if -.02 <= along <= length + .02 and abs(norm(sub(relative, scale(axis, along))) - radius) <= .01:
            return True
    return False


def head_volume(spec, geometry):
    points = geometry['points']
    length = norm(sub(points['head_top'], points['head_bottom']))
    lower, upper = spec.head_diameters
    return math.pi / 4 * length * ((lower**2 + lower*upper + upper**2)/3 - spec.head_id**2)


def mating_shells(spec, geometry, joints):
    points = geometry['points']
    bore = spec.bb_bore if spec.bb_bore is not None else spec.bb_od - 2 * geometry['study_proxies']['bb_default_wall']
    volumes = {
        'Head_tube_PROXY':head_volume(spec, geometry),
        'BB_shell_PROXY':math.pi / 4 * (spec.bb_od**2 - bore**2) * spec.bb_width,
    }
    if {'top_seat', 'down_bb_seat', 'seat_left_seat', 'seat_drive_seat'}.intersection(joints) and 'seat_tube' not in geometry.get('tubing', {}):
        start, bend, end = geometry['seat_path']
        lower, upper = sub(bend, start), sub(end, bend)
        length = norm(lower) + norm(upper)
        radius = geometry['seat_curve']['radius']
        if radius is not None:
            incoming, outgoing = unit(lower), unit(upper)
            turn = math.atan2(norm(cross(incoming, outgoing)), dot(incoming, outgoing))
            length += radius * (turn - 2 * math.tan(turn / 2))
        volumes['Bent_seat_tube_PROXY'] = math.pi * spec.seat_wall * (spec.seat_od - spec.seat_wall) * length
    return volumes


def stock_bounds(tube, cuts, custom_tube=None):
    """Full stock envelope and extremal planes that the finite cutters cannot reach."""
    start, end = tube['start'], tube['end']
    length = norm(sub(end, start))
    axis = unit(sub(end, start))
    radius = tube['stock']['od'] / 2
    start_intact = min(cut['source_axis_interval_mm'][0] for cut in cuts) > 1e-6
    end_intact = max(cut['source_axis_interval_mm'][1] for cut in cuts) < length - 1e-6
    if custom_tube is None:
        extents = [radius * math.sqrt(max(0, 1 - component**2)) for component in axis]
        bounds = {'min':[min(a, b) - r for a, b, r in zip(start, end, extents)],
                  'max':[max(a, b) + r for a, b, r in zip(start, end, extents)]}
    else:
        bounds = tubing_cad.section_envelope(custom_tube)
        stations = custom_tube['sections']
        intact = [station for station, keep in ((stations[0], start_intact), (stations[-1], end_intact)) if keep]
        for side in ('min', 'max'):
            if intact:
                end_bounds = tubing_cad.section_envelope({'sections':intact})[side]
                anchors = [abs(a-b) <= 1e-6 for a,b in zip(bounds[side], end_bounds)]
            else:
                anchors = [False] * 3
            bounds[side+'_anchored'] = anchors
        return bounds
    bounds.update(min_anchored=[], max_anchored=[])
    for component in axis:
        if abs(component) <= 1e-10:
            # No longitudinal variation on this axis. Either intact end
            # retains the full section extent.
            lo = hi = start_intact or end_intact
        else:
            lo, hi = (start_intact, end_intact) if component > 0 else (end_intact, start_intact)
        bounds['min_anchored'].append(lo)
        bounds['max_anchored'].append(hi)
    return bounds


def stock_bound_error(actual, bounds):
    errors = [0.]
    for side, sign in (('min', -1), ('max', 1)):
        for a, b, anchored in zip(actual[side], bounds[side], bounds[side+'_anchored']):
            errors.append(abs(a - b) if anchored else sign * (a - b))
    return max(errors)
