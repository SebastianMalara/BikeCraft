"""Pre-bent catalogue stays (#135): transcription, schema and engine parity."""
import copy
import json
import math

import pytest

from bikecraft.catalog import load_catalog
from bikecraft.catalog_schema import Catalog
from bikecraft.models import FrameSpec
from bikecraft.native_runtime import execute as native
from bikecraft.reference_engine import execute as reference
from bikecraft.specifications import from_geometry

# Rows of issue #135, re-read on Columbus Steel Catalogue 2021, PDF pages 28-29:
# code: (L1..L3, R1..R3, angles by bend from the tip, family as printed).
ISSUE_ROWS = {
    'ZON114OV47029': ([150, 330, 420], [230, 230, 230], [7, 15, 15], "29'r"),
    'XCR615560133CR': ([210, 335], [250, 250], [8, 8], 'XCR'),
    'SLF715560133E': ([210, 330], [320, 320], [8, 4], 'Life'),
    'ZON615560133': ([220, 335], [320, 320], [8, 15], 'Zona'),
    'ZON615560133CR': ([210, 335], [250, 250], [8, 8], 'Zona'),
    'ZON615560133E': ([210, 330], [320, 320], [8, 4], 'Zona'),
    'ZON915560133': ([220, 335], [250, 250], [8, 15], 'Zona'),
    'ZON915560133CR': ([210, 335], [250, 250], [8, 8], 'Zona'),
    'ZON915560133E': ([210, 330], [250, 250], [8, 4], 'Zona'),
    'ZON91556029': ([220, 345], [250, 250], [8, 18], "29'r"),
}


def records():
    return {r['code']: r for r in load_catalog()['bent_stays']['records']}


def test_issue_rows_match_the_official_tables():
    rows = records()
    for code, (stations, radii, angles, family) in ISSUE_ROWS.items():
        bends = rows[code]['bends']
        assert [b['from_tip_mm'] for b in bends] == stations
        assert [b['radius_mm'] for b in bends] == radii
        assert [b['angle_deg'] for b in bends] == angles
        assert rows[code]['family'] == family
    # X belongs to the second bend from the tip, Y to the first, Z to the third.
    assert [b['angle_label'] for b in rows['ZON114OV47029']['bends']] == ['Y', 'X', 'Z']
    assert [b['angle_label'] for b in rows['ZON114V10425']['bends']] == ['X']


def test_every_record_is_sourced_and_consistent():
    catalog = load_catalog()
    sources = {s['id']: s for s in catalog['sources']}
    rows = catalog['bent_stays']['records']
    assert len(rows) == 23
    assert sum(r['stay'] == 'seat_stay' for r in rows) == 10
    for row in rows:
        assert row['source_id'] == 'columbus-2023-bent-stays'
        assert [c['source_id'] for c in row['confirmed_by']] == ['columbus-2021']
        assert all(sources[ref]['sha256'] for ref in (row['source_id'], 'columbus-2021'))
        assert row['bend_page'] in (28, 29, 30) and row['section_page'] == (22 if row['stay'] == 'chain_stay' else 23)
        assert row['confirmed_by'][0]['bend_page'] == row['bend_page']
        turns = [b['turn'] for b in row['bends']]
        assert turns == [1, -1, 1][:len(turns)]
        assert row['bends'][-1]['from_tip_mm'] < row['length_mm']


@pytest.mark.parametrize('mutation', [
    lambda c: c['bent_stays']['records'][0].update(source_id='missing'),
    lambda c: c['bent_stays']['records'][0].update(code=c['tubes'][0]['code']),
    lambda c: c['bent_stays']['records'].append(copy.deepcopy(c['bent_stays']['records'][0])),
    lambda c: c['bent_stays']['records'][3]['bends'].reverse(),
    lambda c: c['bent_stays']['records'][0]['bends'][0].update(angle_deg=95),
    lambda c: c['bent_stays']['records'][0]['bends'][0].update(turn=0),
    lambda c: c['bent_stays']['records'][0].update(butt_wall_mm=None),
    lambda c: c['bent_stays']['records'][0].update(unknown=1),
    lambda c: c['bent_stays']['records'][0]['confirmed_by'][0].update(source_id='missing'),
    lambda c: c['bent_stays']['records'][0].update(aliases=[c['bent_stays']['records'][1]['code']]),
])
def test_bad_bent_stays_rejected(mutation):
    data = load_catalog()
    mutation(data)
    with pytest.raises(ValueError):
        Catalog.model_validate(data)


def test_bent_stay_counts_by_source_are_recomputed():
    data = load_catalog()
    assert data['bent_stay_counts_by_source'] == {'columbus-2023-bent-stays': 23}
    data['bent_stay_counts_by_source']['columbus-2023-bent-stays'] = 22
    with pytest.raises(ValueError):
        Catalog.model_validate(data)
    del data['bent_stay_counts_by_source']
    Catalog.model_validate(data)


def test_catalog_without_the_section_stays_valid():
    data = load_catalog()
    del data['bent_stays'], data['bent_stay_counts_by_source']
    Catalog.model_validate(data)


def call(engine, op, payload, ok=True):
    result = engine({'contract_version': 1, 'operation': op, 'payload': payload})
    assert result['ok'] == ok, result
    return result.get('result') if ok else result['errors']


def snapshot(code, cut=0., plane=0.):
    row = records()[code]
    return {'code': code, 'source': f"{row['source_id']} p. {row['bend_page']}",
            'stock_length_mm': row['length_mm'], 'tip_cut_mm': cut, 'plane_deg': plane,
            'bends': [{k: b[k] for k in ('from_tip_mm', 'radius_mm', 'angle_deg', 'turn', 'angle_label')}
                      for b in row['bends']]}


def applied(engine, chain, seat, plane=0., **frame):
    doc = call(engine, 'project.rear_triangle',
               {'document': from_geometry(FrameSpec(**frame)).model_dump(mode='json')})['document']
    cfg = copy.deepcopy(doc['geometry']['rear_triangle'])
    for side in ('left', 'drive'):
        cfg['stays'][f'chain_{side}']['catalog_tube'] = snapshot(*chain, plane)
        cfg['stays'][f'seat_{side}']['catalog_tube'] = snapshot(*seat, plane)
    return doc, cfg


def close(a, b, path=''):
    if isinstance(a, dict):
        assert a.keys() == b.keys(), path
        for key in a:
            close(a[key], b[key], f'{path}/{key}')
    elif isinstance(a, list):
        assert len(a) == len(b), path
        for i, (x, y) in enumerate(zip(a, b)):
            close(x, y, f'{path}/{i}')
    elif isinstance(a, float) or isinstance(b, float):
        assert a == pytest.approx(b, rel=1e-9, abs=1e-7), path
    else:
        assert a == b, path


@pytest.mark.parametrize('plane', [0., 90., -135.])
def test_reference_and_native_fit_identically(plane):
    solved = {}
    for name, engine in (('reference', reference), ('native', native)):
        # The triple 29'r stay needs a long chain stay: its third vertex is 420 mm from the tip.
        doc, cfg = applied(engine, ('ZON114OV47029', 0.), ('ZON615560133CR', 12.), plane, chainstay=500)
        changed = call(engine, 'project.geometry', {'document': doc, 'changes': {'rear_triangle': cfg}})['document']
        solved[name] = call(engine, 'frame.solve', {'document': changed})['rear_triangle']['stays']
    for role in solved['reference']:
        for key in ('catalog_tube', 'segments', 'points', 'length_mm'):
            close(solved['reference'][role][key], solved['native'][role][key], f'{role}/{key}')


@pytest.mark.parametrize('engine', [reference, native], ids=['reference', 'native'])
def test_locked_shape_cuts_and_mirror(engine):
    doc, cfg = applied(engine, ('ZON114OV425133', 0.), ('ZON615560133', 20.))
    changed = call(engine, 'project.geometry', {'document': doc, 'changes': {'rear_triangle': cfg}})['document']
    stays = call(engine, 'frame.solve', {'document': changed})['rear_triangle']['stays']
    left, drive = stays['seat_left'], stays['seat_drive']
    report = left['catalog_tube']
    # Developed path plus both cuts gives the printed stock length.
    assert report['tip_cut_mm'] + left['length_mm'] + report['far_cut_mm'] == pytest.approx(560)
    assert report['used_length_mm'] == pytest.approx(left['length_mm'])
    arcs = [s for s in left['segments'] if s['kind'] == 'arc']
    assert [a['radius_mm'] for a in arcs] == [320, 320]  # joint end first
    assert [math.degrees(a['angle_rad']) for a in arcs] == pytest.approx([15, 8])
    # The first vertex sits L1 - tip cut from the dropout end.
    assert math.dist(left['points'][-2], left['end_mm']) == pytest.approx(220 - 20)
    for a, b in zip(left['points'], drive['points']):
        assert a == pytest.approx([b[0], -b[1], b[2]])
    assert report['issues'] == []
    lo, hi = report['stock_range_mm']
    assert lo == 0 and lo < 20 < hi <= report['tip_cut_range_mm'][1]


@pytest.mark.parametrize('engine', [reference, native], ids=['reference', 'native'])
def test_cut_inside_a_bend_is_rejected_and_short_stock_is_reported(engine):
    doc, cfg = applied(engine, ('ZON114OV425133', 0.), ('ZON615560133', 210.))
    errors = call(engine, 'project.geometry', {'document': doc, 'changes': {'rear_triangle': cfg}}, ok=False)
    assert 'inside catalogue bend Y' in errors[0]['message']
    doc, cfg = applied(engine, ('ZON114OV425133', -8.), ('ZON615560133', 0.))
    changed = call(engine, 'project.geometry', {'document': doc, 'changes': {'rear_triangle': cfg}})['document']
    report = call(engine, 'frame.solve', {'document': changed})['rear_triangle']['stays']['chain_left']['catalog_tube']
    assert {'code': 'stock_short_tip', 'amount_mm': 8.0} in report['issues']
    cfg['stays']['chain_left']['bends'] = [{'fraction': .5, 'offset_y_mm': 5, 'radius_mm': 200}]
    call(engine, 'project.geometry', {'document': doc, 'changes': {'rear_triangle': cfg}}, ok=False)


@pytest.mark.parametrize('engine', [reference, native], ids=['reference', 'native'])
def test_bend_in_the_dropout_plate_is_flagged(engine):
    doc, cfg = applied(engine, ('ZON114OV425133', 100.), ('ZON615560133', 0.))
    # A long plate and a deep tip cut put the first bend inside the plate outline.
    cfg['dropouts']['plate_length_mm'] = 190
    cfg['dropouts']['plate_height_mm'] = 120
    changed = call(engine, 'project.geometry', {'document': doc, 'changes': {'rear_triangle': cfg}})['document']
    report = call(engine, 'frame.solve', {'document': changed})['rear_triangle']['stays']['chain_left']['catalog_tube']
    codes = [issue['code'] for issue in report['issues']]
    assert 'bend_in_dropout' in codes
    assert report['dropout_zone_mm'] > report['tip_straight_mm']


@pytest.mark.parametrize('engine', [reference, native], ids=['reference', 'native'])
def test_catalog_stay_round_trips_unchanged(engine):
    doc, cfg = applied(engine, ('ZON114OV44029', 3.5), ('ZON91556029', 7.25), 90.)
    changed = call(engine, 'project.geometry', {'document': doc, 'changes': {'rear_triangle': cfg}})['document']
    reopened = call(engine, 'document.normalize', {'document': json.loads(json.dumps(changed))})['document']
    stay = reopened['geometry']['rear_triangle']['stays']['seat_drive']
    assert stay['catalog_tube'] == snapshot('ZON91556029', 7.25, 90.)
    assert stay['bends'] == []
    before = call(engine, 'frame.solve', {'document': changed})['rear_triangle']['stays']
    after = call(engine, 'frame.solve', {'document': reopened})['rear_triangle']['stays']
    assert before == after
