"""Witness immutable revisions, concurrent writes, and public archive channels."""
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
