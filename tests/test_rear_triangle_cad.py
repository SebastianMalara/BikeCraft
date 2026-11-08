"""Rear CAD evidence: actual bores, 3-D bends and retained native revisions."""
import copy
import json
import math
import os
from pathlib import Path

import pytest
from bikecraft.models import FrameSpec
from bikecraft import cad_updates, rear_triangle_cad
from bikecraft.rear_triangle import defaults
from bikecraft.solidcraft import build_frame, compile_frame, validate_dropout_openings, BuildValidationError


def rear_fixture():
    rear = defaults(FrameSpec()).model_dump(mode='json')
    rear['dropouts'].update(mode='slider', slider_min_mm=-5, slider_max_mm=5,
                           left_reference_y_mm=67.5, drive_reference_y_mm=-67.5,
                           hub_seat_diameter_mm=20)
    rear['stays']['chain_left']['bends'] = [
        dict(fraction=.3, offset_y_mm=18, offset_z_mm=12, radius_mm=60),
        dict(fraction=.65, offset_y_mm=-10, offset_z_mm=-6, radius_mm=60)]
    return rear


def flange_fixture():
    rear = rear_fixture()
    cylinder = dict(diameter_mm=34.925,center_x_mm=19,center_z_mm=1,inward_limit_mm=-11,outward_limit_mm=11)
    rear['stays']['chain_left']['dropout_flange'] = dict(
        cylinder=cylinder,center_angle_deg=0,sweep_deg=90,wall_mm=2)
    rear['stays']['chain_drive']['dropout_flange'] = dict(
        cylinder={**cylinder,'diameter_mm':30},center_angle_deg=170,sweep_deg=360,wall_mm=1.7)
    rear['stays']['seat_left']['dropout_flange'] = dict(
        cylinder=cylinder,center_angle_deg=68,sweep_deg=90)
    return rear


def test_plan_builds_only_flange_sectors_with_a_radial_wall():
    spec = FrameSpec(rear_triangle=flange_fixture())
    plan = compile_frame(spec)
    rear = plan['geometry']['rear_triangle']
    bodies = cad_updates.plan_index(plan)['bodies']
    assert {name for name in bodies if name.startswith('rear_flange_')} == {
        'rear_flange_chain_left','rear_flange_chain_drive'}
    assert 'rear_dropout_left' in bodies and 'rear_chain_left' in bodies
    sketches = {item['params']['name']:item for item in plan['commands'] if item['command']=='sketch.create'}
    assert sketches['rear_flange_chain_left_profile']['params']['plane']['y_dir'] == [0,0,-1]
    assert sketches['rear_flange_chain_drive_profile']['params']['plane']['y_dir'] == [0,0,1]
    expected = rear_triangle_cad.expected_bodies(rear)
    left = expected['rear_flange_chain_left']
    x,y,z = rear['stays']['chain_left']['dropout_flange']['start_mm']
    r = 34.925/2
    assert left['bbox']['min'] == pytest.approx([x+(r-2)/math.sqrt(2),y,z-r/math.sqrt(2)])
    assert left['bbox']['max'] == pytest.approx([x+r,y+22,z+r/math.sqrt(2)])
    assert left['volume_mm3'] == pytest.approx(math.pi/4*(r*r-(r-2)**2)*22)


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='Requires SolidCraft')
async def test_oval_bridges_survive_native_step_and_parameter_revision(tmp_path):
    config = defaults(FrameSpec()).model_dump(mode='json')
    config['bridges'] = {
        'chain_bridge': dict(axle_to_center_xz_mm=310, diameter_mm=12, normal_diameter_mm=18, wall_mm=1),
        'seat_bridge': dict(axle_to_center_xz_mm=330, diameter_mm=16, normal_diameter_mm=10, wall_mm=1.2, rise_mm=8),
    }
    first = await build_frame(FrameSpec(rear_triangle=config), root=tmp_path)
    folder = Path(first['directory'])
    plan = json.loads((folder/'plan.json').read_text())
    report = json.loads((folder/'validation.json').read_text())
    checks = {row['body']: row for row in report['rear_triangle_checks'] if 'body' in row}
    for role, axes, wall in [('chain_bridge', (6, 9), 1), ('seat_bridge', (8, 5), 1.2)]:
        a, b = axes
        name = 'rear_' + role
        length = plan['geometry']['rear_triangle']['bridges'][role]['length_mm']
        assert checks[name]['expected_volume_mm3'] == pytest.approx(math.pi*(a*b-(a-wall)*(b-wall))*length)
        assert checks[name]['passed']
        for key in ('native_roundtrip', 'step_roundtrip'):
            check = next(row for row in report[key]['body_checks'] if row['body'] == name)
            assert check['shells'] == 1 and check['passed']
    config['bridges']['seat_bridge'].update(rise_mm=-6, normal_diameter_mm=11)
    revision = await build_frame(FrameSpec(rear_triangle=config), root=tmp_path, source_bundle=folder)
    assert {'rear_chain_bridge', 'rear_seat_bridge'} <= set(revision['update_summary']['preserved'])


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='Requires SolidCraft')
async def test_brake_holes_cross_both_walls_after_step_reopen(tmp_path):
    config = defaults(FrameSpec()).model_dump(mode='json')
    config['bridges'] = {
        'chain_bridge': dict(axle_to_hole_face_xz_mm=310, diameter_mm=14, wall_mm=1, brake_hole_diameter_mm=6),
        'seat_bridge': dict(axle_to_hole_face_xz_mm=330, diameter_mm=16, normal_diameter_mm=10,
                            wall_mm=1.2, rise_mm=8, brake_hole_diameter_mm=6),
    }
    result = await build_frame(FrameSpec(rear_triangle=config), root=tmp_path)
    folder = Path(result['directory'])
    report = json.loads((folder/'validation.json').read_text())
    checks = {row['body']: row for row in report['rear_triangle_checks'] if 'brake_hole' in row}
    assert set(checks) == {'rear_chain_bridge', 'rear_seat_bridge'}
    for row, target in zip(checks.values(), (310, 330), strict=True):
        assert row['brake_hole']['axle_to_face_xz_mm'] == pytest.approx(target)
        assert row['removed_volume_mm3'] > 2 * math.pi * 3**2
        assert row['brake_hole_topology_passed']
    for key in ('native_roundtrip', 'step_roundtrip'):
        verified = {row['body'] for row in report[key]['body_checks'] if row.get('brake_hole_topology_passed')}
        assert verified == set(checks)
    config['bridges']['seat_bridge']['brake_hole_diameter_mm'] = 5
    revision = await build_frame(FrameSpec(rear_triangle=config), root=tmp_path, source_bundle=folder)
    assert 'rear_seat_bridge' in revision['update_summary']['preserved']


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='Requires SolidCraft')
async def test_measured_flange_bodies_survive_native_and_step_and_can_be_removed(tmp_path):
    config = flange_fixture()
    first = await build_frame(FrameSpec(rear_triangle=config),root=tmp_path)
    folder = Path(first['directory'])
    validation = json.loads((folder/'validation.json').read_text())
    names = {'rear_flange_chain_left','rear_flange_chain_drive'}
    assert {row['body'] for row in validation['rear_triangle_checks'] if row.get('body') in names} == names
    for key in ('native_roundtrip','step_roundtrip'):
        checked = {row['body']:row for row in validation[key]['body_checks']}
        assert names <= checked.keys()
    config['stays']['chain_left']['dropout_flange']['wall_mm'] = 2.4
    config['stays']['chain_left']['dropout_flange']['center_angle_deg'] = 25
    config['stays']['chain_drive']['dropout_flange'].pop('wall_mm')
    revision = await build_frame(FrameSpec(rear_triangle=config),root=tmp_path,source_bundle=folder)
    assert 'rear_flange_chain_drive' in revision['update_summary']['removed']
    assert {'rear_dropout_left','rear_dropout_drive','rear_chain_left'} <= set(revision['update_summary']['preserved'])
    revised = json.loads((Path(revision['directory'])/'validation.json').read_text())
    checks = {row['body']:row for row in revised['rear_triangle_checks'] if 'body' in row}
    assert 'rear_flange_chain_left' in checks and 'rear_flange_chain_drive' not in checks
    left = checks['rear_flange_chain_left']
    assert left['expected_bbox_mm']['max'][2] > next(
        row['expected_bbox_mm']['max'][2] for row in validation['rear_triangle_checks']
        if row.get('body') == 'rear_flange_chain_left')
    r = 34.925/2
    assert left['expected_volume_mm3'] == pytest.approx(math.pi/4*(r*r-(r-2.4)**2)*22)


def test_dropout_validation_rejects_shifted_bore_and_missing_seat():
    from bikecraft.geometry import solve
    rear = solve(FrameSpec(rear_triangle=rear_fixture()))['rear_triangle']
    d = rear['dropouts'];c = d['carrier_origin_mm'];topologies={}
    for side,sign in (('left',1),('drive',-1)):
        ref=d[side+'_reference_y_mm'];cylinders=[]
        for pos in (-5,5):
            for r,begin,end in ((6,3.5,8),(10,0,3.5)):
                cylinders.append(dict(axis=[0,sign,0], origin=[c[0]-pos,ref+sign*end,c[2]],
                                      radius=r,extent=[begin-end,0]))
        topologies[side]={'cylinders':cylinders}
    assert len(validate_dropout_openings(rear,topologies))==8
    shifted=copy.deepcopy(topologies);shifted['left']['cylinders'][0]['origin'][0]+=1
    with pytest.raises(BuildValidationError,match='opening axis'):
        validate_dropout_openings(rear,shifted)
    del topologies['drive']['cylinders'][-1]
    with pytest.raises(BuildValidationError,match='hub_seat'):
        validate_dropout_openings(rear,topologies)


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='Requires SolidCraft')
async def test_rear_pipes_slots_native_revision_and_removal(tmp_path):
    config=rear_fixture()
    first=await build_frame(FrameSpec(rear_triangle=config),root=tmp_path)
    folder=Path(first['directory'])
    validation=json.loads((folder/'validation.json').read_text())
    assert len(validation['rear_triangle_checks'])==14  # Six material bodies + eight bore/seat axes.
    assert all(c['passed'] for c in validation['rear_triangle_checks'])
    before=json.loads((folder/'semantic-map.json').read_text())['bodies']
    config['dropouts'].update(plate_thickness_mm=9,slider_position_mm=2)
    config['stays']['chain_left']['bends'][0]['offset_y_mm']=20
    revised=await build_frame(FrameSpec(rear_triangle=config),root=tmp_path,source_bundle=folder)
    after=json.loads((Path(revised['directory'])/'semantic-map.json').read_text())['bodies']
    for name in ('rear_chain_left','rear_dropout_left','rear_dropout_drive'):
        assert after[name]['producer_id']==before[name]['producer_id']
        assert name in revised['update_summary']['preserved']
    config['dropouts'].update(mode='fixed',slider_min_mm=0,slider_max_mm=0,slider_position_mm=0,
                              left_reference_y_mm=71,drive_reference_y_mm=-71,hub_seat_diameter_mm=None)
    config['stays']['chain_left']['bends']=[]
    fixed=await build_frame(FrameSpec(rear_triangle=config),root=tmp_path,source_bundle=Path(revised['directory']))
    assert {'rear_chain_left','rear_dropout_left','rear_dropout_drive'}<=set(fixed['update_summary']['replaced'])
    checks=json.loads((Path(fixed['directory'])/'validation.json').read_text())['rear_triangle_checks']
    assert len(checks)==8
    legacy=await build_frame(FrameSpec(),root=tmp_path,source_bundle=Path(fixed['directory']))
    assert set(before).intersection(legacy['update_summary']['removed'])=={name for name in before if name.startswith('rear_')}
