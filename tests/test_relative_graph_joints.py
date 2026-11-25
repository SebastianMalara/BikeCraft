"""Datum-relative joints follow geometry without implying physical attachment."""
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

from bikecraft import native_runtime
from bikecraft.geometry import solve
from bikecraft.models import FrameSpec
from bikecraft.solidcraft import build_frame, decode_result
from bikecraft.specifications import from_geometry

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / 'examples/relative-joint-loop-study.json'


def test_relative_joints_follow_references_by_frame_axis_offsets():
    raw=json.loads(FIXTURE.read_text())
    variants=[raw, {**raw,'reach':raw['reach']+35,'seat_length':raw.get('seat_length',500)+30,'chainstay':raw.get('chainstay',420)+25}]
    frames=[]
    for data in variants:
        python=solve(FrameSpec.model_validate(data))
        native=native_runtime.run('frame.solve',{'document':data})
        for joint, tube in zip(data['topology']['joints'],python['extra_tubes']):
            expected=[a+b for a,b in zip(python['points'][joint['reference']],joint['position_mm'])]
            assert tube['start'] == pytest.approx(expected)
        for left,right in zip(native['extra_tubes'],python['extra_tubes']):
            assert left['start'] == pytest.approx(right['start'])
            assert left['end'] == pytest.approx(right['end'])
        frames.append(python)
    for i in range(3): assert frames[0]['extra_tubes'][i]['start'] != pytest.approx(frames[1]['extra_tubes'][i]['start'])
    graph=native_runtime.run('frame.connectivity',{'document':raw})
    entry=next(a for a in graph['anchors'] if a['host']=='joint:a')
    assert entry['host_kind']=='nominal_joint' and entry['joint_reference']=='head_top'
    assert entry['joint_offset_mm']==[-200,0,-250]
    assert not any({x['a'],x['b']}=={'head_tube','extra_tube_ab'} for x in graph['connections'])


def test_relative_joints_default_and_invalid_reference():
    old=json.loads((ROOT/'examples/nominal-joint-loop-study.json').read_text())
    spec=FrameSpec.model_validate(old)
    assert 'reference' not in spec.model_dump(mode='json')['topology']['joints'][0]
    explicit=copy.deepcopy(old);explicit['topology']['joints'][0]['reference']='bb'
    assert solve(FrameSpec.model_validate(explicit))['extra_tubes'] == solve(spec)['extra_tubes']
    invalid=copy.deepcopy(old);invalid['topology']['joints'][0]['reference']='nonexistent'
    with pytest.raises(ValueError): FrameSpec.model_validate(invalid)
    with pytest.raises(native_runtime.NativeCoreError): native_runtime.run('frame.solve',{'document':invalid})


@pytest.mark.parametrize('reference',['bb','head_bottom','head_top','seat_top','rear_axle'])
def test_each_joint_reference_uses_frame_axes(reference):
    raw=json.loads(FIXTURE.read_text())
    raw['topology']['joints'][0]['reference']=reference
    python=solve(FrameSpec.model_validate(raw))
    native=native_runtime.run('frame.solve',{'document':raw})
    expected=[a+b for a,b in zip(python['points'][reference],raw['topology']['joints'][0]['position_mm'])]
    assert python['extra_tubes'][0]['start'] == pytest.approx(expected)
    assert native['extra_tubes'][0]['start'] == pytest.approx(expected)


@pytest.mark.asyncio
async def test_relative_joint_fixture_cli_mcp_roundtrip(tmp_path):
    raw=json.loads(FIXTURE.read_text());topology=raw.pop('topology')
    doc=from_geometry(FrameSpec.model_validate(raw),origin_format='legacy_v0.1').model_dump(mode='json',exclude_none=True)
    source=tmp_path/'frame.json';source.write_text(json.dumps(doc))
    env={**os.environ,'PYTHONPATH':str(ROOT/'src')}
    cli=subprocess.run([sys.executable,'-m','bikecraft.cli','geometry',str(source),'--changes',json.dumps({'topology':topology})],env=env,text=True,capture_output=True,check=True)
    expected=json.loads(cli.stdout)
    params=StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer),ClientSession(reader,writer) as session:
        await session.initialize()
        response=await session.call_tool('project_geometry',{'document':doc,'changes':{'topology':topology}})
        assert not response.isError and decode_result(response)['document']==expected
        bad=copy.deepcopy(topology);bad['joints'][0]['reference']='invalid'
        rejected=await session.call_tool('core_execute',{'request':{'contract_version':1,'operation':'project.geometry','payload':{'document':expected,'changes':{'topology':bad}}}})
        assert not rejected.isError and not decode_result(rejected)['ok'] and 'result' not in decode_result(rejected)


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='Requires SolidCraft')
async def test_relative_joints_cad_native_step_after_frame_edit(tmp_path):
    raw=json.loads(FIXTURE.read_text());raw['reach']+=35
    spec=FrameSpec.model_validate(raw)
    document = from_geometry(spec, origin_format='legacy_v0.1').model_dump(mode='json')
    frame = native_runtime.run('frame.solve', {'document': document, 'space': 'ground'})
    result=await build_frame(spec,root=tmp_path);folder=Path(result['directory'])
    for tube in frame['extra_tubes']:
        name='extra_tube_'+tube['id'];measure=json.loads((folder/(name+'-measure.json')).read_text())
        start,end=tube['start'],tube['end'];length=math.dist(start,end);r=tube['diameter_mm']/2
        assert measure['total']['volume_mm3']==pytest.approx(math.pi*tube['wall_mm']*(tube['diameter_mm']-tube['wall_mm'])*length,rel=.001)
        body,=measure['bodies'];assert body['center_of_mass']==pytest.approx([(a+b)/2 for a,b in zip(start,end)],abs=.001)
        for axis in range(3):
            extent=r*math.sqrt(1-((end[axis]-start[axis])/length)**2)
            assert body['bbox']['min'][axis]==pytest.approx(min(start[axis],end[axis])-extent,abs=.01)
            assert body['bbox']['max'][axis]==pytest.approx(max(start[axis],end[axis])+extent,abs=.01)
    for checks in json.loads((folder/'validation.json').read_text())['native_roundtrip'],json.loads((folder/'validation.json').read_text())['step_roundtrip']:
        assert checks['body_checks'] and all(x['closed'] and x['passed'] for x in checks['body_checks'])
