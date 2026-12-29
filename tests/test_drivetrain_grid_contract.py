"""Drivetrain list edits, as the app sends them, through MCP stdio and the core."""
import os
from pathlib import Path
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.solidcraft import decode_result


def ring(teeth, chainline=44, thickness=2, **extra):
    return {'teeth': teeth, 'chainline_mm': chainline, 'thickness_mm': thickness, **extra}


@pytest.mark.asyncio
async def test_legacy_rings_then_two_rings_and_eleven_speeds_over_mcp_stdio():
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)) as (r, w):
        async with ClientSession(r, w) as session:
            await session.initialize()

            async def edit(document, changes):
                over_mcp = decode_result(await session.call_tool(
                    'assembly_drivetrain', {'document': document, 'changes': changes}))
                core = native_runtime.run('assembly.drivetrain', {'document': document, 'changes': changes})
                assert over_mcp['document'] == core['document'], changes
                return over_mcp

            frame = decode_result(await session.call_tool('project_new', {'preset': 'road'}))['document']
            document = (await edit(frame, {'crank_phase_deg': 37, 'cadence_rpm': 100}))['document']

            # A 36T ring with its own chainline, thickness, bolt heads and diameter becomes 38T.
            bolts = {'count': 4, 'bolt_circle_mm': 64, 'head_diameter_mm': 10,
                     'inward_projection_mm': 3, 'phase_offset_deg': 0}
            legacy = [ring(36, 52, 3, outer_diameter_mm=160, bolt_heads=bolts), ring(24, 40, 3)]
            old = (await edit(document, {'chainrings': legacy, 'selected_chainring': 0}))['document']
            moved = (await edit(old, {'chainrings': [{**old['drivetrain']['chainrings'][0], 'teeth': 38},
                                                     old['drivetrain']['chainrings'][1]]}))['document']
            kept = moved['drivetrain']['chainrings']
            assert kept[0] == {**old['drivetrain']['chainrings'][0], 'teeth': 38}
            assert (kept[0]['chainline_mm'], kept[0]['thickness_mm'], kept[0]['outer_diameter_mm']) == (52, 3, 160)
            assert kept[0]['bolt_heads'] == bolts and kept[1] == old['drivetrain']['chainrings'][1]

            # An emptied bar, then 50T, 42T and an 11-speed cassette, each on the previous answer.
            document = (await edit(document, {'chainrings': [ring(50)], 'selected_chainring': 0}))['document']
            assert [r['teeth'] for r in document['drivetrain']['chainrings']] == [50]
            two = await edit(document, {'chainrings': [ring(50), ring(42, 39)]})
            cogs = [11, 13, 15, 17, 19, 21, 24, 28, 32, 36, 42]
            solved = await edit(two['document'], {'cassette': [ring(t, 60 - 4 * i, 1.8) for i, t in enumerate(cogs)],
                                                  'selected_cog': 0})
            drive = solved['document']['drivetrain']
            assert [r['teeth'] for r in drive['chainrings']] == [50, 42]
            assert [c['teeth'] for c in drive['cassette']] == cogs
            assert (drive['crank_phase_deg'], drive['cadence_rpm']) == (37, 100)
            ratios = {(c['chainring_index'], c['cog_index']): c['ratio']
                      for c in solved['drivetrain']['metrics']['combinations']}
            assert ratios[(0, 0)] == pytest.approx(50 / 11) and ratios[(1, 0)] == pytest.approx(42 / 11)
