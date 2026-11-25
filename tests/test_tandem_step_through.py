"""Saved nominal tandem with a bounded step-through front frame."""
import copy
import json
import math
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from seat_inset_expectations import with_study_seat_inset

from bikecraft import native_runtime
from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.solidcraft import compile_tandem, decode_result
from bikecraft.tandem_document import create_tandem_document, load_tandem_document

FIXTURE = Path('examples/tandem-step-through-study-document.json')
FRAME = Path('examples/step-through-study.json')
CONFIG = Path('examples/tandem-two-station-study.json')


def fixture():
    return json.loads(FIXTURE.read_text())


def test_step_through_portable_inventory_and_graph():
    raw=fixture(); before=copy.deepcopy(raw)
    made=create_tandem_document(json.loads(FRAME.read_text()),json.loads(CONFIG.read_text())).model_dump(mode='json')
    assert made==with_study_seat_inset(raw)
    study,solved=load_tandem_document(raw)
    assert raw==before and study.cad_profile=='nominal-planar-v1'
    graph=solved['frame_connectivity']
    assert graph['members']['tandem_boom']==['captain_bb','stoker_bb']
    plan=compile_tandem(study.document.model_dump(mode='json'),study.configuration)
    names=[c['params']['body_name'] for c in plan['commands'] if c['command'].startswith('solid.') and 'body_name' in c['params']]
    assert len(names)==11 and 'top_tube' not in names and 'extra_tube_traverso_basso' in names
    assert not any('chainstay_PROXY' in name or 'seatstay_PROXY' in name for name in names)
    freecad=make_freecad_plan(raw)
    assert {body['name'] for body in freecad['bodies']}=={
        'down_tube','extra_tube_traverso_basso','head_tube','bb_shell','seat_tube',
        'tandem_boom','tandem_stoker_seat','tandem_stoker_top','tandem_seat_stay',
        'tandem_chain_stay','tandem_stoker_bb'}
    assert freecad['datums']['rear_axle']['origin_mm']==graph['anchors_mm']['rear_axle']
    assert freecad['datums']['stoker_bb_axis']['origin_mm']==graph['anchors_mm']['stoker_bb']
    expected=next(row for row in plan['geometry']['extra_tubes'] if row['id']=='traverso-basso')
    actual=next(row for row in freecad['bodies'] if row['name']=='extra_tube_traverso_basso')
    assert [actual['start'],actual['end']]==[expected['start'],expected['end']]


@pytest.mark.parametrize('host',['rear_axle','joint:unsupported','traverso-basso'])
def test_step_through_rejects_unsafe_host_without_mutation(host,tmp_path):
    raw=fixture();raw['document']['geometry']['topology']['extra_tubes'][0]['end']['tube']=host
    before=copy.deepcopy(raw)
    from bikecraft.freecad_export import build_freecad
    with pytest.raises(ValueError): build_freecad(raw,tmp_path/'unsafe.FCStd')
    assert raw==before and list(tmp_path.iterdir())==[]


@pytest.mark.asyncio
async def test_step_through_document_cli_and_mcp(tmp_path):
    source=fixture();env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    created=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','tandem-document-create',str(FRAME),'--configuration',str(CONFIG)],env=env,text=True))
    expected=with_study_seat_inset(source)
    assert created==expected
    saved=tmp_path/'study.json';saved.write_text(json.dumps(source))
    loaded=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','tandem-document-load',str(saved)],env=env,text=True))
    assert loaded==expected
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            result=await session.call_tool('tandem_document_load',{'study':source})
            assert not result.isError and decode_result(result)==expected
            report=await session.call_tool('tandem_document_solve',{'study':source})
            assert not report.isError and decode_result(report)['frame_connectivity'] is not None


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION')!='1',reason='Requires local FreeCAD')
def test_real_freecad_and_step_reopen_preserve_step_through(tmp_path):
    from bikecraft.freecad_export import build_freecad, build_freecad_step
    source=fixture();frame=source['document']
    resolved=native_runtime.run('frame.solve',{'document':frame})
    extra=next(row for row in resolved['extra_tubes'] if row['id']=='traverso-basso')
    native=build_freecad(source,tmp_path/'step-through.FCStd')
    assert native['profile']=='nominal-planar-tandem-v1' and len(native['bodies'])==11
    assert 'top_tube' not in native['bodies'] and 'extra_tube_traverso_basso' in native['bodies']
    length=math.dist(extra['start'],extra['end']);wall=extra['wall_mm'];od=extra['diameter_mm']
    assert native['bodies']['extra_tube_traverso_basso']['volume_mm3']==pytest.approx(math.pi*wall*(od-wall)*length,rel=1e-6)
    step=build_freecad_step(source,tmp_path/'step-through.step')
    assert step['units']=='mm' and step['solid_count']==11 and step['matching']=='geometry_multiset'


@pytest.mark.asyncio
async def test_step_through_saved_study_connectivity_cli_mcp_and_reopen(tmp_path):
    """Saved step-through file -> generic project-connectivity on CLI and MCP.

    The station subgraph (`members`) is the shared tandem skeleton and stays
    free of front-frame bodies; the resolved front frame, with the low cross
    tube and no top tube, is the additive `front_frame` graph.
    """
    source=fixture();env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    saved=tmp_path/'step-through-study.json';saved.write_text(json.dumps(source))
    expected=native_runtime.run('project.connectivity',{'kind':'tandem',
        **{key:source[key] for key in ('document','configuration','handlebar_deg') if key in source}})
    assert expected['state']=='available'
    members=expected['graph']['members']
    assert 'top_tube' not in members and 'extra_tube_traverso-basso' not in members
    front=expected['graph']['front_frame']
    assert {m['id'] for m in front['members']}=={'bb_shell','seat_tube','head_tube','down_tube','extra_tube_traverso-basso'}
    assert members['tandem_boom']==['captain_bb','stoker_bb']
    assert expected['graph']['abstract_anchors']==['rear_axle']
    def cli(path,*options):
        return subprocess.run([sys.executable,'-m','bikecraft.cli','project-connectivity',str(path),*options],env=env,text=True,capture_output=True)
    run=cli(saved)
    assert run.returncode==0 and json.loads(run.stdout)==expected
    # Explicit matching kind is accepted; a mismatched one or overrides are rejected.
    assert json.loads(cli(saved,'--kind','tandem').stdout)==expected
    bad=cli(saved,'--kind','bakfiets')
    assert bad.returncode==2 and 'does not match' in bad.stderr and not bad.stdout
    # Reopen through the portable loader, then query the reloaded file again.
    loaded=tmp_path/'reloaded.json'
    loaded.write_text(subprocess.check_output([sys.executable,'-m','bikecraft.cli','tandem-document-load',str(saved)],env=env,text=True))
    assert json.loads(cli(loaded).stdout)==expected
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            reply=await session.call_tool('project_connectivity',{'document':source})
            assert not reply.isError and decode_result(reply)==expected
            reply=await session.call_tool('project_connectivity',{'document':source,'kind':'bakfiets'})
            assert reply.isError and 'does not match' in reply.content[0].text
    assert source==fixture()
