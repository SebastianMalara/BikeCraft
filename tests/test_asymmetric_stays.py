"""Different stays per side (#136, #137): document, engine comparisons, exports and STEP."""
import copy
import importlib.util
import json
import math
from pathlib import Path

import pytest

from bikecraft import native_runtime, step_ocp
from bikecraft.catalog import load_catalog
from bikecraft.models import FrameSpec
from bikecraft.native_runtime import execute as native
from bikecraft.rear_triangle import RearTriangle
from bikecraft.reference_engine import execute as reference
from bikecraft.specifications import from_geometry

ROOT = Path(__file__).resolve().parents[1]
requires_native = pytest.mark.skipif(not native_runtime.binary_path().is_file(),
                                     reason='Requires the native core binary')
requires_ocp = pytest.mark.skipif(importlib.util.find_spec('OCP') is None,
                                  reason='Requires the optional OCP dependency')


def call(engine, op, payload, ok=True):
    result = engine({'contract_version': 1, 'operation': op, 'payload': payload})
    assert result['ok'] == ok, result
    return result.get('result') if ok else result['errors']


def snapshot(code, cut=0., plane=0.):
    row = {r['code']: r for r in load_catalog()['bent_stays']['records']}[code]
    return {'code': code, 'source': f"{row['source_id']} p. {row['bend_page']}",
            'stock_length_mm': row['length_mm'], 'tip_cut_mm': cut, 'plane_deg': plane,
            'bends': [{k: b[k] for k in ('from_tip_mm', 'radius_mm', 'angle_deg', 'turn', 'angle_label')}
                      for b in row['bends']]}


def asymmetric(engine):
    """A frame whose two sides differ in section, bends, attachment and catalogue tube."""
    doc = call(engine, 'project.rear_triangle',
               {'document': from_geometry(FrameSpec(chainstay_layout='tubular')).model_dump(mode='json')})['document']
    cfg = copy.deepcopy(doc['geometry']['rear_triangle'])
    cfg['chain_stays_per_side'] = True
    cfg['seat_stays_per_side'] = True
    cfg['stays']['chain_left']['catalog_tube'] = snapshot('ZON114OV425133', 10.)
    drive = cfg['stays']['chain_drive']
    drive.update(diameter_mm=22, wall_mm=1, bends=[
        {'fraction': .45, 'offset_y_mm': -9, 'offset_z_mm': 2, 'radius_mm': 90}])
    drive['end_offset_mm'][1] -= 1
    cfg['stays']['seat_left'].update(diameter_mm=18, wall_mm=.9)
    changed = call(engine, 'project.geometry', {'document': doc, 'changes': {'rear_triangle': cfg}})['document']
    return changed, cfg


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


def test_flags_are_written_only_when_true():
    raw = json.loads((ROOT / 'tests/fixtures/core_contract/v1/bridge_miters.json').read_text())
    rear = raw['geometry']['rear_triangle']
    model = RearTriangle.model_validate(rear)
    assert model.model_dump(mode='json') == rear
    model = RearTriangle.model_validate({**rear, 'chain_stays_per_side': True})
    dumped = model.model_dump(mode='json')
    assert dumped['chain_stays_per_side'] is True and 'seat_stays_per_side' not in dumped
    with pytest.raises(ValueError):
        RearTriangle.model_validate({**rear, 'seat_stays_per_side': 'yes'})


@requires_native
@pytest.mark.parametrize('engine', [reference, native], ids=['reference', 'native'])
def test_the_document_keeps_both_sides_and_the_flags(engine):
    changed, cfg = asymmetric(engine)
    saved = changed['geometry']['rear_triangle']
    assert saved['chain_stays_per_side'] is True and saved['seat_stays_per_side'] is True
    assert saved['stays'] == cfg['stays']
    reopened = call(engine, 'document.normalize', {'document': changed})['document']
    assert reopened['geometry']['rear_triangle'] == saved


@requires_native
def test_reference_and_native_resolve_each_side_identically():
    solved = {}
    for name, engine in (('reference', reference), ('native', native)):
        changed, _ = asymmetric(engine)
        solved[name] = call(engine, 'frame.solve', {'document': changed})['rear_triangle']['stays']
    for role in solved['reference']:
        for key in ('segments', 'points', 'length_mm', 'diameter_mm', 'wall_mm'):
            close(solved['reference'][role][key], solved['native'][role][key], f'{role}/{key}')
        assert ('catalog_tube' in solved['reference'][role]) == ('catalog_tube' in solved['native'][role])
    stays = solved['native']
    # The two sides really differ: catalogue fit on the left, custom bend on the drive.
    assert stays['chain_left']['catalog_tube']['code'] == 'ZON114OV425133'
    assert 'catalog_tube' not in stays['chain_drive']
    assert stays['chain_left']['length_mm'] != pytest.approx(stays['chain_drive']['length_mm'])
    assert stays['seat_left']['diameter_mm'] == 18 and stays['seat_drive']['diameter_mm'] == 16


@requires_native
def test_cut_list_and_construction_table_report_each_side():
    changed, _ = asymmetric(native)
    stays = call(native, 'frame.solve', {'document': changed})['rear_triangle']['stays']
    workshop = call(native, 'frame.workshop', {'document': changed})
    members = {row['id']: row for row in workshop['cutlist']['members']}
    left, drive = members['chainstay_left'], members['chainstay_drive']
    assert left['stock']['code'] == 'ZON114OV425133' and drive['stock'].get('code') is None
    assert left['developed_length_mm'] == pytest.approx(stays['chain_left']['length_mm'])
    assert drive['developed_length_mm'] == pytest.approx(stays['chain_drive']['length_mm'])
    fields = ['chain_stay_tip_cut_mm', 'chain_stay_drive_tip_cut_mm', 'chain_stay_left_length_mm',
              'chain_stay_drive_length_mm', 'seat_stay_left_length_mm', 'seat_stay_drive_length_mm']
    table = call(native, 'studio.construction', {'documents': [changed], 'fields': fields})
    values = dict(zip(fields, table['rows'][0]['values']))
    assert values['chain_stay_tip_cut_mm'] == pytest.approx(stays['chain_left']['catalog_tube']['tip_cut_mm'])
    assert values['chain_stay_drive_tip_cut_mm'] is None
    assert values['chain_stay_left_length_mm'] == pytest.approx(stays['chain_left']['length_mm'], abs=1e-6)
    assert values['chain_stay_drive_length_mm'] == pytest.approx(stays['chain_drive']['length_mm'], abs=1e-6)
    default = call(native, 'studio.construction', {'documents': [changed]})
    assert not any('drive' in field['id'] or 'length' in field['id'] and 'stay' in field['id']
                   for field in default['fields'])


@requires_native
def test_examples_saved_before_open_without_flags():
    for path in sorted((ROOT / 'examples').glob('*.json')):
        raw = json.loads(path.read_text())
        frame = raw.get('frame', raw)
        rear = (frame.get('geometry') or {}).get('rear_triangle') if isinstance(frame, dict) else None
        if not rear:
            continue
        result = native({'contract_version': 1, 'operation': 'document.normalize', 'payload': {'document': raw}})
        if not result['ok']:
            continue
        normalized = result['result']['document']
        normalized = normalized.get('frame', normalized)
        stays = normalized['geometry']['rear_triangle']
        assert 'chain_stays_per_side' not in stays and 'seat_stays_per_side' not in stays, path.name


@requires_ocp
@requires_native
def test_step_exports_each_side_as_its_own_solid(tmp_path):
    changed, _ = asymmetric(native)
    # The catalogue fit on the left is a bent stay like the custom drive bend.
    plan = step_ocp.plan_from_document(changed)
    bodies = {body['name']: body for body in plan['bodies']}
    roles = ['rear_chain_left', 'rear_chain_drive', 'rear_seat_left', 'rear_seat_drive']
    assert set(roles) <= set(bodies)
    report = step_ocp.build_step_from_document(changed, tmp_path / 'asymmetric.step')
    specs = {spec.name: spec for spec in step_ocp.validate_plan(plan)}
    for role in roles:
        measured = report['bodies'][role]
        assert measured['volume_mm3'] == pytest.approx(specs[role].volume_mm3, rel=1e-6)
    volumes = {role: report['bodies'][role]['volume_mm3'] for role in roles}
    assert volumes['rear_chain_left'] != pytest.approx(volumes['rear_chain_drive'], rel=1e-3)
    assert volumes['rear_seat_left'] != pytest.approx(volumes['rear_seat_drive'], rel=1e-3)
    seat = call(native, 'frame.solve', {'document': changed})['rear_triangle']['stays']['seat_left']
    analytic = math.pi * seat['wall_mm'] * (seat['diameter_mm'] - seat['wall_mm']) * seat['length_mm']
    assert volumes['rear_seat_left'] == pytest.approx(analytic, rel=1e-6)

    # Mirrored stays still export two equal solids.
    mirrored = call(native, 'project.rear_triangle',
                    {'document': from_geometry(FrameSpec(chainstay_layout='tubular')).model_dump(mode='json')})['document']
    symmetric = step_ocp.build_step_from_document(mirrored, tmp_path / 'mirrored.step')['bodies']
    assert symmetric['rear_chain_left']['volume_mm3'] == pytest.approx(symmetric['rear_chain_drive']['volume_mm3'])
