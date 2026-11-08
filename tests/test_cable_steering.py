"""Independent witnesses for declared cable motion and sampled housing bounds."""
import copy
import json
import math
import os
from pathlib import Path
import subprocess
import sys

import pytest
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from bikecraft import native_runtime, reference_engine
from bikecraft.solidcraft import decode_result


FIXTURE = Path(__file__).resolve().parents[1] / 'examples/cable-steering-study.json'


@pytest.fixture(params=[native_runtime.execute, reference_engine.execute], ids=['native', 'python'])
def engine(request):
    return request.param


def execute(engine, operation, **payload):
    return engine({'contract_version': 1, 'operation': operation, 'payload': payload})


def test_cable_sweep_fixture(engine):
    request = json.loads(FIXTURE.read_text())
    baseline = copy.deepcopy(request)
    response = engine(request)
    assert response['ok'], response
    assert request == baseline
    result = response['result']
    assert result['coverage'] == 'sampled_poses_only'
    assert 'document' not in result
    assert result['step_deg'] == 15
    assert [route['id'] for route in result['routes']] == [
        'front-brake', 'rear-brake', 'front-shift', 'rear-shift', 'dropper']
    for route, failed in zip(result['routes'], [0, 0, 0, 0, 2]):
        assert [pose['angle_deg'] for pose in route['poses']] == list(range(-60, 61, 15))
        assert route['failed_pose_count'] == failed
        assert route['feasible_pose_count'] == 9 - failed
        assert route['sampled_envelope_mm']['min'][0] < route['sampled_envelope_mm']['max'][0]
    assert [pose['status'] for pose in result['routes'][-1]['poses'][-2:]] == [
        'insufficient_length', 'insufficient_length']


def test_straight_route_witness_and_housing_bounds(engine):
    document = json.loads(FIXTURE.read_text())['payload']['document']
    guides = document['cables']['guides'][:1]
    route = document['cables']['routes'][0]
    route['waypoints'] = [[385, 100, 555], {'guide':guides[0]['id']}]
    document['cables'] = {'guides':guides, 'routes':[route]}
    static = execute(engine, 'assembly.solve', document=document)
    assert static['ok'], static
    fixed = static['result']['cables']['guides'][0]['channels'][0]['center_mm']
    response = execute(engine, 'project.cable_steering', document=document,
        configuration={'moving_waypoints':{route['id']:[1]}, 'from_deg':-30, 'to_deg':30, 'step_deg':30})
    assert response['ok'], response
    study, = response['result']['routes']
    head_angle = math.radians(73)
    expected = [fixed]
    for sample in study['poses']:
        angle = math.radians(sample['angle_deg'])
        # The neutral moving endpoint is 100 mm along Y from the axis.
        rotated = [385 - 100 * math.sin(head_angle) * math.sin(angle),
                   100 * math.cos(angle),
                   555 - 100 * math.cos(head_angle) * math.sin(angle)]
        expected.append(rotated)
        assert sample['length_mm'] == pytest.approx(math.dist(rotated, fixed))
    radius = route['diameter_mm'] / 2
    assert study['sampled_envelope_mm']['min'] == pytest.approx([min(a) - radius for a in zip(*expected)])
    assert study['sampled_envelope_mm']['max'] == pytest.approx([max(a) + radius for a in zip(*expected)])


def test_sampled_envelope_contains_arc_extremum(engine):
    document = json.loads(FIXTURE.read_text())['payload']['document']
    route = document['cables']['routes'][0]
    route.update(bend_radius_mm=30, waypoints=[[385, 0, 555], [485, 100, 555], [385, 200, 555]])
    document['cables'] = {'routes':[route]}
    # The declared moving point is on the steering axis. Every sampled pose
    # therefore has the same 90° fillet, whose furthest X is between chord samples.
    response = execute(engine, 'project.cable_steering', document=document,
        configuration={'moving_waypoints':{route['id']:[1]}, 'from_deg':0, 'to_deg':1})
    assert response['ok'], response
    result, = response['result']['routes']
    exact_housing_x = 485 - 30 * math.sqrt(2) + 30 + route['diameter_mm'] / 2
    max_x = result['sampled_envelope_mm']['max'][0]
    assert exact_housing_x <= max_x <= exact_housing_x + 0.15


def test_failed_samples_are_excluded_from_bounds(engine):
    document = json.loads(FIXTURE.read_text())['payload']['document']
    route = document['cables']['routes'][0]
    route.update(bend_radius_mm=200, waypoints=[[385, 0, 555], [405, 0, 555], [405, 20, 555]])
    document['cables'] = {'routes':[route]}
    response = execute(engine, 'project.cable_steering', document=document,
        configuration={'moving_waypoints':{route['id']:[1]}, 'from_deg':0, 'to_deg':1})
    assert response['ok'], response
    result, = response['result']['routes']
    assert result['feasible_pose_count'] == 0
    assert result['sampled_envelope_mm'] is None
    assert result['failed_pose_count'] == 2


@pytest.mark.parametrize('changes', [
    {'moving_waypoints':{'front-brake':[3]}},
    {'moving_waypoints':{'front-brake':[1, 1]}},
    {'moving_waypoints':{'front-brake':[0]}},
    {'moving_waypoints':{'absent':[1]}},
    {'moving_waypoints':{'front-brake':[True]}},
    {'from_deg':70},
    {'step_deg':0},
])
def test_cable_sweep_rejects_implicit_or_invalid_motion(engine, changes):
    request = json.loads(FIXTURE.read_text())
    request['payload']['configuration'].update(changes)
    response = engine(request)
    assert response['ok'] is False and 'result' not in response
    assert response['errors'][0]['code'] == 'validation_error'
    assert response['errors'][0]['path'] == '/payload/configuration'


@pytest.mark.asyncio
async def test_cable_sweep_cli_and_mcp(tmp_path):
    payload = json.loads(FIXTURE.read_text())['payload']
    project, configuration = tmp_path/'project.json', tmp_path/'configuration.json'
    project.write_text(json.dumps(payload['document']))
    configuration.write_text(json.dumps(payload['configuration']))
    env = {**os.environ, 'PYTHONPATH':str(FIXTURE.parents[1] / 'src')}
    output = subprocess.check_output([sys.executable, '-m', 'bikecraft.cli',
        'cable-steering', str(project), '--configuration', str(configuration)], text=True, env=env)
    parameters = StdioServerParameters(command=sys.executable, args=['-m','bikecraft.server'], env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            result = await session.call_tool('project_cable_steering', payload)
            assert not result.isError, result
            assert json.loads(output) == decode_result(result)
