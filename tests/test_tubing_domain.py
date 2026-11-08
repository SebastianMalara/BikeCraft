"""Frame-integrated tubing contracts and native/reference checks."""
import json
import math
import pytest
from bikecraft.geometry import solve
from bikecraft.interfaces import frame_interfaces
from bikecraft.models import FrameSpec
from bikecraft.native_runtime import run, NativeCoreError
from bikecraft.project_edits import apply_project_changes
from bikecraft.specifications import from_geometry


def stock(kind='oval', bends=()):
    height=30 if kind=='round' else 40
    return {'stock_length_mm':1200,'trim_start_mm':40,'reverse':True,'roll_deg':12,'source':'user study',
            'stations':[{'s_mm':0,'kind':kind,'width_mm':30,'height_mm':height,'wall_mm':1},
                        {'s_mm':600,'kind':kind,'width_mm':30,'height_mm':height,'wall_mm':.8},
                        {'s_mm':1200,'kind':kind,'width_mm':30,'height_mm':height,'wall_mm':1}],
            'bends':list(bends)}


@pytest.mark.parametrize('kind', ['round','oval','rectangular','aero'])
def test_native_reference_two_bend_tube_and_seat_axis(kind):
    bends=[{'fraction':.3,'offset_mm':15,'radius_mm':70},{'fraction':.65,'offset_mm':-10,'radius_mm':80}]
    spec=FrameSpec(tube_overrides={'seat_tube':stock(kind,bends)})
    document=from_geometry(spec).model_dump(mode='json')
    reference=json.loads(json.dumps(solve(spec)))
    native=run('frame.solve',{'document':document})
    a=reference['tubing']['seat_tube']; b=native['tubing']['seat_tube']
    assert b['path']['length_mm']==pytest.approx(a['path']['length_mm'],abs=1e-8)
    assert b['volume_mm3']==pytest.approx(a['volume_mm3'],rel=1e-9)
    assert [s['stock_s_mm'] for s in b['stations']]==pytest.approx([s['stock_s_mm'] for s in a['stations']])
    assert b['self_intersection_status']=='not_certified'
    assert b['continuous_envelope'] == a['continuous_envelope'] == {
        'status':'separated','method':'monotone_planar_sweep','reason':None,
    }
    assert b['minimum_section_wall_bound_mm'] == pytest.approx(a['minimum_section_wall_bound_mm'])
    assert 0 < b['minimum_section_wall_bound_mm'] <= min(s['section']['wall_mm'] for s in b['stations'])
    ref_axis=frame_interfaces(spec)['datums']['seatpost_axis']['z_axis']
    native_axis=run('frame.interfaces',{'document':document})['datums']['seatpost_axis']['z_axis']
    assert native_axis==pytest.approx(ref_axis)
    assert math.isclose(sum(x*x for x in native_axis),1,abs_tol=1e-9)


def test_section_wall_lower_bound_on_trimmed_taper():
    from bikecraft.tubing import TubeOverride, resolve_tube
    raw = {'stock_length_mm':160,'trim_start_mm':30,'reverse':True,'source':'analytic witness',
           'stations':[
               {'s_mm':0,'kind':'oval','width_mm':60,'height_mm':10,'wall_mm':0.4},
               {'s_mm':60,'kind':'oval','width_mm':50,'height_mm':20,'wall_mm':1},
               {'s_mm':160,'kind':'oval','width_mm':30,'height_mm':30,'wall_mm':2},
           ]}
    model = TubeOverride.model_validate(raw)
    tube = resolve_tube(model,[0,0,0],[70,0,0])
    assert [station['stock_s_mm'] for station in tube['stations']] == [130,60]
    assert tube['minimum_section_wall_bound_mm'] == pytest.approx(1 * 20 / 50)
    assert tube['continuous_envelope']['status'] == 'separated'
    spatial = resolve_tube(model,[0,0,0],[70,2,0])
    assert spatial['continuous_envelope']['status'] == 'inconclusive'
    assert spatial['continuous_envelope']['reason'] == 'non_planar_path'
    assert spatial['minimum_section_wall_bound_mm'] is None


def test_tube_override_edit_lock_and_legacy_normalization():
    doc=from_geometry(FrameSpec()).model_dump(mode='json')
    assert 'tube_overrides' not in doc['geometry']
    updated=run('project.geometry',{'document':doc,'changes':{'tube_overrides':{'top_tube':stock()}}})['document']
    assert updated['geometry']['tube_overrides']['top_tube']['source']=='user study'
    cleared=run('project.geometry',{'document':updated,'changes':{'tube_overrides':{}}})['document']
    assert 'tube_overrides' not in cleared['geometry']
    locked=from_geometry(FrameSpec()).model_copy(update={'constraints':from_geometry(FrameSpec()).constraints.model_copy(update={'frame_locked':True})})
    with pytest.raises(ValueError): apply_project_changes(locked,{'tube_overrides':{'top_tube':stock()}},{})
    with pytest.raises(NativeCoreError): run('project.geometry',{'document':locked.model_dump(mode='json'),'changes':{'tube_overrides':{'top_tube':stock()}}})


@pytest.mark.parametrize('invalid', [True,'1',float('nan')])
def test_tube_station_rejects_non_numeric_or_nonfinite(invalid):
    raw=stock();raw['stations'][0]['wall_mm']=invalid
    with pytest.raises(ValueError): FrameSpec(tube_overrides={'top_tube':raw})


def test_rounded_rectangle_reports_conservative_wall_bound():
    item=stock('rectangular')
    for s in item['stations']: s['corner_radius_mm']=4
    tube=solve(FrameSpec(tube_overrides={'top_tube':item}))['tubing']['top_tube']
    section=tube['stations'][0]['section']
    assert section['minimum_wall_bound_mm'] == pytest.approx(section['wall_mm'])
    assert len(section['outer']) == len(section['inner']) == 32


def test_exact_aero_tangent_section_and_rectangle_area():
    from bikecraft.tubing import TubeOverride, resolve_tube
    aero={'stock_length_mm':100,'source':'math witness','stations':[{'s_mm':s,'kind':'aero','width_mm':30,'height_mm':40,'wall_mm':1} for s in (0,100)]}
    tube=resolve_tube(TubeOverride.model_validate(aero),[0,0,0],[100,0,0])
    section=tube['stations'][0]['section']
    outer=225*math.pi-225*math.acos(3/5)+300
    assert section['area_mm2']==pytest.approx(outer*(1-196/225),rel=1e-12)
    profile=section['analytic_profile']['outer']
    assert profile['center']==pytest.approx([0,-5])
    assert profile['start']==pytest.approx([-12,4])
    assert profile['end']==pytest.approx([12,4])
    assert profile['tip']==pytest.approx([0,20])
    assert section['minimum_wall_bound_mm']==1
    rect={'stock_length_mm':100,'source':'math witness','stations':[{'s_mm':s,'kind':'rectangular','width_mm':40,'height_mm':30,'wall_mm':1,'corner_radius_mm':4} for s in (0,100)]}
    section=resolve_tube(TubeOverride.model_validate(rect),[0,0,0],[100,0,0])['stations'][0]['section']
    assert section['area_mm2']==pytest.approx(40*30-(4-math.pi)*16-(38*28-(4-math.pi)*9))
    with pytest.raises(ValueError):
        FrameSpec(tube_overrides={'top_tube':{**aero,'stations':[dict(s_mm=s,kind='aero',width_mm=40,height_mm=40.1,wall_mm=1) for s in (0,100)]}})


def test_bend_radius_must_exceed_exact_rounded_rectangle_extent():
    from bikecraft.tubing import TubeOverride, resolve_tube
    # The 32 displayed vertices miss the true radial maximum between them.
    exact = math.hypot(25-4, 15-4)+4
    radius = 27.7
    assert 27.692740989 < radius < exact
    definition = TubeOverride(stock_length_mm=1000, source='independent radius witness',
        stations=[dict(s_mm=s, kind='rectangular', width_mm=50, height_mm=30,
                       wall_mm=1, corner_radius_mm=4) for s in (0,1000)],
        bends=[dict(fraction=.5, offset_mm=50, radius_mm=radius)])
    with pytest.raises(ValueError, match='radius'):
        resolve_tube(definition,[0,0,0],[300,0,0])
    # The host must enforce the same bound on a frame member.
    doc=from_geometry(FrameSpec()).model_dump(mode='json')
    with pytest.raises(NativeCoreError, match='radius'):
        run('project.geometry',{'document':doc,'changes':{'tube_overrides':{'seat_tube':definition.model_dump(mode='json')}}})


def test_reference_clears_last_override_in_atomic_edit():
    document=from_geometry(FrameSpec(tube_overrides={'top_tube':stock()}))
    updated=apply_project_changes(document,{'tube_overrides':{}},{})
    assert updated.geometry.tube_overrides == {}
    assert 'tube_overrides' not in updated.model_dump(mode='json')['geometry']
