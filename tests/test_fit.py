"""Fit formulas, datum conventions, geometry transactions and public adapters."""
import copy
import json
import math
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from seat_inset_expectations import with_default_seat_inset

from bikecraft import native_runtime
from bikecraft.solidcraft import decode_result

ROAD = Path('tests/fixtures/core_contract/v1/road.json')
SEATED = Path('examples/gravel-seating.json')
SCHEME = {
    'version': 1,
    'name': 'Schema sintetico',
    'inputs': [
        {'id': 'length', 'label': 'Misura primaria'},
        {'id': 'estimated', 'label': 'Misura secondaria',
         'estimate': {'from': 'length', 'factor': 0.5, 'offset_mm': 10}},
    ],
    'targets': {'saddle_height': {'distance': {
        'offset_mm': 60, 'terms': {'length': 0.5, 'estimated': 0.75},
    }}},
}


def load(path):
    return json.loads(path.read_text())


def run(operation, document, **payload):
    return native_runtime.run(operation, {'document': document, **payload})


def test_custom_formula_reports_measured_estimated_and_missing_inputs():
    document = load(SEATED)
    missing = run('project.fit', document, scheme=SCHEME)
    row, = missing['targets']
    assert row['missing'] == ['estimated', 'length']
    assert not row['can_apply'] and row['target_mm'] is None
    report = run('project.fit', document, scheme=SCHEME, measurements={'length': 780})
    assert report['readings'] == {
        'length': {'basis': 'measured', 'value_mm': 780},
        'estimated': {'basis': 'estimated', 'from': 'length', 'value_mm': 400},
    }
    row, = report['targets']
    assert row['target_mm'] == [750]
    assert row['delta_mm'] == pytest.approx([750 - row['current_mm'][0]])
    assert row['estimated'] == ['estimated'] and row['can_apply']
    measured = run('project.fit', document, scheme=SCHEME,
                   measurements={'length': 780, 'estimated': 390})
    assert measured['targets'][0]['target_mm'] == [742.5]
    assert measured['targets'][0]['estimated'] == []


def test_reference_fit_moves_only_after_explicit_apply_and_respects_locks():
    document = load(SEATED)
    baseline = copy.deepcopy(document)
    solved = run('assembly.solve', document)
    [sx, _, sz] = solved['seating']['datums']['extended_saddle_reference']
    [bx, _, bz] = solved['front_end']['datums']['handlebar_center']
    [hx, _, hz] = solved['front_end']['datums']['hand_left']
    measurements = {
        'saddle_height': math.hypot(sx, sz) + 3, 'saddle_x': sx - 2, 'saddle_z': sz + 1,
        'bar_x': bx + 5, 'bar_z': bz + 4, 'hands_x': hx + 4, 'hands_z': hz + 3,
        'crank': 170,
    }
    report = run('project.fit', document, measurements=measurements)
    rows = {row['id']: row for row in report['targets']}
    assert all(rows[key]['can_apply'] for key in ('saddle_height', 'saddle_xy', 'handlebar_xy', 'hands_xy'))
    assert not rows['crank_length']['can_apply'] and rows['crank_length']['current_mm'] is None
    for target, datum, expected in [
        ('saddle_height', ('seating', 'extended_saddle_reference'), [measurements['saddle_height']]),
        ('saddle_xy', ('seating', 'extended_saddle_reference'), [sx - 2, sz + 1]),
        ('handlebar_xy', ('front_end', 'handlebar_center'), [bx + 5, bz + 4]),
        ('hands_xy', ('front_end', 'hand_left'), [hx + 4, hz + 3]),
    ]:
        edited = run('project.fit.apply', document, measurements=measurements, target=target)['document']
        reopened = run('assembly.solve', json.loads(json.dumps(edited)))
        [x, _, z] = reopened[datum[0]]['datums'][datum[1]]
        actual = [math.hypot(x, z)] if target == 'saddle_height' else [x, z]
        assert actual == pytest.approx(expected, abs=1e-6)
    assert document == baseline
    locked = run('project.geometry', document, constraints={'frame_locked': True})['document']
    report = run('project.fit', locked, measurements=measurements)
    rows = {row['id']: row for row in report['targets']}
    assert rows['saddle_height']['can_apply']
    assert not rows['saddle_xy']['can_apply']
    assert not rows['handlebar_xy']['can_apply']
    with pytest.raises(native_runtime.NativeCoreError, match='Locked'):
        run('project.fit.apply', locked, measurements=measurements, target='hands_xy')
    driven = run('assembly.drivetrain', document)['document']
    changed = run('project.fit.apply', driven, measurements=measurements, target='crank_length')['document']
    assert changed['drivetrain']['crank_length_mm'] == 170


def test_unavailable_components_and_invalid_profile_or_target():
    document = load(ROAD)
    assert not run('project.fit', document, measurements={'crank': 165})['targets'][-1]['can_apply']
    with pytest.raises(native_runtime.NativeCoreError, match='Trasmissione'):
        run('project.fit.apply', document, measurements={'crank': 165}, target='crank_length')
    with pytest.raises(native_runtime.NativeCoreError, match='mancanti|Mancano'):
        run('project.fit.apply', load(SEATED), target='saddle_height')
    invalid = copy.deepcopy(SCHEME)
    invalid['targets']['saddle_height']['distance']['terms']['unknown'] = 1
    with pytest.raises(native_runtime.NativeCoreError, match='formule'):
        run('project.fit', document, scheme=invalid)
    with pytest.raises(native_runtime.NativeCoreError, match='sconosciuta'):
        run('project.fit', document, measurements={'unknown': 720})
    with pytest.raises(native_runtime.NativeCoreError, match='non appartiene'):
        run('project.fit.apply', document, scheme=SCHEME, target='crank_length')


@pytest.mark.asyncio
async def test_cli_and_real_mcp_fit_transaction(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    scheme_file, measurements_file = tmp_path / 'scheme.json', tmp_path / 'measurements.json'
    scheme_file.write_text(json.dumps(SCHEME))
    measurements = {'length': 780}
    measurements_file.write_text(json.dumps(measurements))
    cli = [sys.executable, '-m', 'bikecraft.cli', 'fit', str(SEATED),
           '--scheme', str(scheme_file), '--measurements', str(measurements_file)]
    cli_report = json.loads(subprocess.check_output(cli, env=env))
    cli_edited = json.loads(subprocess.check_output([*cli, '--apply', 'saddle_height'], env=env))
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    payload = {'document': load(SEATED), 'scheme': SCHEME, 'measurements': measurements}
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            tools = await session.list_tools()
            assert {'project_fit', 'project_fit_apply'} <= {tool.name for tool in tools.tools}
            report = decode_result(await session.call_tool('project_fit', payload))
            edited = decode_result(await session.call_tool('project_fit_apply', {
                **payload, 'target': 'saddle_height',
            }))
    assert report == cli_report
    assert edited['document'] == cli_edited


ANATOMY_SCHEME = {
    'version': 1,
    'name': 'Misure sintetiche del ciclista',
    'inputs': [
        {'id': 'inseam', 'label': 'Cavallo'},
        {'id': 'lower_leg', 'label': 'Gamba inferiore',
         'estimate': {'from': 'inseam', 'factor': 0.5}},
        {'id': 'arm', 'label': 'Braccio'},
    ],
    'targets': {'rider_anatomy': {
        'thigh_mm': {'offset_mm': 35, 'terms': {'inseam': 0.5}},
        'shank_mm': {'terms': {'lower_leg': 1}},
        'upper_arm_mm': {'terms': {'arm': 1}},
    }},
}


def test_anatomy_preview_and_atomic_merge_into_existing_rider():
    complete = run('assembly.drivetrain', load(SEATED))['document']
    motion = {'phase_a_deg':90, 'pitch_a_deg':10, 'phase_b_deg':270, 'pitch_b_deg':-10}
    document = run('assembly.rider', complete, configuration={
        'torso_deg': 46, 'hip_x_mm': -28, 'foot_motion': motion,
    })['document']
    readings = {'inseam': 840}
    payload = {'scheme': ANATOMY_SCHEME, 'measurements': readings}
    row, = run('project.fit', document, **payload)['targets']
    assert row['axes'] == ['thigh_mm', 'shank_mm', 'upper_arm_mm']
    assert row['current_basis'] == 'saved_rider'
    assert row['current_mm'] == [450, 430, 310]
    assert row['target_mm'] == [455, 420, None]
    assert row['delta_mm'] == [5, -10, None]
    assert row['missing'] == ['arm'] and row['estimated'] == ['lower_leg']
    assert not row['can_apply']
    with pytest.raises(native_runtime.NativeCoreError, match='Mancano'):
        run('project.fit.apply', document, **payload, target='rider_anatomy')

    payload['measurements'] = {**readings, 'arm': 315}
    candidate = run('project.fit.apply', document, **payload, target='rider_anatomy')['document']
    assert candidate['rider'] == {**document['rider'], 'thigh_mm':455, 'shank_mm':420, 'upper_arm_mm':315,
                                  'avatar_basis':'entered'}
    assert run('assembly.solve', candidate) == run('assembly.solve', document)
    reopened = run('document.normalize', json.loads(json.dumps(candidate)))['document']
    observed = run('project.rider', reopened)
    assert observed['saved'] and observed['configuration'] == candidate['rider']
    pose = observed['pose']
    knee = pose['right']['knee']['joint_xz_mm']
    assert math.dist(pose['hip_xz_mm'], knee) == pytest.approx(455)
    assert math.dist(knee, pose['right']['ankle_xz_mm']) == pytest.approx(420)


def test_anatomy_validation_and_direct_preset_on_bare_frame():
    document = load(ROAD)
    inputs = {'thigh':455, 'shank':420, 'torso':480, 'upper_arm':305, 'forearm':290}
    row, = run('project.fit', document, scheme='rider-direct', measurements=inputs)['targets']
    assert row['current_basis'] == 'example_rider'
    assert row['can_apply']
    updated = run('project.fit.apply', document, scheme='rider-direct',
                  measurements=inputs, target='rider_anatomy')['document']
    expected = with_default_seat_inset(document)
    assert updated['frame']['geometry'] == expected['geometry']
    assert updated['frame']['evidence'] == expected['evidence']
    assert updated['rider']['thigh_mm'] == 455
    assert run('project.rider', updated)['status'] == 'missing_components'

    invalid = copy.deepcopy(ANATOMY_SCHEME)
    invalid['targets']['rider_anatomy']['torso_deg'] = {'offset_mm':45, 'terms':{}}
    with pytest.raises(native_runtime.NativeCoreError, match='formule'):
        run('project.fit', document, scheme=invalid)
    row, = run('project.fit', document, scheme='rider-direct',
               measurements={**inputs, 'thigh':0})['targets']
    assert not row['can_apply']
    assert 'misure del manichino' in row['reason']


@pytest.mark.asyncio
async def test_anatomy_direct_cli_and_mcp_agree(tmp_path):
    path = tmp_path / 'measurements.json'
    readings = {'thigh':465, 'shank':425, 'torso':500, 'upper_arm':310, 'forearm':300}
    path.write_text(json.dumps(readings))
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    cli = [sys.executable, '-m', 'bikecraft.cli', 'fit', str(ROAD), '--scheme-preset',
           'rider-direct', '--measurements', str(path)]
    expected_report = json.loads(subprocess.check_output(cli, env=env))
    expected_document = json.loads(subprocess.check_output([*cli, '--apply', 'rider_anatomy'], env=env))
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    payload = {'document':load(ROAD), 'scheme':'rider-direct', 'measurements':readings}
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            report = decode_result(await session.call_tool('project_fit', payload))
            edited = decode_result(await session.call_tool('project_fit_apply', {
                **payload, 'target': 'rider_anatomy',
            }))
    assert report == expected_report
    assert edited['document'] == expected_document
