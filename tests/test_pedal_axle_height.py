import math

import pytest

from bikecraft import native_runtime, reference_engine


@pytest.fixture(params=[reference_engine.execute, native_runtime.execute], ids=['reference', 'native'])
def core(request):
    def call(operation, payload, error=None):
        response = request.param({'contract_version':1,'operation':operation,'payload':payload})
        if error:
            assert not response['ok'] and error in response['errors'][0]['message'], response
            return None
        assert response['ok'], response
        return response['result']
    return call


def test_pedal_height_persists_across_cranks_and_unequal_wheels(core):
    frame = core('project.new', {'preset':'gravel'})['document']
    doc = core('assembly.drivetrain', {'document':frame})['document']
    initial = core('assembly.solve', {'document':doc})
    selection = {'bb_mode':'pedal_axle_height', 'rear_mode':'rear_horizontal'}
    selected = core('project.geometry', {'document':doc,'constraints':selection})['document']
    assert selected['frame']['geometry'] == doc['frame']['geometry']
    target = initial['ground']['pedal_axle_height_mm'] + 8
    spec = doc['frame']['geometry']
    edited = core('project.geometry', {'document':selected, 'mode':'reach_stack',
        'values':{'reach':spec['reach'],'stack':spec['stack'],'pedal_axle_height':target}})['document']
    revised = core('project.geometry', {'document':edited,
        'wheel_changes':{'rear':{'tire_height_mm':49}},
        'drivetrain_changes':{'crank_length_mm':175,'crank_phase_deg':53}})['document']
    solved = core('assembly.solve', {'document':revised})
    geometry = solved['geometry']
    pitch = math.radians(solved['ground']['pitch_deg'])
    x, _, z = geometry['points']['rear_axle']
    axle_minimum = 622/2 + 49 - (x*math.sin(pitch) + z*math.cos(pitch)) - 175
    assert axle_minimum == pytest.approx(target, abs=1e-6)
    assert solved['ground']['pedal_axle_height_mm'] == pytest.approx(target, abs=1e-6)
    previous_x = core('assembly.solve', {'document':edited})['geometry']['points']['rear_axle'][0]
    assert x == pytest.approx(previous_x, abs=1e-6)
    assert revised['frame']['geometry']['bb_drop'] != edited['frame']['geometry']['bb_drop']
    assert core('document.normalize', {'document':revised})['document'] == revised


def test_pedal_height_rejects_competing_inputs_and_respects_locks(core):
    frame = core('project.new', {'preset':'gravel'})['document']
    selection = {'bb_mode':'pedal_axle_height'}
    core('project.geometry', {'document':frame,'constraints':selection}, 'requires a mounted drivetrain')
    doc = core('assembly.drivetrain', {'document':frame})['document']
    core('project.geometry', {'document':doc,'constraints':{**selection, 'rear_mode':'rear_wheel_gap'}},
         'Rear wheel gap and pedal axle height')
    active = core('project.geometry', {'document':doc,'constraints':{**selection,'locked_fields':['bb_drop']}})['document']
    core('assembly.drivetrain', {'document':active,'changes':{'crank_length_mm':178}}, 'Locked geometry')
    core('project.geometry', {'document':active,'changes':{'bb_drop':72}}, 'BB drop is derived')
    released = core('project.geometry', {'document':active,'constraints':{'bb_mode':'bb_drop'}})['document']
    assert released['frame']['geometry'] == active['frame']['geometry']
    assert core('assembly.drivetrain', {'document':released,'changes':{'crank_length_mm':178}})['document']['drivetrain']['crank_length_mm'] == 178
