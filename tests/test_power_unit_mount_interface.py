"""Opt-in power-unit mounting plate tied to the solver mount pairs."""
import copy
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.freecad_export import build_freecad, build_freecad_step
from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.freecad_runtime import run_freecad_script
from bikecraft.power_unit_document import load_power_unit_document
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / 'examples/power-unit-mount-interface-study.json'


def fixture():
    return json.loads(FIXTURE.read_text())


def test_mount_plan_uses_solver_pairs_and_explicit_plate_dimensions():
    document = fixture()
    before = FIXTURE.read_text()
    source, solved = load_power_unit_document(document)
    plan = make_freecad_plan(document)
    assert plan['profile'] == 'power-unit-mount-plate-v1'
    assert len(plan['bodies']) == 1
    body = plan['bodies'][0]
    assert body['name'] == 'power_unit_mount_plate'
    assert body['length_mm'] == 120 and body['height_mm'] == 30 and body['thickness_mm'] == 6
    assert body['holes'] == [
        {'x_mm': 46, 'y_mm': 2, 'diameter_mm': 8},
        {'x_mm': -46, 'y_mm': -2, 'diameter_mm': 8},
    ]
    assert plan['mounting_interface']['hole_centres_mm'] == [
        [50, 38, 12], [-42, 38, 8]]
    assert plan['mounting_interface']['centre_distance_mm'] == pytest.approx(
        math.dist([50, 38, 12], [-42, 38, 8]))
    assert plan['datums']['mounting_hole_1']['origin_mm'] == [50, 38, 12]
    assert plan['datums']['mounting_hole_2']['origin_mm'] == [-42, 38, 8]
    assert plan['datums']['crank_axis']['z_axis'] == [0, 1, 0]
    expected_volume = 120 * 30 * 6 - 2 * math.pi * 4 ** 2 * 6
    assert expected_volume == pytest.approx(20996.81421051076, abs=1e-6)
    assert FIXTURE.read_text() == before
    assert solved['mounting']['status'] == 'aligned'
    assert source.mounting_support.hole_axis == (0, 1, 0)


def test_mount_plan_rejects_absent_mismatched_or_oversized_interfaces():
    missing = fixture(); missing.pop('mounting_support')
    with pytest.raises(ValueError, match='mounting_support'):
        make_freecad_plan(missing)
    mismatched = fixture()
    mismatched['configuration']['mount_pairs'][0]['unit_mm'] = [60, 38, 12]
    with pytest.raises(ValueError):
        make_freecad_plan(mismatched)
    oversized = fixture()
    oversized['mounting_support']['plate_length_mm'] = 80
    with pytest.raises(ValueError):
        make_freecad_plan(oversized)
    noncoplanar = fixture()
    noncoplanar['mounting_support']['hole_axis'] = [1, 0, 0]
    with pytest.raises(ValueError):
        make_freecad_plan(noncoplanar)
    bad_hole = fixture()
    bad_hole['mounting_support']['hole_diameter_mm'] = 30
    with pytest.raises(ValueError):
        load_power_unit_document(bad_hole)


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_freecad_mount_plate_axes_holes_and_step(tmp_path):
    document = fixture()
    native = build_freecad(document, tmp_path / 'mount.FCStd')
    assert native['profile'] == 'power-unit-mount-plate-v1'
    assert len(native['bodies']) == 1 and native['bodies']['power_unit_mount_plate']['volume_mm3'] == pytest.approx(
        20996.81421051076, abs=1e-6)
    probe = tmp_path / 'probe.py'
    probe.write_text('''import json, sys
import FreeCAD as App
doc = App.openDocument(sys.argv[1])
shape = doc.getObject('power_unit_mount_plate').Shape
holes = []
for face in shape.Faces:
    surface = face.Surface
    if surface is not None and surface.TypeId == 'Part::GeomCylinder':
        holes.append({'radius': surface.Radius,
                      'axis': [surface.Axis.x, surface.Axis.y, surface.Axis.z],
                      'center': [surface.Center.x, surface.Center.y, surface.Center.z]})
print(json.dumps({'valid': shape.isValid(), 'solids': len(shape.Solids),
                  'volume': shape.Volume, 'holes': holes}))
''')
    measured = json.loads(run_freecad_script(probe, [str(tmp_path / 'mount.FCStd')]).stdout)
    assert measured['valid'] and measured['solids'] == 1
    assert measured['volume'] == pytest.approx(20996.81421051076, abs=1e-6)
    assert len(measured['holes']) == 2
    centres = sorted(([hole['center'][0], hole['center'][2]] for hole in measured['holes']))
    for actual, expected in zip(centres, [[-42, 8], [50, 12]], strict=True):
        assert actual == pytest.approx(expected)
    for hole in measured['holes']:
        assert hole['radius'] == 4
        assert hole['axis'] == pytest.approx([0, 1, 0])
    assert math.dist(centres[0], centres[1]) == pytest.approx(
        math.dist([50, 38, 12], [-42, 38, 8]))
    step = build_freecad_step(document, tmp_path / 'mount.step')
    assert step['profile'] == native['profile'] and step['units'] == 'mm'
    assert step['solid_count'] == step['validated_bodies'] == 1
    assert step['sha256'] == hashlib.sha256((tmp_path / 'mount.step').read_bytes()).hexdigest()


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
@pytest.mark.asyncio
async def test_real_freecad_mount_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    report = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(FIXTURE),
         str(tmp_path / 'cli.FCStd')], env=env, text=True, timeout=120))
    assert report['profile'] == 'power-unit-mount-plate-v1' and len(report['bodies']) == 1
    step = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-step', str(FIXTURE),
         str(tmp_path / 'cli.step')], env=env, text=True, timeout=120))
    assert step['solid_count'] == 1
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        reply = await session.call_tool('freecad_build', {'document': fixture()})
        assert not reply.isError
        mcp = decode_result(reply)
        assert mcp['profile'] == report['profile'] and set(mcp['bodies']) == set(report['bodies'])
        step_reply = await session.call_tool('freecad_step', {'document': fixture()})
        assert not step_reply.isError
        assert decode_result(step_reply)['solid_count'] == 1

def test_mount_holes_cannot_touch_or_overlap_on_the_plate_plane():
    for diameter in (92.0869154657707, 93.087):
        document = fixture()
        document['mounting_support'].update(
            plate_length_mm=276, plate_height_mm=276, hole_diameter_mm=diameter)
        before = copy.deepcopy(document)
        with pytest.raises(ValueError, match='touch or overlap'):
            make_freecad_plan(document)
        assert document == before
