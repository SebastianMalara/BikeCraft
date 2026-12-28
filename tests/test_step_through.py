"""The low upper tube is a standard member with a separate attachment layout."""
import copy
import json
import math
import os
from pathlib import Path

import pytest

from bikecraft import native_runtime
from bikecraft._reference_geometry import solve as reference_solve
from bikecraft.drawing import draw_frame
from bikecraft.assembly import load_project


ROAD = Path('tests/fixtures/core_contract/v1/road.json')
LEGACY = Path('examples/step-through-study.json')
BRIDGE = {'id': 'step-through-bridge', 'start': {'tube': 'top_tube', 'fraction': .5},
          'end': {'tube': 'down_tube', 'fraction': .55}, 'diameter_mm': 16, 'wall_mm': 1}


def twin(layout=None, *, bridge=False):
    document = json.loads(ROAD.read_text())
    document['geometry']['topology'] = {'step_through': layout or {}}
    if bridge:
        document['geometry']['topology']['extra_tubes'] = [copy.deepcopy(BRIDGE)]
    return document


def native_solve(document):
    return native_runtime.run('frame.solve', {'document': document})


@pytest.mark.parametrize('engine', ['native', 'reference'])
def test_parallel_offset_and_joins(engine):
    solve = native_solve if engine == 'native' else lambda d: reference_solve(load_project(d).geometry)
    document = twin()
    frame = solve(document)
    upper = frame['tubes']['top_tube']
    lower = frame['tubes']['down_tube']
    x, _, z = lower['end']
    distance = lambda p: (x * p[2] - z * p[0]) / math.hypot(x, z)
    assert distance(upper['start']) == pytest.approx(1.5 * upper['stock']['od'])
    assert distance(upper['end']) == pytest.approx(distance(upper['start']))
    assert frame['points']['top_seat_joint'] == upper['start']
    assert frame['points']['top_head_joint'] == upper['end']
    assert frame['points']['seat_stay_joint'] == solve(json.loads(ROAD.read_text()))['points']['seat_stay_joint']

    edited = solve(twin({'spacing_diameters': 1.65, 'head_offset_mm': 5, 'seat_offset_mm': 8},
                        bridge=True))
    parallel = solve(twin({'spacing_diameters': 1.65}))
    top = edited['tubes']['top_tube']
    assert math.dist(top['end'], parallel['tubes']['top_tube']['end']) == pytest.approx(5.)
    assert math.dist(top['start'], parallel['tubes']['top_tube']['start']) == pytest.approx(8.)
    assert distance(top['end']) != pytest.approx(distance(top['start']))
    bridge, = edited['extra_tubes']
    assert bridge['start'] == pytest.approx([(a + b) / 2 for a, b in zip(top['start'], top['end'])])
    assert bridge['end'] == pytest.approx([.55 * v for v in lower['end']])


def test_bent_seat_and_python_reference_match():
    document = twin(bridge=True)
    document['geometry'].update(seat_bend_height=55, seat_bend_offset=20)
    native = native_solve(document)
    reference = reference_solve(load_project(document).geometry)
    for role in ['top_tube', 'down_tube']:
        for end in ['start', 'end']:
            assert native['tubes'][role][end] == pytest.approx(reference['tubes'][role][end])
    assert native['ground_metrics']['standover_mm'] == pytest.approx(reference['ground_metrics']['standover_mm'])


def test_centreline_upper_tube_override_in_both_solvers():
    document = twin()
    station = lambda at: {'at': at, 'kind': 'round', 'width_mm': 35, 'height_mm': 35, 'wall_mm': .9}
    document['geometry']['tube_overrides'] = {
        'top_tube': {'source': 'test', 'centreline_stations': [station(at) for at in (0, .5, 1)]}}
    native = native_solve(document)
    reference = reference_solve(load_project(document).geometry)
    for end in ['start', 'end']:
        assert native['tubes']['top_tube'][end] == pytest.approx(reference['tubes']['top_tube'][end])


def test_city_wizard_creates_twin_by_default():
    from bikecraft.project_wizard import wizard_action

    result = wizard_action('confirm', {'wizard_version': 2, 'step': 'review',
                                      'answers': {'use': 'city'}})
    frame = result['document']
    topology = frame['geometry']['topology']
    assert topology['omit_top_tube'] is False
    assert topology['step_through']['spacing_diameters'] == 1.5
    assert 'top_tube' in native_solve(frame)['tubes']


@pytest.mark.parametrize('engine', ['native', 'reference'])
def test_effective_length_and_angle_can_drive_the_low_tube(engine):
    from bikecraft.projects import apply_geometry_transaction

    document = twin({'head_offset_mm': 4, 'seat_offset_mm': 6}, bridge=True)
    spec = load_project(document).geometry
    target = {'effective_top_tube': spec.reach + spec.stack/math.tan(math.radians(spec.seat_angle)),
              'top_tube_angle': 48}
    mode = 'effective_top_tube_angle'
    if engine == 'native':
        edited = native_runtime.run('project.geometry', {'document': document, 'mode': mode, 'values': target})['document']
        result = native_solve(edited)
    else:
        edited = apply_geometry_transaction(load_project(document), mode=mode, values=target)
        result = reference_solve(edited.geometry)
        edited = edited.model_dump(mode='json')
    tube = result['tubes']['top_tube']
    x = tube['end'][0] - tube['start'][0]
    z = tube['end'][2] - tube['start'][2]
    assert math.degrees(math.atan2(z, x)) == pytest.approx(target['top_tube_angle'])
    assert edited['geometry']['topology']['step_through']['head_offset_mm'] == 4


def test_save_round_trip_legacy_and_twin():
    legacy = json.loads(LEGACY.read_text())
    normalized = load_project(legacy).model_dump(mode='json')
    assert normalized['geometry']['topology']['omit_top_tube']
    assert 'step_through' not in normalized['geometry']['topology']
    assert native_solve(legacy) == native_solve(normalized)
    single = twin()
    single['geometry']['topology']['omit_top_tube'] = True
    assert 'top_tube' not in native_solve(single)['tubes']
    edited = twin({'head_offset_mm': 8}, bridge=True)
    saved = load_project(edited).model_dump(mode='json')
    assert saved['geometry']['topology']['step_through']['head_offset_mm'] == 8
    assert native_solve(edited) == native_solve(saved)


def test_off_host_joint_is_rejected():
    with pytest.raises(native_runtime.NativeCoreError, match='must lie on the head and seat tubes'):
        native_solve(twin({'head_offset_mm': 200}))


@pytest.mark.parametrize('view', ['side', 'top', 'seat_plan'])
def test_upper_tube_and_bridge_in_frame_views(view):
    document = twin(bridge=True)
    native = native_runtime.run('studio.preview', {'document': document, 'view': view})['svg']
    reference = draw_frame(load_project(document).geometry, view)
    for drawing in (native, reference):
        assert 'data-tube="top_tube"' in drawing
        assert 'data-tube="down_tube"' in drawing
        assert 'data-extra-tube="step-through-bridge"' in drawing


def test_twin_workshop_sheet_contains_both_members():
    result = native_runtime.drawing_sheet(twin(bridge=True), scale=10)
    assert 'data-tube="top_tube"' in result['svg']
    assert 'data-extra-tube="step-through-bridge"' in result['svg']


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1', reason='Requires local FreeCAD')
def test_twin_freecad_native_and_step(tmp_path):
    from bikecraft.freecad_export import build_freecad, build_freecad_step
    document = twin(bridge=True)
    native = build_freecad(document, tmp_path / 'twin.FCStd')
    step = build_freecad_step(document, tmp_path / 'twin.step')
    assert {'top_tube', 'down_tube', 'extra_step-through-bridge'} <= native['bodies'].keys()
    assert step['solid_count'] == step['validated_bodies'] == len(native['bodies'])


def test_twin_ocp_step(tmp_path):
    pytest.importorskip('OCP')
    from bikecraft.step_ocp import build_step_from_document
    result = build_step_from_document(twin(bridge=True), tmp_path / 'twin.step')
    assert result['solid_count'] == result['validated_bodies']
    assert {'top_tube', 'down_tube', 'extra_step-through-bridge'} <= result['bodies'].keys()


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires local SolidCraft')
async def test_twin_solidcraft_native_and_step(tmp_path):
    from bikecraft.solidcraft import build_frame
    document = load_project(twin(bridge=True))
    result = await build_frame(document.geometry, document=document, root=tmp_path)
    folder = Path(result['directory'])
    bodies = json.loads((folder / 'semantic-map.json').read_text())['bodies']
    assert {'top_tube', 'down_tube', 'extra_tube_step_through_bridge'} <= bodies.keys()
    validation = json.loads((folder / 'validation.json').read_text())
    for key in ['native_roundtrip', 'step_roundtrip']:
        assert all(body['passed'] and body['closed'] for body in validation[key]['body_checks'])
