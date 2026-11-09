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
            {'kind':'fender_tire_overlap', 'subject':'rear'},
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
