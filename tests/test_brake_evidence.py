import json
import os
from pathlib import Path
import subprocess
import sys

import pytest

from bikecraft.brake_evidence import shorty_boss_spacing
from bikecraft.server import brake_boss_spacing_check


@pytest.mark.parametrize('spacing,uncertainty,evidence,status', [
    (None,None,None,'unknown'), (80,None,'measured','unknown'),
    (80,.5,None,'unknown'), (79,0,'measured','within'), (82,0,'measured','within'),
    (79.1,.1,'measured','within'), (80,.5,'measured','within'),
    (78,.5,'measured','outside'), (83,.5,'measured','outside'),
    (79,.1,'measured','unknown'), (82,.1,'measured','unknown'),
])
def test_interval_classification(spacing, uncertainty, evidence, status):
    result = shorty_boss_spacing(spacing, uncertainty, evidence)
    assert result['status'] == status
    assert result['published_range_mm'] == [79,82]
    assert result['source']['document'] == 'GEN.0000000007996'
    assert result['source']['revision'] == 'C' and result['source']['page'] == 137
    assert 'not verification' in result['scope']
    assert brake_boss_spacing_check(spacing, uncertainty, evidence) == result


@pytest.mark.parametrize('args', [(0,0,'x'), (-1,0,'x'), (float('nan'),0,'x'), (10**400,0,'x'), (True,0,'x'),
                                  (80,float('inf'),'x'), (None,1,'x'), (80,80,'x'),
                                  (80,0,''), (80,0,'x'*501)])
def test_rejects_invalid_measurements(args):
    with pytest.raises(ValueError): shorty_boss_spacing(*args)


def test_cli_matches_direct_check_without_modifying_project(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    command = [sys.executable, '-m', 'bikecraft.cli', 'brake-boss-check', '--spacing-mm', '80',
               '--uncertainty-mm', '.5', '--evidence', 'bench measurement']
    process = subprocess.run(command, env=env, capture_output=True, text=True, cwd=Path.cwd())
    assert process.returncode == 0, process.stderr
    assert json.loads(process.stdout) == shorty_boss_spacing(80, .5, 'bench measurement')
    missing = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'brake-boss-check'],
                             env=env, capture_output=True, text=True)
    assert json.loads(missing.stdout)['status'] == 'unknown'


@pytest.mark.parametrize('first,second,configuration,states,overall', [
    (None, None, None, ('unknown', 'unknown'), 'unknown'),
    (6, 6, 'other_mount', ('unknown', 'unknown'), 'unknown'),
    (5.1, 6.9, 'sram_rear_flat_mount_fd0', ('within', 'within'), 'within'),
    (5, 7, 'sram_rear_flat_mount_fd0', ('unknown', 'unknown'), 'unknown'),
    (4, 6, 'sram_rear_flat_mount_fd0', ('outside', 'within'), 'outside'),
    (6, 8, 'sram_rear_flat_mount_fd0', ('within', 'outside'), 'outside'),
    (4, None, 'sram_rear_flat_mount_fd0', ('outside', 'unknown'), 'outside'),
    (0, None, 'sram_rear_flat_mount_fd0', ('outside', 'unknown'), 'outside'),
    (None, -2, 'sram_rear_flat_mount_fd0', ('unknown', 'outside'), 'outside'),
])
def test_two_bolt_projection_scope(first, second, configuration, states, overall):
    from bikecraft.brake_evidence import BoltProjection, flat_mount_bolt_projection

    def measured(value):
        return BoltProjection(projection_mm=value, uncertainty_mm=.1, evidence='seated FD0 bolt') if value is not None else None

    result = flat_mount_bolt_projection(configuration, measured(first), measured(second))
    assert result['status'] == overall
    assert tuple(bolt['status'] for bolt in result['bolts'].values()) == states
    assert result['published_range_mm'] == [5, 7]
    assert result['source']['document'] == 'GEN.0000000005232'
    assert result['source']['revision'] == 'V' and result['source']['page'] == 3
    assert 'caliper-side mating face' in result['datum']
    if first == 0:
        assert result['bolts']['bolt_1']['measurement']['interval_mm'] == [-.1, .1]


@pytest.mark.parametrize('bolt', [
    {'projection_mm': True}, {'projection_mm': float('nan')}, {'projection_mm': -1001},
    {'uncertainty_mm': 1}, {'projection_mm': 0, 'uncertainty_mm': -1},
    {'projection_mm': 6, 'evidence': ' '}, {'projection_mm': 6, 'bogus': 1},
])
def test_projection_rejects_invalid_measurements(bolt):
    from bikecraft.brake_evidence import BoltProjection, flat_mount_bolt_projection

    with pytest.raises(ValueError):
        flat_mount_bolt_projection('sram_rear_flat_mount_fd0', BoltProjection.model_validate(bolt))


def test_projection_needs_evidence_and_includes_exact_bounds():
    from bikecraft.brake_evidence import BoltProjection, flat_mount_bolt_projection

    first = BoltProjection(projection_mm=5, uncertainty_mm=0, evidence='forward bolt')
    second = BoltProjection(projection_mm=7, uncertainty_mm=0, evidence='rearward bolt')
    selected = 'sram_rear_flat_mount_fd0'
    assert flat_mount_bolt_projection(selected, first, second)['status'] == 'within'
    second.evidence = None
    result = flat_mount_bolt_projection(selected, first, second)
    assert result['status'] == 'unknown'
    assert result['bolts']['bolt_2']['measurement']['interval_mm'] == [7, 7]


@pytest.mark.asyncio
@pytest.mark.parametrize('second_projection,expected', [(6.0, 'within'), (-1.0, 'outside')])
async def test_projection_cli_matches_real_mcp_stdio(second_projection, expected):
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    configuration = 'sram_rear_flat_mount_fd0'
    bolts = [{'projection_mm':value, 'uncertainty_mm':.2, 'evidence':f'bench bolt {index}'}
             for index, value in enumerate((6.0, second_projection), 1)]
    args = [sys.executable, '-m', 'bikecraft.cli', 'brake-bolt-projection-check',
            '--configuration', configuration, '--bolt-1', json.dumps(bolts[0]), '--bolt-2', json.dumps(bolts[1])]
    result = json.loads(subprocess.check_output(args, env=env, text=True))
    assert result['status'] == expected
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            tools = await session.list_tools()
            tool = next(tool for tool in tools.tools if tool.name == 'brake_bolt_projection_check')
            schema = tool.inputSchema
            assert {'configuration', 'bolt_1', 'bolt_2'} <= schema['properties'].keys()
            assert set(schema['$defs']['BoltProjection']['properties']) == {
                'projection_mm', 'uncertainty_mm', 'evidence'}
            response = await session.call_tool(tool.name, {
                'configuration': configuration, 'bolt_1': bolts[0], 'bolt_2': bolts[1],
            })
            assert decode_result(response) == result
