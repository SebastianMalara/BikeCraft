"""Studio, CLI and MCP share one read-only project review."""
import json
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.solidcraft import decode_result


@pytest.mark.asyncio
async def test_project_review_reports_the_same_findings_in_all_channels(tmp_path):
    fixture = Path(__file__).parent/'fixtures/core_contract/v1/assembly_flat.json'
    project = json.loads(fixture.read_bytes())
    project['accessories'] = [{'id':'cage', 'count':1, 'equipment':'cage'},
                              {'id':'bare', 'count':1, 'equipment':'bosses', 'distance_mm':240}]
    project['fenders'] = {'rear':{'fixed_inner_radius_mm':320}}
    project['rack'] = {'deck_height_mm':315}
    file = tmp_path/'project.json'
    file.write_text(json.dumps(project))
    before = file.read_bytes()
    expected = {
        'scope':'nominal_study_model',
        'findings':[
            {'kind':'fork_axle_diameter_missing'},
            {'kind':'fender_tire_overlap', 'subject':'rear', 'crown_clearance_mm':-33.0, 'cause':'gap'},
            {'kind':'rack_overlap'},
            {'kind':'cage_boss_count', 'subject':'cage'},
        ],
    }
    for view in ('side', 'top'):
        assert native_runtime.preview(project, view)['project_review'] == expected
    cli = subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'project-review', str(file)])
    assert json.loads(cli) == expected
    server = StdioServerParameters(command=sys.executable, args=['-m','bikecraft.server'], env=os.environ.copy())
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            answer = await session.call_tool('project_review', {'document':project})
            assert not answer.isError
            assert decode_result(answer) == expected
    assert file.read_bytes() == before

    project['front_end']['fork_axle_diameter_mm'] = project['wheels']['front']['axle_diameter_mm']
    project['accessories'][0]['count'] = 2
    del project['fenders'], project['rack']
    assert native_runtime.preview(project)['project_review'] == {
        'scope':'nominal_study_model', 'findings':[],
    }


@pytest.mark.asyncio
async def test_rear_tire_review_matches_report_for_stays_and_bridge(tmp_path):
    fixture = Path(__file__).parent/'fixtures/rear_clearance_assumed_29.json'
    project = json.loads(fixture.read_bytes())
    project['frame']['geometry']['rear_triangle']['bridges'] = {
        'chain_bridge': {'from_dropout_mm':355, 'diameter_mm':12, 'wall_mm':1},
    }
    path = tmp_path/'clearance.json'
    path.write_text(json.dumps(project))
    original = path.read_bytes()
    preview = native_runtime.preview(project)
    expected_subjects = ['chain_left', 'chain_drive', 'seat_left', 'seat_drive', 'chain_bridge']
    rows = preview['rear_triangle']['clearance']['rows']
    assert [row['stay_id'] for row in rows if row['target_kind'] == 'tire' and row['upper_mm'] < 0] == expected_subjects
    expected = preview['project_review']
    assert [f['subject'] for f in expected['findings'] if f['kind'] == 'rear_member_tire_overlap'] == expected_subjects
    cli = subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'project-review', str(path)])
    assert json.loads(cli) == expected
    server = StdioServerParameters(command=sys.executable, args=['-m','bikecraft.server'], env=os.environ.copy())
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            answer = await session.call_tool('project_review', {'document':project})
            assert not answer.isError
            assert decode_result(answer) == expected
    assert path.read_bytes() == original

    project['wheels']['rear']['tire_width_mm'] = 30
    project['frame']['geometry']['rear_triangle']['bridges']['chain_bridge']['from_dropout_mm'] = 360
    cleared = native_runtime.preview(project)
    assert all(row['status'] == 'clear' for row in cleared['rear_triangle']['clearance']['rows']
               if row['target_kind'] == 'tire')
    assert all(f['kind'] != 'rear_member_tire_overlap' for f in cleared['project_review']['findings'])


@pytest.mark.asyncio
async def test_cargo_review_reports_study_overlaps_once_per_part(tmp_path):
    frame = native_runtime.run('project.new', {'preset':'road'})['document']
    rack = native_runtime.run('assembly.rack', {
        'document':frame, 'changes':{'deck_pitch_deg':0, 'deck_height_mm':342},
    })['document']
    rack = native_runtime.run('assembly.fenders', {'document':rack, 'changes':{'rear':{}}})['document']
    changes = {
        'frame_bag':{'offset_z_mm':-24},
        'rack_load':{},
        'pannier_left':{},
        'pannier_right':{'drop_mm':-35, 'rail_gap_mm':-30},
    }
    project = native_runtime.run('assembly.cargo', {'document':rack, 'changes':changes})['document']
    preview = native_runtime.preview(project)
    assert preview['cargo']['frame_bag']['clearance']['down_tube']['status'] == 'overlap'
    assert preview['cargo']['rack_load']['clearance']['rear_fender']['status'] == 'overlap'
    right = preview['cargo']['pannier_right']['clearance']
    assert right['rack_load']['status'] == 'overlap'
    assert right['rear_fender']['status'] == 'indeterminate'
    expected = {
        'scope':'nominal_study_model',
        'findings':[
            {'kind':'rack_overlap'},
            {'kind':'cargo_overlap', 'subject':'frame_bag'},
            {'kind':'cargo_overlap', 'subject':'rack_load'},
            {'kind':'cargo_overlap', 'subject':'pannier_right'},
        ],
    }
    assert preview['project_review'] == expected
    assert native_runtime.preview(project, 'top')['project_review'] == expected
    source = tmp_path/'cargo.json'
    source.write_text(json.dumps(project))
    original = source.read_bytes()
    cli = subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'project-review', str(source)])
    assert json.loads(cli) == expected
    server = StdioServerParameters(command=sys.executable, args=['-m','bikecraft.server'], env=os.environ.copy())
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            answer = await session.call_tool('project_review', {'document':project})
            assert not answer.isError
            assert decode_result(answer) == expected
    assert source.read_bytes() == original

    corrected = native_runtime.run('assembly.cargo', {'document':project, 'changes':{
        'frame_bag':{'offset_z_mm':0},
        'rack_load':None,
        'pannier_right':{'drop_mm':25, 'rail_gap_mm':12},
    }})['document']
    assert native_runtime.preview(corrected)['project_review']['findings'] == [{'kind':'rack_overlap'}]


def test_fender_overlap_reports_signed_clearance_and_the_control_to_change():
    fixture = Path(__file__).parent/'fixtures/core_contract/v1/assembly_flat.json'
    project = json.loads(fixture.read_bytes())

    def fender_findings(fenders):
        review = native_runtime.preview({**project, 'fenders':fenders}, 'side')['project_review']
        return [item for item in review['findings'] if item['kind'] == 'fender_tire_overlap']

    # A deliberately negative gap: the crown sits 5 mm inside the tyre.
    assert fender_findings({'front':{'gap_mm':-5}}) == [
        {'kind':'fender_tire_overlap', 'subject':'front', 'crown_clearance_mm':-5.0, 'cause':'gap'}]
    # Narrow, deep sides cut into the tyre while the crown clears it.
    assert fender_findings({'front':{'gap_mm':2, 'inner_width_mm':20, 'lip_depth_mm':30}}) == [
        {'kind':'fender_tire_overlap', 'subject':'front', 'crown_clearance_mm':2.0, 'cause':'profile'}]
    # Clearing the gap removes the check.
    assert fender_findings({'front':{'gap_mm':10}}) == []
