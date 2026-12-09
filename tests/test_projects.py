import math

import pytest

from bikecraft.geometry import solve
from bikecraft.projects import (apply_geometry_controls, apply_geometry_transaction, create_project,
                                geometry_controls, list_project_presets)
from bikecraft.specifications import compare_documents, load_document


def test_preset_documents_are_independent_valid_assumptions():
    presets = list_project_presets()
    assert {p['id'] for p in presets if 'archetype' not in p} == {'blank', 'road', 'gravel', 'rigid_mtb', 'minivelo_406', 'minivelo_451'}
    for preset in presets:
        doc = create_project(preset['id'])
        assert doc.geometry.source_id == (preset['id'] if 'archetype' in preset else 'user-project')
        assert doc.geometry.seat_bend_offset == 0
        assert doc.evidence['reach'].basis == 'assumed'
        assert doc.evidence['seat_angle'].basis == 'assumed'
        assert load_document(doc.model_dump()) == doc
        result = solve(doc.geometry)
        assert all(tube['length'] > 0 and tube['trim_end'] >= 0 for tube in result['tubes'].values())
    assert create_project(name=' My frame ').geometry.name == 'My frame'
    with pytest.raises(ValueError):
        create_project('missing')
    with pytest.raises(ValueError):
        create_project(name='  ')
    with pytest.raises(ValueError):
        create_project([])


def test_effective_top_tube_follows_bb_seat_chord_and_round_trips():
    doc = create_project('gravel')
    spec = doc.geometry
    controls = geometry_controls(doc)
    seat_x_at_stack = -spec.stack / math.tan(math.radians(spec.seat_angle))
    assert controls['effective_top_tube'] == pytest.approx(spec.reach - seat_x_at_stack)
    revised = apply_geometry_controls(doc, 'effective_top_tube_stack',
                                      {'effective_top_tube': controls['effective_top_tube'], 'stack': spec.stack})
    assert revised.geometry == doc.geometry
    assert revised.evidence == doc.evidence
    assert revised.constraints.mode == 'effective_top_tube_stack'
    moved = apply_geometry_controls(doc, 'effective_top_tube_stack',
                                    {'effective_top_tube': controls['effective_top_tube'], 'stack': spec.stack + 10})
    assert geometry_controls(moved)['effective_top_tube'] == pytest.approx(controls['effective_top_tube'])
    assert moved.geometry.reach < spec.reach
    assert moved.evidence['reach'].basis == 'declared'
    assert moved.evidence['seat_angle'] == doc.evidence['seat_angle']
    assert moved.origin_format == doc.origin_format
    assert doc.geometry.stack == spec.stack
    direct = apply_geometry_controls(moved, 'reach_stack', {'reach': spec.reach, 'stack': spec.stack})
    direct_controls = geometry_controls(direct)
    assert direct_controls.pop('rear_wheel_gap_detail') == controls.pop('rear_wheel_gap_detail')
    assert direct_controls == pytest.approx(controls)


@pytest.mark.parametrize('mode,values', [
    ('unknown', {'reach': 390, 'stack': 580}),
    ('reach_stack', {'reach': 390}),
    ('reach_stack', {'reach': 390, 'stack': 580, 'other': 1}),
    ('reach_stack', {'reach': True, 'stack': 580}),
    ('reach_stack', {'reach': float('nan'), 'stack': 580}),
    ('reach_stack', {'reach': 99, 'stack': 580}),
    ('effective_top_tube_stack', {'effective_top_tube': 100, 'stack': 580}),
    ('reach_stack', {'reach': 690, 'stack': 580}),
])
def test_invalid_controls_leave_document_untouched(mode, values):
    doc = create_project()
    before = doc.model_dump()
    with pytest.raises(ValueError):
        apply_geometry_controls(doc, mode, values)
    assert doc.model_dump() == before


def test_angle_and_front_center_roundtrips_with_bent_seat_and_unequal_tires():
    doc = apply_geometry_transaction(create_project('gravel'), changes={
        'seat_bend_offset': 18, 'front_tire_height': 51, 'rear_tire_height': 37})
    controls = geometry_controls(doc)
    solved = solve(doc.geometry)
    points = solved['points']
    # Construction controls follow the top tube chord from the inset joint
    # (docs/specs/miter-templates.md) in the frame reference.
    a, b = solved['tubes']['top_tube']['start'], points['top_head_joint']
    assert controls['top_tube_angle'] == pytest.approx(math.degrees(math.atan2(b[2]-a[2], b[0]-a[0])))
    assert controls['front_center'] == pytest.approx(points['front_axle'][0])
    for mode, keys in [('effective_top_tube_angle', ('effective_top_tube','top_tube_angle')),
                       ('front_center_head_length', ('front_center','head_length'))]:
        result = apply_geometry_controls(doc, mode, {k: controls[k] for k in keys})
        assert result.geometry == doc.geometry
        assert result.evidence == doc.evidence
        assert load_document(result.model_dump()).constraints.mode == mode


def test_rear_and_ground_bb_height_controls_with_unequal_tires():
    doc = apply_geometry_transaction(create_project('gravel'), changes={'front_tire_height': 52, 'rear_tire_height': 32})
    controls = geometry_controls(doc)
    solved = solve(doc.geometry)
    rear = solved['points']['rear_axle']; pitch = math.radians(solved['ground_pitch_deg'])
    assert controls['bb_height'] == pytest.approx(doc.geometry.rear_bsd/2 + doc.geometry.rear_tire_height - (rear[0]*math.sin(pitch)+rear[2]*math.cos(pitch)))
    values = {'reach': controls['reach'], 'stack': controls['stack'],
              'rear_horizontal': controls['rear_horizontal'], 'bb_height': controls['bb_height']+5}
    result = apply_geometry_controls(doc, 'reach_stack', values)
    after = geometry_controls(result)
    assert after['rear_horizontal'] == pytest.approx(controls['rear_horizontal'])
    assert after['bb_height'] == pytest.approx(controls['bb_height']+5)
    with pytest.raises(ValueError):
        apply_geometry_controls(doc, 'reach_stack', {**values, 'bb_height': 10000})


def test_original_locks_block_direct_indirect_and_simultaneous_unlock():
    doc = create_project()
    locked = apply_geometry_transaction(doc, constraints={'locked_fields':['reach']})
    before = locked.model_dump()
    with pytest.raises(ValueError, match='reach'):
        apply_geometry_transaction(locked, changes={'reach':400}, constraints={'locked_fields':[]})
    c = geometry_controls(locked)
    with pytest.raises(ValueError, match='reach'):
        apply_geometry_controls(locked, 'effective_top_tube_stack', {'effective_top_tube':c['effective_top_tube'], 'stack':c['stack']+5})
    assert locked.model_dump() == before
    frame = apply_geometry_transaction(doc, constraints={'frame_locked':True})
    assert apply_geometry_transaction(frame, changes={'fork_offset':48}).geometry.fork_offset == 48
    with pytest.raises(ValueError):
        apply_geometry_transaction(frame, changes={'seat_angle':75})
    with pytest.raises(ValueError):
        apply_geometry_transaction(doc, constraints={'locked_fields':['effective_top_tube']})


def test_old_v1_defaults_and_persistent_constraint_modes():
    doc = create_project(); old = doc.model_dump(); del old['constraints']
    assert load_document(old).constraints.mode == 'reach_stack'
    state = {'frame_locked':True, 'locked_fields':['fork_length'], 'rear_mode':'rear_horizontal', 'bb_mode':'bb_height'}
    result = apply_geometry_transaction(doc, constraints=state)
    reopened = load_document(result.model_dump())
    for k,v in state.items(): assert getattr(reopened.constraints,k) == v


def test_constraint_comparison_reports_state_without_rebuild():
    doc = create_project()
    locked = apply_geometry_transaction(doc, constraints={'frame_locked': True, 'bb_mode': 'bb_height'})
    diff = compare_documents(doc.model_dump(), locked.model_dump())
    assert diff['constraints_changes'] == [
        {'field': 'frame_locked', 'before': False, 'after': True},
        {'field': 'bb_mode', 'before': 'bb_drop', 'after': 'bb_height'}]
    assert not diff['requires_geometry_rebuild']
    assert not diff['geometry_changes']


def test_ground_height_agrees_with_both_ground_contact_points():
    doc = apply_geometry_transaction(create_project('gravel'), changes={
        'front_bsd': 584, 'front_tire_height': 55, 'rear_tire_height': 30})
    result = solve(doc.geometry)
    theta = math.radians(result['ground_pitch_deg'])
    def contact_height(point, radius):
        return point[0]*math.sin(theta) + point[2]*math.cos(theta) - radius
    front = contact_height(result['points']['front_axle'], doc.geometry.front_bsd/2 + doc.geometry.front_tire_height)
    rear = contact_height(result['points']['rear_axle'], doc.geometry.rear_bsd/2 + doc.geometry.rear_tire_height)
    assert front == pytest.approx(rear)
    assert geometry_controls(doc)['bb_height'] == pytest.approx(-front)


def test_frame_lock_allows_wheels_and_fork_even_with_alternative_modes_selected():
    doc = create_project('gravel')
    doc = apply_geometry_transaction(doc, constraints={'frame_locked':True,
        'mode':'front_center_head_length', 'bb_mode':'bb_height'})
    original = doc.geometry.model_dump()
    moved = apply_geometry_transaction(doc, changes={'front_tire_height':50, 'fork_offset':47})
    for field in ('reach','stack','head_length','bb_drop','chainstay'):
        assert getattr(moved.geometry, field) == original[field]
    assert moved.constraints == doc.constraints
    values = geometry_controls(doc)
    with pytest.raises(ValueError, match='reach'):
        apply_geometry_transaction(doc, changes={'fork_offset':47}, mode='front_center_head_length',
            values={'front_center':values['front_center'], 'head_length':values['head_length']})
    locked_bb = apply_geometry_transaction(create_project(), constraints={'locked_fields':['bb_drop']})
    c = geometry_controls(locked_bb)
    with pytest.raises(ValueError, match='bb_drop'):
        apply_geometry_controls(locked_bb, 'reach_stack', {'reach':c['reach'], 'stack':c['stack'], 'bb_height':c['bb_height']+5})


def test_rear_and_bb_mode_follow_explicit_controls_and_reject_conflicts():
    doc = create_project()
    c = geometry_controls(doc)
    front = {'reach': c['reach'], 'stack': c['stack']}
    result = apply_geometry_controls(doc, 'reach_stack', {**front,
        'rear_horizontal':c['rear_horizontal'], 'bb_height':c['bb_height']})
    assert result.constraints.rear_mode == 'rear_horizontal'
    assert result.constraints.bb_mode == 'bb_height'
    assert result.geometry == doc.geometry
    unchanged = apply_geometry_transaction(result, constraints={'frame_locked':True})
    assert unchanged.constraints.rear_mode == 'rear_horizontal'
    assert unchanged.constraints.bb_mode == 'bb_height'
    with pytest.raises(ValueError, match='rear_mode conflicts'):
        apply_geometry_transaction(doc, mode='reach_stack', values={**front, 'rear_horizontal':c['rear_horizontal']},
                                   constraints={'rear_mode':'chainstay'})
    with pytest.raises(ValueError, match='bb_mode conflicts'):
        apply_geometry_transaction(doc, mode='reach_stack', values={**front, 'bb_height':c['bb_height']},
                                   constraints={'bb_mode':'bb_drop'})
    assert doc.constraints.rear_mode == 'chainstay'
    assert doc.constraints.bb_mode == 'bb_drop'


def test_bb_height_inverse_finds_narrow_feasible_interval():
    # The chainstay is only above its strict 200 mm minimum in a very small
    # drop interval near the permitted 150 mm upper bound.
    rear_horizontal = math.sqrt(200**2 - 149.8**2)
    desired_drop = 149.95
    chainstay = math.hypot(rear_horizontal, desired_drop)
    desired = apply_geometry_transaction(create_project(), changes={
        'bb_drop': desired_drop, 'chainstay': chainstay})
    target = geometry_controls(desired)['bb_height']
    original = create_project()
    front = geometry_controls(original)
    result = apply_geometry_controls(original, 'reach_stack', {
        'reach':front['reach'], 'stack':front['stack'],
        'rear_horizontal':rear_horizontal, 'bb_height':target})
    assert result.geometry.bb_drop == pytest.approx(desired_drop, abs=1e-7)
    assert result.geometry.chainstay == pytest.approx(chainstay, abs=1e-7)


def test_bb_height_inverse_rejects_multiple_physical_roots():
    from bikecraft.projects import _inverse_bb_height, _bb_height
    from types import SimpleNamespace
    raw = create_project().geometry.model_dump()
    raw.update(reach=125.83136904184852, stack=353.22853388071167,
        head_angle=88.58110526488468, head_length=222.45441524428827,
        fork_length=302.1847397084415, fork_offset=38.66838419724405,
        front_bsd=806.8626018071701, rear_bsd=171.5270379550866,
        front_tire_height=131.23045725567334, rear_tire_height=14.76319413861042,
        chainstay=277.6879244080501, bb_drop=13.907188312484692)
    target = _bb_height(SimpleNamespace(**raw))
    with pytest.raises(ValueError, match='no unique valid solution'):
        _inverse_bb_height(raw, target, None)


def test_starter_title_follows_interface_language_and_keeps_user_names():
    from bikecraft import native_runtime
    from bikecraft.projects import STARTER_LANGUAGES
    from bikecraft.reference_engine import execute
    expected = {'it': 'Vuoto / personalizzato', 'en': 'Blank / custom', 'de': 'Leer / individuell',
                'fr': 'Vierge / personnalisé', 'es': 'En blanco / personalizado', 'pt': 'Em branco / personalizado'}
    assert create_project().geometry.name == 'Blank / custom'
    for language in STARTER_LANGUAGES:
        assert create_project('blank', language=language).geometry.name == expected[language]
        for preset in ('blank', 'road', 'rigid_mtb', 'minivelo_406'):
            payload = {'preset': preset, 'language': language}
            python = execute({'contract_version': 1, 'operation': 'project.new', 'payload': payload})['result']
            rust = native_runtime.run('project.new', payload)
            assert python['document']['geometry']['name'] == rust['document']['geometry']['name']
            assert rust['document']['evidence']['name']['basis'] == 'assumed'
            # A name the user typed is never translated.
            named = native_runtime.run('project.new', {**payload, 'name': 'Strada di Marta'})['document']
            assert named['geometry']['name'] == 'Strada di Marta'
            assert named['evidence']['name']['basis'] == 'declared'
    assert native_runtime.run('project.new', {'preset': 'road', 'language': 'it'})['document']['geometry']['name'] == 'Strada'
    assert native_runtime.run('project.new', {'preset': 'road'})['document']['geometry']['name'] == 'Road'
    with pytest.raises(ValueError):
        create_project('blank', language='xx')
    with pytest.raises(Exception):
        native_runtime.run('project.new', {'preset': 'blank', 'language': 'xx'})
