from collections import Counter
import math
import sqlite3
import pytest
from bikecraft.catalog import get_tube, trimmed_profile, tube_volume, search, load_catalog, export_sqlite
from bikecraft.catalog_schema import Catalog
from bikecraft.models import Tube


def test_all_tubes_consistent_and_sourced():
    c=load_catalog(); sources={s['id'] for s in c['sources']}
    assert len({t['code'] for t in c['tubes']})==len(c['tubes'])
    for row in c['tubes']:
        t=Tube.model_validate(row)
        assert t.source_id in sources
        assert sum(t.lengths)==pytest.approx(t.length)
    for row in c['components']:
        assert set(row['source_ids']) <= sources
        assert row['geometry_status'] in {'metadata_only','published_dimensions_only','published_geometry_only'}


def test_tube_scope_counts_cover_every_source():
    catalog = load_catalog()
    actual = Counter(row['source_id'] for row in catalog['tubes'])
    assert catalog['tube_counts_by_source'] == actual
    assert actual == {
        'columbus-2021': 36,
        'columbus-2024': 1,
        'dedacciai-steel-2025': 6,
        'dedacciai-zero-2017': 14,
        'tubes-133-dedacciai-aluminium-2017': 17,
        'tubes-133-dedacciai-titanium-2024': 9,
        'tubes-133-nominal-round': 21,
        'tubes-133-reynolds-oem-2019': 99,
    }
    catalog['tube_counts_by_source'] = dict(actual, **{'columbus-2021': 31})
    with pytest.raises(ValueError, match='Tube counts must match'):
        Catalog.model_validate(catalog)
    del catalog['tube_counts_by_source']
    Catalog.model_validate(catalog)  # Earlier schema v1 catalogs have no structured counts.


def test_supplier_provenance_and_generic_stock():
    catalog = load_catalog()
    sources = {source['id']: source for source in catalog['sources']}
    for tube in catalog['tubes']:
        source = sources[tube['source_id']]
        if source['tube_supplier'] == 'generic':
            assert not {'url', 'catalog_year', 'catalog_status'} & source.keys()
            assert 'source_page' not in tube
            assert tube['code'].startswith('nominal/')
        else:
            assert source['url'].startswith('https://')
            assert source['catalog_year'] >= 2017
            assert source['catalog_status'] in {'current', 'archived'}
            if source['id'] != 'columbus-2024':
                assert len(source['sha256']) == 64
            assert tube['source_page'] > 0

    assert trimmed_profile(get_tube('nominal/28.6x0.9x650'), 500, 30) == [(0, .9), (500, .9)]
    assert trimmed_profile(get_tube('nominal/28.6x0.9/0.6/0.9x650'), 130, 10) == [
        (0, .9), (70, .9), (110, .6), (130, .6),
    ]


def test_reynolds_and_dedacciai_new_profiles():
    reynolds = get_tube('CX2202')
    assert (reynolds.family, reynolds.od, reynolds.length, reynolds.source_page) == ('853', 28.6, 635, 12)
    assert trimmed_profile(reynolds, 220, 5) == [(0, .8), (120, .8), (195, .6), (220, .6)]
    dedacciai = get_tube('MTO349T103')
    assert (dedacciai.family, dedacciai.od, dedacciai.length, dedacciai.source_page) == ('K-19 Titanium', 34.9, 620, 3)
    assert trimmed_profile(dedacciai, 200) == [(0, .9), (100, .9), (150, .7), (200, .7)]
    with pytest.raises(ValueError, match='stock is too short'):
        trimmed_profile(dedacciai, 600, 21)


def test_known_cut_preserves_butting_stations():
    t=get_tube('ZONL12670')
    assert trimmed_profile(t,500,20)==[(0.,.7),(40.,.7),(80.,.5),(490.,.5),(500,.55)]
    rev=trimmed_profile(t,100,0,True)
    assert rev==[(0,.7),(100,.7)]  # painted-end 60 mm butt is NOT the reversed 120 mm butt.
    assert trimmed_profile(t,100)==[(0,.7),(60,.7),(100,.5)]


def test_spirit_hss_640_retains_painted_end_and_butt_transitions():
    tube = get_tube('SLFG12640')
    assert (tube.od, tube.length, tube.source_page) == (44, 640, 13)
    assert trimmed_profile(tube, 140) == [(0, .6), (50, .6), (90, .45), (140, .45)]
    assert trimmed_profile(tube, 140, reverse=True) == [(0, .6), (140, .6)]


def test_volume_against_independent_numerical_integration():
    t=get_tube('ZONA12750001'); profile=trimmed_profile(t,610,45,True)
    volume=0
    for (x,a),(y,b) in zip(profile,profile[1:]):
        n=1000; dz=(y-x)/n
        for i in range(n):
            wall=a+(b-a)*(i+.5)/n
            volume+=math.pi*((t.od/2)**2-(t.od/2-wall)**2)*dz
    assert tube_volume(t,profile)==pytest.approx(volume,rel=1e-7)


@pytest.mark.parametrize('length,trim',[(700,0),(500,200),(0,0),(-1,0),(100,-1),(float('nan'),0),(100,float('inf'))])
def test_impossible_cuts_rejected(length,trim):
    with pytest.raises(ValueError): trimmed_profile(get_tube('ZONL12670'),length,trim)


def test_database_no_overwrite(tmp_path):
    path = tmp_path / 'catalog.sqlite'
    catalog = load_catalog()
    expected_count = len(catalog['tubes']) + len(catalog['components'])
    result = export_sqlite(path)
    assert result['components'] == expected_count
    with sqlite3.connect(path) as db:
        assert db.execute('select count(*) from components').fetchone()[0] == expected_count
        assert db.execute("select count(*) from components where kind='yoke'").fetchone()[0]==1
    with pytest.raises(ValueError): export_sqlite(path)
    assert {item['id'] for item in search(kind='dropout')} == {
        'paragon-dr0079', 'openframe-dl0009-v02', *(row['id'] for row in _slider_shard()['components'])}


def _slider_shard():
    import json
    from importlib.resources import files
    return json.loads(files('bikecraft').joinpath('data/sliding_dropouts.json').read_text())


def test_slider_catalog_order_digest_and_per_value_evidence():
    import json
    from importlib.resources import files
    from bikecraft.catalog import catalog_manifest
    base = json.loads(files('bikecraft').joinpath('data/catalog.json').read_text())
    shard = _slider_shard()
    for key in ('sources', 'components'):
        base[key].extend(shard[key])
        assert len({row['id'] for row in base[key]}) == len(base[key])
    assert base == load_catalog()
    assert catalog_manifest(base) == catalog_manifest()
    sources = {row['id']: row for row in shard['sources']}
    for row in shard['components']:
        fields = {f'{group}.{k}' for group in ('dimensions_mm', 'interfaces') for k in row[group]}
        fields.update({'material', 'sku', 'mass_g', 'mass_conditions'} & row.keys())
        assert fields == set(row['field_sources'])
        for field in fields:
            refs = row['field_sources'][field]
            assert refs and set(refs) <= set(row['source_ids'])
            if field.startswith('dimensions_mm.') and not any(sources[r]['official'] for r in refs):
                assert row['unofficial_values'][field]['note_only'] is False
    assert all('travel' not in row['dimensions_mm'] for row in shard['components']
               if row['id'].startswith('seido-bt-dh-'))


def test_dedacciai_asymmetric_butting_and_source():
    tube = get_tube('MTQ380B806')
    assert (tube.od, tube.length, tube.source_page) == (38, 780, 6)
    assert trimmed_profile(tube, 260) == [(0, .8), (180, .8), (240, .6), (260, .6)]
    assert trimmed_profile(tube, 260, reverse=True) == [(0, 1), (200, 1), (260, .6)]
    sources = {row['id']:row for row in load_catalog()['sources']}
    assert sources[tube.source_id]['sha256'] == 'fa027ffd6b35edb083bc1b9f49d59e116f961ab69300cce5e115c04505b0640e'


def test_spirit_hss_external_butt_seat_tubes():
    for code, length, middle, end in [
        ('SLFM13520001', 520, 170, 110),
        ('SLFM13580001', 580, 240, 100),
        ('SLFM13635001', 635, 315, 80),
        ('SLFM13710001', 710, 240, 230),
    ]:
        tube = get_tube(code).model_dump(mode="json")
        assert tube['family'] == 'Spirit HSS'
        assert tube['od'] == 31.7
        assert tube['length'] == length
        assert tube['thickness'] == [0.7, 0.5, 0.9]
        assert tube['lengths'] == [160, 40, middle, 40, end]
        assert (tube['source_id'], tube['source_page']) == ('columbus-2021', 18)
