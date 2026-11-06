"""Actual HTTP bridge → native solve → isolated CAD → verified STEP download."""
import hashlib
import http.client
import json
import os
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
        connection.request('GET', '/api/project')
        assert json.loads(connection.getresponse().read())['document'] == initial['document']
    finally:
        connection.close()
        server.shutdown()
        worker.join(timeout=5)
        server.server_close()
