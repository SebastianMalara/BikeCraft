import math

import pytest

from bikecraft import native_runtime, reference_engine
from bikecraft.steering import signed_section_distance


def reference_run(operation, payload):
    response = reference_engine.execute({'contract_version': 1, 'operation': operation, 'payload': payload})
    if not response['ok']:
        raise ValueError(response['errors'])
    return response['result']


@pytest.fixture(params=[reference_run, native_runtime.run], ids=['reference', 'native'])
def core(request):
    return request.param


def frame(core):
    return core('project.new', {'preset': 'road'})['document']


def subtract(a, b):
    return [x-y for x,y in zip(a,b)]


def dot(a, b):
    return sum(x*y for x,y in zip(a,b))


def test_rotation_preserves_rigid_datums_and_cylinders(core):
    doc = core('assembly.front_end', {'document': frame(core)})['document']
    zero = core('project.steering', {'document': doc})
    right = core('project.steering', {'document': doc, 'angle_deg': 35})
    left = core('project.steering', {'document': doc, 'angle_deg': -35})
    assert right['rear_axle_mm'] == zero['rear_axle_mm']
    assert not zero['feet'] and zero['sweep'] is None
    origin, axis = zero['axis_origin_mm'], zero['axis']
    v = subtract(zero['front_axle_mm'], origin)
    moved = subtract(right['front_axle_mm'], origin)
    assert dot(moved, axis) == pytest.approx(dot(v, axis))
    assert math.hypot(*moved) == pytest.approx(math.hypot(*v))
    assert moved[1] == pytest.approx((axis[2]*v[0]-axis[0]*v[2])*math.sin(math.radians(35)))
    assert left['front_axle_mm'] == pytest.approx([right['front_axle_mm'][0], -right['front_axle_mm'][1], right['front_axle_mm'][2]])
    assert right['front_axis'][1] == pytest.approx(math.cos(math.radians(35)))
    for before, after in zip(zero['front_end_primitives'], right['front_end_primitives']):
        assert after['id'] == before['id'] and after['diameter_mm'] == before['diameter_mm']
        assert math.dist(after['start_mm'], after['end_mm']) == pytest.approx(math.dist(before['start_mm'], before['end_mm']))
    assert right['front_end_datums_mm']['front_axle'] == right['front_axle_mm']


def test_overlap_witness_and_sweep_bound(core):
    doc = core('assembly.drivetrain', {'document': frame(core), 'changes': {'pedal_fit': {
        'right': {'length_mm': 300, 'fore_aft_mm': 150}}}})['document']
    r = core('project.steering', {'document': doc, 'angle_deg': 20, 'step_deg': 10})
    row = r['feet']['right']
    assert row['status'] == 'overlap' and row['upper_mm'] < 0
    assert row['lower_mm'] <= row['upper_mm']
    solved = core('assembly.solve', {'document': doc})
    wheel = solved['wheels']['front']
    local = subtract(row['witness_mm'], r['front_axle_mm'])
    lateral = dot(local, r['front_axis'])
    radial = math.sqrt(dot(local,local)-lateral*lateral)
    # Independently check the witness against the half-planes of the convex tire section.
    profile = wheel['profiles']['tire']
    signs = [(b[0]-a[0])*(radial-a[1])-(b[1]-a[1])*(lateral-a[0])
             for a,b in zip(profile,profile[1:]+profile[:1])]
    assert min(signs) > 0 or max(signs) < 0
    angles = [sample['angle_deg'] for sample in r['sweep']['samples']]
    assert angles == list(range(-70,71,10))
    sweep = r['sweep']['feet']['right']
    assert sweep['status'] == 'overlap' and sweep['worst_sample_deg'] == 20
    assert sweep['lower_mm'] <= min(s['feet']['right']['lower_mm'] for s in r['sweep']['samples'])
    off_grid = core('project.steering', {'document': doc, 'angle_deg': 23})['feet']['right']
    assert sweep['lower_mm'] <= off_grid['upper_mm']
    clear = core('project.steering', {'document': doc, 'angle_deg': 45})['feet']['right']
    assert clear['status'] == 'separated' and clear['lower_mm'] > 0


def test_missing_shoe_and_invalid_options(core):
    doc = frame(core)
    report = core('project.steering', {'document': doc, 'step_deg': 8})
    assert report['sweep']['step_deg'] == pytest.approx(70/9)
    assert report['sweep']['samples'] == [] and report['feet'] == {}
    for option in ({'angle_deg': 71}, {'angle_deg': True}, {'step_deg': 0}, {'tolerance_mm': .1}):
        with pytest.raises(ValueError):
            core('project.steering', {'document': doc, **option})


def test_section_distance_has_known_sign_and_diagonal():
    profile = [(-12, 300), (12, 300), (12, 310), (-12, 310)]
    assert signed_section_distance((0, 306), profile) == -4
    assert signed_section_distance((15, 314), profile) == 5
    assert signed_section_distance((12, 305), profile) == 0
