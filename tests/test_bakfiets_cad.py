"""Long-john CAD follows the independent steering linkage datums."""
import json
import math
import os
from pathlib import Path

import pytest

from bikecraft.solidcraft import compile_bakfiets

ROOT = Path(__file__).resolve().parents[1]
DOC = json.loads((ROOT/'examples/step-through-study.json').read_text())
CONFIG = json.loads((ROOT/'examples/bakfiets-long-john-study.json').read_text())


def test_long_john_frame_pose_datums_and_volumes():
    plan = compile_bakfiets(DOC, CONFIG, 32)
    report, tubes = plan['bakfiets'], plan['geometry']['tubes']
    neutral, pose = report['neutral'], report['pose']
    ends = {'front_head':(neutral['front_bottom_mm'], neutral['front_top_mm']),
            'upper_boom':(neutral['middle_top_mm'], neutral['front_top_mm']),
            'lower_boom':(neutral['middle_bottom_mm'], neutral['front_bottom_mm']),
            'input_arm':(neutral['middle_bottom_mm'], report['input_pin_mm']),
            'output_arm':(neutral['front_bottom_mm'], pose['fork_pin_mm']),
            'tie_rod':(report['input_pin_mm'], pose['fork_pin_mm']),
            'fork_proxy':(neutral['fork_crown_mm'], pose['front_axle_mm'])}
    assert math.dist(neutral['middle_bottom_mm'], neutral['front_bottom_mm']) == pytest.approx(math.hypot(820, 183.6))
    assert math.dist(*ends['tie_rod']) == pytest.approx(report['tie_rod_length_mm'], abs=1e-8)
    assert math.dist(*ends['input_arm']) == pytest.approx(CONFIG['handlebar_arm_mm'])
    assert math.dist(*ends['output_arm']) == pytest.approx(CONFIG['fork_arm_mm'])
    assert pose['fork_deg'] == pytest.approx(21.4307953830)
    for role,(start,end) in ends.items():
        tube = tubes['bakfiets_'+role]
        assert tube['start'] == start and tube['end'] == end
        od, wall = tube['stock']['od'], tube['profile'][0][1]
        assert tube['volume_mm3'] == pytest.approx(math.pi * (od*wall-wall**2) * math.dist(start,end))
    names = {item['params']['body_name'] for item in plan['commands']
             if item['command'].startswith('solid.') and 'body_name' in item['params']}
    assert {'Head_tube_PROXY', 'bakfiets_front_head', 'bakfiets_tie_rod', 'extra_tube_traverso_basso'} <= names


def assert_fixed_frame_graph(plan):
    graph = plan['bakfiets_frame_connectivity']
    assert graph == plan['bakfiets']['frame_connectivity']
    assert graph['basis'] == 'shared_nominal_centerline_datum'
    assert graph['members'] == {
        'Head_tube_PROXY': ['middle_bottom', 'middle_top'],
        'bakfiets_front_head': ['front_bottom', 'front_top'],
        'bakfiets_upper_boom': ['middle_top', 'front_top'],
        'bakfiets_lower_boom': ['middle_bottom', 'front_bottom'],
    }
    anchors = graph['anchors_mm']
    assert set(anchors) == {'middle_bottom', 'middle_top', 'front_bottom', 'front_top'}
    assert anchors['middle_bottom'] == plan['geometry']['points']['head_bottom']
    assert anchors['middle_top'] == plan['geometry']['points']['head_top']
    for member, (start, end) in graph['members'].items():
        if member != 'Head_tube_PROXY':
            tube = plan['geometry']['tubes'][member]
            assert (anchors[start], anchors[end]) == (tube['start'], tube['end'])


def test_fixed_frame_graph_is_independent_of_steering_and_bucket():
    straight = compile_bakfiets(DOC, CONFIG, 0)
    steered = compile_bakfiets(DOC, CONFIG, 32, bucket_wall_mm=5)
    assert_fixed_frame_graph(straight)
    assert_fixed_frame_graph(steered)
    assert straight['bakfiets_frame_connectivity'] == steered['bakfiets_frame_connectivity']
    assert straight['geometry']['tubes']['bakfiets_tie_rod'] != steered['geometry']['tubes']['bakfiets_tie_rod']


def test_assembly_is_rejected_rather_than_silently_dropping_components():
    assembly = json.loads((ROOT/'tests/fixtures/core_contract/v1/assembly_flat.json').read_text())
    with pytest.raises(ValueError, match='frame document, not an assembly'):
        compile_bakfiets(assembly)


def test_unreachable_pose_rejected():
    with pytest.raises(ValueError, match='unreachable or singular'):
        compile_bakfiets(DOC, {'handlebar_arm_mm':150, 'fork_arm_mm':25}, 65)


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_cad_native_and_step_roundtrip(tmp_path):
    from bikecraft.solidcraft import build_bakfiets
    result = await build_bakfiets(DOC, CONFIG, 32, root=tmp_path)
    folder = Path(result['directory'])
    plan = json.loads((folder/'plan.json').read_text())
    assert_fixed_frame_graph(plan)
    checks = json.loads((folder/'validation.json').read_text())
    assert {f'bakfiets_{name}' for name in ('front_head','upper_boom','lower_boom','input_arm','output_arm','tie_rod','fork_proxy')} <= {row['body'] for row in checks['tube_checks']}
    assert all(row['passed'] for row in checks['tube_checks'])
    for key in ('native_roundtrip','step_roundtrip'):
        bodies = {row['body'] for row in checks[key]['body_checks'] if row['passed']}
        assert len(bodies) == len(checks[key]['body_checks'])
        assert set(plan['bakfiets_frame_connectivity']['members']) <= bodies
    assert Path(result['native']).stat().st_size and Path(result['step']).stat().st_size


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_mcp_build(tmp_path):
    import sys
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result
    env = {**os.environ, 'BIKECRAFT_OUTPUT_DIR':str(tmp_path)}
    async with stdio_client(StdioServerParameters(command=sys.executable, args=['-m','bikecraft.server'], env=env)) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            assert 'bakfiets_build' in {tool.name for tool in (await session.list_tools()).tools}
            result = await session.call_tool('bakfiets_build', {'document':DOC,'configuration':CONFIG,'handlebar_deg':32})
            assert not result.isError
            report = decode_result(result)
            assert report['status'] == 'complete'
            assert_fixed_frame_graph(json.loads((Path(report['directory'])/'plan.json').read_text()))
