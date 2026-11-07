import json
import os
from pathlib import Path

import pytest

from bikecraft import native_runtime, reference_engine
from bikecraft.accessories import dot
from bikecraft.geometry import sub


@pytest.fixture(params=[reference_engine.execute, native_runtime.execute], ids=['reference', 'native'])
def core(request):
    def call(operation, payload, error=None):
        response = request.param({'contract_version': 1, 'operation': operation, 'payload': payload})
        if error:
            assert not response['ok'] and error in response['errors'][0]['message'], response
        else:
            assert response['ok'], response
            return response['result']
    return call


def edit(core, document, changes, error=None):
    payload = {'document': document, 'changes': changes}
    if error is not None:
        return core('assembly.cargo', payload, error)
    return core('assembly.cargo', payload)['document']


def solve(core, document):
    return core('assembly.solve', {'document': document})


def test_generated_bag_clearance(core):
    frame = core('project.new', {'preset':'road'})['document']
    document = edit(core, frame, {'frame_bag':{}})
    bag = solve(core, document)['cargo']['frame_bag']
    row = bag['clearance']['down_tube']
    assert row['basis'] == 'finite_cylinder'
    assert row['lower_mm'] <= 12 <= row['upper_mm']
    assert all(value['status'] == 'separated' for value in bag['clearance'].values())
    assert bag['placement'] == 'inside_reference'
    lowered = edit(core, document, {'frame_bag':{'offset_z_mm':-24}})
    assert solve(core, lowered)['cargo']['frame_bag']['clearance']['down_tube']['status'] == 'overlap'
    changed = core('project.geometry', {'document': document, 'changes':{'reach':410}})['document']
    after = solve(core, changed)['cargo']['frame_bag']
    assert after['primitives'][0]['outline_mm'] != bag['primitives'][0]['outline_mm']
    assert changed['cargo'] == document['cargo']


def test_custom_bag_and_bottles(core):
    frame = core('project.new', {'preset':'road'})['document']
    frame = core('assembly.accessories', {'document':frame, 'mounts':[{'id':'main','tube':'down_tube'}]})['document']
    outline = [[75,145],[145,275],[-10,280]]
    document = edit(core, frame, {'frame_bag':{'outline_mm':outline}})
    bag = solve(core, document)['cargo']['frame_bag']
    assert bag['outline_basis'] == 'custom'
    assert bag['primitives'][0]['outline_mm'] == outline
    assert 'main_bottle' in bag['clearance']
    assert bag['clearance']['main_bottle']['status'] == 'overlap'
    edited = edit(core, document, {'frame_bag':{'offset_x_mm':-300}})
    assert solve(core, edited)['cargo']['frame_bag']['placement'] == 'extends_beyond_reference'
    edit(core, document, {'frame_bag':{'outline_mm':[[0,0],[5,5],[5,0],[0,5]]}}, error='strictly convex')
    reset = edit(core, document, {'frame_bag':{'outline_mm':None}})
    assert solve(core, reset)['cargo']['frame_bag']['outline_basis'] == 'generated'


def test_rack_load_coverage_and_dependency(core):
    frame = core('project.new', {'preset':'road'})['document']
    edit(core, frame, {'rack_load':{}}, error='requires a configured rear rack')
    rack = core('assembly.rack', {'document':frame,'changes':{'deck_pitch_deg':8}})['document']
    rack = core('assembly.fenders', {'document':rack,'changes':{'rear':{}}})['document']
    doc = edit(core, rack, {'rack_load':{'length_mm':200,'width_mm':100,'offset_mm':100}})
    result = solve(core, doc)
    load = result['cargo']['rack_load']
    assert load['support'] == 'overhang'
    assert load['deck_coverage_fraction'] == pytest.approx(.75)
    assert set(load['clearance']) == {'rear_fender','rear_tire'}
    box = load['primitives'][0]
    deck = result['rack']['primitives'][0]
    delta = sub(box['center_mm'], deck['center_mm'])
    assert dot(delta, deck['z_axis']) == pytest.approx((6+120)/2)
    assert dot(delta, deck['x_axis']) == pytest.approx(100)
    core('assembly.rack', {'document':doc,'changes':None}, error='requires a configured rear rack')
    off = edit(core, doc, {'rack_load':{'offset_mm':350}})
    assert solve(core, off)['cargo']['rack_load']['support'] == 'no_contact'
    assert 'cargo' not in edit(core, off, {'rack_load':None})
    low_rack = core('assembly.rack', {'document':rack,'changes':{'deck_pitch_deg':0,'deck_height_mm':342}})['document']
    low_load = edit(core, low_rack, {'rack_load':{}})
    clearance = solve(core, low_load)['cargo']['rack_load']['clearance']
    assert clearance['rear_tire']['status'] == 'separated'
    assert clearance['rear_fender']['status'] == 'overlap'



def test_curved_stock_reports_bounded_sections(core):
    frame = core('project.new', {'preset':'gravel'})['document']
    frame = core('project.geometry', {'document':frame, 'changes':{'seat_bend_offset':16}})['document']
    document = edit(core, frame, {'frame_bag':{}})
    seat = solve(core, document)['cargo']['frame_bag']['clearance']['seat_tube']
    assert seat['basis'] == 'section_envelope'
    assert seat['lower_mm'] < seat['upper_mm']


def test_pannier_mount_symmetry_and_dependency(core):
    frame = core('project.new', {'preset':'road'})['document']
    edit(core, frame, {'pannier_left':{}}, error='requires a configured rear rack')
    rack = core('assembly.rack', {'document':frame, 'changes':{'deck_pitch_deg':12}})['document']
    rack = core('assembly.fenders', {'document':rack, 'changes':{'rear':{}}})['document']
    doc = edit(core, rack, {'pannier_left':{}, 'pannier_right':{}})
    result = solve(core, doc)
    left, right = (result['cargo'][f'pannier_{side}'] for side in ('left','right'))
    assert left['inner_y_mm'] == -right['inner_y_mm'] == 74.5
    assert set(left['clearance']) == {'rear_tire','rear_fender'}
    assert left['shoe_sweep'] == right['shoe_sweep'] == {'status':'not_evaluated','basis':'missing_shoe'}
    left_box = left['primitives'][0]
    right_box = right['primitives'][0]
    x, y, z = left_box['center_mm']
    assert right_box['center_mm'] == pytest.approx([x,-y,z])
    deck = result['rack']['primitives'][0]
    delta = sub(left_box['center_mm'], deck['center_mm'])
    assert dot(delta, deck['x_axis']) == pytest.approx(-15)
    assert dot(delta, deck['z_axis']) == pytest.approx(3 - 25 - 150)
    core('assembly.rack', {'document':doc, 'changes':None}, error='requires a configured rear rack')
    remaining = edit(core, doc, {'pannier_left':None})
    assert 'pannier_left' not in remaining['cargo']
    assert remaining['cargo']['pannier_right'] == doc['cargo']['pannier_right']
    packed = edit(core, doc, {'rack_load':{}, 'pannier_right':{'drop_mm':-35, 'rail_gap_mm':-30}})
    bag = solve(core, packed)['cargo']['pannier_right']
    assert bag['clearance']['rack_load']['status'] == 'overlap'


def test_pannier_full_crank_sweep_and_phase_invariance(core):
    from bikecraft.cargo import box_distance
    from bikecraft.steering import prism_clearance

    frame = core('project.new', {'preset':'road'})['document']
    rack = core('assembly.rack', {'document':frame, 'changes':{}})['document']
    drive = core('assembly.drivetrain', {'document':rack, 'changes':{
        'crank_length_mm':170, 'q_factor_mm':150, 'pedal_fit':{'right':{'length_mm':280,'width_mm':98}}}})['document']
    doc = edit(core, drive, {'pannier_right':{'offset_mm':65},'pannier_left':{}})
    solved = solve(core, doc)
    right = solved['cargo']['pannier_right']
    result = right['shoe_sweep']
    assert solved['cargo']['pannier_left']['shoe_sweep']['status'] == 'not_evaluated'
    assert result['status'] == 'overlap'
    assert 100 < result['witness_angle_deg'] < 190 and result['upper_mm'] < 0
    box = right['primitives'][0]
    axes = [box[f'{axis}_axis'] for axis in 'xyz']
    shoe = next(p for p in solved['drivetrain']['primitives'] if p['id'] == 'shoe_right')
    at_zero = prism_clearance(shoe, lambda p: box_distance(p, box['center_mm'], axes, box['dimensions_mm']), .5)
    assert at_zero['status'] == 'separated'

    moved_crank = core('assembly.drivetrain', {'document':doc, 'changes':{'crank_phase_deg':175}})['document']
    after = solve(core, moved_crank)['cargo']['pannier_right']['shoe_sweep']
    assert after['status'] == result['status']
    for key in ('lower_mm','upper_mm','witness_angle_deg'):
        assert after[key] == pytest.approx(result[key], abs=1e-6)
    moved_bag = edit(core, doc, {'pannier_right':{'rail_gap_mm':120}})
    positive = solve(core, moved_bag)['cargo']['pannier_right']['shoe_sweep']
    assert positive['status'] == 'separated' and positive['lower_mm'] > 0


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
async def test_cargo_solidcraft_and_step(tmp_path):
    from bikecraft.assembly import AssemblyDocument
    from bikecraft.solidcraft import build_assembly

    frame = native_runtime.run('project.new', {'preset':'road'})['document']
    frame = native_runtime.run('assembly.rack', {'document':frame, 'changes':{'deck_pitch_deg':7}})['document']
    doc = edit(native_runtime.run, frame, {'frame_bag':{},'rack_load':{},'pannier_left':{},'pannier_right':{}})
    for view in ('side','top'):
        svg = native_runtime.preview(doc, view)['svg']
        assert all(f'data-cargo="{part}"' in svg for part in ('frame_bag','rack_load','pannier_left','pannier_right'))
    result = await build_assembly(AssemblyDocument.model_validate(doc), root=tmp_path)
    folder = Path(result['directory'])
    checks = json.loads((folder / 'validation.json').read_text())
    assert {c['body'] for c in checks['cargo_checks']} == {'cargo_frame_bag','cargo_rack_load','cargo_pannier_left','cargo_pannier_right'}
    assert all(row['passed'] for row in checks['cargo_checks'])
    assert all(row['passed'] and row['closed'] for row in checks['step_roundtrip']['body_checks'])
