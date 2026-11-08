import copy
import math

import pytest

from bikecraft import native_runtime, reference_engine


def reference(operation, payload):
    result = reference_engine.execute({'contract_version': 1, 'operation': operation, 'payload': payload})
    if not result['ok']:
        raise ValueError(result['errors'][0]['message'])
    return result['result']


@pytest.mark.parametrize('run', [native_runtime.run, reference], ids=['native', 'reference'])
def test_sleeve_matches_the_upper_straight_and_survives_removal(run):
    original = run('project.new', {'preset': 'gravel'})['document']
    params = {'length_mm': 60, 'wall_mm': 1.5, 'setback_mm': 8, 'radial_gap_mm': .2}
    edited = run('project.geometry', {'document': original, 'changes': {
        'seat_bend_offset': 15, 'seat_sleeve': params}})['document']
    result = run('frame.solve', {'document': edited})
    sleeve = result['seat_sleeve']
    assert math.dist(sleeve['start_mm'], sleeve['end_mm']) == pytest.approx(60)
    assert math.dist(sleeve['end_mm'], result['points']['seat_top']) == pytest.approx(8)
    corner, top = result['seat_curve']['points'][1:]
    assert sleeve['axis'] == pytest.approx([(b - a) / math.dist(corner, top) for a, b in zip(corner, top)])
    radius = edited['geometry']['seat_od'] / 2 + .2
    assert sleeve['bore_profile_mm'][0] == pytest.approx([0, radius])
    assert sleeve['volume_mm3'] == pytest.approx(math.pi * ((radius + 1.5)**2 - radius**2) * 60)
    locked = run('project.geometry', {'document': edited, 'constraints': {'frame_locked': True}})['document']
    with pytest.raises(ValueError, match='[Ll]ocked'):
        run('project.geometry', {'document': locked, 'changes': {'seat_sleeve': None}})
    with pytest.raises(ValueError, match='upper straight segment'):
        run('project.geometry', {'document': edited, 'changes': {'seat_sleeve': {
            **params, 'length_mm': 300, 'setback_mm': 300}}})
    restored = run('project.geometry', {'document': edited, 'changes': {'seat_sleeve': None}})['document']
    assert 'seat_sleeve' not in restored['geometry']
    assert 'seat_sleeve' not in run('frame.solve', {'document': restored})


@pytest.mark.parametrize('run', [native_runtime.run, reference], ids=['native', 'reference'])
def test_sleeve_bore_follows_reversed_trimmed_stock_and_uses_mounted_tire(run):
    original = run('project.new', {'preset': 'gravel'})['document']
    stock = {'source': 'Taper witness', 'stock_length_mm': 600, 'trim_start_mm': 40, 'reverse': True,
             'stations': [{'s_mm': s, 'kind': 'round', 'width_mm': od, 'height_mm': od, 'wall_mm': .9}
                          for s, od in [(0, 28), (150, 33), (260, 37), (600, 31)]]}
    params = {'length_mm': 100, 'wall_mm': 1, 'setback_mm': 25, 'radial_gap_mm': .15}
    doc = run('project.geometry', {'document': original, 'changes': {
        'seat_length': 450, 'seat_bend_offset': 0, 'tube_overrides': {'seat_tube': stock}, 'seat_sleeve': params,
        'seat_sleeve_lower': params}})['document']
    mounted = run('assembly.front_end', {'document': doc})['document']
    geometry = run('assembly.solve', {'document': mounted})['geometry']
    before = geometry['seat_sleeve']
    lower = geometry['seat_sleeve_lower']
    assert lower['bore_profile_mm'][0] == pytest.approx([0, (31 + 6*65/340)/2 + .15])
    assert lower['bore_profile_mm'][-1] == pytest.approx([100, (31 + 6*165/340)/2 + .15])
    for row, expected in zip(before['bore_profile_mm'], [
        [0, (33 + 4*85/110)/2 + .15], [85, 33/2 + .15], [100, 32.5/2 + .15],
    ], strict=True):
        assert row == pytest.approx(expected)
    tire_height = mounted['wheels']['rear']['tire_height_mm']
    taller = run('project.geometry', {'document': mounted, 'wheel_changes': {
        'rear': {'tire_height_mm': tire_height + 5}}})['document']
    after = run('assembly.solve', {'document': taller})['geometry']['seat_sleeve']
    assert after['rear_disk_gap_mm'] == pytest.approx(before['rear_disk_gap_mm'] - 5)
    nonround = copy.deepcopy(stock)
    for station in nonround['stations']:
        station.update(kind='oval', height_mm=station['height_mm'] + 2)
    with pytest.raises(ValueError, match='requires a circular seat tube'):
        run('project.geometry', {'document': doc, 'changes': {'tube_overrides': {'seat_tube': nonround}}})


@pytest.mark.parametrize('run', [native_runtime.run, reference], ids=['native', 'reference'])
def test_lower_sleeve_uses_bb_datum_and_coexists_with_the_upper(run):
    original = run('project.new', {'preset': 'gravel'})['document']
    upper = {'length_mm': 70, 'wall_mm': 1.5, 'setback_mm': 8}
    lower = {'length_mm': 50, 'wall_mm': 1.2, 'setback_mm': 15}
    edited = run('project.geometry', {'document': original, 'changes': {
        'seat_bend_offset': 15, 'seat_sleeve': upper, 'seat_sleeve_lower': lower}})['document']
    result = run('frame.solve', {'document': edited})
    sleeve = result['seat_sleeve_lower']
    bb, entry = result['seat_curve']['samples'][:2]
    axis = [(b - a) / math.dist(bb, entry) for a, b in zip(bb, entry)]
    assert sleeve['start_mm'] == pytest.approx([a + 15 * u for a, u in zip(bb, axis)])
    assert sleeve['end_mm'] == pytest.approx([a + 65 * u for a, u in zip(bb, axis)])
    assert result['seat_sleeve']['length_mm'] == 70
    with pytest.raises(ValueError, match='lower straight segment'):
        run('project.geometry', {'document': edited, 'changes': {
            'seat_sleeve_lower': {**lower, 'length_mm': 150}}})
    locked = run('project.geometry', {'document': edited, 'constraints': {
        'frame_locked': True}})['document']
    with pytest.raises(ValueError, match='[Ll]ocked'):
        run('project.geometry', {'document': locked, 'changes': {'seat_sleeve_lower': None}})
    cleared = run('project.geometry', {'document': edited, 'changes': {'seat_sleeve_lower': None}})['document']
    assert 'seat_sleeve_lower' not in cleared['geometry']
    assert run('frame.solve', {'document': cleared})['seat_sleeve'] == result['seat_sleeve']
    with pytest.raises(ValueError, match='sleeves overlap'):
        run('project.geometry', {'document': original, 'changes': {
            'seat_length': 440, 'seat_bend_offset': 0,
            'seat_sleeve': {**upper, 'length_mm': 225},
            'seat_sleeve_lower': {**lower, 'length_mm': 225}}})
