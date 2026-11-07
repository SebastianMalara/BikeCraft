import json
import math
import os
from pathlib import Path

import pytest

from bikecraft import native_runtime, reference_engine
from bikecraft.assembly import AssemblyDocument
from bikecraft.fenders import rectangle_clearance, shell_bounds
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


def set_fenders(core, doc, changes):
    return core('assembly.fenders', {'document': doc, 'changes': changes})['document']


def test_fender_follows_wheel_and_retains_each_side(core):
    doc = core('project.new', {'preset': 'road'})['document']
    doc = set_fenders(core, doc, {
        'front': {'gap_mm': 8, 'inner_width_mm': 100, 'stay': {'eyelet_x_mm': 5, 'eyelet_z_mm': -2}},
        'rear': {'start_deg': 70, 'sweep_deg': 165, 'gap_mm': 16},
    })
    before = core('assembly.solve', {'document': doc})
    front = before['fenders']['sides']['front']
    wheel = before['wheels']['front']
    params = wheel['parameters']
    radius = params['tire_bsd_mm'] / 2 + params['tire_height_mm']
    assert front['inner_radius_mm'] == pytest.approx(radius + 8)
    assert front['shell_clearance'] == {'status': 'separated', 'minimum_mm': pytest.approx(8)}
    assert front['outer_width_mm'] == 103
    for i, stay in enumerate(front['stays']):
        x, y, z = stay['eyelet_mm']
        cx, cy, cz = wheel['center_mm']
        assert [x-cx, z-cz] == pytest.approx([5, -2])
        assert y-cy == pytest.approx((-1)**i * (params['hub_old_mm']/2 + 5))
        x, _, z = stay['shell_contact_mm']
        assert math.hypot(x-cx, z-cz) == pytest.approx(radius+8)

    updated = core('project.geometry', {'document': doc, 'wheel_changes': {
        'front': {'tire_height_mm': params['tire_height_mm'] + 6}}})['document']
    after = core('assembly.solve', {'document': updated})
    assert updated['fenders'] == doc['fenders']
    assert after['fenders']['sides']['front']['inner_radius_mm'] == pytest.approx(radius + 14)
    assert after['fenders']['sides']['rear'] == before['fenders']['sides']['rear']
    assert next(row for row in after['mass_properties']['inventory'] if row['id'] == 'fender_set')['status'] == 'missing'
    fixed = set_fenders(core, updated, {'front': {'fixed_inner_radius_mm': radius + 4}})
    fixed_report = core('assembly.solve', {'document': fixed})['fenders']['sides']['front']
    assert fixed_report['inner_radius_mm'] == pytest.approx(radius + 4)
    assert fixed_report['crown_clearance_mm'] == pytest.approx(-2)
    assert fixed_report['shell_clearance']['status'] == 'overlap'
    edited = set_fenders(core, updated, {'rear': {'inner_width_mm': 45}})
    assert edited['fenders']['rear']['start_deg'] == 70 and edited['fenders']['front'] == updated['fenders']['front']
    assert core('document.normalize', {'document': edited})['document'] == edited
    cleared = set_fenders(core, edited, {'front': None})
    assert cleared['fenders']['front'] is None
    assert 'fenders' not in set_fenders(core, cleared, {'rear': None})


def test_fender_lip_overlap_and_invalid_stay_edit(core):
    doc = core('project.new', {'preset': 'road'})['document']
    doc = set_fenders(core, doc, {
        'front': {'gap_mm': 3, 'inner_width_mm': 20, 'lip_depth_mm': 35},
        'rear': {'gap_mm': 0, 'inner_width_mm': 100, 'lip_depth_mm': 0},
    })
    solved = core('assembly.solve', {'document': doc})['fenders']['sides']
    assert solved['front']['shell_clearance'] == {'status': 'overlap', 'minimum_mm': 0}
    assert solved['rear']['shell_clearance'] == {'status': 'touching', 'minimum_mm': 0}
    core('assembly.fenders', {'document': doc, 'changes': {'front': {'stay': {'angle_deg': -100}}}},
         'within its angular span')
    good = set_fenders(core, doc, {'front': {'start_deg': 170, 'sweep_deg': 100, 'stay': {'angle_deg': -160}}})
    assert len(core('assembly.solve', {'document': good})['fenders']['sides']['front']['stays']) == 2


def test_rectangle_witness_and_shell_volume():
    tire = [(-2, 1), (2, 1), (2, 4), (-2, 4)]
    assert rectangle_clearance(tire, 5, 6, 8, 9) == (5, 'separated')
    assert rectangle_clearance(tire, -1, 1, 4, 5) == (0, 'touching')
    assert rectangle_clearance(tire, -1, 1, 3, 5) == (0, 'overlap')
    bounds = shell_bounds({'center_mm': [2, 3, 4], 'profile_mm': [[-5, 10], [5, 10], [5, 12], [-5, 12]],
                          'start_deg': 0, 'sweep_deg': 90})
    assert bounds[0] == pytest.approx([2, -2, 4])
    assert bounds[1] == pytest.approx([14, 8, 16])
    assert bounds[2] == pytest.approx(math.pi * (12**2 - 10**2) * 10 / 4)


def sample():
    doc = native_runtime.run('project.new', {'preset': 'road'})['document']
    return set_fenders(native_runtime.run, doc, {
        'front': {'start_deg': 24, 'sweep_deg': 143, 'stay': {}},
        'rear': {'start_deg': -10, 'sweep_deg': 210, 'lip_depth_mm': 0},
    })


def test_fenders_feed_svg_and_cad():
    doc = sample()
    for view in ('side', 'top'):
        assert 'data-fender-part="front_shell"' in native_runtime.preview(doc, view)['svg']
        assert 'data-fender-part="rear_shell"' in native_runtime.preview(doc, view)['svg']
    plan = compile_assembly(AssemblyDocument.model_validate(doc))
    assert plan['assembly']['fenders'] == native_runtime.preview(doc)['fenders']
    commands = json.dumps(plan['commands'])
    assert 'fenders_front_shell' in commands and '143.0 deg' in commands


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
async def test_fenders_solidcraft_and_step(tmp_path):
    result = await build_assembly(AssemblyDocument.model_validate(sample()), root=tmp_path)
    validation = json.loads((Path(result['directory']) / 'validation.json').read_text())
    assert len(validation['fender_checks']) == 4
    assert all(row['passed'] for row in validation['fender_checks'])
    assert Path(result['step']).read_text().startswith('ISO-10303-21')
