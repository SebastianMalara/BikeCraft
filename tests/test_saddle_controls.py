import math
import pytest
from bikecraft.assembly import add_seating, resolve_assembly
from bikecraft.project_edits import apply_project_changes
from bikecraft.projects import create_project


def edit(doc, seating_changes=None, changes=None, constraints=None):
    return apply_project_changes(doc,changes or {},{},seating_changes=seating_changes or {},constraints=constraints)


def pose(doc): return resolve_assembly(doc)['seating']


def test_height_persists_when_rail_and_dropper_change():
    doc=add_seating(create_project())
    controlled=edit(doc,{'position_control':{'mode':'height','height_mm':750}})
    changed=edit(controlled,{'saddle_fore_aft_mm':30,'post_kind':'dropper','dropper_travel_mm':100,'dropper_compression_mm':40})
    resolved=pose(changed)
    assert math.dist(resolved['datums']['extended_saddle_reference'],[0,0,0])==pytest.approx(750,abs=1e-7)
    assert math.dist(resolved['datums']['saddle_reference'],[0,0,0])<750
    cleared=edit(changed,{'position_control':None})
    assert cleared.seating.exposed_length_mm==changed.seating.exposed_length_mm
    assert 'position_control' not in cleared.model_dump(mode='json')['seating']


def test_xy_and_clamp_preserve_targets_and_offset_moves_only_reference():
    doc=add_seating(create_project()); old=pose(doc)['datums']['extended_saddle_reference']
    target={'mode':'saddle_xy','x_mm':old[0]-10,'z_mm':old[2]+4}
    controlled=edit(doc,{'position_control':target})
    after=edit(controlled,{'saddle_fore_aft_mm':20,'saddle_reference_offset_x_mm':10,'saddle_reference_offset_z_mm':-3})
    resolved=pose(after)
    assert resolved['datums']['extended_saddle_reference'][::2]==pytest.approx([target['x_mm'],target['z_mm']],abs=1e-7)
    current=pose(doc); shifted=edit(doc,{'saddle_reference_offset_x_mm':10})
    assert pose(shifted)['datums']['saddle_top']==current['datums']['saddle_top']
    assert pose(shifted)['primitives']==current['primitives']
    p=pose(doc)['datums']['extended_clamp']
    clamp=edit(doc,{'position_control':{'mode':'clamp_xy','x_mm':p[0]-6,'z_mm':p[2]+3}})
    changed=edit(clamp,{'saddle_fore_aft_mm':20})
    assert changed.frame.geometry.seat_angle==pytest.approx(clamp.frame.geometry.seat_angle)
    assert pose(changed)['datums']['extended_clamp'][::2]==pytest.approx([p[0]-6,p[2]+3],abs=1e-7)


def test_locked_and_conflicting_controls_are_atomic():
    doc=add_seating(create_project()); old=pose(doc)['datums']['extended_saddle_reference']
    locked=edit(doc,constraints={'locked_fields':['seat_angle']})
    with pytest.raises(ValueError,match='Locked geometry'):
        edit(locked,{'position_control':{'mode':'saddle_xy','x_mm':old[0]-10,'z_mm':old[2]}})
    c=edit(doc,{'position_control':{'mode':'height','height_mm':750}})
    with pytest.raises(ValueError,match='Cannot edit exposed length'):
        edit(c,{'exposed_length_mm':200})
    with pytest.raises(ValueError,match='no unique valid solution'):
        edit(doc,{'position_control':{'mode':'height','height_mm':50}})


def test_custom_two_bend_xy_and_saved_target_mismatch():
    from bikecraft.assembly import AssemblyDocument
    doc=add_seating(create_project())
    tube={'stock_length_mm':1200,'trim_start_mm':0,'source':'test',
          'stations':[{'s_mm':s,'kind':'round','width_mm':30,'height_mm':30,'wall_mm':1} for s in (0,1200)],
          'bends':[{'fraction':.3,'offset_mm':15,'radius_mm':70},{'fraction':.65,'offset_mm':-10,'radius_mm':80}]}
    doc=edit(doc,changes={'tube_overrides':{'seat_tube':tube}})
    p=pose(doc)['datums']['extended_saddle_reference']
    target={'mode':'saddle_xy','x_mm':p[0]-8,'z_mm':p[2]+4}
    result=edit(doc,{'position_control':target})
    assert pose(result)['datums']['extended_saddle_reference'][::2]==pytest.approx([target['x_mm'],target['z_mm']],abs=1e-7)
    raw=result.model_dump(mode='json');raw['seating']['exposed_length_mm']+=10
    with pytest.raises(ValueError,match='does not match resolved geometry'):
        pose(AssemblyDocument.model_validate(raw))


def test_conflicting_xy_angle_and_offset_input_rejected():
    doc=add_seating(create_project()); p=pose(doc)['datums']['extended_clamp']
    doc=edit(doc,{'position_control':{'mode':'clamp_xy','x_mm':p[0], 'z_mm':p[2]}})
    with pytest.raises(ValueError,match='Cannot edit seat angle'):
        edit(doc,changes={'seat_angle':75})
    for value in (True,float('nan'),501):
        with pytest.raises(ValueError): edit(doc,{'saddle_reference_offset_x_mm':value})


def test_saddle_xy_preserves_active_frame_controls_and_original_lock():
    from bikecraft.projects import geometry_controls
    doc=add_seating(create_project('gravel'))
    frame=doc.frame; c=geometry_controls(frame)
    doc=apply_project_changes(doc,{}, {},mode='effective_top_tube_stack',
          values={'effective_top_tube':c['effective_top_tube'],'stack':c['stack'],'rear_horizontal':c['rear_horizontal'],'bb_drop':c['bb_drop']})
    before=geometry_controls(doc.frame); p=pose(doc)['datums']['extended_clamp']
    edited=edit(doc,{'position_control':{'mode':'clamp_xy','x_mm':p[0]-10,'z_mm':p[2]+5}})
    after=geometry_controls(edited.frame)
    for key in ('effective_top_tube','stack','rear_horizontal','bb_drop'):
        assert after[key]==pytest.approx(before[key],abs=1e-7)
    locked=edit(doc,constraints={'frame_locked':True})
    with pytest.raises(ValueError,match='Locked geometry'):
        edit(locked,{'position_control':{'mode':'clamp_xy','x_mm':p[0]-10,'z_mm':p[2]+5}},constraints={'frame_locked':False})


def test_simultaneous_travel_and_geometry_use_final_exposure():
    doc=add_seating(create_project())
    controlled=edit(doc,{'position_control':{'mode':'height','height_mm':750}})
    assert controlled.seating.exposed_length_mm < 240
    changed=edit(controlled,{'post_kind':'dropper','dropper_travel_mm':240},changes={'seat_length':400})
    assert changed.seating.exposed_length_mm >= 250
    assert math.dist(pose(changed)['datums']['extended_saddle_reference'],[0,0,0])==pytest.approx(750,abs=1e-7)


def test_reference_and_native_position_transaction_parity():
    from bikecraft.native_runtime import execute as native
    from bikecraft.reference_engine import execute as reference
    base=add_seating(create_project('gravel')).model_dump(mode='json')
    point=pose(add_seating(create_project('gravel')))['datums']['extended_saddle_reference']
    requests=[{'operation':'assembly.seating','payload':{'document':base,'changes':{'position_control':control}}}
              for control in ({'mode':'height','height_mm':750},
                              {'mode':'saddle_xy','x_mm':point[0]-10,'z_mm':point[2]+5})]
    requests[0]['payload']['changes']['saddle_reference_offset_x_mm']=8
    for request in requests:
        request['contract_version']=1
        ref=reference(request); actual=native(request)
        assert ref['ok'] and actual['ok'],(ref,actual)
        a=ref['result']['document'];b=actual['result']['document']
        assert b['seating']['exposed_length_mm']==pytest.approx(a['seating']['exposed_length_mm'],abs=1e-8)
        assert b['frame']['geometry']['seat_angle']==pytest.approx(a['frame']['geometry']['seat_angle'],abs=1e-8)
        assert b['seating']['position_control']==a['seating']['position_control']


def test_reference_native_custom_bend_and_conflict_parity():
    from bikecraft.native_runtime import execute as native
    from bikecraft.reference_engine import execute as reference
    doc=add_seating(create_project('gravel'))
    tube={'stock_length_mm':1200,'source':'test','stations':[{'s_mm':s,'kind':'round','width_mm':30,'height_mm':30,'wall_mm':1} for s in (0,1200)],
          'bends':[{'fraction':.3,'offset_mm':15,'radius_mm':70},{'fraction':.65,'offset_mm':-10,'radius_mm':80}]}
    doc=edit(doc,changes={'tube_overrides':{'seat_tube':tube}});p=pose(doc)['datums']['extended_saddle_reference']
    request={'contract_version':1,'operation':'assembly.seating','payload':{'document':doc.model_dump(mode='json'),
        'changes':{'position_control':{'mode':'saddle_xy','x_mm':p[0]-8,'z_mm':p[2]+4}}}}
    a=reference(request);b=native(request)
    assert a['ok'] and b['ok'],(a,b)
    for path in (('seating','exposed_length_mm'),('frame','geometry','seat_angle')):
        av=a['result']['document'];bv=b['result']['document']
        for key in path: av=av[key];bv=bv[key]
        assert bv==pytest.approx(av,abs=1e-7)
    request['payload']['document']=a['result']['document'];request['payload']['changes']={'exposed_length_mm':220}
    assert not reference(request)['ok'] and not native(request)['ok']
