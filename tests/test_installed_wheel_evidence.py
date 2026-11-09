"""The installed-wheel verifier must check the same witnesses through MCP."""
import hashlib
import importlib.util
import json
from pathlib import Path
from types import SimpleNamespace

import pytest


SPEC=importlib.util.spec_from_file_location('installed_wheel_verifier',
    Path(__file__).resolve().parents[1]/'scripts/verify_installed_wheel.py')
verifier=importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(verifier)


def test_report_replaces_previous_result(tmp_path):
    report=tmp_path/'report.json'
    report.write_text('{"old": true}')
    verifier.write_report(report, '{"schema_version": 1}\n')
    assert json.loads(report.read_text()) == {'schema_version': 1}
    assert list(tmp_path.iterdir()) == [report]


def preview(document):
    return {'document':document,'controls':{'reach':400.,'stack':600.},'metrics':{'wheelbase':1000.}}


class FakeSession:
    def __init__(self, replies):
        self.replies=replies
        self.calls=[]
    async def call_tool(self,name,payload):
        self.calls.append((name,payload))
        return SimpleNamespace(isError=False, payload=self.replies[name])


@pytest.mark.asyncio
async def test_legacy_witness_rejects_different_mcp_response(monkeypatch,tmp_path):
    document={'geometry':{'name':'old'}}
    expected={'ok':True,'result':preview(document)}
    witness={'name':'old.json','source':document,'saved':document,'preview':preview(document)}
    monkeypatch.setattr(verifier,'native_preview',lambda *args:expected)
    monkeypatch.setattr(verifier,'decode_result',lambda response:response.payload)
    session=FakeSession({'core_execute':expected})
    result=await verifier.check_legacy('cli',tmp_path,{},[witness],session)
    assert result[0]['cli_mcp_equal'] is True
    assert session.calls[0][1]['request']['payload']['document']==document
    bad=FakeSession({'core_execute':{'ok':True,'result':preview({'geometry':{'name':'different'}})}})
    with pytest.raises(AssertionError,match='CLI and MCP responses differ'):
        await verifier.check_legacy('cli',tmp_path,{},[witness],bad)


@pytest.mark.asyncio
@pytest.mark.parametrize('kind',['bcad','csv'])
async def test_import_witness_rejects_mcp_document_mismatch(monkeypatch,tmp_path,kind):
    scripts=tmp_path/'scripts';scripts.mkdir()
    source=tmp_path/'source.txt';source.write_text('source content')
    preset=tmp_path/'preset.json';preset.write_text('{"name":"preset"}')
    monkeypatch.setattr(verifier,'SCRIPTS',scripts)
    document={'origin_format':kind,'evidence':{'reach':{'reference':'declared'}}}
    expected={'ok':True,'result':preview(document)}
    monkeypatch.setattr(verifier.subprocess,'check_output',lambda *args,**kwargs:json.dumps(document))
    monkeypatch.setattr(verifier,'native_preview',lambda *args:expected)
    monkeypatch.setattr(verifier,'decode_result',lambda response:response.payload)
    witness={'format':kind,'source':'source.txt','preset':'road' if kind=='bcad' else 'preset.json',
             'sha256':hashlib.sha256(source.read_bytes()).hexdigest(),'saved':document,'preview':preview(document)}
    replies={'geometry_import_bcad':{'document':document},'import_preset_save':{'id':'preset-id'},
             'geometry_import_preset':{'results':[{'document':document}]},'core_execute':expected}
    session=FakeSession(replies)
    result=await verifier.check_imports('cli',tmp_path,{},[witness],session)
    assert result[0]['cli_mcp_import_and_preview_equal'] is True
    if kind=='csv':
        assert next(payload for name,payload in session.calls if name=='geometry_import_preset')['rows']==[1]
    key='geometry_import_bcad' if kind=='bcad' else 'geometry_import_preset'
    replies[key]={'document':{}} if kind=='bcad' else {'results':[{'document':{}}]}
    with pytest.raises(AssertionError,match='imported documents differ'):
        await verifier.check_imports('cli',tmp_path,{},[witness],FakeSession(replies))


@pytest.mark.asyncio
async def test_miter_witness_rejects_mismatched_export(monkeypatch, tmp_path):
    import base64
    pdf = b'%PDF-test'
    encoded = base64.b64encode(pdf).decode()
    fields = {'source': {'kind': 'round'}, 'target': {'kind': 'round'},
              'template_export': {'content_base64': encoded}}
    browser = {'ok': True, 'engine': {'id': 'rust-wasm'},
               'result': {**fields, 'template_svg': '<svg/>'}}
    witness = [{'name': 'legacy_road.json', 'saved': {}, 'miter': browser,
                'miterInvalid': {'ok': False}}]
    class MiterSession:
        async def call_tool(self, name, payload):
            assert name == 'frame_miter'
            if payload['joint'] == 'invalid_joint':
                return SimpleNamespace(isError=True)
            return SimpleNamespace(isError=False, payload={**fields, 'template_available': True})
    monkeypatch.setattr(verifier, 'decode_result', lambda response: response.payload)
    monkeypatch.setattr(verifier.subprocess, 'check_output', lambda *args, **kwargs: pdf)
    monkeypatch.setattr(verifier.subprocess, 'run', lambda *args, **kwargs: SimpleNamespace(returncode=2, stdout=b''))
    report = await verifier.check_miter('cli', tmp_path, {}, witness, MiterSession())
    assert report['cli_mcp_wasm_pdf_equal'] and report['invalid_joint_rejected']
    browser['result']['template_export'] = {'content_base64': base64.b64encode(b'%PDF-other').decode()}
    with pytest.raises(AssertionError, match='Miter PDFs differ'):
        await verifier.check_miter('cli', tmp_path, {}, witness, MiterSession())


@pytest.mark.asyncio
async def test_sharing_witness_rejects_mcp_accepting_bad_key(monkeypatch, tmp_path):
    for prefix in ('host', 'browser'):
        (tmp_path / f'{prefix}.bikecraft-share').write_bytes(b'ciphertext')
        (tmp_path / f'{prefix}.key').write_text('A' * 43)
        (tmp_path / f'{prefix}-project.json').write_text('{}')
    class Session:
        async def call_tool(self, name, payload):
            return SimpleNamespace(isError=False, payload={'document': {}})
    monkeypatch.setattr(verifier, 'decode_result', lambda response: response.payload)
    monkeypatch.setattr(verifier.subprocess, 'check_output', lambda *args, **kwargs: b'{}')
    with pytest.raises(AssertionError, match='accepted wrong key'):
        await verifier.check_sharing('cli', tmp_path, {}, Session())
