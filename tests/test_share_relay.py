"""Exercise the relay over real loopback HTTP, with opaque encrypted shares."""
import hashlib
import http.client
import json
import re
import secrets
import sqlite3
import threading
import time

import pytest

from bikecraft import share_relay
from bikecraft.private_share import HEADER, NONCE_BYTES, TAG_BYTES, _key_text


@pytest.fixture
def relay(tmp_path):
    owner = _key_text(secrets.token_bytes(32))
    keyfile = tmp_path/'owner'
    keyfile.write_text(owner + '\n')
    try:
        server = share_relay.create_share_relay(tmp_path/'relay.sqlite', keyfile, 0)
    except PermissionError:
        pytest.skip('Needs local HTTP loopback bind permission')
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    yield server, owner
    server.shutdown()
    thread.join()
    server.server_close()


def request(server, method, path, token=None, body=None, headers=None):
    h = dict(headers or {})
    if token is not None:
        h['Authorization'] = 'Bearer ' + token
    conn = http.client.HTTPConnection(*server.server_address, timeout=5)
    conn.request(method, path, body=body, headers=h)
    response = conn.getresponse()
    payload = response.read()
    status, result_headers = response.status, dict(response.getheaders())
    conn.close()
    assert result_headers['Cache-Control'] == 'no-store'
    return status, result_headers, payload


def envelope():
    # Relay has no key; random authenticated-ciphertext-shaped bytes suffice.
    return HEADER + secrets.token_bytes(NONCE_BYTES + TAG_BYTES + 40)


def post(server, owner, data=None, ttl='60'):
    return request(server, 'POST', '/v1/shares', owner, data or envelope(),
                   {'Content-Type':'application/octet-stream', 'X-BikeCraft-TTL':ttl})


def test_unexpected_relay_failure_does_not_log_bearer_token(relay, monkeypatch, caplog):
    server, owner = relay

    def fail(self):
        raise RuntimeError(self.headers['Authorization'])

    monkeypatch.setattr(share_relay.RelayHandler, 'do_GET', fail)
    conn = http.client.HTTPConnection(*server.server_address, timeout=5)
    try:
        conn.request('GET', '/v1/public', headers={'Authorization': 'Bearer ' + owner})
        with pytest.raises(http.client.RemoteDisconnected):
            conn.getresponse()
    finally:
        conn.close()
    assert 'Traceback' in caplog.text and 'RuntimeError' in caplog.text
    assert owner not in caplog.text


def test_real_http_retrieval_privileges_and_revocation(relay):
    server, owner = relay
    encrypted = envelope()
    status, _, body = post(server, owner, encrypted)
    assert status == 201
    info = json.loads(body)
    assert re.fullmatch('[0-9a-f]{32}', info['id'])
    assert re.fullmatch('[A-Za-z0-9_-]{43}', info['read_token'])
    assert int(time.time()) + 58 <= info['expires_at'] <= int(time.time()) + 60
    path = '/v1/shares/' + info['id']
    status, headers, data = request(server, 'GET', path, info['read_token'])
    assert status == 200 and data == encrypted and headers['Content-Type'] == 'application/octet-stream'
    wrong = _key_text(secrets.token_bytes(32))
    cases = [request(server, 'GET', path, wrong), request(server, 'GET', path, owner),
             request(server, 'GET', path), request(server, 'GET', '/v1/shares/' + '0'*32, wrong)]
    assert all((s, payload) == (404, b'') for s, _, payload in cases)
    assert request(server, 'DELETE', path, info['read_token'])[0] == 404
    assert request(server, 'DELETE', path, owner)[0] == 204
    assert request(server, 'DELETE', path, owner)[0] == 204
    assert request(server, 'GET', path, info['read_token'])[0] == 404
    assert request(server, 'GET', path + '?token=' + info['read_token'])[0] == 404


def test_expiry_and_token_at_rest(relay):
    server, owner = relay
    _, _, body = post(server, owner)
    info = json.loads(body)
    with sqlite3.connect(server.database) as db:
        digest, data = db.execute('SELECT token_hash, envelope FROM shares').fetchone()
        assert digest == hashlib.sha256(info['read_token'].encode()).digest()
        assert info['read_token'].encode() not in data
        db.execute('UPDATE shares SET expires_at=?', (int(time.time()) - 1,))
    assert request(server, 'GET', '/v1/shares/' + info['id'], info['read_token'])[0] == 404
    assert post(server, owner)[0] == 201
    with sqlite3.connect(server.database) as db:
        assert db.execute('SELECT COUNT(*) FROM shares').fetchone()[0] == 1


def test_input_limits_and_capacity(relay, monkeypatch):
    server, owner = relay
    assert post(server, _key_text(secrets.token_bytes(32)))[0] == 404
    for ttl in ('59', '604801', '-1', '1.5'):
        assert post(server, owner, ttl=ttl)[0] == 400
    assert post(server, owner, b'clear text' * 10)[0] == 400
    assert request(server, 'POST', '/v1/shares', owner, envelope(), {'Content-Type':'text/plain'})[0] == 415
    monkeypatch.setattr(share_relay, 'MAX_SHARES', 1)
    assert post(server, owner)[0] == 201
    assert post(server, owner)[0] == 507


def test_invalid_owner_rejected(tmp_path):
    key = tmp_path/'key'
    key.write_text('bad')
    with pytest.raises(ValueError):
        share_relay.create_share_relay(tmp_path/'db', key, 0)


def test_framing_is_rejected_without_consuming_ambiguous_body(relay):
    import socket
    server, owner = relay
    for extra, expected in [
        ('Content-Length: 100\r\nContent-Length: 100\r\n', b'400'),
        ('Content-Length: 100\r\nTransfer-Encoding: chunked\r\n', b'400'),
        ('Content-Length: 9999999\r\n', b'413'),
        ('Content-Length: 100\r\nExpect: 100-continue\r\n', b'417'),
    ]:
        with socket.create_connection(server.server_address, timeout=5) as sock:
            req = (f'POST /v1/shares HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {owner}\r\n'
                   f'Content-Type: application/octet-stream\r\n{extra}\r\n').encode()
            sock.sendall(req)
            result = sock.recv(4096)
            assert result.split(b'\r\n', 1)[0].split()[1] == expected
            assert b'Cache-Control: no-store' in result
