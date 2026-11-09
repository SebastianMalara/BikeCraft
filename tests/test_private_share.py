import base64
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime, private_share
from bikecraft.solidcraft import decode_result


def sample():
    document = json.loads(Path('tests/fixtures/core_contract/v1/assembly_flat.json').read_text())
    document['frame']['geometry']['name'] = 'Ciclotelaio riservato'
    return document


def test_share_authenticates_before_parsing_and_never_reuses_key(monkeypatch):
    first, key = private_share.export_share(sample())
    second, other_key = private_share.export_share(sample())
    assert key != other_key and first != second
    assert first.startswith(private_share.HEADER)
    assert b'Ciclotelaio riservato' not in first
    assert key.encode('ascii') not in first
    assert private_share.open_share(first, key)['frame']['geometry']['name'] == 'Ciclotelaio riservato'

    def unexpected(_document):
        pytest.fail('Tampered content reached the project parser')

    monkeypatch.setattr(private_share, '_normalize', unexpected)
    for bad, invalid_key in [
        (first, other_key),
        (first[:-1] + bytes([first[-1] ^ 1]), key),
        (first[:len(private_share.HEADER)] + bytes([first[len(private_share.HEADER)] ^ 1])
         + first[len(private_share.HEADER) + 1:], key),
        (b'X' + first[1:], key),
        (first[:20], key),
        (first, key + '='),
    ]:
        with pytest.raises(ValueError):
            private_share.open_share(bad, invalid_key)
    with pytest.raises(ValueError):
        private_share.open_share_base64('!!!', key)


def test_export_never_overwrites_existing_paths(tmp_path):
    envelope, key_file = tmp_path / 'project.bikecraft-share', tmp_path / 'key.txt'
    key_file.write_text('original key file')
    with pytest.raises(FileExistsError):
        private_share.write_share(sample(), envelope, key_file)
    assert key_file.read_text() == 'original key file'
    assert not envelope.exists()
    with pytest.raises(ValueError, match='distinti'):
        private_share.write_share(sample(), envelope, envelope)


@pytest.mark.asyncio
async def test_cli_and_mcp_share_the_same_files(tmp_path):
    expected = native_runtime.run('document.normalize', {'document': sample()})['document']
    source = tmp_path / 'source.json'
    source.write_text(json.dumps(sample()))
    share = tmp_path / 'project.bikecraft-share'
    key = tmp_path / 'key.txt'
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    cli = [sys.executable, '-m', 'bikecraft.cli']
    subprocess.run([*cli, 'share-export', str(source), str(share), '--key-file', str(key)],
                   env=env, check=True)
    assert stat.S_IMODE(key.stat().st_mode) == 0o600
    assert stat.S_IMODE(share.stat().st_mode) == 0o600

    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            file_base64 = base64.b64encode(share.read_bytes()).decode('ascii')
            secret = key.read_text().strip()
            for invalid in [
                {'file_base64': file_base64, 'key': [secret]},
                {'file_base64': {'key': secret}, 'key': secret},
                {'key': secret},
            ]:
                rejected = await session.call_tool('project_share_open', invalid)
                assert rejected.isError
                assert secret not in rejected.model_dump_json()
                assert secret[:20] not in rejected.model_dump_json()
            opened = await session.call_tool('project_share_open',
                {'file_base64': file_base64, 'key': key.read_text()})
            assert decode_result(opened)['document'] == expected
            exported = decode_result(await session.call_tool('project_share_export', {'document': sample()}))
    share.write_bytes(base64.b64decode(exported['file_base64'], validate=True))
    key.write_text(exported['key'] + '\n')
    output = subprocess.check_output([*cli, 'share-open', str(share), '--key-file', str(key)], env=env)
    assert json.loads(output) == expected

    opened = tmp_path / 'opened.json'
    open_cli = [*cli, 'share-open', str(share), '--key-file', str(key), '--output', str(opened)]
    subprocess.run(open_cli, env=env, check=True)
    assert json.loads(opened.read_text()) == expected
    assert stat.S_IMODE(opened.stat().st_mode) == 0o600
    assert subprocess.run(open_cli, env=env, capture_output=True).returncode != 0
    assert json.loads(opened.read_text()) == expected
    key.write_text('A' * 43)
    opened.unlink()
    assert subprocess.run(open_cli, env=env, capture_output=True).returncode != 0
    assert not opened.exists()


def test_authenticated_malformed_json_has_a_safe_error():
    from cryptography.hazmat.primitives.ciphers.aead import AESGCM

    key = bytes(32)
    iv = bytes(12)
    nested = b'{"nested":' + b'[' * 2000 + b'0' + b']' * 1999
    payload = AESGCM(key).encrypt(iv, nested, private_share.HEADER)
    with pytest.raises(ValueError, match='progetto JSON valido'):
        private_share.open_share(private_share.HEADER + iv + payload, 'A' * 43)


def test_share_is_interoperable_with_webcrypto():
    node = shutil.which('node')
    if node is None:
        pytest.skip('Node.js WebCrypto witness requires Node')
    envelope, key = private_share.export_share(sample())
    program = """
    const { webcrypto, randomBytes } = require('node:crypto');
    const { readFileSync } = require('node:fs');
    (async () => {
      const input = JSON.parse(readFileSync(0, 'utf8'));
      const file = Buffer.from(input.file, 'base64');
      const header = Buffer.concat([Buffer.from('BikeCraft share v1'), Buffer.from([10])]);
      if (!file.subarray(0, header.length).equals(header)) throw Error('Unexpected header');
      const offset = header.length + 12;
      const key = await webcrypto.subtle.importKey('raw', Buffer.from(input.key, 'base64url'),
        'AES-GCM', false, ['decrypt']);
      const clear = await webcrypto.subtle.decrypt({name:'AES-GCM', iv:file.subarray(header.length, offset),
        additionalData:header, tagLength:128}, key, file.subarray(offset));
      const next = randomBytes(32), iv = randomBytes(12);
      const nextKey = await webcrypto.subtle.importKey('raw', next, 'AES-GCM', false, ['encrypt']);
      const encrypted = await webcrypto.subtle.encrypt({name:'AES-GCM', iv, additionalData:header,
        tagLength:128}, nextKey, clear);
      console.log(JSON.stringify({file:Buffer.concat([header, iv, Buffer.from(encrypted)]).toString('base64'),
        key:next.toString('base64url')}));
    })().catch(error => { console.error(error); process.exitCode = 1; });
    """
    result = subprocess.check_output([node, '-e', program], input=json.dumps({
        'file':base64.b64encode(envelope).decode('ascii'), 'key':key}), text=True)
    reopened = json.loads(result)
    assert private_share.open_share_base64(reopened['file'], reopened['key']) == private_share.open_share(envelope, key)
