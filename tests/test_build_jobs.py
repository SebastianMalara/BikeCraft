"""Persistent job lifecycle and cross-process cancellation."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

import pytest
from bikecraft.build_jobs import BuildJobs, JobConflict
from bikecraft.solidcraft import BuildValidationError


def wait_for(jobs, job_id, states, timeout=20):
    until=time.monotonic()+timeout
    while time.monotonic()<until:
        job=jobs.status(job_id)
        if job['status'] in states: return job
        time.sleep(.1)
    pytest.fail(f"Job did not reach {states}: {job}")


def test_worker_launch_error_and_legacy_report_are_safe(tmp_path, monkeypatch, caplog):
    jobs = BuildJobs(tmp_path)
    secret = 'dummy-private-path-or-token'
    document = json.loads(Path('examples/albarda-custom-m.json').read_text())
    popen = subprocess.Popen

    def fail_to_launch(command, *args, **kwargs):
        if '_worker' in command:
            raise OSError(secret)
        return popen(command, *args, **kwargs)

    monkeypatch.setattr('bikecraft.build_jobs.subprocess.Popen', fail_to_launch)
    started = jobs.start(document)
    assert started['status'] == 'failed'
    assert started['error']['code'] == 'worker_start_failed'
    assert secret not in json.dumps(started) + caplog.text
    assert 'Traceback' in caplog.text

    path = tmp_path / started['job_id'] / 'job.json'
    stored = json.loads(path.read_text())
    stored['error'] = {'code': 'build_failed', 'message': secret}
    path.write_text(json.dumps(stored))
    loaded = jobs.status(started['job_id'])
    assert loaded['error']['code'] == 'build_failed'
    assert secret not in json.dumps(loaded)


def test_worker_validation_failure_does_not_persist_or_log_backend_detail(tmp_path, monkeypatch, caplog):
    jobs = BuildJobs(tmp_path)
    document = json.loads(Path('examples/albarda-custom-m.json').read_text())
    secret = 'dummy-token-in-backend-error'

    def run_in_test_process(folder, job):
        job['worker_pid'] = os.getpid()
        jobs._save(folder, job)
        return job

    async def fail_build(*args, **kwargs):
        raise BuildValidationError(secret)

    monkeypatch.setattr(jobs, '_launch', run_in_test_process)
    monkeypatch.setattr('bikecraft.solidcraft.build_frame', fail_build)
    started = jobs.start(document)
    jobs.run_worker(started['job_id'])
    job_json = (tmp_path / started['job_id'] / 'job.json').read_text()
    assert json.loads(job_json)['error']['code'] == 'validation_failed'
    assert 'Traceback' in caplog.text and 'BuildValidationError' in caplog.text
    assert secret not in job_json + caplog.text


def test_detached_cli_cancel_retry_and_identity(tmp_path, monkeypatch):
    exe=tmp_path/'slow-cad'
    marker=tmp_path/'started'
    exe.write_text('#!/usr/bin/env python3\nimport os,sys,time\nif "--version" in sys.argv: print("fake-cad 1"); sys.exit(0)\n' + f'open({str(marker)!r},"w").write(str(os.getpid()))\n' + 'time.sleep(60)\n')
    exe.chmod(0o755)
    monkeypatch.setenv('BIKECRAFT_OUTPUT_DIR',str(tmp_path/'output'))
    monkeypatch.setenv('BIKECRAFT_SOLIDCRAFT_CLI',str(exe))
    monkeypatch.setenv('CAD_STARTED',str(marker))
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    spec=Path('examples/albarda-custom-m.json').resolve()
    first=subprocess.run([sys.executable,'-m','bikecraft.cli','job-start',str(spec),'--key','sample'],env=env,capture_output=True,text=True,timeout=15)
    assert first.returncode==0,first.stderr
    started=json.loads(first.stdout); jobs=BuildJobs(); job_id=started['job_id']
    end=time.monotonic()+15
    while not marker.exists() and time.monotonic()<end: time.sleep(.1)
    assert marker.exists(), jobs.status(job_id)
    document=json.loads(spec.read_text())
    assert jobs.start(document,'sample')['job_id']==job_id
    altered=json.loads(json.dumps(document)); altered['geometry']['reach'] += 1
    with pytest.raises(JobConflict): jobs.start(altered,'sample')
    assert jobs.cancel(job_id)['status'] in ('cancelling','cancelled')
    cancelled=wait_for(jobs,job_id,{'cancelled','failed'})
    assert cancelled['status']=='cancelled',cancelled
    pid=int(marker.read_text())
    with pytest.raises(ProcessLookupError): os.kill(pid,0)
    # The first CLI call had PYTHONPATH, but a direct in-process retry need not.
    # Its detached worker must still import the checkout that owns this module.
    marker.unlink()
    monkeypatch.delenv('PYTHONPATH', raising=False)
    assert jobs.retry(job_id)['attempt']==2
    end=time.monotonic()+15
    while not marker.exists() and time.monotonic()<end: time.sleep(.1)
    assert marker.exists(), jobs.status(job_id)
    assert jobs.cancel(job_id)['status'] in ('cancelling','cancelled')
    assert wait_for(jobs,job_id,{'cancelled','failed'})['status']=='cancelled'
    assert not list((jobs.root/job_id).rglob('manifest.json'))


def test_missing_or_malformed_job_is_not_path_traversal(tmp_path):
    jobs=BuildJobs(tmp_path)
    with pytest.raises(ValueError): jobs.status('../other')


@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='requires installed SolidCraft')
def test_two_real_jobs_are_isolated_and_verified_then_damage_is_detected(tmp_path):
    jobs=BuildJobs(tmp_path/'jobs')
    original=json.loads(Path('examples/albarda-custom-m.json').read_text())
    first=jobs.start(original,'real-one')
    second_input=json.loads(json.dumps(original))
    second_input['geometry']['reach'] += 5
    second=jobs.start(second_input,'real-two')
    deadline=time.monotonic()+20
    while time.monotonic()<deadline:
        state_one=jobs.status(first['job_id'])['status']
        state_two=jobs.status(second['job_id'])['status']
        if state_one == state_two == 'running': break
        assert state_one not in {'complete','failed','interrupted'} and state_two not in {'complete','failed','interrupted'}
        time.sleep(.05)
    assert state_one == state_two == 'running'
    one=wait_for(jobs,first['job_id'],{'complete','failed','interrupted'},timeout=120)
    two=wait_for(jobs,second['job_id'],{'complete','failed','interrupted'},timeout=120)
    assert one['status']=='complete',one
    assert two['status']=='complete',two
    assert one['result']['directory'] != two['result']['directory']
    for job in (one,two):
        folder=Path(job['result']['directory'])
        manifest=json.loads((folder/'manifest.json').read_text())
        assert manifest['job_id']==job['job_id'] and manifest['input_sha256']==job['input_sha256']
        assert manifest['solidcraft_backend']['version'] and manifest['solidcraft_backend']['sha256']
        validation=json.loads((folder/'validation.json').read_text())
        assert validation['native_roundtrip']['body_checks'] and validation['step_roundtrip']['body_checks']
        assert jobs.start(json.loads((jobs.root/job['job_id']/'input.json').read_text()),
                          'real-one' if job is one else 'real-two')['attempt']==1
    Path(one['result']['step']).write_text('damaged')
    assert jobs.status(one['job_id'])['error']['code']=='artifact_corrupt'
    with pytest.raises(ValueError): jobs.artifact(one['job_id'],'step')
    manifest_path=Path(two['result']['directory'])/'manifest.json'
    tampered=json.loads(manifest_path.read_text()); tampered['revision']={'head':'forged'}
    manifest_path.write_text(json.dumps(tampered))
    assert jobs.status(two['job_id'])['error']['code']=='artifact_corrupt'


@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='requires installed SolidCraft')
def test_edited_assembly_job_verifies_seating_drivetrain_mass_and_reopens_single_bodies(tmp_path, monkeypatch):
    from bikecraft import native_runtime
    monkeypatch.setenv('BIKECRAFT_OUTPUT_DIR', str(tmp_path))
    document=json.loads(Path('tests/fixtures/core_contract/v1/assembly_drop.json').read_text())
    def edit(operation, changes):
        nonlocal document
        document=native_runtime.run(operation, {'document':document, 'changes':changes})['document']
    edit('project.geometry', {'reach':document['frame']['geometry']['reach']+7})
    edit('assembly.seating', {'post_kind':'dropper', 'dropper_travel_mm':150,
                              'dropper_compression_mm':150, 'saddle_tilt_deg':-8})
    edit('assembly.drivetrain', {'crank_phase_deg':37, 'selected_chainring':1, 'selected_cog':8})
    inventory=native_runtime.run('assembly.solve', {'document':document})['mass_properties']['inventory']
    edit('assembly.mass_properties', {'components':{row['id']:{
        'basis':'declared', 'source':'Synthetic integration fixture', 'mass_g':1000, 'mass_uncertainty_g':10,
        'center_mm':[0,0,100], 'center_basis':'assumed', 'center_source':'Synthetic coordinates',
        'center_uncertainty_mm':[5,5,5]} for row in inventory}})
    jobs=BuildJobs(tmp_path/'jobs')
    job_id=jobs.start(document)['job_id']
    job=wait_for(jobs, job_id, {'complete','failed','interrupted'}, timeout=240)
    assert job['status']=='complete', job
    folder=Path(job['result']['directory'])
    manifest=json.loads((folder/'manifest.json').read_text())
    assert manifest['engine']['id']=='rust-native'
    assert json.loads((folder/'document.json').read_text())==document
    assert manifest['document_sha256']==hashlib.sha256((folder/'document.json').read_bytes()).hexdigest()
    checks=json.loads((folder/'validation.json').read_text())
    for roundtrip in ('native_roundtrip','step_roundtrip'):
        assert checks[roundtrip]['body_checks'] and all(row['passed'] for row in checks[roundtrip]['body_checks'])
    assert checks['seating_checks']
    assert checks['drivetrain_checks'] and all(row['passed'] for row in checks['drivetrain_checks'])
    report=json.loads(jobs.artifact(job_id,'mass_report').read_text())
    assert report['document_sha256']==manifest['document_sha256']
    assert report['mass_properties']['groups']['combined']['mass_g']==1000*len(inventory)
    assert report['mass_properties']==native_runtime.run('assembly.solve', {'document':document})['mass_properties']
    for kind, filename in (('native','frame.solidcraft'), ('step','frame.step'),
                           ('mass_report','mass-report.json'), ('bom','BOM.csv')):
        assert hashlib.sha256(jobs.artifact(job_id,kind).read_bytes()).hexdigest()==manifest['artifacts'][filename]['sha256']
    source={body['name']:body for body in json.loads((folder/'measurements.json').read_text())['bodies']}
    for name in ('BB_shell_PROXY','front_end_stem_extension'):
        filename, data=jobs.body_step(job_id, name)
        assert filename==name+'.step' and name.encode() in data
        (tmp_path/filename).write_bytes(data)
        metrics=tmp_path/(name+'.json')
        subprocess.run([os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI','solidcraft-cli'), 'eval', str(tmp_path/filename),
                        '--json-out', str(metrics)], check=True, capture_output=True, timeout=60)
        imported,=json.loads(metrics.read_text())['bodies']
        assert imported['closed'] and imported['kernel']['shells']==1
        assert imported['volume_mm3']==pytest.approx(source[name]['volume_mm3'], rel=.001)
        for bound in ('min','max'):
            assert imported['bbox'][bound]==pytest.approx(source[name]['bbox'][bound], abs=.1)


def test_timeout_terminates_backend_and_is_reported(tmp_path,monkeypatch):
    exe=tmp_path/'timeout-cad'; marker=tmp_path/'timeout-started'
    exe.write_text('#!/usr/bin/env python3\nimport os,sys,time\nif "--version" in sys.argv: print("fake-cad 1"); sys.exit(0)\n'+f'open({str(marker)!r},"w").write(str(os.getpid()))\n'+'time.sleep(60)\n')
    exe.chmod(0o755)
    monkeypatch.setenv('BIKECRAFT_SOLIDCRAFT_CLI',str(exe))
    monkeypatch.setenv('BIKECRAFT_BUILD_TIMEOUT_SECONDS','1')
    jobs=BuildJobs(tmp_path/'jobs')
    job=jobs.start(json.loads(Path('examples/albarda-custom-m.json').read_text()))
    failed=wait_for(jobs,job['job_id'],{'failed','interrupted'},timeout=20)
    assert failed['error']['code']=='timeout',failed
    assert marker.exists()
    with pytest.raises(ProcessLookupError): os.kill(int(marker.read_text()),0)


def test_restart_marks_abandoned_running_job_interrupted_even_with_live_pid(tmp_path,monkeypatch):
    import hashlib
    from bikecraft.build_jobs import _atomic
    jobs=BuildJobs(tmp_path/'jobs')
    job_id='c'*32; folder=jobs.root/job_id; folder.mkdir()
    _atomic(folder/'job.json', {'job_id':job_id,'status':'running','worker_pid':os.getpid(),
            'updated_at':time.time(),'input_sha256':'x','attempt':1})
    assert jobs.status(job_id)['status']=='interrupted'


def test_partial_initialization_is_recovered(tmp_path):
    import hashlib
    jobs=BuildJobs(tmp_path/'jobs')
    key='recover'; folder=jobs.root/hashlib.sha256(key.encode()).hexdigest()[:32]
    folder.mkdir(); (folder/'input.json').write_text('{}')
    document=json.loads(Path('examples/albarda-custom-m.json').read_text())
    job=jobs.start(document,key)
    assert job['job_id']==folder.name and job['attempt']==1
    jobs.cancel(job['job_id'])
    wait_for(jobs,job['job_id'],{'cancelled','failed','interrupted'})


@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='requires installed SolidCraft')
def test_mass_reports_bind_stale_data_to_built_revision_and_manifest(tmp_path):
    import csv, io
    from bikecraft import native_runtime
    original=json.loads(Path('examples/albarda-custom-assembly.json').read_text())
    record={'basis':'measured','source':'scale fixture','mass_g':1200,'center_mm':[0,0,0],
            'center_basis':'declared','center_source':'fixture'}
    doc=native_runtime.run('assembly.mass_properties',{'document':original,'changes':{'components':{'frame':record}}})['document']
    doc=native_runtime.run('project.geometry',{'document':doc,'changes':{'reach':doc['frame']['geometry']['reach']+2}})['document']
    expected=native_runtime.run('assembly.solve',{'document':doc})['mass_properties']
    assert expected['inventory'][0]['status']=='stale'
    jobs=BuildJobs(tmp_path/'jobs'); started=jobs.start(doc,'mass-revision')
    result=wait_for(jobs,started['job_id'],{'complete','failed','interrupted'},timeout=120)
    assert result['status']=='complete',result
    directory=Path(result['result']['directory']); manifest=json.loads((directory/'manifest.json').read_text())
    report_path=jobs.artifact(started['job_id'],'mass_report'); bom_path=jobs.artifact(started['job_id'],'bom')
    report=json.loads(report_path.read_text()); assert report['mass_properties']==expected
    assert report['document_sha256']==manifest['document_sha256']
    for name,path in [('mass-report.json',report_path),('BOM.csv',bom_path)]:
        import hashlib
        assert manifest['artifacts'][name]['sha256']==hashlib.sha256(path.read_bytes()).hexdigest()
    rows=list(csv.DictReader(io.StringIO(bom_path.read_text())))
    frame=next(row for row in rows if row['id']=='frame')
    assert frame['status']=='stale' and frame['known_mass_g']=='0.0'
    assert json.loads(frame['record_json'])['source']=='scale fixture'
    bom_path.write_text('damaged')
    assert jobs.status(started['job_id'])['error']['code']=='artifact_corrupt'


def test_finished_jobs_past_the_retention_period_are_deleted(tmp_path, monkeypatch):
    # Ponytail audit #257: finished CAD job folders were never deleted.
    jobs = BuildJobs(tmp_path)
    monkeypatch.setattr(jobs, '_launch', lambda folder, job: (jobs._save(folder, job), job)[1])
    document = json.loads(Path('examples/albarda-custom-m.json').read_text())
    old, recent, running, undated = (jobs.start(document, key) for key in ('old', 'recent', 'running', 'undated'))
    for job, status, age_days in ((old, 'complete', 31), (recent, 'failed', 1), (running, 'running', 90), (undated, 'complete', None)):
        path = tmp_path / job['job_id'] / 'job.json'
        stored = json.loads(path.read_text())
        stored.update(status=status, updated_at=None if age_days is None else time.time() - age_days * 86400)
        if age_days is None:
            del stored['updated_at'], stored['created_at']  # ages from the file, not from 1970
        path.write_text(json.dumps(stored))
    jobs.start(document, 'new')
    assert not (tmp_path / old['job_id']).exists()
    assert all((tmp_path / job['job_id']).is_dir() for job in (recent, running, undated))
    assert jobs.removed == {old['job_id']}


@pytest.mark.parametrize('setting', ['', '0', '-1', 'nan', 'soon'])
def test_a_bad_retention_setting_keeps_fresh_results(tmp_path, monkeypatch, setting):
    monkeypatch.setenv('BIKECRAFT_JOB_RETENTION_DAYS', setting)
    jobs = BuildJobs(tmp_path)
    monkeypatch.setattr(jobs, '_launch', lambda folder, job: (jobs._save(folder, job), job)[1])
    document = json.loads(Path('examples/albarda-custom-m.json').read_text())
    done = jobs.start(document, 'done')
    path = tmp_path / done['job_id'] / 'job.json'
    path.write_text(json.dumps({**json.loads(path.read_text()), 'status': 'complete', 'updated_at': time.time() - 60}))
    jobs.start(document, 'next')
    assert (tmp_path / done['job_id']).is_dir()
