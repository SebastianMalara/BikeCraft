"""Native core geometry transactions for the original topology presets."""
import copy
import json
from pathlib import Path

import pytest

from bikecraft import native_runtime

ROOT = Path(__file__).resolve().parents[1]
ROAD = ROOT / 'tests/fixtures/core_contract/v1/road.json'
ASSEMBLY = ROOT / 'tests/fixtures/core_contract/v1/assembly_flat.json'
FLAT_STEP = ROOT / 'examples/step-through-study.json'
PRESETS = ('diamond', 'step-through', 'mixte', 'branched')

requires_core = pytest.mark.skipif(not native_runtime.binary_path().is_file(),
                                   reason='Requires a local native core build')


EXPECTED = {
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


def apply_preset(document, preset):
    return native_runtime.run('project.geometry', {
        'document': document, 'changes': {'topology': EXPECTED[preset][0]},
    })['document']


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


@requires_core
def test_every_preset_is_applicable_to_a_normalized_frame():
    document = json.loads(ROAD.read_text(encoding='utf-8'))
    source = copy.deepcopy(document)
    for preset in PRESETS:
        updated = apply_preset(document, preset)
        geometry = updated['geometry']
        if EXPECTED[preset][0] is None:
            assert 'topology' not in geometry
        else:
            assert_topology(geometry['topology'], EXPECTED[preset][0])
        assert_preserved(strip_topology(document), strip_topology(updated))
        solved = native_runtime.run('frame.solve', {'document': updated})
        assert set(solved['tubes']) == EXPECTED[preset][1]
        assert [member['id'] for member in solved.get('extra_tubes', [])] == EXPECTED[preset][2]
    assert document == source


@requires_core
def test_presets_apply_to_an_assembly_without_touching_its_components():
    document = json.loads(ASSEMBLY.read_text(encoding='utf-8'))
    source = copy.deepcopy(document)
    for preset in PRESETS:
        updated = apply_preset(document, preset)
        assert_preserved(strip_topology(document), strip_topology(updated))
        assert set(document) <= set(updated)
        solved = native_runtime.run('assembly.solve', {'document': updated})
        assert ('top_tube' in solved['geometry']['tubes']) == (preset in ('diamond', 'step-through'))
        if preset == 'branched':
            assert 'down_tube' not in solved['geometry']['tubes']
            assert [member['id'] for member in solved['geometry']['extra_tubes']] == [
                'montante-ramo', 'trave-principale']
    assert document == source


@requires_core
def test_flat_step_through_document_can_switch_to_the_diamond_preset():
    document = json.loads(FLAT_STEP.read_text(encoding='utf-8'))
    updated = apply_preset(document, 'diamond')
    assert 'topology' not in updated['geometry']
    solved = native_runtime.run('frame.solve', {'document': updated})
    assert {'top_tube', 'down_tube'} <= set(solved['tubes'])
    assert not solved.get('extra_tubes')


@requires_core
def test_compatible_components_survive_a_preset_in_the_core():
    document = json.loads(ASSEMBLY.read_text(encoding='utf-8'))
    document['accessories'] = [{'id': 'water', 'tube': 'down_tube', 'equipment': 'bosses'}]
    document['pump'] = {'tube': 'seat_tube'}
    document['cables'] = {'guides': [{'id': 'guide-a', 'tube': 'seat_tube'}]}
    document['cargo'] = {'frame_bag': {
        'outline_mm': [[70, 140], [140, 270], [-10, 280]]}}
    source = copy.deepcopy(document)
    updated = apply_preset(document, 'step-through')
    assert_preserved(strip_topology(document), strip_topology(updated))
    solved = native_runtime.run('assembly.solve', {'document': updated})
    assert 'top_tube' in solved['geometry']['tubes']
    assert_preserved(source['accessories'], updated['accessories'])
    assert updated['pump']['tube'] == 'seat_tube'
    assert updated['cables']['guides'][0]['tube'] == 'seat_tube'
    assert_preserved(source['cargo'], updated['cargo'])
    assert solved['accessories'] and solved['pump'] and solved['cargo']
