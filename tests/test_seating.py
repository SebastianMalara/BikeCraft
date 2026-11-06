"""Independent seating geometry and atomic transaction witnesses."""
import copy
import math
from pathlib import Path
import json
import pytest
from pydantic import ValidationError
from bikecraft.assembly import add_seating, resolve_assembly, load_project
from bikecraft.project_edits import apply_project_changes
from bikecraft.seating import SeatingSpec


def bent():
    return load_project(json.loads(Path('tests/fixtures/core_contract/v1/bent_seat.json').read_text()))


def test_seating_upper_tangent_and_reference():
    assembly = add_seating(bent())
    solved = resolve_assembly(assembly)
    seat = solved['seating']
    top = solved['geometry']['points']['seat_top']
    bend = solved['geometry']['seat_path'][1]
    delta = [a-b for a,b in zip(top,bend)]
    axis = [v / math.dist(top,bend) for v in delta]
    assert seat['datums']['seat_axis'] == pytest.approx(axis, abs=1e-12)
    spec=assembly.seating
    expected = [top[0]+axis[0]*spec.exposed_length_mm-spec.post_setback_mm,
                0,top[2]+axis[2]*spec.exposed_length_mm+spec.rail_to_top_mm]
    assert seat['datums']['saddle_reference'] == pytest.approx(expected, abs=1e-9)
    assert seat['metrics']['saddle_height_mm'] == pytest.approx(math.dist([0,0,0],expected))
    assert seat['metrics']['saddle_vertical_mm'] == pytest.approx(expected[2])
    assert seat['metrics']['saddle_setback_mm'] == pytest.approx(-expected[0])
    assert seat['metrics']['available_insertion'] == 'unknown'
    assert seat['metrics']['nominal_seat_bore_mm'] == pytest.approx(assembly.frame.geometry.seat_od-2*assembly.frame.geometry.seat_wall)


def test_seating_validation_and_atomic_edits():
    original=add_seating(bent()); snapshot=copy.deepcopy(original.model_dump())
    with pytest.raises(ValidationError):
        apply_project_changes(original, {}, {}, seating_changes={'insertion_mm':40})
    assert original.model_dump()==snapshot
    with pytest.raises(ValidationError): SeatingSpec(post_kind='dropper',dropper_travel_mm=100,dropper_compression_mm=101)
    with pytest.raises(ValidationError): SeatingSpec(post_kind='rigid',dropper_travel_mm=1)
    with pytest.raises(ValidationError): SeatingSpec(post_kind='dropper',exposed_length_mm=50,dropper_travel_mm=41)
    lowered=apply_project_changes(original, {}, {}, seating_changes={'post_kind':'dropper','dropper_travel_mm':100,'dropper_compression_mm':35,'free_insertion_depth_mm':115})
    a=resolve_assembly(original)['seating']; b=resolve_assembly(lowered)['seating']
    assert math.dist(a['datums']['saddle_top'],b['datums']['saddle_top']) == pytest.approx(35)
    assert b['metrics']['available_insertion']=='exceeds'
    assert {p['id'] for p in b['primitives']} >= {'seatpost_body','seatpost_sliding','saddle'}
    fitted=apply_project_changes(lowered, {}, {}, seating_changes={'free_insertion_depth_mm':120})
    assert resolve_assembly(fitted)['seating']['metrics']['available_insertion']=='fits'


def test_locked_frame_allows_seating_alone_but_rejects_mixed_transaction():
    assembly = add_seating(bent())
    data = assembly.model_dump(mode='json')
    data['frame']['constraints']['frame_locked'] = True
    locked = load_project(data)
    before = copy.deepcopy(locked.model_dump(mode='json'))
    changed = apply_project_changes(locked, {}, {}, seating_changes={'saddle_fore_aft_mm': 15})
    assert changed.seating.saddle_fore_aft_mm == 15
    assert changed.frame == locked.frame
    with pytest.raises(ValueError):
        apply_project_changes(locked, {'reach':locked.frame.geometry.reach + 5}, {}, seating_changes={'saddle_fore_aft_mm': 15})
    assert locked.model_dump(mode='json') == before


@pytest.mark.parametrize('value', [True, False, 'nan', 'inf', '-inf', 'not-a-number'])
def test_seating_rejects_invalid_numbers(value):
    with pytest.raises(ValidationError):
        SeatingSpec(post_setback_mm=value)


def test_seating_roundtrip_normalization_and_frame_only_compare():
    from bikecraft.reference_engine import execute
    assembly = add_seating(bent())
    payload = assembly.model_dump(mode='json')
    assert load_project(payload).model_dump(mode='json') == payload
    normalized = execute({'contract_version':1, 'operation':'document.normalize',
                          'payload':{'document':payload}})
    assert normalized['ok'] and normalized['result']['document'] == payload
    response = execute({'contract_version':1, 'operation':'document.compare',
                        'payload':{'before':payload,'after':payload}})
    assert not response['ok'] and response['errors']


@pytest.mark.parametrize('tilt', [-12, 12])
def test_signed_tilt_and_fully_compressed_topology(tilt):
    assembly=add_seating(bent())
    full=apply_project_changes(assembly, {}, {}, seating_changes={
        'post_kind':'dropper', 'dropper_travel_mm':100, 'dropper_compression_mm':100,
        'saddle_tilt_deg':tilt, 'saddle_fore_aft_mm':30, 'insertion_mm':80})
    result=resolve_assembly(full)['seating']
    shape=next(p for p in result['primitives'] if p['id']=='saddle')
    reference=result['datums']['saddle_reference']
    assert reference == pytest.approx(shape['origin_mm'])
    middle = min(shape['sections'], key=lambda section: abs(section['x_mm']))
    assert middle['x_mm'] == 0
    assert middle['top_mm'] == 0
    assert shape['x_axis'][2] == pytest.approx(math.sin(math.radians(tilt)))
    assert all(math.dist(p['start_mm'],p['end_mm']) > 1e-9 for p in result['primitives'] if p['kind']=='cylinder')
    assert 'seatpost_sliding' not in {p['id'] for p in result['primitives']}


def test_saddle_shell_dimensions_taper_and_rail_symmetry():
    assembly=add_seating(bent())
    seating=resolve_assembly(assembly)['seating']
    spec=assembly.seating
    by_id={p['id']:p for p in seating['primitives']}
    shell=by_id['saddle']; sections=shell['sections']
    assert shell['kind']=='saddle_shell' and len(sections)==49
    assert sections[0]['x_mm'] == pytest.approx(-spec.saddle_length_mm/2)
    assert sections[-1]['x_mm'] == pytest.approx(spec.saddle_length_mm/2)
    assert max(s['half_width_mm']*2 for s in sections) == pytest.approx(spec.saddle_width_mm)
    assert max(s['top_mm']-s['bottom_mm'] for s in sections) == pytest.approx(spec.saddle_thickness_mm)
    at = lambda fraction: min(sections, key=lambda section: abs(section['x_mm']/spec.saddle_length_mm-fraction))
    rear, middle, front=at(-.32), at(0), at(.40)
    assert rear['half_width_mm'] > middle['half_width_mm'] > front['half_width_mm']
    assert rear['top_mm'] > middle['top_mm']
    assert front['top_mm']-front['bottom_mm'] < rear['top_mm']-rear['bottom_mm']
    assert all(0 < s['half_width_mm'] <= spec.saddle_width_mm/2 for s in sections)
    assert all(0 < s['top_mm']-s['bottom_mm'] <= spec.saddle_thickness_mm+1e-9 for s in sections)
    for segment in (*(f'rear_{i}' for i in range(4)), 'level', *(f'front_{i}' for i in range(4)), 'clamp'):
        left=by_id['saddle_rail_left_'+segment];right=by_id['saddle_rail_right_'+segment]
        for endpoint in ('start_mm','end_mm'):
            assert left[endpoint][0] == pytest.approx(right[endpoint][0])
            assert left[endpoint][1] == pytest.approx(-right[endpoint][1])
            assert left[endpoint][2] == pytest.approx(right[endpoint][2])
        if segment=='clamp': assert left['start_mm'] == pytest.approx(seating['datums']['clamp'])
    for side in ('left','right'):
        level=by_id['saddle_rail_'+side+'_level']
        axis=shell['x_axis']; delta=[b-a for a,b in zip(level['start_mm'],level['end_mm'])]
        assert math.dist(delta,[v*sum(a*b for a,b in zip(delta,axis)) for v in axis]) < 1e-9
        assert by_id['saddle_rail_'+side+'_rear_3']['end_mm'] == pytest.approx(level['start_mm'])
        assert by_id['saddle_rail_'+side+'_front_0']['start_mm'] == pytest.approx(level['end_mm'])
    # Rail end points lie on the shell's elliptical lower surface.
    for segment, fraction, endpoint in [('rear_0',-.32,'start_mm'),('front_3',.40,'end_mm')]:
        p=by_id['saddle_rail_left_'+segment][endpoint]; sec=at(fraction)
        dx=[p[i]-shell['origin_mm'][i] for i in range(3)]
        x=sum(a*b for a,b in zip(dx,shell['x_axis']))
        y=sum(a*b for a,b in zip(dx,shell['y_axis']))
        z=sum(a*b for a,b in zip(dx,shell['z_axis']))
        mid=(sec['top_mm']+sec['bottom_mm'])/2; radius=(sec['top_mm']-sec['bottom_mm'])/2
        assert x == pytest.approx(sec['x_mm'])
        assert (y/sec['half_width_mm'])**2 + ((z-mid)/radius)**2 == pytest.approx(1.)
        assert z < mid


@pytest.mark.parametrize('thickness', [24,40])
def test_saddle_profile_has_raised_rear_shallow_dip_and_rounded_nose(thickness):
    doc=apply_project_changes(add_seating(bent()),{}, {},seating_changes={'saddle_thickness_mm':thickness})
    result=resolve_assembly(doc)['seating']
    shell=next(item for item in result['primitives'] if item['id']=='saddle')
    sections=shell['sections']; length=shell['length_mm']
    at=lambda x:min(sections,key=lambda section:abs(section['x_mm']/length-x))
    assert at(-.42)['top_mm'] > at(-.50)['top_mm']
    assert at(-.42)['top_mm'] >= .35*thickness
    assert at(-.32)['top_mm'] > at(0)['top_mm'] == 0
    assert at(.22)['top_mm'] < at(0)['top_mm']
    assert at(.48)['top_mm'] > at(.50)['top_mm']
    assert max(x['top_mm']-x['bottom_mm'] for x in sections)==pytest.approx(thickness)
    assert shell['origin_mm'] == pytest.approx(result['datums']['saddle_reference'])
