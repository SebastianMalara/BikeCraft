"""Independent geometry and stock accounting witnesses for study tubing."""
import math

import pytest
from pydantic import ValidationError

from bikecraft.tubing import TubeOverride, resolve_tube


def stock(*, reverse=False, trim=0, bends=(), stations=None, length=500):
    if stations is None:
        stations = [
            dict(s_mm=0, kind='oval', width_mm=50, height_mm=30, wall_mm=2),
            dict(s_mm=length, kind='oval', width_mm=40, height_mm=20, wall_mm=2),
        ]
    return TubeOverride(stock_length_mm=length, trim_start_mm=trim, reverse=reverse,
                        source='Independent fixture', stations=stations, bends=list(bends))


def test_tapered_oval_volume_has_independent_closed_form():
    tube = resolve_tube(stock(length=100), [0, 0, 0], [100, 0, 0])
    # pi * integral_0^100 [(25-.05s)(15-.05s)-(23-.05s)(13-.05s)] ds
    expected = math.pi * 100 * ((25*15-23*13) + (20*10-18*8)) / 2
    assert tube['volume_mm3'] == pytest.approx(expected, rel=1e-9)
    assert tube['stations'][0]['section']['width_mm'] == 50
    assert tube['stations'][-1]['section']['width_mm'] == 40
    assert tube['source'] == 'Independent fixture'


def test_stock_trim_and_reversal_do_not_scale_material_stations():
    forward = resolve_tube(stock(trim=50), [0, 0, 0], [100, 0, 0])
    reverse = resolve_tube(stock(trim=50, reverse=True), [0, 0, 0], [100, 0, 0])
    assert [s['stock_s_mm'] for s in forward['stations']] == pytest.approx([50, 150])
    assert [s['stock_s_mm'] for s in reverse['stations']] == pytest.approx([450, 350])
    assert [s['section']['width_mm'] for s in forward['stations']] == pytest.approx([49, 47])
    assert [s['section']['width_mm'] for s in reverse['stations']] == pytest.approx([41, 43])
    assert forward['trim_end_mm'] == pytest.approx(350)
    assert reverse['trim_end_mm'] == pytest.approx(350)


def test_bend_length_and_material_cut_use_arc_not_chord():
    tube = resolve_tube(stock(bends=[dict(fraction=.5, offset_mm=100, radius_mm=50)]),
                        [0, 0, 0], [200, 0, 0])
    # The two 100-by-100 right triangles meet at 90 degrees; the fillet
    # removes 50 mm on each side and replaces those lengths with a quarter circle.
    expected = 2 * (math.hypot(100, 100) - 50) + 25 * math.pi
    assert tube['path']['length_mm'] == pytest.approx(expected)
    assert tube['stations'][-1]['stock_s_mm'] == pytest.approx(expected)
    assert tube['trim_end_mm'] == pytest.approx(500 - expected)
    segments = tube['path']['segments']
    assert [s['kind'] for s in segments] == ['line', 'arc', 'line']
    assert segments[1]['angle_rad'] == pytest.approx(math.pi / 2)
    assert segments[1]['radius_mm'] == 50
    mid_s = segments[1]['s0_mm'] + 25 * math.pi / 2
    middle = next(s for s in tube['sections'] if abs(s['s_mm'] - mid_s) < 1e-8)
    assert middle['origin_mm'] == pytest.approx([100, 0, -100 + 50 * (math.sqrt(2) - 1)])
    assert middle['tangent'] == pytest.approx([1, 0, 0], abs=1e-12)
    for left, right in zip(segments, segments[1:]):
        assert left['end_mm'] == pytest.approx(right['start_mm'])


def test_impossible_stock_and_bend_fail_instead_of_changing_dimensions():
    with pytest.raises(ValueError, match='stock|Stock'):
        resolve_tube(stock(length=100), [0, 0, 0], [101, 0, 0])
    with pytest.raises(ValueError, match='radius|Radius'):
        resolve_tube(stock(bends=[dict(fraction=.5, offset_mm=40, radius_mm=5)]),
                     [0, 0, 0], [200, 0, 0])
    with pytest.raises(ValidationError):
        stock(stations=[dict(s_mm=0, kind='oval', width_mm=20, height_mm=10, wall_mm=5),
                        dict(s_mm=500, kind='oval', width_mm=20, height_mm=10, wall_mm=5)])


def test_two_bends_keep_material_station_and_independent_total_length():
    stations = [dict(s_mm=s, kind='round', width_mm=30, height_mm=30, wall_mm=w)
                for s, w in [(0, .7), (200, 1.2), (600, .9)]]
    bends = [dict(fraction=1/3, offset_mm=50, radius_mm=40),
             dict(fraction=2/3, offset_mm=-50, radius_mm=40)]
    tube = resolve_tube(stock(length=600, trim=50, bends=bends, stations=stations),
                        [0, 0, 0], [300, 0, 0])
    angle = math.atan(.5) + math.pi / 4
    original_polyline = 2 * math.hypot(100, 50) + math.hypot(100, 100)
    expected = original_polyline - 4 * 40 * math.tan(angle / 2) + 2 * 40 * angle
    assert tube['path']['length_mm'] == pytest.approx(expected)
    assert [x['kind'] for x in tube['path']['segments']] == ['line', 'arc', 'line', 'arc', 'line']
    internal = next(s for s in tube['stations'] if abs(s['stock_s_mm'] - 200) < 1e-8)
    assert internal['s_mm'] == pytest.approx(150)
    assert internal['section']['wall_mm'] == pytest.approx(1.2)
    assert tube['trim_start_mm'] + tube['path']['length_mm'] + tube['trim_end_mm'] == pytest.approx(600)


@pytest.mark.asyncio
@pytest.mark.skipif(__import__('os').environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
async def test_piecewise_hollow_loft_revision_keeps_or_replaces_all_feature_ids(tmp_path):
    """Check the actual backend's joined features and native reopen, not just a plan."""
    import json
    import shutil
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.cad_updates import apply_revision, collect_map
    from bikecraft.solidcraft import decode_result
    from bikecraft.tubing_cad import loft_commands

    def make_plan(walls):
        sections = [dict(origin_mm=[0, 0, 100*i/(len(walls)-1)], axis_u=[1, 0, 0], axis_v=[0, 1, 0], tangent=[0, 0, 1],
                         section=dict(kind='round', width_mm=28.6, height_mm=28.6, wall_mm=w))
                    for i, w in enumerate(walls)]
        commands = [c for c in loft_commands('top_tube', {'sections': sections}) if c['command'] not in ('solid.loft', 'solid.move')]
        for i in range(len(walls)-1):
            params = dict(sections=[dict(sketch=f'top_tube_section_{j}', profiles=[0]) for j in (i, i+1)],
                          operation='new' if i == 0 else 'join', name=f'top_tube_loft_{i}')
            params.update({'body_name': 'top_tube'} if i == 0 else {'targets': ['top_tube']})
            commands.append(dict(command='solid.loft', params=params))
        commands.append(dict(command='solid.move', params=dict(name='top_tube_move', bodies=['top_tube'],
                                                               translate=[1, 2, 3])))
        return {'commands': commands}

    server = StdioServerParameters(command=shutil.which('solidcraft-cli'),
                                   args=['mcp', '--headless', '--allow-path', str(tmp_path)])
    async with stdio_client(server) as (rx, tx):
        async with ClientSession(rx, tx) as session:
            await session.initialize()
            async def call(tool, args):
                return decode_result(await session.call_tool(tool, args))
            await call('new_design', {'name': 'piecewise hollow revision'})
            first = make_plan([.9, .9, .6, .9, .9])
            first_path = tmp_path / 'plan.json'
            first_path.write_text(json.dumps(first))
            await call('batch', {'commands': first['commands'], 'verbose': False, 'rollback': True})
            initial = await collect_map(call, first, first_path)
            measured = await call('measure', {})
            # Exact integration of pi*(R²-(R-t)²) for the four linear wall spans.
            r = 14.3
            walls = [.9, .9, .6, .9, .9]
            expected = sum(math.pi*25*(r*(a+b) - (a*a+a*b+b*b)/3)
                           for a, b in zip(walls, walls[1:]))
            assert measured['body_count'] == 1
            assert measured['bodies'][0]['closed']
            assert measured['total']['volume_mm3'] == pytest.approx(expected, rel=5e-4)
            source = dict(plan=first, path=tmp_path, map=initial,
                          manifest={'document_sha256': 'fixture'}, manifest_sha256='fixture')
            second = make_plan([.9, .9, .7, .9, .9])
            second_path = tmp_path / 'plan2.json'
            second_path.write_text(json.dumps(second))
            report, updated = await apply_revision(call, source, second, second_path)
            assert report['preserved'] == ['top_tube']
            assert updated['bodies']['top_tube']['producer_id'] == initial['bodies']['top_tube']['producer_id']
            assert updated['bodies']['top_tube']['joins'] == initial['bodies']['top_tube']['joins']
            await call('save', {'path': str(tmp_path / 'updated.solidcraft')})
            await call('open', {'path': str(tmp_path / 'updated.solidcraft')})
            assert await collect_map(call, second, second_path) == updated
            changed_walls = [.9, .9, .7, .9, .9]
            changed_volume = sum(math.pi*25*(r*(a+b) - (a*a+a*b+b*b)/3)
                                 for a, b in zip(changed_walls, changed_walls[1:]))
            reopened = await call('measure', {})
            assert reopened['total']['volume_mm3'] == pytest.approx(changed_volume, rel=5e-4)
            assert reopened['bodies'][0]['kernel']['shells'] == 1
            assert reopened['bodies'][0]['bbox']['min'] == pytest.approx([-13.3, -12.3, 3], abs=.01)
            first_path.write_text(second_path.read_text())
            source.update(plan=second, map=updated)
            third = make_plan([.9, .7, .9])
            third_path = tmp_path / 'plan3.json'
            third_path.write_text(json.dumps(third))
            report, replaced = await apply_revision(call, source, third, third_path)
            assert report['replaced'] == ['top_tube']
            assert replaced['bodies']['top_tube']['producer_id'] != initial['bodies']['top_tube']['producer_id']
            assert [f['name'] for f in replaced['bodies']['top_tube']['joins']] == ['top_tube_loft_1', 'top_tube_move']


def test_cad_validation_rejects_wrong_volume_envelope_and_open_tube():
    from bikecraft.solidcraft import BuildValidationError, validate_custom_tubes
    tube = resolve_tube(stock(length=100), [0, 0, 0], [100, 0, 0])
    volume = math.pi * 100 * ((25*15-23*13) + (20*10-18*8)) / 2
    body = {'name': 'top_tube', 'closed': True, 'kernel': {'shells': 1}, 'volume_mm3': volume,
            'bbox': {'min': [0, -25, -15], 'max': [100, 25, 15]}}
    geometry = {'tubing': {'top_tube': tube}}
    assert validate_custom_tubes(geometry, {'bodies': [body]})[0]['passed']
    for changed in [dict(body, volume_mm3=volume*1.002),
                    dict(body, volume_mm3=float('nan')),
                    dict(body, closed=False),
                    dict(body, kernel={'shells': 2}),
                    dict(body, bbox={'min': [0, -25.3, -15], 'max': [100, 25, 15]})]:
        with pytest.raises(BuildValidationError):
            validate_custom_tubes(geometry, {'bodies': [changed]})


def test_oval_axis_reduction_is_not_a_normal_minimum_wall_guarantee():
    tube = resolve_tube(stock(length=100), [0, 0, 0], [100, 0, 0])
    section = tube['stations'][0]['section']
    assert section['wall_mm'] == 2
    # A point on the stated inner ellipse is less than 2 mm from an outer
    # ellipse point, so the minimum separation cannot be 2 mm everywhere.
    outer = [25*math.cos(math.radians(45)), 15*math.sin(math.radians(45))]
    inner = [23*math.cos(math.radians(43)), 13*math.sin(math.radians(43))]
    assert math.dist(outer, inner) < 1.95


def test_native_frame_uses_unscaled_oval_stock_and_independent_area():
    import json
    from pathlib import Path
    from bikecraft.native_runtime import run
    document = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
    tube_stock = stock(length=1200, trim=20).model_dump(mode='json')
    # Keep a constant ellipse so volume is independent of frame orientation.
    tube_stock['stations'][1].update(width_mm=50, height_mm=30)
    document['geometry']['tube_overrides'] = {'top_tube': tube_stock}
    result = run('frame.solve', {'document': document})
    tube = result['tubing']['top_tube']
    endpoints = result['tubes']['top_tube']
    length = math.dist(endpoints['start'], endpoints['end'])
    assert tube['path']['length_mm'] == pytest.approx(length, abs=1e-7)
    assert tube['volume_mm3'] == pytest.approx(math.pi * (25*15 - 23*13) * length, rel=1e-8)
    assert tube['stations'][0]['stock_s_mm'] == pytest.approx(20)
    assert tube['stations'][-1]['stock_s_mm'] == pytest.approx(20 + length)
    assert tube['trim_end_mm'] == pytest.approx(1200 - 20 - length)
    assert tube['source'] == 'Independent fixture'


def test_native_two_bends_preserve_unscaled_internal_butting_station():
    import json
    from pathlib import Path
    from bikecraft.native_runtime import run
    document = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
    stations = [dict(s_mm=s, kind='round', width_mm=30, height_mm=30, wall_mm=w)
                for s, w in [(0, .7), (200, 1.2), (1200, .9)]]
    bends = [dict(fraction=1/3, offset_mm=50, radius_mm=40),
             dict(fraction=2/3, offset_mm=-50, radius_mm=40)]
    document['geometry']['tube_overrides'] = {'top_tube': stock(length=1200, trim=20,
                                                                stations=stations, bends=bends).model_dump(mode='json')}
    result = run('frame.solve', {'document': document})
    tube, endpoints = result['tubing']['top_tube'], result['tubes']['top_tube']
    d = math.dist(endpoints['start'], endpoints['end']) / 3
    angle = math.atan(50/d) + math.atan(100/d)
    expected = 2*math.hypot(d, 50) + math.hypot(d, 100) - 160*math.tan(angle/2) + 80*angle
    assert tube['path']['length_mm'] == pytest.approx(expected, abs=1e-7)
    assert [x['kind'] for x in tube['path']['segments']] == ['line', 'arc', 'line', 'arc', 'line']
    station = next(x for x in tube['stations'] if abs(x['stock_s_mm'] - 200) < 1e-7)
    assert station['s_mm'] == pytest.approx(180)
    assert station['section']['wall_mm'] == pytest.approx(1.2)



def test_analytic_rounded_rectangle_and_teardrop_areas():
    rounded_stations = [dict(s_mm=s, kind='rectangular', width_mm=36, height_mm=44,
                             wall_mm=1, corner_radius_mm=4) for s in (0, 100)]
    rounded = resolve_tube(stock(length=100, stations=rounded_stations), [0, 0, 0], [100, 0, 0])
    rounded_area = (36*44 - (4-math.pi)*4**2) - (34*42 - (4-math.pi)*3**2)
    assert rounded['volume_mm3'] == pytest.approx(rounded_area*100, rel=1e-8)
    aero_stations = [dict(s_mm=s, kind='aero', width_mm=30, height_mm=40,
                          wall_mm=1) for s in (0, 100)]
    aero = resolve_tube(stock(length=100, stations=aero_stations), [0, 0, 0], [100, 0, 0])
    outer_area = 225*math.pi - 225*math.acos(3/5) + 300
    assert aero['volume_mm3'] == pytest.approx(outer_area*(1-(14/15)**2)*100, rel=1e-8)


@pytest.mark.parametrize('kind,width,height,corner,area', [
    ('rectangular', 36, 44, 4, (36*44-(4-math.pi)*16)-(34*42-(4-math.pi)*9)),
    ('aero', 30, 40, 0, (225*math.pi-225*math.acos(3/5)+300)*(1-(14/15)**2)),
])
def test_native_analytic_section_volume_matches_closed_form(kind, width, height, corner, area):
    import json
    from pathlib import Path
    from bikecraft.native_runtime import run
    document = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
    stations = [dict(s_mm=s, kind=kind, width_mm=width, height_mm=height,
                     wall_mm=1, corner_radius_mm=corner) for s in (0, 1200)]
    document['geometry']['tube_overrides'] = {'top_tube': stock(length=1200, stations=stations).model_dump(mode='json')}
    result = run('frame.solve', {'document': document})
    endpoints = result['tubes']['top_tube']
    length = math.dist(endpoints['start'], endpoints['end'])
    assert result['tubing']['top_tube']['volume_mm3'] == pytest.approx(area*length, rel=1e-8)


@pytest.mark.parametrize('axis,angle', [([0, 0, 1], 0), ([1, 0, 0], 180),
                                       ([1/math.sqrt(3)]*3, 180),
                                       ([1/math.sqrt(14), 2/math.sqrt(14), 3/math.sqrt(14)], 67)])
def test_local_cad_placement_reconstructs_world_frame(axis, angle):
    from bikecraft.tubing_cad import _local_placement
    def rotate(vector, direction, degrees):
        radians = math.radians(degrees)
        c, s = math.cos(radians), math.sin(radians)
        cross = [direction[1]*vector[2]-direction[2]*vector[1],
                 direction[2]*vector[0]-direction[0]*vector[2],
                 direction[0]*vector[1]-direction[1]*vector[0]]
        dot = sum(a*b for a, b in zip(direction, vector))
        return [c*x+s*y+(1-c)*dot*z for x, y, z in zip(vector, cross, direction)]
    basis = [rotate(v, axis, angle) for v in ([1, 0, 0], [0, 1, 0], [0, 0, 1])]
    station = dict(origin_mm=[23, -7, 51], axis_u=basis[0], axis_v=basis[1], tangent=basis[2])
    origin, local, restored_axis, restored_angle = _local_placement(station)
    for index, direction in enumerate(basis):
        expected = [float(i == index) for i in range(3)]
        assert local(direction) == pytest.approx(expected, abs=1e-10)
        assert rotate(expected, restored_axis, restored_angle) == pytest.approx(direction, abs=1e-10)
    vector = [3, -4, 8]
    world = [sum(x*y for x, y in zip(row, vector)) for row in zip(*basis)]
    assert rotate(local(world), restored_axis, restored_angle) == pytest.approx(world, abs=1e-10)
    assert origin == [23, -7, 51]


def test_reopened_custom_body_matches_by_geometry_and_requires_one_shell():
    from bikecraft.solidcraft import BuildValidationError, validate_step_roundtrip
    body = {'name': 'top_tube', 'closed': True, 'kernel': {'shells': 1}, 'volume_mm3': 12000,
            'bbox': {'min': [0, -20, -15], 'max': [100, 20, 15]}}
    source = {'bodies': [body]}
    renamed = dict(body, name='Imported STEP body')
    result = validate_step_roundtrip(source, {'bodies': [renamed]}, single_shell_bodies={'top_tube'})
    assert result['body_checks'][0]['step_body'] == 'Imported STEP body'
    with pytest.raises(BuildValidationError):
        validate_step_roundtrip(source, {'bodies': [dict(renamed, kernel={'shells': 2})]},
                                single_shell_bodies={'top_tube'})


def _independent_ellipse_gap(width, height, wall):
    """Numerical support-gap minimization, independent of the closed-form result."""
    a, b = width / 2, height / 2
    def gap(theta):
        c, s = math.cos(theta), math.sin(theta)
        return math.hypot(a*c, b*s) - math.hypot((a-wall)*c, (b-wall)*s)
    # Golden-section search; for these fixtures the minimum is unique in the quadrant.
    lo, hi = 0., math.pi/2
    for _ in range(120):
        x = lo + (hi-lo)*.3819660112501051
        y = hi - (hi-lo)*.3819660112501051
        if gap(x) < gap(y): hi = y
        else: lo = x
    return min(gap(0), gap(math.pi/2), gap((lo+hi)/2))


@pytest.mark.parametrize('width,height,wall', [(36,26,.8), (50,30,2), (30,50,2), (40,40,1), (200,4,1)])
def test_exact_ellipse_section_distance_against_independent_minimization(width, height, wall):
    from bikecraft.tubing import _elliptic_wall_minimum
    assert _elliptic_wall_minimum(width, height, wall) == pytest.approx(
        _independent_ellipse_gap(width, height, wall), abs=1e-10)


def test_exact_oval_distance_tracks_rotated_sections_but_not_varying_or_nonplanar_profile():
    sections = [dict(s_mm=s, kind='oval', width_mm=36, height_mm=26, wall_mm=.8) for s in (0,500)]
    curved_stock = stock(length=500, stations=sections,
                         bends=[dict(fraction=.5, offset_mm=25, radius_mm=80)])
    curved_stock.roll_deg = 37
    curved = resolve_tube(curved_stock, [0,0,0], [400,0,0])
    expected = _independent_ellipse_gap(36,26,.8)
    assert curved['minimum_section_wall_exact_mm'] == pytest.approx(expected, abs=1e-10)
    assert all(section['section']['minimum_wall_exact_mm'] == pytest.approx(expected, abs=1e-10)
               for section in curved['sections'])
    assert curved['sections'][0]['axis_v'] != curved['sections'][-1]['axis_v']
    assert curved['minimum_section_wall_bound_mm'] <= expected < .8
    for roll in (0, 90, 180):
        curved_stock.roll_deg = roll
        rotated = resolve_tube(curved_stock, [0,0,0], [400,0,0])
        assert rotated['minimum_section_wall_exact_mm'] == pytest.approx(expected, abs=1e-10)
    varied = [dict(section) for section in sections]
    varied[-1]['width_mm'] = 35
    assert resolve_tube(stock(length=500, stations=varied), [0,0,0], [400,0,0])['minimum_section_wall_exact_mm'] is None
    nonplanar = resolve_tube(stock(length=500, stations=sections), [0,0,0], [400,10,0])
    assert nonplanar['minimum_section_wall_exact_mm'] is None
    assert nonplanar['minimum_lateral_wall_mm'] is None
    assert nonplanar['minimum_lateral_wall_bound_mm'] is None
    assert all('minimum_wall_exact_mm' not in s['section'] for s in nonplanar['sections'])


def test_single_fillet_exact_3d_gap_against_independent_sweep_points():
    stations = [dict(s_mm=s, kind='oval', width_mm=36, height_mm=26, wall_mm=.8) for s in (0,500)]
    profile = stock(length=500, trim=12, reverse=True, stations=stations,
                    bends=[dict(fraction=.5, offset_mm=25, radius_mm=80)])
    profile.roll_deg = 37
    tube = resolve_tube(profile, [0,0,0], [400,0,0])
    expected = _independent_ellipse_gap(36, 26, .8)
    assert tube['minimum_lateral_wall_mm'] == pytest.approx(expected, abs=1e-10)
    assert tube['continuous_envelope']['status'] == 'separated'

    # Independently parameterize the symmetric circular fillet and its legs.
    # The vertex is (200,-25) in XZ and the circle centre lies above it.
    alpha = math.atan2(25, 200)
    centre_z = -25 + 80 / math.cos(alpha)
    arc = [(200 + 80*math.sin(t), centre_z - 80*math.cos(t), t)
           for t in (-alpha, -alpha + 1e-5, -alpha/2, 0, alpha/2, alpha - 1e-5, alpha)]
    poses = [(0,0,-alpha), (arc[0][0]/2,arc[0][1]/2,-alpha), *arc,
             ((400+arc[-1][0])/2,arc[-1][1]/2,alpha), (400,0,alpha)]
    roll = math.radians(37)

    def perimeter(pose, wall):
        x, z, heading = pose
        for j in range(64):
            angle = j * math.tau / 64
            a, b = (18-wall)*math.cos(angle), (13-wall)*math.sin(angle)
            y = a*math.cos(roll) - b*math.sin(roll)
            v = a*math.sin(roll) + b*math.cos(roll)
            yield (x-v*math.sin(heading), y, z+v*math.cos(heading))

    outside = [list(perimeter(pose, 0)) for pose in poses]
    inside = [list(perimeter(pose, .8)) for pose in poses]
    cross_station = min(math.dist(a, b) for i, section in enumerate(outside)
                        for j, other in enumerate(inside) if i != j for a in section for b in other)
    assert cross_station > expected
    middle = len(poses) // 2
    same_station = min(math.dist(a, b) for a in outside[middle] for b in inside[middle])
    assert same_station == pytest.approx(expected, abs=.02)

    profile.bends[0].offset_mm *= -1
    opposite = resolve_tube(profile, [0,0,0], [400,0,0])
    assert opposite['minimum_lateral_wall_mm'] == pytest.approx(expected, abs=1e-10)


def test_monotone_s_bend_exact_gap_against_independent_sections_and_cross_station_pairs():
    # Start and end tangents are horizontal. The middle tangent heads up
    # by 30°, giving two opposite turns with a 70 mm centreline radius.
    angle = math.pi / 6
    radius = 70
    dx, dz = 160 * math.cos(angle), 160 * math.sin(angle)
    corners = [(100, 0), (100 + dx, dz)]
    chord = math.hypot(400, dz)
    bends = [dict(fraction=(400*x + dz*z) / chord**2,
                  offset_mm=(dz*x - 400*z) / chord, radius_mm=radius)
             for x, z in corners]
    stations = [dict(s_mm=s, kind='oval', width_mm=36, height_mm=26, wall_mm=.8) for s in (0,600)]
    profile = stock(length=600, trim=12, reverse=True, stations=stations, bends=bends)
    profile.roll_deg = -28
    tube = resolve_tube(profile, [0,0,0], [400,0,dz])
    expected = _independent_ellipse_gap(36, 26, .8)
    assert tube['minimum_lateral_wall_mm'] == pytest.approx(expected, abs=1e-10)
    assert tube['continuous_envelope']['status'] == 'separated'
    arcs = [s for s in tube['path']['segments'] if s['kind'] == 'arc']
    assert arcs[0]['normal'] == pytest.approx([0, -1, 0])
    assert arcs[1]['normal'] == pytest.approx([0, 1, 0])

    # Build both arc poses directly from the nominal tangent geometry.
    trim = radius * math.tan(angle/2)
    x1 = corners[0][0] - trim
    x2 = corners[1][0] - trim*math.cos(angle) + radius*math.sin(angle)
    z2 = dz - trim*math.sin(angle) - radius*math.cos(angle)
    headings = (0, 1e-5, angle/2, angle-1e-5, angle)
    first = [(x1 + radius*math.sin(h), radius*(1-math.cos(h)), h) for h in headings]
    second = [(x2 - radius*math.sin(h), z2 + radius*math.cos(h), h) for h in reversed(headings)]
    poses = [(0,0,0), *first, *second, (400,dz,0)]

    def samples(pose, wall):
        x, z, heading = pose
        roll = math.radians(-28)
        for i in range(64):
            azimuth = i * math.tau / 64
            a, b = (18-wall)*math.cos(azimuth), (13-wall)*math.sin(azimuth)
            u = a*math.cos(roll) - b*math.sin(roll)
            v = a*math.sin(roll) + b*math.cos(roll)
            yield (x-v*math.sin(heading), u, z+v*math.cos(heading))

    outside = [list(samples(pose, 0)) for pose in poses]
    inside = [list(samples(pose, .8)) for pose in poses]
    assert min(math.dist(a, b) for i, ring in enumerate(outside)
               for j, other in enumerate(inside) if i != j for a in ring for b in other) > expected
    assert min(math.dist(a, b) for a in outside[3] for b in inside[3]) == pytest.approx(expected, abs=.02)


@pytest.mark.parametrize('kind,corner', [('rectangular',0), ('rectangular',4), ('aero',0)])
@pytest.mark.parametrize('curved', [False, True])
def test_nonelliptic_wall_bound_against_independent_oblique_pair(kind, corner, curved):
    rectangle = kind == 'rectangular'
    length = 160
    stations = [
        dict(s_mm=s, kind=kind, wall_mm=1, corner_radius_mm=corner,
             width_mm=38 + .5*s if rectangle else 26,
             height_mm=26 if rectangle else 36 + .5*s)
        for s in (0,length)
    ]
    bends = [dict(fraction=.5, offset_mm=8, radius_mm=120)] if curved else []
    # Reversal flips the growth on the first leg. The closest pair of its
    # outer and inner flat-side (rectangle) or disk-bottom (aero) lines
    # has an axial offset of -slope / (1+slope²) from the outer point.
    profile = stock(length=length, trim=12, reverse=True, stations=stations, bends=bends)
    profile.roll_deg = 29
    tube = resolve_tube(profile, [0,0,0], [100,0,0])
    s = 15.
    slope = .25
    t = s - slope / (1 + slope**2)
    def nominal_radius(station):
        return ((38 if rectangle else 36) + .5*(length-12-station))/2
    pair = math.hypot(t-s, nominal_radius(s) - (nominal_radius(t)-1))
    assert pair == pytest.approx(1/math.hypot(1,slope), abs=1e-12)

    # Rectangle changes only in half-width. For aero the conservative
    # inner-tip derivative includes both the centre and tip travel.
    lipschitz = .25 if rectangle else .75
    if curved:
        extent = math.hypot(59-corner, 13-corner)+corner if rectangle else 58
        rate = 50/math.hypot(50,8)*(1-extent/120)
        divisor = 1 + 2*lipschitz/rate
        assert max(s,t) < math.hypot(50,8) - 120*8/50
    else:
        divisor = math.hypot(1, lipschitz)
    bound = tube['minimum_lateral_wall_bound_mm']
    assert tube['continuous_envelope']['status'] == 'separated'
    assert tube['minimum_lateral_wall_mm'] is None
    assert bound == pytest.approx(1/divisor, abs=1e-10)
    assert 0 < bound <= pair + 1e-12 < tube['minimum_section_wall_bound_mm']


@pytest.mark.parametrize('reverse', [False, True])
def test_curved_variable_oval_bound_against_cross_station_wall_pair(reverse):
    stations = [dict(s_mm=s, kind='oval', width_mm=width, height_mm=width-.2, wall_mm=wall)
                for s, width, wall in [(0,100,1.2), (20,40,1), (140,100,1), (160,180,2)]]
    bends = [dict(fraction=.5, offset_mm=8, radius_mm=110)]
    endpoints = ([0,0,0], [100,0,0])
    length = resolve_tube(stock(length=160, stations=stations, bends=bends), *endpoints)['path']['length_mm']
    trim = 160 - 30 - length if reverse else 30
    profile = stock(length=160, trim=trim, reverse=reverse, stations=stations, bends=bends)
    profile.roll_deg = 31
    tube = resolve_tube(profile, *endpoints)
    bound = tube['minimum_lateral_wall_bound_mm']
    # The cut lies wholly in the middle raw interval. Radius/extent safety
    # still includes the widest outer section in the original stock.
    slope = .25
    rate = 50 / math.hypot(50, 8) * (1 - 90/110)
    expected = (39.8/40) / (1 + 2*slope/rate)
    assert bound == pytest.approx(expected, abs=1e-10)
    assert tube['minimum_lateral_wall_mm'] is None
    assert tube['continuous_envelope']['status'] == 'separated'

    # In the first tangent leg the two positive major-axis meridians
    # are parallel lines of slope ±0.25, with radial intercept gap 1.
    # Construct their perpendicular pair at two actual cut stations.
    s = 15.
    signed_slope = -slope if reverse else slope
    t = s + signed_slope / (1 + slope**2)
    assert max(s, t) < math.hypot(50,8) - 110*8/50
    outer_u = (40 + .5*((160-trim-s if reverse else trim+s)-20))/2
    inner_u = (40 + .5*((160-trim-t if reverse else trim+t)-20))/2 - 1
    pair_distance = math.hypot(s-t, outer_u-inner_u)
    assert pair_distance == pytest.approx(1/math.hypot(1, slope), abs=1e-12)
    assert 0 < bound < pair_distance < tube['minimum_section_wall_bound_mm']


def test_rounded_reverse_knots_cannot_certify_a_constant_section():
    bends = [dict(fraction=.3, offset_mm=15, radius_mm=70),
             dict(fraction=.65, offset_mm=-10, radius_mm=80)]
    endpoints = ([0,0,0], [400,0,0])
    length = resolve_tube(stock(length=600, bends=bends), *endpoints)['path']['length_mm']
    stations = [dict(s_mm=s, kind='round', width_mm=30, height_mm=30, wall_mm=wall)
                for s, wall in [(0,1), (1e-16,.5), (2e-16,1), (length,1)]]
    tube = resolve_tube(stock(length=length, reverse=True, stations=stations, bends=bends), *endpoints)
    assert len(tube['stations']) == 2
    assert tube['minimum_section_wall_exact_mm'] is None
    assert tube['minimum_lateral_wall_mm'] is None
    assert 0 < tube['minimum_lateral_wall_bound_mm'] < 1e-14


def test_exact_oval_minimum_native_matches_reference_with_changing_tangent():
    import json
    from pathlib import Path
    from bikecraft.native_runtime import run
    document = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
    stations = [dict(s_mm=s, kind='oval', width_mm=36, height_mm=26, wall_mm=.8) for s in (0,1200)]
    profile = stock(length=1200, stations=stations,
                    bends=[dict(fraction=.5, offset_mm=25, radius_mm=80)])
    profile.roll_deg = 37
    document['geometry']['tube_overrides'] = {'top_tube':profile.model_dump(mode='json')}
    native = run('frame.solve', {'document':document})
    tube = native['tubing']['top_tube']
    endpoints = native['tubes']['top_tube']
    reference = resolve_tube(profile, endpoints['start'], endpoints['end'])
    expected = _independent_ellipse_gap(36,26,.8)
    assert tube['minimum_section_wall_exact_mm'] == pytest.approx(expected, abs=1e-10)
    assert tube['minimum_section_wall_exact_mm'] == pytest.approx(reference['minimum_section_wall_exact_mm'], abs=1e-10)
    assert tube['minimum_lateral_wall_mm'] == pytest.approx(expected, abs=1e-10)
    assert tube['minimum_lateral_wall_mm'] == pytest.approx(reference['minimum_lateral_wall_mm'], abs=1e-10)
    assert [x['section']['minimum_wall_exact_mm'] for x in tube['stations']] == pytest.approx(
        [x['section']['minimum_wall_exact_mm'] for x in reference['stations']], abs=1e-10)
    for roll in (0, 90):
        document['geometry']['tube_overrides']['top_tube']['roll_deg'] = roll
        rotated = run('frame.solve', {'document':document})['tubing']['top_tube']
        assert rotated['minimum_section_wall_exact_mm'] == pytest.approx(expected, abs=1e-10)
    document['geometry']['tube_overrides']['top_tube']['stations'][1]['width_mm'] = 35
    varying = run('frame.solve', {'document':document})['tubing']['top_tube']
    assert varying['minimum_section_wall_exact_mm'] is None
    assert varying['minimum_lateral_wall_mm'] is None
    assert all('minimum_wall_exact_mm' in station['section'] for station in varying['stations'])


# --- Authored sections (#181) -----------------------------------------------

def _fine_teardrop(profile, count=400000):
    """The analytic teardrop as a dense polygon: arc, then the two tangents to the tip."""
    (cx, cy), (sx, sy) = profile['center'], profile['start']
    radius, start = math.hypot(sx - cx, sy - cy), math.atan2(sy - cy, sx - cx)
    sweep = math.radians(profile['sweep_deg'])
    arc = [(cx + radius * math.cos(start + sweep * i / count), cy + radius * math.sin(start + sweep * i / count))
           for i in range(count + 1)]
    return arc + [tuple(profile['tip'])]


@pytest.mark.parametrize('reverse', [False, True])
def test_curved_teardrop_volume_matches_pappus(reverse):
    """Each Simpson window integrates on the segment holding its midpoint: a
    teardrop's off-axis centroid on a bend used to take the neighbouring
    segment's curvature correction at the window ends (about 5e-5 too large)."""
    from bikecraft.native_runtime import run
    from bikecraft.models import FrameSpec
    from bikecraft.section_loft import area_centroid, pieces
    from bikecraft.specifications import from_geometry
    custom = {'stock_length_mm': 900, 'trim_start_mm': 20, 'reverse': reverse, 'roll_deg': 25, 'source': 'witness',
              'stations': [dict(s_mm=s, kind='aero', width_mm=32, height_mm=50, wall_mm=1) for s in (0, 900)],
              'bends': [dict(fraction=.35, offset_mm=18, radius_mm=150), dict(fraction=.7, offset_mm=-12, radius_mm=120)]}
    spec = FrameSpec(tube_overrides={'down_tube': custom})
    document = from_geometry(spec).model_dump(mode='json')
    for tube in (run('frame.solve', {'document': document})['tubing']['down_tube'],
                 resolve_tube(TubeOverride.model_validate(custom), *_down_ends(spec))):
        plane = tube['sections'][0]
        outer, inner = (area_centroid(_fine_teardrop(plane['section']['analytic_profile'][key])) for key in ('outer', 'inner'))
        area = outer[0] - inner[0]
        centroid = [(outer[0] * o - inner[0] * i) / area for o, i in zip(outer[1], inner[1])]
        expected = 0.
        for piece in pieces(tube):
            first, last = tube['sections'][piece['first']], tube['sections'][piece['last']]
            if piece['mode'] == 'ruled':
                expected += area * (last['s_mm'] - first['s_mm'])
                continue
            assert piece['mode'] == 'revolve'
            world = [o + centroid[0] * u + centroid[1] * v
                     for o, u, v in zip(first['origin_mm'], first['axis_u'], first['axis_v'])]
            q = [w - c for w, c in zip(world, piece['center_mm'])]
            axial = sum(a * b for a, b in zip(q, piece['normal']))
            expected += area * math.sqrt(sum(x * x for x in q) - axial * axial) * piece['angle_rad']
        assert len([p for p in pieces(tube) if p['mode'] == 'revolve']) == 2
        assert tube['volume_mm3'] == pytest.approx(expected, rel=2e-9)


def _down_ends(spec):
    from bikecraft.geometry import solve
    solved = solve(spec)
    return solved['tubing']['down_tube']['path']['points'][0], solved['tubing']['down_tube']['path']['points'][-1]


def test_straight_shape_change_volume_matches_ruled_simpson_and_side_drawing():
    """A straight run of mixed presets: the ruled loft between station polygons
    is the solid, so Simpson on the point-wise mean polygon is exact."""
    from bikecraft.drawing import draw_frame
    from bikecraft.geometry import solve
    from bikecraft.models import FrameSpec
    from bikecraft.section_loft import plan_body, sampled_volume
    def cs(at, kind, w, h, wall, r=0):
        return dict(at=at, kind=kind, width_mm=w, height_mm=h, wall_mm=wall, corner_radius_mm=r)
    custom = {'source': 'witness', 'roll_deg': 15, 'centreline_stations': [
        cs(0, 'round', 38, 38, 1.2), cs(.3, 'rectangular', 36, 36, 1, 6), cs(.5, 'oval', 44, 30, .9),
        cs(.75, 'aero', 30, 48, 1), cs(1, 'round', 34, 34, 1.4)]}
    spec = FrameSpec(tube_overrides={'down_tube': custom})
    solved = solve(spec)
    tube = solved['tubing']['down_tube']
    body = plan_body('down_tube', tube, {'min': [0, 0, 0], 'max': [1, 1, 1]})
    assert {piece['mode'] for piece in body['pieces']} == {'ruled'}
    assert all(piece.get('linear') for piece in body['pieces'])
    assert sampled_volume(body) == pytest.approx(tube['volume_mm3'], rel=1e-12)
    # The side view projects the same outline planes.
    svg = draw_frame(spec, 'side', geometry=solved)
    group = svg.split('<g data-tube="down_tube">', 1)[1].split('</g>', 1)[0]
    pairs = __import__('re').findall(r'(-?[\d.]+),(-?[\d.]+)', group.split('d="', 1)[1].split('"', 1)[0])
    xs, ys = [float(x) for x, _ in pairs], [float(y) for _, y in pairs]
    from bikecraft._reference_geometry import ground_scene
    keys = ('wheels', 'front_end', 'seating', 'drivetrain', 'brakes', 'accessories', 'fenders', 'pump', 'rack', 'cables', 'cargo')
    grounded = ground_scene(solved, dict.fromkeys(keys), pitch=None)[0]['tubing']['down_tube']
    projected = [(o[0] + u * a[0] + v * b[0], -(o[2] + u * a[2] + v * b[2]))
                 for plane in grounded['sections'] for o, a, b in [(plane['origin_mm'], plane['axis_u'], plane['axis_v'])]
                 for u, v in plane['section']['outer']]
    assert min(xs) == pytest.approx(min(p[0] for p in projected), abs=.001)
    assert max(xs) == pytest.approx(max(p[0] for p in projected), abs=.001)
    assert min(ys) == pytest.approx(min(p[1] for p in projected), abs=.001)
    assert max(ys) == pytest.approx(max(p[1] for p in projected), abs=.001)
