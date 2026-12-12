"""Persistent isolated CAD jobs. A retry is a new attempt of the same job.

Only a verified completed attempt is downloadable. Worker processes survive a
Studio restart; abandoned workers are reported as interrupted and require an
explicit retry. Input JSON and job identity remain immutable across attempts.
"""
import asyncio
from contextlib import contextmanager
import hashlib
import json
import logging
import math
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import uuid

from .diagnostics import PublicInputError, log_failure
from .drivetrain_catalog import UNOFFICIAL_VALUE_LABELS
from .solidcraft import output_root, _sha256, backend_identity, BuildValidationError
from . import file_lock, miters_cad, native_runtime
from .assembly import load_project
from .specifications import SpecDocument
from importlib.resources import files

TERMINAL = {'complete', 'failed', 'cancelled', 'interrupted'}
_LOGGER = logging.getLogger(__name__)
_FAILURE_COPY = {
    'queue_full': 'Coda CAD occupata. Riprova.',
    'worker_start_failed': 'Impossibile avviare la generazione. Controlla il log del server e riprova.',
    'validation_failed': 'Verifica degli artefatti non riuscita. Controlla il log del job e riprova.',
    'backend_unavailable': 'Motore CAD non disponibile. Controlla l’installazione e riprova.',
    'build_failed': 'Generazione non riuscita. Controlla il log del job e riprova.',
}
ID = re.compile(r'^[0-9a-f]{32}$')
TIMEOUT_SECONDS = 300
# Finished jobs (their files, STEP and logs) are deleted after this many days
# without changes; BIKECRAFT_JOB_RETENTION_DAYS overrides it.
RETENTION_DAYS = 30


def retention_days():
    """Age limit for finished outputs; a bad or non-positive setting keeps the default."""
    try:
        days = float(os.environ.get('BIKECRAFT_JOB_RETENTION_DAYS') or RETENTION_DAYS)
    except ValueError:
        return RETENTION_DAYS
    return days if math.isfinite(days) and days > 0 else RETENTION_DAYS


def build_body_names(validation):
    checks = json.loads(validation.read_text())['native_roundtrip']['body_checks']
    return [check['body'] for check in checks]



def _atomic(path, value):
    temporary = path.with_name(path.name + '.' + uuid.uuid4().hex + '.tmp')
    with temporary.open('w', encoding='utf-8') as stream:
        json.dump(value, stream, ensure_ascii=False, allow_nan=False, indent=2)
        stream.write('\n'); stream.flush(); os.fsync(stream.fileno())
    os.replace(temporary, path)


def _digest_json(value):
    raw = json.dumps(value, sort_keys=True, separators=(',', ':'), ensure_ascii=True, allow_nan=False).encode()
    return hashlib.sha256(raw).hexdigest()


def _normalize_study(document, study):
    if not isinstance(study, dict) or study.get('kind') not in ('tandem', 'bakfiets'):
        raise PublicInputError('Studio CAD non valido.')
    kind = study['kind']
    allowed = {'kind', 'configuration'} | ({'handlebar_deg', 'bucket_wall_mm'} if kind == 'bakfiets' else set())
    if set(study) - allowed or not isinstance(document, SpecDocument):
        raise PublicInputError('Lo studio CAD richiede un documento telaio e opzioni compatibili.')
    resolved = native_runtime.run('project.' + kind, {
        'document': document.model_dump(mode='json'),
        **{key: value for key, value in study.items() if key not in ('kind', 'bucket_wall_mm')},
    })
    normalized = {'kind': kind, 'configuration': resolved['configuration']}
    if kind == 'bakfiets':
        if resolved['state'] != 'solved' or resolved['pose'] is None:
            raise PublicInputError('La posa cargo è irraggiungibile o singolare.')
        normalized['handlebar_deg'] = resolved['handlebar_deg']
        if 'bucket_wall_mm' in study:
            if study['bucket_wall_mm'] is None:
                raise PublicInputError('Lo spessore del cassone deve essere esplicito.')
            from .solidcraft import compile_bakfiets
            compile_bakfiets(document.model_dump(mode='json'), resolved['configuration'], resolved['handlebar_deg'], study['bucket_wall_mm'])
            normalized['bucket_wall_mm'] = float(study['bucket_wall_mm'])
    return normalized


def _build_options(joints, study, export_language='en'):
    return {**({'miter_joints': joints} if joints else {}), **({'study': study} if study else {}),
            **({'export_language': export_language} if export_language != 'en' else {})}


class JobConflict(PublicInputError): pass
class JobNotFound(PublicInputError): pass
class SourceUnavailable(PublicInputError): pass


class BuildJobs:
    def __init__(self, root=None, *, queue=None, owner=None):
        self.queue, self.owner = queue, owner
        self.root = Path(root or output_root() / 'jobs').resolve()
        self.root.mkdir(parents=True, exist_ok=True)
        # Ids of jobs deleted by _prune, for callers that cache their downloads.
        self.removed = set()

    def _prune(self):
        """Delete finished jobs untouched for the retention period (under the lock)."""
        cutoff = time.time() - retention_days() * 86400
        for folder in self.root.iterdir():
            if not ID.fullmatch(folder.name) or folder.is_symlink() or not folder.is_dir(): continue
            try:
                record = folder / 'job.json'
                job = json.loads(record.read_text())
                # A job written without timestamps (an import, an older layout) ages
                # from its file, never from 1970.
                stamp = job.get('updated_at', job.get('created_at')) or record.stat().st_mtime
            except (OSError, ValueError): continue
            if job.get('status') in TERMINAL and stamp < cutoff:
                shutil.rmtree(folder, ignore_errors=True)
                self.removed.add(folder.name)

    @contextmanager
    def _lock(self):
        with (self.root / '.lock').open('a+') as lock:
            file_lock.acquire(lock)
            try: yield
            finally: file_lock.release(lock)

    def _folder(self, job_id):
        if not isinstance(job_id, str) or not ID.fullmatch(job_id): raise JobNotFound('Job non trovato.')
        folder = self.root / job_id
        if not folder.is_dir(): raise JobNotFound('Job non trovato.')
        return folder

    def _load(self, folder):
        job = json.loads((folder / 'job.json').read_text())
        error = job.get('error')
        if error and error['code'] in _FAILURE_COPY:
            # Jobs persisted by older versions may contain raw backend errors.
            job['error'] = {'code': error['code'], 'message': _FAILURE_COPY[error['code']]}
        return job

    def _save(self, folder, job):
        job['updated_at'] = time.time()
        _atomic(folder / 'job.json', job)

    def _verified_source_bundle(self, job):
        source = job.get('source')
        if source is None: return True
        try:
            job_folder=(self.root/job['job_id']).resolve()
            source_path=job_folder/'source'
            if source_path.is_symlink(): return False
            base=source_path.resolve()
            if base.parent != job_folder: return False
            expected=job['source_files']
            if (not expected or set(p.name for p in base.iterdir()) != set(expected) or
                expected.get('manifest.json') != source['manifest_sha256']): return False
            return all((base/name).is_file() and not (base/name).is_symlink() and _sha256(base/name)==digest
                       for name,digest in expected.items())
        except (OSError,KeyError,TypeError): return False

    def _verified_options(self, folder, job):
        selection = job.get('miter_joints', [])
        options = _build_options(selection, job.get('study'), job.get('export_language', 'en'))
        path = folder / 'build-options.json'
        if not options:
            return not path.exists() and not path.is_symlink() and not job.get('build_options_sha256')
        return (miters_cad.selection(selection) == selection and path.is_file() and not path.is_symlink()
                and _sha256(path) == job.get('build_options_sha256')
                and json.loads(path.read_text()) == options)

    def _verified(self, job):
        try:
            if not self._verified_source_bundle(job): return False
            folder = Path(job['result']['directory'])
            manifest_path = folder / 'manifest.json'
            if _sha256(manifest_path) != job.get('manifest_sha256'): return False
            manifest = json.loads(manifest_path.read_text())
            job_folder = (self.root / job['job_id']).resolve()
            if not folder.resolve().is_relative_to(job_folder): return False
            if not self._verified_options(job_folder, job): return False
            joints = job.get('miter_joints', [])
            if manifest.get('miter_joints', []) != joints or job['result'].get('miter_joints', []) != joints: return False
            if any(Path(job['result'][kind]).resolve() != (folder / filename).resolve() for kind,filename in (('native','frame.solidcraft'),('step','frame.step'))): return False
            if manifest.get('job_id') != job['job_id'] or manifest.get('input_sha256') != job['input_sha256'] or manifest.get('attempt') != job['attempt'] or manifest.get('runtime_identity') != job['runtime_identity'] or manifest.get('source') != job.get('source'): return False
            if _digest_json(json.loads((job_folder/'input.json').read_text())) != job['input_sha256']: return False
            if _digest_json(json.loads((folder/'document.json').read_text())) != job['normalized_input_sha256']: return False
            identity=job['runtime_identity']
            if (manifest.get('contract_version') != identity['contract_version'] or
                manifest.get('engine') != {'id':'rust-native','version':identity['engine_version']} or
                manifest.get('generator_versions') != identity['generator_versions'] or
                manifest.get('binary_sha256') != identity['binary_sha256'] or
                manifest.get('host_adapter',{}).get('catalog_sha256') != identity['catalog_sha256'] or
                manifest.get('solidcraft_backend') != identity['solidcraft_backend']): return False
            if _sha256(folder / 'document.json') != manifest['document_sha256']: return False
            required = {'frame.solidcraft','frame.step','validation.json','interfaces.json','plan.json'}
            map_version = manifest.get('cad_identity_version')
            if map_version == 1 and type(map_version) is int:
                required.add('semantic-map.json')
            elif map_version is not None or 'semantic-map.json' in manifest['artifacts']:
                return False
            if job.get('source') is not None:
                required.update(('semantic-map.json','update-report.json'))
                if Path(job['result'].get('update_report','')).resolve() != (folder/'update-report.json').resolve(): return False
                update_report=json.loads((folder/'update-report.json').read_text())
                source_manifest=json.loads((job_folder/'source'/'manifest.json').read_text())
                if (job['result'].get('update_summary') != update_report or
                    update_report.get('schema_version') != 1 or
                    update_report.get('source_manifest_sha256') != job['source']['manifest_sha256'] or
                    update_report.get('source_document_sha256') != source_manifest.get('document_sha256') or
                    any(not isinstance(update_report.get(k),list) or not all(isinstance(v,str) for v in update_report[k])
                        for k in ('preserved','added','removed','replaced'))): return False
            plan = json.loads((folder/'plan.json').read_text())
            if plan.get('miter_joints', []) != joints: return False
            study = job.get('study')
            if manifest.get('study') != study: return False
            if study and any(plan[study['kind']].get(key) != value
                             for key, value in study.items() if key not in ('kind', 'bucket_wall_mm')): return False
            if study and study.get('kind') == 'bakfiets':
                bucket = plan.get('bakfiets_bucket')
                if ('bucket_wall_mm' in study) != (bucket is not None): return False
                if bucket is not None and bucket.get('wall_mm') != study['bucket_wall_mm']: return False
            mass = plan.get('assembly', {}).get('mass_properties')
            if mass is not None:
                required |= {'mass-report.json','BOM.csv'}
                if (Path(job['result'].get('mass_report','')).resolve() != (folder/'mass-report.json').resolve() or
                    Path(job['result'].get('bom','')).resolve() != (folder/'BOM.csv').resolve()): return False
                report=json.loads((folder/'mass-report.json').read_text())
                if (report.get('schema_version') != 1 or report.get('document_sha256') != manifest['document_sha256'] or
                    report.get('engine_metadata') != plan['engine_metadata'] or report.get('mass_properties') != mass): return False
            if set(manifest['artifacts']) != required: return False
            for name, record in manifest['artifacts'].items():
                path = folder / name
                if not path.is_file() or path.stat().st_size != record['bytes'] or _sha256(path) != record['sha256']: return False
            validation = json.loads((folder / 'validation.json').read_text())
            if validation.get('miter_joints', []) != joints: return False
            if joints:
                verified_cuts = [cut['joint'] for check in validation['tube_checks']
                    if check.get('miter_topology_passed') is True for cut in check['miter_cuts']]
                if miters_cad.selection(verified_cuts) != joints: return False
                affected = set(plan['miter_cuts'])
                for stage in ('native_roundtrip','step_roundtrip'):
                    verified_bodies = {c['body'] for c in validation[stage]['body_checks']
                                       if c.get('miter_topology_passed') is True and c.get('shells') == 1}
                    if affected != verified_bodies: return False
            return bool(validation['tube_checks'] and validation['frame_datum_checks'] and
                        all(c['passed'] and c['closed'] for c in validation['tube_checks']) and
                        all(c['passed'] for k in ('frame_datum_checks','wheel_checks','front_end_checks','seating_checks','drivetrain_checks') for c in validation.get(k, [])) and
                        validation['native_roundtrip']['body_checks'] and validation['step_roundtrip']['body_checks'] and
                        all(c['passed'] and c['closed'] for k in ('native_roundtrip','step_roundtrip') for c in validation[k]['body_checks']))
        except (OSError, ValueError, KeyError, TypeError): return False

    def _status(self, folder):
        job = self._load(folder)
        if job['status'] == 'queued' and self.queue and not job.get('worker_pid'):
            if self.queue.contains(self.owner, (job['job_id'], job['attempt'])):
                return job
        if job['status'] in {'queued', 'running', 'cancelling'}:
            # Worker holds this OS lock throughout its lifetime. This avoids
            # confusing an unrelated process with a reused PID for our worker.
            with (folder / 'worker.lock').open('a+') as worker_lock:
                try:
                    file_lock.acquire(worker_lock, blocking=False)
                except BlockingIOError:
                    alive = True
                else:
                    file_lock.release(worker_lock)
                    # A freshly spawned worker needs time to acquire the lock.
                    alive = job['status'] in {'queued','cancelling'} and time.time()-job['updated_at'] < 20
                if not alive:
                    job.update(status='interrupted', error={'code':'worker_interrupted', 'message':'Generazione interrotta. Riprova.'})
                    self._save(folder, job)
        if job['status'] == 'complete' and not self._verified(job):
            job.update(status='failed', error={'code':'artifact_corrupt', 'message':'Gli artefatti non superano la verifica di integrità.'})
            self._save(folder, job)
        return job

    def status(self, job_id):
        with self._lock(): return self._status(self._folder(job_id))

    def _launch(self, folder, job):
        # Save a recoverable state even if launching the worker itself fails.
        job.update(status='queued', worker_pid=None, error=None, result=None)
        self._save(folder, job)
        if self.queue is None:
            self._spawn(folder, job)
        else:
            key = (job['job_id'], job['attempt'])
            if not self.queue.submit(self.owner, key, lambda: self._run_queued(folder, key[1])):
                job.update(status='failed', error={'code': 'queue_full', 'message': _FAILURE_COPY['queue_full']})
                self._save(folder, job)
        return job

    def _run_queued(self, folder, attempt):
        try:
            with self._lock():
                job = self._load(folder)
                if job['status'] != 'queued' or job.get('worker_pid') or job['attempt'] != attempt:
                    return
                worker = self._spawn(folder, job)
            if worker is not None:
                worker.wait()
        except Exception as exc:
            log_failure(_LOGGER, 'Queued CAD worker', exc)

    def _spawn(self, folder, job):
        worker = None
        try:
            # pytest and embedded callers may have selected this checkout via
            # sys.path without exporting PYTHONPATH. Keep the detached worker
            # on the same package while preserving any existing search paths.
            environment = os.environ.copy()
            if self.queue and self.queue.path is not None:
                environment['BIKECRAFT_CAD_LOCK'] = str(self.queue.path)
            package_parent = str(Path(__file__).resolve().parent.parent)
            existing = environment.get('PYTHONPATH')
            environment['PYTHONPATH'] = os.pathsep.join(filter(None, (package_parent, existing)))
            with (folder / 'worker.log').open('ab') as log:
                worker = subprocess.Popen([sys.executable, '-m', 'bikecraft.build_jobs', '_worker', str(self.root), job['job_id']],
                                          stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True, close_fds=True,
                                          env=environment)
            if self.queue is None:
                threading.Thread(target=worker.wait, daemon=True).start()
            job['worker_pid'] = worker.pid
        except OSError as exc:
            log_failure(_LOGGER, "Start CAD worker", exc)
            job.update(status='failed', error={'code':'worker_start_failed','message':_FAILURE_COPY['worker_start_failed']})
        self._save(folder, job)
        return worker

    def _identity(self):
        try:
            binary = _sha256(native_runtime.binary_path())
            catalog = hashlib.sha256(files('bikecraft').joinpath('data/catalog.json').read_bytes()).hexdigest()
        except OSError as exc:
            raise native_runtime.NativeCoreUnavailable('Motore o catalogo non disponibile.') from exc
        package = files('bikecraft')
        source_hash = hashlib.sha256()
        for item in sorted((entry for entry in package.iterdir() if entry.name.endswith('.py')), key=lambda entry: entry.name):
            source_hash.update(item.name.encode()+b'\0'+item.read_bytes())
        return {'adapter_source_sha256':source_hash.hexdigest(), 'contract_version': native_runtime.CONTRACT_VERSION, 'engine_version':native_runtime.ENGINE_VERSION,
                'generator_versions':native_runtime.GENERATOR_VERSIONS, 'binary_sha256':binary, 'catalog_sha256':catalog,
                'solidcraft_backend':backend_identity()}

    def start(self, document, idempotency_key=None, source_job_id=None, *, miter_joints=None, study=None,
              export_language='en'):
        if not isinstance(document, dict): raise PublicInputError('Documento non valido.')
        if not isinstance(export_language, str) or export_language not in UNOFFICIAL_VALUE_LABELS:
            raise PublicInputError('Unsupported export language.')
        if idempotency_key is not None and (not isinstance(idempotency_key, str) or not 1 <= len(idempotency_key) <= 200):
            raise PublicInputError('Chiave di idempotenza non valida.')
        joints = miters_cad.selection(miter_joints)
        digest = _digest_json(document)
        model = load_project(document)
        (model if isinstance(model, SpecDocument) else model.frame).geometry.require_cad()
        normalized_digest = _digest_json(model.model_dump(mode='json'))
        if study is not None:
            if joints or source_job_id is not None:
                raise PublicInputError('Lo studio CAD si genera senza sgolature o modello sorgente.')
            study = _normalize_study(model, study)
        timeout = float(os.environ.get('BIKECRAFT_BUILD_TIMEOUT_SECONDS', TIMEOUT_SECONDS))
        if not math.isfinite(timeout) or not 0 < timeout <= TIMEOUT_SECONDS: raise PublicInputError('Timeout job non valido.')
        identity = self._identity()
        job_id = hashlib.sha256(idempotency_key.encode()).hexdigest()[:32] if idempotency_key is not None else uuid.uuid4().hex
        with self._lock():
            self._prune()
            folder = self.root / job_id
            # An already admitted job owns a private snapshot. A retry of the
            # same idempotent request must survive later loss of the original.
            if folder.exists() and (folder/'job.json').exists():
                job=self._status(folder)
                prior=job.get('source')
                if (job['input_sha256'] != digest or job['runtime_identity'] != identity or
                    job['timeout_seconds'] != timeout or (prior['job_id'] if prior else None) != source_job_id
                    or job.get('miter_joints', []) != joints or job.get('study') != study
                    or job.get('export_language', 'en') != export_language):
                    raise JobConflict('La chiave identifica un documento, opzioni, sorgente o motore diversi.')
                if prior:
                    if not self._verified_source_bundle(job):
                        raise SourceUnavailable('La copia del job sorgente è danneggiata.')
                return job
            source = None
            source_files = None
            source_dir = None
            if source_job_id is not None:
                try:
                    source_folder=self._folder(source_job_id)
                    source_job=self._status(source_folder)
                    if source_job['status'] != 'complete' or source_job.get('study') or source_job['runtime_identity'] != identity:
                        raise SourceUnavailable('Il job sorgente non è completo, integro o compatibile.')
                    source_dir=Path(source_job['result']['directory'])
                    manifest=json.loads((source_dir/'manifest.json').read_text())
                    if type(manifest.get('cad_identity_version')) is not int or manifest.get('cad_identity_version') != 1 or 'semantic-map.json' not in manifest['artifacts']:
                        raise SourceUnavailable('Il job sorgente non dispone della mappa di identità richiesta.')
                    source={'job_id':source_job_id,'attempt':source_job['attempt'],
                            'manifest_sha256':source_job['manifest_sha256'],'input_sha256':source_job['input_sha256']}
                    source_files={name:record['sha256'] for name,record in manifest['artifacts'].items()}
                    source_files['document.json']=manifest['document_sha256']
                    source_files['manifest.json']=source_job['manifest_sha256']
                except (JobNotFound, OSError, KeyError, TypeError, ValueError) as exc:
                    if isinstance(exc,SourceUnavailable): raise
                    raise SourceUnavailable('Il job sorgente non è disponibile o non è integro.') from exc
            folder = self.root / job_id
            if folder.exists() and not (folder/'job.json').exists():
                # No worker can start until job.json is durable. Recover only
                # the known partial initialization files while holding the lock.
                for path in folder.iterdir():
                    if path.name in ('input.json','build-options.json') or path.name.endswith('.tmp'): path.unlink()
                    elif path.name == 'source' and path.is_dir() and not path.is_symlink(): shutil.rmtree(path)
                    else: raise JobConflict('Inizializzazione del job incompleta; richiede verifica.')
                folder.rmdir()
            if folder.exists():
                job = self._status(folder)
                if (job['input_sha256'] != digest or job['runtime_identity'] != identity or job['timeout_seconds'] != timeout
                    or (job.get('source'), job.get('miter_joints', []), job.get('study'), job.get('export_language', 'en'))
                    != (source, joints, study, export_language)):
                    raise JobConflict('La chiave identifica un documento o motore diverso.')
                return job
            folder.mkdir()
            _atomic(folder / 'input.json', document)
            if source is not None:
                bundle=folder/'source'; bundle.mkdir()
                try:
                    for name,file_digest in source_files.items():
                        if Path(name).name != name: raise SourceUnavailable('Nome artefatto sorgente non valido.')
                        shutil.copyfile(source_dir/name,bundle/name)
                        if _sha256(bundle/name) != file_digest: raise SourceUnavailable('Gli artefatti sorgente sono cambiati durante la copia.')
                except (OSError,ValueError) as exc:
                    shutil.rmtree(folder)
                    if isinstance(exc,SourceUnavailable): raise
                    raise SourceUnavailable('Impossibile copiare il job sorgente.') from exc
            job = {'schema_version':1,'job_id':job_id,'input_sha256':digest,'attempt':1,
                   'created_at':time.time(),'status':'queued','error':None,'result':None,'runtime_identity':identity,'timeout_seconds':timeout,
                   'normalized_input_sha256':normalized_digest,'source':source,'source_files':source_files}
            options = _build_options(joints, study, export_language)
            if options:
                path = folder/'build-options.json'
                _atomic(path, options)
                job.update(options, build_options_sha256=_sha256(path))
            return self._launch(folder, job)

    def cancel(self, job_id):
        with self._lock():
            folder = self._folder(job_id); job = self._status(folder)
            if job['status'] in TERMINAL: return job
            (folder / 'cancel').touch()
            if self.queue and job['status'] == 'queued' and job['worker_pid'] is None:
                self.queue.discard(self.owner, (job['job_id'], job['attempt']))
                job['status'] = 'cancelled'
                self._save(folder, job)
                return job
            job['status'] = 'cancelling'; self._save(folder, job)
            return job

    def retry(self, job_id):
        with self._lock():
            folder = self._folder(job_id); job = self._status(folder)
            if job['status'] == 'complete': return job
            if job['status'] not in TERMINAL: raise JobConflict('Il job è già in corso.')
            if job['runtime_identity'] != self._identity(): raise JobConflict('Il motore o il catalogo sono cambiati; crea un nuovo job.')
            if not self._verified_source_bundle(job): raise SourceUnavailable('La copia del job sorgente è danneggiata.')
            (folder / 'cancel').unlink(missing_ok=True)
            # Preserve diagnostics, but never leave a second downloadable artifact set.
            for attempt in folder.glob('attempt-*/frame-*'):
                for name in ('frame.solidcraft','frame.step','manifest.json','mass-report.json','BOM.csv','semantic-map.json','update-report.json','source-copy.solidcraft'):
                    (attempt/name).unlink(missing_ok=True)
            job['attempt'] += 1
            return self._launch(folder, job)

    def artifact(self, job_id, kind, attempt=None, manifest_sha256=None):
        job = self.status(job_id)
        if (job['status'] != 'complete' or (attempt is not None and job['attempt'] != attempt) or
                (manifest_sha256 is not None and job.get('manifest_sha256') != manifest_sha256)):
            raise JobNotFound('Artefatto non disponibile per questa revisione.')
        source_kinds={'source_native':'frame.solidcraft','source_step':'frame.step',
                      'source_manifest':'manifest.json','source_report':'validation.json',
                      'source_mass_report':'mass-report.json','source_bom':'BOM.csv',
                      'source_update_report':'update-report.json'}
        if kind in source_kinds:
            filename=source_kinds[kind]
            if not job.get('source') or filename not in job.get('source_files',{}):
                raise JobNotFound('Artefatto sorgente non disponibile.')
            return self.root/job_id/'source'/filename
        if kind in ('native','step','mass_report','bom','update_report'):
            if kind not in job['result']: raise JobNotFound('Artefatto non disponibile.')
            return Path(job['result'][kind])
        if kind not in ('manifest','validation','report'): raise JobNotFound('Artefatto non disponibile.')
        return Path(job['result']['directory']) / ('manifest.json' if kind == 'manifest' else 'validation.json')

    def body_names(self, job_id, attempt=None, manifest_sha256=None):
        path = self.artifact(job_id, 'validation', attempt, manifest_sha256)
        return build_body_names(path)

    def body_step(self, job_id, body, attempt=None, manifest_sha256=None):
        """Export a named body from the verified native revision, in place."""
        revision = self.status(job_id)
        if attempt is None:
            attempt = revision['attempt']
            manifest_sha256 = revision.get('manifest_sha256')
        if body not in self.body_names(job_id, attempt, manifest_sha256):
            raise JobNotFound('No verified body with that name.')
        native = self.artifact(job_id, 'native', attempt, manifest_sha256)
        executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
        if not executable:
            raise BuildValidationError('SolidCraft is unavailable.')
        try:
            with tempfile.TemporaryDirectory(prefix='bikecraft-body-') as directory:
                script = Path(directory) / 'export.json'
                output = Path(directory) / 'body.step'
                script.write_text(json.dumps([{'command':'file.export', 'params':{
                    'path':str(output), 'format':'step', 'bodies':[body],
                }}]), encoding='utf-8')
                subprocess.run([executable, 'run', str(script), '--in', str(native),
                                '--param-check', 'strict', '--quiet'],
                               stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                               stderr=subprocess.DEVNULL, timeout=60, check=True)
                with output.open('rb') as stream:
                    data = stream.read(64 * 1024 * 1024 + 1)
        except (OSError, subprocess.SubprocessError) as exc:
            raise BuildValidationError('SolidCraft could not export the selected body.') from exc
        if len(data) > 64 * 1024 * 1024 or b'SI_UNIT(.MILLI.,.METRE.)' not in data.upper():
            raise BuildValidationError('Missing or invalid metric STEP output.')
        self.artifact(job_id, 'native', attempt, manifest_sha256)
        filename = re.sub(r'[^A-Za-z0-9._-]+', '-', body).strip('.-')[:100]
        return (filename or 'body') + '.step', data

    def run_worker(self, job_id):
        from .assembly import AssemblyDocument, load_project
        from .solidcraft import build_assembly, build_bakfiets, build_frame, build_tandem
        with self._lock():
            folder = self._folder(job_id); job = self._load(folder)
            if job.get('worker_pid') != os.getpid(): return
            attempt = job['attempt']; job['status'] = 'running'; self._save(folder, job)
        deadline=time.monotonic()+job['timeout_seconds']
        def check_deadline():
            if time.monotonic() >= deadline: raise TimeoutError('Tempo massimo di generazione superato.')
        async def work():
            async def run_build():
                if job['runtime_identity'] != self._identity(): raise JobConflict('Il motore o il catalogo sono cambiati; crea un nuovo job.')
                check_deadline()
                snapshot = json.loads((folder/'input.json').read_text())
                if _digest_json(snapshot) != job['input_sha256']: raise BuildValidationError('Il documento del job è stato modificato.')
                if not self._verified_source_bundle(job): raise BuildValidationError('La copia del job sorgente è danneggiata.')
                if not self._verified_options(folder, job): raise BuildValidationError('Le opzioni del job non corrispondono.')
                document = load_project(snapshot)
                if _digest_json(document.model_dump(mode='json')) != job['normalized_input_sha256']:
                    raise BuildValidationError('Il documento normalizzato del job non corrisponde.')
                check_deadline()
                attempt_root = folder / f'attempt-{attempt:04d}'
                attempt_root.mkdir(exist_ok=False)
                source_bundle=folder/'source' if job.get('source') else None
                options = {'miter_joints':job['miter_joints']} if job.get('miter_joints') else {}
                study = job.get('study')
                if study and study['kind'] == 'bakfiets':
                    result = await build_bakfiets(snapshot, study['configuration'], study['handlebar_deg'], root=attempt_root, bucket_wall_mm=study.get('bucket_wall_mm'))
                elif study:
                    result = await build_tandem(snapshot, study['configuration'], root=attempt_root)
                elif isinstance(document, AssemblyDocument):
                    if 'export_language' in job:
                        options['export_language'] = job['export_language']
                    result=await build_assembly(document, root=attempt_root, source_bundle=source_bundle, **options)
                else: result=await build_frame(document.geometry, document=document, root=attempt_root, source_bundle=source_bundle, **options)
                check_deadline()
                return result
            task = asyncio.create_task(run_build())
            async def watch():
                while not task.done():
                    if (folder/'cancel').exists(): task.cancel(); return
                    await asyncio.sleep(.1)
            watcher = asyncio.create_task(watch())
            try: return await asyncio.wait_for(task, job['timeout_seconds'])
            finally:
                watcher.cancel()
                try: await watcher
                except asyncio.CancelledError: pass
        try:
            result = asyncio.run(work())
            with self._lock():
                job=self._load(folder)
                # A cancellation request may arrive immediately after validation.
                if (folder/'cancel').exists():
                    job.update(status='cancelled', result=None, error={'code':'cancelled','message':'Generazione annullata.'})
                else:
                    check_deadline()
                    if job['runtime_identity'] != self._identity(): raise BuildValidationError('Il motore o il catalogo sono cambiati durante la generazione.')
                    check_deadline()
                    manifest_path=Path(result['directory'])/'manifest.json'
                    manifest=json.loads(manifest_path.read_text())
                    manifest.update(job_id=job_id,input_sha256=job['input_sha256'],attempt=attempt,runtime_identity=job['runtime_identity'],source=job.get('source'))
                    if job.get('study'): manifest['study'] = job['study']
                    _atomic(manifest_path,manifest)
                    job['manifest_sha256'] = _sha256(manifest_path)
                    job.update(status='complete', result=result, error=None)
                    if not self._verified(job): raise RuntimeError('Gli artefatti non superano la verifica di integrità.')
                    check_deadline()
                self._save(folder,job)
        except BaseException as exc:
            with self._lock():
                job=self._load(folder)
                if (folder/'cancel').exists() or isinstance(exc, asyncio.CancelledError):
                    status,code,message='cancelled','cancelled','Generazione annullata.'
                elif isinstance(exc, TimeoutError):
                    status,code,message='failed','timeout','Tempo massimo di generazione superato.'
                else:
                    def leaves(error):
                        if isinstance(error, BaseExceptionGroup):
                            return [leaf for child in error.exceptions for leaf in leaves(child)]
                        return [error]
                    errors=leaves(exc)
                    validation=next((e for e in errors if isinstance(e, BuildValidationError)),None)
                    code = ('validation_failed' if validation else 'backend_unavailable'
                            if job['runtime_identity']['solidcraft_backend']['sha256'] is None else 'build_failed')
                    log_failure(_LOGGER, "CAD worker", exc)
                    status,message='failed',_FAILURE_COPY[code]
                job.update(status=status,result=None,error={'code':code,'message':message})
                self._save(folder,job)


if __name__ == '__main__' and len(sys.argv) == 4 and sys.argv[1] == '_worker':
    jobs = BuildJobs(sys.argv[2])
    folder = jobs._folder(sys.argv[3])
    with (folder/'worker.lock').open('a+') as lock:
        file_lock.acquire(lock)
        shared = os.environ.get('BIKECRAFT_CAD_LOCK')
        if shared:
            with Path(shared).open('a+b') as cad_lock:
                file_lock.acquire(cad_lock)
                jobs.run_worker(sys.argv[3])
        else:
            jobs.run_worker(sys.argv[3])
