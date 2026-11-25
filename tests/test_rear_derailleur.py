import json
import math
import os
from pathlib import Path
from xml.etree import ElementTree

import pytest
from stay_plane_expectations import chainstay_pitch, rotate_in_xz

from bikecraft import native_runtime, reference_engine
from bikecraft.assembly import AssemblyDocument
from bikecraft.drawing import draw_frame
from bikecraft.solidcraft import build_assembly


def reference_run(operation, payload):
    response = reference_engine.execute({'contract_version': 1, 'operation': operation, 'payload': payload})
    if not response['ok']:
        raise ValueError(response['errors'])
    return response['result']


@pytest.fixture(params=[reference_run, native_runtime.run], ids=['reference', 'native'])
def core(request):
    return request.param


def mounted(core, pose=None):
    frame = core('project.new', {'preset': 'gravel'})['document']
    return core('assembly.drivetrain', {'document': frame, 'changes': {'rear_derailleur': pose}})['document']


def test_pose_follows_gear_and_axle(core):
    document = mounted(core, {'guide_angle_deg': 0, 'cage_angle_deg': 30})
    result = core('assembly.solve', {'document': document})['drivetrain']
    pose = result['rear_derailleur']
    spec = document['drivetrain']
    pitch_radius = lambda teeth: 12.7 / (2 * math.sin(math.pi / teeth))
    cog = result['datums']['cog_centers'][spec['selected_cog']]
    cog_radius = pitch_radius(spec['cassette'][spec['selected_cog']]['teeth'])
    assert pose['guide_center_mm'] == pytest.approx([cog[0], cog[1], cog[2] - cog_radius - pitch_radius(11) - 8])
    g = pose['guide_center_mm']
    assert pose['tension_center_mm'] == pytest.approx([g[0] + 37.5, g[1], g[2] - 75 * math.sqrt(3) / 2])
    assert {p['id'] for p in result['primitives'][-3:]} == {'derailleur_cage', 'derailleur_guide', 'derailleur_tension'}

    moved = core('project.geometry', {'document': document, 'changes': {'chainstay': 445},
                                       'drivetrain_changes': {'selected_cog': 9}})['document']
    revised = core('assembly.solve', {'document': moved})['drivetrain']
    new_cog = revised['datums']['cog_centers'][9]
    assert new_cog != cog
    assert revised['rear_derailleur']['guide_center_mm'] == pytest.approx(
        [new_cog[0], new_cog[1], new_cog[2] - pitch_radius(36) - pitch_radius(11) - 8])
    assert revised['metrics']['sizing'] != result['metrics']['sizing']
    assert core('document.normalize', {'document': moved})['document'] == moved


def test_chain_tangents_and_svg(core):
    document = mounted(core, {})
    solved = core('assembly.solve', {'document': document, 'space':'frame'})
    drive = solved['drivetrain']
    route = drive['rear_derailleur']['route']
    assert route['status'] == 'resolved'
    points = route['points_mm']
    assert points[0] == points[-1]
    # In the selected gear only the two spans reaching the chainring change Y.
    skew = [(a, b) for a, b in zip(points, points[1:]) if a[1] != b[1]]
    assert len(skew) == 2
    center = drive['datums']['chainring_centers'][0]
    for a, b in skew:
        endpoint = a if a[1] == center[1] else b
        radius = [endpoint[i] - center[i] for i in (0, 2)]
        assert math.hypot(*radius) == pytest.approx(drive['metrics']['chainring_pitch_radii_mm'][0])
        assert sum(value * (b[i] - a[i]) for value, i in zip(radius, (0, 2))) == pytest.approx(0, abs=1e-8)
    chord_length = sum(math.dist(a, b) for a, b in zip(points, points[1:]))
    assert 0 < route['length_mm'] - chord_length < 4

    for view in ('side', 'top'):
        if core is native_runtime.run:
            svg = native_runtime.preview(document, view)['svg']
        else:
            spec = AssemblyDocument.model_validate(document).frame.geometry
            svg = draw_frame(spec, view, geometry=solved['geometry'], drivetrain=drive)
        root = ElementTree.fromstring(svg)
        line = root.find('.//{*}g[@data-drivetrain-part="chain_route"]/{*}polyline')
        first = [float(value) for value in line.get('points').split()[0].split(',')]
        pitch = (math.radians(solved['ground']['pitch_deg']) if view == 'side'
                 else chainstay_pitch(solved['geometry']))
        x, y, z = rotate_in_xz(points[0], pitch)
        assert first == pytest.approx([x, -z if view == 'side' else -y], abs=.00051)
        assert line.get('stroke-dasharray')
    assert 'rear_derailleur' in {row['id'] for row in solved['mass_properties']['inventory']}


def test_optional_route_invalid_pose_and_removal(core):
    for changes, status in [
        ({'cage_length_mm': 25}, 'overlapping_pitch_circles'),
        ({'guide_angle_deg': 60, 'cage_angle_deg': 85, 'cage_length_mm': 150}, 'obstructed_projection'),
    ]:
        document = mounted(core, changes)
        result = core('assembly.solve', {'document': document})['drivetrain']
        assert result['rear_derailleur']['route'] == {'status': status, 'length_mm': None, 'points_mm': []}
        assert any(part['id'] == 'derailleur_guide' for part in result['primitives'])
    for changes in ({'guide_teeth': 11.1}, {'cage_length_mm': True}, {'pitch_gap_mm': -1}):
        with pytest.raises(ValueError):
            mounted(core, changes)
    removed = core('project.geometry', {'document': document,
                                         'drivetrain_changes': {'rear_derailleur': None}})['document']
    assert 'rear_derailleur' not in removed['drivetrain']
    assert 'rear_derailleur' not in core('assembly.solve', {'document': removed})['drivetrain']


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
async def test_rear_derailleur_solidcraft_and_step(tmp_path):
    document = AssemblyDocument.model_validate(mounted(native_runtime.run, {}))
    build = await build_assembly(document, root=tmp_path)
    checks = json.loads((Path(build['directory']) / 'validation.json').read_text())['drivetrain_checks']
    pulleys_and_cage = [check for check in checks if 'derailleur_' in check['body']]
    assert len(pulleys_and_cage) == 3 and all(check['passed'] for check in pulleys_and_cage)
    assert Path(build['step']).read_text().startswith('ISO-10303-21')
