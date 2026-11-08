import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys

from bikecraft.catalog import load_catalog, update_catalog_sqlite


def test_candidate_update_checks_sources_before_export(tmp_path):
    catalog = load_catalog()
    content = b'catalog source fixture'
    source = catalog['sources'][0]
    source['sha256'] = hashlib.sha256(content).hexdigest()
    source_path = tmp_path / 'source.bin'
    source_path.write_bytes(content)
    candidate = tmp_path / 'candidate.json'
    candidate.write_text(json.dumps(catalog))
    output = tmp_path / 'catalog.sqlite'
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    command = [sys.executable, '-m', 'bikecraft.cli', 'catalog-update', str(candidate), str(output),
               '--source', source['id'], str(source_path)]
    result = subprocess.run(command, env=env, text=True, capture_output=True)
    assert result.returncode == 0, result.stderr
    report = json.loads(result.stdout)
    assert report['source_check']['verified'][0]['source_id'] == source['id']
    assert len(report['source_check']['unchecked']) == len(catalog['sources']) - 1
    with sqlite3.connect(output) as db:
        assert json.loads(db.execute("select value from manifest where key='catalog'").fetchone()[0]) == report['manifest']
    output.unlink()
    strict = subprocess.run(command + ['--require-all-sources'], env=env, text=True, capture_output=True)
    assert strict.returncode == 2 and not output.exists()
    source_path.write_bytes(b'changed')
    mismatch = subprocess.run(command, env=env, text=True, capture_output=True)
    assert mismatch.returncode == 2 and 'SHA-256' in mismatch.stderr and not output.exists()
    source_path.write_bytes(content)
    again = subprocess.run(command, env=env, text=True, capture_output=True)
    assert again.returncode == 0
    first_bytes = output.read_bytes()
    output.unlink()
    assert subprocess.run(command, env=env, capture_output=True).returncode == 0
    assert output.read_bytes() == first_bytes

def test_strict_update_accepts_every_verified_source(tmp_path):
    catalog = load_catalog()
    sources = {}
    for index, source in enumerate(catalog['sources']):
        content = source['id'].encode('utf-8')
        source['sha256'] = hashlib.sha256(content).hexdigest()
        source_path = tmp_path / f'source-{index}.bin'
        source_path.write_bytes(content)
        sources[source['id']] = source_path

    output = tmp_path / 'catalog.sqlite'
    report = update_catalog_sqlite(output, catalog, sources, require_all_sources=True)
    checked = report['source_check']
    assert [item['source_id'] for item in checked['verified']] == sorted(sources)
    assert checked['unchecked'] == []
    with sqlite3.connect(output) as db:
        assert db.execute('PRAGMA quick_check').fetchone() == ('ok',)
