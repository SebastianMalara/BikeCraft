"""Contract coverage for the six metal archetypes and their three size grades."""
import json

import pytest

from bikecraft import native_runtime as core
from bikecraft.projects import create_project

MATRIX = {
    'endurance_road': 'road',
    'aluminium_gravel': 'mixed',
    'trail_hardtail': 'trail',
    'city_diamond': 'city',
    'steel_bikepacking': 'mixed',
    'loaded_touring': 'touring',
}

PRESETS = [
    (f'metal_{family}_{size.lower()}', purpose, family, size)
    for family, purpose in MATRIX.items()
    for size in 'SML'
]


def test_catalog_exposes_complete_selection_matrix():
    rows = core.run('project.presets', {})['presets']
    assert {(row['id'], row['purpose'], row['archetype'], row['size'])
            for row in rows if 'archetype' in row} == set(PRESETS)
    assert len({row['label'] for row in rows}) == len(rows)


@pytest.mark.parametrize('preset,family', [(row[0], row[2]) for row in PRESETS], ids=[row[0] for row in PRESETS])
def test_metal_starter_geometry_and_evidence_round_trip(preset, family):
    document = core.run('project.new', {'preset': preset})['document']
    assert document == create_project(preset).model_dump(mode='json')
    normalized = core.run('document.normalize', {'document': json.loads(json.dumps(document))})
    assert normalized['document'] == document
    spec = document['geometry']
    for field in ('stack', 'reach', 'head_angle', 'seat_length', 'front_bsd', 'rear_bsd',
                  'rear_tire_width', 'fork_length', 'fork_offset', 'lower_headset_stack'):
        entry = document['evidence'][field]
        assert entry['basis'] == 'assumed'
        assert entry['reference'].endswith('/metal-starters.md') and entry['note']
    steel = family in ('steel_bikepacking', 'loaded_touring')
    assert spec['seat_od'] == (28.6 if steel else 34.9)
    assert spec['top_tube']['code'] == ('nominal/28.6x0.9x650' if steel else 'nominal/34.9x1x750')
    expected_bsd = 584 if family == 'loaded_touring' else 622
    assert spec['front_bsd'] == spec['rear_bsd'] == expected_bsd
    if family == 'trail_hardtail':
        assert '120 mm travel, 25% sag' in document['evidence']['fork_length']['note']
        assert spec['fork_length'] == pytest.approx(500, abs=1)
    solved = core.run('frame.solve', {'document': document})
    ground = solved['ground_metrics']
    assert abs(solved['ground_pitch_deg']) < 0.001
    assert ground['stack_mm'] == pytest.approx(spec['stack'], abs=0.001)
    assert ground['reach_mm'] == pytest.approx(spec['reach'], abs=0.001)
    assert 45 < ground['trail_mm'] < 125
    assert 700 < ground['standover_mm'] < 850
    if 'rear_triangle' in spec:
        fitted = core.run('assembly.drivetrain', {'document': document})['document']
        assembled = core.run('assembly.solve', {'document': fitted})
        rows = assembled['geometry']['rear_triangle']['clearance']['rows']
        gaps = [row['lower_mm'] for row in rows if row['target_id'] == 'rear_tire']
        assert len(gaps) == 4 and min(gaps) > 6
    changed = core.run('project.geometry', {'document': document, 'changes': {'reach': spec['reach'] + 2}})
    assert changed['document']['geometry']['reach'] == spec['reach'] + 2
    assert changed['document']['evidence']['fork_length'] == document['evidence']['fork_length']
