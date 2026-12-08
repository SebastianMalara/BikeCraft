"""Actual HTTP bridge → native solve → isolated CAD → verified STEP download."""
import hashlib
import http.client
import json
import os
import subprocess
from pathlib import Path
import threading
import time

import pytest

from bikecraft import native_runtime
from bikecraft.studio import make_server


@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
@pytest.mark.parametrize('persistent', [False, True])
def test_native_studio_build_and_download(tmp_path, monkeypatch, persistent):
    import bikecraft.solidcraft as cad
    monkeypatch.setattr(cad, 'output_root', lambda: tmp_path)
    monkeypatch.setenv('BIKECRAFT_OUTPUT_DIR', str(tmp_path))
    document = json.loads(Path('tests/fixtures/core_contract/v1/assembly_drop.json').read_text())
    server = make_server(document, 0)
    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()
    connection = http.client.HTTPConnection('127.0.0.1', server.server_port, timeout=120)
    try:
        connection.request('GET', '/api/project')
        response = connection.getresponse()
        assert response.status == 200
        initial = json.loads(response.read())
        changed = native_runtime.run('project.geometry', {'document': document,
            'changes': {'reach': document['frame']['geometry']['reach'] + 7}})['document']
        changed = native_runtime.run('assembly.seating', {'document': changed,
            'changes': {'post_kind': 'dropper', 'dropper_travel_mm': 150,
                        'dropper_compression_mm': 150, 'saddle_tilt_deg': -8}})['document']
        changed = native_runtime.run('assembly.drivetrain', {'document': changed,
            'changes': {'crank_phase_deg': 37, 'selected_chainring': 1,
                        'selected_cog': 8}})['document']
        inventory = native_runtime.run('assembly.solve', {'document':changed})['mass_properties']['inventory']
        mass_records = {row['id']:{'basis':'declared','source':'Synthetic integration fixture',
            'mass_g':1000,'mass_uncertainty_g':10,'center_mm':[0,0,100],
            'center_basis':'assumed','center_source':'Synthetic coordinates','center_uncertainty_mm':[5,5,5]}
            for row in inventory}
        changed = native_runtime.run('assembly.mass_properties', {'document':changed,
            'changes':{'components':mass_records}})['document']
        connection.request('POST', '/api/build/start' if persistent else '/api/build', body=json.dumps({'document': changed, 'core': initial['core']}),
                           headers={'Content-Type': 'application/json', 'X-BikeCraft-Token': initial['token']})
        response = connection.getresponse()
        result = json.loads(response.read())
        assert response.status == 200, result
        if persistent:
            deadline = time.monotonic() + 120
            while result['status'] in {'queued', 'running'} and time.monotonic() < deadline:
                time.sleep(.1)
                connection.request('GET', '/api/build/status?id=' + result['job_id'],
                                   headers={'X-BikeCraft-Token': initial['token']})
                response = connection.getresponse()
                result = json.loads(response.read())
                assert response.status == 200, result
            assert result['status'] == 'complete', result
            connection.request('GET', result['download']['manifest'])
            response = connection.getresponse()
            assert response.status == 200
            manifest = json.loads(response.read())
            record = json.loads((tmp_path / 'jobs' / result['job_id'] / 'job.json').read_text())
            folder = Path(record['result']['directory'])
            assert manifest['job_id'] == result['job_id']
        else:
            folder = Path(result['directory'])
            manifest = json.loads((folder / 'manifest.json').read_text())
        assert manifest['engine']['id'] == 'rust-native'
        assert json.loads((folder / 'document.json').read_text()) == changed
        assert manifest['document_sha256'] == hashlib.sha256((folder / 'document.json').read_bytes()).hexdigest()
        checks = json.loads((folder / 'validation.json').read_text())
        assert all(check['passed'] for check in checks['step_roundtrip']['body_checks'])
        assert all(check['passed'] for check in checks['native_roundtrip']['body_checks'])
        assert checks['seating_checks']
        assert checks['drivetrain_checks']
        assert all(check['passed'] for check in checks['drivetrain_checks'])
        mass_report = json.loads((folder/'mass-report.json').read_text())
        assert mass_report['document_sha256'] == manifest['document_sha256']
        assert mass_report['mass_properties']['groups']['combined']['mass_g'] == 1000*len(inventory)
        assert mass_report['mass_properties'] == native_runtime.run('assembly.solve', {'document':changed})['mass_properties']
        for kind, filename in [('native', 'frame.solidcraft'), ('step', 'frame.step'),
                               ('mass_report', 'mass-report.json'), ('bom', 'BOM.csv')]:
            connection.request('GET', result['download'][kind])
            response = connection.getresponse()
            downloaded = response.read()
            assert response.status == 200
            assert hashlib.sha256(downloaded).hexdigest() == manifest['artifacts'][filename]['sha256']
        if persistent:
            bodies = result['body_downloads']
            assert len(bodies) == result['body_count']
            source = {body['name']:body for body in json.loads((folder/'measurements.json').read_text())['bodies']}
            for name in ('BB_shell_PROXY', 'front_end_stem_extension'):
                item = next(body for body in bodies if body['name'] == name)
                connection.request('GET', item['url'])
                response = connection.getresponse()
                data = response.read()
                assert response.status == 200 and response.getheader('Content-Type') == 'application/step', data[:200]
                assert name.encode() in data
                assert b'SI_UNIT(.MILLI.,.METRE.)' in data.upper()
                path = tmp_path / (name + '.step')
                path.write_bytes(data)
                metric_path = tmp_path / (name + '.json')
                subprocess.run([os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI', 'solidcraft-cli'), 'eval', str(path),
                                '--json-out', str(metric_path)], check=True, capture_output=True)
                imported, = json.loads(metric_path.read_text())['bodies']
                assert imported['closed'] and imported['kernel']['shells'] == 1
                assert imported['volume_mm3'] == pytest.approx(source[name]['volume_mm3'], rel=.001)
                for bound in ('min', 'max'):
                    assert imported['bbox'][bound] == pytest.approx(source[name]['bbox'][bound], abs=.1)
        connection.request('GET', '/api/project')
        assert json.loads(connection.getresponse().read())['document'] == initial['document']
    finally:
        connection.close()
        server.shutdown()
        worker.join(timeout=5)
        server.server_close()


@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
@pytest.mark.parametrize('kind,count', [('tandem', 11), ('bakfiets', 16)])
def test_study_cad_job_binds_options_to_downloads(tmp_path, monkeypatch, kind, count):
    monkeypatch.setenv('BIKECRAFT_OUTPUT_DIR', str(tmp_path))
    document = json.loads(Path('examples/step-through-study.json').read_text())
    if kind == 'bakfiets':
        configuration = json.loads(Path('examples/bakfiets-long-john-study.json').read_text())
        study = {'kind': kind, 'configuration': configuration, 'handlebar_deg': 32}
    else:
        document = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
        study = {'kind': kind}
    server = make_server(document, 0)
    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()
    connection = http.client.HTTPConnection('127.0.0.1', server.server_port, timeout=120)

    def request(method, path, body=None, token=None):
        headers = {'X-BikeCraft-Token': token} if token else {}
        if body is not None:
            headers['Content-Type'] = 'application/json'
            body = json.dumps(body)
        connection.request(method, path, body=body, headers=headers)
        response = connection.getresponse()
        return response.status, response.read()

    try:
        status, raw = request('GET', '/api/project')
        assert status == 200
        initial = json.loads(raw)
        token = initial['token']
        payload = {'document': initial['document'], 'core': initial['core'], 'study': study, 'idempotency_key': kind}
        status, raw = request('POST', '/api/build/start', payload, token)
        assert status == 200, raw
        record = json.loads(raw)
        job_id = record['job_id']
        status_path = '/api/build/status?id=' + job_id
        status, raw = request('POST', '/api/build/start', payload, token)
        assert status == 200 and json.loads(raw)['job_id'] == job_id
        other = {'kind': 'bakfiets' if kind == 'tandem' else 'tandem'}
        status, _ = request('POST', '/api/build/start', {**payload, 'study': other}, token)
        assert status == 409
        deadline = time.monotonic() + 120
        while record['status'] in {'queued', 'running'} and time.monotonic() < deadline:
            time.sleep(.1)
            status, raw = request('GET', status_path, token=token)
            assert status == 200, raw
            record = json.loads(raw)
        assert record['status'] == 'complete', record
        assert record['body_count'] == count and record['update_eligible'] is False
        assert record['study']['kind'] == kind and record['study']['configuration']
        if kind == 'bakfiets':
            assert record['study']['handlebar_deg'] == 32
        status, raw = request('GET', record['download']['manifest'])
        assert status == 200
        manifest = json.loads(raw)
        assert manifest['study'] == record['study']
        for part, filename in [('native', 'frame.solidcraft'), ('step', 'frame.step')]:
            status, raw = request('GET', record['download'][part])
            assert status == 200
            assert hashlib.sha256(raw).hexdigest() == manifest['artifacts'][filename]['sha256']
        status, raw = request('GET', record['download']['validation'])
        assert status == 200
        checks = json.loads(raw)
        assert len(checks['step_roundtrip']['body_checks']) == count
        assert all(check['passed'] for check in checks['step_roundtrip']['body_checks'])
        source = {key: value for key, value in payload.items() if key not in ('study', 'idempotency_key')}
        status, _ = request('POST', '/api/build/start', {**source, 'source_job_id': job_id}, token)
        assert status == 409
        (tmp_path / 'jobs' / job_id / 'build-options.json').write_text('{}')
        status, raw = request('GET', status_path, token=token)
        assert status == 200 and json.loads(raw)['error']['code'] == 'artifact_corrupt'
        status, _ = request('GET', record['download']['step'])
        assert status == 404
    finally:
        connection.close()
        server.shutdown()
        worker.join(timeout=5)
        server.server_close()
