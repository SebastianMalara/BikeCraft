"""The explicit beam profile exports real declared members without a seat tube."""
import json
import math
from pathlib import Path
import os
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.beam_study import load_beam_document
from bikecraft.freecad_export import build_freecad, build_freecad_step
from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / 'examples/beam-seatless-export-study.json'


def fixture():
    return json.loads(FIXTURE.read_text())


def test_beam_seatless_plan_contains_only_declared_members():
    document = fixture()
    before = FIXTURE.read_text()
    _, beam = load_beam_document(document)
    plan = make_freecad_plan(document)
    assert plan['profile'] == 'explicit-beam-graph-v1'
    assert len(plan['bodies']) == 8
    names = {body['name'] for body in plan['bodies']}
    assert names == set(beam['modeled_bodies'])
    assert 'seat_tube' not in names and 'seatstay_left' not in names
    assert all(name != 'seat_tube' for name in names)
    assert FIXTURE.read_text() == before


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_freecad_beam_seatless_fcstd_and_step_reopen(tmp_path):
    document = fixture()
    native = build_freecad(document, tmp_path / 'beam.FCStd')
    assert native['profile'] == 'explicit-beam-graph-v1'
    assert native['freecad_version'].startswith('1.1.')
    assert len(native['bodies']) == 8 and 'seat_tube' not in native['bodies']
    assert all(row['volume_mm3'] > 0 for row in native['bodies'].values())
    step = build_freecad_step(document, tmp_path / 'beam.step')
    assert step['profile'] == 'explicit-beam-graph-v1'
    assert step['units'] == 'mm'
    assert step['solid_count'] == step['validated_bodies'] == 8
    assert step['matching'] == 'geometry_multiset'
    assert 'seat_tube' not in json.dumps(native['bodies'])


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
@pytest.mark.asyncio
async def test_real_freecad_beam_seatless_cli_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    target = tmp_path / 'cli.FCStd'
    report = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(FIXTURE), str(target)],
        env=env, text=True, timeout=120))
    assert report['profile'] == 'explicit-beam-graph-v1' and len(report['bodies']) == 8
    step_target = tmp_path / 'cli.step'
    step = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-step', str(FIXTURE), str(step_target)],
        env=env, text=True, timeout=120))
    assert step['profile'] == report['profile'] and step['solid_count'] == 8
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        reply = await session.call_tool('freecad_build', {'document': fixture()})
        assert not reply.isError
        mcp = decode_result(reply)
        assert mcp['profile'] == report['profile']
        assert set(mcp['bodies']) == set(report['bodies'])
        step_reply = await session.call_tool('freecad_step', {'document': fixture()})
        assert not step_reply.isError
        mcp_step = decode_result(step_reply)
        assert mcp_step['solid_count'] == 8 and mcp_step['validated_bodies'] == 8
