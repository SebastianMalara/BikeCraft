import math
import sqlite3
import pytest
from bikecraft.catalog import get_tube, trimmed_profile, tube_volume, search, load_catalog, export_sqlite
from bikecraft.models import Tube


def test_all_tubes_consistent_and_sourced():
    c=load_catalog(); sources={s['id'] for s in c['sources']}
    assert len({t['code'] for t in c['tubes']})==len(c['tubes'])==48
    for row in c['tubes']:
        t=Tube.model_validate(row)
        assert t.source_id in sources
        assert sum(t.lengths)==pytest.approx(t.length)
    for row in c['components']:
        assert set(row['source_ids']) <= sources
        assert row['geometry_status'] in {'metadata_only','published_dimensions_only','published_geometry_only'}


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
    assert {item['id'] for item in search(kind='dropout')}=={'paragon-dr0079','openframe-dl0009-v02'}


def test_dedacciai_asymmetric_butting_and_source():
    tube = get_tube('MTQ380B806')
    assert (tube.od, tube.length, tube.source_page) == (38, 780, 6)
    assert trimmed_profile(tube, 260) == [(0, .8), (180, .8), (240, .6), (260, .6)]
    assert trimmed_profile(tube, 260, reverse=True) == [(0, 1), (200, 1), (260, .6)]
    sources = {row['id']:row for row in load_catalog()['sources']}
    assert sources[tube.source_id]['sha256'] == 'fa027ffd6b35edb083bc1b9f49d59e116f961ab69300cce5e115c04505b0640e'
