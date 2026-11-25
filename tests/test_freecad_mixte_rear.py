import json
import os
from pathlib import Path

import pytest

from bikecraft.freecad_export import build_freecad, build_freecad_step
from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.native_runtime import run
from bikecraft.rear_triangle_cad import expected_bodies


def test_mixte_export_plan_uses_declared_rear_members():
    doc = json.loads(Path('examples/mixte-rear-stay-study.json').read_text())
    frame = run('document.normalize', {'document': doc})['document']
    resolved = run('frame.solve', {'document': frame, 'space':'ground'})
    rear = resolved['rear_triangle']
    bodies = {body['name']: body for body in make_freecad_plan(doc)['bodies']}
    assert len(bodies) == 12
    assert {name for name in bodies if name.startswith('rear_')} == set(expected_bodies(rear))
    assert {name for name in bodies if name.startswith('extra_')} == {
        'extra_longherone-drive', 'extra_longherone-left',
    }
    for side in ('left', 'drive'):
        segment = rear['stays']['chain_' + side]['segments'][0]
        body = bodies['rear_chain_' + side]
        assert body['start'] == segment['start_mm']
        assert body['end'] == segment['end_mm']
        attachment = bodies['extra_longherone-' + side]['end']
        expected = [a + .65 * (b - a) for a, b in zip(body['start'], body['end'])]
        assert attachment == pytest.approx(expected)
        plate = bodies['rear_dropout_' + side]
        assert plate['origin'][1] == (71 if side == 'left' else -71)
        assert plate['hole_diameter'] == 12

@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_mixte_rear_fcstd_and_step_reopen(tmp_path):
    doc = json.loads(Path('examples/mixte-rear-stay-study.json').read_text())
    frame = run('document.normalize', {'document': doc})['document']
    rear = run('frame.solve', {'document': frame, 'space':'ground'})['rear_triangle']
    native = build_freecad(doc, tmp_path / 'mixte.FCStd')
    for name, expected in expected_bodies(rear).items():
        actual = native['bodies'][name]
        assert actual['volume_mm3'] == pytest.approx(expected['volume_mm3'], rel=1e-6)
        for measured, key in zip(actual['bbox_mm'], ('min', 'max')):
            assert measured == pytest.approx(expected['bbox'][key], abs=1e-6)
    step = build_freecad_step(doc, tmp_path / 'mixte.step')
    assert step['solid_count'] == step['validated_bodies'] == 12
    assert step['matching'] == 'geometry_multiset'
