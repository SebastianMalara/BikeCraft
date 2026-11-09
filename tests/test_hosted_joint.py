"""Hosted nodes follow modeled members in multiple supported geometries."""
import copy
import json
from pathlib import Path
import pytest
from bikecraft import native_runtime
from bikecraft.geometry import solve
from bikecraft.models import FrameSpec
from bikecraft.beam_study import load_beam_document

ROOT=Path(__file__).resolve().parents[1]


def mixte(): return json.loads((ROOT/'examples/mixte-hosted-joint-study.json').read_text())
def beam(): return json.loads((ROOT/'examples/beam-hosted-joint-study.json').read_text())


def test_mixte_joint_follows_host_and_links_all_members():
    raw=mixte(); py=solve(FrameSpec.model_validate(raw));native=native_runtime.run('frame.solve',{'document':raw})
    host=py['rear_triangle']['stays']['chain_left'];expected=[a+.65*(b-a) for a,b in zip(host['start_mm'],host['end_mm'])]
    for tube in ('longherone-left','cross-left'):
        a=next(t for t in py['extra_tubes'] if t['id']==tube);b=next(t for t in native['extra_tubes'] if t['id']==tube)
        assert a['end']==pytest.approx(expected) and b['end']==pytest.approx(expected)
    report=native_runtime.run('frame.connectivity',{'document':raw})
    for tube in ('longherone-left','cross-left'):
        assert any({e['a'],e['b']}=={'extra_tube_'+tube,'rear_chain_left'} and e['basis']=='declared_hosted_joint:joint:mixte-left' for e in report['connections'])
    changed=copy.deepcopy(raw);changed['rear_triangle']['stays']['chain_left']['start_offset_mm'][0]+=10
    moved=native_runtime.run('frame.solve',{'document':changed})
    before=next(t for t in native['extra_tubes'] if t['id']=='cross-left')['end']
    after=next(t for t in moved['extra_tubes'] if t['id']=='cross-left')['end']
    assert after[0]-before[0]==pytest.approx(3.5)


def test_beam_hosted_joint_drives_multiple_members():
    raw=beam(); _,out=load_beam_document(raw)
    base=next(t for t in out['members'] if t['id']=='beam-base')
    target=[a+.52*(b-a) for a,b in zip(base['start'],base['end'])]
    for side in ('left','drive'):
        assert next(t for t in out['members'] if t['id']=='rear-'+side)['start']==pytest.approx(target)
    assert any(e['basis']=='declared_hosted_joint' for e in out['connectivity']['connections'])
    changed=copy.deepcopy(raw);changed['reference_assembly']['frame']['geometry']['reach']+=30
    _,out2=load_beam_document(changed)
    assert next(t for t in out2['members'] if t['id']=='rear-left')['start'][0]-target[0]==pytest.approx(15.6)


@pytest.mark.parametrize('kind',['missing','cycle','rear_axle','both','neither','omitted','bent'])
def test_invalid_hosts_fail_without_mutation(kind):
    raw=mixte();joint=raw['topology']['joints'][0]
    if kind=='missing':joint['host']['tube']='missing'
    if kind=='cycle':joint['host']['tube']='cross-left'
    if kind=='rear_axle':joint['host']['tube']='rear_axle'
    if kind=='both':joint['position_mm']=[0,0,0]
    if kind=='neither':joint.pop('host')
    if kind=='omitted':joint['host']['tube']='top_tube'
    if kind=='bent':raw['rear_triangle']['stays']['chain_left']['bends']=[{'fraction':.5,'offset_y_mm':10,'offset_z_mm':0,'radius_mm':60}]
    original=copy.deepcopy(raw)
    with pytest.raises(ValueError): solve(FrameSpec.model_validate(raw))
    with pytest.raises(native_runtime.NativeCoreError): native_runtime.run('frame.solve',{'document':raw})
    assert raw==original


@pytest.mark.asyncio
async def test_hosted_joint_cli_and_mcp_contract():
    import os,subprocess,sys
    from mcp import ClientSession,StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result
    doc=mixte();env={**os.environ,'PYTHONPATH':str(ROOT/'src')}
    result=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','solve',str(ROOT/'examples/mixte-hosted-joint-study.json')],env=env,text=True))
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        response=await session.call_tool('core_execute',{'request':{'contract_version':1,'operation':'frame.solve','payload':{'document':doc}}})
        assert not response.isError and decode_result(response)['result']==result


@pytest.mark.asyncio
@pytest.mark.skipif(__import__('os').environ.get('BIKECRAFT_INTEGRATION')!='1',reason='Requires SolidCraft')
async def test_hosted_joint_real_cad_two_topologies(tmp_path):
    from bikecraft.solidcraft import build_frame
    from bikecraft.beam_study import build_beam
    for result in (await build_frame(FrameSpec.model_validate(mixte()),root=tmp_path), await build_beam(beam(),root=tmp_path)):
        validation=json.loads((Path(result['directory'])/'validation.json').read_text())
        for key in ('native_roundtrip','step_roundtrip'):
            assert len(validation[key]['body_checks'])==result['body_count']
            assert all(v['passed'] for v in validation[key]['body_checks'])


def test_cyclic_hosted_joint_edit_is_atomic():
    from bikecraft.specifications import from_geometry
    raw=mixte();document=from_geometry(FrameSpec.model_validate(raw),origin_format='legacy_v0.1').model_dump(mode='json')
    before=copy.deepcopy(document);changed=copy.deepcopy(document['geometry']['topology'])
    changed['joints'][0]['host']['tube']='cross-left'
    response=native_runtime.execute({'contract_version':1,'operation':'project.geometry','payload':{'document':document,'changes':{'topology':changed}}})
    assert not response['ok'] and 'result' not in response and document==before
