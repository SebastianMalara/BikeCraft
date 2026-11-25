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


def test_legacy_reference_lock_and_unsupported_pair_are_atomic():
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


def test_legacy_reference_unsupported_mode_selection_does_not_change_document():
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


@pytest.mark.parametrize('case', ['straight', 'arc', 'shell'])
def test_native_coupled_height_and_gap_recover_a_known_axle(case):
    from bikecraft.native_runtime import run, preview
    spec = create_project('gravel').geometry.model_dump()
    spec.update(chainstay=428, bb_drop=79, front_tire_height=36, rear_tire_height=50)
    if case == 'arc':
        bend = {'fraction':.27748613540120515,'offset_mm':-130.04547129612303,'radius_mm':98.27047246246272}
        spec.update(seat_angle=66.60934651264816, bb_drop=-74.20849144232105, chainstay=402.3838794703792,
                    tube_overrides={'seat_tube':stock(bends=[bend])})
    if case == 'shell':
        spec.update(bb_drop=-100, seat_angle=70)
    observed = measure(FrameSpec.model_validate(spec))
    assert observed['limiting_body'] == ('bb_shell' if case == 'shell' else 'seat_tube')
    gap = observed['rear_wheel_gap_mm']

    # Derive the desired height from the independently placed front and rear
    # axles and the common tangent to the unequal wheels.
    head = math.radians(spec['head_angle'])
    axial = spec['head_length'] + spec['lower_headset_stack'] + math.sqrt(spec['fork_length']**2-spec['fork_offset']**2)
    front_x = spec['reach'] + axial*math.cos(head) + spec['fork_offset']*math.sin(head)
    front_z = spec['stack'] - axial*math.sin(head) + spec['fork_offset']*math.cos(head)
    rear_x = -math.sqrt(spec['chainstay']**2-spec['bb_drop']**2)
    delta_z = front_z - spec['bb_drop']
    delta_x = front_x - rear_x
    front_r = spec['front_bsd']/2 + spec['front_tire_height']
    rear_r = spec['rear_bsd']/2 + spec['rear_tire_height']
    pitch = math.asin((front_r-rear_r)/math.hypot(delta_x,delta_z)) - math.atan2(delta_z,delta_x)
    height = rear_r - (rear_x*math.sin(pitch) + spec['bb_drop']*math.cos(pitch))

    document = create_project('gravel').model_dump(mode='json')
    document['geometry'].update({**spec, 'chainstay':455, 'bb_drop':65})
    values = {'reach':spec['reach'], 'stack':spec['stack'], 'rear_wheel_gap':gap, 'bb_height':height}
    solved = run('project.geometry', {'document':document,'mode':'reach_stack','values':values})['document']
    assert solved['geometry']['chainstay'] == pytest.approx(spec['chainstay'], abs=1e-7)
    assert solved['geometry']['bb_drop'] == pytest.approx(spec['bb_drop'], abs=1e-7)
    assert preview(solved)['controls']['bb_height'] == pytest.approx(height, abs=1e-7)
    assert preview(solved)['controls']['rear_wheel_gap'] == pytest.approx(gap, abs=1e-7)


def test_native_coupled_ground_targets_follow_edits_and_respect_locks():
    from bikecraft.native_runtime import NativeCoreError, run, preview
    document = run('project.new', {'preset':'gravel'})['document']
    selection = {'rear_mode':'rear_wheel_gap','bb_mode':'bb_height'}
    selected = run('project.geometry', {'document':document,'constraints':selection})['document']
    assert selected['geometry'] == document['geometry']
    original = preview(selected)['controls']
    revised = run('project.geometry', {'document':selected,
        'changes':{'rear_tire_height':55,'seat_angle':74}})['document']
    controls = preview(revised)['controls']
    for key in ('rear_wheel_gap','bb_height'):
        assert controls[key] == pytest.approx(original[key],abs=1e-7)
    for key in ('chainstay','bb_drop'):
        assert revised['geometry'][key] != selected['geometry'][key]
    assert run('document.normalize', {'document':revised})['document'] == revised

    values = {key:controls[key] for key in ('reach','stack','rear_wheel_gap','bb_height')}
    for field in ('chainstay','bb_drop'):
        locked = run('project.geometry', {'document':revised,'constraints':{'locked_fields':[field]}})['document']
        with pytest.raises(NativeCoreError, match=f'Locked geometry fields cannot change: .*{field}'):
            run('project.geometry', {'document':locked,'mode':'reach_stack',
                'values':{**values,'bb_height':values['bb_height']+15}})
    with pytest.raises(NativeCoreError, match='no unique valid solution'):
        run('project.geometry', {'document':revised,'mode':'reach_stack',
            'values':{**values,'bb_height':900}})

    with pytest.raises(NativeCoreError, match='outside the supported branch'):
        run('project.geometry', {'document':revised,'mode':'reach_stack',
            'values':{**values,'rear_wheel_gap':1e300}})


def test_native_coupled_targets_reject_two_distinct_rear_axles():
    from bikecraft.native_runtime import NativeCoreError, run, preview
    document = run('project.new', {'preset':'gravel'})['document']
    geometry = document['geometry']
    geometry.update(head_angle=82, head_length=300, stack=240, fork_length=450, fork_offset=10,
        seat_angle=89, bb_od=72, chainstay=245, bb_drop=0,
        front_bsd=800, front_tire_height=135, rear_bsd=114, rear_tire_height=13)
    head = math.radians(82)
    axial = 300 + geometry['lower_headset_stack'] + math.sqrt(450**2-10**2)
    geometry['reach'] = 225 - axial*math.cos(head) - 10*math.sin(head)
    # The ground normal is horizontal for this deliberately extreme fixture.
    # Both points have X = -240 and the same distance to the limiting BB shell.
    chainstay = math.hypot(240,20)
    gap = chainstay - 36 - 70
    for drop in (-20,20):
        witness = {**document,'geometry':{**geometry,'chainstay':chainstay,'bb_drop':drop}}
        controls = preview(witness)['controls']
        assert controls['bb_height'] == pytest.approx(310,abs=1e-7)
        assert controls['rear_wheel_gap'] == pytest.approx(gap,abs=1e-7)
    with pytest.raises(NativeCoreError, match='no unique valid solution'):
        run('project.geometry', {'document':document,'mode':'reach_stack','values':{
            'reach':geometry['reach'],'stack':geometry['stack'],'bb_height':310,'rear_wheel_gap':gap}})


@pytest.mark.parametrize('kind', ['round', 'oval', 'rectangular', 'aero'])
def test_native_projected_seat_outline_matches_straight_edge(kind):
    from bikecraft.native_runtime import run, preview
    document = run('project.new', {'preset':'gravel'})['document']
    tube = stock(kind, widths=(30,48) if kind == 'round' else (30,30))
    tube.update(reverse=True, roll_deg=35)
    if kind == 'rectangular':
        for station in tube['stations']:
            station['corner_radius_mm'] = 4
    geometry = document['geometry']
    geometry['tube_overrides'] = {'seat_tube':tube}
    angle = math.radians(geometry['seat_angle'])
    roll = math.radians(35)
    length = geometry['seat_length']
    rearward = (-math.sin(angle),-math.cos(angle))
    axis = (-math.cos(angle),math.sin(angle))

    def half_width(s):
        if kind == 'round':
            original = 1200 - (40+s)
            return (30 + (48-30)*original/1200)/2
        if kind == 'oval':
            return math.hypot(15*math.sin(roll),20*math.cos(roll))
        if kind == 'aero':
            return 20*math.cos(roll)
        return 11*math.sin(roll) + 16*math.cos(roll) + 4

    start = tuple(v*half_width(0) for v in rearward)
    end = tuple(axis[i]*length + rearward[i]*half_width(length) for i in range(2))
    drop = geometry['bb_drop']
    axle = (-math.sqrt(geometry['chainstay']**2-drop**2),drop)
    delta = tuple(end[i]-start[i] for i in range(2))
    factor = sum((axle[i]-start[i])*delta[i] for i in range(2))/sum(d*d for d in delta)
    assert 0 < factor < 1
    contact = tuple(start[i]+factor*delta[i] for i in range(2))
    wheel_radius = geometry['rear_bsd']/2+geometry['rear_tire_height']
    expected = math.dist(axle,contact)-wheel_radius

    result = preview(document)['controls']['rear_wheel_gap_detail']
    assert result['limiting_body'] == 'seat_tube'
    assert result['rear_wheel_gap_mm'] == pytest.approx(expected,abs=1e-8)
    assert result['witness']['body_mm'] == pytest.approx(contact,abs=1e-8)
    assert 'outline_error_bound_mm' not in result
    values = {'reach':geometry['reach'],'stack':geometry['stack'],'rear_wheel_gap':expected+8}
    solved = run('project.geometry',{'document':document,'mode':'reach_stack','values':values})['document']
    assert preview(solved)['controls']['rear_wheel_gap'] == pytest.approx(expected+8,abs=1e-8)


@pytest.mark.parametrize('kind', ['oval', 'aero'])
def test_native_curved_taper_agrees_with_independent_dense_outline(kind):
    from bikecraft.native_runtime import run, preview
    from bikecraft.tubing import resolve_tube
    bend = {'fraction':.27748613540120515,'offset_mm':-130.04547129612303,'radius_mm':98.27047246246272}
    tube = stock(kind,widths=(28,52),bends=[bend])
    tube.update(reverse=True, roll_deg=37 if kind == 'oval' else 124)
    for station, height in zip(tube['stations'], (62,31) if kind == 'oval' else (64,65), strict=True):
        station['height_mm'] = height
    document = run('project.new',{'preset':'gravel'})['document']
    geometry = document['geometry']
    geometry.update(seat_length=480, seat_angle=66.60934651264816,bb_drop=-74.20849144232105,
                    chainstay=402.3838794703792,tube_overrides={'seat_tube':tube})
    spec = FrameSpec.model_validate(geometry)
    angle = math.radians(spec.seat_angle)
    roll = math.radians(tube['roll_deg'])
    end = [-spec.seat_length*math.cos(angle),0,spec.seat_length*math.sin(angle)]
    resolved = resolve_tube(spec.tube_overrides['seat_tube'],[0,0,0],end)
    axle = (-math.sqrt(spec.chainstay**2-spec.bb_drop**2),spec.bb_drop)
    closest = (math.inf,None,None)
    for segment in resolved['path']['segments']:
        x0,_,z0 = segment['start_mm']
        x1,_,z1 = segment['end_mm']
        dx,dz = x1-x0,z1-z0
        start,finish = segment['s0_mm'],segment['s1_mm']
        arc = segment['kind'] == 'arc'
        if arc:
            cx,_,cz = segment['center_mm']
            phase = math.atan2(z0-cz,x0-cx)
            radius = segment['radius_mm']
            sweep = -segment['normal'][1]*segment['angle_rad']
        else:
            nx,nz = -dz/math.hypot(dx,dz),dx/math.hypot(dx,dz)
        count = math.ceil((finish-start)/.02)
        for i in range(count+1):
            t = i/count
            material = (1200-40-start-(finish-start)*t)/1200
            a = (28+24*material)/2
            if kind == 'oval':
                b = (62-31*material)/2
                widths = [math.hypot(a*math.sin(roll),b*math.cos(roll))]*2
            else:
                b = (64+material)/2
                widths = [max(a+side*(a-b)*math.cos(roll),side*b*math.cos(roll)) for side in (-1,1)]
            if arc:
                theta = phase+sweep*t
                nx,nz = -math.copysign(1,sweep)*math.cos(theta),-math.copysign(1,sweep)*math.sin(theta)
                center = (cx+radius*math.cos(theta),cz+radius*math.sin(theta))
            else:
                center = (x0+dx*t,z0+dz*t)
            for side,width in zip((-1,1),widths,strict=True):
                point = (center[0]+side*width*nx,center[1]+side*width*nz)
                dist = math.dist(axle,point)
                if dist < closest[0]:
                    closest = (dist,segment['kind'],t)
    assert closest[1] == 'arc' and .05 < closest[2] < .95
    result = preview(document)['controls']['rear_wheel_gap_detail']
    expected = closest[0] - (spec.rear_bsd/2+spec.rear_tire_height)
    assert result['outline_error_bound_mm'] == .01
    assert result['rear_wheel_gap_mm'] == pytest.approx(expected,abs=.01)

    values = {'reach':spec.reach,'stack':spec.stack,'rear_wheel_gap':5,'bb_height':300}
    solved = run('project.geometry',{'document':document,'mode':'reach_stack','values':values})['document']
    controls = preview(solved)['controls']
    assert controls['rear_wheel_gap'] == pytest.approx(5,abs=1e-7)
    assert controls['bb_height'] == pytest.approx(300,abs=1e-7)
    assert run('document.normalize',{'document':solved})['document'] == solved


@pytest.mark.parametrize('roll,drop,tip_limits', [(60,-60,False),(60,120,True),(120,120,False)])
def test_native_aero_taper_follows_disc_to_tip_transition(roll, drop, tip_limits):
    from bikecraft.native_runtime import run, preview
    document = run('project.new',{'preset':'gravel'})['document']
    geometry = document['geometry']
    tube = stock('aero')
    tube.update(stock_length_mm=500,trim_start_mm=0,roll_deg=roll)
    tube['stations'][0]['height_mm'] = 38
    tube['stations'][1].update(s_mm=500,height_mm=68)
    geometry.update(bb_drop=drop,bb_od=28,tube_overrides={'seat_tube':tube})
    angle = math.radians(geometry['seat_angle'])
    axis = (-math.cos(angle),math.sin(angle))
    rearward = (-math.sin(angle),-math.cos(angle))
    wheel = (-math.sqrt(geometry['chainstay']**2-drop**2),drop)
    # At 60°, the rearward disc support is 22.5 - height/4 and the
    # tip support is height/4. At 120° the rearward disc always governs.
    if roll == 120:
        slope,offset = .015,17.
    elif tip_limits:
        slope,offset = .015,9.5
    else:
        slope,offset = -.015,13.
    start = tuple(offset*v for v in rearward)
    direction = tuple(a+slope*n for a,n in zip(axis,rearward,strict=True))
    station = sum((p-q)*d for p,q,d in zip(wheel,start,direction,strict=True))/sum(d*d for d in direction)
    assert 0 < station < geometry['seat_length']
    if roll == 60:
        assert (38+.06*station > 45) == tip_limits
    witness = tuple(p+station*d for p,d in zip(start,direction,strict=True))
    expected = math.dist(wheel,witness) - (geometry['rear_bsd']/2+geometry['rear_tire_height'])
    detail = preview(document)['controls']['rear_wheel_gap_detail']
    assert 'outline_error_bound_mm' not in detail
    assert detail['witness']['body_mm'] == pytest.approx(witness,abs=1e-8)
    assert detail['rear_wheel_gap_mm'] == pytest.approx(expected,abs=1e-8)


def test_native_fixed_drop_preserves_gap_and_can_repair_a_legacy_document():
    from bikecraft.native_runtime import NativeCoreError, run, preview
    document = run('project.new', {'preset':'gravel'})['document']
    document = run('project.geometry', {'document':document,
        'constraints':{'rear_mode':'rear_wheel_gap'}})['document']
    before = preview(document)['controls']
    edited = run('project.geometry', {'document':document,
        'changes':{'bb_drop':82,'seat_angle':74,'rear_tire_height':55}})['document']
    after = preview(edited)['controls']
    assert after['rear_wheel_gap'] == pytest.approx(before['rear_wheel_gap'],abs=1e-7)
    assert after['bb_drop'] == 82
    assert after['chainstay'] != before['chainstay']
    with pytest.raises(NativeCoreError, match='Chainstay is derived'):
        run('project.geometry',{'document':edited,'changes':{'chainstay':450}})
    locked = run('project.geometry',{'document':edited,'constraints':{'locked_fields':['chainstay']}})['document']
    with pytest.raises(NativeCoreError, match='Locked geometry fields cannot change: .*chainstay'):
        run('project.geometry',{'document':locked,'changes':{'rear_tire_height':60}})
    direct = run('project.geometry',{'document':edited,'changes':{'chainstay':450},
        'constraints':{'rear_mode':'chainstay'}})['document']
    assert direct['geometry']['chainstay'] == 450

    import json
    from pathlib import Path
    old = json.loads(Path('examples/advanced-tubing.json').read_text())
    old['constraints']['rear_mode'] = 'rear_wheel_gap'
    old['geometry'].update(chainstay=205,bb_drop=120,seat_angle=55)
    assert preview(old)['controls']['rear_wheel_gap'] is None
    renamed = run('project.geometry',{'document':old,'changes':{'name':'Telaio da recuperare'}})['document']
    assert renamed['geometry']['chainstay'] == 205
    repaired = run('project.geometry',{'document':renamed,'changes':{'seat_angle':79}})['document']
    assert repaired['geometry']['chainstay'] == 205
    assert preview(repaired)['controls']['rear_wheel_gap'] is not None


def test_native_fixed_drop_slider_needs_direct_mode_when_frame_is_locked():
    import copy
    from bikecraft.native_runtime import NativeCoreError, run, preview
    document = run('project.new', {'preset':'gravel'})['document']
    document = run('project.rear_triangle', {'document':document})['document']
    config = copy.deepcopy(document['geometry']['rear_triangle'])
    config['dropouts'].update(mode='slider',slider_min_mm=-5,slider_max_mm=5)
    active = run('project.geometry', {'document':document,'changes':{'rear_triangle':config},
        'constraints':{'rear_mode':'rear_wheel_gap'}})['document']
    config['dropouts']['slider_position_mm'] = 3
    unlocked = run('project.rear_triangle',{'document':active,'configuration':config})['document']
    assert unlocked['geometry']['chainstay'] == active['geometry']['chainstay']
    assert unlocked['geometry']['rear_triangle']['dropouts']['slider_position_mm'] == 3

    locked = run('project.geometry',{'document':active,'constraints':{'frame_locked':True}})['document']
    with pytest.raises(NativeCoreError,match='Chainstay is derived'):
        run('project.rear_triangle',{'document':locked,'configuration':config})
    released = run('project.geometry',{'document':locked,'changes':{'rear_triangle':config},
        'constraints':{'rear_mode':'chainstay'}})['document']
    before = preview(locked)['controls']
    after = preview(released)['controls']
    assert after['rear_horizontal'] == pytest.approx(before['rear_horizontal']+3,abs=1e-7)


@pytest.mark.parametrize('offset,rear_key,rear_value,drop', [
    (-24,'chainstay',435,82), (28,'rear_horizontal',415,72),
])
def test_native_axle_seat_control_solves_signed_bend(offset,rear_key,rear_value,drop):
    from bikecraft.native_runtime import run, preview, NativeCoreError
    doc = run('project.new',{'preset':'gravel'})['document']
    spec = doc['geometry']
    angle = math.radians(spec['seat_angle'])
    cap = (-spec['seat_length']*math.cos(angle),spec['seat_length']*math.sin(angle))
    corner = (-spec['seat_bend_height']/math.tan(angle)+offset,spec['seat_bend_height'])
    direction = (cap[0]-corner[0],cap[1]-corner[1])
    x = math.sqrt(rear_value**2-drop**2) if rear_key == 'chainstay' else rear_value
    rear_normal = (-direction[1],direction[0])
    target = ((-x-cap[0])*rear_normal[0]+(drop-cap[1])*rear_normal[1])/math.hypot(*direction)-spec['seat_od']/2
    values = {'reach':spec['reach'],'stack':spec['stack'],rear_key:rear_value,
              'bb_drop':drop,'rear_axle_to_seat_tube':target}
    result = run('project.geometry',{'document':doc,'mode':'reach_stack','values':values})['document']
    measured = preview(result)['controls']
    assert measured['rear_axle_to_seat_tube'] == pytest.approx(target,abs=1e-7)
    assert result['geometry']['seat_bend_offset'] == pytest.approx(offset,abs=1e-7)
    assert measured[rear_key] == pytest.approx(rear_value,abs=1e-7)
    assert run('document.normalize',{'document':result})['document'] == result
    later = run('project.geometry',{'document':result,'changes':{'bb_drop':drop+5}})['document']
    later_controls = preview(later)['controls']
    assert later_controls['rear_axle_to_seat_tube'] == pytest.approx(target,abs=1e-7)
    assert later_controls[rear_key] == pytest.approx(rear_value,abs=1e-7)
    locked = run('project.geometry',{'document':result,'constraints':{'locked_fields':['seat_bend_offset']}})['document']
    with pytest.raises(NativeCoreError,match='Locked geometry fields cannot change: .*seat_bend_offset'):
        run('project.geometry',{'document':locked,'changes':{'bb_drop':drop+5}})
    for extra,error in [({'rear_axle_to_seat_tube':1000},'no unique offset'),
                        ({'rear_wheel_gap':15},'Choose one control per rear/BB dimension')]:
        with pytest.raises(NativeCoreError,match=error):
            run('project.geometry',{'document':doc,'mode':'reach_stack','values':{**values,**extra}})


def test_native_axle_seat_control_rejects_competing_piantone_controls():
    import json
    from pathlib import Path
    from bikecraft.native_runtime import NativeCoreError, run
    frame = run('project.new',{'preset':'gravel'})['document']
    select = {'rear_mode':'rear_axle_seat_direct'}
    shaped = json.loads(Path('examples/advanced-tubing.json').read_text())
    with pytest.raises(NativeCoreError,match='requires an available reference'):
        run('project.geometry',{'document':shaped,'constraints':select})
    with pytest.raises(NativeCoreError,match='conflicts with top tube angle'):
        run('project.geometry',{'document':frame,'changes':{'seat_joint_inset':15},
            'constraints':{**select,'mode':'effective_top_tube_angle'}})


@pytest.mark.parametrize('rear_mode,rear_key', [
    ('rear_axle_seat_direct','chainstay'),('rear_axle_seat_horizontal','rear_horizontal'),
])
def test_native_axle_seat_and_radial_height_solve_in_order(rear_mode,rear_key):
    from bikecraft.native_runtime import run, preview
    frame = run('project.new',{'preset':'gravel'})['document']
    seated = run('assembly.seating',{'document':frame,
        'changes':{'position_control':{'mode':'height','height_mm':750}}})['document']
    selected = run('project.geometry',{'document':seated,'constraints':{'rear_mode':rear_mode}})['document']
    initial = preview(selected)
    assert initial['document']['frame']['geometry'] == seated['frame']['geometry']
    target = initial['controls']['rear_axle_to_seat_tube'] - 17
    values = {key:initial['controls'][key] for key in ('reach','stack',rear_key)}
    values['rear_axle_to_seat_tube'] = target
    edited = run('project.geometry',{'document':selected,'mode':'reach_stack','values':values})['document']
    solved = preview(edited)
    assert solved['controls']['rear_axle_to_seat_tube'] == pytest.approx(target,abs=1e-7)
    assert solved['controls'][rear_key] == pytest.approx(values[rear_key],abs=1e-7)
    assert math.hypot(*solved['seating']['datums']['extended_saddle_reference']) == pytest.approx(750,abs=1e-7)
    assert edited['seating']['exposed_length_mm'] != pytest.approx(selected['seating']['exposed_length_mm'],abs=1e-6)
    assert edited['frame']['geometry']['seat_bend_offset'] < 0
    assert run('document.normalize',{'document':edited})['document'] == edited


def test_native_axle_seat_rejects_bend_change_with_cockpit_distances():
    from bikecraft.native_runtime import run, NativeCoreError
    frame = run('project.new',{'preset':'gravel'})['document']
    document = run('assembly.front_end',{'document':frame})['document']
    document = run('assembly.seating',{'document':document})['document']
    selected = run('project.geometry',{'document':document,
        'constraints':{'mode':'handlebar_distances','rear_mode':'rear_axle_seat_direct'}})['document']
    with pytest.raises(NativeCoreError,match='Changing the seat bend conflicts'):
        run('project.geometry',{'document':selected,'changes':{'chainstay':445}})


@pytest.mark.parametrize('saddle_mode,datum,rear', [
    ('saddle_xy','extended_saddle_reference','chainstay'),
    ('clamp_xy','extended_clamp','rear_horizontal'),
])
def test_native_combined_axle_and_xy_recover_known_pose(saddle_mode,datum,rear):
    from bikecraft.native_runtime import NativeCoreError, run, preview
    doc = run('assembly.seating',{'document':run('project.new',{'preset':'gravel'})['document']})['document']
    witness = {**doc,'frame':{**doc['frame'],'geometry':{**doc['frame']['geometry'],
        'seat_angle':75,'seat_bend_offset':-25}},'seating':{**doc['seating'],'exposed_length_mm':230}}
    known = preview(witness)
    x,_,z = run('assembly.solve',{'document':witness})['seating']['datums'][datum]
    values = {k:known['controls'][k] for k in ('reach','stack',rear,'rear_axle_to_seat_tube')}
    target = {'mode':saddle_mode,'x_mm':x,'z_mm':z}
    result = run('project.geometry',{'document':doc,'mode':'reach_stack','values':values,
        'seating_changes':{'position_control':target}})['document']
    geometry = result['frame']['geometry']
    assert geometry['seat_angle'] == pytest.approx(75,abs=1e-7)
    assert geometry['seat_bend_offset'] == pytest.approx(-25,abs=1e-7)
    assert result['seating']['exposed_length_mm'] == pytest.approx(230,abs=1e-7)
    normalized = run('document.normalize',{'document':result})['document']
    assert normalized == result
    assert run('project.geometry',{'document':normalized})['document'] == result
    revised = run('project.geometry',{'document':normalized,'changes':{'bb_drop':81}})['document']
    solved = preview(revised)
    assert solved['controls'][rear] == pytest.approx(values[rear],abs=1e-7)
    assert solved['controls']['rear_axle_to_seat_tube'] == pytest.approx(values['rear_axle_to_seat_tube'],abs=1e-7)
    assert run('assembly.solve', {'document':revised})['seating']['datums'][datum] == pytest.approx((x,0,z),abs=1e-7)
    assert revised['frame']['geometry']['seat_angle'] != pytest.approx(geometry['seat_angle'],abs=1e-6)
    locked = run('project.geometry',{'document':result,'constraints':{'locked_fields':['seat_angle']}})['document']
    with pytest.raises(NativeCoreError,match='Locked geometry fields cannot change: .*seat_angle'):
        run('project.geometry',{'document':locked,'changes':{'bb_drop':81}})
    with pytest.raises(NativeCoreError,match='require an independent front control'):
        run('project.geometry',{'document':result,'constraints':{'mode':'effective_top_tube_stack'}})
    with pytest.raises(NativeCoreError,match='no unique valid solution'):
        run('project.geometry',{'document':result,'mode':'reach_stack',
            'values':{**values,'rear_axle_to_seat_tube':1000}})
