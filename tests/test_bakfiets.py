"""Geometric witnesses and public channels for the two-axis cargo study."""
import json
import math
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.native_runtime import execute, run
from bikecraft.solidcraft import decode_result


ROOT = Path(__file__).resolve().parents[1]
ROAD = ROOT / 'tests/fixtures/core_contract/v1/road.json'
ASSEMBLY = ROAD.with_name('assembly_flat.json')
STEP_THROUGH = ROOT / 'examples/step-through-study.json'
LONG_JOHN = ROOT / 'examples/bakfiets-long-john-study.json'
LONG_JOHN_ANGLE = 32


def payload(angle, options=None, fixture=ROAD):
    return {'document': json.loads(fixture.read_text()), 'handlebar_deg': angle,
            'configuration': options or {}}


def test_parallel_axes_with_equal_arms():
    document = json.loads(ROAD.read_text())
    angle = document['geometry']['head_angle']
    for command in (-60, -22, 0, 29, 60):
        result = run('project.bakfiets', payload(command, {'front_head_angle_deg': angle}))
        assert result['state'] == 'solved'
        assert result['pose']['fork_deg'] == pytest.approx(command, abs=1e-8)
        assert math.dist(result['input_pin_mm'], result['pose']['fork_pin_mm']) == pytest.approx(
            result['tie_rod_length_mm'], abs=1e-8)


def test_nonparallel_pose_and_ground_geometry():
    result = run('project.bakfiets', payload(38, {'front_head_angle_deg': 82, 'fork_arm_mm': 92}, ASSEMBLY))
    assert result['state'] == 'solved'
    pose, neutral, config = (result[key] for key in ('pose', 'neutral', 'configuration'))
    assert abs(pose['fork_deg'] - 38) > .5
    assert math.dist(result['input_pin_mm'], pose['fork_pin_mm']) == pytest.approx(
        result['tie_rod_length_mm'], abs=1e-8)
    pivot = neutral['front_bottom_mm']
    assert math.dist(pivot, pose['front_axle_mm']) == pytest.approx(math.dist(pivot, neutral['front_axle_mm']))
    assert math.dist(pivot, pose['fork_pin_mm']) == pytest.approx(config['fork_arm_mm'])
    assert sum(x*y for x, y in zip(pose['wheel_forward'], pose['wheel_up'])) == pytest.approx(0, abs=1e-10)
    theta = math.radians(neutral['ground_pitch_deg'])
    for axle, radius in ((neutral['rear_axle_mm'], neutral['rear_tire_radius_mm']),
                         (neutral['front_axle_mm'], config['front_tire_radius_mm'])):
        assert axle[0]*math.sin(theta) + axle[2]*math.cos(theta) - radius == pytest.approx(neutral['ground_z_mm'])
    assert neutral['wheelbase_ground_mm'] > 1400
    step = run('project.bakfiets', payload(22, fixture=STEP_THROUGH))
    assert step['state'] == 'solved' and step['pose']['fork_deg'] != 0
    assert [b-a for a,b in zip(neutral['bucket_min_mm'], neutral['bucket_max_mm'])] == pytest.approx(
        [config[key] for key in ('bucket_length_mm', 'bucket_width_mm', 'bucket_height_mm')])


def test_long_john_study_fixture():
    config = json.loads(LONG_JOHN.read_text())
    result = run('project.bakfiets', payload(LONG_JOHN_ANGLE, config, STEP_THROUGH))
    assert result['state'] == 'solved'
    assert result['configuration'] == config
    pose, neutral = result['pose'], result['neutral']
    assert pose['fork_deg'] == pytest.approx(21.7814875592, abs=1e-8)
    assert math.dist(result['input_pin_mm'], pose['fork_pin_mm']) == pytest.approx(
        result['tie_rod_length_mm'], abs=1e-8)
    assert abs(pose['front_axle_mm'][1]) > 10
    assert neutral['rear_tire_radius_mm'] == 359
    graph = result['frame_connectivity']
    assert graph['basis'] == 'shared_nominal_centerline_datum'
    assert graph['anchors_mm'] == {key: neutral[f'{key}_mm'] for key in
                                  ('middle_bottom', 'middle_top', 'front_bottom', 'front_top')}
    assert graph['members'] == {
        'Head_tube_PROXY': ['middle_bottom', 'middle_top'],
        'bakfiets_front_head': ['front_bottom', 'front_top'],
        'bakfiets_upper_boom': ['middle_top', 'front_top'],
        'bakfiets_lower_boom': ['middle_bottom', 'front_bottom'],
    }
    assert graph == run('project.bakfiets', payload(0, config, STEP_THROUGH))['frame_connectivity']
    assert config['front_tire_radius_mm'] == 250
    pitch = math.radians(neutral['ground_pitch_deg'])
    for axle, radius in ((neutral['rear_axle_mm'], neutral['rear_tire_radius_mm']),
                         (neutral['front_axle_mm'], config['front_tire_radius_mm'])):
        assert axle[0]*math.sin(pitch) + axle[2]*math.cos(pitch) - radius == pytest.approx(
            neutral['ground_z_mm'], abs=1e-8)
    assert neutral['wheelbase_ground_mm'] == pytest.approx(1769.000860811642, abs=1e-6)
    assert [b-a for a,b in zip(neutral['bucket_min_mm'], neutral['bucket_max_mm'])] == pytest.approx(
        [670, 520, 340])


def test_unreachable_pose_and_invalid_options():
    result = run('project.bakfiets', payload(65, {'handlebar_arm_mm': 150, 'fork_arm_mm': 25}))
    assert result['state'] == 'unreachable'
    assert result['pose'] is None
    assert len(result['frame_connectivity']['members']) == 4
    assert result['tie_rod_length_mm'] > 0
    for invalid, path in [(payload(71), '/payload/handlebar_deg'),
                          (payload(30, {'fork_arm_mm': 0}), '/payload/configuration/fork_arm_mm')]:
        response = execute({'contract_version': 1, 'operation': 'project.bakfiets', 'payload': invalid})
        assert not response['ok'] and response['errors'][0]['path'] == path


@pytest.mark.asyncio
async def test_cli_and_mcp_read_only(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src'), 'BIKECRAFT_OUTPUT_DIR': str(tmp_path)}
    config = json.loads(LONG_JOHN.read_text())
    cli = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'bakfiets', str(STEP_THROUGH),
                          '--configuration', str(LONG_JOHN), '--angle-deg', str(LONG_JOHN_ANGLE)],
                         check=True, text=True, capture_output=True, env=env)
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            assert any(tool.name == 'project_bakfiets' for tool in (await session.list_tools()).tools)
            result = await session.call_tool('project_bakfiets', payload(LONG_JOHN_ANGLE, config, STEP_THROUGH))
            assert not result.isError
            assert decode_result(result) == json.loads(cli.stdout)
            assert not list(tmp_path.glob('frame-*'))
