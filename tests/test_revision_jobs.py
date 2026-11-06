"""Revision-job admission, immutable source snapshot and integrity checks."""
import copy
import hashlib
import json
from pathlib import Path

import pytest

from bikecraft.assembly import load_project
from bikecraft.build_jobs import BuildJobs, JobConflict, SourceUnavailable, _atomic, _digest_json
from bikecraft.solidcraft import _sha256


def fake_complete_source(jobs,job_id,identity,document,*,with_map=True):
    root=jobs.root/job_id; root.mkdir(); output=root/'attempt-0001'/'frame-source'; output.mkdir(parents=True)
    _atomic(root/'input.json',document)
    normalized=load_project(document).model_dump(mode='json'); _atomic(output/'document.json',normalized)
    for name in ('frame.solidcraft','frame.step','interfaces.json'):(output/name).write_text(name)
    plan={'assembly':{},'engine_metadata':{}};_atomic(output/'plan.json',plan)
    ok={'passed':True,'closed':True}
    validation={'tube_checks':[ok],'frame_datum_checks':[ok],
                'native_roundtrip':{'body_checks':[ok]},'step_roundtrip':{'body_checks':[ok]}}
    _atomic(output/'validation.json',validation)
    names=['frame.solidcraft','frame.step','interfaces.json','plan.json','validation.json']
    if with_map:
        _atomic(output/'semantic-map.json',{'schema_version':1});names.append('semantic-map.json')
    manifest={'schema_version':1,'job_id':job_id,'attempt':1,'input_sha256':_digest_json(document),
              'runtime_identity':identity,'contract_version':identity['contract_version'],
              'engine':{'id':'rust-native','version':identity['engine_version']},
              'generator_versions':identity['generator_versions'],'binary_sha256':identity['binary_sha256'],
              'host_adapter':{'catalog_sha256':identity['catalog_sha256']},
              'solidcraft_backend':identity['solidcraft_backend'],'document_sha256':_sha256(output/'document.json'),
              'artifacts':{name:{'sha256':_sha256(output/name),'bytes':(output/name).stat().st_size} for name in names}}
    if with_map: manifest['cad_identity_version']=1
    _atomic(output/'manifest.json',manifest)
    job={'job_id':job_id,'status':'complete','input_sha256':_digest_json(document),'attempt':1,
         'normalized_input_sha256':_digest_json(normalized),'runtime_identity':identity,
         'manifest_sha256':_sha256(output/'manifest.json'),
         'result':{'directory':str(output),'native':str(output/'frame.solidcraft'),'step':str(output/'frame.step')}}
    _atomic(root/'job.json',job)
    return job


def test_source_snapshot_pinned_idempotent_and_not_aliased(tmp_path,monkeypatch):
    jobs=BuildJobs(tmp_path/'jobs'); identity=jobs._identity()
    doc=json.loads(Path('examples/albarda-custom-m.json').read_text())
    base=fake_complete_source(jobs,'a'*32,identity,doc)
    assert jobs.status(base['job_id'])['status']=='complete'
    monkeypatch.setattr(jobs,'_launch',lambda folder,job:(jobs._save(folder,job),job)[1])
    revised=copy.deepcopy(doc); revised['geometry']['reach']+=3
    child=jobs.start(revised,'revision-key',source_job_id=base['job_id'])
    source=child['source']; assert source['job_id']==base['job_id'] and source['attempt']==1
    assert source['manifest_sha256']==base['manifest_sha256'] and source['input_sha256']==base['input_sha256']
    bundle=jobs.root/child['job_id']/'source'
    assert jobs._verified_source_bundle(child)
    assert (bundle/'frame.solidcraft').read_bytes()==Path(base['result']['native']).read_bytes()
    assert jobs.start(revised,'revision-key',source_job_id=base['job_id'])['job_id']==child['job_id']
    # Source's later attempt must never redirect an idempotent replay away
    # from the first admitted, privately snapshotted source revision.
    source_record=jobs._load(jobs.root/base['job_id'])
    changed_source=copy.deepcopy(source_record);changed_source['attempt']=2;changed_source['manifest_sha256']='f'*64
    _atomic(jobs.root/base['job_id']/'job.json',changed_source)
    assert jobs.start(revised,'revision-key',source_job_id=base['job_id'])['source']==source
    _atomic(jobs.root/base['job_id']/'job.json',source_record)
    with pytest.raises(JobConflict): jobs.start(revised,'revision-key')
    Path(base['result']['native']).write_text('damage source')
    assert (bundle/'frame.solidcraft').read_text()=='frame.solidcraft'
    assert jobs.start(revised,'revision-key',source_job_id=base['job_id'])['job_id']==child['job_id']
    with pytest.raises(SourceUnavailable): jobs.start(revised,'different',source_job_id=base['job_id'])
    (bundle/'frame.solidcraft').write_text('damage bundle')
    assert not jobs._verified_source_bundle(child)


def test_old_or_incompatible_source_rejected_without_mutating_original(tmp_path):
    jobs=BuildJobs(tmp_path/'jobs'); identity=jobs._identity()
    doc=json.loads(Path('examples/albarda-custom-m.json').read_text())
    old=fake_complete_source(jobs,'b'*32,identity,doc,with_map=False)
    assert jobs.status(old['job_id'])['status']=='complete'  # Legacy artifacts stay usable.
    before=Path(old['result']['native']).read_bytes()
    with pytest.raises(SourceUnavailable): jobs.start(doc,source_job_id=old['job_id'])
    assert Path(old['result']['native']).read_bytes()==before
    other=copy.deepcopy(identity);other['engine_version']='other'
    mismatch=fake_complete_source(jobs,'c'*32,other,doc)
    with pytest.raises(SourceUnavailable): jobs.start(doc,source_job_id=mismatch['job_id'])


def test_blocking_preparation_past_deadline_never_publishes(tmp_path,monkeypatch):
    import os,time
    jobs=BuildJobs(tmp_path/'jobs'); doc=json.loads(Path('examples/albarda-custom-m.json').read_text())
    folder=jobs.root/('d'*32);folder.mkdir();_atomic(folder/'input.json',doc)
    identity={'fake':True}
    job={'job_id':'d'*32,'status':'queued','attempt':1,'worker_pid':os.getpid(),'timeout_seconds':.03,
         'runtime_identity':identity,'input_sha256':_digest_json(doc),
         'normalized_input_sha256':_digest_json(load_project(doc).model_dump(mode='json')),'source':None}
    _atomic(folder/'job.json',job)
    def slow_identity(): time.sleep(.1);return identity
    monkeypatch.setattr(jobs,'_identity',slow_identity)
    jobs.run_worker(job['job_id'])
    result=json.loads((folder/'job.json').read_text())
    assert result['status']=='failed' and result['error']['code']=='timeout' and result['result'] is None
    assert not list(folder.rglob('manifest.json'))


def test_blocking_build_return_after_deadline_never_publishes(tmp_path,monkeypatch):
    import os,time
    import bikecraft.solidcraft as cad
    jobs=BuildJobs(tmp_path/'jobs'); doc=json.loads(Path('examples/albarda-custom-m.json').read_text())
    folder=jobs.root/('e'*32);folder.mkdir();_atomic(folder/'input.json',doc)
    identity={'fake':True}
    job={'job_id':'e'*32,'status':'queued','attempt':1,'worker_pid':os.getpid(),'timeout_seconds':.03,
         'runtime_identity':identity,'input_sha256':_digest_json(doc),
         'normalized_input_sha256':_digest_json(load_project(doc).model_dump(mode='json')),'source':None}
    _atomic(folder/'job.json',job)
    monkeypatch.setattr(jobs,'_identity',lambda:identity)
    async def slow_build(*args,**kwargs):
        time.sleep(.1)
        return {'directory':str(folder/'late-result')}
    monkeypatch.setattr(cad,'build_frame',slow_build)
    jobs.run_worker(job['job_id'])
    result=json.loads((folder/'job.json').read_text())
    assert result['status']=='failed' and result['error']['code']=='timeout' and result['result'] is None
    assert not list(folder.rglob('manifest.json'))


def test_failed_copy_does_not_start_or_modify_source(tmp_path,monkeypatch):
    import shutil
    jobs=BuildJobs(tmp_path/'jobs'); identity=jobs._identity()
    doc=json.loads(Path('examples/albarda-custom-m.json').read_text())
    source=fake_complete_source(jobs,'a'*32,identity,doc)
    before=Path(source['result']['native']).read_bytes()
    original=shutil.copyfile
    def corrupt_copy(src,dst,*args,**kwargs):
        result=original(src,dst,*args,**kwargs)
        if Path(src).name=='frame.solidcraft': Path(dst).write_bytes(b'corrupted copy')
        return result
    monkeypatch.setattr('bikecraft.build_jobs.shutil.copyfile',corrupt_copy)
    with pytest.raises(SourceUnavailable): jobs.start(doc,'copy-failure',source_job_id=source['job_id'])
    assert Path(source['result']['native']).read_bytes()==before
    assert not (jobs.root/hashlib.sha256(b'copy-failure').hexdigest()[:32]).exists()


@pytest.mark.skipif(__import__('os').environ.get('BIKECRAFT_INTEGRATION')!='1',reason='requires SolidCraft')
def test_real_revision_cancel_retry_keeps_source_and_completes(tmp_path):
    import time
    jobs=BuildJobs(tmp_path/'jobs')
    doc=json.loads(Path('examples/albarda-custom-m.json').read_text())
    def wait(job_id,states):
        end=time.monotonic()+180
        while time.monotonic()<end:
            item=jobs.status(job_id)
            if item['status'] in states: return item
            time.sleep(.1)
        pytest.fail(f'job stuck: {item}')
    base=jobs.start(doc,'cancel-source')
    base=wait(base['job_id'],{'complete','failed','interrupted'})
    assert base['status']=='complete',base
    before=Path(base['result']['native']).read_bytes()
    target=copy.deepcopy(doc);target['geometry']['reach']+=3
    child=jobs.start(target,'cancel-update',source_job_id=base['job_id'])
    source_files=copy.deepcopy(child['source_files']); child_root=jobs.root/child['job_id']
    deadline=time.monotonic()+45
    while time.monotonic()<deadline:
        if list(child_root.glob('attempt-*/*/source-copy.solidcraft')): break
        current=jobs.status(child['job_id'])
        assert current['status'] not in {'complete','failed','cancelled','interrupted'}, current
        time.sleep(.02)
    else: pytest.fail('CAD revision did not start')
    jobs.cancel(child['job_id'])
    cancelled=wait(child['job_id'],{'complete','failed','cancelled','interrupted'})
    assert cancelled['status']=='cancelled' and cancelled['result'] is None,cancelled
    with pytest.raises(ValueError): jobs.artifact(child['job_id'],'native')
    assert Path(base['result']['native']).read_bytes()==before
    assert jobs._verified_source_bundle(cancelled)
    retried=jobs.retry(child['job_id']);assert retried['attempt']==2 and retried['job_id']==child['job_id']
    assert retried['source_files']==source_files
    final=wait(child['job_id'],{'complete','failed','cancelled','interrupted'})
    assert final['status']=='complete',final
    assert Path(base['result']['native']).read_bytes()==before
    assert final['source']['manifest_sha256']==base['manifest_sha256'] and final['source_files']==source_files
    assert final['result']['update_summary']['preserved']
    assert not list(child_root.glob('attempt-*/*/source-copy.solidcraft'))
    assert len(list(child_root.glob('attempt-*/*/manifest.json')))==1
