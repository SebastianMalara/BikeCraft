"""Private, immutable project snapshots shared by the local Studio, CLI and MCP."""
from contextlib import contextmanager
from datetime import datetime, timezone
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import sqlite3
import unicodedata

from .diagnostics import PublicInputError
from . import native_runtime
from .solidcraft import output_root

MAX_DOCUMENT_BYTES = 512_000
MAX_PAGE = 50
MAX_NOTE = 120
MAX_CHANGED_FIELDS = 12
_REVISION = re.compile(r'[0-9a-f]{64}')


class ArchiveNotFound(PublicInputError):
    pass


class ArchiveUnavailable(RuntimeError):
    pass


class MultiUserArchive(ArchiveUnavailable, PublicInputError):
    """Refused with a reason MCP clients may see: it names a fixed file only."""


def _encode(document):
    raw = json.dumps(document, ensure_ascii=False, sort_keys=True,
                     separators=(',', ':'), allow_nan=False).encode('utf-8')
    if len(raw) > MAX_DOCUMENT_BYTES:
        raise PublicInputError('Il progetto supera il limite di 512 kB dell’archivio.')
    return raw


def _revision(raw):
    return hashlib.sha256(raw).hexdigest()


def _entry(row):
    entry = {key: row[key] for key in ('revision', 'name', 'archived_at', 'kind')}
    entry['note'] = row['note']
    entry['changes'] = json.loads(row['changes']) if row['changes'] else None
    return entry


def _note(note):
    """A short human label for the revision; blank means none."""
    if note is None:
        return None
    if (not isinstance(note, str) or len(note) > MAX_NOTE
            or any(unicodedata.category(char) == 'Cc' for char in note)):
        raise PublicInputError(f'An archive note can contain up to {MAX_NOTE} characters, without line breaks or control characters.')
    return note.strip() or None


def _geometry(document):
    frame = document.get('frame', document)
    geometry = frame.get('geometry') if isinstance(frame, dict) else None
    return geometry if isinstance(geometry, dict) else {}


def _scalar(value):
    return value is None or (isinstance(value, (int, float)) and not isinstance(value, bool))


def changed_dimensions(previous_revision, previous, current):
    """Frame dimensions that differ from the previous revision with the same name.

    Numeric top-level geometry fields are listed by key (at most twelve; count
    has the total). other is true when anything else differs, apart from the
    evidence records that accompany a dimension edit. The Rust archive code computes the same summary for Studio.
    """
    before, after = _geometry(previous), _geometry(current)
    fields = []
    for key in sorted(set(before) | set(after)):
        old, new = before.get(key), after.get(key)
        if _scalar(old) and _scalar(new) and old != new:
            fields.append({'field': key, 'before': old, 'after': new})
    changed = {row['field'] for row in fields}

    def rest(document):
        document = {key: value for key, value in document.items() if key != 'evidence'}
        frame = document.get('frame')
        trimmed = {key: value for key, value in _geometry(document).items() if key not in changed}
        if isinstance(frame, dict):
            document['frame'] = {key: value for key, value in frame.items() if key != 'evidence'}
            document['frame']['geometry'] = trimmed
        else:
            document['geometry'] = trimmed
        return document

    return {'against': previous_revision, 'fields': fields[:MAX_CHANGED_FIELDS],
            'count': len(fields), 'other': rest(previous) != rest(current)}


class ProjectArchive:
    def __init__(self, root=None):
        self.path = Path(root if root is not None else output_root()) / 'project-archive-v1.sqlite'

    @contextmanager
    def _database(self, *, create=False):
        if self.path.with_name('studio-multiuser.sqlite').exists():
            raise MultiUserArchive('La cartella contiene un archivio multiutente (studio-multiuser.sqlite): '
                                     'esporta i progetti con la versione che lo gestiva.')
        db = None
        try:
            if create:
                self.path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
                try:
                    fd = os.open(self.path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
                except FileExistsError:
                    pass
                else:
                    os.close(fd)
            if not self.path.exists():
                yield None
                return
            db = sqlite3.connect(self.path, timeout=5)
            db.row_factory = sqlite3.Row
            with db:
                db.execute("""
                    CREATE TABLE IF NOT EXISTS revisions (
                        sequence INTEGER PRIMARY KEY,
                        revision TEXT NOT NULL UNIQUE,
                        name TEXT NOT NULL,
                        name_search TEXT NOT NULL,
                        kind TEXT NOT NULL,
                        archived_at TEXT NOT NULL,
                        document BLOB NOT NULL
                    )
                """)
                # Archives from 1.3 and earlier gain the optional revision metadata in place.
                columns = {row['name'] for row in db.execute('PRAGMA table_info(revisions)')}
                for column in ('note', 'changes'):
                    if column not in columns:
                        try:
                            db.execute(f'ALTER TABLE revisions ADD COLUMN {column} TEXT')
                        except sqlite3.OperationalError as exc:
                            if 'duplicate column' not in str(exc):  # another process migrated first
                                raise
                db.execute("""
                    CREATE TABLE IF NOT EXISTS task_runs (
                        revision TEXT PRIMARY KEY,
                        report BLOB NOT NULL,
                        step BLOB
                    )
                """)
                yield db
        except (OSError, sqlite3.Error) as exc:
            raise ArchiveUnavailable('Archivio locale non disponibile. Riprova.') from exc
        finally:
            if db is not None:
                db.close()

    def save(self, document, note=None):
        """Archive the resolved, normalized document. Repeating a save returns the same entry.

        The optional note and the dimensions changed since the previous revision
        with the same name are stored with a new revision; they are metadata and
        do not change its content fingerprint. A repeated save keeps them as they were.
        """
        if not isinstance(document, dict):
            raise PublicInputError('Il progetto da archiviare deve essere un oggetto JSON.')
        note = _note(note)
        _encode(document)
        normalized = native_runtime.preview(document)['document']
        raw = _encode(normalized)
        revision = _revision(raw)
        frame = normalized.get('frame', normalized)
        name = frame['geometry']['name']
        kind = 'assembly' if 'assembly_version' in normalized else 'frame'
        archived_at = datetime.now(timezone.utc).isoformat(timespec='milliseconds')
        with self._database(create=True) as db:
            db.execute('BEGIN IMMEDIATE')
            previous = db.execute("""
                SELECT revision,document FROM revisions
                WHERE name_search = ? AND kind = ? AND revision != ?
                ORDER BY sequence DESC LIMIT 1
            """, (name.casefold(), kind, revision)).fetchone()
            changes = None
            if previous is not None:
                try:
                    changes = json.dumps(changed_dimensions(previous['revision'], json.loads(previous['document']), normalized),
                                         ensure_ascii=False, sort_keys=True, separators=(',', ':'), allow_nan=False)
                except ValueError:
                    changes = None
            cursor = db.execute("""
                INSERT INTO revisions(revision,name,name_search,kind,archived_at,document,note,changes)
                VALUES(?,?,?,?,?,?,?,?) ON CONFLICT(revision) DO NOTHING
            """, (revision, name, name.casefold(), kind, archived_at, raw, note, changes))
            row = db.execute("SELECT * FROM revisions WHERE revision = ?", (revision,)).fetchone()
            if row['document'] != raw:
                raise ArchiveUnavailable('La revisione archiviata non supera la verifica di integrità.')
            return {'entry': _entry(row), 'created': cursor.rowcount == 1}

    def list(self, query='', limit=20, before=None):
        """List metadata only, newest first. Use next_before for the next page."""
        if not isinstance(query, str) or len(query) > 120:
            raise PublicInputError('La ricerca può contenere fino a 120 caratteri.')
        if type(limit) is not int or not 1 <= limit <= MAX_PAGE:
            raise PublicInputError(f'La pagina deve contenere da 1 a {MAX_PAGE} revisioni.')
        if before is not None and (type(before) is not int or not 1 <= before < 2**63):
            raise PublicInputError('Pagina dell’archivio non valida.')
        with self._database() as db:
            if db is None:
                return {'entries': [], 'next_before': None}
            rows = db.execute("""
                SELECT sequence,revision,name,kind,archived_at,note,changes FROM revisions
                WHERE (? IS NULL OR sequence < ?) AND instr(name_search, ?) > 0
                ORDER BY sequence DESC LIMIT ?
            """, (before, before, query.strip().casefold(), limit + 1)).fetchall()
            return {'entries': [_entry(row) for row in rows[:limit]],
                    'next_before': rows[limit - 1]['sequence'] if len(rows) > limit else None}

    def get(self, revision):
        """Read a snapshot by exact content fingerprint and verify its stored bytes."""
        if not isinstance(revision, str) or not _REVISION.fullmatch(revision):
            raise PublicInputError('Identificatore di revisione non valido.')
        with self._database() as db:
            row = None if db is None else db.execute(
                "SELECT * FROM revisions WHERE revision = ?", (revision,)).fetchone()
        if row is None:
            raise ArchiveNotFound('Revisione non trovata nell’archivio.')
        raw = row['document']
        if not isinstance(raw, bytes) or _revision(raw) != revision:
            raise ArchiveUnavailable('La revisione archiviata non supera la verifica di integrità.')
        try:
            document = json.loads(raw)
        except ValueError as exc:
            raise ArchiveUnavailable('La revisione archiviata non è leggibile.') from exc
        return {'entry': _entry(row), 'document': document}

    def save_task(self, report, step):
        """Atomically archive a run and its optional original STEP."""
        raw = json.dumps(report, ensure_ascii=False, sort_keys=True,
                         separators=(',', ':'), allow_nan=False).encode('utf-8')
        if len(raw) > 2_000_000:
            raise PublicInputError('Task report exceeds the 2 MB archive limit.')
        revision = _revision(raw)
        self._verify_task_asset(report, step)
        with self._database(create=True) as db:
            cursor = db.execute("""
                INSERT INTO task_runs(revision,report,step)
                VALUES(?,?,?) ON CONFLICT(revision) DO NOTHING
            """, (revision, raw, step))
            if not cursor.rowcount:
                stored = db.execute('SELECT report,step FROM task_runs WHERE revision = ?',
                                    (revision,)).fetchone()
                if stored['report'] != raw or stored['step'] != step:
                    raise ArchiveUnavailable('Archived task failed integrity verification.')
        return {'revision': revision, 'created': cursor.rowcount == 1, 'report': report}

    @staticmethod
    def _verify_task_asset(report, step):
        digest = report['step_sha256']
        if step is None:
            if digest is None:
                return
        elif isinstance(step, bytes) and _revision(step) == digest:
            return
        raise ArchiveUnavailable('Archived STEP failed integrity verification.')

    def get_task(self, revision, *, include_step=False):
        """Read a run by its content fingerprint and verify report and STEP bytes."""
        if not isinstance(revision, str) or not _REVISION.fullmatch(revision):
            raise PublicInputError('Invalid task revision.')
        with self._database() as db:
            row = None if db is None else db.execute(
                'SELECT report,step FROM task_runs WHERE revision = ?', (revision,)).fetchone()
        if row is None:
            raise ArchiveNotFound('Task revision not found.')
        raw = row['report']
        if not isinstance(raw, bytes) or _revision(raw) != revision:
            raise ArchiveUnavailable('Archived task failed integrity verification.')
        report = json.loads(raw)
        step = row['step']
        self._verify_task_asset(report, step)
        result = {'revision': revision, 'report': report}
        if include_step and step is not None:
            result['step_base64'] = base64.b64encode(step).decode('ascii')
        return result
