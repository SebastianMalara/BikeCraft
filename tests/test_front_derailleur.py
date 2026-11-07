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


def frame(core):
    return core('project.new', {'preset': 'gravel'})['document']


def mounted(core, config, source=None):
    return core('assembly.drivetrain', {'document': source or frame(core),
                                        'changes': {'front_derailleur': config}})['document']


def resolve(core, document):
    solved = core('assembly.solve', {'document': document})['drivetrain']
    return solved['front_derailleur'], {p['id']: p for p in solved['primitives'] if p['id'].startswith('front_derailleur_')}


def test_cage_tracks_the_active_ring_but_mount_stays_fixed(core):
    original = mounted(core, {'mount_family': 'direct', 'direct_spacing_mm': 26, 'cage_angle_deg': 0})
    pose, parts = resolve(core, original)
    r40 = 12.7 / (2 * math.sin(math.pi / 40))
    r24 = 12.7 / (2 * math.sin(math.pi / 24))
    assert pose['cage_center_mm'] == pytest.approx([0, -47.5, r40 + 11])
    assert pose['active_pitch_gap_mm'] == pytest.approx(4)
    pads = [parts[f'front_derailleur_direct_{i}'] for i in (0, 1)]
    assert [p['center_mm'][2] for p in pads] == [92, 118]
    assert parts['front_derailleur_inner']['center_mm'][1] - parts['front_derailleur_outer']['center_mm'][1] == 13.5

    shifted = core('project.geometry', {'document': original,
                                        'drivetrain_changes': {'selected_chainring': 1}})['document']
    active, parts2 = resolve(core, shifted)
    assert active['cage_center_mm'] == pytest.approx([0, -42.5, r24 + 11])
    assert active['mount'] == pose['mount']
    assert all(parts2[p['id']] == p for p in pads)

    edited = {**shifted['drivetrain']['front_derailleur'], 'swing': 'lateral', 'cage_yaw_deg': 10}
    lateral = mounted(core, edited, shifted)
    active, parts3 = resolve(core, lateral)
    assert active['cage_center_mm'] == pytest.approx([0, -42.5, r40 + 11])
    assert active['active_pitch_gap_mm'] == pytest.approx(4 + r40 - r24)
    assert parts3['front_derailleur_outer']['x_axis'] == pytest.approx([math.cos(math.pi / 18), math.sin(math.pi / 18), 0])
    assert core('document.normalize', {'document': lateral})['document'] == lateral

    hidden = mounted(core, {**edited, 'show_cage': False}, lateral)
    active, solids = resolve(core, hidden)
    assert active['cage_status'] == 'hidden' and set(solids) == {p['id'] for p in pads}
    inventory = core('assembly.solve', {'document': hidden})['mass_properties']['inventory']
    assert 'front_derailleur' in {row['id'] for row in inventory}
    removed = mounted(core, None, hidden)
    assert 'front_derailleur' not in removed['drivetrain']


def test_clamp_requires_a_straight_constant_round_section(core):
    raw = frame(core)
    bent = core('project.geometry', {'document': raw,
                'changes': {'seat_bend_offset': 18, 'seat_bend_height': 130, 'seat_od': 31.8}})['document']
    straight = mounted(core, {'mount_family': 'clamp', 'mount_height_mm': 70}, bent)
    pose, solids = resolve(core, straight)
    assert pose['mount']['clamp_diameter_mm'] == pytest.approx(31.8)
    ring = solids['front_derailleur_clamp']
    assert ring['inner_radius_mm'] == pytest.approx(15.9)
    assert math.hypot(*ring['axis']) == pytest.approx(1)
    assert ring['axis'][0] != 0
    across_bend = mounted(core, {'mount_family': 'clamp', 'mount_height_mm': 130}, bent)
    pose, solids = resolve(core, across_bend)
    assert pose['mount']['status'] == 'clamp_requires_straight_round_tube'
    assert 'front_derailleur_clamp' not in solids and pose['cage_status'] == 'resolved'

    stock = json.loads(Path('examples/advanced-tubing.json').read_text())
    override = stock['geometry']['tube_overrides']['seat_tube']
    custom = core('project.geometry', {'document': raw,
        'changes': {'tube_overrides': {'seat_tube': override}}})['document']
    assert resolve(core, mounted(core, {'mount_family': 'clamp', 'mount_height_mm': 70}, custom))[0]['mount']['clamp_diameter_mm'] == 30
    override['stations'][-1].update(width_mm=38, height_mm=38)
    tapered = core('project.geometry', {'document': raw,
        'changes': {'tube_overrides': {'seat_tube': override}}})['document']
    assert resolve(core, mounted(core, {'mount_family': 'clamp', 'mount_height_mm': 70}, tapered))[0]['mount']['status'] == 'clamp_requires_straight_round_tube'
    for station in override['stations']:
        station.update(kind='oval', width_mm=38)
    oval = core('project.geometry', {'document': raw,
        'changes': {'tube_overrides': {'seat_tube': override}}})['document']
    assert resolve(core, mounted(core, {'mount_family': 'clamp', 'mount_height_mm': 70}, oval))[0]['mount']['status'] == 'clamp_requires_straight_round_tube'


def test_one_chainring_keeps_mount_and_validates_edits(core):
    initial = mounted(core, {})
    params = initial['drivetrain']
    changed = core('project.geometry', {'document': initial,
        'drivetrain_changes': {'chainrings': params['chainrings'][:1]}})['document']
    pose, parts = resolve(core, changed)
    assert pose['cage_status'] == 'requires_multiple_chainrings'
    assert set(parts) == {'front_derailleur_braze_on_0'}
    for invalid in ({'show_cage': 1}, {'pitch_gap_mm': True}, {'cage_width_mm': 1}, {'mount_family': 'unknown'}):
        with pytest.raises(ValueError):
            mounted(core, invalid, initial)


def test_clamp_svg_is_an_oriented_silhouette_in_both_views():
    document = mounted(native_runtime.run, {'mount_family': 'clamp', 'mount_height_mm': 70})
    for view in ('side', 'top'):
        svg = native_runtime.preview(document, view)['svg']
        assert 'data-drivetrain="front-derailleur" data-drivetrain-part="front_derailleur_clamp"><polygon' in svg


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
@pytest.mark.parametrize(('family', 'count'), [('clamp', 4), ('braze_on', 4), ('direct', 5)])
async def test_front_derailleur_solidcraft_and_step(tmp_path, family, count):
    document = AssemblyDocument.model_validate(mounted(native_runtime.run, {'mount_family': family,
                                                                            'mount_height_mm': 70}))
    build = await build_assembly(document, root=tmp_path)
    checks = json.loads((Path(build['directory']) / 'validation.json').read_text())['drivetrain_checks']
    front = [check for check in checks if 'front_derailleur_' in check['body']]
    assert len(front) == count and all(check['passed'] for check in front)
    assert Path(build['step']).read_text().startswith('ISO-10303-21')
