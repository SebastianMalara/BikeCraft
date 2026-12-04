"""Sourced selection, fit and catalog exports across the drivetrain entry points."""
import copy
import json
from pathlib import Path
import sqlite3

import pytest

from bikecraft import native_runtime
from bikecraft.assembly import load_project
from bikecraft.catalog import catalog_manifest, load_catalog, search
from bikecraft._reference_assembly import resolve_assembly


@pytest.mark.parametrize(('kind', 'model'), [
    ('front_derailleur', 'FD-R9250'), ('rear_derailleur', 'RD-R9250'),
    ('front_derailleur', 'FD-RED-E-E1'), ('rear_derailleur', 'RD-GX-E-B1'),
    ('front_derailleur', 'FD26-13W'), ('rear_derailleur', 'RD25-EK13'),
])
def test_derailleur_provenance_matches_both_sqlite_exports(kind, model):
    records = search(model, kind)
    record = next(row for row in records if row['model'] == model)
    sources = {source['id']: source for source in load_catalog()['sources']}
    for ref in record['field_sources']['drivetrain']:
        assert sources[ref]['url'].startswith('https://')
        assert sources[ref]['title'] and sources[ref]['page_numbering']
        assert sources[ref].get('catalog_year') or 'year not stated' in sources[ref]['page_numbering']
    for path in sorted(Path('data').glob('components-v0.*.sqlite')):
        with sqlite3.connect(path) as db:
            assert json.loads(db.execute('SELECT data FROM components WHERE id = ?', (record['id'],)).fetchone()[0]) == record
            assert json.loads(db.execute('SELECT value FROM manifest WHERE key = ?', ('catalog',)).fetchone()[0]) == catalog_manifest()


def test_derailleur_selection_and_fit_round_trip():
    original = json.loads(Path('examples/gravel-drivetrain.json').read_text())
    payload = {'document': original, 'slot': 'rear_derailleur', 'snapshot': {'id': 'shimano-rd-r9250'}}
    result = native_runtime.run('component.catalog_apply', payload)
    drive = result['document']['drivetrain']
    assert drive['rear_derailleur']['guide_teeth'] == 11
    assert result['fit']['checks']['mount']['status'] == 'unknown'
    assert result['fit']['manufacturer_geometry_status'] == 'unknown'
    document = copy.deepcopy(result['document'])
    document['drivetrain']['catalog']['rear_derailleur_mount'] = 'full_mount_udh'
    solved = native_runtime.run('assembly.solve', {'document': document})['drivetrain']['catalog']
    assert solved['rear_derailleur']['checks']['mount']['status'] == 'incompatible'
    assert solved['rear_derailleur']['checks']['rear_speeds']['status'] == 'incompatible'
    reopened = load_project(json.loads(json.dumps(document)))
    assert reopened.drivetrain.catalog.rear_derailleur_id == 'shimano-rd-r9250'
    assert resolve_assembly(reopened)['drivetrain']['catalog'] == solved
