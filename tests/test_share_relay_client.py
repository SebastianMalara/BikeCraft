"""Check the relay client at an actual local HTTP boundary."""

from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import threading

import pytest

from bikecraft import private_share
from bikecraft import share_relay_client as relay


@pytest.mark.parametrize('origin', [
    'http://example.org', 'https://name:secret@example.org', 'https://example.org/a',
    'https://example.org?token=x', 'https://example.org#token', 'https://example.org\n',
])
def test_publish_rejects_unsafe_urls_before_any_io(tmp_path, origin):
    absent = tmp_path / 'absent'
    with pytest.raises(ValueError):
        relay.publish_share(origin, absent, absent, absent)
    assert not absent.exists()


@pytest.fixture
def boundary():
    requests = []
    identifier = 'b' * 32
    reader = relay.secrets.token_urlsafe(32)
    envelope = private_share.HEADER + b'0' * (private_share.NONCE_BYTES + private_share.TAG_BYTES + 1)
    path = '/v1/shares/' + identifier
    state = {'redirect': False, 'truncated': False}

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_args):
            pass

        def response(self, status, content_type=None, body=b'', *, missing=0):
            self.send_response(status)
            if content_type:
                self.send_header('Content-Type', content_type)
            self.send_header('Content-Length', str(len(body) + missing))
            self.end_headers()
            self.wfile.write(body)

        def do_POST(self):
            body = self.rfile.read(int(self.headers['Content-Length']))
            requests.append((self.command, self.path, self.headers['Authorization'],
                             self.headers['X-BikeCraft-TTL'], body))
            self.response(201, 'application/json',
                          json.dumps({'id': identifier, 'read_token': reader,
                                      'expires_at': 2000000000}).encode('ascii'))

        def do_GET(self):
            requests.append((self.command, self.path, self.headers['Authorization']))
            if state['redirect']:
                self.send_response(307)
                self.send_header('Location', '/elsewhere')
                self.end_headers()
            else:
                self.response(200, 'application/octet-stream', envelope, missing=100 if state['truncated'] else 0)

        def do_DELETE(self):
            requests.append((self.command, self.path, self.headers['Authorization']))
            self.response(204)

    try:
        server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    except PermissionError:
        pytest.skip('Needs local HTTP loopback bind permission')
    with server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield f'http://127.0.0.1:{server.server_port}', path, reader, envelope, requests, state
        finally:
            server.shutdown()
            thread.join(timeout=5)


def test_publish_fetch_revoke_keep_credentials_out_of_resource_url(tmp_path, boundary):
    origin, path, reader, envelope, requests, _state = boundary
    encrypted, owner_path, read_path, fetched = (tmp_path / name for name in ('encrypted', 'owner', 'reader', 'download'))
    encrypted.write_bytes(envelope)
    relay.generate_token(owner_path)
    owner = relay.read_token(owner_path)
    assert stat.S_IMODE(owner_path.stat().st_mode) == 0o600
    record = relay.publish_share(origin, encrypted, owner_path, read_path, ttl=300)
    assert record == {'url':origin + path, 'expires_at':2000000000}
    assert relay.read_token(read_path) == reader
    assert stat.S_IMODE(read_path.stat().st_mode) == 0o600
    relay.fetch_share(record['url'], read_path, fetched)
    relay.revoke_share(record['url'], owner_path)
    assert fetched.read_bytes() == envelope
    assert stat.S_IMODE(fetched.stat().st_mode) == 0o600
    assert requests == [
        ('POST', '/v1/shares', 'Bearer ' + owner, '300', envelope),
        ('GET', path, 'Bearer ' + reader),
        ('DELETE', path, 'Bearer ' + owner),
    ]
    with pytest.raises(FileExistsError):
        relay.fetch_share(record['url'], read_path, fetched)
    assert len(requests) == 3 and fetched.read_bytes() == envelope


def test_fetch_does_not_follow_redirect_or_leave_output(tmp_path, boundary):
    origin, path, _reader, _envelope, requests, state = boundary
    token_path, destination = tmp_path / 'reader', tmp_path / 'download'
    relay.generate_token(token_path)
    state['redirect'] = True
    with pytest.raises(ValueError, match='HTTP 307'):
        relay.fetch_share(origin + path, token_path, destination)
    assert not destination.exists()
    assert len(requests) == 1 and requests[0][1] == path


def test_fetch_rejects_truncated_response(tmp_path, boundary):
    origin, path, _reader, _envelope, requests, state = boundary
    token_path, destination = tmp_path / 'reader', tmp_path / 'download'
    relay.generate_token(token_path)
    state['truncated'] = True
    with pytest.raises(ValueError, match='incompleta'):
        relay.fetch_share(origin + path, token_path, destination)
    assert not destination.exists()
    assert len(requests) == 1


def test_cli_relay_roundtrip_and_revocation(tmp_path):
    from bikecraft import share_relay

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}

    def cli(*args, check=True):
        return subprocess.run([sys.executable, '-m', 'bikecraft.cli', *map(str, args)],
                              env=env, capture_output=True, text=True, check=check, timeout=30)

    spec = Path('tests/fixtures/core_contract/v1/assembly_flat.json')
    owner, reader, key, encrypted, received, opened, denied = (
        tmp_path / name for name in ('owner', 'reader', 'key', 'encrypted', 'received', 'opened', 'denied'))
    cli('share-token', owner)
    try:
        server = share_relay.create_share_relay(tmp_path / 'relay.sqlite', owner, 0)
    except PermissionError:
        pytest.skip('Needs local HTTP loopback bind permission')
    with server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            origin = f'http://127.0.0.1:{server.server_port}'
            cli('share-export', spec, encrypted, '--key-file', key)
            published = cli('share-publish', origin, encrypted, '--owner-token-file', owner,
                            '--read-token-file', reader, '--ttl', 60)
            url = json.loads(published.stdout)['url']
            assert all(secret.read_text().strip() not in published.stdout for secret in (owner, reader, key))
            cli('share-fetch', url, received, '--read-token-file', reader)
            assert received.read_bytes() == encrypted.read_bytes()
            cli('share-open', received, '--key-file', key, '--output', opened)
            assert json.loads(opened.read_text()) == private_share.open_share(encrypted.read_bytes(), key.read_text())
            cli('share-revoke', url, '--owner-token-file', owner)
            rejected = cli('share-fetch', url, denied, '--read-token-file', reader, check=False)
            assert rejected.returncode != 0 and '404' in rejected.stderr
            assert not denied.exists()
        finally:
            server.shutdown()
            thread.join(timeout=5)


@pytest.mark.asyncio
async def test_mcp_relay_explicit_roundtrip_and_revocation(tmp_path, capfd):
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft import share_relay
    from bikecraft.solidcraft import decode_result

    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    owner, reader, key, encrypted, received, denied = (tmp_path/name for name in
        ('owner', 'reader', 'key', 'encrypted', 'received', 'denied'))
    relay.generate_token(owner)
    source = Path('tests/fixtures/core_contract/v1/assembly_flat.json')
    subprocess.run([sys.executable,'-m','bikecraft.cli','share-export',str(source),str(encrypted),
                    '--key-file',str(key)],env=env,check=True,capture_output=True,timeout=30)
    try:
        server=share_relay.create_share_relay(tmp_path/'relay.sqlite',owner,0)
    except PermissionError:
        pytest.skip('Needs local HTTP loopback bind permission')
    thread=threading.Thread(target=server.serve_forever,daemon=True)
    thread.start()
    try:
        origin=f'http://127.0.0.1:{server.server_port}'
        async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (read,write):
            async with ClientSession(read,write) as session:
                await session.initialize()
                tools={tool.name:tool for tool in (await session.list_tools()).tools}
                assert {'project_share_publish','project_share_fetch','project_share_revoke'} <= tools.keys()
                schema=tools['project_share_publish'].inputSchema['properties']
                assert schema['origin']['type']=='string' and schema['owner_token_path']['type']=='string'
                assert schema['ttl_seconds']['type']=='integer'
                publish={'origin':origin,'share_path':str(encrypted),'owner_token_path':str(owner),
                         'read_token_path':str(reader),'ttl_seconds':60}
                bad=await session.call_tool('project_share_publish',{**publish,'origin':'http://example.com'})
                assert bad.isError and not reader.exists()
                plaintext=tmp_path/'plain.json';plaintext.write_text('{"project":true}')
                bad=await session.call_tool('project_share_publish',{**publish,'share_path':str(plaintext)})
                assert bad.isError and not reader.exists()
                published=await session.call_tool('project_share_publish',publish)
                assert not published.isError
                record=decode_result(published);url=record['url']
                assert record['expires_at'] > 0 and url.startswith(origin+'/v1/shares/')
                assert reader.stat().st_mode & 0o777 == 0o600
                secrets=[p.read_text().strip() for p in (owner,reader,key)]
                assert all(secret not in published.model_dump_json() for secret in secrets)
                for bad_args in ({**publish,'owner_token_path':secrets[0], 'read_token_path':str(tmp_path/'unused')},
                                 {**publish,'ttl_seconds':[secrets[0]], 'read_token_path':str(tmp_path/'unused')},
                                 {**publish,'origin':[secrets[0]], 'read_token_path':str(tmp_path/'unused')}):
                    bad=await session.call_tool('project_share_publish',bad_args)
                    assert bad.isError and all(secret not in bad.model_dump_json() for secret in secrets)
                collision=await session.call_tool('project_share_publish',publish)
                assert collision.isError and reader.exists()
                assert all(secret not in collision.model_dump_json() for secret in secrets)
                downloaded=await session.call_tool('project_share_fetch',{'url':url,'read_token_path':str(reader),
                                                                          'destination':str(received)})
                assert not downloaded.isError and decode_result(downloaded)=={'saved':True}
                assert received.read_bytes()==encrypted.read_bytes()
                assert private_share.open_share(received.read_bytes(),key.read_text()) == private_share.open_share(encrypted.read_bytes(),key.read_text())
                revoked=await session.call_tool('project_share_revoke',{'url':url,'owner_token_path':str(owner)})
                assert not revoked.isError and decode_result(revoked)=={'revoked':True}
                rejected=await session.call_tool('project_share_fetch',{'url':url,'read_token_path':str(reader),
                                                                         'destination':str(denied)})
                assert rejected.isError and not denied.exists()
                for response in (downloaded,revoked,rejected):
                    assert all(secret not in response.model_dump_json() for secret in secrets)
                captured=capfd.readouterr()
                assert all(secret not in captured.out+captured.err for secret in secrets)
    finally:
        server.shutdown();thread.join(timeout=5);server.server_close()
