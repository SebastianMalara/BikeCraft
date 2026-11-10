"""A saved tandem can declare an independent rear bottom-bracket interface."""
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
from bikecraft.solidcraft import decode_result
from bikecraft.tandem_document import load_tandem_document

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / 'examples/tandem-rear-bb-study.json'


def fixture():
    return json.loads(FIXTURE.read_text())


def test_rear_bb_plan_reuses_stoker_axis_and_declares_both_interfaces():
    document = fixture()
    before = FIXTURE.read_text()
    source, solved = load_tandem_document(document)
    plan = make_freecad_plan(document)
    anchors = solved['frame_connectivity']['anchors_mm']
    assert plan['profile'] == 'nominal-planar-tandem-rear-bb-v1'
    assert len(plan['bodies']) == 11 and len(plan['datums']) == 9
    names = {body['name'] for body in plan['bodies']}
    assert 'tandem_stoker_bb_shell' in names and 'tandem_stoker_bb' not in names
    shell = next(body for body in plan['bodies'] if body['name'] == 'tandem_stoker_bb_shell')
    interface = plan['rear_bb_interface']
    assert interface['centre_mm'] == anchors['stoker_bb']
    assert interface['axis'] == plan['datums']['stoker_bb_axis']['z_axis']
    assert interface['width_mm'] == 74 and interface['outer_diameter_mm'] == 46
    assert interface['bore_diameter_mm'] == 36
    assert interface['interface_centres_mm'] == [[-805, -37, 27], [-805, 37, 27]]
    assert interface['interface_separation_mm'] == 74
    assert interface['captain_to_stoker_mm'] == pytest.approx(math.dist([0, 0, 0], [-805, 0, 27]))
    assert shell['start'] == [-805, -37, 27] and shell['end'] == [-805, 37, 27]
    assert plan['datums']['stoker_bb_interface_left']['origin_mm'] == [-805, -37, 27]
    assert plan['datums']['stoker_bb_interface_drive']['origin_mm'] == [-805, 37, 27]
    # Rear dimensions are independent from the captain shell's 68/40 mm shell.
    assert shell['profile'][1][1] == 23 and shell['profile'][3][1] == 18
    assert source.rear_bb.width_mm == 74 and source.rear_bb.outer_diameter_mm == 46
    assert FIXTURE.read_text() == before


def test_rear_bb_profile_is_opt_in_and_rejects_incompatible_shells():
    document = fixture()
    missing = copy.deepcopy(document); missing.pop('rear_bb')
    old = copy.deepcopy(document); old['cad_profile'] = 'nominal-planar-v1'
    bore = copy.deepcopy(document); bore['rear_bb']['bore_diameter_mm'] = 46
    zero = copy.deepcopy(document); zero['rear_bb']['width_mm'] = 0
    for candidate in (missing, old, bore, zero):
        with pytest.raises(ValueError):
            load_tandem_document(candidate)


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_freecad_rear_bb_hole_width_and_interfaces(tmp_path):
    document = fixture()
    path = tmp_path / 'rear-bb.FCStd'
    native = build_freecad(document, path)
    assert native['profile'] == 'nominal-planar-tandem-rear-bb-v1'
    assert len(native['bodies']) == 11
    expected_volume = math.pi * 74 * (23 ** 2 - 18 ** 2)
    assert native['bodies']['tandem_stoker_bb_shell']['volume_mm3'] == pytest.approx(expected_volume)
    probe = tmp_path / 'probe.py'
    probe.write_text('''import json, sys
import FreeCAD as App
doc = App.openDocument(sys.argv[1])
shape = doc.getObject('tandem_stoker_bb_shell').Shape
cylinders = []
for face in shape.Faces:
    surface = face.Surface
    if surface is not None and surface.TypeId == 'Part::GeomCylinder':
        cylinders.append({'radius': surface.Radius,
                          'axis': [surface.Axis.x, surface.Axis.y, surface.Axis.z],
                          'center': [surface.Center.x, surface.Center.y, surface.Center.z]})
box = shape.BoundBox
print(json.dumps({'valid': shape.isValid(), 'solids': len(shape.Solids),
                  'volume': shape.Volume, 'bbox': [[box.XMin, box.YMin, box.ZMin],
                                                    [box.XMax, box.YMax, box.ZMax]],
                  'cylinders': cylinders}))
''')
    measured = json.loads(run_freecad_script(probe, [str(path)]).stdout)
    assert measured['valid'] and measured['solids'] == 1
    assert measured['volume'] == pytest.approx(expected_volume)
    assert measured['bbox'][0][1] == pytest.approx(-37)
    assert measured['bbox'][1][1] == pytest.approx(37)
    radii = sorted({round(row['radius'], 6) for row in measured['cylinders']})
    assert radii == [18, 23]
    for row in measured['cylinders']:
        assert [abs(component) for component in row['axis']] == pytest.approx([0, 1, 0])
        assert [row['center'][0], row['center'][2]] == pytest.approx([-805, 27])
    step = build_freecad_step(document, tmp_path / 'rear-bb.step')
    assert step['profile'] == native['profile'] and step['units'] == 'mm'
    assert step['solid_count'] == step['validated_bodies'] == 11
    assert step['sha256'] == hashlib.sha256((tmp_path / 'rear-bb.step').read_bytes()).hexdigest()


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
@pytest.mark.asyncio
async def test_real_freecad_rear_bb_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    report = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(FIXTURE),
         str(tmp_path / 'cli.FCStd')], env=env, text=True, timeout=120))
    assert report['profile'] == 'nominal-planar-tandem-rear-bb-v1' and len(report['bodies']) == 11
    step = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-step', str(FIXTURE),
         str(tmp_path / 'cli.step')], env=env, text=True, timeout=120))
    assert step['solid_count'] == 11
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        reply = await session.call_tool('freecad_build', {'document': fixture()})
        assert not reply.isError
        mcp = decode_result(reply)
        assert mcp['profile'] == report['profile'] and set(mcp['bodies']) == set(report['bodies'])
        step_reply = await session.call_tool('freecad_step', {'document': fixture()})
        assert not step_reply.isError
        assert decode_result(step_reply)['solid_count'] == 11
