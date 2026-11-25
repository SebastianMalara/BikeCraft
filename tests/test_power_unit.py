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

from seat_inset_expectations import with_study_seat_inset

from bikecraft.native_runtime import execute, run
from bikecraft.solidcraft import build_power_unit, decode_result


ROOT = Path(__file__).resolve().parents[1]
ROAD = ROOT / 'tests/fixtures/core_contract/v1/road.json'
PARAMETERS = ROOT / 'examples/power-unit-study.json'
PORTABLE = ROOT / 'examples/power-unit-study-document.json'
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


def assert_battery_placement(result, host, host_kind, face_sign):
    graph = result['frame_connectivity']
    assert graph['basis'] == 'nominal_placement_references'
    assert graph['members'] == {'housing':'power_unit_housing', 'battery':'power_unit_battery'}
    housing, battery = graph['links']
    assert housing == {
        'member':'housing', 'host':'crank_axis', 'host_kind':'abstract_datum',
        'basis':'crank_referenced_pose', 'host_datum_mm':[0,0,0], 'axis':[0,1,0],
    }
    assert (battery['member'], battery['host'], battery['host_kind'], battery['basis']) == (
        'battery', host, host_kind, 'nominal_surface_offset')
    assert battery['member_face'] == ('positive_local_z' if face_sign > 0 else 'negative_local_z')
    body = next(row for row in result['primitives'] if row['id'] == 'battery')
    outward = [-face_sign * axis for axis in body['z_axis']]
    assert battery['outward_axis'] == pytest.approx(outward)
    assert battery['member_datum_mm'] == pytest.approx([
        center + face_sign * axis * body['dimensions_mm'][2] / 2
        for center, axis in zip(body['center_mm'], body['z_axis'])])
    assert battery['member_datum_mm'] == pytest.approx([
        datum + normal * result['configuration']['battery_gap_mm']
        for datum, normal in zip(battery['host_datum_mm'], outward)])
    return battery


def test_battery_uses_tube_surface_and_optional_rack():
    inner = study(battery_mount='downtube_inner')
    outer = study(battery_mount='downtube_outer')
    tube = inner['frame_geometry']['tubes']['down_tube']
    inside, outside = inner['primitives'][1], outer['primitives'][1]
    span = math.dist(inside['center_mm'],outside['center_mm'])
    assert span == pytest.approx(tube['stock']['od'] + 16 + inside['dimensions_mm'][2])
    assert inside['z_axis'] == pytest.approx(outside['z_axis'])
    inner_link = assert_battery_placement(inner, 'down_tube', 'frame_member', -1)
    outer_link = assert_battery_placement(outer, 'down_tube', 'frame_member', 1)
    assert math.dist(inner_link['host_datum_mm'], outer_link['host_datum_mm']) == pytest.approx(
        tube['stock']['od'])
    assert inner['clearance']['battery']['housing']['lower_mm'] <= inner['clearance']['battery']['housing']['upper_mm']
    absent = study(battery_mount='none')
    assert absent['clearance']['battery'] == {}
    assert absent['frame_connectivity']['members'] == {'housing':'power_unit_housing'}
    assert [link['host'] for link in absent['frame_connectivity']['links']] == ['crank_axis']
    invalid = execute({'contract_version':1,'operation':'project.power_unit','payload':
                       {'document':DOCUMENT,'configuration':{'battery_mount':'rear_rack'}}})
    assert not invalid['ok'] and 'configured rear rack' in invalid['errors'][0]['message']
    rack = run('assembly.rack', {'document':DOCUMENT,'changes':{'deck_pitch_deg':12}})['document']
    result = run('project.power_unit', {'document':rack,'configuration':{
        'battery_mount':'rear_rack', 'battery_station_pct':67}})
    deck = run('assembly.solve',{'document':rack})['rack']['primitives'][0]
    body = result['primitives'][1]
    rack_link = assert_battery_placement(result, 'rear_rack', 'assembly_reference', -1)
    assert rack_link['host_datum_mm'] == pytest.approx([
        center + x * .17 * deck['dimensions_mm'][0] + z * deck['dimensions_mm'][2] / 2
        for center, x, z in zip(deck['center_mm'], deck['x_axis'], deck['z_axis'])])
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
async def test_named_power_unit_fixture_replays_in_cli_and_mcp(tmp_path):
    fixture = json.loads(PORTABLE.read_text())
    expected_study = with_study_seat_inset(fixture)
    env = {**os.environ,'PYTHONPATH':str(ROOT/'src')}

    def cli(*arguments):
        return json.loads(subprocess.check_output(
            [sys.executable,'-m','bikecraft.cli',*map(str,arguments)], env=env, text=True))

    # The portable example uses the level Road frame with a 141.7 mm head tube.
    # Keep the separate 140 mm Road fixture used by the analytic unit tests.
    level_road = tmp_path / 'road.json'
    level_road.write_text(json.dumps(fixture['document']))
    assert cli('power-unit-document-create',level_road,'--configuration',PARAMETERS) == expected_study
    assert cli('power-unit-document-load',PORTABLE) == expected_study
    solved = cli('power-unit-document-solve',PORTABLE)
    assert solved['crank_axis'] == {'origin_mm':[0,0,0], 'axis':[0,1,0]}
    assert solved['output_mm'] == [-38,-52,8]
    assert solved['mounting']['status'] == 'aligned'
    assert len(solved['mounting']['pairs']) == 2
    assert all(pair['radial_offset_mm'] == pair['axial_offset_mm'] == 0
               for pair in solved['mounting']['pairs'])
    assert {item['id'] for item in solved['primitives']} == {'housing','battery'}
    assert_battery_placement(solved, 'down_tube', 'frame_member', -1)

    params = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            for tool, expected in [('power_unit_document_load',expected_study), ('power_unit_document_solve',solved)]:
                result = await session.call_tool(tool,{'study':fixture})
                assert not result.isError
                assert decode_result(result) == expected


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='Requires SolidCraft')
async def test_power_unit_native_and_step_roundtrip(tmp_path):
    from bikecraft.power_unit_document import load_power_unit_document

    fixture = json.loads(PORTABLE.read_text())
    portable, solved = load_power_unit_document(fixture)
    result = await build_power_unit(portable.document.model_dump(mode='json'), portable.configuration, root=tmp_path)
    folder = Path(result['directory'])
    plan = json.loads((folder/'plan.json').read_text())
    assert plan['power_unit']['frame_connectivity'] == solved['frame_connectivity']
    graph = solved['frame_connectivity']
    checks = json.loads((folder/'validation.json').read_text())
    assert {row['body'] for row in checks['power_unit_checks']} == {'power_unit_housing','power_unit_battery'}
    assert all(row['passed'] for row in checks['power_unit_checks'])
    for section in ('native_roundtrip','step_roundtrip'):
        assert checks[section]['body_checks']
        assert all(body['closed'] and body['passed'] for body in checks[section]['body_checks'])
        assert {*graph['members'].values(), 'down_tube'} <= {
            body['body'] for body in checks[section]['body_checks']}
    primitives = {primitive['id']:primitive for primitive in solved['primitives']}
    for artifact in ('native', 'step'):
        report = json.loads((folder/f'{artifact}-measurements.json').read_text())
        bodies = {body['name']:body for body in report['bodies']}
        for part, dimensions in [('housing',(225,118,136)), ('battery',(310,72,78))]:
            body = bodies[f'power_unit_{part}']
            assert body['volume_mm3'] == pytest.approx(math.prod(dimensions), rel=1e-6)
            assert body['center_of_mass'] == pytest.approx(primitives[part]['center_mm'], abs=1e-6)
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


@pytest.mark.asyncio
async def test_battery_preset_reuses_catalog_and_preserves_portable_pose(tmp_path):
    from bikecraft.power_unit_document import create_power_unit_document, load_power_unit_document
    from bikecraft.reference_engine import execute as reference_execute

    registry = run('component.library', {})
    generic = next(item for item in registry['presets'] if item['id'] == 'generic-battery')
    measured = {**generic,'id':'battery-measurement','revision':3,'name':'Measured battery',
                'parameters':{'battery_length_mm':288,'battery_width_mm':82,'battery_height_mm':94},
                'evidence':{key:{'basis':'measured','reference':'Caliper sample B','note':''}
                            for key in generic['evidence']}}
    rack = run('assembly.rack', {'document':DOCUMENT,'changes':{'deck_pitch_deg':12}})['document']
    portable = create_power_unit_document(rack, {'battery_mount':'rear_rack','battery_station_pct':67,
        'battery_gap_mm':14,'rotation_deg':-25,'source':'Original motor datum'}).model_dump(mode='json')
    study_file, preset_file = tmp_path/'power-study.json', tmp_path/'battery.json'
    study_file.write_text(json.dumps(portable))
    preset_file.write_text(json.dumps(measured))
    env = {**os.environ,'PYTHONPATH':str(ROOT/'src')}
    def cli(*args, check=True):
        return subprocess.run([sys.executable,'-m','bikecraft.cli',*map(str,args)],
                              check=check,capture_output=True,text=True,env=env)
    applied = json.loads(cli('power-unit-document-apply-battery',study_file,preset_file).stdout)
    assert applied == {**portable,'configuration':{**portable['configuration'],**measured['parameters']},
                       'battery_preset':measured}
    assert json.loads(study_file.read_text()) == portable
    source, solved = load_power_unit_document(applied)
    assert source.model_dump(mode='json') == applied
    assert solved['primitives'][1]['dimensions_mm'] == [288,82,94]
    deck = run('assembly.solve',{'document':rack})['rack']['primitives'][0]
    delta = [a-b for a,b in zip(solved['primitives'][1]['center_mm'],deck['center_mm'])]
    assert sum(a*b for a,b in zip(delta,deck['x_axis'])) == pytest.approx(.17*deck['dimensions_mm'][0])
    assert sum(a*b for a,b in zip(delta,deck['z_axis'])) == pytest.approx(deck['dimensions_mm'][2]/2+14+47)
    absent = {**portable,'configuration':{**portable['configuration'],'battery_mount':'none'}}
    study_file.write_text(json.dumps(absent))
    assert cli('power-unit-document-apply-battery',study_file,preset_file,check=False).returncode == 2
    assert json.loads(study_file.read_text()) == absent
    for invalid_preset in [
        {**measured,'parameters':{**measured['parameters'],'battery_length_mm':651}},
        {**measured,'evidence':{key:{**value,'reference':None} for key,value in measured['evidence'].items()}},
    ]:
        request = {'contract_version':1,'operation':'component.validate','payload':{'preset':invalid_preset}}
        assert not execute(request)['ok'] and not reference_execute(request)['ok']
    inconsistent = {**applied,'configuration':{**applied['configuration'],'battery_width_mm':83}}
    study_file.write_text(json.dumps(inconsistent))
    assert cli('power-unit-document-load',study_file,check=False).returncode == 2

    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            result = await session.call_tool('power_unit_document_apply_battery',{'study':portable,'preset':measured})
            assert not result.isError and decode_result(result) == applied
            wrong = next(item for item in registry['presets'] if item['family'] == 'bottle')
            assert (await session.call_tool('power_unit_document_apply_battery',
                                            {'study':portable,'preset':wrong})).isError
            assert (await session.call_tool('power_unit_document_load',{'study':inconsistent})).isError


@pytest.mark.asyncio
async def test_housing_preset_portable_cli_mcp_and_validation(tmp_path):
    from bikecraft.power_unit_document import create_power_unit_document, load_power_unit_document
    from bikecraft.reference_engine import execute as reference_execute
    registry = run('component.library', {})
    preset = next(item for item in registry['presets'] if item['id'] == 'generic-power-housing')
    preset = {**preset, 'id':'housing-example', 'parameters':{
        'housing_length_mm':245, 'housing_width_mm':125, 'housing_height_mm':142}}
    battery = next(item for item in registry['presets'] if item['id'] == 'generic-battery')
    from bikecraft.power_unit_document import apply_battery_preset
    portable = create_power_unit_document(DOCUMENT, {'kind':'gearbox', 'rotation_deg':31,
        'housing_center_x_mm':22, 'battery_mount':'downtube_outer', 'source':'Declared datum',
        'mount_pairs':[{'unit_mm':[20,35,-10], 'frame_mm':[10,35,20]},
                       {'unit_mm':[-32,35,15], 'frame_mm':[-15,35,-32]}]}).model_dump(mode='json')
    portable = apply_battery_preset(portable, battery).model_dump(mode='json')
    study_file, preset_file = tmp_path/'study.json', tmp_path/'housing.json'
    study_file.write_text(json.dumps(portable)); preset_file.write_text(json.dumps(preset))
    env = {**os.environ, 'PYTHONPATH':str(ROOT/'src')}
    def cli(*args):
        return subprocess.run([sys.executable,'-m','bikecraft.cli',*map(str,args)],capture_output=True,text=True,env=env)
    result = cli('power-unit-document-apply-housing',study_file,preset_file)
    assert result.returncode == 0, result.stderr
    applied = json.loads(result.stdout)
    assert applied == {**portable, 'configuration':{**portable['configuration'],**preset['parameters']}, 'housing_preset':preset}
    assert json.loads(study_file.read_text()) == portable
    assert load_power_unit_document(applied)[0].model_dump(mode='json') == applied
    bad = {**preset, 'parameters':{**preset['parameters'], 'housing_width_mm':251}}
    for item in (preset,bad):
        request={'contract_version':1,'operation':'component.validate','payload':{'preset':item}}
        assert execute(request)['ok'] == reference_execute(request)['ok'] == (item is preset)
    preset_file.write_text(json.dumps(bad))
    assert cli('power-unit-document-apply-housing',study_file,preset_file).returncode == 2
    assert json.loads(study_file.read_text()) == portable
    stale={**applied,'configuration':{**applied['configuration'],'housing_width_mm':126}}
    with pytest.raises(ValueError,match='Housing dimensions differ'):
        load_power_unit_document(stale)
    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            result = await session.call_tool('power_unit_document_apply_housing',{'study':portable,'preset':preset})
            assert not result.isError and decode_result(result) == applied
            assert (await session.call_tool('power_unit_document_apply_housing',{'study':portable,'preset':battery})).isError


def _power_common(document, configuration):
    result = run('project.connectivity', {'kind': 'power_unit', 'document': document,
                                          'configuration': configuration})
    assert result['graph']['basis'] == 'nominal_placement_references'
    return result, result['nominal_graph']


def test_common_nominal_graph_covers_power_unit_battery_variants():
    rack = run('assembly.rack', {'document': DOCUMENT, 'changes': {'deck_pitch_deg': 12}})['document']
    cases = (
        ('absent', DOCUMENT, {'battery_mount': 'none'}, None, None),
        ('downtube', DOCUMENT, {'battery_mount': 'downtube_outer'}, 'down_tube', 'frame_member'),
        ('rear-rack', rack, {'battery_mount': 'rear_rack', 'battery_station_pct': 67},
         'rear_rack', 'assembly_reference'),
    )
    for label, document, configuration, host, host_kind in cases:
        result, common = _power_common(document, configuration)
        graph = result['graph']
        assert common['topology'] == 'power_unit'
        assert common['status'] == 'nominal_placement_only'
        assert common['connections'] == [] and common['paths'] == []
        assert common['abstract_datums'] == ['crank_axis']
        member_ids = [member['id'] for member in common['members']]
        expected_members = {'housing'} if host is None else {'housing', 'battery'}
        assert set(member_ids) == expected_members
        assert all(member['kind'] == 'physical' for member in common['members'])
        assert 'rear_rack' not in member_ids and 'rear_axle' not in member_ids
        assert all('rear_rack' not in (edge['a'], edge['b'])
                   and 'rear_axle' not in (edge['a'], edge['b'])
                   for edge in common['connections'])
        anchors = {anchor['member']: anchor for anchor in common['anchors']}
        links = {link['member']: link for link in graph['links']}
        assert anchors == links
        if host is not None:
            assert anchors['battery']['host'] == host
            assert anchors['battery']['host_kind'] == host_kind
            for key in ('basis', 'host_datum_mm', 'outward_axis', 'member_face',
                        'member_datum_mm', 'station_pct', 'gap_mm'):
                assert key in anchors['battery'], (label, key)
        else:
            assert set(anchors) == {'housing'}


@pytest.mark.asyncio
async def test_power_unit_common_nominal_graph_cli_mcp_variants(tmp_path):
    rack = run('assembly.rack', {'document': DOCUMENT, 'changes': {'deck_pitch_deg': 12}})['document']
    cases = (
        ('absent', DOCUMENT, {'battery_mount': 'none'}),
        ('downtube', DOCUMENT, {'battery_mount': 'downtube_outer'}),
        ('rear-rack', rack, {'battery_mount': 'rear_rack', 'battery_station_pct': 67}),
    )
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            for label, document, configuration in cases:
                expected = run('project.connectivity', {
                    'kind': 'power_unit', 'document': document, 'configuration': configuration})
                frame_file = tmp_path / f'{label}-frame.json'
                configuration_file = tmp_path / f'{label}-options.json'
                frame_file.write_text(json.dumps(document))
                configuration_file.write_text(json.dumps(configuration))
                output = subprocess.check_output([
                    sys.executable, '-m', 'bikecraft.cli', 'project-connectivity',
                    str(frame_file), '--kind', 'power_unit',
                    '--configuration', str(configuration_file)], env=env, text=True)
                assert json.loads(output) == expected
                reply = await session.call_tool('project_connectivity', {
                    'document': document, 'kind': 'power_unit',
                    'configuration': configuration})
                assert not reply.isError and decode_result(reply) == expected
