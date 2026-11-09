"""Independent geometry and public-channel witnesses for the tandem study."""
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
FIXTURES = ROOT / 'tests/fixtures/core_contract/v1'
ROAD = FIXTURES / 'road.json'
EXAMPLE_FRAME = ROOT / 'examples/tandem-reference-frame.json'
EXAMPLE_CONFIG = ROOT / 'examples/tandem-two-station-study.json'


def payload(options=None, file=ROAD):
    return {'document':json.loads(file.read_text()), 'configuration':options or {}}


def test_stations_and_neutral_ground():
    result = run('project.tandem', payload({'boom_x_mm':805,'stoker_bb_z_mm':27}, FIXTURES/'assembly_flat.json'))
    assert result['captain']['bb_mm'] == [0,0,0]
    assert result['stoker']['bb_mm'] == [-805,0,27]
    assert result['captain']['handlebar_mm'] is not None
    assert result['frame_connectivity'] is None
    config = result['configuration']
    assert math.dist(result['stoker']['bb_mm'],result['stoker']['saddle_mm']) == pytest.approx(
        config['stoker_seat_length_mm'] + config['stoker_saddle_rise_mm'])
    theta = math.radians(result['ground']['pitch_deg'])
    front, rear = (result['wheels'][key] for key in ('front','rear'))
    contacts = []
    for wheel in (front,rear):
        x, _, z = wheel['center_mm']
        contacts.append(x*math.cos(theta)-z*math.sin(theta))
        assert x*math.sin(theta)+z*math.cos(theta)-wheel['radius_mm'] == pytest.approx(result['ground']['z_mm'])
    assert result['ground']['wheelbase_mm'] == pytest.approx(contacts[0]-contacts[1])
    assert result['timing']['center_distance_mm'] == pytest.approx(math.hypot(805,27))


def test_independent_chain_loops_and_disjoint_planes():
    result = run('project.tandem', payload())
    timing, drive = result['timing'], result['final_drive']
    assert timing['state'] == drive['state'] == 'solved'
    assert all(center[1] > 0 for center in timing['centers_mm'])
    assert all(center[1] < 0 for center in drive['centers_mm'])
    radius = 12.7/(2*math.sin(math.pi/42))
    assert timing['ideal_loop_length_mm'] == pytest.approx(2*730+2*math.pi*radius)
    changed = run('project.tandem', payload({'timing_captain_teeth':44,'timing_stoker_teeth':40}))
    link = changed['timing']
    assert link['speed_ratio'] == pytest.approx(44/40)
    points = link['outline_mm']
    for first,last in ((points[32],points[33]), (points[-1],points[0])):
        line = [b-a for a,b in zip(first,last)]
        center = link['centers_mm'][0] if first == points[32] else link['centers_mm'][1]
        assert sum(d*(p-c) for d,p,c in zip(line,first,center)) == pytest.approx(0,abs=1e-7)
    off_plane = run('project.tandem', payload({'timing_stoker_line_mm':49}))
    assert off_plane['timing']['state'] == 'misaligned'
    assert off_plane['timing']['chainline_offset_mm'] == 4
    assert off_plane['timing']['ideal_loop_length_mm'] is None and not off_plane['timing']['outline_mm']
    assert off_plane['final_drive'] == drive
    overlap = run('project.tandem', payload({'chain_pitch_mm':25.4,'drive_ring_teeth':100,'rear_cog_teeth':60}))
    assert overlap['final_drive']['state'] == 'overlap'
    assert overlap['final_drive']['ideal_loop_length_mm'] is None


def test_invalid_dimensions_and_step_through_reference():
    response = execute({'contract_version':1,'operation':'project.tandem','payload':payload({'boom_x_mm':0})})
    assert not response['ok'] and response['errors'][0]['path'] == '/payload/configuration/boom_x_mm'
    result = run('project.tandem', payload(file=ROOT/'examples/step-through-study.json'))
    roles = {part['id'] for part in result['members']}
    assert {'boom','stoker-seat','extra_tube_traverso-basso'} <= roles and 'top_tube' not in roles
    assert result['frame_connectivity'] is not None


@pytest.mark.asyncio
async def test_tandem_cli_and_mcp(tmp_path):
    options = {'boom_x_mm':775,'stoker_bb_z_mm':12}
    file = tmp_path/'configuration.json'
    file.write_text(json.dumps(options))
    env = {**os.environ,'PYTHONPATH':str(ROOT/'src')}
    cli = subprocess.run([sys.executable,'-m','bikecraft.cli','tandem',str(ROAD),'--configuration',str(file)],
                         check=True,capture_output=True,text=True,env=env)
    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            assert any(tool.name=='project_tandem' for tool in (await session.list_tools()).tools)
            result = await session.call_tool('project_tandem',payload(options))
            assert not result.isError
            assert decode_result(result) == json.loads(cli.stdout)


@pytest.mark.asyncio
async def test_saved_two_station_example_cli_and_mcp():
    document = json.loads(EXAMPLE_FRAME.read_text())
    config = json.loads(EXAMPLE_CONFIG.read_text())
    before = json.dumps(document, sort_keys=True)
    env = {**os.environ, 'PYTHONPATH':str(ROOT/'src')}
    output = subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'tandem',
        str(EXAMPLE_FRAME), '--configuration', str(EXAMPLE_CONFIG)], env=env, text=True)
    cli = json.loads(output)
    assert cli['configuration'] == config
    boom = next(member for member in cli['members'] if member['id'] == 'boom')
    assert boom['points'] == [[0, 0, 0], [-805, 0, 27]]
    graph = cli['frame_connectivity']
    assert graph['basis'] == 'shared_nominal_centerline_datum'
    assert graph['abstract_anchors'] == ['rear_axle']
    assert graph['anchors_mm']['rear_axle'] == cli['wheels']['rear']['center_mm']
    assert graph['members']['tandem_boom'] == ['captain_bb', 'stoker_bb']
    assert [graph['anchors_mm'][key] for key in graph['members']['tandem_boom']] == boom['points']
    assert cli['timing']['state'] == cli['final_drive']['state'] == 'solved'
    assert cli['timing']['center_distance_mm'] == pytest.approx(math.hypot(805, 27))
    assert json.dumps(document, sort_keys=True) == before
    parameters = StdioServerParameters(command=sys.executable, args=['-m','bikecraft.server'], env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            result = await session.call_tool('project_tandem', {'document':document, 'configuration':config})
            assert not result.isError
            assert decode_result(result) == cli
