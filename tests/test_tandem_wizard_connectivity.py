"""Independent spatial and CAD witnesses for every tandem wizard variant."""
import copy
import itertools
import json
import math
import os

import pytest

from bikecraft import native_runtime
from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.project_wizard import topology_changes
from bikecraft.solidcraft import compile_tandem
from bikecraft.tandem_document import create_tandem_document, load_tandem_document

VARIANTS = ('diamond', 'step-through', 'mixte', 'branched')


def legacy_study(topology):
    # Existing saved two-station studies retain the reference frame and transmission.
    return native_runtime.run('project.special_frame.apply', {'family':'tandem','variant':topology,
        'configuration':{'chain_pitch_mm':12.7}})['document']


def lerp(axis, fraction):
    return [a + (b-a)*fraction for a, b in zip(*axis)]


def project(point, axis):
    direction = [b-a for a, b in zip(*axis)]
    fraction = sum((p-a)*d for p, a, d in zip(point, axis[0], direction)) / sum(d*d for d in direction)
    return fraction, lerp(axis, fraction)


def assert_mechanical_connections(solved, document):
    graph = solved['frame_connectivity']
    assert graph is not None
    axes = {member['id']: member['points'] for member in graph['spatial_members']}
    assert len(axes) == len(graph['spatial_members'])
    coverage = set()
    for interface in graph['terminal_interfaces']:
        coverage.update((interface['member'], end) for end in interface['endpoints'])
    spec = document['geometry']
    radii = {'seat_tube': spec['seat_od']/2, 'stoker-seat': 28.6/2}
    # Head tube conicity uses the lower diameter and a separately optional top.
    radii['head_tube'] = (spec['head_od'] + ((spec.get('head_upper_od') or spec['head_od']) - spec['head_od'])*0.45)/2
    for connection in graph['spatial_connections']:
        member, end, host = (connection[key] for key in ('member', 'endpoint', 'host'))
        point = axes[member][0 if end == 'start' else -1]
        fraction, nearest = project(point, axes[host])
        assert -1e-9 <= fraction <= 1+1e-9, (member, end, host, fraction)
        distance = math.dist(point, nearest)
        # Recompute from the actual host axis and independent section sizes,
        # rather than trusting the solver's error_mm/valid report fields.
        if any(connection['offset_mm']):
            assert distance == pytest.approx(radii[host], abs=1e-6)
        else:
            assert distance < 1e-6, (member, end, host, distance)
        assert math.dist(point, lerp(axes[host], connection['fraction'])) == pytest.approx(distance, abs=1e-6)
        coverage.add((member, end))
    assert coverage == {(member, end) for member in axes for end in ('start', 'end')}
    for member, axis in axes.items():
        assert all(math.isfinite(value) for point in axis for value in point)
        assert math.dist(*axis) >= 1, member
    for (a, first), (b, second) in itertools.combinations(axes.items(), 2):
        assert min(max(math.dist(first[0], second[0]), math.dist(first[1], second[1])),
                   max(math.dist(first[0], second[1]), math.dist(first[1], second[0]))) > 1e-6, (a, b)
    paths = {member['id']: member['points'] for member in solved['members']}
    for member, axis in axes.items():
        alias = {'seat_tube': 'captain-seat', 'head_tube': 'head'}.get(member, member)
        if member not in ('bb_shell', 'stoker-bb-shell'):
            assert [paths[alias][0], paths[alias][-1]] == axis
    return axes


@pytest.mark.parametrize('topology', VARIANTS)
@pytest.mark.parametrize('configuration', [{}, {'boom_x_mm': 805, 'stoker_bb_z_mm': 27},
    {'boom_x_mm': 420, 'stoker_bb_z_mm': -120}, {'boom_x_mm': 1050, 'stoker_bb_z_mm': 120}])
def test_every_variant_has_connected_distinct_members_and_matching_cad(topology, configuration):
    document = legacy_study(topology)
    before = copy.deepcopy(document)
    solved = native_runtime.run('project.tandem', {'document': document, 'configuration': configuration})
    axes = assert_mechanical_connections(solved, document)
    plan = compile_tandem(document, configuration)
    assert plan['tandem'] == solved
    study = create_tandem_document(document, configuration).model_dump(mode='json')
    loaded, reopened = load_tandem_document(json.loads(json.dumps(study)))
    assert reopened == solved
    assert loaded.model_dump(mode='json') == study
    freecad = make_freecad_plan(study)
    bodies = {body['name']: body for body in freecad['bodies']}
    commands = [row['params']['body_name'] for row in plan['commands']
                if row['command'].startswith('solid.') and 'body_name' in row['params']]
    aliases = {'Head_tube_PROXY': 'head_tube', 'Bent_seat_tube_PROXY': 'seat_tube', 'BB_shell_PROXY': 'bb_shell'}
    assert {aliases.get(name, name) for name in commands} == set(bodies)
    assert len(commands) == len(set(commands)) == len(bodies)
    for tube in solved['resolved_extra_tubes']:
        body = bodies['extra_tube_' + tube['id'].replace('-', '_')]
        assert [body['start'], body['end']] == [tube['start'], tube['end']]
    for tube in solved['generated_tubes']:
        assert [bodies[tube['body_name']]['start'], bodies[tube['body_name']]['end']] == axes[tube['id']]
    assert document == before


def test_mixte_rails_cross_both_stations_and_finish_at_retained_rear_members():
    document = legacy_study('mixte')
    solved = native_runtime.run('project.tandem', {'document': document, 'configuration': {}})
    axes = assert_mechanical_connections(solved, document)
    assert len(solved['generated_tubes']) == 4
    for side in ('drive', 'left'):
        station = axes[f'mixte-{side}-station']
        rear = axes[f'mixte-{side}-rear']
        assert station[1] == rear[0]
        assert rear[1] == solved['wheels']['rear']['center_mm']
        assert rear[1] == axes['seat-stay'][1] == axes['chain-stay'][1]
    # Old single-bike mixte wizard drafts remain readable and resolve to the
    # connected tandem rails, without changing the stored input document.
    old = copy.deepcopy(document)
    old.pop('special_frame', None)  # Legacy wizard files contained only the reference frame.
    old['geometry']['topology'] = topology_changes('mixte')
    legacy_before = copy.deepcopy(old)
    upgraded = native_runtime.run('project.tandem', {'document': old, 'configuration': {}})
    assert_mechanical_connections(upgraded, old)
    assert upgraded['resolved_extra_tubes'] == solved['resolved_extra_tubes']
    assert upgraded['generated_tubes'] == solved['generated_tubes']
    assert old == legacy_before
    assert load_tandem_document(create_tandem_document(old).model_dump(mode='json'))[1] == upgraded


def test_mixte_uses_the_declared_tapered_head_tube_surface():
    document = legacy_study('mixte')
    document['geometry']['head_upper_od'] = document['geometry']['head_od'] - 2
    solved = native_runtime.run('project.tandem', {'document': document, 'configuration': {}})
    assert_mechanical_connections(solved, document)


def test_chained_front_host_can_share_a_name_with_a_tandem_member():
    document = legacy_study('branched')
    # Custom standalone studies have no catalog variant declaration.
    document.pop('special_frame', None)
    for tube in document['geometry']['topology']['extra_tubes']:
        if tube['id'] == 'trave-principale':
            tube['id'] = 'boom'
        for end in ('start', 'end'):
            if tube[end]['tube'] == 'trave-principale':
                tube[end]['tube'] = 'boom'
    solved = native_runtime.run('project.tandem', {'document': document, 'configuration': {}})
    assert_mechanical_connections(solved, document)
    assert compile_tandem(document)['tandem'] == solved


def test_hosted_joint_uses_its_resolved_material_attachment():
    document = legacy_study('branched')
    # Custom standalone studies have no catalog variant declaration.
    document.pop('special_frame', None)
    topology = document['geometry']['topology']
    topology['joints'] = [{'id': 'branch-node',
        'host': {'tube': 'trave-principale', 'fraction': 0.45}}]
    branch = next(tube for tube in topology['extra_tubes'] if tube['id'] == 'montante-ramo')
    branch['end'] = {'tube': 'joint:branch-node', 'fraction': 0}
    solved = native_runtime.run('project.tandem', {'document': document, 'configuration': {}})
    assert_mechanical_connections(solved, document)
    assert create_tandem_document(document).configuration == solved['configuration']


@pytest.mark.parametrize('defect', ['obsolete_axle', 'duplicate', 'unbraced', 'dangling_joint'])
def test_unsupported_mechanics_never_claim_save_or_build_eligibility(defect):
    document = legacy_study('step-through')
    # Custom standalone studies have no catalog variant declaration.
    document.pop('special_frame', None)
    topology = document['geometry']['topology']
    if defect == 'obsolete_axle':
        topology['extra_tubes'][0]['end']['tube'] = 'rear_axle'
    elif defect == 'duplicate':
        duplicate = copy.deepcopy(topology['extra_tubes'][0])
        duplicate['id'] = 'duplicate-member'
        duplicate['start'], duplicate['end'] = duplicate['end'], duplicate['start']
        topology['extra_tubes'].append(duplicate)
    elif defect == 'unbraced':
        topology['extra_tubes'] = []
    else:
        topology['joints'] = [{'id': 'floating', 'position_mm': [250, 80, 300]}]
        topology['extra_tubes'].append({'id': 'dangling-branch',
            'start': {'tube': 'seat_tube', 'fraction': 0.6},
            'end': {'tube': 'joint:floating', 'fraction': 0}, 'diameter_mm': 16, 'wall_mm': 0.8})
    before = copy.deepcopy(document)
    solved = native_runtime.run('project.tandem', {'document': document, 'configuration': {}})
    assert solved['frame_connectivity'] is None
    with pytest.raises(ValueError, match='spatially connected'):
        compile_tandem(document)
    with pytest.raises(ValueError, match='spatially connected'):
        create_tandem_document(document)
    assert document == before


@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires SolidCraft')
@pytest.mark.parametrize('topology', VARIANTS)
@pytest.mark.asyncio
async def test_real_wizard_variant_native_and_step_reopen(topology, tmp_path):
    from pathlib import Path
    from bikecraft.solidcraft import build_tandem
    document = legacy_study(topology)
    report = await build_tandem(document, {'boom_x_mm': 805, 'stoker_bb_z_mm': 27}, root=tmp_path)
    assert report['body_count'] == (16 if topology == 'mixte' else 11)
    validation = json.loads((Path(report['directory'])/'validation.json').read_text())
    assert all(row['passed'] for row in validation['tube_checks'])
    for kind in ('native_roundtrip', 'step_roundtrip'):
        assert len(validation[kind]['body_checks']) == report['body_count']
        assert all(row['passed'] for row in validation[kind]['body_checks'])
    assert Path(report['native']).stat().st_size > 0
    assert Path(report['step']).stat().st_size > 0
