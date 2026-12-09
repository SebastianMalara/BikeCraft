"""Sourced cassette and chainring-set coverage: sequences, interfaces and provenance."""
from collections import Counter
import json
from pathlib import Path
import re
import sqlite3

import pytest

from bikecraft.catalog import catalog_manifest, load_catalog, search


def _records(kind):
    return [row for row in load_catalog()['components'] if row['kind'] == kind and 'drivetrain' in row]


def _sources():
    return {source['id']: source for source in load_catalog()['sources']}


def test_cassette_sequences_match_speeds_range_and_interfaces():
    cassettes = _records('cassette')
    assert len(cassettes) >= 300
    for row in cassettes:
        teeth = row['drivetrain']['cassette_teeth']
        assert len(teeth) == row['drivetrain'].get('rear_speeds', len(teeth)), row['id']
        assert all(a < b for a, b in zip(teeth, teeth[1:])), row['id']
        assert 8 <= len(teeth) <= 13, row['id']
        assert row['interfaces']['sprocket_teeth'] == ','.join(map(str, teeth)), row['id']
        assert row['interfaces']['speeds'] == str(len(teeth)), row['id']
        assert f'{teeth[0]}–{teeth[-1]}T' in row['variant'], row['id']
    speeds = Counter(len(row['drivetrain']['cassette_teeth']) for row in cassettes)
    assert set(speeds) == set(range(8, 14))


def test_chainring_sets_state_combination_difference_and_mount():
    sets = _records('crankset')
    assert len(sets) >= 300
    for row in sets:
        teeth = [int(value) for value in re.findall(r'\d+', row['interfaces']['chainring_combination'])]
        assert row['interfaces']['chainring_combination'] == '-'.join(map(str, teeth)) + 'T', row['id']
        assert all(a > b for a, b in zip(teeth, teeth[1:])), row['id']
        assert row['drivetrain']['front_speeds'] == len(teeth), row['id']
        if len(teeth) > 1:
            assert row['interfaces']['front_difference_teeth'] == str(teeth[0] - teeth[-1]), row['id']
        else:
            assert 'front_difference_teeth' not in row['interfaces'], row['id']
    # Campagnolo prints no bolt circle for Ultra-Torque/Power-Torque chainrings; those stay without a mount.
    assert sum('chainring_mount' in row['interfaces'] for row in sets) / len(sets) > 0.85
    assert {len(re.findall(r'\d+', row['interfaces']['chainring_combination'])) for row in sets} == {1, 2, 3}


@pytest.mark.parametrize('brand', ['Shimano', 'SRAM', 'Campagnolo', 'microSHIFT', 'SunRace', 'Garbaruk',
                                   'e*thirteen', 'Classified', 'Rotor'])
def test_every_listed_maker_has_cassettes(brand):
    assert any(row['brand'] == brand for row in _records('cassette'))


@pytest.mark.parametrize('brand', ['Shimano', 'SRAM', 'Campagnolo', 'Rotor', 'microSHIFT', 'TRP',
                                   'Wolf Tooth', 'Praxis', 'Race Face', 'absoluteBLACK'])
def test_every_listed_maker_has_chainring_sets(brand):
    assert any(row['brand'] == brand for row in _records('crankset'))


def test_chainring_speed_ranges_keep_the_printed_list():
    for row in _records('crankset'):
        printed = row['interfaces'].get('speeds')
        rear = row['drivetrain'].get('rear_speeds')
        if printed is None:
            assert rear is None, row['id']
            continue
        values = [int(value) for value in re.findall(r'\d+', printed)]
        if rear is None:
            # Rings sold for several speeds keep the printed list ("10/11/12") and no single rear count.
            assert len(set(values)) > 1, row['id']
        else:
            assert rear in values, row['id']


def test_every_value_is_traceable_and_unofficial_values_are_marked():
    sources = _sources()
    for row in _records('cassette') + _records('crankset'):
        assert set(row['source_ids']) <= sources.keys()
        for field, refs in row['field_sources'].items():
            assert refs and set(refs) <= set(row['source_ids']), (row['id'], field)
            assert all(sources[ref]['url'].startswith('https://') for ref in refs)
        unofficial = {ref for ref in row['source_ids'] if sources[ref].get('official') is False}
        if unofficial:
            cited = {c['source_id'] for value in row['unofficial_values'].values() for c in value['citations']}
            assert unofficial <= cited, row['id']
        if 'mass_g' in row:
            assert row['mass_conditions'] and all(sources[ref].get('official') is not False
                                                   for ref in row['field_sources']['mass_g'])


def test_shimano_handbook_values_are_transcribed():
    xtr = search('shimano-cs-m9200-12-9-45', kind='cassette')[0]
    assert xtr['drivetrain']['cassette_teeth'] == [9, 11, 13, 15, 17, 19, 21, 24, 28, 33, 39, 45]
    assert xtr['interfaces']['freehub'] == 'Shimano Micro Spline' and xtr['mass_g'] == 327
    source = _sources()[xtr['field_sources']['interfaces.sprocket_teeth'][0]]
    assert source['url'].endswith('2026-2027_Specifications_v030_en.pdf#page=56')
    ring = search('shimano-fc-r9200-50-34', kind='crankset')[0]
    assert ring['interfaces']['front_difference_teeth'] == '16'
    assert ring['interfaces']['chainring_mount'] == '110 mm P.C.D., 4 arms'


def test_sqlite_snapshots_carry_the_expanded_catalog():
    catalog = load_catalog()
    expected = Counter(row['kind'] for row in catalog['components'] if row['kind'] in ('cassette', 'crankset'))
    for path in sorted(Path('data').glob('components-v0.*.sqlite')):
        with sqlite3.connect(path) as db:
            manifest = json.loads(db.execute('SELECT value FROM manifest WHERE key = ?', ('catalog',)).fetchone()[0])
            assert manifest == catalog_manifest()
            counts = dict(db.execute("SELECT kind, COUNT(*) FROM components WHERE kind IN ('cassette', 'crankset') "
                                     'GROUP BY kind').fetchall())
            assert counts == expected
