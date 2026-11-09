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


def test_paul_center_mount_uses_the_product_range_and_diagonal_datum():
    from bikecraft.brake_evidence import paul_racer_center_mount_reach
    from bikecraft.server import brake_paul_racer_reach_check

    result = paul_racer_center_mount_reach(70, .1, 'Diagonal to the top edge')
    assert result['status'] == 'within'
    assert result['published_range_mm'] == [57, 72]
    assert result['source']['revision'] is None
    assert result['source']['product'] == 'Racer Center Mount'
    assert 'top edge' in result['datum']
    assert brake_paul_racer_reach_check(70, .1, 'Diagonal to the top edge') == result
    assert paul_racer_center_mount_reach(72, .1, 'Diagonal')['status'] == 'unknown'
    assert paul_racer_center_mount_reach(73, .1, 'Diagonal')['status'] == 'outside'
    process = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'brake-paul-racer-reach-check',
                              '--reach-mm', '70', '--uncertainty-mm', '.1', '--evidence', 'Diagonal to the top edge'],
                             capture_output=True, text=True, check=True,
                             env={**os.environ, 'PYTHONPATH': str(Path('src').resolve())})
    assert json.loads(process.stdout) == result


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


@pytest.mark.parametrize('configuration,depth,uncertainty,evidence,second_depth,states,overall', [
    ('sram_rear_post_mount', 12, 0, 'measured', 13, ('within', 'within'), 'within'),
    ('sram_rear_post_mount', 12.1, .1, 'measured', 13, ('within', 'within'), 'within'),
    ('sram_rear_post_mount', 11.9, .1, 'measured', 13, ('unknown', 'within'), 'unknown'),
    ('sram_rear_post_mount', 11.8, .1, 'measured', None, ('outside', 'unknown'), 'outside'),
    ('sram_rear_post_mount', 13, .1, 'measured', 10, ('within', 'outside'), 'outside'),
    ('sram_rear_post_mount', 0, 0, 'unthreaded', None, ('outside', 'unknown'), 'outside'),
    ('sram_rear_post_mount', 13, None, 'measured', 13, ('unknown', 'within'), 'unknown'),
    ('sram_rear_post_mount', 13, 0, None, 13, ('unknown', 'within'), 'unknown'),
    ('sram_rear_post_mount', 14, 0, 'measured', None, ('within', 'unknown'), 'unknown'),
    ('sram_rear_flat_mount_fd0', 10, 0, 'measured', 13, ('unknown', 'unknown'), 'unknown'),
    (None, 14, 0, 'measured', 13, ('unknown', 'unknown'), 'unknown'),
    ('sram_front_post_mount', 12, 0, 'measured', 12, ('within', 'within'), 'within'),
    ('sram_front_post_mount', None, None, None, None, ('unknown', 'unknown'), 'unknown'),
    ('sram_front_post_mount', 12, .1, 'measured', 12, ('unknown', 'within'), 'unknown'),
    ('sram_front_post_mount', 11.8, .1, 'measured', None, ('outside', 'unknown'), 'outside'),
    ('sram_front_flat_mount_bracket', 12, 0, 'measured', 12, ('unknown', 'unknown'), 'unknown'),
])
def test_post_mount_complete_thread_depth(configuration, depth, uncertainty, evidence, second_depth, states, overall):
    from bikecraft.brake_evidence import CompleteThreadDepth, post_mount_complete_thread_depth

    first = CompleteThreadDepth(depth_mm=depth, uncertainty_mm=uncertainty, evidence=evidence)
    second = CompleteThreadDepth(depth_mm=second_depth, uncertainty_mm=0, evidence='second boss') if second_depth is not None else None
    result = post_mount_complete_thread_depth(configuration, first, second)
    assert result['applicable'] is (configuration in ('sram_rear_post_mount', 'sram_front_post_mount'))
    assert result['status'] == overall
    assert tuple(boss['status'] for boss in result['bosses'].values()) == states
    assert result['published_minimum_mm'] == 12
    assert result['published_thread_designation'] == 'M6×1–6H'
    if configuration == 'sram_front_post_mount':
        assert result['check'] == 'sram_front_post_mount_complete_thread_depth'
        assert result['source']['document'] == 'GEN.0000000007844'
        assert result['source']['revision'] == 'J' and result['source']['page'] == 89
        assert 'front fork boss' in result['datum']
    else:
        assert result['source']['document'] == 'GEN.0000000007996'
        assert result['source']['revision'] == 'C' and result['source']['page'] == 130


@pytest.mark.parametrize('boss', [
    {'depth_mm': True}, {'depth_mm': float('nan')}, {'depth_mm': -1}, {'depth_mm': 1001},
    {'uncertainty_mm': 1}, {'depth_mm': 12, 'uncertainty_mm': -1}, {'depth_mm': 1, 'uncertainty_mm': 2},
    {'depth_mm': 12, 'evidence': ' '}, {'drill_depth_mm': 12},
])
def test_post_mount_rejects_invalid_measurements(boss):
    from bikecraft.brake_evidence import CompleteThreadDepth, post_mount_complete_thread_depth

    with pytest.raises(ValueError):
        post_mount_complete_thread_depth('sram_rear_post_mount', CompleteThreadDepth.model_validate(boss))


@pytest.mark.asyncio
@pytest.mark.parametrize('configuration', ['sram_rear_post_mount', 'sram_front_post_mount', 'sram_front_flat_mount_bracket'])
async def test_post_mount_cli_matches_real_mcp_stdio(configuration):
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    bosses = [{'depth_mm': value, 'uncertainty_mm': .2, 'evidence': f'bench hole {index}'}
              for index, value in enumerate((12.2, 11.5), 1)]
    args = [sys.executable, '-m', 'bikecraft.cli', 'brake-post-mount-thread-check',
            '--configuration', configuration, '--boss-1', json.dumps(bosses[0]), '--boss-2', json.dumps(bosses[1])]
    result = json.loads(subprocess.check_output(args, env=env, text=True))
    applicable = configuration != 'sram_front_flat_mount_bracket'
    assert result['status'] == ('outside' if applicable else 'unknown')
    assert result['bosses']['boss_1']['status'] == ('within' if applicable else 'unknown')
    assert result['bosses']['boss_1']['measurement']['interval_mm'] == [12, 12.4]
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            tools = await session.list_tools()
            tool = next(tool for tool in tools.tools if tool.name == 'brake_post_mount_thread_check')
            assert {'configuration', 'boss_1', 'boss_2'} <= tool.inputSchema['properties'].keys()
            assert set(tool.inputSchema['$defs']['CompleteThreadDepth']['properties']) == {
                'depth_mm', 'uncertainty_mm', 'evidence'}
            response = await session.call_tool(tool.name, {
                'configuration': configuration, 'boss_1': bosses[0], 'boss_2': bosses[1],
            })
            assert decode_result(response) == result


@pytest.mark.parametrize('configuration,spacing,upper,lower,statuses', [
    ('sram_is_fork_mount', (51, .10), (6.2, .15), (6.35, 0), ('within', 'within', 'within', 'within')),
    ('sram_is_fork_mount', (50.90, 0), (6.05, 0), (6.35, 0), ('within', 'within', 'within', 'within')),
    ('sram_is_fork_mount', (51.10, 0), (6.3, .06), (6.2, .1), ('within', 'unknown', 'within', 'unknown')),
    ('sram_is_fork_mount', (51.12, .01), None, (6.2, .1), ('outside', 'unknown', 'within', 'outside')),
    ('sram_is_fork_mount', None, (6.01, .03), (6.2, .1), ('unknown', 'outside', 'within', 'outside')),
    ('sram_is_fork_mount', (51, .01), (6.2, .1), (6.40, .04), ('within', 'within', 'outside', 'outside')),
    ('sram_is_fork_mount', (51, None), (6.2, .1), None, ('unknown', 'within', 'unknown', 'unknown')),
    ('rear_is', (51, .10), (6.2, .15), (6.35, 0), ('unknown', 'unknown', 'unknown', 'unknown')),
    (None, (51, .10), (6.2, .15), (6.35, 0), ('unknown', 'unknown', 'unknown', 'unknown')),
])
def test_is_fork_hole_dimensions(configuration, spacing, upper, lower, statuses):
    from bikecraft.brake_evidence import ForkMountDimension, is_fork_hole_dimensions

    def declared(values):
        if values is None:
            return None
        return ForkMountDimension(value_mm=values[0], uncertainty_mm=values[1], evidence='bench gauge')

    result = is_fork_hole_dimensions(configuration, declared(spacing), declared(upper), declared(lower))
    assert result['applicable'] is (configuration == 'sram_is_fork_mount')
    assert (*[row['status'] for row in result['dimensions'].values()], result['status']) == statuses
    assert result['source']['document'] == 'GEN.0000000007996'
    assert result['source']['revision'] == 'C' and result['source']['page'] == 129
    assert result['dimensions']['spacing']['published_range_mm'] == [50.90, 51.10]
    for bore in ('upper_bore', 'lower_bore'):
        assert result['dimensions'][bore]['published_range_mm'] == [6.05, 6.35]


@pytest.mark.parametrize('measurement', [
    {'value_mm': True}, {'value_mm': -1}, {'value_mm': 0}, {'value_mm': float('inf')},
    {'value_mm': 6.2, 'uncertainty_mm': 7}, {'value_mm': 6.2, 'evidence': ' '},
    {'uncertainty_mm': 0}, {'diameter_mm': 6.2},
])
def test_is_fork_rejects_invalid_measurements(measurement):
    from bikecraft.brake_evidence import ForkMountDimension, is_fork_hole_dimensions

    with pytest.raises(ValueError):
        is_fork_hole_dimensions('sram_is_fork_mount', lower_bore=ForkMountDimension.model_validate(measurement))


@pytest.mark.asyncio
async def test_is_fork_cli_matches_real_mcp_stdio():
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    configuration = 'sram_is_fork_mount'
    dimensions = {
        'spacing': {'value_mm': 51, 'uncertainty_mm': .10, 'evidence': 'bench centre spacing'},
        'upper_bore': {'value_mm': 6.2, 'uncertainty_mm': .15, 'evidence': 'upper bore gauge'},
        'lower_bore': {'value_mm': 6.36, 'uncertainty_mm': 0, 'evidence': 'lower bore gauge'},
    }
    args = [sys.executable, '-m', 'bikecraft.cli', 'brake-is-fork-hole-check', '--configuration', configuration]
    for name, measurement in dimensions.items():
        args.extend(['--' + name.replace('_', '-'), json.dumps(measurement)])
    result = json.loads(subprocess.check_output(args, env=env, text=True))
    assert result['status'] == 'outside'
    assert result['dimensions']['spacing']['measurement']['interval_mm'] == [50.90, 51.10]
    assert result['dimensions']['upper_bore']['status'] == 'within'
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            tool = next(t for t in (await session.list_tools()).tools if t.name == 'brake_is_fork_hole_check')
            assert {'configuration', *dimensions} <= tool.inputSchema['properties'].keys()
            response = await session.call_tool(tool.name, {'configuration': configuration, **dimensions})
            assert not response.isError
            assert decode_result(response) == result


@pytest.mark.parametrize('hub,nominal', [
    ('10x135_qr', 5.7), ('12x142', 9.2), ('12x148_boost', 9.2), ('12x157_super_boost', 9.2),
])
def test_sram_rear_post_mount_lateral_nominal_rows(hub, nominal):
    from bikecraft.brake_evidence import post_mount_lateral_datum

    result = post_mount_lateral_datum('sram_rear_post_mount', hub, nominal, 0, 'bench datum X')
    assert result['applicable']
    assert result['published_nominal_mm'] == nominal
    assert result['published_linear_tolerance_mm'] is None
    assert result['measurement']['interval_mm'] == [nominal, nominal]
    assert result['deviation_from_nominal_mm'] == 0
    assert result['status'] == 'nominal_in_interval'
    assert {k: result['source'][k] for k in ('revision', 'page', 'dimension', 'section')} == {
        'revision': 'C', 'page': 130, 'dimension': 'X', 'section': 'Y-Y'}


@pytest.mark.parametrize('configuration,hub,offset,uncertainty,evidence,deviation,status', [
    ('sram_rear_post_mount', '12x142', 9.1, .1, 'bench', -.1, 'nominal_in_interval'),
    ('sram_rear_post_mount', '12x142', 9.3, .1, 'bench', .1, 'nominal_in_interval'),
    ('sram_rear_post_mount', '12x142', 9.31, .1, 'bench', .11, 'nominal_outside_interval'),
    ('sram_rear_post_mount', '12x142', -9.2, 0, 'opposite side', -18.4, 'nominal_outside_interval'),
    ('sram_rear_post_mount', '12x142', 9.2, 0, None, None, 'unknown'),
    ('sram_rear_post_mount', '12x142', 9.2, None, 'bench', None, 'unknown'),
    ('sram_rear_post_mount', '12x135', 5.7, 0, 'bench', None, 'unknown'),
    ('sram_front_post_mount', '12x142', 9.2, 0, 'bench', None, 'unknown'),
])
def test_rear_post_mount_lateral_nominal_is_not_tolerance(configuration, hub, offset, uncertainty, evidence, deviation, status):
    from bikecraft.brake_evidence import post_mount_lateral_datum

    result = post_mount_lateral_datum(configuration, hub, offset, uncertainty, evidence)
    assert result['status'] == status
    assert result['deviation_from_nominal_mm'] == deviation
    assert result['published_linear_tolerance_mm'] is None


@pytest.mark.parametrize('offset,uncertainty', [(True, 0), (float('inf'), 0), (0, -1), (None, 1)])
def test_rear_post_mount_lateral_rejects_invalid_measurements(offset, uncertainty):
    from bikecraft.brake_evidence import post_mount_lateral_datum

    with pytest.raises(ValueError):
        post_mount_lateral_datum('sram_rear_post_mount', '12x142', offset, uncertainty, 'bench')


@pytest.mark.asyncio
async def test_post_mount_lateral_cli_matches_real_mcp_stdio():
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    payload = {'configuration': 'sram_rear_post_mount', 'hub_standard': '12x148_boost',
               'offset_mm': 9.4, 'uncertainty_mm': .05, 'evidence': 'bench datum X'}
    args = [sys.executable, '-m', 'bikecraft.cli', 'brake-post-mount-lateral-check']
    for field, value in payload.items():
        args.extend(['--' + field.replace('_', '-'), str(value)])
    result = json.loads(subprocess.check_output(args, env=env, text=True))
    assert result['measurement']['interval_mm'] == [9.35, 9.45]
    assert result['deviation_from_nominal_mm'] == .2
    assert result['status'] == 'nominal_outside_interval'
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            tool = next(t for t in (await session.list_tools()).tools if t.name == 'brake_post_mount_lateral_check')
            assert payload.keys() <= tool.inputSchema['properties'].keys()
            response = await session.call_tool(tool.name, payload)
            assert not response.isError
            assert decode_result(response) == result


@pytest.mark.parametrize('hub,offset,uncertainty,bounds,status', [
    ('10x135_qr', 15.5, .2, [15.3, 15.7], 'within'),
    ('12x135_thru_axle', 15.3, 0, [15.3, 15.7], 'within'),
    ('10x135_thru_bolt', 15.7, 0, [15.3, 15.7], 'within'),
    ('12x142', 19, .2, [18.8, 19.2], 'within'),
    ('12x142', 19.15, .1, [18.8, 19.2], 'unknown'),
    ('12x142', 19.31, .1, [18.8, 19.2], 'outside'),
    ('12x142', -19, 0, [18.8, 19.2], 'outside'),
    ('12x148_boost', 19, .2, None, 'unknown'),
])
def test_zipp_rear_rotor_seat_uses_exact_drawing_rows(hub, offset, uncertainty, bounds, status):
    from bikecraft.brake_evidence import zipp_rear_rotor_seat

    result = zipp_rear_rotor_seat('zipp_rear_iso_6_bolt', hub, offset, uncertainty, 'bench dimension D')
    assert result['status'] == status
    assert result['published_range_mm'] == bounds
    assert result['applicable'] is (bounds is not None)
    assert {k: result['source'][k] for k in ('document', 'revision', 'page', 'dimension')} == {
        'document': 'GEN.0000000007844', 'revision': 'J', 'page': 121, 'dimension': 'D'}


def test_zipp_rear_rotor_seat_requires_selection_and_evidence():
    from bikecraft.brake_evidence import zipp_rear_rotor_seat

    assert zipp_rear_rotor_seat('center_lock', '12x142', 19, 0, 'bench')['status'] == 'unknown'
    assert zipp_rear_rotor_seat('zipp_rear_iso_6_bolt', '12x142', 19, 0)['status'] == 'unknown'
    with pytest.raises(ValueError):
        zipp_rear_rotor_seat('zipp_rear_iso_6_bolt', '12x142', 19, -1, 'bench')


@pytest.mark.asyncio
async def test_zipp_rear_rotor_seat_cli_matches_real_mcp_stdio():
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    payload = {'configuration': 'zipp_rear_iso_6_bolt', 'hub_standard': '12x142',
               'offset_mm': 19.1, 'uncertainty_mm': .1, 'evidence': 'bench datum D'}
    args = [sys.executable, '-m', 'bikecraft.cli', 'brake-zipp-rotor-seat-check']
    for field, value in payload.items():
        args.extend(['--' + field.replace('_', '-'), str(value)])
    result = json.loads(subprocess.check_output(args, env=env, text=True))
    assert result['measurement']['interval_mm'] == [19, 19.2]
    assert result['status'] == 'within'
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            tool = next(t for t in (await session.list_tools()).tools if t.name == 'brake_zipp_rotor_seat_check')
            assert payload.keys() <= tool.inputSchema['properties'].keys()
            response = await session.call_tool(tool.name, payload)
            assert not response.isError
            assert decode_result(response) == result


@pytest.mark.parametrize('config,upper,lower,status', [
    ('sram_is_fork_mount', (3.7, 0), (5.3, 0), 'within'),
    ('sram_is_fork_mount', (3.8, .1), (5.2, .1), 'within'),
    ('sram_is_fork_mount', (3.6, 0), None, 'outside'),
    ('sram_is_fork_mount', (4, 0), (5.4, 0), 'outside'),
    ('sram_is_fork_mount', (3.7, .1), (4, 0), 'unknown'),
    ('sram_is_fork_mount', (4, 0), (5.3, .1), 'unknown'),
    ('sram_is_fork_mount', (4, None), (4, 0), 'unknown'),
    ('rear_is', (4, 0), (4, 0), 'unknown'),
    (None, (4, 0), (4, 0), 'unknown'),
])
def test_is_fork_lug_thickness_limits(config, upper, lower, status):
    from bikecraft.brake_evidence import ForkMountDimension, is_fork_lug_thickness

    def measurement(values):
        return ForkMountDimension(value_mm=values[0], uncertainty_mm=values[1], evidence='bench gauge') if values else None

    result = is_fork_lug_thickness(config, measurement(upper), measurement(lower))
    assert result['status'] == status
    assert result['published_nominal_mm'] == 4
    assert result['published_tolerance_mm'] == {'minus': .3, 'plus': 1.3}
    assert result['published_range_mm'] == [3.7, 5.3]
    assert result['source']['revision'] == 'C' and result['source']['page'] == 129


@pytest.mark.asyncio
async def test_is_fork_thickness_cli_matches_real_mcp_stdio():
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    measurements = {
        'upper_lug': {'value_mm': 3.8, 'uncertainty_mm': .1, 'evidence': 'upper caliper'},
        'lower_lug': {'value_mm': 5.4, 'uncertainty_mm': 0, 'evidence': 'lower caliper'},
    }
    args = [sys.executable, '-m', 'bikecraft.cli', 'brake-is-fork-thickness-check',
            '--configuration', 'sram_is_fork_mount']
    for name, value in measurements.items():
        args.extend(['--' + name.replace('_', '-'), json.dumps(value)])
    result = json.loads(subprocess.check_output(args, env=env, text=True))
    assert result['lugs']['upper_lug']['measurement']['interval_mm'] == [3.7, 3.9]
    assert result['lugs']['upper_lug']['status'] == 'within'
    assert result['lugs']['lower_lug']['status'] == result['status'] == 'outside'
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            tool = next(t for t in (await session.list_tools()).tools if t.name == 'brake_is_fork_thickness_check')
            assert {'configuration', *measurements} <= tool.inputSchema['properties'].keys()
            response = await session.call_tool(tool.name, {'configuration': 'sram_is_fork_mount', **measurements})
            assert not response.isError
            assert decode_result(response) == result


def test_is_fork_lug_missing_evidence_and_invalid_values():
    from bikecraft.brake_evidence import ForkMountDimension, is_fork_lug_thickness

    no_evidence = ForkMountDimension(value_mm=4, uncertainty_mm=0)
    valid = ForkMountDimension(value_mm=4, uncertainty_mm=0, evidence='bench')
    result = is_fork_lug_thickness('sram_is_fork_mount', no_evidence, valid)
    assert result['status'] == result['lugs']['upper_lug']['status'] == 'unknown'
    for value in ({'value_mm': True}, {'value_mm': -1}, {'value_mm': float('nan')},
                  {'value_mm': 4, 'uncertainty_mm': 5}, {'value_mm': 4, 'evidence': ' '}):
        with pytest.raises(ValueError):
            is_fork_lug_thickness('sram_is_fork_mount', ForkMountDimension.model_validate(value), valid)
