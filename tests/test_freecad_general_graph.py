"""Only declared general-graph members become FreeCAD/STEP solids."""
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
from bikecraft.general_graph import load_general_graph
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / 'examples/general-graph-study.json'


def fixture():
    return json.loads(FIXTURE.read_text())


def test_general_graph_plan_uses_members_only_and_resolved_endpoints():
    document = fixture()
    before = FIXTURE.read_text()
    graph, datums, joints, positions = load_general_graph(document)
    plan = make_freecad_plan(document)
    assert plan['profile'] == 'explicit-general-graph-v1'
    assert {body['name'] for body in plan['bodies']} == {member.id for member in graph.members}
    assert not {body['name'] for body in plan['bodies']} & set(datums)
    assert not {body['name'] for body in plan['bodies']} & set(joints)
    assert set(plan['datums']) == set(datums)
    by_id = {body['name']: body for body in plan['bodies']}
    for member in graph.members:
        body = by_id[member.id]
        assert body['start'] == positions[member.id][0]
        assert body['end'] == positions[member.id][1]
        assert body['profile'][0][1] * 2 == pytest.approx(member.diameter_mm)
    assert FIXTURE.read_text() == before


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_freecad_general_graph_fcstd_and_step(tmp_path):
    document = fixture()
    graph, _, _, positions = load_general_graph(document)
    native = build_freecad(document, tmp_path / 'graph.FCStd')
    assert native['profile'] == 'explicit-general-graph-v1'
    assert len(native['bodies']) == 6
    assert set(native['bodies']) == {member.id for member in graph.members}
    for member in graph.members:
        length = math.dist(positions[member.id][0], positions[member.id][1])
        volume = math.pi * member.wall_mm * (member.diameter_mm - member.wall_mm) * length
        assert native['bodies'][member.id]['volume_mm3'] == pytest.approx(volume, rel=1e-6)
    step = build_freecad_step(document, tmp_path / 'graph.step')
    assert step['profile'] == native['profile'] and step['units'] == 'mm'
    assert step['solid_count'] == step['validated_bodies'] == 6
    assert step['matching'] == 'geometry_multiset'


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
@pytest.mark.asyncio
async def test_real_freecad_general_graph_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    target = tmp_path / 'cli.FCStd'
    report = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(FIXTURE), str(target)],
        env=env, text=True, timeout=120))
    assert report['profile'] == 'explicit-general-graph-v1' and len(report['bodies']) == 6
    step_target = tmp_path / 'cli.step'
    step = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-step', str(FIXTURE), str(step_target)],
        env=env, text=True, timeout=120))
    assert step['profile'] == report['profile'] and step['solid_count'] == 6
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        reply = await session.call_tool('freecad_build', {'document': fixture()})
        assert not reply.isError
        mcp = decode_result(reply)
        assert mcp['profile'] == report['profile'] and set(mcp['bodies']) == set(report['bodies'])
        step_reply = await session.call_tool('freecad_step', {'document': fixture()})
        assert not step_reply.isError
        mcp_step = decode_result(step_reply)
        assert mcp_step['solid_count'] == mcp_step['validated_bodies'] == 6
