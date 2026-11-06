"""Exercise installed saddle controls through the CLI and the public MCP session."""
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


def env_for_checkout():
    return {**os.environ, 'PYTHONPATH':str(Path('src').resolve())}


def test_cli_saddle_height_preserves_source(tmp_path):
    source = tmp_path/'original frame.json'
    source.write_text(create_project('gravel').model_dump_json())
    before = source.read_bytes()
    target = {'mode':'height','height_mm':740}
    result = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'seating', str(source),
                             '--changes', json.dumps({'position_control':target})],
                            env=env_for_checkout(), check=True, capture_output=True, text=True, timeout=30)
    document = json.loads(result.stdout)
    assert document['seating']['position_control'] == target
    edited = tmp_path/'edited assembly.json'
    edited.write_text(result.stdout)
    solved = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'assembly-solve', str(edited)],
                            env=env_for_checkout(), check=True, capture_output=True, text=True, timeout=30)
    assert json.loads(solved.stdout)['seating']['metrics']['saddle_height_mm'] == pytest.approx(740, abs=1e-6)
    assert source.read_bytes() == before


@pytest.mark.asyncio
async def test_mcp_saddle_targets_and_locked_rollback(tmp_path):
    env = {**env_for_checkout(), 'BIKECRAFT_OUTPUT_DIR':str(tmp_path)}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (r,w):
        async with ClientSession(r,w) as session:
            await session.initialize()
            tools = {t.name:t for t in (await session.list_tools()).tools}
            assert 'position_control' in tools['assembly_seating'].description
            assert 'seating_changes' in tools['project_geometry'].inputSchema['properties']

            async def call(name, args):
                response = await session.call_tool(name,args)
                assert not response.isError, response
                return decode_result(response)

            frame = (await call('project_new', {'preset':'gravel'}))['document']
            height = {'mode':'height','height_mm':740}
            installed = await call('assembly_seating', {'document':frame,'changes':{
                'post_kind':'dropper','dropper_travel_mm':120,'position_control':height}})
            compressed = await call('assembly_seating', {'document':installed['document'],'changes':{'dropper_compression_mm':80}})
            assert compressed['document']['seating']['exposed_length_mm'] == installed['document']['seating']['exposed_length_mm']
            assert compressed['seating']['metrics']['saddle_height_mm'] < 740
            assert math.hypot(*compressed['seating']['datums']['extended_saddle_reference'][::2]) == pytest.approx(740,abs=1e-6)

            x, _, z = compressed['seating']['datums']['extended_saddle_reference']
            xy = {'mode':'saddle_xy','x_mm':x-9,'z_mm':z+3}
            # Joint frame/seat edit through the typed convenience tool.
            moved = await call('project_geometry', {'document':compressed['document'],
                'changes':{'seat_bend_offset':16},'seating_changes':{'position_control':xy}})
            reopened = json.loads(json.dumps(moved['document']))
            seating = (await call('assembly_solve', {'document':reopened}))['seating']
            assert seating['datums']['extended_saddle_reference'] == pytest.approx([xy['x_mm'],0,xy['z_mm']],abs=1e-6)
            cx, _, cz = seating['datums']['extended_clamp']
            clamp = {'mode':'clamp_xy','x_mm':cx,'z_mm':cz}
            clamped = await call('assembly_seating', {'document':reopened,'changes':{'position_control':clamp}})
            assert clamped['document']['frame']['geometry'] == reopened['frame']['geometry']
            adjusted = await call('assembly_seating', {'document':clamped['document'],'changes':{'saddle_fore_aft_mm':8}})
            assert adjusted['seating']['datums']['extended_clamp'] == pytest.approx([cx,0,cz],abs=1e-6)
            locked = await call('project_geometry', {'document':adjusted['document'],'constraints':{'locked_fields':['seat_angle']}})
            rejected = await session.call_tool('assembly_seating', {'document':locked['document'],'changes':{
                'position_control':{**clamp,'x_mm':cx-12}}})
            assert rejected.isError
            unchanged = (await call('assembly_solve', {'document':locked['document']}))['seating']
            assert unchanged['datums']['extended_clamp'] == pytest.approx([cx,0,cz],abs=1e-6)
            manual = await call('assembly_seating', {'document':locked['document'],'changes':{'position_control':None}})
            assert 'position_control' not in manual['document']['seating']
            assert manual['seating']['datums']['extended_clamp'] == pytest.approx([cx,0,cz],abs=1e-6)
