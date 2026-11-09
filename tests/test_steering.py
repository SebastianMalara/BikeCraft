import json
import math
from pathlib import Path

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


def test_front_study_bounds_and_rigid_pair(core):
    bare = frame(core)
    no_crown = core('project.steering', {'document': bare, 'analysis': 'front', 'angle_deg': 110})
    assert set(no_crown['front_clearances']) == {'tire_to_down_tube'}
    assert set(no_crown['front_vertices_mm']) == {'down_tube'}
    for analysis, angle in [('front', 111), ('toe', 90), ('other', 0)]:
        with pytest.raises(ValueError):
            core('project.steering', {'document': bare, 'analysis': analysis, 'angle_deg': angle})

    mounted = core('assembly.front_end', {'document': bare})['document']
    straight = core('project.steering', {'document': mounted, 'analysis': 'front'})
    turned = core('project.steering', {'document': mounted, 'analysis': 'front', 'angle_deg': 97, 'step_deg': 22})
    pairs = {'tire_to_down_tube', 'crown_to_down_tube', 'crown_to_tire'}
    assert turned['down_tube_basis'] == 'straight_ellipse'
    assert set(turned['front_clearances']) == pairs
    assert [r['angle_deg'] for r in turned['sweep']['samples']] == list(range(-110, 111, 22))
    assert set(turned['sweep']['front_clearances']) == pairs - {'crown_to_tire'}
    assert straight['front_clearances']['crown_to_down_tube']['status'] == 'separated'
    assert turned['front_clearances']['crown_to_down_tube']['status'] == 'overlap'
    for pair, row in turned['front_clearances'].items():
        assert row['lower_mm'] <= row['upper_mm']
        if pair in turned['sweep']['front_clearances']:
            assert turned['sweep']['front_clearances'][pair]['lower_mm'] <= row['upper_mm']
    a, b = [r['front_clearances']['crown_to_tire'] for r in (straight, turned)]
    assert (a['lower_mm'], a['upper_mm']) == pytest.approx((b['lower_mm'], b['upper_mm']))
    assert math.dist(a['witness_mm'], b['witness_mm']) > 1
    assert math.dist(a['witness_mm'], straight['front_axle_mm']) == pytest.approx(
        math.dist(b['witness_mm'], turned['front_axle_mm']))


def test_cylinder_distance_has_known_sign_and_corner():
    from bikecraft.front_clearance import cylinder_distance

    assert cylinder_distance([3, 0, 6], [0, 0, 0], [0, 0, 1], 10, 4) == -1
    assert cylinder_distance([7, 0, 14], [0, 0, 0], [0, 0, 1], 10, 4) == 5


def test_fork_travel_finds_overlap_between_clear_endpoints():
    core = native_runtime.run
    original = frame(core)
    document = core('assembly.front_end', {'document': original, 'changes': {
        'suspension': {'travel_mm': 100, 'compression_mm': 23.5}}})['document']
    mounted = core('assembly.solve', {'document': document})
    result = core('project.fork_travel', {'document': document, 'max_step_mm': 25})
    samples = result['samples']
    assert [row['compression_mm'] for row in samples] == [0, 23.5, 25, 50, 75, 100]
    assert document['frame'] == original
    assert samples[result['configured_sample_index']]['front_axle_mm'] == mounted['geometry']['points']['front_axle']
    assert subtract(samples[-1]['front_axle_mm'], samples[0]['front_axle_mm']) == pytest.approx(
        [100 * axis for axis in mounted['geometry']['steering_axis']])
    assert samples[0]['fork_path_mm'][0] == samples[-1]['fork_path_mm'][0]
    assert subtract(samples[-1]['fork_path_mm'][2], samples[-1]['fork_path_mm'][1]) == pytest.approx(
        subtract(samples[0]['fork_path_mm'][2], samples[0]['fork_path_mm'][1]))

    pair = 'crown_to_tire'
    assert samples[0]['clearances'][pair]['status'] == samples[-1]['clearances'][pair]['status'] == 'separated'
    fine = core('project.fork_travel', {'document': document, 'max_step_mm': 2.5})
    for name, interval in fine['clearances'].items():
        assert result['clearances'][name]['lower_mm'] <= interval['upper_mm']
    interval = fine['clearances'][pair]
    assert interval['status'] == 'overlap'
    sample = fine['samples'][interval['worst_sample_index']]
    assert 0 < sample['compression_mm'] < 100
    witness = sample['clearances'][pair]['witness_mm']
    x, y, z = subtract(witness, sample['front_axle_mm'])
    profile = mounted['wheels']['front']['profiles']['tire']
    assert signed_section_distance((y, math.hypot(x, z)), profile) == pytest.approx(interval['upper_mm'], abs=1e-6)


def test_fork_travel_at_a_fixed_steering_angle():
    core = native_runtime.run
    document = core('assembly.front_end', {'document': frame(core), 'changes': {
        'suspension': {'travel_mm': 100, 'compression_mm': 23.5}}})['document']
    request = {'document': document, 'max_step_mm': 25}
    straight = core('project.fork_travel', request)
    assert core('project.fork_travel', {**request, 'steering_angle_deg': 0}) == straight
    turned = core('project.fork_travel', {**request, 'steering_angle_deg': 32})
    opposite = core('project.fork_travel', {**request, 'steering_angle_deg': -32})
    pose = core('project.steering', {'document': document, 'analysis': 'front', 'angle_deg': 32})
    sample = turned['samples'][turned['configured_sample_index']]
    assert turned['steering_angle_deg'] == 32
    assert sample['front_axle_mm'] == pytest.approx(pose['front_axle_mm'])
    assert sample['fork_path_mm'][0] == pytest.approx(pose['fork_crown_mm'])
    tire_offsets = turned['tire_outline_offsets_mm']
    for actual, offset in zip(pose['tire_vertices_mm'], tire_offsets, strict=True):
        assert subtract(actual, sample['front_axle_mm']) == pytest.approx(offset, abs=1e-9)
    assert subtract(turned['samples'][-1]['front_axle_mm'], turned['samples'][0]['front_axle_mm']) == pytest.approx(
        [100 * axis for axis in pose['axis']])
    for pair, result in sample['clearances'].items():
        for key in ('lower_mm','upper_mm'):
            assert result[key] == pytest.approx(pose['front_clearances'][pair][key], abs=1e-7)
    for a, b in zip(turned['samples'], opposite['samples'], strict=True):
        x, y, z = a['front_axle_mm']
        assert b['front_axle_mm'] == pytest.approx([x, -y, z])
    assert straight['clearances']['crown_to_tire'] == turned['clearances']['crown_to_tire']
    with pytest.raises(native_runtime.NativeCoreError, match='steering_angle_deg'):
        core('project.fork_travel', {**request, 'steering_angle_deg': 111})


@pytest.mark.parametrize('widths,basis', [((44, 44), 'straight_ellipse'), ((44, 51), 'bounded_profile_envelope')])
def test_down_tube_basis(core, widths, basis):
    document = frame(core)
    document['geometry']['tube_overrides'] = {'down_tube': {
        'source': 'Synthetic study tube', 'stock_length_mm': 1000, 'roll_deg': 20,
        'stations': [{'s_mm': s, 'kind': 'oval', 'width_mm': w, 'height_mm': 34, 'wall_mm': 1.2}
                     for s, w in zip((0, 1000), widths)],
    }}
    result = core('project.steering', {'document': document, 'analysis': 'front'})
    assert result['down_tube_basis'] == basis
    row = result['front_clearances']['tire_to_down_tube']
    assert row['lower_mm'] <= row['upper_mm']


def test_mounted_steering_distinguishes_overlap_from_angular_uncertainty(core):
    doc = core('assembly.front_end', {'document': frame(core), 'changes': {
        'handlebar_width_mm': 220}})['document']
    doc = core('assembly.accessories', {'document': doc, 'mounts': [
        {'id': 'water', 'tube': 'head_tube', 'distance_mm': 10, 'clock_deg': 0,
         'bottle_diameter_mm': 140, 'bottle_offset_mm': -80},
        {'id': 'fork', 'tube': 'fork_left'},
    ]})['document']
    request = {'document': doc, 'analysis': 'mounted', 'step_deg': 35, 'mounted_clearance': {
        'left': {'hand_radius_mm': 70, 'lever': {
            'start_offset_mm': [0, 0, -110], 'end_offset_mm': [0, 0, -190], 'radius_mm': 8,
        }},
    }}
    report = core('project.steering', request)
    hand = 'hand_left:water_bottle'
    lever = 'lever_left:water_bottle'
    assert set(report['mounted_clearances']) == {hand, lever}
    overlap = report['mounted_clearances'][lever]
    assert overlap['status'] == 'overlap'
    assert overlap['lower_mm'] <= overlap['upper_mm'] < -8
    assert overlap['witness_radius_mm'] == 8

    sweep = report['sweep']
    assert [sample['angle_deg'] for sample in sweep['samples']] == [-70, -35, 0, 35, 70]
    assert all(sample['mounted_clearances'][hand]['status'] == 'separated' for sample in sweep['samples'])
    assert sweep['mounted_clearances'][hand]['status'] == 'indeterminate'
    assert sweep['mounted_clearances'][hand]['worst_sample_deg'] == 0
    assert sweep['mounted_clearances'][lever]['status'] == 'overlap'

    turned = core('project.steering', {**request, 'angle_deg': 15, 'step_deg': None})
    zero_hand, zero_lever = report['moving_shapes']
    turned_hand, turned_lever = turned['moving_shapes']
    assert turned['sweep'] is None
    assert turned_hand['start_mm'] != pytest.approx(zero_hand['start_mm'])
    assert math.dist(turned_lever['start_mm'], turned_lever['end_mm']) == pytest.approx(
        math.dist(zero_lever['start_mm'], zero_lever['end_mm']))
    for pair in (hand, lever):
        assert sweep['mounted_clearances'][pair]['lower_mm'] <= turned['mounted_clearances'][pair]['upper_mm']
    assert core('document.normalize', {'document': doc})['document'] == doc


def test_mounted_steering_requires_explicit_geometry_and_cockpit(core):
    doc = frame(core)
    hand = {'left': {'hand_radius_mm': 30}}
    with pytest.raises(ValueError, match='fitted cockpit'):
        core('project.steering', {'document': doc, 'analysis': 'mounted', 'mounted_clearance': hand})
    with pytest.raises(ValueError, match='require mounted analysis'):
        core('project.steering', {'document': doc, 'mounted_clearance': hand})

    doc = core('assembly.front_end', {'document': doc})['document']
    for invalid in ({}, {'left': {}}, {'left': {'hand_radius_mm': True}}, {'left': {'lever': {
            'start_offset_mm': [0, 0, 0], 'end_offset_mm': [0, 0, 0], 'radius_mm': 3}}}):
        with pytest.raises(ValueError):
            core('project.steering', {'document': doc, 'analysis': 'mounted', 'mounted_clearance': invalid})

    report = core('project.steering', {'document': doc, 'analysis': 'mounted',
                                      'mounted_clearance': hand, 'step_deg': 10})
    assert report['mounted_clearances'] == report['sweep']['mounted_clearances'] == {}
    assert report['sweep']['samples'] == []
    default = core('project.steering', {'document': doc})
    assert default == core('project.steering', {'document': doc, 'analysis': 'toe'})
    assert 'mounted_clearances' not in default


def test_mounted_frame_tubes_report_real_witness_and_conservative_profile(core):
    doc = core('assembly.front_end', {'document': frame(core), 'changes': {
        'handlebar_width_mm': 220}})['document']
    solved = core('assembly.solve', {'document': doc})
    hand = solved['front_end']['datums']['hand_left']

    def request(document, lateral, **targets):
        return core('project.steering', {'document': document, 'analysis': 'mounted',
            'step_deg': 35, 'mounted_clearance': {
                **targets,
                'left': {'lever': {'start_offset_mm': subtract([350, lateral, 528], hand),
                                   'end_offset_mm': subtract([370, lateral, 528], hand), 'radius_mm': 8}},
            },
        })

    baseline = request(doc, 0)
    assert baseline['mounted_clearances'] == baseline['sweep']['mounted_clearances'] == {}
    report = request(doc, 0, include_frame_tubes=True)
    rows = report['mounted_clearances']
    assert set(rows) == {'lever_left:top_tube', 'lever_left:down_tube', 'lever_left:head_tube'}
    top = rows['lever_left:top_tube']
    assert top['status'] == 'overlap'
    assert top['fixed_basis'] == 'straight_ellipse'
    assert top['lower_mm'] <= top['upper_mm'] < 0
    assert rows['lever_left:down_tube']['status'] == 'separated'

    x, y, z = top['witness_mm']
    assert math.dist([x, y, z], [min(max(x, 350), 370), 0, 528]) - 8 == pytest.approx(
        top['upper_mm'], abs=1e-6)
    tube = solved['geometry']['tubes']['top_tube']
    tangent = subtract(tube['end'], tube['start'])
    offset = subtract(top['witness_mm'], tube['start'])
    station = dot(offset, tangent) / dot(tangent, tangent)
    assert 0 < station < 1
    assert math.dist(offset, [station * component for component in tangent]) < tube['stock']['od'] / 2

    doc['frame']['geometry']['tube_overrides'] = {'top_tube': {
        'source': 'Narrow tapered oval', 'stock_length_mm': 1000,
        'stations': [{'s_mm': s, 'kind': 'oval', 'width_mm': 16, 'height_mm': h, 'wall_mm': 1.2}
                     for s, h in [(0, 85), (1000, 95)]],
    }}
    shaped = request(doc, 30, include_frame_tubes=True)
    top = shaped['mounted_clearances']['lever_left:top_tube']
    # The capsule lies at Y ≥ 22 mm while the tube stays within ±8 mm at zero steer.
    # The conservative spatial lower bound still cannot prove separation.
    assert top['fixed_basis'] == 'bounded_profile_envelope'
    assert top['status'] == 'indeterminate'
    assert top['lower_mm'] < 0 < top['upper_mm']
    assert not top['within_tolerance']
    assert shaped['sweep']['mounted_clearances']['lever_left:top_tube']['status'] == 'indeterminate'
    with pytest.raises(ValueError):
        request(doc, 30, include_frame_tubes='true')


def test_mounted_steering_ignores_absent_top_tube(core):
    step_through = json.loads(Path('examples/step-through-study.json').read_text())
    doc = core('assembly.front_end', {'document':step_through})['document']
    report = core('project.steering', {'document':doc, 'analysis':'mounted', 'step_deg':35,
        'mounted_clearance':{'include_frame_tubes':True, 'left':{'hand_radius_mm':40}}})
    assert set(report['mounted_clearances']) == {'hand_left:down_tube', 'hand_left:head_tube'}
    assert set(report['sweep']['mounted_clearances']) == {'hand_left:down_tube', 'hand_left:head_tube'}


@pytest.mark.parametrize('upper_od', [52, 46], ids=['cylinder', 'taper'])
def test_mounted_head_tube_witness_and_bounds(core, upper_od):
    doc = core('assembly.front_end', {'document': frame(core), 'changes': {
        'handlebar_width_mm': 220}})['document']
    doc['frame']['geometry']['head_od'] = 52
    doc['frame']['geometry']['head_upper_od'] = upper_od
    solved = core('assembly.solve', {'document': doc})
    bottom = solved['geometry']['points']['head_bottom']
    top = solved['geometry']['points']['head_top']
    midpoint = [(a + b) / 2 for a, b in zip(bottom, top)]
    hand = solved['front_end']['datums']['hand_left']
    def report(y):
        start = [midpoint[0], y, midpoint[2]]
        end = [midpoint[0] + 10, y, midpoint[2]]
        return core('project.steering', {'document':doc, 'analysis':'mounted', 'step_deg':35,
            'mounted_clearance':{'include_frame_tubes':True, 'left':{'lever':{
                'start_offset_mm':subtract(start, hand), 'end_offset_mm':subtract(end, hand), 'radius_mm':8}}}})
    overlap = report(0)
    row = overlap['mounted_clearances']['lever_left:head_tube']
    assert row['status'] == 'overlap' and row['lower_mm'] <= row['upper_mm'] < 0
    assert row['fixed_basis'] == ('straight_ellipse' if upper_od == 52 else 'bounded_profile_envelope')
    axis = subtract(top, bottom)
    offset = subtract(row['witness_mm'], bottom)
    station = dot(offset, axis) / dot(axis, axis)
    radial = math.dist(offset, [station * component for component in axis])
    assert 0 <= station <= 1
    assert radial <= (52 + station * (upper_od - 52)) / 2 + 1e-6
    # Independently check that the reported upper bound is witnessed by the
    # actual capsule at this point, not by the enclosing taper approximation.
    witness = row['witness_mm']
    capsule_start = [midpoint[0], 0, midpoint[2]]
    capsule_end = [midpoint[0] + 10, 0, midpoint[2]]
    capsule_axis = subtract(capsule_end, capsule_start)
    projection = max(0, min(1, dot(subtract(witness, capsule_start), capsule_axis) / dot(capsule_axis, capsule_axis)))
    closest = [a + projection * d for a, d in zip(capsule_start, capsule_axis)]
    assert row['upper_mm'] == pytest.approx(math.dist(witness, closest) - 8, abs=1e-6)
    sweep = overlap['sweep']['mounted_clearances']['lever_left:head_tube']
    assert sweep['lower_mm'] <= row['upper_mm']
    separated = report(100)['mounted_clearances']['lever_left:head_tube']
    assert separated['status'] == 'separated' and separated['lower_mm'] > 0


def test_mounted_head_tube_native_reference_parity():
    doc = reference_run('assembly.front_end', {'document': frame(reference_run), 'changes': {
        'handlebar_width_mm': 220}})['document']
    doc['frame']['geometry'].update(head_od=52, head_upper_od=46)
    payload = {'document':doc, 'analysis':'mounted', 'angle_deg':27, 'step_deg':35,
               'mounted_clearance':{'include_frame_tubes':True, 'left':{'hand_radius_mm':70}}}
    py = reference_run('project.steering', payload)
    native = native_runtime.run('project.steering', payload)
    for group in ('mounted_clearances',):
        for key in py[group]:
            a, b = py[group][key], native[group][key]
            assert a['status'] == b['status']
            assert a['lower_mm'] == pytest.approx(b['lower_mm'], abs=1e-6)
            assert a['upper_mm'] == pytest.approx(b['upper_mm'], abs=1e-6)
    a = py['sweep']['mounted_clearances']['hand_left:head_tube']
    b = native['sweep']['mounted_clearances']['hand_left:head_tube']
    assert a['status'] == b['status']
    assert a['lower_mm'] == pytest.approx(b['lower_mm'], abs=1e-6)
    assert a['upper_mm'] == pytest.approx(b['upper_mm'], abs=1e-6)


def test_mounted_frame_bag_bounds_and_sweep(core):
    doc = core('assembly.front_end', {'document': frame(core), 'changes': {
        'handlebar_width_mm': 220}})['document']
    hand = core('assembly.solve', {'document': doc})['front_end']['datums']['hand_left']
    x, _, z = hand
    outline = [[x-50, z-50], [x+50, z-50], [x+50, z+50], [x-50, z+50]]
    def bag(width):
        return core('assembly.cargo', {'document': doc, 'changes': {
            'frame_bag': {'outline_mm': outline, 'width_mm': width}}})['document']
    request = {'analysis': 'mounted', 'step_deg': 35,
               'mounted_clearance': {'include_frame_bag': True, 'left': {'hand_radius_mm': 70,
                   'lever': {'start_offset_mm': [-20, 0, 0], 'end_offset_mm': [20, 0, 0],
                             'radius_mm': 8}}}}
    key = 'hand_left:frame_bag'
    baseline = core('project.steering', {'document': doc, **request})
    assert key not in baseline['mounted_clearances']
    wide = bag(220)
    old_request = {**request, 'mounted_clearance': {'left': {'hand_radius_mm': 70}}}
    assert key not in core('project.steering', {'document': wide, **old_request})['mounted_clearances']
    report = core('project.steering', {'document': wide, **request})
    row = report['mounted_clearances'][key]
    # The datum lies on the prism's lateral face, 50 mm from its side edges.
    assert row['lower_mm'] <= -70 <= row['upper_mm']
    assert row['status'] == 'overlap' and row['fixed_basis'] == 'extruded_outline'
    lever = report['mounted_clearances']['lever_left:frame_bag']
    assert lever['lower_mm'] <= -8 <= lever['upper_mm']
    assert lever['status'] == 'overlap'
    assert report['sweep']['mounted_clearances'][key]['status'] == 'overlap'
    off_grid = core('project.steering', {'document': wide, **request, 'angle_deg': 17, 'step_deg': None})
    assert report['sweep']['mounted_clearances'][key]['lower_mm'] <= off_grid['mounted_clearances'][key]['upper_mm']
    tangent = core('project.steering', {'document': bag(80), **request})['mounted_clearances'][key]
    assert tangent['lower_mm'] <= 0 <= tangent['upper_mm']
    assert tangent['status'] == 'indeterminate'
    narrow = core('project.steering', {'document': bag(20), **request})['mounted_clearances'][key]
    assert narrow['status'] == 'separated' and narrow['lower_mm'] > 0
    assert core('document.normalize', {'document': wide})['document'] == wide


def test_frame_bag_clearance_cli(tmp_path):
    import subprocess
    import sys

    doc = reference_run('assembly.front_end', {'document': frame(reference_run)})['document']
    doc = reference_run('assembly.cargo', {'document': doc, 'changes': {'frame_bag': {}}})['document']
    project, controls = tmp_path / 'project.json', tmp_path / 'controls.json'
    project.write_text(json.dumps(doc))
    controls.write_text(json.dumps({'include_frame_bag': True, 'left': {'hand_radius_mm': 30}}))
    result = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'steering', str(project),
                             '--analysis', 'mounted', '--mounted-clearance', str(controls)],
                            capture_output=True, text=True, check=True)
    assert json.loads(result.stdout)['mounted_clearances']['hand_left:frame_bag']['fixed_basis'] == 'extruded_outline'


def test_mounted_frame_pump_witness_and_sweep(core):
    doc = core('assembly.front_end', {'document': frame(core), 'changes': {'handlebar_width_mm': 220}})['document']
    doc = core('assembly.pump', {'document': doc, 'changes': {'reference': 'end', 'distance_mm': 10}})['document']
    solved = core('assembly.solve', {'document': doc})
    pump = solved['pump']['primitives']
    hand = solved['front_end']['datums']['hand_left']
    barrel = next(p for p in pump if p['id'] == 'barrel')
    center = [(a + b)/2 for a,b in zip(barrel['start_mm'], barrel['end_mm'])]
    target = subtract(center, hand)
    # The declared lever crosses the barrel axis. Its 8 mm spherical witness
    # has strictly negative clearance, independently of the solver's bounds.
    start, end = target.copy(), target.copy()
    start[0] -= 2
    end[0] += 2
    config = {'include_frame_pump': True, 'left': {'lever': {
        'start_offset_mm': start, 'end_offset_mm': end, 'radius_mm': 8}}}
    req = {'document': doc, 'analysis': 'mounted', 'mounted_clearance': config}
    report = core('project.steering', {**req, 'step_deg': 35})
    row = report['mounted_clearances']['lever_left:frame_pump']
    assert row['fixed_basis'] == 'installed_cylinders'
    assert row['status'] == 'overlap' and row['upper_mm'] < 0
    witness = row['witness_center_mm']
    # Independently verify the returned sphere intersects a finite installed cylinder.
    def cylinder_sdf(part):
        base, end = part['start_mm'], part['end_mm']
        axis = subtract(end, base)
        length = math.dist(base, end)
        axis = [v / length for v in axis]
        v = subtract(witness, base)
        axial = dot(v, axis)
        radial = math.sqrt(sum((a - axial*b)**2 for a, b in zip(v, axis))) - part['diameter_mm']/2
        cap = max(-axial, axial-length)
        return math.hypot(max(radial, 0), max(cap, 0)) + min(max(radial, cap), 0)
    assert min(cylinder_sdf(part) for part in pump) < row['witness_radius_mm']
    assert report['sweep']['mounted_clearances']['lever_left:frame_pump']['status'] == 'overlap'
    off_grid = core('project.steering', {**req, 'angle_deg': 13})
    assert report['sweep']['mounted_clearances']['lever_left:frame_pump']['lower_mm'] <= off_grid['mounted_clearances']['lever_left:frame_pump']['upper_mm']
    req['mounted_clearance']['include_frame_pump'] = False
    assert 'lever_left:frame_pump' not in core('project.steering', req)['mounted_clearances']
    clear = core('project.steering', {'document': doc, 'analysis': 'mounted',
        'mounted_clearance': {'include_frame_pump': True, 'left': {'hand_radius_mm': 5}}})
    assert clear['mounted_clearances']['hand_left:frame_pump']['status'] == 'separated'
    without = core('assembly.pump', {'document': doc, 'changes': None})['document']
    absent = core('project.steering', {'document': without, 'analysis': 'mounted',
        'mounted_clearance': {'include_frame_pump': True, 'left': {'hand_radius_mm': 5}}})
    assert 'hand_left:frame_pump' not in absent['mounted_clearances']


@pytest.mark.asyncio
async def test_pump_steering_cli_mcp(tmp_path):
    import os
    import subprocess
    import sys
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result
    doc = native_runtime.run('assembly.front_end', {'document': frame(native_runtime.run)})['document']
    doc = native_runtime.run('assembly.pump', {'document': doc, 'changes': {}})['document']
    config = {'include_frame_pump': True, 'left': {'hand_radius_mm': 30}}
    project, controls = tmp_path/'project.json', tmp_path/'controls.json'
    project.write_text(json.dumps(doc))
    controls.write_text(json.dumps(config))
    cli = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'steering', str(project),
                          '--analysis', 'mounted', '--mounted-clearance', str(controls)],
                         capture_output=True, text=True, check=True)
    expected = json.loads(cli.stdout)
    assert expected['mounted_clearances']['hand_left:frame_pump']['fixed_basis'] == 'installed_cylinders'
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=dict(os.environ))
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            result = await session.call_tool('project_steering', {'document': doc, 'analysis': 'mounted', 'mounted_clearance': config})
            assert not result.isError
            assert decode_result(result) == expected


@pytest.mark.asyncio
async def test_same_saved_steering_pose_checks_bike_hand_lever_and_mounted_pump(tmp_path):
    import os
    import subprocess
    import sys
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result

    doc = native_runtime.run('assembly.front_end', {'document': frame(native_runtime.run), 'changes': {
        'handlebar_width_mm': 220, 'suspension': {'travel_mm': 100, 'compression_mm': 23.5}}})['document']
    doc = native_runtime.run('assembly.pump', {'document': doc, 'changes': {
        'reference': 'end', 'distance_mm': 10}})['document']
    original = json.dumps(doc)
    config = {'include_frame_tubes': True, 'include_frame_pump': True, 'left': {
        'hand_radius_mm': 5, 'lever': {'start_offset_mm': [-144.42, -73.5, -171.08],
                                      'end_offset_mm': [-140.58, -74.62, -171.13], 'radius_mm': 8}}}
    project, controls = tmp_path/'project.json', tmp_path/'controls.json'
    project.write_text(original)
    controls.write_text(json.dumps(config))
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    command = [sys.executable, '-m', 'bikecraft.cli', 'steering', str(project), '--angle-deg', '17']
    front = json.loads(subprocess.check_output([*command, '--analysis', 'front'], env=env, text=True))
    mounted = json.loads(subprocess.check_output([*command, '--analysis', 'mounted',
                                                  '--mounted-clearance', str(controls)], env=env, text=True))
    assert front['angle_deg'] == mounted['angle_deg'] == 17
    assert front['axis'] == mounted['axis']
    assert front['axis_origin_mm'] == mounted['axis_origin_mm']
    assert front['front_clearances']['tire_to_down_tube']['status'] == 'separated'

    grid = native_runtime.run('project.fork_steering_envelope', {'document': doc, 'from_deg': 17,
        'to_deg': 22, 'max_step_deg': 5, 'max_step_mm': 25})
    saved_compression = grid['compression_samples_mm'].index(23.5)
    assert grid['angles'][0] == 17
    assert grid['grid'][0][saved_compression]['clearance'] == front['front_clearances']['tire_to_down_tube']

    pairs = mounted['mounted_clearances']
    assert pairs['hand_left:head_tube']['status'] == 'separated'
    assert pairs['lever_left:top_tube']['status'] == 'separated'
    assert pairs['hand_left:frame_pump']['status'] == 'separated'
    row = pairs['lever_left:frame_pump']
    assert row['status'] == 'overlap' and row['upper_mm'] < 0
    assert row['fixed_basis'] == 'installed_cylinders'

    # A point on the rotated lever centreline is inside the installed pump
    # barrel by direct axial and radial projection, independent of the bounds.
    solved = native_runtime.run('assembly.solve', {'document': doc})
    barrel = next(part for part in solved['pump']['primitives'] if part['id'] == 'barrel')
    lever = next(part for part in mounted['moving_shapes'] if part['id'] == 'lever_left')
    midpoint = [(a+b)/2 for a, b in zip(lever['start_mm'], lever['end_mm'])]
    axis = [x / math.dist(barrel['start_mm'], barrel['end_mm'])
            for x in subtract(barrel['end_mm'], barrel['start_mm'])]
    relative = subtract(midpoint, barrel['start_mm'])
    along = dot(relative, axis)
    assert 0 < along < math.dist(barrel['start_mm'], barrel['end_mm'])
    assert math.hypot(*(v-along*u for v, u in zip(relative, axis))) < barrel['diameter_mm']/2

    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            for analysis, extra, expected in (('front', {}, front),
                    ('mounted', {'mounted_clearance': config}, mounted)):
                response = await session.call_tool('project_steering', {
                    'document': doc, 'angle_deg': 17, 'analysis': analysis, **extra})
                assert not response.isError
                assert decode_result(response) == expected
    assert project.read_text() == original == json.dumps(doc)
