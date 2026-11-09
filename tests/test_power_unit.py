"""Analytical and public-channel witnesses for crank-referenced packaging."""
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
from bikecraft.solidcraft import build_power_unit, decode_result


ROOT = Path(__file__).resolve().parents[1]
ROAD = ROOT / 'tests/fixtures/core_contract/v1/road.json'
DOCUMENT = json.loads(ROAD.read_text())


def study(**configuration):
    return run('project.power_unit', {'document':DOCUMENT, 'configuration':configuration})


def test_rotation_keeps_crank_datum_and_compares_mounts():
    pairs = [{'unit_mm':[20,35,-10], 'frame_mm':[10,35,20]},
             {'unit_mm':[-32,35,15], 'frame_mm':[-15,35,-32]}]
    options = {'kind':'gearbox','rotation_deg':90,'output_x_mm':25,'output_z_mm':10,
               'battery_mount':'none','mount_pairs':pairs}
    result = study(**options)
    assert result['crank_axis']['origin_mm'] == [0,0,0]
    assert result['output_mm'] == pytest.approx([-10,-52,25])
    assert result['primitives'][0]['center_mm'] == pytest.approx([24,0,18])
    assert result['mounting']['status'] == 'aligned'
    pairs[1]['frame_mm'] = [-17,36,-32]
    changed = study(**options)
    pair = changed['mounting']['pairs'][1]
    assert changed['mounting']['status'] == 'mismatch'
    assert pair['radial_offset_mm'] == pytest.approx(2)
    assert pair['axial_offset_mm'] == pytest.approx(-1)


def test_battery_uses_tube_surface_and_optional_rack():
    inner = study(battery_mount='downtube_inner')
    outer = study(battery_mount='downtube_outer')
    tube = inner['frame_geometry']['tubes']['down_tube']
    inside, outside = inner['primitives'][1], outer['primitives'][1]
    span = math.dist(inside['center_mm'],outside['center_mm'])
    assert span == pytest.approx(tube['stock']['od'] + 16 + inside['dimensions_mm'][2])
    assert inside['z_axis'] == pytest.approx(outside['z_axis'])
    assert inner['clearance']['battery']['housing']['lower_mm'] <= inner['clearance']['battery']['housing']['upper_mm']
    assert study(battery_mount='none')['clearance']['battery'] == {}
    invalid = execute({'contract_version':1,'operation':'project.power_unit','payload':
                       {'document':DOCUMENT,'configuration':{'battery_mount':'rear_rack'}}})
    assert not invalid['ok'] and 'configured rear rack' in invalid['errors'][0]['message']
    rack = run('assembly.rack', {'document':DOCUMENT,'changes':{}})['document']
    result = run('project.power_unit', {'document':rack,'configuration':{'battery_mount':'rear_rack'}})
    deck = run('assembly.solve',{'document':rack})['rack']['primitives'][0]
    body = result['primitives'][1]
    assert body['x_axis'] == pytest.approx(deck['x_axis'])
    delta = [b-a for a,b in zip(deck['center_mm'],body['center_mm'])]
    assert sum(a*b for a,b in zip(delta,deck['z_axis'])) == pytest.approx(
        deck['dimensions_mm'][2]/2 + 8 + body['dimensions_mm'][2]/2)


@pytest.mark.asyncio
async def test_power_unit_cli_and_mcp(tmp_path):
    options = {'kind':'motor_gearbox','rotation_deg':-25,'battery_mount':'downtube_outer'}
    file = tmp_path/'configuration.json'
    file.write_text(json.dumps(options))
    env = {**os.environ,'PYTHONPATH':str(ROOT/'src')}
    cli = subprocess.run([sys.executable,'-m','bikecraft.cli','power-unit',str(ROAD),'--configuration',str(file)],
                         check=True,capture_output=True,text=True,env=env)
    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            assert {'project_power_unit','power_unit_build'} <= {tool.name for tool in (await session.list_tools()).tools}
            result = await session.call_tool('project_power_unit',{'document':DOCUMENT,'configuration':options})
            assert not result.isError
            assert decode_result(result) == json.loads(cli.stdout)


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='Requires SolidCraft')
async def test_power_unit_native_and_step_roundtrip(tmp_path):
    result = await build_power_unit(DOCUMENT, {'rotation_deg':30}, root=tmp_path)
    folder = Path(result['directory'])
    checks = json.loads((folder/'validation.json').read_text())
    assert {row['body'] for row in checks['power_unit_checks']} == {'power_unit_housing','power_unit_battery'}
    assert all(row['passed'] for row in checks['power_unit_checks'])
    mapping = json.loads((folder/'semantic-map.json').read_text())
    assert 'BB_shell_PROXY' not in mapping['bodies']
    assert Path(result['step']).is_file() and Path(result['native']).is_file()


@pytest.mark.asyncio
async def test_portable_power_unit_cli_mcp_roundtrip_and_rejection(tmp_path):
    rack = run('assembly.rack', {'document':DOCUMENT, 'changes':{'deck_pitch_deg':12}})['document']
    options = {'kind':'motor_gearbox', 'rotation_deg':-25, 'battery_mount':'rear_rack',
               'battery_station_pct':67, 'battery_gap_mm':14, 'battery_width_mm':84,
               'source':'Dima misurata, campione A',
               'mount_pairs':[{'unit_mm':[20,35,-10], 'frame_mm':[10,35,20]},
                              {'unit_mm':[-32,35,15], 'frame_mm':[-15,35,-32]}]}
    frame_file, config_file, study_file = (tmp_path / name for name in ('rack.json','options.json','study.json'))
    frame_file.write_text(json.dumps(rack))
    config_file.write_text(json.dumps(options))
    env = {**os.environ,'PYTHONPATH':str(ROOT/'src')}

    def cli(*args, check=True):
        return subprocess.run([sys.executable,'-m','bikecraft.cli',*map(str,args)],
                              check=check,capture_output=True,text=True,env=env)

    saved = json.loads(cli('power-unit-document-create',frame_file,'--configuration',config_file).stdout)
    assert saved['kind'] == 'power_unit' and saved['study_document_version'] == 1
    assert saved['document'] == rack
    assert all(saved['configuration'][name] == value for name,value in options.items())
    study_file.write_text(json.dumps(saved))
    assert json.loads(cli('power-unit-document-load',study_file).stdout) == saved
    solved = json.loads(cli('power-unit-document-solve',study_file).stdout)
    assert solved == json.loads(cli('power-unit',frame_file,'--configuration',config_file).stdout)
    assert solved['primitives'][1]['id'] == 'battery'

    # This is a physically different support and may not be supplied by
    # the receiver's current project or by future default parameters.
    no_rack = {**saved,'document':DOCUMENT}
    incomplete = {**saved,'configuration':{
        name:value for name,value in saved['configuration'].items() if name != 'battery_gap_mm'}}
    for invalid in ({**saved,'study_document_version':True}, incomplete, no_rack):
        study_file.write_text(json.dumps(invalid))
        assert cli('power-unit-document-solve',study_file,check=False).returncode == 2
        assert json.loads(study_file.read_text()) == invalid

    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            for tool, params, expected in [
                ('power_unit_document_create', {'document':rack,'configuration':options}, saved),
                ('power_unit_document_load', {'study':saved}, saved),
                ('power_unit_document_solve', {'study':saved}, solved),
            ]:
                result = await session.call_tool(tool,params)
                assert not result.isError
                assert decode_result(result) == expected
            assert (await session.call_tool('power_unit_document_load',{'study':no_rack})).isError


def test_portable_power_unit_plain_frame_resolves_legacy_parameter_defaults():
    from bikecraft.power_unit_document import create_power_unit_document, load_power_unit_document

    portable = create_power_unit_document(DOCUMENT, {'rotation_deg':31})
    source, solved = load_power_unit_document(portable.model_dump(mode='json'))
    assert source == portable
    assert solved == study(rotation_deg=31)
