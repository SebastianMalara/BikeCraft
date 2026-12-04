"""Persistent rider body profile: additive schema, compatibility and channel round trips."""
import json
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from pydantic import ValidationError
import pytest

from bikecraft import native_runtime
from bikecraft.assembly import AssemblyDocument
from bikecraft.native_runtime import NativeCoreError, run
from bikecraft.rider import BODY_METHODS, BODY_PROTOCOL, RiderConfiguration
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
ROAD = ROOT / 'tests/fixtures/core_contract/v1/road.json'
BODY = {'protocol': BODY_PROTOCOL, 'provenance': 'fitter', 'height_mm': 1780.0, 'inseam_mm': 842.0,
        'torso_mm': 610.0, 'arm_mm': 640.0, 'foot_mm': 271.0}
AVATAR = {'thigh': 455, 'shank': 420, 'torso': 480, 'upper_arm': 305, 'forearm': 290}
requires_core = pytest.mark.skipif(not native_runtime.binary_path().is_file(),
                                   reason='Requires a local native core build')


def road():
    return json.loads(ROAD.read_text(encoding='utf-8'))


def legacy_rider():
    """A rider saved before the profile existed: avatar lengths and torso angle only."""
    return run('assembly.rider', {'document': road(), 'configuration': {'thigh_mm': 470.0, 'torso_deg': 33.0}})['document']


@requires_core
def test_legacy_rider_documents_keep_their_exact_shape():
    legacy = legacy_rider()
    assert not {'body_measurements', 'posture_preference', 'avatar_basis'} & set(legacy['rider'])
    normalized = run('document.normalize', {'document': json.loads(json.dumps(legacy))})['document']
    assert normalized == legacy
    python = AssemblyDocument.model_validate(legacy).model_dump(mode='json')
    assert python['rider'] == legacy['rider']


@requires_core
def test_profile_round_trips_native_python_and_normalize():
    configuration = {'avatar_basis': 'example', 'body_measurements': BODY, 'posture_preference': 'sport'}
    saved = run('assembly.rider', {'document': road(), 'configuration': configuration})['document']
    rider = saved['rider']
    assert rider['body_measurements'] == BODY and rider['posture_preference'] == 'sport'
    assert rider['avatar_basis'] == 'example' and rider['torso_deg'] == 40.0
    assert run('document.normalize', {'document': json.loads(json.dumps(saved))})['document'] == saved
    assert RiderConfiguration.model_validate(rider).model_dump(mode='json') == rider
    partial = {'protocol': BODY_PROTOCOL, 'provenance': 'self_measured', 'foot_mm': 265.0}
    sparse = run('assembly.rider', {'document': road(), 'configuration': {'body_measurements': partial}})['document']
    assert sparse['rider']['body_measurements'] == partial
    assert RiderConfiguration.model_validate(sparse['rider']).body_measurements.inseam_mm is None


@requires_core
@pytest.mark.parametrize('body', [
    {**BODY, 'protocol': 'fit-kit'},
    {'protocol': BODY_PROTOCOL, 'provenance': 'fitter'},
    {**BODY, 'foot_mm': 900.0},
    {**BODY, 'provenance': 'guess'},
    {**BODY, 'shoulder_mm': 400.0},
])
def test_native_and_python_refuse_the_same_invalid_profiles(body):
    with pytest.raises(NativeCoreError):
        run('assembly.rider', {'document': road(), 'configuration': {'body_measurements': body}})
    with pytest.raises(ValidationError):
        RiderConfiguration.model_validate({'body_measurements': body})
    with pytest.raises(ValidationError):
        RiderConfiguration.model_validate({'posture_preference': 'relaxed'})


@requires_core
def test_avatar_fit_keeps_profile_and_marks_avatar_entered():
    saved = run('assembly.rider', {'document': road(), 'configuration': {
        'avatar_basis': 'example', 'body_measurements': BODY, 'posture_preference': 'aero'}})['document']
    applied = run('project.fit.apply', {'document': saved, 'scheme': 'rider-direct', 'measurements': AVATAR,
                                        'target': 'rider_anatomy'})['document']
    assert applied['rider']['body_measurements'] == BODY
    assert applied['rider']['posture_preference'] == 'aero'
    assert applied['rider']['avatar_basis'] == 'entered' and applied['rider']['thigh_mm'] == 455
    # The posture preference never moves the avatar torso angle or the bicycle.
    assert applied['rider']['torso_deg'] == 40.0
    assert applied['frame'] == saved['frame']


def test_every_body_field_has_a_method_and_the_protocol_is_bikecraft_s_own():
    assert set(BODY_METHODS) == {'height_mm', 'inseam_mm', 'torso_mm', 'arm_mm', 'foot_mm'}
    assert BODY_PROTOCOL == 'bikecraft-body-v1'
    assert 'longest toe' in BODY_METHODS['foot_mm']


@requires_core
def test_cli_saves_and_reopens_the_profile(tmp_path):
    project, configuration = tmp_path / 'road.json', tmp_path / 'rider.json'
    project.write_text(ROAD.read_text(encoding='utf-8'), encoding='utf-8')
    configuration.write_text(json.dumps({'avatar_basis': 'example', 'body_measurements': BODY,
                                         'posture_preference': 'upright'}), encoding='utf-8')
    environment = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    saved = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'rider', str(project), '--configuration',
                            str(configuration), '--save-configuration'], cwd=ROOT, env=environment,
                           check=True, capture_output=True, text=True, timeout=60)
    document = json.loads(saved.stdout)
    assert document['rider']['body_measurements'] == BODY
    reopened = tmp_path / 'saved.json'
    reopened.write_text(saved.stdout, encoding='utf-8')
    study = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'rider', str(reopened)], cwd=ROOT,
                           env=environment, check=True, capture_output=True, text=True, timeout=60)
    assert json.loads(study.stdout)['configuration']['body_measurements'] == BODY


@requires_core
@pytest.mark.asyncio
async def test_mcp_saves_and_reads_the_profile():
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'],
                                       env={**os.environ, 'PYTHONPATH': str(ROOT / 'src')})
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            result = await session.call_tool('assembly_rider', {'document': road(), 'configuration': {
                'avatar_basis': 'example', 'body_measurements': BODY}})
            assert not result.isError
            document = decode_result(result)['document']
            study = await session.call_tool('project_rider', {'document': document})
            assert not study.isError
    assert document['rider']['body_measurements'] == BODY
    assert decode_result(study)['configuration']['body_measurements'] == BODY


@requires_core
def test_profile_estimated_avatar_draws_in_side_view_and_reports_missing_or_plan_views():
    from bikecraft.rider import estimate_avatar_from_body
    est = estimate_avatar_from_body(BODY)
    assert est['values']['upper_arm_mm'] + est['values']['forearm_mm'] == BODY['arm_mm']
    assert est['values']['nominal_foot_mm'] == BODY['foot_mm']
    assert not est['example_fields']

    config = {**est['values'], 'avatar_basis': 'profile_estimated', 'body_measurements': BODY}
    # Bare frame: reports missing components and draws no rider SVG.
    bare = run('assembly.rider', {'document': road(), 'configuration': config})['document']
    bare_study = run('project.rider', {'document': bare})
    assert bare_study['status'] == 'missing_components'
    assert bare_study['missing'] == ['seating', 'front_end', 'drivetrain']
    assert bare_study['avatar_source']['basis'] == 'profile_estimated'
    bare_preview = native_runtime.preview(bare, 'side')
    assert 'data-rider=' not in bare_preview['svg']
    assert bare_preview['rider_drawing']['status'] == 'missing_components'
    assert bare_preview['rider_drawing']['missing'] == ['seating', 'front_end', 'drivetrain']

    # Equipped bike: side view draws profile_estimated rider; plan views omit it.
    complete = run('assembly.drivetrain', {
        'document': json.loads((ROOT / 'examples/gravel-seating.json').read_text(encoding='utf-8'))
    })['document']
    equipped = run('assembly.rider', {'document': complete, 'configuration': config})['document']
    side = native_runtime.preview(equipped, 'side')
    assert 'data-rider="rider" data-rider-basis="profile_estimated"' in side['svg']
    assert side['rider_drawing'] == {
        'status': 'ready', 'missing': [], 'avatar_basis': 'profile_estimated', 'view_supported': True,
    }
    for plan_view in ('top', 'seat_plan', 'cockpit'):
        plan = native_runtime.preview(equipped, plan_view)
        assert 'data-rider=' not in plan['svg']
        assert plan['rider_drawing']['view_supported'] is False

    # Changing body measurements updates the rendered rider shoulder geometry.
    taller_body = {**BODY, 'inseam_mm': 920.0, 'torso_mm': 700.0, 'arm_mm': 700.0}
    taller_est = estimate_avatar_from_body(taller_body)
    taller = run('assembly.rider', {'document': complete, 'configuration': {
        **taller_est['values'], 'avatar_basis': 'profile_estimated', 'body_measurements': taller_body,
    }})['document']
    assert native_runtime.preview(taller, 'side')['rider_shoulder'] != side['rider_shoulder']


@pytest.mark.parametrize('group,height_mm,expected', [
    # Source-backed ANSUR II (NATICK/TR-15/007, Dec 2014) linear conditional-median fixtures
    # computed independently from ANSUR_II_MALE_Public.csv (n=4082) and ANSUR_II_FEMALE_Public.csv (n=1986).
    ('male', 1491.0, {'inseam_mm': 690.0, 'torso_mm': 514.0, 'arm_mm': 557.0, 'foot_mm': 234.0}),
    ('male', 1648.0, {'inseam_mm': 782.0, 'torso_mm': 561.0, 'arm_mm': 618.0, 'foot_mm': 256.0}),
    ('male', 1756.0, {'inseam_mm': 845.0, 'torso_mm': 593.0, 'arm_mm': 660.0, 'foot_mm': 271.0}),
    ('male', 1870.0, {'inseam_mm': 912.0, 'torso_mm': 627.0, 'arm_mm': 704.0, 'foot_mm': 287.0}),
    ('male', 1993.0, {'inseam_mm': 984.0, 'torso_mm': 664.0, 'arm_mm': 752.0, 'foot_mm': 304.0}),
    ('female', 1409.0, {'inseam_mm': 653.0, 'torso_mm': 483.0, 'arm_mm': 519.0, 'foot_mm': 215.0}),
    ('female', 1525.0, {'inseam_mm': 721.0, 'torso_mm': 517.0, 'arm_mm': 565.0, 'foot_mm': 232.0}),
    ('female', 1628.0, {'inseam_mm': 781.0, 'torso_mm': 547.0, 'arm_mm': 606.0, 'foot_mm': 246.0}),
    ('female', 1740.0, {'inseam_mm': 847.0, 'torso_mm': 580.0, 'arm_mm': 650.0, 'foot_mm': 262.0}),
    ('female', 1829.0, {'inseam_mm': 899.0, 'torso_mm': 606.0, 'arm_mm': 686.0, 'foot_mm': 274.0}),
])
def test_ansur2_prefill_matches_source_backed_fixtures(group, height_mm, expected):
    from bikecraft.rider import PREFILL_METHOD, estimate_body_from_height
    result = estimate_body_from_height(height_mm, group)
    assert result['reference_group'] == group
    assert result['prefill_method'] == PREFILL_METHOD
    assert result['height_mm'] == height_mm
    for key, value in expected.items():
        assert result[key] == value, f'{group}@{height_mm} {key}: {result[key]} != {value}'


@pytest.mark.parametrize('group,bad_height', [
    ('male', 1490.0), ('male', 1994.0), ('female', 1408.0), ('female', 1830.0),
])
def test_ansur2_prefill_refuses_out_of_range_statures(group, bad_height):
    from bikecraft.rider import estimate_body_from_height
    with pytest.raises(ValueError, match='ANSUR II'):
        estimate_body_from_height(bad_height, group)


@requires_core
def test_prefill_provenance_and_manual_overrides_round_trip_native_and_python():
    from bikecraft.rider import PREFILL_METHOD, estimate_avatar_from_body, estimate_body_from_height
    est = estimate_body_from_height(1680.0, 'female')
    # Builder manually overrides inseam_mm while keeping torso, arm and foot as ANSUR II estimates.
    body = {
        'protocol': BODY_PROTOCOL,
        'provenance': 'self_measured',
        'height_mm': 1680.0,
        'inseam_mm': 825.0,
        'torso_mm': est['torso_mm'],
        'arm_mm': est['arm_mm'],
        'foot_mm': est['foot_mm'],
        'reference_group': 'female',
        'prefill_method': PREFILL_METHOD,
        'estimated_fields': ['torso_mm', 'arm_mm', 'foot_mm'],
    }
    avatar = estimate_avatar_from_body(body)['values']
    saved = run('assembly.rider', {'document': road(), 'configuration': {
        **avatar, 'avatar_basis': 'profile_estimated', 'body_measurements': body,
    }})['document']
    assert saved['rider']['body_measurements'] == body
    assert run('document.normalize', {'document': json.loads(json.dumps(saved))})['document'] == saved
    assert RiderConfiguration.model_validate(saved['rider']).model_dump(mode='json') == saved['rider']

    # Invalid prefill provenance rejected identically by native and Python.
    bad = {**body, 'estimated_fields': ['torso_mm', 'torso_mm']}
    with pytest.raises(NativeCoreError):
        run('assembly.rider', {'document': road(), 'configuration': {'body_measurements': bad}})
    with pytest.raises(ValidationError):
        RiderConfiguration.model_validate({'body_measurements': bad})
