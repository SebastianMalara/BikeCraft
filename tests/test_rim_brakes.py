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
    document = core('project.new', {'preset': 'gravel'})['document']
    return core('assembly.brakes', {'document': document, 'changes': changes})['document']


def test_center_bolt_and_pads_follow_distinct_references(core):
    document = mounted(core, {'front': {'kind': 'rim', 'angle_deg': 90, 'mount_radius_mm': 370, 'mount_setback_mm': 8},
                              'rear': {'mount_family': 'post_mount'}})
    solved = core('assembly.solve', {'document': document})
    front = solved['brakes']['sides']['front']
    x, _, z = solved['geometry']['points']['front_axle']
    wheel = document['wheels']['front']
    bsd = wheel['rim_bsd_mm']
    y = wheel['rim_width_mm']/2 + 4
    assert front['bolt_centers_mm'][0] == pytest.approx([x - 8, 0, z + 370])
    assert front['pad_centers_mm'][0] == pytest.approx([x, y, z + bsd/2 - 5])
    assert front['pad_centers_mm'][1] == pytest.approx([x, -y, z + bsd/2 - 5])
    assert front['mount_axis'] == pytest.approx([-1, 0, 0])
    assert front['signed_radial_reach_mm'] == 370 - bsd/2 + 5
    assert front['pad_rim_alignment'] == 'within_envelope'
    assert solved['brakes']['sides']['rear']['bolt_spacing_mm'] == 74
    assert 'kind' not in document['brakes']['rear']

    changed = core('project.geometry', {'document': document, 'wheel_changes': {'front': {
        'rim_bsd_mm': 584, 'tire_bsd_mm': 584, 'rim_width_mm': 30}}})['document']
    after = core('assembly.solve', {'document': changed})['brakes']['sides']['front']
    assert after['mount_center_mm'] == front['mount_center_mm']
    assert after['pad_radius_mm'] == 287 and after['pad_centers_mm'][0][1] == 19
    assert after['signed_radial_reach_mm'] == 83
    assert core('document.normalize', {'document': changed})['document'] == changed


def test_cantilever_reference_fit_warning_and_type_switch(core):
    document = mounted(core, {'rear': {'kind': 'rim', 'mount_family': 'cantilever',
                                      'angle_deg': 60, 'boss_spacing_mm': 76, 'pad_drop_mm': 0}})
    solved = core('assembly.solve', {'document': document})
    rear = solved['brakes']['sides']['rear']
    assert document['brakes']['rear']['mount_radius_mm'] == 280
    assert rear['bolt_spacing_mm'] == math.dist(*rear['bolt_centers_mm']) == 76
    assert rear['mount_axis'] == pytest.approx([-math.sqrt(3)/2, 0, .5])
    assert rear['signed_radial_reach_mm'] < 0
    assert rear['pad_rim_alignment'] == 'overhang'
    assert sum(part['kind'] == 'cylinder' for part in solved['brakes']['primitives']) == 2
    assert {'rear_brake'} <= {row['id'] for row in solved['mass_properties']['inventory']}

    for invalid in ({'pad_length_mm': True}, {'kind': 'other'}, {'rotor_diameter_mm': 180},
                    {'boss_spacing_mm': 39}):
        with pytest.raises(ValueError):
            core('assembly.brakes', {'document': document, 'changes': {'rear': invalid}})
    disc = core('assembly.brakes', {'document': document, 'changes': {'rear': {
        'kind': 'disc', 'rotor_diameter_mm': 180}}})['document']
    assert 'kind' not in disc['brakes']['rear']
    assert 'pad_length_mm' not in disc['brakes']['rear']
    assert disc['brakes']['rear']['rotor_diameter_mm'] == 180
    upgraded = core('project.geometry', {'document': disc,
        'brake_changes': {'rear': {'kind': 'rim', 'mount_family': 'cantilever', 'mount_radius_mm': 290}}})['document']
    assert upgraded['brakes']['rear']['mount_radius_mm'] == 290
    assert 'rotor_diameter_mm' not in upgraded['brakes']['rear']


def test_slider_translates_bosses_and_pads_together(core):
    document = mounted(core, {'rear': {'kind': 'rim', 'mount_family': 'cantilever'}})
    document = core('project.rear_triangle', {'document': document})['document']
    config = document['frame']['geometry']['rear_triangle']
    config['dropouts'].update(mode='slider', slider_min_mm=-5, slider_max_mm=5)
    document = core('project.geometry', {'document': document, 'changes': {'rear_triangle': config}})['document']
    locked = core('project.geometry', {'document': document, 'constraints': {'frame_locked': True}})['document']
    before = core('assembly.solve', {'document': locked})['brakes']['sides']['rear']
    config['dropouts']['slider_position_mm'] = 3
    edited = core('project.geometry', {'document': locked, 'changes': {'rear_triangle': config}})['document']
    after = core('assembly.solve', {'document': edited})['brakes']['sides']['rear']
    for field in ('bolt_centers_mm', 'pad_centers_mm'):
        for (x, y, z), actual in zip(before[field], after[field]):
            assert actual == pytest.approx([x - 3, y, z])
    assert after['signed_radial_reach_mm'] == before['signed_radial_reach_mm']


def test_bosses_are_projected_in_svg():
    document = mounted(native_runtime.run, {'rear': {'kind': 'rim', 'mount_family': 'cantilever'}})
    for view in ('side', 'top'):
        svg = native_runtime.preview(document, view)['svg']
        assert 'data-brake="rear" data-brake-part="rear_rim_boss_left"><polyline' in svg


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
async def test_mixed_rim_mounts_solidcraft_and_step(tmp_path):
    document = AssemblyDocument.model_validate(mounted(native_runtime.run, {
        'front': {'kind': 'rim', 'mount_setback_mm': 8},
        'rear': {'kind': 'rim', 'mount_family': 'cantilever', 'angle_deg': 73},
    }))
    build = await build_assembly(document, root=tmp_path)
    checks = json.loads((Path(build['directory']) / 'validation.json').read_text())['brake_checks']
    assert len(checks) == 11 and all(check['passed'] for check in checks)
    assert Path(build['step']).read_text().startswith('ISO-10303-21')
