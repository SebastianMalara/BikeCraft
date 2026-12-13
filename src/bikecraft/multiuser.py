"""Accounts, sessions and tenant-scoped project storage for Self-hosted Studio."""
from contextlib import contextmanager, closing
from dataclasses import dataclass
from datetime import datetime, timezone
import hashlib
import hmac
import json
import os
from pathlib import Path
import re
import secrets
import sqlite3
import time
from urllib.parse import quote

from . import native_runtime
from .diagnostics import PublicInputError
from .project_archive import ArchiveNotFound, ArchiveUnavailable, MAX_PAGE, _encode, _note, _revision, changed_dimensions
from .solidcraft import output_root

DATABASE = 'studio-multiuser.sqlite'
SESSION_SECONDS = 12 * 60 * 60
RESET_SECONDS = 30 * 60
TOKEN_SECONDS = 90 * 24 * 60 * 60
PBKDF2_ITERATIONS = 600_000
_USERNAME = re.compile(r'[a-z0-9][a-z0-9_.-]{2,31}')
_SECRET = re.compile(r'[a-f0-9]{64}')
_UNSET = object()
_IDENTIFIER = re.compile(r'[a-f0-9]{32}(?:[a-f0-9]{32})?')

MIGRATIONS = (
    """
    CREATE TABLE users (
        id INTEGER PRIMARY KEY,
        username TEXT NOT NULL UNIQUE,
        salt BLOB NOT NULL,
        password_hash BLOB NOT NULL,
        admin INTEGER NOT NULL CHECK(admin IN (0, 1)),
        enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0, 1))
    );
    CREATE TABLE credentials (
        digest BLOB PRIMARY KEY,
        user_id INTEGER NOT NULL REFERENCES users(id),
        kind TEXT NOT NULL CHECK(kind IN ('session', 'reset', 'mcp')),
        expires REAL NOT NULL
    );
    CREATE INDEX credentials_user ON credentials(user_id, kind);
    CREATE TABLE projects (
        id TEXT PRIMARY KEY,
        owner INTEGER NOT NULL REFERENCES users(id)
    );
    CREATE TABLE revisions (
        sequence INTEGER PRIMARY KEY,
        id TEXT NOT NULL UNIQUE,
        project_id TEXT NOT NULL REFERENCES projects(id),
        digest TEXT NOT NULL,
        name TEXT NOT NULL,
        name_search TEXT NOT NULL,
        kind TEXT NOT NULL,
        archived_at TEXT NOT NULL,
        document BLOB NOT NULL
    );
    CREATE INDEX revisions_project ON revisions(project_id, sequence DESC);
    CREATE TABLE grants (
        project_id TEXT NOT NULL REFERENCES projects(id),
        user_id INTEGER NOT NULL REFERENCES users(id),
        role TEXT NOT NULL CHECK(role IN ('read', 'edit')),
        PRIMARY KEY(project_id, user_id)
    );
    CREATE TABLE profiles (
        user_id INTEGER PRIMARY KEY REFERENCES users(id),
        document BLOB NOT NULL
    );
    CREATE TABLE parts_library (
        singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
        version INTEGER NOT NULL,
        document BLOB NOT NULL
    );
    """,
    # Revision notes and changed dimensions (#162), as in the single-user archive.
    """
    ALTER TABLE revisions ADD COLUMN note TEXT;
    ALTER TABLE revisions ADD COLUMN changes TEXT
    """,
    """
    CREATE TABLE workshop_stock (
        user_id INTEGER PRIMARY KEY REFERENCES users(id),
        version INTEGER NOT NULL,
        document BLOB NOT NULL
    )
    """,
)


class AccessDenied(PublicInputError):
    pass


class Conflict(PublicInputError):
    pass


@dataclass(frozen=True)
class Account:
    id: int
    username: str
    admin: bool


def _username(value):
    name = value.strip().lower() if isinstance(value, str) else ''
    if not _USERNAME.fullmatch(name):
        raise PublicInputError('Use 3–32 letters, digits, dots, underscores or hyphens for the username.')
    return name


def _password(value, *, new=False):
    if (not isinstance(value, str) or not 1 <= len(value) <= 256
            or (new and len(value) < 12)):
        raise PublicInputError('Use a password of 12–256 characters.')
    try:
        return value.encode('utf-8')
    except UnicodeError:
        raise PublicInputError('Invalid password.') from None


def _derive(value, salt):
    return hashlib.pbkdf2_hmac('sha256', value, salt, PBKDF2_ITERATIONS)


def _digest_secret(value):
    if not isinstance(value, str) or not _SECRET.fullmatch(value):
        raise PublicInputError('Invalid credential.')
    return hashlib.sha256(value.encode('ascii')).digest()


def _protect_file(path):
    fd = os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
    os.close(fd)


def _readonly(path):
    return sqlite3.connect('file:' + quote(str(path), safe='/') + '?mode=ro', uri=True, timeout=5)


def _account(row):
    return Account(row['id'], row['username'], bool(row['admin']))


def _entry(row):
    return dict(revision=row['id'], project_id=row['project_id'], name=row['name'],
                archived_at=row['archived_at'], kind=row['kind'], role=row['role'], note=row['note'],
                changes=json.loads(row['changes']) if row['changes'] else None)


class MultiUserStore:
    def __init__(self, root=None, *, clock=time.time):
        self.root = Path(root if root is not None else output_root()).resolve()
        self.path = self.root / DATABASE
        self.clock = clock

    @contextmanager
    def database(self, *, write=False):
        with closing(sqlite3.connect(self.path, timeout=5)) as db:
            db.row_factory = sqlite3.Row
            db.execute('PRAGMA foreign_keys = ON')
            with db:
                db.execute('BEGIN IMMEDIATE' if write else 'BEGIN')
                yield db

    def initialize(self, username=None, password=None):
        """Install the schema and claim the legacy archive in a single transaction."""
        if username is None and not self.path.is_file():
            raise Conflict('Initialize the multi-user data folder with bikecraft users init.')
        self.root.mkdir(parents=True, exist_ok=True, mode=0o700)
        try:
            _protect_file(self.path)
        except FileExistsError:
            pass
        with self.database(write=True) as db:
            version = db.execute('PRAGMA user_version').fetchone()[0]
            if version > len(MIGRATIONS):
                raise Conflict('This data folder requires a newer BikeCraft version.')
            for index in range(version, len(MIGRATIONS)):
                # executescript would implicitly commit a pending transaction.
                for statement in MIGRATIONS[index].split(';'):
                    if statement.strip():
                        db.execute(statement)
                db.execute(f'PRAGMA user_version = {index + 1}')
            if db.execute('SELECT 1 FROM users LIMIT 1').fetchone() is not None:
                if username is not None:
                    raise Conflict('This installation already has an owner.')
                return
            if username is None:
                raise Conflict('Initialize the multi-user data folder with bikecraft users init.')
            owner = self._insert_user(db, username, _password(password, new=True), True)
            legacy = self.root / 'project-archive-v1.sqlite'
            if legacy.is_file():
                with closing(_readonly(legacy)) as source:
                    columns = {row[1] for row in source.execute('PRAGMA table_info(revisions)')}
                    # Archives written since #162 carry a note and a change summary.
                    extra = ','.join(c if c in columns else 'NULL' for c in ('note', 'changes'))
                    for sequence, digest, name, search, kind, archived, raw, note, changes in source.execute(
                        f'SELECT sequence,revision,name,name_search,kind,archived_at,document,{extra} FROM revisions ORDER BY sequence'
                    ):
                        if not _IDENTIFIER.fullmatch(digest) or _revision(raw) != digest:
                            raise ArchiveUnavailable('Legacy project archive failed integrity verification.')
                        project = secrets.token_hex(16)
                        db.execute('INSERT INTO projects VALUES (?,?)', (project, owner.id))
                        db.execute('INSERT INTO revisions(sequence,id,project_id,digest,name,name_search,kind,archived_at,document,note,changes) '
                                   'VALUES (?,?,?,?,?,?,?,?,?,?,?)',
                                   (sequence, digest, project, digest, name, search, kind, archived, raw, note, changes))

    def _insert_user(self, db, username, password, admin):
        name = _username(username)
        salt = secrets.token_bytes(16)
        digest = _derive(password, salt)
        cursor = db.execute('INSERT INTO users(username,salt,password_hash,admin) VALUES (?,?,?,?) '
                            'ON CONFLICT(username) DO NOTHING', (name, salt, digest, int(admin)))
        if not cursor.rowcount:
            raise Conflict('That username is already in use.')
        return Account(cursor.lastrowid, name, admin)

    def _active(self, db, actor, *, admin=False):
        row = db.execute('SELECT * FROM users WHERE id=? AND enabled=1', (actor.id,)).fetchone()
        if row is None or (admin and not row['admin']):
            raise AccessDenied('Access denied.')
        return row

    def create_user(self, username, password, *, actor=None, admin=False):
        with self.database(write=True) as db:
            if actor is not None:
                self._active(db, actor, admin=True)
            return self._insert_user(db, username, _password(password, new=True), admin)

    def users(self, actor):
        with self.database() as db:
            self._active(db, actor, admin=True)
            return [dict(row) for row in db.execute('SELECT username,admin,enabled FROM users ORDER BY username')]

    def _target(self, db, username):
        row = db.execute('SELECT * FROM users WHERE username=?', (_username(username),)).fetchone()
        if row is None:
            raise ArchiveNotFound('Account not found.')
        return row

    def set_enabled(self, actor, username, enabled):
        if type(enabled) is not bool:
            raise PublicInputError('Invalid account status.')
        with self.database(write=True) as db:
            self._active(db, actor, admin=True)
            target = self._target(db, username)
            if not enabled and target['admin'] and not db.execute(
                'SELECT 1 FROM users WHERE admin=1 AND enabled=1 AND id<>?', (target['id'],)
            ).fetchone():
                raise Conflict('Keep at least one active administrator.')
            db.execute('UPDATE users SET enabled=? WHERE id=?', (enabled, target['id']))
            if not enabled:
                self._revoke(db, target['id'])

    def sign_in(self, username, password):
        name, raw = _username(username), _password(password)
        with self.database() as db:
            row = db.execute('SELECT * FROM users WHERE username=?', (name,)).fetchone()
        salt = row['salt'] if row else bytes(16)
        candidate = _derive(raw, salt)
        if not row or not hmac.compare_digest(candidate, row['password_hash']) or not row['enabled']:
            raise AccessDenied('Sign-in failed.')
        secret = secrets.token_hex(32)
        with self.database(write=True) as db:
            active = self._active(db, _account(row))
            if active['password_hash'] != row['password_hash']:
                raise AccessDenied('Sign-in failed.')
            self._issue(db, active['id'], 'session', secret, SESSION_SECONDS)
        return secret

    def _issue(self, db, user, kind, secret, lifetime):
        now = self.clock()
        db.execute('DELETE FROM credentials WHERE expires<=?', (now,))
        if kind != 'session':
            db.execute('DELETE FROM credentials WHERE user_id=? AND kind=?', (user, kind))
        cursor = db.execute('INSERT INTO credentials VALUES (?,?,?,?) ON CONFLICT(digest) DO NOTHING',
                            (_digest_secret(secret), user, kind, now + lifetime))
        if not cursor.rowcount:
            raise Conflict('Generate a new code and retry.')

    def _credential(self, db, secret, kind):
        if not isinstance(secret, str) or not _SECRET.fullmatch(secret):
            return None
        return db.execute('SELECT u.* FROM credentials c JOIN users u ON u.id=c.user_id '
                          'WHERE c.digest=? AND c.kind=? AND c.expires>? AND u.enabled=1',
                          (_digest_secret(secret), kind, self.clock())).fetchone()

    def authenticate(self, secret, kind):
        with self.database() as db:
            row = self._credential(db, secret, kind)
            return _account(row) if row else None

    def sign_out(self, secret):
        with self.database(write=True) as db:
            db.execute("DELETE FROM credentials WHERE digest=? AND kind='session'", (_digest_secret(secret),))

    def _revoke(self, db, user):
        db.execute('DELETE FROM credentials WHERE user_id=?', (user,))

    def _set_password(self, db, user, salt, digest):
        db.execute('UPDATE users SET salt=?,password_hash=? WHERE id=?', (salt, digest, user))
        self._revoke(db, user)

    def change_password(self, actor, current, new):
        old = _password(current)
        with self.database() as db:
            user = self._active(db, actor)
        if not hmac.compare_digest(_derive(old, user['salt']), user['password_hash']):
            raise AccessDenied('Current password is incorrect.')
        salt = secrets.token_bytes(16)
        digest = _derive(_password(new, new=True), salt)
        with self.database(write=True) as db:
            active = self._active(db, actor)
            if active['password_hash'] != user['password_hash']:
                raise AccessDenied('Current password is incorrect.')
            self._set_password(db, actor.id, salt, digest)

    def issue_reset(self, username, code, *, actor=None):
        with self.database(write=True) as db:
            if actor is not None:
                self._active(db, actor, admin=True)
            target = self._target(db, username)
            if not target['enabled']:
                raise AccessDenied('Enable this account before issuing a reset.')
            self._issue(db, target['id'], 'reset', code, RESET_SECONDS)

    def reset_password(self, code, password):
        with self.database() as db:
            if self._credential(db, code, 'reset') is None:
                raise AccessDenied('Reset code is invalid or expired.')
        salt = secrets.token_bytes(16)
        digest = _derive(_password(password, new=True), salt)
        with self.database(write=True) as db:
            user = self._credential(db, code, 'reset')
            if user is None:
                raise AccessDenied('Reset code is invalid or expired.')
            self._set_password(db, user['id'], salt, digest)

    def set_mcp_token(self, actor, token):
        with self.database(write=True) as db:
            self._active(db, actor)
            if token is None:
                db.execute("DELETE FROM credentials WHERE user_id=? AND kind='mcp'", (actor.id,))
            else:
                self._issue(db, actor.id, 'mcp', token, TOKEN_SECONDS)

    def archive(self, actor):
        return UserArchive(self, actor)

    def profile(self, actor, update=_UNSET):
        from .rider import RiderConfiguration
        with self.database(write=update is not _UNSET) as db:
            self._active(db, actor)
            if update is None:
                db.execute('DELETE FROM profiles WHERE user_id=?', (actor.id,))
            elif update is not _UNSET:
                raw = _encode(RiderConfiguration.model_validate(update).model_dump(mode='json'))
                db.execute('INSERT INTO profiles VALUES (?,?) ON CONFLICT(user_id) DO UPDATE SET document=excluded.document',
                           (actor.id, raw))
            row = db.execute('SELECT document FROM profiles WHERE user_id=?', (actor.id,)).fetchone()
            return {'profile': json.loads(row['document']) if row else None}

    def stock(self, actor, update=_UNSET, version=None):
        """One private rack per account. Reject stale tabs before replacing it."""
        writing = update is not _UNSET
        if writing:
            if type(version) is not int or not isinstance(update, list) or len(update) > 500:
                raise PublicInputError('Invalid stock.')
            total = 0
            for row in update:
                if not isinstance(row, list) or len(row) != 4 or not all(isinstance(v, str) for v in row):
                    raise PublicInputError('Invalid stock row.')
                spec, length, qty, location = row
                if (not spec.strip() or max(len(spec.encode()), len(location.encode())) > 80
                        or any(c in spec + location for c in '\r\n') or ';' in location
                        or not re.fullmatch(r'[0-9]+(?:[.][0-9]+)?', length) or not 1 <= float(length) <= 10000
                        or not re.fullmatch(r'[0-9]+', qty) or not 1 <= int(qty) <= 100):
                    raise PublicInputError('Invalid stock row.')
                total += int(qty)
            if total > 500:
                raise PublicInputError('Too many stock pieces.')
        with self.database(write=writing) as db:
            self._active(db, actor)
            row = db.execute('SELECT version, document FROM workshop_stock WHERE user_id=?', (actor.id,)).fetchone()
            current = row['version'] if row else 0
            if writing:
                if version != current:
                    raise Conflict('Stock changed. Reload the rack.')
                db.execute('INSERT INTO workshop_stock VALUES (?,?,?) ON CONFLICT(user_id) '
                           'DO UPDATE SET version=excluded.version, document=excluded.document',
                           (actor.id, current + 1, _encode(update)))
                return {'version': current + 1}
            return {'version': current, 'bikecraft.stock.v1': json.loads(row['document']) if row else []}

    def library(self, actor, update=None, version=None):
        raw = None
        if update is not None:
            if type(version) is not int or version < 0:
                raise PublicInputError('Invalid library version.')
            if not isinstance(update, dict):
                raise PublicInputError('Invalid library.')
            with self.database() as db:
                self._active(db, actor, admin=True)
            raw = _encode(native_runtime.run('component.validate_library', {'library': update})['library'])
        with self.database(write=raw is not None) as db:
            self._active(db, actor, admin=raw is not None)
            row = db.execute('SELECT version, document FROM parts_library WHERE singleton=1').fetchone()
            current = row['version'] if row else 0
            if raw is not None:
                if current != version:
                    raise Conflict('The library changed. Reopen it and try again.')
                current += 1
                db.execute('INSERT INTO parts_library VALUES (1,?,?) ON CONFLICT(singleton) '
                           'DO UPDATE SET version=excluded.version, document=excluded.document', (current, raw))
            return {'version': current, 'library': json.loads(raw or row['document']) if raw or row else None}

    def backup(self, path):
        destination = Path(path)
        _protect_file(destination)
        try:
            with closing(_readonly(self.path)) as source, closing(sqlite3.connect(destination)) as target:
                source.backup(target)
                target.execute('DELETE FROM credentials')
                target.commit()
                target.execute('VACUUM')
        except BaseException:
            destination.unlink(missing_ok=True)
            raise


class UserArchive:
    """All reads and writes resolve membership inside the same transaction."""
    _JOIN = """
        FROM revisions r JOIN projects p ON p.id=r.project_id
        LEFT JOIN grants g ON g.project_id=p.id AND g.user_id=:user
        LEFT JOIN users u ON u.id=p.owner
    """
    _ALLOWED = "(p.owner=:user OR (g.role IS NOT NULL AND u.enabled=1))"
    _ROLE = "CASE WHEN p.owner=:user THEN 'owner' ELSE g.role END AS role"

    def __init__(self, store, actor):
        self.store, self.actor = store, actor

    def _read(self, db, revision):
        if not isinstance(revision, str) or not _IDENTIFIER.fullmatch(revision):
            raise ArchiveNotFound('Revision not found.')
        row = db.execute(f'SELECT r.*, {self._ROLE} {self._JOIN} WHERE r.id=:revision AND {self._ALLOWED}',
                         {'user': self.actor.id, 'revision': revision}).fetchone()
        if row is None:
            raise ArchiveNotFound('Revision not found.')
        return row

    def list(self, query='', limit=20, before=None):
        if (not isinstance(query, str) or len(query) > 120 or type(limit) is not int or not 1 <= limit <= MAX_PAGE
                or (before is not None and (type(before) is not int or not 1 <= before < 2**63))):
            raise PublicInputError('Invalid archive search or page.')
        with self.store.database() as db:
            self.store._active(db, self.actor)
            rows = db.execute(f"""
                SELECT r.id,r.sequence,r.project_id,r.name,r.kind,r.archived_at,r.note,r.changes,{self._ROLE}
                {self._JOIN}
                WHERE {self._ALLOWED} AND (:before IS NULL OR r.sequence<:before)
                    AND instr(r.name_search,:query)>0
                ORDER BY r.sequence DESC LIMIT :limit
            """, dict(user=self.actor.id, before=before, query=query.strip().casefold(), limit=limit + 1)).fetchall()
        return {'entries': [_entry(row) for row in rows[:limit]],
                'next_before': rows[limit - 1]['sequence'] if len(rows) > limit else None}

    def get(self, revision):
        with self.store.database() as db:
            self.store._active(db, self.actor)
            row = self._read(db, revision)
        raw = row['document']
        if not isinstance(raw, bytes) or _revision(raw) != row['digest']:
            raise ArchiveUnavailable('Archived revision failed integrity verification.')
        return {'entry': _entry(row), 'document': json.loads(raw)}

    def save(self, document, revision=None, note=None):
        if not isinstance(document, dict):
            raise PublicInputError('Invalid project document.')
        note = _note(note)
        _encode(document)
        with self.store.database() as db:
            self.store._active(db, self.actor)
            if revision is not None and self._read(db, revision)['role'] == 'read':
                raise AccessDenied('This project is read-only.')
        normalized = native_runtime.preview(document)['document']
        raw = _encode(normalized)
        digest = _revision(raw)
        name = normalized.get('frame', normalized)['geometry']['name']
        kind = 'assembly' if 'assembly_version' in normalized else 'frame'
        now = datetime.now(timezone.utc).isoformat(timespec='milliseconds')
        with self.store.database(write=True) as db:
            self.store._active(db, self.actor)
            if revision is None:
                # Like the single-user archive, saving a document the caller already keeps
                # in one of their own projects returns that revision (note included).
                # Projects shared by other users never count.
                existing = db.execute(
                    'SELECT r.id FROM revisions r JOIN projects p ON p.id=r.project_id '
                    'WHERE p.owner=? AND r.digest=? ORDER BY r.sequence DESC LIMIT 1',
                    (self.actor.id, digest)).fetchone()
                if existing is not None:
                    return {'entry': _entry(self._read(db, existing['id'])), 'created': False}
                project = secrets.token_hex(16)
                db.execute('INSERT INTO projects VALUES (?,?)', (project, self.actor.id))
            else:
                base = self._read(db, revision)
                if base['role'] == 'read':
                    raise AccessDenied('This project is read-only.')
                project = base['project_id']
                head = db.execute('SELECT id,digest FROM revisions WHERE project_id=? ORDER BY sequence DESC LIMIT 1',
                                  (project,)).fetchone()
                if head['digest'] == digest:
                    return {'entry': _entry(self._read(db, head['id'])), 'created': False}
                if head['id'] != revision:
                    raise Conflict('This project changed. Open the latest revision or save a private copy.')
            # Changes since the previous revision with the same name and kind: in this
            # project when appending to it, otherwise among the caller's own projects.
            scope = 'r.project_id=:project' if revision is not None else 'p.owner=:user'
            previous = db.execute(f"""
                SELECT r.id,r.document FROM revisions r JOIN projects p ON p.id=r.project_id
                WHERE {scope} AND r.name_search=:name AND r.kind=:kind AND r.digest<>:digest
                ORDER BY r.sequence DESC LIMIT 1
            """, dict(project=project, user=self.actor.id, name=name.casefold(), kind=kind, digest=digest)).fetchone()
            changes = None
            if previous is not None:
                try:
                    changes = json.dumps(changed_dimensions(previous['id'], json.loads(previous['document']), normalized),
                                         ensure_ascii=False, sort_keys=True, separators=(',', ':'), allow_nan=False)
                except ValueError:
                    changes = None
            new_id = secrets.token_hex(16)
            db.execute('INSERT INTO revisions(id,project_id,digest,name,name_search,kind,archived_at,document,note,changes) '
                       'VALUES (?,?,?,?,?,?,?,?,?,?)',
                       (new_id, project, digest, name, name.casefold(), kind, now, raw, note, changes))
            return {'entry': _entry(self._read(db, new_id)), 'created': True}

    def sharing(self, revision, username=None, role=None):
        if role not in (None, 'read', 'edit', 'remove'):
            raise PublicInputError('Invalid sharing permission.')
        with self.store.database(write=username is not None) as db:
            self.store._active(db, self.actor)
            row = self._read(db, revision)
            if row['role'] != 'owner':
                raise AccessDenied('Only the project owner can manage sharing.')
            project = row['project_id']
            if username is not None:
                target = self.store._target(db, username)
                if target['id'] == self.actor.id or (role != 'remove' and not target['enabled']):
                    raise PublicInputError('Choose an active account other than the project owner.')
                if role == 'remove':
                    db.execute('DELETE FROM grants WHERE project_id=? AND user_id=?', (project, target['id']))
                elif role in ('read', 'edit'):
                    db.execute('INSERT INTO grants VALUES (?,?,?) ON CONFLICT(project_id,user_id) '
                               'DO UPDATE SET role=excluded.role', (project, target['id'], role))
                else:
                    raise PublicInputError('Choose a sharing permission.')
            return {'grants': [dict(grant) for grant in db.execute(
                'SELECT u.username,g.role FROM grants g JOIN users u ON u.id=g.user_id '
                'WHERE g.project_id=? ORDER BY u.username', (project,))]}
