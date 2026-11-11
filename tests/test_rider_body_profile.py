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
