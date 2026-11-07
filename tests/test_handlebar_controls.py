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
        assert response['ok'], response
        return response['result']
    return call


def test_handlebar_target_is_preserved_across_cockpit_and_saddle_edits(core):
    frame = core('project.new', {'preset': 'gravel'})['document']
    doc = core('assembly.front_end', {'document': frame})['document']
    doc = core('assembly.seating', {'document': doc})['document']
    doc = core('assembly.drivetrain', {'document': doc})['document']
    chosen = core('project.geometry', {'document': doc,
        'constraints': {'mode': 'handlebar_xy', 'bb_mode': 'pedal_axle_height'}})['document']
    assert chosen['frame']['geometry'] == doc['frame']['geometry']

    target_x, target_z, pedal = 460.25, 641.75, 124
    target = core('project.geometry', {'document': chosen, 'mode': 'handlebar_xy',
        'values': {'handlebar_x': target_x, 'handlebar_z': target_z, 'pedal_axle_height': pedal}})['document']
    target = core('document.normalize', {'document': target})['document']
    new_front = {'stem_length_mm': 110, 'stem_angle_deg': 11, 'spacer_stack_mm': 29, 'upper_headset_stack_mm': 14}
    moved = core('project.geometry', {'document': target, 'changes': {'head_angle': 71},
        'front_end_changes': new_front, 'drivetrain_changes': {'crank_length_mm': 175},
        'seating_changes': {'position_control': {'mode': 'clamp_xy', 'x_mm': -215, 'z_mm': 680}}})['document']

    solved = core('assembly.solve', {'document': moved})
    assert solved['front_end']['datums']['handlebar_center'] == pytest.approx([target_x, 0, target_z], abs=1e-8)
    assert solved['ground']['pedal_axle_height_mm'] == pytest.approx(pedal, abs=1e-7)
    angle = math.radians(71)
    stem_direction = math.radians(71 - 11)
    stem_height = 14 + 29 + moved['front_end']['stem_clamp_height_mm'] / 2
    geometry = moved['frame']['geometry']
    assert geometry['reach'] == pytest.approx(target_x + stem_height * math.cos(angle) - 110 * math.sin(stem_direction), abs=1e-8)
    assert geometry['stack'] == pytest.approx(target_z - stem_height * math.sin(angle) - 110 * math.cos(stem_direction), abs=1e-8)
    assert geometry['seat_angle'] != target['frame']['geometry']['seat_angle']


def test_handlebar_mode_requires_cockpit_and_respects_locks(core):
    frame = core('project.new', {'preset': 'road'})['document']
    mode = {'mode': 'handlebar_xy'}
    core('project.geometry', {'document': frame, 'constraints': mode}, 'require a mounted cockpit')
    doc = core('assembly.front_end', {'document': frame})['document']
    locked = core('project.geometry', {'document': doc,
        'constraints': {**mode, 'locked_fields': ['reach']}})['document']
    core('assembly.front_end', {'document': locked, 'changes': {'stem_length_mm': 110}}, 'Locked geometry')
    core('project.geometry', {'document': locked, 'changes': {'stack': 650}}, 'Reach and stack are derived')
    core('project.geometry', {'document': locked, **mode, 'values': {'handlebar_x': 430}}, 'handlebar_z')
    original = core('assembly.solve', {'document': locked})['front_end']['datums']['handlebar_center']

    released = core('project.geometry', {'document': locked, 'constraints': {'mode': 'reach_stack'}})['document']
    assert released['frame']['geometry'] == locked['frame']['geometry']
    changed = core('assembly.front_end', {'document': released, 'changes': {'stem_length_mm': 110}})['document']
    assert changed['frame']['geometry'] == released['frame']['geometry']
    assert core('assembly.solve', {'document': changed})['front_end']['datums']['handlebar_center'] != original
