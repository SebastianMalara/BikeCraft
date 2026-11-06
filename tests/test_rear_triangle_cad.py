"""Rear CAD evidence: actual bores, 3-D bends and retained native revisions."""
import copy
import json
import os
from pathlib import Path

import pytest
from bikecraft.models import FrameSpec
from bikecraft.rear_triangle import defaults
from bikecraft.solidcraft import build_frame, validate_dropout_openings, BuildValidationError


def rear_fixture():
    rear = defaults(FrameSpec()).model_dump(mode='json')
    rear['dropouts'].update(mode='slider', slider_min_mm=-5, slider_max_mm=5,
                           left_reference_y_mm=67.5, drive_reference_y_mm=-67.5,
                           hub_seat_diameter_mm=20)
    rear['stays']['chain_left']['bends'] = [
        dict(fraction=.3, offset_y_mm=18, offset_z_mm=12, radius_mm=60),
        dict(fraction=.65, offset_y_mm=-10, offset_z_mm=-6, radius_mm=60)]
    return rear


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
