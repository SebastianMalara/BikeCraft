import json
import math
import os
from pathlib import Path

import pytest

from bikecraft import native_runtime, reference_engine
from bikecraft.assembly import AssemblyDocument
from bikecraft.solidcraft import build_assembly, compile_assembly


@pytest.fixture(params=[reference_engine.execute, native_runtime.execute], ids=['reference', 'native'])
def core(request):
    def call(operation, payload, error=None):
        response = request.param({'contract_version': 1, 'operation': operation, 'payload': payload})
        if error:
            assert not response['ok'] and error in response['errors'][0]['message'], response
            return None
        assert response['ok'], response
        return response['result']
    return call


def set_mounts(core, document, mounts):
    return core('assembly.accessories', {'document': document, 'mounts': mounts})['document']


def test_straight_tube_patterns_and_edit_persistence(core):
    frame = core('project.new', {'preset': 'road'})['document']
    mounts = [
        {'id': 'water', 'count': 3, 'clock_deg': 0},
        {'id': 'reverse', 'reference': 'end', 'clock_deg': 180, 'distance_mm': 100, 'equipment': 'bosses'},
    ]
    doc = set_mounts(core, frame, mounts)
    solved = core('assembly.solve', {'document': doc})
    host = solved['geometry']['tubes']['down_tube']
    water, reverse = solved['accessories']['mounts']
    assert water['equipment_status'] == 'aligned' and water['thread'] == 'M5'
    assert [b['station_mm'] for b in water['bosses']] == [130, 194, 258]
    assert [b['station_mm'] for b in reverse['bosses']] == pytest.approx([host['length'] - 100, host['length'] - 164])
    tangent = [(b - a) / host['length'] for a, b in zip(host['start'], host['end'])]
    for row, lateral in ((water, 1), (reverse, -1)):
        for boss in row['bosses']:
            expected = [a + d * boss['station_mm'] for a, d in zip(host['start'], tangent)]
            expected[1] += lateral * host['stock']['od'] / 2
            assert boss['base_mm'] == pytest.approx(expected)
            assert boss['face_mm'][1] == pytest.approx(expected[1] + lateral * 6)
    assert math.dist(*[b['face_mm'] for b in water['bosses'][:2]]) == pytest.approx(64)
    assert {p['id'] for p in water['primitives']} == {
        'water_boss_1', 'water_boss_2', 'water_boss_3', 'water_rail', 'water_cage_1', 'water_cage_2', 'water_bottle'}
    updated = core('project.geometry', {'document': doc, 'changes': {'reach': 395}})['document']
    assert updated['accessories'] == doc['accessories']
    assert core('document.normalize', {'document': updated})['document'] == updated
    inventory = core('assembly.solve', {'document': updated})['mass_properties']['inventory']
    assert next(row for row in inventory if row['id'] == 'accessory_mounts')['status'] == 'missing'
    assert 'accessories' not in set_mounts(core, updated, [])


def test_curved_tapered_tube_and_fork_support(core):
    frame = core('project.new', {'preset': 'road'})['document']
    stock = {'source': 'test', 'stock_length_mm': 1000, 'roll_deg': 30,
             'stations': [{'s_mm': s, 'kind': 'oval', 'width_mm': w, 'height_mm': 32, 'wall_mm': 1.2}
                          for s, w in [(0, 40), (1000, 54)]],
             'bends': [{'fraction': .4, 'offset_mm': 35, 'radius_mm': 80}]}
    frame = core('project.geometry', {'document': frame, 'changes': {'tube_overrides': {'down_tube': stock}}})['document']
    forked = core('assembly.front_end', {'document': frame})['document']
    geometry = core('assembly.solve', {'document': forked})['geometry']
    arc = next(piece for piece in geometry['tubing']['down_tube']['path']['segments'] if piece['kind'] == 'arc')
    station = (arc['s0_mm'] + arc['s1_mm']) / 2
    doc = set_mounts(core, forked, [
        {'id': 'arc', 'distance_mm': station, 'clock_deg': 0},
        {'id': 'fork', 'tube': 'fork_right', 'clock_deg': 180, 'reference': 'end', 'distance_mm': 90, 'count': 3, 'equipment': 'cage'},
    ])
    solved = core('assembly.solve', {'document': doc})
    curved, fork = solved['accessories']['mounts']
    assert curved['equipment_status'] == 'incompatible'
    assert curved['max_axis_error_deg'] == pytest.approx(0)
    assert curved['max_center_error_mm'] > .5 and len(curved['primitives']) == 2
    width = 40 + .014 * station
    expected_r = 1 / math.hypot(2 * math.cos(math.pi / 6) / width, 2 * math.sin(math.pi / 6) / 32)
    boss = curved['bosses'][0]
    assert boss['base_mm'][1] == pytest.approx(expected_r)
    assert math.hypot(boss['base_mm'][0] - arc['center_mm'][0], boss['base_mm'][2] - arc['center_mm'][2]) == pytest.approx(80)
    assert fork['equipment_status'] == 'aligned'
    blade = next(p for p in solved['front_end']['primitives'] if p['id'] == 'fork_blade_right')
    assert fork['bosses'][0]['base_mm'][1] == pytest.approx(blade['end_mm'][1] - blade['diameter_mm'] / 2)
    assert not any(p['id'].endswith('_bottle') for p in fork['primitives'])


def test_accessory_transaction_errors(core):
    frame = core('project.new', {'preset': 'road'})['document']
    core('assembly.accessories', {'document': frame, 'mounts': [{'id': 'fork', 'tube': 'fork_left'}]}, 'mounted fork')
    core('assembly.accessories', {'document': frame, 'mounts': [{'id': 'same'}, {'id': 'same'}]}, 'unique IDs')
    doc = set_mounts(core, frame, [{'id': 'limit', 'tube': 'top_tube', 'distance_mm': 450}])
    core('project.geometry', {'document': doc, 'changes': {'reach': 340}}, 'usable tube length')
    assert core('assembly.solve', {'document': doc})['accessories']['mounts'][0]['id'] == 'limit'


def accessory_document():
    frame = native_runtime.run('project.new', {'preset': 'road'})['document']
    return set_mounts(native_runtime.run, frame, [{'id': 'water'}, {
        'id': 'single', 'tube': 'seat_tube', 'clock_deg': 180, 'count': 1, 'equipment': 'bosses',
    }])


def test_accessories_feed_drawing_and_cad():
    doc = accessory_document()
    for view in ('side', 'top'):
        preview = native_runtime.preview(doc, view)
        assert 'data-accessory-part="water_bottle"' in preview['svg']
        assert 'data-accessory-part="single_boss_1"' in preview['svg']
    plan = compile_assembly(AssemblyDocument.model_validate(doc))
    assert plan['assembly']['accessories'] == preview['accessories']
    assert 'accessories_water_cage_1' in json.dumps(plan['commands'])


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
async def test_accessories_solidcraft_build_and_step(tmp_path):
    result = await build_assembly(AssemblyDocument.model_validate(accessory_document()), root=tmp_path)
    validation = json.loads((Path(result['directory']) / 'validation.json').read_text())
    assert len(validation['accessory_checks']) == 7
    assert all(check['passed'] for check in validation['accessory_checks'])
    assert Path(result['step']).read_text().startswith('ISO-10303-21')
