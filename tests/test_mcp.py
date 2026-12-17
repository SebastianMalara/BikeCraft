import json
from pathlib import Path
import os
import sqlite3
import subprocess
import sys
import pytest
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from bikecraft.models import FrameSpec
from bikecraft.solidcraft import decode_result
from test_ground_metrics import witness


@pytest.mark.asyncio
async def test_stdio_errors_keep_validation_inputs_and_internal_details_private(tmp_path):
    program = """
from bikecraft import server

def fail(*args):
    raise OSError('dummy-private-path-or-token')

server.ProjectArchive.list = fail
server.main()
"""
    server = StdioServerParameters(command=sys.executable, args=['-c', program],
                                   env={**os.environ, 'PYTHONPATH': str(Path('src').resolve())})
    log_path = tmp_path / 'mcp.log'
    with log_path.open('w') as log:
        async with stdio_client(server, errlog=log) as (read, write):
            async with ClientSession(read, write) as session:
                await session.initialize()
                internal = await session.call_tool('project_archive_list', {})
                invalid = await session.call_tool('project_archive_list', {'limit': ['dummy-private-argument']})
                unknown = await session.call_tool('dummy-private-tool-name', {})
                for result in (internal, invalid, unknown):
                    assert result.isError
                    assert 'dummy-private-' not in result.model_dump_json()
                assert 'local server log' in internal.content[0].text
    output = log_path.read_text()
    assert 'Traceback' in output and 'OSError' in output
    assert 'dummy-private-' not in output


def test_invalid_stdio_frames_do_not_log_raw_inputs():
    requests = (
        '{"jsonrpc":"2.0","method":9,"params":{"key":"dummy-private-protocol-value"}}\n'
        '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":["dummy-private-protocol-value"]}}\n'
    )
    result = subprocess.run([sys.executable, '-m', 'bikecraft.server'], input=requests,
                            capture_output=True, text=True, timeout=15,
                            env={**os.environ, 'PYTHONPATH': str(Path('src').resolve())})
    assert result.returncode == 0
    assert 'dummy-private-protocol-value' not in result.stdout + result.stderr


@pytest.mark.asyncio
async def test_expected_rejections_give_recovery_without_echoing_inputs(tmp_path):
    environment = {**os.environ, 'PYTHONPATH': str(Path('src').resolve()),
                   'BIKECRAFT_OUTPUT_DIR': str(tmp_path),
                   'BIKECRAFT_PRESET_DIR': str(tmp_path / 'presets')}
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=environment)
    private = 'dummy-private-validation-value'
    road = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
    cases = [
        ('project_archive_get', {'revision': 'a' * 64}, 'Revisione non trovata'),
        ('build_job_status', {'job_id': private}, 'Job non trovato'),
        ('project_share_open', {'file_base64': 'QQ==', 'key': private}, 'Il file di condivisione non è valido'),
        ('project_share_fetch', {'url': private, 'read_token_path': '', 'destination': 'copy'},
         'Percorso locale non valido'),
        ('geometry_import_csv', {'csv_text': 'a,b\n1,2', 'column_map': {}, 'delimiter': private},
         'Use comma, semicolon or tab delimiter'),
        ('geometry_import_preset', {'csv_text': '', 'preset_id': private}, 'Preset ID must be a SHA-256'),
        ('catalog_source_verify', {'source_id': private, 'content_base64': 'QQ=='}, 'Unknown catalog source'),
        ('component_asset_verify', {'content_base64': private, 'metadata': {}}, 'must be valid base64'),
        ('frame_miter', {'document': {}, 'joint': 'top_head', 'paper': 'a4'}, 'Paper size applies only to PDF'),
        ('project_task_change_stem', {'document': road, 'parameters': {'length_mm': 90}, 'context': {}},
         'Mount a front end before changing the stem'),
        ('project_task_mount_catalog_reference', {'document': road, 'component_id': private},
         'Unknown bundled asset component ID'),
        ('brake_boss_spacing_check', {'spacing_mm': 0, 'evidence': private}, 'spacing_mm must be positive'),
        ('frame_plan', {'spec': road['geometry'], 'miter_joints': ['top_head', 'top_head']}, 'senza duplicati'),
        ('tube_interior_check_stations', {'bundle': private, 'role': 'top_tube', 'fractions': []},
         'Choose between 1 and 8 section fractions'),
    ]
    log_path = tmp_path / 'mcp.log'
    with log_path.open('w') as log:
        async with stdio_client(server, errlog=log) as streams:
            async with ClientSession(*streams) as session:
                await session.initialize()
                for tool, arguments, expected in cases:
                    result = await session.call_tool(tool, arguments)
                    assert result.isError, tool
                    assert expected in result.content[0].text, tool
                    assert private not in result.model_dump_json(), tool
    assert private not in log_path.read_text()


@pytest.mark.asyncio
async def test_real_stdio_domain_tools(tmp_path):
    env={**os.environ,'BIKECRAFT_OUTPUT_DIR':str(tmp_path),'PYTHONPATH':str(__import__('pathlib').Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (r,w):
        async with ClientSession(r,w) as s:
            await s.initialize()
            names={t.name for t in (await s.list_tools()).tools}
            assert {'catalog_search','tube_cut','frame_solve','frame_draw','frame_plan','frame_build','catalog_export_database'}<=names
            assert {'project_presets','project_new','project_geometry'} <= names
            presets=decode_result(await s.call_tool('project_presets',{}))['presets']
            assert {p['id'] for p in presets if 'archetype' not in p} == {'blank','road','gravel','rigid_mtb','minivelo_406','minivelo_451'}
            assert 'geometry_import_bcad' in names
            bcad = Path(__file__).parent / 'fixtures/core_contract/v1/bcad_geometry.bcad'
            imported = decode_result(await s.call_tool('geometry_import_bcad',{
                'bcad_text':bcad.read_text(encoding='utf-8'), 'preset':'road'}))
            assert imported['document']['geometry']['reach'] == 392.3
            assert imported['document']['origin_format'] == 'bikecad_bcad'
            created=decode_result(await s.call_tool('project_new',{'preset':'gravel','name':'Prova'}))
            assert created['document']['geometry']['name']=='Prova'
            annotated = decode_result(await s.call_tool('project_annotations',{
                'document':created['document'],'annotations':[{
                    'id':'reach','kind':'horizontal','label':'Reach dal BB','offset_mm':55,
                    'anchors':[{'kind':'datum','datum':'bb'},{'kind':'datum','datum':'head_top'}],
                }]}))
            drawing = decode_result(await s.call_tool('project_drawing',{'document':annotated['document']}))
            # The stock gravel head length changed to level the original fork.
            # The drawing uses the grounded reach, from the wheel radii and axles
            # in docs/specs/ground-metrics.md.
            stock = FrameSpec.model_validate(created['document']['geometry'])
            assert drawing['drawing']['annotations'][0]['value'] == pytest.approx(witness(stock)['head_top'][0], abs=1e-6)
            assert 'Reach dal BB' in drawing['svg']
            sheet = decode_result(await s.call_tool('drawing_sheet', {
                'document':annotated['document'],'paper':'a3','scale':10,'units':'in','font':'mono','language':'en'}))
            assert sheet['sheet']['page_mm'] == [420,297] and sheet['sheet']['scale'] == 10
            assert 'paper-ruler-50mm' in sheet['svg'] and 'Reach dal BB' in sheet['svg']
            assert sheet['sheet']['font'] == 'mono' and '50 mm on paper' in sheet['svg']
            compare = decode_result(await s.call_tool('drawing_compare', {
                'current':annotated['document'], 'reference':created['document'],
            }))
            assert compare['current']['revision'] != compare['reference']['revision']
            assert compare['reference_offset_mm'] == [0, 0]
            calibration = decode_result(await s.call_tool('photo_calibration', {
                'image_size_px':[1000,500], 'source_points_px':[[0,0],[500,0]],
                'target_points_mm':[[0,0],[1000,0]],
            }))
            assert calibration['matrix_svg'] == [2,0,0,2,0,0]
            morph = decode_result(await s.call_tool('morph_gif', {
                'start':created['document'], 'end':annotated['document'], 'frame_count':2,'width_px':160,
            }))
            assert morph['content_base64'].startswith('R0lGODlh')
            assert morph['frame_count'] == 2
            steering_gif = decode_result(await s.call_tool('steering_gif', {
                'document':created['document'], 'from_deg':-20, 'to_deg':20, 'frame_count':2, 'width_px':160,
            }))
            assert steering_gif['camera'] == 'plan_xy'
            assert steering_gif['frame_count'] == 2
            columns = decode_result(await s.call_tool('construction_fields', {}))
            assert any(field['id'] == 'reach_mm' for field in columns['fields'])
            construction = decode_result(await s.call_tool('construction_table', {
                'documents':[annotated['document']], 'fields':['reach_mm'],
            }))
            assert construction['csv'].startswith('project,revision,reach_mm')
            assert construction['rows'][0]['revision'] == sheet['sheet']['revision']
            batch = decode_result(await s.call_tool('drawing_batch', {
                'pages':[{'document':annotated['document'], 'label':'Strada'}],
            }))
            assert batch['content_base64'].startswith('UEsDB')
            assert batch['manifest']['files'][0]['file'] == '01-strada-side.svg'
            image = decode_result(await s.call_tool('drawing_image', {
                'document':annotated['document'], 'format':'png', 'width_px':320,
            }))
            assert image['width_px'] == 320
            assert image['content_type'] == 'image/png'
            assert image['content_base64'].startswith('iVBORw0KGgo')
            pdf = decode_result(await s.call_tool('drawing_pdf', {'pages':[
                {'document':annotated['document'],'settings':{'scale':10,'paper':'a3'}},
                {'document':created['document'],'view':'top','settings':{'scale':10,'paper':'letter'}},
            ]}))
            assert pdf['content_base64'].startswith('JVBER') and len(pdf['pages']) == 2
            assert pdf['pages'][0]['revision'] != pdf['pages'][1]['revision']


            assert 'frame_miter' in names
            miter_input = {'document':created['document'], 'joint':'top_head', 'head_diameters_mm':[52,44]}
            cope = decode_result(await s.call_tool('frame_miter',miter_input))
            assert cope['target']['outside_diameters_mm'] == [52,44]
            assert cope['template_available']
            assert 'samples' not in cope and 'template_svg' not in cope
            template = decode_result(await s.call_tool('frame_miter',{**miter_input,'output':'svg'}))
            assert template['template_svg'].startswith('<svg') and 'samples' not in template
            pdf = decode_result(await s.call_tool('frame_miter',{**miter_input,'output':'pdf','paper':'a3'}))
            assert pdf['template_export']['paper'] == 'a3' and pdf['template_export']['content_base64'].startswith('JVBER')
            dxf = decode_result(await s.call_tool('frame_miter',{**miter_input,'output':'dxf'}))
            assert dxf['template_export']['units'] == 'mm' and 'samples' not in dxf

            profile = decode_result(await s.call_tool('frame_miter',{**miter_input,'output':'profile'}))
            assert len(profile['samples']) == 721 and 'template_svg' not in profile
            cad_plan = decode_result(await s.call_tool('frame_plan',{
                'spec':created['document']['geometry'], 'miter_joints':['top_head']}))
            assert cad_plan['miter_joints'] == ['top_head']
            assert cad_plan['miter_cuts']['top_tube'][0]['removed_volume_mm3'] > 0
            revised = decode_result(await s.call_tool('project_geometry',{
                'document':created['document'], 'changes':{'seat_joint_inset':25,'seat_od':38}}))
            joint = decode_result(await s.call_tool('frame_miter',{
                'document':revised['document'],'joint':'top_seat','output':'dxf'}))
            assert joint['status'] == 'lateral_contact' and joint['template_available']
            assert joint['template_export']['units'] == 'mm'
            compound = decode_result(await s.call_tool('frame_miter',{
                'document':created['document'],'joint':'down_bb_seat','output':'dxf'}))
            assert compound['template_available'] and compound['additional_target']['start_mm'] == [0,0,0]
            seat = decode_result(await s.call_tool('frame_miter',{
                'document':created['document'],'joint':'seat_bb'}))
            assert seat['template_available'] and seat['template_frame_plane']['front_wrap_mm'] == 0
            workshop = decode_result(await s.call_tool('frame_workshop',{
                'document':created['document'],'origin':'rear_axle','tilt_deg':10}))
            assert workshop['setup']['tilt_deg'] == 10
            assert len(workshop['cutlist']['members']) == 9 and 'cutlist_csv' not in workshop
            fixture = decode_result(await s.call_tool('frame_workshop',{
                'document':created['document'],'output':'fixture_csv'}))
            assert fixture['filename']=='fixture.csv' and 'head_lower_support' in fixture['csv']

            dropout_document = json.loads(Path('tests/fixtures/core_contract/v1/dropout_miters.json').read_text())
            dropout = decode_result(await s.call_tool('frame_miter',{
                'document':dropout_document,'joint':'chain_left_dropout','output':'pdf'}))
            assert dropout['target']['diameter_basis'] == 'declared_dropout_hood'
            assert dropout['template_available']
            assert dropout['template_export']['format'] == 'pdf'
            rear = dropout_document['geometry']['rear_triangle']
            rear['stays']['chain_left']['dropout_flange'] = {
                'cylinder':rear['dropouts']['hoods']['left'],'center_angle_deg':-26,'sweep_deg':65}
            outside = decode_result(await s.call_tool('frame_miter',{
                'document':dropout_document,'joint':'chain_left_dropout','output':'pdf'}))
            assert outside['target']['flange_sector']['status'] == 'outside_sector'
            assert not outside['template_available'] and outside['template_export'] is None
            flange = rear['stays']['chain_left']['dropout_flange']
            flange['sweep_deg'] = 90
            flange['cylinder']['inward_limit_mm'] = -11.65512699354423
            axial = decode_result(await s.call_tool('frame_miter',{
                'document':dropout_document,'joint':'chain_left_dropout','output':'pdf'}))
            sector = axial['target']['flange_sector']
            assert sector['status'] == 'axial_edge'
            assert sector['contact_station_range_mm'][0] < 0 < sector['stock_start_station_range_mm'][0]
            assert not axial['template_available']
            flange['wall_mm'] = 2
            plan = decode_result(await s.call_tool('frame_plan',{'spec':dropout_document['geometry']}))
            assert plan['geometry']['rear_triangle']['stays']['chain_left']['dropout_flange']['wall_mm'] == 2
            assert any(command['params'].get('body_name')=='rear_flange_chain_left' for command in plan['commands'])
            flange['cylinder']['inward_limit_mm'] = -25
            plan = decode_result(await s.call_tool('frame_plan',{
                'spec':dropout_document['geometry'],'miter_joints':['chain_left_dropout']}))
            cut, = plan['miter_cuts']['rear_chain_left']
            assert cut['joint'] == 'chain_left_dropout' and cut['removed_volume_mm3'] > 0


            transmission = decode_result(await s.call_tool('assembly_drivetrain', {
                'document': created['document'], 'changes': {
                    'chainrings': [{'teeth': 20, 'chainline_mm': 45, 'thickness_mm': 2}],
                    'cassette': [{'teeth': 20, 'chainline_mm': 45, 'thickness_mm': 2}], 'selected_cog': 0,
                    'sizing': {'mode': 'belt', 'belt_teeth': [100]}}}))
            candidate = transmission['drivetrain']['metrics']['sizing']['candidates'][0]
            assert candidate['length_mm'] == 1100
            assert candidate['center_distance_mm'] == pytest.approx(440)
            shifted = decode_result(await s.call_tool('assembly_drivetrain', {
                'document': created['document'], 'changes': {'rear_derailleur': {}}}))
            assert shifted['drivetrain']['rear_derailleur']['route']['status'] == 'resolved'
            revised = decode_result(await s.call_tool('project_geometry', {
                'document': shifted['document'], 'drivetrain_changes': {'selected_cog': 8,
                    'rear_derailleur': {'pitch_gap_mm': 12, 'cage_length_mm': 80}}}))
            pose = decode_result(await s.call_tool('assembly_solve', {
                'document': revised['document']}))['drivetrain']['rear_derailleur']
            assert pose['pitch_gap_mm'] == 12
            assert pose['cage_length_mm'] == 80
            assert pose['guide_center_mm'][1] == -26
            front = decode_result(await s.call_tool('assembly_drivetrain', {
                'document': revised['document'], 'changes': {'front_derailleur': {
                    'mount_family': 'clamp', 'mount_height_mm': 70}}}))
            assert front['drivetrain']['front_derailleur']['mount']['clamp_diameter_mm'] == pytest.approx(28.6)
            smaller = decode_result(await s.call_tool('project_geometry', {'document': front['document'],
                'drivetrain_changes': {'selected_chainring': 1}}))
            front_pose = decode_result(await s.call_tool('assembly_solve', {
                'document': smaller['document']}))['drivetrain']['front_derailleur']
            assert front_pose['active_chainring_index'] == 1
            assert front_pose['mount'] == front['drivetrain']['front_derailleur']['mount']
            shoes = decode_result(await s.call_tool('assembly_drivetrain', {
                'document': smaller['document'], 'changes': {'pedal_fit': {'right': {
                    'mounting': 'platform', 'fore_aft_reference': 'heel', 'fore_aft_mm': 170}}}}))
            foot = shoes['drivetrain']['pedal_fit']['feet']['right']
            assert foot['axle_to_heel_mm'] == 170 and foot['axle_to_toe_mm'] == 100
            assert foot['sole_reference_mm'] == foot['pedal_contact_mm']
            steering = decode_result(await s.call_tool('project_steering', {
                'document': shoes['document'], 'angle_deg': 15, 'step_deg': 10}))
            assert len(steering['sweep']['samples']) == 15
            assert set(steering['sweep']['feet']) == {'right'}
            assert steering['front_axle_mm'][1] != 0
            front_clearance = decode_result(await s.call_tool('project_steering', {
                'document': shoes['document'], 'analysis': 'front', 'angle_deg': 110, 'step_deg': 22}))
            assert front_clearance['angle_deg'] == 110
            assert len(front_clearance['sweep']['samples']) == 11
            assert 'tire_to_down_tube' in front_clearance['front_clearances']
            lean = decode_result(await s.call_tool('project_lean', {
                'document': shoes['document'], 'side': 'left', 'angle_deg': 40}))
            assert lean['first_contact']['part'] == 'pedal_left'
            assert lean['has_drivetrain'] and lean['angle_deg'] == 40
            mounts = decode_result(await s.call_tool('assembly_accessories', {
                'document': shoes['document'], 'mounts': [{'id': 'water', 'count': 3}]}))
            assert mounts['document']['accessories'][0]['count'] == 3
            assert len(mounts['accessories']['mounts'][0]['bosses']) == 3
            assert mounts['accessories']['mounts'][0]['equipment_status'] == 'aligned'
            fenders = decode_result(await s.call_tool('assembly_fenders', {
                'document': mounts['document'], 'changes': {'front': {'inner_width_mm': 100, 'stay': {}}}}))
            assert len(fenders['fenders']['sides']['front']['stays']) == 2
            assert fenders['fenders']['sides']['front']['shell_clearance']['minimum_mm'] == pytest.approx(10)
            assert fenders['document']['accessories'] == mounts['document']['accessories']
            pump = decode_result(await s.call_tool('assembly_pump', {
                'document': fenders['document'], 'changes': {'compression_mm': 15}}))
            assert pump['pump']['installed_length_mm'] == 375
            assert pump['pump']['clearance']['travel']['status'] == 'separated'
            assert pump['document']['fenders'] == fenders['document']['fenders']
            rack = decode_result(await s.call_tool('assembly_rack', {
                'document': pump['document'], 'changes': {'deck_height_mm': 400}}))
            assert rack['rack']['mount_basis']['lower'] == 'axle_proxy'
            assert rack['rack']['clearance']['tire']['status'] == 'separated'
            assert rack['document']['pump'] == pump['document']['pump']
            assert 'assembly_cables' in names
            cables = decode_result(await s.call_tool('assembly_cables', {
                'document': rack['document'], 'changes': {
                    'guides': [{'id':'clip','channels':4}],
                    'routes': [{'id':'rear','waypoints':[{'guide':'clip','channel':4},[350,-30,180]]}]}}))
            assert len(cables['cables']['guides'][0]['channels']) == 4
            assert cables['cables']['routes'][0]['status'] == 'feasible'
            assert cables['document']['rack'] == rack['document']['rack']
            assert 'assembly_cargo' in names
            cargo = decode_result(await s.call_tool('assembly_cargo', {
                'document': cables['document'], 'changes': {'frame_bag':{}, 'rack_load':{}}}))
            assert cargo['cargo']['rack_load']['support'] == 'contained'
            assert cargo['cargo']['frame_bag']['outline_basis'] == 'generated'
            assert cargo['document']['cables'] == cables['document']['cables']
            bag_cockpit = decode_result(await s.call_tool('assembly_front_end', {
                'document': cargo['document']}))
            bag_steering = decode_result(await s.call_tool('project_steering', {
                'document': bag_cockpit['document'], 'analysis': 'mounted',
                'mounted_clearance': {'include_frame_bag': True, 'left': {'hand_radius_mm': 30}}}))
            assert bag_steering['mounted_clearances']['hand_left:frame_bag']['fixed_basis'] == 'extruded_outline'
            pannier = decode_result(await s.call_tool('assembly_cargo', {
                'document': cargo['document'], 'changes': {'pannier_left': {}}}))
            assert pannier['cargo']['pannier_left']['shoe_sweep']['status'] == 'not_evaluated'
            assert pannier['cargo']['pannier_left']['mount_basis'] == 'platform_edge'




            assert 'assembly_brakes' in names
            braking = decode_result(await s.call_tool('assembly_brakes', {
                'document': created['document'], 'changes': {'front': {'rotor_diameter_mm': 180}}}))
            assert braking['brakes']['sides']['front']['bolt_spacing_mm'] == 70
            changed = decode_result(await s.call_tool('project_geometry', {
                'document': braking['document'], 'brake_changes': {'rear': {'mount_family': 'post_mount'}}}))
            resolved_brakes = decode_result(await s.call_tool('assembly_solve', {'document': changed['document']}))
            assert resolved_brakes['brakes']['sides']['rear']['bolt_spacing_mm'] == 74
            mixed = decode_result(await s.call_tool('assembly_brakes', {
                'document': changed['document'], 'changes': {'rear': {'kind': 'rim',
                    'mount_family': 'cantilever', 'boss_spacing_mm': 78}}}))
            assert mixed['brakes']['sides']['rear']['bolt_spacing_mm'] == 78
            assert mixed['brakes']['sides']['rear']['signed_radial_reach_mm'] < 0
            assert mixed['brakes']['sides']['front']['bolt_spacing_mm'] == 70


            controls=created['controls']
            sleeved = decode_result(await s.call_tool('project_geometry', {
                'document': created['document'], 'changes': {'seat_sleeve': {'length_mm': 60, 'wall_mm': 1.5},
                    'seat_sleeve_lower': {'length_mm': 50, 'wall_mm': 1.2, 'setback_mm': 15}}}))
            sleeve_plan = decode_result(await s.call_tool('frame_plan', {'spec': sleeved['document']['geometry']}))
            assert sleeve_plan['geometry']['seat_sleeve']['length_mm'] == 60
            assert sleeve_plan['geometry']['seat_sleeve_lower']['length_mm'] == 50
            assert {'seat_sleeve', 'seat_sleeve_lower'} <= {
                command['params'].get('body_name') for command in sleeve_plan['commands']}
            moved=decode_result(await s.call_tool('project_geometry',{
                'document':created['document'],'mode':'effective_top_tube_stack',
                'values':{'effective_top_tube':controls['effective_top_tube'],'stack':controls['stack']+10}}))
            assert moved['controls']['effective_top_tube']==pytest.approx(controls['effective_top_tube'])
            restored=decode_result(await s.call_tool('project_geometry',{
                'document':moved['document'],'mode':'reach_stack',
                'values':{'reach':controls['reach'],'stack':controls['stack']}}))
            # Numeric controls use tolerance; gap diagnostics include structured witnesses.
            restored_controls = dict(restored['controls'])
            expected_controls = dict(controls)
            assert restored_controls.pop('rear_wheel_gap_detail') == expected_controls.pop('rear_wheel_gap_detail')
            assert restored_controls == pytest.approx(expected_controls)
            locked=decode_result(await s.call_tool('project_geometry', {
                'document':restored['document'], 'constraints':{'locked_fields':['reach']}}))
            assert locked['document']['constraints']['locked_fields']==['reach']
            assert (await s.call_tool('project_geometry', {
                'document':locked['document'], 'changes':{'reach':410}})).isError
            assert (await s.call_tool('project_geometry', {
                'document':created['document'], 'mode':'reach_stack',
                'values':{'reach':True, 'stack':580}})).isError
            assert (await s.call_tool('project_new',{'preset':'missing'})).isError
            attached=decode_result(await s.call_tool('assembly_front_end', {
                'document':locked['document'], 'changes':{'stem_length_mm':100}}))
            assert attached['document']['frame'] == locked['document']
            assert attached['document']['front_end']['stem_length_mm'] == 100
            resolved=decode_result(await s.call_tool('assembly_solve', {'document':attached['document']}))
            assert resolved['front_end'] == attached['front_end']
            suspended = decode_result(await s.call_tool('assembly_front_end', {
                'document': attached['document'],
                'changes': {'suspension': {'travel_mm': 60, 'compression_mm': 15}}}))
            assert suspended['document']['frame'] == attached['document']['frame']
            assert suspended['front_end']['suspension']['compression_percent'] == 25
            assert suspended['front_end']['datums']['front_axle'] != resolved['front_end']['datums']['front_axle']
            travel = decode_result(await s.call_tool('project_fork_travel', {
                'document': suspended['document'], 'max_step_mm': 12}))
            samples = travel['samples']
            assert [row['compression_mm'] for row in samples] == [0, 12, 15, 24, 36, 48, 60]
            assert samples[travel['configured_sample_index']]['front_axle_mm'] == suspended['front_end']['datums']['front_axle']
            assert set(travel['clearances']) == {'tire_to_down_tube', 'crown_to_tire'}
            assert (await s.call_tool('project_fork_travel', {
                'document': attached['document']})).isError
            assert (await s.call_tool('assembly_front_end', {
                'document': suspended['document'],
                'changes': {'suspension': {'travel_mm': 60, 'compression_mm': 61}}})).isError
            rigid = decode_result(await s.call_tool('assembly_front_end', {
                'document': suspended['document'], 'changes': {'suspension': None}}))
            assert rigid['document'] == attached['document']
            assert rigid['front_end'] == resolved['front_end']
            seated=decode_result(await s.call_tool('assembly_seating', {
                'document':attached['document'], 'changes':{'post_kind':'dropper','dropper_travel_mm':150}}))
            assert seated['document']['front_end'] == attached['document']['front_end']
            assert seated['seating']['metrics']['available_insertion'] == 'unknown'
            lowered=decode_result(await s.call_tool('assembly_seating', {
                'document':seated['document'], 'changes':{'dropper_compression_mm':150}}))
            assert lowered['seating']['metrics']['saddle_height_mm'] < seated['seating']['metrics']['saddle_height_mm']
            assert (await s.call_tool('assembly_seating', {
                'document':lowered['document'], 'changes':{'insertion_mm':10}})).isError
            assert (await s.call_tool('assembly_front_end', {
                'document':attached['document'], 'changes':{'stem_bar_clamp_diameter_mm':35}})).isError
            drop=decode_result(await s.call_tool('assembly_front_end', {
                'document':attached['document'], 'changes':{'handlebar_kind':'drop','drop_flare_deg':18}}))
            assert drop['document']['front_end']['handlebar_kind'] == 'drop'
            bar_x, _, bar_z = resolved['front_end']['datums']['handlebar_center']
            pilot_bar=decode_result(await s.call_tool('project_geometry', {
                'document':drop['document'], 'mode':'handlebar_xy', 'constraints':{'locked_fields':[]},
                'values':{'handlebar_x':bar_x, 'handlebar_z':bar_z}}))
            changed_bar=decode_result(await s.call_tool('project_geometry', {
                'document':pilot_bar['document'], 'front_end_changes':{'stem_length_mm':115}}))
            assert changed_bar['controls']['handlebar_x'] == pytest.approx(bar_x)
            assert changed_bar['controls']['handlebar_z'] == pytest.approx(bar_z)
            assert changed_bar['document']['frame']['geometry']['reach'] < pilot_bar['document']['frame']['geometry']['reach']
            fitted=decode_result(await s.call_tool('project_geometry', {
                'document':seated['document'], 'constraints':{'mode':'handlebar_distances', 'locked_fields':[]}}))
            distances = {key: fitted['controls'][key] for key in ('bb_to_handlebar', 'saddle_to_handlebar')}
            distances['bb_to_handlebar'] += 5
            applied=decode_result(await s.call_tool('project_geometry', {
                'document':fitted['document'], 'mode':'handlebar_distances', 'values':distances,
                'seating_changes':{'saddle_reference_offset_x_mm':10}}))
            for key, value in distances.items():
                assert applied['controls'][key] == pytest.approx(value)
            hands=decode_result(await s.call_tool('project_geometry', {
                'document':applied['document'], 'constraints':{'mode':'hand_polar'}}))
            hand_controls = {key: hands['controls'][key] for key in ('bb_to_hands', 'bb_to_hands_angle')}
            hand_controls['bb_to_hands'] += 4
            aimed=decode_result(await s.call_tool('project_geometry', {
                'document':hands['document'], 'mode':'hand_polar', 'values':hand_controls,
                'front_end_changes':{'hand_offset_x_mm':8, 'hand_offset_z_mm':-5}}))
            for key, value in hand_controls.items():
                assert aimed['controls'][key] == pytest.approx(value)
            cockpit=decode_result(await s.call_tool('assembly_draw', {'document':drop['document'],'view':'cockpit'}))
            assert 'data-component="handlebar"' in cockpit['svg']
            assert (await s.call_tool('frame_draw', {'spec':{}, 'view':'cockpit'})).isError
            result=decode_result(await s.call_tool('catalog_search',{'kind':'yoke'}))
            assert result['records'][0]['id']=='bfs-jbypm3019'
            filtered=decode_result(await s.call_tool('catalog_search',{'dimensions':[{'name':'clamp_diameter','unit':'mm','minimum':31.8,'maximum':31.8}]}))
            assert filtered['records'][0]['id']=='ritchey-comp-beacon-460'
            assert filtered['compatibility']=='not_evaluated'
            assert (await s.call_tool('catalog_validate',{'payload':{}})).isError
            result=decode_result(await s.call_tool('frame_solve',{'spec':{'reach':402}}))
            assert result['points']['head_top'][0]==402
            svg=decode_result(await s.call_tool('frame_draw',{'spec':{'chainstay_layout':'tubular'},'view':'top'}))
            assert svg['view']=='top' and 'aria-label="Piano foderi orizzontali"' in svg['svg']
            frames=decode_result(await s.call_tool('frame_interfaces',{'spec':{}}))
            target=frames['datums']['head_bottom']
            placement=decode_result(await s.call_tool('component_place',{'request':{
                'source':{'name':'test_asset','origin_mm':[0,0,0],'basis':'proxy'},
                'target':target}}))
            assert placement['transform']['translation_mm']==target['origin_mm']
            assert placement['compatibility']=='not_evaluated'
            normalized=decode_result(await s.call_tool('spec_normalize',{'payload':{'reach':402}}))
            assert normalized['document']['evidence']['head_od']['basis']=='assumed'
            compared=decode_result(await s.call_tool('spec_compare',{'before':{'reach':382},'after':normalized['document']}))
            assert compared['requires_geometry_rebuild']
            assert (await s.call_tool('spec_normalize',{'payload':{'schema_version':2}})).isError
            preset=json.loads(Path('examples/import-presets/geometry-table-v1.json').read_text())
            saved=decode_result(await s.call_tool('import_preset_save',{'preset':preset}))
            assert saved['created']
            assert not decode_result(await s.call_tool('import_preset_save',{'preset':preset}))['created']
            assert len(decode_result(await s.call_tool('import_preset_list',{}))['presets'])==1
            imported=decode_result(await s.call_tool('geometry_import_preset',{
                'csv_text':Path('examples/geometry-table-multi.csv').read_text(),
                'preset_id':saved['id'],'rows':[1]}))
            document=imported['results'][0]['document']
            assert document['geometry']['reach']==402
            assert document['evidence']['head_od']['basis']=='assumed'
            assert (await s.call_tool('geometry_import_preset',{
                'csv_text':Path('examples/geometry-table-multi.csv').read_text(),'preset_id':saved['id'],'rows':[True]})).isError
            if os.environ.get('BIKECRAFT_INTEGRATION')=='1':
                built=decode_result(await s.call_tool('document_build',{'document':document}))
                assert built['body_count']==10
                assert json.loads((Path(built['directory'])/'document.json').read_text())==document
            error=await s.call_tool('tube_cut',{'code':'ZONL12670','length':1000})
            assert error.isError
            result=decode_result(await s.call_tool('catalog_export_database',{}))
            from bikecraft.catalog import load_catalog
            catalog=load_catalog()
            expected={row['id'] for row in catalog['components']} | {row['code'] for row in catalog['tubes']}
            snapshot=Path(result['path'])
            assert snapshot.is_file()
            with sqlite3.connect(snapshot) as db:
                actual={row[0] for row in db.execute('SELECT id FROM components')}
            assert actual==expected
            assert result['components']==len(expected)


@pytest.mark.asyncio
async def test_versioned_core_envelope_over_real_stdio():
    from bikecraft import native_runtime
    env={**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (r,w):
        async with ClientSession(r,w) as session:
            await session.initialize()
            create={'contract_version':1,'operation':'project.new','payload':{'preset':'road'},'request_id':'create'}
            response=decode_result(await session.call_tool('core_execute',{'request':create}))
            assert response == native_runtime.execute(create)
            assert response['engine']['id']=='rust-native' and response['request_id']=='create'
            document=response['result']['document']
            lock={'contract_version':1,'operation':'project.geometry','request_id':'lock',
                  'payload':{'document':document,'constraints':{'locked_fields':['reach']}}}
            locked=decode_result(await session.call_tool('core_execute',{'request':lock}))
            assert locked == native_runtime.execute(lock)
            reject={'contract_version':1,'operation':'project.geometry','request_id':'reject',
                    'payload':{'document':locked['result']['document'],'changes':{'reach':450}}}
            failure=decode_result(await session.call_tool('core_execute',{'request':reject}))
            assert failure == native_runtime.execute(reject)
            assert not failure['ok'] and failure['errors'][0]['code'] and failure['errors'][0]['path']
            assert failure['request_id']=='reject' and failure['generator_versions']==response['generator_versions']


@pytest.mark.asyncio
async def test_drivetrain_roundtrip_and_locked_transaction_over_stdio():
    env={**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (r,w):
        async with ClientSession(r,w) as session:
            await session.initialize()
            assert 'assembly_drivetrain' in {t.name for t in (await session.list_tools()).tools}
            frame=decode_result(await session.call_tool('project_new',{'preset':'road'}))['document']
            mounted=decode_result(await session.call_tool('assembly_drivetrain',{'document':frame,'changes':{'crank_phase_deg':37}}))
            assert mounted['drivetrain']['parameters']['crank_phase_deg']==37
            document=mounted['document']
            driven=decode_result(await session.call_tool('project_geometry', {'document':document,
                'constraints':{'bb_mode':'pedal_axle_height'}}))
            lengthened=decode_result(await session.call_tool('project_geometry', {'document':driven['document'],
                'drivetrain_changes':{'crank_length_mm':175}}))
            assert lengthened['controls']['pedal_axle_height'] == pytest.approx(driven['controls']['pedal_axle_height'], abs=1e-6)
            assert lengthened['controls']['bb_height'] == pytest.approx(driven['controls']['bb_height']+5, abs=1e-6)
            def request(payload): return {'contract_version':1,'operation':'project.geometry','payload':payload,'request_id':'drive'}
            locked=decode_result(await session.call_tool('core_execute',{'request':request({'document':document,'constraints':{'frame_locked':True}})}))
            assert locked['ok'] and locked['engine']['id']=='rust-native'
            document=locked['result']['document']; original=json.loads(json.dumps(document))
            allowed=decode_result(await session.call_tool('core_execute',{'request':request({'document':document,'drivetrain_changes':{'selected_cog':8}})}))
            assert allowed['ok'] and allowed['result']['document']['drivetrain']['selected_cog']==8
            rejected=decode_result(await session.call_tool('core_execute',{'request':request({'document':document,'changes':{'reach':document['frame']['geometry']['reach']+5},'drivetrain_changes':{'selected_cog':8}})}))
            assert not rejected['ok'] and 'result' not in rejected
            assert document==original


@pytest.mark.asyncio
async def test_mass_properties_roundtrip_over_real_stdio():
    env={**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (r,w):
        async with ClientSession(r,w) as session:
            await session.initialize()
            assert 'assembly_mass_properties' in {t.name for t in (await session.list_tools()).tools}
            frame=decode_result(await session.call_tool('project_new',{'preset':'road'}))['document']
            record={'basis':'declared','source':'fixture drawing','mass_g':1800,'center_mm':[20,0,30],
                    'center_basis':'assumed','center_source':'study estimate'}
            mounted=decode_result(await session.call_tool('assembly_mass_properties',
                {'document':frame,'changes':{'components':{'frame':record}}}))
            assert mounted['mass_properties']['groups']['bike']['known_mass_g']==1800
            assert mounted['mass_properties']['groups']['bike']['assumed_center_count']==1
            resolved=decode_result(await session.call_tool('assembly_solve',{'document':mounted['document']}))
            assert resolved['mass_properties']==mounted['mass_properties']
            uncertainty={'front_axle_xz_mm':[2,3],'rear_axle_xz_mm':[1,2],
                         'front_radius_mm':4,'rear_radius_mm':5,'source':'Bench tolerances'}
            bounded=decode_result(await session.call_tool('assembly_mass_properties',
                {'document':mounted['document'],'changes':{'ground_uncertainty':uncertainty}}))
            assert bounded['document']['mass_properties']['ground_uncertainty']==uncertainty
            assert bounded['mass_properties']['ground_support']['status']=='bounded'
            assert bounded['mass_properties']['ground_loads'] is None


@pytest.mark.asyncio
async def test_mcp_revision_start_refuses_unknown_source(tmp_path):
    env={**os.environ,'BIKECRAFT_OUTPUT_DIR':str(tmp_path),'PYTHONPATH':str(Path('src').resolve())}
    document=json.loads(Path('examples/albarda-custom-m.json').read_text())
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (r,w):
        async with ClientSession(r,w) as session:
            await session.initialize()
            tools={tool.name:tool for tool in (await session.list_tools()).tools}
            assert 'source_job_id' in tools['build_job_start'].inputSchema['properties']
            result=await session.call_tool('build_job_start',{'document':document,'source_job_id':'f'*32})
            assert result.isError
