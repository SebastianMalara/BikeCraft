import json
import math
import os
from pathlib import Path

import pytest

from bikecraft import native_runtime, reference_engine
from bikecraft.assembly import AssemblyDocument
from bikecraft.solidcraft import build_assembly


def reference_run(operation, payload):
    response = reference_engine.execute({'contract_version': 1, 'operation': operation, 'payload': payload})
    if not response['ok']:
        raise ValueError(response['errors'])
    return response['result']


@pytest.fixture(params=[reference_run, native_runtime.run], ids=['reference', 'native'])
def core(request):
    return request.param


def mounted(core, changes):
    frame = core('project.new', {'preset': 'gravel'})['document']
    return core('assembly.drivetrain', {'document': frame, 'changes': changes})['document']


def drive(core, doc):
    return core('assembly.solve', {'document': doc})['drivetrain']


def test_independent_contact_and_reference_datums(core):
    document = mounted(core, {'pedal_width_mm': 80, 'crank_phase_deg': 90,
        'pedal_fit': {'right': {'length_mm': 280, 'fore_aft_mm': 100, 'lateral_offset_mm': 6,
                                'pitch_deg': 30, 'yaw_deg': 0, 'cleat_stack_mm': 8},
                      'left': {'mounting': 'platform', 'fore_aft_reference': 'heel', 'fore_aft_mm': 170}}})
    solved = drive(core, document)
    feet = solved['pedal_fit']['feet']
    right = feet['right']
    assert right['pedal_axis_point_mm'] == pytest.approx([0, -121, 170], abs=1e-8)
    assert right['pedal_contact_mm'] == pytest.approx([0, -121, 179])
    assert right['sole_reference_mm'] == pytest.approx([-4, -121, 179 + 4*math.sqrt(3)])
    assert right['toe_mm'] == pytest.approx([-4 + 50*math.sqrt(3), -121, 229 + 4*math.sqrt(3)])
    assert math.dist(right['heel_mm'], right['toe_mm']) == pytest.approx(280)
    assert (right['axle_to_toe_mm'], right['axle_to_heel_mm']) == (100, 180)
    assert feet['left']['sole_reference_mm'] == pytest.approx([0, 115, -161])
    parts = {item['id']: item for item in solved['primitives']}
    assert 'cleat_left' not in parts and parts['cleat_right']['dimensions_mm'][-1] == 8

    settings = document['drivetrain']['pedal_fit']
    update = {**settings, 'left': {**settings['left'], 'length_mm': 290}}
    edited = core('project.geometry', {'document': document,
        'drivetrain_changes': {'pedal_fit': update, 'crank_phase_deg': 0}})['document']
    revised = drive(core, edited)['pedal_fit']['feet']
    assert revised['left']['axle_to_heel_mm'] == 170 and revised['left']['axle_to_toe_mm'] == 120
    assert revised['right']['pedal_axis_point_mm'] == pytest.approx([170, -121, 0])
    assert core('document.normalize', {'document': edited})['document'] == edited


def test_mirrored_yaw_legacy_and_validation(core):
    plain = mounted(core, {})
    assert 'pedal_fit' not in plain['drivetrain']
    assert 'pedal_fit' not in drive(core, plain)
    document = mounted(core, {'pedal_fit': {'left': {'yaw_deg': 15}, 'right': {'yaw_deg': 15}}})
    solved = drive(core, document)
    feet = solved['pedal_fit']['feet']
    assert feet['left']['toe_mm'][1] == pytest.approx(120 + 95*math.sin(math.pi/12))
    assert feet['right']['toe_mm'][1] == pytest.approx(-feet['left']['toe_mm'][1])
    for bad in ({'left': {'fore_aft_mm': 270}}, {'right': {'cleat_width_mm': True}},
                {'right': {'pitch_deg': 90}}, {'left': {'mounting': 'unknown'}}):
        with pytest.raises(ValueError):
            mounted(core, {'pedal_fit': bad})
    cleared = core('project.geometry', {'document': document,
        'drivetrain_changes': {'pedal_fit': None}})['document']
    assert 'pedal_fit' not in cleared['drivetrain']
    assert drive(core, cleared)['primitives'] == drive(core, plain)['primitives']


def test_shoes_are_projected_from_the_same_outline():
    document = mounted(native_runtime.run, {'pedal_fit': {'right': {'pitch_deg': 12, 'yaw_deg': 9}}})
    for view in ('side', 'top'):
        svg = native_runtime.preview(document, view)['svg']
        assert 'data-drivetrain="pedals" data-drivetrain-part="shoe_right"><polygon' in svg
    shoe = next(p for p in drive(native_runtime.run, document)['primitives'] if p['id'] == 'shoe_right')
    assert len(shoe['outline_mm']) == 18
    assert min(x for x, _ in shoe['outline_mm']) == -175
    assert max(x for x, _ in shoe['outline_mm']) == 95
    assert max(y for _, y in shoe['outline_mm']) == 50


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
async def test_shoe_and_cleat_solidcraft_and_step(tmp_path):
    doc = mounted(native_runtime.run, {'pedal_fit': {
        'left': {'mounting': 'platform', 'pitch_deg': -9},
        'right': {'yaw_deg': 12, 'pitch_deg': 19},
    }})
    build = await build_assembly(AssemblyDocument.model_validate(doc), root=tmp_path)
    checks = json.loads((Path(build['directory']) / 'validation.json').read_text())['drivetrain_checks']
    gear = [check for check in checks if check['body'].startswith(('drivetrain_shoe_', 'drivetrain_cleat_'))]
    assert len(gear) == 3 and all(check['passed'] for check in gear)
    assert Path(build['step']).read_text().startswith('ISO-10303-21')
