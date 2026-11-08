"""Independent BC-008 frame, slider, interface and path witnesses."""
import copy
import json
from pathlib import Path
import math
import pytest
from bikecraft.native_runtime import execute as native
from bikecraft.reference_engine import execute as reference
from bikecraft.specifications import from_geometry
from bikecraft.models import FrameSpec


def call(engine,op,payload,ok=True):
    result=engine({'contract_version':1,'operation':op,'payload':payload})
    assert result['ok']==ok,result
    return result.get('result') if ok else result['errors']

def frame(): return from_geometry(FrameSpec()).model_dump(mode='json')


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_dropout_hood_offsets_use_local_outward_coordinates_on_each_side(engine):
    doc = call(engine,'project.rear_triangle',{'document':frame()})['document']
    config = copy.deepcopy(doc['geometry']['rear_triangle'])
    dropouts = config['dropouts']
    assert 'hoods' not in dropouts
    dropouts['hoods'] = {
        'left':dict(diameter_mm=30,center_x_mm=18,center_z_mm=3,inward_limit_mm=-12,outward_limit_mm=20),
        'drive':dict(diameter_mm=32,center_x_mm=20,center_z_mm=-2,inward_limit_mm=-17,outward_limit_mm=14),
    }
    doc = call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':config}})['document']
    assert doc['geometry']['rear_triangle']['dropouts']['hoods'] == dropouts['hoods']
    solved = call(engine,'frame.solve',{'document':doc})['rear_triangle']['dropouts']
    x, _, z = solved['carrier_origin_mm']
    left, drive = solved['left_reference_y_mm'], solved['drive_reference_y_mm']
    for side, a, b in [('left',[x+18,left-12,z+3],[x+18,left+20,z+3]),
                       ('drive',[x+20,drive+17,z-2],[x+20,drive-14,z-2])]:
        assert solved['hood_envelopes'][side]['start_mm'] == pytest.approx(a)
        assert solved['hood_envelopes'][side]['end_mm'] == pytest.approx(b)
    dropouts['hoods']['left']['outward_limit_mm'] = -12
    call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':config}},ok=False)


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_flange_has_independent_cylinder_and_angular_limits_for_each_stay(engine):
    doc = call(engine,'project.rear_triangle',{'document':frame()})['document']
    config = copy.deepcopy(doc['geometry']['rear_triangle'])
    assert 'dropout_flange' not in config['stays']['seat_left']
    cylinder = dict(diameter_mm=30,center_x_mm=19,center_z_mm=3,inward_limit_mm=-12,outward_limit_mm=20)
    config['dropouts']['hoods'] = {'left':cylinder}
    flange = dict(cylinder={**cylinder,'diameter_mm':34,'center_z_mm':4},center_angle_deg=71,sweep_deg=90)
    config['stays']['seat_left']['dropout_flange'] = flange
    result = call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':config}})['document']
    assert result['geometry']['rear_triangle']['stays']['seat_left']['dropout_flange'] == flange
    solved = call(engine,'frame.solve',{'document':result})['rear_triangle']
    left = solved['dropouts']['hood_envelopes']['left']
    resolved = solved['stays']['seat_left']['dropout_flange']
    assert resolved['diameter_mm'] == 34 and left['diameter_mm'] == 30
    for key in ('start_mm','end_mm'):
        x,y,z = left[key]
        assert resolved[key] == pytest.approx([x,y,z+1])
    assert resolved['center_angle_deg'] == 71 and resolved['sweep_deg'] == 90
    assert 'wall_mm' not in resolved
    assert 'dropout_flange' not in solved['stays']['chain_left']
    flange['wall_mm'] = 2
    result = call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':config}})['document']
    assert result['geometry']['rear_triangle']['stays']['seat_left']['dropout_flange']['wall_mm'] == 2
    solved = call(engine,'frame.solve',{'document':result})['rear_triangle']
    assert solved['stays']['seat_left']['dropout_flange']['wall_mm'] == 2
    for bad in (False,0,17):
        flange['wall_mm'] = bad
        call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':config}},ok=False)
    del flange['wall_mm']
    flange['sweep_deg'] = 361
    call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':config}},ok=False)


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_reference_planes_are_independent_of_old(engine):
    doc=call(engine,'project.rear_triangle',{'document':frame()})['document']
    config=copy.deepcopy(doc['geometry']['rear_triangle'])
    config['dropouts'].update(left_reference_y_mm=67.5,drive_reference_y_mm=-67.5,hub_seat_diameter_mm=25)
    doc=call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':config}})['document']
    rear=call(engine,'frame.solve',{'document':doc})['rear_triangle']; d=rear['dropouts']
    assert d['old_mm']==142 and d['reference_spacing_mm']==135
    assert d['hub_seat_recess_depth_mm']==pytest.approx({'left':3.5,'drive':3.5})
    assert d['hub_seat_status']=='declared_not_certified'
    assert rear['stays']['chain_left']['end_mm'][1]==pytest.approx(67.5)
    assert rear['stays']['chain_drive']['end_mm'][1]==pytest.approx(-67.5)
    assert all(row['status']=='unknown' for row in rear['clearance']['rows'])


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_locked_slider_keeps_carrier_and_stays_fixed_but_moves_axle(engine):
    frame_doc=call(engine,'project.rear_triangle',{'document':frame()})['document']
    config=copy.deepcopy(frame_doc['geometry']['rear_triangle']);config['dropouts'].update(mode='slider',slider_min_mm=-5,slider_max_mm=5)
    config['bridges'] = {'seat_bridge': {'from_dropout_mm': 350, 'diameter_mm': 14, 'wall_mm': 1, 'rise_mm': 10}}
    frame_doc=call(engine,'project.geometry',{'document':frame_doc,'changes':{'rear_triangle':config}})['document']
    doc=call(engine,'assembly.drivetrain',{'document':frame_doc})['document']
    before=call(engine,'assembly.solve',{'document':doc})
    config['dropouts']['slider_position_mm']=5
    free=call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':config}})['document']
    free_solved=call(engine,'assembly.solve',{'document':free})
    assert free_solved['geometry']['points']['rear_axle'][0]==pytest.approx(before['geometry']['points']['rear_axle'][0])
    assert free_solved['geometry']['rear_triangle']['dropouts']['carrier_origin_mm'][0]==pytest.approx(before['geometry']['rear_triangle']['dropouts']['carrier_origin_mm'][0]+5)
    doc['frame']['constraints']['frame_locked']=True
    locked=call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':config}})['document']
    after=call(engine,'assembly.solve',{'document':locked})
    assert after['geometry']['points']['rear_axle'][0]==pytest.approx(before['geometry']['points']['rear_axle'][0]-5)
    assert after['geometry']['rear_triangle']['dropouts']['carrier_origin_mm']==pytest.approx(before['geometry']['rear_triangle']['dropouts']['carrier_origin_mm'])
    for role in ('chain_left','chain_drive','seat_left','seat_drive'):
        assert after['geometry']['rear_triangle']['stays'][role]['end_mm']==pytest.approx(before['geometry']['rear_triangle']['stays'][role]['end_mm'])
    original_bridge = before['geometry']['rear_triangle']['bridges']['seat_bridge']
    moved_bridge = after['geometry']['rear_triangle']['bridges']['seat_bridge']
    assert moved_bridge['center_mm'] == pytest.approx(original_bridge['center_mm'])
    assert moved_bridge['axle_to_center_xz_mm'] != pytest.approx(original_bridge['axle_to_center_xz_mm'])
    before_cog=next(p for p in before['drivetrain']['primitives'] if p['id']=='cog_0')
    after_cog=next(p for p in after['drivetrain']['primitives'] if p['id']=='cog_0')
    assert after_cog['center_mm'][0]==pytest.approx(before_cog['center_mm'][0]-5)
    doc['frame']['constraints']['locked_fields']=['chainstay']
    call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':config}},ok=False)
    doc['frame']['constraints']['locked_fields']=[]
    call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':config,'chainstay':430}},ok=False)


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_bridge_uses_developed_arc_station_and_physical_sagitta(engine):
    original = call(engine, 'project.rear_triangle', {'document': frame()})['document']
    configuration = copy.deepcopy(original['geometry']['rear_triangle'])
    configuration['stays']['chain_left']['bends'] = [
        {'fraction': .5, 'offset_y_mm': 18, 'offset_z_mm': -4, 'radius_mm': 65}]
    bent = call(engine, 'project.rear_triangle', {'document': original, 'configuration': configuration})['document']
    stay = call(engine, 'frame.solve', {'document': bent})['rear_triangle']['stays']['chain_left']
    arc = next(segment for segment in stay['segments'] if segment['kind'] == 'arc')
    station = stay['length_mm'] - (arc['s0_mm'] + arc['s1_mm']) / 2
    configuration['bridges'] = {
        'chain_bridge': {'from_dropout_mm': station, 'diameter_mm': 12, 'wall_mm': .9, 'rise_mm': 10},
        'seat_bridge': {'from_dropout_mm': 350, 'drive_offset_mm': 3, 'diameter_mm': 14, 'wall_mm': 1},
    }
    doc = call(engine, 'project.rear_triangle', {'document': bent, 'configuration': configuration})['document']
    mounted = call(engine, 'assembly.front_end', {'document': doc})['document']
    rear = call(engine, 'assembly.solve', {'document': mounted})['geometry']['rear_triangle']
    curved, straight = (rear['bridges'][role] for role in ('chain_bridge', 'seat_bridge'))
    chord = math.dist(curved['start_mm'], curved['end_mm'])
    chord_center = [(a + b) / 2 for a, b in zip(curved['start_mm'], curved['end_mm'])]
    assert math.dist(curved['center_mm'], chord_center) == pytest.approx(10)
    assert curved['segments'][0]['radius_mm'] == pytest.approx(chord**2 / 80 + 5)
    assert curved['length_mm'] > chord
    assert straight['length_mm'] == pytest.approx(math.dist(straight['start_mm'], straight['end_mm']))
    mid_vector = [(a + b) / 2 - c for a, b, c in zip(arc['start_mm'], arc['end_mm'], arc['center_mm'])]
    expected = [c + v * arc['radius_mm'] / math.hypot(*mid_vector) for c, v in zip(arc['center_mm'], mid_vector)]
    assert curved['end_mm'] == pytest.approx(expected)
    assert [row['target_id'] for row in rear['clearance']['rows'] if row['stay_id'] == 'seat_bridge'] == ['rear_tire']
    axle = rear['dropouts']['rear_axle_mm']
    target = math.hypot(curved['center_mm'][0] - axle[0], curved['center_mm'][2] - axle[2])
    axle_config = copy.deepcopy(configuration)
    del axle_config['bridges']['chain_bridge']['from_dropout_mm']
    axle_config['bridges']['chain_bridge']['axle_to_center_xz_mm'] = target
    axle_doc = call(engine, 'project.rear_triangle', {'document': mounted, 'configuration': axle_config})['document']
    solved = call(engine, 'assembly.solve', {'document': axle_doc})['geometry']['rear_triangle']['bridges']['chain_bridge']
    assert solved['from_dropout_mm'] == pytest.approx(station, abs=1e-6)
    assert solved['center_mm'] == pytest.approx(curved['center_mm'], abs=1e-6)
    axle_config['bridges']['chain_bridge']['from_dropout_mm'] = station
    call(engine, 'project.rear_triangle', {'document': axle_doc, 'configuration': axle_config}, ok=False)
    del axle_config['bridges']['chain_bridge']['from_dropout_mm']
    axle_config['bridges']['chain_bridge']['axle_to_center_xz_mm'] = 1000
    errors = call(engine, 'project.rear_triangle', {'document': axle_doc, 'configuration': axle_config}, ok=False)
    assert 'Bridge axle distance is unreachable' in errors[0]['message']
    configuration['bridges']['chain_bridge']['from_dropout_mm'] = 1000
    errors = call(engine, 'project.rear_triangle', {'document': doc, 'configuration': configuration}, ok=False)
    assert 'Bridge attachment lies outside the stay' in errors[0]['message']


@pytest.mark.parametrize('engine', [reference, native], ids=['reference', 'native'])
@pytest.mark.parametrize('datum', ['axle_to_center_xz_mm', 'axle_to_hole_face_xz_mm'])
def test_axle_bridge_tracks_free_slider_freezes_and_resumes(engine, datum):
    doc = call(engine, 'project.rear_triangle', {'document': frame()})['document']
    config = copy.deepcopy(doc['geometry']['rear_triangle'])
    config['dropouts'].update(mode='slider', slider_min_mm=-5, slider_max_mm=5)
    profile = {datum: 290, 'diameter_mm': 14, 'wall_mm': 1}
    if datum == 'axle_to_hole_face_xz_mm':
        profile['brake_hole_diameter_mm'] = 6
    config['bridges'] = {'seat_bridge': profile}
    doc = call(engine, 'project.rear_triangle', {'document': doc, 'configuration': config})['document']

    def bridge(current):
        return call(engine, 'frame.solve', {'document': current})['rear_triangle']['bridges']['seat_bridge']

    def distance(resolved):
        return (resolved['brake_hole']['axle_to_face_xz_mm'] if 'brake_hole' in resolved
                else resolved['axle_to_center_xz_mm'])

    initial = bridge(doc)
    config['dropouts']['slider_position_mm'] = 3
    free = call(engine, 'project.rear_triangle', {'document': doc, 'configuration': config})['document']
    free_bridge = bridge(free)
    assert distance(free_bridge) == pytest.approx(290)
    assert free_bridge['from_dropout_mm'] != pytest.approx(initial['from_dropout_mm'])
    locked = call(engine, 'project.geometry', {'document': free, 'constraints': {'frame_locked': True}})['document']
    config['dropouts']['slider_position_mm'] = -4
    shifted = call(engine, 'project.rear_triangle', {'document': locked, 'configuration': config})['document']
    assert 'locked_slider_reference_mm' not in config['bridges']['seat_bridge']
    assert bridge(shifted)['center_mm'] == pytest.approx(free_bridge['center_mm'])
    assert distance(bridge(shifted)) != pytest.approx(290)
    frozen_config = copy.deepcopy(shifted['geometry']['rear_triangle'])
    frozen_config['dropouts']['slider_position_mm'] = 4
    shifted_again = call(engine, 'project.rear_triangle', {'document': shifted, 'configuration': frozen_config})['document']
    assert bridge(shifted_again)['center_mm'] == pytest.approx(free_bridge['center_mm'])
    unlocked = call(engine, 'project.geometry', {'document': shifted_again, 'constraints': {'frame_locked': False}})['document']
    assert 'locked_slider_reference_mm' not in unlocked['geometry']['rear_triangle']['bridges']['seat_bridge']
    assert distance(bridge(unlocked)) == pytest.approx(290)


@pytest.mark.parametrize('engine', [reference, native], ids=['reference', 'native'])
def test_bridge_hole_uses_the_two_outer_openings(engine):
    doc = call(engine, 'project.rear_triangle', {'document': frame()})['document']
    config = copy.deepcopy(doc['geometry']['rear_triangle'])
    profile = dict(axle_to_hole_face_xz_mm=320, diameter_mm=16, normal_diameter_mm=10,
                   wall_mm=1.2, rise_mm=-8, brake_hole_diameter_mm=6)
    config['bridges'] = {'seat_bridge': profile}
    edited = call(engine, 'project.rear_triangle', {'document': doc, 'configuration': config})['document']
    rear = call(engine, 'frame.solve', {'document': edited})['rear_triangle']
    bridge = rear['bridges']['seat_bridge']
    hole = bridge['brake_hole']
    axle = rear['dropouts']['rear_axle_mm']
    assert math.dist(hole['start_face_mm'], hole['end_face_mm']) == pytest.approx(10)
    assert hole['center_mm'] == pytest.approx([(a+b)/2 for a,b in zip(hole['start_face_mm'], hole['end_face_mm'])])
    assert math.hypot(hole['end_face_mm'][0]-axle[0], hole['end_face_mm'][2]-axle[2]) == pytest.approx(320)
    assert abs(bridge['axle_to_center_xz_mm']-320) > .01
    profile['brake_hole_diameter_mm'] = 16
    errors = call(engine, 'project.rear_triangle', {'document': edited, 'configuration': config}, ok=False)
    assert 'Bridge brake hole is too large' in errors[0]['message']
    del profile['brake_hole_diameter_mm']
    call(engine, 'project.rear_triangle', {'document': edited, 'configuration': config}, ok=False)


@pytest.mark.parametrize('engine', [reference, native], ids=['reference', 'native'])
def test_oval_bridge_uses_bend_frame_and_conservative_clearance(engine):
    doc = call(engine, 'project.rear_triangle', {'document': frame()})['document']
    config = copy.deepcopy(doc['geometry']['rear_triangle'])
    profile = {'axle_to_center_xz_mm': 320, 'diameter_mm': 16, 'wall_mm': 1.2, 'rise_mm': -8}
    config['bridges'] = {'seat_bridge': profile}
    doc = call(engine, 'project.rear_triangle', {'document': doc, 'configuration': config})['document']
    mounted = call(engine, 'assembly.front_end', {'document': doc})['document']
    round_rear = call(engine, 'assembly.solve', {'document': mounted})['geometry']['rear_triangle']
    profile['normal_diameter_mm'] = 10
    oval = call(engine, 'project.rear_triangle', {'document': mounted, 'configuration': config})['document']
    rear = call(engine, 'assembly.solve', {'document': oval})['geometry']['rear_triangle']
    bridge = rear['bridges']['seat_bridge']
    assert bridge['normal_diameter_mm'] == 10
    assert bridge['center_mm'] == pytest.approx(round_rear['bridges']['seat_bridge']['center_mm'])
    arc, = bridge['segments']
    for section in bridge['sections'][::5]:
        radial = [(a-b)/arc['radius_mm'] for a,b in zip(section['origin_mm'],arc['center_mm'])]
        assert section['axis_u'] == pytest.approx(radial)
        assert section['axis_v'] == pytest.approx([-n for n in arc['normal']])
    before = next(row for row in round_rear['clearance']['rows'] if row['stay_id'] == 'seat_bridge')
    after = next(row for row in rear['clearance']['rows'] if row['stay_id'] == 'seat_bridge')
    assert after['lower_mm'] == pytest.approx(before['lower_mm'])
    assert after['upper_mm'] == pytest.approx(before['upper_mm'] + 3)
    profile['wall_mm'] = 5
    call(engine, 'project.rear_triangle', {'document': mounted, 'configuration': config}, ok=False)


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_three_dimensional_bend_and_invalid_attachments(engine):
    doc=call(engine,'project.rear_triangle',{'document':frame()})['document'];cfg=copy.deepcopy(doc['geometry']['rear_triangle'])
    cfg['stays']['chain_left']['bends']=[{'fraction':.4,'offset_y_mm':18,'offset_z_mm':12,'radius_mm':60}]
    changed=call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':cfg}})['document']
    stay=call(engine,'frame.solve',{'document':changed})['rear_triangle']['stays']['chain_left']
    assert [p['kind'] for p in stay['segments']]==['line','arc','line']
    assert stay['sample_max_interval_mm']<=2+1e-9
    assert stay['segments'][0]['end_mm']==pytest.approx(stay['segments'][1]['start_mm'])
    assert stay['segments'][1]['end_mm']==pytest.approx(stay['segments'][2]['start_mm'])
    assert stay['self_intersection_status']=='not_certified'
    cfg['stays']['chain_left']['end_offset_mm']=[0,0,0]
    call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':cfg}},ok=False)


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_axle_diameter_comparison_does_not_claim_hub_endcap_fit(engine):
    doc=call(engine,'project.rear_triangle',{'document':frame()})['document']
    standalone=call(engine,'frame.solve',{'document':doc})['rear_triangle']['dropouts']['interface_check']
    assert standalone['axle_status']=='unknown' and standalone['wheel_axle_diameter_mm'] is None
    assembly=call(engine,'assembly.drivetrain',{'document':doc})['document']
    resolved=call(engine,'assembly.solve',{'document':assembly})['geometry']['rear_triangle']['dropouts']['interface_check']
    assert resolved['axle_status']=='diameter_only' and resolved['hub_seat_fit']=='unknown'
    assert resolved['axle_hole_diameter_mm']==12 and resolved['wheel_axle_diameter_mm']==10
    cfg=copy.deepcopy(assembly['frame']['geometry']['rear_triangle']);cfg['dropouts']['axle_diameter_mm']=8
    modified=call(engine,'project.geometry',{'document':assembly,'changes':{'rear_triangle':cfg}})['document']
    mismatch=call(engine,'assembly.solve',{'document':modified})['geometry']['rear_triangle']['dropouts']['interface_check']
    assert mismatch['axle_status']=='diameter_mismatch' and mismatch['wheel_axle_diameter_mm']==10
    assert mismatch['axle_hole_diameter_mm']==8 and mismatch['hub_seat_fit']=='unknown'


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_two_non_coplanar_bends_have_tangent_sections_and_exact_spacing(engine):
    doc=call(engine,'project.rear_triangle',{'document':frame()})['document']
    config=copy.deepcopy(doc['geometry']['rear_triangle'])
    config['stays']['chain_left']['bends']=[{'fraction':.3,'offset_y_mm':18,'offset_z_mm':12,'radius_mm':60},
                                           {'fraction':.65,'offset_y_mm':-10,'offset_z_mm':16,'radius_mm':60}]
    changed=call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':config}})['document']
    stay=call(engine,'frame.solve',{'document':changed})['rear_triangle']['stays']['chain_left']
    assert [s['kind'] for s in stay['segments']]==['line','arc','line','arc','line']
    assert stay['continuous_envelope'] == {
        'status':'separated','method':'curvature_and_distance_bounds','reason':None,'intervals_mm':None,
    }
    assert stay['length_mm'] > math.pi * 60
    normals = [segment['normal'] for segment in stay['segments'] if segment['kind']=='arc']
    assert abs(sum(a*b for a,b in zip(*normals))) < 0.999
    assert stay['sample_max_interval_mm']<=2+1e-9
    assert stay['sections'][0]['s_mm']==0 and stay['sections'][-1]['s_mm']==pytest.approx(stay['length_mm'])
    for sample in stay['sections']:
        u,v,t=(sample[key] for key in ('axis_u','axis_v','tangent'))
        assert sum(a*b for a,b in zip(u,v))==pytest.approx(0,abs=1e-9)
        assert sum(a*b for a,b in zip(u,t))==pytest.approx(0,abs=1e-9)
        assert sum(a*b for a,b in zip(v,t))==pytest.approx(0,abs=1e-9)
        assert sum(a*a for a in t)==pytest.approx(1,abs=1e-9)


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_continuous_stay_envelope_reports_distant_close_regions(engine):
    doc = call(engine,'project.rear_triangle',{'document':frame()})['document']
    patch = json.loads(Path('tests/fixtures/core_contract/v1/stay-envelope-close.json').read_text())
    doc['geometry']['rear_triangle']['stays']['chain_left'].update(patch)
    stay = call(engine,'frame.solve',{'document':doc})['rear_triangle']['stays']['chain_left']
    report = stay['continuous_envelope']
    assert report['status'] == 'inconclusive'
    assert report['reason'] == 'envelopes_may_overlap'
    a,b = [sum(interval)/2 for interval in report['intervals_mm']]
    assert b-a > math.pi * min(bend['radius_mm'] for bend in patch['bends'])

    def center(s):
        segment = next(item for item in stay['segments'] if s <= item['s1_mm'])
        fraction = (s - segment['s0_mm']) / (segment['s1_mm'] - segment['s0_mm'])
        if segment['kind'] == 'line':
            return [x + (y-x)*fraction for x,y in zip(segment['start_mm'],segment['end_mm'])]
        # Interpolate the arc in its plane using the two endpoint radii.
        angle = segment['angle_rad']
        origin = segment['center_mm']
        left = math.sin(angle*(1-fraction)) / math.sin(angle)
        right = math.sin(angle*fraction) / math.sin(angle)
        return [c + left*(x-c) + right*(y-c)
                for c,x,y in zip(origin,segment['start_mm'],segment['end_mm'])]

    assert math.dist(center(a),center(b)) < patch['diameter_mm']


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_hub_seat_must_exceed_axle_and_attachment_cannot_end_inside_recess(engine):
    doc=call(engine,'project.rear_triangle',{'document':frame()})['document']
    cfg=copy.deepcopy(doc['geometry']['rear_triangle'])
    cfg['dropouts']['hub_seat_diameter_mm']=cfg['dropouts']['axle_diameter_mm']
    call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':cfg}},ok=False)
    cfg['dropouts'].update(left_reference_y_mm=67.5,drive_reference_y_mm=-67.5,hub_seat_diameter_mm=25)
    cfg['stays']['chain_left']['end_offset_mm']=[10,0,0]
    error=call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':cfg}},ok=False)
    assert 'chain_left' in error[0]['message'] and 'recess' in error[0]['message']
    cfg['stays']['chain_left']['end_offset_mm']=[10,3.6,0]
    valid=call(engine,'project.geometry',{'document':doc,'changes':{'rear_triangle':cfg}})['document']
    rear=call(engine,'frame.solve',{'document':valid})['rear_triangle']
    assert rear['dropouts']['hub_seat_recess_depth_mm']['left']==pytest.approx(3.5)
