"""A client can discover, configure and inspect the rear through public channels."""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys

import pytest
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from bikecraft.solidcraft import decode_result


def test_cli_rear_configuration_preserves_versioned_document(tmp_path):
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    source=Path('examples/albarda-custom-m.json')
    result=subprocess.run([sys.executable,'-m','bikecraft.cli','rear-triangle',str(source)],
                          env=env,check=True,capture_output=True,text=True)
    document=json.loads(result.stdout)
    assert document['geometry']['rear_triangle']['dropouts']['left_reference_y_mm']==71
    assert document['geometry']['bb_drop']==88
    assert document['geometry']['seat_bend_height']==120
    assert document['evidence']['seat_bend_height']['basis']=='declared'
    configuration = document['geometry']['rear_triangle']
    configuration['bridges'] = {'chain_bridge': {'axle_to_center_xz_mm': 310, 'diameter_mm': 14,
                                                  'normal_diameter_mm': 12, 'wall_mm': 1.8,
                                                  'brake_hole_diameter_mm': 5,
                                                  'brake_nut_recess': {'diameter_mm':7, 'depth_mm':1.3,
                                                                       'side':'negative'}}}
    config_path = tmp_path/'carro.json'
    config_path.write_text(json.dumps(configuration))
    configured = subprocess.run([sys.executable,'-m','bikecraft.cli','rear-triangle',str(source),
                                 '--configuration',str(config_path)], env=env,check=True,capture_output=True,text=True)
    assert json.loads(configured.stdout)['geometry']['rear_triangle']['bridges']['chain_bridge']['axle_to_center_xz_mm'] == 310
    assert json.loads(configured.stdout)['geometry']['rear_triangle']['bridges']['chain_bridge']['normal_diameter_mm'] == 12
    assert json.loads(configured.stdout)['geometry']['rear_triangle']['bridges']['chain_bridge']['brake_nut_recess']['side'] == 'negative'


@pytest.mark.asyncio
async def test_llm_can_discover_edit_inspect_and_recover_over_stdio(tmp_path):
    env={**os.environ,'BIKECRAFT_OUTPUT_DIR':str(tmp_path),'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (r,w):
        async with ClientSession(r,w) as session:
            await session.initialize()
            tools={tool.name:tool for tool in (await session.list_tools()).tools}
            assert 'project_rear_triangle' in tools
            assert tools['project_rear_triangle'].inputSchema['required']==['document']
            assert 'configuration.bridges' in tools['project_rear_triangle'].description
            assert 'axle_to_hole_face_xz_mm' in tools['project_rear_triangle'].description
            assert 'brake_nut_recess' in tools['project_rear_triangle'].description
            async def call(name,args):
                result=await session.call_tool(name,args)
                assert not result.isError,result
                return decode_result(result)
            created=await call('project_new',{'preset':'gravel','name':'MCP rear workflow'})
            frame=(await call('project_rear_triangle',{'document':created['document']}))['document']
            mounted=(await call('assembly_drivetrain',{'document':frame}))['document']
            rings = copy.deepcopy(mounted['drivetrain']['chainrings'])
            rings[0]['outer_diameter_mm'] = 180
            rings[1]['bolt_heads'] = {
                'count':4,'bolt_circle_mm':64,'head_diameter_mm':10,'inward_projection_mm':3,
            }
            mounted=(await call('assembly_drivetrain',{'document':mounted,'changes':{'chainrings':rings}}))['document']
            config=copy.deepcopy(mounted['frame']['geometry']['rear_triangle'])
            config['dropouts'].update(mode='slider',slider_min_mm=-5,slider_max_mm=5,
                                     left_reference_y_mm=67.5,drive_reference_y_mm=-67.5,hub_seat_diameter_mm=20)
            config['bridges'] = {'seat_bridge': {'axle_to_hole_face_xz_mm':330, 'diameter_mm':14,
                                                'normal_diameter_mm':10, 'wall_mm':1.5, 'rise_mm':8,
                                                'brake_hole_diameter_mm':6,
                                                'brake_nut_recess':{'diameter_mm':8,'depth_mm':1.2,'side':'positive'}}}
            changed=(await call('project_rear_triangle',{'document':mounted,'configuration':config}))['document']
            config = copy.deepcopy(changed['frame']['geometry']['rear_triangle'])
            before=await call('assembly_solve',{'document':changed})
            assert before['geometry']['rear_triangle']['bridges']['seat_bridge']['brake_hole']['axle_to_face_xz_mm'] == pytest.approx(330)
            assert before['geometry']['rear_triangle']['bridges']['seat_bridge']['normal_diameter_mm'] == 10
            locked=(await call('project_geometry',{'document':changed,'constraints':{'frame_locked':True}}))['document']
            config['dropouts']['slider_position_mm']=3
            moved=(await call('project_geometry',{'document':locked,'changes':{'rear_triangle':config}}))['document']
            after=await call('assembly_solve',{'document':moved})
            assert after['geometry']['points']['rear_axle'][0]==pytest.approx(before['geometry']['points']['rear_axle'][0]-3)
            rear=after['geometry']['rear_triangle']
            assert rear['dropouts']['reference_spacing_mm']==135
            assert rear['dropouts']['old_mm']==142
            assert rear['dropouts']['interface_check']['hub_seat_fit']=='unknown'
            revolutions = [row for row in rear['clearance']['rows'] if row['target_kind']=='crank_sweep']
            assert len(revolutions) == 4
            outer = [row for row in rear['clearance']['rows'] if row['target_kind']=='sprocket_outer_envelope']
            assert {(row['stay_id'],row['target_id']) for row in outer} == {
                ('chain_left','chainring_0_outer'),('chain_drive','chainring_0_outer'),
            }
            bolts = [row for row in rear['clearance']['rows'] if row['target_kind']=='chainring_bolt_sweep']
            assert {(row['stay_id'],row['target_id']) for row in bolts} == {
                ('chain_left','chainring_1_bolt_sweep'),('chain_drive','chainring_1_bolt_sweep'),
            }
            assert all(row['pose']=='full crank revolution' and row['lower_mm'] is not None
                       for row in revolutions)
            drawing=await call('assembly_draw',{'document':moved,'view':'top'})
            assert '135' in drawing['svg'] and '142' in drawing['svg']
            assert 'data-rear-part="seat_bridge"' in drawing['svg']
            assert 'data-rear-bridge-hole="true"' in drawing['svg']
            assert 'data-rear-bridge-nut-recess="true"' in drawing['svg']
            assert rear['bridges']['seat_bridge']['brake_hole']['nut_recess']['depth_mm'] == 1.2
            assert rear['bridges']['seat_bridge']['center_mm'] == pytest.approx(
                before['geometry']['rear_triangle']['bridges']['seat_bridge']['center_mm'])
            # Contract errors are structured and do not replace the caller's last good document.
            bad=copy.deepcopy(config);bad['dropouts']['slider_position_mm']=50
            rejected=await call('core_execute',{'request':{'contract_version':1,'request_id':'bad-rear',
                'operation':'project.geometry','payload':{'document':moved,'changes':{'rear_triangle':bad}}}})
            assert not rejected['ok'] and rejected['request_id']=='bad-rear' and rejected['errors'][0]['code']
            assert 'result' not in rejected
            recovered=await call('assembly_solve',{'document':moved})
            assert recovered==after
            assert not list(tmp_path.glob('frame-*'))  # Domain tools never start a CAD build implicitly.
