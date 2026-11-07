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


@pytest.mark.parametrize('custom_tube', [False, True], ids=['stock-seat-tube', 'two-bends'])
def test_distances_follow_configured_saddle_and_keep_the_same_branch(core, custom_tube):
    frame = core('project.new', {'preset': 'gravel'})['document']
    doc = core('assembly.front_end', {'document': frame})['document']
    doc = core('assembly.seating', {'document': doc})['document']
    doc = core('assembly.drivetrain', {'document': doc})['document']
    if custom_tube:
        tube = {
            'stock_length_mm': 1200, 'source': 'test',
            'stations': [{'s_mm': s, 'kind': 'round', 'width_mm': 30, 'height_mm': 30, 'wall_mm': 1}
                         for s in (0, 1200)],
            'bends': [{'fraction': .3, 'offset_mm': 15, 'radius_mm': 70},
                      {'fraction': .65, 'offset_mm': -10, 'radius_mm': 80}],
        }
        doc = core('project.geometry', {'document': doc, 'changes': {'tube_overrides': {'seat_tube': tube}}})['document']
    solved = core('assembly.solve', {'document': doc})
    saddle = solved['seating']['datums']['extended_saddle_reference']
    bar = solved['front_end']['datums']['handlebar_center']
    mode = 'handlebar_distances'
    chosen = core('project.geometry', {'document': doc,
        'constraints': {'mode': mode, 'bb_mode': 'pedal_axle_height'}})['document']
    assert chosen['frame']['geometry'] == doc['frame']['geometry']

    witness = [bar[0] + 9.5, 0, bar[2] - 4.25]
    bb_distance, seat_distance = math.hypot(witness[0], witness[2]), math.dist(witness, saddle)
    values = {'bb_to_handlebar': bb_distance, 'saddle_to_handlebar': seat_distance, 'pedal_axle_height': 123}
    driven = core('project.geometry', {'document': chosen, 'mode': mode, 'values': values})['document']
    assert core('assembly.solve', {'document': driven})['front_end']['datums']['handlebar_center'] == pytest.approx(witness)

    revised = core('project.geometry', {'document': driven, 'changes': {'head_angle': 71},
        'front_end_changes': {'stem_length_mm': 105}, 'drivetrain_changes': {'crank_length_mm': 175},
        'seating_changes': {'position_control': {'mode': 'clamp_xy', 'x_mm': -215, 'z_mm': 680},
            'saddle_reference_offset_x_mm': 12, 'post_kind': 'dropper', 'dropper_travel_mm': 100}})['document']
    reopened = core('document.normalize', {'document': revised})['document']
    compressed = core('assembly.seating', {'document': reopened,
        'changes': {'dropper_compression_mm': 75}})['document']
    assert compressed['frame']['geometry'] == reopened['frame']['geometry']
    result = core('assembly.solve', {'document': compressed})
    bar_after = result['front_end']['datums']['handlebar_center']
    saddle_after = result['seating']['datums']['extended_saddle_reference']
    assert result['seating']['datums']['saddle_reference'] != saddle_after
    assert math.hypot(bar_after[0], bar_after[2]) == pytest.approx(bb_distance, abs=1e-7)
    assert math.dist(bar_after, saddle_after) == pytest.approx(seat_distance, abs=1e-7)
    assert result['ground']['pedal_axle_height_mm'] == pytest.approx(123, abs=1e-7)
    assert math.copysign(1, saddle[0]*bar[2] - saddle[2]*bar[0]) == math.copysign(
        1, saddle_after[0]*bar_after[2] - saddle_after[2]*bar_after[0])


def test_distances_reject_missing_components_tangency_and_locks(core):
    frame = core('project.new', {'preset': 'road'})['document']
    doc = core('assembly.front_end', {'document': frame})['document']
    mode = 'handlebar_distances'
    core('project.geometry', {'document': doc, 'constraints': {'mode': mode}}, 'require a mounted cockpit and saddle')
    doc = core('assembly.seating', {'document': doc})['document']
    solved = core('assembly.solve', {'document': doc})
    saddle = solved['seating']['datums']['extended_saddle_reference']
    span = math.hypot(saddle[0], saddle[2])
    for bb_distance, seat_distance in [(1, 1), (span / 2, span / 2)]:
        core('project.geometry', {'document': doc, 'mode': mode,
            'values': {'bb_to_handlebar': bb_distance, 'saddle_to_handlebar': seat_distance}},
            'no stable solution')
    locked = core('project.geometry', {'document': doc,
        'constraints': {'mode': mode, 'frame_locked': True}})['document']
    core('assembly.front_end', {'document': locked, 'changes': {'stem_length_mm': 110}}, 'Locked geometry')
    core('assembly.seating', {'document': locked, 'changes': {'saddle_fore_aft_mm': 10}}, 'Locked geometry')
    released = core('project.geometry', {'document': locked, 'constraints': {'mode': 'reach_stack'}})['document']
    assert released['frame']['geometry'] == locked['frame']['geometry']


def test_hand_polar_preserves_side_plane_point_through_contact_and_cockpit_edits(core):
    frame = core('project.new', {'preset': 'gravel'})['document']
    doc = core('assembly.front_end', {'document': frame})['document']
    doc = core('assembly.seating', {'document': doc})['document']
    original = core('assembly.solve', {'document': doc})['front_end']['datums']
    assert original['hand_left'] == original['handlebar_left']
    assert original['hand_right'] == original['handlebar_right']
    assert 'drop_hand_position' not in doc['front_end']
    chosen = core('project.geometry', {'document': doc, 'constraints': {'mode': 'hand_polar'}})['document']
    assert chosen['frame']['geometry'] == doc['frame']['geometry']

    target_x = original['hand_left'][0] + 9
    target_z = original['hand_left'][2] - 6
    values = {'bb_to_hands': math.hypot(target_x, target_z),
              'bb_to_hands_angle': math.degrees(math.atan2(target_z, target_x))}
    driven = core('project.geometry', {'document': chosen, 'mode': 'hand_polar', 'values': values})['document']
    # The new contact changes both coordinates of the clamp relative to the target.
    revised = core('project.geometry', {'document': driven, 'changes': {'head_angle': 72},
        'front_end_changes': {'handlebar_kind': 'drop', 'drop_hand_position': 'tops', 'stem_length_mm': 60,
                              'hand_offset_x_mm': 7, 'hand_offset_z_mm': -4},
        'seating_changes': {'position_control': {'mode': 'clamp_xy', 'x_mm': -215, 'z_mm': 680}}})['document']
    reopened = core('document.normalize', {'document': revised})['document']
    assert reopened == revised
    assert revised['frame']['geometry']['seat_angle'] != driven['frame']['geometry']['seat_angle']
    for contact, landmark in [('tops', 'shoulder'), ('hoods', 'hood'), ('drops', 'drop')]:
        # Use a short reach and shallow drop so each contact fits the frame domain.
        reopened = core('assembly.front_end', {'document': reopened, 'changes': {
            'drop_hand_position': contact, 'drop_reach_mm': 45, 'drop_depth_mm': 55}})['document']
        datums = core('assembly.solve', {'document': reopened})['front_end']['datums']
        x, y, z = datums['hand_left']
        assert (x, z) == pytest.approx((target_x, target_z), abs=1e-8)
        assert datums['hand_right'] == pytest.approx((x, -y, z), abs=1e-8)
        assert math.dist(datums['hand_left'], datums[f'handlebar_left_{landmark}']) == pytest.approx(math.hypot(7, -4))


def test_hand_polar_requires_cockpit_valid_controls_and_original_locks(core):
    frame = core('project.new', {'preset': 'road'})['document']
    core('project.geometry', {'document': frame, 'constraints': {'mode': 'hand_polar'}}, 'require a mounted cockpit')
    doc = core('assembly.front_end', {'document': frame})['document']
    for length, angle in [(0, 60), (700, 181)]:
        core('project.geometry', {'document': doc, 'mode': 'hand_polar',
            'values': {'bb_to_hands': length, 'bb_to_hands_angle': angle}}, 'Hand distance must be positive')
    locked = core('project.geometry', {'document': doc,
        'constraints': {'mode': 'hand_polar', 'locked_fields': ['stack']}})['document']
    core('assembly.front_end', {'document': locked, 'changes': {'hand_offset_z_mm': 10}}, 'Locked geometry')
    released = core('project.geometry', {'document': locked, 'constraints': {'mode': 'reach_stack'}})['document']
    assert released['frame']['geometry'] == locked['frame']['geometry']
    moved = core('assembly.front_end', {'document': released, 'changes': {'hand_offset_z_mm': 10}})['document']
    assert moved['frame']['geometry'] == released['frame']['geometry']
    assert moved['front_end']['hand_offset_z_mm'] == 10
