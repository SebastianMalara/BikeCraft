"""Independent mass, moment and reaction witnesses; no CAD proxy mass."""
import copy
import math
from pathlib import Path
import json
import pytest
from pydantic import ValidationError
from bikecraft.assembly import add_mass_properties, add_front_end, load_project, resolve_assembly
from bikecraft.mass_properties import MassRecord
from bikecraft.project_edits import apply_project_changes


def sample():
    return add_mass_properties(load_project(json.loads(Path('examples/albarda-custom-assembly.json').read_text())))


def direct(mass, center, *, basis='measured', uncertainty=0, center_uncertainty=(0,0,0)):
    return {'basis':basis,'source':'fixture scale', 'mass_g':mass,'mass_uncertainty_g':uncertainty,
            'center_mm':center,'center_basis':'measured','center_source':'fixture datum',
            'center_uncertainty_mm':list(center_uncertainty) if center_uncertainty is not None else None}


def with_components(doc):
    return apply_project_changes(doc,{}, {},mass_properties_changes={'components':{
        'frame':direct(2000,[0,0,0]),'front_wheel':direct(1000,[100,0,0]),'rear_wheel':direct(1000,[100,0,0])}})


def test_mass_center_and_static_ground_witness():
    solved=resolve_assembly(with_components(sample()));report=solved['mass_properties'];group=report['groups']['combined']
    assert group['mass_g'] == 4000 and group['center_of_mass_mm'] == pytest.approx([50,0,0])
    assert group['mass_interval_g'] == pytest.approx([4000,4000])
    for interval,value in zip(group['center_of_mass_interval_mm'],[50,0,0]): assert interval==pytest.approx([value,value])
    ground=solved['ground']; pitch=math.radians(ground['pitch_deg']); x=50*math.cos(pitch)
    rear=-ground['rear_center_ground_mm'];front=ground['front_center_ground_mm']
    front_g=4000*(x-rear)/(front-rear); forces=report['ground_loads']
    assert forces['front_mass_equivalent_g']==pytest.approx(front_g)
    assert forces['rear_mass_equivalent_g']==pytest.approx(4000-front_g)
    assert forces['front_load_N']+forces['rear_load_N']==pytest.approx(4*9.80665)
    assert not forces['outside_support']
    assert group['basis_subtotals_g']['measured']==4000


def test_missing_stale_reconfirm_and_orphan():
    doc=sample(); report=resolve_assembly(doc)['mass_properties']
    assert report['groups']['bike']['mass_g'] is None and report['groups']['bike']['missing_count']==3
    measured=with_components(doc)
    changed=apply_project_changes(measured,{'reach':measured.frame.geometry.reach+3},{})
    analysis=resolve_assembly(changed)['mass_properties']
    assert analysis['groups']['bike']['stale_count']==3 and analysis['groups']['bike']['known_mass_g']==0
    # Sending an unchanged record must not silently rebind a stale snapshot.
    same=measured.mass_properties.components['frame'].model_dump(mode='json')
    unchanged=apply_project_changes(changed,{}, {},mass_properties_changes={'components':{'frame':same}})
    assert resolve_assembly(unchanged)['mass_properties']['inventory'][0]['status']=='stale'
    reconfirmed=apply_project_changes(unchanged,{}, {},mass_properties_changes={'reconfirm_components':['frame']})
    assert resolve_assembly(reconfirmed)['mass_properties']['inventory'][0]['status']=='current'
    with pytest.raises(ValueError): apply_project_changes(reconfirmed,{}, {},mass_properties_changes={'reconfirm_components':['fork']})
    named=apply_project_changes(measured,{'name':'Other name'},{})
    assert all(row['status']=='current' for row in resolve_assembly(named)['mass_properties']['inventory'])
    with_fork=add_front_end(measured)
    with_fork=apply_project_changes(with_fork,{}, {},mass_properties_changes={'components':{'fork':direct(500,[10,0,20])}})
    data=with_fork.model_dump(mode='json');data['front_end']=None
    orphan=resolve_assembly(load_project(data))['mass_properties']['orphan_components']
    assert orphan[0]['id']=='fork' and orphan[0]['status']=='orphan' and orphan[0]['known_mass_g']==0


def test_calculated_mass_provenance_uncertainty_and_proxy_rejection():
    record={'basis':'calculated','source':'fixture drawing','volume_mm3':100000,'volume_uncertainty_mm3':1000,
            'volume_source':'independent measurement','volume_basis':'qualified_physical',
            'material':{'name':'steel','density_g_cm3':8,'density_uncertainty_g_cm3':.1,'source':'fixture material'}}
    qualified=MassRecord.model_validate(record)
    assert qualified.material.density_g_cm3==8
    doc=apply_project_changes(sample(),{}, {},mass_properties_changes={'components':{'frame':record}})
    row=resolve_assembly(doc)['mass_properties']['inventory'][0]
    assert row['unit_mass_g']==800
    assert row['mass_interval_g']==pytest.approx([99000*7.9/1000,101000*8.1/1000])
    for change in ({'volume_basis':'proxy'},{'volume_source':''},{'volume_uncertainty_mm3':100001},
                   {'mass_g':10},{'material':{'name':'steel','density_g_cm3':8,'density_uncertainty_g_cm3':9,'source':'fixture'}}):
        with pytest.raises(ValidationError): MassRecord.model_validate({**record,**change})


def test_load_quantities_unknowns_and_negative_reactions():
    doc=with_components(sample())
    loads=[{'id':'rider','label':'Rider','category':'rider','record':{**direct(1000,[2000,0,0],basis='declared',uncertainty=None,center_uncertainty=None),'quantity':2,'variant':'study'}}]
    result=resolve_assembly(apply_project_changes(doc,{}, {},mass_properties_changes={'loads':loads}))['mass_properties']
    assert result['groups']['rider']['mass_g']==2000
    assert result['groups']['combined']['mass_g']==6000
    assert result['groups']['combined']['mass_interval_g'] is None
    assert result['groups']['rider']['unknown_mass_uncertainty_count']==1
    assert result['ground_loads']['outside_support'] and result['ground_loads']['rear_load_N']<0
    unknown=[{'id':'cargo','label':'Cargo','category':'cargo','record':{'basis':'declared','source':'not weighed'}}]
    report=resolve_assembly(apply_project_changes(doc,{}, {},mass_properties_changes={'loads':unknown}))['mass_properties']
    assert report['groups']['combined']['mass_g'] is None and report['ground_loads'] is None


def test_locked_frame_allows_mass_change_but_rejects_mixed_transaction():
    data=sample().model_dump(mode='json');data['frame']['constraints']['frame_locked']=True
    doc=load_project(data); before=copy.deepcopy(doc.model_dump(mode='json'))
    edited=apply_project_changes(doc,{}, {},mass_properties_changes={'components':{'frame':direct(1000,[0,0,0])}})
    assert edited.mass_properties.components['frame'].mass_g==1000
    with pytest.raises(ValueError):
        apply_project_changes(doc,{'reach':doc.frame.geometry.reach+2},{},mass_properties_changes={'components':{'frame':direct(1000,[0,0,0])}})
    assert doc.model_dump(mode='json')==before


def test_intervals_contain_extremes_and_assumptions_are_exposed():
    doc=sample()
    frame={**direct(2000,[0,0,0],uncertainty=200,center_uncertainty=(10,0,0)), 'center_basis':'assumed'}
    front=direct(1000,[100,0,0],uncertainty=100,center_uncertainty=(5,0,0))
    rear=direct(1000,[100,0,0],uncertainty=100,center_uncertainty=(5,0,0))
    doc=apply_project_changes(doc,{}, {},mass_properties_changes={'components':{'frame':frame,'front_wheel':front,'rear_wheel':rear}})
    result=resolve_assembly(doc)['mass_properties']; combined=result['groups']['combined']
    assert combined['assumed_center_count']==1 and combined['missing_center_count']==0
    assert combined['mass_interval_g']==pytest.approx([3600,4400])
    low, high=combined['center_of_mass_interval_mm'][0]
    for frame_mass in (1800,2200):
        for wheel_mass in (900,1100):
            for frame_x in (-10,10):
                for wheel_x in (95,105):
                    x=(frame_mass*frame_x+2*wheel_mass*wheel_x)/(frame_mass+2*wheel_mass)
                    assert low<=x<=high
    assert result['ground_loads']['front_load_interval_N'] is not None
    # A zero total lower mass bound must not produce infinite center bounds.
    zero=lambda mass,point: {**direct(mass,point,uncertainty=mass),'center_basis':'assumed'}
    zero_doc=apply_project_changes(sample(),{}, {},mass_properties_changes={'components':{
        'frame':zero(2000,[0,0,0]),'front_wheel':zero(1000,[100,0,0]),'rear_wheel':zero(1000,[100,0,0])}})
    bound=resolve_assembly(zero_doc)['mass_properties']['groups']['combined']
    assert bound['mass_interval_g'][0]==0 and bound['center_of_mass_interval_mm'] is None


def test_subnormal_mass_inputs_are_rejected_and_small_bounds_stay_finite():
    with pytest.raises(ValidationError): MassRecord(basis='measured',source='scale',mass_g=1e-320)
    for volume,density in [(1e-320,8),(1,1e-320)]:
        with pytest.raises(ValidationError):
            MassRecord.model_validate({'basis':'calculated','source':'drawing','volume_mm3':volume,
                'volume_source':'drawing','volume_basis':'qualified_physical',
                'material':{'name':'material','density_g_cm3':density,'source':'source'}})
    small=math.nextafter(1e-6,0)
    doc=apply_project_changes(sample(),{}, {},mass_properties_changes={'components':{
        key:direct(1e-6,[100,0,0],uncertainty=small) for key in ('frame','front_wheel','rear_wheel')}})
    result=resolve_assembly(doc)['mass_properties']
    assert all(math.isfinite(v) for interval in result['groups']['combined']['center_of_mass_interval_mm'] for v in interval)


def test_model_revision_change_requires_explicit_reconfirmation():
    from bikecraft.assembly import add_seating
    doc=add_seating(sample())
    doc=apply_project_changes(doc,{}, {},mass_properties_changes={'components':{'saddle':direct(250,[0,0,0])}})
    saved=doc.model_dump(mode='json')
    recorded=saved['mass_properties']['components']['saddle']['component_snapshot']['generator_revisions']
    assert recorded['seating']=='0.3.0' and recorded['geometry']=='0.4.0'
    recorded['seating']='0.2.0'
    stale=load_project(saved)
    row=next(row for row in resolve_assembly(stale)['mass_properties']['inventory'] if row['id']=='saddle')
    assert row['status']=='stale'
    rebound=apply_project_changes(stale,{}, {},mass_properties_changes={'reconfirm_components':['saddle']})
    row=next(row for row in resolve_assembly(rebound)['mass_properties']['inventory'] if row['id']=='saddle')
    assert row['status']=='current'


def test_snapshot_generator_revisions_follow_reference_metadata():
    from bikecraft.assembly import add_drivetrain, add_seating
    from bikecraft.mass_properties import snapshot
    from bikecraft.reference_engine import execute
    doc=add_drivetrain(add_seating(add_front_end(sample())))
    metadata=execute({'contract_version':1,'operation':'project.presets','payload':{}})['generator_versions']
    for identifier in ('frame','fork','saddle','crankset'):
        for family,version in snapshot(doc,identifier)['generator_revisions'].items():
            assert metadata[family].rsplit('-',1)[-1] == version


def test_zero_spacers_absent_and_restored_records_follow_snapshot():
    doc=add_front_end(sample())
    assert doc.front_end.spacer_stack_mm > 0
    measured=apply_project_changes(doc,{}, {},mass_properties_changes={'components':{'spacers':direct(15,[0,0,500])}})
    removed=apply_project_changes(measured,{}, {},front_end_changes={'spacer_stack_mm':0})
    report=resolve_assembly(removed)['mass_properties']
    assert not any(row['id']=='spacers' for row in report['inventory'])
    orphan=next(row for row in report['orphan_components'] if row['id']=='spacers')
    assert orphan['status']=='orphan' and orphan['known_mass_g']==0
    with pytest.raises(ValueError):
        apply_project_changes(removed,{}, {},mass_properties_changes={'components':{'spacers':direct(20,[0,0,500])}})
    restored=apply_project_changes(removed,{}, {},front_end_changes={'spacer_stack_mm':doc.front_end.spacer_stack_mm})
    row=next(row for row in resolve_assembly(restored)['mass_properties']['inventory'] if row['id']=='spacers')
    assert row['status']=='current' and row['known_mass_g']==15
    changed=apply_project_changes(removed,{}, {},front_end_changes={'spacer_stack_mm':doc.front_end.spacer_stack_mm+1})
    row=next(row for row in resolve_assembly(changed)['mass_properties']['inventory'] if row['id']=='spacers')
    assert row['status']=='stale' and row['known_mass_g']==0
    rebound=apply_project_changes(changed,{}, {},mass_properties_changes={'reconfirm_components':['spacers']})
    row=next(row for row in resolve_assembly(rebound)['mass_properties']['inventory'] if row['id']=='spacers')
    assert row['status']=='current' and row['known_mass_g']==15
