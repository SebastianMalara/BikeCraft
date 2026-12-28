"""Numerical and postprocessor witnesses for the X/A simulation program."""
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.solidcraft import decode_result

ROAD = Path('tests/fixtures/core_contract/v1/road.json')
PROFILE = Path('apps/bikecraft-egui/app/assets/cnc/miter-cnc-example.json')


def load(path):
    return json.loads(path.read_text())


def report(machine, joint='top_head'):
    return native_runtime.run('frame.miter_cnc', {
        'document':load(ROAD), 'joint':joint, 'machine':machine,
    })


def test_developed_profile_and_machine_mapping():
    machine = {**load(PROFILE), 'x_origin_mm':50, 'a_seam_deg':12, 'x_direction':-1,
               'a_direction':-1, 'tool_diameter_mm':0, 'leave_stock_mm':0}
    result = report(machine)
    miter = native_runtime.run('frame.miter', {'document':load(ROAD), 'joint':'top_head'})
    assert result['scope'] == 'simulation_only'
    assert result['wrap_mm'] == pytest.approx(math.pi * miter['source']['diameter_mm'])
    for sample, point in zip(miter['samples'], result['points'], strict=True):
        expected = max(sample['outer']['axial_mm'], sample['inner']['axial_mm'])
        assert point['cut_axial_mm'] == pytest.approx(expected, abs=1e-8)
        assert point['x_mm'] == pytest.approx(50 - expected, abs=1e-6)
        assert point['a_deg'] == pytest.approx(12 - 360 * sample['wrap_mm'] / result['wrap_mm'], abs=1e-6)
    assert result['points'][0]['x_mm'] == result['points'][-1]['x_mm']
    assert result['points'][-1]['a_deg'] - result['points'][0]['a_deg'] == -360


def test_gcode_postprocessor_and_compensation():
    machine = load(PROFILE)
    result = report(machine, 'down_bb')
    lines = [line for line in result['gcode'].splitlines() if not line.startswith('(')]
    assert lines[0] == 'G21 G90 G54 G40 G49 G80 G61 G94'
    assert lines[1] == 'M0' and lines[3] == 'G93' and lines[-2:] == ['G94','M2']
    rapid = re.fullmatch(r'G0 X(-?\d+\.\d+) A(-?\d+\.\d+)', lines[2])
    assert rapid
    last_x, last_a = map(float, rapid.groups())
    radius = machine['tool_diameter_mm'] / 2
    total = 0
    for line, point in zip(lines[4:-2], result['points'][1:], strict=True):
        move = re.fullmatch(r'G1 X(-?\d+\.\d+) A(-?\d+\.\d+) F(\d+\.\d+)', line)
        assert move
        x, a, feed = map(float, move.groups())
        assert (x, a) == (point['x_mm'], point['a_deg'])
        assert machine['x_range_mm'][0] <= x <= machine['x_range_mm'][1]
        assert machine['a_range_deg'][0] <= a <= machine['a_range_deg'][1]
        dx, da = abs(x - last_x), abs(a - last_a)
        assert dx * feed <= machine['x_max_mm_min'] + 1e-6
        assert da * feed <= machine['a_max_deg_min'] + 1e-6
        assert math.hypot(dx, da * result['wrap_mm'] / 360) * feed <= machine['surface_feed_mm_min'] + 1e-6
        assert point['center_axial_mm'] <= point['cut_axial_mm'] - radius - machine['leave_stock_mm'] + 1e-8
        total += 1 / feed
        last_x, last_a = x, a
    assert total == pytest.approx(result['contour_feed_minutes'], abs=1e-10)
    assert result['interpolation_margin_mm'] > 0
    assert result['points'][0]['x_mm'] == result['points'][-1]['x_mm']


def test_refuses_unusable_contours_and_machine_envelopes():
    machine = load(PROFILE)
    for joint in ('top_seat', 'down_head'):
        with pytest.raises(native_runtime.NativeCoreError, match='sgolatura completa'):
            report(machine, joint)
    for override in ({'x_direction':0}, {'a_direction':True}, {'tool_diameter_mm':-1},
                     {'a_range_deg':[-20,90]}, {'x_range_mm':[100,130]},
                     {'surface_feed_mm_min':0}, {'dialect':'unknown'}):
        with pytest.raises(native_runtime.NativeCoreError):
            report({**machine, **override})


@pytest.mark.asyncio
async def test_cnc_cli_and_mcp():
    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    cli = [sys.executable,'-m','bikecraft.cli','miter-cnc',str(ROAD),'top_head','--machine',str(PROFILE)]
    gcode = subprocess.check_output([*cli,'--format','gcode'],env=env,text=True)
    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            response = await session.call_tool('frame_miter_cnc',{
                'document':load(ROAD),'joint':'top_head','machine':load(PROFILE),
            })
            assert not response.isError
            assert decode_result(response)['gcode'] == gcode


def test_cnc_explicitly_rejects_an_elliptical_development():
    document = load(ROAD.with_name('oval_miter.json'))
    with pytest.raises(native_runtime.NativeCoreError, match='sezione circolare'):
        native_runtime.run('frame.miter_cnc',{
            'document':document, 'joint':'top_head', 'machine':load(PROFILE),
        })


@pytest.mark.parametrize('joint', ['seat_left_seat','seat_drive_seat','chain_left_bb','chain_drive_bb',
                                  'seat_left_dropout','seat_drive_dropout','chain_left_dropout','chain_drive_dropout'])
def test_stay_cnc_uses_the_local_terminal_datum(joint):
    document = load(ROAD.with_name('dropout_miters.json'))
    machine = {**load(PROFILE),'tool_diameter_mm':0,'leave_stock_mm':0}
    request = {'document':document,'joint':joint}
    source = native_runtime.run('frame.miter',{**request,'include_template_geometry':True})
    result = native_runtime.run('frame.miter_cnc',{**request,'machine':machine})
    # The study and CNC share the same nominal generators. Only the paper
    # reverses at the front end of the stay and includes the paper allowance.
    paper = source['template_geometry']
    sign = 1 if joint.endswith('_dropout') else -1
    assert paper['width'] == pytest.approx(source['wrap_mm'] + math.tau*.10, abs=1e-6)
    first, quarter = (line[0][0] for line in paper['clock'][:2])
    assert quarter - first == pytest.approx(sign*paper['width']/4, abs=1e-6)
    nominal = dict(source['source'])
    assert nominal.pop('proxy') is False
    assert nominal.pop('bend_start_mm') == (nominal['straight_span_mm'] if joint.startswith('seat') else None)
    for key in ('seam_direction','quarter_turn_direction'):
        assert nominal.pop(key) == pytest.approx(result['source'][key])
    assert nominal == {k:v for k,v in result['source'].items() if k not in ('seam_direction','quarter_turn_direction')}
    assert result['source']['study_scope'] == ('end_segment' if joint.endswith('_dropout') else 'start_segment')
    assert f'Joint {joint}' in result['gcode']
    if joint.startswith('seat'):
        assert result['source']['straight_span_mm'] < result['source']['declared_stay_length_mm']
    for sample, point in zip(source['samples'],result['points'],strict=True):
        assert point['cut_axial_mm'] == pytest.approx(max(sample[trace]['axial_mm'] for trace in ('outer','inner')),abs=1e-8)


def test_paired_cnc_maps_opposite_ends_into_one_x_and_a_datum():
    document = load(ROAD.with_name('dropout_miters.json'))
    machine = {**load(PROFILE),'x_origin_mm':450,'x_direction':-1,'x_range_mm':[-30,500],
               'a_seam_deg':12,'a_direction':-1,'tool_diameter_mm':0,'leave_stock_mm':0}
    request = {'document':document,'joint':'chain_left_bb','end_joint':'chain_left_dropout','machine':machine}
    pair = native_runtime.run('frame.miter_cnc',request)
    first, end = pair['programs']
    span = math.dist(first['source']['origin_mm'],end['source']['origin_mm'])
    assert pair['datum_span_mm'] == pytest.approx(span)
    assert end['machine']['x_origin_mm'] == pytest.approx(450-span)
    assert end['machine']['x_direction'] == 1
    for a,b in zip(first['points'],end['points'],strict=True):
        assert a['a_deg'] == b['a_deg']
        assert a['x_mm'] == pytest.approx(450-a['cut_axial_mm'],abs=1e-6)
        assert b['x_mm'] == pytest.approx(450-span+b['cut_axial_mm'],abs=1e-6)
        assert a['x_mm'] > b['x_mm']
    assert all(p['gcode'].endswith('G94\nM2\n') for p in (first,end))
    for override,message in [
        ({'end_joint':'chain_drive_dropout'},'stesso tubo'),
        ({'joint':'seat_left_seat','end_joint':'seat_left_dropout'},'fodero curvo'),
        ({'machine':{**machine,'x_range_mm':[400,500]}},'corsa dichiarata'),
    ]:
        with pytest.raises(native_runtime.NativeCoreError,match=message):
            native_runtime.run('frame.miter_cnc',{**request,**override})


def test_main_triangle_pair_accepts_head_override_at_either_end():
    document = load(ROAD)
    document['geometry'].update(seat_joint_inset=25,tube_overrides={
        'top_tube':{'source':'Round CNC witness','stock_length_mm':700,'stations':[
            {'s_mm':s,'kind':'round','width_mm':28,'height_mm':28,'wall_mm':.8} for s in (0,700)]}})
    machine = {**load(PROFILE),'x_range_mm':[-30,650]}
    for ids in [('top_seat','top_head'),('top_head','top_seat')]:
        result = native_runtime.run('frame.miter_cnc',{'document':document,
            'joint':ids[0],'end_joint':ids[1],'machine':machine,'head_diameters_mm':[55,50]})
        assert [p['joint'] for p in result['programs']] == list(ids)
        assert result['datum_span_mm'] == pytest.approx(532.6168427)


@pytest.mark.asyncio
async def test_paired_cli_and_mcp_export_each_program_independently(tmp_path):
    document = ROAD.with_name('dropout_miters.json')
    machine = {**load(PROFILE),'x_range_mm':[-30,500]}
    machine_file = tmp_path/'machine.json'
    machine_file.write_text(json.dumps(machine))
    env = {**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    cli = [sys.executable,'-m','bikecraft.cli','miter-cnc',str(document),'chain_left_bb',
           '--end-joint','chain_left_dropout','--machine',str(machine_file)]
    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        response = decode_result(await session.call_tool('frame_miter_cnc',{
            'document':load(document),'joint':'chain_left_bb','end_joint':'chain_left_dropout','machine':machine}))
        for mode, program in zip(('gcode','end-gcode'),response['programs'],strict=True):
            assert subprocess.check_output([*cli,'--format',mode],env=env,text=True)==program['gcode']


DRILL_DOCUMENT = ROAD.with_name('cnc_boss_drill.json')
DRILL_PROFILE = PROFILE.with_name('miter-cnc-drill-example.json')


def drill_request():
    return {'document':load(DRILL_DOCUMENT),'joint':'top_seat','end_joint':'top_head',
            'machine':load(DRILL_PROFILE)}


def test_boss_drill_maps_to_pair_and_retracts_before_indexing():
    request = drill_request()
    pair = native_runtime.run('frame.miter_cnc',request)
    drill = pair['drill']
    assert drill['datum_joint'] == 'top_seat'
    assert [hole['mount_id'] for hole in drill['holes']] == ['top-drink'] * 2
    assert [(hole['x_mm'],hole['a_deg']) for hole in drill['holes']] == [(180,90),(244,90)]
    for hole in drill['holes']:
        assert hole['minimum_depth_mm'] == pytest.approx(14 - math.sqrt(13.2**2 - 2.5**2))
        assert hole['opposite_wall_depth_mm'] > 26
        assert hole['miter_clearance_mm'] > 0
    moves = [line for line in drill['gcode'].splitlines() if not line.startswith('(')]
    assert moves == [
        'G21 G90 G54 G40 G49 G80 G61 G94', 'M0', 'G0 Z5.000000',
        'G0 X180.000000 A90.000000', 'G1 Z-2.000000 F60.000000', 'G0 Z5.000000',
        'G0 X244.000000 A90.000000', 'G1 Z-2.000000 F60.000000', 'G0 Z5.000000', 'M2',
    ]
    machine = {**request['machine'],'x_origin_mm':600,'x_direction':-1,'a_seam_deg':5,'a_direction':-1}
    reverse = native_runtime.run('frame.miter_cnc',{
        **request, 'joint':'top_head','end_joint':'top_seat','machine':machine,
    })
    for position, hole in zip((180,244),reverse['drill']['holes'],strict=True):
        assert hole['x_mm'] == pytest.approx(600 - (pair['datum_span_mm'] - position), abs=1e-6)
        assert hole['a_deg'] == -85


def test_boss_drill_rejects_out_of_scope_setup_and_holes():
    request = drill_request()
    machine = request['machine']
    for override,message in [
        ({'depth_mm':.5},'prima parete'),
        ({'depth_mm':28,'z_range_mm':[-30,20]},'prima parete'),
        ({'z_range_mm':[-10,4]},'corsa Z'),
    ]:
        with pytest.raises(native_runtime.NativeCoreError,match=message):
            native_runtime.run('frame.miter_cnc',{
                **request,'machine':{**machine,'drill':{**machine['drill'],**override}},
            })
    with pytest.raises(native_runtime.NativeCoreError,match='entrambe le estremità'):
        native_runtime.run('frame.miter_cnc',{
            'document':request['document'],'joint':request['joint'],'machine':machine,
        })
    with pytest.raises(native_runtime.NativeCoreError,match='attacco filettato'):
        native_runtime.run('frame.miter_cnc',{
            **request,'document':{**request['document'],'accessories':[]},
        })
    top = request['document']['accessories'][0]
    for mounts,message in [
        ([top,{**top,'id':'duplicato'}],'sovrappone'),
        ([{**top,'distance_mm':6}], 'raggiunge una sgolatura'),
    ]:
        with pytest.raises(native_runtime.NativeCoreError,match=message):
            native_runtime.run('frame.miter_cnc',{
                **request,'document':{**request['document'],'accessories':mounts},
            })


@pytest.mark.asyncio
async def test_boss_drill_cli_and_mcp_export_the_same_program():
    request = drill_request()
    env = {**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    cli = [sys.executable,'-m','bikecraft.cli','miter-cnc',str(DRILL_DOCUMENT),'top_seat',
           '--end-joint','top_head','--machine',str(DRILL_PROFILE),'--format','drill-gcode']
    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        response = decode_result(await session.call_tool('frame_miter_cnc',request))
        assert subprocess.check_output(cli,env=env,text=True) == response['drill']['gcode']
