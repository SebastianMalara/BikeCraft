"""The shared feature placement (#225) through the CLI, MCP and document reopen."""
import json
import os
from pathlib import Path
import subprocess
import sys

import pytest

from bikecraft import native_runtime, reference_engine, server
from bikecraft.assembly import AssemblyDocument

ROOT = Path(__file__).resolve().parents[1]
HANDOFF = ROOT / 'tests' / 'fixtures' / 'feature_placement' / 'handoff.json'
MOUNTS = [
    {'id': 'bottle', 'count': 2, 'equipment': 'bosses',
     'placement': {'reference': 'joint', 'joint': 'bb', 'offset_mm': 160, 'around': 'angle', 'angle_deg': 0}},
    {'id': 'under', 'count': 1, 'equipment': 'bosses',
     'placement': {'reference': 'percent', 'percent': 30, 'around': 'perimeter', 'perimeter_mm': 47}},
]
GUIDES = [{'id': 'port-a', 'kind': 'port', 'tube': 'down_tube', 'length_mm': 10, 'width_mm': 6,
           'placement': {'reference': 'miter_end', 'offset_mm': 40, 'angle_deg': 90}}]


def cli(*args):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    done = subprocess.run([sys.executable, '-m', 'bikecraft.cli', *map(str, args)],
                          env=env, text=True, capture_output=True, check=False)
    assert done.returncode == 0, done.stderr
    return json.loads(done.stdout)


def run(operation, payload):
    return native_runtime.run(operation, payload)


def test_cli_edits_solves_and_reopens_placements(tmp_path):
    project = tmp_path / 'project.json'
    project.write_text(json.dumps(run('project.new', {'preset': 'road'})['document']))
    mounts = tmp_path / 'mounts.json'
    mounts.write_text(json.dumps(MOUNTS))
    document = cli('accessories', project, mounts)
    assert document['accessories'][0]['placement'] == MOUNTS[0]['placement']
    assert 'clock_deg' not in document['accessories'][0]
    project.write_text(json.dumps(document))
    document = cli('cables', project, '--changes', json.dumps({'guides': GUIDES}))
    assert document['cables']['guides'][0]['placement']['reference'] == 'miter_end'
    project.write_text(json.dumps(document))
    solved = cli('assembly-solve', project)
    bottle = solved['accessories']['mounts'][0]
    first, second = (boss['placement'] for boss in bottle['bosses'])
    assert first['feature_id'] == 'bottle_boss_1' and first['host'] == 'down_tube'
    assert first['reference']['kind'] == 'joint' and first['angle_deg'] == pytest.approx(0, abs=1e-9)
    assert second['station_mm'] - first['station_mm'] == pytest.approx(64)
    under = solved['accessories']['mounts'][1]['placement']
    assert under['perimeter_mm'] == pytest.approx(47)
    port = solved['cables']['guides'][0]['placement']
    assert port['reference']['joint'] == 'down_head'
    assert port['station_mm'] == pytest.approx(port['reference']['edge_station_mm'] - 40)
    drilling = solved['cables']['drillings'][0]
    assert drilling['clock_deg'] is None and drilling['angle_deg'] == pytest.approx(90)
    reopened = run('document.normalize', {'document': document})['document']
    assert reopened == document


def test_mcp_accepts_and_reports_placements():
    project = server.project_new('road')['document']
    edited = server.assembly_accessories(project, MOUNTS)
    assert edited['accessories']['mounts'][0]['bosses'][0]['placement']['reference']['joint'] == 'bb'
    edited = server.assembly_cables(edited['document'], {'guides': GUIDES})
    assert edited['cables']['guides'][0]['placement']['normal'] == pytest.approx(
        edited['cables']['guides'][0]['placement']['radial'])
    solved = server.assembly_solve(AssemblyDocument.model_validate(edited['document']))
    assert solved['accessories']['mounts'][1]['placement']['perimeter_mm'] == pytest.approx(47)
    with pytest.raises(Exception, match='Invalid feature placement'):
        server.assembly_accessories(project, [{'id': 'bad', 'placement': {'reference': 'joint'}}])
    with pytest.raises(Exception, match='either placement or'):
        server.assembly_accessories(project, [{'id': 'mixed', 'clock_deg': 10, 'placement': {}}])


def test_reference_engine_refuses_placements_it_cannot_resolve():
    project = run('project.new', {'preset': 'road'})['document']
    document = run('assembly.accessories', {'document': project, 'mounts': MOUNTS})['document']
    response = reference_engine.execute({'contract_version': 1, 'operation': 'assembly.solve',
                                         'payload': {'document': document}})
    assert not response['ok'] and 'native core' in response['errors'][0]['message']


def handoff():
    """Resolved placements G3 and G5 build on: legacy and migrated, joint,
    miter edge, perimeter and face modes."""
    road = run('project.new', {'preset': 'road'})['document']
    legacy = run('assembly.accessories', {'document': road, 'mounts': [
        {'id': 'bottle', 'count': 2, 'clock_deg': 90}]})['document']
    solved = run('assembly.solve', {'document': legacy})
    mount = solved['accessories']['mounts'][0]
    migrated = run('assembly.accessories', {'document': road, 'mounts': [
        {'id': 'bottle', 'count': 2, 'placement': mount['migrated_placement']}]})['document']
    standard = run('assembly.cables', {'document': migrated, 'changes': {'guides': GUIDES}})['document']
    standard_solved = run('assembly.solve', {'document': standard})
    advanced = json.loads((ROOT / 'examples' / 'advanced-tubing.json').read_text())
    advanced = run('assembly.accessories', {'document': advanced, 'mounts': [
        {'id': 'oval', 'tube': 'top_tube', 'count': 1, 'equipment': 'bosses',
         'placement': {'reference': 'joint', 'joint': 'top_head_joint', 'offset_mm': -120,
                       'around': 'perimeter', 'perimeter_mm': 30}},
        {'id': 'rect', 'tube': 'down_tube', 'count': 1, 'equipment': 'bosses',
         'placement': {'reference': 'end', 'offset_mm': 250, 'around': 'face', 'face': 'left', 'face_offset_mm': 5}},
    ]})['document']
    advanced_solved = run('assembly.solve', {'document': advanced})
    tilted = run('assembly.cables', {'document': road, 'changes': {'guides': [
        {'id': 'tilted-slot', 'kind': 'port', 'tube': 'down_tube', 'length_mm': 10, 'width_mm': 5,
         'channels': 1, 'stand_off_mm': 0, 'placement': {'reference': 'end', 'offset_mm': 80, 'angle_deg': -90},
         'tool': {'tilt_along_deg': 30, 'tilt_side_deg': 10, 'slot_angle_deg': 15, 'end_radius_mm': 2}}]}})['document']
    tilted_solved = run('assembly.solve', {'document': tilted})
    return {
        'convention': 'docs/specs/feature-placement.md',
        'legacy_bottle': {'saved': legacy['accessories'][0], 'resolved': mount['placement'],
                          'bosses': [b['placement'] for b in mount['bosses']],
                          'migrated_placement': mount['migrated_placement']},
        'migrated_bottle': {
            'saved': migrated['accessories'][0],
            'bosses': [b['placement'] for b in standard_solved['accessories']['mounts'][0]['bosses']]},
        'miter_edge_port': {'saved': standard['cables']['guides'][0],
                            'resolved': standard_solved['cables']['guides'][0]['placement'],
                            'drilling': standard_solved['cables']['drillings'][0]},
        'oval_perimeter_boss': {'saved': advanced['accessories'][0],
                                'resolved': advanced_solved['accessories']['mounts'][0]['placement']},
        'rectangular_face_boss': {'saved': advanced['accessories'][1],
                                  'resolved': advanced_solved['accessories']['mounts'][1]['placement']},
        # #227: tool axis, slot size and profile, wall opening and developed outline for #230/#231.
        'tilted_slot_port': {'saved': tilted['cables']['guides'][0],
                             'drilling': tilted_solved['cables']['drillings'][0]},
    }


def test_handoff_fixture_is_current():
    current = handoff()
    if os.environ.get('BIKECRAFT_UPDATE_FIXTURES'):
        HANDOFF.parent.mkdir(parents=True, exist_ok=True)
        HANDOFF.write_text(json.dumps(current, indent=2) + '\n')
    saved = json.loads(HANDOFF.read_text())
    assert _close(json.loads(json.dumps(current)), saved)
    legacy = current['legacy_bottle']['bosses']
    migrated = current['migrated_bottle']['bosses']
    for a, b in zip(legacy, migrated):
        assert a['surface_mm'] == pytest.approx(b['surface_mm'], abs=1e-9)


def _close(a, b, path='$'):
    if isinstance(a, dict):
        assert isinstance(b, dict) and a.keys() == b.keys(), path
        return all(_close(a[k], b[k], f'{path}.{k}') for k in a)
    if isinstance(a, list):
        assert isinstance(b, list) and len(a) == len(b), path
        return all(_close(x, y, f'{path}[{i}]') for i, (x, y) in enumerate(zip(a, b)))
    if isinstance(a, float) or isinstance(b, float):
        assert a == pytest.approx(b, abs=1e-6), path
        return True
    assert a == b, path
    return True
