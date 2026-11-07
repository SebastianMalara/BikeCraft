import copy
import json
import math
import os
from pathlib import Path

import pytest

from bikecraft import native_runtime, reference_engine
from bikecraft.assembly import AssemblyDocument
from bikecraft.rack import fender_distance
from bikecraft.solidcraft import build_assembly, compile_assembly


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


def set_rack(core, document, changes):
    return core('assembly.rack', {'document': document, 'changes': changes})['document']


def test_rack_deck_and_separate_tire_fender_clearance(core):
    frame = core('project.new', {'preset': 'road'})['document']
    doc = set_rack(core, frame, {})
    doc = core('assembly.fenders', {'document': doc, 'changes': {'rear': {}}})['document']
    solved = core('assembly.solve', {'document': doc})
    rack = solved['rack']
    axle = solved['wheels']['rear']['center_mm']
    pitch = math.radians(solved['geometry']['ground_pitch_deg'])
    dx, _, dz = [a - b for a, b in zip(rack['deck_center_mm'], axle)]
    assert dx * math.sin(pitch) + dz * math.cos(pitch) == pytest.approx(380)
    assert dx * math.cos(pitch) - dz * math.sin(pitch) == pytest.approx(-55)
    tire_radius = max(r for _, r in solved['wheels']['rear']['profiles']['tire'])
    deck = rack['clearance']['tire']['parts']['deck']
    assert deck['lower_mm'] <= 380 - 3 - tire_radius <= deck['upper_mm']
    assert all(row['status'] == 'separated' for row in rack['clearance'].values())
    assert rack['mount_basis'] == {'lower': 'axle_proxy', 'upper': 'legacy_seatstay_proxy'}
    lower = set_rack(core, doc, {'deck_height_mm': 348})
    lower_rack = core('assembly.solve', {'document': lower})['rack']
    assert lower_rack['clearance']['tire']['status'] == 'separated'
    assert lower_rack['clearance']['fender']['parts']['deck']['status'] == 'overlap'
    assert lower['fenders'] == doc['fenders']
    assert core('document.normalize', {'document': lower})['document'] == lower
    assert 'rack' not in set_rack(core, lower, None)


def test_rack_carrier_slider_and_mount_site(core):
    frame = core('project.new', {'preset': 'gravel'})['document']
    frame = core('project.rear_triangle', {'document': frame})['document']
    doc = set_rack(core, frame, {})
    settings = copy.deepcopy(doc['frame']['geometry']['rear_triangle'])
    settings['dropouts'].update(mode='slider', slider_min_mm=-5, slider_max_mm=5)
    original = core('project.geometry', {'document': doc, 'changes': {'rear_triangle': settings}})['document']
    before = core('assembly.solve', {'document': original})['rack']
    assert before['mount_basis'] == {'lower': 'dropout_carrier', 'upper': 'resolved_seatstays'}
    assert before['lower_plate_site']['status'] == 'inside_outline'

    settings['dropouts']['slider_position_mm'] = 3
    edited = core('project.geometry', {'document': original, 'changes': {'rear_triangle': settings}})['document']
    after = core('assembly.solve', {'document': edited})['rack']
    assert before['deck_center_mm'] == after['deck_center_mm']
    for side in ('left', 'drive'):
        assert [b - a for a, b in zip(before['anchors'][side]['lower_mm'], after['anchors'][side]['lower_mm'])] == pytest.approx([3, 0, 0])
        assert after['anchors'][side]['upper_mm'] != before['anchors'][side]['upper_mm']
    outside = set_rack(core, edited, {'lower_angle_deg': 90, 'lower_radius_mm': 25})
    assert core('assembly.solve', {'document': outside})['rack']['lower_plate_site']['status'] == 'outside_outline'
    in_slot = set_rack(core, edited, {'lower_radius_mm': 0})
    assert core('assembly.solve', {'document': in_slot})['rack']['lower_plate_site']['status'] == 'inside_axle_opening'
    wheel_relative = set_rack(core, edited, {'lower_reference': 'axle'})
    assert core('assembly.solve', {'document': wheel_relative})['rack']['lower_plate_site'] is None


def test_partial_fender_cap_distance():
    section = [(-2, 10), (2, 10), (2, 12), (-2, 12)]
    assert fender_distance([11, 0, -3], [0, 0, 0], section, 0, math.pi/2) == pytest.approx(3)
    assert fender_distance([-3, 3, 11], [0, 0, 0], section, 0, math.pi/2) == pytest.approx(math.sqrt(10))
    r = 11 / math.sqrt(2)
    assert fender_distance([r, 0, r], [0, 0, 0], section, 0, math.pi/2) == pytest.approx(-1)


def sample():
    frame = native_runtime.run('project.new', {'preset': 'road'})['document']
    return set_rack(native_runtime.run, frame, {'deck_pitch_deg': 4, 'deck_offset_mm': -70})


def test_rack_feeds_svg_cad_and_mass():
    doc = sample()
    for view in ('side', 'top'):
        assert 'data-rack-part="deck"' in native_runtime.preview(doc, view)['svg']
    plan = compile_assembly(AssemblyDocument.model_validate(doc))
    assert plan['assembly']['rack'] == native_runtime.preview(doc)['rack']
    assert 'rack_upper_left' in json.dumps(plan['commands'])
    inventory = plan['assembly']['mass_properties']['inventory']
    assert next(row for row in inventory if row['id'] == 'rear_rack')['status'] == 'missing'


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
async def test_rack_solidcraft_and_step(tmp_path):
    result = await build_assembly(AssemblyDocument.model_validate(sample()), root=tmp_path)
    validation = json.loads((Path(result['directory']) / 'validation.json').read_text())
    assert len(validation['rack_checks']) == 5
    assert all(row['passed'] for row in validation['rack_checks'])
    assert Path(result['step']).read_text().startswith('ISO-10303-21')
