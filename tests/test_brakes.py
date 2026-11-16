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
    for field in ('rotor_center_mm',):
        x, y, z = rear[field]
        assert after['brakes']['sides']['rear'][field] == pytest.approx([x-3, y, z])
    # A stay-mounted pattern follows the reshaped stay, rather than translating
    # rigidly with the axle and detaching from its host.
    mount = after['brakes']['sides']['rear']
    from bikecraft.tubing import _at
    path = after['geometry']['rear_triangle']['stays']['seat_left']['segments']
    host, _ = _at(path, path[-1]['s1_mm'] - edited['brakes']['rear']['mount_radius_mm'])
    assert mount['host_center_mm'] == pytest.approx(host)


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
    assert len(validation['brake_checks']) == 15
    assert all(check['passed'] for check in validation['brake_checks'])
    assert Path(result['step']).read_text().startswith('ISO-10303-21')


@pytest.mark.parametrize('preset', ['blank', 'road', 'gravel', 'rigid_mtb'])
@pytest.mark.parametrize('family', ['flat_mount', 'flat_thru', 'post_mount', 'is_mount'])
def test_mount_anchored_calipers_wrap_rotor_and_follow_host(core, preset, family):
    from bikecraft.geometry import sub, unit
    from bikecraft.tubing import _at
    frame = core('project.new', {'preset': preset})['document']
    frame = core('project.rear_triangle', {'document': frame})['document']
    doc = core('assembly.brakes', {'document': frame, 'changes': {
        'front': {'mount_family': family},
        'rear': {'mount_family': 'flat_mount' if family == 'flat_thru' else family}}})['document']
    for diameter in [120, 140, 160, 180, 200, 203, 220, 223, 240, 159.5]:
        for side in ('front', 'rear'):
            doc['brakes'][side]['rotor_diameter_mm'] = diameter
        solved = core('assembly.solve', {'document': doc})
        for side in ('front', 'rear'):
            config = doc['brakes'][side]
            mount = solved['brakes']['sides'][side]
            assert config['caliper_angle_deg'] is None
            assert mount['placement'] == 'automatic'
            axle = solved['geometry']['points'][side + '_axle']
            if side == 'front':
                host_axis = unit(sub(solved['geometry']['points']['fork_crown'], axle))
                host = [a + config['mount_radius_mm']*b for a,b in zip(axle, host_axis)]
                host[1] = doc['wheels']['front']['hub_old_mm']/2
                assert mount['mount_host'] == 'fork_left'
            else:
                name = 'chain_left' if config['mount_family'] == 'flat_mount' else 'seat_left'
                path = solved['geometry']['rear_triangle']['stays'][name]['segments']
                host, tangent = _at(path, path[-1]['s1_mm'] - config['mount_radius_mm'])
                host_axis = unit([-tangent[0], 0, -tangent[2]])
                assert mount['mount_host'] == name
            assert mount['host_center_mm'] == pytest.approx(host)
            assert mount['mount_center_mm'][::2] == pytest.approx(host[::2])
            bolts = mount['bolt_centers_mm']
            assert unit(sub(bolts[1], bolts[0])) == pytest.approx(host_axis)
            parts = {p['id']:p for p in solved['brakes']['primitives']}
            body = parts[side+'_caliper_outboard']
            # Regress the reported near-90-degree fork error: the long body
            # axis must stay within 35 degrees of the host in automatic mode.
            alignment = abs(sum(a*b for a,b in zip(body['z_axis'], host_axis)))
            assert alignment > math.cos(math.radians(35))
            offset = sub(body['center_mm'], axle)
            radius = math.hypot(offset[0], offset[2])
            half = body['dimensions_mm'][0]/2
            assert radius-half < diameter/2 < radius+half
            assert radius-half > diameter/2-config['track_width_mm']
            # The cheeks straddle the disc; the bridge clears its outside edge.
            rotor_y = parts[side+'_rotor']['center_mm'][1]
            inner = parts[side+'_caliper_inboard']
            assert inner['center_mm'][1]+inner['dimensions_mm'][1]/2 < rotor_y-config['rotor_thickness_mm']/2
            assert body['center_mm'][1]-body['dimensions_mm'][1]/2 > rotor_y+config['rotor_thickness_mm']/2
            bridge = parts[side+'_caliper_bridge']
            assert math.hypot(*sub(bridge['center_mm'], axle)[::2])-bridge['dimensions_mm'][0]/2 > diameter/2
            # Each mounting ear reaches its bolt, so no detached envelope is
            # hidden by a plausible looking change to the body angle alone.
            for index, bolt in enumerate(bolts):
                ear = parts[f'{side}_caliper_ear_{index}']
                delta = sub(bolt, ear['center_mm'])
                for axis, dimension in zip(('x_axis','y_axis','z_axis'), ear['dimensions_mm']):
                    assert abs(sum(a*b for a,b in zip(delta, ear[axis]))) <= dimension/2+1e-6


def test_manual_polar_angle_round_trip_and_reset(core):
    frame = core('project.new', {'preset':'road'})['document']
    doc = core('assembly.brakes', {'document':frame, 'changes':{'front':{'caliper_angle_deg':125}}})['document']
    assert core('document.normalize', {'document':doc})['document'] == doc
    solved = core('assembly.solve', {'document':doc})['brakes']
    assert solved['sides']['front']['placement'] == 'manual'
    body = next(p for p in solved['primitives'] if p['id']=='front_caliper_outboard')
    assert body['x_axis'] == pytest.approx([math.cos(math.radians(125)),0,math.sin(math.radians(125))])
    doc = core('assembly.brakes', {'document':doc, 'changes':{'front':{'caliper_angle_deg':None}}})['document']
    assert core('assembly.solve', {'document':doc})['brakes']['sides']['front']['placement'] == 'automatic'


def test_corrected_placement_reaches_views_sheets_and_cad():
    from xml.etree import ElementTree as ET
    from bikecraft.drawing import draw_assembly
    raw = brake_document()
    plan = compile_assembly(AssemblyDocument.model_validate(raw))
    expected = plan['assembly']['brakes']
    for view in ('side','top'):
        preview = native_runtime.preview(raw, view)
        assert preview['brakes'] == expected
        sheet = native_runtime.drawing_sheet(raw, view)
        python = draw_assembly(AssemblyDocument.model_validate(raw), view)
        # Sheet embeds the same projected part geometry, not a separate placement.
        def polygons(svg):
            root = ET.fromstring(svg); ns = '{http://www.w3.org/2000/svg}'
            return {g.attrib['data-brake-part']: [p.attrib['points'] for p in g.findall(ns+'polygon')]
                    for g in root.iter(ns+'g') if 'data-brake-part' in g.attrib}
        assert polygons(preview['svg']) == polygons(sheet['svg']) == polygons(python)


def test_rotor_range_continuous_bounds_and_every_integer():
    from bikecraft.brakes import Brakes, DiscBrake, resolve_brakes
    from bikecraft.assembly import load_project, promote_assembly, resolve_assembly
    response = reference_engine.execute({'contract_version':1, 'operation':'project.new', 'payload':{'preset':'road'}})
    assembly = promote_assembly(load_project(response['result']['document']))
    geometry = resolve_assembly(assembly)['geometry']
    for family in ('flat_mount','flat_thru','post_mount','is_mount'):
        for diameter in [*range(120,241), 120.001, 159.5, 239.999]:
            brake = DiscBrake(mount_family=family, rotor_diameter_mm=diameter)
            settings = Brakes(front=brake, rear=None if family=='flat_thru' else brake)
            solved = resolve_brakes(settings, geometry, assembly.wheels)
            for side in solved['sides']:
                body = next(p for p in solved['primitives'] if p['id']==side+'_caliper_outboard')
                axle = geometry['points'][side+'_axle']
                r = math.hypot(body['center_mm'][0]-axle[0], body['center_mm'][2]-axle[2])
                assert r-8 < diameter/2 < r+8
    for diameter in (119.999,240.001):
        with pytest.raises(ValueError):
            DiscBrake(rotor_diameter_mm=diameter)


def test_mass_record_from_previous_brake_placement_requires_reconfirmation(core):
    doc = core('project.new', {'preset':'road'})['document']
    doc = core('assembly.brakes', {'document':doc})['document']
    doc = core('assembly.mass_properties', {'document':doc, 'changes':{'components':{
        'front_brake':{'basis':'declared','source':'installation record','mass_g':250}}}})['document']
    record = doc['mass_properties']['components']['front_brake']
    assert record['component_snapshot']['generator_revisions']['brakes'] == '0.2.0'
    # Simulate reopening a real inventory recorded with the previous placement.
    record['component_snapshot']['generator_revisions']['brakes'] = '0.1.0'
    inventory = core('assembly.solve', {'document':doc})['mass_properties']['inventory']
    assert next(row for row in inventory if row['id']=='front_brake')['status'] == 'stale'


@pytest.mark.parametrize('compression', [0,60,120])
def test_suspension_brake_follows_modeled_lower_leg(core, compression):
    from bikecraft.geometry import sub, unit
    doc = core('project.new', {'preset':'rigid_mtb'})['document']
    doc = core('assembly.front_end', {'document':doc, 'changes':{'suspension':{
        'travel_mm':120, 'compression_mm':compression}}})['document']
    doc = core('assembly.brakes', {'document':doc, 'changes':{'front':{'mount_family':'post_mount'}}})['document']
    solved = core('assembly.solve', {'document':doc})
    blade = next(p for p in solved['front_end']['primitives'] if p['id']=='fork_blade_left')
    axis = unit(sub(blade['start_mm'], blade['end_mm']))
    mount = solved['brakes']['sides']['front']
    delta = sub(mount['host_center_mm'], blade['end_mm'])
    station = sum(a*b for a,b in zip(delta, axis))
    assert delta == pytest.approx([station*a for a in axis])
    assert 0 <= station <= math.dist(blade['start_mm'], blade['end_mm'])
    assert mount['mount_axis'] == pytest.approx(axis)
    axle = solved['geometry']['points']['front_axle']
    assert sum(a*b for a,b in zip(sub(mount['host_center_mm'], axle), axis)) == pytest.approx(65)


def test_rear_mount_uses_local_tangent_inside_stay_bend(core):
    from bikecraft.geometry import unit
    from bikecraft.tubing import _at
    doc = core('project.new', {'preset':'gravel'})['document']
    doc = core('project.rear_triangle', {'document':doc})['document']
    config = doc['geometry']['rear_triangle']
    config['stays']['chain_left']['bends'] = [dict(fraction=.84, offset_y_mm=0, offset_z_mm=30, radius_mm=80)]
    doc = core('project.geometry', {'document':doc, 'changes':{'rear_triangle':config}})['document']
    doc = core('assembly.brakes', {'document':doc, 'changes':{'rear':{}}})['document']
    solved = core('assembly.solve', {'document':doc})
    path = solved['geometry']['rear_triangle']['stays']['chain_left']['segments']
    station = path[-1]['s1_mm']-65
    assert next(p for p in path if station <= p['s1_mm'])['kind'] == 'arc'
    point, tangent = _at(path, station)
    mount = solved['brakes']['sides']['rear']
    assert mount['host_center_mm'] == pytest.approx(point)
    assert mount['mount_axis'] == pytest.approx(unit([-tangent[0],0,-tangent[2]]))
