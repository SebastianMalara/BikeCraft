"""Frame features (#226): threads, port fittings and the feature presets, in the
Python models and through the native core."""
import pytest
from pydantic import ValidationError

from bikecraft import component_library, native_runtime
from bikecraft.accessories import AccessoryMount
from bikecraft.cables import CableGuide

PLACED = {'offset_mm': 150, 'angle_deg': 0}


def run(operation, payload):
    return native_runtime.run(operation, payload)


def test_mount_threads_and_plain_bores_validate():
    assert AccessoryMount.model_validate({'id': 'm', 'thread': 'M5_rivnut', 'placement': PLACED}).thread == 'M5_rivnut'
    assert AccessoryMount.model_validate({'id': 'm', 'thread': 'plain', 'bore_diameter_mm': 6.5}).bore_diameter_mm == 6.5
    for bad in ({'thread': 'plain'}, {'thread': 'M5', 'bore_diameter_mm': 5.0}, {'thread': 'M6'},
                {'thread': 'plain', 'bore_diameter_mm': 2.0},
                {'thread': 'plain', 'bore_diameter_mm': 10.0, 'boss_diameter_mm': 10.0}):
        with pytest.raises(ValidationError):
            AccessoryMount.model_validate({'id': 'm', **bad})
    # Unset threads stay out of saved documents.
    assert 'thread' not in AccessoryMount.model_validate({'id': 'm'}).model_dump()


def test_only_ports_take_fittings():
    port = {'id': 'p', 'kind': 'port', 'length_mm': 8, 'width_mm': 4, 'stand_off_mm': 0}
    assert CableGuide.model_validate({**port, 'fitting': 'drain'}).fitting == 'drain'
    with pytest.raises(ValidationError):
        CableGuide.model_validate({'id': 'g', 'kind': 'stop', 'fitting': 'grommet'})


def test_feature_presets_are_valid_library_entries():
    registry = component_library.library()
    families = {f['family'] for f in registry['families']}
    assert {'feature_boss', 'feature_port'} <= families
    presets = [p for p in registry['presets'] if p['family'] in ('feature_boss', 'feature_port')]
    ids = {p['id'] for p in presets}
    assert {'bottle-bosses-m5-64', 'rivnut-m5-64', 'bb-cable-guide-m5', 'port-entry-down-tube',
            'port-exit-down-tube', 'vent-2', 'drain-4'} <= ids
    for preset in presets:
        component_library.validate_preset(preset)
        assert all(e['basis'] in ('assumed', 'declared', 'measured', 'imported') for e in preset['evidence'].values())


def test_native_core_solves_presets_and_refuses_routes_through_vents():
    registry = component_library.library()
    preset = {p['id']: p for p in registry['presets']}
    document = run('project.new', {'preset': 'road'})['document']
    mount = {**preset['bottle-bosses-m5-64']['parameters'], 'id': 'attacco-1', 'preset': 'bottle-bosses-m5-64'}
    document = run('assembly.accessories', {'document': document, 'mounts': [mount]})['document']
    guides = [{**preset[name]['parameters'], 'id': f'guida-{i}', 'preset': name}
              for i, name in enumerate(('port-entry-down-tube', 'port-exit-down-tube', 'vent-2'), 1)]
    document = run('assembly.cables', {'document': document, 'changes': {'guides': guides}})['document']
    solved = run('assembly.solve', {'document': document})
    bosses = solved['accessories']['mounts'][0]['bosses']
    first, second = (b['placement']['surface_mm'] for b in bosses)
    assert sum((a - b) ** 2 for a, b in zip(first, second)) ** 0.5 == pytest.approx(64)
    assert solved['accessories']['mounts'][0]['thread'] == 'M5'
    assert [g['fitting'] for g in solved['cables']['guides']] == ['grommet', 'grommet', 'vent']
    route = {'id': 'wire', 'purpose': 'rear_brake', 'diameter_mm': 3, 'bend_radius_mm': 30,
             'waypoints': [[300, 0, 600], {'guide': 'guida-3', 'channel': 1}, [-100, 0, 250]]}
    with pytest.raises(Exception, match='vent or drain'):
        run('assembly.cables', {'document': document, 'changes': {'routes': [route]}})


def test_port_tools_validate_in_python_and_solve_in_the_native_core():
    port = {'id': 'p', 'kind': 'port', 'length_mm': 8, 'width_mm': 4, 'stand_off_mm': 0, 'placement': PLACED}
    assert CableGuide.model_validate({**port, 'tool': {'tilt_along_deg': 30}}).tool.tilt_along_deg == 30
    for bad in ({'tilt_along_deg': 61}, {'axis': 'skew'}, {'end_radius_mm': 2.5}, {'slot_angle_deg': 95}):
        with pytest.raises(ValidationError):
            CableGuide.model_validate({**port, 'tool': bad})
    with pytest.raises(ValidationError):
        CableGuide.model_validate({'id': 'g', 'kind': 'guide', 'tool': {}})
    document = run('project.new', {'preset': 'road'})['document']
    tilted = {**port, 'tool': {'tilt_along_deg': 30, 'slot_angle_deg': 15, 'end_radius_mm': 1}}
    document = run('assembly.cables', {'document': document, 'changes': {'guides': [tilted]}})['document']
    assert document['cables']['guides'][0]['tool']['tilt_along_deg'] == 30
    hole = run('assembly.solve', {'document': document})['cables']['drillings'][0]
    assert hole['tool']['tool_angle_deg'] == pytest.approx(30)
    assert hole['tool']['cut_limits'] == ['tool_angle', 'slot_shape']
    assert hole['port_status'] == 'marker_only'
    assert len(hole['tool']['opening']['developed_mm']) == 48
