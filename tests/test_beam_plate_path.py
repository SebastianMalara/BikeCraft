"""A declared beam route may traverse a physical plate, not its axle datum."""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest
from seat_inset_expectations import with_study_seat_inset

from bikecraft.beam_study import load_beam_document, build_beam
from bikecraft.solidcraft import decode_result

ROOT=Path(__file__).resolve().parents[1]
FIXTURE=ROOT/'examples/beam-plate-path-study.json'


def fixture(): return json.loads(FIXTURE.read_text())


def test_plate_connections_drive_the_validated_nominal_path():
    source=fixture(); loaded,result=load_beam_document(source)
    expected = with_study_seat_inset(source)
    del expected['reference_assembly']['frame']['evidence']['seat_joint_inset']['reference']
    assert loaded.model_dump(mode='json',exclude_none=True)==expected
    path=result['connectivity']['head_to_bb_path']
    assert path[0]=='head_tube' and path[-1]=='bb_shell'
    assert any(node in path for node in ('dropout:left','dropout:drive'))
    assert 'rear_axle' not in path
    disconnected=copy.deepcopy(source)
    disconnected['cad_profile']='explicit-tube-graph-v1';disconnected.pop('rear_support')
    with pytest.raises(ValueError,match='declared nominal path'): load_beam_document(disconnected)
    bad=copy.deepcopy(source);bad['rear_support']['connections'][0]['side']='drive'
    with pytest.raises(ValueError,match='plate material'): load_beam_document(bad)
    assert source==fixture()


def test_axle_does_not_connect_opposite_plates():
    source=fixture(); topo=source['reference_assembly']['frame']['geometry']['topology']
    topo['extra_tubes']=[m for m in topo['extra_tubes'] if m['id'] not in ('chain-left','rear-drive')]
    source['rear_support']['connections']=[c for c in source['rear_support']['connections'] if c['member'] in ('rear-left','chain-drive')]
    with pytest.raises(ValueError,match='declared nominal path'): load_beam_document(source)


@pytest.mark.asyncio
async def test_beam_plate_document_cli_mcp_roundtrip():
    source=fixture();env={**os.environ,'PYTHONPATH':str(ROOT/'src')}
    loaded=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','beam-document-load',str(FIXTURE)],env=env,text=True))
    solved=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','beam-document-solve',str(FIXTURE)],env=env,text=True))
    assert loaded==load_beam_document(source)[0].model_dump(mode='json')
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        result=await session.call_tool('beam_document_solve',{'study':source})
        assert not result.isError and decode_result(result)==solved


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='Requires SolidCraft')
async def test_plate_path_real_native_step(tmp_path):
    result=await build_beam(fixture(),root=tmp_path); folder=Path(result['directory'])
    assert result['body_count']==10
    checks=json.loads((folder/'validation.json').read_text())
    for name in ('native_roundtrip','step_roundtrip'):
        assert len(checks[name]['body_checks'])==10 and all(c['passed'] for c in checks[name]['body_checks'])
    plan=json.loads((folder/'plan.json').read_text())
    assert any(x.startswith('dropout:') for x in plan['beam']['connectivity']['head_to_bb_path'])

@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='Requires SolidCraft')
async def test_plate_path_cli_and_mcp_real_cad(tmp_path):
    source=fixture();env={**os.environ,'PYTHONPATH':str(ROOT/'src'),'BIKECRAFT_OUTPUT_DIR':str(tmp_path)}
    cli=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','beam-document-build',str(FIXTURE)],env=env,text=True,timeout=180))
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        result=await session.call_tool('beam_document_build',{'study':source})
        assert not result.isError
        for output in (cli,decode_result(result)):
            folder=Path(output['directory']); assert output['body_count']==10
            plan=json.loads((folder/'plan.json').read_text())
            assert any(n.startswith('dropout:') for n in plan['beam']['connectivity']['head_to_bb_path'])
            checks=json.loads((folder/'validation.json').read_text())
            for kind in ('native_roundtrip','step_roundtrip'):
                assert len(checks[kind]['body_checks'])==10 and all(c['passed'] for c in checks[kind]['body_checks'])
