"""Independent ground-plane and steering witnesses for unequal tire radii."""
import copy
import json
import math
from pathlib import Path
import pytest
from bikecraft.assembly import AssemblyDocument, resolve_assembly
from bikecraft.geometry import solve
from bikecraft.models import FrameSpec
from bikecraft.project_edits import apply_project_changes


def mixed_assembly():
    data=json.loads(Path('examples/albarda-custom-assembly.json').read_text())
    data['wheels']['front'].update(tire_label='29 x 2.2',tire_height_mm=55.88,tire_width_mm=55.88,
                                   tire_basis='assumed',measurement_reference=None)
    data['wheels']['rear'].update(tire_label='700 x 48',tire_height_mm=48,tire_width_mm=48,
                                  tire_basis='measured',measurement_reference='inflated fixture measurement')
    return AssemblyDocument.model_validate(data)


def witness(spec):
    h=math.radians(spec.head_angle); sa=math.radians(spec.seat_angle)
    rear_x=-math.sqrt(spec.chainstay**2-spec.bb_drop**2)
    axial=spec.head_length+spec.lower_headset_stack+math.sqrt(spec.fork_length**2-spec.fork_offset**2)
    front_x=spec.reach+axial*math.cos(h)+spec.fork_offset*math.sin(h)
    front_z=spec.stack-axial*math.sin(h)+spec.fork_offset*math.cos(h)
    rf=spec.front_bsd/2+spec.front_tire_height; rr=spec.rear_bsd/2+spec.rear_tire_height
    theta=math.asin((rf-rr)/math.hypot(front_x-rear_x,front_z-spec.bb_drop))-math.atan2(front_z-spec.bb_drop,front_x-rear_x)
    sn,cs=math.sin(theta),math.cos(theta)
    rotate=lambda x,z: (x*cs-z*sn,x*sn+z*cs)
    rear=rotate(rear_x,spec.bb_drop); front=rotate(front_x,front_z)
    ground_z=rear[1]-rr
    axis=rotate(-math.cos(h),math.sin(h))
    ht=rotate(spec.reach,spec.stack)
    axis_ground=ht[0]+axis[0]*(ground_z-ht[1])/axis[1]
    # The rear end of the top tube is below the seat tube cap, measured along
    # the upper straight leg (cap minus bend). For this fixture a 40 mm inset
    # gives 805.112876 mm of standover. Zero inset gives the old 824.274511 mm.
    cap_x = -spec.seat_length * math.cos(sa)
    cap_z = spec.seat_length * math.sin(sa)
    bend_x = -spec.seat_bend_height / math.tan(sa) + spec.seat_bend_offset
    upper_x = cap_x - bend_x
    upper_z = cap_z - spec.seat_bend_height
    upper_length = math.hypot(upper_x, upper_z)
    inset = spec.seat_joint_inset / upper_length
    start = rotate(cap_x - inset * upper_x, cap_z - inset * upper_z)
    end=rotate(spec.reach+spec.top_joint_inset*math.cos(h), spec.stack-spec.top_joint_inset*math.sin(h))
    dx,dz=end[0]-start[0],end[1]-start[1]
    return {'theta':theta,'ground_z':ground_z,'rear':rear,'front':front,
            'trail':axis_ground-front[0], 'head_angle':math.degrees(math.atan2(axis[1],-axis[0])),
            'top_mid_z':(start[1]+end[1])/2,'top_vertical_factor':abs(dx)/math.hypot(dx,dz)}


def test_mixed_wheels_ground_and_fork_witness():
    assembly=mixed_assembly(); before=copy.deepcopy(assembly.model_dump(mode='json'))
    result=resolve_assembly(assembly); g=result['geometry']; ground=result['ground']
    from bikecraft.assembly import effective_frame
    spec=effective_frame(assembly); expected=witness(spec)
    assert assembly.model_dump(mode='json') == before
    assert assembly.wheels.front.tire_basis == 'assumed'
    assert assembly.wheels.rear.tire_basis == 'measured'
    assert assembly.wheels.rear.measurement_reference == 'inflated fixture measurement'
    assert result['wheels']['front']['parameters']['tire_width_mm'] == pytest.approx(55.88)
    assert result['wheels']['rear']['parameters']['tire_width_mm'] == pytest.approx(48)
    assert max(r for _,r in result['wheels']['front']['profiles']['tire']) == pytest.approx(366.88)
    assert max(r for _,r in result['wheels']['rear']['profiles']['tire']) == pytest.approx(359)
    assert math.dist(g['points']['fork_crown'],g['points']['front_axle']) == pytest.approx(spec.fork_length)
    assert ground['pitch_deg'] == pytest.approx(math.degrees(expected['theta']),abs=1e-9)
    assert ground['contacts_xz_mm']['front'][1] == pytest.approx(0,abs=1e-9)
    assert ground['contacts_xz_mm']['rear'][1] == pytest.approx(0,abs=1e-9)
    assert ground['bb_height_mm'] == pytest.approx(-expected['ground_z'])
    assert ground['trail_mm'] == pytest.approx(expected['trail'])
    assert ground['effective_head_angle_deg'] == pytest.approx(expected['head_angle'])
    assert ground['front_center_ground_mm'] == pytest.approx(expected['front'][0])
    assert ground['rear_center_ground_mm'] == pytest.approx(-expected['rear'][0])
    assert ground['front_center_ground_mm']+ground['rear_center_ground_mm'] == pytest.approx(ground['wheelbase_mm'])
    assert ground['standover_mm'] == pytest.approx(expected['top_mid_z']-expected['ground_z']+g['tubes']['top_tube']['stock']['od']/2*expected['top_vertical_factor'])
    edited=apply_project_changes(assembly,{}, {'rear':{'tire_height_mm':49}})
    assert edited.wheels.rear.tire_basis == 'assumed' and edited.wheels.rear.measurement_reference is None


@pytest.mark.parametrize('head_angle, offset', [(72,45),(89,45),(46,98)])
def test_level_frame_trail_closed_form(head_angle, offset):
    head=math.radians(head_angle); fork_length=400; head_length=140; lower=12; drop=70
    axial=head_length+lower+math.sqrt(fork_length**2-offset**2)
    stack=drop+axial*math.sin(head)-offset*math.cos(head)
    spec=FrameSpec(head_angle=head_angle,head_length=head_length,lower_headset_stack=lower,
                   fork_length=fork_length,fork_offset=offset,bb_drop=drop,stack=stack,
                   front_bsd=622,rear_bsd=622,front_tire_height=39,rear_tire_height=39)
    result=solve(spec); ground=result['ground_metrics']
    assert result['ground_pitch_deg'] == pytest.approx(0, abs=1e-10)
    assert ground['effective_head_angle_deg'] == pytest.approx(head_angle, abs=1e-10)
    assert ground['trail_mm'] == pytest.approx((350*math.cos(head)-offset)/math.sin(head),abs=1e-8)
    if head_angle==72: assert ground['trail_mm'] == pytest.approx(66.400,abs=.01)
    if head_angle==89: assert ground['trail_mm'] < 0


def test_fork_axle_unknown_known_and_mismatch_are_explicit():
    from bikecraft.assembly import add_front_end
    without_fork=mixed_assembly()
    assert resolve_assembly(without_fork)['front_hub_fit'] == 'not_evaluated'
    legacy=add_front_end(without_fork)
    raw=legacy.model_dump(mode='json'); del raw['front_end']['fork_axle_diameter_mm']
    restored=AssemblyDocument.model_validate(raw)
    assert restored.front_end.fork_axle_diameter_mm is None
    assert resolve_assembly(restored)['front_hub_fit'] == 'matched_old_only'
    matched=apply_project_changes(restored,{}, {'front':{'axle_diameter_mm':12}},
                                  front_end_changes={'fork_axle_diameter_mm':12})
    assert resolve_assembly(matched)['front_hub_fit'] == 'matched_old_and_axle'
    before=copy.deepcopy(matched.model_dump(mode='json'))
    with pytest.raises(ValueError,match='axle diameter'):
        apply_project_changes(matched,{}, {},front_end_changes={'fork_axle_diameter_mm':15})
    assert matched.model_dump(mode='json') == before


@pytest.mark.parametrize(('mode','datum','prefix'), [
    ('saddle_xy','extended_saddle_reference','saddle'),
    ('clamp_xy','extended_clamp','clamp'),
])
def test_edit_seating_in_ground_coordinates_survives_reopen(mode, datum, prefix):
    from bikecraft.native_runtime import NativeCoreError, preview, run
    doc = run('assembly.seating', {'document':mixed_assembly().model_dump(mode='json')})['document']
    original = preview(doc)
    local_x, _, local_z = original['seating_setup_datums'][datum]
    x, _, z = original['seating']['datums'][datum]
    payload = {'document':doc,
               'seating_changes':{'position_control':{'mode':mode,'x_mm':local_x,'z_mm':local_z}},
               'ground_targets':{prefix+'_x':x+2,prefix+'_z':z}}
    changed = run('project.geometry', payload)['document']
    reopened = preview(json.loads(json.dumps(changed)))
    assert reopened['seating']['datums'][datum] == pytest.approx([x+2, 0, z], abs=1e-6)
    with pytest.raises(NativeCoreError):
        run('project.geometry', {**payload,'ground_targets':{prefix+'_x':10000}})
    assert preview(doc)['seating']['datums'][datum] == original['seating']['datums'][datum]
