"""Opt-in articulation eyes for the two long-john tie-rod centres."""
import copy
import json
import math
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.bakfiets_document import load_bakfiets_document
from bikecraft.freecad_export import build_freecad, build_freecad_step
from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.freecad_runtime import run_freecad_script
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
NEUTRAL = ROOT / 'examples/bakfiets-tie-interface-study.json'
STEERED = ROOT / 'examples/bakfiets-tie-interface-steered-study.json'


def load():
    return json.loads(NEUTRAL.read_text()), json.loads(STEERED.read_text())


def test_tie_interface_plan_uses_solver_centres_and_separate_references():
    neutral, steered = load()
    for path, document in ((NEUTRAL, neutral), (STEERED, steered)):
        before = path.read_text()
        source, solved = load_bakfiets_document(document)
        plan = make_freecad_plan(document)
        assert plan['profile'] == 'nominal-long-john-tie-v1'
        assert len(plan['bodies']) == 18
        names = {body['name'] for body in plan['bodies']}
        assert {'bakfiets_tie_eye_input', 'bakfiets_tie_eye_output'} <= names
        assert {'tie_rod_input_center', 'tie_rod_output_center'} <= set(plan['datums'])
        assert plan['tie_rod_interfaces']['input_center_mm'] == solved['input_pin_mm']
        assert plan['tie_rod_interfaces']['output_center_mm'] == solved['pose']['fork_pin_mm']
        assert plan['tie_rod_interfaces']['pin_axis'] == [0, 0, 1]
        eye = next(body for body in plan['bodies'] if body['name'] == 'bakfiets_tie_eye_input')
        assert [eye['start'][i] + (eye['end'][i] - eye['start'][i]) / 2 for i in range(3)] == pytest.approx(solved['input_pin_mm'])
        assert eye['start'][2] == pytest.approx(solved['input_pin_mm'][2] - 4)
        assert eye['end'][2] == pytest.approx(solved['input_pin_mm'][2] + 4)
        tie = next(body for body in plan['bodies'] if body['name'] == 'bakfiets_tie_rod')
        assert tie['start'] == solved['input_pin_mm']
        assert tie['end'] == solved['pose']['fork_pin_mm']
        assert plan['datums']['tie_rod_input_center']['origin_mm'] == solved['input_pin_mm']
        assert plan['datums']['tie_rod_output_center']['origin_mm'] == solved['pose']['fork_pin_mm']
        assert path.read_text() == before
    neutral_source, neutral_solved = load_bakfiets_document(neutral)
    steered_source, steered_solved = load_bakfiets_document(steered)
    assert neutral_source.handlebar_deg == 0 and steered_source.handlebar_deg == 25
    assert neutral_solved['input_pin_mm'] != steered_solved['input_pin_mm']
    assert neutral_solved['pose']['fork_pin_mm'] != steered_solved['pose']['fork_pin_mm']


def test_tie_interface_profile_is_opt_in_and_rejects_incompatible_documents():
    neutral, _ = load()
    missing = copy.deepcopy(neutral); missing.pop('tie_rod_interfaces')
    cases = [missing]
    old = copy.deepcopy(neutral); old['cad_profile'] = 'nominal-long-john-v1'; cases.append(old)
    bore = copy.deepcopy(neutral); bore['tie_rod_interfaces']['bore_diameter_mm'] = 24; cases.append(bore)
    zero = copy.deepcopy(neutral); zero['tie_rod_interfaces']['pin_axis'] = [0, 0, 0]; cases.append(zero)
    bucket = copy.deepcopy(neutral); bucket['bucket_wall_mm'] = 4; cases.append(bucket)
    for document in cases:
        with pytest.raises(ValueError):
            load_bakfiets_document(document)
        with pytest.raises(ValueError):
            make_freecad_plan(document)


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_freecad_tie_interface_two_poses_fcstd_and_step(tmp_path):
    for label, path in (('neutral', NEUTRAL), ('steered', STEERED)):
        document = json.loads(path.read_text())
        source, solved = load_bakfiets_document(document)
        native = build_freecad(document, tmp_path / f'{label}.FCStd')
        assert native['profile'] == 'nominal-long-john-tie-v1'
        assert len(native['bodies']) == 18
        assert {'bakfiets_tie_eye_input', 'bakfiets_tie_eye_output'} <= set(native['bodies'])
        probe = tmp_path / f'{label}.py'
        probe.write_text('''import json, sys
import FreeCAD as App
doc = App.openDocument(sys.argv[1])
rows = {}
for name in (sys.argv[2], sys.argv[3]):
    shape = doc.getObject(name).Shape
    box = shape.BoundBox
    rows[name] = {'center': [(box.XMin + box.XMax) / 2,
                             (box.YMin + box.YMax) / 2,
                             (box.ZMin + box.ZMax) / 2],
                  'volume': shape.Volume, 'valid': shape.isValid()}
print(json.dumps(rows))
''')
        rows = json.loads(run_freecad_script(
            probe, [str(tmp_path / f'{label}.FCStd'), 'bakfiets_tie_eye_input',
                    'bakfiets_tie_eye_output']).stdout)
        for name, center in (('bakfiets_tie_eye_input', solved['input_pin_mm']),
                             ('bakfiets_tie_eye_output', solved['pose']['fork_pin_mm'])):
            assert rows[name]['valid']
            assert rows[name]['center'] == pytest.approx(center)
            expected = math.pi * (12 ** 2 - 6 ** 2) * 8
            assert rows[name]['volume'] == pytest.approx(expected)
        step = build_freecad_step(document, tmp_path / f'{label}.step')
        assert step['profile'] == native['profile']
        assert step['solid_count'] == step['validated_bodies'] == 18
        assert step['matching'] == 'geometry_multiset'


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
@pytest.mark.asyncio
async def test_real_freecad_tie_interface_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    for label, path in (('neutral', NEUTRAL), ('steered', STEERED)):
        report = json.loads(subprocess.check_output(
            [sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(path),
             str(tmp_path / f'{label}.FCStd')], env=env, text=True, timeout=120))
        assert report['profile'] == 'nominal-long-john-tie-v1' and len(report['bodies']) == 18
        step = json.loads(subprocess.check_output(
            [sys.executable, '-m', 'bikecraft.cli', 'freecad-step', str(path),
             str(tmp_path / f'{label}.step')], env=env, text=True, timeout=120))
        assert step['solid_count'] == 18
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        reply = await session.call_tool('freecad_build', {'document': json.loads(NEUTRAL.read_text())})
        assert not reply.isError
        mcp = decode_result(reply)
        assert mcp['profile'] == 'nominal-long-john-tie-v1' and len(mcp['bodies']) == 18
        step_reply = await session.call_tool('freecad_step', {'document': json.loads(STEERED.read_text())})
        assert not step_reply.isError
        assert decode_result(step_reply)['solid_count'] == 18
