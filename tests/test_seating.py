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


def test_seating_roundtrip_and_frame_only_contract():
    from bikecraft.reference_engine import execute
    assembly = add_seating(bent())
    payload = assembly.model_dump(mode='json')
    assert load_project(payload).model_dump(mode='json') == payload
    for operation, args in [('document.normalize', {'document':payload}),
                            ('document.compare', {'before':payload,'after':payload})]:
        response = execute({'contract_version':1,'operation':operation,'payload':args})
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
    expected=[shape['center_mm'][i]+shape['z_axis'][i]*shape['thickness_mm']/2 for i in range(3)]
    assert reference == pytest.approx(expected)
    assert shape['x_axis'][2] == pytest.approx(math.sin(math.radians(tilt)))
    assert all(math.dist(p['start_mm'],p['end_mm']) > 1e-9 for p in result['primitives'] if p['kind']=='cylinder')
    assert 'seatpost_sliding' not in {p['id'] for p in result['primitives']}
