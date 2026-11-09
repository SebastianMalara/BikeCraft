"""Beam with declared rear plates exports as separate real FreeCAD bodies."""
import json
import math
import os
from pathlib import Path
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
FIXTURE = ROOT / 'examples/beam-plate-path-study.json'


def fixture():
    return json.loads(FIXTURE.read_text())


def _plate_bounds(body):
    origin = body['origin']
    x, y = body['x_axis'], body['y_axis']
    normal = [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2],
              x[0] * y[1] - x[1] * y[0]]
    points = []
    for u in (-body['length'] / 2, body['length'] / 2):
        for v in (-body['height'] / 2, body['height'] / 2):
            for depth in (0, body['thickness']):
                points.append([origin[i] + x[i] * u + y[i] * v + normal[i] * depth
                               for i in range(3)])
    return [[min(point[i] for point in points) for i in range(3)],
            [max(point[i] for point in points) for i in range(3)]]


def test_rear_beam_plan_reuses_dropout_centres_and_abstract_axle():
    document = fixture()
    before = FIXTURE.read_text()
    _, beam = load_beam_document(document)
    support = beam['rear_support']
    plan = make_freecad_plan(document)
    assert plan['profile'] == 'explicit-beam-graph-rear-v1'
    assert len(plan['bodies']) == 10
    names = {body['name'] for body in plan['bodies']}
    assert names == set(beam['modeled_bodies'])
    assert names == {'Head_tube_PROXY', 'BB_shell_PROXY', 'extra_tube_beam_front',
                     'extra_tube_chain_left', 'extra_tube_chain_drive',
                     'extra_tube_rear_left', 'extra_tube_rear_drive',
                     'rear_dropout_left', 'rear_dropout_drive', 'beam_rear_axle'}
    left, drive = (next(body for body in plan['bodies'] if body['name'] ==
                        'rear_dropout_' + side) for side in ('left', 'drive'))
    assert left['origin'] == [support['dropouts']['carrier_origin_mm'][0],
                              support['dropouts']['left_reference_y_mm'],
                              support['dropouts']['carrier_origin_mm'][2]]
    assert drive['origin'] == [support['dropouts']['carrier_origin_mm'][0],
                               support['dropouts']['drive_reference_y_mm'],
                               support['dropouts']['carrier_origin_mm'][2]]
    assert left['y_axis'] == [0, 0, -1] and drive['y_axis'] == [0, 0, 1]
    axle = next(body for body in plan['bodies'] if body['name'] == 'beam_rear_axle')
    assert axle['start'] == support['axle']['start_mm']
    assert axle['end'] == support['axle']['end_mm']
    assert not any('bridge' in name or 'axle_join' in name for name in names)
    assert FIXTURE.read_text() == before


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_freecad_rear_beam_fcstd_and_step_reopen(tmp_path):
    document = fixture()
    plan = make_freecad_plan(document)
    native = build_freecad(document, tmp_path / 'beam-rear.FCStd')
    assert native['profile'] == plan['profile'] and len(native['bodies']) == 10
    support = json.loads(FIXTURE.read_text())
    for body in plan['bodies']:
        if body['kind'] == 'dropout_plate':
            expected = _plate_bounds(body)
            measured = native['bodies'][body['name']]['bbox_mm']
            assert all(abs(a - b) < 1e-6 for first, second in zip(measured, expected)
                       for a, b in zip(first, second))
            expected_volume = (body['length'] * body['height'] * body['thickness']
                              - math.pi * (body['hole_diameter'] / 2) ** 2 * body['thickness'])
            assert native['bodies'][body['name']]['volume_mm3'] == pytest.approx(expected_volume)
    axle = native['bodies']['beam_rear_axle']
    assert axle['volume_mm3'] == pytest.approx(math.pi * (11.8 / 2) ** 2 * 162)
    step = build_freecad_step(document, tmp_path / 'beam-rear.step')
    assert step['profile'] == plan['profile'] and step['units'] == 'mm'
    assert step['solid_count'] == step['validated_bodies'] == 10
    assert step['matching'] == 'geometry_multiset'


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
@pytest.mark.asyncio
async def test_real_freecad_rear_beam_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    target = tmp_path / 'cli.FCStd'
    report = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(FIXTURE), str(target)],
        env=env, text=True, timeout=120))
    assert report['profile'] == 'explicit-beam-graph-rear-v1' and len(report['bodies']) == 10
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        reply = await session.call_tool('freecad_build', {'document': fixture()})
        assert not reply.isError
        mcp = decode_result(reply)
        assert mcp['profile'] == report['profile'] and set(mcp['bodies']) == set(report['bodies'])
