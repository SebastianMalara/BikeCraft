import hashlib
import io
import json
import math
import os
from pathlib import Path
import time

import pytest

from seat_inset_expectations import with_default_seat_inset, with_study_seat_inset

from bikecraft import __version__
from bikecraft.models import FrameSpec
from bikecraft.specifications import from_geometry
from bikecraft.studio import make_server


@pytest.fixture
def studio(monkeypatch):
    class Server:
        def __init__(self, address, handler):
            self.server_port = 8769
            self.handler = handler

    monkeypatch.setattr('bikecraft.studio.ThreadingHTTPServer', Server)
    return make_server(from_geometry(FrameSpec()), 0)


def request(server, method, path, payload=None, token=None, host=None, raw_response=False, extra_headers=None):
    headers = {'Host': host or f'127.0.0.1:{server.server_port}'}
    headers.update(extra_headers or {})
    if token is not None:
        headers['X-BikeCraft-Token'] = token
    body = b'' if payload is None else json.dumps(payload).encode()
    if payload is not None:
        headers['Content-Type'] = 'application/json'
        headers['Content-Length'] = str(len(body))
    raw = f'{method} {path} HTTP/1.1\r\n'.encode()
    raw += b''.join(f'{key}: {value}\r\n'.encode() for key, value in headers.items())
    raw += b'Connection: close\r\n\r\n' + body

    class Connection:
        def __init__(self):
            self.input = io.BytesIO(raw)
            self.output = io.BytesIO()

        def makefile(self, mode, *args):
            return self.input if 'r' in mode else self.output

        def settimeout(self, seconds):
            pass

        def sendall(self, data):
            self.output.write(data)

    connection = Connection()
    server.handler(connection, ('127.0.0.1', 12345), server)
    response = connection.output.getvalue()
    head, data = response.split(b'\r\n\r\n', 1)
    if raw_response:
        return int(head.split(b' ', 2)[1]), head, data
    return int(head.split(b' ', 2)[1]), json.loads(data)


def test_new_projects_and_failed_creation_preserve_current_project(studio):
    status, initial = request(studio, 'GET', '/api/project')
    assert status == 200
    assert initial['core']['contract_version'] == 1
    assert initial['core']['engine_version'] == __version__
    assert json.loads(initial['core_resources_json'])['tubes'] == initial['tubes']
    assert hashlib.sha256(initial['core_resources_json'].encode()).hexdigest() == initial['core_resources_sha256']
    from bikecraft.catalog import load_catalog
    catalog = load_catalog()
    references = initial['catalog_references']
    assert references['components'] == catalog['components']
    assert references['sources'] == catalog['sources']
    token = initial['token']
    assert {p['id'] for p in initial['presets']} >= {'blank', 'road', 'gravel', 'rigid_mtb'}
    assert {'reach', 'stack', 'effective_top_tube'} <= initial['controls'].keys()

    for preset in initial['presets']:
        status, created = request(studio, 'POST', '/api/new',
                                  {'preset': preset['id'], 'name': 'Test bicycle', 'view': 'side'}, token)
        assert status == 200, created
        assert created['document']['geometry']['name'] == 'Test bicycle'
        assert created['svg'].startswith('<svg')
        assert created['controls']['reach'] == pytest.approx(created['document']['geometry']['reach'])
        assert created['document']['evidence']['reach']['basis'] == 'assumed'

    for payload in ({'preset': 'missing', 'name': 'Test'}, {'preset': 'road', 'name': '  '}):
        status, _ = request(studio, 'POST', '/api/new', payload, token)
        assert status == 422
    _, after = request(studio, 'GET', '/api/project')
    assert after['document'] == initial['document']


def test_new_requires_session_and_valid_host(studio):
    _, initial = request(studio, 'GET', '/api/project')
    payload = {'preset': 'road', 'name': 'Test', 'view': 'side'}
    assert request(studio, 'POST', '/api/new', payload)[0] == 403
    assert request(studio, 'POST', '/api/new', payload, 'bad-token')[0] == 403
    assert request(studio, 'POST', '/api/new', payload, initial['token'], host='localhost')[0] == 403


def test_preview_control_modes_and_validation(studio):
    _, initial = request(studio, 'GET', '/api/project')
    token = initial['token']
    document = initial['document']
    reach, stack = 392, 610
    payload = {'document': document, 'view': 'side', 'control_mode': 'reach_stack',
               'controls': {'reach': reach, 'stack': stack}}
    status, direct = request(studio, 'POST', '/api/preview', payload, token)
    assert status == 200, direct
    assert direct['document']['geometry']['reach'] == pytest.approx(reach)
    assert direct['document']['geometry']['stack'] == pytest.approx(stack)
    assert direct['document']['evidence']['reach']['basis'] == 'declared'

    angle = document['geometry']['seat_angle']
    ett = reach + stack / math.tan(math.radians(angle))
    payload.update(control_mode='effective_top_tube_stack', controls={'effective_top_tube': ett, 'stack': stack})
    status, alternate = request(studio, 'POST', '/api/preview', payload, token)
    assert status == 200, alternate
    assert alternate['document']['geometry']['reach'] == pytest.approx(reach)
    assert alternate['controls']['effective_top_tube'] == pytest.approx(ett)
    assert alternate['metrics']['wheelbase'] == pytest.approx(direct['metrics']['wheelbase'])

    for mode, controls in [('bad', {'reach': reach, 'stack': stack}),
                           ('reach_stack', {'reach': reach}),
                           ('reach_stack', {'reach': True, 'stack': stack})]:
        payload.update(control_mode=mode, controls=controls)
        assert request(studio, 'POST', '/api/preview', payload, token)[0] == 422
    assert request(studio, 'GET', '/api/project')[1]['document'] == document


def test_preview_controls_preserve_assembly_and_apply_changed_seat_angle(studio):
    from pathlib import Path

    _, initial = request(studio, 'GET', '/api/project')
    assembly = json.loads(Path('examples/albarda-custom-assembly.json').read_text())
    stack, reach, angle = 600, 382, 73
    ett = reach + stack / math.tan(math.radians(angle))
    status, result = request(studio, 'POST', '/api/preview', {
        'document': assembly,
        'changes': {'seat_angle': angle},
        'wheel_changes': {'rear': {'tire_height_mm': 48}},
        'control_mode': 'effective_top_tube_stack',
        'controls': {'effective_top_tube': ett, 'stack': stack},
        'view': 'side',
    }, initial['token'])
    assert status == 200, result
    assert result['document']['frame']['geometry']['reach'] == pytest.approx(reach)
    assert result['document']['wheels']['rear']['tire_height_mm'] == 48
    assert result['effective_geometry']['rear_tire_height'] == 48
    assert result['ground'] is not None


def test_persistent_locks_reject_indirect_preview_edits(studio):
    _, initial = request(studio, 'GET', '/api/project')
    token = initial['token']
    status, locked = request(studio, 'POST', '/api/preview', {
        'document': initial['document'],
        'constraints': {'locked_fields': ['reach'], 'mode': 'effective_top_tube_stack'},
    }, token)
    assert status == 200, locked
    reopened = json.loads(json.dumps(locked['document']))
    assert reopened['constraints']['locked_fields'] == ['reach']
    status, failed = request(studio, 'POST', '/api/preview', {
        'document': reopened, 'control_mode': 'effective_top_tube_stack',
        'controls': {'effective_top_tube': locked['controls']['effective_top_tube'] + 20,
                     'stack': locked['controls']['stack']},
    }, token)
    assert status == 422
    assert 'reach' in failed['error']
    status, unlocked = request(studio, 'POST', '/api/preview', {
        'document': reopened, 'constraints': {'locked_fields': []},
    }, token)
    assert status == 200, unlocked
    assert unlocked['document']['geometry'] == reopened['geometry']


def test_assembly_ground_controls_use_mounted_tires_and_locks(studio):
    from pathlib import Path
    from bikecraft.assembly import load_project, resolve_assembly
    document = json.loads(Path('examples/albarda-custom-assembly.json').read_text())
    _, initial = request(studio, 'GET', '/api/project')
    token = initial['token']
    status, result = request(studio, 'POST', '/api/preview', {'document': document}, token)
    assert status == 200, result
    assert result['controls']['bb_height'] == pytest.approx(resolve_assembly(load_project(document))['ground']['bb_height_mm'])
    status, locked = request(studio, 'POST', '/api/preview', {
        'document': document, 'constraints': {'frame_locked': True},
    }, token)
    assert status == 200, locked
    status, changed = request(studio, 'POST', '/api/preview', {
        'document': locked['document'], 'wheel_changes': {'rear': {'tire_height_mm': 48}},
    }, token)
    assert status == 200, changed
    expected = with_default_seat_inset(document['frame'])
    assert changed['document']['frame']['geometry'] == expected['geometry']
    assert changed['document']['frame']['evidence'] == expected['evidence']
    assert changed['controls']['bb_height'] != pytest.approx(locked['controls']['bb_height'])


def test_csv_import_preview_with_mapping_and_provenance(studio):
    from pathlib import Path
    _, initial = request(studio, 'GET', '/api/project')
    preset = json.loads(Path('examples/import-presets/geometry-table-v1.json').read_text())
    payload = {'csv_text': 'Reach,Stack,HA,HT,SA,ST,CS,Drop\n385,555,73,140,73.5,500,410,70\n',
               'preset': preset, 'row': 0}
    status, result = request(studio, 'POST', '/api/import-csv', payload, initial['token'])
    assert status == 200, result
    assert result['document']['geometry']['reach'] == 385
    assert result['document']['evidence']['reach']['basis'] == 'imported'
    assert 'reach' in result['import_report']['imported_fields']
    assert result['import_report']['row'] == 0
    assert request(studio, 'POST', '/api/import-csv', payload)[0] == 403
    payload['row'] = True
    assert request(studio, 'POST', '/api/import-csv', payload, initial['token'])[0] == 422


def test_real_vertical_csv_through_studio(studio):
    from pathlib import Path
    root = Path('examples/import-presets')
    _, initial = request(studio, 'GET', '/api/project')
    status, result = request(studio, 'POST', '/api/import-csv', {
        'csv_text': (root / 'vertical-export-it-numeric.csv').read_text(),
        'preset': json.loads((root / 'vertical-export-it.json').read_text()), 'row': 0,
    }, initial['token'])
    assert status == 200, result
    assert result['document']['geometry']['reach'] == 392
    assert result['controls']['front_center'] > 0
    assert result['document']['evidence']['seat_angle']['basis'] == 'imported'
    assert result['svg'].startswith('<svg')


@pytest.mark.parametrize('exception_type', [RuntimeError, ValueError, KeyError])
def test_csv_internal_failure_returns_operation_and_logs_traceback(studio, monkeypatch, caplog, exception_type):
    _, initial = request(studio, 'GET', '/api/project')
    preset = json.loads(Path('examples/import-presets/geometry-table-v1.json').read_text())
    detail = 'Synthetic CSV backend fault at /private/path/to/importer.py'

    def broken_import(*args):
        raise exception_type(detail)

    monkeypatch.setattr('bikecraft.studio.import_with_preset', broken_import)
    status, failure = request(studio, 'POST', '/api/import-csv',
                              {'csv_text': 'dummy', 'preset': preset}, initial['token'])
    assert status == 500
    assert failure == {
        'code': 'studio_csv_import_failed',
        'error': 'CSV import failed. Retry the operation. If it still fails, check the local server log.',
    }
    assert detail in caplog.text
    assert 'Traceback (most recent call last)' in caplog.text
    assert 'broken_import' in caplog.text
    assert request(studio, 'GET', '/api/project')[1]['document'] == initial['document']


def test_project_bootstrap_failure_hides_core_details(studio, monkeypatch, caplog):
    def broken_preview(*args):
        raise RuntimeError('synthetic project bootstrap fault')

    monkeypatch.setattr('bikecraft.studio.preview', broken_preview)
    status, error = request(studio, 'GET', '/api/project')
    assert status == 500 and error['code'] == 'studio_project_load_failed'
    assert 'synthetic project bootstrap fault' not in json.dumps(error)
    assert 'synthetic project bootstrap fault' in caplog.text


def test_invalid_csv_preset_does_not_echo_input(studio):
    _, initial = request(studio, 'GET', '/api/project')
    arbitrary_input = 'dummy-secret-in-invalid-preset'
    status, error = request(studio, 'POST', '/api/import-csv',
                            {'csv_text': 'dummy', 'preset': {'name': [arbitrary_input]}}, initial['token'])
    assert status == 422 and error['code'] == 'studio_invalid_input'
    assert arbitrary_input not in json.dumps(error)


def test_front_end_attach_edit_roundtrip_and_atomic_rejection(studio):
    _, initial = request(studio, 'GET', '/api/project')
    token = initial['token']
    assert request(studio, 'POST', '/api/front-end', {'document': initial['document']})[0] == 403
    status, attached = request(studio, 'POST', '/api/front-end', {'document': initial['document']}, token)
    assert status == 200, attached
    assert attached['document']['frame'] == initial['document']
    assert attached['front_end']['datums']['handlebar_center']
    status, edited = request(studio, 'POST', '/api/preview', {
        'document': attached['document'], 'front_end_changes': {'stem_length_mm': 110},
        'constraints': {'frame_locked': True},
    }, token)
    assert status == 200, edited
    assert edited['document']['front_end']['stem_length_mm'] == 110
    assert edited['document']['frame']['geometry'] == initial['document']['geometry']
    assert edited['front_end']['datums']['handlebar_center'] != attached['front_end']['datums']['handlebar_center']
    status, reopened = request(studio, 'POST', '/api/preview', {
        'document': json.loads(json.dumps(edited['document'])),
    }, token)
    assert status == 200, reopened
    assert reopened['front_end'] == edited['front_end']
    assert reopened['document'] == edited['document']
    for changes in ({'stem_length_mm': -1}, {'handlebar_clamp_diameter_mm': 35}, {'unknown': 42}, []):
        status, failed = request(studio, 'POST', '/api/preview', {
            'document': reopened['document'], 'front_end_changes': changes,
        }, token)
        assert status == 422, failed
    status, unlocked = request(studio, 'POST', '/api/preview', {
        'document': reopened['document'], 'constraints': {'frame_locked': False},
    }, token)
    assert status == 200, unlocked
    status, changed_frame = request(studio, 'POST', '/api/preview', {
        'document': unlocked['document'], 'changes': {'reach': 400},
    }, token)
    assert status == 200, changed_frame
    assert changed_frame['document']['front_end'] == edited['document']['front_end']
    assert changed_frame['front_end']['datums']['handlebar_center'] != edited['front_end']['datums']['handlebar_center']


def test_front_end_cli_roundtrip(tmp_path):
    import os
    import subprocess
    import sys
    from pathlib import Path
    from bikecraft.assembly import load_project, resolve_assembly
    source = tmp_path / 'frame.json'
    source.write_text(from_geometry(FrameSpec()).model_dump_json())
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    result = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'front-end', str(source),
                             '--changes', '{"stem_length_mm":105,"handlebar_kind":"drop"}'], env=env, check=True, capture_output=True, text=True)
    assembly = load_project(json.loads(result.stdout))
    assert assembly.front_end.stem_length_mm == 105
    assert resolve_assembly(assembly)['front_end']['datums']['handlebar_center']
    assert assembly.front_end.handlebar_kind == 'drop'
    assembled = tmp_path / 'assembly.json'
    assembled.write_text(result.stdout)
    drawing = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'draw', str(assembled),
                              '--view', 'cockpit'], env=env, check=True, capture_output=True, text=True)
    assert drawing.stdout.startswith('<svg')
    assert 'data-component="handlebar"' in drawing.stdout



def test_drop_handlebar_cockpit_preview_persistence_and_rejection(studio):
    _, initial = request(studio, 'GET', '/api/project')
    token = initial['token']
    status, missing = request(studio, 'POST', '/api/preview', {
        'document': initial['document'], 'view': 'cockpit',
    }, token)
    assert status == 422, missing
    _, attached = request(studio, 'POST', '/api/front-end', {'document': initial['document']}, token)
    status, drop = request(studio, 'POST', '/api/preview', {
        'document': attached['document'], 'front_end_changes': {
            'handlebar_kind': 'drop', 'drop_width_mm': 460, 'drop_flare_deg': 20,
        }, 'view': 'cockpit',
    }, token)
    assert status == 200, drop
    assert drop['document']['frame'] == attached['document']['frame']
    assert drop['document']['front_end']['handlebar_kind'] == 'drop'
    assert drop['svg'].startswith('<svg')
    assert 'data-component="handlebar"' in drop['svg']
    status, reopened = request(studio, 'POST', '/api/preview', {
        'document': json.loads(json.dumps(drop['document'])), 'view': 'cockpit',
    }, token)
    assert status == 200, reopened
    assert reopened['front_end'] == drop['front_end']
    assert reopened['svg'] == drop['svg']
    for changes in ({'handlebar_kind': 'unknown'}, {'drop_depth_mm': -1}):
        status, invalid = request(studio, 'POST', '/api/preview', {
            'document': drop['document'], 'front_end_changes': changes, 'view': 'cockpit',
        }, token)
        assert status == 422, invalid
    status, flat = request(studio, 'POST', '/api/preview', {
        'document': drop['document'], 'front_end_changes': {'handlebar_kind': 'flat'}, 'view': 'cockpit',
    }, token)
    assert status == 200, flat
    assert flat['document']['front_end']['drop_width_mm'] == 460
    assert flat['document']['front_end']['handlebar_width_mm'] == attached['document']['front_end']['handlebar_width_mm']


def test_worker_assets_are_same_origin_and_missing_build_is_recoverable(studio, monkeypatch, tmp_path):
    monkeypatch.setattr('bikecraft.studio.files', lambda _: tmp_path)
    assert request(studio, 'GET', '/wasm/bikecraft_wasm_bg.wasm')[0] == 503
    assets = tmp_path / 'studio_assets' / 'wasm'
    assets.mkdir(parents=True)
    wasm = b'\x00asm\x01\x00\x00\x00'
    (assets / 'bikecraft_wasm_bg.wasm').write_bytes(wasm)
    status, headers, body = request(studio, 'GET', '/wasm/bikecraft_wasm_bg.wasm', raw_response=True)
    assert status == 200 and body == wasm
    assert b'Content-Type: application/wasm' in headers
    assert b"script-src 'self' 'wasm-unsafe-eval'" in headers
    assert b"worker-src 'self'" in headers
    assert b"'unsafe-eval'" not in headers
    assert request(studio, 'GET', '/wasm/bikecraft_wasm_bg.wasm', host='attacker.example')[0] == 403
    assert request(studio, 'GET', '/wasm/../../data/catalog.json')[0] == 404


def test_detached_view_module_is_same_origin(studio):
    status, headers, _ = request(studio, 'GET', '/detached-drawing.js', raw_response=True)
    assert status == 200
    assert b'text/javascript' in headers
    assert request(studio, 'GET', '/detached-drawing.js', host='attacker.example')[0] == 403


@pytest.mark.parametrize('name', [
    'bikecraft_wasm.js', 'bikecraft_wasm_bg.wasm',
    'bikecraft_sheet_pdf.js', 'bikecraft_sheet_pdf_bg.wasm',
])
def test_wheel_assets_reject_substitution_and_allow_retry(studio, monkeypatch, tmp_path, name):
    import base64
    from types import SimpleNamespace
    from bikecraft import wheel_integrity

    monkeypatch.setattr('bikecraft.studio.files', lambda _: tmp_path)
    assets = tmp_path / 'studio_assets' / 'wasm'
    assets.mkdir(parents=True)
    expected = b'original'
    digest = base64.urlsafe_b64encode(hashlib.sha256(expected).digest()).rstrip(b'=').decode('ascii')
    monkeypatch.setattr(wheel_integrity, 'installed_record', lambda: {
        f'bikecraft/studio_assets/wasm/{name}': SimpleNamespace(mode='sha256', value=digest),
    })

    asset = assets / name
    asset.write_bytes(b'mismatched')
    assert request(studio, 'GET', f'/wasm/{name}')[0] == 503
    asset.write_bytes(expected)
    status, _, body = request(studio, 'GET', f'/wasm/{name}', raw_response=True)
    assert status == 200 and body == expected


def test_build_requires_matching_engine_and_does_not_accept_cad_commands(studio, monkeypatch):
    import copy
    _, bootstrap = request(studio, 'GET', '/api/project')
    def forbidden(*args, **kwargs):
        pytest.fail('Rejected requests must never start SolidCraft')
    monkeypatch.setattr('bikecraft.studio.build_frame', forbidden)
    payload = {'document': bootstrap['document'], 'core': bootstrap['core']}
    assert request(studio, 'POST', '/api/build', payload)[0] == 403
    for mutation in ('missing_core', 'engine', 'generators', 'boolean_version', 'commands', 'script', 'changes'):
        invalid = copy.deepcopy(payload)
        if mutation == 'missing_core':
            del invalid['core']
        elif mutation == 'engine':
            invalid['core']['engine_version'] = 'old'
        elif mutation == 'generators':
            invalid['core']['generator_versions']['geometry'] = 'old'
        elif mutation == 'boolean_version':
            invalid['core']['contract_version'] = True
        else:
            invalid[mutation] = []
        assert request(studio, 'POST', '/api/build', invalid, bootstrap['token'])[0] == 422
    payload['document']['geometry']['reach'] = -100
    assert request(studio, 'POST', '/api/build', payload, bootstrap['token'])[0] == 422


def test_native_failure_is_visible_and_preserves_current_project(studio, monkeypatch):
    from bikecraft import native_runtime
    _, initial = request(studio, 'GET', '/api/project')
    with monkeypatch.context() as patch:
        def unavailable(*args, **kwargs):
            raise native_runtime.NativeCoreUnavailable('details only for CLI')
        patch.setattr(native_runtime, 'execute', unavailable)
        status, failure = request(studio, 'GET', '/api/project')
        assert status == 503 and failure['error'].startswith('Motore locale')
        assert 'details only for CLI' not in failure['error']
        assert request(studio, 'POST', '/api/build', {
            'document': initial['document'], 'core': initial['core']}, initial['token'])[0] == 503
    assert request(studio, 'GET', '/api/project')[1]['document'] == initial['document']


def test_persistent_build_http_auth_idempotency_and_cancel(monkeypatch,tmp_path):
    import time
    class Server:
        def __init__(self,address,handler): self.server_port=8769; self.handler=handler
    exe=tmp_path/'slow-cad'; marker=tmp_path/'started'
    exe.write_text('#!/usr/bin/env python3\nimport os,sys,time\nif "--version" in sys.argv: print("fake-cad 1"); sys.exit(0)\n'+f'open({str(marker)!r},"w").write(str(os.getpid()))\n'+'time.sleep(60)\n')
    exe.chmod(0o755)
    monkeypatch.setenv('BIKECRAFT_OUTPUT_DIR',str(tmp_path/'output'))
    monkeypatch.setenv('BIKECRAFT_SOLIDCRAFT_CLI',str(exe))
    monkeypatch.setattr('bikecraft.studio.ThreadingHTTPServer',Server)
    server=make_server(from_geometry(FrameSpec()),0)
    _,initial=request(server,'GET','/api/project'); token=initial['token']
    payload={'document':initial['document'],'core':initial['core'],'idempotency_key':'http-key'}
    assert request(server,'POST','/api/build/start',payload)[0]==403
    status,started=request(server,'POST','/api/build/start',payload,token)
    assert status==200 and started['status'] in {'queued','running'}
    job_id=started['job_id']
    assert request(server,'GET',f'/api/build/status?id={job_id}')[0]==403
    assert request(server,'POST','/api/build/start',payload,token)[1]['job_id']==job_id
    changed=json.loads(json.dumps(payload)); changed['document']['geometry']['reach']+=1
    assert request(server,'POST','/api/build/start',changed,token)[0]==409
    assert request(server,'POST','/api/build/cancel',{'job_id':job_id},token)[0]==200
    deadline=time.monotonic()+20
    while time.monotonic()<deadline:
        _,job=request(server,'GET',f'/api/build/status?id={job_id}',token=token)
        if job['status'] in {'cancelled','failed','interrupted'}: break
        time.sleep(.1)
    assert job['status']=='cancelled',job


def test_sync_build_mass_download_rejects_tampering(studio,tmp_path,monkeypatch):
    from pathlib import Path
    files={'frame.solidcraft':b'native','frame.step':b'step','mass-report.json':b'{"schema_version":1}',
           'BOM.csv':b'"id"\n"frame"\n'}
    for name,data in files.items(): (tmp_path/name).write_bytes(data)
    manifest={'artifacts':{name:{'sha256':hashlib.sha256(data).hexdigest(),'bytes':len(data)} for name,data in files.items()}}
    (tmp_path/'manifest.json').write_text(json.dumps(manifest))
    async def build(*args,**kwargs):
        return {'directory':str(tmp_path),'native':str(tmp_path/'frame.solidcraft'),'step':str(tmp_path/'frame.step'),
                'mass_report':str(tmp_path/'mass-report.json'),'bom':str(tmp_path/'BOM.csv')}
    monkeypatch.setattr('bikecraft.studio.build_frame',build)
    _,initial=request(studio,'GET','/api/project')
    code,result=request(studio,'POST','/api/build',{'document':initial['document'],'core':initial['core']},initial['token'])
    assert code==200 and {'mass_report','bom'} <= result['download'].keys()
    code,_,data=request(studio,'GET',result['download']['bom'],raw_response=True)
    assert code==200 and data==files['BOM.csv']
    (tmp_path/'BOM.csv').write_bytes(b'tampered')
    assert request(studio,'GET',result['download']['bom'])[0]==404


def test_revision_start_http_forwards_source_and_distinguishes_rejection(monkeypatch):
    from bikecraft.build_jobs import SourceUnavailable
    class Server:
        def __init__(self,address,handler): self.server_port=8769; self.handler=handler
    class Jobs:
        def start(self,document,idempotency_key=None,source_job_id=None):
            if source_job_id == 'bad': raise SourceUnavailable('Sorgente non valida.')
            assert source_job_id == 'a'*32 and idempotency_key=='revised'
            return {'job_id':'b'*32,'status':'queued','input_sha256':'input','attempt':1,'error':None,
                    'source':{'job_id':source_job_id,'attempt':2,'manifest_sha256':'manifest','input_sha256':'source'}}
    monkeypatch.setattr('bikecraft.studio.BuildJobs',Jobs)
    monkeypatch.setattr('bikecraft.studio.ThreadingHTTPServer',Server)
    server=make_server(from_geometry(FrameSpec()),0)
    _,initial=request(server,'GET','/api/project'); token=initial['token']
    payload={'document':initial['document'],'core':initial['core'],'idempotency_key':'revised','source_job_id':'a'*32}
    code,job=request(server,'POST','/api/build/start',payload,token)
    assert code==200 and job['source_job_id']=='a'*32 and job['source']['attempt']==2
    payload['source_job_id']='bad'
    code,error=request(server,'POST','/api/build/start',payload,token)
    assert code==409 and error['code']=='source_unavailable'


def test_revision_download_links_use_pinned_child_source_and_attempt(monkeypatch,tmp_path):
    from bikecraft.build_jobs import JobNotFound
    class Server:
        def __init__(self,address,handler): self.server_port=8769; self.handler=handler
    child='b'*32; native=tmp_path/'frame.solidcraft';native.write_bytes(b'child native')
    source_native=tmp_path/'source.solidcraft';source_native.write_bytes(b'original A1')
    source_step=tmp_path/'source.step';source_step.write_bytes(b'original STEP A1')
    (tmp_path/'manifest.json').write_text(json.dumps({'cad_identity_version':1}))
    state={'job_id':child,'status':'complete','attempt':1,'manifest_sha256':'first',
           'input_sha256':'hash','error':None,'source':{'job_id':'a'*32,'attempt':1},
           'source_files':{'frame.solidcraft':'x','frame.step':'x','manifest.json':'x','validation.json':'x'},
           'result':{'directory':str(tmp_path),'body_count':1}}
    class Jobs:
        def status(self,job_id): return state
        def artifact(self,job_id,kind,attempt=None,manifest_sha256=None):
            if attempt!=state['attempt'] or manifest_sha256!=state['manifest_sha256']: raise JobNotFound('old revision')
            return {'source_native':source_native,'source_step':source_step,'native':native}[kind]
    monkeypatch.setattr('bikecraft.studio.BuildJobs',Jobs)
    monkeypatch.setattr('bikecraft.studio.ThreadingHTTPServer',Server)
    server=make_server(from_geometry(FrameSpec()),0)
    _,initial=request(server,'GET','/api/project');token=initial['token']
    _,job=request(server,'GET',f'/api/build/status?id={child}',token=token)
    assert job['source']['attempt']==1
    native_link=job['download']['source_native'];step_link=job['download']['source_step']
    assert request(server,'GET',native_link,raw_response=True)[2]==b'original A1'
    assert request(server,'GET',step_link,raw_response=True)[2]==b'original STEP A1'
    state['attempt']=2;state['manifest_sha256']='second'
    assert request(server,'GET',native_link)[0]==404
    _,new_job=request(server,'GET',f'/api/build/status?id={child}',token=token)
    assert new_job['download']['source_native']!=native_link


def test_bcad_import_preview_is_authenticated_and_does_not_replace_project(studio):
    _, initial = request(studio, 'GET', '/api/project')
    fixture = Path(__file__).parent / 'fixtures/core_contract/v1/bcad_geometry.bcad'
    payload = {'bcad_text':fixture.read_text(encoding='utf-8'), 'preset':'road', 'view':'side'}
    assert request(studio, 'POST', '/api/import-bcad', payload)[0] == 403
    status, result = request(studio, 'POST', '/api/import-bcad', payload, initial['token'])
    assert status == 200
    assert result['document']['origin_format'] == 'bikecad_bcad'
    assert result['controls']['reach'] == 392.3
    assert result['import_report']['source_version'] == '15.0'
    assert result['import_report']['bcad_sha256'] == hashlib.sha256(fixture.read_bytes()).hexdigest()
    assert '<svg' in result['svg']
    _, unchanged = request(studio, 'GET', '/api/project')
    assert unchanged['document'] == initial['document']
    payload['bcad_text'] = '<!DOCTYPE properties SYSTEM "https://invalid.example/test"><properties/>'
    assert request(studio, 'POST', '/api/import-bcad', payload, initial['token'])[0] == 422


def test_project_archive_requires_token_and_valid_host(studio, monkeypatch, tmp_path):
    monkeypatch.setenv('BIKECRAFT_OUTPUT_DIR', str(tmp_path))
    _, project = request(studio, 'GET', '/api/project')
    token, document = project['token'], project['document']
    payloads = {'save': {'document': document}, 'list': {}, 'get': {'revision': '0' * 64}}
    for action, payload in payloads.items():
        route = '/api/archive/' + action
        assert request(studio, 'POST', route, payload)[0] == 403
        assert request(studio, 'POST', route, payload, 'wrong')[0] == 403
        assert request(studio, 'POST', route, payload, token, host='localhost')[0] == 403
        assert request(studio, 'GET', route, token=token)[0] == 404
    assert not (tmp_path / 'project-archive-v1.sqlite').exists()
    assert request(studio, 'POST', '/api/archive/get', payloads['get'], token)[0] == 404
    assert request(studio, 'POST', '/api/archive/list', {'path': '/'}, token)[0] == 422
    status, result = request(studio, 'POST', '/api/archive/save', payloads['save'], token)
    assert status == 200 and result['created'] is True
    revision = result['entry']['revision']
    assert request(studio, 'POST', '/api/archive/list', {}, token)[1]['entries'] == [result['entry']]
    status, reopened = request(studio, 'POST', '/api/archive/get', {'revision': revision}, token)
    assert status == 200 and reopened['document'] == document


def test_completed_job_mesh_is_lazy_pinned_and_failure_is_separate(monkeypatch, tmp_path):
    from bikecraft.build_jobs import JobNotFound
    import subprocess

    class Server:
        def __init__(self, address, handler): self.server_port = 8769; self.handler = handler
    native = tmp_path / 'frame.solidcraft'
    native.write_bytes(b'verified native')
    manifest = tmp_path / 'manifest.json'
    manifest.write_text('{}')
    before = {p.name: p.read_bytes() for p in tmp_path.iterdir()}
    state = {'job_id':'c'*32, 'status':'complete', 'attempt':1, 'manifest_sha256':'one',
             'input_sha256':'input', 'error':None, 'result':{'directory':str(tmp_path), 'body_count':1}}
    calls = []
    class Jobs:
        def status(self, job_id): return state
        def artifact(self, job_id, kind, attempt=None, manifest_sha256=None):
            calls.append((job_id, kind, attempt, manifest_sha256))
            if attempt != state['attempt'] or manifest_sha256 != state['manifest_sha256']:
                raise JobNotFound('stale')
            assert kind == 'native'
            return native
    def export(command, **kwargs):
        assert command[:3] == ['/safe/solidcraft-cli', 'run', '--in']
        assert command[3] == str(native) and command[-1] == '--quiet'
        Path(command[command.index('--out') + 1]).write_bytes(b'mtllib preview.mtl\no frame\nv 0 0 0\n')
    monkeypatch.setattr('bikecraft.studio.BuildJobs', Jobs)
    monkeypatch.setattr('bikecraft.studio.ThreadingHTTPServer', Server)
    monkeypatch.setenv('BIKECRAFT_SOLIDCRAFT_CLI', '/safe/solidcraft-cli')
    server = make_server(from_geometry(FrameSpec()), 0)
    _, initial = request(server, 'GET', '/api/project')
    monkeypatch.setattr('bikecraft.studio.subprocess.run', export)
    _, job = request(server, 'GET', f"/api/build/status?id={state['job_id']}", token=initial['token'])
    link = job['download']['mesh']
    assert not calls
    code, headers, data = request(server, 'GET', link, raw_response=True)
    assert code == 200 and b'Content-Type: text/plain; charset=utf-8' in headers
    assert data == b'o frame\nv 0 0 0\n' and len(calls) == 2
    assert {p.name: p.read_bytes() for p in tmp_path.iterdir()} == before
    state['attempt'] = 2
    assert request(server, 'GET', link)[0] == 404
    state['attempt'] = 1
    def timeout(*args, **kwargs): raise subprocess.TimeoutExpired(args[0], 30)
    monkeypatch.setattr('bikecraft.studio.subprocess.run', timeout)
    code, error = request(server, 'GET', link)
    assert code == 503 and error['code'] == 'mesh_unavailable'
    assert state['status'] == 'complete'


def test_mesh_export_rejects_oversized_or_missing_output(monkeypatch, tmp_path):
    from bikecraft.studio import MeshUnavailable, export_preview_mesh
    monkeypatch.setenv('BIKECRAFT_SOLIDCRAFT_CLI', '/safe/solidcraft-cli')
    monkeypatch.setattr('bikecraft.studio.MAX_MESH_BYTES', 4)
    def too_large(command, **kwargs):
        Path(command[command.index('--out') + 1]).write_bytes(b'12345')
    monkeypatch.setattr('bikecraft.studio.subprocess.run', too_large)
    with pytest.raises(MeshUnavailable): export_preview_mesh(tmp_path/'frame.solidcraft')
    monkeypatch.setattr('bikecraft.studio.subprocess.run', lambda *a, **kw: None)
    with pytest.raises(MeshUnavailable): export_preview_mesh(tmp_path/'frame.solidcraft')


def test_tandem_document_endpoint_validates_atomically_and_requires_session(studio):
    _, initial = request(studio, 'GET', '/api/project')
    token = initial['token']
    study = json.loads(Path('examples/tandem-study-document.json').read_text())
    assert request(studio, 'POST', '/api/tandem-document', {'study':study})[0] == 403
    status, loaded = request(studio, 'POST', '/api/tandem-document', {'study':study}, token)
    assert status == 200 and loaded['study'] == with_study_seat_inset(study)
    status, made = request(studio, 'POST', '/api/tandem-document',
                           {'document':study['document'],'configuration':study['configuration']}, token)
    assert status == 200 and made['study'] == with_study_seat_inset(study)
    invalid = json.loads(json.dumps(study)); invalid['configuration'].pop('boom_x_mm')
    assert request(studio, 'POST', '/api/tandem-document', {'study':invalid}, token)[0] == 422
    assert request(studio, 'POST', '/api/tandem-document', {'study':study,'extra':True}, token)[0] == 422
    assert request(studio, 'GET', '/api/project')[1]['document'] == initial['document']


def test_bakfiets_document_endpoint_validates_pose_and_requires_session(studio):
    _, initial = request(studio, 'GET', '/api/project')
    token = initial['token']
    study = json.loads(Path('examples/bakfiets-study-document.json').read_text())
    assert request(studio, 'POST', '/api/bakfiets-document', {'study':study})[0] == 403
    status, loaded = request(studio, 'POST', '/api/bakfiets-document', {'study':study}, token)
    assert status == 200 and loaded['study'] == with_study_seat_inset(study)
    status, made = request(studio, 'POST', '/api/bakfiets-document',
        {'document':study['document'],'configuration':study['configuration'],'handlebar_deg':32}, token)
    assert status == 200 and made['study'] == with_study_seat_inset(study)
    invalid = json.loads(json.dumps(study)); invalid.pop('handlebar_deg')
    assert request(studio, 'POST', '/api/bakfiets-document', {'study':invalid}, token)[0] == 422
    assert request(studio, 'POST', '/api/bakfiets-document', {'study':study,'extra':True}, token)[0] == 422
    assert request(studio, 'GET', '/api/project')[1]['document'] == initial['document']


def test_beam_endpoints_guard_session_and_verify_artifacts(studio,tmp_path,monkeypatch):
    import hashlib
    _, initial=request(studio,'GET','/api/project');token=initial['token']
    study=json.loads(Path('examples/explicit-beam-study.json').read_text())
    assert request(studio,'POST','/api/beam-document',{'study':study})[0]==403
    status,loaded=request(studio,'POST','/api/beam-document',{'study':study},token)
    assert status==200 and loaded['study']==with_study_seat_inset(study) and len(loaded['beam']['modeled_bodies'])==8
    invalid=json.loads(json.dumps(study));invalid['reference_assembly']['seating']['independent_fit_datum']=None
    assert request(studio,'POST','/api/beam-document',{'study':invalid},token)[0]==422
    assert request(studio,'POST','/api/beam-document',{'study':study,'extra':True},token)[0]==422
    assert request(studio,'POST','/api/beam-build',{'study':study,'core':initial['core']})[0]==403
    assert request(studio,'POST','/api/beam-build',{'study':study,'core':{}},token)==(409, {'code':'core_mismatch','error':'Versione incompatibile. Ricarica l’editor.'})
    files={'frame.solidcraft':b'native-model','frame.step':b'step-model'}
    for name,data in files.items(): (tmp_path/name).write_bytes(data)
    manifest={'artifacts':{name:{'sha256':hashlib.sha256(data).hexdigest(),'bytes':len(data)} for name,data in files.items()}}
    document_bytes=(json.dumps(with_study_seat_inset(study),indent=2)+'\n').encode()
    (tmp_path/'document.json').write_bytes(document_bytes)
    manifest['document_sha256']=hashlib.sha256(document_bytes).hexdigest()
    (tmp_path/'manifest.json').write_text(json.dumps(manifest))
    async def fake_build(payload):
        assert payload==study
        return {'directory':str(tmp_path),'native':str(tmp_path/'frame.solidcraft'),'step':str(tmp_path/'frame.step'),'body_count':8}
    monkeypatch.setattr('bikecraft.beam_study.build_beam',fake_build)
    code,result=request(studio,'POST','/api/beam-build',{'study':study,'core':initial['core']},token)
    assert code==200 and result['body_count']==8 and set(result['download'])=={'native','step'}
    native=result['download']['native']
    assert request(studio,'GET',native,raw_response=True)[2]==b'native-model'
    (tmp_path/'document.json').write_bytes(b'{}')
    assert request(studio,'GET',result['download']['step'])[0]==404
    (tmp_path/'document.json').write_bytes(document_bytes)
    (tmp_path/'frame.solidcraft').write_bytes(b'tampered')
    assert request(studio,'GET',native)[0]==404
    (tmp_path/'frame.solidcraft').write_bytes(files['frame.solidcraft'])
    wrong=json.loads(document_bytes);wrong['reference_assembly']['frame']['geometry']['reach']+=1
    changed=json.dumps(wrong).encode();(tmp_path/'document.json').write_bytes(changed)
    manifest['document_sha256']=hashlib.sha256(changed).hexdigest()
    (tmp_path/'manifest.json').write_text(json.dumps(manifest))
    assert request(studio,'POST','/api/beam-build',{'study':study,'core':initial['core']},token)[0]==422
    assert request(studio,'GET','/api/project')[1]['document']==initial['document']


def test_beam_rear_support_endpoint_and_previous_profile(studio):
    _, initial=request(studio,'GET','/api/project');token=initial['token']
    physical=json.loads(Path('examples/beam-rear-support-study.json').read_text())
    abstract=json.loads(Path('examples/explicit-beam-study.json').read_text())
    code,new=request(studio,'POST','/api/beam-document',{'study':physical},token)
    assert code==200 and new['study']==with_study_seat_inset(physical) and len(new['beam']['modeled_bodies'])==11
    assert len(new['beam']['rear_support']['connections'])==4
    code,old=request(studio,'POST','/api/beam-document',{'study':abstract},token)
    assert code==200 and old['study']==with_study_seat_inset(abstract) and len(old['beam']['modeled_bodies'])==8
    assert 'rear_support' not in old['beam']
    invalid=json.loads(json.dumps(physical));invalid['rear_support']['axle_diameter_mm']=12
    assert request(studio,'POST','/api/beam-document',{'study':invalid},token)[0]==422
    assert request(studio,'GET','/api/project')[1]['document']==initial['document']


def test_freecad_studio_checks_token_version_identity_and_download(studio, tmp_path, monkeypatch):
    import bikecraft.freecad_export as exporter
    import bikecraft.studio as module
    from bikecraft.freecad_runtime import FreeCADUnavailableError, FreeCADExecutionError
    root = tmp_path/'freecad-studio'
    monkeypatch.setattr(module, 'output_root', lambda: tmp_path)
    _, initial = request(studio, 'GET', '/api/project')
    token, document, core = initial['token'], initial['document'], initial['core']
    generated = []
    def build(snapshot, base):
        assert base == root
        folder = base / f'freecad-{len(generated)}'
        folder.mkdir(parents=True)
        file = folder/'model.FCStd'
        file.write_bytes(b'valid fake FreeCAD archive')
        generated.append(file)
        return {'path':str(file), 'sha256':hashlib.sha256(file.read_bytes()).hexdigest(),
                'document_sha256':hashlib.sha256(json.dumps(snapshot,sort_keys=True,separators=(',', ':'),allow_nan=False).encode()).hexdigest(),
                'profile':'frame','freecad_version':'1.1.4'}
    monkeypatch.setattr(exporter, 'build_new_freecad', build)
    payload = {'document':document,'core':core}
    assert request(studio,'POST','/api/freecad-build',payload)[0] == 403
    assert request(studio,'POST','/api/freecad-build',{**payload,'core':{}},token)[0] == 409
    assert generated == []
    code, first = request(studio,'POST','/api/freecad-build',payload,token)
    assert code == 200 and first['profile'] == 'frame'
    assert first['download'].startswith('/download/') and first['download'].endswith('/freecad')
    code, headers, data = request(studio,'GET',first['download'],raw_response=True)
    assert code == 200 and data == b'valid fake FreeCAD archive' and b'attachment;' in headers
    code, second = request(studio,'POST','/api/freecad-build',payload,token)
    assert code == 200 and second['download'] != first['download'] and generated[0] != generated[1]
    generated[0].write_bytes(b'altered')
    assert request(studio,'GET',first['download'])[0] == 404
    assert request(studio,'GET',second['download'],raw_response=True)[0] == 200
    def unavailable(*args): raise FreeCADUnavailableError('not installed')
    monkeypatch.setattr(exporter,'build_new_freecad',unavailable)
    code, failure = request(studio,'POST','/api/freecad-build',payload,token)
    assert code == 503 and failure['code'] == 'freecad_unavailable'
    def failed(*args): raise FreeCADExecutionError(__import__('subprocess').CompletedProcess([], 1, '', 'private stderr'))
    monkeypatch.setattr(exporter,'build_new_freecad',failed)
    code, failure = request(studio,'POST','/api/freecad-build',payload,token)
    assert code == 503 and failure['code'] == 'freecad_failed' and 'private stderr' not in json.dumps(failure)
    assert request(studio,'GET','/api/project')[1]['document'] == document


def test_freecad_studio_rejects_bad_artifact_and_input_identity(studio, tmp_path, monkeypatch):
    import bikecraft.freecad_export as exporter
    import bikecraft.studio as module
    monkeypatch.setattr(module,'output_root',lambda:tmp_path)
    _, initial = request(studio,'GET','/api/project')
    file = tmp_path/'freecad-studio'/'freecad-test'/'model.FCStd'
    file.parent.mkdir(parents=True)
    file.write_bytes(b'artifact')
    result = {'path':str(file),'sha256':hashlib.sha256(file.read_bytes()).hexdigest(),
              'document_sha256':'0'*64,'profile':'frame','freecad_version':'1.1.4'}
    monkeypatch.setattr(exporter,'build_new_freecad',lambda *args:result)
    payload = {'document':initial['document'],'core':initial['core']}
    assert request(studio,'POST','/api/freecad-build',payload,initial['token'])[0] == 422
    result['document_sha256'] = hashlib.sha256(json.dumps(initial['document'],sort_keys=True,separators=(',', ':'),allow_nan=False).encode()).hexdigest()
    result['sha256'] = 'f'*64
    assert request(studio,'POST','/api/freecad-build',payload,initial['token'])[0] == 422
    result['sha256'] = hashlib.sha256(file.read_bytes()).hexdigest()
    result['freecad_version'] = 'invalid'
    assert request(studio,'POST','/api/freecad-build',payload,initial['token'])[0] == 422
    result['freecad_version'] = '1.1.4'
    outside = tmp_path/'outside'; outside.mkdir()
    (outside/'model.FCStd').write_bytes(b'artifact')
    alias = tmp_path/'freecad-studio'/'freecad-alias'; alias.symlink_to(outside, target_is_directory=True)
    result['path'] = str(alias/'model.FCStd')
    assert request(studio,'POST','/api/freecad-build',payload,initial['token'])[0] == 422


@pytest.mark.parametrize(('fixture', 'profile'), [
    ('bakfiets-study-document.json', 'nominal-long-john-v1'),
    ('bakfiets-bucket-study-document.json', 'nominal-long-john-bucket-v1'),
    ('beam-seatless-export-study.json', 'explicit-beam-graph-v1'),
    ('beam-plate-path-study.json', 'explicit-beam-graph-rear-v1'),
    ('tandem-study-document.json', 'nominal-planar-tandem-v1'),
])
def test_freecad_studio_checks_saved_study_artifact(studio, tmp_path, monkeypatch, fixture, profile):
    import bikecraft.freecad_export as exporter
    import bikecraft.studio as module

    monkeypatch.setattr(module, 'output_root', lambda: tmp_path)
    _, initial = request(studio, 'GET', '/api/project')
    study = json.loads((Path('examples') / fixture).read_text())
    payload = {'document': study, 'core': initial['core']}
    output = tmp_path / 'freecad-studio' / 'freecad-test' / 'model.FCStd'
    output.parent.mkdir(parents=True)
    output.write_bytes(b'local fixture')
    result = {
        'path': str(output), 'sha256': hashlib.sha256(output.read_bytes()).hexdigest(),
        'document_sha256': hashlib.sha256(json.dumps(study, sort_keys=True, separators=(',', ':'),
                                                      allow_nan=False).encode()).hexdigest(),
        'profile': profile, 'freecad_version': '1.1.4',
    }
    def export(document, destination):
        assert document == study
        assert destination == output.parent.parent
        return result
    monkeypatch.setattr(exporter, 'build_new_freecad', export)
    status, response = request(studio, 'POST', '/api/freecad-build', payload, initial['token'])
    assert status == 200 and response['profile'] == profile
    status, _, data = request(studio, 'GET', response['download'], raw_response=True)
    assert status == 200 and data == b'local fixture'
    result['profile'] = 'frame'
    assert request(studio, 'POST', '/api/freecad-build', payload, initial['token'])[0] == 422
    assert request(studio, 'GET', '/api/project')[1]['document'] == initial['document']


def test_freecad_bucket_copy_and_profile_label_cover_all_studio_locales():
    assets = Path(__file__).parents[1] / 'src/bikecraft/studio_assets'
    files = ('messages.js', 'messages-de.js', 'messages-es.js', 'messages-fr.js', 'messages-pt.js')
    for name in files:
        text = (assets / name).read_text()
        assert '"freecad.profile.nominal-long-john-bucket-v1"' in text
        assert '"freecad.study.bakfiets"' in text
    italian = (assets / 'messages.js').read_text()
    assert 'telaio senza cassone' not in italian and 'frame without a cargo box' not in italian
    for name, stale in (('messages-de.js', 'Rahmen ohne Lastenkiste'),
                        ('messages-es.js', 'cuadro sin caja'),
                        ('messages-fr.js', 'cadre sans caisse'),
                        ('messages-pt.js', 'quadro sem caixa')):
        assert stale not in (assets / name).read_text()


def test_freecad_studio_step_download_and_format_boundaries(studio, tmp_path, monkeypatch):
    import bikecraft.freecad_export as exporter
    import bikecraft.studio as module

    monkeypatch.setattr(module, 'output_root', lambda: tmp_path)
    _, initial = request(studio, 'GET', '/api/project')
    document = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
    payload = {'document': document, 'core': initial['core']}
    token = initial['token']
    assert request(studio, 'POST', '/api/freecad-build', {**payload, 'format': 'stl'}, token)[0] == 422
    outputs = {}
    for format_, folder, filename, data in (
        ('fcstd', 'freecad-native-test', 'model.FCStd', b'PK native witness'),
        ('step', 'freecad-step-test', 'model.step', b'ISO-10303-21;'),
    ):
        path = tmp_path / 'freecad-studio' / folder / filename
        path.parent.mkdir(parents=True)
        path.write_bytes(data)
        outputs[format_] = {
            'path': str(path), 'sha256': hashlib.sha256(data).hexdigest(), 'profile': 'frame',
            'freecad_version': '1.1.4',
            'document_sha256': hashlib.sha256(json.dumps(document, sort_keys=True,
                                                        separators=(',', ':')).encode()).hexdigest(),
        }
    monkeypatch.setattr(exporter, 'build_new_freecad', lambda *_: outputs['fcstd'])
    monkeypatch.setattr(exporter, 'build_new_freecad_step', lambda *_: outputs['step'])
    code, native = request(studio, 'POST', '/api/freecad-build', payload, token)
    assert code == 200
    code, step = request(studio, 'POST', '/api/freecad-build', {**payload, 'format': 'step'}, token)
    assert code == 200
    assert native['download'] != step['download']
    for artifact, format_ in ((native, 'fcstd'), (step, 'step')):
        code, headers, data = request(studio, 'GET', artifact['download'], raw_response=True)
        path = Path(outputs[format_]['path'])
        assert code == 200 and data == path.read_bytes()
        assert f'filename="{path.name}"'.encode() in headers
        assert hashlib.sha256(data).hexdigest() == artifact['sha256']
    monkeypatch.setattr(exporter, 'build_new_freecad_step', lambda *_: outputs['fcstd'])
    assert request(studio, 'POST', '/api/freecad-build', {**payload, 'format': 'step'}, token)[0] == 422
    Path(outputs['step']['path']).write_bytes(b'tampered')
    assert request(studio, 'GET', step['download'])[0] == 404
    assert request(studio, 'GET', '/api/project')[1]['document'] == initial['document']


def test_freecad_studio_prunes_old_direct_exports(studio, tmp_path, monkeypatch):
    import bikecraft.freecad_export as exporter
    import bikecraft.studio as module

    monkeypatch.setattr(module, 'output_root', lambda: tmp_path)
    _, initial = request(studio, 'GET', '/api/project')
    payload = {'document': initial['document'], 'core': initial['core']}
    token = initial['token']
    generated = []

    def build(snapshot, base):
        folder = base / f'freecad-{len(generated)}'
        folder.mkdir(parents=True)
        file = folder / 'model.FCStd'
        file.write_bytes(b'PK archive ' + str(len(generated)).encode())
        generated.append(file)
        return {'path': str(file), 'sha256': hashlib.sha256(file.read_bytes()).hexdigest(),
                'document_sha256': hashlib.sha256(json.dumps(snapshot, sort_keys=True, separators=(',', ':'),
                                                              allow_nan=False).encode()).hexdigest(),
                'profile': 'frame', 'freecad_version': '1.1.4'}

    monkeypatch.setattr(exporter, 'build_new_freecad', build)
    code, old = request(studio, 'POST', '/api/freecad-build', payload, token)
    assert code == 200, old
    ancient = time.time() - 40 * 86400
    os.utime(generated[0].parent, (ancient, ancient))
    # An explicit CLI output outside the Studio directory is not pruned.
    saved = tmp_path / 'freecad-saved'
    saved.mkdir()
    (saved / 'model.FCStd').write_bytes(b'CLI output')
    code, recent = request(studio, 'POST', '/api/freecad-build', payload, token)
    assert code == 200, recent
    assert not generated[0].parent.exists()
    assert request(studio, 'GET', old['download'])[0] == 404
    assert generated[-1].parent.exists()
    assert request(studio, 'GET', recent['download'], raw_response=True)[0] == 200
    assert saved.is_dir() and (saved / 'model.FCStd').read_bytes() == b'CLI output'


@pytest.mark.skipif(__import__('os').environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1', reason='Requires local FreeCAD runtime')
@pytest.mark.parametrize(('fixture', 'profile'), [
    ('tests/fixtures/core_contract/v1/road.json', 'frame'),
    ('tests/fixtures/core_contract/v1/assembly_flat.json', 'frame_wheels_and_front_end'),
    ('examples/bakfiets-study-document.json', 'nominal-long-john-v1'),
    ('examples/bakfiets-bucket-study-document.json', 'nominal-long-john-bucket-v1'),
    ('examples/beam-seatless-export-study.json', 'explicit-beam-graph-v1'),
    ('examples/beam-plate-path-study.json', 'explicit-beam-graph-rear-v1'),
    ('examples/tandem-study-document.json', 'nominal-planar-tandem-v1'),
])
@pytest.mark.parametrize('export_format', ['fcstd', 'step'])
def test_real_freecad_studio_download(studio, tmp_path, monkeypatch, fixture, profile, export_format):
    import bikecraft.studio as module
    monkeypatch.setattr(module,'output_root',lambda:tmp_path)
    _, initial = request(studio,'GET','/api/project')
    document = json.loads(Path(fixture).read_text())
    payload = {'document': document, 'core': initial['core']}
    if export_format == 'step':
        payload['format'] = 'step'
    status, result = request(studio, 'POST', '/api/freecad-build', payload, initial['token'])
    assert status == 200, result
    assert result['profile'] == profile
    status, headers, data = request(studio, 'GET', result['download'], raw_response=True)
    assert status == 200 and hashlib.sha256(data).hexdigest() == result['sha256']
    if export_format == 'step':
        assert data.startswith(b'ISO-10303-21;') and b'SI_UNIT(.MILLI.,.METRE.)' in data
        assert b'filename="model.step"' in headers
    else:
        assert data.startswith(b'PK') and b'filename="model.FCStd"' in headers
    assert request(studio,'GET','/api/project')[1]['document'] == initial['document']


def test_wizard_route_requires_session_and_keeps_open_project(studio):
    _, initial=request(studio,'GET','/api/project'); token=initial['token']
    assert request(studio,'POST','/api/project-wizard',{'action':'start'})[0]==403
    status, start=request(studio,'POST','/api/project-wizard',{'action':'start'},token)
    assert status==200 and start['draft']['step']=='preset'
    status, updated=request(studio,'POST','/api/project-wizard',{'action':'update','draft':start['draft'],
        'answers':{'preset':'gravel','name':'Test'},'move':'next'},token)
    assert status==200 and updated['draft']['step']=='wheels'
    status, invalid=request(studio,'POST','/api/project-wizard',{'action':'resume','draft':{'wizard_version':2}},token)
    assert status==422 and 'error' in invalid
    assert request(studio,'POST','/api/project-wizard',{'action':'start','unexpected':True},token)[0]==422
    _, after=request(studio,'GET','/api/project')
    assert after['document']==initial['document']


@pytest.mark.asyncio
async def test_wizard_draft_interchange_http_and_mcp(studio):
    import os,sys
    from mcp import ClientSession,StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result
    _,initial=request(studio,'GET','/api/project');token=initial['token']
    _,started=request(studio,'POST','/api/project-wizard',{'action':'start'},token)
    _,from_http=request(studio,'POST','/api/project-wizard',{'action':'update','draft':started['draft'],
        'answers':{'preset':'gravel','name':'Interchange'},'move':'next'},token)
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        resumed=await session.call_tool('project_wizard',{'action':'resume','draft':from_http['draft']})
        assert not resumed.isError and decode_result(resumed)==from_http
        moved=await session.call_tool('project_wizard',{'action':'update','draft':from_http['draft'],
            'answers':{'wheel_format':'650b'},'move':'next'})
        assert not moved.isError
        from_mcp=decode_result(moved)
    status,reopened=request(studio,'POST','/api/project-wizard',{'action':'resume','draft':from_mcp['draft']},token)
    assert status==200 and reopened==from_mcp and reopened['summary']['front_bsd_mm']==584
