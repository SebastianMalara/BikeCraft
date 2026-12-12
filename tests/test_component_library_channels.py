"""Portable parts survive CLI, MCP, project edits and actual CAD revisions."""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys

import pytest
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from bikecraft import native_runtime, server
from bikecraft.assembly import AssemblyDocument
from bikecraft.solidcraft import build_assembly, decode_result


def cli(*args):
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    return subprocess.run([sys.executable, '-m', 'bikecraft.cli', *map(str, args)],
                          env=env, text=True, capture_output=True)


def test_registry_presets_validate_across_channels():
    from bikecraft.reference_engine import execute
    registry = server.component_library()
    result = cli('component-library')
    assert result.returncode == 0, result.stderr
    assert json.loads(result.stdout) == registry
    reference = execute({'contract_version': 1, 'operation': 'component.library', 'payload': {}})
    assert reference['ok'] and reference['result'] == registry
    families = {family['family'] for family in registry['families']}
    assert len(families) == 44
    assert {preset['family'] for preset in registry['presets']} == families
    for preset in registry['presets']:
        assert server.component_preset_validate(preset)['preset'] == preset
        checked = execute({'contract_version': 1, 'operation': 'component.validate',
                           'payload': {'preset': preset}})
        assert checked['ok'] and checked['result']['preset'] == preset
        if preset['family'] in ('feature_boss', 'feature_port', 'feature_trunnion'):
            # Frame feature presets seed new mounts and fittings; no slot binds them.
            assert not next(row for row in registry['families'] if row['family'] == preset['family'])['slots']
            continue
        if preset['family'] in ('battery', 'power_housing'):
            study_family = next(row for row in registry['families'] if row['family'] == preset['family'])
            assert not study_family['slots'] and study_family['study_slot'] == ('power_unit:battery' if preset['family'] == 'battery' else 'power_unit:housing')
            continue
        slot = (('wheel_rear' if preset['id'] == 'generic-wheel-rear' else 'wheel_front')
                if preset['family'] == 'wheel' else 'tire_front' if preset['family'] == 'tire' else 'rim_front' if preset['family'] == 'rim' else ('hub_rear' if preset['id']=='generic-hub-rear' else 'hub_front') if preset['family'] == 'hub' else 'rotor_front' if preset['family'] == 'disc_rotor' else 'caliper_front' if preset['family'] == 'disc_caliper' else 'brake_front' if preset['family'] == 'disc_brake' else 'fender_front' if preset['family'] == 'fender' else 'rim_pad_front' if preset['family'] == 'rim_brake_pad' else 'pannier_left' if preset['family'] == 'pannier' else 'chain_bridge' if preset['family'] == 'stay_bridge' else 'accessory_boss:boss-a' if preset['family'] == 'accessory_boss' else 'accessory_cage:cage-a' if preset['family'] == 'bottle_cage' else 'accessory_mount:bottle-a' if preset['family'] == 'bottle' else 'cable_guide:guide-a' if preset['family'] == 'cable_guide' else 'cable_port:port-a' if preset['family'] == 'cable_port' else 'cable_stop:stop-a' if preset['family'] == 'cable_stop' else preset['family'])
        project = server.project_new('gravel')['document']
        if preset['family'] == 'chainring_set':
            project = server.assembly_drivetrain(project,{})['document']
        if preset['family'] == 'crank_arms':
            project = server.assembly_drivetrain(project,{})['document']
        if preset['family'] in ('disc_caliper','disc_rotor'):
            project = server.assembly_brakes(project,{'front':{}})['document']
        if preset['family'] == 'cable_clip':
            slot = 'cable_clip:clip-a'
            project = server.assembly_cables(project,{'guides':[{'id':'clip-a','kind':'clip','opening_mm':2}]})['document']
        if preset['family'] == 'cable_stop':
            project = server.assembly_cables(project,{'guides':[{'id':'stop-a','kind':'stop'}]})['document']
        if preset['family'] == 'cable_port':
            project = server.assembly_cables(project,{'guides':[{'id':'port-a','kind':'port'}]})['document']
        if preset['family'] == 'cable_guide':
            project = server.assembly_cables(project,{'guides':[{'id':'guide-a'}]})['document']
        if preset['family'] == 'accessory_boss':
            project = server.assembly_accessories(project,[{'id':'boss-a','equipment':'bosses'}])['document']
        if preset['family'] == 'bottle_cage':
            project = server.assembly_accessories(project,[{'id':'cage-a','equipment':'cage'}])['document']
        if preset['family'] == 'bottle':
            project = server.assembly_accessories(project,[{'id':'bottle-a'}])['document']
        if preset['family'] in ('pannier','rack_load'):
            project = server.assembly_rack(project,{})['document']
        if preset['family'] == 'seat_sleeve':
            project = native_runtime.run('project.geometry', {'document':project,'changes':{'seat_sleeve':{'length_mm':60,'wall_mm':1}}})['document']
        if preset['family'] == 'rear_dropout':
            project = server.project_rear_triangle(project)['document']
        if preset['family'] == 'stay_bridge':
            project = server.project_rear_triangle(project)['document']
            triangle=copy.deepcopy(project['geometry']['rear_triangle'])
            triangle['bridges']={'chain_bridge':{'from_dropout_mm':100,'diameter_mm':14,'wall_mm':1}}
            project = server.project_rear_triangle(project,triangle)['document']
        if preset['family'] == 'stem' and preset['parameters']['stem_steerer_clamp_diameter_mm'] != 28.6:
            diameter = preset['parameters']['stem_steerer_clamp_diameter_mm']
            project = server.assembly_front_end(project, {
                'steerer_diameter_mm':diameter, 'stem_steerer_clamp_diameter_mm':diameter})['document']
        mounted = server.component_preset_apply(project, slot, preset)['document']
        extracted = server.component_preset_extract(mounted, slot, 'roundtrip', 'Round trip')['preset']
        assert extracted['parameters'] == preset['parameters']
        assert extracted['evidence'] == preset['evidence']
        assert server.component_presets_inspect(mounted)['bindings'][0]['status'] == 'matching'


def test_reusable_saddle_preserves_another_bikes_installation_and_provenance(tmp_path):
    first = server.assembly_seating(server.project_new('road')['document'],
        {'saddle_length_mm': 285, 'saddle_width_mm': 155, 'saddle_tilt_deg': -8,
         'saddle_fore_aft_mm': 30})['document']
    source = tmp_path/'source.json'
    source.write_text(json.dumps(first))
    extracted = cli('component-extract', source, '--slot', 'saddle', '--id', 'personal.saddle',
                    '--name', 'Sella personale', '--revision', '2')
    assert extracted.returncode == 0, extracted.stderr
    preset = json.loads(extracted.stdout)
    assert 'saddle_tilt_deg' not in preset['parameters']
    assert 'saddle_fore_aft_mm' not in preset['parameters']
    part = tmp_path/'saddle.json'
    part.write_text(extracted.stdout)
    target = server.assembly_seating(server.project_new('gravel')['document'],
        {'saddle_tilt_deg': 12, 'saddle_fore_aft_mm': -20, 'exposed_length_mm': 250})['document']
    original = copy.deepcopy(target)
    project = tmp_path/'target.json'
    project.write_text(json.dumps(target))
    proposal = cli('component-apply', project, part, '--slot', 'saddle')
    assert proposal.returncode == 0, proposal.stderr
    proposed = json.loads(proposal.stdout)
    assert proposed == server.component_preset_apply(target, 'saddle', preset)
    result = proposed['document']
    assert result['seating']['saddle_length_mm'] == 285
    assert result['seating']['saddle_width_mm'] == 155
    assert result['seating']['saddle_tilt_deg'] == 12
    assert result['seating']['saddle_fore_aft_mm'] == -20
    assert result['seating']['exposed_length_mm'] == 250
    assert result['frame'] == target['frame']
    assert target == original == json.loads(project.read_text())
    assert proposed['changes']
    assert result['component_presets']['saddle']['revision'] == 2
    changed = server.assembly_seating(result, {'saddle_width_mm': 160})['document']
    binding = server.component_presets_inspect(changed)['bindings'][0]
    assert binding['status'] == 'modified'
    assert changed['component_presets'] == result['component_presets']
    reopened = native_runtime.run('document.normalize', {'document': json.loads(json.dumps(changed))})
    assert reopened['document']['component_presets'] == changed['component_presets']


def test_library_cli_rejects_conflicts_without_touching_the_input(tmp_path):
    preset = server.component_library()['presets'][0]
    conflict = copy.deepcopy(preset)
    conflict['name'] = 'Conflicting same revision'
    payload = {'library_version': 1, 'presets': [preset, conflict]}
    path = tmp_path/'library.json'
    path.write_text(json.dumps(payload))
    before = path.read_bytes()
    result = cli('library-validate', path)
    assert result.returncode == 2
    assert 'Traceback' not in result.stderr
    assert path.read_bytes() == before


@pytest.mark.asyncio
async def test_real_stdio_component_library_roundtrip():
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,
                           args=['-m', 'bikecraft.server'], env=env)) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            async def call(name, payload):
                return decode_result(await session.call_tool(name, payload))
            library = await call('component_library', {})
            stem = next(p for p in library['presets'] if p['family'] == 'stem')
            doc = (await call('project_new', {'preset': 'road'}))['document']
            proposed = await call('component_preset_apply', {'document': doc, 'slot': 'stem', 'preset': stem})
            inspected = await call('component_presets_inspect', {'document': proposed['document']})
            assert inspected['bindings'][0]['status'] == 'matching'
            assert proposed['document']['component_presets']['stem'] == stem
            validated = await call('component_library_validate',
                {'library': {'library_version': 1, 'presets': [stem]}})
            assert validated['library']['presets'] == [stem]


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_reused_part_reaches_cad_and_preserves_revision_identity(tmp_path):
    source = server.assembly_front_end(server.project_new('road')['document'],
        {'stem_length_mm': 110})['document']
    preset = server.component_preset_extract(source, 'stem', 'personal.long-stem', 'Attacco lungo')['preset']
    target = server.assembly_front_end(server.project_new('gravel')['document'])['document']
    applied = server.component_preset_apply(target, 'stem', preset)['document']
    first = await build_assembly(AssemblyDocument.model_validate(applied), root=tmp_path)
    folder = Path(first['directory'])
    saved = json.loads((folder/'document.json').read_text())
    assert saved['component_presets']['stem'] == preset
    before = json.loads((folder/'semantic-map.json').read_text())
    next_preset = copy.deepcopy(preset)
    next_preset['revision'] = 2
    next_preset['parameters']['stem_length_mm'] = 120
    updated = server.component_preset_apply(applied, 'stem', next_preset)['document']
    second = await build_assembly(AssemblyDocument.model_validate(updated), root=tmp_path, source_bundle=folder)
    after_folder = Path(second['directory'])
    after = json.loads((after_folder/'semantic-map.json').read_text())
    assert second['update_summary']['replaced'] == []
    assert {name: entry['producer_id'] for name, entry in before['bodies'].items()} == {
        name: entry['producer_id'] for name, entry in after['bodies'].items()}
    validation = json.loads((after_folder/'validation.json').read_text())
    assert all(check['passed'] for check in validation['front_end_checks'])
    assert all(check['passed'] for check in validation['step_roundtrip']['body_checks'])


def test_disc_preset_flows_into_existing_3d_brake_plan():
    from bikecraft.solidcraft import compile_assembly
    item = next(p for p in server.component_library()['presets'] if p['family'] == 'disc_brake')
    doc = server.component_preset_apply(server.project_new('road')['document'], 'brake_rear', item)['document']
    plan = compile_assembly(AssemblyDocument.model_validate(doc))
    assert plan['assembly']['brakes']['sides']['rear']['fit'] == 'not_evaluated'
    assert any(part['id'] == 'rear_rotor' for part in plan['assembly']['brakes']['primitives'])
    assert 'brakes_rear_rotor' in json.dumps(plan['commands'])


@pytest.mark.asyncio
async def test_fender_preset_roundtrip_through_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,
                           args=['-m', 'bikecraft.server'], env=env)) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            async def call(name, payload):
                result = await session.call_tool(name, payload)
                assert not result.isError, result
                return decode_result(result)
            item = next(p for p in (await call('component_library', {}))['presets'] if p['family'] == 'fender')
            frame = (await call('project_new', {'preset':'road'}))['document']
            target = (await call('assembly_fenders', {'document':frame, 'changes':{
                'rear':{'start_deg':-15,'sweep_deg':90,'gap_mm':7,'stay':{'angle_deg':40}}}}))['document']
            applied = await call('component_preset_apply', {'document':target,'slot':'fender_rear','preset':item})
            doc = applied['document']
            assert doc['fenders']['rear']['stay'] == target['fenders']['rear']['stay']
            assert doc['fenders']['rear']['gap_mm'] == 7
            assert (await call('component_presets_inspect', {'document':doc}))['bindings'][0]['status']=='matching'
    project = tmp_path/'project.json'; project.write_text(json.dumps(target))
    preset_path = tmp_path/'fender.json'; preset_path.write_text(json.dumps(item))
    result = cli('component-apply', project, preset_path, '--slot', 'fender_rear', '--document')
    assert result.returncode == 0, result.stderr
    assert json.loads(result.stdout) == doc


@pytest.mark.asyncio
async def test_rack_preset_roundtrip_through_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,
                           args=['-m', 'bikecraft.server'], env=env)) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            async def call(name, payload):
                result = await session.call_tool(name, payload)
                assert not result.isError, result
                return decode_result(result)
            item = next(p for p in (await call('component_library', {}))['presets'] if p['family'] == 'rear_rack')
            frame = (await call('project_new', {'preset':'road'}))['document']
            target = (await call('assembly_rack', {'document':frame, 'changes':{
                'deck_height_mm':400,'deck_offset_mm':-60,'upper_fraction':.4,'lower_reference':'axle'}}))['document']
            applied = await call('component_preset_apply', {'document':target,'slot':'rear_rack','preset':item})
            doc = applied['document']
            for key in ('deck_height_mm','deck_offset_mm','upper_fraction','lower_reference'):
                assert doc['rack'][key] == target['rack'][key]
            assert (await call('component_presets_inspect', {'document':doc}))['bindings'][0]['status']=='matching'
    project = tmp_path/'project.json'; project.write_text(json.dumps(target))
    preset_path = tmp_path/'rack.json'; preset_path.write_text(json.dumps(item))
    result = cli('component-apply', project, preset_path, '--slot', 'rear_rack', '--document')
    assert result.returncode == 0, result.stderr
    assert json.loads(result.stdout) == doc


@pytest.mark.asyncio
async def test_rim_pad_roundtrip_through_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,
                           args=['-m', 'bikecraft.server'], env=env)) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            async def call(name,payload):
                result=await session.call_tool(name,payload)
                assert not result.isError, result
                return decode_result(result)
            item=next(p for p in (await call('component_library',{}))['presets'] if p['family']=='rim_brake_pad')
            frame=(await call('project_new',{'preset':'road'}))['document']
            target=(await call('assembly_brakes',{'document':frame,'changes':{
                'rear':{'kind':'rim','mount_family':'cantilever','angle_deg':75,'boss_spacing_mm':84}}}))['document']
            doc=(await call('component_preset_apply',{'document':target,'slot':'rim_pad_rear','preset':item}))['document']
            assert doc['brakes']['rear']['mount_family']=='cantilever'
            assert doc['brakes']['rear']['boss_spacing_mm']==84
            assert (await call('component_presets_inspect',{'document':doc}))['bindings'][0]['status']=='matching'
    project=tmp_path/'project.json';project.write_text(json.dumps(target))
    preset_path=tmp_path/'pads.json';preset_path.write_text(json.dumps(item))
    result=cli('component-apply',project,preset_path,'--slot','rim_pad_rear','--document')
    assert result.returncode==0,result.stderr
    assert json.loads(result.stdout)==doc


@pytest.mark.asyncio
async def test_pannier_roundtrip_through_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,
                           args=['-m', 'bikecraft.server'], env=env)) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            async def call(name,payload):
                result=await session.call_tool(name,payload)
                assert not result.isError, result
                return decode_result(result)
            item=next(p for p in (await call('component_library',{}))['presets'] if p['family']=='pannier')
            frame=(await call('project_new',{'preset':'road'}))['document']
            rack=(await call('assembly_rack',{'document':frame,'changes':{}}))['document']
            target=(await call('assembly_cargo',{'document':rack,'changes':{
                'pannier_left':{'offset_mm':25,'drop_mm':35,'rail_gap_mm':18}}}))['document']
            doc=(await call('component_preset_apply',{'document':target,'slot':'pannier_left','preset':item}))['document']
            for key in ('offset_mm','drop_mm','rail_gap_mm'):
                assert doc['cargo']['pannier_left'][key]==target['cargo']['pannier_left'][key]
            assert (await call('component_presets_inspect',{'document':doc}))['bindings'][0]['status']=='matching'
    project=tmp_path/'project.json';project.write_text(json.dumps(target))
    preset_path=tmp_path/'pannier.json';preset_path.write_text(json.dumps(item))
    result=cli('component-apply',project,preset_path,'--slot','pannier_left','--document')
    assert result.returncode==0,result.stderr
    assert json.loads(result.stdout)==doc


def test_pannier_preset_reaches_existing_cad_plan():
    from bikecraft.solidcraft import compile_assembly
    item=next(p for p in server.component_library()['presets'] if p['family']=='pannier')
    rack=server.assembly_rack(server.project_new('road')['document'],{})['document']
    doc=server.component_preset_apply(rack,'pannier_left',item)['document']
    plan=compile_assembly(AssemblyDocument.model_validate(doc))
    assert 'cargo_pannier_left' in json.dumps(plan['commands'])
    assert any('Cargo uses rigid study envelopes' in text for text in plan['limitations'])


@pytest.mark.asyncio
async def test_rear_derailleur_preset_roundtrip_through_cli_and_mcp(tmp_path):
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,
                           args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,payload):
                result=await session.call_tool(name,payload)
                assert not result.isError,result
                return decode_result(result)
            item=next(p for p in (await call('component_library',{}))['presets'] if p['family']=='rear_derailleur')
            frame=(await call('project_new',{'preset':'road'}))['document']
            target=(await call('assembly_drivetrain',{'document':frame,'changes':{
                'selected_cog':2,'rear_derailleur':{'pitch_gap_mm':12,'guide_angle_deg':-15,'cage_angle_deg':48}}}))['document']
            doc=(await call('component_preset_apply',{'document':target,'slot':'rear_derailleur','preset':item}))['document']
            for key in ('pitch_gap_mm','guide_angle_deg','cage_angle_deg'):
                assert doc['drivetrain']['rear_derailleur'][key]==target['drivetrain']['rear_derailleur'][key]
            assert (await call('component_presets_inspect',{'document':doc}))['bindings'][0]['status']=='matching'
    project=tmp_path/'project.json';project.write_text(json.dumps(target))
    preset_path=tmp_path/'derailleur.json';preset_path.write_text(json.dumps(item))
    result=cli('component-apply',project,preset_path,'--slot','rear_derailleur','--document')
    assert result.returncode==0,result.stderr
    assert json.loads(result.stdout)==doc


def test_rear_derailleur_preset_reaches_existing_cad_plan():
    from bikecraft.solidcraft import compile_assembly
    item=next(p for p in server.component_library()['presets'] if p['family']=='rear_derailleur')
    doc=server.component_preset_apply(server.project_new('road')['document'],'rear_derailleur',item)['document']
    plan=compile_assembly(AssemblyDocument.model_validate(doc))
    for part in ('derailleur_cage','derailleur_guide','derailleur_tension'):
        assert 'drivetrain_'+part in json.dumps(plan['commands'])


@pytest.mark.asyncio
async def test_front_derailleur_preset_roundtrip_through_cli_and_mcp(tmp_path):
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,payload):
                result=await session.call_tool(name,payload)
                assert not result.isError,result
                return decode_result(result)
            item=next(p for p in (await call('component_library',{}))['presets'] if p['family']=='front_derailleur')
            frame=(await call('project_new',{'preset':'road'}))['document']
            target=(await call('assembly_drivetrain',{'document':frame,'changes':{'selected_chainring':1,
                'front_derailleur':{'mount_family':'direct','direct_spacing_mm':26,'cage_yaw_deg':5}}}))['document']
            doc=(await call('component_preset_apply',{'document':target,'slot':'front_derailleur','preset':item}))['document']
            for key in ('mount_family','direct_spacing_mm','cage_yaw_deg'):
                assert doc['drivetrain']['front_derailleur'][key]==target['drivetrain']['front_derailleur'][key]
            assert (await call('component_presets_inspect',{'document':doc}))['bindings'][0]['status']=='matching'
    project=tmp_path/'project.json';project.write_text(json.dumps(target))
    preset_path=tmp_path/'derailleur.json';preset_path.write_text(json.dumps(item))
    result=cli('component-apply',project,preset_path,'--slot','front_derailleur','--document')
    assert result.returncode==0,result.stderr
    assert json.loads(result.stdout)==doc


def test_front_derailleur_preset_reaches_existing_cad_plan():
    from bikecraft.solidcraft import compile_assembly
    item=next(p for p in server.component_library()['presets'] if p['family']=='front_derailleur')
    doc=server.component_preset_apply(server.project_new('road')['document'],'front_derailleur',item)['document']
    plan=compile_assembly(AssemblyDocument.model_validate(doc))
    for part in ('front_derailleur_inner','front_derailleur_outer','front_derailleur_bridge'):
        assert 'drivetrain_'+part in json.dumps(plan['commands'])


@pytest.mark.asyncio
async def test_suspension_fork_cli_mcp_preserves_compression(tmp_path):
    from bikecraft import native_runtime
    item=next(p for p in server.component_library()['presets'] if p['family']=='suspension_fork')
    source=server.assembly_front_end(server.project_new('road')['document'],
        {'suspension':{'travel_mm':120,'compression_mm':35},'spacer_stack_mm':18})['document']
    project=tmp_path/'project.json'; project.write_text(json.dumps(source))
    part=tmp_path/'fork.json';part.write_text(json.dumps(item))
    output=cli('component-apply',project,part,'--slot','suspension_fork','--document')
    assert output.returncode == 0, output.stderr
    expected=json.loads(output.stdout)
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            reply=await session.call_tool('component_preset_apply',{'document':source,'slot':'suspension_fork','preset':item})
            assert not reply.isError
            assert decode_result(reply)['document']==expected
    assert expected['front_end']['suspension']=={'travel_mm':100,'compression_mm':35}
    assert expected['front_end']['spacer_stack_mm']==18
    assert native_runtime.run('component.inspect',{'document':expected})['bindings'][0]['status']=='matching'


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_suspension_fork_preset_builds_reopened_study(tmp_path):
    from bikecraft.assembly import load_project
    from bikecraft.solidcraft import build_assembly
    item=next(p for p in server.component_library()['presets'] if p['family']=='suspension_fork')
    source=server.assembly_front_end(server.project_new('road')['document'],
        {'suspension':{'travel_mm':120,'compression_mm':35}})['document']
    document=server.component_preset_apply(source,'suspension_fork',item)['document']
    result=await build_assembly(load_project(document),root=tmp_path)
    validation=json.loads((Path(result['directory'])/'validation.json').read_text())
    checks=validation['front_end_checks']
    assert all(row['passed'] for row in checks)
    assert any('fork_stanchion_left' in row['body'] for row in checks)
    assert Path(result['step']).read_bytes().startswith(b'ISO-10303-21')


@pytest.mark.asyncio
async def test_frame_bag_preset_cli_mcp(tmp_path):
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,payload):
                result=await session.call_tool(name,payload)
                assert not result.isError,result
                return decode_result(result)
            item=next(p for p in (await call('component_library',{}))['presets'] if p['family']=='frame_bag')
            project=(await call('project_new',{'preset':'road'}))['document']
            target=(await call('assembly_cargo',{'document':project,'changes':{'frame_bag':{'area_percent':75,'offset_x_mm':9}}}))['document']
            result=await call('component_preset_apply',{'document':target,'slot':'frame_bag','preset':item})
            assert result['document']['cargo']['frame_bag']['area_percent']==75
            assert result['document']['cargo']['frame_bag']['offset_x_mm']==9
    project_path=tmp_path/'project.json';project_path.write_text(json.dumps(target))
    preset_path=tmp_path/'preset.json';preset_path.write_text(json.dumps(item))
    cli_result=cli('component-apply',project_path,preset_path,'--slot','frame_bag','--document')
    assert cli_result.returncode==0,cli_result.stderr
    assert json.loads(cli_result.stdout)==result['document']


@pytest.mark.asyncio
async def test_dropout_preset_cli_mcp(tmp_path):
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,payload):
                result=await session.call_tool(name,payload)
                assert not result.isError,result
                return decode_result(result)
            item=next(p for p in (await call('component_library',{}))['presets'] if p['family']=='rear_dropout')
            project=(await call('project_new',{'preset':'road'}))['document']
            target=(await call('project_rear_triangle',{'document':project}))['document']
            result=await call('component_preset_apply',{'document':target,'slot':'rear_dropout','preset':item})
            assert result['document']['frame']['geometry']['rear_triangle']['dropouts']['axle_diameter_mm']==12
    project_path=tmp_path/'project.json';project_path.write_text(json.dumps(target))
    preset_path=tmp_path/'preset.json';preset_path.write_text(json.dumps(item))
    cli_result=cli('component-apply',project_path,preset_path,'--slot','rear_dropout','--document')
    assert cli_result.returncode==0,cli_result.stderr
    assert json.loads(cli_result.stdout)==result['document']


@pytest.mark.asyncio
async def test_stay_bridge_preset_cli_mcp(tmp_path):
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,payload):
                result=await session.call_tool(name,payload)
                assert not result.isError,result
                return decode_result(result)
            item=next(p for p in (await call('component_library',{}))['presets'] if p['family']=='stay_bridge')
            frame=(await call('project_new',{'preset':'road'}))['document']
            target=(await call('project_rear_triangle',{'document':frame}))['document']
            triangle=copy.deepcopy(target['geometry']['rear_triangle'])
            triangle['bridges']={'seat_bridge':{'from_dropout_mm':350,'diameter_mm':14,'wall_mm':1,'rise_mm':10}}
            target=(await call('project_rear_triangle',{'document':target,'configuration':triangle}))['document']
            result=await call('component_preset_apply',{'document':target,'slot':'seat_bridge','preset':item})
            assert result['document']['frame']['geometry']['rear_triangle']['bridges']['seat_bridge']['rise_mm']==10
    project_path=tmp_path/'project.json';project_path.write_text(json.dumps(target))
    preset_path=tmp_path/'preset.json';preset_path.write_text(json.dumps(item))
    cli_result=cli('component-apply',project_path,preset_path,'--slot','seat_bridge','--document')
    assert cli_result.returncode==0,cli_result.stderr
    assert json.loads(cli_result.stdout)==result['document']


@pytest.mark.asyncio
async def test_seat_sleeve_preset_cli_mcp(tmp_path):
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,payload):
                result=await session.call_tool(name,payload)
                assert not result.isError,result
                return decode_result(result)
            item=next(p for p in (await call('component_library',{}))['presets'] if p['family']=='seat_sleeve')
            frame=(await call('project_new',{'preset':'road'}))['document']
            target=(await call('project_geometry',{'document':frame,'changes':{'seat_sleeve_lower':{'length_mm':60,'wall_mm':1.5,'setback_mm':8,'radial_gap_mm':.2}}}))['document']
            result=await call('component_preset_apply',{'document':target,'slot':'seat_sleeve_lower','preset':item})
            assert result['document']['frame']['geometry']['seat_sleeve_lower']['setback_mm']==8
    project_path=tmp_path/'project.json';project_path.write_text(json.dumps(target))
    preset_path=tmp_path/'preset.json';preset_path.write_text(json.dumps(item))
    cli_result=cli('component-apply',project_path,preset_path,'--slot','seat_sleeve_lower','--document')
    assert cli_result.returncode==0,cli_result.stderr
    assert json.loads(cli_result.stdout)==result['document']

@pytest.mark.asyncio
async def test_bottle_preset_cli_and_named_mcp(tmp_path):
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,payload):
                result=await session.call_tool(name,payload)
                assert not result.isError,result
                return decode_result(result)
            item=next(p for p in (await call('component_library',{}))['presets'] if p['family']=='bottle')
            frame=(await call('project_new',{'preset':'road'}))['document']
            target=(await call('assembly_accessories',{'document':frame,'mounts':[{'id':'bottle-a','bottle_offset_mm':-11},{'id':'bottle-b','tube':'seat_tube','distance_mm':100}]}))['document']
            result=await call('component_preset_apply',{'document':target,'slot':'accessory_mount:bottle-a','preset':item})
            assert result['document']['accessories'][0]['bottle_offset_mm']==-11
            assert result['document']['accessories'][1]==target['accessories'][1]
    project_path=tmp_path/'project.json';project_path.write_text(json.dumps(target))
    preset_path=tmp_path/'preset.json';preset_path.write_text(json.dumps(item))
    cli_result=cli('component-apply',project_path,preset_path,'--slot','accessory_mount:bottle-a','--document')
    assert cli_result.returncode==0,cli_result.stderr
    assert json.loads(cli_result.stdout)==result['document']


@pytest.mark.asyncio
async def test_cage_preset_cli_and_named_mcp(tmp_path):
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,payload):
                result=await session.call_tool(name,payload)
                assert not result.isError,result
                return decode_result(result)
            item=next(p for p in (await call('component_library',{}))['presets'] if p['family']=='bottle_cage')
            frame=(await call('project_new',{'preset':'road'}))['document']
            target=(await call('assembly_accessories',{'document':frame,'mounts':[{'id':'bottle-a','equipment':'cage','bottle_offset_mm':-11},{'id':'bottle-b','tube':'seat_tube','distance_mm':100}]}))['document']
            result=await call('component_preset_apply',{'document':target,'slot':'accessory_cage:bottle-a','preset':item})
            assert result['document']['accessories'][0]['bottle_offset_mm']==-11
            assert result['document']['accessories'][1]==target['accessories'][1]
    project_path=tmp_path/'project.json';project_path.write_text(json.dumps(target))
    preset_path=tmp_path/'preset.json';preset_path.write_text(json.dumps(item))
    cli_result=cli('component-apply',project_path,preset_path,'--slot','accessory_cage:bottle-a','--document')
    assert cli_result.returncode==0,cli_result.stderr
    assert json.loads(cli_result.stdout)==result['document']


@pytest.mark.asyncio
async def test_accessory_boss_preset_cli_and_named_mcp(tmp_path):
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,payload):
                result=await session.call_tool(name,payload)
                assert not result.isError,result
                return decode_result(result)
            item=next(p for p in (await call('component_library',{}))['presets'] if p['family']=='accessory_boss')
            frame=(await call('project_new',{'preset':'road'}))['document']
            target=(await call('assembly_accessories',{'document':frame,'mounts':[{'id':'bottle-a','equipment':'cage','bottle_offset_mm':-11},{'id':'bottle-b','tube':'seat_tube','distance_mm':100}]}))['document']
            result=await call('component_preset_apply',{'document':target,'slot':'accessory_boss:bottle-a','preset':item})
            assert result['document']['accessories'][0]['bottle_offset_mm']==-11
            assert result['document']['accessories'][1]==target['accessories'][1]
    project_path=tmp_path/'project.json';project_path.write_text(json.dumps(target))
    preset_path=tmp_path/'preset.json';preset_path.write_text(json.dumps(item))
    cli_result=cli('component-apply',project_path,preset_path,'--slot','accessory_boss:bottle-a','--document')
    assert cli_result.returncode==0,cli_result.stderr
    assert json.loads(cli_result.stdout)==result['document']


@pytest.mark.asyncio
async def test_tire_only_preset_preserves_wheel_hardware_and_resolves_bindings(tmp_path):
    from bikecraft.reference_engine import execute as reference

    presets = {p['id']:p for p in server.component_library()['presets']}
    source = server.project_new('road')['document']
    front = copy.deepcopy(presets['generic-wheel'])
    rear = copy.deepcopy(presets['generic-wheel-rear'])
    front['parameters'].update(rim_internal_width_mm=22,rim_width_mm=29,hub_diameter_mm=31)
    source = server.component_preset_apply(source,'wheel_front',front)['document']
    source = server.component_preset_apply(source,'wheel_rear',rear)['document']
    tire = copy.deepcopy(presets['generic-tire-622'])
    tire.update(id='tire-measured-622',name='Measured tire',revision=2)
    tire['parameters'].update(tire_width_mm=44,tire_basis='measured',measurement_reference='Caliper sample B')
    for field in ('tire_bsd_mm','tire_height_mm','tire_width_mm'):
        tire['evidence']['/parameters/'+field] = {'basis':'measured','reference':'Caliper sample B',
                                                 'note':'Installed at the declared test pressure.'}
    original = copy.deepcopy(source)
    project, preset = tmp_path/'bike.json', tmp_path/'tire.json'
    project.write_text(json.dumps(source))
    preset.write_text(json.dumps(tire))
    output = cli('component-apply',project,preset,'--slot','tire_front')
    assert output.returncode == 0, output.stderr
    proposal = json.loads(output.stdout)
    mounted = proposal['document']
    assert mounted['wheels']['front'] == {**source['wheels']['front'],**tire['parameters']}
    assert mounted['wheels']['rear'] == source['wheels']['rear']
    assert mounted['component_presets'] == {'tire_front':tire,'wheel_rear':rear}
    assert 'The overlapping wheel or tire preset binding will be replaced.' in proposal['warnings']
    for document in (source,mounted):
        result = native_runtime.run('assembly.solve',{'document':document})
        assert result['wheels']['front']['axis'] == [0,1,0]
        if document is source:
            axle = result['wheels']['front']['center_mm']
        else:
            assert result['wheels']['front']['center_mm'] == axle
    assert source == original
    assert json.loads(project.read_text()) == original

    ref = reference({'contract_version':1,'operation':'component.apply',
                     'payload':{'document':source,'slot':'tire_front','preset':tire}})
    assert ref['ok'] and ref['result']['document']['wheels'] == mounted['wheels']
    assert ref['result']['document']['component_presets'] == mounted['component_presets']

    params = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],
                                   env={**os.environ,'PYTHONPATH':str(Path('src').resolve())})
    async with stdio_client(params) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            reply = await session.call_tool('component_preset_apply',{'document':source,'slot':'tire_front','preset':tire})
            assert not reply.isError and decode_result(reply) == proposal
            for changes in ({'tire_bsd_mm':584},{'tire_width_mm':20}):
                bad = {**tire,'parameters':{**tire['parameters'],**changes}}
                assert (await session.call_tool('component_preset_apply',
                    {'document':source,'slot':'tire_front','preset':bad})).isError
                preset.write_text(json.dumps(bad))
                assert cli('component-apply',project,preset,'--slot','tire_front').returncode == 2
                assert json.loads(project.read_text()) == original

    extracted = server.component_preset_extract(mounted,'wheel_front','wheel-copy','Wheel copy')['preset']
    assert extracted['evidence']['/parameters/tire_width_mm'] == tire['evidence']['/parameters/tire_width_mm']
    rebound = server.component_preset_apply(mounted,'wheel_front',extracted)
    assert 'The overlapping wheel or tire preset binding will be replaced.' in rebound['warnings']
    assert rebound['document']['component_presets'] == {'wheel_front':extracted,'wheel_rear':rear}
    tire_copy = server.component_preset_extract(rebound['document'],'tire_front','tire-copy','Tire copy')['preset']
    assert tire_copy['evidence'] == tire['evidence']
    rear_mounted = server.component_preset_apply(mounted,'tire_rear',tire)['document']
    assert rear_mounted['wheels']['front'] == mounted['wheels']['front']
    assert rear_mounted['wheels']['rear'] == {**source['wheels']['rear'],**tire['parameters']}
    assert set(rear_mounted['component_presets']) == {'tire_front','tire_rear'}

@pytest.mark.asyncio
async def test_cable_guide_preset_cli_and_named_mcp(tmp_path):
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,payload):
                result=await session.call_tool(name,payload)
                assert not result.isError,result
                return decode_result(result)
            item=next(p for p in (await call('component_library',{}))['presets'] if p['family']=='cable_guide')
            frame=(await call('project_new',{'preset':'road'}))['document']
            target=(await call('assembly_cables',{'document':frame,'changes':{'guides':[{'id':'guide-a','width_mm':8,'channels':2,'clock_deg':45},{'id':'guide-b','tube':'seat_tube'}]}}))['document']
            result=await call('component_preset_apply',{'document':target,'slot':'cable_guide:guide-a','preset':item})
            assert result['document']['cables']['guides'][0]['channels']==2
            assert result['document']['cables']['guides'][1]==target['cables']['guides'][1]
    project_path=tmp_path/'project.json';project_path.write_text(json.dumps(target))
    preset_path=tmp_path/'preset.json';preset_path.write_text(json.dumps(item))
    cli_result=cli('component-apply',project_path,preset_path,'--slot','cable_guide:guide-a','--document')
    assert cli_result.returncode==0,cli_result.stderr
    assert json.loads(cli_result.stdout)==result['document']


@pytest.mark.asyncio
async def test_bb_shell_preset_preserves_frame_and_respects_locks(tmp_path):
    from bikecraft.reference_engine import execute as reference
    item = copy.deepcopy(next(p for p in server.component_library()['presets'] if p['id'] == 'generic-bb-shell'))
    item['parameters'] = {'bb_width':73, 'bb_od':42, 'bb_bore':38}
    frame = server.project_new('road')['document']
    original = copy.deepcopy(frame)
    part, project = tmp_path/'part.json', tmp_path/'frame.json'
    part.write_text(json.dumps(item)); project.write_text(json.dumps(frame))
    output = cli('component-apply', project, part, '--slot', 'bb_shell')
    assert output.returncode == 0, output.stderr
    result = json.loads(output.stdout)
    request = {'contract_version':1, 'operation':'component.apply', 'payload':{'document':frame,'slot':'bb_shell','preset':item}}
    assert reference(request)['result'] == result
    target = result['document']
    for key, value in original['geometry'].items():
        assert target['frame']['geometry'][key] == item['parameters'].get(key,value)
    assert original == frame == json.loads(project.read_text())
    assert target['component_presets']['bb_shell'] == item
    reopened = native_runtime.run('document.normalize', {'document':target})['document']
    assert server.component_presets_inspect(reopened)['bindings'][0]['status'] == 'matching'
    assert server.component_preset_extract(reopened,'bb_shell','example','Example')['preset']['parameters'] == item['parameters']
    assert server.component_preset_extract(server.component_preset_apply(frame,'bb_shell',
        next(p for p in server.component_library()['presets'] if p['id']=='generic-bb-shell'))['document'],
        'bb_shell','automatic','Automatic')['preset']['parameters']['bb_bore'] is None
    env = {**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            reply = await session.call_tool('component_preset_apply', request['payload'])
            assert not reply.isError and decode_result(reply) == result
    for constraints in ({'frame_locked':True},{'locked_fields':['bb_width']}):
        locked = native_runtime.run('project.geometry',{'document':frame,'constraints':constraints})['document']
        before = copy.deepcopy(locked)
        request['payload']['document'] = locked
        assert not native_runtime.execute(request)['ok']
        assert not reference(request)['ok']
        assert locked == before
    invalid = copy.deepcopy(item)
    invalid['parameters']['bb_bore'] = 42
    request['payload'].update(document=frame,preset=invalid)
    assert not native_runtime.execute(request)['ok'] and not reference(request)['ok']
    assert frame == original


@pytest.mark.asyncio
async def test_rim_cli_mcp_atomic_reuse(tmp_path):
    from bikecraft.reference_engine import execute as reference
    item=copy.deepcopy(next(x for x in server.component_library()['presets'] if x['id']=='generic-rim-622'))
    item['parameters']['rim_depth_mm']=20
    source=server.project_new('road')['document']
    project, part=tmp_path/'road.json',tmp_path/'rim.json'
    project.write_text(json.dumps(source)); part.write_text(json.dumps(item))
    proposal=cli('component-apply',project,part,'--slot','rim_front')
    assert proposal.returncode==0,proposal.stderr
    expected=json.loads(proposal.stdout)
    payload={'document':source,'slot':'rim_front','preset':item}
    result=reference({'contract_version':1,'operation':'component.apply','payload':payload})
    assert result['ok'] and result['result']==expected
    params=StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env={**os.environ,'PYTHONPATH':str(Path('src').resolve())})
    async with stdio_client(params) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            reply=await session.call_tool('component_preset_apply',payload)
            assert not reply.isError and decode_result(reply)==expected
            bad=copy.deepcopy(item);bad['parameters']['rim_bsd_mm']=584
            assert (await session.call_tool('component_preset_apply',{**payload,'preset':bad})).isError
            part.write_text(json.dumps(bad))
            assert cli('component-apply',project,part,'--slot','rim_front').returncode==2
    assert json.loads(project.read_text())==source


@pytest.mark.asyncio
async def test_hub_cli_mcp_rejects_old_and_preserves_source(tmp_path):
    from bikecraft.reference_engine import execute as reference
    item=copy.deepcopy(next(x for x in server.component_library()['presets'] if x['id']=='generic-hub-rear'))
    item['parameters']['hub_diameter_mm']=28
    source=server.project_new('road')['document']
    project,part=tmp_path/'frame.json',tmp_path/'hub.json'
    project.write_text(json.dumps(source));part.write_text(json.dumps(item))
    output=cli('component-apply',project,part,'--slot','hub_rear')
    assert output.returncode==0,output.stderr
    expected=json.loads(output.stdout)
    payload={'document':source,'slot':'hub_rear','preset':item}
    ref=reference({'contract_version':1,'operation':'component.apply','payload':payload})
    assert ref['ok'] and ref['result']==expected
    params=StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env={**os.environ,'PYTHONPATH':str(Path('src').resolve())})
    async with stdio_client(params) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            reply=await session.call_tool('component_preset_apply',payload)
            assert not reply.isError and decode_result(reply)==expected
            bad=copy.deepcopy(item);bad['parameters']['hub_old_mm']=135
            assert (await session.call_tool('component_preset_apply',{**payload,'preset':bad})).isError
            part.write_text(json.dumps(bad))
            assert cli('component-apply',project,part,'--slot','hub_rear').returncode==2
    assert json.loads(project.read_text())==source


@pytest.mark.asyncio
async def test_cable_port_cli_mcp_reuses_and_rejects_invalid(tmp_path):
    from bikecraft.reference_engine import execute as reference
    project=server.assembly_cables(server.project_new('road')['document'],{'guides':[{'id':'main','kind':'port','width_mm':8,'length_mm':18,'clock_deg':45}], 'routes':[{'id':'brake','diameter_mm':4,'waypoints':[[0,-100,0],{'guide':'main','channel':1},[400,-100,400]]}]})['document']
    item=next(p for p in server.component_library()['presets'] if p['id']=='generic-cable-port')
    source,part=tmp_path/'project.json',tmp_path/'port.json'
    source.write_text(json.dumps(project));part.write_text(json.dumps(item))
    output=cli('component-apply',source,part,'--slot','cable_port:main')
    assert output.returncode==0,output.stderr
    expected=json.loads(output.stdout)
    payload={'document':project,'slot':'cable_port:main','preset':item}
    result=reference({'contract_version':1,'operation':'component.apply','payload':payload})
    assert result['ok'] and result['result']==expected
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env={**os.environ,'PYTHONPATH':str(Path('src').resolve())})) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            reply=await session.call_tool('component_preset_apply',payload)
            assert not reply.isError and decode_result(reply)==expected
            invalid=copy.deepcopy(item);invalid['parameters']['width_mm']=2
            assert (await session.call_tool('component_preset_apply',{**payload,'preset':invalid})).isError
            part.write_text(json.dumps(invalid))
            assert cli('component-apply',source,part,'--slot','cable_port:main').returncode==2
    assert json.loads(source.read_text())==project


@pytest.mark.asyncio
async def test_cable_stop_cli_mcp_reuses_and_rejects_invalid(tmp_path):
    from bikecraft.reference_engine import execute as reference
    project=server.assembly_cables(server.project_new('road')['document'],{'guides':[{'id':'main','kind':'stop','width_mm':8,'length_mm':18,'clock_deg':45}], 'routes':[{'id':'brake','diameter_mm':4,'waypoints':[{'guide':'main','channel':1},[400,-100,400]]}]})['document']
    item=next(p for p in server.component_library()['presets'] if p['id']=='generic-cable-stop')
    source,part=tmp_path/'project.json',tmp_path/'port.json'
    source.write_text(json.dumps(project));part.write_text(json.dumps(item))
    output=cli('component-apply',source,part,'--slot','cable_stop:main')
    assert output.returncode==0,output.stderr
    expected=json.loads(output.stdout)
    payload={'document':project,'slot':'cable_stop:main','preset':item}
    result=reference({'contract_version':1,'operation':'component.apply','payload':payload})
    assert result['ok'] and result['result']==expected
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env={**os.environ,'PYTHONPATH':str(Path('src').resolve())})) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            reply=await session.call_tool('component_preset_apply',payload)
            assert not reply.isError and decode_result(reply)==expected
            invalid=copy.deepcopy(item);invalid['parameters']['width_mm']=2
            assert (await session.call_tool('component_preset_apply',{**payload,'preset':invalid})).isError
            part.write_text(json.dumps(invalid))
            assert cli('component-apply',source,part,'--slot','cable_stop:main').returncode==2
    assert json.loads(source.read_text())==project


@pytest.mark.asyncio
async def test_rack_load_cli_mcp_preserves_pose_and_rejects_overhang(tmp_path):
    from bikecraft.reference_engine import execute as reference
    project=server.assembly_rack(server.project_new('road')['document'],{})['document']
    project=server.assembly_cargo(project,{'rack_load':{'length_mm':200,'width_mm':80,'offset_mm':20,'lateral_mm':10}})['document']
    item=next(p for p in server.component_library()['presets'] if p['id']=='generic-rack-load')
    source,part=tmp_path/'project.json',tmp_path/'load.json'
    source.write_text(json.dumps(project));part.write_text(json.dumps(item))
    output=cli('component-apply',source,part,'--slot','rack_load')
    assert output.returncode==0,output.stderr
    expected=json.loads(output.stdout);payload={'document':project,'slot':'rack_load','preset':item}
    result=reference({'contract_version':1,'operation':'component.apply','payload':payload})
    assert result['ok'] and result['result']==expected
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env={**os.environ,'PYTHONPATH':str(Path('src').resolve())})) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            reply=await session.call_tool('component_preset_apply',payload)
            assert not reply.isError and decode_result(reply)==expected
            bad=copy.deepcopy(item);bad['parameters']['length_mm']=400
            assert (await session.call_tool('component_preset_apply',{**payload,'preset':bad})).isError
            part.write_text(json.dumps(bad));assert cli('component-apply',source,part,'--slot','rack_load').returncode==2
    assert json.loads(source.read_text())==project

@pytest.mark.asyncio
async def test_disc_caliper_cli_and_named_mcp(tmp_path):
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,payload):
                response=await session.call_tool(name,payload)
                assert not response.isError,response
                return decode_result(response)
            item=next(p for p in (await call('component_library',{}))['presets'] if p['family']=='disc_caliper')
            frame=(await call('project_new',{'preset':'road'}))['document']
            target=(await call('assembly_brakes',{'document':frame,'changes':{'front':{'rotor_diameter_mm':180}}}))['document']
            result=await call('component_preset_apply',{'document':target,'slot':'caliper_front','preset':item})
            assert result['document']['brakes']['front']['rotor_diameter_mm']==180
    project_path=tmp_path/'project.json';project_path.write_text(json.dumps(target))
    preset_path=tmp_path/'preset.json';preset_path.write_text(json.dumps(item))
    outcome=cli('component-apply',project_path,preset_path,'--slot','caliper_front','--document')
    assert outcome.returncode==0,outcome.stderr
    assert json.loads(outcome.stdout)==result['document']

@pytest.mark.asyncio
async def test_crank_arms_cli_and_named_mcp(tmp_path):
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,payload):
                response=await session.call_tool(name,payload)
                assert not response.isError,response
                return decode_result(response)
            item=next(p for p in (await call('component_library',{}))['presets'] if p['family']=='crank_arms')
            frame=(await call('project_new',{'preset':'road'}))['document']
            target=(await call('assembly_drivetrain',{'document':frame,'changes':{'crank_phase_deg':35,'selected_chainring':1}}))['document']
            result=await call('component_preset_apply',{'document':target,'slot':'crank_arms','preset':item})
            assert result['document']['drivetrain']['chainrings']==target['drivetrain']['chainrings']
            assert result['document']['drivetrain']['crank_phase_deg']==35
    project=tmp_path/'project.json';project.write_text(json.dumps(target))
    part=tmp_path/'part.json';part.write_text(json.dumps(item))
    outcome=cli('component-apply',project,part,'--slot','crank_arms','--document')
    assert outcome.returncode==0,outcome.stderr
    assert json.loads(outcome.stdout)==result['document']

@pytest.mark.asyncio
async def test_chainring_set_cli_and_named_mcp(tmp_path):
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            async def call(name,payload):
                response=await session.call_tool(name,payload)
                assert not response.isError,response
                return decode_result(response)
            item=next(p for p in (await call('component_library',{}))['presets'] if p['family']=='chainring_set')
            frame=(await call('project_new',{'preset':'road'}))['document']
            target=(await call('assembly_drivetrain',{'document':frame,'changes':{'crank_phase_deg':35,'selected_chainring':1}}))['document']
            result=await call('component_preset_apply',{'document':target,'slot':'chainring_set','preset':item})
            assert [r['chainline_mm'] for r in result['document']['drivetrain']['chainrings']]==[r['chainline_mm'] for r in target['drivetrain']['chainrings']]
            assert result['document']['drivetrain']['selected_chainring']==1
    project=tmp_path/'project.json';project.write_text(json.dumps(target))
    part=tmp_path/'part.json';part.write_text(json.dumps(item))
    outcome=cli('component-apply',project,part,'--slot','chainring_set','--document')
    assert outcome.returncode==0,outcome.stderr
    assert json.loads(outcome.stdout)==result['document']
