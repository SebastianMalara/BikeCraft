"""Witness immutable revisions, concurrent writes, and public archive channels."""
import asyncio
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.project_archive import ArchiveNotFound, ArchiveUnavailable, ProjectArchive
from bikecraft.solidcraft import decode_result

FIXTURES = Path('tests/fixtures/core_contract/v1')


def fixture(name='road'):
    return json.loads((FIXTURES / f'{name}.json').read_text())


def test_private_archive_immutable_revisions_and_pagination(tmp_path):
    archive = ProjectArchive(tmp_path / 'archive')
    assert archive.list() == {'entries': [], 'next_before': None}
    assert not archive.path.exists()
    with pytest.raises(ArchiveNotFound):
        archive.get('0' * 64)
    first = fixture()
    first['geometry']['name'] = 'Caffè officina'
    with ThreadPoolExecutor(max_workers=4) as pool:
        saved = list(pool.map(archive.save, [first] * 4))
    assert sum(result['created'] for result in saved) == 1
    original = saved[0]['entry']
    assert all(result['entry'] == original for result in saved)
    original_document = archive.get(original['revision'])['document']
    assert original_document == native_runtime.preview(first)['document']
    raw = json.dumps(original_document, ensure_ascii=False, separators=(',', ':'),
                     sort_keys=True, allow_nan=False).encode('utf-8')
    assert original['revision'] == hashlib.sha256(raw).hexdigest()
    assert original['kind'] == 'frame'
    if os.name == 'posix':
        assert archive.path.stat().st_mode & 0o077 == 0

    edited = native_runtime.run('project.geometry', {
        'document': original_document, 'changes': {'reach': 402},
    })['document']
    newer = archive.save(edited)['entry']
    assert newer['revision'] != original['revision']
    first_page = archive.list('CAFFÈ', limit=1)
    assert first_page['entries'] == [newer]
    unrelated = archive.save(fixture('assembly_flat'))['entry']
    assert unrelated['kind'] == 'assembly'
    second_page = archive.list('CAFFÈ', limit=1, before=first_page['next_before'])
    assert second_page == {'entries': [original], 'next_before': None}
    assert archive.get(original['revision'])['document']['geometry']['reach'] != 402
    assert archive.list('not present')['entries'] == []


def test_archive_refuses_a_folder_with_a_multiuser_database(tmp_path):
    # Its single-user archive is the frozen pre-migration copy: newer revisions would be missing.
    (tmp_path / 'studio-multiuser.sqlite').touch()
    with pytest.raises(ArchiveUnavailable, match='studio-multiuser.sqlite'):
        ProjectArchive(tmp_path).list()


def test_mcp_says_why_it_refuses_a_multiuser_folder(tmp_path, monkeypatch):
    from mcp.server.fastmcp.exceptions import ToolError

    from bikecraft.server import mcp

    monkeypatch.setenv('BIKECRAFT_OUTPUT_DIR', str(tmp_path))
    (tmp_path / 'studio-multiuser.sqlite').touch()
    with pytest.raises(ToolError, match='studio-multiuser.sqlite'):
        asyncio.run(mcp.call_tool('project_archive_list', {}))


def test_archive_rejects_invalid_documents_ids_and_corruption(tmp_path):
    archive = ProjectArchive(tmp_path)
    with pytest.raises(ValueError):
        archive.get('../frame.json')
    with pytest.raises(ValueError):
        archive.list(limit=51)
    with pytest.raises(ValueError):
        archive.list(before=2**63)
    with pytest.raises(native_runtime.NativeCoreError):
        archive.save({'schema_version': 99})
    with pytest.raises(ValueError, match='512 kB'):
        archive.save({'description': 'é' * 260_000})
    assert not archive.path.exists()
    source = fixture()
    revision = archive.save(source)['entry']['revision']
    with sqlite3.connect(archive.path) as db:
        db.execute("UPDATE revisions SET document=? WHERE revision=?", (b'{}', revision))
    with pytest.raises(ArchiveUnavailable, match='integrità'):
        archive.get(revision)
    with pytest.raises(ArchiveUnavailable, match='integrità'):
        archive.save(source)


@pytest.mark.asyncio
async def test_archive_cli_and_mcp_share_a_store(tmp_path):
    env = {**os.environ, 'BIKECRAFT_OUTPUT_DIR': str(tmp_path), 'PYTHONPATH': str(Path('src').resolve())}
    cli = [sys.executable, '-m', 'bikecraft.cli', 'archive']
    saved = json.loads(subprocess.check_output([*cli, 'save', str(FIXTURES / 'road.json')], env=env))
    revision = saved['entry']['revision']
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            listed = await session.call_tool('project_archive_list', {'query': 'strada'})
            assert not listed.isError
            assert decode_result(listed)['entries'] == [saved['entry']]
            replay = await session.call_tool('project_archive_save', {'document': fixture()})
            assert not replay.isError
            assert decode_result(replay) == {'entry': saved['entry'], 'created': False}
            reopened = await session.call_tool('project_archive_get', {'revision': revision})
            assert not reopened.isError
            cli_result = json.loads(subprocess.check_output([*cli, 'get', revision], env=env))
            assert cli_result == decode_result(reopened)['document']


def test_archive_note_and_changed_dimensions_tell_same_name_revisions_apart(tmp_path):
    archive = ProjectArchive(tmp_path)
    first = archive.save(fixture(), note='  First fit  ')['entry']
    assert first['note'] == 'First fit' and first['changes'] is None
    document = archive.get(first['revision'])['document']
    edited = native_runtime.run('project.geometry', {'document': document, 'changes': {'reach': 397}})['document']
    second = archive.save(edited)['entry']
    assert second['name'] == first['name'] and second['note'] is None
    assert second['changes'] == {
        'against': first['revision'], 'count': 1, 'other': False,
        'fields': [{'field': 'reach', 'before': document['geometry']['reach'], 'after': 397.0}]}
    # The note is metadata: the fingerprint is the document's, and a repeated save keeps the entry.
    assert archive.save(edited, note='ignored')['entry'] == second
    assert archive.list()['entries'] == [second, first]
    # Anything else that differs is reported without listing it.
    described = json.loads(json.dumps(edited))
    described['geometry']['top_tube']['trim_start'] = 20.0
    third = archive.save(described, note='Longer trim')['entry']
    assert third['changes'] == {'against': second['revision'], 'count': 0, 'fields': [], 'other': True}
    # Another name starts its own history.
    renamed = native_runtime.run('project.geometry', {'document': edited, 'changes': {'name': 'Strada B'}})['document']
    assert archive.save(renamed)['entry']['changes'] is None


@pytest.mark.parametrize('note', ['x' * 121, 'two\nlines', 'tab\there', 42])
def test_archive_rejects_invalid_notes_before_writing(tmp_path, note):
    archive = ProjectArchive(tmp_path)
    with pytest.raises(ValueError, match='120 characters'):
        archive.save(fixture(), note=note)
    assert not archive.path.exists()


def test_archive_from_an_earlier_release_gains_the_columns_in_place(tmp_path):
    path = tmp_path / 'project-archive-v1.sqlite'
    raw = json.dumps(native_runtime.preview(fixture())['document'], ensure_ascii=False, sort_keys=True,
                     separators=(',', ':'), allow_nan=False).encode('utf-8')
    revision = hashlib.sha256(raw).hexdigest()
    with sqlite3.connect(path) as db:
        db.execute("""CREATE TABLE revisions (sequence INTEGER PRIMARY KEY, revision TEXT NOT NULL UNIQUE,
            name TEXT NOT NULL, name_search TEXT NOT NULL, kind TEXT NOT NULL, archived_at TEXT NOT NULL,
            document BLOB NOT NULL)""")
        db.execute('INSERT INTO revisions(revision,name,name_search,kind,archived_at,document) VALUES(?,?,?,?,?,?)',
                   (revision, 'Strada', 'strada', 'frame', '2026-11-01T12:00:00.000+00:00', raw))
    archive = ProjectArchive(tmp_path)
    old = {'revision': revision, 'name': 'Strada', 'archived_at': '2026-11-01T12:00:00.000+00:00',
           'kind': 'frame', 'note': None, 'changes': None}
    assert archive.list()['entries'] == [old]
    assert archive.get(revision)['entry'] == old
    edited = native_runtime.run('project.geometry', {'document': archive.get(revision)['document'],
                                                     'changes': {'stack': 590}})['document']
    newer = archive.save(edited, note='Taller stack')['entry']
    assert newer['changes']['against'] == revision
    assert [row['field'] for row in newer['changes']['fields']] == ['stack']


@pytest.mark.asyncio
async def test_archive_note_from_cli_and_mcp(tmp_path):
    env = {**os.environ, 'BIKECRAFT_OUTPUT_DIR': str(tmp_path), 'PYTHONPATH': str(Path('src').resolve())}
    cli = [sys.executable, '-m', 'bikecraft.cli', 'archive']
    saved = json.loads(subprocess.check_output([*cli, 'save', str(FIXTURES / 'road.json'), '--note', 'Baseline'], env=env))
    assert saved['entry']['note'] == 'Baseline'
    edited = fixture()
    edited['geometry']['reach'] += 5
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            reply = await session.call_tool('project_archive_save', {'document': edited, 'note': 'Reach +5'})
            assert not reply.isError
            entry = decode_result(reply)['entry']
            assert entry['note'] == 'Reach +5'
            assert entry['changes']['against'] == saved['entry']['revision']
            assert [row['field'] for row in entry['changes']['fields']] == ['reach']
    listed = json.loads(subprocess.check_output([*cli, 'list'], env=env))
    assert [row['note'] for row in listed['entries']] == ['Reach +5', 'Baseline']
