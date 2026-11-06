import math

import pytest

from bikecraft.geometry import solve
from bikecraft.projects import (apply_geometry_controls, create_project,
                                geometry_controls, list_project_presets)
from bikecraft.specifications import load_document


def test_preset_documents_are_independent_valid_assumptions():
    presets = list_project_presets()
    assert {p['id'] for p in presets} == {'blank', 'road', 'gravel', 'rigid_mtb'}
    for preset in presets:
        doc = create_project(preset['id'])
        assert doc.geometry.source_id == 'user-project'
        assert doc.geometry.seat_bend_offset == 0
        assert doc.evidence['reach'].basis == 'assumed'
        assert doc.evidence['seat_angle'].basis == 'assumed'
        assert load_document(doc.model_dump()) == doc
        result = solve(doc.geometry)
        assert all(tube['length'] > 0 and tube['trim_end'] >= 0 for tube in result['tubes'].values())
    assert create_project(name=' My frame ').geometry.name == 'My frame'
    with pytest.raises(ValueError):
        create_project('missing')
    with pytest.raises(ValueError):
        create_project(name='  ')
    with pytest.raises(ValueError):
        create_project([])


def test_effective_top_tube_follows_bb_seat_chord_and_round_trips():
    doc = create_project('gravel')
    spec = doc.geometry
    controls = geometry_controls(doc)
    seat_x_at_stack = -spec.stack / math.tan(math.radians(spec.seat_angle))
    assert controls['effective_top_tube'] == pytest.approx(spec.reach - seat_x_at_stack)
    revised = apply_geometry_controls(doc, 'effective_top_tube_stack',
                                      {'effective_top_tube': controls['effective_top_tube'], 'stack': spec.stack})
    assert revised == doc
    moved = apply_geometry_controls(doc, 'effective_top_tube_stack',
                                    {'effective_top_tube': controls['effective_top_tube'], 'stack': spec.stack + 10})
    assert geometry_controls(moved)['effective_top_tube'] == pytest.approx(controls['effective_top_tube'])
    assert moved.geometry.reach < spec.reach
    assert moved.evidence['reach'].basis == 'declared'
    assert moved.evidence['seat_angle'] == doc.evidence['seat_angle']
    assert moved.origin_format == doc.origin_format
    assert doc.geometry.stack == spec.stack
    direct = apply_geometry_controls(moved, 'reach_stack', {'reach': spec.reach, 'stack': spec.stack})
    assert geometry_controls(direct) == pytest.approx(controls)


@pytest.mark.parametrize('mode,values', [
    ('unknown', {'reach': 390, 'stack': 580}),
    ('reach_stack', {'reach': 390}),
    ('reach_stack', {'reach': 390, 'stack': 580, 'other': 1}),
    ('reach_stack', {'reach': True, 'stack': 580}),
    ('reach_stack', {'reach': float('nan'), 'stack': 580}),
    ('reach_stack', {'reach': 99, 'stack': 580}),
    ('effective_top_tube_stack', {'effective_top_tube': 100, 'stack': 580}),
    ('reach_stack', {'reach': 690, 'stack': 580}),
])
def test_invalid_controls_leave_document_untouched(mode, values):
    doc = create_project()
    before = doc.model_dump()
    with pytest.raises(ValueError):
        apply_geometry_controls(doc, mode, values)
    assert doc.model_dump() == before
