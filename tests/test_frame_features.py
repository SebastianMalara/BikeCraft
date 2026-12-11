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
    # The native CAD adapter (#231) cuts tilted and shaped ports on round tubes.
    assert hole['tool']['cut_limits'] == []
    assert hole['port_status'] == 'cad_cut'
    assert len(hole['tool']['opening']['developed_mm']) == 48


SHELL = {'reference': 'joint', 'joint': 'bb', 'offset_mm': 0, 'angle_deg': 180}


def test_bb_standards_validate_in_python_and_in_the_native_core():
    from bikecraft.models import FrameSpec, bb_standards
    assert {'bsa-68', 'bsa-73', 'italian-70', 't47-68', 't47-86', 'bb30-68', 'pf30-68', 'bb86', 'bb92',
            'eccentric-54-68'} <= set(bb_standards())
    spec = FrameSpec.model_validate({'bb_standard': 'bsa-73', 'bb_width': 73, 'bb_bore': 33.65})
    assert spec.model_dump()['bb_standard'] == 'bsa-73'
    assert 'bb_standard' not in FrameSpec().model_dump()
    for bad in ({'bb_standard': 'bsa-73', 'bb_width': 68, 'bb_bore': 33.65}, {'bb_standard': 'bsa-73', 'bb_width': 73},
                {'bb_standard': 'nope'}):
        with pytest.raises(ValidationError, match='custom|Unknown'):
            FrameSpec.model_validate(bad)
    assert FrameSpec.model_validate({'bb_standard': 'custom', 'bb_width': 71}).bb_width == 71
    document = run('project.new', {'preset': 'road'})['document']
    t47 = {'bb_standard': 't47-86', 'bb_width': 86.5, 'bb_bore': 45.92, 'bb_od': 50.8}
    document = run('project.geometry', {'document': document, 'changes': t47})['document']
    assert document['geometry']['bb_standard'] == 't47-86'
    with pytest.raises(Exception, match='choose custom'):
        run('project.geometry', {'document': document, 'changes': {'bb_width': 68}})
    # The workshop report names the shell; the document reopens with its standard.
    report = run('frame.workshop', {'document': document})
    assert report['bb_shell']['thread']['designation'] == 'M47 × 1.0'
    normalized = run('document.normalize', {'document': document})
    assert normalized.get('document', normalized)['geometry']['bb_standard'] == 't47-86'


def test_shell_holes_need_a_placement_and_reach_the_drilling_list():
    with pytest.raises(ValidationError, match='needs a placement'):
        AccessoryMount.model_validate({'id': 'bolt', 'tube': 'bb_shell'})
    with pytest.raises(ValidationError, match='needs a placement'):
        CableGuide.model_validate({'id': 'drain', 'tube': 'bb_shell', 'kind': 'port', 'length_mm': 4, 'width_mm': 4,
                                   'stand_off_mm': 0, 'fitting': 'drain'})
    bolt = AccessoryMount.model_validate({'id': 'bolt', 'tube': 'bb_shell', 'count': 1, 'boss_height_mm': 1, 'placement': SHELL})
    drain = CableGuide.model_validate({'id': 'drain', 'tube': 'bb_shell', 'kind': 'port', 'length_mm': 4, 'width_mm': 4,
                                       'stand_off_mm': 0, 'fitting': 'drain',
                                       'placement': {**SHELL, 'offset_mm': 12}})
    document = run('project.new', {'preset': 'road'})['document']
    document = run('assembly.accessories', {'document': document, 'mounts': [bolt.model_dump(mode='json')]})['document']
    document = run('assembly.cables', {'document': document,
                                       'changes': {'guides': [drain.model_dump(mode='json')]}})['document']
    report = run('frame.workshop', {'document': document})
    holes = report['drilling']['holes']
    assert [(h['kind'], h['host']) for h in holes] == [('boss', 'bb_shell'), ('port', 'bb_shell')]
    assert holes[1]['station_mm'] == pytest.approx(34 + 12)
    assert holes[1]['shell_footprints'] == []
    assert report['drilling_csv'].splitlines()[0].startswith('project,id,feature,kind,host')
    assert len(report['drilling_csv'].splitlines()) == 3


def test_vents_and_drains_validate_in_python_and_report_in_the_native_core():
    from bikecraft.cables import CableLayout
    vent = {'id': 'v', 'kind': 'port', 'length_mm': 2, 'width_mm': 2, 'stand_off_mm': 0, 'fitting': 'vent',
            'placement': PLACED}
    assert CableGuide.model_validate(vent).length_mm == 2
    with pytest.raises(ValidationError, match='only a vent or drain'):
        CableGuide.model_validate({**vent, 'fitting': 'cable'})
    assert CableLayout.model_validate({'sealed_tubes': {'chain_left': True}}).sealed_tubes == {'chain_left': True}
    assert 'sealed_tubes' not in CableLayout().model_dump()
    with pytest.raises(ValidationError):
        CableLayout.model_validate({'sealed_tubes': {'bb_shell': True}})
    document = run('project.new', {'preset': 'road'})['document']
    document = run('project.geometry', {'document': document,
                                        'changes': {'joining': {'default': {'method': 'fillet_brazed'}}}})['document']
    report = run('frame.workshop', {'document': document})['venting']
    assert [w['tube'] for w in report['warnings']] == ['top_tube', 'down_tube']
    document = run('assembly.cables', {'document': document, 'changes': {'guides': []}})['document']
    venting = run('frame.workshop', {'document': document})['venting']
    document = run('assembly.cables', {'document': document,
                                       'changes': {'guides': venting['proposed_vents']}})['document']
    after = run('frame.workshop', {'document': document})['venting']
    assert after['warnings'] == [] and after['proposed_vents'] == [] and after['unvented'] == []


def test_the_generic_shell_preset_clears_the_standard_in_python_too():
    # The native core clears bb_standard when the generic shell is applied (#228);
    # the Python reference engine must do the same instead of asking for "custom".
    document = run('project.new', {'preset': 'road'})['document']
    t47 = {'bb_standard': 't47-86', 'bb_width': 86.5, 'bb_bore': 45.92, 'bb_od': 50.8}
    document = run('project.geometry', {'document': document, 'changes': t47})['document']
    preset = next(p for p in component_library.library()['presets'] if p['id'] == 'generic-bb-shell')
    applied = component_library.apply(document, 'bb_shell', preset)['document']
    geometry = applied['geometry'] if 'geometry' in applied else applied['frame']['geometry']
    assert geometry.get('bb_standard') is None
