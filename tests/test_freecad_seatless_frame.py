"""Conservative FreeCAD/STEP profile for a seat-tube-less frame fixture."""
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

from bikecraft import native_runtime
from bikecraft.freecad_export import build_freecad, build_freecad_step
from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / 'examples/seat-tube-less-connectivity-study.json'
ROAD = ROOT / 'tests/fixtures/core_contract/v1/road.json'


def fixture():
    return json.loads(FIXTURE.read_text())


def test_seatless_geometry_is_explicit_and_has_no_seat_tube():
    document = fixture()
    before = FIXTURE.read_text()
    resolved = native_runtime.run('frame.connectivity_geometry', {'document': document})
    assert 'seat_tube' not in resolved['tubes']
    assert {tube['id'] for tube in resolved['extra_tubes']} == {'beam-base', 'brace'}
    plan = make_freecad_plan(document)
    assert plan['profile'] == 'seat-tube-less-frame-members-v1'
    assert len(plan['bodies']) == 5
    names = {body['name'] for body in plan['bodies']}
    assert names == {'head_tube', 'bb_shell', 'down_tube', 'extra_beam_base', 'extra_brace'}
    assert not any('seat' in name or 'chain' in name for name in names)
    assert plan['datums']['rear_axle']['origin_mm'] == resolved['points']['rear_axle']
    assert FIXTURE.read_text() == before


def test_seatless_geometry_rejects_ordinary_frames_and_unscoped_entries():
    road = json.loads(ROAD.read_text())
    with pytest.raises(native_runtime.NativeCoreError):
        native_runtime.run('frame.connectivity_geometry', {'document': road})
    ordinary = make_freecad_plan(road)
    assert ordinary['profile'] == 'frame' and len(ordinary['bodies']) == 9
    with pytest.raises(Exception):
        native_runtime.run('frame.solve', {'document': fixture()})
    with pytest.raises(Exception):
        native_runtime.run('project.fit', {'document': fixture()})


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_freecad_seatless_frame_fcstd_and_step(tmp_path):
    document = fixture()
    path = tmp_path / 'seatless.FCStd'
    native = build_freecad(document, path)
    assert native['profile'] == 'seat-tube-less-frame-members-v1'
    assert len(native['bodies']) == 5
    assert 'seat_tube' not in native['bodies']
    assert set(native['bodies']) == {'head_tube', 'bb_shell', 'down_tube',
                                     'extra_beam_base', 'extra_brace'}
    for body in native['bodies'].values():
        assert body['volume_mm3'] > 0
    step = build_freecad_step(document, tmp_path / 'seatless.step')
    assert step['profile'] == native['profile'] and step['units'] == 'mm'
    assert step['solid_count'] == step['validated_bodies'] == 5
    assert step['matching'] == 'geometry_multiset'
    assert step['sha256'] == hashlib.sha256((tmp_path / 'seatless.step').read_bytes()).hexdigest()


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
@pytest.mark.asyncio
async def test_real_freecad_seatless_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    report = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(FIXTURE),
         str(tmp_path / 'cli.FCStd')], env=env, text=True, timeout=120))
    assert report['profile'] == 'seat-tube-less-frame-members-v1' and len(report['bodies']) == 5
    step = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-step', str(FIXTURE),
         str(tmp_path / 'cli.step')], env=env, text=True, timeout=120))
    assert step['solid_count'] == 5
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        reply = await session.call_tool('freecad_build', {'document': fixture()})
        assert not reply.isError
        mcp = decode_result(reply)
        assert mcp['profile'] == report['profile'] and set(mcp['bodies']) == set(report['bodies'])
        step_reply = await session.call_tool('freecad_step', {'document': fixture()})
        assert not step_reply.isError
        assert decode_result(step_reply)['solid_count'] == 5

def test_seatless_profile_rejects_assemblies_and_explicit_rear_triangles():
    assembly = {**fixture(), 'kind': 'assembly'}
    with pytest.raises(ValueError):
        make_freecad_plan(assembly)
    rear = copy.deepcopy(fixture())
    rear['geometry']['rear_triangle'] = {'dropouts': {}, 'stays': {}}
    with pytest.raises(Exception):
        make_freecad_plan(rear)

def test_seatless_plan_accepts_omitted_optional_bb_bore():
    document = fixture()
    document['geometry'].pop('bb_bore')
    plan = make_freecad_plan(document)
    assert plan['profile'] == 'seat-tube-less-frame-members-v1'
    assert len(plan['bodies']) == 5
    assert next(body for body in plan['bodies'] if body['name'] == 'bb_shell')['bore'] == 36


def test_seatless_plan_rejects_nonround_down_tube_profiles():
    document = fixture()
    document['geometry']['tube_overrides'] = {'down_tube': {
        'stock_length_mm': 750, 'trim_start_mm': 15, 'source': 'oval regression',
        'stations': [
            {'s_mm': 0, 'kind': 'oval', 'width_mm': 38, 'height_mm': 30, 'wall_mm': 1},
            {'s_mm': 750, 'kind': 'oval', 'width_mm': 38, 'height_mm': 30, 'wall_mm': 1},
        ]}}
    with pytest.raises(ValueError, match='straight round down_tube'):
        make_freecad_plan(document)

