"""Physical rear support for the explicit beam study; no hub or weld claim."""
import copy
import json
import math
import os
from pathlib import Path
import subprocess
import sys

import pytest
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from seat_inset_expectations import with_study_seat_inset

from bikecraft import native_runtime
from bikecraft.beam_study import create_beam_document, load_beam_document
from bikecraft.solidcraft import decode_result

ROOT=Path(__file__).resolve().parents[1]
FIXTURE=ROOT/'examples/beam-rear-support-study.json'
OLD=ROOT/'examples/explicit-beam-study.json'


def test_support_resolves_coaxial_axle_and_declared_endpoints():
    raw=json.loads(FIXTURE.read_text());source,beam=load_beam_document(raw)
    assert source.model_dump(mode='json')==with_study_seat_inset(raw)
    assert len(beam['modeled_bodies'])==11
    assert {'rear_dropout_left','rear_dropout_drive','beam_rear_axle'} <= set(beam['modeled_bodies'])
    rear=beam['rear_support'];d=rear['dropouts'];axle=rear['axle']
    assert axle['diametral_clearance_mm']==pytest.approx(.2)
    assert axle['start_mm'][1]==-81 and axle['end_mm'][1]==81
    assert d['left_reference_y_mm']==71 and d['drive_reference_y_mm']==-71
    assert {c['member'] for c in rear['connections']}=={'chain-left','chain-drive','rear-left','rear-drive'}
    for c in rear['connections']:
        assert c['point_mm'][0]-beam['rear_axle_datum_mm'][0]==pytest.approx(14)
        assert c['point_mm'][1]==(71 if c['side']=='left' else -71)
    frame=raw['reference_assembly']['frame']
    configured=native_runtime.run('project.rear_triangle',{'document':frame})['document']
    independently=native_runtime.run('frame.solve',{'document':configured})['rear_triangle']['dropouts']
    for key in ('carrier_origin_mm','left_reference_y_mm','drive_reference_y_mm','plate_length_mm','plate_height_mm','plate_thickness_mm','axle_diameter_mm'):
        assert d[key]==pytest.approx(independently[key])
    previous=json.loads(OLD.read_text())
    assert load_beam_document(previous)[0].model_dump(mode='json')==with_study_seat_inset(previous)
    assert len(load_beam_document(previous)[1]['modeled_bodies'])==8


@pytest.mark.parametrize('mutation',['profile','missing_support','clearance','short_axle','reference','duplicate','missing_side','wrong_face','in_hole','outside_plate','invalid_member','bool'])
def test_reject_invalid_rear_support_atomically(mutation):
    raw=json.loads(FIXTURE.read_text());support=raw['rear_support']; before=copy.deepcopy(raw)
    if mutation=='profile': raw['cad_profile']='explicit-tube-graph-v1'
    elif mutation=='missing_support': raw['rear_support']=None
    elif mutation=='clearance': support['axle_diameter_mm']=12
    elif mutation=='short_axle': support['axle_length_mm']=157
    elif mutation=='reference': support['dropouts']['left_reference_y_mm']=70
    elif mutation=='duplicate': support['connections'].append(copy.deepcopy(support['connections'][0]))
    elif mutation=='missing_side': support['connections']=[c for c in support['connections'] if c['side']=='left']
    elif mutation=='wrong_face': support['connections'][0]['side']='drive'
    elif mutation=='in_hole': raw['reference_assembly']['frame']['geometry']['topology']['joints'][1]['position_mm'][0]=0
    elif mutation=='outside_plate': raw['reference_assembly']['frame']['geometry']['topology']['joints'][1]['position_mm'][0]=30
    elif mutation=='invalid_member': support['connections'][0]['member']='missing'
    else: support['axle_diameter_mm']=True
    mutated=copy.deepcopy(raw)
    with pytest.raises(ValueError): load_beam_document(raw)
    assert raw==mutated and raw!=before


@pytest.mark.asyncio
async def test_physical_beam_cli_and_mcp_roundtrip(tmp_path):
    raw=json.loads(FIXTURE.read_text());source=tmp_path/'assembly.json';source.write_text(json.dumps(raw['reference_assembly']))
    support=tmp_path/'support.json';support.write_text(json.dumps(raw['rear_support']))
    env={**os.environ,'PYTHONPATH':str(ROOT/'src')}
    cli=subprocess.run([sys.executable,'-m','bikecraft.cli','beam-document-create',str(source),'--rear-support',str(support)],env=env,text=True,capture_output=True,check=True)
    expected=with_study_seat_inset(raw)
    assert json.loads(cli.stdout)==expected
    params=StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer),ClientSession(reader,writer) as session:
        await session.initialize()
        created=await session.call_tool('beam_document_create',{'document':raw['reference_assembly'],'rear_support':raw['rear_support']})
        assert not created.isError and decode_result(created)==expected
        loaded=await session.call_tool('beam_document_load',{'study':raw})
        assert not loaded.isError and decode_result(loaded)==expected
        result=await session.call_tool('beam_document_solve',{'study':raw})
        assert not result.isError and len(decode_result(result)['modeled_bodies'])==11


def check_artifacts(result,raw):
    folder=Path(result['directory']); assert result['body_count']==11
    assert json.loads((folder/'document.json').read_text())==with_study_seat_inset(raw)
    bodies=json.loads((folder/'semantic-map.json').read_text())['bodies']
    assert {'rear_dropout_left','rear_dropout_drive','beam_rear_axle'} <= bodies.keys()
    assert not any('seat_tube' in name.lower() or 'seatpost' in name.lower() or 'wheel' in name.lower() for name in bodies)
    interfaces=json.loads((folder/'interfaces.json').read_text())
    assert len(interfaces['rear_support']['connections'])==4
    data=json.loads((folder/'validation.json').read_text())
    assert any(row['body']=='beam_rear_axle' and row['passed'] for row in data['tube_checks'])
    assert len([row for row in data['rear_triangle_checks'] if row.get('feature')=='axle'])==2
    for kind in ('native_roundtrip','step_roundtrip'):
        assert len(data[kind]['body_checks'])==11 and all(c['closed'] and c['passed'] for c in data[kind]['body_checks'])
    return folder


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='Requires SolidCraft')
async def test_physical_beam_cli_and_mcp_real_cad(tmp_path):
    raw=json.loads(FIXTURE.read_text());env={**os.environ,'PYTHONPATH':str(ROOT/'src'),'BIKECRAFT_OUTPUT_DIR':str(tmp_path)}
    cli=subprocess.run([sys.executable,'-m','bikecraft.cli','beam-document-build',str(FIXTURE)],env=env,text=True,capture_output=True,check=True,timeout=300)
    check_artifacts(json.loads(cli.stdout),raw)
    params=StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer),ClientSession(reader,writer) as session:
        await session.initialize()
        result=await session.call_tool('beam_document_build',{'study':raw})
        assert not result.isError
        check_artifacts(decode_result(result),raw)
