"""Studio topology presets: pure contract plus real native-core application."""
import copy
import json
from pathlib import Path
import shutil
import subprocess

import pytest

from bikecraft import native_runtime

ROOT = Path(__file__).resolve().parents[1]
ROAD = ROOT / 'tests/fixtures/core_contract/v1/road.json'
ASSEMBLY = ROOT / 'tests/fixtures/core_contract/v1/assembly_flat.json'
FLAT_STEP = ROOT / 'examples/step-through-study.json'
PRESETS = ('diamond', 'step-through', 'mixte', 'branched')

node = shutil.which('node')
requires_node = pytest.mark.skipif(node is None, reason='Node is required for the Studio module test')
requires_core = pytest.mark.skipif(not native_runtime.binary_path().is_file(),
                                   reason='Requires a local native core build')


def payloads(document_path, tmp_path):
    """Ask the browser module for the four one-transaction payloads."""
    destination = tmp_path / 'document.json'
    destination.write_text(document_path.read_text(encoding='utf-8'), encoding='utf-8')
    script = """
import fs from 'node:fs';
import {pathToFileURL} from 'node:url';
const [modulePath, documentPath, ids] = process.argv.slice(1);
const {topologyPresetPayload} = await import(pathToFileURL(modulePath));
const document = JSON.parse(fs.readFileSync(documentPath, 'utf8'));
const payloads = Object.fromEntries(JSON.parse(ids).map(id => [id, topologyPresetPayload(document, id)]));
process.stdout.write(JSON.stringify(payloads));
"""
    result = subprocess.run(
        [node, '--input-type=module', '-e', script,
         str(ROOT / 'src/bikecraft/studio_assets/topology-presets.js'),
         str(destination), json.dumps(list(PRESETS))],
        check=True, capture_output=True, text=True, timeout=30,
    )
    return json.loads(result.stdout)


@requires_node
def test_node_contract_is_green():
    result = subprocess.run([node, 'scripts/test_topology_presets.cjs'],
                            capture_output=True, text=True, timeout=30)
    assert result.returncode == 0, result.stderr + result.stdout
    assert 'topology presets tests passed' in result.stdout


def strip_topology(document):
    """Copy a normalized frame/assembly document without its topology field."""
    result = copy.deepcopy(document)
    frame = result['frame'] if result.get('assembly_version') is not None else result
    geometry = frame['geometry'] if 'geometry' in frame else frame
    geometry.pop('topology', None)
    return result


def assert_preserved(before, after):
    """Every original value survives; normalization may add default fields."""
    if isinstance(before, dict):
        assert isinstance(after, dict)
        for key, value in before.items():
            assert key in after, key
            assert_preserved(value, after[key])
    elif isinstance(before, list):
        assert isinstance(after, list) and len(before) == len(after)
        for expected, actual in zip(before, after):
            assert_preserved(expected, actual)
    else:
        assert before == after


def assert_topology(actual, expected):
    if expected is None:
        assert actual is None
        return
    assert actual['omit_top_tube'] == expected.get('omit_top_tube', False)
    assert actual.get('omit_down_tube', False) == expected.get('omit_down_tube', False)
    assert actual.get('extra_tubes', []) == expected.get('extra_tubes', [])


@requires_node
@requires_core
def test_every_preset_is_applicable_to_a_normalized_frame(tmp_path):
    document = json.loads(ROAD.read_text(encoding='utf-8'))
    source = copy.deepcopy(document)
    transactions = payloads(ROAD, tmp_path)
    assert set(transactions) == set(PRESETS)
    expected = {
        'diamond': (None, {'top_tube', 'down_tube'}, []),
        'step-through': ({'step_through': {}}, {'top_tube', 'down_tube'}, []),
        'mixte': ({'omit_top_tube': True, 'extra_tubes': [
            {'id': 'longherone-destro', 'start': {'tube': 'head_tube', 'fraction': 0.45},
             'end': {'tube': 'rear_axle', 'fraction': 0}, 'diameter_mm': 16, 'wall_mm': 0.8},
            {'id': 'longherone-sinistro', 'start': {'tube': 'head_tube', 'fraction': 0.45},
             'end': {'tube': 'rear_axle', 'fraction': 1}, 'diameter_mm': 16, 'wall_mm': 0.8},
        ]}, {'down_tube'}, ['longherone-destro', 'longherone-sinistro']),
        'branched': ({'omit_top_tube': True, 'omit_down_tube': True, 'extra_tubes': [
            {'id': 'montante-ramo', 'start': {'tube': 'bb_shell', 'fraction': 0.5},
             'end': {'tube': 'trave-principale', 'fraction': 0.45}, 'diameter_mm': 25.4, 'wall_mm': 1},
            {'id': 'trave-principale', 'start': {'tube': 'seat_tube', 'fraction': 0.7},
             'end': {'tube': 'head_tube', 'fraction': 0.8}, 'diameter_mm': 31.8, 'wall_mm': 1},
        ]}, set(), ['montante-ramo', 'trave-principale']),
    }
    for preset in PRESETS:
        payload = transactions[preset]
        assert set(payload) == {'operation', 'changes'}
        assert payload['operation'] == 'project.geometry'
        assert set(payload['changes']) == {'topology'}
        assert payload['changes']['topology'] == expected[preset][0]
        updated = native_runtime.run(
            payload['operation'], {'document': document, 'changes': payload['changes']})['document']
        geometry = updated['geometry']
        if payload['changes']['topology'] is None:
            assert 'topology' not in geometry
        else:
            assert_topology(geometry['topology'], payload['changes']['topology'])
        assert_preserved(strip_topology(document), strip_topology(updated))
        solved = native_runtime.run('frame.solve', {'document': updated})
        assert set(solved['tubes']) == expected[preset][1]
        assert [member['id'] for member in solved.get('extra_tubes', [])] == expected[preset][2]
    assert document == source


@requires_node
@requires_core
def test_presets_apply_to_an_assembly_without_touching_its_components(tmp_path):
    document = json.loads(ASSEMBLY.read_text(encoding='utf-8'))
    source = copy.deepcopy(document)
    transactions = payloads(ASSEMBLY, tmp_path)
    for preset in PRESETS:
        payload = transactions[preset]
        updated = native_runtime.run(
            payload['operation'], {'document': document, 'changes': payload['changes']})['document']
        assert_preserved(strip_topology(document), strip_topology(updated))
        assert set(document) <= set(updated)
        solved = native_runtime.run('assembly.solve', {'document': updated})
        assert ('top_tube' in solved['geometry']['tubes']) == (preset in ('diamond', 'step-through'))
        if preset == 'branched':
            assert 'down_tube' not in solved['geometry']['tubes']
            assert [member['id'] for member in solved['geometry']['extra_tubes']] == [
                'montante-ramo', 'trave-principale']
    assert document == source


@requires_node
@requires_core
def test_flat_step_through_document_can_switch_to_the_diamond_preset(tmp_path):
    document = json.loads(FLAT_STEP.read_text(encoding='utf-8'))
    transactions = payloads(FLAT_STEP, tmp_path)
    updated = native_runtime.run(
        transactions['diamond']['operation'],
        {'document': document, 'changes': transactions['diamond']['changes']})['document']
    assert 'topology' not in updated['geometry']
    solved = native_runtime.run('frame.solve', {'document': updated})
    assert {'top_tube', 'down_tube'} <= set(solved['tubes'])
    assert not solved.get('extra_tubes')


@requires_node
@requires_core
def test_compatible_components_survive_a_preset_in_the_core(tmp_path):
    document = json.loads(ASSEMBLY.read_text(encoding='utf-8'))
    document['accessories'] = [{'id': 'water', 'tube': 'down_tube', 'equipment': 'bosses'}]
    document['pump'] = {'tube': 'seat_tube'}
    document['cables'] = {'guides': [{'id': 'guide-a', 'tube': 'seat_tube'}]}
    document['cargo'] = {'frame_bag': {
        'outline_mm': [[70, 140], [140, 270], [-10, 280]]}}
    source = copy.deepcopy(document)
    payload = payloads(ASSEMBLY, tmp_path)['step-through']
    updated = native_runtime.run(
        payload['operation'], {'document': document, 'changes': payload['changes']})['document']
    assert_preserved(strip_topology(document), strip_topology(updated))
    solved = native_runtime.run('assembly.solve', {'document': updated})
    assert 'top_tube' in solved['geometry']['tubes']
    assert_preserved(source['accessories'], updated['accessories'])
    assert updated['pump']['tube'] == 'seat_tube'
    assert updated['cables']['guides'][0]['tube'] == 'seat_tube'
    assert_preserved(source['cargo'], updated['cargo'])
    assert solved['accessories'] and solved['pump'] and solved['cargo']
