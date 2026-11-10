"""Real FreeCAD contact and STEP proof for the coaxial butt graph fixture."""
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
from bikecraft.general_graph import graph_connectivity
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / 'examples/general-graph-coaxial-joint-study.json'


def fixture():
    return json.loads(FIXTURE.read_text())


def test_coaxial_plan_keeps_member_solids_and_joint_metadata():
    document = fixture()
    plan = make_freecad_plan(document)
    assert plan['profile'] == 'explicit-general-graph-v1'
    assert {body['name'] for body in plan['bodies']} == {
        'boom-rear', 'boom-front', 'fork', 'brace'}
    splice = next(row for row in plan['joints'] if row['id'] == 'splice')
    assert splice['type'] == 'coaxial_butt'
    assert splice['contact']['annular_area_mm2'] == pytest.approx(
        3.141592653589793 * (20 ** 2 - 18.8 ** 2))
    assert plan['datums'].keys() == {'rear', 'front'}
    assert all(body['name'] not in plan['datums'] for body in plan['bodies'])


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_freecad_coaxial_contact_and_step_reopen(tmp_path):
    document = fixture()
    path = tmp_path / 'coaxial.FCStd'
    native = build_freecad(document, path)
    assert native['profile'] == 'explicit-general-graph-v1'
    assert len(native['bodies']) == 4
    expected_area = math.pi * (20 ** 2 - 18.8 ** 2)
    probe = tmp_path / 'probe.py'
    probe.write_text('''import json, sys
import FreeCAD as App
doc = App.openDocument(sys.argv[1])
rows = {}
for name in (sys.argv[2], sys.argv[3]):
    shape = doc.getObject(name).Shape
    faces = []
    for face in shape.Faces:
        normal = face.normalAt(0, 0)
        if abs(face.CenterOfMass.x - 400.0) < 1e-6 and abs(abs(normal.x) - 1.0) < 1e-6:
            faces.append({'area': face.Area, 'normal_x': normal.x})
    rows[name] = {'faces': faces, 'valid': shape.isValid()}
a = doc.getObject(sys.argv[2]).Shape
b = doc.getObject(sys.argv[3]).Shape
common = a.common(b)
print(json.dumps({'rows': rows, 'common_volume': common.Volume,
                  'common_solids': len(common.Solids), 'distance': a.distToShape(b)[0]}))
''')
    measured = json.loads(run_freecad_script(
        probe, [str(path), native['bodies']['boom-rear']['object'],
                native['bodies']['boom-front']['object']]).stdout)
    for name in ('boom_rear', 'boom_front'):
        row = measured['rows'][name]
        assert row['valid'] and len(row['faces']) == 1
        assert row['faces'][0]['area'] == pytest.approx(expected_area)
    assert measured['rows']['boom_rear']['faces'][0]['normal_x'] == pytest.approx(1)
    assert measured['rows']['boom_front']['faces'][0]['normal_x'] == pytest.approx(-1)
    assert measured['common_volume'] == pytest.approx(0, abs=1e-6)
    assert measured['common_solids'] == 0
    assert measured['distance'] == pytest.approx(0, abs=1e-6)
    step = build_freecad_step(document, tmp_path / 'coaxial.step')
    assert step['profile'] == native['profile'] and step['units'] == 'mm'
    assert step['solid_count'] == step['validated_bodies'] == 4
    assert step['matching'] == 'geometry_multiset'
    assert step['sha256'] == hashlib.sha256((tmp_path / 'coaxial.step').read_bytes()).hexdigest()


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
@pytest.mark.asyncio
async def test_real_freecad_coaxial_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    target = tmp_path / 'cli.FCStd'
    report = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(FIXTURE), str(target)],
        env=env, text=True, timeout=120))
    assert report['profile'] == 'explicit-general-graph-v1' and len(report['bodies']) == 4
    step = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-step', str(FIXTURE), str(tmp_path / 'cli.step')],
        env=env, text=True, timeout=120))
    assert step['solid_count'] == 4
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        reply = await session.call_tool('freecad_build', {'document': fixture()})
        assert not reply.isError
        mcp = decode_result(reply)
        assert mcp['profile'] == report['profile'] and set(mcp['bodies']) == set(report['bodies'])
        step_reply = await session.call_tool('freecad_step', {'document': fixture()})
        assert not step_reply.isError
        assert decode_result(step_reply)['solid_count'] == 4
