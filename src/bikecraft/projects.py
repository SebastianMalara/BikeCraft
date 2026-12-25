"""New-project starting points and geometry control conversions.

The effective top tube is measured horizontally at head-top height to the
extension of the BB-to-seat-top chord, consistent with the document convention.
"""
import math
import json
from importlib.resources import files
from copy import deepcopy

from .geometry import solve, top_seat_joint
from .models import FrameSpec
from .specifications import FieldEvidence, SpecDocument, from_geometry


_PRESETS = {
    'blank': ('Vuoto / personalizzato', 'Un punto di partenza neutro per un telaio personalizzato.',
              dict(reach=390, stack=580, head_angle=71, head_length=147.7,
                   seat_angle=73, seat_length=480, chainstay=430, bb_drop=70,
                   fork_length=400, fork_offset=50, front_tire_height=35,
                   rear_tire_height=35, rear_tire_width=35)),
    'road': ('Strada', 'Geometria indicativa da strada con forcella rigida.',
             dict(reach=385, stack=555, head_angle=73, head_length=141.7,
                  seat_angle=73.5, seat_length=500, chainstay=410, bb_drop=70,
                  fork_length=370, fork_offset=45, front_tire_height=28,
                  rear_tire_height=28, rear_tire_width=28)),
    'gravel': ('Gravel', 'Geometria indicativa per percorsi misti e pneumatici più larghi.',
               dict(reach=395, stack=590, head_angle=71, head_length=153.0, seat_stay_drop=75,
                    seat_angle=73, seat_length=490, chainstay=435, bb_drop=75,
                    fork_length=400, fork_offset=50, front_tire_height=42,
                    rear_tire_height=42, rear_tire_width=42)),
    'rigid_mtb': ('MTB rigida', 'Geometria indicativa da mountain bike con forcella rigida.',
                  dict(reach=440, stack=620, head_angle=68, head_length=144.8,
                       seat_angle=74, seat_length=450, chainstay=445, bb_drop=60,
                       fork_length=470, fork_offset=50, front_tire_height=60,
                       rear_tire_height=60, rear_tire_width=60, rear_old=148,
                       bb_width=73)),
}


_MINIVELO = json.loads(files('bikecraft').joinpath('data/minivelo_presets.json').read_text())
for _wheel in (406, 451):
    _id = f'minivelo_{_wheel}'
    _PRESETS[_id] = (f'Minivelo {_wheel}', f'Minivelo rigido {_wheel} con geometria e luce pedali dedicate.', _MINIVELO['presets'][_id])

_METAL = json.loads(files('bikecraft').joinpath('data/metal_starters.json').read_text())
_METAL_STARTERS = {size['id']: (family, size)
                   for family in _METAL['families'] for size in family['sizes']}


STARTER_LANGUAGES = ('it', 'en', 'de', 'fr', 'es', 'pt')
# The title given to a project the user has not named, in the interface
# language. Mirrors `starter_title` in crates/bikecraft-core/src/projects.rs.
_STARTER_TITLES = {
    'blank': ('Vuoto / personalizzato', 'Blank / custom', 'Leer / individuell', 'Vierge / personnalisé',
              'En blanco / personalizado', 'Em branco / personalizado'),
    'road': ('Strada', 'Road', 'Rennrad', 'Route', 'Carretera', 'Estrada'),
    'gravel': ('Gravel',) * 6,
    'rigid_mtb': ('MTB rigida', 'Rigid MTB', 'Starrgabel-MTB', 'VTT rigide', 'MTB rígida', 'BTT rígida'),
    'minivelo_406': ('Minivelo 406',) * 6,
    'minivelo_451': ('Minivelo 451',) * 6,
}


def starter_title(preset, language='en'):
    if language not in STARTER_LANGUAGES:
        raise ValueError('Language must be it, en, de, fr, es or pt')
    if preset in _METAL_STARTERS:
        return _METAL_STARTERS[preset][1]['label']
    if preset not in _STARTER_TITLES:
        raise ValueError(f'Unknown project preset: {preset}')
    return _STARTER_TITLES[preset][STARTER_LANGUAGES.index(language)]


def list_project_presets():
    for preset in ('minivelo_406', 'minivelo_451'):
        create_project(preset)
    return [
        {'id': key, 'label': label, 'description': description}
        for key, (label, description, _) in _PRESETS.items()
    ] + [
        {'id': key, 'label': size['label'], 'description': family['description'],
         'purpose': family['purpose'], 'archetype': family['id'],
         'archetype_label': family['label'], 'size': size['size']}
        for key, (family, size) in _METAL_STARTERS.items()
    ]


def create_project(preset='blank', name=None, language=None) -> SpecDocument:
    if not isinstance(preset, str) or (preset not in _PRESETS and preset not in _METAL_STARTERS):
        raise ValueError(f'Unknown project preset: {preset}')
    metal = _METAL_STARTERS.get(preset)
    if metal:
        family, size = metal
        dimensions = {**family['geometry'], **size['geometry']}
    else:
        _, _, dimensions = _PRESETS[preset]
        dimensions = {**dimensions, 'top_tube': {'code': 'nominal/28.6x0.9x650'}}
    label = starter_title(preset, 'en' if language is None else language)
    if name is not None and (not isinstance(name, str) or not name.strip()):
        raise ValueError('Project name must be nonblank text')
    geometry = FrameSpec.model_validate({**dimensions, 'name': name.strip() if name is not None else label,
                                         'source_id': preset if metal else 'user-project', 'chainstay_layout': 'tubular',
                                         'seat_bend_offset': 0})
    # These are starting assumptions, including fields filled by model defaults.
    evidence = {field: FieldEvidence(basis='assumed', note='Illustrative starting value; not a measured dimension.')
                for field in FrameSpec.model_fields if field not in {'seat_joint_inset', 'seat_sleeve', 'seat_sleeve_lower', 'seat_slot', 'gussets', 'topology', 'longtail', 'front_cargo', 'tandem_variant', 'joining', 'bb_standard', 'parts_used', 'member_materials'}}
    if not geometry.seat_stay_drop:
        evidence.pop('seat_stay_drop', None)
    evidence['name'] = FieldEvidence(basis='declared' if name is not None else 'assumed')
    evidence['source_id'] = FieldEvidence(basis='declared', note='Created as a new project.')
    if metal:
        evidence['seat_joint_inset'] = FieldEvidence(basis='assumed')
        for field, entry in evidence.items():
            if field == 'name':
                continue
            entry.reference = _METAL['reference']
            if field in ('fork_length', 'fork_offset'):
                entry.note = family['fork_note']
            elif field == 'source_id':
                entry.note = family['description']
            else:
                entry.note = _METAL['evidence'].get(
                    field, 'Nominal study dimension using the default editable frame construction.')
    solve(geometry)
    document = from_geometry(geometry, evidence=evidence)
    if preset.startswith('minivelo_'):
        from . import native_runtime
        report = native_runtime.run('project.crank_sweep', {'document': document.model_dump(mode='json'),
            'min_clearance_mm': _MINIVELO['minimum_clearance_mm']})
        if not report['passes_minimum']:
            raise ValueError('Minivelo default fails crank and pedal ground clearance')
    return document


# Fork and wheel dimensions, and how the joints are made, can change while the frame itself is locked.
_FRAME_FIELDS = set(FrameSpec.model_fields) - {
    'name', 'source_id', 'fork_length', 'fork_offset', 'lower_headset_stack',
    'front_bsd', 'front_tire_height', 'rear_bsd', 'rear_tire_height', 'rear_tire_width', 'joining',
    'parts_used', 'member_materials',
}


def _axle(spec):
    h = math.radians(spec.head_angle)
    axial = spec.head_length + spec.lower_headset_stack + math.sqrt(spec.fork_length**2 - spec.fork_offset**2)
    return (spec.reach + axial*math.cos(h) + spec.fork_offset*math.sin(h),
            spec.stack - axial*math.sin(h) + spec.fork_offset*math.cos(h))


def _bb_height(spec):
    x, z = _axle(spec)
    rear_x = -math.sqrt(spec.chainstay**2 - spec.bb_drop**2)
    rf = spec.front_bsd/2 + spec.front_tire_height
    rr = spec.rear_bsd/2 + spec.rear_tire_height
    dx, dz = x - rear_x, z - spec.bb_drop
    theta = math.asin((rf - rr)/math.hypot(dx, dz)) - math.atan2(dz, dx)
    return rr - (rear_x*math.sin(theta) + spec.bb_drop*math.cos(theta))


def geometry_controls(document: SpecDocument, crank_length=None):
    """Front center is frame-horizontal; BB height is measured from the ground."""
    spec = document.geometry
    from .rear_gap import measure
    gap = measure(spec)
    sa, ha = math.radians(spec.seat_angle), math.radians(spec.head_angle)
    sx, _, sz = top_seat_joint(spec)
    jx = spec.reach + spec.top_joint_inset*math.cos(ha)
    jz = spec.stack - spec.top_joint_inset*math.sin(ha)
    height = _bb_height(spec)
    rear = math.sqrt(spec.chainstay**2-spec.bb_drop**2)
    upper_z = spec.seat_length * math.sin(sa)
    k = 1/math.tan(sa) + spec.seat_bend_offset/(upper_z-spec.seat_bend_height)
    axle_seat = (rear-spec.seat_length*math.cos(sa)+(upper_z-spec.bb_drop)*k)/math.hypot(1,k)-spec.seat_od/2
    return {'reach': spec.reach, 'stack': spec.stack,
            'effective_top_tube': spec.reach + spec.stack / math.tan(sa),
            'top_tube_angle': math.degrees(math.atan2(jz-sz, jx-sx)),
            'front_center': _axle(spec)[0], 'head_length': spec.head_length,
            'chainstay': spec.chainstay,
            'rear_horizontal': rear,
            'rear_axle_to_seat_tube': axle_seat if axle_seat > 0 and 'seat_tube' not in spec.tube_overrides else None,
            'bb_drop': spec.bb_drop, 'bb_height': height,
            **({'pedal_axle_height': height-crank_length} if crank_length is not None else {}),
            'rear_wheel_gap': gap['rear_wheel_gap_mm'], 'rear_wheel_gap_detail': gap}


def _inverse_bb_height(data, target, rear_horizontal):
    """Invert the grounded wheel geometry, retaining exactly one valid solution.

    The front contact constrains pitch to at most two angles. For each angle,
    intersect the rear contact height with either the chainstay circle or the
    fixed frame-horizontal rear distance. Check the forward solver's pitch
    branch and FrameSpec bounds before accepting a candidate.
    """
    from types import SimpleNamespace
    try:
        spec = SimpleNamespace(**data)
        x, z = _axle(spec)
        front_radius = spec.front_bsd/2 + spec.front_tire_height
        rear_radius = spec.rear_bsd/2 + spec.rear_tire_height
        distance = math.hypot(x, z)
        ratio = (front_radius-target)/distance
        if abs(ratio) > 1 + 1e-12:
            raise ValueError('BB height has no unique valid solution')
        alpha = math.asin(max(-1, min(1, ratio)))
        base = math.atan2(z, x)
        angles = (alpha-base, math.pi-alpha-base)
        rear_vertical = rear_radius-target
        candidates = []
        for angle in angles:
            sn, cs = math.sin(angle), math.cos(angle)
            if rear_horizontal is not None:
                if abs(cs) < 1e-12:
                    # At singular pitch the rear constraint admits no unique drop.
                    if abs(rear_vertical + rear_horizontal*sn) < 1e-9:
                        raise ValueError('BB height has no unique valid solution')
                    continue
                drops = [(rear_vertical + rear_horizontal*sn)/cs]
            else:
                squared = spec.chainstay**2 - rear_vertical**2
                if squared < -1e-9:
                    continue
                ground_x = math.sqrt(max(0, squared))
                drops = []
                for gx in (ground_x, -ground_x):
                    rear_x = gx*cs + rear_vertical*sn
                    if rear_x < 0:
                        drops.append(-gx*sn + rear_vertical*cs)
            for drop in drops:
                candidate = dict(data, bb_drop=drop)
                if rear_horizontal is not None:
                    candidate['chainstay'] = math.hypot(rear_horizontal, drop)
                try:
                    validated = FrameSpec.model_validate(candidate)
                    # This also discards the alternate pitch branch.
                    if not math.isclose(_bb_height(validated), target, rel_tol=0, abs_tol=1e-7):
                        continue
                except (ValueError, ArithmeticError):
                    continue
                if not any(abs(drop - existing) < 1e-7 for existing in candidates):
                    candidates.append(drop)
    except (ArithmeticError, TypeError) as exc:
        raise ValueError('BB height has no unique valid solution') from exc
    if len(candidates) != 1:
        raise ValueError('BB height has no unique valid solution')
    return candidates[0]


def _step_through_angle_stack(geometry, ett, angle, cot, chord_stack):
    def residual(stack):
        tube = solve(FrameSpec.model_validate({**geometry, 'stack': stack, 'reach': ett-stack*cot}))['tubes']['top_tube']
        x = tube['end'][0] - tube['start'][0]
        z = tube['end'][2] - tube['start'][2]
        return math.degrees(math.atan2(z, x)) - angle

    stack = chord_stack
    try:
        error = residual(stack)
    except ValueError:
        stack = geometry['stack']
        error = residual(stack)
    for _ in range(12):
        if abs(error) < 1e-8:
            return stack
        for delta in (.1, -.1):
            try:
                slope = (residual(stack + delta) - error) / delta
            except ValueError:
                continue
            if abs(slope) > 1e-9:
                break
        else:
            break
        step = max(-100, min(100, -error / slope))
        for factor in (1, .5, .25, .125):
            trial = stack + factor * step
            try:
                value = residual(trial)
            except ValueError:
                continue
            if abs(value) < abs(error):
                stack, error = trial, value
                break
        else:
            break
    raise ValueError('Cannot satisfy the top tube angle with these step-through joints')


def apply_geometry_transaction(document: SpecDocument, *, changes=None, mode=None, values=None, constraints=None,
                               crank_lengths=None, front_ends=None, saddle_references=None) -> SpecDocument:
    """Apply geometry and state changes atomically, enforcing the original locks."""
    from types import SimpleNamespace
    expected = {'reach_stack': {'reach', 'stack'},
                'effective_top_tube_stack': {'effective_top_tube', 'stack'},
                'effective_top_tube_angle': {'effective_top_tube', 'top_tube_angle'},
                'front_center_head_length': {'front_center', 'head_length'},
                'handlebar_xy': {'handlebar_x', 'handlebar_z'},
                'handlebar_distances': {'bb_to_handlebar', 'saddle_to_handlebar'},
                'hand_polar': {'bb_to_hands', 'bb_to_hands_angle'}}
    if changes is None: changes = {}
    # member_materials and parts_used are top-level payload fields, not changes keys.
    _CHANGE_FIELDS = set(FrameSpec.model_fields) - {'parts_used', 'member_materials'}
    if not isinstance(changes, dict) or set(changes)-_CHANGE_FIELDS:
        raise ValueError('Unknown geometry changes')
    if (mode is None) != (values is None):
        raise ValueError('Mode and values must be supplied together')
    data = document.model_dump()
    original = document.geometry.model_dump()
    geometry = data['geometry']
    geometry.update(changes)
    if {'seat_joint_inset', 'seat_length'} & changes.keys() and 'topology' not in changes:
        from .geometry import follow_cargo_clamp
        follow_cargo_clamp(geometry, original)
    if 'seat_joint_inset' in changes and 'rear_triangle' not in changes and geometry.get('rear_triangle'):
        from .geometry import reserve_seat_stays
        geometry['rear_triangle'] = reserve_seat_stays(FrameSpec.model_validate(geometry)).model_dump(mode='json')
    if 'rear_triangle' in changes:
        geometry['rear_triangle'] = deepcopy(changes['rear_triangle'])
    slider_only_locked=False
    if document.constraints.frame_locked and original.get('rear_triangle') is not None and changes.get('rear_triangle') is not None:
        from .rear_triangle import RearTriangle
        before=RearTriangle.model_validate(original['rear_triangle']).model_dump(mode='json')
        after=RearTriangle.model_validate(changes['rear_triangle']).model_dump(mode='json')
        old_position=before['dropouts'].pop('slider_position_mm')
        new_position=after['dropouts'].pop('slider_position_mm')
        if old_position != new_position:
            if before != after or set(changes)!={'rear_triangle'} or mode is not None:
                raise ValueError('Locked slider adjustment cannot include other geometry edits')
            if 'chainstay' in document.constraints.locked_fields:
                raise ValueError('Locked chainstay cannot change during slider adjustment')
            horizontal=math.sqrt(original['chainstay']**2-original['bb_drop']**2)+new_position-old_position
            if horizontal<=0: raise ValueError('Slider would move the axle past the bottom bracket')
            geometry['chainstay']=math.hypot(horizontal,original['bb_drop'])
            for bridge in geometry['rear_triangle'].get('bridges', {}).values():
                if ((bridge.get('axle_to_center_xz_mm') is not None or bridge.get('axle_to_hole_face_xz_mm') is not None)
                        and bridge.get('locked_slider_reference_mm') is None):
                    bridge['locked_slider_reference_mm'] = old_position
            slider_only_locked=True
    if constraints is not None:
        if not isinstance(constraints, dict): raise ValueError('Constraints must be an object')
        data['constraints'].update(constraints)
    if (data['constraints']['rear_mode'] in ('rear_axle_seat_direct','rear_axle_seat_horizontal')
            or isinstance(values,dict) and 'rear_axle_to_seat_tube' in values):
        raise ValueError('Axle-to-seat control requires the native core')
    if mode is not None:
        if not isinstance(mode, str) or mode not in expected:
            raise ValueError(f'Unknown geometry control mode: {mode}')
        optional = {'chainstay', 'rear_horizontal', 'rear_wheel_gap', 'bb_drop', 'bb_height', 'pedal_axle_height'}
        if not isinstance(values, dict) or not expected[mode] <= set(values) or set(values)-expected[mode]-optional:
            raise ValueError(f'{mode} requires {sorted(expected[mode])} and optional rear/BB controls')
        if len(set(values)&{'chainstay','rear_horizontal','rear_wheel_gap'}) > 1 or len(set(values)&{'bb_drop','bb_height','pedal_axle_height'}) > 1:
            raise ValueError('Choose one control per rear/BB dimension')
        if 'rear_wheel_gap' in values and 'bb_height' in values:
            raise ValueError('Rear wheel gap and BB height cannot be controlled together')
        if any(isinstance(v, bool) or not isinstance(v, (int, float)) or not math.isfinite(v) for v in values.values()):
            raise ValueError('Geometry controls must be finite numbers')
    front_mode = mode or data['constraints']['mode']
    if front_mode in ('handlebar_xy', 'handlebar_distances', 'hand_polar'):
        if front_mode == 'handlebar_distances' and saddle_references is None:
            raise ValueError('Handlebar distances require a mounted cockpit and saddle')
        if front_ends is None:
            raise ValueError('Handlebar coordinates require a mounted cockpit')
        if {'reach', 'stack'}.intersection(changes):
            raise ValueError('Reach and stack are derived when handlebar coordinates drive the geometry')
        from .frontend import hand_offset, handlebar_center, handlebar_distances, handlebar_from_distances, handlebar_offset
        old_front, front = front_ends
        angle = math.radians(geometry['head_angle'])
        offset = handlebar_offset(front, [-math.cos(angle), 0, math.sin(angle)])
        previous = handlebar_center(old_front, document.geometry)
        if front_mode == 'handlebar_distances':
            old_saddle, saddle = saddle_references
            lengths = (values['bb_to_handlebar'], values['saddle_to_handlebar']) if mode else handlebar_distances(previous, old_saddle)
            x, z = handlebar_from_distances(previous, old_saddle, saddle, *lengths)
        elif front_mode == 'hand_polar':
            old_contact, contact = hand_offset(old_front), hand_offset(front)
            if mode is None:
                x, z = previous[0] + old_contact[0], previous[2] + old_contact[2]
                if math.hypot(x, z) <= 1e-8:
                    raise ValueError('Hand position must be away from the bottom bracket')
            else:
                length, angle_deg = values['bb_to_hands'], values['bb_to_hands_angle']
                if length <= 1e-8 or not -180 < angle_deg <= 180:
                    raise ValueError('Hand distance must be positive and angle in (-180, 180]')
                angle = math.radians(angle_deg)
                x, z = length * math.cos(angle), length * math.sin(angle)
            x, z = x-contact[0], z-contact[2]
        elif mode is None:
            x, _, z = previous
        else:
            x, z = values['handlebar_x'], values['handlebar_z']
        geometry.update(reach=x-offset[0], stack=z-offset[2])
    if mode is not None:
        sa, ha = math.radians(geometry['seat_angle']), math.radians(geometry['head_angle'])
        if mode == 'reach_stack':
            geometry.update(reach=values['reach'], stack=values['stack'])
        elif mode == 'effective_top_tube_stack':
            geometry.update(stack=values['stack'], reach=values['effective_top_tube']-values['stack']/math.tan(sa))
        elif mode == 'effective_top_tube_angle':
            angle = values['top_tube_angle']
            if not -89 < angle < 89: raise ValueError('Top tube angle must be between -89 and 89 degrees')
            t = math.tan(math.radians(angle)); cot = 1/math.tan(sa)
            denominator = 1+t*cot
            if abs(denominator) < 1e-9: raise ValueError('Top tube angle has no unique solution')
            ett = values['effective_top_tube']
            topology = geometry.get('topology') or {}
            if topology.get('step_through') is not None and not topology.get('omit_top_tube'):
                inset = geometry['head_length'] - geometry['down_joint_inset']
                chord_stack = (inset*math.sin(ha) + t*(ett + inset*math.cos(ha)))/denominator
                stack = _step_through_angle_stack(geometry, ett, angle, cot, chord_stack)
            else:
                sx, _, sz = top_seat_joint(FrameSpec.model_validate(geometry))
                inset = geometry['top_joint_inset']
                stack = (inset*math.sin(ha) + sz + t*(ett + inset*math.cos(ha) - sx))/denominator
            geometry.update(stack=stack, reach=ett-stack*cot)
        elif mode == 'front_center_head_length':
            geometry['head_length'] = values['head_length']
            # Axle X is linear in reach; stack is held fixed.
            geometry['reach'] += values['front_center'] - _axle(SimpleNamespace(**geometry))[0]
        data['constraints']['mode'] = mode
        for state_field, keys in (('rear_mode', ('chainstay', 'rear_horizontal', 'rear_wheel_gap')),
                                  ('bb_mode', ('bb_drop', 'bb_height', 'pedal_axle_height'))):
            selected = next((key for key in keys if key in values), None)
            if selected is not None:
                if constraints is not None and state_field in constraints and constraints[state_field] != selected:
                    raise ValueError(f'{state_field} conflicts with supplied {selected} control')
                data['constraints'][state_field] = selected
        rear = values.get('rear_horizontal')
        if rear is not None and rear <= 0: raise ValueError('Rear horizontal distance must be positive')
        if 'chainstay' in values: geometry['chainstay'] = values['chainstay']
        if 'bb_drop' in values: geometry['bb_drop'] = values['bb_drop']
        if 'bb_height' in values: geometry['bb_drop'] = _inverse_bb_height(geometry, values['bb_height'], rear)
        if rear is not None: geometry['chainstay'] = math.hypot(rear, geometry['bb_drop'])
        if 'rear_wheel_gap' in values:
            from .rear_gap import inverse
            geometry['chainstay'] = inverse(FrameSpec.model_validate(geometry), values['rear_wheel_gap'])
    if data['constraints']['rear_mode'] == 'rear_wheel_gap' and data['constraints']['bb_mode'] == 'bb_height':
        raise ValueError('Rear wheel gap and BB height cannot be controlled together')
    if data['constraints']['bb_mode'] == 'pedal_axle_height':
        if crank_lengths is None:
            raise ValueError('Pedal axle height requires a mounted drivetrain')
        if data['constraints']['rear_mode'] == 'rear_wheel_gap':
            raise ValueError('Rear wheel gap and pedal axle height cannot be controlled together')
        if 'bb_drop' in changes:
            raise ValueError('BB drop is derived when pedal axle height drives the geometry')
        old_crank, crank = crank_lengths
        target = (values or {}).get('pedal_axle_height')
        if target is None:
            target = _bb_height(document.geometry)-old_crank
        current = FrameSpec.model_validate(geometry)
        height = target+crank
        if not math.isclose(_bb_height(current), height, rel_tol=0, abs_tol=1e-9):
            rear = None
            if data['constraints']['rear_mode'] == 'rear_horizontal':
                rear = math.sqrt(current.chainstay**2-current.bb_drop**2)
            geometry['bb_drop'] = _inverse_bb_height(geometry, height, rear)
            if rear is not None:
                geometry['chainstay'] = math.hypot(rear, geometry['bb_drop'])
    # Canonicalize numerical roundoff so reopening and changing modes preserves evidence.
    if geometry.get('tube_overrides') == {}:
        geometry.pop('tube_overrides', None)
    if geometry.get('topology') is None:
        geometry.pop('topology', None)
    for key in ('seat_sleeve', 'seat_sleeve_lower'):
        if geometry.get(key) is None:
            geometry.pop(key, None)
    for key, old in original.items():
        new = geometry.get(key)
        if isinstance(old, (int,float)) and not isinstance(old,bool) and isinstance(new,(int,float)) and not isinstance(new,bool) and math.isclose(old,new,rel_tol=0,abs_tol=1e-9):
            geometry[key] = old
    changed = {key for key in set(original) | set(geometry) if geometry.get(key) != original.get(key)}
    locked = set(document.constraints.locked_fields)
    if document.constraints.frame_locked: locked |= _FRAME_FIELDS
    if slider_only_locked: locked -= {'rear_triangle','chainstay'}
    conflicts = changed & locked
    if conflicts: raise ValueError(f'Locked geometry fields cannot change: {sorted(conflicts)}')
    for field in changed:
        data['evidence'][field] = FieldEvidence(basis='declared', note='Updated by geometry transaction.').model_dump()
    result = SpecDocument.model_validate(data)
    if not result.constraints.frame_locked and result.geometry.rear_triangle is not None:
        for bridge in result.geometry.rear_triangle.bridges.values():
            bridge.locked_slider_reference_mm = None
    solve(result.geometry)
    return result


def apply_geometry_controls(document: SpecDocument, mode: str, values: dict) -> SpecDocument:
    return apply_geometry_transaction(document, mode=mode, values=values)
