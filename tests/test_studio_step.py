"""Studio direct STEP route (/api/step-build) and the Genera 3D / study STEP UI wiring.

No FreeCAD or SolidCraft process is started: the route uses the
optional OCP backend and the local native core only.
"""
import hashlib
import importlib.util
import json
from pathlib import Path
import re

import pytest

from bikecraft import native_runtime, step_ocp
from test_studio import request, studio  # noqa: F401  (pytest fixture)

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / 'src/bikecraft/studio_assets'
LOCALES = ('messages.js', 'messages-de.js', 'messages-es.js', 'messages-fr.js', 'messages-pt.js')
HAS_OCP = importlib.util.find_spec('OCP') is not None
requires_ocp = pytest.mark.skipif(not HAS_OCP, reason='Requires the optional OCP dependency')
requires_native = pytest.mark.skipif(not native_runtime.binary_path().is_file(),
                                     reason='Requires a local native core build')


def tubular_frame():
    return json.loads((ROOT / 'tests/fixtures/core_contract/v1/road.json').read_text())


def canonical_sha(document):
    return hashlib.sha256(json.dumps(document, sort_keys=True, separators=(',', ':'),
                                     allow_nan=False).encode()).hexdigest()


@pytest.fixture
def output(tmp_path, monkeypatch):
    import bikecraft.studio as module

    monkeypatch.setattr(module, 'output_root', lambda: tmp_path)
    return tmp_path / 'step-studio'


@requires_native
def test_step_route_checks_token_and_core_before_any_work(studio, output, monkeypatch):
    calls = []
    monkeypatch.setattr(step_ocp, 'build_new_step', lambda *args: calls.append(args))
    _, initial = request(studio, 'GET', '/api/project')
    payload = {'document': tubular_frame(), 'core': initial['core']}
    assert request(studio, 'POST', '/api/step-build', payload)[0] == 403
    code, mismatch = request(studio, 'POST', '/api/step-build', {**payload, 'core': {}}, initial['token'])
    assert code == 409 and mismatch['code'] == 'core_mismatch'
    stale = {**initial['core'], 'contract_version': initial['core']['contract_version'] + 1}
    assert request(studio, 'POST', '/api/step-build', {**payload, 'core': stale}, initial['token'])[0] == 409
    assert request(studio, 'POST', '/api/step-build', {**payload, 'format': 'step'}, initial['token'])[0] == 422
    assert calls == [] and not output.exists()


@requires_native
def test_step_route_reports_missing_optional_dependency(studio, output, monkeypatch):
    def unavailable():
        raise step_ocp.StepBackendUnavailable('simulated missing OCP')

    monkeypatch.setattr(step_ocp, '_load_ocp', unavailable)
    _, initial = request(studio, 'GET', '/api/project')
    code, reply = request(studio, 'POST', '/api/step-build',
                          {'document': tubular_frame(), 'core': initial['core']}, initial['token'])
    assert code == 503 and reply['code'] == 'step_unavailable'
    assert reply['install'] == 'pip install "bikecraft[step-ocp]"'
    assert 'bikecraft[step-ocp]' in reply['error']
    assert 'FreeCAD' not in json.dumps(reply)
    # No hidden fallback and no leftover folder.
    assert list(output.iterdir()) == []


@requires_native
def test_step_route_logs_verification_details_locally(studio, monkeypatch, caplog):
    _, initial = request(studio, 'GET', '/api/project')
    detail = 'internal STEP verifier path'

    def fail(*args):
        raise step_ocp.StepOcpError(detail)

    monkeypatch.setattr(step_ocp, 'build_new_step', fail)
    code, reply = request(studio, 'POST', '/api/step-build',
                          {'document': tubular_frame(), 'core': initial['core']}, initial['token'])
    assert code == 500 and reply['code'] == 'step_failed'
    assert detail not in reply['error']
    assert detail in caplog.text and 'Traceback' in caplog.text


@requires_native
@requires_ocp
@pytest.mark.parametrize('fields', [('seat_slot',), ('gussets',), ('seat_slot', 'gussets')])
def test_step_route_refuses_wave3_features_it_cannot_export(studio, output, fields):
    features = {
        'seat_slot': {'length_mm': 30, 'width_mm': 2, 'relief_diameter_mm': 5},
        'gussets': [{'id': 'head', 'joint': 'top_head', 'length_mm': 60,
                     'height_mm': 40, 'thickness_mm': 1.5}],
    }
    document = tubular_frame()
    document['geometry'].update({field: features[field] for field in fields})
    solved = native_runtime.run('frame.solve', {'document': document})
    assert all(solved[field]['primitives'] for field in fields)
    _, initial = request(studio, 'GET', '/api/project')
    code, reply = request(studio, 'POST', '/api/step-build',
                          {'document': document, 'core': initial['core']}, initial['token'])
    assert code == 422 and reply['code'] == 'step_unsupported'
    assert all(f'geometry.{field}' in reply['error'] for field in fields)
    assert not output.exists()


@requires_native
def test_step_route_refuses_unsupported_geometry_with_the_field_to_change(studio, output):
    _, initial = request(studio, 'GET', '/api/project')
    assert initial['document']['geometry']['chainstay_layout'] == 'legacy_yoke'
    code, reply = request(studio, 'POST', '/api/step-build',
                          {'document': initial['document'], 'core': initial['core']}, initial['token'])
    assert code == 422 and reply['code'] == 'step_unsupported'
    assert 'geometry.chainstay_layout' in reply['error'] and 'FreeCAD' not in reply['error']
    # Studio explains the yoke in its own words from the reason code.
    assert reply['reason'] == 'chainstay_yoke'
    assert not output.exists() or list(output.iterdir()) == []


def test_yoke_refusal_copy_names_studio_controls_in_six_languages():
    script = (ASSETS / 'studio.js').read_text()
    assert 'error.reason === "chainstay_yoke" ? ["step.chainstayYoke"' in script
    assert 'openInspector("panel-chain-stays");\n  revealControl(inputs.get("chainstay_layout"), true);' in script
    assert 'id="step-show-chainstays"' in (ASSETS / 'index.html').read_text()
    for locale in LOCALES:
        text = (ASSETS / locale).read_text()
        for key in ('step.chainstayYoke', 'step.showChainstays'):
            line = next(line for line in text.splitlines() if line.strip().startswith(f'"{key}"'))
            assert 'chainstay_layout' not in line and 'legacy_yoke' not in line and 'tubular"' not in line
            assert '{panel}' in line and '{field}' in line, (locale, key)


@requires_native
def test_step_route_rejects_an_artifact_with_wrong_identity(studio, output, monkeypatch, tmp_path):
    _, initial = request(studio, 'GET', '/api/project')
    document = tubular_frame()
    folder = output / 'step-ocp-test'
    folder.mkdir(parents=True)
    file = folder / 'model.step'
    file.write_bytes(b'ISO-10303-21; fake')
    result = {'path': str(file), 'sha256': hashlib.sha256(file.read_bytes()).hexdigest(),
              'document_sha256': canonical_sha(document), 'backend': 'ocp', 'profile': 'frame',
              'ocp_version': '8.0.1.1', 'solid_count': 9, 'validated_bodies': 9,
              'body_kinds': {'revolution': 9}, 'limitations': []}
    monkeypatch.setattr(step_ocp, 'build_new_step', lambda *args: dict(result))
    payload = {'document': document, 'core': initial['core']}
    code, good = request(studio, 'POST', '/api/step-build', payload, initial['token'])
    assert code == 200 and good['download'].endswith('/step-ocp')
    for key, value in (('sha256', 'f' * 64), ('document_sha256', '0' * 64), ('backend', 'freecad'),
                       ('solid_count', 0), ('solid_count', True), ('solid_count', 9.0),
                       ('validated_bodies', 8), ('profile', 'invented')):
        broken = {**result, key: value}
        monkeypatch.setattr(step_ocp, 'build_new_step', lambda *args, broken=broken: dict(broken))
        assert request(studio, 'POST', '/api/step-build', payload, initial['token'])[0] == 422, key
    outside = tmp_path / 'outside'
    outside.mkdir()
    (outside / 'model.step').write_bytes(file.read_bytes())
    alias = output / 'step-ocp-alias'
    alias.symlink_to(outside, target_is_directory=True)
    monkeypatch.setattr(step_ocp, 'build_new_step',
                        lambda *args: {**result, 'path': str(alias / 'model.step')})
    assert request(studio, 'POST', '/api/step-build', payload, initial['token'])[0] == 422


@requires_ocp
@requires_native
def test_step_route_builds_verified_step_and_serves_hash_checked_download(studio, output):
    _, initial = request(studio, 'GET', '/api/project')
    document = tubular_frame()
    payload = {'document': document, 'core': initial['core']}
    code, first = request(studio, 'POST', '/api/step-build', payload, initial['token'])
    assert code == 200, first
    assert first['backend'] == 'ocp' and first['profile'] == 'frame'
    assert first['solid_count'] == 9 and first['body_kinds']['bent_tube'] == 2
    assert first['document_sha256'] == canonical_sha(document)
    code, headers, data = request(studio, 'GET', first['download'], raw_response=True,
                                  extra_headers={'If-None-Match': '*'})
    assert code == 200 and b'filename="model.step"' in headers
    assert b'Cache-Control: no-store' in headers and b'ETag:' not in headers
    assert hashlib.sha256(data).hexdigest() == first['sha256']
    assert data.startswith(b'ISO-10303-21;')
    code, second = request(studio, 'POST', '/api/step-build', payload, initial['token'])
    assert code == 200 and second['download'] != first['download']
    folders = sorted(output.iterdir())
    assert len(folders) == 2 and all(folder.name.startswith('step-ocp-') for folder in folders)
    first_file = next(folder / 'model.step' for folder in folders
                      if hashlib.sha256((folder / 'model.step').read_bytes()).hexdigest() == first['sha256'])
    first_file.chmod(0o644)
    first_file.write_bytes(b'altered')
    assert request(studio, 'GET', first['download'])[0] == 404
    assert request(studio, 'GET', second['download'], raw_response=True)[0] == 200
    # The route never changes the editor's project.
    assert request(studio, 'GET', '/api/project')[1]['document'] == initial['document']


def test_generate_3d_dialog_uses_the_direct_step_route():
    script = (ASSETS / 'studio.js').read_text()
    html = (ASSETS / 'index.html').read_text()
    assert '"/api/step-build"' in script
    exporter = re.search(r'function exportRequest\(document, format\) \{(.*?)\n\}', script, re.S).group(1)
    assert 'format === "step"' in exporter and '/api/step-build' in exporter
    assert '/api/freecad-build' in exporter  # FCStd stays on FreeCAD.
    # Main dialog and study panels share the same exporter: no STEP via FreeCAD from the UI.
    assert script.count('exportRequest(') == 3
    assert 'api("/api/freecad-build"' not in script.replace(
        'api("/api/freecad-build", freecadRequest(document, format))', '')
    for code in ('step_unavailable', 'step_unsupported', 'step_busy', 'core_mismatch'):
        assert code in script
    assert 'path === "/api/step-build"' in script  # Long export timeout.
    step_help = re.search(r'data-l10n="build\.dialog\.step">([^<]+)</p>', html).group(1)
    assert 'Crea direttamente uno STEP' in step_help and 'OCP' in step_help
    assert 'FreeCAD' not in step_help and 'non è ancora disponibile' not in step_help


def test_step_copy_is_current_in_every_locale():
    stale = ('Un generatore STEP autonomo', 'standalone STEP generator', 'eigenständiger STEP-Generator',
             'generador STEP autónomo', 'générateur STEP autonome', 'gerador STEP autónomo')
    keys = ('build.dialog.step', 'step.pending', 'step.ready', 'step.stale', 'step.busy',
            'step.unavailable', 'step.unsupported', 'step.failed',
            'freecad.profile.seat-tube-less-frame-members-v1',
            'freecad.profile.seat-tube-less-frame-explicit-rear-v1')
    for name in LOCALES:
        text = (ASSETS / name).read_text()
        assert not any(phrase in text for phrase in stale), name
        for key in keys:
            assert f'"{key}"' in text, (name, key)
        assert text.count('bikecraft[step-ocp]') >= 1, name
        assert 'OCP' in re.search(r'"freecad\.study\.tandem": (.*)', text).group(1), name
    italian = (ASSETS / 'messages.js').read_text()
    ready = json.loads(re.search(r'"step\.ready": (\{.*\}),', italian).group(1))
    for value in ready.values():
        assert {'{scope}', '{solids}', '{version}', '{revision}'} <= set(re.findall(r'\{\w+\}', value))
