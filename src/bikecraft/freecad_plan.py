"""Resolve the geometry consumed by the direct FreeCAD backend."""
from . import native_runtime
from .geometry import norm, sub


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


def make_freecad_plan(document):
    """Build a conservative body inventory from BikeCraft's resolved document."""
    normalized = native_runtime.run('document.normalize', {'document': document})['document']
    assembly = normalized if 'assembly_version' in normalized else None
    frame = assembly['frame'] if assembly else normalized
    if assembly and any(assembly.get(key) for key in (
        'seating', 'drivetrain', 'brakes', 'accessories', 'fenders', 'pump', 'rack', 'cables', 'cargo',
    )):
        raise ValueError('FreeCAD currently supports frame, wheel and front-end geometry. Remove other attached geometry in a study copy.')
    solved_assembly = native_runtime.run('assembly.solve', {'document': assembly}) if assembly else None
    geometry = native_runtime.preview(assembly)['effective_geometry'] if assembly else frame['geometry']
    if (geometry['chainstay_layout'] != 'tubular' or
            any(geometry.get(key) for key in ('tube_overrides', 'rear_triangle', 'seat_sleeve', 'seat_sleeve_lower'))):
        raise ValueError('FreeCAD requires tubular chainstays and the standard frame tube profiles, without sleeves or a custom rear triangle.')
    resolved = solved_assembly['geometry'] if assembly else native_runtime.run('frame.solve', {'document': frame})
    points, proxies = resolved['points'], resolved['study_proxies']
    datums = native_runtime.run('frame.interfaces', {'document': {**frame, 'geometry': geometry}})['datums']
    bodies = [
        _revolution(name, tube['start'], tube['end'],
                    _round_profile(tube['length'], tube['stock']['od'], tube['profile']))
        for name, tube in resolved['tubes'].items()
    ]
    for tube in resolved.get('extra_tubes', []):
        path = {'radius': None, 'points': [tube['start'], tube['end']]}
        bodies.append(_constant_tube('extra_' + tube['id'], path, tube['diameter_mm'], tube['wall_mm']))
    head_length = geometry['head_length']
    lower_radius = geometry['head_od'] / 2
    upper_radius = (geometry.get('head_upper_od') or geometry['head_od']) / 2
    head_bore = geometry['head_id'] / 2
    bodies.extend([
        _revolution('head_tube', points['head_bottom'], points['head_top'],
                    [[0, lower_radius], [head_length, upper_radius], [head_length, head_bore], [0, head_bore]]),
        {'name': 'bb_shell', 'kind': 'bb_shell', 'width': geometry['bb_width'],
         'diameter': geometry['bb_od'], 'bore': geometry['bb_bore'] or geometry['bb_od'] - 2 * proxies['bb_default_wall']},
        _constant_tube('seat_tube', resolved['seat_curve'], geometry['seat_od'], geometry['seat_wall']),
    ])
    for side, path in resolved['chainstay_paths'].items():
        chainstay, seatstay = proxies['chainstay'], proxies['seatstays'][side]
        bodies.append(_constant_tube('chainstay_' + side.lower(), path, chainstay['od'], chainstay['wall']))
        seat_path = {'radius': None, 'points': [seatstay['start'], seatstay['end']]}
        bodies.append(_constant_tube('seatstay_' + side.lower(), seat_path, seatstay['od'], seatstay['wall']))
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
                    raise ValueError('FreeCAD does not support this front-end primitive.')
                start, end = primitive['start_mm'], primitive['end_mm']
                radius = primitive['diameter_mm'] / 2
                length = norm(sub(end, start))
                bodies.append(_revolution('front_end_' + primitive['id'], start, end,
                                          [[0, 0], [0, radius], [length, radius], [length, 0]]))
    return {'version': 1, 'units': 'mm', 'label': geometry['name'],
            'profile': profile_name, 'datums': datums, 'bodies': bodies}
