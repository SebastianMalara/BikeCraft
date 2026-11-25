"""Opt-in physical cargo box profile remains distinct from the legacy study."""
import copy
import json
import math
from pathlib import Path

import pytest
from seat_inset_expectations import with_study_seat_inset

from bikecraft.bakfiets_document import create_bakfiets_document, load_bakfiets_document
from bikecraft.solidcraft import compile_bakfiets

ROOT=Path(__file__).resolve().parents[1]
FIXTURE=ROOT/'examples/bakfiets-bucket-study-document.json'


def test_bucket_profile_roundtrip_and_two_resolved_poses():
    study=json.loads(FIXTURE.read_text())
    reopened, pose=load_bakfiets_document(study)
    assert reopened.model_dump(mode='json') == with_study_seat_inset(study)
    first=compile_bakfiets(study['document'],study['configuration'],0,study['bucket_wall_mm'])
    second=compile_bakfiets(study['document'],study['configuration'],32,study['bucket_wall_mm'])
    bucket=first['bakfiets_bucket']
    assert second['bakfiets_bucket'] == bucket
    assert first['bakfiets']['pose']['fork_pin_mm'] != second['bakfiets']['pose']['fork_pin_mm']
    assert bucket['min_mm'] == pose['neutral']['bucket_min_mm']
    assert bucket['max_mm'] == pose['neutral']['bucket_max_mm']
    l,w,h=[b-a for a,b in zip(bucket['min_mm'],bucket['max_mm'])]
    assert bucket['volume_mm3'] == pytest.approx(l*w*h-(l-10)*(w-10)*(h-5))
    assert any(c['command']=='solid.extrude' and c['params'].get('name')=='bakfiets_bucket_cavity' for c in first['commands'])
    assert 'bakfiets_bucket' not in compile_bakfiets(study['document'],study['configuration'],32)


@pytest.mark.parametrize('value',[True,float('nan'),float('inf'),0,0.49,31,'5'])
def test_invalid_bucket_wall_rejected_without_mutation(value):
    study=json.loads(FIXTURE.read_text()); study['bucket_wall_mm']=value
    before=repr(study)
    with pytest.raises(ValueError): load_bakfiets_document(study)
    assert repr(study)==before


def test_old_and_new_profiles_cannot_be_confused():
    study=json.loads(FIXTURE.read_text())
    study['cad_profile']='nominal-long-john-v1'
    with pytest.raises(ValueError): load_bakfiets_document(study)
    study['cad_profile']='nominal-long-john-bucket-v1'; study.pop('bucket_wall_mm')
    with pytest.raises(ValueError): load_bakfiets_document(study)

@pytest.mark.skipif(__import__('os').environ.get('BIKECRAFT_INTEGRATION') != '1',reason='Requires SolidCraft')
def test_bucket_persistent_job_retains_profile_and_verified_body(tmp_path):
    import time
    from bikecraft.bakfiets_document import start_bakfiets_document_job
    from bikecraft.build_jobs import BuildJobs
    study=json.loads(FIXTURE.read_text()); jobs=BuildJobs(tmp_path/'jobs')
    started=start_bakfiets_document_job(study,root=jobs.root)
    deadline=time.monotonic()+120
    while time.monotonic()<deadline:
        state=jobs.status(started['job_id'])
        if state['status'] in {'complete','failed','interrupted','cancelled'}: break
        time.sleep(.1)
    assert state['status']=='complete',state
    folder=Path(state['result']['directory'])
    manifest=json.loads((folder/'manifest.json').read_text())
    assert manifest['study']['bucket_wall_mm']==5
    validation=json.loads((folder/'validation.json').read_text())
    assert validation['bakfiets_bucket_check']['passed']
    for mode in ('native_roundtrip','step_roundtrip'):
        assert any(row['body']=='bakfiets_bucket' and row['passed'] for row in validation[mode]['body_checks'])

@pytest.mark.asyncio
async def test_bucket_cli_and_mcp_create(tmp_path):
    import os, subprocess, sys
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result
    env={**os.environ,'PYTHONPATH':str(ROOT/'src')}
    result=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','bakfiets-document-create',
        str(ROOT/'examples/step-through-study.json'),'--configuration',str(ROOT/'examples/bakfiets-long-john-study.json'),
        '--angle-deg','32','--bucket-wall-mm','5'],env=env,text=True))
    assert result==with_study_seat_inset(json.loads(FIXTURE.read_text()))
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        created=await session.call_tool('bakfiets_document_create',{'document':result['document'],
            'configuration':result['configuration'],'handlebar_deg':32,'bucket_wall_mm':5})
        assert not created.isError and decode_result(created)==result
        loaded=await session.call_tool('bakfiets_document_load',{'study':result})
        assert not loaded.isError and decode_result(loaded)==result


def test_job_rejects_explicit_null_thickness():
    from bikecraft.build_jobs import _normalize_study
    from bikecraft.specifications import SpecDocument
    study=json.loads(FIXTURE.read_text())
    with pytest.raises(ValueError):
        _normalize_study(SpecDocument.model_validate(study['document']),
            {'kind':'bakfiets','configuration':study['configuration'],'handlebar_deg':32,'bucket_wall_mm':None})


@pytest.mark.asyncio
async def test_bucket_saved_study_connectivity_cli_mcp_and_reopen(tmp_path):
    """Saved bucket file -> generic project-connectivity on CLI and MCP.

    The open bucket is a CAD body: the saved study keeps the same fixed
    two-steerer subgraph plus the additive resolved base frame, and adds no
    bucket, linkage or invented members. The low cross tube appears only as
    the base frame's declared extra tube inside `base_frame`.
    """
    import os, subprocess, sys
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft import native_runtime
    from bikecraft.solidcraft import decode_result
    source=json.loads(FIXTURE.read_text())
    payload={key:source[key] for key in ('document','configuration','handlebar_deg')}
    expected=native_runtime.run('project.connectivity',{'kind':'bakfiets',**payload})
    assert expected['state']=='available'
    graph=expected['graph']
    assert set(expected)=={'kind','state','graph','nominal_graph'}
    assert set(graph)=={'basis','anchors_mm','members','base_frame','base_frame_shared_cad_bodies'}
    assert graph['basis']=='shared_nominal_centerline_datum'
    assert set(graph['anchors_mm'])=={'middle_bottom','middle_top','front_bottom','front_top'}
    assert graph['members']=={
        'Head_tube_PROXY':['middle_bottom','middle_top'],
        'bakfiets_front_head':['front_bottom','front_top'],
        'bakfiets_upper_boom':['middle_top','front_top'],
        'bakfiets_lower_boom':['middle_bottom','front_bottom']}
    assert 'bucket' not in json.dumps(graph)
    # The low cross tube stays out of the fixed subgraph; it appears only as
    # the base frame's declared extra tube inside the additive base_frame.
    assert 'traverso' not in json.dumps(graph['members'])
    assert 'extra_tube_traverso-basso' in {m['id'] for m in graph['base_frame']['members']}
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    saved=tmp_path/'bucket-study.json';saved.write_text(json.dumps(source))
    def cli(path,*options):
        return subprocess.run([sys.executable,'-m','bikecraft.cli','project-connectivity',str(path),*options],env=env,text=True,capture_output=True)
    run=cli(saved)
    assert run.returncode==0 and json.loads(run.stdout)==expected
    assert json.loads(cli(saved,'--kind','bakfiets').stdout)==expected
    bad=cli(saved,'--kind','tandem')
    assert bad.returncode==2 and 'does not match' in bad.stderr and not bad.stdout
    loaded=tmp_path/'reloaded.json'
    loaded.write_text(subprocess.check_output([sys.executable,'-m','bikecraft.cli','bakfiets-document-load',str(saved)],env=env,text=True))
    assert json.loads(cli(loaded).stdout)==expected
    params=StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        reply=await session.call_tool('project_connectivity',{'document':source})
        assert not reply.isError and decode_result(reply)==expected
        reply=await session.call_tool('project_connectivity',{'document':source,'kind':'bakfiets'})
        assert not reply.isError and decode_result(reply)==expected
        reply=await session.call_tool('project_connectivity',{'document':source,'kind':'tandem'})
        assert reply.isError and 'does not match' in reply.content[0].text
    assert source==json.loads(FIXTURE.read_text())
