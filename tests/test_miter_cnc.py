"""Numerical and postprocessor witnesses for the X/A simulation program."""
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.solidcraft import decode_result

ROAD = Path('tests/fixtures/core_contract/v1/road.json')
PROFILE = Path('src/bikecraft/studio_assets/miter-cnc-example.json')


def load(path):
    return json.loads(path.read_text())


def report(machine, joint='top_head'):
    return native_runtime.run('frame.miter_cnc', {
        'document':load(ROAD), 'joint':joint, 'machine':machine,
    })


def test_developed_profile_and_machine_mapping():
    machine = {**load(PROFILE), 'x_origin_mm':50, 'a_seam_deg':12, 'x_direction':-1,
               'a_direction':-1, 'tool_diameter_mm':0, 'leave_stock_mm':0}
    result = report(machine)
    miter = native_runtime.run('frame.miter', {'document':load(ROAD), 'joint':'top_head'})
    assert result['scope'] == 'simulation_only'
    assert result['wrap_mm'] == pytest.approx(math.pi * miter['source']['diameter_mm'])
    for sample, point in zip(miter['samples'], result['points'], strict=True):
        expected = max(sample['outer']['axial_mm'], sample['inner']['axial_mm'])
        assert point['cut_axial_mm'] == pytest.approx(expected, abs=1e-8)
        assert point['x_mm'] == pytest.approx(50 - expected, abs=1e-6)
        assert point['a_deg'] == pytest.approx(12 - 360 * sample['wrap_mm'] / result['wrap_mm'], abs=1e-6)
    assert result['points'][0]['x_mm'] == result['points'][-1]['x_mm']
    assert result['points'][-1]['a_deg'] - result['points'][0]['a_deg'] == -360


def test_gcode_postprocessor_and_compensation():
    machine = load(PROFILE)
    result = report(machine, 'down_bb')
    lines = [line for line in result['gcode'].splitlines() if not line.startswith('(')]
    assert lines[0] == 'G21 G90 G54 G40 G49 G80 G61 G94'
    assert lines[1] == 'M0' and lines[3] == 'G93' and lines[-2:] == ['G94','M2']
    rapid = re.fullmatch(r'G0 X(-?\d+\.\d+) A(-?\d+\.\d+)', lines[2])
    assert rapid
    last_x, last_a = map(float, rapid.groups())
    radius = machine['tool_diameter_mm'] / 2
    total = 0
    for line, point in zip(lines[4:-2], result['points'][1:], strict=True):
        move = re.fullmatch(r'G1 X(-?\d+\.\d+) A(-?\d+\.\d+) F(\d+\.\d+)', line)
        assert move
        x, a, feed = map(float, move.groups())
        assert (x, a) == (point['x_mm'], point['a_deg'])
        assert machine['x_range_mm'][0] <= x <= machine['x_range_mm'][1]
        assert machine['a_range_deg'][0] <= a <= machine['a_range_deg'][1]
        dx, da = abs(x - last_x), abs(a - last_a)
        assert dx * feed <= machine['x_max_mm_min'] + 1e-6
        assert da * feed <= machine['a_max_deg_min'] + 1e-6
        assert math.hypot(dx, da * result['wrap_mm'] / 360) * feed <= machine['surface_feed_mm_min'] + 1e-6
        assert point['center_axial_mm'] <= point['cut_axial_mm'] - radius - machine['leave_stock_mm'] + 1e-8
        total += 1 / feed
        last_x, last_a = x, a
    assert total == pytest.approx(result['contour_feed_minutes'], abs=1e-10)
    assert result['interpolation_margin_mm'] > 0
    assert result['points'][0]['x_mm'] == result['points'][-1]['x_mm']


def test_refuses_unusable_contours_and_machine_envelopes():
    machine = load(PROFILE)
    for joint in ('top_seat', 'down_head'):
        with pytest.raises(native_runtime.NativeCoreError, match='sgolatura completa'):
            report(machine, joint)
    for override in ({'x_direction':0}, {'a_direction':True}, {'tool_diameter_mm':-1},
                     {'a_range_deg':[-20,90]}, {'x_range_mm':[100,130]},
                     {'surface_feed_mm_min':0}, {'dialect':'unknown'}):
        with pytest.raises(native_runtime.NativeCoreError):
            report({**machine, **override})


@pytest.mark.asyncio
async def test_cnc_cli_and_mcp():
    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    cli = [sys.executable,'-m','bikecraft.cli','miter-cnc',str(ROAD),'top_head','--machine',str(PROFILE)]
    gcode = subprocess.check_output([*cli,'--format','gcode'],env=env,text=True)
    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            response = await session.call_tool('frame_miter_cnc',{
                'document':load(ROAD),'joint':'top_head','machine':load(PROFILE),
            })
            assert not response.isError
            assert decode_result(response)['gcode'] == gcode


def test_cnc_explicitly_rejects_an_elliptical_development():
    document = load(ROAD.with_name('oval_miter.json'))
    with pytest.raises(native_runtime.NativeCoreError, match='sezione circolare'):
        native_runtime.run('frame.miter_cnc',{
            'document':document, 'joint':'top_head', 'machine':load(PROFILE),
        })
