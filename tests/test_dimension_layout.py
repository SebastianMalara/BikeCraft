"""Project-level storage for Studio's standard dimension lanes."""
import json
from pathlib import Path

import pytest

from bikecraft.assembly import load_project
from bikecraft.specifications import load_document


@pytest.mark.parametrize('name', ['albarda-m.json', 'gravel-seating.json'])
def test_layout_round_trips_in_frames_and_assemblies(name):
    example = Path(__file__).resolve().parents[1] / 'examples' / name
    stored = load_project(json.loads(example.read_text())).model_dump(mode='json')
    frame = stored.get('frame', stored)
    assert 'dimension_layout' not in frame
    frame['dimension_layout'] = {'reach': -3, 'wheelbase': 0, 'head_angle': 4}
    assert load_project(stored).model_dump(mode='json') == stored
    frame['dimension_layout'] = {}
    canonical = load_project(stored).model_dump(mode='json')
    assert 'dimension_layout' not in canonical.get('frame', canonical)


@pytest.mark.parametrize('bad_layout', [
    {'other': 1}, {'reach': 1.0}, {'reach': True}, {'reach': '1'},
    {'reach': 21}, {'reach': -21}, None, [],
])
def test_layout_rejects_unknown_dimensions_and_invalid_steps(bad_layout):
    frame = load_document({}).model_dump(mode='json')
    with pytest.raises(ValueError):
        load_document({**frame, 'dimension_layout': bad_layout})
