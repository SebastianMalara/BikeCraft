"""The generic dropout plate profile (#239): Rust core, Python mirror and CAD adapters."""
import copy
import json
import math
import os
from pathlib import Path

import pytest

from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.models import FrameSpec
from bikecraft.native_runtime import run
from bikecraft.rear_triangle import Dropouts, plate_holes, resolve_dropouts
from bikecraft.rear_triangle_cad import dropout_commands, expected_bodies

EXAMPLE = Path('examples/rear-chain-braced-study.json')
FITTINGS = {
    'hanger': {'x_mm': -6.0, 'z_mm': -30.0, 'length_mm': 16.0, 'height_mm': 18.0, 'hole_diameter_mm': 10.0},
    'eyelets': [{'x_mm': -22.0, 'z_mm': 20.0, 'diameter_mm': 5.0}],
}


def document(fittings=FITTINGS):
    doc = json.loads(EXAMPLE.read_text())
    if fittings is not None:
        doc['rear_triangle']['dropouts'].update(plate_length_mm=67.0, plate_height_mm=78.0,
                                               fittings=copy.deepcopy(fittings))
    return doc


def solved(doc):
    frame = run('document.normalize', {'document': doc})['document']
    return run('frame.solve', {'document': frame, 'space': 'ground'})['rear_triangle']['dropouts']


@pytest.mark.parametrize('fittings', [None, FITTINGS])
def test_python_mirror_resolves_the_same_plate_profile(fittings):
    doc = document(fittings)
    rust = solved(doc)
    spec = Dropouts.model_validate(doc['rear_triangle']['dropouts'])
    python = resolve_dropouts(spec, rust['rear_axle_mm'], rust['old_mm'])
    assert python.get('fittings') == rust.get('fittings')
    assert ('fittings' in rust) == (fittings is not None)
    assert [h['role'] for h in plate_holes(rust, 'drive')] == (['axle'] if fittings is None else ['axle', 'eyelet', 'hanger'])
    assert [h['role'] for h in plate_holes(rust, 'left')] == (['axle'] if fittings is None else ['axle', 'eyelet'])


@pytest.mark.parametrize('change, message', [
    ({'hanger': {**FITTINGS['hanger'], 'z_mm': -40.0}}, 'Hanger area must lie on the dropout plate'),
    ({'eyelets': [{'x_mm': 6.0, 'z_mm': 0.0, 'diameter_mm': 5.0}]}, 'Fitting hole must clear the axle hole'),
    ({'eyelets': [{'x_mm': -31.0, 'z_mm': 20.0, 'diameter_mm': 5.0}]}, 'Fitting hole must lie inside the dropout plate'),
])
def test_rust_and_python_reject_the_same_fittings(change, message):
    fittings = {**FITTINGS, **change}
    doc = document(fittings)
    with pytest.raises(Exception, match=message):
        solved(doc)
    with pytest.raises(ValueError, match=message):
        Dropouts.model_validate(doc['rear_triangle']['dropouts'])


def frame_holes(body, side):
    """A plate body's holes back in axle-relative (x, z), and its outline size."""
    if body['kind'] == 'dropout_plate':
        return [[0.0, 0.0, body['hole_diameter']]], (body['length'], body['height'])
    sign = -1 if side == 'left' else 1
    holes = [[h['x_mm'], h['y_mm'] * sign, h['diameter_mm']] for h in body['holes']]
    return holes, (body['length_mm'], body['height_mm'])


@pytest.mark.parametrize('fittings', [None, FITTINGS])
def test_freecad_plan_and_rust_cad_plan_cut_the_same_holes(fittings):
    doc = document(fittings)
    rust = {b['name']: b for b in run('project.cad_plan', {'document': doc, 'space': 'frame'})['bodies']}
    python = {b['name']: b for b in make_freecad_plan(doc)['bodies']}
    for side in ('left', 'drive'):
        name = 'rear_dropout_' + side
        expected_kind = 'dropout_plate' if fittings is None else 'mounting_plate'
        assert rust[name]['kind'] == python[name]['kind'] == expected_kind
        rust_holes, rust_size = frame_holes(rust[name], side)
        python_holes, python_size = frame_holes(python[name], side)
        assert rust_size == pytest.approx(python_size, abs=1e-9)
        assert len(rust_holes) == len(python_holes)
        for rust_hole, python_hole in zip(rust_holes, python_holes):
            assert rust_hole == pytest.approx(python_hole, abs=1e-9)
        if fittings is not None:
            assert rust[name]['normal_axis'] == pytest.approx(python[name]['normal_axis'])


def test_solidcraft_commands_and_expected_volume_include_the_fitting_holes():
    doc = document()
    dropouts = solved(doc)
    for side, sign in (('left', 1), ('drive', -1)):
        circles = [c for c in dropout_commands(side, dropouts) if c['command'] == 'sketch.circle.center']
        holes = plate_holes(dropouts, side)
        assert len(circles) == len(holes)
        for circle, hole in zip(circles, holes):
            assert circle['params']['center'] == pytest.approx([hole['x_mm'], -sign * hole['z_mm']])
            assert circle['params']['radius'] == pytest.approx(hole['diameter_mm'] / 2)
    frame = run('document.normalize', {'document': doc})['document']
    rear = run('frame.solve', {'document': frame, 'space': 'ground'})['rear_triangle']
    bodies = expected_bodies(rear)
    for side in ('left', 'drive'):
        holes = plate_holes(rear['dropouts'], side)
        area = 67.0 * 78.0 - sum(math.pi * (h['diameter_mm'] / 2) ** 2 for h in holes)
        assert bodies['rear_dropout_' + side]['volume_mm3'] == pytest.approx(area * 8.0)


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_freecad_plates_with_fittings_match_the_expected_solids(tmp_path):
    from bikecraft.freecad_export import build_freecad
    doc = document()
    frame = run('document.normalize', {'document': doc})['document']
    rear = run('frame.solve', {'document': frame, 'space': 'ground'})['rear_triangle']
    native = build_freecad(doc, tmp_path / 'plates.FCStd')
    for side in ('left', 'drive'):
        name = 'rear_dropout_' + side
        expected = expected_bodies(rear)[name]
        actual = native['bodies'][name]
        assert actual['volume_mm3'] == pytest.approx(expected['volume_mm3'], rel=1e-6)
        for measured, key in zip(actual['bbox_mm'], ('min', 'max')):
            assert measured == pytest.approx(expected['bbox'][key], abs=1e-6)


@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1',
                    reason='Set BIKECRAFT_INTEGRATION=1 to run installed SolidCraft')
@pytest.mark.asyncio
async def test_solidcraft_builds_the_plates_with_fitting_holes(tmp_path):
    from bikecraft.solidcraft import build_frame
    spec = FrameSpec.model_validate(document())
    result = await build_frame(spec, root=tmp_path)
    validation = json.loads((Path(result['directory']) / 'validation.json').read_text())
    plates = [c for c in validation['rear_triangle_checks'] if c['body'].startswith('rear_dropout_')]
    assert plates and all(c['passed'] for c in plates), plates
    rear = run('frame.solve', {'document': run('document.normalize', {'document': document()})['document'],
                               'space': 'ground'})['rear_triangle']
    volumes = [c for c in plates if 'expected_volume_mm3' in c]
    assert sorted(c['body'] for c in volumes) == ['rear_dropout_drive', 'rear_dropout_left']
    for check in volumes:
        assert check['expected_volume_mm3'] == pytest.approx(expected_bodies(rear)[check['body']]['volume_mm3'])
