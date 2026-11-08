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


MEASURED = {
    'stud_diameter_mm':5.5, 'stud_length_mm':12, 'stud_threaded_length_mm':10,
    'nut_head_diameter_mm':7.9, 'nut_barrel_diameter_mm':5.7, 'nut_barrel_length_mm':4,
    'nut_thread_depth_mm':9, 'min_engagement_mm':6, 'nut_bore_depth_mm':10,
}


def brake_on_rear_bridge(core, *, hardware=MEASURED):
    document = core('project.new', {'preset':'gravel'})['document']
    frame = core('project.rear_triangle', {'document':document})['document']
    config = frame['geometry']['rear_triangle']
    config['bridges'] = {'seat_bridge':{
        'axle_to_hole_face_xz_mm':330, 'diameter_mm':16, 'normal_diameter_mm':10,
        'wall_mm':1.5, 'rise_mm':8, 'brake_hole_diameter_mm':6,
        'brake_nut_recess':{'side':'negative','diameter_mm':8.2,'depth_mm':1.15},
    }}
    frame = core('project.rear_triangle', {'document':frame,'configuration':config})['document']
    mount = {'bridge':'seat_bridge','body_side':'positive'}
    if hardware is not None:
        mount['hardware'] = hardware
    return core('assembly.brakes', {'document':frame,'changes':{
        'rear':{'kind':'rim','bridge_mount':mount}}})['document']


def test_central_caliper_uses_bridge_face_and_measured_hardware(core):
    document = brake_on_rear_bridge(core)
    solved = core('assembly.solve', {'document':document})
    hole = solved['geometry']['rear_triangle']['bridges']['seat_bridge']['brake_hole']
    brake = solved['brakes']['sides']['rear']
    assert brake['mount_center_mm'] == hole['end_face_mm']
    assert brake['mount_axis'] == hole['axis']
    assert brake['fit'] == 'not_evaluated'
    mounted = brake['bridge_mount']
    assert mounted['status'] == 'attached'
    assert mounted['body_face_to_nut_floor_mm'] == pytest.approx(8.85)
    assert mounted['axle_to_body_face_xz_mm'] == pytest.approx(330)
    fit = mounted['hardware_fit']
    assert fit['status'] == 'within_declared_dimensions'
    assert fit['stud_radial_clearance_mm'] == pytest.approx(.25)
    assert fit['nut_barrel_radial_clearance_mm'] == pytest.approx(.15)
    assert fit['nut_head_radial_clearance_mm'] == pytest.approx(.15)
    assert fit['engagement_mm'] == pytest.approx(7.15)
    assert fit['blind_bottom_clearance_mm'] == pytest.approx(2.85)
    assert core('document.normalize', {'document':document})['document'] == document

    for edits, status in [({'nut_head_diameter_mm':8.5}, 'interference'),
                          ({'stud_length_mm':15.5}, 'interference'),
                          ({'min_engagement_mm':8}, 'insufficient_engagement')]:
        mount = {**document['brakes']['rear']['bridge_mount'], 'hardware':{**MEASURED, **edits}}
        new = core('assembly.brakes', {'document':document,'changes':{'rear':{'bridge_mount':mount}}})['document']
        solved = core('assembly.solve', {'document':new})
        assert solved['brakes']['sides']['rear']['bridge_mount']['hardware_fit']['status'] == status


def test_mount_reports_missing_references_and_recovers(core):
    document = brake_on_rear_bridge(core, hardware=None)
    mount = document['brakes']['rear']['bridge_mount']
    for patch, status, fit in [
        ({'bridge':'chain_bridge'}, 'missing_bridge', None),
        ({'body_side':'negative'}, 'attached', 'nut_seat_on_brake_face'),
        ({}, 'attached', 'hardware_unknown'),
    ]:
        changed = core('assembly.brakes', {'document':document,
                       'changes':{'rear':{'bridge_mount':{**mount, **patch}}}})['document']
        report = core('assembly.solve', {'document':changed})['brakes']['sides']['rear']['bridge_mount']
        assert report['status'] == status
        assert report.get('hardware_fit', {}).get('status') == fit
    with pytest.raises(ValueError):
        core('assembly.brakes', {'document':document,'changes':{'front':{'kind':'rim','bridge_mount':mount}}})
    switched = core('assembly.brakes', {'document':document,
                    'changes':{'rear':{'mount_family':'cantilever'}}})['document']
    assert 'bridge_mount' not in switched['brakes']['rear']


def nut_hardware(kind):
    hardware = {**MEASURED,'nut_shape':{'head_height_mm':6.5,'bore_diameter_mm':4.6,'bore_kind':kind}}
    if kind == 'through':
        del hardware['nut_bore_depth_mm']
    return hardware


@pytest.mark.parametrize('kind', ['blind','through'])
def test_caliper_fasteners_use_the_opposed_bridge_face_and_floor(core, kind):
    document = brake_on_rear_bridge(core, hardware=nut_hardware(kind))
    result = core('assembly.solve', {'document':document})
    brake = result['brakes']['sides']['rear']
    hardware = brake['bridge_mount']['hardware_geometry']
    assert hardware == {'stud':True,'nut':True}
    primitives = {row['id']:row for row in result['brakes']['primitives']}
    stud = primitives['rear_rim_stud']
    nut = primitives['rear_rim_recessed_nut']
    assert stud['start_mm'] == brake['mount_center_mm']
    assert math.dist(stud['start_mm'],stud['end_mm']) == pytest.approx(12)
    hole = result['geometry']['rear_triangle']['bridges']['seat_bridge']['brake_hole']
    floor = hole['nut_recess']['floor_center_mm']
    assert [a + u*4 for a,u in zip(nut['origin_mm'],nut['axis'])] == pytest.approx(floor)
    assert nut['bore_length_mm'] == (10 if kind == 'blind' else 10.5)
    assert brake['bridge_mount']['hardware_fit']['nominal_thread_radial_overlap_mm'] == pytest.approx(.45)

    mount = document['brakes']['rear']['bridge_mount']
    too_large = {**mount['hardware'], 'nut_shape':{**mount['hardware']['nut_shape'],'bore_diameter_mm':5.55}}
    edited = core('assembly.brakes', {'document':document,'changes':{'rear':{'bridge_mount':{**mount,'hardware':too_large}}}})['document']
    fit = core('assembly.solve',{'document':edited})['brakes']['sides']['rear']['bridge_mount']['hardware_fit']
    assert fit['status'] == 'no_radial_thread_overlap'
    invalid = {**too_large,'nut_shape':{**too_large['nut_shape'],'bore_diameter_mm':5.7}}
    with pytest.raises(ValueError):
        core('assembly.brakes', {'document':document,'changes':{'rear':{'bridge_mount':{**mount,'hardware':invalid}}}})


def test_caliper_hardware_svg_shows_both_components():
    document = brake_on_rear_bridge(native_runtime.run,hardware=nut_hardware('blind'))
    for view in ('side','top'):
        svg = native_runtime.preview(document,view)['svg']
        assert 'data-brake-part="rear_rim_stud"' in svg
        assert 'data-brake-part="rear_rim_recessed_nut"' in svg


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
@pytest.mark.parametrize('kind', ['blind','through'])
async def test_bridge_mounted_brake_envelopes_survive_native_and_step(tmp_path, kind):
    document = AssemblyDocument.model_validate(brake_on_rear_bridge(native_runtime.run,hardware=nut_hardware(kind)))
    build = await build_assembly(document, root=tmp_path)
    report = json.loads((Path(build['directory']) / 'validation.json').read_text())
    names = {check['body'] for check in report['brake_checks'] if check['passed']}
    assert len(names) == 7
    assert {'brakes_rear_rim_stud','brakes_rear_rim_recessed_nut'} <= names
    for phase in ('native_roundtrip','step_roundtrip'):
        checks = {row['body']:row for row in report[phase]['body_checks']}
        assert names <= checks.keys()
        assert checks['rear_seat_bridge']['brake_nut_recess_topology_passed']
