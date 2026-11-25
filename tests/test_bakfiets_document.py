"""Portable long-john inputs preserve pose through the verified CAD job."""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys
import time

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from seat_inset_expectations import with_study_seat_inset

from bikecraft import native_runtime
from bikecraft.assembly import load_project
from bikecraft.bakfiets_document import create_bakfiets_document, load_bakfiets_document, start_bakfiets_document_job
from bikecraft.build_jobs import BuildJobs, JobNotFound
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / 'examples'
STUDY = EXAMPLES / 'bakfiets-study-document.json'
FRAME = EXAMPLES / 'step-through-study.json'
CONFIG = EXAMPLES / 'bakfiets-long-john-study.json'


def test_cargo_document_pose_roundtrip_and_legacy_unchanged():
    frame, config, fixture = (json.loads(path.read_text()) for path in (FRAME, CONFIG, STUDY))
    original = copy.deepcopy(frame)
    made = create_bakfiets_document(frame, config, 32).model_dump(mode='json')
    assert made == with_study_seat_inset(fixture) and frame == original
    source, result = load_bakfiets_document(json.loads(json.dumps(made)))
    direct = native_runtime.run('project.bakfiets', {'document':made['document'], 'configuration':made['configuration'], 'handlebar_deg':32})
    assert result == direct and source.handlebar_deg == 32
    assert result['pose']['fork_deg'] == pytest.approx(21.4307953830)
    noncanonical = copy.deepcopy(made); noncanonical['configuration']['front_offset_x_mm'] = 820
    normalized, _ = load_bakfiets_document(noncanonical)
    assert type(normalized.configuration['front_offset_x_mm']) is float
    assert type(noncanonical['configuration']['front_offset_x_mm']) is int
    assert load_project(frame).model_dump(mode='json') == made['document']
    with pytest.raises(ValueError): load_project(made)


@pytest.mark.parametrize('mutation', [
    lambda s: s.update(study_document_version=True),
    lambda s: s.update(study_document_version=2),
    lambda s: s.update(kind='tandem'),
    lambda s: s.update(cad_profile='unknown'),
    lambda s: s.pop('cad_profile'),
    lambda s: s.pop('handlebar_deg'),
    lambda s: s.update(handlebar_deg=True),
    lambda s: s.update(handlebar_deg=float('nan')),
    lambda s: s.update(handlebar_deg=71),
    lambda s: s.update(extra='unknown'),
    lambda s: s['configuration'].pop('front_offset_x_mm'),
    lambda s: s['configuration'].update(front_offset_x_mm=0),
    lambda s: s['configuration'].update(unknown=1),
    lambda s: s['configuration'].update(handlebar_arm_mm=150, fork_arm_mm=25),
])
def test_cargo_document_rejects_invalid_or_unreachable_atomically(mutation, tmp_path):
    study = json.loads(STUDY.read_text()); mutation(study)
    before = copy.deepcopy(study)
    with pytest.raises(ValueError): start_bakfiets_document_job(study,root=tmp_path/'jobs')
    # NaN is deliberately compared by identity here rather than JSON equality.
    assert repr(study) == repr(before)
    assert not (tmp_path/'jobs').exists()


@pytest.mark.asyncio
async def test_cargo_document_cli_and_real_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH':str(ROOT/'src'), 'BIKECRAFT_OUTPUT_DIR':str(tmp_path)}
    create = subprocess.check_output([sys.executable,'-m','bikecraft.cli','bakfiets-document-create',str(FRAME),
                                      '--configuration',str(CONFIG),'--angle-deg','32'],env=env,text=True)
    file = tmp_path/'study.json'; file.write_text(create)
    reopened = json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','bakfiets-document-load',str(file)],env=env,text=True))
    assert reopened == json.loads(create)
    cli = json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','bakfiets-document-solve',str(file)],env=env,text=True))
    params = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        made = await session.call_tool('bakfiets_document_create', {'document':json.loads(FRAME.read_text()),
                                'configuration':json.loads(CONFIG.read_text()),'handlebar_deg':32})
        assert not made.isError and decode_result(made) == json.loads(create)
        loaded = await session.call_tool('bakfiets_document_load', {'study':json.loads(create)})
        assert not loaded.isError and decode_result(loaded) == reopened
        result = await session.call_tool('bakfiets_document_solve', {'study':json.loads(create)})
        assert not result.isError and decode_result(result) == cli


@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1',reason='Requires SolidCraft')
def test_cargo_document_real_verified_job_and_step(tmp_path):
    study = json.loads(STUDY.read_text()); jobs = BuildJobs(tmp_path/'jobs')
    started = start_bakfiets_document_job(study,root=jobs.root,idempotency_key='portable-cargo')
    deadline = time.monotonic()+120
    while time.monotonic()<deadline:
        state = jobs.status(started['job_id'])
        if state['status'] in {'complete','failed','interrupted','cancelled'}: break
        time.sleep(.1)
    assert state['status']=='complete', state
    folder = Path(state['result']['directory']); manifest=json.loads((folder/'manifest.json').read_text())
    assert manifest['study'] == {'kind':'bakfiets','configuration':study['configuration'],'handlebar_deg':32}
    assert json.loads((folder/'document.json').read_text()) == with_study_seat_inset(study)['document']
    validation = json.loads((folder/'validation.json').read_text())
    for mode in ('native_roundtrip','step_roundtrip'):
        assert validation[mode]['body_checks'] and all(row['passed'] for row in validation[mode]['body_checks'])
    assert {'bakfiets_front_head','bakfiets_tie_rod'} <= {row['body'] for row in validation['tube_checks']}
    assert jobs.artifact(started['job_id'],'step').is_file()
    options=jobs.root/started['job_id']/'build-options.json'
    data=json.loads(options.read_text()); data['study']['handlebar_deg']=0
    options.write_text(json.dumps(data))
    assert jobs.status(started['job_id'])['error']['code']=='artifact_corrupt'
    with pytest.raises(JobNotFound): jobs.artifact(started['job_id'],'step')


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1',reason='Requires SolidCraft')
async def test_cargo_document_cli_and_mcp_real_jobs(tmp_path):
    import asyncio
    env={**os.environ,'PYTHONPATH':str(ROOT/'src'),'BIKECRAFT_OUTPUT_DIR':str(tmp_path)}
    first=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','bakfiets-document-build',str(STUDY)],env=env,text=True))['job_id']
    jobs=BuildJobs(tmp_path/'jobs')
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        started=await session.call_tool('bakfiets_document_build',{'study':json.loads(STUDY.read_text())})
        assert not started.isError
        for job in (first,decode_result(started)['job_id']):
            deadline=time.monotonic()+120
            while time.monotonic()<deadline:
                state=jobs.status(job)
                if state['status'] in {'complete','failed','interrupted','cancelled'}: break
                await asyncio.sleep(.1)
            assert state['status']=='complete',state
            assert jobs.artifact(job,'native').is_file() and jobs.artifact(job,'step').is_file()
