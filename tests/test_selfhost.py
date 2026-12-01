"""Network opt-in must not expose Studio's bootstrap token or bypass its checks."""
from contextlib import closing
import http.client
import json
from pathlib import Path
import re
import socket
import stat
import subprocess
import sys
import time

import pytest

from bikecraft.selfhost import NetworkAccess, password_file
from bikecraft.studio import make_server
from bikecraft.models import FrameSpec
from bikecraft.specifications import from_geometry
from test_studio import request


def test_network_access_repr_and_str_hide_password():
    password = 'dummy-test-password-at-least-24-chars'
    access = NetworkAccess('0.0.0.0', 'https://bikes.example', password)
    for display in (repr(access), str(access)):
        assert 'https://bikes.example' in display
        assert password not in display
        assert access.authorization not in display


def test_network_login_does_not_log_or_echo_password(tmp_path, monkeypatch):
    password = 'bikecraft-smoke-DUMMY-a19zX27'
    cookie = 'bikecraft-smoke-cookie-dummy'
    password_path = tmp_path / 'password'
    password_path.write_text(password + '\n', encoding='ascii')
    password_path.chmod(0o600)
    with socket.socket() as listener:
        listener.bind(('127.0.0.1', 0))
        port = listener.getsockname()[1]
    access = NetworkAccess('0.0.0.0', f'http://127.0.0.1:{port}', password)
    monkeypatch.setenv('PYTHONPATH', str(Path('src').resolve()))
    monkeypatch.setenv('BIKECRAFT_OUTPUT_DIR', str(tmp_path))
    monkeypatch.delenv('BIKECRAFT_ALLOW_INSECURE_HTTP', raising=False)
    responses = []
    server_log = tmp_path / 'studio.log'
    with server_log.open('wb') as log, subprocess.Popen(
        [sys.executable, '-m', 'bikecraft.selfhost', '--listen', access.listen, '--port', str(port),
         '--origin', access.origin, '--password-file', str(password_path)],
        stdout=log, stderr=subprocess.STDOUT,
    ) as server:
        try:
            def get(method, path, headers=None, payload=None):
                with closing(http.client.HTTPConnection('127.0.0.1', port, timeout=5)) as connection:
                    connection.request(method, path, body=payload, headers=headers or {})
                    response = connection.getresponse()
                    raw = response.read()
                    responses.extend((raw, repr(response.getheaders()).encode()))
                    return response.status, raw

            deadline = time.monotonic() + 15
            while True:
                try:
                    assert get('GET', '/api/project')[0] == 401
                    break
                except ConnectionRefusedError:
                    assert server.poll() is None and time.monotonic() < deadline
                    time.sleep(0.05)

            headers = {'Authorization': access.authorization, 'Cookie': f'dummy={cookie}'}
            assert get('GET', '/', headers)[0] == 200
            status, raw = get('GET', '/api/project', headers)
            assert status == 200
            session = json.loads(raw)['token']
            headers['X-BikeCraft-Token'] = session
            assert get('POST', '/api/new', headers, b'{"preset":"road"}')[0] == 200
            assert get('POST', '/api/new', headers, b'{')[0] == 422
            with socket.create_connection(('127.0.0.1', port), timeout=5) as connection:
                connection.sendall(f'{password} / HTTP/1.1\r\nHost: {access.authority}\r\n\r\n'.encode())
                with connection.makefile('rb') as stream:
                    bad_method = stream.read()
            assert bad_method.startswith(b'HTTP/1.0 501 ')
            responses.append(bad_method)
        finally:
            server.terminate()
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                raise
    assert server.returncode == 0
    log_text = server_log.read_bytes()
    assert b'BikeCraft' in log_text
    for secret in (password, access.authorization, access.authorization.split()[1], cookie):
        assert all(secret.encode() not in data for data in [log_text, *responses])
    assert session.encode() not in log_text
    assert sum(session.encode() in data for data in responses) == 1  # Authenticated bootstrap.


def test_sigterm_while_dispatching_request_stops_cleanly(tmp_path, monkeypatch):
    monkeypatch.setenv('BIKECRAFT_OUTPUT_DIR', str(tmp_path))
    monkeypatch.delenv('BIKECRAFT_MULTI_USER', raising=False)
    script = '''
import os
import signal
from socketserver import ThreadingMixIn
from threading import Event

from bikecraft.selfhost import main
from bikecraft.selfhost_http import BoundedHTTPServer

handled = Event()
dispatch = ThreadingMixIn.process_request
handle = BoundedHTTPServer.process_request_thread

def handle_and_notify(self, request, address):
    handle(self, request, address)
    handled.set()

def dispatch_and_stop(self, request, address):
    dispatch(self, request, address)
    assert handled.wait(timeout=5)
    os.kill(os.getpid(), signal.SIGTERM)

BoundedHTTPServer.process_request_thread = handle_and_notify
ThreadingMixIn.process_request = dispatch_and_stop
main()
'''
    with socket.socket() as listener:
        listener.bind(('127.0.0.1', 0))
        port = listener.getsockname()[1]
    arguments = [sys.executable, '-c', script, '--port', str(port),
                 '--origin', f'http://127.0.0.1:{port}', '--password-file', str(tmp_path / 'password')]
    with subprocess.Popen(arguments, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) as server:
        try:
            deadline = time.monotonic() + 15
            while True:
                try:
                    with closing(http.client.HTTPConnection('127.0.0.1', port, timeout=5)) as connection:
                        connection.request('GET', '/api/project')
                        assert connection.getresponse().status == 401
                    break
                except ConnectionRefusedError:
                    assert server.poll() is None and time.monotonic() < deadline
                    time.sleep(0.05)
            _, stderr = server.communicate(timeout=5)
        finally:
            if server.poll() is None:
                server.kill()
        assert server.returncode == 0
        assert stderr == ''


def test_archive_internal_diagnostic_redacts_credentials(network, monkeypatch, caplog):
    _, access = network
    server = make_server(from_geometry(FrameSpec()), 8769,
                         shared_archive_relay='http://127.0.0.1:8768', access=access)
    cookie = 'dummy-private-cookie-value'
    relay_token = 'dummy-private-relay-token'
    download_capability = 'a1b2c3d4e5f6g7h8i9j0k1l2'
    headers = {'Authorization': access.authorization, 'Origin': access.origin, 'Cookie': f'session={cookie}'}
    _, project = request(server, 'GET', '/api/project', host=access.authority, extra_headers=headers)
    session = project['token']
    private_values = (access.password, access.authorization, access.authorization.split()[1], cookie, relay_token,
                      session, download_capability)

    def broken_archive(*args):
        raise RuntimeError('private relay fault: '
                           + ' '.join(private_values[:-1]) + f' /download/{download_capability}/mesh')

    monkeypatch.setattr('bikecraft.share_relay_client.search_shared_archive_with_token', broken_archive)
    status, error = request(server, 'POST', '/api/shared-archive/search', {'token': f' {relay_token} ', 'query': ''},
                            token=session, host=access.authority, extra_headers=headers)
    assert status == 500 and error['code'] == 'studio_shared_search_failed'
    assert 'private relay fault' not in json.dumps(error)
    assert 'private relay fault' in caplog.text and 'Traceback' in caplog.text
    for value in private_values:
        assert value not in caplog.text
        assert value not in json.dumps(error)


@pytest.fixture
def network(monkeypatch):
    class Server:
        def __init__(self, address, handler):
            self.address, self.handler = address, handler
            self.server_port = 8769
            self.header_deadline = 10
            self.body_deadline = 15

    monkeypatch.setattr('bikecraft.selfhost_http.BoundedHTTPServer', Server)
    access = NetworkAccess('0.0.0.0', 'https://bikes.example', 'a-secret-password-at-least-24-chars')
    return make_server(from_geometry(FrameSpec()), 8769, access=access), access


def test_authentication_covers_bootstrap_assets_downloads_and_mutations(network):
    server, access = network
    assert server.address == ('0.0.0.0', 8769)
    for method, path in [('GET', '/'), ('GET', '/api/project'), ('GET', '/studio.js'),
                         ('GET', '/wasm/bikecraft_wasm_bg.wasm'), ('GET', '/download/secret/step'),
                         ('POST', '/api/new')]:
        for credential in (None, 'Basic invalid'):
            headers = {} if credential is None else {'Authorization': credential}
            status, head, body = request(server, method, path, host=access.authority,
                                        extra_headers=headers, raw_response=True)
            assert status == 401
            assert b'WWW-Authenticate: Basic' in head
            assert body == b''


def test_studio_cache_revalidates_entry_and_keeps_authenticated_responses_private(network, monkeypatch):
    server, access = network
    auth = {'Authorization': access.authorization}

    def get(path, headers=None, *, instance=server):
        return request(instance, 'GET', path, host=access.authority,
                       extra_headers=auth if headers is None else headers, raw_response=True)

    def etag(headers):
        return re.search(rb'(?m)^ETag: ([^\r]+)', headers)[1].decode('ascii')

    status, headers, html = get('/')
    assert status == 200 and b'Cache-Control: private, no-cache' in headers
    conditional = {**auth, 'If-None-Match': etag(headers)}
    status, headers, body = get('/', conditional)
    assert status == 304 and not body
    assert b'Content-Length:' not in headers and b'Cache-Control: private, no-cache' in headers
    url = re.search(rb'src="(/_studio/[0-9a-f]{64}/studio.js)"', html)[1].decode()
    assert url.replace('studio.js', 'studio.css').encode() in html
    assert url.replace('studio.js', 'direct-edit.css').encode() in html
    status, headers, asset = get(url)
    assert status == 200 and b'Cache-Control: private, max-age=31536000, immutable' in headers
    assert asset == get('/studio.js')[2]
    assert get(url, {**auth, 'If-None-Match': 'W/' + etag(headers)})[0] == 304
    assert get(url, {'If-None-Match': etag(headers)})[0] == 401
    assert get(url.replace('studio.js', 'api/project'))[0] == 404
    for path in ('/api/project', '/download/secret/step'):
        status, headers, _ = get(path, {**auth, 'If-None-Match': '*'})
        assert status in (200, 404) and b'Cache-Control: no-store' in headers
        assert b'ETag:' not in headers

    # Updating a transitive module changes the deployed URLs and entry ETag,
    # even though the index source and the entry script bytes are identical.
    from bikecraft.studio import ASSETS
    monkeypatch.setitem(ASSETS, '/messages-fr.js', ASSETS['/messages-de.js'])
    upgraded = make_server(from_geometry(FrameSpec()), 8769, access=access)
    status, headers, html = get('/', conditional, instance=upgraded)
    assert status == 200 and etag(headers) != conditional['If-None-Match']
    upgraded_url = re.search(rb'src="(/_studio/[0-9a-f]{64}/studio.js)"', html)[1].decode()
    assert upgraded_url != url
    assert get(upgraded_url, instance=upgraded)[2] == asset
    assert get(url, instance=upgraded)[0] == 404


def test_unversioned_static_assets_support_conditional_get(network):
    server, access = network
    auth = {'Authorization': access.authorization}

    def get(**extra):
        return request(server, 'GET', '/guide.css', host=access.authority,
                       extra_headers={**auth, **extra}, raw_response=True)

    status, headers, body = get()
    assert status == 200 and body and b'Cache-Control: private, no-cache' in headers
    tag = re.search(rb'(?m)^ETag: ([^\r]+)', headers)[1].decode()
    date = re.search(rb'(?m)^Last-Modified: ([^\r]+)', headers)[1].decode()
    for conditional in ({'If-None-Match': f'"old", W/{tag}'}, {'If-Modified-Since': date}):
        status, validated, body = get(**conditional)
        assert status == 304 and not body
        assert tag.encode() in validated and date.encode() in validated
    assert get(**{'If-None-Match': '"old"', 'If-Modified-Since': date})[0] == 200
    assert get(**{'If-Modified-Since': 'invalid'})[0] == 200


def test_valid_password_does_not_bypass_host_origin_or_session_token(network):
    server, access = network
    headers = {'Authorization': access.authorization}
    assert request(server, 'GET', '/api/project', extra_headers=headers, host='evil.example')[0] == 403
    assert request(server, 'GET', '/api/project', host=access.authority,
                   extra_headers={**headers, 'Origin': 'https://evil.example'})[0] == 403
    status, project = request(server, 'GET', '/api/project', host=access.authority, extra_headers=headers)
    assert status == 200 and project['token']
    payload = {'preset': 'road'}
    for token in (None, 'bad-token'):
        assert request(server, 'POST', '/api/new', payload, token=token,
                       host=access.authority, extra_headers=headers)[0] == 403
    assert request(server, 'POST', '/api/new', payload, token=project['token'], host=access.authority,
                   extra_headers={**headers, 'Origin': access.origin})[0] == 200


@pytest.mark.parametrize('origin', ['http://user:pass@bikes.example', 'https://bikes.example/',
                                  'file:///tmp/test', 'http://bikes.example:bad',
                                  'http://bikes.example?test', 'https://bikes.example#test'])
def test_invalid_network_configuration_fails_before_bind(origin):
    with pytest.raises(ValueError):
        NetworkAccess('0.0.0.0', origin, 'x' * 32)


def test_password_required_and_persistent(tmp_path):
    with pytest.raises(ValueError):
        NetworkAccess('0.0.0.0', 'http://127.0.0.1:8769', '')
    path = tmp_path / 'data/studio.password'
    first = password_file(path)
    assert len(first) >= 32 and first == password_file(path)
    assert stat.S_IMODE(path.stat().st_mode) == 0o600
    link = tmp_path / 'link'
    link.symlink_to(path)
    with pytest.raises((ValueError, OSError)):
        password_file(link)


def test_default_server_still_loopback_only(monkeypatch):
    class Server:
        def __init__(self, address, handler):
            self.address, self.handler, self.server_port = address, handler, 8769
    monkeypatch.setattr('bikecraft.studio.ThreadingHTTPServer', Server)
    server = make_server(from_geometry(FrameSpec()), 8769)
    assert server.address == ('127.0.0.1', 8769)
    assert request(server, 'GET', '/', host='bikes.example', raw_response=True)[0] == 403
    assert request(server, 'GET', '/', raw_response=True)[0] == 200


def test_password_file_refuses_public_permissions_and_wrong_owner(tmp_path, monkeypatch):
    import os
    path = tmp_path / 'password'
    password_file(path)
    path.chmod(0o644)
    with pytest.raises(ValueError, match='0600'):
        password_file(path)
    path.chmod(0o600)
    monkeypatch.setattr(os, 'geteuid', lambda: path.stat().st_uid + 1)
    with pytest.raises(ValueError, match='owned'):
        password_file(path)


def test_remote_http_requires_explicit_insecure_override():
    import secrets
    password = secrets.token_urlsafe(32)
    with pytest.raises(ValueError, match='insecure'):
        NetworkAccess('0.0.0.0', 'http://bikes.example', password)
    NetworkAccess('0.0.0.0', 'http://bikes.example', password, allow_insecure_http=True)
    NetworkAccess('0.0.0.0', 'http://127.0.0.1:8769', password)
    with pytest.raises(ValueError, match='random'):
        NetworkAccess('127.0.0.1', 'https://bikes.example', 'x' * 24)


def test_failed_login_budget_is_bounded_and_recovers(network):
    from bikecraft.selfhost import FailedLogins
    server, access = network
    now = [100.0]
    limiter = FailedLogins(limit=2, window=60, clock=lambda: now[0])
    object.__setattr__(access, 'logins', limiter)
    for _ in range(2):
        assert request(server, 'GET', '/', host=access.authority, raw_response=True)[0] == 401
    for _ in range(100):
        assert request(server, 'GET', '/', host=access.authority, raw_response=True)[0] == 429
    assert len(limiter.failures) == 2
    headers = {'Authorization': access.authorization}
    assert request(server, 'GET', '/', host=access.authority, extra_headers=headers, raw_response=True)[0] == 429
    now[0] += 61
    assert request(server, 'GET', '/', host=access.authority, extra_headers=headers, raw_response=True)[0] == 200


@pytest.fixture
def real_network(monkeypatch):
    import secrets
    import threading
    from bikecraft.selfhost_http import BoundedHTTPServer
    monkeypatch.setattr(BoundedHTTPServer, 'max_connections', 2)
    monkeypatch.setattr(BoundedHTTPServer, 'header_deadline', 0.4)
    monkeypatch.setattr(BoundedHTTPServer, 'body_deadline', 0.4)
    access = NetworkAccess('127.0.0.1', 'https://bikes.example', secrets.token_urlsafe(32))
    with make_server(from_geometry(FrameSpec()), 0, access=access) as server:
        worker = threading.Thread(target=server.serve_forever, kwargs={'poll_interval': 0.01})
        worker.start()
        try:
            yield server, access
        finally:
            server.shutdown()
            worker.join(timeout=2)


def socket_closed(connection):
    try:
        return not connection.recv(65536)
    except (ConnectionResetError, BrokenPipeError):
        return True


def test_real_socket_connection_cap_and_header_deadline(real_network):
    import socket
    import time
    server, access = real_network
    held = []
    try:
        for _ in range(2):
            connection = socket.create_connection(server.server_address, timeout=1)
            connection.sendall(b'GET / HTTP/1.1\r\nHost: ')
            held.append(connection)
        deadline = time.monotonic() + 1
        while server._slots._value and time.monotonic() < deadline:
            time.sleep(0.01)
        assert server._slots._value == 0
        with socket.create_connection(server.server_address, timeout=1) as excess:
            assert socket_closed(excess), 'Excess connection must be closed without another worker'
        for connection in held:
            # EOF from the absolute read deadline can also let the parser reject
            # the incomplete Host with 403 before closing. Drain that refusal;
            # a response is not evidence that the connection remained open.
            expires = time.monotonic() + 1
            response = bytearray()
            while True:
                connection.settimeout(max(0.001, expires - time.monotonic()))
                try:
                    chunk = connection.recv(65536)
                except (ConnectionResetError, BrokenPipeError):
                    break
                if not chunk:
                    break
                response.extend(chunk)
                assert len(response) < 65536 and time.monotonic() < expires
            assert not response or response.startswith(b'HTTP/1.0 403 ')

        deadline = time.monotonic() + 1
        while server._slots._value != 2 and time.monotonic() < deadline:
            time.sleep(0.01)
        assert server._slots._value == 2
        import http.client
        client = http.client.HTTPConnection(*server.server_address, timeout=1)
        client.request('GET', '/', headers={'Host':access.authority, 'Authorization':access.authorization})
        assert client.getresponse().status == 200
        client.close()
    finally:
        for connection in held:
            connection.close()


@pytest.mark.parametrize('body', [False, True])
def test_real_socket_trickle_cannot_extend_absolute_deadline(real_network, body):
    import http.client
    import socket
    import time
    server, access = real_network
    if body:
        client = http.client.HTTPConnection(*server.server_address, timeout=5)
        client.request('GET', '/api/project', headers={'Host':access.authority, 'Authorization':access.authorization})
        import json
        token = json.loads(client.getresponse().read())['token']
        client.close()
        initial = (f'POST /api/new HTTP/1.1\r\nHost: {access.authority}\r\n'
                   f'Authorization: {access.authorization}\r\nX-BikeCraft-Token: {token}\r\n'
                   'Content-Length: 1000\r\n\r\n').encode()
    else:
        initial = b'GET / HTTP/1.1\r\nHost: '
    with socket.create_connection(server.server_address, timeout=1) as connection:
        connection.sendall(initial)
        started = time.monotonic()
        while time.monotonic() - started < 0.8:
            try:
                connection.sendall(b'x')
            except (ConnectionResetError, BrokenPipeError):
                break
            time.sleep(0.03)
        # A normal socket timeout would stay alive because bytes arrive every 30ms.
        connection.settimeout(0.3)
        data = b''
        try:
            while chunk := connection.recv(65536):
                data += chunk
        except (ConnectionResetError, BrokenPipeError):
            pass
        assert time.monotonic() - started < 1.2
        if body and data:
            # A client still sending after shutdown(SHUT_RD) can reset the
            # connection before the 422 is delivered. Both are bounded refusals;
            # the hard elapsed-time assertion above still rejects a live trickle.
            assert b'422' in data
    # Neither deadline expiry nor a TCP reset may exhaust the worker slots or
    # disable valid authenticated requests afterward.
    client = http.client.HTTPConnection(*server.server_address, timeout=5)
    client.request('GET', '/api/project', headers={'Host': access.authority,
                                                'Authorization': access.authorization})
    response = client.getresponse()
    assert response.status == 200
    response.read()
    client.close()
    expires = time.monotonic() + 1
    while server._slots._value != 2 and time.monotonic() < expires:
        time.sleep(0.01)
    assert server._slots._value == 2


def test_password_is_read_from_validated_descriptor(tmp_path, monkeypatch):
    import os
    path = tmp_path / 'password'
    original = password_file(path)
    other = tmp_path / 'other'
    other.write_text('attacker-controlled-value')
    real_open = os.open

    def replace_after_open(filename, flags, *args):
        fd = real_open(filename, flags, *args)
        # Swap the pathname after opening. Reading by pathname again would leak
        # the replacement into authentication despite validating the first file.
        path.rename(tmp_path / 'original')
        path.symlink_to(other)
        return fd

    monkeypatch.setattr(os, 'open', replace_after_open)
    assert password_file(path) == original
