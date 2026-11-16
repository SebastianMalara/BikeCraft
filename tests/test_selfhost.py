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

    monkeypatch.setattr('bikecraft.studio.ThreadingHTTPServer', Server)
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
    with pytest.raises(ValueError):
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
