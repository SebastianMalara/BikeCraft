"""Compare complete native project transactions against the reference engine.

Run with BIKECRAFT_RUST_INTEGRATION=1 after building the release host.
"""
import copy

import pytest

from bikecraft.assembly import AssemblyDocument, effective_frame
from bikecraft.projects import geometry_controls
from bikecraft.specifications import load_document
from bikecraft.reference_engine import execute as python_execute
from test_core_contract import fixture, request
from test_rust_core import equivalent as compare_result, native  # noqa: F401


def equivalent(native, operation, payload):
    result = compare_result(native, operation, payload)
    if not result['ok']:
        reference = python_execute(request(operation, payload, request_id='parity'))
        # Error messages are engine-specific prose; compare every code and path.
        assert [(e['code'], e['path']) for e in result['errors']] == [
            (e['code'], e['path']) for e in reference['errors']]
        assert all(isinstance(e['message'], str) and e['message'] for e in result['errors'])
    return result


def controls(document):
    return geometry_controls(load_document(document))


@pytest.mark.parametrize(('mode', 'keys'), [
    ('reach_stack', ('reach', 'stack')),
    ('effective_top_tube_stack', ('effective_top_tube', 'stack')),
    ('effective_top_tube_angle', ('effective_top_tube', 'top_tube_angle')),
    ('front_center_head_length', ('front_center', 'head_length')),
])
def test_front_geometry_modes_complete_documents(native, mode, keys):
    doc = fixture('gravel')
    c = controls(doc)
    values = {key: c[key] for key in keys}
    equivalent(native, 'project.geometry', {'document': doc, 'mode': mode, 'values': values})
    values[keys[0]] += 4
    equivalent(native, 'project.geometry', {'document': doc, 'mode': mode, 'values': values})


@pytest.mark.parametrize('rear', ['chainstay', 'rear_horizontal'])
@pytest.mark.parametrize('bb', ['bb_drop', 'bb_height'])
def test_rear_and_bb_modes_with_unequal_wheels(native, rear, bb):
    doc = fixture('gravel')
    doc['geometry']['front_tire_height'] = 52
    doc['geometry']['rear_tire_height'] = 32
    c = controls(doc)
    values = {'reach': c['reach'], 'stack': c['stack'], rear: c[rear] + 2, bb: c[bb] + 3}
    equivalent(native, 'project.geometry', {'document': doc, 'mode': 'reach_stack', 'values': values})


@pytest.mark.parametrize(('mode', 'keys'), [
    ('reach_stack', ('reach', 'stack')),
    ('effective_top_tube_stack', ('effective_top_tube', 'stack')),
    ('effective_top_tube_angle', ('effective_top_tube', 'top_tube_angle')),
    ('front_center_head_length', ('front_center', 'head_length')),
])
def test_assembly_geometry_modes_and_wheel_changes(native, mode, keys):
    doc = fixture('assembly_flat')
    assembly = AssemblyDocument.model_validate(doc)
    effective = assembly.frame.model_copy(update={'geometry': effective_frame(assembly)})
    c = geometry_controls(effective)
    values = {key: c[key] for key in keys}
    values[keys[0]] += 2
    equivalent(native, 'project.geometry', {'document': doc, 'mode': mode, 'values': values,
        'wheel_changes': {'front': {'tire_height_mm': 40}}, 'front_end_changes': {'stem_length_mm': 95}})


def test_frame_locks_and_evidence_preserved(native):
    doc = fixture('gravel')
    equivalent(native, 'project.geometry', {'document': doc, 'changes': {'reach': 399},
               'constraints': {'locked_fields': ['reach'], 'rear_mode': 'rear_horizontal'}})
    locked = copy.deepcopy(doc)
    locked['constraints']['locked_fields'] = ['reach']
    c = controls(locked)
    for payload in [
        {'changes': {'reach': 400}, 'constraints': {'locked_fields': []}},
        {'mode': 'effective_top_tube_stack', 'values': {'effective_top_tube': c['effective_top_tube'], 'stack': c['stack'] + 5}},
    ]:
        equivalent(native, 'project.geometry', {'document': locked, **payload})
    frame_locked = copy.deepcopy(doc)
    frame_locked['constraints']['frame_locked'] = True
    equivalent(native, 'project.geometry', {'document': frame_locked, 'changes': {'fork_offset': 47}})
    equivalent(native, 'project.geometry', {'document': frame_locked, 'changes': {'seat_angle': 75}})
    c = controls(frame_locked)
    equivalent(native, 'project.geometry', {'document': frame_locked, 'changes': {'fork_offset': 47},
        'mode': 'front_center_head_length', 'values': {'front_center': c['front_center'], 'head_length': c['head_length']}})
    bb_locked = copy.deepcopy(doc)
    bb_locked['constraints']['locked_fields'] = ['bb_drop']
    c = controls(bb_locked)
    equivalent(native, 'project.geometry', {'document': bb_locked, 'mode': 'reach_stack',
        'values': {'reach': c['reach'], 'stack': c['stack'], 'bb_height': c['bb_height'] + 5}})


def test_assembly_wheel_front_end_and_locks(native):
    doc = fixture('assembly_flat')
    equivalent(native, 'project.geometry', {'document': doc,
        'wheel_changes': {'rear': {'tire_height_mm': 47}},
        'front_end_changes': {'handlebar_kind': 'drop', 'drop_width_mm': 440},
        'constraints': {'locked_fields': ['reach']}})
    locked = copy.deepcopy(doc)
    locked['frame']['constraints']['locked_fields'] = ['rear_tire_height']
    equivalent(native, 'project.geometry', {'document': locked, 'wheel_changes': {'rear': {'tire_height_mm': 47}}})
    equivalent(native, 'project.geometry', {'document': doc, 'changes': {'rear_tire_height': 47}})
    equivalent(native, 'project.geometry', {'document': fixture('road'), 'wheel_changes': {'rear': {'tire_height_mm': 47}}})
    equivalent(native, 'project.geometry', {'document': doc, 'front_end_changes': {'drop_width_mm': -1}})
    absent = copy.deepcopy(doc)
    absent['front_end'] = None
    equivalent(native, 'project.geometry', {'document': absent, 'front_end_changes': {'stem_length_mm': 95}})
    equivalent(native, 'project.geometry', {'document': doc, 'wheel_changes': {'rear': {'tire_height_mm': -1}}})
    equivalent(native, 'project.geometry', {'document': doc, 'wheel_changes': {'invalid': {'tire_height_mm': 47}}})


@pytest.mark.parametrize('payload', [
    {'mode': 'unknown', 'values': {}},
    {'mode': 'reach_stack'},
    {'values': {'reach': 390, 'stack': 580}},
    {'mode': 'reach_stack', 'values': {'reach': 390}},
    {'mode': 'reach_stack', 'values': {'reach': True, 'stack': 580}},
    {'mode': 'reach_stack', 'values': {'reach': 390, 'stack': 580, 'chainstay': 430, 'rear_horizontal': 420}},
    {'mode': 'reach_stack', 'values': {'reach': 390, 'stack': 580, 'bb_drop': 70, 'bb_height': 270}},
    {'mode': 'reach_stack', 'values': {'reach': 390, 'stack': 580, 'bb_height': 10000}},
    {'mode': 'effective_top_tube_angle', 'values': {'effective_top_tube': 560, 'top_tube_angle': 89}},
    {'mode': 'reach_stack', 'values': {'reach': 390, 'stack': 580, 'rear_horizontal': 420}, 'constraints': {'rear_mode': 'chainstay'}},
    {'mode': 'reach_stack', 'values': {'reach': 390, 'stack': 580, 'bb_height': 270}, 'constraints': {'bb_mode': 'bb_drop'}},
    {'mode': 'reach_stack', 'values': {'reach': 390, 'stack': 580, 'rear_horizontal': 0}},
    {'mode': 'reach_stack', 'values': {'reach': 390, 'stack': 580, 'extra': 1}},
    {'changes': {'unknown': 1}},
    {'changes': {'reach': 100}},
    {'constraints': {'locked_fields': ['effective_top_tube']}},
])
def test_invalid_transactions(native, payload):
    equivalent(native, 'project.geometry', {'document': fixture('gravel'), **payload})


def test_invalid_new_project_error_classification(native):
    equivalent(native, 'project.new', {'preset': 'unknown'})
    equivalent(native, 'project.new', {'name': '   '})
