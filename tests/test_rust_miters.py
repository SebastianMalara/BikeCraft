"""Numerical witnesses for the finite, variable-wall manufacturing study."""
from copy import deepcopy
import json
from math import atan2, cos, degrees, dist, hypot, pi, sin
from pathlib import Path
import xml.etree.ElementTree as ET

import pytest

from bikecraft import native_runtime


FIXTURES = Path(__file__).parent / 'fixtures/core_contract/v1'
SVG = '{http://www.w3.org/2000/svg}'


def fixture(name):
    return json.loads((FIXTURES / f'{name}.json').read_text())


def solve(document, joint, **options):
    return native_runtime.run('frame.miter', {'document':document, 'joint':joint, **options})


def add(a, b):
    return [x + y for x, y in zip(a, b, strict=True)]


def scale(a, s):
    return [x * s for x in a]


def test_miter_taper_against_numerical_surface_and_butting():
    result = solve(fixture('road'), 'top_head', head_diameters_mm=[55, 48])
    source, target = result['source'], result['target']
    start, end = target['start_mm'], target['end_mm']
    axis = scale(add(end, scale(start, -1)), 1 / dist(start, end))
    lower, upper = [v/2 for v in target['outside_diameters_mm']]
    stations = source['wall_stations_from_joint_mm']
    assert result['status'] == 'lateral_contact'
    assert target['diameter_basis'] == 'explicit_analysis_input'
    changed_wall = False
    for i in range(0, 720, 45):
        angle = i * pi / 360
        radial = add(scale(source['seam_direction'], cos(angle)),
                     scale(source['quarter_turn_direction'], sin(angle)))
        for side in ('outer','inner'):
            def point_and_residual(s):
                w = 0.
                if side == 'inner':
                    (a,w0),(b,w1) = next((p,q) for p,q in zip(stations, stations[1:]) if p[0] <= s <= q[0])
                    w = w0 + (w1-w0) * ((s-a)/(b-a))
                point = add(add(source['origin_mm'], scale(source['inward_axis'], s)),
                            scale(radial, source['diameter_mm']/2 - w))
                station = sum((v - o)*e for v,o,e in zip(point,start,axis,strict=True))
                projection = add(start, scale(axis, station))
                return point, dist(point,projection) - (lower + (upper-lower)*station/dist(start,end)), w
            lo, hi = 0., 80.
            assert point_and_residual(lo)[1] < 0 < point_and_residual(hi)[1]
            for _ in range(52):
                mid = (lo + hi)/2
                if point_and_residual(mid)[1] <= 0:
                    lo = mid
                else:
                    hi = mid
            actual = result['samples'][i][side]
            assert actual['axial_mm'] == pytest.approx((lo+hi)/2, abs=1e-8)
            point, _, wall = point_and_residual((lo+hi)/2)
            assert actual['point_mm'] == pytest.approx(point, abs=1e-8)
            if side == 'inner' and abs(wall-stations[0][1]) > 0.01:
                changed_wall = True
    assert changed_wall


@pytest.mark.parametrize('case,span,depths', [
    ('road', 532.616842699, (2.914399045, 16.503507283)),
    ('bent_seat', 551.463127771, (2.916016345, 16.136317252)),
])
def test_rear_top_tube_miter_uses_finite_upper_seat_section(case, span, depths):
    doc = fixture(case)
    doc['geometry']['tube_overrides'] = {'top_tube': {
        'source':'Round workshop witness', 'stock_length_mm':650,
        'stations':[{'s_mm':s,'kind':'round','width_mm':28,'height_mm':28,'wall_mm':.8}
                    for s in (0,650)],
    }}
    baseline = native_runtime.run('frame.solve', {'document':doc})
    assert solve(doc, 'top_seat')['status'] == 'lateral_contact'
    doc['geometry']['seat_joint_inset'] = 0
    assert solve(doc, 'top_seat')['status'] == 'incomplete'
    doc['geometry']['seat_joint_inset'] = 25
    miter = solve(doc, 'top_seat', template_format='dxf')
    source, target = miter['source'], miter['target']
    assert miter['status'] == 'lateral_contact'
    assert miter['missing_generators'] == miter['end_contact_generators'] == 0
    assert miter['template_export']['format'] == 'dxf'
    assert source['center_to_center_mm'] == pytest.approx(span, abs=1e-7)
    assert miter['outer_depth_range_mm'] == pytest.approx(depths, abs=.003)
    assert dist(source['origin_mm'], target['end_mm']) == pytest.approx(25)
    assert target['end_mm'] == baseline['points']['seat_top']
    workshop = native_runtime.run('frame.workshop', {'document':doc})
    datums = {row['id']:row['point_mm'] for row in workshop['fixture']['points']}
    assert datums['top_seat_joint'] == source['origin_mm']
    assert datums['seat_top'] == target['end_mm']
    top = next(row for row in workshop['cutlist']['members'] if row['id'] == 'top_tube')
    assert top['finished'] is not None
    doc['geometry']['tube_overrides']['top_tube']['stations'] = [
        dict(station, width_mm=35, height_mm=35)
        for station in doc['geometry']['tube_overrides']['top_tube']['stations']
    ]
    too_wide = solve(doc, 'top_seat', template_format='pdf')
    assert too_wide['missing_generators'] > 0 and too_wide['template_export'] is None


@pytest.mark.parametrize('case,extra_depth,volume', [
    ('road', 21.890926079, 1449.907744),
    ('bent_seat', 27.190552765, 1544.829533),
])
def test_compound_down_tube_uses_both_finite_targets_without_double_counting(case, extra_depth, volume):
    doc = fixture(case)
    original = solve(doc, 'down_bb', measure_volume=True)
    report = solve(doc, 'down_bb_seat', measure_volume=True, template_format='dxf')
    assert report['status'] == 'lateral_contact'
    assert report['target'] == original['target']
    assert report['additional_target']['start_mm'] == [0,0,0]
    assert report['additional_target']['outside_diameters_mm'] == [doc['geometry']['seat_od']] * 2
    added_depth = max(
        combined['outer']['axial_mm'] - bb_only['outer']['axial_mm']
        for combined, bb_only in zip(report['samples'][::2], original['samples'][::2], strict=True)
    )
    assert added_depth == pytest.approx(extra_depth, abs=1e-7)
    # Witness integrated normal cross-sectional areas of the union, using
    # point containment rather than the source-ray interval solver.
    overlap = report['solid_overlap']
    assert overlap['volume_mm3'] == pytest.approx(volume, abs=.15)
    assert overlap['active_targets'] == ['target','additional_target']
    assert overlap['source_axis_interval_mm'][1] < 100
    assert report['template_export']['format'] == 'dxf'


def test_compound_wrap_samples_a_shaped_seat_without_modifying_cad_cutters():
    doc = fixture('road')
    doc['geometry']['tube_overrides'] = {'seat_tube': {
        'source':'Oval test seat', 'stock_length_mm':560,
        'stations':[{'s_mm':s,'kind':'oval','width_mm':28,'height_mm':32,'wall_mm':.8}
                    for s in (0,560)],
    }}
    assert solve(doc, 'down_bb')['template_svg']
    result = solve(doc, 'down_bb_seat', template_language='en')
    assert 'Host oval' in result['template_svg']
    seat = native_runtime.run('frame.solve', {'document':doc})['tubing']['seat_tube']['stations'][0]
    # The protruding seat cuts have to be on the actual rotated ellipse.
    contacts = 0
    for sample, bb in zip(result['samples'], solve(doc,'down_bb')['samples'], strict=True):
        if sample['outer']['axial_mm'] > bb['outer']['axial_mm'] + 1e-5:
            point = add(sample['outer']['point_mm'], scale(seat['origin_mm'], -1))
            def project(axis):
                return sum(x*y for x,y in zip(point,seat[axis],strict=True))
            assert hypot(project('axis_u')/14, project('axis_v')/16) == pytest.approx(1,abs=1e-6)
            contacts += 1
    assert contacts > 0
    workshop = native_runtime.run('frame.workshop', {'document':doc})
    down = next(row for row in workshop['cutlist']['members'] if row['id'] == 'down_tube')
    assert down['cuts'][0]['status'] == 'unsupported_profile'
    assert down['finished'] is None


def test_miter_finite_head_and_physical_svg_scale():
    result = solve(fixture('road'), 'down_head')
    assert result['status'] == 'target_end_contact'
    assert result['end_contact_generators'] > 0
    target = result['target']
    axis = scale(add(target['end_mm'], scale(target['start_mm'],-1)), 1/dist(target['start_mm'],target['end_mm']))
    for row in result['samples']:
        for side in ('outer','inner'):
            cut = row[side]
            station = sum((p-o)*a for p,o,a in zip(cut['point_mm'],target['start_mm'],axis,strict=True))
            assert -1e-7 <= station <= dist(target['start_mm'],target['end_mm'])+1e-7
            if cut['on_target_end']:
                assert station == pytest.approx(0., abs=1e-7)
    root = ET.fromstring(result['template_svg'])
    assert float(root.attrib['width'].removesuffix('mm')) == float(root.attrib['viewBox'].split()[2])
    assert float(root.attrib['height'].removesuffix('mm')) == float(root.attrib['viewBox'].split()[3])
    outer, inner = root.findall('.//' + SVG + 'polyline')
    outer_x = [float(p.split(',')[0]) for p in outer.attrib['points'].split()]
    assert outer_x[0]-outer_x[-1] == pytest.approx(pi*(result['source']['diameter_mm']+2*.10),abs=1e-6)
    assert len(outer_x) == 721
    assert 'stroke-dasharray' in inner.attrib
    ruler = root.find(f".//{SVG}path[@id='scale-100mm']")
    assert ' h100 ' in ruler.attrib['d']


def test_miter_assembly_and_unsupported_inputs():
    doc = fixture('assembly_flat')
    original = deepcopy(doc)
    result = solve(doc, 'down_bb')
    assert result['target']['diameter_basis'] == 'project'
    assert result['source']['origin_mm'] == [0,0,0]
    assert doc == original
    for options in ({'joint':'invalid'}, {'joint':'down_bb','head_diameters_mm':[52,44]},
                    {'joint':'top_head','head_diameters_mm':[52,2]}, {'joint':'top_head','head_diameters_mm':[52]}):
        response = native_runtime.execute({'contract_version':1,'operation':'frame.miter','payload':{'document':doc,**options}})
        assert not response['ok']
        assert 'result' not in response
    result = solve(fixture('road'), 'top_head', head_diameters_mm=[30,30])
    assert result['status'] == 'incomplete'
    assert result['template_svg'] is None


def test_miter_accepts_custom_round_stock_and_rejects_nonlinear_taper():
    doc = fixture('road')
    stations = [
        {'s_mm':s, 'kind':'round', 'width_mm':28, 'height_mm':28, 'wall_mm':w}
        for s,w in ((0,1.1),(485,0.6),(650,0.9))
    ]
    doc['geometry']['tube_overrides'] = {'top_tube': {
        'stock_length_mm':650, 'source':'Witness stock', 'stations':stations,
    }}
    result = solve(doc, 'top_head')
    assert result['source']['stock_code'] == 'CUSTOM'
    assert result['source']['stock_source'] == 'Witness stock'
    assert result['wrap_mm'] == pytest.approx(28*pi)
    stations[-1].update(width_mm=30,height_mm=30)
    with pytest.raises(native_runtime.NativeCoreError, match='constant round or elliptical'):
        solve(doc, 'top_head')


def test_rolled_elliptical_source_develops_and_intersects_a_tapered_head():
    report = solve(fixture('oval_miter'), 'top_head', head_diameters_mm=[55,48], include_template_geometry=True)
    assert report['status'] == 'lateral_contact'
    assert report['sample_step_deg'] is None
    source, target = report['source'], report['target']
    assert source['diameter_mm'] is None
    section = source['outside_section']
    a, b = section['width_mm']/2, section['height_mm']/2
    u, v = section['axis_u'], section['axis_v']

    def dot(x, y):
        return sum(a * b for a, b in zip(x,y,strict=True))

    def arc(start, finish, intervals=20000):
        step = (finish - start) / intervals
        return abs(step) * sum(
            hypot(a * sin(start + (i+.5) * step), b * cos(start + (i+.5) * step))
            for i in range(intervals)
        )

    def parameter(radial):
        return atan2(dot(radial,v) / b, dot(radial,u) / a)

    start = parameter(source['seam_direction'])
    left = parameter(source['quarter_turn_direction'])
    advance = (left - start + pi) % (2*pi) - pi
    first_quadrant = arc(start,start+advance)
    perimeter = arc(0,2*pi)
    assert report['wrap_mm'] == pytest.approx(perimeter,abs=1e-7)
    assert abs(first_quadrant - perimeter/4) > 0.5
    assert report['clock_wrap_mm'] == pytest.approx([
        0,first_quadrant,perimeter/2,first_quadrant+perimeter/2,perimeter,
    ],abs=1e-7)

    target_start, target_end = target['start_mm'], target['end_mm']
    target_length = dist(target_start,target_end)
    target_axis = scale(add(target_end,scale(target_start,-1)),1/target_length)
    low, high = [diameter/2 for diameter in target['outside_diameters_mm']]
    stations = source['wall_stations_from_joint_mm']

    def cut_coordinates(cut, inner):
        s = cut['axial_mm']
        wall = 0
        if inner:
            (s0,w0),(s1,w1) = next((p,q) for p,q in zip(stations,stations[1:]) if p[0] <= s <= q[0])
            wall = w0 + (w1-w0)*(s-s0)/(s1-s0)
        relative = add(cut['point_mm'],scale(target_start,-1))
        axial = dot(relative,target_axis)
        assert 0 < axial < target_length
        residual = add(relative,scale(target_axis,-axial))
        assert hypot(*residual) == pytest.approx(low + (high-low)*axial/target_length,abs=1e-8)
        axis_point = add(source['origin_mm'],scale(source['inward_axis'],s))
        offset = add(cut['point_mm'],scale(axis_point,-1))
        uv = [dot(offset,u)/(a-wall),dot(offset,v)/(b-wall)]
        assert hypot(*uv) == pytest.approx(1,abs=1e-8)
        return uv, offset

    for i in sorted(set(range(0,721,39)) | {180,360,540,720}):
        sample = report['samples'][i]
        outer, offset = cut_coordinates(sample['outer'],False)
        inner, _ = cut_coordinates(sample['inner'],True)
        assert outer == pytest.approx(inner,abs=1e-8)
        if i % 180 == 0:
            directions = [source['seam_direction'],source['quarter_turn_direction'],
                          scale(source['seam_direction'],-1),scale(source['quarter_turn_direction'],-1)]
            assert scale(offset,1/hypot(*offset)) == pytest.approx(directions[i//180%4],abs=1e-8)
    opposite = solve(fixture('oval_miter'),'top_seat',include_template_geometry=True)
    # Machine coordinates keep the same reference along the tube. On the
    # printed face the same generator appears on opposite sides at the two ends.
    assert opposite['clock_wrap_mm'] == pytest.approx(report['clock_wrap_mm'],abs=1e-8)
    head, seat = (r['template_geometry'] for r in (report,opposite))
    assert head['sides'] == ['DX', 'SX']
    assert seat['sides'] == head['sides'][::-1]
    assert head['width'] == pytest.approx(perimeter + 2*pi*.10, abs=1e-7)
    for a, b in zip(head['clock'],seat['clock'],strict=True):
        assert a[0][0] + b[0][0] == pytest.approx(head['width'],abs=1e-8)


def test_saved_taper_drives_miters_and_can_be_cleared():
    raw = fixture('oval_miter')
    updated = native_runtime.run('project.geometry', {
        'document':raw, 'changes':{'head_upper_od':48},
    })['document']
    assert updated['geometry']['head_upper_od'] == 48
    assert updated['evidence']['head_upper_od']['basis'] == 'declared'
    lower = updated['geometry']['head_od']
    saved = solve(updated, 'top_head', measure_volume=True)
    trial = solve(raw, 'top_head', head_diameters_mm=[lower, 48], measure_volume=True)
    assert saved['target']['diameter_basis'] == 'project'
    assert saved['samples'] == trial['samples']
    assert saved['solid_overlap'] == trial['solid_overlap']
    assert solve(updated, 'down_head')['target']['outside_diameters_mm'] == [lower, 48]
    with pytest.raises(native_runtime.NativeCoreError):
        native_runtime.run('project.geometry', {
            'document':updated, 'changes':{'head_upper_od':updated['geometry']['head_id']},
        })
    cleared = native_runtime.run('project.geometry', {
        'document':updated, 'changes':{'head_upper_od':None},
    })['document']
    assert 'head_upper_od' not in cleared['geometry']
    assert solve(cleared, 'top_head')['target']['outside_diameters_mm'] == [lower, lower]


@pytest.mark.parametrize('diameters', ([52,52], [55,48], [48,55]))
def test_head_setup_reports_local_diameters_and_side_plane_angle(diameters):
    result = solve(fixture('oval_miter'), 'top_head', head_diameters_mm=diameters)
    setup, target = result['head_setup'], result['target']
    start, end = target['start_mm'], target['end_mm']
    length = dist(start,end)
    axis = [(b-a)/length for a,b in zip(start,end)]
    inward = result['source']['inward_axis']

    def station(cut):
        return sum((p-a)*v for p,a,v in zip(cut['point_mm'],start,axis))

    slope = (diameters[1]-diameters[0])/length
    for index, key in ((0, 'outer_top'), (360, 'outer_bottom')):
        cut = result['samples'][index]['outer']
        at = station(cut)
        assert cut['point_mm'][1] == pytest.approx(0,abs=1e-8)
        assert setup[key] == pytest.approx({
            'target_station_mm':at, 'target_diameter_mm':diameters[0]+slope*at,
            'on_target_end':False,
        })

    target_angle = atan2(axis[2],axis[0])
    source_angle = atan2(inward[2],inward[0])
    # On this fixture the near-side cone normal points to the rear. The cone
    # generator rotates from the steering axis by the half taper angle.
    generator_angle = target_angle + atan2(slope/2,1)
    angle = abs((generator_angle - source_angle + pi/2) % pi - pi/2) * 180/pi
    assert setup['precut_reference']['angle_to_source_axis_deg'] == pytest.approx(angle,abs=1e-9)
    profile = [diameters[0]+slope*station(sample[trace]) for sample in result['samples']
               for trace in ('outer','inner')]
    assert setup['precut_reference']['sampled_target_diameter_range_mm'] == pytest.approx([min(profile),max(profile)])


def test_head_setup_omits_precut_when_the_trace_reaches_a_terminal_face():
    result = solve(fixture('road'), 'down_head', head_diameters_mm=[52,48])
    assert result['status'] == 'target_end_contact'
    assert result['template_svg']
    assert result['head_setup']['precut_reference'] is None
    assert 'head_setup' not in solve(fixture('road'), 'down_bb')
    incomplete = solve(fixture('road'), 'top_head', head_diameters_mm=[30,30])
    assert incomplete['status'] == 'incomplete' and 'head_setup' not in incomplete


@pytest.mark.parametrize('joint,role', [
    ('seat_left_seat','seat_left'), ('seat_drive_seat','seat_drive'),
    ('chain_left_bb','chain_left'), ('chain_drive_bb','chain_drive'),
])
@pytest.mark.parametrize('dropout', [False, True], ids=['front', 'dropout'])
def test_declared_rear_joint_points_match_the_3d_tube_and_finite_target(joint, role, dropout):
    document = fixture('dropout_miters' if dropout else 'rear_miters')
    if dropout:
        joint = role + '_dropout'
    report = solve(document,joint)
    assert report['status']=='lateral_contact' and report['template_svg']
    source, target = report['source'],report['target']
    rear = native_runtime.run('frame.solve',{'document':document})['rear_triangle']
    stay = rear['stays'][role]
    segment = stay['segments'][-1 if dropout else 0]
    assert source['origin_mm'] == pytest.approx(segment['end_mm' if dropout else 'start_mm'])
    assert source['straight_span_mm'] == pytest.approx(segment['s1_mm'] - segment['s0_mm'])
    assert source['study_scope'] == ('end_segment' if dropout else 'start_segment')
    if dropout:
        side = role.split('_')[1]
        hood = rear['dropouts']['hood_envelopes'][side]
        assert target['diameter_basis'] == 'declared_dropout_hood'
        assert target['outside_diameters_mm'] == [30 if side == 'left' else 32] * 2
        assert target['start_mm'] == hood['start_mm']
        assert target['end_mm'] == hood['end_mm']
    assert source['declared_stay_length_mm'] == pytest.approx(stay['length_mm'])
    assert source['stock_length_mm'] is None
    if role.startswith('seat'):
        assert source['straight_span_mm'] < source['declared_stay_length_mm']
        assert abs(source['inward_axis'][1]) > .01
    target_length = dist(target['start_mm'],target['end_mm'])
    axis = scale(add(target['end_mm'],scale(target['start_mm'],-1)),1/target_length)
    radius = source['diameter_mm']/2
    wall = stay['wall_mm']
    assert report['wrap_mm'] == pytest.approx(2*pi*radius)
    for i in range(0,721,31):
        theta = 2*pi*i/720
        direction = add(scale(source['seam_direction'],cos(theta)),
                        scale(source['quarter_turn_direction'],sin(theta)))
        for trace, r in (('outer',radius),('inner',radius-wall)):
            cut = report['samples'][i][trace]
            assert 0 < cut['axial_mm'] < source['straight_span_mm']
            center = add(source['origin_mm'],scale(source['inward_axis'],cut['axial_mm']))
            assert cut['point_mm'] == pytest.approx(add(center,scale(direction,r)),abs=1e-8)
            relative = add(cut['point_mm'],scale(target['start_mm'],-1))
            along = sum(a*b for a,b in zip(relative,axis))
            assert 0 < along < target_length
            assert hypot(*add(relative,scale(axis,-along))) == pytest.approx(
                target['outside_diameters_mm'][0]/2,abs=1e-8)


def test_dropout_miter_requires_its_own_envelope_and_checks_the_finite_span():
    document = fixture('dropout_miters')
    hoods = document['geometry']['rear_triangle']['dropouts']['hoods']
    del hoods['drive']
    with pytest.raises(native_runtime.NativeCoreError,match='declared hood cylinder'):
        solve(document,'seat_drive_dropout')
    assert solve(document,'seat_left_dropout')['status'] == 'lateral_contact'
    hoods['left'].update(inward_limit_mm=-.2,outward_limit_mm=.2)
    partial = solve(document,'seat_left_dropout',template_format='dxf')
    assert partial['status'] == 'incomplete'
    assert partial['missing_generators'] > 0
    assert partial['template_export'] is None


def test_dropout_flange_checks_the_continuous_contact_beyond_sampled_generators():
    document = fixture('dropout_miters')
    joint = 'seat_left_dropout'
    baseline = solve(document,joint)
    x, _, z = baseline['target']['start_mm']
    bearings = [degrees(atan2(cut['point_mm'][2]-z, cut['point_mm'][0]-x))
                for sample in baseline['samples'] for cut in (sample['outer'],sample['inner'])]
    lo, hi = min(bearings), max(bearings)
    center = (lo + hi) / 2
    sampled_half = (hi - lo) / 2
    rear = document['geometry']['rear_triangle']
    cylinder = rear['dropouts']['hoods'].pop('left')
    flange = dict(cylinder=cylinder,center_angle_deg=center,sweep_deg=90)
    rear['stays']['seat_left']['dropout_flange'] = flange
    report = solve(document,joint,template_format='pdf',measure_volume=True)
    sector = report['target']['flange_sector']
    assert report['target']['diameter_basis'] == 'declared_dropout_flange'
    assert sector['status'] == 'within_sector'
    assert report['template_export']['format'] == 'pdf'
    assert 'solid_overlap' not in report
    assert report['samples'] == baseline['samples']
    assert sector['contact_range_from_center_deg'] == pytest.approx([-sampled_half,sampled_half],abs=.001)
    analytic_half = max(abs(angle) for angle in sector['contact_range_from_center_deg'])
    assert analytic_half > sampled_half + 1e-8
    flange['sweep_deg'] = analytic_half + sampled_half
    blocked = solve(document,joint,template_format='dxf')
    assert blocked['status'] == 'incomplete'
    assert blocked['target']['flange_sector']['status'] == 'outside_sector'
    assert blocked['missing_generators'] == 0
    assert blocked['template_svg'] is None and blocked['template_export'] is None
    assert solve(document,'seat_drive_dropout')['target']['diameter_basis'] == 'declared_dropout_hood'
    with pytest.raises(native_runtime.NativeCoreError,match='declared hood cylinder'):
        solve(document,'chain_left_dropout')


@pytest.mark.parametrize('side,sign',[('left',1),('drive',-1)])
def test_dropout_flange_rejects_axial_overrun_between_all_sampled_traces(side, sign):
    document = fixture('dropout_miters')
    role = 'chain_' + side
    joint = role + '_dropout'
    rear = document['geometry']['rear_triangle']
    cylinder = rear['dropouts']['hoods']['left'].copy()
    rear['stays'][role]['dropout_flange'] = dict(cylinder=cylinder,center_angle_deg=-26,sweep_deg=90)
    baseline = solve(document,joint)
    source, target = baseline['source'], baseline['target']
    theta = sign * 272.866 * pi / 180
    point = add(source['origin_mm'],scale(add(scale(source['seam_direction'],cos(theta)),
                scale(source['quarter_turn_direction'],sin(theta))),source['diameter_mm']/2))
    dx, _, dz = add(point,scale(target['start_mm'],-1))
    ax, ay, az = source['inward_axis']
    # Independently solve the intersection of this off-grid outer
    # generator and the unbounded cylindrical surface.
    a, b = ax*ax + az*az, dx*ax + dz*az
    c = dx*dx + dz*dz - (target['outside_diameters_mm'][0]/2)**2
    actual_y = point[1] + ay*(-b + (b*b-a*c)**.5)/a
    actual_station = sign * (actual_y - target['start_mm'][1])
    sampled_station = min(sign * (cut['point_mm'][1] - target['start_mm'][1])
                          for row in baseline['samples'] for cut in (row['outer'],row['inner']))
    assert actual_station < sampled_station - .00002
    assert baseline['target']['flange_sector']['contact_station_range_mm'][0] \
        == pytest.approx(actual_station,abs=.000002)

    cylinder['inward_limit_mm'] += (actual_station + sampled_station)/2
    blocked = solve(document,joint,template_format='pdf')
    assert all(blocked[key]==0 for key in ('missing_generators','detached_generators','end_contact_generators'))
    assert blocked['target']['flange_sector']['stock_start_station_range_mm'][0] > 0
    assert blocked['target']['flange_sector']['contact_station_range_mm'][0] < 0
    assert blocked['target']['flange_sector']['status'] == 'axial_edge'
    assert blocked['status'] == 'incomplete' and blocked['template_export'] is None


def test_rear_miters_mirror_as_separate_joints_and_withhold_a_cut_reaching_the_bend():
    document = fixture('rear_miters')
    left = solve(document,'seat_left_seat')
    right = solve(document,'seat_drive_seat')
    for i in range(0,721,45):
        a,b = left['samples'][i]['outer'],right['samples'][720-i]['outer']
        assert a['axial_mm'] == pytest.approx(b['axial_mm'],abs=1e-8)
        x,y,z = a['point_mm']
        assert b['point_mm'] == pytest.approx([x,-y,z],abs=1e-8)
    document['geometry']['rear_triangle']['stays']['seat_left']['bends'] = [
        {'fraction':.04,'offset_y_mm':2.,'radius_mm':18.},
    ]
    partial = solve(document,'seat_left_seat',template_format='pdf')
    assert partial['status']=='incomplete' and partial['template_export'] is None
    assert partial['missing_generators'] > 0
    assert solve(document,'seat_drive_seat')['status']=='lateral_contact'


def test_chainstay_wrap_labels_match_the_printed_face_on_each_side():
    doc = fixture('rear_miters')
    cuts = []
    for role, name in [('chain_left','Left'), ('chain_drive','Right')]:
        r = solve(doc, role + '_bb', template_language='en', include_template_geometry=True)
        assert name + ' chainstay' in r['template_svg']
        assert r['template_geometry']['sides'] == ['RIGHT', 'LEFT']
        # The positive generator points left in the frame and is printed
        # on the right when looking into the bottom-bracket end.
        assert r['source']['quarter_turn_direction'][1] > 0
        clock = r['template_geometry']['clock']
        assert clock[1][0][0] > clock[3][0][0]
        assert r['template_geometry']['notes']['quarters'][1] == 'LEFT'
        cuts.append([p['outer']['axial_mm'] for p in r['samples']])
    assert cuts[0] != pytest.approx(cuts[1])
    assert cuts[0] == pytest.approx(cuts[1][::-1], abs=1e-8)


@pytest.mark.parametrize('joint', ['seat_left_seat','chain_drive_bb','seat_drive_dropout',
                                   'chain_left_dropout','seat_bridge_drive','chain_bridge_left'])
def test_proxy_rear_wraps_mark_the_assumption_and_printed_side(joint):
    result = solve(fixture('road'), joint, template_language='en')
    assert result['source']['proxy']
    svg = result['template_svg']
    assert 'Proxy' in svg and 'Printed side out' in svg and 'TOP 0°' in svg
    if 'bridge' not in joint:
        assert 'LEFT' in svg and 'RIGHT' in svg
    assert 'scale-100mm' in svg


def test_bent_source_uses_its_end_tangent_and_marks_the_first_bend():
    doc = fixture('road')
    doc['geometry']['tube_overrides'] = {'top_tube': {
        'source':'Bent test stock','stock_length_mm':680,
        'bends':[{'fraction':.45,'offset_mm':12,'radius_mm':100}],
        'stations':[{'s_mm':s,'kind':'round','width_mm':26,'height_mm':26,'wall_mm':.8} for s in (0,680)],
    }}
    tube = native_runtime.run('frame.solve', {'document':doc})['tubing']['top_tube']
    for joint, index, sign in [('top_seat',0,1),('top_head',-1,-1)]:
        result = solve(doc,joint,template_language='en',include_template_geometry=True)
        segment = tube['path']['segments'][index]
        length = dist(segment['start_mm'],segment['end_mm'])
        assert result['source']['inward_axis'] == pytest.approx(scale(tube['stations'][index]['tangent'],sign))
        assert result['template_geometry']['bend'] == pytest.approx(length)
        assert f'Bend starts {length:.1f} mm from this end' in result['template_svg']
        assert 'bend-datum' in result['template_svg']


def test_generated_cargo_rail_keeps_the_square_half_outside_the_cross_tube():
    doc = native_runtime.run('project.special_frame.apply', {
        'family':'long_john','variant':'diamond',
    })['document']
    report = solve(doc, 'extra:deck-rail-left:start')
    assert report['template_svg'] and report['target']['shape'] == 'round'
    assert report['outer_depth_range_mm'] == pytest.approx([0,15])
    assert all(p['outer']['axial_mm'] == 0 for p in report['samples']
               if p['outer']['point_mm'][1] > report['target']['start_mm'][1] + 1e-6)


def test_generated_tandem_stock_and_host_are_resolved_without_material():
    for configuration,joint,d in [({},'extra:captain-seat:start',35),
                                 ({'chain_pitch_mm':12.7},'extra:stoker-seat:start',28.6)]:
        doc = native_runtime.run('project.special_frame.apply', {
            'family':'tandem','variant':'mixte','configuration':configuration})['document']
        result = solve(doc,joint)
        assert result['wrap_mm'] == pytest.approx(d*pi)
        assert result['template_svg']


def test_rear_miter_does_not_export_an_intersection_detached_from_the_stock_end():
    document = fixture('rear_miters')
    document['geometry']['rear_triangle']['stays']['seat_left']['start_offset_mm'][0] = 27.
    result = solve(document,'seat_left_seat',template_format='dxf')
    assert result['missing_generators'] == 0
    assert result['detached_generators'] > 0
    assert result['status']=='incomplete'
    assert result['template_svg'] is None and result['template_export'] is None
