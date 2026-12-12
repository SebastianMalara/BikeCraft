"""Transport identity, native presentation and failure boundaries."""
import copy
import hashlib
import json
from pathlib import Path
import subprocess
from types import SimpleNamespace

import pytest

from bikecraft import native_runtime as runtime


REQUEST = {'contract_version': 1, 'operation': 'project.new',
           'payload': {'preset': 'road'}, 'request_id': 'revision-9'}


def test_native_binary_discovery_prefers_explicit_override_then_bundle(monkeypatch, tmp_path):
    package = tmp_path / 'src' / 'bikecraft'
    monkeypatch.setattr(runtime, '__file__', str(package / 'native_runtime.py'))
    monkeypatch.delenv('BIKECRAFT_CORE_BINARY', raising=False)
    filename = 'bikecraft-core-cli.exe' if runtime.os.name == 'nt' else 'bikecraft-core-cli'
    assert runtime.binary_path() == tmp_path / 'target' / 'release' / filename

    bundled = package / '_native' / filename
    bundled.parent.mkdir(parents=True)
    bundled.touch()
    assert runtime.binary_path() == bundled

    override = tmp_path / 'explicit-host'
    monkeypatch.setenv('BIKECRAFT_CORE_BINARY', str(override))
    assert runtime.binary_path() == override


def test_native_domain_error_preserves_code_and_request_identity():
    request = copy.deepcopy(REQUEST)
    request['payload']['preset'] = 'unsupported'
    response = runtime.execute(request)
    assert response['ok'] is False and response['request_id'] == 'revision-9'
    with pytest.raises(runtime.NativeCoreError) as error:
        runtime.run(request['operation'], request['payload'])
    assert error.value.errors == response['errors']


def test_number_outside_native_json_range_is_input_error_not_unavailable():
    request = copy.deepcopy(REQUEST)
    request['payload']['unknown'] = 10 ** 400
    response = runtime.execute(request)
    assert response['ok'] is False and response['request_id'] is None
    assert response['errors'][0]['code'] == 'invalid_request'
    assert response['errors'][0]['path'] == ''


@pytest.mark.parametrize('corruption', ['engine', 'generators', 'catalog', 'request_id',
                                      'success_without_result', 'nonfinite', 'extra_response'])
def test_invalid_native_response_never_falls_back(monkeypatch, corruption):
    response = runtime.execute(REQUEST)
    if corruption == 'engine':
        response['engine']['version'] = '99.0.0'
    elif corruption == 'generators':
        response['generator_versions']['geometry'] = 'old'
    elif corruption == 'catalog':
        response['host_adapter']['catalog_sha256'] = '0' * 64
    elif corruption == 'request_id':
        response['request_id'] = 'old-revision'
    elif corruption == 'success_without_result':
        del response['result']
    elif corruption == 'nonfinite':
        response['result']['document']['geometry']['reach'] = float('inf')
    text = json.dumps(response)
    if corruption == 'extra_response':
        text += '\n' + text
    monkeypatch.setattr(runtime.subprocess, 'run', lambda *a, **k: SimpleNamespace(returncode=0, stdout=text))
    with pytest.raises(runtime.NativeCoreUnavailable):
        runtime.execute(REQUEST)


def test_missing_process_timeout_and_crash_are_explicit(monkeypatch, tmp_path):
    monkeypatch.setenv('BIKECRAFT_CORE_BINARY', str(tmp_path / 'missing-host'))
    with pytest.raises(runtime.NativeCoreUnavailable, match='BIKECRAFT_CORE_BINARY'):
        runtime.execute(REQUEST)
    def timeout(*args, **kwargs):
        assert kwargs['timeout'] > 0
        assert not kwargs.get('shell')
        raise subprocess.TimeoutExpired('native-host', kwargs['timeout'])
    monkeypatch.setattr(runtime.subprocess, 'run', timeout)
    with pytest.raises(runtime.NativeCoreUnavailable):
        runtime.execute(REQUEST)
    monkeypatch.setattr(runtime.subprocess, 'run', lambda *a, **k: SimpleNamespace(returncode=1, stdout=''))
    with pytest.raises(runtime.NativeCoreUnavailable):
        runtime.execute(REQUEST)


def test_host_preview_rejects_requests_and_continues_in_same_process():
    document = runtime.run('project.new', {'preset': 'gravel'})['document']
    valid = {'contract_version': 1, 'operation': 'studio.preview',
             'request_id': 'preview', 'payload': {'document': document, 'view': 'side'}}
    invalid_version = {**valid, 'contract_version': True}
    escaped_key = {**valid, 'payload': {**valid['payload'], 'a/b~c': 'extra'}}
    invalid_view = {**valid, 'payload': {**valid['payload'], 'view': None}}
    batch = [invalid_version, escaped_key, invalid_view, valid]
    catalog = Path(__file__).resolve().parents[1] / 'src/bikecraft/data/catalog.json'
    process = subprocess.run([str(runtime.binary_path()), '--catalog', str(catalog)],
                             input='\n'.join(json.dumps(item) for item in batch) + '\n',
                             capture_output=True, text=True, check=True, timeout=15)
    results = [json.loads(line) for line in process.stdout.splitlines()]
    assert len(results) == len(batch)
    assert results[0]['errors'][0]['code'] == 'unsupported_version'
    assert results[1]['errors'][0]['path'] == '/payload/a~1b~0c'
    assert results[2]['errors'][0]['path'] == '/payload/view'
    assert results[3]['ok'] and results[3]['result']['svg'].startswith('<svg')
    assert results[3]['request_id'] == 'preview'


def test_installed_core_reads_the_catalog_once_while_it_is_unchanged(monkeypatch, tmp_path):
    catalog = tmp_path / "data" / "catalog.json"
    catalog.parent.mkdir()
    catalog.write_bytes(b'{"tubes": [], "components": [], "sources": []}')
    monkeypatch.setattr(runtime, "files", lambda package: tmp_path)
    monkeypatch.setenv("BIKECRAFT_CORE_BINARY", str(tmp_path / "core"))
    opens = []
    real_open = Path.open

    def counting_open(self, *args, **kwargs):
        if self == catalog:
            opens.append(self)
        return real_open(self, *args, **kwargs)

    monkeypatch.setattr(Path, "open", counting_open)

    def native(argv, **kwargs):
        request = json.loads(kwargs["input"])
        with open(catalog, "rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        return SimpleNamespace(returncode=0, stdout=json.dumps({
            "contract_version": runtime.CONTRACT_VERSION,
            "engine": {"id": "rust-native", "version": runtime.ENGINE_VERSION},
            "generator_versions": runtime.GENERATOR_VERSIONS,
            "host_adapter": {"catalog_sha256": digest},
            "request_id": request.get("request_id"),
            "ok": True,
            "errors": [],
            "result": {},
        }))

    monkeypatch.setattr(runtime.subprocess, "run", native)
    request = {"contract_version": 1, "operation": "project.presets", "payload": {}}
    runtime.execute(request)
    runtime.execute(request)
    assert len(opens) == 1
    with open(catalog, "rb") as stream:
        changed = stream.read() + b"\n"
    with open(catalog, "wb") as stream:
        stream.write(changed)
    runtime.execute(request)
    assert len(opens) == 2
