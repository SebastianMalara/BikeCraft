import json
import math
import os
from pathlib import Path

import pytest

from bikecraft import native_runtime, reference_engine
from bikecraft.assembly import AssemblyDocument
from bikecraft.solidcraft import build_assembly, compile_assembly


@pytest.fixture(params=[reference_engine.execute, native_runtime.execute], ids=['reference', 'native'])
def core(request):
    def call(operation, payload, error=None):
        response = request.param({'contract_version': 1, 'operation': operation, 'payload': payload})
        if error:
            assert not response['ok'] and error in response['errors'][0]['message'], response
            return None
        assert response['ok'], response.get('errors', response)
        return response['result']
    return call


def test_disc_brakes_follow_slider_and_keep_nominal_pattern(core):
    frame = core('project.new', {'preset': 'gravel'})['document']
    frame = core('project.rear_triangle', {'document': frame})['document']
    doc = core('assembly.brakes', {'document': frame, 'changes': {
        'front': {'rotor_diameter_mm': 180, 'mount_family': 'post_mount'},
        'rear': {'rotor_inset_mm': 12, 'mount_family': 'is_mount', 'adapter': True}}})['document']
    config = doc['frame']['geometry']['rear_triangle']
    config['dropouts'].update(mode='slider', slider_min_mm=-5, slider_max_mm=5)
    doc = core('project.geometry', {'document': doc, 'changes': {'rear_triangle': config}})['document']
    solved = core('assembly.solve', {'document': doc})
    front, rear = solved['brakes']['sides']['front'], solved['brakes']['sides']['rear']
    for pattern, spacing in [(front, 74), (rear, 51)]:
        assert math.dist(*pattern['bolt_centers_mm']) == pytest.approx(spacing)
        assert pattern['bolt_spacing_mm'] == spacing
        assert pattern['pattern_source'] == 'SRAM GEN.0000000005232 Rev V, pp. 6–7'
        assert pattern['fit'] == 'not_evaluated'
    assert rear['rotor_center_mm'][1] == pytest.approx(doc['wheels']['rear']['hub_old_mm']/2 - 12)
    rotor = next(part for part in solved['brakes']['primitives'] if part['id'] == 'front_rotor')
    assert rotor['outer_radius_mm'] == 90
    assert rotor['inner_radius_mm'] == 76

    locked = core('project.geometry', {'document': doc, 'constraints': {'frame_locked': True}})['document']
    config['dropouts']['slider_position_mm'] = 3
    edited = core('project.geometry', {'document': locked, 'changes': {'rear_triangle': config}})['document']
    assert core('document.normalize', {'document': edited})['document'] == edited
    after = core('assembly.solve', {'document': edited})
    assert after['brakes']['sides']['front'] == front
    for field in ('rotor_center_mm', 'mount_center_mm'):
        x, y, z = rear[field]
        assert after['brakes']['sides']['rear'][field] == pytest.approx([x-3, y, z])


def test_disc_brake_side_edits_validate_atomically(core):
    frame = core('project.new', {'preset': 'road'})['document']
    doc = core('assembly.brakes', {'document': frame, 'changes': {'front': {'mount_family': 'flat_thru'}}})['document']
    assert doc['brakes']['rear'] is None
    core('assembly.brakes', {'document': doc, 'changes': {'front': None, 'rear': {'mount_family': 'flat_thru'}}},
         'fork mounting pattern')
    core('project.geometry', {'document': doc, 'wheel_changes': {'front': {'hub_old_mm': 65}},
        'brake_changes': {'front': {'rotor_inset_mm': 40}}}, 'left of the wheel center')
    assert core('assembly.solve', {'document': doc})['brakes']['sides']['front']['bolt_spacing_mm'] == 34
    cleared = core('assembly.brakes', {'document': doc, 'changes': {'front': None}})['document']
    assert 'brakes' not in cleared


def brake_document():
    frame = native_runtime.run('project.new', {'preset': 'gravel'})['document']
    cockpit = native_runtime.run('assembly.front_end', {'document': frame})['document']
    return native_runtime.run('assembly.brakes', {'document': cockpit})['document']


def test_disc_brakes_feed_drawing_cad_and_mass_inventory():
    raw = brake_document()
    preview = native_runtime.preview(raw)
    assert 'data-brake-part="front_rotor"' in preview['svg']
    assert 'data-brake-part="rear_caliper_bridge"' in native_runtime.preview(raw, 'top')['svg']
    plan = compile_assembly(AssemblyDocument.model_validate(raw))
    assert plan['assembly']['brakes'] == preview['brakes']
    commands = json.dumps(plan['commands'])
    assert 'brakes_front_rotor' in commands and 'brakes_rear_mount' in commands
    result = native_runtime.run('assembly.mass_properties', {'document': raw})
    inventory = native_runtime.run('assembly.solve', {'document': result['document']})['mass_properties']['inventory']
    assert {'front_brake', 'rear_brake'} <= {row['id'] for row in inventory}


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
async def test_disc_brake_solidcraft_build_and_step(tmp_path):
    document = AssemblyDocument.model_validate(brake_document())
    result = await build_assembly(document, root=tmp_path)
    validation = json.loads((Path(result['directory']) / 'validation.json').read_text())
    assert len(validation['brake_checks']) == 11
    assert all(check['passed'] for check in validation['brake_checks'])
    assert Path(result['step']).read_text().startswith('ISO-10303-21')
