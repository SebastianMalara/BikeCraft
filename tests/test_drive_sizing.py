import math

import pytest

from bikecraft import native_runtime, reference_engine


@pytest.fixture(params=[reference_engine.execute, native_runtime.execute], ids=['reference', 'native'])
def core(request):
    def call(operation, payload, error=None):
        response = request.param({'contract_version': 1, 'operation': operation, 'payload': payload})
        if error:
            assert not response['ok'] and error in response['errors'][0]['message'], response
            return None
        assert response['ok'], response.get('errors', response)
        return response['result']
    return call


def sprocket(teeth, chainline=45):
    return {'teeth': teeth, 'chainline_mm': chainline, 'thickness_mm': 2}


def drivetrain(core, chainstay, changes):
    frame = core('project.new', {'preset': 'gravel'})['document']
    frame = core('project.geometry', {'document': frame, 'changes': {'chainstay': chainstay}})['document']
    return core('assembly.drivetrain', {'document': frame, 'changes': changes})['document']


def sizing(core, doc):
    return core('assembly.solve', {'document': doc})['drivetrain']['metrics']['sizing']


def test_chain_big_big_even_links_and_single_speed_inverse(core):
    doc = drivetrain(core, 431.8, {
        'chainrings': [sprocket(18, 40), sprocket(22)],
        'cassette': [sprocket(22), sprocket(16, 40)],
        'selected_chainring': 0, 'selected_cog': 1,
    })
    assert 'sizing' not in doc['drivetrain']
    big = sizing(core, doc)
    assert (big['chainring_index'], big['cog_index']) == (1, 0)
    assert big['estimated_pitches'] == pytest.approx(2*431.8/12.7 + 22, abs=1e-8)
    assert (big['minimum_links'], big['links']) == (90, 92)
    assert big['length_mm'] == pytest.approx(92*12.7)

    too_short = core('assembly.drivetrain', {'document': doc, 'changes': {
        'sizing': {'mode': 'derailleur', 'extra_pairs': -1}}})['document']
    assert sizing(core, too_short)['status'] == 'below_minimum'

    single = core('assembly.drivetrain', {'document': doc, 'changes': {
        'selected_chainring': 1, 'selected_cog': 0, 'sizing': {'mode': 'single_speed'}}})['document']
    fixed = sizing(core, single)
    assert fixed['links'] == fixed['minimum_links'] == 90
    assert fixed['fixed_chain_fit']['center_distance_mm'] == pytest.approx(431.8, abs=1e-8)
    assert fixed['fixed_chain_fit']['within_travel']
    assert core('document.normalize', {'document': single})['document'] == single


def test_belt_candidates_and_slider_bounds_are_based_on_axle(core):
    doc = drivetrain(core, 440, {
        'chainrings': [sprocket(20)], 'cassette': [sprocket(20)], 'selected_cog': 0,
        'sizing': {'mode': 'belt', 'belt_teeth': [101, 99, 100, 8]},
    })
    doc = core('project.rear_triangle', {'document': doc})['document']
    config = doc['frame']['geometry']['rear_triangle']
    config['dropouts'].update(mode='slider', slider_min_mm=-5, slider_max_mm=5)
    doc = core('project.geometry', {'document': doc, 'changes': {'rear_triangle': config}})['document']
    calculated = sizing(core, doc)
    assert calculated['nominal_teeth'] == pytest.approx(100)
    assert calculated['candidate_basis'] == 'supplied'
    assert calculated['travel']['kind'] == 'slider'
    drop = doc['frame']['geometry']['bb_drop']
    assert calculated['travel']['min_mm'] == pytest.approx(math.hypot(math.sqrt(440**2-drop**2)-5, drop))
    rows = calculated['candidates']
    assert [row['teeth'] for row in rows] == [8, 99, 100, 101]
    assert rows[0]['center_distance_mm'] is None
    assert [row['within_travel'] for row in rows] == [False, False, True, False]
    for row in rows[1:]:
        assert row['center_distance_mm'] == pytest.approx((row['teeth']-20)*11/2, abs=1e-8)
    assert rows[2]['shorter_travel_mm'] == pytest.approx(440-calculated['travel']['min_mm'])
    assert rows[2]['longer_travel_mm'] == pytest.approx(calculated['travel']['max_mm']-440)
    automatic = core('assembly.drivetrain', {'document': doc, 'changes': {'sizing': {'mode': 'belt'}}})['document']
    assert [row['teeth'] for row in sizing(core, automatic)['candidates']] == [100]

    locked = core('project.geometry', {'document': doc, 'constraints': {'frame_locked': True}})['document']
    config['dropouts']['slider_position_mm'] = 3
    moved = core('project.geometry', {'document': locked, 'changes': {'rear_triangle': config}})['document']
    revised = sizing(core, moved)
    assert revised['center_distance_mm'] > calculated['center_distance_mm']
    assert revised['travel']['max_mm'] == pytest.approx(calculated['travel']['max_mm'])


def test_sizing_validation_and_offset_reporting(core):
    doc = drivetrain(core, 420, {
        'chainrings': [sprocket(40, 43)], 'cassette': [sprocket(20)], 'selected_cog': 0,
        'sizing': {'mode': 'belt'},
    })
    result = sizing(core, doc)
    assert result['status'] == 'not_coplanar'
    assert result['chainline_offset_mm'] == -2
    assert result['candidates'] == []
    single = core('assembly.drivetrain', {'document': doc, 'changes': {
        'sizing': {'mode': 'single_speed'}}})['document']
    assert sizing(core, single)['fixed_chain_fit'] is None
    core('assembly.drivetrain', {'document': doc, 'changes': {
        'sizing': {'mode': 'belt', 'belt_teeth': [100, 100]}}}, 'distinct integers')
    core('assembly.drivetrain', {'document': doc, 'changes': {
        'sizing': {'mode': 'belt', 'belt_pitch_mm': True}}}, 'Belt pitch must be numeric')
    chain = core('assembly.drivetrain', {'document': doc, 'changes': {'sizing': None}})['document']
    assert 'sizing' not in chain['drivetrain']
    assert sizing(core, chain)['status'] == 'estimate'
