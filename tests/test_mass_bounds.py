"""Independent sample witnesses for conservative mass/COM/reaction bounds."""
import math
import random

import pytest
from bikecraft.assembly import add_mass_properties, load_project, resolve_assembly
from bikecraft.project_edits import apply_project_changes
from bikecraft.specifications import from_geometry
from bikecraft.models import FrameSpec


def record(mass, center, basis='declared'):
    return {'basis':basis,'source':'Synthetic test values, not a physical measurement',
            'mass_g':mass,'mass_uncertainty_g':mass*.1,
            'center_mm':center,'center_basis':'assumed','center_source':'Synthetic coordinate witness',
            'center_uncertainty_mm':[20,10,30]}


def fixture(front_height=None):
    seed=add_mass_properties(from_geometry(FrameSpec()))
    if front_height is not None:
        payload=seed.model_dump(mode="json")
        payload["wheels"]["front"]["tire_height_mm"]=front_height
        seed=load_project(payload)
    records={'frame':record(2000,[40,0,350]),
             'front_wheel':record(1200,[580,0,80]),
             'rear_wheel':record(1800,[-400,0,80],'measured')}
    return apply_project_changes(seed,{}, {},mass_properties_changes={'components':records}),records


@pytest.mark.parametrize("front_height", [None, 60])
def test_sampled_mass_center_and_static_forces_stay_inside_conservative_bounds(front_height):
    document,records=fixture(front_height)
    solved=resolve_assembly(document); report=solved['mass_properties']
    group=report['groups']['combined']; ground=report['ground_loads']; geometry=solved['geometry']
    assert group['mass_g']==5000
    assert group['mass_interval_g']==pytest.approx([4500,5500])
    assert group['basis_subtotals_g']=={'measured':1800,'declared':3200,'calculated':0}
    assert group['center_of_mass_mm']==pytest.approx([11.2,0,188])
    assert group['assumed_center_count']==3
    assert ground['front_load_N']+ground['rear_load_N']==pytest.approx(49.03325)
    theta=math.radians(geometry['ground_pitch_deg'])
    c,s=math.cos(theta),math.sin(theta)
    back=geometry['points']['rear_axle']; front=geometry['points']['front_axle']
    xr=back[0]*c-back[2]*s; xf=front[0]*c-front[2]*s
    rng=random.Random(1515)
    for _ in range(100):
        samples=[]
        for row in records.values():
            mass=row['mass_g']+rng.uniform(-row['mass_uncertainty_g'],row['mass_uncertainty_g'])
            center=[v+rng.uniform(-u,u) for v,u in zip(row['center_mm'],row['center_uncertainty_mm'])]
            samples.append((mass,center))
        total=sum(m for m,_ in samples)
        center=[sum(m*p[i] for m,p in samples)/total for i in range(3)]
        for value,(lo,hi) in zip(center,group['center_of_mass_interval_mm']):
            assert lo-1e-9 <= value <= hi+1e-9
        # Sum individual moments about the rear contact, independently of the
        # report's aggregate-COM calculation and interval operations.
        ff=sum(m*.00980665*((p[0]*c-p[2]*s)-xr)/(xf-xr) for m,p in samples)
        fr=total*.00980665-ff
        for value,key in [(ff,'front_load_interval_N'),(fr,'rear_load_interval_N')]:
            lo,hi=ground[key]; assert lo-1e-9<=value<=hi+1e-9


def test_zero_lower_mass_bound_keeps_nominal_center_but_has_no_finite_center_bounds():
    document,records=fixture()
    for row in records.values(): row['mass_uncertainty_g']=row['mass_g']
    edited=apply_project_changes(document,{}, {},mass_properties_changes={'components':records})
    report=resolve_assembly(edited)['mass_properties']; group=report['groups']['combined']
    assert group['mass_interval_g']==pytest.approx([0,10000])
    assert group['center_of_mass_mm']==pytest.approx([11.2,0,188])
    assert group['center_of_mass_interval_mm'] is None
    assert report['ground_loads']['front_load_interval_N'] is None


def test_outside_support_is_reported_without_clamping_reactions():
    document,records=fixture()
    for row in records.values(): row['center_mm']=[10000,0,0]
    edited=apply_project_changes(document,{}, {},mass_properties_changes={'components':records})
    loads=resolve_assembly(edited)['mass_properties']['ground_loads']
    assert loads['outside_support'] and loads['rear_load_N']<0
    assert loads['front_load_N']+loads['rear_load_N']==pytest.approx(49.03325)
