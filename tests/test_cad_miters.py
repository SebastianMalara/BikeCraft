"""Scope, identity and native/STEP integrity for optional CAD miters."""
from copy import deepcopy
import json
from math import hypot, pi
import os
from pathlib import Path
import time

import pytest

from bikecraft import cad_updates, miters_cad, native_runtime
from bikecraft.assembly import AssemblyDocument
from bikecraft.build_jobs import BuildJobs, JobConflict
from bikecraft.geometry import cross, norm, sub, unit
from bikecraft.solidcraft import BuildValidationError, build_frame, compile_assembly, compile_frame, validate_step_roundtrip
from bikecraft.specifications import load_document
from bikecraft.steering import dot


FIXTURES = Path(__file__).parent / 'fixtures/core_contract/v1'


def fixture(name):
    return json.loads((FIXTURES / f'{name}.json').read_text())


def test_collapsed_cylinder_extent_requires_a_finite_trim_on_the_same_face():
    cut = {'cutter_origin_mm':[0,0,0], 'cutter_axis':[0,0,1], 'cutter_radius_mm':2, 'cutter_length_mm':10}
    cylinder = {'origin':[0,0,0], 'axis':[0,0,1], 'radius':2, 'names':['F1'], 'extent':[5,5]}
    face = {'name':'F1', 'point':[2,0,5], 'area':3, 'cylinder':cylinder}
    edge = {'name':'F2|F1~2', 'start':[2,0,3], 'mid':[0,2,5], 'end':[-2,0,7]}
    topology = {'faces':[face], 'cylinders':[cylinder], 'edges':[edge]}
    assert miters_cad.has_cut_faces([cut], topology)
    for invalid in (dict(edge, name='F2|F10'), dict(edge, mid=[0,3,5]), dict(edge, end=[2,0,11])):
        assert not miters_cad.has_cut_faces([cut], dict(topology, edges=[invalid]))
    assert not miters_cad.has_cut_faces([cut], dict(topology, edges=[]))


def test_arc_trim_can_end_on_seam_but_must_enter_the_finite_arc():
    arc = {'start_mm':[10,0,0], 'end_mm':[0,10,0], 'center_mm':[0,0,0], 'normal':[0,0,1], 'radius_mm':10}
    inside = [12 / 2**.5, 12 / 2**.5, 0]
    face = {'name':'F1', 'point':inside}
    edge = {'name':'F1|F2', 'length':18, 'start':[12,0,0], 'mid':inside, 'end':[0,12,0]}
    assert miters_cad.has_arc_face({'faces':[face], 'edges':[edge]}, arc, 2)
    for invalid in (dict(edge, name='F2'), dict(edge, mid=[12,0,0]), dict(edge, end=[-12,0,0])):
        assert not miters_cad.has_arc_face({'faces':[face], 'edges':[invalid]}, arc, 2)


def test_miter_plan_tracks_real_body_and_independent_overlap_witnesses():
    raw = fixture('road')
    # The independent Road quadrature used the legacy cap as its junction.
    # The default 40 mm inset changes the angle and the wall at the head cut.
    raw['geometry']['seat_joint_inset'] = 0
    document = load_document(raw)
    normal = compile_frame(document.geometry, document=document)
    assert 'miter_joints' not in normal
    plan = compile_frame(document.geometry, document=document, miter_joints=['down_bb','down_head','top_head'])
    assert plan['miter_joints'] == ['top_head','down_head','down_bb']
    normal_index, index = (cad_updates.plan_index(item) for item in (normal, plan))
    assert set(normal_index['bodies']) == set(index['bodies'])
    assert [cut['params']['name'] for cut in index['bodies']['down_tube']['joins']] == ['miter_down_head', 'miter_down_bb']
    # Independent quadrature of the physical overlap for the Road fixture.
    top = plan['miter_cuts']['top_tube'][0]
    down = plan['miter_cuts']['down_tube'][0]
    assert top['removed_volume_mm3'] == pytest.approx(1634.313812, abs=.05)
    assert down['removed_volume_mm3'] == pytest.approx(2092.167654, abs=.05)
    for bad in (['down_head','down_head'], ['seat_head'], 'top_head'):
        with pytest.raises(ValueError, match='giunzioni'):
            compile_frame(document.geometry, document=document, miter_joints=bad)


def test_miter_plan_rejects_overlapping_port_and_keeps_disjoint_cuts():
    document = fixture('road')

    def with_port(distance):
        result = native_runtime.run('assembly.cables', {'document':document, 'changes':{'guides':[
            {'id':'test-port','kind':'port','tube':'top_tube','reference':'end','distance_mm':distance},
        ]}})
        return AssemblyDocument.model_validate(result['document'])

    with pytest.raises(ValueError, match='sovrapposizione'):
        compile_assembly(with_port(28), miter_joints=['top_head'])
    plan = compile_assembly(with_port(220), miter_joints=['top_head'])
    assert plan['cable_port_cuts']['top_tube'] and plan['miter_cuts']['top_tube']


def test_compound_miter_plan_keeps_one_volume_and_rejects_competing_lower_cuts():
    document = load_document(fixture('bent_seat'))
    with pytest.raises(ValueError, match='estremità inferiore'):
        compile_frame(document.geometry, document=document, miter_joints=['down_bb','down_bb_seat'])
    plan = compile_frame(document.geometry, document=document, miter_joints=['down_bb_seat'])
    [cut] = plan['miter_cuts']['down_tube']
    assert cut['removed_volume_mm3'] == pytest.approx(1544.83, abs=.15)
    assert [target['feature'] for target in cut['cutters']] == ['miter_down_bb_seat','miter_down_bb_seat_seat']


def test_miter_roundtrip_keeps_anchored_bounds_volume_and_shell_guards():
    tube = {'start':[0,0,0],'end':[100,0,0],'stock':{'od':20}}
    bounds = {'top_tube':miters_cad.stock_bounds(tube,[{'source_axis_interval_mm':[70,100]}])}
    body = {'name':'top_tube','volume_mm3':4700,'closed':True,'kernel':{'shells':1},
            'bbox':{'min':[0,-10,-10],'max':[88,10,10]}}
    candidate = deepcopy(body)
    candidate['bbox']['max'][0] = 90
    args = {'single_shell_bodies':{'top_tube'},'miter_bounds':bounds}
    result = validate_step_roundtrip({'bodies':[body]}, {'bodies':[candidate]}, **args)
    assert result['body_checks'][0]['max_bbox_error_mm'] == 2
    assert result['body_checks'][0]['max_stock_bound_error_mm'] == 0
    for side,index,value in (('min',0,2), ('max',0,101), ('max',1,8)):
        bad = deepcopy(candidate)
        bad['bbox'][side][index] = value
        with pytest.raises(BuildValidationError):
            validate_step_roundtrip({'bodies':[body]}, {'bodies':[bad]}, **args)
    for bad in (dict(candidate,kernel={'shells':2}), dict(candidate,volume_mm3=4500)):
        with pytest.raises(BuildValidationError):
            validate_step_roundtrip({'bodies':[body]}, {'bodies':[bad]}, **args)


def method_cut_plan(joining):
    raw = fixture('road')
    raw['geometry']['seat_joint_inset'] = 0
    if joining:
        raw['geometry']['joining'] = joining
    document = load_document(raw)
    return document, compile_frame(document.geometry, document=document, miter_joints=['top_head', 'down_head'])


def test_method_cuts_follow_the_joint_gap_and_socket_in_the_cad_plan():
    # #233: a TIG gap moves the cutter out to the clearance cylinder; a lugged
    # end is cut square, coaxial with the tube, up to the end of the miter.
    _, legacy = method_cut_plan(None)
    _, gapped = method_cut_plan({'default': {'method': 'tig', 'gap_mm': 0.4}})
    _, lugged = method_cut_plan({'default': {'method': 'tig'},
                                        'joints': {'top_head': {'method': 'lugged_brazed'}}})
    for role in ('top_tube', 'down_tube'):
        [before], [after] = legacy['miter_cuts'][role], gapped['miter_cuts'][role]
        [grown], [legacy_cutter] = miters_cad.cutter_faces([after]), miters_cad.cutter_faces([before])
        assert grown['cutter_radius_mm'] == pytest.approx(legacy_cutter['cutter_radius_mm'] + .4)
        assert after['removed_volume_mm3'] > before['removed_volume_mm3']
    [square] = lugged['miter_cuts']['top_tube']
    [cutter] = miters_cad.cutter_faces([square])
    tube = lugged['geometry']['tubes']['top_tube']
    axis = unit(sub(tube['end'], tube['start']))
    assert cutter['cutter_square'] and abs(dot(axis, cutter['cutter_axis'])) == pytest.approx(1)
    assert cutter['cutter_radius_mm'] > tube['stock']['od'] / 2
    assert square['removed_volume_mm3'] > legacy['miter_cuts']['top_tube'][0]['removed_volume_mm3']
    assert lugged['miter_cuts']['down_tube'] == legacy['miter_cuts']['down_tube']


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires installed SolidCraft')
async def test_gap_and_square_socket_cuts_survive_native_and_step_reopen(tmp_path):
    raw = fixture('road')
    raw['geometry']['seat_joint_inset'] = 0
    raw['geometry']['joining'] = {'default': {'method': 'tig', 'gap_mm': 0.4},
                                  'joints': {'top_head': {'method': 'lugged_brazed'}}}
    document = load_document(raw)
    result = await build_frame(document.geometry, root=tmp_path, document=document,
                               miter_joints=['top_head', 'down_head'])
    proof = json.loads((Path(result['directory'])/'validation.json').read_text())
    for role in ('top_tube', 'down_tube'):
        cut = next(row for row in proof['tube_checks'] if row['body']==role)
        assert cut['relative_error'] <= .001
        for stage in ('native_roundtrip','step_roundtrip'):
            reopened = next(row for row in proof[stage]['body_checks'] if row['body']==role)
            assert reopened['shells'] == 1 and reopened['miter_topology_passed']
            assert reopened['relative_volume_error'] <= .001


@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires installed SolidCraft')
def test_miter_jobs_verify_exports_revisions_and_option_snapshot(tmp_path):
    jobs = BuildJobs(tmp_path)
    joints = ['top_head','down_head','down_bb']

    def completed(record):
        until = time.monotonic() + 100
        while time.monotonic() < until:
            result = jobs.status(record['job_id'])
            if result['status'] == 'complete':
                directory = Path(result['result']['directory'])
                proof = json.loads((directory/'validation.json').read_text())
                assert proof['miter_joints'] == result['miter_joints']
                for stage in ('native_roundtrip','step_roundtrip'):
                    checks = {check['body']:check for check in proof[stage]['body_checks']}
                    for check in proof['tube_checks']:
                        if check.get('miter_cuts'):
                            assert checks[check['body']]['shells'] == 1
                            assert checks[check['body']]['miter_topology_passed']
                return result
            assert result['status'] in ('queued','running','cancelling'), result
            time.sleep(.1)
        pytest.fail(f"Timed out waiting for {record['job_id']}")

    document = fixture('road')
    assembly = jobs.start(fixture('assembly_flat'), 'assembly', miter_joints=joints)
    original = jobs.start(document, 'all', miter_joints=list(reversed(joints)))
    custom = deepcopy(document)
    custom['geometry']['tube_overrides'] = {'top_tube': {
        'source':'SolidCraft witness', 'stock_length_mm':650,
        'stations':[{'s_mm':s,'kind':'round','width_mm':28,'height_mm':28,'wall_mm':w}
                    for s,w in ((0,1.1),(485,.6),(650,.9))],
    }}
    custom['geometry']['seat_joint_inset'] = 25
    custom_job = jobs.start(custom, 'custom', miter_joints=['top_head','top_seat'])
    assert custom_job['miter_joints'] == ['top_seat','top_head']
    bent = fixture('bent_seat')
    bent['geometry'].update(seat_joint_inset=25, seat_od=38)
    seat_joint = jobs.start(bent, 'seat-joint', miter_joints=['top_head','top_seat','down_bb_seat'])
    assert jobs.start(document, 'all', miter_joints=joints)['job_id'] == original['job_id']
    with pytest.raises(JobConflict):
        jobs.start(document, 'all', miter_joints=['top_head'])
    original = completed(original)
    completed(assembly)
    completed(custom_job)
    completed(seat_joint)
    target = deepcopy(document)
    target['geometry']['reach'] += 3
    update = completed(jobs.start(target, 'subset', source_job_id=original['job_id'], miter_joints=['top_head']))
    assert update['result']['update_summary']['replaced'] == ['down_tube']
    assert 'top_tube' in update['result']['update_summary']['preserved']
    (tmp_path/update['job_id']/'build-options.json').write_text('{"miter_joints":["down_bb"]}')
    assert jobs.status(update['job_id'])['error']['code'] == 'artifact_corrupt'


def oval_stock_case(case):
    document = fixture('oval_miter')
    stock = document['geometry']['tube_overrides']['top_tube']
    if case == 'constant':
        for station in stock['stations']:
            station['wall_mm'] = .9
    if case == 'down':
        for station in stock['stations']:
            station.update(width_mm=34, height_mm=40)
        stock['roll_deg'] = -20
        document['geometry']['tube_overrides'] = {'down_tube': stock}
        return load_document(document), 'down_tube', ['down_head', 'down_bb']
    return load_document(document), 'top_tube', ['top_head', 'top_seat']


def test_oval_head_cutter_seam_points_away_from_the_tube():
    from bikecraft.geometry import sub
    from bikecraft.steering import dot

    document, role, joints = oval_stock_case('variable')
    plan = compile_frame(document.geometry, document=document, miter_joints=joints)
    tube = plan['geometry']['tubes'][role]
    cutter = next(cmd['params']['plane'] for cmd in plan['commands']
                  if cmd['params'].get('name') == 'miter_top_head_profile')
    x_axis = cutter['x_dir']
    assert dot(x_axis, sub(tube['start'], tube['end'])) < 0
    assert dot(x_axis, x_axis) == pytest.approx(1)
    assert dot(x_axis, cutter['y_dir']) == pytest.approx(0, abs=1e-12)


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires installed SolidCraft')
@pytest.mark.parametrize('case', ['variable', 'constant', 'down'])
async def test_oval_cuts_survive_native_and_step_reopen(tmp_path, case):
    document, role, joints = oval_stock_case(case)
    result = await build_frame(document.geometry, root=tmp_path, document=document,
                               miter_joints=joints)
    proof = json.loads((Path(result['directory'])/'validation.json').read_text())
    cut = next(row for row in proof['tube_checks'] if row['body']==role)
    assert {item['joint'] for item in cut['miter_cuts']} == set(joints)
    assert cut['relative_error'] <= .001
    for stage in ('native_roundtrip','step_roundtrip'):
        reopened = next(row for row in proof[stage]['body_checks'] if row['body']==role)
        assert reopened['shells'] == 1 and reopened['miter_topology_passed']
        assert reopened['relative_volume_error'] <= .001


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires installed SolidCraft')
@pytest.mark.parametrize('case', ['road', 'oval_miter'])
async def test_saved_conical_head_and_cuts_survive_roundtrip(tmp_path, case):
    raw = fixture(case)
    raw['geometry']['head_upper_od'] = 48
    document = load_document(raw)
    result = await build_frame(document.geometry, root=tmp_path, document=document,
                               miter_joints=['top_head', 'down_head'])
    folder = Path(result['directory'])
    plan = json.loads((folder/'plan.json').read_text())
    proof = json.loads((folder/'validation.json').read_text())
    checks = {check['body']:check for check in proof['tube_checks']}
    lower, upper = document.geometry.head_diameters
    for role in ('top_tube', 'down_tube'):
        cutter = plan['miter_cuts'][role][0]
        assert cutter['cutter_radius_mm'] == lower / 2
        assert cutter['cutter_end_radius_mm'] == upper / 2
        assert checks[role]['relative_error'] <= .001
    # Integrate the squared linear outer diameter and subtract the bore.
    head = checks['Head_tube_PROXY']
    middle = (lower+upper)/2
    area = (lower**2 + 4*middle**2 + upper**2)/6 - document.geometry.head_id**2
    assert head['cad_volume_mm3'] == pytest.approx(pi/4*document.geometry.head_length*area, rel=.001)
    for stage in ('native_roundtrip', 'step_roundtrip'):
        reopened = {row['body']:row for row in proof[stage]['body_checks']}
        assert reopened['Head_tube_PROXY']['shells'] == 1
        for role in ('top_tube', 'down_tube'):
            assert reopened[role]['shells'] == 1
            assert reopened[role]['miter_topology_passed']
    if case == 'road':
        del raw['geometry']['head_upper_od']
        cylinder = load_document(raw)
        revised = await build_frame(cylinder.geometry, root=tmp_path, document=cylinder,
                                    source_bundle=folder, miter_joints=['top_head', 'down_head'])
        assert {'top_tube', 'down_tube', 'Head_tube_PROXY'} <= set(revised['update_summary']['preserved'])
        revised_plan = json.loads((Path(revised['directory'])/'plan.json').read_text())
        assert all('cutter_end_radius_mm' not in cuts[0]
                   for cuts in revised_plan['miter_cuts'].values())


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires installed SolidCraft')
async def test_tapered_round_stock_with_two_miters_reopens_as_one_shell(tmp_path):
    document = load_document(fixture('round_taper_miter'))
    build = await build_frame(document.geometry, root=tmp_path, document=document,
                              miter_joints=['top_head','top_seat'])
    folder = Path(build['directory'])
    plan = json.loads((folder/'plan.json').read_text())
    witness = cad_updates.plan_index(plan)['bodies']['top_tube']
    assert witness['command']['command'] == 'solid.revolve'
    proof = json.loads((folder/'validation.json').read_text())
    native = next(row for row in proof['tube_checks'] if row['body']=='top_tube')
    assert native['relative_error'] < .001
    for stage in ('native_roundtrip','step_roundtrip'):
        row = next(row for row in proof[stage]['body_checks'] if row['body']=='top_tube')
        assert row['shells']==1 and row['miter_topology_passed']


REAR_JOINTS = ['seat_left_seat', 'seat_drive_seat', 'chain_left_bb', 'chain_drive_bb']
FLANGE_JOINTS = ['seat_left_dropout','seat_drive_dropout','chain_left_dropout','chain_drive_dropout']


def flange_miter_fixture():
    raw = fixture('dropout_miters')
    rear = raw['geometry']['rear_triangle']
    for role, angle in [('seat_left',72),('seat_drive',61),('chain_left',-26),('chain_drive',-27)]:
        side = role.split('_')[1]
        rear['stays'][role]['dropout_flange'] = dict(
            cylinder=deepcopy(rear['dropouts']['hoods'][side]),center_angle_deg=angle,sweep_deg=100,wall_mm=2)
    return raw


def test_dropout_cad_miter_requires_a_valid_flange_and_uses_whole_stay_stations():
    raw = flange_miter_fixture()
    document = load_document(raw)
    plan = compile_frame(document.geometry,document=document,miter_joints=REAR_JOINTS+FLANGE_JOINTS)
    assert plan['miter_joints'] == REAR_JOINTS + FLANGE_JOINTS
    index = cad_updates.plan_index(plan)['bodies']
    for role, stay in plan['geometry']['rear_triangle']['stays'].items():
        body = 'rear_' + role
        front, rear = plan['miter_cuts'][body]
        lo, hi = rear['source_axis_interval_mm']
        assert stay['segments'][-1]['s0_mm'] <= lo < hi
        assert hi == pytest.approx(stay['length_mm'])
        assert front['source_axis_interval_mm'][1] < lo
        tool = index[body]['joins'][-1]
        assert tool['command'] == 'solid.cylinder' and tool['params']['targets'] == [body]
        assert index['rear_flange_'+role]['joins'] == []
    flange = raw['geometry']['rear_triangle']['stays']['chain_left']['dropout_flange']
    del flange['wall_mm']
    document = load_document(raw)
    with pytest.raises(ValueError,match='spessore radiale'):
        compile_frame(document.geometry,document=document,miter_joints=['chain_left_dropout'])
    flange.update(wall_mm=2,sweep_deg=45)
    document = load_document(raw)
    with pytest.raises(ValueError,match='sgolatura incompleta'):
        compile_frame(document.geometry,document=document,miter_joints=['chain_left_dropout'])
    raw = flange_miter_fixture()
    raw['geometry']['rear_triangle']['stays']['seat_left']['bends'] = [
        dict(fraction=.96,offset_y_mm=2,radius_mm=18)]
    assert native_runtime.run('frame.miter',{'document':raw,'joint':'seat_left_dropout'})['status']=='lateral_contact'
    document = load_document(raw)
    with pytest.raises(ValueError,match='oltre il tratto rettilineo finale'):
        compile_frame(document.geometry,document=document,miter_joints=['seat_left_dropout'])


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires installed SolidCraft')
async def test_dropouts_apply_cad_miters_to_both_ends_and_preserve_the_flanges(tmp_path):
    doc = load_document(flange_miter_fixture())
    result = await build_frame(doc.geometry,root=tmp_path,document=doc,miter_joints=REAR_JOINTS+FLANGE_JOINTS)
    folder = Path(result['directory'])
    proof = json.loads((folder/'validation.json').read_text())
    for key in ('native_roundtrip','step_roundtrip'):
        cuts = [row for row in proof[key]['body_checks'] if row.get('miter_topology_passed')]
        assert len(cuts)==4 and all(row['shells']==1 for row in cuts)
    assert sum(len(row.get('miter_cuts',[])) for row in proof['rear_triangle_checks'])==8
    revision = await build_frame(doc.geometry,root=tmp_path,document=doc,
                                 source_bundle=folder,miter_joints=REAR_JOINTS+FLANGE_JOINTS[:3])
    assert revision['update_summary']['replaced'] == ['rear_chain_drive']
    assert {f'rear_flange_{joint.removesuffix("_dropout")}' for joint in FLANGE_JOINTS} <= set(
        revision['update_summary']['preserved'])


def test_rear_miter_plan_targets_independent_stays_and_rejects_unproven_tail_clearance():
    raw = fixture('rear_miters')
    document = load_document(raw)
    plan = compile_frame(document.geometry, document=document, miter_joints=list(reversed(REAR_JOINTS)))
    assert plan['miter_joints'] == REAR_JOINTS
    assert set(plan['miter_cuts']) == {'rear_seat_left', 'rear_seat_drive', 'rear_chain_left', 'rear_chain_drive'}
    for body, (cut,) in plan['miter_cuts'].items():
        operation = next(step for step in plan['commands'] if step['params'].get('name') == cut['feature'])
        assert operation['params']['targets'] == [body]
        assert cut['removed_volume_mm3'] > 0
    raw['geometry']['rear_triangle']['stays']['seat_left']['bends'] = [
        {'fraction':.05, 'offset_y_mm':2., 'radius_mm':18.},
    ]
    assert native_runtime.run('frame.miter', {'document':raw,'joint':'seat_left_seat'})['status']=='lateral_contact'
    document = load_document(raw)
    with pytest.raises(ValueError,match='oltre il tratto rettilineo'):
        compile_frame(document.geometry, document=document, miter_joints=['seat_left_seat'])


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires installed SolidCraft')
async def test_four_rear_stay_miters_and_revision_preserve_unaffected_bodies(tmp_path):
    document = load_document(fixture('rear_miters'))
    result = await build_frame(document.geometry, root=tmp_path, document=document,
                               miter_joints=REAR_JOINTS)
    folder = Path(result['directory'])
    proof = json.loads((folder/'validation.json').read_text())
    cut_bodies = {row['body'] for row in proof['rear_triangle_checks'] if row.get('miter_topology_passed')}
    assert cut_bodies == {'rear_seat_left','rear_seat_drive','rear_chain_left','rear_chain_drive'}
    for phase in ('native_roundtrip','step_roundtrip'):
        assert {row['body'] for row in proof[phase]['body_checks'] if row.get('miter_topology_passed')} == cut_bodies
        assert all(row['shells']==1 for row in proof[phase]['body_checks'] if row['body'] in cut_bodies)
    revised = await build_frame(document.geometry, root=tmp_path, document=document,
                                source_bundle=folder, miter_joints=['seat_left_seat','chain_drive_bb'])
    assert set(revised['update_summary']['replaced']) == {'rear_seat_drive','rear_chain_left'}
    assert {'rear_seat_left','rear_chain_drive','rear_dropout_left','rear_dropout_drive'} <= set(
        revised['update_summary']['preserved'])
    original_map = json.loads((folder/'semantic-map.json').read_text())['bodies']
    revised_map = json.loads((Path(revised['directory'])/'semantic-map.json').read_text())['bodies']
    for body in ('rear_seat_left','rear_chain_drive','rear_dropout_left','rear_dropout_drive'):
        assert original_map[body]['producer_id'] == revised_map[body]['producer_id']


BRIDGE_JOINTS = {
    'chain_bridge_drive': ('chain_bridge', 'chain_drive', 'bridge_start'),
    'chain_bridge_left': ('chain_bridge', 'chain_left', 'bridge_end'),
    'seat_bridge_drive': ('seat_bridge', 'seat_drive', 'bridge_start'),
    'seat_bridge_left': ('seat_bridge', 'seat_left', 'bridge_end'),
}


def test_bridge_miters_follow_both_stays_and_share_a_workshop_reference():
    raw = fixture('bridge_miters')
    for joint, (bridge, stay, scope) in BRIDGE_JOINTS.items():
        result = native_runtime.run('frame.miter', {
            'document': raw, 'joint': joint, 'template_format': 'dxf',
        })
        assert result['status'] == 'lateral_contact'
        assert result['source']['role'] == bridge
        assert result['source']['study_scope'] == scope
        assert result['target']['mating_stay_role'] == stay
        assert result['template_export']
        if bridge == 'seat_bridge':
            section = result['source']['outside_section']
            assert (section['kind'], section['width_mm'], section['height_mm']) == ('oval', 14, 10)
    workshop = native_runtime.run('frame.workshop', {'document': raw})
    rows = {row['id']: row for row in workshop['cutlist']['members']}
    for bridge in ('chain_bridge', 'seat_bridge'):
        low, high = rows[bridge]['finished']['pointwise_span_mm']
        assert 0 < low < high < rows[bridge]['developed_length_mm']
    document = load_document(raw)
    cuts = compile_frame(document.geometry, document=document, miter_joints=list(BRIDGE_JOINTS))['miter_cuts']
    for body, pair in cuts.items():
        start, end = sorted(pair, key=lambda cut: cut['at_end'])
        assert body in ('rear_chain_bridge', 'rear_seat_bridge')
        assert start['source_axis_interval_mm'][1] < end['source_axis_interval_mm'][0]
    assert set(cuts) == {'rear_chain_bridge', 'rear_seat_bridge'}

    # A wide host yields a closed contour but its cutter reaches the existing hole.
    conflict = deepcopy(raw)
    conflict['geometry']['rear_triangle']['stays']['seat_drive']['diameter_mm'] = 45
    assert native_runtime.run('frame.miter', {
        'document': conflict, 'joint': 'seat_bridge_drive',
    })['status'] == 'lateral_contact'
    document = load_document(conflict)
    with pytest.raises(ValueError, match='sovrapposizione'):
        compile_frame(document.geometry, document=document, miter_joints=['seat_bridge_drive'])


def curved_bridges():
    raw = fixture('bridge_miters')
    raw['geometry']['rear_triangle']['bridges']['chain_bridge']['rise_mm'] = -8
    raw['geometry']['rear_triangle']['bridges']['seat_bridge']['rise_mm'] = 8
    return raw


def test_curved_bridge_profiles_intersect_the_real_finite_cutter():
    raw = curved_bridges()
    for joint, (_, host, scope) in BRIDGE_JOINTS.items():
        result = native_runtime.run('frame.miter', {
            'document': raw, 'joint': joint, 'template_format': 'dxf', 'measure_volume': True,
        })
        assert result['status'] == 'lateral_contact'
        assert result['source']['path_kind'] == 'arc'
        assert result['source']['study_scope'] == scope
        assert result['target']['mating_stay_role'] == host
        assert 'bend-datum' in result['template_svg']
        assert result['source']['bend_start_mm'] == 0
        assert result['template_export']['format'] == 'dxf'
        target = result['target']
        axis = unit(sub(target['end_mm'], target['start_mm']))
        radius = target['outside_diameters_mm'][0] / 2
        for sample in result['samples'][::45]:
            for skin in ('outer', 'inner'):
                cut = sample[skin]
                relative = sub(cut['point_mm'], target['start_mm'])
                assert 0 < dot(relative, axis) < norm(sub(target['end_mm'], target['start_mm']))
                assert norm(cross(relative, axis)) == pytest.approx(radius, abs=1e-7)
        assert result['solid_overlap']['volume_mm3'] > 0
        assert result['solid_overlap']['refinement_delta_mm3'] < .01
    rows = native_runtime.run('frame.workshop', {'document': raw})['cutlist']['members']
    seat = next(row for row in rows if row['id'] == 'seat_bridge')
    assert all(cut['status'] == 'lateral_contact' and cut['outer_depth_mm'] for cut in seat['cuts'])

    raw['geometry']['rear_triangle']['bridges']['seat_bridge']['rise_mm'] = 20
    with pytest.raises(native_runtime.NativeCoreError, match='cannot prove one continuous cut'):
        native_runtime.run('frame.miter', {'document': raw, 'joint': 'seat_bridge_left'})


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires installed SolidCraft')
@pytest.mark.parametrize('curved', [False, True], ids=['straight', 'curved'])
async def test_both_bridge_miters_preserve_the_through_hole_after_reopen(tmp_path, curved):
    document = load_document(curved_bridges() if curved else fixture('bridge_miters'))
    result = await build_frame(document.geometry, root=tmp_path, document=document,
                               miter_joints=list(BRIDGE_JOINTS))
    proof = json.loads((Path(result['directory']) / 'validation.json').read_text())
    for phase in ('native_roundtrip', 'step_roundtrip'):
        checks = {row['body']: row for row in proof[phase]['body_checks']}
        for body in ('rear_chain_bridge', 'rear_seat_bridge'):
            assert checks[body]['miter_topology_passed']
            assert checks[body]['shells'] == 1
        assert checks['rear_seat_bridge']['brake_hole_topology_passed']


def bridge_on_stay_arc(rise):
    raw = fixture('bridge_miters')
    raw['geometry']['rear_triangle'] = fixture('stay_arc_miters_rear')
    bridge = raw['geometry']['rear_triangle']['bridges']['seat_bridge']
    bridge['rise_mm'] = rise
    # Lowering the stay start by the default collar allowance moves its arc
    # seam toward the curved bridge. Shift the raised bridge 8 mm toward the
    # dropout to keep the single-arc cut clear of the adjoining straight leg.
    if rise:
        bridge['from_dropout_mm'] -= 8
    return raw


@pytest.mark.parametrize('rise', [0, 6], ids=['straight', 'curved'])
def test_bridge_miters_on_a_finite_stay_arc(rise):
    raw = bridge_on_stay_arc(rise)
    for side in ('drive', 'left'):
        result = native_runtime.run('frame.miter', {
            'document': raw, 'joint': 'seat_bridge_' + side,
            'measure_volume': True, 'template_format': 'dxf',
        })
        assert result['status'] == 'lateral_contact'
        assert result['template_export']['format'] == 'dxf'
        target = result['target']
        assert target['path_kind'] == 'arc'
        assert target['mating_stay_role'] == 'seat_' + side
        center, normal = target['center_mm'], target['normal']
        start, end = target['start_mm'], target['end_mm']
        first = cross(normal, sub(start, center))
        last = cross(normal, sub(end, center))
        for sample in result['samples'][::45]:
            for skin in ('outer', 'inner'):
                point = sample[skin]['point_mm']
                offset = sub(point, center)
                assert dot(sub(point, start), first) > 0 > dot(sub(point, end), last)
                assert hypot(norm(cross(offset, normal)) - target['radius_mm'],
                             dot(offset, normal)) == pytest.approx(8, abs=1e-7)
        assert result['solid_overlap']['refinement_delta_mm3'] < .01
    document = load_document(raw)
    joints = ['seat_bridge_drive', 'seat_bridge_left']
    plan = compile_frame(document.geometry, document=document, miter_joints=joints)
    first, last = plan['miter_cuts']['rear_seat_bridge']
    assert first['source_axis_interval_mm'][1] < last['source_axis_interval_mm'][0]
    for cut in (first, last):
        command = next(step for step in plan['commands'] if step['params'].get('name') == cut['feature'])
        assert command['command'] == 'solid.pipe'
        assert command['params']['targets'] == ['rear_seat_bridge']
        assert cut['cutter_arc']['radius_mm'] == 190

    for side in ('drive', 'left'):
        raw['geometry']['rear_triangle']['stays']['seat_' + side]['bends'][0]['radius_mm'] = 35
    request = {'document': raw, 'joint': 'seat_bridge_left'}
    if rise:
        with pytest.raises(native_runtime.NativeCoreError, match='curved mating stay segment end'):
            native_runtime.run('frame.miter', request)
    else:
        # With the lowered stay start the straight bridge has an incomplete
        # contour at this radius. CAD must still refuse the cut.
        assert native_runtime.run('frame.miter', request)['status'] == 'incomplete'
        document = load_document(raw)
        with pytest.raises(ValueError, match='sgolatura incompleta'):
            compile_frame(document.geometry, document=document, miter_joints=['seat_bridge_left'])


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires installed SolidCraft')
@pytest.mark.parametrize('rise', [0, 6], ids=['straight', 'curved'])
async def test_arc_cuts_preserve_bridge_and_drill_after_step_reopen(tmp_path, rise):
    document = load_document(bridge_on_stay_arc(rise))
    result = await build_frame(document.geometry, root=tmp_path, document=document,
                               miter_joints=['seat_bridge_drive', 'seat_bridge_left'])
    proof = json.loads((Path(result['directory']) / 'validation.json').read_text())
    for phase in ('native_roundtrip', 'step_roundtrip'):
        bridge = next(row for row in proof[phase]['body_checks'] if row['body'] == 'rear_seat_bridge')
        assert bridge['miter_topology_passed']
        assert bridge['brake_hole_topology_passed']
        assert bridge['shells'] == 1


def bridge_on_stay_blend(rise, offset):
    raw = bridge_on_stay_arc(rise)
    raw['geometry']['rear_triangle']['bridges']['seat_bridge']['from_dropout_mm'] += offset
    return raw


@pytest.mark.parametrize(('rise', 'offset'), [(0, 18), (6, -22)], ids=['straight', 'curved'])
def test_bridge_miter_crosses_the_tangent_stay_join(rise, offset):
    raw = bridge_on_stay_blend(rise, offset)
    report = native_runtime.run('frame.miter', {'document':raw, 'joint':'seat_bridge_left',
                                               'template_format':'dxf', 'measure_volume':True})
    assert report['status'] == 'lateral_contact'
    assert report['template_export']['format'] == 'dxf'
    target = report['target']
    assert target['path_kind'] == 'blend'
    first, second = target['segments']
    assert first['end_mm'] == second['start_mm']
    arc, = [part for part in (first, second) if part.get('path_kind') == 'arc']
    line = second if arc is first else first
    axis = unit(sub(line['end_mm'], line['start_mm']))
    radius = line['outside_diameters_mm'][0] / 2
    seam = first['end_mm']
    seen = set()
    for sample in report['samples'][::30]:
        for skin in ('outer', 'inner'):
            point = sample[skin]['point_mm']
            on_line = (dot(sub(point, seam), axis) > 0) == (line is second)
            if on_line:
                radial = norm(cross(sub(point, line['start_mm']), axis))
                seen.add('line')
            else:
                q = sub(point, arc['center_mm'])
                normal = arc['normal']
                radial = hypot(norm(cross(q, normal)) - arc['radius_mm'], dot(q, normal))
                seen.add('arc')
            assert radial == pytest.approx(radius, abs=1e-7)
    assert seen == {'arc','line'}
    assert report['solid_overlap']['refinement_delta_mm3'] < .01

    document = load_document(raw)
    plan = compile_frame(document.geometry, document=document, miter_joints=['seat_bridge_left'])
    cut, = plan['miter_cuts']['rear_seat_bridge']
    assert len(cut['cutters']) == 2
    command = next(step for step in plan['commands'] if step['params'].get('name') == cut['feature'])
    assert command['command'] == 'solid.pipe'
    assert set(command['params']['path']) == {'line','a1'}
    assert command['params']['targets'] == ['rear_seat_bridge']


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires installed SolidCraft')
@pytest.mark.parametrize(('rise', 'offset'), [(0, 18), (6, -22)], ids=['straight', 'curved'])
async def test_blend_cuts_preserve_bridge_and_drill_after_step_reopen(tmp_path, rise, offset):
    document = load_document(bridge_on_stay_blend(rise, offset))
    result = await build_frame(document.geometry, root=tmp_path, document=document,
                               miter_joints=['seat_bridge_drive', 'seat_bridge_left'])
    proof = json.loads((Path(result['directory']) / 'validation.json').read_text())
    for phase in ('native_roundtrip', 'step_roundtrip'):
        bridge = next(row for row in proof[phase]['body_checks'] if row['body'] == 'rear_seat_bridge')
        assert bridge['miter_topology_passed']
        assert bridge['brake_hole_topology_passed']
        assert bridge['shells'] == 1
