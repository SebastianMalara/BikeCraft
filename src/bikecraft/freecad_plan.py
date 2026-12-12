"""Resolve the geometry consumed by the direct FreeCAD backend."""
import math

from .diagnostics import PublicInputError
from . import native_runtime
from .geometry import cross, norm, sub, unit
from .rear_triangle import plate_holes
from .steering import rotation
from .tubing_cad import section_envelope


_FRAME_SCOPE = ('FreeCAD requires tubular chainstays without sleeves. '
                'Custom profiles require distinct stations and a separated planar sweep; '
                'sections the exact sweeps cannot describe are lofted through their resolved planes.')


def _round_profile(length, diameter, walls):
    radius = diameter / 2
    return [[0, radius], [length, radius]] + [
        [station, radius - wall] for station, wall in reversed(walls)
    ]


def _revolution(name, start, end, profile):
    return {'name': name, 'kind': 'revolution', 'start': start, 'end': end, 'profile': profile}


def _constant_tube(name, path, diameter, wall):
    if path['radius'] is not None:
        return {'name': name, 'kind': 'bent_tube', 'samples': path['samples'],
                'radius': path['radius'], 'diameter': diameter, 'wall': wall}
    start, end = path['points'][0], path['points'][-1]
    length = norm(sub(end, start))
    return _revolution(name, start, end, _round_profile(length, diameter, [(0, wall), (length, wall)]))


def _fitted_ends(document, tube, space):
    cuts, points = [], []
    volume = tube['volume_mm3']
    for end in ('start', 'end'):
        report = native_runtime.run('frame.miter', {'document': document, 'space': space,
            'joint': f"extra:{tube['id']}:{end}", 'measure_volume': True})
        overlap = report['solid_overlap']
        removed = overlap['volume_mm3']
        if report['status'] == 'incomplete' or removed <= 0 or overlap['refinement_delta_mm3'] > max(.2, removed * .001):
            raise ValueError(f"{tube['id']}: incomplete end cut")
        cuts.append(report['target'])
        volume -= removed
        points.extend(row[skin]['point_mm'] for row in report['samples'] for skin in ('outer', 'inner'))
    return {'kind': 'fitted_tube', 'cuts': cuts, 'volume_mm3': volume,
            'bbox_mm': [[op(axis) for axis in zip(*points)] for op in (min, max)]}


def _oval_major(sections, separation=0.):
    if all(section['width_mm'] - section['height_mm'] > separation for section in sections):
        return 'u'
    if all(section['height_mm'] - section['width_mm'] > separation for section in sections):
        return 'v'
    raise PublicInputError(_FRAME_SCOPE)


def _custom_fillet(name, tube):
    segments = tube['path']['segments']
    alternating = ['line', *(['arc', 'line'] * (len(segments) // 2))]
    if ([segment['kind'] for segment in segments] != alternating
            or tube['minimum_section_wall_exact_mm'] is None):
        raise PublicInputError(_FRAME_SCOPE)
    section = tube['stations'][0]['section']
    kind = section['kind']
    if kind == 'round' and section['width_mm'] == section['height_mm']:
        major = None
    elif kind == 'oval':
        # Keep a clear distinction between the ellipse's two geometric axes.
        major = _oval_major([section], separation=1e-6)
    else:
        raise PublicInputError(_FRAME_SCOPE)
    samples = {sample['s_mm']: sample for sample in tube['sections']}
    return {'name': name, 'kind': 'custom_fillet', 'major': major,
            'segments': [{**segment, 'station': samples[segment['s0_mm']]} for segment in segments],
            'volume_mm3': tube['volume_mm3']}


def _section_loft(name, tube):
    from .section_loft import plan_body
    try:
        return plan_body(name, tube, section_envelope(tube))
    except ValueError as exc:
        raise PublicInputError(f'{name}: {exc}') from exc


def _custom_tube(name, tube, stock):
    try:
        return _exact_custom_tube(name, tube, stock)
    except _NotExact:
        # Every other resolved profile (#166): rectangular and teardrop
        # sections, ovals whose major axis changes, tapers along bends.
        return _section_loft(name, tube)


class _NotExact(PublicInputError):
    """The exact revolution, sweep or elliptic loft does not describe this tube."""


def _exact_custom_tube(name, tube, stock):
    path, stations = tube['path'], tube['stations']
    trim = tube['trim_start_mm']
    if stock.get('centreline_stations'):
        # Stations placed along the tube itself (#181): an uncut stock as long as the tube.
        material_positions = [station['at'] * path['length_mm'] for station in stock['centreline_stations']]
    else:
        material_positions = [stock['stock_length_mm'] - station['s_mm'] if stock.get('reverse') else station['s_mm']
                              for station in stock['stations']]
    interior_count = sum(trim < position < trim + path['length_mm'] for position in material_positions)
    if tube['continuous_envelope']['status'] != 'separated' or len(stations) != 2 + interior_count:
        raise PublicInputError(_FRAME_SCOPE)
    if len(path['segments']) != 1:
        try:
            return _custom_fillet(name, tube)
        except PublicInputError as exc:
            raise _NotExact(str(exc)) from exc
    if path['segments'][0]['kind'] != 'line':
        raise _NotExact(_FRAME_SCOPE)
    kind = stations[0]['section']['kind']
    if kind == 'round':
        outer = [[station['s_mm'], station['section']['width_mm'] / 2] for station in stations]
        inner = [[s, radius - station['section']['wall_mm']] for (s, radius), station in zip(outer, stations)]
        segment = path['segments'][0]
        return _revolution(name, segment['start_mm'], segment['end_mm'], [*outer, *reversed(inner)])
    if kind == 'oval':
        sections = [station['section'] for station in stations]
        try:
            major = _oval_major(sections)
        except PublicInputError as exc:
            raise _NotExact(str(exc)) from exc
        bbox = section_envelope(tube)
        return {'name': name, 'kind': 'oval_loft', 'major': major, 'stations': stations,
                'volume_mm3': tube['volume_mm3'], 'bbox_mm': [bbox['min'], bbox['max']]}
    raise _NotExact(_FRAME_SCOPE)


def _add_study_tubes(plan, source_plan, names):
    for name in names:
        tube = source_plan['geometry']['tubes'][name]
        start, end = tube['start'], tube['end']
        length = norm(sub(end, start))
        plan['bodies'].append(_revolution(name, start, end,
            _round_profile(length, tube['stock']['od'], tube['profile'])))


def _tandem_freecad_plan(document):
    """Reuse the saved tandem's validated SolidCraft centrelines and sections."""
    from .tandem_document import load_tandem_document
    from .solidcraft import compile_tandem

    source, solved = load_tandem_document(document)
    frame = source.document.model_dump(mode='json')
    frame.pop('special_frame',None)
    solidcraft = compile_tandem(frame, source.configuration)
    if solidcraft['tandem'] != solved:
        raise ValueError('Tandem study changed between geometry resolutions.')
    plan = make_freecad_plan(frame, space="frame")
    # The tandem rear end is formed by the two nominal centre-plane stays.
    removed = {'chainstay_left', 'chainstay_drive', 'seatstay_left', 'seatstay_drive'}
    plan['bodies'] = [body for body in plan['bodies'] if body['name'] not in removed
                      and not body['name'].startswith('extra_')]
    # The tandem solver owns the paired mixte rail positions and continuations.
    # Reuse those axes rather than retaining make_freecad_plan(frame)'s rails.
    for tube in solidcraft['geometry'].get('extra_tubes', []):
        length = norm(sub(tube['end'], tube['start']))
        name = 'extra_tube_' + tube['id'].replace('-', '_')
        plan['bodies'].append(_revolution(name, tube['start'], tube['end'],
            _round_profile(length, tube['diameter_mm'], [(0,tube['wall_mm']),(length,tube['wall_mm'])])))
    _add_study_tubes(plan, solidcraft, [name for name in solidcraft['geometry']['tubes']
                                      if name.startswith('tandem_')])
    anchors = solved['frame_connectivity']['anchors_mm']
    plan['datums']['rear_axle']['origin_mm'] = anchors['rear_axle']
    plan['datums']['stoker_bb_axis'] = {**plan['datums']['bb_axis'], 'name': 'stoker_bb_axis',
                                         'origin_mm': anchors['stoker_bb']}
    stoker = solidcraft['geometry']['tubes']['tandem_stoker_bb']
    midpoint = [(a + b) / 2 for a, b in zip(stoker['start'], stoker['end'])]
    axis = sub(stoker['end'], stoker['start'])
    length = norm(axis)
    if (norm(sub(midpoint, anchors['stoker_bb'])) > 1e-7 or length <= 0
            or norm(sub([v / length for v in axis], plan['datums']['stoker_bb_axis']['z_axis'])) > 1e-7):
        raise ValueError('Tandem stoker bottom bracket axis differs from its resolved datum.')
    rear = source.rear_bb
    if rear is not None:
        plan['bodies'] = [body for body in plan['bodies'] if body['name'] != 'tandem_stoker_bb']
        stoker_axis = plan['datums']['stoker_bb_axis']['z_axis']
        centre = anchors['stoker_bb']
        start = [centre[i] - stoker_axis[i] * rear.width_mm / 2 for i in range(3)]
        end = [centre[i] + stoker_axis[i] * rear.width_mm / 2 for i in range(3)]
        plan['bodies'].append(_revolution(
            'tandem_stoker_bb_shell', start, end,
            [[0, rear.outer_diameter_mm / 2], [rear.width_mm, rear.outer_diameter_mm / 2],
             [rear.width_mm, rear.bore_diameter_mm / 2], [0, rear.bore_diameter_mm / 2]]))
        left = {'origin_mm': start, 'x_axis': plan['datums']['stoker_bb_axis']['x_axis'],
                'z_axis': stoker_axis, 'name': 'stoker_bb_interface_left'}
        drive = {'origin_mm': end, 'x_axis': plan['datums']['stoker_bb_axis']['x_axis'],
                 'z_axis': stoker_axis, 'name': 'stoker_bb_interface_drive'}
        plan['datums']['stoker_bb_interface_left'] = left
        plan['datums']['stoker_bb_interface_drive'] = drive
        plan['rear_bb_interface'] = {
            'centre_mm': centre, 'axis': stoker_axis,
            'width_mm': rear.width_mm,
            'outer_diameter_mm': rear.outer_diameter_mm,
            'bore_diameter_mm': rear.bore_diameter_mm,
            'interface_centres_mm': [start, end],
            'interface_separation_mm': rear.width_mm,
            'captain_to_stoker_mm': norm(centre),
        }
    aliases = {'Head_tube_PROXY': 'head_tube', 'BB_shell_PROXY': 'bb_shell',
               'Bent_seat_tube_PROXY': 'seat_tube'}
    solids = [aliases.get(c['params']['body_name'], c['params']['body_name'])
              for c in solidcraft['commands'] if c['command'].startswith('solid.')
              and 'body_name' in c['params']]
    if rear is not None:
        solids = [name for name in solids if name != 'tandem_stoker_bb'] + ['tandem_stoker_bb_shell']
    names = [body['name'] for body in plan['bodies']]
    if len(solids) != len(set(solids)) or len(names) != len(set(names)) or set(solids) != set(names):
        raise ValueError('FreeCAD tandem body inventory differs from the SolidCraft plan.')
    plan['profile'] = ('nominal-planar-tandem-rear-bb-v1' if rear is not None
                       else 'nominal-planar-tandem-v1')
    plan['limitations'] = solidcraft['limitations']
    if rear is not None:
        plan['limitations'] = plan['limitations'] + [
            'Rear bottom-bracket shell is explicit nominal geometry; its bore is a through-hole, not a bearing, thread or commercial fit.',
            'The two side interfaces are planar section references separated by the declared width; no fastener or load path is modeled.',
        ]
    return plan


def _bakfiets_freecad_plan(document):
    """Reuse the saved study's validated SolidCraft centrelines and sections."""
    from .bakfiets_document import BakfietsStudyDocument, load_bakfiets_document
    from .solidcraft import compile_bakfiets

    checked = BakfietsStudyDocument.model_validate(document)
    if checked.cad_profile not in ('nominal-long-john-v1', 'nominal-long-john-bucket-v1',
                                   'nominal-long-john-tie-v1'):
        raise PublicInputError('Unsupported FreeCAD long-john profile.')
    source, solved = load_bakfiets_document(document)
    frame = source.document.model_dump(mode='json')
    frame.pop('special_frame',None)
    solidcraft = compile_bakfiets(frame, source.configuration, source.handlebar_deg,
                                  source.bucket_wall_mm)
    if solidcraft['bakfiets'] != solved:
        raise ValueError('Long-john study changed between geometry resolutions.')
    plan = make_freecad_plan(frame, space="frame")
    roles = ('front_head', 'upper_boom', 'lower_boom', 'input_arm',
             'output_arm', 'tie_rod', 'fork_proxy')
    _add_study_tubes(plan, solidcraft, ('bakfiets_' + role for role in roles))
    bucket = solidcraft.get('bakfiets_bucket')
    if checked.cad_profile == 'nominal-long-john-bucket-v1':
        if bucket is None:
            raise ValueError('Cargo bucket profile has no resolved bucket body.')
        plan['bodies'].append({'name': 'bakfiets_bucket', 'kind': 'open_bucket',
                               'min_mm': bucket['min_mm'], 'max_mm': bucket['max_mm'],
                               'wall_mm': bucket['wall_mm']})
    elif bucket is not None:
        raise ValueError('Cargo bucket body appears outside the bucket profile.')
    if checked.cad_profile == 'nominal-long-john-tie-v1':
        interfaces = checked.tie_rod_interfaces
        if interfaces is None:
            raise ValueError('Tie-rod interface profile has no explicit parameters.')
        axis = unit(interfaces.pin_axis)
        seed = [1, 0, 0] if abs(axis[0]) < .9 else [0, 1, 0]
        x_axis = unit(sub(seed, [axis[i] * sum(axis[j] * seed[j] for j in range(3))
                                for i in range(3)]))
        width = interfaces.width_mm
        profile = [[0, interfaces.outer_diameter_mm / 2],
                   [width, interfaces.outer_diameter_mm / 2],
                   [width, interfaces.bore_diameter_mm / 2],
                   [0, interfaces.bore_diameter_mm / 2]]
        for role, center in (('input', solved['input_pin_mm']),
                             ('output', solved['pose']['fork_pin_mm'])):
            start = [center[i] - axis[i] * width / 2 for i in range(3)]
            end = [center[i] + axis[i] * width / 2 for i in range(3)]
            plan['bodies'].append(_revolution('bakfiets_tie_eye_' + role, start, end, profile))
            plan['datums']['tie_rod_' + role + '_center'] = {
                'origin_mm': list(center), 'x_axis': list(x_axis), 'z_axis': list(axis)}
        plan['tie_rod_interfaces'] = {
            'profile': 'annular_eye',
            'pin_axis': list(axis),
            'outer_diameter_mm': interfaces.outer_diameter_mm,
            'bore_diameter_mm': interfaces.bore_diameter_mm,
            'width_mm': width,
            'input_center_mm': list(solved['input_pin_mm']),
            'output_center_mm': list(solved['pose']['fork_pin_mm']),
            'centres_are_solver_values': True,
        }
    plan['profile'] = checked.cad_profile
    plan['limitations'] = solidcraft['limitations'] + [
        'Tie-rod eyes are simplified annular articulation references, not bearings, ball joints or a full steering-travel validation.'
    ] if checked.cad_profile == 'nominal-long-john-tie-v1' else solidcraft['limitations']
    return plan


def _beam_freecad_plan(document):
    """Reuse the validated beam member graph; no standard seat tube is modeled."""
    from .beam_study import load_beam_document

    study, beam = load_beam_document(document)
    frame = study.reference_assembly.frame.model_dump(mode='json')
    geometry = frame['geometry']
    datums = native_runtime.run('frame.interfaces', {'document': frame})['datums']
    head_bottom, head_top = beam['head_bottom_mm'], beam['head_top_mm']
    length = norm(sub(head_top, head_bottom))
    lower = geometry['head_od'] / 2
    upper = (geometry.get('head_upper_od') or geometry['head_od']) / 2
    bore = geometry['head_id'] / 2
    bb_bore = geometry['bb_bore'] if geometry['bb_bore'] is not None else geometry['bb_od'] - 4
    bodies = [
        _revolution('Head_tube_PROXY', head_bottom, head_top,
                    [[0, lower], [length, upper], [length, bore], [0, bore]]),
        {'name': 'BB_shell_PROXY', 'kind': 'bb_shell', 'width': geometry['bb_width'],
         'diameter': geometry['bb_od'], 'bore': bb_bore},
    ]
    for member in beam['members']:
        body = 'extra_tube_' + member['id'].replace('-', '_')
        bodies.append(_constant_tube(body, {'radius': None,
                                           'points': [member['start'], member['end']]},
                                     member['diameter_mm'], member['wall_mm']))
    rear = beam.get('rear_support')
    if rear:
        dropouts = rear['dropouts']
        if (dropouts['mode'] != 'fixed'
                or dropouts['slider_min_mm'] != dropouts['slider_max_mm']
                or dropouts['hub_seat_diameter_mm'] is not None):
            raise PublicInputError(
                'FreeCAD beam rear profile supports fixed dropout plates without a hub seat recess.')
        carrier = dropouts['carrier_origin_mm']
        for side, sign in (('left', 1), ('drive', -1)):
            bodies.append({
                'name': 'rear_dropout_' + side, 'kind': 'dropout_plate',
                'origin': [carrier[0], dropouts[side + '_reference_y_mm'], carrier[2]],
                'x_axis': [1, 0, 0], 'y_axis': [0, 0, -sign],
                'length': dropouts['plate_length_mm'],
                'height': dropouts['plate_height_mm'],
                'thickness': dropouts['plate_thickness_mm'],
                'hole_diameter': dropouts['axle_diameter_mm'],
            })
    # The FreeCAD profile covers frame members only. The rear axle remains the
    # abstract datum from the reference interfaces and is not modeled as a body.
    expected = set(beam['modeled_bodies']) - {'beam_rear_axle'}
    actual = {body['name'] for body in bodies}
    if expected != actual:
        raise ValueError('FreeCAD beam body inventory differs from the beam CAD plan.')
    return {'version': 1, 'units': 'mm',
            'label': geometry['name'],
            'profile': 'explicit-beam-graph-rear-v1' if rear else 'explicit-beam-graph-v1',
            'datums': datums, 'bodies': bodies,
            'limitations': beam['limitations']}


def _profiled_rear_stay(name, stay):
    """Loft a non-round or tapered stay through its resolved section (#166)."""
    from .section_loft import plan_body, profiled_stay_bounds
    if stay.get('dropout_flange'):
        raise PublicInputError('FreeCAD explicit rear stays require no dropout flange.')
    try:
        return plan_body(name, stay['section_profile']['loft'], profiled_stay_bounds(stay))
    except ValueError as exc:
        raise PublicInputError(f'{name}: {exc}') from exc


def _rear_bridge(name, bridge):
    """A round or oval bridge: a ruled straight or a revolved arc (#166)."""
    from .rear_triangle_cad import stay_bounds
    from .section_loft import plan_body
    if bridge.get('brake_hole'):
        raise PublicInputError('FreeCAD rear bridges with a brake hole or nut recess are not exported; '
                               'remove the drilling in a study copy.')
    a = bridge['diameter_mm']
    b = bridge.get('normal_diameter_mm', a)
    wall = bridge['wall_mm']
    section = {'kind': 'round' if a == b else 'oval', 'width_mm': a, 'height_mm': b, 'wall_mm': wall}
    ends = {key: segment[key] for segment in bridge['segments'] for key in ('s0_mm', 's1_mm')}
    planes = [{**plane, 'section': section} for plane in bridge['sections']
              if any(abs(plane['s_mm'] - value) < 1e-9 for value in ends.values())]
    volume = math.pi * (a * b / 4 - (a / 2 - wall) * (b / 2 - wall)) * bridge['length_mm']
    tube = {'path': {'segments': bridge['segments']}, 'sections': planes, 'stations': [],
            'volume_mm3': volume}
    return plan_body(name, tube, stay_bounds(bridge))


def _explicit_rear_stay(name, stay):
    """Sweep round stays along the exact tangent lines and circular bends."""
    if stay.get('section_profile'):
        return _profiled_rear_stay(name, stay)
    segments = stay['segments']
    if (stay.get('normal_diameter_mm', stay['diameter_mm']) != stay['diameter_mm']
            or stay.get('dropout_flange') or stay.get('brake_hole')):
        raise PublicInputError('FreeCAD explicit rear stays require a round section without flanges or brake holes.')
    if len(segments) == 1 and segments[0]['kind'] == 'line':
        segment = segments[0]
        return _constant_tube(name, {'radius': None,
                                     'points': [segment['start_mm'], segment['end_mm']]},
                              stay['diameter_mm'], stay['wall_mm'])
    kinds = [segment['kind'] for segment in segments]
    arcs = segments[1::2]
    if not arcs or kinds != ['line', *(['arc', 'line'] * len(arcs))]:
        raise PublicInputError('FreeCAD rear stays require alternating tangent lines and arcs.')
    for arc in arcs:
        if (not math.isfinite(arc.get('radius_mm', math.nan))
                or not math.isfinite(arc.get('angle_rad', math.nan))
                or arc['radius_mm'] <= 0 or not 0 < arc['angle_rad'] < math.pi):
            raise PublicInputError('FreeCAD rear arc requires a finite positive radius and an angle in (0, pi).')
    first = stay['sections'][0]
    station_section = {'kind': 'round', 'width_mm': stay['diameter_mm'],
                       'height_mm': stay['diameter_mm'], 'wall_mm': stay['wall_mm']}
    model_segments = []
    # The sampled rings need not contain an exact station for every bend.
    # Transport the seam of the round section along the analytic segments.
    u, v = first['axis_u'], first['axis_v']
    for segment in segments:
        start = segment['start_mm']
        if segment['kind'] == 'line':
            tangent = unit(sub(segment['end_mm'], start))
        else:
            tangent = unit(cross(segment['normal'], sub(start, segment['center_mm'])))
        station = {'s_mm': segment['s0_mm'], 'origin_mm': start, 'tangent': tangent,
                   'axis_u': u, 'axis_v': v, 'section': station_section}
        model_segments.append({**segment, 'station': station})
        if segment['kind'] == 'arc':
            rotate = rotation([0, 0, 0], segment['normal'], math.degrees(segment['angle_rad']))
            u, v = rotate(u), rotate(v)
    return {'name': name, 'kind': 'custom_fillet', 'major': None,
            'segments': model_segments,
            'volume_mm3': math.pi * stay['wall_mm'] * (stay['diameter_mm'] - stay['wall_mm']) * stay['length_mm']}


def _explicit_rear_bodies(rear, omitted=None):
    """Fixed plates and declared straight or line/arc/line stays."""
    dropouts = rear['dropouts']
    stays = rear['stays']
    fixed = (dropouts['mode'] == 'fixed' and dropouts['slider_min_mm'] == dropouts['slider_max_mm']
             and dropouts['hub_seat_diameter_mm'] is None)
    if ((not fixed and omitted is None)
            or set(stays) != {'chain_drive', 'chain_left', 'seat_drive', 'seat_left'}):
        raise PublicInputError('FreeCAD explicit rear triangle requires four stays and fixed dropout plates without flanges or hub seat recesses.')
    bodies = []
    for role, stay in sorted(stays.items()):
        bodies.append(_explicit_rear_stay('rear_' + role, stay))
    for role, bridge in sorted((rear.get('bridges') or {}).items()):
        bodies.append(_rear_bridge('rear_' + role, bridge))
    if fixed:
        bodies.extend(_dropout_plates(dropouts))
    else:
        omitted.append('sliding_dropouts' if dropouts['mode'] == 'slider' else 'dropout_plates')
    if plate := rear.get('kickstand_plate'):
        bodies.append(kickstand_plate_body(plate))
    return bodies


def _dropout_plates(dropouts):
    bodies = []
    carrier = dropouts['carrier_origin_mm']
    for side, sign in (('left', 1), ('drive', -1)):
        origin = [carrier[0], dropouts[side + '_reference_y_mm'], carrier[2]]
        x_axis = dropouts.get('plate_x_axis', [1,0,0])
        y_axis = [-sign*v for v in dropouts.get('plate_z_axis', [0,0,1])]
        holes = plate_holes(dropouts, side)
        if len(holes) > 1:
            # The shared plate profile (#239): local y is the plate z axis times -sign.
            bodies.append({
                'name': 'rear_dropout_' + side, 'kind': 'mounting_plate',
                'origin_mm': origin, 'x_axis': x_axis, 'y_axis': y_axis,
                'normal_axis': cross(x_axis, y_axis),
                'length_mm': dropouts['plate_length_mm'], 'height_mm': dropouts['plate_height_mm'],
                'thickness_mm': dropouts['plate_thickness_mm'],
                'holes': [{'x_mm': h['x_mm'], 'y_mm': -sign*h['z_mm'], 'diameter_mm': h['diameter_mm']}
                          for h in holes],
            })
            continue
        bodies.append({
            'name': 'rear_dropout_' + side, 'kind': 'dropout_plate',
            'origin': origin, 'x_axis': x_axis, 'y_axis': y_axis,
            'length': dropouts['plate_length_mm'], 'height': dropouts['plate_height_mm'],
            'thickness': dropouts['plate_thickness_mm'],
            'hole_diameter': dropouts['axle_diameter_mm'],
        })
    return bodies


def kickstand_plate_body(plate):
    """The kickstand plate (#246): mid-plane on the stay centrelines, extruded along its normal."""
    normal = plate['normal']
    return {
        'name': 'rear_kickstand_plate', 'kind': 'mounting_plate',
        'origin_mm': [c - n * plate['thickness_mm'] / 2 for c, n in zip(plate['center_mm'], normal)],
        'x_axis': plate['x_axis'], 'y_axis': plate['y_axis'], 'normal_axis': normal,
        'length_mm': plate['length_mm'], 'height_mm': plate['width_mm'],
        'thickness_mm': plate['thickness_mm'],
        'holes': [{'x_mm': h['x_mm'], 'y_mm': h['y_mm'], 'diameter_mm': h['diameter_mm']}
                  for h in plate['holes']],
    }


def _graph_freecad_plan(document):
    """Export only the members resolved by the Rust general-graph contract."""
    report = native_runtime.run('project.connectivity', {
        'kind': 'graph', 'document': document})['graph']
    bodies = [
        _constant_tube(member['id'], {'radius': None,
                                      'points': [member['start_mm'], member['end_mm']]},
                       member['diameter_mm'], member['wall_mm'])
        for member in report['members']
    ]
    names = {body['name'] for body in bodies}
    if names != {member['id'] for member in report['members']}:
        raise ValueError('FreeCAD general graph body inventory differs from the declared members.')
    return {
        'version': 1, 'units': 'mm', 'label': document.get('name'),
        'profile': 'explicit-general-graph-v1',
        'datums': {datum['id']: {'origin_mm': datum['origin_mm'],
                                 'x_axis': list(unit(datum['x_axis'])),
                                 'z_axis': list(unit(datum['z_axis']))}
                   for datum in report['datums']},
        'bodies': bodies,
        'joints': report['declared_joints'],
        'limitations': [
            'General graph study: only declared circular straight members are modeled.',
            'Datums and joints are references; members are separate bodies.',
            'A coaxial_butt joint has matching annular faces but no weld, fusion, pressure, fabrication or strength model.',
        ],
    }


def _power_unit_freecad_plan(document):
    """Export an explicit mounting plate at the resolved motor mount pairs."""
    from .power_unit_document import load_power_unit_document

    source, result = load_power_unit_document(document)
    support = source.mounting_support
    if support is None:
        raise PublicInputError('Power-unit FreeCAD export requires explicit mounting_support parameters.')
    mounting = result['mounting']
    if mounting['status'] != 'aligned' or len(mounting['pairs']) != 2:
        raise PublicInputError('Power-unit mounting interface requires exactly two aligned pairs.')
    tolerance = mounting['tolerance_mm']
    points = []
    for pair in mounting['pairs']:
        if not pair['within_tolerance']:
            raise PublicInputError('Power-unit mounting pair is outside the declared tolerance.')
        if norm(sub(pair['frame_mm'], pair['unit_mm'])) > tolerance + 1e-9:
            raise PublicInputError('Power-unit mounting references do not coincide within tolerance.')
        points.append(pair['frame_mm'])
    axis = unit(support.hole_axis)
    projections = [sum(point[i] * axis[i] for i in range(3)) for point in points]
    if max(projections) - min(projections) > tolerance + 1e-9:
        raise PublicInputError('Power-unit mounting holes are not coplanar on the declared hole axis.')
    centre = [sum(point[i] for point in points) / 2 for i in range(3)]
    seed = [1, 0, 0] if abs(axis[0]) < .9 else [0, 0, 1]
    projection = sum(axis[i] * seed[i] for i in range(3))
    x_axis = unit(sub(seed, [axis[i] * projection for i in range(3)]))
    y_axis = cross(x_axis, axis)
    holes = []
    for index, point in enumerate(points, 1):
        local = [sum((point[i] - centre[i]) * vector[i] for i in range(3))
                 for vector in (x_axis, y_axis)]
        radius = support.hole_diameter_mm / 2
        if (abs(local[0]) + radius > support.plate_length_mm / 2 + 1e-9
                or abs(local[1]) + radius > support.plate_height_mm / 2 + 1e-9):
            raise PublicInputError(f'Mounting hole {index} does not fit inside the declared plate.')
        holes.append({'x_mm': local[0], 'y_mm': local[1],
                      'diameter_mm': support.hole_diameter_mm})
    if len(holes) == 2:
        projected = math.dist([holes[0]['x_mm'], holes[0]['y_mm']],
                              [holes[1]['x_mm'], holes[1]['y_mm']])
        if projected <= support.hole_diameter_mm:
            raise PublicInputError('Mounting holes touch or overlap on the plate plane.')
    body = {'name': 'power_unit_mount_plate', 'kind': 'mounting_plate',
            'origin_mm': centre, 'x_axis': x_axis, 'y_axis': y_axis,
            'normal_axis': axis, 'length_mm': support.plate_length_mm,
            'height_mm': support.plate_height_mm,
            'thickness_mm': support.plate_thickness_mm, 'holes': holes}
    datums = {
        'mounting_plane': {'origin_mm': centre, 'x_axis': x_axis, 'z_axis': axis},
        'mounting_hole_1': {'origin_mm': points[0], 'x_axis': x_axis, 'z_axis': axis},
        'mounting_hole_2': {'origin_mm': points[1], 'x_axis': x_axis, 'z_axis': axis},
    }
    crank = result.get('crank_axis')
    if crank:
        crank_axis = unit(crank['axis'])
        seed = [1, 0, 0] if abs(crank_axis[0]) < .9 else [0, 0, 1]
        projection = sum(crank_axis[i] * seed[i] for i in range(3))
        datums['crank_axis'] = {
            'origin_mm': list(crank['origin_mm']),
            'x_axis': unit(sub(seed, [crank_axis[i] * projection for i in range(3)])),
            'z_axis': crank_axis,
        }
    return {
        'version': 1, 'units': 'mm', 'label': 'Power-unit mounting interface',
        'profile': 'power-unit-mount-plate-v1', 'datums': datums, 'bodies': [body],
        'mounting_interface': {
            'tolerance_mm': tolerance,
            'hole_axis': axis,
            'hole_centres_mm': points,
            'centre_distance_mm': norm(sub(points[1], points[0])),
            'plate_length_mm': support.plate_length_mm,
            'plate_height_mm': support.plate_height_mm,
            'plate_thickness_mm': support.plate_thickness_mm,
            'hole_diameter_mm': support.hole_diameter_mm,
        },
        'limitations': [
            'Simplified mounting plate at the solver mount pairs; no motor housing, fastener, thread, weld, resistance or fabrication is modeled.',
            'Hole positions and spacing are derived from the declared mount pairs, not vendor dimensions.',
        ],
    }


def _seatless_frame_freecad_plan(document):
    """Conservative profile for declared material members of a seatless frame."""
    if not isinstance(document, dict) or document.get('kind') == 'assembly':
        raise PublicInputError('Seat-tube-less FreeCAD profile requires a frame document, not an assembly.')
    normalized = native_runtime.run('document.normalize', {'document': document})['document']
    geometry = normalized.get('geometry')
    topology = geometry.get('topology') if isinstance(geometry, dict) else None
    if not isinstance(topology, dict) or topology.get('omit_seat_tube') is not True:
        raise PublicInputError('Seat-tube-less FreeCAD profile requires omit_seat_tube.')
    resolved = native_runtime.run('frame.connectivity_geometry', {'document': normalized})
    rear = resolved.get('rear_triangle')
    points = resolved['points']
    if norm(points['bb']) > 1e-9:
        raise PublicInputError('Seat-tube-less FreeCAD profile requires the bottom bracket at the origin.')
    head_bottom, head_top = points['head_bottom'], points['head_top']
    head_length = norm(sub(head_top, head_bottom))
    lower = geometry['head_od'] / 2
    upper = (geometry.get('head_upper_od') or geometry['head_od']) / 2
    bore = geometry['head_id'] / 2
    bodies = [
        _revolution('head_tube', head_bottom, head_top,
                    [[0, lower], [head_length, upper], [head_length, bore], [0, bore]]),
        {'name': 'bb_shell', 'kind': 'bb_shell', 'width': geometry['bb_width'],
         'diameter': geometry['bb_od'],
         'bore': geometry.get('bb_bore') or geometry['bb_od'] - 4},
    ]
    tube = resolved['tubes']['down_tube']
    if ((resolved.get('tubing') or {}).get('down_tube')
            or ((geometry.get('tube_overrides') or {}).get('down_tube'))):
        raise PublicInputError('Seat-tube-less FreeCAD profile supports only a straight round down_tube.')
    bodies.append(_revolution('down_tube', tube['start'], tube['end'],
                              _round_profile(tube['length'], tube['stock']['od'], tube['profile'])))
    for tube in resolved.get('extra_tubes', []):
        bodies.append(_constant_tube('extra_' + tube['id'].replace('-', '_'),
                                     {'radius': None, 'points': [tube['start'], tube['end']]},
                                     tube['diameter_mm'], tube['wall_mm']))
    if rear:
        # Only a rear triangle the document declares: the same stay and plate
        # bodies as the ordinary explicit-rear path, never a proxy.
        bodies.extend(_explicit_rear_bodies(rear))
    head_axis = unit(sub(head_top, head_bottom))
    seed = [1, 0, 0] if abs(head_axis[0]) < .9 else [0, 0, 1]
    projection = sum(head_axis[i] * seed[i] for i in range(3))
    head_x = unit(sub(seed, [head_axis[i] * projection for i in range(3)]))
    datums = {
        'bb_axis': {'origin_mm': points['bb'], 'x_axis': [1, 0, 0], 'z_axis': [0, 1, 0]},
        'head_bottom': {'origin_mm': head_bottom, 'x_axis': head_x, 'z_axis': head_axis},
        'head_top': {'origin_mm': head_top, 'x_axis': head_x, 'z_axis': head_axis},
        'rear_axle': {'origin_mm': points['rear_axle'], 'x_axis': [1, 0, 0], 'z_axis': [0, 0, 1]},
        'seat_top': {'origin_mm': points['seat_top'], 'x_axis': [1, 0, 0], 'z_axis': [0, 0, 1]},
    }
    return {
        'version': 1, 'units': 'mm', 'label': geometry['name'],
        'profile': 'seat-tube-less-frame-explicit-rear-v1' if rear else 'seat-tube-less-frame-members-v1',
        'datums': datums, 'bodies': bodies,
        'limitations': [
            'Seat-tube-less frame profile exports only material members that the connectivity policy resolves.',
            'Seat tube, simplified rear-stay proxies and abstract axle are not exported; no proxy seat tube is created.',
            *(['The declared rear triangle is exported as declared: seat stays start at offsets from the abstract seat_top datum and have no material host, so no joint to a seat tube or to the other members is modeled.']
              if rear else ['No rear triangle is exported because the document declares none.']),
            'No fit, preview, workshop, miter, strength, weld or fabrication operation is covered by this profile.',
        ],
    }


def make_freecad_plan(document, *, space="ground"):
    """Build a conservative body inventory from BikeCraft's resolved document."""
    if isinstance(document,dict) and document.get('special_frame'):
        raise PublicInputError('Use the applied special frame family study CAD exporter')

    if isinstance(document, dict) and document.get('kind') == 'tandem':
        return _tandem_freecad_plan(document)
    if isinstance(document, dict) and document.get('kind') == 'bakfiets':
        return _bakfiets_freecad_plan(document)
    if isinstance(document, dict) and document.get('kind') == 'beam':
        return _beam_freecad_plan(document)
    if isinstance(document, dict) and document.get('kind') == 'graph':
        return _graph_freecad_plan(document)
    if isinstance(document, dict) and document.get('kind') == 'power_unit':
        return _power_unit_freecad_plan(document)
    if (isinstance(document, dict)
            and isinstance(document.get('geometry'), dict)
            and isinstance(document['geometry'].get('topology'), dict)
            and document['geometry']['topology'].get('omit_seat_tube') is True):
        return _seatless_frame_freecad_plan(document)
    normalized = native_runtime.run('document.normalize', {'document': document})['document']
    assembly = normalized if 'assembly_version' in normalized else None
    frame = assembly['frame'] if assembly else normalized
    if frame['geometry'].get('front_cargo'):
        raise PublicInputError('Front cargo CAD requires modeled steering linkage pivots')
    if assembly and any(assembly.get(key) for key in (
        'seating', 'drivetrain', 'brakes', 'accessories', 'fenders', 'pump', 'rack', 'cables', 'cargo',
    )):
        raise PublicInputError('FreeCAD currently supports frame, wheel and front-end geometry. Remove other attached geometry in a study copy.')
    solved_assembly = native_runtime.run('assembly.solve', {'document': assembly, 'space':space}) if assembly else None
    geometry = native_runtime.preview(assembly)['effective_geometry'] if assembly else frame['geometry']
    if geometry['chainstay_layout'] != 'tubular' and not geometry.get('rear_triangle'):
        raise PublicInputError('FreeCAD requires tubular chainstays or an explicit rear triangle.')
    omitted = []
    resolved = solved_assembly['geometry'] if assembly else native_runtime.run('frame.solve', {'document': frame, 'space':space})
    points, proxies = resolved['points'], resolved['study_proxies']
    datums = native_runtime.run('frame.interfaces', {'document': {**frame, 'geometry': geometry}, 'space':space})['datums']
    custom = resolved.get('tubing') or {}
    bodies = [
        _revolution(name, tube['start'], tube['end'],
                    _round_profile(tube['length'], tube['stock']['od'], tube['profile']))
        for name, tube in resolved['tubes'].items() if name not in custom
    ]
    bodies.extend(_custom_tube(name, tube, geometry['tube_overrides'][name]) for name, tube in custom.items())
    for tube in resolved.get('extra_tubes', []):
        path = {'radius': None, 'points': [tube['start'], tube['end']]}
        body = _constant_tube('extra_' + tube['id'], path, tube['diameter_mm'], tube['wall_mm'])
        if tube.get('material'):
            body.update(_fitted_ends(document, tube, space))
        bodies.append(body)
    head_length = geometry['head_length']
    lower_radius = geometry['head_od'] / 2
    upper_radius = (geometry.get('head_upper_od') or geometry['head_od']) / 2
    head_bore = geometry['head_id'] / 2
    bodies.extend([
        _revolution('head_tube', points['head_bottom'], points['head_top'],
                    [[0, lower_radius], [head_length, upper_radius], [head_length, head_bore], [0, head_bore]]),
        {'name': 'bb_shell', 'kind': 'bb_shell', 'width': geometry['bb_width'],
         'diameter': geometry['bb_od'], 'bore': geometry['bb_bore'] or geometry['bb_od'] - 2 * proxies['bb_default_wall']},
    ])
    if 'seat_tube' not in custom:
        bodies.append(_constant_tube('seat_tube', resolved['seat_curve'], geometry['seat_od'], geometry['seat_wall']))
    if resolved.get('rear_triangle'):
        bodies.extend(_explicit_rear_bodies(resolved['rear_triangle'], omitted))
    else:
        for side, path in resolved['chainstay_paths'].items():
            chainstay, seatstay = proxies['chainstay'], proxies['seatstays'][side]
            bodies.append(_constant_tube('chainstay_' + side.lower(), path, chainstay['od'], chainstay['wall']))
            seat_path = {'radius': None, 'points': [seatstay['start'], seatstay['end']]}
            bodies.append(_constant_tube('seatstay_' + side.lower(), seat_path, seatstay['od'], seatstay['wall']))
    omitted.extend(key for key in ('seat_sleeve', 'seat_sleeve_lower') if geometry.get(key))
    profile_name = 'frame'
    if solved_assembly:
        profile_name = 'frame_and_wheels'
        for side, wheel in solved_assembly['wheels'].items():
            for role, profile in wheel['profiles'].items():
                bodies.append({'name': f'{side}_wheel_{role}', 'kind': 'revolution',
                               'start': wheel['center_mm'], 'axis': wheel['axis'], 'profile': profile})
        front_end = solved_assembly.get('front_end')
        if front_end:
            profile_name = 'frame_wheels_and_front_end'
            for primitive in front_end['primitives']:
                if primitive['kind'] != 'cylinder':
                    raise PublicInputError('FreeCAD does not support this front-end primitive.')
                start, end = primitive['start_mm'], primitive['end_mm']
                radius = primitive['diameter_mm'] / 2
                length = norm(sub(end, start))
                bodies.append(_revolution('front_end_' + primitive['id'], start, end,
                                          [[0, 0], [0, radius], [length, radius], [length, 0]]))
    return {'version': 1, 'units': 'mm', 'label': geometry['name'],
            'profile': profile_name, 'datums': datums, 'bodies': bodies,
            **({'omitted': omitted} if omitted else {})}
