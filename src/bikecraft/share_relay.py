"""Optional localhost-only relay for opaque, authenticated encrypted shares.

Run behind an HTTPS reverse proxy for any remote access. The relay never sees
project decryption keys. Downloads stop at expiry or owner deletion. Expired
rows are pruned on the next accepted upload. Backups, database journals and
upstream proxy logs need separate operational care.
"""
from __future__ import annotations

from contextlib import closing, contextmanager
import hashlib
import hmac
import json
import os
from pathlib import Path
import re
import secrets
import sqlite3
import time
from http.server import BaseHTTPRequestHandler, HTTPServer

from .private_share import HEADER, MAX_SHARE_BYTES, NONCE_BYTES, TAG_BYTES, _decode_key, _key_text

MAX_SHARES = 1000
MAX_STORED_BYTES = 64 * 1024 * 1024
MIN_TTL, MAX_TTL, DEFAULT_TTL = 60, 604800, 86400
_ID = re.compile(r'/v1/shares/([0-9a-f]{32})\Z')


def _owner_token(path: Path) -> str:
    with path.open('rb') as stream:
        raw = stream.read(129)
    if len(raw) > 128:
        raise ValueError('Owner token file is too large')
    try:
        text = raw.decode('ascii').strip()
        _decode_key(text)
    except (ValueError, UnicodeError) as exc:
        raise ValueError('Owner token must be a canonical 32-byte base64url token') from exc
    return text


@contextmanager
def _connect(path: Path):
    with closing(sqlite3.connect(path, timeout=5)) as db:
        db.execute('PRAGMA busy_timeout=5000')
        with db:
            yield db


class ShareRelay(HTTPServer):
    """Single-request-at-a-time server: limits worker and connection resources."""
    allow_reuse_address = True

    def __init__(self, database: Path, owner_token_file: Path, port: int):
        self.owner_token = _owner_token(Path(owner_token_file))
        self.database = Path(database)
        fd = os.open(self.database, os.O_CREAT | os.O_WRONLY | os.O_EXCL, 0o600) if not self.database.exists() else None
        if fd is not None:
            os.close(fd)
        with _connect(self.database) as db:
            db.execute('CREATE TABLE IF NOT EXISTS shares (id TEXT PRIMARY KEY, token_hash BLOB NOT NULL, expires_at INTEGER NOT NULL, envelope BLOB NOT NULL)')
        super().__init__(('127.0.0.1', port), RelayHandler)

    def get_request(self):
        sock, address = super().get_request()
        sock.settimeout(10)
        return sock, address


class RelayHandler(BaseHTTPRequestHandler):
    # Close every response, including rejected bodies, to avoid request ambiguity.
    protocol_version = 'HTTP/1.0'
    server_version = 'BikeCraftRelay'
    sys_version = ''

    def log_message(self, format, *args):
        pass  # Paths, bearer credentials and request details must not enter logs.

    def send_error(self, code, message=None, explain=None):
        self._respond(code)

    def _respond(self, status: int, body: bytes = b'', content_type: str | None = None):
        self.close_connection = True
        self.send_response(status)
        self.send_header('Cache-Control', 'no-store')
        self.send_header('Pragma', 'no-cache')
        self.send_header('X-Content-Type-Options', 'nosniff')
        self.send_header('Connection', 'close')
        self.send_header('Content-Length', str(len(body)))
        if content_type:
            self.send_header('Content-Type', content_type)
        self.end_headers()
        if body:
            self.wfile.write(body)

    def _token(self) -> str:
        headers = self.headers.get_all('Authorization', [])
        if len(headers) != 1 or not headers[0].startswith('Bearer '):
            return ''
        token = headers[0][7:]
        try:
            _decode_key(token)
        except ValueError:
            return ''
        # _decode_key accepts surrounding whitespace for key files; headers do not.
        return token if len(token) == 43 else ''

    def _owner(self) -> bool:
        return hmac.compare_digest(self._token(), self.server.owner_token)

    def _empty_request(self) -> bool:
        lengths = self.headers.get_all('Content-Length', [])
        return not self.headers.get_all('Transfer-Encoding', []) and (not lengths or lengths == ['0'])

    def do_POST(self):
        if self.path != '/v1/shares' or not self._owner():
            return self._respond(404)
        if self.headers.get_all('Transfer-Encoding', []):
            return self._respond(400)
        if self.headers.get_all('Expect', []):
            return self._respond(417)
        lengths = self.headers.get_all('Content-Length', [])
        if len(lengths) != 1 or not re.fullmatch(r'[0-9]{1,7}', lengths[0]):
            return self._respond(400)
        length = int(lengths[0])
        if length > MAX_SHARE_BYTES:
            return self._respond(413)
        if length <= len(HEADER) + NONCE_BYTES + TAG_BYTES:
            return self._respond(400)
        if self.headers.get_all('Content-Type', []) != ['application/octet-stream']:
            return self._respond(415)
        ttls = self.headers.get_all('X-BikeCraft-TTL', [])
        if len(ttls) > 1 or (ttls and not re.fullmatch(r'[0-9]{1,6}', ttls[0])):
            return self._respond(400)
        ttl = int(ttls[0]) if ttls else DEFAULT_TTL
        if not MIN_TTL <= ttl <= MAX_TTL:
            return self._respond(400)
        try:
            envelope = self.rfile.read(length)
        except (TimeoutError, OSError):
            return
        if len(envelope) != length or not envelope.startswith(HEADER):
            return self._respond(400)
        now = int(time.time())
        share_id, token = secrets.token_hex(16), _key_text(secrets.token_bytes(32))
        token_hash = hashlib.sha256(token.encode('ascii')).digest()
        with _connect(self.server.database) as db:
            db.execute('BEGIN IMMEDIATE')
            db.execute('DELETE FROM shares WHERE expires_at <= ?', (now,))
            count, size = db.execute('SELECT COUNT(*), COALESCE(SUM(length(envelope)), 0) FROM shares').fetchone()
            if count >= MAX_SHARES or size + length > MAX_STORED_BYTES:
                return self._respond(507)
            db.execute('INSERT INTO shares VALUES (?, ?, ?, ?)', (share_id, token_hash, now + ttl, envelope))
        body = json.dumps({'id':share_id, 'read_token':token, 'expires_at':now + ttl}, separators=(',', ':')).encode('ascii')
        return self._respond(201, body, 'application/json')

    def do_GET(self):
        match = _ID.fullmatch(self.path)
        token = self._token()
        if not match or not token or not self._empty_request():
            return self._respond(404)
        with _connect(self.server.database) as db:
            row = db.execute('SELECT token_hash, expires_at, envelope FROM shares WHERE id = ?', (match[1],)).fetchone()
        supplied_hash = hashlib.sha256(token.encode('ascii')).digest()
        expected_hash = row[0] if row else bytes(32)
        valid = hmac.compare_digest(supplied_hash, expected_hash)
        if not row or not valid or row[1] <= int(time.time()):
            return self._respond(404)
        return self._respond(200, row[2], 'application/octet-stream')

    def do_DELETE(self):
        match = _ID.fullmatch(self.path)
        if not match or not self._owner() or not self._empty_request():
            return self._respond(404)
        with _connect(self.server.database) as db:
            db.execute('DELETE FROM shares WHERE id = ?', (match[1],))
        return self._respond(204)


def create_share_relay(database: Path, owner_token_file: Path, port: int) -> ShareRelay:
    """Create the local relay without starting its blocking serve loop."""
    return ShareRelay(database, owner_token_file, port)


def serve_shared_projects(database: Path, owner_token_file: Path, port: int) -> None:
    """Serve until interrupted; bind only localhost, even behind a TLS proxy."""
    with create_share_relay(database, owner_token_file, port) as server:
        server.serve_forever()
