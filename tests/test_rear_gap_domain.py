"""Independent geometry and transaction witnesses for the side-view rear gap."""
import math
import pytest
from bikecraft.models import FrameSpec
from bikecraft.projects import create_project, geometry_controls, apply_geometry_transaction
from bikecraft.rear_gap import measure, _closest


def stock(kind='round', widths=(30, 30), bends=()):
    return {'stock_length_mm': 1200, 'trim_start_mm': 40, 'source': 'study',
            'stations': [{'s_mm': s, 'kind': kind, 'width_mm': w,
                          'height_mm': w if kind == 'round' else 40, 'wall_mm': 1}
                         for s,w in zip((0,1200), widths)], 'bends': list(bends)}


def test_straight_tube_matches_independent_projection_and_inverse():
    doc=create_project('gravel'); s=doc.geometry
    angle=math.radians(s.seat_angle)
    horizontal=math.sqrt(s.chainstay**2-s.bb_drop**2)
    expected=horizontal*math.sin(angle)-s.bb_drop*math.cos(angle)-s.seat_od/2-(s.rear_bsd/2+s.rear_tire_height)
    detail=measure(s)
    assert detail['limiting_body']=='seat_tube'
    assert detail['rear_wheel_gap_mm']==pytest.approx(expected, abs=1e-9)
    values={'reach':s.reach,'stack':s.stack,'rear_wheel_gap':12}
    changed=apply_geometry_transaction(doc,mode='reach_stack',values=values)
    assert geometry_controls(changed)['rear_wheel_gap']==pytest.approx(12,abs=1e-8)
    assert changed.constraints.rear_mode=='rear_wheel_gap'
    assert doc.geometry.chainstay==s.chainstay


def test_flat_cap_is_not_a_rounded_capsule():
    cap={'kind':'line','a':[0.,-2.], 'b':[0.,2.]}
    distance,point=_closest(cap,[-3.,5.])
    assert distance==pytest.approx(math.sqrt(18))
    assert point==[0.,2.]


def test_bent_custom_and_unsupported_profiles():
    bent=stock(bends=[{'fraction':.4,'offset_mm':15,'radius_mm':80}])
    detail=measure(FrameSpec(tube_overrides={'seat_tube':bent}))
    assert detail['status']=='available'
    assert len(detail['witness']['body_mm'])==2
    for part in (stock('oval'), stock(widths=(30,35))):
        result=measure(FrameSpec(tube_overrides={'seat_tube':part}))
        assert result['status']=='unsupported'
        assert result['rear_wheel_gap_mm'] is None
        assert result['reason']=='Seat tube profile must be circular and constant diameter'


def test_transaction_lock_and_coupled_bb_height_are_atomic():
    doc=create_project('gravel'); s=doc.geometry
    locked=doc.model_copy(update={'constraints':doc.constraints.model_copy(update={'locked_fields':['chainstay']})})
    values={'reach':s.reach,'stack':s.stack,'rear_wheel_gap':12}
    with pytest.raises(ValueError,match='Locked geometry'):
        apply_geometry_transaction(locked,mode='reach_stack',values=values)
    with pytest.raises(ValueError,match='BB height cannot be controlled together'):
        apply_geometry_transaction(doc,mode='reach_stack',values={**values,'bb_height':300})
    assert doc.geometry.chainstay==s.chainstay


def test_cut_portion_only_and_reversed_stock():
    part=stock()
    part['trim_start_mm']=100
    part['stations']=[{'s_mm':s,'kind':'round','width_mm':w,'height_mm':w,'wall_mm':1}
                      for s,w in [(0,45),(50,30),(800,30),(1200,45)]]
    for reverse in (False, True):
        part['reverse']=reverse
        if reverse:
            # The reversed cut occupies original stock [620,1100], where it tapers.
            assert measure(FrameSpec(tube_overrides={'seat_tube':part}))['status']=='unsupported'
        else:
            assert measure(FrameSpec(tube_overrides={'seat_tube':part}))['status']=='available'


def test_incompatible_mode_selection_does_not_change_document():
    doc=create_project('gravel')
    height_mode=apply_geometry_transaction(doc,constraints={'bb_mode':'bb_height'})
    with pytest.raises(ValueError,match='BB height cannot be controlled together'):
        apply_geometry_transaction(height_mode,constraints={'rear_mode':'rear_wheel_gap'})
    s=doc.geometry
    with pytest.raises(ValueError,match='BB height cannot be controlled together'):
        apply_geometry_transaction(height_mode,mode='reach_stack',values={'reach':s.reach,'stack':s.stack,'rear_wheel_gap':12})
    assert height_mode.constraints.rear_mode=='chainstay'


def test_bottom_bracket_limiting_gap_has_analytic_value():
    s=FrameSpec(seat_angle=70,bb_drop=-100,seat_bend_offset=0)
    result=measure(s)
    assert result['limiting_body']=='bb_shell'
    assert result['rear_wheel_gap_mm']==pytest.approx(s.chainstay-s.bb_od/2-(s.rear_bsd/2+s.rear_tire_height),abs=1e-9)


def test_arc_interior_minimum_and_negative_gap():
    # Construct the corner from the chord basis, then the fillet from the
    # incoming/outgoing tangents; no production path or sampling helper is used.
    bend={'fraction':.27748613540120515,'offset_mm':-130.04547129612303,'radius_mm':98.27047246246272}
    s=FrameSpec(seat_angle=66.60934651264816,bb_drop=-74.20849144232105,
                chainstay=402.3838794703792,tube_overrides={'seat_tube':stock(bends=[bend])})
    angle=math.radians(s.seat_angle)
    end=(-s.seat_length*math.cos(angle),s.seat_length*math.sin(angle))
    transverse=(math.sin(angle),math.cos(angle))
    corner=tuple(end[i]*bend['fraction']+transverse[i]*bend['offset_mm'] for i in (0,1))
    n1=math.hypot(*corner); incoming=tuple(v/n1 for v in corner)
    outgoing_raw=tuple(end[i]-corner[i] for i in (0,1)); n2=math.hypot(*outgoing_raw)
    outgoing=tuple(v/n2 for v in outgoing_raw)
    cross=incoming[0]*outgoing[1]-incoming[1]*outgoing[0]
    dot=sum(incoming[i]*outgoing[i] for i in (0,1))
    tangent=bend['radius_mm']*math.tan(math.atan2(abs(cross),dot)/2)
    entry=tuple(corner[i]-incoming[i]*tangent for i in (0,1))
    sign=1 if cross>0 else -1
    center=(entry[0]-sign*incoming[1]*bend['radius_mm'],entry[1]+sign*incoming[0]*bend['radius_mm'])
    wheel=(-math.sqrt(s.chainstay**2-s.bb_drop**2),s.bb_drop)
    d=math.dist(center,wheel); outer=bend['radius_mm']+15
    expected=d-outer-(s.rear_bsd/2+s.rear_tire_height)
    detail=measure(s)
    assert detail['limiting_body']=='seat_tube' and expected<0
    assert detail['rear_wheel_gap_mm']==pytest.approx(expected,abs=1e-8)
    witness=[center[i]+outer*(wheel[i]-center[i])/d for i in (0,1)]
    assert detail['witness']['body_mm']==pytest.approx(witness,abs=1e-8)


def test_branch_and_unreachable_target_rejected():
    from bikecraft.rear_gap import inverse
    s=FrameSpec(seat_angle=60,chainstay=201,bb_drop=150,seat_bend_offset=0)
    assert measure(s)['reason']=='Rear axle must remain behind the complete seat tube and BB'
    with pytest.raises(ValueError,match='no solution on the supported branch'):
        inverse(FrameSpec(seat_bend_offset=0),1000)


def test_constant_od_allows_variable_wall_and_two_bend_roundtrip():
    tube=stock(bends=[{'fraction':.3,'offset_mm':15,'radius_mm':70},
                      {'fraction':.65,'offset_mm':-10,'radius_mm':80}])
    tube['stations'][1]['wall_mm']=.8
    doc=create_project('gravel')
    changed=apply_geometry_transaction(doc,changes={'tube_overrides':{'seat_tube':tube}})
    s=changed.geometry; gap=measure(s)['rear_wheel_gap_mm']
    assert gap is not None
    revised=apply_geometry_transaction(changed,mode='reach_stack',values={'reach':s.reach,'stack':s.stack,'rear_wheel_gap':gap+5})
    assert measure(revised.geometry)['rear_wheel_gap_mm']==pytest.approx(gap+5,abs=1e-8)


def test_native_and_reference_agree_on_multibend_transaction():
    from bikecraft.native_runtime import execute as native_execute
    from bikecraft.reference_engine import execute as reference_execute
    doc=create_project('gravel')
    tube=stock(bends=[{'fraction':.3,'offset_mm':15,'radius_mm':70},
                      {'fraction':.65,'offset_mm':-10,'radius_mm':80}])
    doc=apply_geometry_transaction(doc,changes={'tube_overrides':{'seat_tube':tube}})
    s=doc.geometry
    request={'contract_version':1,'operation':'project.geometry','payload':{'document':doc.model_dump(mode='json'),
        'mode':'reach_stack','values':{'reach':s.reach,'stack':s.stack,'rear_wheel_gap':12}}}
    reference=reference_execute(request);native=native_execute(request)
    assert reference['ok'] and native['ok'], (reference,native)
    native_spec=FrameSpec.model_validate(native['result']['document']['geometry'])
    reference_spec=FrameSpec.model_validate(reference['result']['document']['geometry'])
    assert native_spec.chainstay==pytest.approx(reference_spec.chainstay,abs=1e-7)
    assert measure(native_spec)['rear_wheel_gap_mm']==pytest.approx(12,abs=1e-7)


def test_whole_geometry_top_cap_endpoint_is_flat():
    s=FrameSpec(seat_angle=70.34644206194338,seat_length=228.16797875442575,
                seat_bend_height=68.32652843992547,seat_bend_offset=53.960877466444316,
                bb_drop=65.99372484668896,chainstay=443.0547720608723)
    angle=math.radians(s.seat_angle)
    top=(-s.seat_length*math.cos(angle),s.seat_length*math.sin(angle))
    corner=(-s.seat_bend_height/math.tan(angle)+s.seat_bend_offset,s.seat_bend_height)
    dx,dz=top[0]-corner[0],top[1]-corner[1]
    length=math.hypot(dx,dz)
    edge=(top[0]-dz/length*s.seat_od/2,top[1]+dx/length*s.seat_od/2)
    axle=(-math.sqrt(s.chainstay**2-s.bb_drop**2),s.bb_drop)
    result=measure(s)
    assert result['limiting_body']=='seat_tube'
    assert result['witness']['body_mm']==pytest.approx(edge,abs=1e-8)
    assert result['rear_wheel_gap_mm']==pytest.approx(math.dist(axle,edge)-(s.rear_bsd/2+s.rear_tire_height),abs=1e-8)
