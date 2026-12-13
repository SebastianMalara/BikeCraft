"""Studio direct STEP route (/api/step-build) and the Genera 3D / study STEP UI wiring.

No FreeCAD or SolidCraft process is started: the route uses the
optional OCP backend and the local native core only.
"""
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import threading
import time

import pytest

from bikecraft import native_runtime, step_ocp
from test_studio import request, studio  # noqa: F401  (pytest fixture)

ROOT = Path(__file__).resolve().parents[1]
# bikecraft.studio keeps the newest 50 direct exports per directory.
DIRECT_EXPORTS_KEPT = 50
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


def direct_step_build(created):
    def build(snapshot, root, cope):
        folder = Path(root) / f'step-ocp-export-{len(created)}'
        folder.mkdir(parents=True)
        file = folder / 'model.step'
        file.write_bytes(b'ISO-10303-21; export ' + str(len(created)).encode())
        created.append(file)
        return {'path': str(file), 'sha256': hashlib.sha256(file.read_bytes()).hexdigest(),
                'document_sha256': canonical_sha(snapshot), 'backend': 'ocp', 'profile': 'frame',
                'ocp_version': '8.0.1.1', 'solid_count': 9, 'validated_bodies': 9,
                'body_kinds': {}, 'limitations': []}
    return build


@requires_native
def test_direct_step_exports_expire_by_age_and_count(studio, output, monkeypatch, tmp_path):
    _, initial = request(studio, 'GET', '/api/project')
    payload = {'document': tubular_frame(), 'core': initial['core']}
    created = []
    monkeypatch.setattr(step_ocp, 'build_new_step', direct_step_build(created))
    code, old = request(studio, 'POST', '/api/step-build', payload, initial['token'])
    assert code == 200, old
    ancient = time.time() - 40 * 86400
    os.utime(created[0].parent, (ancient, ancient))
    # A CLI output saved next to the Studio directory is not a Studio download.
    saved = tmp_path / 'step-ocp-saved'
    saved.mkdir()
    (saved / 'model.step').write_bytes(b'CLI output')
    fillers = []
    for index in range(DIRECT_EXPORTS_KEPT + 5):
        folder = output / f'step-ocp-filler-{index:02d}'
        folder.mkdir()
        (folder / 'model.step').write_bytes(b'filler')
        stamp = time.time() - 3600 + index
        os.utime(folder, (stamp, stamp))
        fillers.append(folder)
    code, recent = request(studio, 'POST', '/api/step-build', payload, initial['token'])
    assert code == 200, recent
    assert not created[0].parent.exists()
    assert request(studio, 'GET', old['download'])[0] == 404
    # The age limit deletes the old export; the count limit keeps the newest.
    assert all(folder.exists() for folder in fillers[5:])
    assert all(not folder.exists() for folder in fillers[:5])
    assert saved.is_dir() and (saved / 'model.step').read_bytes() == b'CLI output'
    assert created[-1].parent.exists()
    assert request(studio, 'GET', recent['download'], raw_response=True)[0] == 200
    assert len(list(output.iterdir())) == DIRECT_EXPORTS_KEPT + 1


@requires_native
def test_direct_step_cleanup_leaves_symlinked_directory_alone(studio, output, monkeypatch, tmp_path):
    saved = tmp_path / 'saved'
    old = saved / 'step-ocp-project'
    old.mkdir(parents=True)
    file = old / 'model.step'
    file.write_bytes(b'CLI output')
    stamp = time.time() - 40 * 86400
    os.utime(old, (stamp, stamp))
    output.symlink_to(saved, target_is_directory=True)
    monkeypatch.setattr(step_ocp, 'build_new_step', direct_step_build([]))
    _, initial = request(studio, 'GET', '/api/project')
    code, reply = request(studio, 'POST', '/api/step-build',
                          {'document': tubular_frame(), 'core': initial['core']}, initial['token'])
    assert code == 200, reply
    assert file.read_bytes() == b'CLI output'


@requires_native
def test_direct_step_download_racing_cleanup_serves_the_opened_file(studio, output, monkeypatch):
    _, initial = request(studio, 'GET', '/api/project')
    payload = {'document': tubular_frame(), 'core': initial['core']}
    created = []
    monkeypatch.setattr(step_ocp, 'build_new_step', direct_step_build(created))
    code, first = request(studio, 'POST', '/api/step-build', payload, initial['token'])
    assert code == 200, first
    bytes_served = created[0].read_bytes()
    ancient = time.time() - 40 * 86400
    os.utime(created[0].parent, (ancient, ancient))
    opened, proceed = threading.Event(), threading.Event()
    real_open = Path.open

    def hold_open(self, *args, **kwargs):
        stream = real_open(self, *args, **kwargs)
        if self == created[0]:
            opened.set()
            assert proceed.wait(10)
        return stream

    monkeypatch.setattr(Path, 'open', hold_open)
    response = {}
    thread = threading.Thread(target=lambda: response.update(
        answer=request(studio, 'GET', first['download'], raw_response=True)))
    thread.start()
    assert opened.wait(10)
    try:
        code, second = request(studio, 'POST', '/api/step-build', payload, initial['token'])
        assert code == 200, second
        assert not created[0].parent.exists()  # cleanup ran while the download held the file open
    finally:
        proceed.set()
        thread.join(10)
    assert not thread.is_alive()
    code, headers, data = response['answer']
    assert code == 200 and data == bytes_served
    assert request(studio, 'GET', first['download'])[0] == 404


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


@requires_ocp
@requires_native
def test_partial_download_discloses_the_built_omissions(studio, output):
    _, initial = request(studio, 'GET', '/api/project')
    document = tubular_frame()
    document['geometry']['seat_sleeve'] = dict(length_mm=60, wall_mm=1.5, setback_mm=8, radial_gap_mm=.2)
    code, reply = request(studio, 'POST', '/api/step-build',
                          {'document': document, 'core': initial['core']}, initial['token'])
    assert code == 200 and reply['omitted'] == ['seat_sleeve']
    code, _, data = request(studio, 'GET', reply['download'], raw_response=True)
    assert code == 200 and b'Partial model. Omitted: seat_sleeve' in data
    assert hashlib.sha256(data).hexdigest() == reply['sha256']


@requires_native
@requires_ocp
def test_step_route_copes_only_when_requested(studio, output):
    _, initial = request(studio, 'GET', '/api/project')
    document = json.loads((ROOT / 'examples/albarda-custom-m.json').read_text())
    payload = {'document': document, 'core': initial['core']}

    def export(**options):
        return request(studio, 'POST', '/api/step-build', {**payload, **options}, initial['token'])

    for invalid in [None, 1, 'false']:
        assert export(cope_tube_ends=invalid)[0] == 422
    code, reply = export(cope_tube_ends=True)
    assert code == 200, reply
    assert reply['body_kinds']['fitted_tube'] == 2
    assert b'model-coped.step' in request(studio, 'GET', reply['download'], raw_response=True)[1]
    assert 'fitted_tube' not in export()[1]['body_kinds']

    # The native plan cannot cope a non-round section. Never substitute plain stock.
    document['geometry']['tube_overrides'] = {'down_tube': {
        'source': 'Oval', 'stock_length_mm': 900,
        'stations': [dict(kind='oval', s_mm=s, width_mm=40, height_mm=35, wall_mm=1) for s in (0, 900)]}}
    code, reply = export(cope_tube_ends=True)
    assert code == 422 and 'cope' in reply['error'] and 'download' not in reply, reply


@requires_native
@requires_ocp
def test_step_download_drills_both_stays_at_port_centres(output):
    from urllib.request import Request, urlopen

    from OCP.BRepClass3d import BRepClass3d_SolidClassifier
    from OCP.TopAbs import TopAbs_IN, TopAbs_OUT
    from bikecraft.studio import make_server

    doc = json.loads((ROOT / 'tests/fixtures/cad_features/feature-frame.json').read_text())
    doc['frame'] = json.loads((ROOT / 'tests/fixtures/core_contract/v1/rear_miters.json').read_text())
    doc['accessories'] = []
    stays = doc['frame']['geometry']['rear_triangle']['stays']
    stays['chain_left']['bends'] = [dict(fraction=.5, offset_y_mm=15, radius_mm=150)]
    stays['chain_drive']['section'] = dict(stations=[dict(from_tip_mm=0, side_mm=18, plan_mm=14),
                                                   dict(from_tip_mm=450, side_mm=24, plan_mm=18)])
    doc['cables'] = dict(routes=[], guides=[
        dict(id=host.replace('_', '-'), kind='port', tube=host, length_mm=length, width_mm=4,
             channels=1, stand_off_mm=0, tool=dict(tilt_along_deg=15, slot_angle_deg=20),
             placement=dict(reference='start', offset_mm=197, around='angle', angle_deg=65))
        for host, length in [('chain_left', 4), ('chain_drive', 9)]])
    solved = native_runtime.run('assembly.solve', {'document': doc, 'space': 'ground'})
    ocp = step_ocp._load_ocp()

    def download(document, name):
        payload = json.dumps({'document': document, 'core': initial['core']}).encode()
        headers = {'Content-Type': 'application/json', 'X-BikeCraft-Token': initial['token']}
        with urlopen(Request(url + '/api/step-build', payload, headers)) as response:
            result = json.load(response)
        path = output / name
        with urlopen(url + result['download']) as response:
            path.write_bytes(response.read())
        reader = ocp['STEPControl_Reader']()
        assert reader.ReadFile(str(path)) == ocp['IFSelect_RetDone']
        assert reader.TransferRoots()
        solids = step_ocp._solids(ocp, reader.OneShape())
        assert len(solids) == 17
        return solids

    with make_server(doc['frame'], 0) as server:
        url = f'http://127.0.0.1:{server.server_port}'
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            with urlopen(url + '/api/project') as response:
                initial = json.load(response)
            stock = download({**doc, 'cables': None}, 'plain.step')
            cut = download(doc, 'ports.step')
        finally:
            server.shutdown()
    measurements = [step_ocp._measure(ocp, solid, 'cut', True) for solid in cut]
    for guide in solved['cables']['guides']:
        centre = guide['placement']['surface_mm']
        axis = guide['tool']['tool_axis']
        point = ocp['gp_Pnt'](*(c - .4 * a for c, a in zip(centre, axis)))
        def state(solid):
            return BRepClass3d_SolidClassifier(solid, point, 1e-6).State()
        before, = [solid for solid in stock if state(solid) == TopAbs_IN]
        assert all(state(solid) == TopAbs_OUT for solid in cut)
        base = step_ocp._measure(ocp, before, 'stock', True)
        after, = [m for m in measurements if all(c == pytest.approx(b, abs=.001)
                  for c, b in zip(m['bbox_mm'], base['bbox_mm']))]
        assert 5 < base['volume_mm3'] - after['volume_mm3'] < 60


@requires_native
def test_step_rejects_routes_and_non_port_guides_by_name():
    doc = json.loads((ROOT / 'tests/fixtures/cad_features/feature-frame.json').read_text())
    doc['cables']['routes'] = [{}]
    with pytest.raises(step_ocp.UnsupportedStepData, match='routes'):
        step_ocp.plan_from_document(doc)
    doc['cables']['routes'] = []
    with pytest.raises(step_ocp.UnsupportedStepData, match='port guides'):
        step_ocp.plan_from_document(doc)
