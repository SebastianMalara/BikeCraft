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


SUPPORT_UNCERTAINTY = {
    'front_axle_xz_mm':[3,8], 'rear_axle_xz_mm':[2,5],
    'front_radius_mm':12, 'rear_radius_mm':7, 'source':'Synthetic tolerance witness',
}


def test_uncertain_tangent_and_reactions_bound_independent_samples():
    document, records = fixture(front_height=60)
    baseline = resolve_assembly(document)['mass_properties']['ground_loads']
    edited = apply_project_changes(document, {}, {}, mass_properties_changes={
        'ground_uncertainty':SUPPORT_UNCERTAINTY,
    })
    solved = resolve_assembly(edited)
    report = solved['mass_properties']
    support = report['ground_support']
    assert support['status'] == 'bounded' and support['reason'] is None
    loads = report['ground_loads']
    for side in ('front','rear'):
        assert loads[f'{side}_load_N'] == baseline[f'{side}_load_N']
        assert loads[f'{side}_load_interval_N'][0] < baseline[f'{side}_load_interval_N'][0]
        assert loads[f'{side}_load_interval_N'][1] > baseline[f'{side}_load_interval_N'][1]

    rng = random.Random(1516)
    geometry = solved['geometry']
    for _ in range(200):
        def sample_axle(side):
            x, _, z = geometry['points'][side+'_axle']
            ux, uz = SUPPORT_UNCERTAINTY[side+'_axle_xz_mm']
            return x+rng.uniform(-ux,ux), z+rng.uniform(-uz,uz)

        def sample_radius(side):
            wheel = getattr(edited.wheels,side)
            u = SUPPORT_UNCERTAINTY[side+'_radius_mm']
            return wheel.tire_bsd_mm/2+wheel.tire_height_mm+rng.uniform(-u,u)

        rear_x, rear_z = sample_axle('rear')
        front_x, front_z = sample_axle('front')
        dx, dz = front_x-rear_x, front_z-rear_z
        theta = math.asin((sample_radius('front')-sample_radius('rear'))/math.hypot(dx,dz))-math.atan2(dz,dx)
        cs, sn = math.cos(theta), math.sin(theta)
        wheelbase = dx*cs-dz*sn
        lo, hi = support['wheelbase_interval_mm']
        assert lo <= wheelbase <= hi
        total_g = front_n = 0
        for row in records.values():
            u = row['mass_uncertainty_g']
            mass_g = row['mass_g']+rng.uniform(-u,u)
            x, _, z = [value+rng.uniform(-delta,delta) for value,delta in zip(
                row['center_mm'],row['center_uncertainty_mm'])]
            front_n += mass_g*.00980665*((x-rear_x)*cs-(z-rear_z)*sn)/wheelbase
            total_g += mass_g
        for side, value in (('front',front_n),('rear',total_g*.00980665-front_n)):
            lo, hi = loads[f'{side}_load_interval_N']
            assert lo <= value <= hi


def test_invalid_ground_range_keeps_nominal_and_can_be_removed():
    document, _ = fixture()
    baseline = resolve_assembly(document)['mass_properties']
    changed = apply_project_changes(document, {}, {}, mass_properties_changes={
        'ground_uncertainty':{**SUPPORT_UNCERTAINTY,'front_radius_mm':500},
    })
    report = resolve_assembly(changed)['mass_properties']
    assert report['ground_support']['reason'] == 'possible_nonpositive_radius'
    assert report['ground_support']['status'] == 'indeterminate'
    assert report['ground_support']['wheelbase_interval_mm'] is None
    assert report['ground_loads']['front_load_N'] == baseline['ground_loads']['front_load_N']
    assert report['ground_loads']['front_load_interval_N'] is None
    assert report['ground_loads']['rear_load_interval_N'] is None
    restored = apply_project_changes(changed, {}, {}, mass_properties_changes={'ground_uncertainty':None})
    assert 'ground_uncertainty' not in restored.model_dump(mode='json')['mass_properties']
    assert resolve_assembly(restored)['mass_properties'] == baseline
