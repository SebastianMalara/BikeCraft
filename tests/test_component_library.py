"""Independent portable component domain witnesses across both engines."""
import copy
import pytest
from bikecraft.component_library import library
from bikecraft.models import FrameSpec
from bikecraft.specifications import from_geometry
from bikecraft.reference_engine import execute as reference
from bikecraft.native_runtime import execute as native


def call(engine,operation,payload,ok=True):
    result=engine({'contract_version':1,'operation':operation,'payload':payload})
    assert result['ok']==ok, result
    return result.get('result') if ok else result['errors']


def preset(name): return copy.deepcopy(next(p for p in library()['presets'] if p['family']==name))

def frame(): return from_geometry(FrameSpec()).model_dump(mode='json')


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_saddle_reuse_preserves_installation_and_tracks_evidence(engine):
    source=call(engine,'assembly.seating',{'document':frame(),'changes':{'saddle_width_mm':160,'saddle_tilt_deg':-8,'saddle_fore_aft_mm':30}})['document']
    item=call(engine,'component.extract',{'document':source,'slot':'saddle','id':'portable','name':'Sella','revision':2})['preset']
    item['evidence']['/parameters/saddle_width_mm']={'basis':'measured','reference':'caliper','note':'rear width'}
    target=call(engine,'assembly.seating',{'document':frame(),'changes':{'saddle_tilt_deg':12,'saddle_fore_aft_mm':-20,'exposed_length_mm':250}})['document']
    unchanged=copy.deepcopy(target)
    result=call(engine,'component.apply',{'document':target,'slot':'saddle','preset':item})
    assert target==unchanged and result['changes']
    doc=result['document']; assert doc['frame']==target['frame']
    assert doc['seating']['saddle_width_mm']==160 and doc['seating']['saddle_tilt_deg']==12
    assert doc['seating']['saddle_fore_aft_mm']==-20 and doc['seating']['exposed_length_mm']==250
    assert call(engine,'component.inspect',{'document':doc})['bindings'][0]['status']=='matching'
    copy_item=call(engine,'component.extract',{'document':doc,'slot':'saddle','id':'copy','name':'Copy'})['preset']
    assert copy_item['evidence']['/parameters/saddle_width_mm']['reference']=='caliper'
    changed=call(engine,'assembly.seating',{'document':doc,'changes':{'saddle_width_mm':161}})['document']
    assert changed['component_presets']['saddle']==item
    assert call(engine,'component.inspect',{'document':changed})['bindings'][0]['status']=='modified'
    extracted=call(engine,'component.extract',{'document':changed,'slot':'saddle','id':'changed','name':'Changed'})['preset']
    assert extracted['evidence']['/parameters/saddle_width_mm']['basis']=='assumed'
    assert extracted['evidence']['/parameters/saddle_width_mm']['reference'] is None
    assert call(engine,'document.normalize',{'document':changed})['document']['component_presets']==changed['component_presets']


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_independent_preset_validation_does_not_adapt_mating_parts(engine):
    stem=preset('stem');stem['parameters']['stem_bar_clamp_diameter_mm']=35
    assert call(engine,'component.validate',{'preset':stem})['preset']['parameters']['stem_bar_clamp_diameter_mm']==35
    target=call(engine,'assembly.front_end',{'document':frame()})['document'];old=copy.deepcopy(target)
    call(engine,'component.apply',{'document':target,'slot':'stem','preset':stem},ok=False)
    assert target==old
    fork=preset('fork');fork['parameters'].update(steerer_diameter_mm=35,fork_hub_old_mm=110,fork_axle_diameter_mm=15)
    call(engine,'component.validate',{'preset':fork})
    call(engine,'component.apply',{'document':target,'slot':'fork','preset':fork},ok=False)
    post=preset('seatpost');post['parameters'].update(post_kind='dropper',minimum_insertion_mm=200,dropper_travel_mm=300)
    call(engine,'component.validate',{'preset':post})


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_conflicts_unsupported_and_frame_lock(engine):
    item=preset('fork');item['parameters']['fork_length']+=10
    doc=frame();doc['constraints']['locked_fields']=['fork_length']
    call(engine,'component.apply',{'document':doc,'slot':'fork','preset':item},ok=False)
    broken=copy.deepcopy(item);broken['evidence']['/parameters/fork_length']={'basis':'measured','reference':'','note':''}
    call(engine,'component.validate',{'preset':broken},ok=False)
    duplicate={'library_version':1,'presets':[item,copy.deepcopy(item)]}
    call(engine,'component.validate_library',{'library':duplicate},ok=False)
    good=call(engine,'component.apply',{'document':frame(),'slot':'fork','preset':preset('fork')})['document']
    good['component_presets']['fork']['generator_version']='front_end-9.9.9'
    assert call(engine,'component.inspect',{'document':good})['bindings'][0]['status']=='unsupported_generator'
    call(engine,'component.apply',{'document':frame(),'slot':'fork','preset':good['component_presets']['fork']},ok=False)


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_measured_tire_evidence_does_not_spread_to_hub(engine):
    wheel=preset('wheel');wheel['parameters'].update(tire_basis='measured',measurement_reference='caliper')
    call(engine,'component.validate',{'preset':wheel},ok=False)
    for field in ('tire_bsd_mm','tire_height_mm','tire_width_mm'):
        wheel['evidence']['/parameters/'+field]={'basis':'measured','reference':'caliper','note':''}
    call(engine,'component.validate',{'preset':wheel})
    doc=call(engine,'component.apply',{'document':frame(),'slot':'wheel_front','preset':wheel})['document']
    # Explicitly remove the old binding to test extraction from project evidence.
    doc['component_presets'].pop('wheel_front')
    extracted=call(engine,'component.extract',{'document':doc,'slot':'wheel_front','id':'measured','name':'Measured'})['preset']
    assert extracted['evidence']['/parameters/tire_width_mm']['basis']=='measured'
    assert extracted['evidence']['/parameters/tire_width_mm']['reference']=='caliper'
    assert extracted['evidence']['/parameters/hub_old_mm']['basis']=='assumed'


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_identity_revisions_are_immutable_and_family_stable(engine):
    first=preset('saddle')
    doc=call(engine,'component.apply',{'document':frame(),'slot':'saddle','preset':first})['document']
    call(engine,'component.apply',{'document':doc,'slot':'saddle','preset':first})
    different=copy.deepcopy(first);different['parameters']['saddle_width_mm']+=1
    call(engine,'component.apply',{'document':doc,'slot':'saddle','preset':different},ok=False)
    different['revision']+=1
    updated=call(engine,'component.apply',{'document':doc,'slot':'saddle','preset':different})['document']
    assert updated['component_presets']['saddle']['revision']==2
    other=preset('stem');other['id']=first['id'];other['revision']=2
    call(engine,'component.validate_library',{'library':{'library_version':1,'presets':[first,other]}},ok=False)
    call(engine,'component.apply',{'document':doc,'slot':'stem','preset':other},ok=False)
    malformed=copy.deepcopy(first);malformed['family']=[]
    call(engine,'component.validate',{'preset':malformed},ok=False)


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
@pytest.mark.parametrize('value',[True,'123'])
def test_preset_dimensions_require_json_numbers(engine,value):
    item=preset('saddle');item['parameters']['saddle_width_mm']=value
    call(engine,'component.validate',{'preset':item},ok=False)


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_hub_fit_unknown_is_explicit_and_mismatch_rejected(engine):
    wheel=preset('wheel')
    without_fork=call(engine,'component.apply',{'document':frame(),'slot':'wheel_front','preset':wheel})
    assert 'Front hub fit is not evaluated without a fork.' in without_fork['warnings']
    doc=call(engine,'assembly.front_end',{'document':frame()})['document']
    with_fork=call(engine,'component.apply',{'document':doc,'slot':'wheel_front','preset':wheel})
    assert 'Front hub fit checks OLD only; fork axle diameter is unknown.' in with_fork['warnings']
    mismatch=copy.deepcopy(wheel);mismatch['parameters']['hub_old_mm']=110
    call(engine,'component.apply',{'document':doc,'slot':'wheel_front','preset':mismatch},ok=False)
    rear=copy.deepcopy(wheel);rear['parameters']['hub_old_mm']=142;rear['id']='rear-wheel'
    result=call(engine,'component.apply',{'document':frame(),'slot':'wheel_rear','preset':rear})
    assert 'Rear hub fit checks OLD only; dropout and axle standards are not evaluated.' in result['warnings']


def test_invalid_model_error_codes_match():
    item=preset('saddle');item['parameters']['saddle_width_mm']=-1
    payload={'preset':item}
    assert call(reference,'component.validate',payload,ok=False)[0]['code']=='validation_error'
    assert call(native,'component.validate',payload,ok=False)[0]['code']=='validation_error'


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_chain_pitch_is_part_of_cassette_identity_and_never_silently_adapted(engine):
    cassette=preset('cassette')
    assert cassette['parameters']['chain_pitch_mm']==12.7
    existing=call(engine,'assembly.drivetrain',{'document':frame()})['document']
    custom=copy.deepcopy(cassette);custom['parameters']['chain_pitch_mm']=13
    failure=call(engine,'component.apply',{'document':existing,'slot':'cassette','preset':custom},ok=False)
    assert failure[0]['message']=='Component chain pitch differs from the existing drivetrain.'
    crank=preset('crankset');crank['parameters']['chain_pitch_mm']=13
    assert call(engine,'component.apply',{'document':existing,'slot':'crankset','preset':crank},ok=False)[0]['message']==failure[0]['message']
    promoted=call(engine,'component.apply',{'document':frame(),'slot':'cassette','preset':custom})
    assert promoted['document']['drivetrain']['chain_pitch_mm']==13
    assert 'Added generic drivetrain assumptions.' in promoted['warnings']
    assert 'Chain pitch is shared by chainrings and cassette; chain compatibility is not verified.' in promoted['warnings']
    changed=call(engine,'assembly.drivetrain',{'document':promoted['document'],'changes':{'chain_pitch_mm':12.7}})['document']
    assert call(engine,'component.inspect',{'document':changed})['bindings'][0]['status']=='modified'


def test_negative_extraction_revision_errors_match():
    source=call(reference,'assembly.seating',{'document':frame()})['document']
    payload={'document':source,'slot':'saddle','id':'x','name':'x','revision':-1}
    assert call(reference,'component.extract',payload,ok=False)[0]['code']=='geometry_error'
    assert call(native,'component.extract',payload,ok=False)[0]['code']=='geometry_error'


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_extraction_ignores_binding_from_wrong_family(engine):
    cassette=preset('cassette');crank=preset('crankset')
    crank['evidence']['/parameters/chain_pitch_mm']={'basis':'measured','reference':'unrelated crank','note':''}
    doc=call(engine,'component.apply',{'document':frame(),'slot':'cassette','preset':cassette})['document']
    doc['component_presets']['cassette']=crank
    assert call(engine,'component.inspect',{'document':doc})['bindings'][0]['status']=='unsupported_generator'
    result=call(engine,'component.extract',{'document':doc,'slot':'cassette','id':'copy','name':'copy'})['preset']
    assert result['evidence']['/parameters/chain_pitch_mm']['basis']=='assumed'
    assert result['evidence']['/parameters/chain_pitch_mm']['reference'] is None


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_sprocket_reordering_invalidates_only_changed_item_evidence(engine):
    item=preset('cassette')
    for index in range(3): item['evidence'][f'/parameters/cassette/{index}/thickness_mm']={'basis':'measured','reference':f'cog {index}','note':''}
    doc=call(engine,'component.apply',{'document':frame(),'slot':'cassette','preset':item})['document']
    cogs=copy.deepcopy(doc['drivetrain']['cassette']);cogs[0],cogs[1]=cogs[1],cogs[0]
    doc=call(engine,'assembly.drivetrain',{'document':doc,'changes':{'cassette':cogs}})['document']
    extracted=call(engine,'component.extract',{'document':doc,'slot':'cassette','id':'copy','name':'copy'})['preset']
    for index in (0,1):
        assert extracted['evidence'][f'/parameters/cassette/{index}/thickness_mm']['basis']=='assumed'
    assert extracted['evidence']['/parameters/cassette/2/thickness_mm']['reference']=='cog 2'
    cogs.pop()
    doc=call(engine,'assembly.drivetrain',{'document':doc,'changes':{'cassette':cogs}})['document']
    extracted=call(engine,'component.extract',{'document':doc,'slot':'cassette','id':'copy','name':'copy'})['preset']
    assert extracted['evidence']['/parameters/cassette/2/thickness_mm']['basis']=='assumed'


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_extraction_uses_new_wheel_measurement_reference(engine):
    wheel=preset('wheel');doc=call(engine,'component.apply',{'document':frame(),'slot':'wheel_front','preset':wheel})['document']
    doc=call(engine,'project.geometry',{'document':doc,'wheel_changes':{'front':{'tire_basis':'measured','measurement_reference':'new measurement'}}})['document']
    result=call(engine,'component.extract',{'document':doc,'slot':'wheel_front','id':'copy','name':'copy'})['preset']
    for field in ('tire_bsd_mm','tire_height_mm','tire_width_mm'):
        entry=result['evidence']['/parameters/'+field]
        assert entry['basis']=='measured' and entry['reference']=='new measurement'


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_extract_fork_keeps_referenced_frame_measurement(engine):
    from bikecraft.specifications import FieldEvidence
    source=from_geometry(FrameSpec(),evidence={'fork_length':FieldEvidence(basis='measured',reference='fork drawing',note='axle to crown')}).model_dump(mode='json')
    doc=call(engine,'assembly.front_end',{'document':source})['document']
    item=call(engine,'component.extract',{'document':doc,'slot':'fork','id':'fork','name':'Fork'})['preset']
    assert item['evidence']['/parameters/fork_length']=={'basis':'measured','reference':'fork drawing','note':'axle to crown'}
    assert item['evidence']['/parameters/fork_offset']['basis']=='assumed'


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
@pytest.mark.parametrize('side',['front','rear'])
def test_disc_brake_preset_preserves_installation_and_provenance(engine, side):
    installation={'caliper_angle_deg':39, 'mount_family':'post_mount', 'mount_radius_mm':72,
                  'mount_inset_mm':9, 'rotor_inset_mm':15, 'adapter':True,
                  'rotor_diameter_mm':180, 'rotor_thickness_mm':2, 'track_width_mm':15}
    source=call(engine,'assembly.brakes',{'document':frame(),'changes':{side:installation}})['document']
    original=copy.deepcopy(source); item=preset('disc_brake')
    item['evidence']['/parameters/rotor_diameter_mm']={'basis':'measured','reference':'rotor drawing','note':'measured'}
    result=call(engine,'component.apply',{'document':source,'slot':'brake_'+side,'preset':item})
    assert source == original
    doc=result['document']; brake=doc['brakes'][side]
    assert [brake[k] for k in ('rotor_diameter_mm','rotor_thickness_mm','track_width_mm')] == [160,1.8,14]
    for key in ('caliper_angle_deg','mount_family','mount_radius_mm','mount_inset_mm','rotor_inset_mm','adapter'):
        assert brake[key] == installation[key]
    assert any('compatibility are not verified' in warning for warning in result['warnings'])
    found=call(engine,'component.extract',{'document':doc,'slot':'brake_'+side,'id':'copy','name':'Copy'})['preset']
    assert found['evidence']['/parameters/rotor_diameter_mm']['reference']=='rotor drawing'
    assert call(engine,'component.inspect',{'document':doc})['bindings'][0]['status']=='matching'
    changed=call(engine,'assembly.brakes',{'document':doc,'changes':{side:{'rotor_diameter_mm':180}}})['document']
    assert call(engine,'component.inspect',{'document':changed})['bindings'][0]['status']=='modified'
    changed_preset=call(engine,'component.extract',{'document':changed,'slot':'brake_'+side,'id':'changed','name':'Changed'})['preset']
    assert changed_preset['evidence']['/parameters/rotor_diameter_mm']['basis']=='assumed'
    assert changed_preset['evidence']['/parameters/rotor_diameter_mm']['reference'] is None
    resolved=call(engine,'assembly.solve',{'document':doc})
    rotor=next(p for p in resolved['brakes']['primitives'] if p['id']==side+'_rotor')
    assert rotor['outer_radius_mm']==80 and rotor['thickness_mm']==pytest.approx(1.8)
    assert call(engine,'document.normalize',{'document':doc})['document']['component_presets']['brake_'+side]==item


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_disc_brake_preset_creation_invalid_inputs_and_rim_rejection(engine):
    item=preset('disc_brake'); original=frame()
    added=call(engine,'component.apply',{'document':original,'slot':'brake_front','preset':item})
    assert any('installation assumptions' in warning for warning in added['warnings'])
    doc=added['document']
    assert doc['brakes']['front']['caliper_angle_deg'] is None and doc['brakes']['front']['adapter'] is True
    assert doc['brakes']['rear'] is None
    rear=call(engine,'component.apply',{'document':doc,'slot':'brake_rear','preset':item})['document']
    assert rear['brakes']['front']==doc['brakes']['front'] and rear['brakes']['rear']['caliper_angle_deg'] is None
    invalid=copy.deepcopy(item);invalid['parameters']['rotor_diameter_mm']=50
    call(engine,'component.validate',{'preset':invalid},ok=False)
    rim=call(engine,'assembly.brakes',{'document':original,'changes':{'rear':{'kind':'rim'}}})['document']
    before=copy.deepcopy(rim)
    errors=call(engine,'component.apply',{'document':rim,'slot':'brake_rear','preset':item},ok=False)
    assert 'Remove the existing rim brake' in errors[0]['message'] and rim==before
    call(engine,'component.extract',{'document':rim,'slot':'brake_rear','id':'rim','name':'Rim'},ok=False)


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_frame_pump_preset_preserves_installation_and_evidence(engine):
    installed={'tube':'down_tube','reference':'end','distance_mm':35,'clock_deg':20,
               'offset_mm':8,'tilt_deg':3,'head_at_anchor':False,'head_roll_deg':10,'compression_mm':12}
    target=call(engine,'assembly.pump',{'document':frame(),'changes':installed})['document']
    before=copy.deepcopy(target)
    item=preset('frame_pump')
    item['parameters'].update(extended_length_mm=410,travel_mm=40,barrel_diameter_mm=28)
    item['evidence']['/parameters/extended_length_mm']={'basis':'measured','reference':'caliper','note':'extended'}
    result=call(engine,'component.apply',{'document':target,'slot':'frame_pump','preset':item})
    assert target==before
    doc=result['document']
    assert all(doc['pump'][key]==value for key,value in installed.items())
    assert all(doc['pump'][key]==value for key,value in item['parameters'].items())
    assert doc['frame']==target['frame']
    assert 'Generic pump envelope only; mounting and compatibility are not verified.' in result['warnings']
    assert call(engine,'component.inspect',{'document':doc})['bindings'][0]['status']=='matching'
    extracted=call(engine,'component.extract',{'document':doc,'slot':'frame_pump','id':'copy','name':'Copy'})['preset']
    assert extracted['evidence']['/parameters/extended_length_mm']['reference']=='caliper'
    changed=call(engine,'assembly.pump',{'document':doc,'changes':{'barrel_diameter_mm':29}})['document']
    assert call(engine,'component.inspect',{'document':changed})['bindings'][0]['status']=='modified'
    extracted=call(engine,'component.extract',{'document':changed,'slot':'frame_pump','id':'changed','name':'Changed'})['preset']
    assert extracted['evidence']['/parameters/barrel_diameter_mm']['basis']=='assumed'
    assert call(engine,'document.normalize',{'document':changed})['document']['component_presets']==changed['component_presets']


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_frame_pump_preset_validation_and_atomic_rejection(engine):
    item=preset('frame_pump');doc=frame()
    result=call(engine,'component.apply',{'document':doc,'slot':'frame_pump','preset':item})
    assert result['document']['pump']['extended_length_mm']==390
    assert 'Added generic pump installation assumptions; mounting dimensions require review.' in result['warnings']
    installed=call(engine,'assembly.pump',{'document':doc,'changes':{'compression_mm':25}})['document']
    before=copy.deepcopy(installed);short=copy.deepcopy(item);short['parameters']['travel_mm']=10
    call(engine,'component.validate',{'preset':short})
    call(engine,'component.apply',{'document':installed,'slot':'frame_pump','preset':short},ok=False)
    assert installed==before
    for changes in ({'extended_length_mm':100,'travel_mm':30},{'barrel_diameter_mm':True}, {'travel_mm':81}):
        bad=copy.deepcopy(item);bad['parameters'].update(changes)
        call(engine,'component.validate',{'preset':bad},ok=False)
    missing=copy.deepcopy(item);missing['evidence'].pop('/parameters/travel_mm')
    call(engine,'component.validate',{'preset':missing},ok=False)


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
@pytest.mark.parametrize('slot,side,other',[('fender_front','front','rear'),('fender_rear','rear','front')])
def test_fender_preset_preserves_mount_and_opposite_side(engine,slot,side,other):
    document=call(engine,'assembly.fenders',{'document':frame(),'changes':{
        side:{'start_deg':-15,'sweep_deg':90,'gap_mm':7,'fixed_inner_radius_mm':330,
              'inner_width_mm':50,'stay':{'angle_deg':40,'eyelet_x_mm':7}},
        other:{'start_deg':20,'gap_mm':8}}})['document']
    before=copy.deepcopy(document); item=preset('fender')
    item['evidence']['/parameters/inner_width_mm']={'basis':'measured','reference':'caliper','note':'study'}
    result=call(engine,'component.apply',{'document':document,'slot':slot,'preset':item})
    updated=result['document']; assert document==before
    installed=updated['fenders'][side]; previous=document['fenders'][side]
    for key in ('start_deg','gap_mm','fixed_inner_radius_mm','stay'):
        assert installed[key]==previous[key]
    assert updated['fenders'][other]==document['fenders'][other]
    assert {key:installed[key] for key in item['parameters']}==item['parameters']
    assert 'Generic fender shell only; mounting and compatibility are not verified.' in result['warnings']
    assert call(engine,'component.inspect',{'document':updated})['bindings'][0]['status']=='matching'
    extracted=call(engine,'component.extract',{'document':updated,'slot':slot,'id':'copy','name':'Copy'})['preset']
    assert extracted['evidence']['/parameters/inner_width_mm']['reference']=='caliper'
    changed=call(engine,'assembly.fenders',{'document':updated,'changes':{side:{'inner_width_mm':65}}})['document']
    assert call(engine,'component.inspect',{'document':changed})['bindings'][0]['status']=='modified'
    extracted=call(engine,'component.extract',{'document':changed,'slot':slot,'id':'changed','name':'Changed'})['preset']
    assert extracted['evidence']['/parameters/inner_width_mm']['basis']=='assumed'
    assert call(engine,'document.normalize',{'document':changed})['document']['component_presets']==changed['component_presets']


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_fender_preset_defaults_and_invalid_geometry(engine):
    item=preset('fender');source=frame(); before=copy.deepcopy(source)
    result=call(engine,'component.apply',{'document':source,'slot':'fender_rear','preset':item})
    assert source==before
    assert result['document']['fenders']['rear']['gap_mm']==10
    assert 'Added generic fender installation assumptions; mounting dimensions require review.' in result['warnings']
    for changes in ({'sweep_deg':10},{'inner_width_mm':True},{'lip_depth_mm':46},{'thickness_mm':0}):
        bad=copy.deepcopy(item);bad['parameters'].update(changes)
        call(engine,'component.validate',{'preset':bad},ok=False)
        call(engine,'component.apply',{'document':source,'slot':'fender_front','preset':bad},ok=False)
        assert source==before


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_rack_preset_preserves_installation_and_evidence(engine):
    target=call(engine,'assembly.rack',{'document':frame(),'changes':{
        'deck_length_mm':260,'deck_width_mm':110,'deck_height_mm':400,'deck_offset_mm':-60,
        'deck_pitch_deg':7,'upper_fraction':.4,'upper_outboard_mm':8,'lower_reference':'axle',
        'lower_radius_mm':20,'lower_angle_deg':100,'lower_outboard_mm':6}})['document']
    before=copy.deepcopy(target); item=preset('rear_rack')
    item['evidence']['/parameters/deck_width_mm']={'basis':'measured','reference':'caliper','note':'study'}
    result=call(engine,'component.apply',{'document':target,'slot':'rear_rack','preset':item})
    assert target==before
    doc=result['document']; rack=doc['rack']
    for field in ('deck_height_mm','deck_offset_mm','deck_pitch_deg','upper_fraction','upper_outboard_mm',
                  'lower_reference','lower_radius_mm','lower_angle_deg','lower_outboard_mm'):
        assert rack[field]==target['rack'][field]
    assert {key:rack[key] for key in item['parameters']}==item['parameters']
    assert 'Generic rack envelope only; mounting, load capacity and compatibility are not verified.' in result['warnings']
    assert call(engine,'component.inspect',{'document':doc})['bindings'][0]['status']=='matching'
    extracted=call(engine,'component.extract',{'document':doc,'slot':'rear_rack','id':'copy','name':'Copy'})['preset']
    assert extracted['evidence']['/parameters/deck_width_mm']['reference']=='caliper'
    changed=call(engine,'assembly.rack',{'document':doc,'changes':{'deck_width_mm':130}})['document']
    assert call(engine,'component.inspect',{'document':changed})['bindings'][0]['status']=='modified'
    extracted=call(engine,'component.extract',{'document':changed,'slot':'rear_rack','id':'changed','name':'Changed'})['preset']
    assert extracted['evidence']['/parameters/deck_width_mm']['basis']=='assumed'
    assert call(engine,'document.normalize',{'document':changed})['document']['component_presets']==changed['component_presets']


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_rack_preset_defaults_invalid_and_zero_support_rollback(engine):
    import math
    item=preset('rear_rack'); source=frame(); before=copy.deepcopy(source)
    result=call(engine,'component.apply',{'document':source,'slot':'rear_rack','preset':item})
    assert source==before
    assert 'Added generic rack installation assumptions; mounting dimensions require review.' in result['warnings']
    for changes in ({'deck_length_mm':100},{'deck_width_mm':True},{'deck_thickness_mm':26},{'rod_diameter_mm':4}):
        bad=copy.deepcopy(item); bad['parameters'].update(changes)
        call(engine,'component.validate',{'preset':bad},ok=False)
        call(engine,'component.apply',{'document':source,'slot':'rear_rack','preset':bad},ok=False)
        assert source==before
    # Construct a valid installation with a 125 mm deck. A different valid
    # deck width makes the left upper support endpoints coincide exactly.
    installed=call(engine,'assembly.rack',{'document':source,'changes':{}})['document']
    solved=call(engine,'assembly.solve',{'document':installed})
    axle=solved['wheels']['rear']['center_mm']; upper=solved['rack']['anchors']['left']['upper_mm']
    theta=math.radians(solved['geometry']['ground_pitch_deg']); dx=upper[0]-.33*300-axle[0]
    dz=upper[2]+3-axle[2]
    pose={'deck_pitch_deg':math.degrees(theta),'deck_offset_mm':math.cos(theta)*dx-math.sin(theta)*dz,
          'deck_height_mm':math.sin(theta)*dx+math.cos(theta)*dz}
    installed=call(engine,'assembly.rack',{'document':installed,'changes':pose})['document']
    frozen=copy.deepcopy(installed); bad=copy.deepcopy(item); bad['parameters']['deck_width_mm']=2*upper[1]
    call(engine,'component.validate',{'preset':bad})
    errors=call(engine,'component.apply',{'document':installed,'slot':'rear_rack','preset':bad},ok=False)
    assert any('nonzero length' in error['message'] for error in errors)
    assert installed==frozen


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
@pytest.mark.parametrize('side,family',[('front','central'),('rear','cantilever')])
def test_rim_pad_preset_preserves_brake_installation(engine,side,family):
    other='rear' if side=='front' else 'front'; slot='rim_pad_'+side
    target=call(engine,'assembly.brakes',{'document':frame(),'changes':{
        side:{'kind':'rim','mount_family':family,'angle_deg':75,'mount_radius_mm':300,
              'mount_setback_mm':8,'boss_spacing_mm':84,'pad_drop_mm':6,'pad_gap_mm':2,
              'pad_height_mm':8,'pad_length_mm':50},
        other:{'mount_family':'post_mount'}}})['document']
    before=copy.deepcopy(target);item=preset('rim_brake_pad')
    item['evidence']['/parameters/pad_height_mm']={'basis':'measured','reference':'caliper','note':'study'}
    result=call(engine,'component.apply',{'document':target,'slot':slot,'preset':item})
    assert target==before
    doc=result['document']; brake=doc['brakes'][side]
    for key in ('kind','mount_family','angle_deg','mount_radius_mm','mount_setback_mm',
                'boss_spacing_mm','pad_drop_mm','pad_gap_mm'):
        assert brake[key]==target['brakes'][side][key]
    assert doc['brakes'][other]==target['brakes'][other]
    assert {k:brake[k] for k in item['parameters']}==item['parameters']
    assert 'Generic rim brake pad envelopes only; mounting and compatibility are not verified.' in result['warnings']
    assert call(engine,'component.inspect',{'document':doc})['bindings'][0]['status']=='matching'
    copied=call(engine,'component.extract',{'document':doc,'slot':slot,'id':'copy','name':'Copy'})['preset']
    assert copied['evidence']['/parameters/pad_height_mm']['reference']=='caliper'
    modified=call(engine,'assembly.brakes',{'document':doc,'changes':{side:{'pad_height_mm':9}}})['document']
    assert call(engine,'component.inspect',{'document':modified})['bindings'][0]['status']=='modified'
    copied=call(engine,'component.extract',{'document':modified,'slot':slot,'id':'copy','name':'Copy'})['preset']
    assert copied['evidence']['/parameters/pad_height_mm']['basis']=='assumed'
    assert call(engine,'document.normalize',{'document':modified})['document']['component_presets']==modified['component_presets']


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_rim_pad_defaults_reject_disc_and_invalid_dimensions_atomically(engine):
    item=preset('rim_brake_pad');source=frame();saved=copy.deepcopy(source)
    result=call(engine,'component.apply',{'document':source,'slot':'rim_pad_rear','preset':item})
    assert source==saved and result['document']['brakes']['rear']['kind']=='rim'
    assert 'Added generic rim brake installation assumptions; mounting dimensions require review.' in result['warnings']
    disc=call(engine,'assembly.brakes',{'document':source,'changes':{'front':{}}})['document']
    before=copy.deepcopy(disc)
    errors=call(engine,'component.apply',{'document':disc,'slot':'rim_pad_front','preset':item},ok=False)
    assert any('Remove the existing disc brake' in row['message'] for row in errors)
    assert disc==before
    call(engine,'component.extract',{'document':disc,'slot':'rim_pad_front','id':'x','name':'x'},ok=False)
    for changes in ({'pad_height_mm':2},{'pad_length_mm':71},{'pad_height_mm':True}):
        bad=copy.deepcopy(item);bad['parameters'].update(changes)
        call(engine,'component.validate',{'preset':bad},ok=False)
        call(engine,'component.apply',{'document':source,'slot':'rim_pad_front','preset':bad},ok=False)
        assert source==saved


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_rim_pad_preset_preserves_rear_bridge_hardware(engine):
    from test_rim_brakes import brake_on_rear_bridge
    target=brake_on_rear_bridge(lambda operation,payload:call(engine,operation,payload))
    item=preset('rim_brake_pad')
    result=call(engine,'component.apply',{'document':target,'slot':'rim_pad_rear','preset':item})['document']
    assert result['brakes']['rear']['bridge_mount']==target['brakes']['rear']['bridge_mount']
    before=call(engine,'assembly.solve',{'document':target})['brakes']['sides']['rear']
    after=call(engine,'assembly.solve',{'document':result})['brakes']['sides']['rear']
    assert before['mount_center_mm']==after['mount_center_mm']
    assert before['bridge_mount']==after['bridge_mount']


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
@pytest.mark.parametrize('slot,other',[('pannier_left','pannier_right'),('pannier_right','pannier_left')])
def test_pannier_preset_preserves_position_and_other_cargo(engine,slot,other):
    rack=call(engine,'assembly.rack',{'document':frame(),'changes':{'deck_height_mm':400}})['document']
    target=call(engine,'assembly.cargo',{'document':rack,'changes':{
        slot:{'length_mm':280,'width_mm':120,'height_mm':320,'offset_mm':25,'drop_mm':35,'rail_gap_mm':18},
        other:{'offset_mm':-30},'rack_load':{'height_mm':100}}})['document']
    before=copy.deepcopy(target);item=preset('pannier')
    item['evidence']['/parameters/width_mm']={'basis':'measured','reference':'caliper','note':'study'}
    result=call(engine,'component.apply',{'document':target,'slot':slot,'preset':item})
    assert target==before
    doc=result['document']; pannier=doc['cargo'][slot]
    for key in ('offset_mm','drop_mm','rail_gap_mm'): assert pannier[key]==target['cargo'][slot][key]
    assert doc['cargo'][other]==target['cargo'][other] and doc['cargo']['rack_load']==target['cargo']['rack_load']
    assert doc['rack']==target['rack']
    assert {k:pannier[k] for k in item['parameters']}==item['parameters']
    assert 'Generic pannier envelope only; mounting, load capacity and compatibility are not verified.' in result['warnings']
    assert call(engine,'component.inspect',{'document':doc})['bindings'][0]['status']=='matching'
    extracted=call(engine,'component.extract',{'document':doc,'slot':slot,'id':'copy','name':'Copy'})['preset']
    assert extracted['evidence']['/parameters/width_mm']['reference']=='caliper'
    modified=call(engine,'assembly.cargo',{'document':doc,'changes':{slot:{'width_mm':130}}})['document']
    assert call(engine,'component.inspect',{'document':modified})['bindings'][0]['status']=='modified'
    extracted=call(engine,'component.extract',{'document':modified,'slot':slot,'id':'changed','name':'Changed'})['preset']
    assert extracted['evidence']['/parameters/width_mm']['basis']=='assumed'
    assert call(engine,'document.normalize',{'document':modified})['document']['component_presets']==modified['component_presets']
    solved=call(engine,'assembly.solve',{'document':doc})
    assert any(part['id'].startswith(slot) for part in solved['cargo']['primitives'])


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_pannier_preset_requires_rack_and_rejects_invalid_atomically(engine):
    source=frame();before=copy.deepcopy(source);item=preset('pannier')
    errors=call(engine,'component.apply',{'document':source,'slot':'pannier_left','preset':item},ok=False)
    assert any('requires a configured rear rack' in error['message'] for error in errors)
    assert source==before
    rack=call(engine,'assembly.rack',{'document':source,'changes':{}})['document']
    installed=call(engine,'component.apply',{'document':rack,'slot':'pannier_left','preset':item})
    assert 'Added generic pannier installation assumptions; mounting dimensions require review.' in installed['warnings']
    before=copy.deepcopy(rack)
    for changes in ({'length_mm':79},{'width_mm':True},{'height_mm':451}):
        bad=copy.deepcopy(item);bad['parameters'].update(changes)
        call(engine,'component.validate',{'preset':bad},ok=False)
        call(engine,'component.apply',{'document':rack,'slot':'pannier_right','preset':bad},ok=False)
        assert rack==before


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_rear_derailleur_preset_preserves_pose_gears_and_evidence(engine):
    target=call(engine,'assembly.drivetrain',{'document':frame(),'changes':{
        'chain_pitch_mm':15,'selected_cog':2,'rear_derailleur':{'pitch_gap_mm':12,
        'guide_angle_deg':-15,'cage_angle_deg':48,'cage_length_mm':90,'guide_teeth':12,'tension_teeth':12}}})['document']
    before=copy.deepcopy(target);item=preset('rear_derailleur')
    item['evidence']['/parameters/cage_length_mm']={'basis':'measured','reference':'caliper','note':'study'}
    result=call(engine,'component.apply',{'document':target,'slot':'rear_derailleur','preset':item})
    assert target==before
    doc=result['document']; old=target['drivetrain']; drive=doc['drivetrain']
    for key in ('pitch_gap_mm','guide_angle_deg','cage_angle_deg'):
        assert drive['rear_derailleur'][key]==old['rear_derailleur'][key]
    for key in ('chain_pitch_mm','selected_cog','selected_chainring','cassette','chainrings'):
        assert drive[key]==old[key]
    assert {k:drive['rear_derailleur'][k] for k in item['parameters']}==item['parameters']
    assert 'Generic rear derailleur envelope only; shifting, mounting and compatibility are not verified.' in result['warnings']
    assert call(engine,'component.inspect',{'document':doc})['bindings'][0]['status']=='matching'
    copied=call(engine,'component.extract',{'document':doc,'slot':'rear_derailleur','id':'copy','name':'Copy'})['preset']
    assert copied['evidence']['/parameters/cage_length_mm']['reference']=='caliper'
    modified=call(engine,'assembly.drivetrain',{'document':doc,'changes':{'rear_derailleur':{
        **drive['rear_derailleur'],'cage_length_mm':80}}})['document']
    assert call(engine,'component.inspect',{'document':modified})['bindings'][0]['status']=='modified'
    copied=call(engine,'component.extract',{'document':modified,'slot':'rear_derailleur','id':'changed','name':'Changed'})['preset']
    assert copied['evidence']['/parameters/cage_length_mm']['basis']=='assumed'
    assert call(engine,'document.normalize',{'document':modified})['document']['component_presets']==modified['component_presets']
    solved=call(engine,'assembly.solve',{'document':doc})
    assert {'derailleur_cage','derailleur_guide','derailleur_tension'} <= {p['id'] for p in solved['drivetrain']['primitives']}


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_rear_derailleur_preset_rejects_touching_pulleys_at_installed_pitch(engine):
    import math
    source=frame();saved=copy.deepcopy(source);item=preset('rear_derailleur')
    installed=call(engine,'component.apply',{'document':source,'slot':'rear_derailleur','preset':item})
    assert source==saved
    assert 'Added generic rear derailleur pose assumptions; mounting dimensions require review.' in installed['warnings']
    target=call(engine,'assembly.drivetrain',{'document':source,'changes':{'chain_pitch_mm':15,
        'rear_derailleur':{'pitch_gap_mm':12,'guide_angle_deg':-15,'cage_angle_deg':48}}})['document']
    before=copy.deepcopy(target);bad=copy.deepcopy(item)
    # Both 11-tooth pitch radii are p/(2 sin(pi/11)); equality is contact.
    bad['parameters']['cage_length_mm']=15/math.sin(math.pi/11)
    call(engine,'component.validate',{'preset':bad})
    errors=call(engine,'component.apply',{'document':target,'slot':'rear_derailleur','preset':bad},ok=False)
    assert any('pulley pitch circles overlap or touch' in row['message'] for row in errors)
    assert target==before
    good=copy.deepcopy(bad);good['parameters']['cage_length_mm']+=.01
    call(engine,'component.apply',{'document':target,'slot':'rear_derailleur','preset':good})
    for changes in ({'cage_length_mm':24},{'guide_teeth':11.5},{'tension_teeth':True}):
        invalid=copy.deepcopy(item);invalid['parameters'].update(changes)
        call(engine,'component.validate',{'preset':invalid},ok=False)


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_front_derailleur_preset_preserves_mount_pose_gear_and_evidence(engine):
    target=call(engine,'assembly.drivetrain',{'document':frame(),'changes':{
        'selected_chainring':1,'front_derailleur':{'mount_family':'direct','mount_height_mm':110,
        'direct_spacing_mm':26,'swing':'lateral','pitch_gap_mm':6,'cage_angle_deg':12,
        'cage_yaw_deg':5,'show_cage':True,'cage_length_mm':75,'cage_width_mm':15}}})['document']
    before=copy.deepcopy(target); item=preset('front_derailleur')
    item['evidence']['/parameters/cage_width_mm']={'basis':'measured','reference':'caliper','note':'study'}
    result=call(engine,'component.apply',{'document':target,'slot':'front_derailleur','preset':item})
    assert target==before
    doc=result['document'];old=target['drivetrain'];drive=doc['drivetrain'];front=drive['front_derailleur']
    for key in ('mount_family','mount_height_mm','direct_spacing_mm','swing','pitch_gap_mm',
                'cage_angle_deg','cage_yaw_deg','show_cage'):
        assert front[key]==old['front_derailleur'][key]
    for key in ('chain_pitch_mm','selected_cog','selected_chainring','cassette','chainrings'):
        assert drive[key]==old[key]
    assert {k:front[k] for k in item['parameters']}==item['parameters']
    assert 'Generic front derailleur cage envelope only; shifting, mounting and compatibility are not verified.' in result['warnings']
    assert call(engine,'component.inspect',{'document':doc})['bindings'][0]['status']=='matching'
    copied=call(engine,'component.extract',{'document':doc,'slot':'front_derailleur','id':'copy','name':'Copy'})['preset']
    assert copied['evidence']['/parameters/cage_width_mm']['reference']=='caliper'
    modified=call(engine,'assembly.drivetrain',{'document':doc,'changes':{'front_derailleur':{
        **front,'cage_width_mm':14}}})['document']
    assert call(engine,'component.inspect',{'document':modified})['bindings'][0]['status']=='modified'
    copied=call(engine,'component.extract',{'document':modified,'slot':'front_derailleur','id':'changed','name':'Changed'})['preset']
    assert copied['evidence']['/parameters/cage_width_mm']['basis']=='assumed'
    assert call(engine,'document.normalize',{'document':modified})['document']['component_presets']==modified['component_presets']
    solved=call(engine,'assembly.solve',{'document':doc})
    assert {'front_derailleur_inner','front_derailleur_outer','front_derailleur_bridge'} <= {p['id'] for p in solved['drivetrain']['primitives']}


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_front_derailleur_defaults_hidden_single_ring_and_atomic_invalid(engine):
    source=frame();saved=copy.deepcopy(source);item=preset('front_derailleur')
    result=call(engine,'component.apply',{'document':source,'slot':'front_derailleur','preset':item})
    assert source==saved
    assert 'Added generic front derailleur pose assumptions; mounting dimensions require review.' in result['warnings']
    doc=result['document'];front=doc['drivetrain']['front_derailleur']
    hidden=call(engine,'assembly.drivetrain',{'document':doc,'changes':{'front_derailleur':{**front,'show_cage':False}}})['document']
    result=call(engine,'component.apply',{'document':hidden,'slot':'front_derailleur','preset':item})
    assert result['document']['drivetrain']['front_derailleur']['show_cage'] is False
    assert 'The front derailleur cage remains hidden in this project.' in result['warnings']
    single=call(engine,'assembly.drivetrain',{'document':doc,'changes':{'chainrings':doc['drivetrain']['chainrings'][:1],
        'selected_chainring':0}})['document']
    result=call(engine,'component.apply',{'document':single,'slot':'front_derailleur','preset':item})
    assert 'The front derailleur cage requires multiple chainrings to appear.' in result['warnings']
    assert call(engine,'assembly.solve',{'document':result['document']})['drivetrain']['front_derailleur']['cage_status']=='requires_multiple_chainrings'
    for changes in ({'cage_length_mm':24},{'cage_width_mm':36},{'cage_width_mm':True}):
        bad=copy.deepcopy(item);bad['parameters'].update(changes)
        call(engine,'component.validate',{'preset':bad},ok=False)
        call(engine,'component.apply',{'document':source,'slot':'front_derailleur','preset':bad},ok=False)
        assert source==saved


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_suspension_fork_preserves_compression_and_replaces_binding(engine):
    source=call(engine,'assembly.front_end',{'document':frame(), 'changes':{
        'suspension':{'travel_mm':120,'compression_mm':35}, 'spacer_stack_mm':18}})['document']
    old=preset('fork')
    source=call(engine,'component.apply',{'document':source,'slot':'fork','preset':old})['document']
    item=preset('suspension_fork')
    original=copy.deepcopy(source)
    result=call(engine,'component.apply',{'document':source,'slot':'suspension_fork','preset':item})
    assert source==original
    assert 'The existing fork preset binding will be replaced.' in result['warnings']
    doc=result['document']
    assert doc['frame']['geometry']['fork_length']==520
    assert doc['front_end']['suspension']=={'travel_mm':100,'compression_mm':35}
    assert doc['front_end']['spacer_stack_mm']==18
    resolved=call(engine,'assembly.solve',{'document':doc})
    assert resolved['front_end']['suspension']['travel_mm']==100
    assert resolved['front_end']['suspension']['compression_mm']==35
    assert resolved['front_end']['suspension']['extended_crown_to_axle_mm'] > resolved['front_end']['suspension']['crown_to_axle_mm']
    assert any(part['id']=='fork_stanchion_left' for part in resolved['front_end']['primitives'])
    assert 'fork' not in doc['component_presets'] and doc['component_presets']['suspension_fork']==item
    assert call(engine,'component.inspect',{'document':doc})['bindings'][0]['status']=='matching'
    extracted=call(engine,'component.extract',{'document':doc,'slot':'suspension_fork','id':'copy','name':'Copy'})['preset']
    assert extracted['parameters']==item['parameters'] and extracted['evidence']==item['evidence']
    changed=call(engine,'assembly.front_end',{'document':doc,'changes':{
        'suspension':{'travel_mm':110,'compression_mm':35}}})['document']
    assert call(engine,'component.inspect',{'document':changed})['bindings'][0]['status']=='modified'
    extracted=call(engine,'component.extract',{'document':changed,'slot':'suspension_fork','id':'changed','name':'Changed'})['preset']
    assert extracted['parameters']['suspension_travel_mm']==110
    assert extracted['evidence']['/parameters/suspension_travel_mm']['basis']=='assumed'
    returned=call(engine,'component.apply',{'document':doc,'slot':'fork','preset':old})
    assert 'The existing fork preset binding will be replaced.' in returned['warnings']
    reverted=returned['document']
    assert reverted['front_end']['suspension']=={'travel_mm':100,'compression_mm':35}
    assert 'suspension_fork' not in reverted['component_presets'] and 'fork' in reverted['component_presets']
    incompatible=call(engine,'assembly.front_end',{'document':frame(), 'changes':{
        'suspension':{'travel_mm':140,'compression_mm':110}}})['document']
    before=copy.deepcopy(incompatible)
    call(engine,'component.apply',{'document':incompatible,'slot':'suspension_fork','preset':item},ok=False)
    assert incompatible==before
    locked=copy.deepcopy(source)
    locked['frame']['constraints']['locked_fields']=['fork_length']
    before=copy.deepcopy(locked)
    call(engine,'component.apply',{'document':locked,'slot':'suspension_fork','preset':item},ok=False)
    assert locked==before
    rigid=call(engine,'assembly.front_end',{'document':frame()})['document']
    call(engine,'component.extract',{'document':rigid,'slot':'suspension_fork','id':'bad','name':'Bad'},ok=False)
    promoted=call(engine,'component.apply',{'document':frame(),'slot':'suspension_fork','preset':item})['document']
    assert promoted['front_end']['suspension']=={'travel_mm':100,'compression_mm':0}


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_frame_bag_preset_preserves_shape_and_rejects_missing_host(engine):
    import json
    from pathlib import Path
    item=preset('frame_bag')
    for changes in ({'area_percent':75,'offset_x_mm':10,'offset_z_mm':-4},
                    {'outline_mm':[[75,145],[145,275],[-10,280]],'offset_x_mm':9}):
        doc=call(engine,'assembly.cargo',{'document':frame(),'changes':{'frame_bag':changes}})['document']
        before=copy.deepcopy(doc)
        result=call(engine,'component.apply',{'document':doc,'slot':'frame_bag','preset':item})
        assert doc==before
        bag=result['document']['cargo']['frame_bag']
        assert bag['width_mm']==64 and bag['gap_mm']==12
        for key in ('outline_mm','area_percent','offset_x_mm','offset_z_mm'):
            assert bag.get(key)==before['cargo']['frame_bag'].get(key)
        extracted=call(engine,'component.extract',{'document':result['document'],'slot':'frame_bag','id':'copy','name':'Copy'})['preset']
        assert extracted['parameters']==item['parameters'] and extracted['evidence']==item['evidence']
    open_frame=json.loads((Path(__file__).resolve().parents[1]/'examples/no-downtube-study.json').read_text())
    before=copy.deepcopy(open_frame)
    errors=call(engine,'component.apply',{'document':open_frame,'slot':'frame_bag','preset':item},ok=False)
    assert 'custom frame bag outline' in errors[0]['message'] and open_frame==before
    custom=call(engine,'assembly.cargo',{'document':open_frame,'changes':{'frame_bag':{'outline_mm':[[75,145],[145,275],[-10,280]]}}})['document']
    installed=call(engine,'component.apply',{'document':custom,'slot':'frame_bag','preset':item})['document']
    assert installed['cargo']['frame_bag']['outline_mm']==custom['cargo']['frame_bag']['outline_mm']


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_rear_dropout_preset_preserves_context_and_rejects_incompatible(engine):
    item=preset('rear_dropout'); original=frame(); before=copy.deepcopy(original)
    error=call(engine,'component.apply',{'document':original,'slot':'rear_dropout','preset':item},ok=False)
    assert 'Configure the rear triangle' in error[0]['message'] and original==before
    configured=call(engine,'project.rear_triangle',{'document':frame()})['document']
    triangle=copy.deepcopy(configured['geometry']['rear_triangle'])
    triangle['dropouts'].update({'mode':'slider','slider_min_mm':-3,'slider_max_mm':3,'slider_position_mm':0,
                                'plate_length_mm':50,'plate_height_mm':34})
    configured=call(engine,'project.rear_triangle',{'document':configured,'configuration':triangle})['document']
    before=copy.deepcopy(configured)
    result=call(engine,'component.apply',{'document':configured,'slot':'rear_dropout','preset':item})
    assert configured==before
    assert 'Generic paired dropout plate envelopes only; axle interface, mounting and compatibility are not verified.' in result['warnings']
    output=result['document']['frame']['geometry']['rear_triangle']
    assert output['dropouts']=={**before['geometry']['rear_triangle']['dropouts'],**item['parameters']}
    assert {k:v for k,v in output.items() if k!='dropouts'}=={k:v for k,v in before['geometry']['rear_triangle'].items() if k!='dropouts'}
    extracted=call(engine,'component.extract',{'document':result['document'],'slot':'rear_dropout','id':'copy','name':'Copy'})['preset']
    assert extracted['parameters']==item['parameters'] and extracted['evidence']==item['evidence']
    bad=copy.deepcopy(item);bad['parameters']['plate_height_mm']=10
    assert call(engine,'component.validate',{'preset':bad},ok=False)
    too_narrow=copy.deepcopy(item);too_narrow['parameters']['plate_length_mm']=20
    # Standalone preset is valid with the default axle, but not with a wide slider.
    wide=copy.deepcopy(triangle);wide['dropouts'].update({'slider_min_mm':-8,'slider_max_mm':8,'plate_length_mm':55})
    wide_doc=call(engine,'project.rear_triangle',{'document':frame(),'configuration':wide})['document']
    old=copy.deepcopy(wide_doc)
    assert call(engine,'component.apply',{'document':wide_doc,'slot':'rear_dropout','preset':too_narrow},ok=False)
    assert wide_doc==old
    locked=copy.deepcopy(configured);locked['constraints']['frame_locked']=True
    original_locked=copy.deepcopy(locked)
    assert call(engine,'component.apply',{'document':locked,'slot':'rear_dropout','preset':item},ok=False)
    assert locked==original_locked


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
@pytest.mark.parametrize('slot,station',[('chain_bridge',100),('seat_bridge',350)])
def test_stay_bridge_preset_preserves_installation_and_rejects_errors(engine,slot,station):
    item=preset('stay_bridge');empty=frame();before=copy.deepcopy(empty)
    err=call(engine,'component.apply',{'document':empty,'slot':slot,'preset':item},ok=False)
    assert 'Configure the selected stay bridge' in err[0]['message'] and empty==before
    frame_with_triangle=call(engine,'project.rear_triangle',{'document':empty})['document']
    triangle=copy.deepcopy(frame_with_triangle['geometry']['rear_triangle'])
    triangle['bridges']={slot:{'from_dropout_mm':station,'diameter_mm':14,'normal_diameter_mm':18,
                               'wall_mm':1.2,'drive_offset_mm':3,'rise_mm':10}}
    if slot=='seat_bridge':
        triangle['bridges'][slot].update({'brake_hole_diameter_mm':3,
            'brake_nut_recess':{'diameter_mm':4.5,'depth_mm':.8,'side':'negative'}})
    doc=call(engine,'project.rear_triangle',{'document':frame_with_triangle,'configuration':triangle})['document']
    before=copy.deepcopy(doc)
    result=call(engine,'component.apply',{'document':doc,'slot':slot,'preset':item})
    assert doc==before
    old=before['geometry']['rear_triangle'];new=result['document']['frame']['geometry']['rear_triangle']
    assert new['bridges'][slot]=={**old['bridges'][slot],**item['parameters']}
    assert {k:v for k,v in new.items() if k!='bridges'}=={k:v for k,v in old.items() if k!='bridges'}
    assert 'Generic stay bridge section only; mounting, manufacturing and compatibility are not verified.' in result['warnings']
    copy_preset=call(engine,'component.extract',{'document':result['document'],'slot':slot,'id':'copy','name':'Copy'})['preset']
    assert copy_preset['parameters']==item['parameters'] and copy_preset['evidence']==item['evidence']
    bad=copy.deepcopy(item);bad['parameters']['wall_mm']=9
    assert call(engine,'component.validate',{'preset':bad},ok=False)
    narrow=copy.deepcopy(triangle);narrow['bridges'][slot].pop('brake_hole_diameter_mm',None);narrow['bridges'][slot].pop('brake_nut_recess',None);narrow['bridges'][slot]['normal_diameter_mm']=6
    narrow_doc=call(engine,'project.rear_triangle',{'document':frame_with_triangle,'configuration':narrow})['document']
    incompatible=copy.deepcopy(item);incompatible['parameters']['wall_mm']=3
    assert call(engine,'component.validate',{'preset':incompatible})
    original_narrow=copy.deepcopy(narrow_doc)
    assert call(engine,'component.apply',{'document':narrow_doc,'slot':slot,'preset':incompatible},ok=False)
    assert narrow_doc==original_narrow
    locked=copy.deepcopy(doc);locked['constraints']['frame_locked']=True;snapshot=copy.deepcopy(locked)
    assert call(engine,'component.apply',{'document':locked,'slot':slot,'preset':item},ok=False) and locked==snapshot


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
@pytest.mark.parametrize('slot',['seat_sleeve','seat_sleeve_lower'])
def test_seat_sleeve_preset_preserves_mount_and_rejects_invalid(engine,slot):
    item=preset('seat_sleeve');empty=frame();before=copy.deepcopy(empty)
    errors=call(engine,'component.apply',{'document':empty,'slot':slot,'preset':item},ok=False)
    assert 'Configure the selected seat sleeve' in errors[0]['message'] and empty==before
    target=call(engine,'project.geometry',{'document':empty,'changes':{slot:{
        'length_mm':60,'wall_mm':1.5,'setback_mm':8,'radial_gap_mm':.2}}})['document']
    before=copy.deepcopy(target)
    result=call(engine,'component.apply',{'document':target,'slot':slot,'preset':item})
    assert target==before
    sleeve=result['document']['frame']['geometry'][slot]
    assert sleeve=={'length_mm':50,'wall_mm':1,'setback_mm':8,'radial_gap_mm':.2}
    assert 'Generic seat sleeve only; assembly, manufacturing and compatibility are not verified.' in result['warnings']
    copied=call(engine,'component.extract',{'document':result['document'],'slot':slot,'id':'copy','name':'Copy'})['preset']
    assert copied['parameters']==item['parameters'] and copied['evidence']==item['evidence']
    locked=copy.deepcopy(target);locked['constraints']['frame_locked']=True;snapshot=copy.deepcopy(locked)
    assert call(engine,'component.apply',{'document':locked,'slot':slot,'preset':item},ok=False) and locked==snapshot
    too_long=copy.deepcopy(item);too_long['parameters']['length_mm']=300
    assert call(engine,'component.validate',{'preset':too_long})
    short_target=call(engine,'project.geometry',{'document':empty,'changes':{
        'seat_bend_offset':15,slot:{'length_mm':50,'wall_mm':1,'setback_mm':200 if slot=='seat_sleeve' else 8,'radial_gap_mm':.2}}})['document']
    snapshot=copy.deepcopy(short_target)
    assert call(engine,'component.apply',{'document':short_target,'slot':slot,'preset':too_long},ok=False)
    assert short_target==snapshot
    if slot=='seat_sleeve':
        pair=call(engine,'project.geometry',{'document':empty,'changes':{'seat_length':440,'seat_bend_offset':0,
            'seat_sleeve':{'length_mm':60,'wall_mm':1},'seat_sleeve_lower':{'length_mm':200,'wall_mm':1}}})['document']
        before_pair=copy.deepcopy(pair)
        assert call(engine,'component.apply',{'document':pair,'slot':slot,'preset':too_long},ok=False)
        assert pair==before_pair

@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_bottle_preset_targets_one_mount_and_tracks_removal(engine):
    mounts=[{'id':'bottle-a','tube':'down_tube','bottle_offset_mm':-10,'bottle_diameter_mm':80},
            {'id':'bottle-b','tube':'seat_tube','distance_mm':100,'bottle_diameter_mm':65}]
    doc=call(engine,'assembly.accessories',{'document':frame(),'mounts':mounts})['document']
    before=copy.deepcopy(doc); item=preset('bottle'); slot='accessory_mount:bottle-a'
    applied=call(engine,'component.apply',{'document':doc,'slot':slot,'preset':item})['document']
    assert doc==before and applied['accessories'][0]['bottle_diameter_mm']==74
    assert applied['accessories'][0]['bottle_offset_mm']==-10
    assert applied['accessories'][1]==before['accessories'][1]
    assert call(engine,'component.inspect',{'document':applied})['bindings'][0]['status']=='matching'
    extracted=call(engine,'component.extract',{'document':applied,'slot':slot,'id':'copy','name':'Copy'})['preset']
    assert extracted['evidence']==item['evidence']
    reopened=call(engine,'document.normalize',{'document':applied})['document']
    assert reopened['component_presets'][slot]==item
    non_bottle=copy.deepcopy(applied); non_bottle['accessories'][0]['equipment']='cage'
    call(engine,'component.apply',{'document':non_bottle,'slot':slot,'preset':item},ok=False)
    for bad in ('accessory_mount:bottle', 'accessory_mount:Bottle-a','accessory_mount:bottle-a/other'):
        call(engine,'component.apply',{'document':applied,'slot':bad,'preset':item},ok=False)
    orphan=copy.deepcopy(applied); orphan['accessories']=orphan['accessories'][1:]
    assert call(engine,'component.inspect',{'document':orphan})['bindings'][0]['status']=='missing_target'
    removed=call(engine,'assembly.accessories',{'document':applied,'mounts':[mounts[1]]})['document']
    assert slot not in removed.get('component_presets',{})
    call(engine,'component.apply',{'document':removed,'slot':slot,'preset':item},ok=False)

@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_cable_guide_preset_preserves_routes_and_recovers_atomically(engine):
    guides=[{'id':'main','tube':'down_tube','distance_mm':130,'clock_deg':45,'channels':2,'stand_off_mm':2,'length_mm':18,'width_mm':8},
            {'id':'other','tube':'seat_tube','distance_mm':110,'kind':'stop'}]
    route={'id':'brake','diameter_mm':4,'waypoints':[[0,-100,0],{'guide':'main','channel':2},[400,-100,400]]}
    doc=call(engine,'assembly.cables',{'document':frame(),'changes':{'guides':guides,'routes':[route]}})['document']
    before=copy.deepcopy(doc);item=preset('cable_guide');slot='cable_guide:main'
    result=call(engine,'component.apply',{'document':doc,'slot':slot,'preset':item})['document']
    assert doc==before and result['cables']['guides'][0]['length_mm']==12
    assert result['cables']['guides'][0]['width_mm']==5 and result['cables']['guides'][0]['channels']==2
    assert result['cables']['guides'][0]['clock_deg']==45 and result['cables']['guides'][0]['stand_off_mm']==2
    assert result['cables']['guides'][1]==before['cables']['guides'][1] and result['cables']['routes']==before['cables']['routes']
    assert call(engine,'component.inspect',{'document':result})['bindings'][0]['status']=='matching'
    extracted=call(engine,'component.extract',{'document':result,'slot':slot,'id':'copy','name':'Copy'})['preset']
    assert extracted['parameters']==item['parameters'] and extracted['evidence']==item['evidence']
    reopened=call(engine,'document.normalize',{'document':result})['document']
    assert reopened['component_presets'][slot]==item
    incompatible=copy.deepcopy(item);incompatible['revision']+=1;incompatible['parameters']['width_mm']=2
    call(engine,'component.apply',{'document':result,'slot':slot,'preset':incompatible},ok=False)
    assert result['cables']['guides'][0]['width_mm']==5
    for bad in ('cable_guide:missing','cable_guide:Main','cable_guide:main/evil','cable_guide:other'):
        call(engine,'component.apply',{'document':result,'slot':bad,'preset':item},ok=False)
    orphan=copy.deepcopy(result);orphan['cables']['guides']=orphan['cables']['guides'][1:];orphan['cables']['routes']=[]
    assert call(engine,'component.inspect',{'document':orphan})['bindings'][0]['status']=='missing_target'
    call(engine,'assembly.cables',{'document':result,'changes':{'guides':[guides[1]]}},ok=False)
    assert result['component_presets'][slot]==item
    removed=call(engine,'assembly.cables',{'document':result,'changes':{'guides':[guides[1]],'routes':[]}})['document']
    assert slot not in removed.get('component_presets',{})
    call(engine,'component.apply',{'document':removed,'slot':slot,'preset':item},ok=False)


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
@pytest.mark.parametrize('side',['front','rear'])
def test_rim_preset_preserves_tire_hub_and_overlapping_evidence(engine,side):
    wheel=preset('wheel')
    if side=='rear': wheel['parameters']['hub_old_mm']=142
    wheel['evidence']['/parameters/rim_depth_mm']={'basis':'measured','reference':'Rim sample','note':'Observed'}
    source=call(engine,'component.apply',{'document':frame(),'slot':'wheel_'+side,'preset':wheel})['document']
    original=copy.deepcopy(source)
    rim=call(engine,'component.extract',{'document':source,'slot':'rim_'+side,'id':'sample-rim','name':'Sample rim'})['preset']
    assert rim['evidence']['/parameters/rim_depth_mm']['reference']=='Rim sample'
    rim['parameters']['rim_depth_mm']+=2
    result=call(engine,'component.apply',{'document':source,'slot':'rim_'+side,'preset':rim})
    mounted=result['document']
    assert source==original
    for key,value in source['wheels'][side].items():
        if key not in rim['parameters']: assert mounted['wheels'][side][key]==value
    assert 'wheel_'+side not in mounted['component_presets']
    assert mounted['component_presets']['rim_'+side] == rim
    tire=preset('tire')
    tire['evidence']['/parameters/tire_width_mm']={'basis':'measured','reference':'Tire sample','note':'Observed'}
    combined=call(engine,'component.apply',{'document':mounted,'slot':'tire_'+side,'preset':tire})['document']
    assert {'rim_'+side,'tire_'+side} <= combined['component_presets'].keys()
    copied=call(engine,'component.extract',{'document':combined,'slot':'wheel_'+side,'id':'copy','name':'Wheel copy'})['preset']
    assert copied['evidence']['/parameters/rim_depth_mm']['reference']=='Rim sample'
    assert copied['evidence']['/parameters/tire_width_mm']['reference']=='Tire sample'
    rebound=call(engine,'component.apply',{'document':combined,'slot':'wheel_'+side,'preset':copied})['document']
    assert 'tire_'+side not in rebound['component_presets'] and 'rim_'+side not in rebound['component_presets']
    for key,value in [('rim_bsd_mm',584),('rim_internal_width_mm',100),('rim_depth_mm',400)]:
        invalid=copy.deepcopy(rim);invalid['parameters'][key]=value
        call(engine,'component.apply',{'document':mounted,'slot':'rim_'+side,'preset':invalid},ok=False)
        assert mounted['component_presets']['rim_'+side]==rim


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
@pytest.mark.parametrize('side',['front','rear'])
def test_hub_reuse_preserves_tire_rim_and_bindings(engine,side):
    wheel=preset('wheel')
    if side=='rear': wheel['parameters']['hub_old_mm']=142
    wheel['evidence']['/parameters/hub_diameter_mm']={'basis':'measured','reference':'Hub sample','note':'Measured'}
    source=call(engine,'component.apply',{'document':frame(),'slot':'wheel_'+side,'preset':wheel})['document']
    before=copy.deepcopy(source)
    item=call(engine,'component.extract',{'document':source,'slot':'hub_'+side,'id':'my-hub','name':'Hub'})['preset']
    assert item['evidence']['/parameters/hub_diameter_mm']['reference']=='Hub sample'
    item['parameters']['hub_diameter_mm']=28
    mounted=call(engine,'component.apply',{'document':source,'slot':'hub_'+side,'preset':item})['document']
    assert before==source and 'wheel_'+side not in mounted['component_presets']
    for key,value in source['wheels'][side].items():
        if key not in item['parameters']: assert mounted['wheels'][side][key]==value
    rim=preset('rim'); tire=preset('tire')
    rim['evidence']['/parameters/rim_depth_mm']={'basis':'measured','reference':'Rim sample','note':''}
    tire['evidence']['/parameters/tire_width_mm']={'basis':'measured','reference':'Tire sample','note':''}
    mounted=call(engine,'component.apply',{'document':mounted,'slot':'rim_'+side,'preset':rim})['document']
    mounted=call(engine,'component.apply',{'document':mounted,'slot':'tire_'+side,'preset':tire})['document']
    assert {'rim_'+side,'tire_'+side,'hub_'+side} <= mounted['component_presets'].keys()
    bindings=call(engine,'component.inspect',{'document':mounted})['bindings']
    assert all(row['status']=='matching' for row in bindings if row['slot'] in {'rim_'+side,'tire_'+side,'hub_'+side})
    copied=call(engine,'component.extract',{'document':mounted,'slot':'wheel_'+side,'id':'copy-wheel','name':'Wheel copy'})['preset']
    assert copied['evidence']['/parameters/hub_diameter_mm']['reference']=='Hub sample'
    assert copied['evidence']['/parameters/rim_depth_mm']['reference']=='Rim sample'
    assert copied['evidence']['/parameters/tire_width_mm']['reference']=='Tire sample'
    rebound=call(engine,'component.apply',{'document':mounted,'slot':'wheel_'+side,'preset':copied})['document']
    assert all(x+'_'+side not in rebound['component_presets'] for x in ('hub','rim','tire'))
    invalid=copy.deepcopy(item);invalid['parameters']['hub_old_mm']+=20
    snapshot=copy.deepcopy(mounted)
    call(engine,'component.apply',{'document':mounted,'slot':'hub_'+side,'preset':invalid},ok=False)
    assert mounted==snapshot


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_hub_axle_rejects_declared_fork_or_dropout_mismatch(engine):
    front=call(engine,'assembly.front_end',{'document':frame(),'changes':{'fork_axle_diameter_mm':10}})['document']
    h=preset('hub'); h['parameters']['axle_diameter_mm']=12
    call(engine,'component.apply',{'document':front,'slot':'hub_front','preset':h},ok=False)
    rear=call(engine,'project.rear_triangle',{'document':frame()})['document']
    hole=rear['geometry']['rear_triangle']['dropouts']['axle_diameter_mm']
    h['parameters'].update(hub_old_mm=rear['geometry']['rear_old'],hub_diameter_mm=50,axle_diameter_mm=hole+1)
    before=copy.deepcopy(rear)
    call(engine,'component.apply',{'document':rear,'slot':'hub_rear','preset':h},ok=False)
    assert before==rear


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_cable_port_preset_preserves_pose_and_routes_atomically(engine):
    guides=[{'id':'main','tube':'down_tube','kind':'port','distance_mm':130,'clock_deg':45,'length_mm':18,'width_mm':8},
            {'id':'other','tube':'seat_tube','distance_mm':110,'kind':'stop'}]
    route={'id':'brake','diameter_mm':4,'waypoints':[[0,-100,0],{'guide':'main','channel':1},[400,-100,400]]}
    doc=call(engine,'assembly.cables',{'document':frame(),'changes':{'guides':guides,'routes':[route]}})['document']
    before=copy.deepcopy(doc); item=preset('cable_port'); slot='cable_port:main'
    result=call(engine,'component.apply',{'document':doc,'slot':slot,'preset':item})['document']
    assert doc==before and result['cables']['guides'][0]['length_mm']==12
    assert result['cables']['guides'][0]['width_mm']==5 and result['cables']['guides'][0]['kind']=='port'
    assert result['cables']['guides'][0]['channels']==1 and result['cables']['guides'][0]['clock_deg']==45
    assert result['cables']['guides'][1]==before['cables']['guides'][1] and result['cables']['routes']==before['cables']['routes']
    assert call(engine,'component.inspect',{'document':result})['bindings'][0]['status']=='matching'
    copied=call(engine,'component.extract',{'document':result,'slot':slot,'id':'copy','name':'Copy'})['preset']
    assert copied['parameters']==item['parameters'] and copied['evidence']==item['evidence']
    reopened=call(engine,'document.normalize',{'document':result})['document']
    assert reopened['component_presets'][slot]==item
    for dimensions in ({'width_mm':2}, {'length_mm':3,'width_mm':5}):
        bad=copy.deepcopy(item);bad['revision']+=1;bad['parameters'].update(dimensions)
        call(engine,'component.apply',{'document':result,'slot':slot,'preset':bad},ok=False)
        assert result['cables']['guides'][0]['width_mm']==5
    for bad_slot in ('cable_port:missing','cable_port:Main','cable_port:main/evil','cable_port:other'):
        call(engine,'component.apply',{'document':result,'slot':bad_slot,'preset':item},ok=False)
    orphan=copy.deepcopy(result);orphan['cables']['guides']=orphan['cables']['guides'][1:];orphan['cables']['routes']=[]
    assert call(engine,'component.inspect',{'document':orphan})['bindings'][0]['status']=='missing_target'
    changed_type=copy.deepcopy(result)
    changed_type['cables']['guides'][0]['kind']='guide'
    assert call(engine,'component.inspect',{'document':changed_type})['bindings'][0]['status']=='missing_target'
    call(engine,'component.apply',{'document':changed_type,'slot':slot,'preset':item},ok=False)
    removed=call(engine,'assembly.cables',{'document':result,'changes':{'guides':[guides[1]],'routes':[]}})['document']
    assert slot not in removed.get('component_presets',{})


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_cable_stop_preset_preserves_routes_and_type(engine):
    guides=[{'id':'main','tube':'down_tube','kind':'stop','distance_mm':130,'clock_deg':45,'channels':1,'stand_off_mm':2,'length_mm':18,'width_mm':8},
            {'id':'other','tube':'seat_tube','kind':'guide'}]
    routes=[{'id':'housing','diameter_mm':4,'waypoints':[{'guide':'main','channel':1},[400,-100,400]]},
            {'id':'wire','diameter_mm':1.2,'waypoints':[[0,-100,0],{'guide':'main','channel':1},[400,-100,400]]}]
    doc=call(engine,'assembly.cables',{'document':frame(),'changes':{'guides':guides,'routes':routes}})['document']
    before=copy.deepcopy(doc);item=preset('cable_stop');slot='cable_stop:main'
    result=call(engine,'component.apply',{'document':doc,'slot':slot,'preset':item})['document']
    assert before==doc and result['cables']['guides'][0]['length_mm']==12
    assert result['cables']['guides'][0]['width_mm']==5 and result['cables']['guides'][0]['kind']=='stop'
    assert result['cables']['guides'][0]['channels']==1 and result['cables']['guides'][0]['stand_off_mm']==2
    assert result['cables']['guides'][0]['clock_deg']==45 and result['cables']['routes']==before['cables']['routes']
    assert result['cables']['guides'][1]==before['cables']['guides'][1]
    oversized_wire=copy.deepcopy(routes)
    oversized_wire[1]['diameter_mm']=2
    call(engine,'assembly.cables',{'document':result,'changes':{'routes':oversized_wire}},ok=False)
    assert result['cables']['routes']==before['cables']['routes']
    assert call(engine,'component.inspect',{'document':result})['bindings'][0]['status']=='matching'
    copy_preset=call(engine,'component.extract',{'document':result,'slot':slot,'id':'copy','name':'Copy'})['preset']
    assert copy_preset['parameters']==item['parameters'] and copy_preset['evidence']==item['evidence']
    invalid=copy.deepcopy(item);invalid['parameters']['width_mm']=2
    call(engine,'component.apply',{'document':result,'slot':slot,'preset':invalid},ok=False)
    assert result['cables']['guides'][0]['width_mm']==5
    for wrong in ('cable_stop:missing','cable_stop:Main','cable_stop:main/x','cable_stop:other'):
        call(engine,'component.apply',{'document':result,'slot':wrong,'preset':item},ok=False)
    changed=copy.deepcopy(result);changed['cables']['guides'][0]['kind']='guide'
    assert call(engine,'component.inspect',{'document':changed})['bindings'][0]['status']=='missing_target'
    removed=call(engine,'assembly.cables',{'document':result,'changes':{'guides':[guides[1]],'routes':[]}})['document']
    assert slot not in removed.get('component_presets',{})


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_rack_load_preset_preserves_pose_and_rejects_overhang(engine):
    item=preset('rack_load')
    call(engine,'component.apply',{'document':frame(),'slot':'rack_load','preset':item},ok=False)
    rack=call(engine,'assembly.rack',{'document':frame(),'changes':{'deck_length_mm':300,'deck_width_mm':125}})['document']
    source=call(engine,'assembly.cargo',{'document':rack,'changes':{'rack_load':{'length_mm':200,'width_mm':80,'height_mm':140,'offset_mm':20,'lateral_mm':10}}})['document']
    original=copy.deepcopy(source)
    applied=call(engine,'component.apply',{'document':source,'slot':'rack_load','preset':item})['document']
    assert source==original and applied['rack']==source['rack']
    assert applied['cargo']['rack_load']=={'length_mm':240.0,'width_mm':100.0,'height_mm':120.0,'offset_mm':20.0,'lateral_mm':10.0}
    assert call(engine,'component.inspect',{'document':applied})['bindings'][0]['status']=='matching'
    extracted=call(engine,'component.extract',{'document':applied,'slot':'rack_load','id':'copy','name':'Copy'})['preset']
    assert extracted['parameters']==item['parameters'] and extracted['evidence']==item['evidence']
    assert call(engine,'document.normalize',{'document':applied})['document']['component_presets']['rack_load']==item
    overhanging=copy.deepcopy(item);overhanging['revision']+=1;overhanging['parameters']['length_mm']=400
    call(engine,'component.apply',{'document':applied,'slot':'rack_load','preset':overhanging},ok=False)
    assert applied['cargo']['rack_load']['length_mm']==240
    offdeck=call(engine,'assembly.cargo',{'document':rack,'changes':{'rack_load':{'offset_mm':250}}})['document']
    call(engine,'component.apply',{'document':offdeck,'slot':'rack_load','preset':item},ok=False)


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_cage_preset_preserves_mount_and_checks_alignment(engine):
    mounts=[{'id':'main','equipment':'cage','count':2,'bottle_diameter_mm':80,'bottle_height_mm':210,'bottle_offset_mm':-10,'clock_deg':45},
            {'id':'other','equipment':'bottle','tube':'seat_tube','distance_mm':100}]
    source=call(engine,'assembly.accessories',{'document':frame(),'mounts':mounts})['document']
    before=copy.deepcopy(source); item=preset('bottle_cage'); slot='accessory_cage:main'
    result=call(engine,'component.apply',{'document':source,'slot':slot,'preset':item})['document']
    assert source==before
    for key in ('id','equipment','count','tube','distance_mm','clock_deg','bottle_offset_mm'):
        assert result['accessories'][0][key]==before['accessories'][0][key]
    assert result['accessories'][1]==before['accessories'][1]
    assert result['accessories'][0]['bottle_diameter_mm']==item['parameters']['bottle_diameter_mm']
    assert call(engine,'component.extract',{'document':result,'slot':slot,'id':'copy','name':'Copy'})['preset']['parameters']==item['parameters']
    assert call(engine,'component.inspect',{'document':result})['bindings'][0]['status']=='matching'
    bad=copy.deepcopy(source); bad['accessories'][0]['count']=1
    call(engine,'component.apply',{'document':bad,'slot':slot,'preset':item},ok=False)
    assert bad['accessories'][0]['bottle_diameter_mm']==80
    call(engine,'component.apply',{'document':source,'slot':'accessory_cage:other','preset':item},ok=False)
    stale=copy.deepcopy(result); stale['accessories'][0]['equipment']='bottle'
    assert call(engine,'component.inspect',{'document':stale})['bindings'][0]['status']=='missing_target'
    removed=call(engine,'assembly.accessories',{'document':result,'mounts':[mounts[1]]})['document']
    assert slot not in removed.get('component_presets',{})

@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_cage_bottle_binding_replacement_is_explicit(engine):
    mount={'id':'main','equipment':'bottle'}
    source=call(engine,'assembly.accessories',{'document':frame(),'mounts':[mount]})['document']
    bottle=call(engine,'component.apply',{'document':source,'slot':'accessory_mount:main','preset':preset('bottle')})['document']
    mount={**bottle['accessories'][0],'equipment':'cage'}
    changed=call(engine,'assembly.accessories',{'document':bottle,'mounts':[mount]})['document']
    assert call(engine,'component.inspect',{'document':changed})['bindings'][0]['status']=='missing_target'
    outcome=call(engine,'component.apply',{'document':changed,'slot':'accessory_cage:main','preset':preset('bottle_cage')})
    assert 'accessory_mount:main' not in outcome['document']['component_presets']
    assert 'accessory_cage:main' in outcome['document']['component_presets']
    assert 'The previous bottle or cage preset binding will be replaced.' in outcome['warnings']

@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_accessory_boss_preset_preserves_pattern_and_cage_binding(engine):
    mounts=[{'id':'main','equipment':'cage','count':2,'boss_diameter_mm':8,'boss_height_mm':4,'clock_deg':45,'bottle_offset_mm':-10},
            {'id':'other','equipment':'bosses','count':1,'distance_mm':4.5,'boss_diameter_mm':7}]
    source=call(engine,'assembly.accessories',{'document':frame(),'mounts':mounts})['document']
    source=call(engine,'component.apply',{'document':source,'slot':'accessory_cage:main','preset':preset('bottle_cage')})['document']
    before=copy.deepcopy(source); slot='accessory_boss:main';item=preset('accessory_boss')
    result=call(engine,'component.apply',{'document':source,'slot':slot,'preset':item})['document']
    assert source==before and result['accessories'][1]==before['accessories'][1]
    for key in ('id','equipment','count','tube','distance_mm','spacing_mm','clock_deg','bottle_offset_mm','bottle_diameter_mm'):
        assert result['accessories'][0][key]==before['accessories'][0][key]
    assert result['accessories'][0]['boss_diameter_mm']==10 and result['accessories'][0]['boss_height_mm']==6
    assert 'accessory_cage:main' in result['component_presets']
    assert call(engine,'component.extract',{'document':result,'slot':slot,'id':'copy','name':'Copy'})['preset']['parameters']==item['parameters']
    assert all(b['status']=='matching' for b in call(engine,'component.inspect',{'document':result})['bindings'])
    call(engine,'component.apply',{'document':result,'slot':'accessory_boss:other','preset':item},ok=False)
    assert result['accessories'][1]['boss_diameter_mm']==7
    call(engine,'component.apply',{'document':result,'slot':'accessory_boss:missing','preset':item},ok=False)
    unaligned=copy.deepcopy(result);unaligned['accessories'][0]['count']=1
    call(engine,'component.apply',{'document':unaligned,'slot':slot,'preset':item},ok=False)
    assert unaligned['accessories'][0]['boss_diameter_mm']==10
    stale=copy.deepcopy(result);stale['accessories']=stale['accessories'][1:]
    assert all(b['status']=='missing_target' for b in call(engine,'component.inspect',{'document':stale})['bindings'])
    removed=call(engine,'assembly.accessories',{'document':result,'mounts':[mounts[1]]})['document']
    assert slot not in removed.get('component_presets',{}) and 'accessory_cage:main' not in removed.get('component_presets',{})

@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
@pytest.mark.parametrize('side',['front','rear'])
def test_disc_caliper_preserves_legacy_geometry_and_rotor_binding(engine,side):
    source=call(engine,'assembly.brakes',{'document':frame(),'changes':{side:{'rotor_diameter_mm':180,'caliper_angle_deg':50,'mount_family':'post_mount','adapter':True}}})['document']
    assert 'caliper_envelope' not in source['brakes'][side]
    assert 'caliper_envelope' not in call(engine,'document.normalize',{'document':source})['document']['brakes'][side]
    source=call(engine,'component.apply',{'document':source,'slot':'brake_'+side,'preset':preset('disc_brake')})['document']
    before=copy.deepcopy(source); old=call(engine,'assembly.solve',{'document':source})['brakes']
    item=preset('disc_caliper');slot='caliper_'+side
    result=call(engine,'component.apply',{'document':source,'slot':slot,'preset':item})['document']
    assert source==before and result['component_presets']['brake_'+side]==before['component_presets']['brake_'+side]
    assert call(engine,'assembly.solve',{'document':result})['brakes']==old
    assert call(engine,'component.extract',{'document':result,'slot':slot,'id':'copy','name':'Copy'})['preset']['parameters']==item['parameters']
    changed=copy.deepcopy(item);changed['parameters']['caliper_envelope'].update(radial_length_mm=20,cheek_thickness_mm=8,tangential_width_mm=40)
    updated=call(engine,'component.apply',{'document':source,'slot':slot,'preset':changed})['document']
    assert updated['brakes'][side]['mount_family']=='post_mount' and updated['brakes'][side]['adapter']
    parts=call(engine,'assembly.solve',{'document':updated})['brakes']['primitives']
    cheek=next(p for p in parts if p['id']==side+'_caliper_outboard')
    assert cheek['dimensions_mm']==[20,8,40]
    bad=copy.deepcopy(item);bad['parameters']['caliper_envelope']['radial_length_mm']=9
    call(engine,'component.apply',{'document':source,'slot':slot,'preset':bad},ok=False)
    call(engine,'component.apply',{'document':frame(),'slot':slot,'preset':item},ok=False)

@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_crank_arms_preserve_chainrings_and_replace_overlapping_binding(engine):
    item=preset('crank_arms'); call(engine,'component.apply',{'document':frame(),'slot':'crank_arms','preset':item},ok=False)
    source=call(engine,'assembly.drivetrain',{'document':frame(),'changes':{'crank_phase_deg':35,'cadence_rpm':72,'selected_chainring':1,'selected_cog':2}})['document']
    bound=call(engine,'component.apply',{'document':source,'slot':'crankset','preset':preset('crankset')})['document']
    before=copy.deepcopy(bound)
    outcome=call(engine,'component.apply',{'document':bound,'slot':'crank_arms','preset':item})
    after=outcome['document']; assert bound==before
    for k in ('chainrings','cassette','selected_chainring','selected_cog','chain_pitch_mm','crank_phase_deg','cadence_rpm','pedal_length_mm'):
        assert after['drivetrain'][k]==before['drivetrain'][k]
    assert 'crankset' not in after['component_presets'] and 'crank_arms' in after['component_presets']
    assert 'The existing overlapping drivetrain preset bindings will be replaced.' in outcome['warnings']
    extracted=call(engine,'component.extract',{'document':after,'slot':'crank_arms','id':'copy','name':'Copy'})['preset']
    assert extracted['parameters']==item['parameters']
    assert call(engine,'component.inspect',{'document':after})['bindings'][0]['status']=='matching'
    bad=copy.deepcopy(item);bad['parameters']['q_factor_mm']=50;bad['parameters']['crank_arm_thickness_mm']=30
    call(engine,'component.apply',{'document':after,'slot':'crank_arms','preset':bad},ok=False)
    assert after['drivetrain']['q_factor_mm']==150
    reverse=call(engine,'component.apply',{'document':after,'slot':'crankset','preset':preset('crankset')})
    assert 'crank_arms' not in reverse['document']['component_presets']
    assert 'The existing overlapping drivetrain preset bindings will be replaced.' in reverse['warnings']

@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_chainring_set_preserves_installation_and_coexists_with_cranks(engine):
    item=preset('chainring_set'); call(engine,'component.apply',{'document':frame(),'slot':'chainring_set','preset':item},ok=False)
    source=call(engine,'assembly.drivetrain',{'document':frame(),'changes':{'crank_phase_deg':35,'selected_chainring':1,'selected_cog':2,'chainrings':[{'teeth':42,'chainline_mm':49,'thickness_mm':2.5,'outer_diameter_mm':190,'bolt_heads':{'count':4,'bolt_circle_mm':60,'head_diameter_mm':5,'inward_projection_mm':3}},{'teeth':26,'chainline_mm':43,'thickness_mm':2.4}]}})['document']
    source=call(engine,'component.apply',{'document':source,'slot':'crank_arms','preset':preset('crank_arms')})['document']
    before=copy.deepcopy(source); result=call(engine,'component.apply',{'document':source,'slot':'chainring_set','preset':item})['document']
    assert source==before
    old=before['drivetrain'];new=result['drivetrain']
    for key in ('crank_phase_deg','chain_pitch_mm','cassette','selected_cog','selected_chainring','crank_length_mm','q_factor_mm'):
        assert new[key]==old[key]
    assert [r['teeth'] for r in new['chainrings']]==[40,24]
    assert [r['chainline_mm'] for r in new['chainrings']]==[49,43]
    assert new['chainrings'][0]['outer_diameter_mm']==190
    assert new['chainrings'][0]['bolt_heads']==old['chainrings'][0]['bolt_heads']
    assert set(result['component_presets'])=={'crank_arms','chainring_set'}
    assert call(engine,'component.extract',{'document':result,'slot':'chainring_set','id':'copy','name':'Copy'})['preset']['parameters']==item['parameters']
    assert all(row['status']=='matching' for row in call(engine,'component.inspect',{'document':result})['bindings'])
    one=copy.deepcopy(source);one['drivetrain']['chainrings']=one['drivetrain']['chainrings'][:1];one['drivetrain']['selected_chainring']=0
    call(engine,'component.apply',{'document':one,'slot':'chainring_set','preset':item},ok=False)
    assert one['drivetrain']['chainrings'][0]['teeth']==42
    too_large=copy.deepcopy(item);too_large['parameters']['chainring_shapes'][0]['teeth']=90
    call(engine,'component.apply',{'document':source,'slot':'chainring_set','preset':too_large},ok=False)
    reverse=call(engine,'component.apply',{'document':result,'slot':'crankset','preset':preset('crankset')})
    assert 'crank_arms' not in reverse['document']['component_presets'] and 'chainring_set' not in reverse['document']['component_presets']
    assert 'The existing overlapping drivetrain preset bindings will be replaced.' in reverse['warnings']
    forward=call(engine,'component.apply',{'document':reverse['document'],'slot':'chainring_set','preset':item})
    assert 'crankset' not in forward['document']['component_presets']
    assert 'The existing overlapping drivetrain preset bindings will be replaced.' in forward['warnings']
    for shapes in ([],item['parameters']['chainring_shapes']*2):
        invalid=copy.deepcopy(item);invalid['parameters']['chainring_shapes']=shapes
        invalid['evidence']={f'/parameters/chainring_shapes/{i}/{key}':{'basis':'assumed','reference':None,'note':'test'} for i in range(len(shapes)) for key in ('teeth','thickness_mm')}
        call(engine,'component.validate',{'preset':invalid},ok=False)


@pytest.mark.parametrize('engine',[reference,native],ids=['reference','native'])
def test_vendor_rotor_only_changes_published_dimensions(engine):
    catalog = library()
    rows = {row['id']: row for row in catalog['presets']}
    call(engine, 'component.validate_library',
         {'library': {'library_version':1, 'presets':catalog['presets']}})
    source = call(engine,'component.apply',{'document':frame(),'slot':'brake_front','preset':preset('disc_brake')})['document']
    source = call(engine,'assembly.brakes',{'document':source,'changes':{'front':{
        'track_width_mm':17, 'rotor_inset_mm':15, 'mount_radius_mm':82}}})['document']
    original = copy.deepcopy(source)
    for item_id, expected in [('shimano-rt-6b750-220',(220,2.2)),('sram-paceline-x-160-cl',(160,1.85))]:
        item = rows[item_id]
        call(engine,'component.apply',{'document':frame(),'slot':'rotor_front','preset':item},ok=False)
        proposal = call(engine,'component.apply',{'document':source,'slot':'rotor_front','preset':item})
        saved = proposal['document']
        assert source == original and saved['brakes']['rear'] == original['brakes']['rear']
        assert saved['brakes']['front'] == {**original['brakes']['front'],
            'rotor_diameter_mm':expected[0], 'rotor_thickness_mm':expected[1]}
        assert set(saved['component_presets']) == {'rotor_front'}
        assert 'The previous rotor preset binding will be replaced.' in proposal['warnings']
        assert call(engine,'component.inspect',{'document':saved})['bindings'][0]['status']=='matching'
        assert call(engine,'document.normalize',{'document':saved})['document']['component_presets']['rotor_front']==item

    stem = rows['ritchey-31055427035']
    applied = call(engine,'component.apply',{'document':frame(),'slot':'stem','preset':stem})['document']
    assert applied['front_end']['stem_length_mm']==80
    assert applied['front_end']['stem_clamp_height_mm']==42
