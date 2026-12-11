import json
import math
import os
from pathlib import Path

import pytest

from bikecraft import native_runtime, reference_engine
from bikecraft.geometry import norm, sub


@pytest.fixture(params=[reference_engine.execute, native_runtime.execute], ids=['reference', 'native'])
def core(request):
    def call(operation, payload, error=None):
        response = request.param({'contract_version': 1, 'operation': operation, 'payload': payload})
        if error:
            assert not response['ok'] and error in response['errors'][0]['message'], response
        else:
            assert response['ok'], response
            return response['result']
    return call


def edit(core, document, changes, error=None):
    result = core('assembly.cables', {'document': document, 'changes': changes}, error)
    return result['document'] if result else None


def solve(core, document):
    return core('assembly.solve', {'document': document})['cables']


def test_guide_stations_and_channels(core):
    frame = core('project.new', {'preset': 'road'})['document']
    first = {'id': 'four', 'distance_mm': 130, 'channels': 4}
    doc = edit(core, frame, {'guides': [first]})
    four = solve(core, doc)['guides'][0]
    assert four['outward'] == pytest.approx([0, -1, 0])
    assert [ch['channel'] for ch in four['channels']] == [1, 2, 3, 4]
    centers = [ch['center_mm'] for ch in four['channels']]
    assert [norm(sub(a,b)) for a,b in zip(centers, centers[1:])] == pytest.approx([8,8,8])
    assert len(four['primitives']) == 5
    length = four['tube_length_mm']
    doc = edit(core, doc, {'guides': [first, {'id':'from-head', 'reference':'end', 'distance_mm':length-130,
                                             'kind':'port', 'clock_deg':90}]})
    port = solve(core, doc)['guides'][1]
    assert port['axis_origin_mm'] == pytest.approx(four['axis_origin_mm'])
    assert port['outward'][2] > 0
    # The reference engine's SolidCraft stadium cut, or the native CAD cut (#231).
    assert port['port_status'] in ('straight_round_host', 'cad_cut')
    assert 'cables' not in edit(core, doc, None)


def test_route_circle_and_radius_conflict(core):
    frame = core('project.new', {'preset':'road'})['document']
    route = {'id':'brake', 'purpose':'rear_brake', 'waypoints':[[0,0,0],[100,0,0],[100,60,0]], 'bend_radius_mm':20}
    doc = edit(core, frame, {'routes':[route]})
    path = solve(core, doc)['routes'][0]
    assert path['status'] == 'feasible'
    assert path['available_radius_mm'] == pytest.approx(60)
    assert path['length_mm'] == pytest.approx(120 + 10*math.pi)
    line, arc, tail = path['segments']
    assert line['end_mm'] == arc['start_mm'] == pytest.approx([80,0,0])
    assert arc['center_mm'] == pytest.approx([80,20,0])
    assert tail['start_mm'] == arc['end_mm'] == pytest.approx([100,20,0])
    assert all(norm(sub(p,arc['center_mm'])) == pytest.approx(20) for p in path['points_mm'][1:-1])
    route['waypoints'] = [[0,0,0],[100,0,0],[100,60,0],[160,60,0]]
    route['bend_radius_mm'] = 35
    path = solve(core, edit(core, doc, {'routes':[route]}))['routes'][0]
    assert path['status'] == 'insufficient_length'
    assert path['available_radius_mm'] == pytest.approx(30)
    assert path['length_mm'] is None
    assert path['segments'] == []


def test_cable_guide_reference_and_geometry_edit(core):
    frame = core('project.new', {'preset':'gravel'})['document']
    frame = core('project.rear_triangle', {'document':frame})['document']
    guide = {'id':'stay', 'tube':'chain_left', 'reference':'end', 'distance_mm':80, 'channels':2}
    route = {'id':'rear-brake','waypoints':[[120,-100,20], {'guide':'stay','channel':2},[-360,-80,0]]}
    doc = edit(core, frame, {'guides':[guide], 'routes':[route]})
    report = solve(core, doc)
    before = report['guides'][0]
    assert before['tube_length_mm'] - before['station_mm'] == pytest.approx(80)
    assert report['routes'][0]['status'] == 'sharp_waypoint'
    assert report['routes'][0]['sharp_waypoints'] == [2]
    assert report['routes'][0]['points_mm'][1] == before['channels'][1]['center_mm']
    updated = core('project.geometry', {'document':doc, 'changes':{'chainstay':455}})['document']
    after = solve(core, updated)
    assert updated['cables'] == doc['cables']
    assert after['guides'][0]['axis_origin_mm'] != before['axis_origin_mm']
    assert after['routes'][0]['points_mm'][1] == after['guides'][0]['channels'][1]['center_mm']
    edit(core, updated, {'guides':[]}, error='missing guide or channel')


def test_cables_draw_side_and_top(core):
    frame = core('project.new', {'preset':'road'})['document']
    doc = edit(core, frame, {'guides':[{'id':'clip'},{'id':'port','kind':'port'}],
                             'routes':[{'id':'brake', 'waypoints':[[100,0,100],[200,0,100]]}]})
    from bikecraft.assembly import AssemblyDocument
    from bikecraft.drawing import draw_assembly
    for view in ('side','top'):
        for svg in (native_runtime.preview(doc, view)['svg'], draw_assembly(AssemblyDocument.model_validate(doc), view)):
            assert 'data-cable-guide="port"' in svg
            assert 'data-cable-guide="clip"' in svg
            assert 'data-cable-route="brake"' in svg

@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
async def test_cables_solidcraft_guides_and_one_wall_ports(tmp_path):
    from bikecraft.assembly import AssemblyDocument
    from bikecraft.solidcraft import build_assembly

    frame = native_runtime.run('project.new', {'preset':'road'})['document']
    document = native_runtime.run('assembly.cables', {'document': frame, 'changes': {'guides':[
        {'id':'four','channels':4,'distance_mm':170},
        {'id':'entry','kind':'port','length_mm':13,'width_mm':5,'distance_mm':320},
        {'id':'exit','kind':'port','length_mm':7,'width_mm':7,'distance_mm':210,'clock_deg':180},
        {'id':'seat','kind':'port','tube':'seat_tube','distance_mm':145},
        {'id':'top','kind':'port','tube':'top_tube','distance_mm':230,'clock_deg':-90},
    ]}})['document']
    modeled = AssemblyDocument.model_validate(document)
    baseline = await build_assembly(modeled.model_copy(update={'cables':None}), root=tmp_path)
    result = await build_assembly(modeled, root=tmp_path)
    folder = Path(result['directory'])
    validation = json.loads((folder / 'validation.json').read_text())
    tube = next(row for row in validation['tube_checks'] if row['body'] == 'down_tube')
    assert [cut['guide'] for cut in tube['cable_ports']] == ['entry','exit']
    assert tube['cable_ports'][0]['removed_volume_mm3'] == pytest.approx(29.8992, abs=.01)
    assert tube['cable_port_topology_passed']
    top = next(row for row in validation['tube_checks'] if row['body'] == 'top_tube')
    assert top['cable_port_topology_passed']
    assert [cut['guide'] for cut in top['cable_ports']] == ['top']
    baseline_validation = json.loads((Path(baseline['directory']) / 'validation.json').read_text())
    previous = next(row for row in baseline_validation['tube_checks'] if row['body'] == 'down_tube')
    measured_loss = previous['cad_volume_mm3'] - tube['cad_volume_mm3']
    assert measured_loss == pytest.approx(sum(c['removed_volume_mm3'] for c in tube['cable_ports']), abs=.2)
    assert len(validation['cable_checks']) == 5
    assert all(row['passed'] for row in validation['cable_checks'])
    assert all(row['passed'] and row['closed'] for row in validation['step_roundtrip']['body_checks'])


def test_cable_housing_planning_preserves_unmodeled_routes():
    import math
    from bikecraft.cables_cad import MAX_HOUSING_SEGMENTS, arc_housing_bounds, housing_plan
    from bikecraft.solidcraft import command

    angle = 3 * math.pi / 4
    arc = {'kind': 'arc', 'start_mm': [10, 0, 0], 'end_mm': [10 * math.cos(angle), 10 * math.sin(angle), 0],
           'center_mm': [0, 0, 0], 'normal': [0, 0, 1], 'radius_mm': 10, 'angle_rad': angle}
    lower, upper, volume = arc_housing_bounds({**arc, 'diameter_mm': 4})
    assert lower == pytest.approx([12 * math.cos(angle), 0, -2])
    assert upper == pytest.approx([12, 12, 2])
    assert volume == pytest.approx(math.pi * 4 * 10 * angle)

    valid = {'id': 'valid', 'status': 'feasible', 'diameter_mm': 4, 'segments': [arc]}
    tight = {**valid, 'id': 'tight', 'diameter_mm': 12, 'segments': [{**arc, 'radius_mm': 5}]}
    unresolved = {**valid, 'id': 'unresolved', 'status': 'insufficient_length', 'segments': []}
    commands, plan = housing_plan({'routes': [valid, tight, unresolved]}, command)
    assert [row['status'] for row in plan['routes']] == ['modeled', 'bend_too_tight_for_solid', 'insufficient_length']
    assert [step['params']['body_name'] for step in commands if step['command'] == 'solid.pipe'] == ['cable_housing_valid_1']
    segment = {'kind': 'line', 'start_mm': [0, 0, 0], 'end_mm': [10, 0, 0]}
    too_many = {'routes': [{**valid, 'segments': [segment] * count, 'id': str(count)}
                           for count in (MAX_HOUSING_SEGMENTS // 2, MAX_HOUSING_SEGMENTS // 2 + 1)]}
    commands, plan = housing_plan(too_many, command)
    assert not commands and not plan['primitives']
    assert all(row['status'] == 'cad_segment_limit' and not row['bodies'] for row in plan['routes'])


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
async def test_five_nominal_housings_are_reopened_in_solidcraft_and_step(tmp_path):
    from bikecraft.assembly import AssemblyDocument
    from bikecraft.solidcraft import build_assembly

    data = json.loads(Path('examples/cable-steering-study.json').read_text())['payload']['document']
    result = await build_assembly(AssemblyDocument.model_validate(data), root=tmp_path)
    folder = Path(result['directory'])
    validation = json.loads((folder / 'validation.json').read_text())
    housing = validation['cable_housing']
    assert len(housing['routes']) == 5
    assert all(route['status'] == 'modeled' and len(route['bodies']) == 3 for route in housing['routes'])
    names = {name for route in housing['routes'] for name in route['bodies']}
    assert len(names) == 15
    assert {row['body'] for row in housing['body_checks'] if row['passed']} == names
    step_names = {row['body'] for row in validation['step_roundtrip']['body_checks'] if row['passed']}
    assert names <= step_names
    native_names = {row['body'] for row in validation['native_roundtrip']['body_checks'] if row['passed']}
    assert names <= native_names



@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
async def test_five_off_grid_housings_fit_the_continuous_envelope(tmp_path):
    from bikecraft.assembly import AssemblyDocument
    from bikecraft.solidcraft import build_assembly

    payload = json.loads(Path('examples/cable-steering-study.json').read_text())['payload']
    analysis = native_runtime.run('project.cable_steering', payload)
    document, config = payload['document'], payload['configuration']
    angle_deg = 17.25
    assert all(angle_deg != pose['angle_deg'] for route in analysis['routes'] for pose in route['poses'])
    origin, axis = analysis['axis_origin_mm'], analysis['axis']
    half = math.radians(angle_deg / 2)
    imaginary = [component * math.sin(half) for component in axis]

    def cross(a, b):
        return [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]

    # Use quaternion rotation to place the off-grid pose independently of the sweep.
    for route in document['cables']['routes']:
        for index in config['moving_waypoints'][route['id']]:
            local = sub(route['waypoints'][index-1], origin)
            tangent = cross(imaginary, local)
            radial = cross(imaginary, tangent)
            route['waypoints'][index-1] = [
                origin[i] + local[i] + 2*(math.cos(half)*tangent[i] + radial[i]) for i in range(3)
            ]

    build = await build_assembly(AssemblyDocument.model_validate(document), root=tmp_path)
    folder = Path(build['directory'])
    validation = json.loads((folder/'validation.json').read_text())
    limits = {row['id']:row['continuous_outer_envelope_mm'] for row in analysis['routes']}
    routes = validation['cable_housing']['routes']
    assert len(routes) == 5
    assert all(row['status'] == 'modeled' and len(row['bodies']) == 3 for row in routes)
    for mode in ('native', 'step'):
        measurements = json.loads((folder/f'{mode}-measurements.json').read_text())
        boxes = {body['name']:body['bbox'] for body in measurements['bodies']}
        names = {row['body']:row['step_body'] for row in validation[f'{mode}_roundtrip']['body_checks']
                 if row['passed']}
        for route in routes:
            outer = limits[route['id']]
            for body in route['bodies']:
                actual = boxes[names[body]]
                assert all(lo <= bound for lo,bound in zip(outer['min'],actual['min']))
                assert all(bound <= hi for bound,hi in zip(actual['max'],outer['max']))
