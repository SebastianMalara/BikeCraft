"""Frame-integrated tubing contracts and native/reference checks."""
import json
import math
import pytest
from bikecraft.geometry import solve
from bikecraft.interfaces import frame_interfaces
from bikecraft.models import FrameSpec
from bikecraft.native_runtime import run, NativeCoreError
from bikecraft.project_edits import apply_project_changes
from bikecraft.specifications import from_geometry


def stock(kind='oval', bends=()):
    height=30 if kind=='round' else 40
    return {'stock_length_mm':1200,'trim_start_mm':40,'reverse':True,'roll_deg':12,'source':'user study',
            'stations':[{'s_mm':0,'kind':kind,'width_mm':30,'height_mm':height,'wall_mm':1},
                        {'s_mm':600,'kind':kind,'width_mm':30,'height_mm':height,'wall_mm':.8},
                        {'s_mm':1200,'kind':kind,'width_mm':30,'height_mm':height,'wall_mm':1}],
            'bends':list(bends)}


@pytest.mark.parametrize('kind', ['round','oval','rectangular','aero'])
def test_native_reference_two_bend_tube_and_seat_axis(kind):
    bends=[{'fraction':.3,'offset_mm':15,'radius_mm':70},{'fraction':.65,'offset_mm':-10,'radius_mm':80}]
    spec=FrameSpec(tube_overrides={'seat_tube':stock(kind,bends)})
    document=from_geometry(spec).model_dump(mode='json')
    reference=json.loads(json.dumps(solve(spec)))
    native=run('frame.solve',{'document':document})
    a=reference['tubing']['seat_tube']; b=native['tubing']['seat_tube']
    assert b['path']['length_mm']==pytest.approx(a['path']['length_mm'],abs=1e-8)
    assert b['volume_mm3']==pytest.approx(a['volume_mm3'],rel=1e-9)
    assert [s['stock_s_mm'] for s in b['stations']]==pytest.approx([s['stock_s_mm'] for s in a['stations']])
    assert b['self_intersection_status']=='not_certified'
    assert b['continuous_envelope'] == a['continuous_envelope'] == {
        'status':'separated','method':'monotone_planar_sweep','reason':None,
    }
    assert 0 < b['minimum_lateral_wall_bound_mm'] <= b['minimum_section_wall_bound_mm']
    assert b['minimum_lateral_wall_bound_mm'] == pytest.approx(a['minimum_lateral_wall_bound_mm'], abs=1e-10)
    assert b['minimum_lateral_wall_mm'] is a['minimum_lateral_wall_mm'] is None
    assert b['minimum_section_wall_bound_mm'] == pytest.approx(a['minimum_section_wall_bound_mm'])
    assert 0 < b['minimum_section_wall_bound_mm'] <= min(s['section']['wall_mm'] for s in b['stations'])
    ref_axis=frame_interfaces(spec)['datums']['seatpost_axis']['z_axis']
    native_axis=run('frame.interfaces',{'document':document})['datums']['seatpost_axis']['z_axis']
    assert native_axis==pytest.approx(ref_axis)
    assert math.isclose(sum(x*x for x in native_axis),1,abs_tol=1e-9)


def test_section_wall_lower_bound_on_trimmed_taper():
    from bikecraft.tubing import TubeOverride, resolve_tube
    raw = {'stock_length_mm':160,'trim_start_mm':30,'reverse':True,'source':'analytic witness',
           'stations':[
               {'s_mm':0,'kind':'oval','width_mm':60,'height_mm':10,'wall_mm':0.4},
               {'s_mm':60,'kind':'oval','width_mm':50,'height_mm':20,'wall_mm':1},
               {'s_mm':160,'kind':'oval','width_mm':30,'height_mm':30,'wall_mm':2},
           ]}
    model = TubeOverride.model_validate(raw)
    tube = resolve_tube(model,[0,0,0],[69,0,0])
    assert [station['stock_s_mm'] for station in tube['stations']] == [130,61]
    assert tube['minimum_section_wall_bound_mm'] == pytest.approx(1.01 * 20.1 / 49.8)
    # In this interval the width semiaxis shrinks by 10 mm and the wall
    # thickens by 1 mm over 100 mm of stock.
    assert tube['minimum_lateral_wall_bound_mm'] == pytest.approx((1.01 * 20.1 / 49.8) / math.hypot(1, .11))
    assert tube['continuous_envelope']['status'] == 'separated'
    spatial = resolve_tube(model,[0,0,0],[70,2,0])
    assert spatial['continuous_envelope']['status'] == 'inconclusive'
    assert spatial['continuous_envelope']['reason'] == 'non_planar_path'
    assert spatial['minimum_section_wall_bound_mm'] is None
    assert spatial['minimum_lateral_wall_bound_mm'] is None


@pytest.mark.parametrize('reverse', [False, True])
def test_straight_round_lateral_wall_matches_a_perpendicular_to_the_cone(reverse):
    # The smallest inner radius deficit is at an interior station. Its
    # perpendicular to the outer cone ends inside the cut in either direction.
    item = {**stock('round'), 'reverse':reverse, 'stock_length_mm':900}
    for station, position, wall in zip(item['stations'], (0, 450, 900), (1.4, .7, 1.2)):
        diameter = 28 + .04 * position
        station.update(s_mm=position, width_mm=diameter, height_mm=diameter, wall_mm=wall)
    spec = FrameSpec(tube_overrides={'down_tube':item})
    native = run('frame.solve', {'document':from_geometry(spec).model_dump(mode='json')})
    expected = .7 / math.hypot(1, .02)
    for result in (solve(spec), native):
        tube = result['tubing']['down_tube']
        assert tube['minimum_section_wall_bound_mm'] == pytest.approx(.7)
        assert tube['minimum_lateral_wall_mm'] == pytest.approx(expected, abs=1e-10)
        assert tube['minimum_lateral_wall_bound_mm'] is None


@pytest.mark.parametrize('reverse', [False, True])
def test_trimmed_oval_bound_accounts_for_cross_station_distance(reverse):
    from bikecraft.tubing import TubeOverride, resolve_tube

    # The steep first span is outside this cut in both orientations.
    item = stock()
    item.update(stock_length_mm=120, trim_start_mm=10 if reverse else 30, reverse=reverse)
    item['stations'] = [
        dict(s_mm=s, kind='oval', width_mm=width, height_mm=width - .2, wall_mm=1)
        for s, width in [(0, 100), (20, 40), (120, 90)]
    ]
    tube = resolve_tube(TubeOverride.model_validate(item), [0, 0, 0], [80, 0, 0])
    same_plane_bound = 44.8 / 45
    assert tube['minimum_section_wall_bound_mm'] == pytest.approx(same_plane_bound)
    assert tube['minimum_lateral_wall_bound_mm'] == pytest.approx(same_plane_bound / math.hypot(1, .25))
    # Independent pair of surface points at positive major-axis vertices.
    # Project the outer vertex at stock station 60 onto the inner meridian.
    offset = .25 / (1 + .25**2)
    outer_u = (40 + .5 * (60 - 20)) / 2
    inner_u = (40 + .5 * (60 + offset - 20)) / 2 - 1
    pair_distance = math.hypot(offset, outer_u - inner_u)
    assert tube['minimum_lateral_wall_bound_mm'] < pair_distance < same_plane_bound
    assert tube['minimum_lateral_wall_mm'] is None


@pytest.mark.asyncio
async def test_oval_lateral_bound_through_native_cli_and_mcp(tmp_path):
    import os
    import subprocess
    import sys

    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result

    item = stock()
    item.update(stock_length_mm=900, reverse=False)
    item['stations'] = [
        dict(s_mm=s, kind='oval', width_mm=28 + .18*s, height_mm=27.95 + .18*s, wall_mm=1)
        for s in (0, 900)
    ]
    spec = FrameSpec(tube_overrides={'down_tube': item})
    fixture = tmp_path / 'oval.json'
    fixture.write_text(spec.model_dump_json())
    cli = json.loads(subprocess.check_output(
        [sys.executable, '-m', 'bikecraft.cli', 'solve', str(fixture)], text=True))
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=dict(os.environ))
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            mcp = decode_result(await session.call_tool('frame_solve', {'spec': spec.model_dump(mode='json')}))

    expected = (35.15 / 35.2) / math.hypot(1, .09)
    for result in (solve(spec), cli, mcp):
        tube = result['tubing']['down_tube']
        assert tube['minimum_lateral_wall_bound_mm'] == pytest.approx(expected, abs=1e-10)
        assert tube['minimum_lateral_wall_mm'] is None


def test_constant_straight_oval_uses_exact_section_gap_for_3d_bound():
    item = stock()
    for station in item['stations']:
        station.update(width_mm=36, height_mm=26, wall_mm=.8)
    spec = FrameSpec(tube_overrides={'down_tube': item})
    native = run('frame.solve', {'document':from_geometry(spec).model_dump(mode='json')})
    for result in (solve(spec), native):
        tube = result['tubing']['down_tube']
        assert tube['minimum_lateral_wall_bound_mm'] == tube['minimum_section_wall_exact_mm']
        assert tube['minimum_lateral_wall_bound_mm'] == pytest.approx(.78895, abs=2e-6)
        assert tube['minimum_lateral_wall_mm'] is None


@pytest.mark.parametrize('kind', ['round','oval'])
@pytest.mark.parametrize('reverse', [False, True])
def test_straight_wall_fallback_keeps_hidden_material_dip(kind, reverse):
    if reverse:
        # Around 128 mm, the spacing between stock knots is finer than the
        # spacing near their reversed positions around 672 mm.
        first, trim = 128., 190.
    else:
        # A half-ULP forward trim rounds two distinct stock knots to the
        # same cut coordinate. The thin station is the later of the pair.
        first, trim = 1. + 2*math.ulp(1.), math.ulp(1.)/2
    thin = math.nextafter(first, math.inf)
    last = math.nextafter(thin, math.inf)
    height = 36 if kind == 'round' else 26
    item = dict(stock_length_mm=800, trim_start_mm=trim, reverse=reverse, roll_deg=17,
                source='Independent unresolved material dip',
                stations=[dict(s_mm=s, kind=kind, width_mm=36, height_mm=height, wall_mm=wall)
                          for s, wall in [(0,1), (first,1), (thin,.25), (last,1), (800,1)]])
    spec = FrameSpec(tube_overrides={'top_tube':item})
    native = run('frame.solve', {'document':from_geometry(spec).model_dump(mode='json')})
    for result in (solve(spec), native):
        tube = result['tubing']['top_tube']
        assert tube['continuous_envelope']['status'] == 'separated'
        assert len(tube['stations']) < 5
        assert all(station['section']['wall_mm'] > .25 for station in tube['stations'])
        assert tube['minimum_section_wall_exact_mm'] is None
        assert tube['minimum_lateral_wall_mm'] is None
        # Independently the two major-axis vertices at the original dip
        # are only 0.25 mm apart. The sectional fallback is based on the
        # smallest wall and axis ratio in the unrounded stock intervals.
        assert 0 < tube['minimum_section_wall_bound_mm'] <= .25
        assert tube['minimum_section_wall_bound_mm'] == pytest.approx(.25 * height/36, abs=1e-12)
        expected_lateral_bound = (.25*height/36) / math.hypot(1, .75/(thin-first))
        assert tube['minimum_lateral_wall_bound_mm'] == pytest.approx(expected_lateral_bound, rel=1e-10, abs=0)


def test_straight_wall_fallback_covers_knot_next_to_rounded_cut_end():
    from bikecraft.tubing import TubeOverride, resolve_tube
    first = 120.
    thin = math.nextafter(first, math.inf)
    last = math.nextafter(thin, math.inf)
    profile = TubeOverride.model_validate(dict(
        stock_length_mm=200, trim_start_mm=20, source='Independent cut-end tolerance witness',
        stations=[dict(s_mm=s, kind='round', width_mm=36, height_mm=36, wall_mm=w)
                  for s,w in [(0,1), (first,1), (thin,.25), (last,1), (200,1)]],
    ))
    tube = resolve_tube(profile, [0,0,0], [100,0,0])
    assert tube['stations'][-1]['stock_s_mm'] == first
    assert tube['minimum_lateral_wall_mm'] is None
    assert 0 < tube['minimum_section_wall_bound_mm'] <= .25
    assert 0 < tube['minimum_lateral_wall_bound_mm'] < 1e-12


def test_near_round_straight_profile_uses_elliptic_bound():
    item = stock('round')
    for station in item['stations']:
        station['height_mm'] += 5e-10
    spec = FrameSpec(tube_overrides={'top_tube':item})
    native = run('frame.solve', {'document':from_geometry(spec).model_dump(mode='json')})
    for result in (solve(spec), native):
        tube = result['tubing']['top_tube']
        assert tube['minimum_lateral_wall_mm'] is None
        assert 0 < tube['minimum_lateral_wall_bound_mm'] <= tube['minimum_section_wall_bound_mm']


def test_lateral_wall_reports_constant_round_single_bend_and_s_bend():
    one_bend = stock('round', [{'fraction':.5, 'offset_mm':15, 'radius_mm':70}])
    for station in one_bend['stations']:
        station['wall_mm'] = 1
    s_bend = {**one_bend, 'bends':[
        {'fraction':.3, 'offset_mm':15, 'radius_mm':70},
        {'fraction':.65, 'offset_mm':-10, 'radius_mm':80},
    ]}
    spec = FrameSpec(tube_overrides={'top_tube':one_bend, 'down_tube':s_bend})
    native = run('frame.solve', {'document':from_geometry(spec).model_dump(mode='json')})
    for result in (solve(spec), native):
        assert result['tubing']['top_tube']['minimum_lateral_wall_mm'] == pytest.approx(1)
        assert result['tubing']['down_tube']['minimum_section_wall_exact_mm'] == pytest.approx(1)
        assert result['tubing']['down_tube']['minimum_lateral_wall_mm'] == pytest.approx(1)


def test_lateral_wall_omits_varying_bends_and_varying_straight_ovals():
    spec = FrameSpec(tube_overrides={
        'top_tube':stock('oval'),
        'seat_tube':stock('round', [{'fraction':.5, 'offset_mm':15, 'radius_mm':70}]),
    })
    native = run('frame.solve', {'document':from_geometry(spec).model_dump(mode='json')})
    for result in (solve(spec), native):
        for tube in result['tubing'].values():
            assert tube['minimum_lateral_wall_mm'] is None


def test_tube_override_edit_lock_and_legacy_normalization():
    doc=from_geometry(FrameSpec()).model_dump(mode='json')
    assert 'tube_overrides' not in doc['geometry']
    updated=run('project.geometry',{'document':doc,'changes':{'tube_overrides':{'top_tube':stock()}}})['document']
    assert updated['geometry']['tube_overrides']['top_tube']['source']=='user study'
    cleared=run('project.geometry',{'document':updated,'changes':{'tube_overrides':{}}})['document']
    assert 'tube_overrides' not in cleared['geometry']
    locked=from_geometry(FrameSpec()).model_copy(update={'constraints':from_geometry(FrameSpec()).constraints.model_copy(update={'frame_locked':True})})
    with pytest.raises(ValueError): apply_project_changes(locked,{'tube_overrides':{'top_tube':stock()}},{})
    with pytest.raises(NativeCoreError): run('project.geometry',{'document':locked.model_dump(mode='json'),'changes':{'tube_overrides':{'top_tube':stock()}}})


@pytest.mark.parametrize('invalid', [True,'1',float('nan')])
def test_tube_station_rejects_non_numeric_or_nonfinite(invalid):
    raw=stock();raw['stations'][0]['wall_mm']=invalid
    with pytest.raises(ValueError): FrameSpec(tube_overrides={'top_tube':raw})


def test_rounded_rectangle_reports_conservative_wall_bound():
    item=stock('rectangular')
    for s in item['stations']: s['corner_radius_mm']=4
    tube=solve(FrameSpec(tube_overrides={'top_tube':item}))['tubing']['top_tube']
    section=tube['stations'][0]['section']
    assert section['minimum_wall_bound_mm'] == pytest.approx(section['wall_mm'])
    assert len(section['outer']) == len(section['inner']) == 32


def test_exact_aero_tangent_section_and_rectangle_area():
    from bikecraft.tubing import TubeOverride, resolve_tube
    aero={'stock_length_mm':100,'source':'math witness','stations':[{'s_mm':s,'kind':'aero','width_mm':30,'height_mm':40,'wall_mm':1} for s in (0,100)]}
    tube=resolve_tube(TubeOverride.model_validate(aero),[0,0,0],[100,0,0])
    section=tube['stations'][0]['section']
    outer=225*math.pi-225*math.acos(3/5)+300
    assert section['area_mm2']==pytest.approx(outer*(1-196/225),rel=1e-12)
    profile=section['analytic_profile']['outer']
    assert profile['center']==pytest.approx([0,-5])
    assert profile['start']==pytest.approx([-12,4])
    assert profile['end']==pytest.approx([12,4])
    assert profile['tip']==pytest.approx([0,20])
    assert section['minimum_wall_bound_mm']==1
    rect={'stock_length_mm':100,'source':'math witness','stations':[{'s_mm':s,'kind':'rectangular','width_mm':40,'height_mm':30,'wall_mm':1,'corner_radius_mm':4} for s in (0,100)]}
    section=resolve_tube(TubeOverride.model_validate(rect),[0,0,0],[100,0,0])['stations'][0]['section']
    assert section['area_mm2']==pytest.approx(40*30-(4-math.pi)*16-(38*28-(4-math.pi)*9))
    with pytest.raises(ValueError):
        FrameSpec(tube_overrides={'top_tube':{**aero,'stations':[dict(s_mm=s,kind='aero',width_mm=40,height_mm=40.1,wall_mm=1) for s in (0,100)]}})


def test_bend_radius_must_exceed_exact_rounded_rectangle_extent():
    from bikecraft.tubing import TubeOverride, resolve_tube
    # The 32 displayed vertices miss the true radial maximum between them.
    exact = math.hypot(25-4, 15-4)+4
    radius = 27.7
    assert 27.692740989 < radius < exact
    definition = TubeOverride(stock_length_mm=1000, source='independent radius witness',
        stations=[dict(s_mm=s, kind='rectangular', width_mm=50, height_mm=30,
                       wall_mm=1, corner_radius_mm=4) for s in (0,1000)],
        bends=[dict(fraction=.5, offset_mm=50, radius_mm=radius)])
    with pytest.raises(ValueError, match='radius'):
        resolve_tube(definition,[0,0,0],[300,0,0])
    # The host must enforce the same bound on a frame member.
    doc=from_geometry(FrameSpec()).model_dump(mode='json')
    with pytest.raises(NativeCoreError, match='radius'):
        run('project.geometry',{'document':doc,'changes':{'tube_overrides':{'seat_tube':definition.model_dump(mode='json')}}})


def test_reference_clears_last_override_in_atomic_edit():
    document=from_geometry(FrameSpec(tube_overrides={'top_tube':stock()}))
    updated=apply_project_changes(document,{'tube_overrides':{}},{})
    assert updated.geometry.tube_overrides == {}
    assert 'tube_overrides' not in updated.model_dump(mode='json')['geometry']


@pytest.mark.parametrize('kind,ends,expected', [
    ('round', [(20,20,1), (80,80,1)], 1),
    ('oval', [(30,50,.8), (60,90,1.2)], .48),
    # Width and height exchange order; the interior crossing has ratio 1.
    ('oval', [(20,60,.8), (60,20,1.5)], .8/3),
])
def test_continuous_wall_bound_taper_is_conservative(kind, ends, expected):
    from bikecraft.tubing import TubeOverride, resolve_tube
    definition = TubeOverride.model_validate({
        'stock_length_mm':100, 'source':'analytical study fixture',
        'stations':[{'s_mm':s, 'kind':kind, 'width_mm':w, 'height_mm':h, 'wall_mm':wall}
                    for s,(w,h,wall) in zip((0,100),ends)],
    })
    result = resolve_tube(definition,[0,0,0],[100,0,0])
    bound = result['minimum_section_wall_bound_mm']
    assert bound == pytest.approx(expected)
    assert result['continuous_envelope']['status'] == 'separated'
    # Independent ellipse support-plane witness, including intermediate stock
    # stations and changing principal-axis order. It is not a CAD loft test.
    for i in range(101):
        t = i/100
        width, height, wall = [a+(b-a)*t for a,b in zip(*ends)]
        a,b = width/2,height/2
        for j in range(180):
            angle = math.pi*j/180
            cs,sn = math.cos(angle),math.sin(angle)
            support_outer = math.hypot(a*cs,b*sn)
            support_inner = math.hypot((a-wall)*cs,(b-wall)*sn)
            assert bound <= support_outer-support_inner+1e-12


@pytest.mark.parametrize('kind, dimensions', [
    ('round', [(20,20,1), (80,80,1)]),
    ('oval', [(30,50,.8), (60,90,1.2)]),
])
def test_tapered_wall_bound_matches_native_for_trimmed_reversed_frame(kind, dimensions):
    definition = {'stock_length_mm':1200, 'trim_start_mm':50, 'reverse':True,
                  'source':'analytical study fixture', 'stations':[
                      {'s_mm':s,'kind':kind,'width_mm':width,'height_mm':height,'wall_mm':wall}
                      for s,(width,height,wall) in zip((0,1200),dimensions)
                  ]}
    spec = FrameSpec(tube_overrides={'top_tube':definition})
    reference = solve(spec)['tubing']['top_tube']
    native = run('frame.solve', {'document':from_geometry(spec).model_dump(mode='json')})['tubing']['top_tube']
    bound = reference['minimum_section_wall_bound_mm']
    assert native['minimum_section_wall_bound_mm'] == pytest.approx(bound)
    assert native['continuous_envelope'] == reference['continuous_envelope']
    assert native['stations'][0]['stock_s_mm'] > native['stations'][-1]['stock_s_mm']
    sections = [s['section'] for s in reference['stations']]
    axes = [section[key] for section in sections for key in ('width_mm','height_mm')]
    previous_bound = min(section['wall_mm'] for section in sections) * min(axes) / max(axes)
    assert bound > previous_bound
    if kind == 'round':
        assert bound == pytest.approx(1)


# --- Authored sections at the tube's nodes (#181) ---------------------------

def cs(at, kind, w, h, wall, r=0):
    return {'at': at, 'kind': kind, 'width_mm': w, 'height_mm': h, 'wall_mm': wall, 'corner_radius_mm': r}


AUTHORED = {
    # Straight: every preset in one tube, an extra station, varying wall.
    'straight': {'source': 'study', 'roll_deg': 10, 'material': 'titanium', 'centreline_stations': [
        cs(0, 'round', 31.8, 31.8, .9), cs(.25, 'rectangular', 32, 32, .8, 5), cs(.4, 'rectangular', 34, 28, .8, 5),
        cs(.5, 'oval', 36, 28, .7), cs(.8, 'aero', 30, 44, .9), cs(1, 'aero', 30, 44, 1)]},
    # A shape change through a bend.
    'bent': {'source': 'study', 'material': 'aluminium', 'centreline_stations': [
        cs(0, 'round', 38, 38, 1.2), cs(.5, 'oval', 40, 34, 1), cs(1, 'aero', 32, 50, 1)],
        'bends': [{'fraction': .5, 'offset_mm': 14, 'radius_mm': 300}]},
    # One preset, tapered wall: swept along one shape.
    'swept': {'source': 'study', 'centreline_stations': [
        cs(0, 'oval', 40, 30, 1), cs(.5, 'oval', 40, 30, 1), cs(1, 'oval', 40, 30, 1)]},
}


def authored_frame(case, role='down_tube'):
    spec = FrameSpec(tube_overrides={role: AUTHORED[case]})
    document = from_geometry(spec).model_dump(mode='json')
    return spec, document


@pytest.mark.parametrize('case', sorted(AUTHORED))
def test_authored_sections_native_matches_reference(case):
    spec, document = authored_frame(case)
    a = json.loads(json.dumps(solve(spec)))['tubing']['down_tube']
    b = run('frame.solve', {'document': document})['tubing']['down_tube']
    assert b['path']['length_mm'] == pytest.approx(a['path']['length_mm'], abs=1e-8)
    assert b['volume_mm3'] == pytest.approx(a['volume_mm3'], rel=1e-9)
    assert b['join'] == a['join']
    assert b.get('material') == a.get('material') == AUTHORED[case].get('material')
    assert (b.get('estimated_mass_g') is None) == (a.get('estimated_mass_g') is None) == ('material' not in AUTHORED[case])
    if 'material' in AUTHORED[case]:
        assert b['estimated_mass_g'] == pytest.approx(a['estimated_mass_g'], rel=1e-9)
    assert b.get('minimum_section_wall_sampled_mm') == pytest.approx(a.get('minimum_section_wall_sampled_mm'), abs=1e-9)
    assert len(b['sections']) == len(a['sections'])
    for x, y in zip(a['sections'], b['sections']):
        assert y['s_mm'] == pytest.approx(x['s_mm'], abs=1e-9)
        assert y['section']['kind'] == x['section']['kind']
        if x['section']['kind'] == 'blend':
            for key in ('outer', 'inner'):
                flat = lambda points: [c for point in points for c in point]
                assert flat(y['section'][key]) == pytest.approx(flat(x['section'][key]), abs=1e-9)
    # Stations sit at the declared fractions of the developed centreline, named by node.
    stations = AUTHORED[case]['centreline_stations']
    assert [s['node'] for s in b['stations']] == [
        {0: 'start', .5: 'middle', 1: 'end'}.get(s['at'], 'station') for s in stations]
    assert [s['s_mm'] for s in b['stations']] == pytest.approx([s['at'] * b['path']['length_mm'] for s in stations])
    assert b['station_reference'] == 'centreline'


def test_authored_join_reports_sweep_taper_and_blend_with_presets():
    straight = run('frame.solve', {'document': authored_frame('straight')[1]})['tubing']['down_tube']
    assert straight['join']['mode'] == 'loft'
    assert [(t['from_shape'], t['to_shape'], t['kind']) for t in straight['join']['transitions']] == [
        ('round', 'square', 'blend'), ('square', 'rectangular', 'taper'), ('rectangular', 'oval', 'blend'),
        ('oval', 'aero', 'blend'), ('aero', 'aero', 'taper')]
    assert all(plane['section']['kind'] == 'blend' for plane in straight['sections'])
    # The wall is nominal per station: the inner outline is the outer one less the wall on each side.
    start = straight['stations'][0]['section']
    assert max(math.hypot(*p) for p in start['outer']) == pytest.approx(15.9, abs=1e-9)
    assert max(math.hypot(*p) for p in start['inner']) == pytest.approx(15.0, abs=1e-9)
    assert straight['estimated_mass_g'] == pytest.approx(straight['volume_mm3'] * 4.51e-3, rel=1e-12)
    swept = run('frame.solve', {'document': authored_frame('swept')[1]})['tubing']['down_tube']
    assert swept['join'] == {'mode': 'sweep', 'transitions': [
        {**t, 'kind': 'constant'} for t in swept['join']['transitions']]}
    assert {plane['section']['kind'] for plane in swept['sections']} == {'oval'}
    assert swept.get('material') is None


@pytest.mark.parametrize('stations,message', [
    ([cs(0, 'round', 32, 32, 1), cs(.4, 'round', 32, 32, 1), cs(1, 'round', 32, 32, 1)],
     'Centreline stations need the start, middle and end nodes, in increasing order, and at most 13 more'),
    ([cs(0, 'round', 32, 32, 1), cs(.5, 'round', 32, 32, 1), cs(.3, 'round', 32, 32, 1), cs(1, 'round', 32, 32, 1)],
     'Centreline stations need the start, middle and end nodes'),
    ([cs(0, 'round', 32, 32, 1)] + [cs(i / 20, 'round', 32, 32, 1) for i in range(1, 20) if i != 10] +
     [cs(.5, 'round', 32, 32, 1), cs(1, 'round', 32, 32, 1)], None),
    ([cs(0, 'round', 32, 32, 1), cs(.5, 'aero', 32, 48, 16), cs(1, 'round', 32, 32, 1)],
     'Invalid tube section at station 2: a 16 mm wall leaves no bore in a 32 mm section; keep it under 16 mm'),
    ([cs(0, 'round', 32, 32, 16), cs(.5, 'round', 32, 32, 1), cs(1, 'round', 32, 32, 1)],
     'Invalid tube section at station 1: a 16 mm wall leaves no bore'),
    ([cs(0, 'round', 32, 32, 1), cs(.5, 'aero', 32, 32, 1), cs(1, 'round', 32, 32, 1)],
     'Invalid tube section at station 2: the chord must exceed the rear diameter by more than 0.1 mm'),
    ([cs(0, 'round', 32, 32, 1), cs(.5, 'rectangular', 32, 32, 1, 17), cs(1, 'round', 32, 32, 1)],
     'Invalid tube section at station 2: the corner radius must stay under 16 mm'),
    ([cs(0, 'round', 32, 32, 1), cs(.5, 'oval', 250, 32, 1), cs(1, 'round', 32, 32, 1)],
     'Invalid tube section at station 2: sizes must be positive and at most 200 mm'),
    ([cs(0, 'round', 32, 32, 1), cs(.49, 'rectangular', 40, 40, 1, 4), cs(.5, 'oval', 50, 30, 1), cs(1, 'round', 32, 32, 1)],
     'The shape change between stations 2 and 3 moves the outline 8.7 mm over 5.3 mm; place them at least 8.7 mm apart'),
    ([cs(0, 'round', 32, 32, 1), cs(.5, 'aero', 20, 40, 9), cs(1, 'round', 32, 32, 1)],
     "An aero section's bore no longer surrounds the tube axis; reduce its wall or its chord"),
])
def test_authored_sections_refuse_with_actionable_reasons(stations, message):
    base = from_geometry(FrameSpec()).model_dump(mode='json')
    changes = {'tube_overrides': {'top_tube': {'source': 'study', 'centreline_stations': stations}}}
    with pytest.raises(NativeCoreError) as native:
        run('project.geometry', {'document': base, 'changes': changes})
    if message is None:  # More than 16 stations.
        message = 'Centreline stations need the start, middle and end nodes'
    assert message in str(native.value)
    # The reference twin refuses the same profiles; Studio shows the native wording.
    with pytest.raises(ValueError):
        solve(FrameSpec(tube_overrides=changes['tube_overrides']))


def test_authored_profile_material_round_trip_and_legacy_unchanged():
    base = from_geometry(FrameSpec()).model_dump(mode='json')
    authored = AUTHORED['straight']
    edited = run('project.geometry', {'document': base, 'changes': {'tube_overrides': {'down_tube': authored}}})
    stored = edited['document']['geometry']['tube_overrides']['down_tube']
    assert stored == {**authored, 'bends': [], 'reverse': False, 'trim_start_mm': 0}
    reopened = run('project.geometry', {'document': json.loads(json.dumps(edited['document'])), 'changes': {}})
    assert reopened['document'] == edited['document']
    with pytest.raises(NativeCoreError, match='expected one of `steel`, `aluminium`, `titanium`, `carbon`'):
        run('project.geometry', {'document': base, 'changes': {'tube_overrides': {
            'down_tube': {**authored, 'material': 'bamboo'}}}})
    with pytest.raises(NativeCoreError, match='either stock stations or centreline stations'):
        run('project.geometry', {'document': base, 'changes': {'tube_overrides': {
            'down_tube': {**authored, 'stations': stock()['stations'], 'stock_length_mm': 1200}}}})
    # A stock profile written before #181 keeps its fields and reads as a stock reference.
    legacy = stock('oval')
    old = run('project.geometry', {'document': base, 'changes': {'tube_overrides': {'seat_tube': legacy}}})
    saved = old['document']['geometry']['tube_overrides']['seat_tube']
    assert not {'centreline_stations', 'material'} & set(saved)
    assert [s['s_mm'] for s in saved['stations']] == [0, 600, 1200] and saved['stock_length_mm'] == 1200
    tube = run('frame.solve', {'document': old['document']})['tubing']['seat_tube']
    assert tube['station_reference'] == 'stock' and all('node' not in s for s in tube['stations'])


def test_workshop_lists_centreline_tube_at_its_developed_length():
    _, document = authored_frame('bent')
    workshop = run('frame.workshop', {'document': document})
    down = next(m for m in workshop['cutlist']['members'] if m['id'] == 'down_tube')
    assert down['stock']['code'] == 'CUSTOM'
    assert down['stock']['length_mm'] == pytest.approx(down['developed_length_mm'], abs=1e-9)
    assert down['stock']['trim_start_mm'] == down['stock']['trim_end_mm'] == 0


def test_d_section_uses_the_same_closed_radial_loft_in_both_engines():
    spec = FrameSpec(tube_overrides={'down_tube': stock('d')})
    native = run('frame.solve', {'document': from_geometry(spec).model_dump(mode='json')})
    tube = native['tubing']['down_tube']
    assert tube['volume_mm3'] == pytest.approx(solve(spec)['tubing']['down_tube']['volume_mm3'])
    section = tube['stations'][0]['section']
    assert section['from_kind'] == section['to_kind'] == 'd'
    for ring, inset in [('outer', 0), ('inner', section['wall_mm'])]:
        points = section[ring]
        assert len(points) == 128
        # Flat base, elliptical crown, straight sides.
        assert points[88][1] == pytest.approx(-20 + inset)
        assert points[32][1] == pytest.approx(20 - inset)
        assert points[120][0] == pytest.approx(15 - inset)
        assert points[8][0] < 15 - inset
