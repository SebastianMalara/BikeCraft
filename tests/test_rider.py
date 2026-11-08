"""Independent linkage, phase, footwear and project persistence witnesses."""
import json
import math
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.assembly import load_project
from bikecraft.solidcraft import decode_result

SEATED = Path('examples/gravel-seating.json')
ROAD = Path('tests/fixtures/core_contract/v1/road.json')
MOTION = {'phase_a_deg': 330, 'pitch_a_deg': -10, 'phase_b_deg': 30, 'pitch_b_deg': 20}


def run(operation, document, **payload):
    return native_runtime.run(operation, {'document': document, **payload})


def load(path=SEATED):
    return json.loads(path.read_text())


def mounted(**changes):
    return run('assembly.drivetrain', load(), changes=changes)['document']


def test_rider_contacts_and_linkage_close_against_resolved_bicycle():
    document = mounted(crank_phase_deg=35, pedal_fit={
        'right': {'pitch_deg': 12, 'yaw_deg': 8, 'cleat_stack_mm': 7},
        'left': {'mounting': 'platform', 'pitch_deg': -5, 'yaw_deg': 9},
    })
    bike = run('assembly.solve', document)
    report = run('project.rider', document)
    pose, config = report['pose'], report['configuration']
    assert report['phase_deg'] == 35
    assert report['contacts']['saddle_xz_mm'] == bike['seating']['datums']['saddle_reference'][::2]
    hand = bike['front_end']['datums']['hand_left'][::2]
    assert report['contacts']['hand_xz_mm'] == hand
    assert math.dist(pose['hip_xz_mm'], pose['shoulder_xz_mm']) == pytest.approx(config['torso_mm'])
    elbow = pose['arm']['joint_xz_mm']
    assert math.dist(pose['shoulder_xz_mm'], elbow) == pytest.approx(config['upper_arm_mm'])
    assert math.dist(elbow, hand) == pytest.approx(config['forearm_mm'])
    for side in ('left', 'right'):
        leg = pose[side]
        assert leg['foot_basis'] == 'mounted_shoe'
        assert leg['pedal_axis_xz_mm'] == pytest.approx(bike['drivetrain']['datums']['pedal_mount_' + side][::2])
        foot = bike['drivetrain']['pedal_fit']['feet'][side]
        for datum in ('heel', 'toe', 'pedal_contact'):
            assert leg[datum + '_xz_mm'] == pytest.approx(foot[datum + '_mm'][::2])
        knee = leg['knee']['joint_xz_mm']
        assert math.dist(pose['hip_xz_mm'], knee) == pytest.approx(config['thigh_mm'])
        assert math.dist(knee, leg['ankle_xz_mm']) == pytest.approx(config['shank_mm'])


def test_pedal_cycle_seam_and_out_of_reach():
    document = mounted()
    config = {'foot_motion': MOTION}
    study = lambda phase: run('project.rider', document, configuration=config, phase_deg=phase)
    neutral = study(0)
    assert neutral == study(360)
    assert neutral['pose']['right']['foot_pitch_deg'] == pytest.approx(5)
    assert study(330)['pose']['right']['foot_pitch_deg'] == -10
    assert study(30)['pose']['right']['foot_pitch_deg'] == 20
    assert study(150)['pose']['left']['foot_pitch_deg'] == -10
    assert neutral['cycle']['samples_per_leg'] == 72
    for side in ('left', 'right'):
        observations = [study(phase)['pose'][side]['knee']['angle_deg'] for phase in range(0, 360, 5)]
        reachable = [angle for angle in observations if angle is not None]
        report = neutral['cycle'][side]
        assert report['knee_range_deg'] == pytest.approx([min(reachable), max(reachable)])
        assert report['unreachable_samples'] == observations.count(None)
    extreme = run('project.rider', document, configuration={'thigh_mm':100, 'shank_mm':100})
    assert extreme['pose']['right']['knee']['status'] == 'too_far'
    assert extreme['pose']['right']['knee']['joint_xz_mm'] is None
    assert extreme['cycle']['right'] == {'knee_range_deg':None, 'unreachable_samples':72}


def test_rider_settings_reopen_without_moving_bike_and_validate_input():
    assert run('project.rider', load(ROAD))['missing'] == ['seating', 'front_end', 'drivetrain']
    document = mounted()
    config = {'torso_deg':52, 'foot_motion':MOTION}
    updated = run('assembly.rider', document, configuration=config)['document']
    reopened = load_project(json.loads(json.dumps(updated))).model_dump(mode='json')
    assert run('project.rider', reopened)['configuration']['torso_deg'] == 52
    assert run('project.rider', reopened)['saved']
    assert run('assembly.solve', updated) == run('assembly.solve', document)
    normalized = run('document.normalize', updated)['document']
    assert normalized == updated
    assert run('assembly.rider', updated, configuration=None)['document'] == document
    with pytest.raises(native_runtime.NativeCoreError, match='fasi distinte'):
        run('project.rider', document, configuration={'foot_motion':{**MOTION,'phase_b_deg':330}})
    with pytest.raises(native_runtime.NativeCoreError, match='fase'):
        run('project.rider', document, phase_deg=361)


@pytest.mark.asyncio
async def test_rider_cli_and_real_mcp(tmp_path):
    document = mounted()
    path = tmp_path / 'rider.json'
    path.write_text(json.dumps(document))
    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    cli = [sys.executable, '-m', 'bikecraft.cli', 'rider', str(path), '--phase-deg', '60']
    expected = json.loads(subprocess.check_output(cli, env=env))
    parameters = StdioServerParameters(command=sys.executable, args=['-m','bikecraft.server'], env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            actual = decode_result(await session.call_tool('project_rider', {
                'document':document,'phase_deg':60,
            }))
            updated = decode_result(await session.call_tool('assembly_rider', {
                'document':document,'configuration':{'torso_deg':51},
            }))
    assert actual == expected
    assert updated['document']['rider']['torso_deg'] == 51
