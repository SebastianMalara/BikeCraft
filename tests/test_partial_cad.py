"""Partial regular frame CAD must disclose the same exclusions in every export."""
import importlib.util
import json
import os
from pathlib import Path

import pytest

from bikecraft import native_runtime, step_ocp
from bikecraft.freecad_export import build_freecad_step
from bikecraft.freecad_plan import make_freecad_plan

ROOT = Path(__file__).resolve().parents[1]
OMITTED = ['sliding_dropouts', 'seat_sleeve', 'seat_sleeve_lower']


def assembly():
    doc = json.loads((ROOT / 'tests/fixtures/core_contract/v1/assembly_flat.json').read_text())
    geometry = doc['frame']['geometry']
    geometry['chainstay_layout'] = 'legacy_yoke'
    rear = json.loads((ROOT / 'examples/mixte-rear-stay-study.json').read_text())['rear_triangle']
    rear['dropouts'].update(mode='slider', slider_min_mm=-5, slider_max_mm=5, slider_position_mm=3)
    geometry['rear_triangle'] = rear
    for key in OMITTED[1:]:
        geometry[key] = dict(length_mm=60, wall_mm=1.5, setback_mm=8, radial_gap_mm=.2)
    return doc


def test_partial_plan_matches_the_solved_stays_and_recovers_fixed_plates():
    doc = assembly()
    for document in (doc, doc['frame']):
        plan = make_freecad_plan(document)
        rust = native_runtime.run('project.cad_plan', {'document': document})
        assert rust['omitted'] == plan['omitted'] == OMITTED
        bodies = {b['name']: b for b in plan['bodies']}
        assert set(bodies) == {b['name'] for b in rust['bodies']}
        assert not any(name.startswith('rear_dropout_') or 'yoke' in name for name in bodies)
        assert 'seat_tube' in bodies
        op = 'assembly.solve' if document is doc else 'frame.solve'
        solved = native_runtime.run(op, {'document': document, 'space': 'ground'})
        rear = solved.get('geometry', solved)['rear_triangle']
        assert bodies['rear_chain_left']['end'] == rear['stays']['chain_left']['segments'][-1]['end_mm']
    g = doc['frame']['geometry']
    del g['seat_sleeve'], g['seat_sleeve_lower']
    g['rear_triangle']['dropouts'].update(mode='fixed', slider_min_mm=0, slider_max_mm=0, slider_position_mm=0)
    plan = make_freecad_plan(doc)
    assert 'omitted' not in plan
    assert {'rear_dropout_left', 'rear_dropout_drive'} <= {b['name'] for b in plan['bodies']}
    g['rear_triangle']['dropouts']['hub_seat_diameter_mm'] = 20
    assert make_freecad_plan(doc)['omitted'] == ['dropout_plates']


@pytest.mark.parametrize('export', [
    pytest.param(step_ocp.build_step_from_document, marks=pytest.mark.skipif(
        importlib.util.find_spec('OCP') is None, reason='Requires OCP')),
    pytest.param(build_freecad_step, marks=pytest.mark.skipif(
        os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1', reason='Requires FreeCAD')),
])
def test_partial_step_preserves_omissions_through_readback(tmp_path, export):
    path = tmp_path / 'partial.step'
    report = export(assembly(), path)
    assert report['omitted'] == OMITTED
    assert report['validated_bodies'] == report['solid_count'] == 27
    assert b'Partial model. Omitted: sliding_dropouts, seat_sleeve, seat_sleeve_lower' in path.read_bytes()
