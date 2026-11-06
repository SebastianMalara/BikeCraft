"""Independent acceptance of revision isolation and native identity evidence."""
import asyncio
import copy
import hashlib
import json
import os
from pathlib import Path
import shutil
import time

import pytest
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from bikecraft.build_jobs import BuildJobs
from bikecraft.models import FrameSpec
from bikecraft.specifications import from_geometry
from bikecraft.solidcraft import decode_result


pytestmark = pytest.mark.skipif(
    os.environ.get('BIKECRAFT_INTEGRATION') != '1',
    reason='Requires the installed SolidCraft backend',
)


def wait_terminal(jobs, identifier, timeout=180):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        result = jobs.status(identifier)
        if result['status'] in {'complete', 'failed', 'cancelled', 'interrupted'}:
            return result
        time.sleep(.1)
    pytest.fail(f'CAD revision did not finish: {identifier}')


def read(folder, name):
    return json.loads((folder / name).read_text())


def fingerprint(folder, names):
    return {name: hashlib.sha256((folder / name).read_bytes()).hexdigest() for name in names}


async def native_identity(path):
    """Read the actual saved file through a separate CAD session, not its map."""
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    assert executable
    params = StdioServerParameters(command=executable, args=['mcp', '--headless', '--allow-path', str(path.parent)])
    async with stdio_client(params) as (r, w):
        async with ClientSession(r, w) as session:
            await session.initialize()
            decode_result(await session.call_tool('open', {'path': str(path)}))
            design = decode_result(await session.call_tool('inspect_design', {'measure': False, 'sketches': False}))
            assert not any(feature.get('error') for feature in design['timeline'])
            return {body['name']: body['feature'] for body in design['bodies']}


def test_concurrent_native_revisions_keep_source_and_independent_identity_maps(tmp_path):
    jobs = BuildJobs(tmp_path / 'jobs')
    document = from_geometry(FrameSpec()).model_dump(mode='json')
    source = wait_terminal(jobs, jobs.start(document, 'source')['job_id'])
    assert source['status'] == 'complete', source
    source_folder = Path(source['result']['directory'])
    manifest = read(source_folder, 'manifest.json')
    names = list(manifest['artifacts']) + ['manifest.json', 'document.json']
    source_hashes = fingerprint(source_folder, names)
    source_map = read(source_folder, 'semantic-map.json')
    source_native = asyncio.run(native_identity(Path(source['result']['native'])))

    first_input, second_input = copy.deepcopy(document), copy.deepcopy(document)
    first_input['geometry']['reach'] += 7
    second_input['geometry']['reach'] -= 5
    first = jobs.start(first_input, 'update-a', source_job_id=source['job_id'])
    second = jobs.start(second_input, 'update-b', source_job_id=source['job_id'])
    assert first['job_id'] != second['job_id'] != source['job_id']

    # Both workers must actually be alive together; a pair of sequential builds
    # with different output names is not evidence of concurrent isolation.
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        states = [jobs.status(job['job_id'])['status'] for job in (first, second)]
        if states == ['running', 'running']:
            break
        assert all(state in {'queued', 'running'} for state in states), states
        time.sleep(.05)
    assert states == ['running', 'running']

    updated = [wait_terminal(jobs, job['job_id']) for job in (first, second)]
    for job, target in zip(updated, (first_input, second_input)):
        assert job['status'] == 'complete', job
        folder = Path(job['result']['directory'])
        assert folder != source_folder
        assert read(folder, 'document.json')['geometry']['reach'] == target['geometry']['reach']
        mapping = read(folder, 'semantic-map.json')
        actual_native = asyncio.run(native_identity(Path(job['result']['native'])))
        report = read(folder, 'update-report.json')
        assert report['source_document_sha256'] == manifest['document_sha256']
        # The fixed BB body is a native-history witness independent of the
        # updater's lists of what it claims to have preserved.
        bb = 'BB_shell_PROXY'
        assert mapping['bodies'][bb]['producer_id'] == source_map['bodies'][bb]['producer_id']
        assert bb in report['preserved']
        assert actual_native[bb] == source_native[bb]
        assert actual_native == {name: entry['producer_id'] for name, entry in mapping['bodies'].items()}
        for name in report['preserved']:
            assert actual_native[name] == source_native[name]
        validation = read(folder, 'validation.json')
        assert all(check['passed'] for check in validation['native_roundtrip']['body_checks'])
        assert all(check['passed'] for check in validation['step_roundtrip']['body_checks'])
        snapshot = jobs.root / job['job_id'] / 'source'
        assert fingerprint(snapshot, names) == source_hashes
        assert jobs.artifact(job['job_id'], 'native') != Path(source['result']['native'])

    assert fingerprint(source_folder, names) == source_hashes
    assert jobs.status(source['job_id'])['status'] == 'complete'
    assert jobs.start(first_input, 'update-a', source_job_id=source['job_id'])['job_id'] == first['job_id']

    # The verified private snapshots, not mutable original paths, are the
    # actual inputs of the completed revisions.
    Path(source['result']['native']).write_bytes(b'intentional fixture corruption')
    assert jobs.status(source['job_id'])['status'] == 'failed'
    assert all(jobs.status(job['job_id'])['status'] == 'complete' for job in updated)
    retried = wait_terminal(jobs, jobs.retry(source['job_id'])['job_id'])
    assert retried['status'] == 'complete', retried
    assert retried['attempt'] == 2
    assert retried['manifest_sha256'] != source['manifest_sha256']
    for job in updated:
        snapshot = jobs.root / job['job_id'] / 'source'
        assert fingerprint(snapshot, names) == source_hashes
        current = jobs.status(job['job_id'])
        assert current['status'] == 'complete'
        assert current['source']['attempt'] == 1
        assert current['source']['manifest_sha256'] == source['manifest_sha256']
        for kind, filename in (('source_native', 'frame.solidcraft'), ('source_step', 'frame.step'),
                               ('source_manifest', 'manifest.json'), ('source_report', 'validation.json')):
            artifact = jobs.artifact(job['job_id'], kind, attempt=current['attempt'],
                                     manifest_sha256=current['manifest_sha256'])
            assert hashlib.sha256(artifact.read_bytes()).hexdigest() == source_hashes[filename]
    assert jobs.start(second_input, 'update-b', source_job_id=source['job_id'])['job_id'] == second['job_id']
    (jobs.root / first['job_id'] / 'source' / 'frame.solidcraft').write_bytes(b'damaged snapshot')
    assert jobs.status(first['job_id'])['status'] == 'failed'
    assert jobs.status(second['job_id'])['status'] == 'complete'
