"""Direct OCP STEP export: real roundtrips, explicit refusals, bipartite matching, atomic output.

None of these tests starts FreeCAD or SolidCraft.  Document tests use
the local native core only to resolve the CAD plan, exactly like Studio.
"""
import builtins
import copy
import hashlib
import importlib.util
import json
import math
import os
from pathlib import Path
import subprocess
import sys

import pytest

from bikecraft import native_runtime, step_ocp
from bikecraft.step_ocp import StepBackendUnavailable, StepOcpError, UnsupportedStepData

ROOT = Path(__file__).resolve().parents[1]
PLAN = ROOT / 'tests/fixtures/step_ocp/open-branched-five-tube-plan.json'
GRAPH = ROOT / 'examples/open-branched-frame-graph.json'
CORE = ROOT / 'tests/fixtures/core_contract/v1'
HAS_OCP = importlib.util.find_spec('OCP') is not None
requires_ocp = pytest.mark.skipif(not HAS_OCP, reason='Requires the optional OCP dependency')
requires_native = pytest.mark.skipif(not native_runtime.binary_path().is_file(),
                                     reason='Requires a local native core build')


def plan():
    return json.loads(PLAN.read_text(encoding='utf-8'))


def expectations(document):
    """Independent analytic volume and bounds for each declared annulus."""
    result = {}
    for body in document['bodies']:
        start, end = body['start'], body['end']
        length = math.dist(start, end)
        outer, inner = body['profile'][0][1], body['profile'][2][1]
        axis = [(b - a) / length for a, b in zip(start, end)]
        lower, upper = [], []
        for origin, target, component in zip(start, end, axis):
            radial = math.sqrt(max(0.0, 1.0 - component ** 2))
            lower.append(min(origin, target) - radial * outer)
            upper.append(max(origin, target) + radial * outer)
        result[body['name']] = (math.pi * (outer ** 2 - inner ** 2) * length,
                                [lower, upper])
    return result


def assert_bbox(actual, expected, tolerance=1e-6):
    assert len(actual) == 2
    for measured, target in zip(actual, expected):
        assert measured == pytest.approx(target, abs=tolerance)


def reopen(path):
    """Reopen a STEP file with OCP independently of the module under test."""
    from OCP.BRepCheck import BRepCheck_Analyzer
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    from OCP.IFSelect import IFSelect_RetDone
    from OCP.STEPControl import STEPControl_Reader
    from OCP.TopAbs import TopAbs_SOLID
    from OCP.TopExp import TopExp_Explorer

    reader = STEPControl_Reader()
    assert reader.ReadFile(str(path)) == IFSelect_RetDone
    assert reader.TransferRoots() > 0
    explorer = TopExp_Explorer(reader.OneShape(), TopAbs_SOLID)
    solids = []
    while explorer.More():
        shape = explorer.Current()
        assert BRepCheck_Analyzer(shape).IsValid()
        props = GProp_GProps()
        BRepGProp.VolumeProperties_s(shape, props)
        assert props.Mass() > 0
        solids.append(props.Mass())
        explorer.Next()
    return solids


# --------------------------------------------------------------- plan validation

def test_plan_validation_reads_five_constant_wall_tubes():
    specs = step_ocp.validate_plan(plan())
    assert [spec.name for spec in specs] == [
        'bb-shell', 'head-tube', 'montante-ramo', 'seat-tube', 'trave-principale']
    expected = expectations(plan())
    for spec in specs:
        volume, bbox = expected[spec.name]
        assert spec.kind == 'revolution'
        assert spec.volume_mm3 == pytest.approx(volume, rel=1e-12)
        assert_bbox(spec.bbox_mm, bbox)
        body = next(body for body in plan()['bodies'] if body['name'] == spec.name)
        midpoint = [(a + b) / 2 for a, b in zip(body['start'], body['end'])]
        assert spec.center_mm == pytest.approx(midpoint, abs=1e-9)


def test_revolution_expectation_uses_pappus_for_butted_and_tapered_profiles():
    """Butted and tapered tubes are ordinary revolutions with an analytic volume."""
    butted = [[0, 20], [100, 20], [100, 19], [60, 19], [60, 18.5], [40, 18.5], [40, 19], [0, 19]]
    spec = step_ocp._revolution_spec('butted', 'butted', (0, 0, 0), (0, 0, 1), butted)
    annulus = lambda outer, inner, length: math.pi * (outer ** 2 - inner ** 2) * length
    assert spec.volume_mm3 == pytest.approx(
        annulus(20, 19, 40) + annulus(20, 18.5, 20) + annulus(20, 19, 40), rel=1e-12)
    assert spec.center_mm == pytest.approx((0, 0, 50), abs=1e-9)
    tapered = step_ocp._revolution_spec('cone', 'cone', (0, 0, 0), (1, 0, 0),
                                        [[0, 0], [0, 10], [30, 5], [30, 0]])
    # Frustum volume and centroid from the closed-form solid, not the polygon formula.
    assert tapered.volume_mm3 == pytest.approx(math.pi * 30 / 3 * (100 + 50 + 25), rel=1e-12)
    centroid = 30 * (100 + 2 * 50 + 3 * 25) / (4 * (100 + 50 + 25))
    assert tapered.center_mm == pytest.approx((centroid, 0, 0), abs=1e-9)
    assert_bbox(tapered.bbox_mm, [[0, -10, -10], [30, 10, 10]])


def _mutated(mutation):
    document = plan()
    body = document['bodies'][0]
    if mutation == 'plan-profile':
        document['profile'] = 'freecad-frame-v9'
    elif mutation == 'units':
        document['units'] = 'in'
    elif mutation == 'body-kind':
        body['kind'] = 'spline_sweep'
    elif mutation == 'self-intersecting':
        body['profile'] = [[0, 20], [68, 18], [68, 20], [0, 18]]
    elif mutation == 'negative-radius':
        body['profile'] = [[0, 20], [68, 20], [68, -1], [0, -1]]
    elif mutation == 'zero-length':
        body['end'] = body['start']
    elif mutation == 'duplicate-name':
        document['bodies'][1]['name'] = body['name']
    elif mutation == 'axis-and-end':
        body['axis'] = [0, 1, 0]
    elif mutation == 'nan':
        body['start'] = [float('nan'), 0, 0]
    return document


@pytest.mark.parametrize('mutation, message', [
    ('plan-profile', 'Unsupported plan profile'),
    ('units', 'millimetres'),
    ('body-kind', 'unsupported kind'),
    ('self-intersecting', 'intersects itself'),
    ('negative-radius', 'cannot cross its axis'),
    ('zero-length', 'start and end must be distinct'),
    ('duplicate-name', 'duplicate body name'),
    ('axis-and-end', 'exactly one of end or axis'),
    ('nan', 'finite millimetre coordinates'),
])
def test_unsupported_plans_are_refused_without_output(tmp_path, mutation, message):
    destination = tmp_path / 'refused.step'
    with pytest.raises(UnsupportedStepData, match=message):
        step_ocp.build_step(_mutated(mutation), destination)
    assert not destination.exists()
    assert list(tmp_path.iterdir()) == []


def _bent_tube():
    """A line/arc/line chainstay-like sweep with ordered samples on the arc."""
    radius, angle = 100.0, math.radians(30)
    entry, centre = (100.0, 0.0, 0.0), (100.0, 0.0, 100.0)
    arc = [(centre[0] + radius * math.sin(phi), 0.0, centre[2] - radius * math.cos(phi))
           for phi in (angle * k / 6 for k in range(7))]
    exit_ = arc[-1]
    direction = (math.cos(angle), 0.0, math.sin(angle))
    end = tuple(e + 150 * d for e, d in zip(exit_, direction))
    return {'name': 'stay', 'kind': 'bent_tube', 'radius': radius, 'diameter': 20.0, 'wall': 1.0,
            'samples': [[0.0, 0.0, 0.0], list(entry), *[list(p) for p in arc[1:-1]], list(exit_), list(end)]}


def test_bent_tube_expectation_is_analytic():
    spec = step_ocp.validate_plan({'version': 1, 'units': 'mm', 'profile': 'frame',
                                   'bodies': [_bent_tube()]})[0]
    length = 100 + 100 * math.radians(30) + 150
    assert spec.volume_mm3 == pytest.approx(math.pi * (10 ** 2 - 9 ** 2) * length, rel=1e-12)
    assert spec.bbox_tolerance_mm < 1e-3


@pytest.mark.parametrize('mutation, message', [
    ('off-radius', 'off the declared bend radius'),
    ('off-plane', 'off the bend plane'),
    ('nan', 'finite millimetre coordinates'),
    ('out-of-order', 'out of order'),
    ('not-tangent', 'not a tangent line/arc/line path'),
])
def test_bent_tube_interior_samples_are_all_validated(tmp_path, mutation, message):
    body = _bent_tube()
    if mutation == 'off-radius':
        body['samples'][3][0] += 0.01
    elif mutation == 'off-plane':
        body['samples'][3][1] = 0.01
    elif mutation == 'nan':
        body['samples'][4][2] = float('nan')
    elif mutation == 'out-of-order':
        body['samples'][3], body['samples'][4] = body['samples'][4], body['samples'][3]
    elif mutation == 'not-tangent':
        body['radius'] = 90.0
    destination = tmp_path / 'bent.step'
    with pytest.raises(UnsupportedStepData, match=message):
        step_ocp.build_step({'version': 1, 'units': 'mm', 'profile': 'frame', 'bodies': [body]},
                            destination)
    assert list(tmp_path.iterdir()) == []


def _plate(**changes):
    body = {'name': 'plate', 'kind': 'mounting_plate', 'origin_mm': [0, 0, 0],
            'x_axis': [1, 0, 0], 'y_axis': [0, 1, 0], 'normal_axis': [0, 0, 1],
            'length_mm': 80, 'height_mm': 40, 'thickness_mm': 5,
            'holes': [{'x_mm': -20, 'y_mm': 0, 'diameter_mm': 8},
                      {'x_mm': 25, 'y_mm': 5, 'diameter_mm': 6}]}
    body.update(changes)
    return {'version': 1, 'units': 'mm', 'profile': 'power-unit-mount-plate-v1', 'bodies': [body]}


def test_plate_expectation_subtracts_holes_and_shifts_centroid():
    spec = step_ocp.validate_plan(_plate())[0]
    holes = math.pi * 16 * 5 + math.pi * 9 * 5
    volume = 80 * 40 * 5 - holes
    assert spec.volume_mm3 == pytest.approx(volume, rel=1e-12)
    x = -(math.pi * 16 * 5 * -20 + math.pi * 9 * 5 * 25) / volume
    y = -(math.pi * 9 * 5 * 5) / volume
    assert spec.center_mm == pytest.approx((x, y, 2.5), abs=1e-12)
    assert_bbox(spec.bbox_mm, [[-40, -20, 0], [40, 20, 5]])


@pytest.mark.parametrize('changes, message', [
    ({'holes': [{'x_mm': 38, 'y_mm': 0, 'diameter_mm': 8}]}, 'strictly inside'),
    ({'holes': [{'x_mm': 0, 'y_mm': 0, 'diameter_mm': 8},
                {'x_mm': 5, 'y_mm': 0, 'diameter_mm': 8}]}, 'touch or overlap'),
    ({'normal_axis': [1, 0, 0]}, 'perpendicular'),
    ({'y_axis': [1, 1, 0]}, 'orthogonal'),
])
def test_invalid_plates_are_refused(changes, message):
    with pytest.raises(UnsupportedStepData, match=message):
        step_ocp.validate_plan(_plate(**changes))


def test_open_bucket_with_too_thick_wall_is_refused():
    plan_ = {'version': 1, 'units': 'mm', 'profile': 'nominal-long-john-bucket-v1', 'bodies': [
        {'name': 'bucket', 'kind': 'open_bucket', 'min_mm': [0, 0, 0], 'max_mm': [100, 10, 50],
         'wall_mm': 5}]}
    with pytest.raises(UnsupportedStepData, match='no interior'):
        step_ocp.validate_plan(plan_)


# -------------------------------------------------------------- bipartite matching

def _spec(name, volume, bbox=((0, 0, 0), (1, 1, 1)), tolerance=1e-6):
    return step_ocp.SolidSpec(name, 'revolution', {}, volume, [list(bbox[0]), list(bbox[1])],
                              bbox_tolerance_mm=tolerance)


def _solid(volume, bbox=((0, 0, 0), (1, 1, 1))):
    return {'volume_mm3': volume, 'bbox_mm': [list(bbox[0]), list(bbox[1])], 'center_mm': [0, 0, 0]}


def test_matching_assigns_identical_bodies_one_to_one():
    specs = [_spec('left', 10.0), _spec('right', 10.0)]
    assert sorted(step_ocp.match_solids(specs, [_solid(10.0), _solid(10.0)])) == [0, 1]
    # A count match alone is not enough: one solid cannot serve both bodies.
    assert step_ocp.match_solids(specs, [_solid(10.0), _solid(11.0)]) is None


def test_matching_resolves_an_ambiguity_greedy_choice_would_miss():
    # Body "loose" accepts either solid, body "tight" only the first one.  A
    # greedy first-fit would give solid 0 to "loose" and fail on "tight".
    loose = _spec('loose', 10.0, tolerance=0.6)
    tight = _spec('tight', 10.0)
    solids = [_solid(10.0), _solid(10.0, ((0.5, 0, 0), (1.5, 1, 1)))]
    assert step_ocp.match_solids([loose, tight], solids) == [1, 0]


# ---------------------------------------------------------------- optional dependency

def test_missing_optional_dependency_explains_the_extra(monkeypatch):
    step_ocp._load_ocp.cache_clear()
    real_import = builtins.__import__

    def fake_import(name, *args, **kwargs):
        if name == 'OCP' or name.startswith('OCP.'):
            raise ImportError('simulated missing OCP')
        return real_import(name, *args, **kwargs)

    monkeypatch.setattr(builtins, '__import__', fake_import)
    try:
        with pytest.raises(StepBackendUnavailable, match=r'bikecraft\[step-ocp\]'):
            step_ocp._load_ocp()
        assert step_ocp.backend_available() is False
    finally:
        step_ocp._load_ocp.cache_clear()


def test_missing_dependency_leaves_no_output_after_validation(tmp_path, monkeypatch):
    def unavailable():
        raise StepBackendUnavailable('simulated')

    monkeypatch.setattr(step_ocp, '_load_ocp', unavailable)
    with pytest.raises(StepBackendUnavailable):
        step_ocp.build_step(plan(), tmp_path / 'missing.step')
    assert list(tmp_path.iterdir()) == []


# ------------------------------------------------------------------ real roundtrips

@requires_ocp
def test_real_roundtrip_has_five_solids_matching_volume_and_bbox(tmp_path):
    document = plan()
    expected = expectations(document)
    source_before = PLAN.read_bytes()
    destination = tmp_path / 'five-tube.step'

    report = step_ocp.build_step(document, destination)

    assert report['backend'] == 'ocp' and report['units'] == 'mm'
    assert report['profile'] == 'explicit-general-graph-v1'
    assert report['solid_count'] == report['validated_bodies'] == 5
    assert report['matching'] == 'geometry_bipartite'
    assert report['scope'] == 'solid_geometry_only'
    data = destination.read_bytes()
    assert data.startswith(b'ISO-10303-21;') and b'END-ISO-10303-21;' in data[-128:]
    assert b'SI_UNIT(.MILLI.,.METRE.)' in data
    assert data.count(b'MANIFOLD_SOLID_BREP') == 5
    assert report['sha256'] == hashlib.sha256(data).hexdigest()
    assert set(report['bodies']) == set(expected)
    for name, (volume, bbox) in expected.items():
        assert report['bodies'][name]['volume_mm3'] == pytest.approx(volume, rel=1e-9, abs=1e-6)
        assert_bbox(report['bodies'][name]['bbox_mm'], bbox)
    assert sorted(reopen(destination)) == pytest.approx(
        sorted(volume for volume, _ in expected.values()), rel=1e-9)
    assert PLAN.read_bytes() == source_before
    assert sorted(path.name for path in tmp_path.iterdir()) == ['five-tube.step']


@requires_ocp
def test_duplicate_geometry_under_two_names_roundtrips(tmp_path):
    document = plan()
    twin = copy.deepcopy(document['bodies'][0])
    twin['name'] = 'bb-shell-twin'
    document['bodies'].append(twin)
    report = step_ocp.build_step(document, tmp_path / 'twins.step')
    assert report['solid_count'] == report['validated_bodies'] == 6
    assert report['bodies']['bb-shell']['volume_mm3'] == pytest.approx(
        report['bodies']['bb-shell-twin']['volume_mm3'], rel=1e-12)


@requires_ocp
def test_existing_output_is_never_overwritten(tmp_path):
    document = plan()
    destination = tmp_path / 'existing.step'
    first = step_ocp.build_step(document, destination)
    before = destination.read_bytes()
    with pytest.raises(FileExistsError, match='already exists'):
        step_ocp.build_step(document, destination)
    assert destination.read_bytes() == before
    assert hashlib.sha256(before).hexdigest() == first['sha256']


@requires_ocp
def test_failed_roundtrip_leaves_no_output(tmp_path, monkeypatch):
    destination = tmp_path / 'failed.step'
    monkeypatch.setattr(step_ocp, '_read_step', lambda ocp, path: [])
    with pytest.raises(StepOcpError, match='0 solids instead of 5'):
        step_ocp.build_step(plan(), destination)
    assert not destination.exists()
    assert list(tmp_path.iterdir()) == []


@requires_ocp
def test_unmatched_reopened_solids_leave_no_output(tmp_path, monkeypatch):
    real = step_ocp._read_step

    def shifted(ocp, path):
        solids = real(ocp, path)
        solids[0] = {**solids[0], 'volume_mm3': solids[0]['volume_mm3'] * 1.01}
        return solids

    monkeypatch.setattr(step_ocp, '_read_step', shifted)
    with pytest.raises(StepOcpError, match='one to one'):
        step_ocp.build_step(plan(), tmp_path / 'shifted.step')
    assert list(tmp_path.iterdir()) == []


@requires_ocp
def test_cli_returns_json_and_refuses_the_second_write(tmp_path):
    destination = tmp_path / 'cli.step'
    environment = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    command = [sys.executable, '-m', 'bikecraft.step_ocp', str(PLAN), str(destination)]
    first = subprocess.run(command, capture_output=True, text=True, env=environment, timeout=120)
    assert first.returncode == 0, first.stderr
    assert first.stderr == ''
    report = json.loads(first.stdout)
    assert report['solid_count'] == report['validated_bodies'] == 5
    assert report['sha256'] == hashlib.sha256(destination.read_bytes()).hexdigest()
    before = destination.read_bytes()

    second = subprocess.run(command, capture_output=True, text=True, env=environment, timeout=120)
    assert second.returncode == 2
    assert 'already exists' in second.stderr.lower()
    assert destination.read_bytes() == before


@requires_native
def test_fixture_is_the_existing_resolved_plan():
    from bikecraft.freecad_plan import make_freecad_plan

    # The level source frame uses a 109.6 mm head tube (quote-telaio-1.0.md).
    # Its 0.8 attachment sets the main beam end, which sets the 0.45 branch end.
    document = json.loads(GRAPH.read_text(encoding='utf-8'))
    assert make_freecad_plan(document) == plan()


@requires_ocp
@requires_native
def test_document_input_resolves_the_committed_five_member_graph(tmp_path):
    document = json.loads(GRAPH.read_text(encoding='utf-8'))
    destination = tmp_path / 'document.step'
    report = step_ocp.build_step_from_document(document, destination)
    assert report['source_kind'] == 'document'
    assert report['profile'] == 'explicit-general-graph-v1'
    assert report['solid_count'] == report['validated_bodies'] == 5
    canonical = json.dumps(document, sort_keys=True, separators=(',', ':'),
                           allow_nan=False).encode()
    assert report['source_sha256'] == hashlib.sha256(canonical).hexdigest()
    assert report['document_sha256'] == report['source_sha256']
    assert report['plan_sha256'] == hashlib.sha256(
        json.dumps(plan(), sort_keys=True, separators=(',', ':'),
                   allow_nan=False).encode()).hexdigest()


def _core(name):
    return json.loads((CORE / f'{name}.json').read_text())


def _custom_profile_frame():
    """Butted round down tube and a three-station straight oval top tube."""
    document = _core('road')
    document['geometry']['tube_overrides'] = {
        'top_tube': {
            'stock_length_mm': 650, 'trim_start_mm': 25, 'reverse': True, 'roll_deg': 25,
            'source': 'OCP oval witness',
            'stations': [dict(s_mm=s, kind='oval', width_mm=w, height_mm=h, wall_mm=t)
                         for s, w, h, t in [(0, 38, 29, 1), (270, 40, 30, .8), (650, 42, 31, 1.2)]],
        },
        'down_tube': {
            'stock_length_mm': 750, 'trim_start_mm': 15, 'source': 'OCP round witness',
            'stations': [dict(s_mm=s, kind='round', width_mm=d, height_mm=d, wall_mm=t)
                         for s, d, t in [(0, 38, 1), (300, 34, .7), (750, 36, 1.2)]],
        },
    }
    return document


def _constant_fillet_frame():
    """Round and oval constant-section tubes with one certified planar bend."""
    document = _core('road')
    document['geometry']['tube_overrides'] = {
        name: {'stock_length_mm': 900, 'trim_start_mm': 12, 'reverse': True, 'roll_deg': roll,
               'source': 'OCP constant fillet witness',
               'bends': [{'fraction': .5, 'offset_mm': 25, 'radius_mm': 80}],
               'stations': [dict(s_mm=s, kind=kind, width_mm=w, height_mm=h, wall_mm=.8)
                            for s in (0, 900)]}
        for name, kind, w, h, roll in (('top_tube', 'oval', 26, 36, -23),
                                       ('down_tube', 'round', 36, 36, 37))
    }
    return document


DOCUMENTS = {
    'road': (lambda: _core('road'), 'frame', {'bb_shell', 'bent_tube', 'revolution'}),
    'assembly_flat': (lambda: _core('assembly_flat'), 'frame_wheels_and_front_end',
                      {'bb_shell', 'bent_tube', 'revolution'}),
    'custom_profiles': (_custom_profile_frame, 'frame', {'oval_loft', 'revolution'}),
    'constant_fillet': (_constant_fillet_frame, 'frame', {'custom_fillet'}),
    'beam_plates': (lambda: json.loads((ROOT / 'examples/beam-plate-path-study.json').read_text()),
                    'explicit-beam-graph-rear-v1', {'dropout_plate', 'bb_shell'}),
    'bucket': (lambda: json.loads((ROOT / 'examples/bakfiets-bucket-study-document.json').read_text()),
               'nominal-long-john-bucket-v1', {'open_bucket', 'bent_tube'}),
    'power_unit': (lambda: json.loads((ROOT / 'examples/power-unit-mount-interface-study.json').read_text()),
                   'power-unit-mount-plate-v1', {'mounting_plate'}),
    'tandem_rear_bb': (lambda: json.loads((ROOT / 'examples/tandem-rear-bb-study.json').read_text()),
                       'nominal-planar-tandem-rear-bb-v1', {'revolution'}),
}


@requires_ocp
@requires_native
@pytest.mark.parametrize('case', sorted(DOCUMENTS))
def test_real_documents_roundtrip_every_supported_body_kind(tmp_path, case):
    factory, profile, kinds = DOCUMENTS[case]
    document = factory()
    source_plan = step_ocp.plan_from_document(document)
    specs = step_ocp.validate_plan(source_plan)
    destination = tmp_path / f'{case}.step'

    report = step_ocp.build_step_from_document(document, destination)

    assert report['profile'] == profile
    assert kinds <= set(report['body_kinds'])
    assert report['solid_count'] == report['validated_bodies'] == len(source_plan['bodies']) > 0
    assert set(report['bodies']) == {body['name'] for body in source_plan['bodies']}
    for spec in specs:
        measured = report['bodies'][spec.name]
        assert measured['kind'] == spec.kind
        assert measured['volume_mm3'] == pytest.approx(spec.volume_mm3, rel=1e-6)
        assert_bbox(measured['bbox_mm'], spec.bbox_mm, spec.bbox_tolerance_mm)
    volumes = reopen(destination)
    assert len(volumes) == len(specs)
    assert sum(volumes) == pytest.approx(sum(spec.volume_mm3 for spec in specs), rel=1e-6)
    assert report['sha256'] == hashlib.sha256(destination.read_bytes()).hexdigest()


@requires_native
def test_custom_fillet_tangent_or_section_discontinuity_is_refused():
    source_plan = step_ocp.plan_from_document(_constant_fillet_frame())
    body = next(body for body in source_plan['bodies'] if body['name'] == 'down_tube')
    station = body['segments'][2]['station']
    u, v = station['axis_u'], station['axis_v']
    station['axis_u'], station['axis_v'] = v, [-x for x in u]  # rolled section
    with pytest.raises(UnsupportedStepData, match='discontinuous'):
        step_ocp.validate_plan(source_plan)


@requires_native
def test_custom_fillet_declared_volume_must_match_the_sweep():
    source_plan = step_ocp.plan_from_document(_constant_fillet_frame())
    body = next(body for body in source_plan['bodies'] if body['kind'] == 'custom_fillet')
    body['volume_mm3'] *= 1.001
    with pytest.raises(UnsupportedStepData, match='declared volume'):
        step_ocp.validate_plan(source_plan)


@requires_native
def test_oval_loft_must_keep_its_orientation():
    source_plan = step_ocp.plan_from_document(_custom_profile_frame())
    body = next(body for body in source_plan['bodies'] if body['kind'] == 'oval_loft')
    last = body['stations'][-1]
    last['axis_u'], last['axis_v'] = last['axis_v'], [-x for x in last['axis_u']]
    with pytest.raises(UnsupportedStepData, match='same section orientation|major axis'):
        step_ocp.validate_plan(source_plan)


@requires_native
def test_refused_document_names_the_field_to_change_without_freecad():
    from bikecraft.models import FrameSpec
    from bikecraft.specifications import from_geometry

    default = from_geometry(FrameSpec()).model_dump(mode='json')
    with pytest.raises(UnsupportedStepData) as refused:
        step_ocp.plan_from_document(default)
    message = str(refused.value)
    assert 'geometry.chainstay_layout' in message and '"tubular"' in message
    assert 'FreeCAD' not in message
    # #166: the tapered rectangular down tube is now lofted, not refused.
    advanced = json.loads((ROOT / 'examples/advanced-tubing.json').read_text())
    kinds = {body['name']: body['kind'] for body in step_ocp.plan_from_document(advanced)['bodies']}
    assert kinds['down_tube'] == 'section_loft'



def test_export_rejects_a_non_object_source(tmp_path):
    with pytest.raises(UnsupportedStepData, match='plan or a saved project document'):
        step_ocp.export_step(['not', 'a', 'document'], tmp_path / 'unknown.step')


@requires_native
@requires_ocp
def test_step_export_drills_both_stays_at_port_centres(tmp_path):
    from OCP.BRepClass3d import BRepClass3d_SolidClassifier
    from OCP.TopAbs import TopAbs_IN, TopAbs_OUT

    doc = json.loads((ROOT / 'tests/fixtures/cad_features/feature-frame.json').read_text())
    doc['frame'] = json.loads((ROOT / 'tests/fixtures/core_contract/v1/rear_miters.json').read_text())
    doc['accessories'] = []
    stays = doc['frame']['geometry']['rear_triangle']['stays']
    stays['chain_left']['bends'] = [dict(fraction=.5, offset_y_mm=15, radius_mm=150)]
    stays['chain_drive']['section'] = dict(stations=[dict(from_tip_mm=0, side_mm=18, plan_mm=14),
                                                   dict(from_tip_mm=450, side_mm=24, plan_mm=18)])
    doc['cables'] = dict(routes=[], guides=[
        dict(id=host.replace('_', '-'), kind='port', tube=host, length_mm=length, width_mm=4,
             channels=1, stand_off_mm=0, tool=dict(tilt_along_deg=15, slot_angle_deg=20),
             placement=dict(reference='start', offset_mm=197, around='angle', angle_deg=65))
        for host, length in [('chain_left', 4), ('chain_drive', 9)]])
    solved = native_runtime.run('assembly.solve', {'document': doc, 'space': 'ground'})
    ocp = step_ocp._load_ocp()

    def exported_solids(document, name):
        path = tmp_path / name
        step_ocp.export_step(document, path)
        reader = ocp['STEPControl_Reader']()
        assert reader.ReadFile(str(path)) == ocp['IFSelect_RetDone']
        assert reader.TransferRoots()
        solids = step_ocp._solids(ocp, reader.OneShape())
        assert len(solids) == 17
        return solids

    stock = exported_solids({**doc, 'cables': None}, 'plain.step')
    cut = exported_solids(doc, 'ports.step')
    measurements = [step_ocp._measure(ocp, solid, 'cut', True) for solid in cut]
    for guide in solved['cables']['guides']:
        centre = guide['placement']['surface_mm']
        axis = guide['tool']['tool_axis']
        point = ocp['gp_Pnt'](*(c - .4 * a for c, a in zip(centre, axis)))

        def state(solid):
            return BRepClass3d_SolidClassifier(solid, point, 1e-6).State()

        before, = [solid for solid in stock if state(solid) == TopAbs_IN]
        assert all(state(solid) == TopAbs_OUT for solid in cut)
        base = step_ocp._measure(ocp, before, 'stock', True)
        after, = [m for m in measurements if all(c == pytest.approx(b, abs=.001)
                  for c, b in zip(m['bbox_mm'], base['bbox_mm']))]
        assert 5 < base['volume_mm3'] - after['volume_mm3'] < 60


@requires_native
def test_step_rejects_routes_and_non_port_guides_by_name():
    doc = json.loads((ROOT / 'tests/fixtures/cad_features/feature-frame.json').read_text())
    doc['cables']['routes'] = [{}]
    with pytest.raises(step_ocp.UnsupportedStepData, match='routes'):
        step_ocp.plan_from_document(doc)
    doc['cables']['routes'] = []
    with pytest.raises(step_ocp.UnsupportedStepData, match='port guides'):
        step_ocp.plan_from_document(doc)



@pytest.mark.parametrize('field', ['seat_slot', 'gussets'])
@pytest.mark.parametrize('assembly', [False, True])
def test_direct_step_refuses_unsupported_frame_features(field, assembly):
    frame = {'geometry': {field: {'enabled': True}}}
    document = {'assembly_version': 1, 'frame': frame} if assembly else frame
    with pytest.raises(step_ocp.UnsupportedStepData, match=rf'geometry\.{field}'):
        step_ocp.plan_from_document(document)
