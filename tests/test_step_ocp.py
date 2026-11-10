"""Direct OCP STEP export: five-solid roundtrip, explicit refusals, atomic output."""
import builtins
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


def assert_bbox(actual, expected):
    assert len(actual) == 2
    for measured, target in zip(actual, expected):
        assert measured == pytest.approx(target, abs=1e-6)


def test_plan_validation_reads_five_constant_wall_tubes():
    tubes = step_ocp.validate_plan(plan())
    assert [tube.name for tube in tubes] == [
        'bb-shell', 'head-tube', 'montante-ramo', 'seat-tube', 'trave-principale']
    expected = expectations(plan())
    for tube in tubes:
        volume, bbox = expected[tube.name]
        assert tube.volume_mm3 == pytest.approx(volume, rel=1e-12)
        assert_bbox(tube.bbox_mm, bbox)
        assert tube.wall > 0 and tube.inner_radius > 0


@requires_native
def test_fixture_is_the_existing_resolved_plan():
    from bikecraft.freecad_plan import make_freecad_plan

    document = json.loads(GRAPH.read_text(encoding='utf-8'))
    assert make_freecad_plan(document) == plan()


@pytest.mark.parametrize('mutation, message', [
    ('plan-profile', 'Unsupported plan profile'),
    ('units', 'millimetres'),
    ('body-kind', 'unsupported kind'),
    ('butted-profile', 'exactly four'),
    ('tapered-profile', 'constant-wall'),
    ('solid-profile', 'both be positive'),
    ('zero-length', 'start and end must be distinct'),
    ('duplicate-name', 'duplicate body name'),
])
def test_unsupported_profiles_are_refused_without_output(tmp_path, mutation, message):
    document = plan()
    if mutation == 'plan-profile':
        document['profile'] = 'freecad-frame-v1'
    elif mutation == 'units':
        document['units'] = 'in'
    elif mutation == 'body-kind':
        document['bodies'][0]['kind'] = 'bb_shell'
    elif mutation == 'butted-profile':
        document['bodies'][0]['profile'] = [
            [0, 20], [34, 20], [34, 19], [68, 19], [68, 18], [0, 18]]
    elif mutation == 'tapered-profile':
        document['bodies'][0]['profile'] = [[0, 20], [68, 19], [68, 18], [0, 18]]
    elif mutation == 'solid-profile':
        document['bodies'][0]['profile'] = [[0, 20], [68, 20], [68, 0], [0, 0]]
    elif mutation == 'zero-length':
        document['bodies'][0]['end'] = document['bodies'][0]['start']
    elif mutation == 'duplicate-name':
        document['bodies'][1]['name'] = document['bodies'][0]['name']
    destination = tmp_path / 'refused.step'
    with pytest.raises(UnsupportedStepData, match=message):
        step_ocp.build_step(document, destination)
    assert not destination.exists()
    assert list(tmp_path.iterdir()) == []


def test_missing_optional_dependency_explains_the_extra(monkeypatch):
    step_ocp._load_ocp.cache_clear()
    real_import = builtins.__import__

    def fake_import(name, *args, **kwargs):
        if name == 'OCP':
            raise ImportError('simulated missing OCP')
        return real_import(name, *args, **kwargs)

    monkeypatch.setattr(builtins, '__import__', fake_import)
    try:
        with pytest.raises(StepBackendUnavailable, match=r'bikecraft\[step-ocp\]'):
            step_ocp._load_ocp()
    finally:
        step_ocp._load_ocp.cache_clear()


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
    assert report['matching'] == 'geometry_multiset'
    assert report['scope'] == 'solid_geometry_only'
    data = destination.read_bytes()
    assert data.startswith(b'ISO-10303-21;') and b'END-ISO-10303-21;' in data[-128:]
    assert b'SI_UNIT(.MILLI.,.METRE.)' in data
    assert data.count(b'MANIFOLD_SOLID_BREP') == 5
    assert report['sha256'] == hashlib.sha256(data).hexdigest()
    assert set(report['bodies']) == set(expected)
    for name, (volume, bbox) in expected.items():
        assert report['bodies'][name]['volume_mm3'] == pytest.approx(
            volume, rel=1e-9, abs=1e-6)
        assert_bbox(report['bodies'][name]['bbox_mm'], bbox)
    assert PLAN.read_bytes() == source_before
    assert sorted(path.name for path in tmp_path.iterdir()) == ['five-tube.step']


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


def test_export_rejects_an_unknown_input_kind(tmp_path):
    with pytest.raises(UnsupportedStepData, match='plan or a saved general graph document'):
        step_ocp.export_step({'kind': 'frame'}, tmp_path / 'unknown.step')
