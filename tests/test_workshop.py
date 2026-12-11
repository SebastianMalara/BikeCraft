"""Independent fixture and tube-cut witnesses for the workshop report."""
import csv
import io
import json
import math
from pathlib import Path
import subprocess
import sys

import pytest

from bikecraft import native_runtime


FIXTURES = Path('tests/fixtures/core_contract/v1')


def fixture(name):
    return json.loads((FIXTURES/f'{name}.json').read_text())


def report(doc, **setup):
    return native_runtime.run('frame.workshop', {'document':doc,'setup':setup})


def points(result):
    return {row['id']:row['point_mm'] for row in result['fixture']['points']}


def parts(result):
    return {row['id']:row for row in result['cutlist']['members']}


def test_fixture_origin_rotation_and_head_support():
    doc = fixture('road')
    g = doc['geometry']
    p = points(report(doc))
    a = math.radians(g['head_angle'])
    expected_head = (g['reach']+g['head_length']*math.cos(a),0,g['stack']-g['head_length']*math.sin(a))
    assert p['head_lower'] == pytest.approx(expected_head)
    rear_x = -math.sqrt(g['chainstay']**2-g['bb_drop']**2)
    assert p['rear_axle'] == pytest.approx([rear_x,0,g['bb_drop']])
    assert p['bb_left'] == [0,g['bb_width']/2,0]
    assert p['rear_drive'][1] == -g['rear_old']/2
    setup = {'origin':'rear_axle','tilt_deg':12,'head_lower_extension_mm':15,'head_upper_extension_mm':7}
    transformed = report(doc, **setup)
    mounted = points(transformed)
    assert mounted['rear_axle'] == [0,0,0]
    x = expected_head[0] + 15*math.cos(a) - rear_x
    z = expected_head[2] - 15*math.sin(a) - g['bb_drop']
    theta = math.radians(12)
    assert mounted['head_lower_support'] == pytest.approx([x*math.cos(theta)-z*math.sin(theta),0,
                                                          x*math.sin(theta)+z*math.cos(theta)])
    assert math.dist(mounted['head_upper_support'],mounted['head_lower_support']) == pytest.approx(g['head_length']+22)
    values = {row['id']:row['value'] for row in transformed['fixture']['settings']}
    assert values['head_axis_fixture'] == pytest.approx(g['head_angle']-12)
    assert values['bb_drop_frame'] == g['bb_drop']
    assert parts(transformed) == parts(report(doc))


def test_fixture_bent_angle_and_declared_dropout_carrier_are_distinct():
    doc = fixture('bent_seat')
    result = report(doc)
    settings = {row['id']:row['value'] for row in result['fixture']['settings']}
    assert settings['seat_chord_frame'] == 73.
    assert settings['seat_upper_tangent_frame'] == pytest.approx(70.25732196036)
    curve = native_runtime.run('frame.solve',{'document':doc})['seat_curve']
    start, corner, end = curve['points']
    first, second = math.dist(start,corner), math.dist(corner,end)
    chord = math.dist(start,end)
    interior = math.acos((first**2 + second**2 - chord**2)/(2*first*second))
    turn = math.pi-interior
    developed = first+second + curve['radius']*(turn-2*math.tan(turn/2))
    assert parts(result)['seat_tube']['developed_length_mm'] == pytest.approx(developed)

    configured = native_runtime.run('project.rear_triangle',{'document':doc})['document']
    cfg = configured['geometry']['rear_triangle']['dropouts']
    cfg.update(mode='slider',slider_min_mm=-10,slider_max_mm=10,slider_position_mm=5)
    rendered = report(configured)
    p = points(rendered)
    assert p['dropout_left_reference'][0] - p['rear_axle'][0] == pytest.approx(5)
    assert p['dropout_left_reference'][1] == cfg['left_reference_y_mm']
    assert parts(rendered)['chainstay_left']['basis'] == 'declared_path'
    assert parts(rendered)['chainstay_left']['developed_length_mm'] >= parts(rendered)['chainstay_left']['center_to_center_mm']


def test_cutlist_distinguishes_stock_centerline_and_sampled_finished_extents():
    result = report(fixture('road'))
    rows = parts(result)
    assert len(rows) == 9
    down = rows['down_tube']
    top = rows['top_tube']
    assert down['center_to_center_mm'] == pytest.approx(615.99994563258)
    assert down['stock']['length_mm'] > down['developed_length_mm']
    assert down['stock']['length_mm'] == pytest.approx(down['developed_length_mm']
        + down['stock']['trim_start_mm'] + down['stock']['trim_end_mm'])
    assert down['finished']['pointwise_span_mm'] == pytest.approx([566.1753,583.3997], abs=.0001)
    assert down['finished']['axial_envelope_mm'] == pytest.approx(592.0067, abs=.0001)
    assert down['finished']['axial_envelope_mm'] > down['finished']['pointwise_span_mm'][1]
    assert [c['joint'] for c in down['cuts']] == ['down_bb_seat','down_head']
    assert [c['joint'] for c in top['cuts']] == ['top_seat','top_head']
    assert top['cuts'][0]['status'] == 'incomplete' and top['finished'] is None
    assert rows['chainstay_left']['stock']['length_mm'] is None


def test_workshop_pairs_oval_cuts_and_escapes_csv_project():
    doc = fixture('road')
    doc['geometry']['name'] = '=SUM(1,2)'
    doc['geometry']['tube_overrides'] = {'down_tube':{
        'source':'Custom test', 'stock_length_mm':700, 'stations':[
            {'s_mm':s,'kind':'oval','width_mm':30,'height_mm':28,'wall_mm':0.8} for s in (0,700)
        ],
    }}
    result = report(doc)
    down = parts(result)['down_tube']
    assert down['stock']['code'] == 'CUSTOM'
    assert [cut['status'] for cut in down['cuts']] == ['lateral_contact','lateral_contact']
    assert down['finished']['sample_step_deg'] is None
    cuts = [native_runtime.run('frame.miter', {'document':doc, 'joint':cut['joint']})
            for cut in down['cuts']]
    spans = [down['center_to_center_mm'] - left[side]['axial_mm'] - right[side]['axial_mm']
             for left,right in zip(cuts[0]['samples'],cuts[1]['samples'],strict=True)
             for side in ('outer','inner')]
    assert down['finished']['pointwise_span_mm'] == pytest.approx([min(spans),max(spans)])
    for index, key in ((0, 'outer_top_span_mm'), (360, 'outer_bottom_span_mm')):
        edge = math.dist(*(cut['samples'][index]['outer']['point_mm'] for cut in cuts))
        assert down['finished'][key] == pytest.approx(edge)
    assert down['finished']['axial_envelope_mm'] >= max(spans)
    csv_rows = list(csv.DictReader(io.StringIO(result['cutlist_csv'])))
    assert csv_rows[0]['project'] == "'=SUM(1,2)"
    down_csv = next(row for row in csv_rows if row['member'] == 'down_tube')
    assert down_csv['cut_start_status'] == 'lateral_contact'
    assert float(down_csv['axial_envelope_mm']) == pytest.approx(down['finished']['axial_envelope_mm'])
    for key in ('outer_top_span_mm', 'outer_bottom_span_mm'):
        assert float(down_csv[key]) == pytest.approx(down['finished'][key], abs=1e-6)
        assert next(row for row in csv_rows if row['member']=='top_tube')[key] == ''
    fixture_csv = list(csv.DictReader(io.StringIO(result['fixture_csv'])))
    assert fixture_csv[0]['project'] == "'=SUM(1,2)"
    assert fixture_csv[0]['x_mm'] == '0.000000'


def test_workshop_rejects_invalid_setup_and_cli_exports_csv():
    doc = fixture('road')
    for setup in ({'origin':'floor'},{'tilt_deg':60},{'head_lower_extension_mm':-80,'head_upper_extension_mm':-80}):
        with pytest.raises(native_runtime.NativeCoreError):
            report(doc,**setup)
    raw = subprocess.check_output([sys.executable,'-m','bikecraft.cli','workshop',str(FIXTURES/'assembly_flat.json'),
                                   '--format','fixture-csv','--head-lower-extension-mm','12'],text=True)
    row = next(r for r in csv.DictReader(io.StringIO(raw)) if r['id'] == 'head_lower_support')
    assert row['basis'] == 'setup_offset' and row['head_lower_extension_mm'] == '12.000000'


def test_facing_allowance_lengthens_head_and_shell_cuts_only():
    """#245, `tests/fixtures/workshop_wave3/allowance-245.json`."""
    case = json.loads(Path('tests/fixtures/workshop_wave3/allowance-245.json').read_text())
    doc = fixture('road')
    plain = parts(report(doc))
    raw = subprocess.check_output([sys.executable,'-m','bikecraft.cli','workshop',str(FIXTURES/'road.json'),
                                   '--head-allowance-mm','1','2.5','--bb-allowance-mm','0.5','1.5'],text=True)
    faced = parts(json.loads(raw))
    for member, expected in case['expected'].items():
        if member in ('head_tube', 'bb_shell'):
            assert faced[member]['lengths']['finished_mm'] == expected['finished_mm']
            assert faced[member]['lengths']['cut_mm'] == pytest.approx(expected['cut_mm'])
            assert plain[member]['lengths']['cut_mm'] == expected['finished_mm']
    assert {k:v for k,v in faced.items() if k not in ('head_tube','bb_shell')} == \
        {k:v for k,v in plain.items() if k not in ('head_tube','bb_shell')}
    with pytest.raises(native_runtime.NativeCoreError):
        report(doc, bb_drive_allowance_mm=-1)


def test_cut_plan_from_the_cli_lists_pieces_in_hand_and_tubes_without_stock(tmp_path):
    """#240: the stock CSV of a plain request, computed independently of the core."""
    doc = fixture('road')
    top = parts(report(doc))['top_tube']
    stock = tmp_path/'stock.json'
    stock.write_text(json.dumps({'kerf_mm': 3, 'pieces': [
        {'spec': top['stock']['code'], 'length_mm': top['stock']['length_mm'], 'location': 'rack A'}]}))
    raw = subprocess.check_output([sys.executable,'-m','bikecraft.cli','workshop',str(FIXTURES/'road.json'),
                                   '--stock',str(stock),'--format','stock-csv'],text=True)
    rows = list(csv.DictReader(io.StringIO(raw)))
    hand = [r for r in rows if r['source'] == 'hand']
    assert len(hand) == 1 and hand[0]['piece'] == 'H1' and hand[0]['location'] == 'rack A'
    # The top tube sits on its own piece: offcut = stock − end of the cut − kerf.
    member, interval = hand[0]['cuts'].split(' ')[:2]
    end = float(interval.split('-')[1])
    assert member == 'top_tube'
    assert float(hand[0]['offcut_mm']) == pytest.approx(top['stock']['length_mm'] - end - 3, abs=0.01)
    assert {r['cuts'].split(' ')[0] for r in rows if r['source'] == 'no_stock'} >= {'head_tube', 'bb_shell'}
    with pytest.raises(native_runtime.NativeCoreError):
        native_runtime.run('frame.workshop', {'document':doc,'stock':{'kerf_mm': 11}})


def test_cutlist_pairs_a_tapered_tube_by_generator_across_different_end_diameters():
    doc = fixture('round_taper_miter')
    top = parts(report(doc))['top_tube']
    seat, head = [native_runtime.run('frame.miter', {'document':doc,'joint':joint})
                  for joint in ('top_seat','top_head')]
    assert seat['wrap_mm'] != head['wrap_mm']
    axis = seat['source']['inward_axis']
    for index, key in ((0,'outer_top_span_mm'),(360,'outer_bottom_span_mm')):
        a,b = [r['samples'][index]['outer']['point_mm'] for r in (seat,head)]
        axial = sum((y-x)*v for x,y,v in zip(a,b,axis))
        assert top['finished'][key] == pytest.approx(axial,abs=1e-8)


def test_declared_rear_cutlist_keeps_the_front_cuts_separate_from_the_dropouts():
    doc = fixture('rear_miters')
    result = report(doc)
    members = parts(result)
    by_id = {row['member']:row for row in csv.DictReader(io.StringIO(result['cutlist_csv']))}
    for role, joint in [('seatstay_left','seat_left_seat'), ('seatstay_drive','seat_drive_seat'),
                        ('chainstay_left','chain_left_bb'), ('chainstay_drive','chain_drive_bb')]:
        cut, = members[role]['cuts']
        assert (cut['joint'],cut['status']) == (joint,'lateral_contact')
        assert members[role]['finished'] is None
        assert by_id[role]['cut_start_status']=='lateral_contact'
        assert by_id[role]['cut_end_status']=='not_modeled'


@pytest.mark.parametrize('side', ['left', 'drive'])
def test_workshop_pairs_the_cuts_on_straight_stays_with_a_declared_hood(side):
    doc = fixture('dropout_miters')
    result = report(doc)
    members = parts(result)
    chain = members['chainstay_' + side]
    seat = members['seatstay_' + side]
    joints = [f'chain_{side}_bb', f'chain_{side}_dropout']
    assert [cut['joint'] for cut in chain['cuts']] == joints
    start, end = [native_runtime.run('frame.miter', {'document':doc,'joint':joint}) for joint in joints]
    for index, key in ((0,'outer_top_span_mm'), (360,'outer_bottom_span_mm')):
        a, b = [cut['samples'][index]['outer']['point_mm'] for cut in (start,end)]
        assert chain['finished'][key] == pytest.approx(math.dist(a,b),abs=1e-8)
    assert [cut['status'] for cut in seat['cuts']] == ['lateral_contact'] * 2
    assert seat['finished'] is None
    by_id = {row['member']:row for row in csv.DictReader(io.StringIO(result['cutlist_csv']))}
    for member in (chain,seat):
        assert by_id[member['id']]['cut_end_status'] == 'lateral_contact'


def test_workshop_withholds_the_length_for_a_cut_outside_the_measured_flange():
    doc = fixture('dropout_miters')
    rear = doc['geometry']['rear_triangle']
    cylinder = rear['dropouts']['hoods'].pop('left')
    flange = dict(cylinder=cylinder,center_angle_deg=-26,sweep_deg=90)
    rear['stays']['chain_left']['dropout_flange'] = flange
    assert parts(report(doc))['chainstay_left']['finished'] is not None
    flange['sweep_deg'] = 65
    row = parts(report(doc))['chainstay_left']
    assert row['finished'] is None
    assert row['cuts'][1]['status'] == 'incomplete'
    assert row['cuts'][1]['flange_status'] == 'outside_sector'
    flange['sweep_deg'] = 90
    cylinder['inward_limit_mm'] = -11.65512699354423
    row = parts(report(doc))['chainstay_left']
    assert row['finished'] is None
    assert row['cuts'][1]['flange_status'] == 'axial_edge'
