"""The kickstand plate between the chain stays (#246): Rust core, Python mirror and CAD adapters."""
import copy
import json
import math
import os
from pathlib import Path

import pytest

from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.models import FrameSpec
from bikecraft.native_runtime import run
from bikecraft.rear_triangle import KickstandPlate, RearTriangle, resolve_kickstand_plate
from bikecraft.rear_triangle_cad import expected_bodies, kickstand_plate_commands

EXAMPLE = Path('examples/rear-chain-braced-study.json')
PLATE = {'front_edge_mm': 8.0, 'hole_spacing_mm': 18.0, 'hole_diameter_mm': 5.5, 'thickness_mm': 4.0}


def document(**change):
    doc = json.loads(EXAMPLE.read_text())
    doc['rear_triangle']['kickstand_plate'] = {**copy.deepcopy(PLATE), **change}
    return doc


def solved(doc):
    frame = run('document.normalize', {'document': doc})['document']
    return run('frame.solve', {'document': frame, 'space': 'ground'})


@pytest.mark.parametrize('spacing', [18.0, 40.0])
def test_python_mirror_resolves_the_same_plate(spacing):
    rust = solved(document(hole_spacing_mm=spacing))
    plate = rust['rear_triangle']['kickstand_plate']
    spec = RearTriangle.model_validate(document(hole_spacing_mm=spacing)['rear_triangle'])
    # The Python reference places the plate on the Rust-resolved stays.
    python = resolve_kickstand_plate(spec.kickstand_plate, rust['rear_triangle']['stays'], rust['points']['bb'])
    for key in ('front_edge_mm', 'station_mm', 'length_mm', 'width_mm', 'thickness_mm', 'hole_spacing_mm', 'asymmetric'):
        assert python[key] == pytest.approx(plate[key], abs=1e-6), key
    for key in ('center_mm', 'x_axis', 'y_axis', 'normal'):
        assert python[key] == pytest.approx(plate[key], abs=1e-6), key
    assert [h['x_mm'] for h in plate['holes']] == [spacing / 2, -spacing / 2]
    for a, b in zip(python['holes'], plate['holes']):
        assert a['center_mm'] == pytest.approx(b['center_mm'], abs=1e-6)
    assert plate['clearance']['rows'][0]['status'] == 'unevaluated', 'a frame has no fitted parts'


@pytest.mark.parametrize('change, message', [
    ({'hole_spacing_mm': 90.0}, 'Invalid kickstand plate dimensions'),
    ({'hole_spacing_mm': 40.0, 'length_mm': 30.0}, 'Kickstand plate is too short for its hole pair'),
    ({'front_edge_mm': 0.0}, 'Kickstand plate station must lie along the chain stays'),
])
def test_rust_and_python_reject_the_same_plates(change, message):
    doc = document(**change)
    with pytest.raises(Exception, match=message):
        solved(doc)
    with pytest.raises(ValueError, match=message):
        KickstandPlate.model_validate(doc['rear_triangle']['kickstand_plate'])


def test_rust_and_python_refuse_a_plate_beyond_the_stays():
    doc = document(front_edge_mm=900.0)
    with pytest.raises(Exception, match='kickstand_plate: Kickstand plate must lie along the chain stays'):
        solved(doc)


@pytest.mark.parametrize('spacing', [18.0, 40.0])
def test_freecad_plan_and_rust_cad_plan_build_the_same_plate(spacing):
    doc = document(hole_spacing_mm=spacing)
    rust = {b['name']: b for b in run('project.cad_plan', {'document': doc, 'space': 'frame'})['bodies']}
    python = {b['name']: b for b in make_freecad_plan(doc, space='frame')['bodies']}
    name = 'rear_kickstand_plate'
    assert rust[name]['kind'] == python[name]['kind'] == 'mounting_plate'
    for key in ('origin_mm', 'x_axis', 'y_axis', 'normal_axis'):
        assert rust[name][key] == pytest.approx(python[name][key], abs=1e-9), key
    for key in ('length_mm', 'height_mm', 'thickness_mm'):
        assert rust[name][key] == pytest.approx(python[name][key], abs=1e-9), key
    holes = [v for h in rust[name]['holes'] for v in (h['x_mm'], h['y_mm'], h['diameter_mm'])]
    assert holes == pytest.approx([v for h in python[name]['holes'] for v in (h['x_mm'], h['y_mm'], h['diameter_mm'])])
    assert holes == pytest.approx([spacing / 2, 0, 5.5, -spacing / 2, 0, 5.5])


def test_solidcraft_commands_and_expected_solid_include_the_hole_pair():
    rear = solved(document(hole_spacing_mm=40.0))['rear_triangle']
    plate = rear['kickstand_plate']
    commands = kickstand_plate_commands(plate)
    circles = [c['params'] for c in commands if c['command'] == 'sketch.circle.center']
    assert [x for c in circles for x in c['center']] == pytest.approx([20.0, 0.0, -20.0, 0.0])
    assert all(c['radius'] == pytest.approx(2.75) for c in circles)
    extrude = commands[-1]['params']
    assert extrude['distance'] == 4.0 and extrude['body_name'] == 'rear_kickstand_plate'
    expected = expected_bodies(rear)['rear_kickstand_plate']
    area = plate['length_mm'] * plate['width_mm'] - 2 * math.pi * 2.75 ** 2
    assert expected['volume_mm3'] == pytest.approx(area * 4.0)
    assert plate['length_mm'] == 58.0


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_freecad_builds_the_plate_with_its_holes(tmp_path):
    from bikecraft.freecad_export import build_freecad
    doc = document(hole_spacing_mm=40.0)
    rear = solved(doc)['rear_triangle']
    native = build_freecad(doc, tmp_path / 'kickstand.FCStd')
    expected = expected_bodies(rear)['rear_kickstand_plate']
    actual = native['bodies']['rear_kickstand_plate']
    assert actual['volume_mm3'] == pytest.approx(expected['volume_mm3'], rel=1e-6)
    for measured, key in zip(actual['bbox_mm'], ('min', 'max')):
        assert measured == pytest.approx(expected['bbox'][key], abs=1e-6)


@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1',
                    reason='Set BIKECRAFT_INTEGRATION=1 to run installed SolidCraft')
@pytest.mark.asyncio
async def test_solidcraft_builds_the_plate_with_its_holes(tmp_path):
    from bikecraft.solidcraft import build_frame
    doc = document(hole_spacing_mm=40.0)
    result = await build_frame(FrameSpec.model_validate(doc), root=tmp_path)
    validation = json.loads((Path(result['directory']) / 'validation.json').read_text())
    checks = [c for c in validation['rear_triangle_checks'] if c['body'] == 'rear_kickstand_plate']
    assert checks and all(c['passed'] for c in checks), checks
    expected = expected_bodies(solved(doc)['rear_triangle'])['rear_kickstand_plate']
    assert checks[0]['expected_volume_mm3'] == pytest.approx(expected['volume_mm3'])
