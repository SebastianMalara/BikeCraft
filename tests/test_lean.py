import math

import pytest

from bikecraft import native_runtime, reference_engine


def reference_run(operation, payload):
    response = reference_engine.execute({'contract_version': 1, 'operation': operation, 'payload': payload})
    if not response['ok']:
        raise ValueError(response['errors'])
    return response['result']


@pytest.fixture(params=[reference_run, native_runtime.run], ids=['reference', 'native'])
def core(request):
    return request.param


def road(core):
    return core('project.new', {'preset': 'road'})['document']


def test_first_contact_and_mirror(core):
    doc = core('assembly.drivetrain', {'document': road(core)})['document']
    base = core('assembly.solve', {'document': doc})
    upright = core('project.lean', {'document': doc})
    assert upright['bb_height_mm'] == pytest.approx(base['ground']['bb_height_mm'])
    crank = next(part for part in base['drivetrain']['primitives'] if part['id'] == 'pedal_right')
    pitch = math.radians(base['ground']['pitch_deg'])
    length, _, thickness = crank['dimensions_mm']
    expected = base['ground']['pedal_axle_height_mm'] - (abs(math.sin(pitch)) * length + abs(math.cos(pitch)) * thickness) / 2
    assert upright['part_clearances_mm']['pedal_right'] == pytest.approx(expected)
    contact = upright['first_contact']
    assert contact['part'] == 'pedal_right'
    # Independently check contact with the projected ground plane on either side.
    angle = contact['angle_deg']
    for side in ('right', 'left'):
        for delta, sign in [(-0.01, 1), (0.01, -1)]:
            pose = core('project.lean', {'document': doc, 'side': side, 'angle_deg': angle + delta})
            assert pose['first_contact']['part'] == f'pedal_{side}'
            assert pose['first_contact']['angle_deg'] == pytest.approx(angle)
            assert sign * pose['part_clearances_mm'][f'pedal_{side}'] > 0
        pose = core('project.lean', {'document': doc, 'side': side, 'angle_deg': angle})
        assert pose['part_clearances_mm'][f'pedal_{side}'] == pytest.approx(0, abs=2e-8)


def test_mixed_tire_tangency_and_current_phase(core):
    mounted = core('assembly.drivetrain', {'document': road(core), 'changes': {'crank_phase_deg': 50}})['document']
    doc = core('project.geometry', {'document': mounted, 'wheel_changes': {
        'front': {'tire_height_mm': 48, 'tire_width_mm': 53},
        'rear': {'tire_height_mm': 32, 'tire_width_mm': 33},
    }})['document']
    base = core('assembly.solve', {'document': doc})
    report = core('project.lean', {'document': doc, 'side': 'left', 'angle_deg': 59, 'phase': 'current'})
    a, p = map(math.radians, (59, report['pitch_deg']))
    n = [math.cos(a) * math.sin(p), -math.sin(a), math.cos(a) * math.cos(p)]
    # Support each revolved tire analytically and verify the two planes agree.
    planes = [
        sum(x * y for x, y in zip(n, wheel['center_mm']))
        + min(n[1] * y - math.cos(a) * r for y, r in wheel['profiles']['tire'])
        for wheel in base['wheels'].values()
    ]
    assert planes[0] == pytest.approx(planes[1], abs=1e-9)
    assert report['bb_height_mm'] == pytest.approx(-planes[0])
    for section in report['tire_sections_yz_mm'].values():
        assert min(z for _, z in section) == pytest.approx(0, abs=1e-9)
    pedal = next(part for part in base['drivetrain']['primitives'] if part['id'] == 'pedal_left')
    expected = sum(x * y for x, y in zip(n, pedal['center_mm'])) - planes[0]
    expected -= sum(abs(x) * d / 2 for x, d in zip(n, pedal['dimensions_mm']))
    assert report['part_clearances_mm']['pedal_left'] == pytest.approx(expected)


def test_bare_and_invalid_options(core):
    doc = road(core)
    report = core('project.lean', {'document': doc, 'angle_deg': 80})
    assert not report['has_drivetrain']
    assert report['first_contact'] is None and report['part_clearances_mm'] == {}
    for option in ({'angle_deg': -1}, {'angle_deg': True}, {'angle_deg': 81}, {'side': 'both'}, {'phase': 'other'}):
        with pytest.raises(ValueError):
            core('project.lean', {'document': doc, **option})
