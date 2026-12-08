"""End-to-end custom frame tubes, CAD material accounting and native revisions."""
import copy
import json
import os
from pathlib import Path

import pytest

from bikecraft.models import FrameSpec
from bikecraft.solidcraft import build_frame
from bikecraft.tubing_cad import loft_commands


def fixture_overrides():
    def stock(kind, width, height, wall, *, corner=0, bends=()):
        return {'stock_length_mm': 900, 'trim_start_mm': 20, 'reverse': False,
                'roll_deg': 0, 'source': 'BikeCraft independent geometry fixture; no vendor assignment',
                'stations': [dict(s_mm=s, kind=kind, width_mm=width, height_mm=height,
                                  wall_mm=wall*t, corner_radius_mm=corner)
                             for s,t in ((0,1.2),(200,1),(650,1),(900,1.2))],
                'bends': list(bends)}
    return {
        'top_tube': stock('oval', 36, 26, .8),
        'down_tube': stock('rectangular', 36, 44, 1, corner=4),
        'seat_tube': stock('round', 32, 32, 1.1, bends=[
            dict(fraction=.3, offset_mm=15, radius_mm=80),
            dict(fraction=.65, offset_mm=-10, radius_mm=80)]),
    }


def test_lofts_select_annulus_and_keep_material_breaks():
    from bikecraft.tubing import TubeOverride, resolve_tube
    tube = resolve_tube(TubeOverride.model_validate(fixture_overrides()['top_tube']),
                        [0, 0, 0], [500, 0, 0])
    commands = loft_commands('top_tube', tube)
    lofts = [step['params'] for step in commands if step['command'] == 'solid.loft']
    assert len(lofts) == 2  # Cut includes the 200 mm material transition.
    assert lofts[0]['operation'] == 'new'
    assert lofts[1]['operation'] == 'join' and lofts[1]['targets'] == ['top_tube']
    assert all(section['profiles'] == [0] for loft in lofts for section in loft['sections'])
    assert lofts[0]['sections'][-1] == lofts[1]['sections'][0]


integration = pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')


@pytest.mark.asyncio
@integration
async def test_custom_frame_three_sections_two_bends_and_native_revision(tmp_path):
    overrides = fixture_overrides()
    first = await build_frame(FrameSpec(tube_overrides=overrides), root=tmp_path)
    folder = Path(first['directory'])
    plan = json.loads((folder/'plan.json').read_text())
    checks = json.loads((folder/'validation.json').read_text())
    assert {c['body'] for c in checks['tube_checks']} == {'top_tube','down_tube','seat_tube_CUSTOM'}
    assert all(c['passed'] and c['relative_error'] < .001 for c in checks['tube_checks'])
    assert len([s for s in plan['geometry']['tubing']['seat_tube']['path']['segments'] if s['kind']=='arc']) == 2
    assert all(c['closed'] and c['passed'] for c in checks['step_roundtrip']['body_checks'])
    for artifact in ('measurements.json','native-measurements.json','step-measurements.json'):
        measured = json.loads((folder/artifact).read_text())
        for body in measured['bodies']:
            if body['name'] in {'top_tube','down_tube','seat_tube_CUSTOM'}:
                assert body['kernel']['shells'] == 1
    before = json.loads((folder/'semantic-map.json').read_text())
    changed = copy.deepcopy(overrides)
    changed['top_tube']['roll_deg'] = 15
    changed['down_tube']['roll_deg'] = 10
    revised = await build_frame(FrameSpec(tube_overrides=changed), root=tmp_path, source_bundle=folder)
    assert 'top_tube' in revised['update_summary']['preserved']
    after = json.loads((Path(revised['directory'])/'semantic-map.json').read_text())
    assert before['bodies']['top_tube']['producer_id'] == after['bodies']['top_tube']['producer_id']
    for role in ('top_tube','down_tube'):
        assert before['bodies'][role].get('joins') == after['bodies'][role].get('joins')
    restored = await build_frame(FrameSpec(), root=tmp_path, source_bundle=Path(revised['directory']))
    assert 'seat_tube_CUSTOM' in restored['update_summary']['removed']
    assert 'Bent_seat_tube_PROXY' in restored['update_summary']['added']
    assert 'top_tube' in restored['update_summary']['replaced']


@pytest.mark.asyncio
@integration
@pytest.mark.parametrize('kind', ['rectangular', 'aero'])
async def test_rolled_curved_tube_uses_analytic_hollow_sections(tmp_path, kind):
    overrides = fixture_overrides()
    custom = overrides['down_tube']
    custom['roll_deg'] = 37
    custom['bends'] = [dict(fraction=.3, offset_mm=15, radius_mm=120),
                       dict(fraction=.65, offset_mm=-10, radius_mm=100)]
    for station in custom['stations']:
        station.update(kind=kind, width_mm=36, height_mm=52,
                       corner_radius_mm=4 if kind == 'rectangular' else 0)
    result = await build_frame(FrameSpec(tube_overrides={'down_tube': custom}), root=tmp_path)
    validation = json.loads((Path(result['directory'])/'validation.json').read_text())
    check = next(c for c in validation['tube_checks'] if c['body']=='down_tube')
    assert check['relative_error'] < .001
    assert all(c['passed'] for c in validation['native_roundtrip']['body_checks'])
    for key in ('native_roundtrip', 'step_roundtrip'):
        assert next(c for c in validation[key]['body_checks'] if c['body']=='down_tube')['shells'] == 1


@pytest.mark.asyncio
async def test_end_section_witness_rejects_missing_or_wrong_rim():
    import math
    from bikecraft.tubing_cad import verify_round_end_sections
    start,end = [0,0,0], [100,0,0]
    tube = {'path':{'points':[start,end], 'length_mm':100,
                    'segments':[{'kind':'line'}]},
            'stations':[{'s_mm':0,'section':{'kind':'round','width_mm':30,'wall_mm':1}},
                        {'s_mm':100,'section':{'kind':'round','width_mm':40,'wall_mm':2}}]}
    faces, edges, measurements = [], [], {}
    for end_index,(x,outer,inner) in enumerate(((0,15,14),(100,20,18))):
        faces.append({'exact':True,'plane_normal':[-1 if x == 0 else 1,0,0],
                      'centroid':[x,0,0],'point':[x,(outer+inner)/2,0],'area':1})
        for radius in (inner,outer):
            for i in range(4):
                def point(angle): return [x, radius*math.cos(angle), radius*math.sin(angle)]
                edge = {'index':len(edges), 'start':point(i*math.pi/2),
                        'mid':point((i+.5)*math.pi/2),'end':point((i+1)*math.pi/2)}
                edges.append(edge)
                measurements[edge['index']] = {'round':'circle','radius':radius,'center':[x,0,0], 'axis':[1,0,0]}
    async def call(tool, args):
        if tool == 'body_topology': return {'faces':faces,'edges':edges}
        return {'items':[measurements[args['items'][0]['index']]]}
    result = await verify_round_end_sections(call,'test',tube)
    assert [row['wall_mm'] for row in result] == pytest.approx([1,2])
    # A split can expose exact circular arcs rather than whole circles.
    measurements[0]['round'] = 'arc'
    assert (await verify_round_end_sections(call,'test',tube))[0]['passed']
    measurements[0]['radius'] += .2
    with pytest.raises(ValueError,match='not the expected circle'):
        await verify_round_end_sections(call,'test',tube)
    measurements[0]['radius'] -= .2
    edges.pop(0)
    with pytest.raises(ValueError,match='complete matching rim'):
        await verify_round_end_sections(call,'test',tube)


@pytest.mark.asyncio
@integration
@pytest.mark.parametrize('reverse',[False,True])
async def test_tapered_round_rims_on_native_and_step(tmp_path, reverse):
    import math
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result
    stock = {'stock_length_mm':900,'trim_start_mm':20,'reverse':reverse,'source':'study fixture',
             'stations':[{'s_mm':s,'kind':'round','width_mm':d,'height_mm':d,'wall_mm':w}
                         for s,d,w in [(0,32,1.2),(300,40,.8),(900,56,1.4)]]}
    result = await build_frame(FrameSpec(tube_overrides={'top_tube':stock}),root=tmp_path)
    folder = Path(result['directory'])
    plan = json.loads((folder/'plan.json').read_text())
    checks = json.loads((folder/'validation.json').read_text())
    tube = plan['geometry']['tubing']['top_tube']
    length = tube['path']['length_mm']
    # End material coordinates are 20 and 20+length; piecewise wall law is independent.
    def wall_at(s):
        return 1.2 - .4*s/300 if s <= 300 else .8 + .6*(s-300)/600
    positions = [880, 880-length] if reverse else [20, 20+length]
    expected = [wall_at(s) for s in positions]
    for stage in (checks['tube_checks'],checks['native_roundtrip']['body_checks'],checks['step_roundtrip']['body_checks']):
        row = next(c for c in stage if c['body']=='top_tube')
        assert [r['wall_mm'] for r in row['round_end_sections']] == pytest.approx(expected,abs=1e-7)
    # Directly remeasure one independently selected rim after each reopen.
    params = StdioServerParameters(command='solidcraft-cli',args=['mcp','--headless','--allow-path',str(folder)])
    async with stdio_client(params) as (rx,tx):
        async with ClientSession(rx,tx) as session:
            await session.initialize()
            async def call(name,args): return decode_result(await session.call_tool(name,args))
            for file in (result['native'],result['step']):
                await call('open',{'path':file})
                topology = await call('body_topology',{'body':'top_tube','faces':'all'})
                center = tube['path']['points'][0]
                radius = 16 + positions[0]*8/600
                edge = next(e for e in topology['edges'] if all(abs(math.dist(e[k],center)-radius)<.001 for k in ('start','mid','end')))
                measured = await call('measure',{'items':[{'type':'edge','body':'top_tube','index':edge['index'],'point':edge['mid']}]})
                assert measured['items'][0]['round'] == 'circle'
                assert measured['radius'] == pytest.approx(radius,abs=.001)


# --- Authored sections (#181) -----------------------------------------------

def _cs(at, kind, w, h, wall, r=0):
    return dict(at=at, kind=kind, width_mm=w, height_mm=h, wall_mm=wall, corner_radius_mm=r)


AUTHORED = {
    # Straight: round, square, rectangle, oval and teardrop with varying wall.
    'top_tube': {'source': 'BikeCraft #181 fixture', 'roll_deg': 10, 'material': 'titanium', 'centreline_stations': [
        _cs(0, 'round', 31.8, 31.8, .9), _cs(.2, 'rectangular', 32, 32, .8, 5), _cs(.35, 'rectangular', 34, 28, .8, 5),
        _cs(.5, 'oval', 36, 28, .7), _cs(.8, 'aero', 30, 44, .9), _cs(1, 'aero', 30, 44, 1)]},
    # A shape change running through a bend.
    'down_tube': {'source': 'BikeCraft #181 fixture', 'material': 'aluminium', 'centreline_stations': [
        _cs(0, 'round', 38, 38, 1.2), _cs(.5, 'oval', 40, 34, 1), _cs(1, 'aero', 32, 50, 1)],
        'bends': [{'fraction': .5, 'offset_mm': 14, 'radius_mm': 300}]},
    # Stock reference, reversed and trimmed: round into teardrop.
    'seat_tube': {'source': 'BikeCraft #181 fixture', 'stock_length_mm': 640, 'trim_start_mm': 20, 'reverse': True,
                  'stations': [dict(s_mm=0, kind='round', width_mm=31.8, height_mm=31.8, wall_mm=1, corner_radius_mm=0),
                               dict(s_mm=300, kind='aero', width_mm=30, height_mm=44, wall_mm=.9, corner_radius_mm=0),
                               dict(s_mm=640, kind='aero', width_mm=30, height_mm=44, wall_mm=1, corner_radius_mm=0)]},
}


def _authored_document():
    # The advanced-tubing example has tubular stays, which every CAD backend exports.
    from bikecraft.native_runtime import run
    base = json.loads((Path(__file__).parents[1] / 'examples/advanced-tubing.json').read_text())
    return run('project.geometry', {'document': base, 'changes': {'tube_overrides': copy.deepcopy(AUTHORED)}})['document']


def test_shape_change_lofts_draw_core_polygons_on_dense_exact_planes():
    from bikecraft.native_runtime import run
    from bikecraft.section_loft import pieces
    tube = run('frame.solve', {'document': _authored_document()})['tubing']['top_tube']
    commands = loft_commands('top_tube', tube)
    lines = [step['params'] for step in commands if step['command'] == 'sketch.line']
    # Every section is the core's 128-point polygon, outer then inner, closed.
    assert all(line['closed'] and len(line['points']) == 128 for line in lines)
    assert [line['ids'][0] for line in lines[:2]] == ['outer_0', 'inner_0']
    first = next(p for p in tube['sections'] if p['s_mm'] == 0)['section']
    assert lines[0]['points'] == first['outer'] and lines[1]['points'] == first['inner']
    lofts = [step['params'] for step in commands if step['command'] == 'solid.loft']
    assert lofts[0]['operation'] == 'new' and all(loft['operation'] == 'join' for loft in lofts[1:])
    assert all(a['sections'][-1] == b['sections'][0] for a, b in zip(lofts, lofts[1:]))
    # SolidCraft pairs two outlines by its own matching, so each shape change
    # gets at least 8 exact interpolated planes and pairs them by index.
    changes = [t for t in tube['join']['transitions'] if t['from_shape'] != t['to_shape']]
    assert len(changes) == 4 and sum(len(loft['sections']) >= 8 for loft in lofts) >= len(changes)
    sketches = sum(step['command'] == 'sketch.create' for step in commands)
    assert sketches == len(lines) // 2 > len(tube['sections'])
    # OCP and FreeCAD loft each straight shape change between its end planes only.
    assert all(piece.get('linear') for piece in pieces(tube))


def test_linear_pieces_are_limited_to_ruled_shape_changes():
    from bikecraft.native_runtime import run
    from bikecraft.section_loft import plan_body
    from bikecraft.step_ocp import UnsupportedStepData, _validate_section_loft
    tubing = run('frame.solve', {'document': _authored_document()})['tubing']
    down = plan_body('down_tube', tubing['down_tube'], {'min': [0, 0, 0], 'max': [1, 1, 1]})
    assert [(p['mode'], bool(p.get('linear'))) for p in down['pieces']] == [
        ('ruled', True), ('smooth', False), ('smooth', False), ('ruled', True)]
    tampered = copy.deepcopy(down)
    tampered['pieces'][1]['linear'] = True
    tampered['bbox_mm'] = [[-1e4] * 3, [1e4] * 3]
    with pytest.raises(UnsupportedStepData, match='only a ruled shape change is lofted between its end planes'):
        _validate_section_loft('down_tube', 'down_tube', tampered)


requires_ocp = pytest.mark.skipif(__import__('importlib').util.find_spec('OCP') is None,
                                  reason='Requires the optional OCP dependency')


@requires_ocp
def test_ocp_step_reopens_authored_sections_at_defined_and_intermediate_stations(tmp_path):
    from bikecraft import step_ocp
    from section_slices import check_tubes
    document = _authored_document()
    target = tmp_path / 'authored.step'
    report = step_ocp.export_step(document, target)
    assert report['validated_bodies'] == report['solid_count'] and report['body_kinds']['section_loft'] >= 3
    _assert_reopened(check_tubes(document, target, AUTHORED))


def _assert_reopened(measured):
    for role, row in measured.items():
        # The bent shape change is a smooth loft through sampled planes.
        assert row['volume_rel_error'] < (1e-4 if row['smooth'] else 1e-8), (role, row)
        # Outer and inner distances along +-u and +-v: orientation, wall and cavity.
        assert row['section_max_error_mm'] < .01, (role, row)
        assert row['slices'] >= 2 * row['stations'] - 1, (role, row)


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1', reason='Requires local FreeCAD')
@requires_ocp
def test_freecad_step_reopens_authored_sections(tmp_path):
    from bikecraft import freecad_export
    from section_slices import check_tubes
    document = _authored_document()
    target = tmp_path / 'authored-freecad.step'
    freecad_export.build_freecad_step(document, target)
    _assert_reopened(check_tubes(document, target, AUTHORED))


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_SOLIDCRAFT_INTEGRATION') != '1'
                    and os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires local SolidCraft')
async def test_solidcraft_builds_authored_sections_and_reopens_one_shell(tmp_path):
    result = await build_frame(FrameSpec(tube_overrides=copy.deepcopy(AUTHORED)), root=tmp_path)
    folder = Path(result['directory'])
    checks = json.loads((folder / 'validation.json').read_text())
    rows = {c['body']: c for c in checks['tube_checks']}
    for role in ('top_tube', 'down_tube'):
        assert rows[role]['passed'] and rows[role]['relative_error'] < 1e-6, rows[role]
    seat = next(c for name, c in rows.items() if name.startswith('seat_tube'))
    assert seat['passed'] and seat['relative_error'] < 1e-6, seat
    for stage in ('native_roundtrip', 'step_roundtrip'):
        for check in checks[stage]['body_checks']:
            if check['body'] in rows:
                assert check['passed'] and check['closed'] and check['shells'] == 1, (stage, check)
