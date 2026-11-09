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

from bikecraft.freecad_export import build_freecad
from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.freecad_runtime import run_freecad_script
from bikecraft.native_runtime import run
from bikecraft.solidcraft import decode_result


FIXTURES = Path(__file__).parent / 'fixtures/core_contract/v1'


def _fixture(name):
    return json.loads((FIXTURES / f'{name}.json').read_text())


def _custom_profile_frame():
    document = _fixture('road')
    document['geometry']['tube_overrides'] = {
        'top_tube': {
            'stock_length_mm': 650, 'trim_start_mm': 25, 'reverse': True, 'roll_deg': 25,
            'source': 'FreeCAD oval witness',
            'stations': [
                dict(s_mm=s, kind='oval', width_mm=width, height_mm=height, wall_mm=wall)
                for s, width, height, wall in [(0, 38, 29, 1), (270, 40, 30, .8), (650, 42, 31, 1.2)]
            ],
        },
        'down_tube': {
            'stock_length_mm': 750, 'trim_start_mm': 15, 'source': 'FreeCAD round witness',
            'stations': [
                dict(s_mm=s, kind='round', width_mm=diameter, height_mm=diameter, wall_mm=wall)
                for s, diameter, wall in [(0, 38, 1), (300, 34, .7), (750, 36, 1.2)]
            ],
        },
    }
    return document


def test_freecad_plan_declares_scope_and_uses_resolved_reference_frames():
    plan = make_freecad_plan(_fixture('road'))
    assert plan['units'] == 'mm'
    assert len(plan['bodies']) == 9
    assert plan['datums']['bb_axis']['origin_mm'] == [0, 0, 0]
    assert plan['datums']['bb_axis']['z_axis'] == [0, 1, 0]
    assert {'chainstay_left', 'chainstay_drive'} <= {
        body['name'] for body in plan['bodies'] if body['kind'] == 'bent_tube'
    }
    assembly = _fixture('assembly_flat')
    plan = make_freecad_plan(assembly)
    assert plan['profile'] == 'frame_wheels_and_front_end'
    assert len(plan['bodies']) == 27
    with pytest.raises(ValueError, match='other attached geometry'):
        make_freecad_plan({**assembly, 'seating': {}})
    legacy = _fixture('road')
    legacy['geometry']['chainstay_layout'] = 'legacy_yoke'
    with pytest.raises(ValueError, match='tubular chainstays'):
        make_freecad_plan(legacy)


def test_freecad_existing_destination_is_preserved(tmp_path):
    path = tmp_path / 'existing.FCStd'
    path.write_bytes(b'existing file')
    with pytest.raises(FileExistsError):
        build_freecad(_fixture('road'), path)
    assert path.read_bytes() == b'existing file'


def test_freecad_custom_profile_rejects_an_oval_that_changes_major_axis():
    document = _custom_profile_frame()
    document['geometry']['tube_overrides']['top_tube']['stations'][-1]['height_mm'] = 44
    with pytest.raises(ValueError, match='fixed major axis'):
        make_freecad_plan(document)


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_freecad_reopens_straight_custom_round_and_oval_profiles(tmp_path):
    document = _custom_profile_frame()
    plan = make_freecad_plan(document)
    bodies = {body['name']: body for body in plan['bodies']}
    assert bodies['top_tube']['kind'] == 'oval_loft'
    assert bodies['down_tube']['kind'] == 'revolution'
    report = build_freecad(document, tmp_path / 'profiles.FCStd')
    assert len(report['bodies']) == 9
    tubing = run('frame.solve', {'document': document})['tubing']
    for name in ('top_tube', 'down_tube'):
        assert report['bodies'][name]['volume_mm3'] == pytest.approx(tubing[name]['volume_mm3'], rel=1e-6)


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
async def test_real_freecad_cli_and_mcp_native_documents_and_rebuild(tmp_path):
    target = tmp_path / 'frame.FCStd'
    cli = subprocess.check_output([
        sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(FIXTURES / 'road.json'), str(target)
    ], text=True, timeout=120)
    frame = json.loads(cli)
    assert len(frame['bodies']) == 9 and len(frame['datums']) == 6
    assert frame['sha256'] == hashlib.sha256(target.read_bytes()).hexdigest()
    assert frame['bodies']['bb_shell']['bbox_mm'] == [[-20, -34, -20], [20, 34, 20]]
    document = _fixture('assembly_flat')
    env = {**os.environ, 'BIKECRAFT_OUTPUT_DIR': str(tmp_path / 'mcp')}
    async with stdio_client(StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'],
                                                  env=env)) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            result = await session.call_tool('freecad_build', {'document': document})
            assert not result.isError
            assembly = decode_result(result)
    assert len(assembly['bodies']) == 27 and len(assembly['datums']) == 6
    assert {'front_end_fork_crown', 'front_end_headset_lower', 'front_end_handlebar_right'} <= assembly['bodies'].keys()
    expected_datums = make_freecad_plan(document)['datums']
    for name, expected in expected_datums.items():
        assert assembly['datums'][name]['origin_mm'] == pytest.approx(expected['origin_mm'])
        assert assembly['datums'][name]['z_axis'] == pytest.approx(expected['z_axis'], abs=1e-8)
    assert assembly['datums']['rear_axle']['origin_mm'] != frame['datums']['rear_axle']['origin_mm']
    native = Path(assembly['path'])
    assert assembly['sha256'] == hashlib.sha256(native.read_bytes()).hexdigest()
    assert not list(tmp_path.rglob('*.step'))

    edit = tmp_path / 'edit.py'
    edit.write_text("""import json, sys
import FreeCAD as App
document = App.openDocument(sys.argv[1])
document.BBOuter.Height = 72
document.recompute()
document.saveAs(sys.argv[2])
App.closeDocument(document.Name)
document = App.openDocument(sys.argv[2])
document.recompute()
shape = document.BBShell.Shape
shape.check(True)
print(json.dumps([shape.Volume, shape.BoundBox.YMin, shape.BoundBox.YMax]))
""")
    checked = run_freecad_script(edit, [str(native), str(tmp_path / 'edited.FCStd')])
    assert json.loads(checked.stdout) == pytest.approx([math.pi * 72 * (20**2 - 18**2), -36, 36])
