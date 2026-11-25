"""Portable explicit beam: no implicit standard seat tube or rear hardware."""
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

from bikecraft.beam_study import create_beam_document, load_beam_document, compile_beam
from bikecraft.solidcraft import decode_result

ROOT=Path(__file__).resolve().parents[1]
FIXTURE=ROOT/'examples/explicit-beam-study.json'


def test_beam_is_portable_explicit_and_uses_independent_rider_reference():
    raw=json.loads(FIXTURE.read_text()); original=copy.deepcopy(raw)
    source,solved=load_beam_document(raw)
    assert source.model_dump(mode='json')==with_study_seat_inset(raw)
    assert raw==original
    assert len(solved['members'])==6 and len(solved['modeled_bodies'])==8
    assert solved['seat_fit']['seat_axis_origin']==pytest.approx([50,30,600])
    assert solved['rear_axle_datum_mm'][1]==0
    names=set(solved['modeled_bodies'])
    assert {'Head_tube_PROXY','BB_shell_PROXY','extra_tube_beam_base','extra_tube_beam_front'} <= names
    assert not any(word in name.lower() for name in names for word in ('seat_tube','seatpost','dropout','wheel','seatstay'))
    by_id={m['id']:m for m in solved['members']}
    assert by_id['beam-base']['start']==pytest.approx([0,0,0])
    assert by_id['beam-base']['end']==pytest.approx([200,0,320])
    assert by_id['beam-front']['start']==pytest.approx([200,0,320])
    assert by_id['chain-left']['end'][1]==pytest.approx(source.reference_assembly.frame.geometry.rear_old/2)
    plan=compile_beam(source)
    assert not any(word in json.dumps(plan['commands']).lower() for word in ('bent_seat_tube_proxy','seatpost_body','rear_dropout'))
    assert create_beam_document(raw['reference_assembly']).model_dump(mode='json')==with_study_seat_inset(raw)


@pytest.mark.parametrize('mutation',['kind','version','seat','host','triangle','sleeve','disconnected','component','appearance'])
def test_beam_rejects_unsupported_or_disconnected_without_mutation(mutation):
    raw=json.loads(FIXTURE.read_text()); invalid=copy.deepcopy(raw)
    frame=invalid['reference_assembly']['frame']['geometry']; assembly=invalid['reference_assembly']
    if mutation=='kind': invalid['kind']='tandem'
    elif mutation=='version': invalid['study_document_version']=True
    elif mutation=='seat': assembly['seating'].pop('independent_fit_datum')
    elif mutation=='host': frame['topology']['extra_tubes'][0]['start']['tube']='seat_tube'
    elif mutation=='triangle': frame['rear_triangle']={}
    elif mutation=='sleeve': frame['seat_sleeve']={'length_mm':60,'wall_mm':1,'setback_mm':10,'radial_gap_mm':0}
    elif mutation=='component': assembly['front_end']={}
    elif mutation=='appearance': assembly['frame']['appearance']={'base':'#000000'}
    else: frame['topology']['extra_tubes'][1]['end']={'tube':'rear_axle','fraction':.5}
    before=copy.deepcopy(invalid)
    with pytest.raises(ValueError): load_beam_document(invalid)
    assert invalid==before


def test_shared_abstract_axle_does_not_connect_head_and_bottom_bracket():
    study=json.loads(FIXTURE.read_text())
    topology=study['reference_assembly']['frame']['geometry']['topology']
    template=topology['extra_tubes'][0]
    topology['extra_tubes']=[
        {**copy.deepcopy(template),'id':'bb-rear','start':{'tube':'bb_shell','fraction':.5},'end':{'tube':'rear_axle','fraction':.5}},
        {**copy.deepcopy(template),'id':'head-rear','start':{'tube':'head_tube','fraction':.5},'end':{'tube':'rear_axle','fraction':.5}}]
    with pytest.raises(ValueError,match='declared nominal path'):
        load_beam_document(study)


@pytest.mark.asyncio
async def test_beam_cli_and_mcp_use_same_portable_document(tmp_path):
    raw=json.loads(FIXTURE.read_text()); source=tmp_path/'assembly.json'; source.write_text(json.dumps(raw['reference_assembly']))
    env={**os.environ,'PYTHONPATH':str(ROOT/'src')}
    cli=subprocess.run([sys.executable,'-m','bikecraft.cli','beam-document-create',str(source)],env=env,text=True,capture_output=True,check=True)
    expected=with_study_seat_inset(raw)
    assert json.loads(cli.stdout)==expected
    reopened=subprocess.run([sys.executable,'-m','bikecraft.cli','beam-document-load',str(FIXTURE)],env=env,text=True,capture_output=True,check=True)
    assert json.loads(reopened.stdout)==expected
    solved=subprocess.run([sys.executable,'-m','bikecraft.cli','beam-document-solve',str(FIXTURE)],env=env,text=True,capture_output=True,check=True)
    params=StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer),ClientSession(reader,writer) as session:
        await session.initialize()
        created=await session.call_tool('beam_document_create',{'document':raw['reference_assembly']})
        assert not created.isError and decode_result(created)==expected
        loaded=await session.call_tool('beam_document_load',{'study':raw})
        assert not loaded.isError and decode_result(loaded)==expected
        result=await session.call_tool('beam_document_solve',{'study':raw})
        assert not result.isError and decode_result(result)==json.loads(solved.stdout)


def _check_real_artifacts(result, study):
    folder=Path(result['directory']); assert result['body_count']==8
    assert json.loads((folder/'document.json').read_text())==with_study_seat_inset(study)
    interfaces=json.loads((folder/'interfaces.json').read_text())
    assert interfaces['kind']=='beam-study-datums' and 'seatpost_axis' not in interfaces
    bodies=json.loads((folder/'semantic-map.json').read_text())['bodies']
    assert len(bodies)==8 and not any('seat_tube' in name.lower() or 'seatpost' in name.lower() or 'dropout' in name.lower() for name in bodies)
    solved=load_beam_document(study)[1]
    spec=study['reference_assembly']['frame']['geometry']
    measured_bodies={body['name']:body for body in json.loads((folder/'measurements.json').read_text())['bodies']}
    head_volume=math.pi/4*(spec['head_od']**2-spec['head_id']**2)*spec['head_length']
    bb_bore=spec['bb_bore'] if spec['bb_bore'] is not None else spec['bb_od']-4
    bb_volume=math.pi/4*(spec['bb_od']**2-bb_bore**2)*spec['bb_width']
    assert measured_bodies['Head_tube_PROXY']['volume_mm3']==pytest.approx(head_volume,rel=.001)
    assert measured_bodies['BB_shell_PROXY']['volume_mm3']==pytest.approx(bb_volume,rel=.001)
    a=math.radians(spec['head_angle']); head=[spec['reach']+math.cos(a)*spec['head_length']/2,0,spec['stack']-math.sin(a)*spec['head_length']/2]
    rear_x=-math.sqrt(spec['chainstay']**2-spec['bb_drop']**2); z=spec['bb_drop']; old=spec['rear_old']/2; half=spec['bb_width']/2
    knee=[200,0,320]
    expected={'beam-base':([0,0,0],knee),'beam-front':(knee,head),
              'chain-left':([0,half,0],[rear_x,old,z]),'chain-drive':([0,-half,0],[rear_x,-old,z]),
              'rear-left':(knee,[rear_x,old,z]),'rear-drive':(knee,[rear_x,-old,z])}
    for tube in solved['members']:
        name='extra_tube_'+tube['id'].replace('-','_')
        measured=json.loads((folder/(name+'-measure.json')).read_text())
        a,b=expected[tube['id']]
        assert tube['start']==pytest.approx(a) and tube['end']==pytest.approx(b)
        length=math.dist(a,b);r=tube['diameter_mm']/2
        assert measured['total']['volume_mm3']==pytest.approx(math.pi*tube['wall_mm']*(tube['diameter_mm']-tube['wall_mm'])*length,rel=.001)
        body,=measured['bodies'];assert body['center_of_mass']==pytest.approx([(x+y)/2 for x,y in zip(a,b)],abs=.001)
        for axis in range(3):
            extent=r*math.sqrt(1-((b[axis]-a[axis])/length)**2)
            assert body['bbox']['min'][axis]==pytest.approx(min(a[axis],b[axis])-extent,abs=.01)
            assert body['bbox']['max'][axis]==pytest.approx(max(a[axis],b[axis])+extent,abs=.01)
    validation=json.loads((folder/'validation.json').read_text())
    for kind in ('native_roundtrip','step_roundtrip'):
        assert validation[kind]['body_checks'] and all(c['closed'] and c['passed'] for c in validation[kind]['body_checks'])


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='Requires SolidCraft')
async def test_beam_real_cli_and_mcp_builds(tmp_path):
    raw=json.loads(FIXTURE.read_text());env={**os.environ,'PYTHONPATH':str(ROOT/'src'),'BIKECRAFT_OUTPUT_DIR':str(tmp_path)}
    cli=subprocess.run([sys.executable,'-m','bikecraft.cli','beam-document-build',str(FIXTURE)],env=env,text=True,capture_output=True,check=True,timeout=300)
    _check_real_artifacts(json.loads(cli.stdout),raw)
    params=StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer),ClientSession(reader,writer) as session:
        await session.initialize()
        result=await session.call_tool('beam_document_build',{'study':raw})
        assert not result.isError
        _check_real_artifacts(decode_result(result),raw)
