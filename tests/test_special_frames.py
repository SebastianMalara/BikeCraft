"""One special-family catalog, canonical application and active-project round trips."""
import copy
import json
import math
from pathlib import Path
from xml.etree import ElementTree as ET
import pytest
from bikecraft import native_runtime as core
from bikecraft.project_wizard import wizard_action
from bikecraft.assembly import load_project
from bikecraft.special_frames import CATALOG, APPLICABLE

VARIANTS=['diamond','step-through','mixte','branched']


def wizard(family,variant,**answers):
    return wizard_action('confirm',{'wizard_version':2,'step':'review','answers':{'use':family,'topology':variant,**answers}})


@pytest.mark.parametrize('family', APPLICABLE)
@pytest.mark.parametrize('variant',VARIANTS)
def test_wizard_and_topology_apply_identical_complete_projects(family,variant):
    expected=wizard(family,variant)['document']
    source=core.run('project.new',{'preset':'road','name':'Replace this project'})['document']
    before=copy.deepcopy(source)
    actual=core.run('project.special_frame.apply',{'document':source,'family':family,'variant':variant})['document']
    assert actual==expected
    assert source==before
    reopened=core.run('document.normalize',{'document':json.loads(json.dumps(actual))})['document']
    assert reopened==actual==load_project(actual).model_dump(mode='json')
    assert core.preview(expected)==core.preview(actual)==core.preview(reopened)
    if family=='longtail':
        assert actual['geometry']['longtail']
        assert core.run('project.special_frame.resolve',{'document':actual})['variant']==variant
        assert core.run('frame.connectivity',{'document':actual})['status']=='nominal_connected'
    elif family in ('long_john','wheel_deck'):
        assert actual['geometry']['front_cargo']=={'family':family,'variant':variant}
        special=core.run('project.special_frame.resolve',{'document':actual})
        assert special['geometry']==core.run('frame.solve',{'document':actual})
        svg=core.preview(actual)['svg']
        assert all('data-extra-tube="'+m['id']+'"' in svg for m in special['geometry']['extra_tubes'])
    else:
        special=core.run('project.special_frame.resolve',{'document':actual})
        assert special['family']==family and special['variant']==variant
        assert special['geometry']['frame_connectivity']
        paths=ET.fromstring(core.preview(actual)['svg']).findall('.//{http://www.w3.org/2000/svg}polyline')
        ids={p.attrib['data-special-member'] for p in paths}
        if family=='tandem':
            expected_members=special['geometry']['frame_connectivity']['spatial_members']
            assert ids=={m['id'] for m in expected_members}|{'fork'}
            pitch=math.radians(special['geometry']['ground']['pitch_deg']);ground=special['geometry']['ground']['z_mm']
            for m in expected_members:
                points=next(p for p in paths if p.attrib['data-special-member']==m['id']).attrib['points']
                pairs=[tuple(map(float,pair.split(','))) for pair in points.split()]
                for point,pair in zip(m['points'],pairs):
                    x,_,z=point
                    assert pair==pytest.approx([x*math.cos(pitch)-z*math.sin(pitch),ground-x*math.sin(pitch)-z*math.cos(pitch)])
        else:
            assert {'Head_tube_PROXY','bakfiets_front_head','bakfiets_upper_boom','bakfiets_lower_boom','seat_tube'}<=ids
            assert ('top_tube' in ids)==(variant=='diamond')
            assert ('down_tube' in ids)==(variant!='branched')


@pytest.mark.parametrize('family',APPLICABLE)
def test_canonical_replacement_refuses_locked_or_mounted_projects_atomically(family):
    source=core.run('project.new',{'preset':'gravel'})['document']
    for lock in [{'frame_locked':True},{'locked_fields':['reach']}]:
        locked=copy.deepcopy(source);locked['constraints'].update(lock);before=copy.deepcopy(locked)
        with pytest.raises(core.NativeCoreError,match='Unlock'):
            core.run('project.special_frame.apply',{'document':locked,'family':family})
        assert locked==before
    assembly=core.run('assembly.drivetrain',{'document':source})['document']
    with pytest.raises(core.NativeCoreError,match='not an assembly'):
        core.run('project.special_frame.apply',{'document':assembly,'family':family})


@pytest.mark.parametrize('family',['beam','power_unit'])
def test_study_only_families_are_explicit_and_cannot_be_applied(family):
    catalog=core.run('project.special_frame.catalog',{})
    item=next(f for f in catalog['families'] if f['id']==family)
    assert item['apply'] is False and item['capabilities']['study'] and item['capabilities']['cad_study']
    with pytest.raises(core.NativeCoreError,match='study-only'):
        core.run('project.special_frame.apply',{'family':family})
    start=wizard_action('start',version=2)
    assert family in start['unavailable_uses']
    assert start['special_frames']==catalog==CATALOG


@pytest.mark.parametrize('payload',[
 {'family':'missing'}, {'family':'tandem','variant':'missing'},
 {'family':'longtail','variant':True}, {'family':'long_john','configuration':{'unknown':1}},
 {'family':'tandem','configuration':{'boom_x_mm':0}},
 {'family':'longtail','configuration':{'deck_top_from_axle_mm':100}},
 {'family':'long_john','geometry':{'reach':'400'}}, {'family':'tandem','unexpected':1},
])
def test_canonical_refusals(payload):
    with pytest.raises(core.NativeCoreError):core.run('project.special_frame.apply',payload)


@pytest.mark.parametrize('family',['tandem','long_john'])
def test_configuration_reapply_and_save_preserve_the_actual_model(family):
    variant='mixte'
    configuration={'boom_x_mm':805,'stoker_bb_z_mm':27} if family=='tandem' else {'front_offset_x_mm':800,'bucket_width_mm':520}
    first=core.run('project.special_frame.apply',{'family':family,'variant':variant,'name':'Custom special','configuration':configuration})['document']
    assert all(first['special_frame']['configuration'][k]==v for k,v in configuration.items())
    assert core.run('document.normalize',{'document':first})['document']==first
    noop=core.run('project.geometry',{'document':first,'changes':{},'mode':None})['document']
    assert noop==first
    again=core.run('project.special_frame.apply',{'document':first,'family':family,'variant':variant,'name':'Custom special','configuration':first['special_frame']['configuration']})['document']
    assert again==first
    bad=copy.deepcopy(first);bad['special_frame']['variant']='diamond'
    with pytest.raises(core.NativeCoreError,match='reference topology'):
        core.run('document.normalize',{'document':bad})
    bad=copy.deepcopy(first);bad['special_frame']['configuration']['unknown']=1
    with pytest.raises(core.NativeCoreError):core.preview(bad)
    for operation,payload in [('project.geometry',{'changes':{'reach':410}}),('frame.solve',{}),('frame.workshop',{}),('assembly.drivetrain',{})]:
        with pytest.raises(core.NativeCoreError,match='reference frame'):
            core.run(operation,{'document':first,**payload})
    with pytest.raises(core.NativeCoreError):core.preview(first,'top')


@pytest.mark.parametrize('family',['tandem','long_john'])
def test_applied_project_uses_the_same_family_cad_plan(family):
    from bikecraft.solidcraft import compile_tandem,compile_bakfiets,compile_frame
    from bikecraft.freecad_plan import make_freecad_plan
    config={'front_offset_x_mm':720} if family=='long_john' else {}
    doc=core.run('project.special_frame.apply',{'family':family,'variant':'mixte','configuration':config})['document']
    bare=copy.deepcopy(doc);m=bare.pop('special_frame')
    compile=compile_tandem if family=='tandem' else compile_bakfiets
    assert compile(doc)['commands']==compile(bare,m['configuration'])['commands']
    with pytest.raises(ValueError,match='family study'):
        compile_frame(load_project(doc).geometry,document=load_project(doc))
    with pytest.raises(ValueError,match='family study'):make_freecad_plan(doc)
