"""Independent witnesses for the modeled-solid clearance bounds."""
import math

import pytest

from bikecraft.rear_clearance import _distance, analyze


def stay(points, radius=1):
    return {'diameter_mm': 2*radius,
            'sections': [{'s_mm': s, 'origin_mm': point} for s, point in points]}


def rear(points):
    return {'stays': {name: stay(points) for name in ('chain_left','chain_drive','seat_left','seat_drive')}}


def wheel():
    return {'center_mm': [0, 0, 0], 'profiles': {'tire': [[-2, 10], [-2, 12], [2, 12], [2, 10]]}}


def box(center=(0, 0, 0), name='crank_left'):
    return {'id': name, 'kind': 'oriented_box', 'center_mm': list(center),
            'x_axis': [1,0,0], 'y_axis': [0,1,0], 'z_axis': [0,0,1], 'dimensions_mm': [4,4,4]}


def ring():
    return {'id':'chainring_0','kind':'annulus','center_mm':[0,0,0], 'axis':[0,1,0],
            'inner_radius_mm':5,'outer_radius_mm':10,'thickness_mm':2}


def test_independent_signed_distance_to_tire_ring_and_oriented_box():
    tire = {'kind':'tire','center_mm':[0,0,0], 'profile':wheel()['profiles']['tire']}
    assert _distance([15,0,0], tire) == pytest.approx(3)
    assert _distance([11,0,0], tire) == pytest.approx(-1)
    assert _distance([8,0,0], tire) == pytest.approx(2)
    assert _distance([0,0,0], ring()) == pytest.approx(5)
    assert _distance([7,0,0], ring()) == pytest.approx(-1)
    assert _distance([4,5,0], box()) == pytest.approx(math.sqrt(13))
    rotated = {**box(), 'x_axis':[0,1,0], 'y_axis':[-1,0,0], 'dimensions_mm':[8,4,4]}
    assert _distance([0,6,0], rotated) == pytest.approx(2)


def test_bounds_and_tangent_are_not_mislabeled_clear():
    for x,expected in ((15,'clear'),(13,'inconclusive'),(12.5,'overlap')):
        report = analyze(rear([(0,[x,0,0]),(2,[x,0,2])]), wheel(), None)
        result = report['rows'][0]
        assert result['status'] == expected
        assert result['lower_mm'] == pytest.approx(result['upper_mm']-1)
        assert result['target_id'] == 'rear_tire'
        assert 'conservative envelopes' in report['limitations']


def test_lipschitz_bounds_contain_independent_dense_minimum():
    # Segment parallel to X passes through a box: exact nearest centerline point
    # is x=2 (box face), thus signed distance -1 at center x=1 before stay radius.
    r = rear([(0,[0,0,0]),(2,[2,0,0]),(4,[4,0,0])])
    d = {'primitives':[box(center=(2,0,0))]}
    row = next(x for x in analyze(r,None,d)['rows'] if x['stay_id']=='chain_left' and x['target_id']=='crank_left')
    exact = -3.0  # centerline through box center, inside-depth 2, stay radius 1
    assert row['lower_mm'] <= exact <= row['upper_mm']
    assert row['status'] == 'overlap'


def test_missing_components_remain_unknown_and_side_mapping_is_explicit():
    r = rear([(0,[50,0,0]),(2,[52,0,0])])
    report = analyze(r,None,None)
    assert len(report['rows']) == 10
    assert all(x['status']=='unknown' and x['lower_mm'] is None and x['upper_mm'] is None for x in report['rows'])
    drive={'primitives':[box(center=(50,0,0), name='crank_right'), ring()]}
    rows=analyze(r,None,drive)['rows']
    crank=next(x for x in rows if x['stay_id']=='chain_left' and x['target_id']=='crank_right')
    assert crank['status']=='overlap' and crank['pose']=='current crank phase only'
    pitch=next(x for x in rows if x['target_kind']=='chainring_pitch_proxy')
    assert 'tooth envelope unknown' in pitch['basis']
    moved={'primitives':[box(center=(0,0,0),name='crank_right'),ring()]}
    other=next(x for x in analyze(r,None,moved)['rows'] if x['stay_id']=='chain_left' and x['target_id']=='crank_right')
    assert other['status']=='clear'


def test_crank_phase_changes_modeled_pose_not_all_phase_clearance():
    r = rear([(0,[3,0,0]),(.2,[3,.2,0])])
    horizontal = {'id':'crank_right','kind':'oriented_box','center_mm':[2,0,0],
                  'x_axis':[1,0,0],'y_axis':[0,1,0],'z_axis':[0,0,1],'dimensions_mm':[4,2,2]}
    upright = {**horizontal,'center_mm':[0,0,2], 'x_axis':[0,0,1], 'z_axis':[-1,0,0]}
    def result(primitive):
        return next(x for x in analyze(r,None,{'primitives':[primitive]})['rows']
                    if x['stay_id']=='chain_drive' and x['target_id']=='crank_right')
    assert result(horizontal)['status']=='overlap'
    assert result(upright)['status']=='clear'
    assert result(upright)['pose']=='current crank phase only'


def test_unsampled_overlap_stays_inconclusive_not_clear():
    r = rear([(0,[0,0,0]),(2,[2,0,0])])
    for value in r['stays'].values(): value['diameter_mm'] = .2
    target = {**box(center=(1,0,0), name='crank_right'), 'dimensions_mm':[1,2,2]}
    row = next(x for x in analyze(r,None,{'primitives':[target]})['rows']
               if x['stay_id']=='chain_drive' and x['target_id']=='crank_right')
    assert row['upper_mm'] == pytest.approx(.4)
    assert row['lower_mm'] == pytest.approx(-.6)
    assert row['status'] == 'inconclusive'
    assert row['lower_mm'] <= -.6 <= row['upper_mm']


def test_curved_arc_bound_contains_independent_dense_minimum():
    points = [(10*a, [10*math.cos(a), 0, 10*math.sin(a)])
              for a in (i*math.pi/16 for i in range(9))]
    r = rear(points)
    center = [10*math.cos(math.pi/32), 0, 10*math.sin(math.pi/32)]
    primitive = {**box(center=center, name='crank_right'), 'dimensions_mm':[.2,.2,.2]}
    report = analyze(r,None,{'primitives':[primitive]})
    row = next(x for x in report['rows'] if x['stay_id']=='chain_drive' and x['target_id']=='crank_right')
    assert row['sample_max_interval_mm'] <= 2
    # At the analytical arc midpoint the centerline enters the box center.
    assert row['lower_mm'] <= -1.1 <= row['upper_mm']
    assert row['status'] != 'clear'


@pytest.mark.skipif(__import__('os').environ.get('BIKECRAFT_RUST_INTEGRATION') != '1',
                    reason='Requires the release Rust host')
def test_real_assembly_report_matches_reference_and_tracks_phase():
    import copy
    import json
    from pathlib import Path
    from bikecraft.native_runtime import run
    from bikecraft.reference_engine import execute
    document = json.loads(Path('examples/albarda-custom-assembly.json').read_text())
    document = run('project.rear_triangle', {'document': document})['document']
    document = run('assembly.drivetrain', {'document': document})['document']
    legacy = run('assembly.solve', {'document': document})
    assert 'sprocket_outer_envelopes' not in legacy['drivetrain']
    document['drivetrain']['chainrings'][0]['outer_diameter_mm'] = 180
    document['drivetrain']['cassette'][0]['outer_diameter_mm'] = 48
    document['drivetrain']['chainrings'][0]['bolt_heads'] = {
        'count':4,'bolt_circle_mm':64,'head_diameter_mm':10,'inward_projection_mm':3,
    }
    solved = run('assembly.solve', {'document': document})
    assert solved['drivetrain']['metrics'] == legacy['drivetrain']['metrics']
    solids = solved['drivetrain']['primitives']
    bolts = [part for part in solids if part['id'].startswith('chainring_bolt_')]
    assert [part for part in solids if part not in bolts] == legacy['drivetrain']['primitives']
    assert len(bolts) == 4
    assert bolts[0]['start_mm'] == [32,-46,0]
    assert bolts[0]['end_mm'] == [32,-43,0]
    sweep, = solved['drivetrain']['chainring_bolt_sweeps']
    assert sweep['inner_radius_mm'] == 27 and sweep['outer_radius_mm'] == 37
    assert sweep['center_mm'] == [0,-44.5,0]
    ring_envelope, cog_envelope = solved['drivetrain']['sprocket_outer_envelopes']
    assert ring_envelope['radius_mm'] == 90
    assert ring_envelope['center_mm'] == [0,-47.5,0]
    assert cog_envelope['radius_mm'] == 24
    rear_axle = solved['geometry']['points']['rear_axle']
    assert cog_envelope['center_mm'] == [rear_axle[0],-58,rear_axle[2]]
    report = solved['geometry']['rear_triangle']['clearance']
    targets = [r for r in report['rows'] if r['target_kind']=='sprocket_outer_envelope']
    assert {r['stay_id'] for r in targets if r['target_id']=='chainring_0_outer'} == {'chain_left','chain_drive'}
    assert {r['stay_id'] for r in targets if r['target_id']=='cog_0_outer'} == set(solved['geometry']['rear_triangle']['stays'])
    response = execute({'contract_version': 1, 'operation': 'assembly.solve', 'payload': {'document': document}})
    assert response['ok']
    assert response['result']['drivetrain']['metrics']['selected']['rollout_mm'] == pytest.approx(
        legacy['drivetrain']['metrics']['selected']['rollout_mm'],abs=1e-7)
    reference = response['result']['geometry']['rear_triangle']['clearance']
    assert len(report['rows']) == len(reference['rows'])
    for actual, expected in zip(report['rows'], reference['rows']):
        for field in ('stay_id','target_id','target_kind','status','basis','pose'):
            assert actual[field] == expected[field]
        for field in ('lower_mm','upper_mm','sample_max_interval_mm'):
            if expected[field] is None: assert actual[field] is None
            else: assert actual[field] == pytest.approx(expected[field], abs=1e-7)
        if expected['witness_center_mm'] is None: assert actual['witness_center_mm'] is None
        else: assert actual['witness_center_mm'] == pytest.approx(expected['witness_center_mm'], abs=1e-7)
    changed = copy.deepcopy(document)
    changed['drivetrain']['crank_phase_deg'] = 90
    changed_report = run('assembly.solve', {'document': changed})['geometry']['rear_triangle']['clearance']
    prior = [r['upper_mm'] for r in report['rows'] if r['target_kind']=='crank_proxy']
    after = [r['upper_mm'] for r in changed_report['rows'] if r['target_kind']=='crank_proxy']
    assert prior != pytest.approx(after, abs=1e-6)
    sweeps = [r for r in report['rows'] if r['target_kind']=='crank_sweep']
    assert len(sweeps) == 4
    assert sweeps == [r for r in changed_report['rows'] if r['target_kind']=='crank_sweep']
    bolt_rows = [r for r in report['rows'] if r['target_kind']=='chainring_bolt_sweep']
    assert len(bolt_rows) == 2
    assert bolt_rows == [r for r in changed_report['rows'] if r['target_kind']=='chainring_bolt_sweep']
    shifted = run('assembly.solve', {'document': changed})['drivetrain']['primitives']
    first = next(part for part in shifted if part['id']=='chainring_bolt_0_0')
    assert first['start_mm'] == pytest.approx([0,-46,32])


def test_full_crank_revolution_finds_overlap_behind_a_forward_crank():
    r = rear([(0,[-3,0,0]),(.2,[-3,0,.2])])
    r['stays']['chain_drive'] = stay([(0,[-3,5,0]),(.2,[-3,5,.2])])
    report = analyze(r,None,{'primitives':[box(center=(2,0,0))]})
    rows = {(row['stay_id'], row['target_id']): row for row in report['rows']}
    assert rows['chain_left','crank_left']['status'] == 'clear'
    sweep = rows['chain_left','crank_left_sweep']
    assert sweep['pose'] == 'full crank revolution'
    assert sweep['status'] == 'overlap'
    # The rotated corners reach sqrt(4² + 2²) and the box spans Y = ±2.
    assert sweep['upper_mm'] == pytest.approx(3 - math.sqrt(20) - 1)
    assert sweep['lower_mm'] == pytest.approx(sweep['upper_mm'] - .1)
    assert sweep['witness_center_mm'] == [-3,0,0]
    opposite = rows['chain_drive','crank_left_sweep']
    assert opposite['status'] == 'clear'
    assert opposite['upper_mm'] == pytest.approx(5 - 2 - 1)


def test_declared_tooth_envelope_can_overlap_when_pitch_annulus_is_clear():
    r = rear([(0,[15,0,0]),(2,[15,0,2])])
    pitch = ring()
    outer = {'id':'chainring_0_outer','kind':'axial_cylinder','center_mm':[0,0,0],
             'radius_mm':16,'thickness_mm':2}
    drive = {'primitives':[pitch], 'sprocket_outer_envelopes':[outer]}
    rows = {row['target_id']: row for row in analyze(r,None,drive)['rows']
            if row['stay_id']=='chain_drive'}
    assert rows['chainring_0']['status'] == 'clear'
    assert rows['chainring_0_outer']['status'] == 'overlap'
    assert rows['chainring_0_outer']['upper_mm'] == pytest.approx(-2)
    assert rows['chainring_0_outer']['lower_mm'] == pytest.approx(-3)


def test_inboard_bolt_sweep_reaches_a_stay_clear_of_the_ring():
    r = rear([(0,[32,-42.5,0]),(1,[32,-42.5,1])])
    pitch = {**ring(),'center_mm':[0,-47.5,0],'inner_radius_mm':44,
             'outer_radius_mm':81,'thickness_mm':3}
    sweep = {**ring(),'id':'chainring_0_bolt_sweep','center_mm':[0,-44.5,0],
             'inner_radius_mm':27,'outer_radius_mm':37,'thickness_mm':3}
    rows = {row['target_kind']: row for row in
            analyze(r,None,{'primitives':[pitch],'chainring_bolt_sweeps':[sweep]})['rows']
            if row['stay_id']=='chain_drive'}
    assert rows['chainring_pitch_proxy']['status'] == 'clear'
    result = rows['chainring_bolt_sweep']
    assert result['status'] == 'overlap'
    assert result['upper_mm'] == pytest.approx(-.5)
    assert result['lower_mm'] == pytest.approx(-1)


def test_rear_wheel_center_changes_tire_clearance_not_chainring_pose():
    r = rear([(0,[15,0,0]),(2,[15,0,2])])
    moved = {**wheel(), 'center_mm':[10,0,0]}
    drive = {'primitives':[ring()]}
    first, second = analyze(r,wheel(),drive), analyze(r,moved,drive)
    def get(report, target):
        return next(x for x in report['rows'] if x['stay_id']=='chain_drive' and x['target_id']==target)
    assert get(first,'rear_tire')['upper_mm'] != pytest.approx(get(second,'rear_tire')['upper_mm'])
    assert get(first,'chainring_0')['upper_mm'] == pytest.approx(get(second,'chainring_0')['upper_mm'])


def test_left_and_drive_stays_do_not_swap_references():
    r = rear([(0,[0,10,0]),(1,[1,10,0])])
    r['stays']['chain_drive'] = stay([(0,[0,-10,0]),(1,[1,-10,0])])
    target = box(center=(0,-10,0), name='crank_right')
    rows = analyze(r,None,{'primitives':[target]})['rows']
    left = next(x for x in rows if x['stay_id']=='chain_left' and x['target_id']=='crank_right')
    drive = next(x for x in rows if x['stay_id']=='chain_drive' and x['target_id']=='crank_right')
    assert left['status']=='clear'
    assert drive['status']=='overlap'


@pytest.mark.parametrize('offset,expected', [(-2e-9,'overlap'),(-.5e-9,'inconclusive'),
                                              (0,'inconclusive'),(.5e-9,'inconclusive'),
                                              (2e-9,'clear')])
def test_near_zero_roundoff_band_is_inconclusive(offset, expected):
    # This tiny sample interval isolates the numerical classification threshold;
    # a real resolved stay has its own arc-length sampling bound.
    x = 13 + offset
    r = rear([(0,[x,0,0]),(1e-12,[x,1e-12,0])])
    assert analyze(r,wheel(),None)['rows'][0]['status'] == expected
