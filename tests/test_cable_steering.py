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
    # The outer bound is conditional and does not assert a feasible pose exists.
    assert result['continuous_outer_envelope_mm'] is not None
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
            assert all(route['continuous_outer_envelope_mm'] is not None for route in json.loads(output)['routes'])


def bottle_study(engine):
    document = json.loads(FIXTURE.read_text())['payload']['document']
    response = execute(engine, 'assembly.accessories', document=document, mounts=[
        {'id':'water', 'tube':'head_tube', 'distance_mm':10, 'clock_deg':0,
         'bottle_diameter_mm':100, 'bottle_offset_mm':0}])
    assert response['ok'], response
    document = response['result']['document']
    solved = execute(engine, 'assembly.solve', document=document)
    assert solved['ok'], solved
    bottle = next(p for p in solved['result']['accessories']['primitives'] if p['id'] == 'water_bottle')
    center = [(a+b)/2 for a,b in zip(bottle['start_mm'], bottle['end_mm'])]
    route = document['cables']['routes'][0]
    route['waypoints'] = [center, [center[0] + 120, center[1], center[2]]]
    document['cables'] = {'routes':[route]}
    config = {'moving_waypoints':{route['id']:[1]}, 'from_deg':-10, 'to_deg':10,
              'step_deg':10, 'include_frame_bottles':True}
    return document, config, bottle


def test_bottle_clearance_sample_witness_and_absence(engine):
    document, config, bottle = bottle_study(engine)
    response = execute(engine, 'project.cable_steering', document=document, configuration=config)
    assert response['ok'], response
    poses = response['result']['routes'][0]['poses']
    row = poses[1]['bottle_clearances']['water_bottle']
    assert row['status'] == 'overlap' and row['upper_mm'] < 0
    witness = row['witness_center_mm']
    base, end = bottle['start_mm'], bottle['end_mm']
    length = math.dist(base,end)
    direction = [(b-a)/length for a,b in zip(base,end)]
    relative = [a-b for a,b in zip(witness,base)]
    axial = sum(a*b for a,b in zip(relative,direction))
    radial = math.sqrt(sum((a-axial*b)**2 for a,b in zip(relative,direction)))
    assert 0 < axial < length and radial < bottle['diameter_mm']/2
    assert row['lower_mm'] <= row['upper_mm']
    without = copy.deepcopy(document)
    without.pop('accessories')
    empty = execute(engine, 'project.cable_steering', document=without, configuration=config)
    assert empty['ok'], empty
    assert empty['result']['routes'][0]['poses'][1]['bottle_clearances'] == {}
    old = copy.deepcopy(config)
    old.pop('include_frame_bottles')
    unchanged = execute(engine, 'project.cable_steering', document=document, configuration=old)
    assert unchanged['ok'] and 'bottle_clearances' not in unchanged['result']['routes'][0]['poses'][1]


def test_bottle_clearance_separated_and_unresolved(engine):
    document, config, _ = bottle_study(engine)
    route = document['cables']['routes'][0]
    route['waypoints'] = [[point[0],point[1]+400,point[2]] for point in route['waypoints']]
    response = execute(engine, 'project.cable_steering', document=document, configuration=config)
    assert response['ok'], response
    row = response['result']['routes'][0]['poses'][1]['bottle_clearances']['water_bottle']
    assert row['status'] == 'separated' and row['lower_mm'] > 0
    route['bend_radius_mm'] = 200
    route['waypoints'] = [[385,0,555], [405,0,555], [405,20,555]]
    response = execute(engine, 'project.cable_steering', document=document, configuration=config)
    assert response['ok'], response
    assert response['result']['routes'][0]['poses'][1]['bottle_clearances'] is None


def test_arc_clearance_bounds_contain_independent_dense_curve(engine):
    document, config, bottle = bottle_study(engine)
    center = [(a+b)/2 for a,b in zip(bottle['start_mm'],bottle['end_mm'])]
    # An exact quarter-circle of radius 30 about a center offset 60 mm in X.
    x,y,z = center
    route = document['cables']['routes'][0]
    route['bend_radius_mm'] = 30
    route['waypoints'] = [[x+30,y-100,z], [x+30,y,z], [x+130,y,z]]
    # At zero the rounded path arcs from (x+30,y-30) to (x+60,y).
    response = execute(engine, 'project.cable_steering', document=document, configuration=config)
    assert response['ok'], response
    row = response['result']['routes'][0]['poses'][1]['bottle_clearances']['water_bottle']
    # Independent high-resolution sampling of the mathematical fillet and straight segments.
    from bikecraft.front_clearance import cylinder_distance
    base,end = bottle['start_mm'],bottle['end_mm']
    height = math.dist(base,end)
    axis = [(b-a)/height for a,b in zip(base,end)]
    points = ([[x+30,y-100+70*i/1000,z] for i in range(1001)] +
              [[x+60-30*math.cos(math.pi*i/2000),y-30+30*math.sin(math.pi*i/2000),z] for i in range(1001)] +
              [[x+60+70*i/1000,y,z] for i in range(1001)])
    observed = min(cylinder_distance(p,base,axis,height,bottle['diameter_mm']/2)-route['diameter_mm']/2 for p in points)
    assert row['lower_mm'] <= observed + 1e-7 <= row['upper_mm'] + 0.01


@pytest.mark.asyncio
async def test_bottle_clearance_cli_and_mcp(tmp_path):
    document, config, _ = bottle_study(native_runtime.execute)
    project, configuration = tmp_path/'project.json', tmp_path/'configuration.json'
    project.write_text(json.dumps(document))
    configuration.write_text(json.dumps(config))
    env = {**os.environ, 'PYTHONPATH':str(FIXTURE.parents[1] / 'src')}
    cli = subprocess.check_output([sys.executable,'-m','bikecraft.cli','cable-steering',str(project),
                                   '--configuration',str(configuration)],text=True,env=env)
    params = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            result = await session.call_tool('project_cable_steering',{'document':document,'configuration':config})
            assert not result.isError
            assert json.loads(cli) == decode_result(result)
            assert json.loads(cli)['routes'][0]['poses'][1]['bottle_clearances']['water_bottle']['status'] == 'overlap'


def test_bottle_clearance_work_is_bounded(engine):
    document, config, _ = bottle_study(engine)
    template = document['cables']['routes'][0]
    route_list = []
    for i in range(12):
        route = copy.deepcopy(template)
        route['id'] = f'route-{i}'
        route['waypoints'] = [[float(j), 200.0, 500.0] for j in range(32)]
        route_list.append(route)
    document['cables'] = {'routes':route_list}
    config.update(moving_waypoints={r['id']:[1] for r in route_list}, from_deg=-70, to_deg=70, step_deg=1)
    response = execute(engine,'project.cable_steering',document=document,configuration=config)
    assert not response['ok']
    assert response['errors'][0]['path'] == '/payload/configuration'
    assert '1000000' in response['errors'][0]['message']


def test_continuous_waypoint_extremum_between_sampled_angles(engine):
    document = json.loads(FIXTURE.read_text())['payload']['document']
    route = document['cables']['routes'][0]
    route['waypoints'] = [[385,100,555],[385,-500,555]]
    document['cables'] = {'routes':[route]}
    response = execute(engine,'project.cable_steering',document=document,
        configuration={'moving_waypoints':{route['id']:[1]},'from_deg':-60,'to_deg':40,'step_deg':30})
    assert response['ok'],response
    result = response['result']['routes'][0]
    assert result['continuous_outer_envelope_mm']['max'][1] == pytest.approx(100+route['diameter_mm']/2,abs=1e-4)
    assert result['sampled_envelope_mm']['max'][1] < result['continuous_outer_envelope_mm']['max'][1]-1
    assert result['continuous_outer_envelope_mm']['min'][1] == pytest.approx(-500-route['diameter_mm']/2,abs=1e-4)


def test_continuous_bound_contains_dense_five_route_arcs(engine):
    from bikecraft.cables import CableLayout, resolve_route
    request = json.loads(FIXTURE.read_text())
    payload = request['payload']
    report = engine(request)
    assert report['ok'],report
    solved = execute(engine,'assembly.solve',document=payload['document'])
    assert solved['ok'],solved
    solved = solved['result']
    origin,axis = solved['geometry']['points']['head_top'],solved['geometry']['steering_axis']
    guides = {g['id']:g for g in solved['cables']['guides']}
    layout = CableLayout.model_validate(payload['document']['cables'])
    def rotated(p,angle):
        v = [a-b for a,b in zip(p,origin)]
        dot = sum(a*b for a,b in zip(axis,v))
        cross = [axis[1]*v[2]-axis[2]*v[1],axis[2]*v[0]-axis[0]*v[2],axis[0]*v[1]-axis[1]*v[0]]
        return [o+v0*math.cos(angle)+x*math.sin(angle)+a*dot*(1-math.cos(angle))
                for o,v0,x,a in zip(origin,v,cross,axis)]
    seen_arcs = 0
    for route, row in zip(layout.routes,report['result']['routes']):
        bounds = row['continuous_outer_envelope_mm']
        assert bounds is not None
        indices = payload['configuration']['moving_waypoints'][route.id]
        for angle_deg in [(-60+i*.5) for i in range(241)]:
            waypoints = list(route.waypoints)
            for index in indices:
                waypoints[index-1] = rotated(waypoints[index-1],math.radians(angle_deg))
            resolved = resolve_route(route.model_copy(update={'waypoints':waypoints}),guides)
            if resolved['status'] != 'feasible':
                continue
            for segment in resolved['segments']:
                if segment['kind'] == 'arc':
                    seen_arcs += 1
                    center, normal, start = segment['center_mm'],segment['normal'],segment['start_mm']
                    radial = [a-b for a,b in zip(start,center)]
                    tangent = [normal[1]*radial[2]-normal[2]*radial[1],normal[2]*radial[0]-normal[0]*radial[2],normal[0]*radial[1]-normal[1]*radial[0]]
                    points = [[c+r*math.cos(segment['angle_rad']*t/20)+q*math.sin(segment['angle_rad']*t/20)
                               for c,r,q in zip(center,radial,tangent)] for t in range(21)]
                else:
                    points = [segment['start_mm'],segment['end_mm']]
                for point in points:
                    for coordinate,lower,upper in zip(point,bounds['min'],bounds['max']):
                        assert lower <= coordinate-route.diameter_mm/2+1e-8
                        assert coordinate+route.diameter_mm/2 <= upper+1e-8
    assert seen_arcs > 1000


def test_tangent_tolerance_overrun_is_enclosed(engine):
    from bikecraft.cables import CableLayout, resolve_route
    document = json.loads(FIXTURE.read_text())['payload']['document']
    route = document['cables']['routes'][0]
    route['waypoints'] = [[385,0,555],[1485,0,555],[385,11,555]]
    turn = math.atan2(11,-1100)
    available = 1100 / math.tan(turn/2)
    route['bend_radius_mm'] = available + .5e-7
    assert route['bend_radius_mm'] > 5
    document['cables'] = {'routes':[route]}
    response = execute(engine,'project.cable_steering',document=document,
        configuration={'moving_waypoints':{route['id']:[1]},'from_deg':0,'to_deg':1})
    assert response['ok'], response
    row = response['result']['routes'][0]
    assert row['poses'][0]['status'] == 'feasible'
    route_model = CableLayout.model_validate(document['cables']).routes[0]
    resolved = resolve_route(route_model,{})
    arc = next(segment for segment in resolved['segments'] if segment['kind'] == 'arc')
    # Feasibility tolerance permits this tangent point slightly beyond waypoint 1.
    assert arc['start_mm'][0] < 385-1e-6
    assert row['continuous_outer_envelope_mm']['min'][0] <= arc['start_mm'][0] - route['diameter_mm']/2
