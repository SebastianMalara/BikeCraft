"""Network opt-in must not expose Studio's bootstrap token or bypass its checks."""
import stat

import pytest

from bikecraft.selfhost import NetworkAccess, password_file
from bikecraft.studio import make_server
from bikecraft.models import FrameSpec
from bikecraft.specifications import from_geometry
from test_studio import request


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
