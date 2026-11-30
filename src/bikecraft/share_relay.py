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
import logging
import sys

from .diagnostics import log_failure
from .private_share import HEADER, MAX_SHARE_BYTES, MAX_PROJECT_BYTES, NONCE_BYTES, TAG_BYTES, _decode_key, _key_text, _normalize, _project_bytes

MAX_SHARES = 1000
MAX_STORED_BYTES = 64 * 1024 * 1024
MIN_TTL, MAX_TTL, DEFAULT_TTL = 60, 604800, 86400
_ID = re.compile(r'/v1/shares/([0-9a-f]{32})\Z')
_ARCHIVE_ID = re.compile(r'/v1/archive/([0-9a-f]{32})\Z')
_GRANTS = re.compile(r'/v1/shares/([0-9a-f]{32})/grants\Z')
_GRANT = re.compile(r'/v1/shares/([0-9a-f]{32})/grants/([0-9a-f]{32})\Z')
MAX_GRANTS_PER_SHARE = 32
MAX_ARCHIVE_TITLE = 120
MAX_PUBLIC_SNAPSHOTS = 100
MAX_PUBLIC_BYTES = 32 * 1024 * 1024
_PUBLIC_ID = re.compile(r'/v1/public/([0-9a-f]{32})\Z')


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

    def handle_error(self, request, client_address):
        log_failure(logging.getLogger(__name__), "Share relay request", sys.exception())

    def __init__(self, database: Path, owner_token_file: Path, port: int, archive_token_file: Path | None = None, allow_public_archive: bool = False):
        self.allow_public_archive = allow_public_archive is True
        self.owner_token = _owner_token(Path(owner_token_file))
        self.archive_token = _owner_token(Path(archive_token_file)) if archive_token_file else None
        if self.archive_token and hmac.compare_digest(self.archive_token, self.owner_token):
            raise ValueError('Archive and owner credentials must be different')
        self.database = Path(database)
        fd = os.open(self.database, os.O_CREAT | os.O_WRONLY | os.O_EXCL, 0o600) if not self.database.exists() else None
        if fd is not None:
            os.close(fd)
        with _connect(self.database) as db:
            db.execute('CREATE TABLE IF NOT EXISTS shares (id TEXT PRIMARY KEY, token_hash BLOB NOT NULL, expires_at INTEGER NOT NULL, envelope BLOB NOT NULL)')
            db.execute('CREATE TABLE IF NOT EXISTS archive (share_id TEXT PRIMARY KEY, title TEXT NOT NULL)')
            db.execute('CREATE TABLE IF NOT EXISTS grants (id TEXT PRIMARY KEY, share_id TEXT NOT NULL, token_hash BLOB NOT NULL UNIQUE, created_at INTEGER NOT NULL)')
            db.execute('CREATE TABLE IF NOT EXISTS public_snapshots (id TEXT PRIMARY KEY, title TEXT NOT NULL, created_at INTEGER NOT NULL, digest TEXT NOT NULL, document BLOB NOT NULL)')
            owner_digest = hashlib.sha256(self.owner_token.encode('ascii')).digest()
            if (db.execute('SELECT 1 FROM shares WHERE token_hash=?', (owner_digest,)).fetchone()
                    or db.execute('SELECT 1 FROM grants WHERE token_hash=?', (owner_digest,)).fetchone()):
                raise ValueError('Owner credential must differ from existing read credentials')
            if self.archive_token and db.execute('SELECT 1 FROM shares WHERE token_hash=?',
                    (hashlib.sha256(self.archive_token.encode('ascii')).digest(),)).fetchone():
                raise ValueError('Archive credential must differ from existing read credentials')
            if self.archive_token and db.execute('SELECT 1 FROM grants WHERE token_hash=?',
                    (hashlib.sha256(self.archive_token.encode('ascii')).digest(),)).fetchone():
                raise ValueError('Archive credential must differ from existing grant credentials')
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

    def _archive(self) -> bool:
        token = self._token()
        return bool(self.server.archive_token and token and hmac.compare_digest(token, self.server.archive_token))

    def _empty_request(self) -> bool:
        lengths = self.headers.get_all('Content-Length', [])
        return not self.headers.get_all('Transfer-Encoding', []) and (not lengths or lengths == ['0'])

    def do_POST(self):
        if self.path == '/v1/public':
            return self._publish_public()
        if _GRANTS.fullmatch(self.path):
            return self._create_grant()
        if _ARCHIVE_ID.fullmatch(self.path):
            return self._index_share()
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
        share_id = secrets.token_hex(16)
        with _connect(self.server.database) as db:
            db.execute('BEGIN IMMEDIATE')
            while True:
                token = _key_text(secrets.token_bytes(32))
                token_hash = hashlib.sha256(token.encode('ascii')).digest()
                if (not hmac.compare_digest(token, self.server.owner_token)
                        and (not self.server.archive_token or not hmac.compare_digest(token, self.server.archive_token))
                        and not db.execute('SELECT 1 FROM shares WHERE token_hash=?', (token_hash,)).fetchone()
                        and not db.execute('SELECT 1 FROM grants WHERE token_hash=?', (token_hash,)).fetchone()):
                    break
            db.execute('DELETE FROM grants WHERE share_id IN (SELECT id FROM shares WHERE expires_at <= ?)', (now,))
            db.execute('DELETE FROM archive WHERE share_id IN (SELECT id FROM shares WHERE expires_at <= ?)', (now,))
            db.execute('DELETE FROM shares WHERE expires_at <= ?', (now,))
            count, size = db.execute('SELECT COUNT(*), COALESCE(SUM(length(envelope)), 0) FROM shares').fetchone()
            if count >= MAX_SHARES or size + length > MAX_STORED_BYTES:
                return self._respond(507)
            db.execute('INSERT INTO shares VALUES (?, ?, ?, ?)', (share_id, token_hash, now + ttl, envelope))
        body = json.dumps({'id':share_id, 'read_token':token, 'expires_at':now + ttl}, separators=(',', ':')).encode('ascii')
        return self._respond(201, body, 'application/json')

    def _publish_public(self):
        if not self.server.allow_public_archive or not self._owner():
            return self._respond(404)
        if self.headers.get_all('Transfer-Encoding', []) or self.headers.get_all('Expect', []):
            return self._respond(400)
        lengths = self.headers.get_all('Content-Length', [])
        if len(lengths) != 1 or not re.fullmatch(r'[0-9]{1,7}', lengths[0]):
            return self._respond(400)
        length = int(lengths[0])
        if length > MAX_PROJECT_BYTES + 2048:
            return self._respond(413)
        if length == 0 or self.headers.get_all('Content-Type', []) != ['application/json']:
            return self._respond(400)
        from .native_runtime import NativeCoreError, NativeCoreUnavailable
        try:
            raw = self.rfile.read(length)
            data = json.loads(raw.decode('utf-8')) if len(raw) == length else None
            if (not isinstance(data,dict) or set(data) not in ({'confirm','title','document'}, {'confirm','title','document','require_exact'})
                    or data['confirm'] is not True or ('require_exact' in data and data['require_exact'] is not True)):
                return self._respond(400)
            title = data['title']
            if (not isinstance(title,str) or not title.strip() or len(title)>MAX_ARCHIVE_TITLE
                    or any(ord(c)<32 or ord(c)==127 or 0xD800<=ord(c)<=0xDFFF for c in title)):
                return self._respond(400)
            _project_bytes(data['document'])
            document = _normalize(data['document'])
            if data.get('require_exact') is True and document != data['document']:
                return self._respond(422)
            payload = json.dumps(document,ensure_ascii=False,sort_keys=True,separators=(',', ':'),allow_nan=False).encode('utf-8')
            if len(payload)>MAX_PROJECT_BYTES:
                return self._respond(413)
        except NativeCoreUnavailable:
            return self._respond(503)
        except (NativeCoreError,UnicodeError,ValueError,TypeError,KeyError,RecursionError,OSError,TimeoutError):
            return self._respond(400)
        digest = hashlib.sha256(payload).hexdigest()
        with _connect(self.server.database) as db:
            db.execute('BEGIN IMMEDIATE')
            previous = db.execute(
                'SELECT id,created_at,document FROM public_snapshots WHERE title=? AND digest=? ORDER BY created_at,id LIMIT 1',
                (title, digest),
            ).fetchone()
            if previous:
                snapshot_id, created, stored = previous
                if stored != payload:
                    return self._respond(503)
            else:
                count, total = db.execute(
                    'SELECT COUNT(*),COALESCE(SUM(length(document)),0) FROM public_snapshots',
                ).fetchone()
                if count >= MAX_PUBLIC_SNAPSHOTS or total + len(payload) > MAX_PUBLIC_BYTES:
                    return self._respond(507)
                snapshot_id, created = secrets.token_hex(16), int(time.time())
                db.execute('INSERT INTO public_snapshots VALUES (?,?,?,?,?)',
                           (snapshot_id, title, created, digest, payload))
        result={'id':snapshot_id,'title':title,'created_at':created,'sha256':digest,'bytes':len(payload)}
        return self._respond(201,json.dumps(result,ensure_ascii=False,separators=(',', ':')).encode('utf-8'),'application/json')

    def _create_grant(self):
        match = _GRANTS.fullmatch(self.path)
        if not self._owner() or not self._empty_request():
            return self._respond(404)
        now = int(time.time())
        with _connect(self.server.database) as db:
            db.execute('BEGIN IMMEDIATE')
            row = db.execute('SELECT expires_at FROM shares WHERE id=? AND expires_at>?', (match[1],now)).fetchone()
            if not row:
                return self._respond(404)
            count = db.execute('SELECT COUNT(*) FROM grants WHERE share_id=?', (match[1],)).fetchone()[0]
            if count >= MAX_GRANTS_PER_SHARE:
                return self._respond(507)
            grant_id = secrets.token_hex(16)
            while True:
                token = _key_text(secrets.token_bytes(32))
                digest = hashlib.sha256(token.encode('ascii')).digest()
                if (not hmac.compare_digest(token, self.server.owner_token)
                        and (not self.server.archive_token or not hmac.compare_digest(token, self.server.archive_token))
                        and not db.execute('SELECT 1 FROM shares WHERE token_hash=?', (digest,)).fetchone()
                        and not db.execute('SELECT 1 FROM grants WHERE token_hash=?', (digest,)).fetchone()):
                    break
            db.execute('INSERT INTO grants VALUES (?,?,?,?)', (grant_id,match[1],digest,now))
        body = json.dumps({'id':grant_id,'read_token':token,'expires_at':row[0]}, separators=(',', ':')).encode('ascii')
        return self._respond(201, body, 'application/json')

    def _index_share(self):
        match = _ARCHIVE_ID.fullmatch(self.path)
        if not self.server.archive_token or not self._owner():
            return self._respond(404)
        if self.headers.get_all('Transfer-Encoding', []) or self.headers.get_all('Expect', []):
            return self._respond(400)
        lengths = self.headers.get_all('Content-Length', [])
        if len(lengths) != 1 or not re.fullmatch(r'[0-9]{1,4}', lengths[0]) or int(lengths[0]) > 1024:
            return self._respond(400)
        if self.headers.get_all('Content-Type', []) != ['application/json']:
            return self._respond(415)
        try:
            length = int(lengths[0])
            raw = self.rfile.read(length)
            data = json.loads(raw.decode('utf-8')) if len(raw) == length else None
            title = data.get('title') if isinstance(data, dict) and set(data) == {'title'} else None
            if (not isinstance(title, str) or not title.strip() or len(title) > MAX_ARCHIVE_TITLE
                    or any(ord(c) < 32 or ord(c) == 127 or 0xD800 <= ord(c) <= 0xDFFF for c in title)):
                return self._respond(400)
        except (UnicodeError, ValueError, OSError, TimeoutError):
            return self._respond(400)
        with _connect(self.server.database) as db:
            row = db.execute('SELECT 1 FROM shares WHERE id=? AND expires_at>?', (match[1], int(time.time()))).fetchone()
            if not row:
                return self._respond(404)
            db.execute('INSERT OR REPLACE INTO archive (share_id,title) VALUES (?,?)', (match[1], title))
        return self._respond(204)

    def do_GET(self):
        public_match = _PUBLIC_ID.fullmatch(self.path)
        if self.path == '/v1/public' or public_match:
            if not self.server.allow_public_archive or not self._empty_request():
                return self._respond(404)
            with _connect(self.server.database) as db:
                if public_match:
                    row = db.execute('SELECT document,digest FROM public_snapshots WHERE id=?',(public_match[1],)).fetchone()
                    if not row:
                        return self._respond(404)
                    if not hmac.compare_digest(hashlib.sha256(row[0]).hexdigest(),row[1]):
                        return self._respond(503)
                    return self._respond(200,row[0],'application/json')
                rows = db.execute('SELECT id,title,created_at,digest,length(document) FROM public_snapshots ORDER BY created_at,id').fetchall()
            body=json.dumps({'snapshots':[{'id':i,'title':t,'created_at':c,'sha256':d,'bytes':n} for i,t,c,d,n in rows]},ensure_ascii=False,separators=(',', ':')).encode('utf-8')
            return self._respond(200,body,'application/json')
        grant_match = _GRANTS.fullmatch(self.path)
        if grant_match:
            if not self._owner() or not self._empty_request():
                return self._respond(404)
            with _connect(self.server.database) as db:
                row = db.execute('SELECT expires_at FROM shares WHERE id=? AND expires_at>?', (grant_match[1],int(time.time()))).fetchone()
                if not row:
                    return self._respond(404)
                grants = db.execute('SELECT id,created_at FROM grants WHERE share_id=? ORDER BY created_at,id', (grant_match[1],)).fetchall()
            body = json.dumps({'grants':[{'id':i,'created_at':created,'expires_at':row[0]} for i,created in grants]}, separators=(',', ':')).encode('ascii')
            return self._respond(200,body,'application/json')
        if self.path == '/v1/archive':
            if not self._archive() or not self._empty_request():
                return self._respond(404)
            with _connect(self.server.database) as db:
                rows = db.execute('SELECT s.id,a.title,s.expires_at FROM archive a JOIN shares s ON s.id=a.share_id WHERE s.expires_at>? ORDER BY s.id', (int(time.time()),)).fetchall()
            body = json.dumps({'shares':[{'id':i,'title':t,'expires_at':expiry} for i,t,expiry in rows]}, ensure_ascii=False, separators=(',', ':')).encode('utf-8')
            return self._respond(200, body, 'application/json')
        match = _ID.fullmatch(self.path)
        token = self._token()
        if not match or not token or not self._empty_request():
            return self._respond(404)
        with _connect(self.server.database) as db:
            row = db.execute('SELECT s.token_hash,s.expires_at,s.envelope,EXISTS(SELECT 1 FROM archive a WHERE a.share_id=s.id), EXISTS(SELECT 1 FROM grants g WHERE g.share_id=s.id AND g.token_hash=?) FROM shares s WHERE s.id=?', (hashlib.sha256(token.encode('ascii')).digest(),match[1])).fetchone()
        supplied_hash = hashlib.sha256(token.encode('ascii')).digest()
        expected_hash = row[0] if row else bytes(32)
        valid = hmac.compare_digest(supplied_hash, expected_hash)
        if not row or not (valid or row[4] or (row[3] and self._archive())) or row[1] <= int(time.time()):
            return self._respond(404)
        return self._respond(200, row[2], 'application/octet-stream')

    def do_DELETE(self):
        public_match = _PUBLIC_ID.fullmatch(self.path)
        if public_match:
            if not self.server.allow_public_archive or not self._owner() or not self._empty_request():
                return self._respond(404)
            with _connect(self.server.database) as db:
                db.execute('DELETE FROM public_snapshots WHERE id=?',(public_match[1],))
            return self._respond(204)
        grant_match = _GRANT.fullmatch(self.path)
        if grant_match:
            if not self._owner() or not self._empty_request():
                return self._respond(404)
            with _connect(self.server.database) as db:
                db.execute('DELETE FROM grants WHERE share_id=? AND id=?', (grant_match[1], grant_match[2]))
            return self._respond(204)
        archive_match = _ARCHIVE_ID.fullmatch(self.path)
        if archive_match:
            if not self.server.archive_token or not self._owner() or not self._empty_request():
                return self._respond(404)
            with _connect(self.server.database) as db:
                db.execute('DELETE FROM archive WHERE share_id=?', (archive_match[1],))
            return self._respond(204)
        match = _ID.fullmatch(self.path)
        if not match or not self._owner() or not self._empty_request():
            return self._respond(404)
        with _connect(self.server.database) as db:
            db.execute('DELETE FROM grants WHERE share_id = ?', (match[1],))
            db.execute('DELETE FROM archive WHERE share_id = ?', (match[1],))
            db.execute('DELETE FROM shares WHERE id = ?', (match[1],))
        return self._respond(204)


def create_share_relay(database: Path, owner_token_file: Path, port: int, archive_token_file: Path | None = None, allow_public_archive: bool = False) -> ShareRelay:
    """Create the local relay without starting its blocking serve loop."""
    return ShareRelay(database, owner_token_file, port, archive_token_file, allow_public_archive)


def serve_shared_projects(database: Path, owner_token_file: Path, port: int, archive_token_file: Path | None = None, allow_public_archive: bool = False) -> None:
    """Serve until interrupted; bind only localhost, even behind a TLS proxy."""
    with create_share_relay(database, owner_token_file, port, archive_token_file, allow_public_archive) as server:
        server.serve_forever()
