"""Independent straight-tube witness through the public CLI and real MCP stdio."""
import json
import math
import os
from pathlib import Path
import subprocess
import sys

import pytest
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from bikecraft.projects import create_project
from bikecraft.solidcraft import decode_result


def expected_chainstay(geometry, gap, radius=None):
    """Distance to an inclined straight tube, with an interior perpendicular foot."""
    angle = math.radians(geometry['seat_angle'])
    radius = radius if radius is not None else geometry['rear_bsd']/2 + geometry['rear_tire_height']
    horizontal = (radius + geometry['seat_od']/2 + gap + geometry['bb_drop']*math.cos(angle))/math.sin(angle)
    foot = horizontal*math.cos(angle) + geometry['bb_drop']*math.sin(angle)
    assert 0 < foot < geometry['seat_length']
    chainstay = math.hypot(horizontal, geometry['bb_drop'])
    assert chainstay - geometry['bb_od']/2 - radius > gap  # BB is not limiting this fixture.
    return chainstay


def test_cli_gap_edit_uses_real_public_transaction_and_preserves_source(tmp_path):
    document = create_project('gravel').model_dump(mode='json')
    document['geometry']['seat_bend_offset'] = 0
    source = tmp_path/'original frame.json'
    source.write_text(json.dumps(document))
    original = source.read_bytes()
    geometry = document['geometry']
    values = {'reach':geometry['reach'], 'stack':geometry['stack'], 'rear_wheel_gap':12}
    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    result = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'geometry', str(source),
                             '--mode', 'reach_stack', '--values', json.dumps(values)],
                            env=env, check=True, capture_output=True, text=True, timeout=30)
    edited = json.loads(result.stdout)
    assert edited['geometry']['chainstay'] == pytest.approx(expected_chainstay(geometry, 12), abs=1e-6)
    assert edited['constraints']['rear_mode'] == 'rear_wheel_gap'
    assert source.read_bytes() == original


@pytest.mark.asyncio
async def test_mcp_gap_discovery_locked_failure_recovery_and_assembly(tmp_path):
    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve()), 'BIKECRAFT_OUTPUT_DIR':str(tmp_path)}
    async with stdio_client(StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)) as (r,w):
        async with ClientSession(r,w) as session:
            await session.initialize()
            tool = next(t for t in (await session.list_tools()).tools if t.name == 'project_geometry')
            assert 'rear_wheel_gap' in tool.description
            async def call(name, args):
                result = await session.call_tool(name, args)
                assert not result.isError, result
                return decode_result(result)
            created = await call('project_new', {'preset':'gravel'})
            straight = await call('project_geometry', {'document':created['document'], 'changes':{'seat_bend_offset':0}})
            geometry = straight['document']['geometry']
            values = {'reach':geometry['reach'], 'stack':geometry['stack'], 'rear_wheel_gap':12}
            edited = await call('project_geometry', {'document':straight['document'], 'mode':'reach_stack', 'values':values})
            assert edited['controls']['rear_wheel_gap'] == pytest.approx(12, abs=1e-6)
            assert edited['document']['geometry']['chainstay'] == pytest.approx(expected_chainstay(geometry, 12), abs=1e-6)
            locked = await call('project_geometry', {'document':edited['document'], 'constraints':{'locked_fields':['chainstay']}})
            failed = await session.call_tool('project_geometry', {'document':locked['document'], 'mode':'reach_stack', 'values':{**values, 'rear_wheel_gap':17}})
            assert failed.isError
            unchanged = await call('project_geometry', {'document':locked['document'], 'constraints':{'rear_mode':'chainstay'}})
            assert unchanged['document']['geometry'] == edited['document']['geometry']
            unlocked = await call('project_geometry', {'document':unchanged['document'], 'constraints':{'locked_fields':[]}})
            recovered = await call('project_geometry', {'document':unlocked['document'], 'mode':'reach_stack', 'values':{**values, 'rear_wheel_gap':17}})
            assert recovered['controls']['rear_wheel_gap'] == pytest.approx(17, abs=1e-6)
            # Mounted tires, not the stale standalone frame defaults, govern the solve.
            assembly = await call('assembly_front_end', {'document':recovered['document']})
            request = {'contract_version':1, 'operation':'project.geometry', 'payload':{
                'document':assembly['document'], 'wheel_changes':{'rear':{'tire_height_mm':60}},
                'mode':'reach_stack', 'values':values}}
            response = await call('core_execute', {'request':request})
            assert response['ok'], response
            assembled = response['result']['document']
            radius = assembled['wheels']['rear']['tire_bsd_mm']/2 + 60
            assert assembled['frame']['geometry']['chainstay'] == pytest.approx(expected_chainstay(geometry, 12, radius), abs=1e-6)
            assert assembled['frame']['geometry']['rear_tire_height'] == geometry['rear_tire_height']
            reopened = await call('core_execute', {'request':{'contract_version':1, 'operation':'document.normalize', 'payload':{'document':assembled}}})
            assert reopened['ok'] and reopened['result']['document'] == assembled


@pytest.mark.asyncio
@pytest.mark.parametrize('kind,roll', [('oval',30),('aero',60)])
async def test_coupled_gap_and_pedal_height_via_cli_and_mcp(tmp_path, kind, roll):
    from bikecraft.native_runtime import run, preview
    frame = run('project.new', {'preset':'gravel'})['document']
    frame['geometry']['tube_overrides'] = {'seat_tube':{'source':'Rolled seat tube test','stock_length_mm':700,
        'roll_deg':roll,'stations':[{'s_mm':s,'kind':kind,'width_mm':30,'height_mm':h,'wall_mm':1}
            for s,h in ((0,36),(700,45))]}}
    document = run('assembly.drivetrain', {'document':frame})['document']
    source = tmp_path/'assembly.json'
    source.write_text(json.dumps(document))
    original = source.read_bytes()
    geometry = frame['geometry']
    values = {'reach':geometry['reach'],'stack':geometry['stack'],'rear_wheel_gap':12,'pedal_axle_height':110}
    env = {**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    result = subprocess.check_output([sys.executable,'-m','bikecraft.cli','geometry',str(source),
        '--mode','reach_stack','--values',json.dumps(values)],env=env,text=True,timeout=30)
    edited = json.loads(result)
    assert source.read_bytes() == original
    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        response = await session.call_tool('project_geometry',{'document':document,'mode':'reach_stack','values':values})
        assert not response.isError
        assert decode_result(response)['document'] == edited
        response = await session.call_tool('project_geometry',{'document':edited,'drivetrain_changes':{'crank_length_mm':180}})
        assert not response.isError
        revised = decode_result(response)['document']
    revised = run('project.geometry',{'document':revised,'wheel_changes':{'rear':{'tire_height_mm':60}}})['document']
    controls = preview(revised)['controls']
    assert controls['rear_wheel_gap'] == pytest.approx(12,abs=1e-7)
    assert controls['pedal_axle_height'] == pytest.approx(110,abs=1e-7)
    assert controls['bb_height'] == pytest.approx(290,abs=1e-7)
    assert revised['frame']['geometry']['rear_tire_height'] == geometry['rear_tire_height']


@pytest.mark.asyncio
async def test_mounted_wheel_changes_keep_gap_without_values_via_cli_and_mcp(tmp_path):
    from bikecraft.native_runtime import run, preview
    frame = run('project.new', {'preset':'gravel'})['document']
    assembly = run('assembly.front_end', {'document':frame})['document']
    document = run('project.geometry', {'document':assembly,'constraints':{'rear_mode':'rear_wheel_gap'}})['document']
    before = preview(document)['controls']
    source = tmp_path/'assembly.json'
    source.write_text(json.dumps(document))
    wheel_changes = {'rear':{'tire_height_mm':58}}
    env = {**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    cli = subprocess.check_output([sys.executable,'-m','bikecraft.cli','geometry',str(source),
        '--wheel-changes',json.dumps(wheel_changes)],env=env,text=True,timeout=30)
    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        response = await session.call_tool('project_geometry',{'document':document,'wheel_changes':wheel_changes})
        assert not response.isError
        result = decode_result(response)
    assert result['document'] == json.loads(cli)
    assert result['document']['wheels']['rear']['tire_height_mm'] == 58
    assert result['document']['frame']['geometry']['rear_tire_height'] == frame['geometry']['rear_tire_height']
    assert result['controls']['rear_wheel_gap'] == pytest.approx(before['rear_wheel_gap'],abs=1e-7)
    assert result['controls']['bb_drop'] == before['bb_drop']
    assert result['controls']['chainstay'] > before['chainstay']


@pytest.mark.asyncio
@pytest.mark.parametrize('radial_height',[None,750])
async def test_axle_seat_control_survives_cli_and_mcp_roundtrip(tmp_path,radial_height):
    from bikecraft.native_runtime import run, preview
    document = run('project.new',{'preset':'gravel'})['document']
    if radial_height is not None:
        document = run('assembly.seating',{'document':document,
            'changes':{'position_control':{'mode':'height','height_mm':radial_height}}})['document']
    controls = preview(document)['controls']
    target = controls['rear_axle_to_seat_tube'] - 10
    values = {'reach':controls['reach'],'stack':controls['stack'],
              'chainstay':controls['chainstay'],'rear_axle_to_seat_tube':target}
    source = tmp_path/'frame.json'
    source.write_text(json.dumps(document))
    env = {**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    cli = subprocess.check_output([sys.executable,'-m','bikecraft.cli','geometry',str(source),
        '--mode','reach_stack','--values',json.dumps(values)],env=env,text=True,timeout=30)
    edited = json.loads(cli)
    assert edited.get('frame',edited)['geometry']['seat_bend_offset'] < 0
    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        response = await session.call_tool('project_geometry',{'document':edited,'changes':{'bb_drop':78}})
        assert not response.isError
        result = decode_result(response)
        revised = result['document']
        assert revised.get('frame',revised)['constraints']['rear_mode'] == 'rear_axle_seat_direct'
        assert result['controls']['chainstay'] == controls['chainstay']
        assert result['controls']['rear_axle_to_seat_tube'] == pytest.approx(target,abs=1e-7)
    if radial_height is not None:
        reference = preview(revised)['seating']['datums']['extended_saddle_reference']
        assert math.hypot(*reference) == pytest.approx(radial_height,abs=1e-7)


@pytest.mark.asyncio
async def test_axle_seat_and_clamp_xy_preserve_both_targets_via_cli_and_mcp(tmp_path):
    from bikecraft.native_runtime import run, preview
    frame = run('project.new',{'preset':'gravel'})['document']
    seated = run('assembly.seating',{'document':frame})['document']
    initial = preview(seated)
    x,_,z = run('assembly.solve',{'document':seated})['seating']['datums']['extended_clamp']
    seated = run('assembly.seating',{'document':seated,
        'changes':{'position_control':{'mode':'clamp_xy','x_mm':x,'z_mm':z}}})['document']
    controls = initial['controls']
    target = controls['rear_axle_to_seat_tube'] - 8
    values = {key:controls[key] for key in ('reach','stack','rear_horizontal')}
    values['rear_axle_to_seat_tube'] = target
    source = tmp_path/'assembly.json'
    source.write_text(json.dumps(seated))
    env = {**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    cli = subprocess.check_output([sys.executable,'-m','bikecraft.cli','geometry',str(source),
        '--mode','reach_stack','--values',json.dumps(values)],env=env,text=True,timeout=30)
    edited = json.loads(cli)
    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        response = await session.call_tool('project_geometry',{'document':edited,'changes':{'bb_drop':80}})
        assert not response.isError
        result = decode_result(response)
    assert result['controls']['rear_axle_to_seat_tube'] == pytest.approx(target,abs=1e-7)
    assert result['controls']['rear_horizontal'] == pytest.approx(controls['rear_horizontal'],abs=1e-7)
    assert run('assembly.solve',{'document':result['document']})['seating']['datums']['extended_clamp'] == pytest.approx((x,0,z),abs=1e-7)
