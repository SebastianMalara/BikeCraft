"""SRAM rear Flat Mount axle-to-mating-face datum, with isolated CAD evidence."""
import asyncio
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.brake_evidence import RearFlatMountHeightDatums, rear_flat_mount_height
from test_project_tasks import call, command


@pytest.mark.parametrize('rotor,nominal', [(140, 16), (160, 21), (180, 26), (200, 31), (220, 36)])
def test_measurement_is_relative_to_axle_and_has_no_published_tolerance(rotor, nominal):
    forward = {'point_mm': [64, -12, 121], 'outward_normal': [0, 0, 2]}
    rear = {'point_mm': [30, -12, 121.25], 'outward_normal': [0, 0, 1]}
    payload = {'axle': {'point_mm': [0, 16, 100], 'direction': [0, -2, 0]},
               'forward_face': forward, 'rear_face': rear,
               'uncertainty_mm': .1, 'evidence': 'Declared test datums'}
    report = rear_flat_mount_height(rotor, RearFlatMountHeightDatums.model_validate(payload))
    assert report['nominal_height_mm'] == nominal
    assert report['published_tolerance_mm'] is None
    assert report['status'] == 'measured'
    assert report['faces']['forward_face']['deviation_mm'] == 21 - nominal
    assert report['faces']['rear_face']['interval_mm'] == [21.15, 21.35]
    tilted = {**payload, 'rear_face': {**rear, 'outward_normal': [0, .1, 1]}}
    report = rear_flat_mount_height(rotor, RearFlatMountHeightDatums.model_validate(tilted))
    assert report['status'] == 'unknown'
    assert not report['faces']['rear_face']['parallel_for_projection']
    assert all(face['deviation_mm'] is None for face in report['faces'].values())


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires SolidCraft')
async def test_flat_mount_height_from_native_and_step_and_cli_mcp(tmp_path):
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    cad = StdioServerParameters(command=executable,
                               args=['mcp', '--headless', '--allow-path', str(tmp_path)])
    artifacts = []
    async with stdio_client(cad) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            for height in (21, 23):
                await call(session, 'new_design', name=f'Height {height}')
                commands = [
                    command('solid.cylinder', diameter=18, height=8, base=[0, 20, 0],
                            axis=[0, 1, 0], operation='new', body_name='axle'),
                    command('solid.cylinder', diameter=12, height=10, base=[0, 19, 0],
                            axis=[0, 1, 0], operation='cut', targets=['axle']),
                ]
                # Simplified CAD coupons with matching pitch and real planar
                # faces. The round holes are not a witness of SRAM slot geometry.
                for x, name in ((45, 'rear'), (79, 'forward')):
                    commands.extend([
                        command('solid.cylinder', diameter=14, height=10, base=[x, 40, height - 10],
                                axis=[0, 0, 1], operation='new', body_name=name),
                        command('solid.cylinder', diameter=5.2, height=12, base=[x, 40, height - 11],
                                axis=[0, 0, 1], operation='cut', targets=[name]),
                    ])
                await call(session, 'batch', commands=commands, verbose=False, rollback=True)
                native = tmp_path / f'{height}.solidcraft'
                step = tmp_path / f'{height}.step'
                await call(session, 'save', path=str(native))
                await call(session, 'export', path=str(step))
                for file in (native, step):
                    assert not (await call(session, 'open', path=str(file))).get('errors')
                    selection = {'axle': {'body': 'axle', 'diameter_mm': 12},
                                 'uncertainty_mm': .02, 'evidence': 'Isolated CAD test'}
                    centers = []
                    for role in ('forward', 'rear'):
                        topology = await call(session, 'body_topology', body=role, faces='all')
                        face, = [f for f in topology['faces'] if f.get('plane_normal') and f['plane_normal'][2] > .99]
                        selection[f'{role}_face'] = {'body': role, 'face': face['name']}
                        centers.append(face['centroid'])
                    assert math.dist(*centers) == pytest.approx(34, abs=.001)
                    artifacts.append((file, height, selection))

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            for file, height, selection in artifacts:
                path = tmp_path / 'selection.json'
                path.write_text(json.dumps(selection))
                original = file.read_bytes()
                process = await asyncio.create_subprocess_exec(
                    sys.executable, '-m', 'bikecraft.cli', 'brake-rear-flat-mount-height',
                    '--rotor-diameter-mm', '160', '--cad', str(file), '--selection', str(path), env=env,
                    stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
                )
                stdout, stderr = await process.communicate()
                assert process.returncode == 0, stderr.decode()
                assert file.read_bytes() == original
                result = json.loads(stdout)
                cad_measurement = result.pop('cad_measurement')
                assert cad_measurement['sha256'] == hashlib.sha256(original).hexdigest()
                assert result['status'] == 'measured'
                for face in result['faces'].values():
                    assert face['height_mm'] == height
                    assert face['deviation_mm'] == height - 21
                assert await call(session, 'brake_rear_flat_mount_height', rotor_diameter_mm=160,
                                  datums=result['datums']) == result

            file, _, selection = artifacts[0]
            selection['rear_face'] = selection['forward_face']
            path.write_text(json.dumps(selection))
            process = await asyncio.create_subprocess_exec(
                sys.executable, '-m', 'bikecraft.cli', 'brake-rear-flat-mount-height',
                '--rotor-diameter-mm', '160', '--cad', str(file), '--selection', str(path), env=env,
                stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
            )
            stdout, stderr = await process.communicate()
            assert process.returncode == 2 and not stdout and b'two distinct' in stderr


@pytest.mark.parametrize('nominal', [10, 15, 20, 25, 30, 35])
def test_flat_mount_boss_interval_requires_both_seat_planes(nominal):
    from bikecraft.brake_evidence import RearFlatMountThicknessDatums, rear_flat_mount_thickness

    caliper = {'point_mm': [3, 7, 80], 'outward_normal': [0, 0, 1]}
    seat = {'point_mm': [9, 5, 80 - nominal], 'outward_normal': [0, 0, -2]}
    boss = {'caliper_face': caliper, 'washer_seat': seat,
            'uncertainty_mm': .5, 'evidence': 'Opposed plane measurement'}
    measured = RearFlatMountThicknessDatums.model_validate({'forward_boss': boss, 'rear_boss': boss})
    report = rear_flat_mount_thickness(nominal, measured)
    assert report['status'] == 'within'
    assert report['bosses']['forward_boss']['interval_mm'] == [nominal - .5, nominal + .5]

    bad = {**boss, 'washer_seat': {**seat, 'point_mm': [9, 5, 79 - nominal]}, 'uncertainty_mm': .1}
    report = rear_flat_mount_thickness(nominal, RearFlatMountThicknessDatums.model_validate({'rear_boss': bad}))
    assert report['status'] == 'outside'
    assert report['bosses']['forward_boss']['status'] == 'unknown'

    crossing = {**boss, 'uncertainty_mm': .51}
    tilted = {**boss, 'washer_seat': {**seat, 'outward_normal': [0, .01, -1]}}
    report = rear_flat_mount_thickness(nominal, RearFlatMountThicknessDatums.model_validate(
        {'forward_boss': crossing, 'rear_boss': tilted}))
    assert report['status'] == 'unknown'
    assert report['bosses']['forward_boss']['thickness_mm'] == nominal
    assert report['bosses']['rear_boss']['opposed_for_projection'] is False
    assert report['bosses']['rear_boss']['thickness_mm'] is None


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires SolidCraft')
async def test_thickness_uses_counterbore_seat_on_reopened_cad(tmp_path):
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    cad = StdioServerParameters(command=executable,
                               args=['mcp', '--headless', '--allow-path', str(tmp_path)])
    paths = (tmp_path / 'bosses.solidcraft', tmp_path / 'bosses.step')
    selections = []
    async with stdio_client(cad) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            await call(session, 'new_design', name='Flat Mount thickness measurement coupons')
            commands = []
            for x, role, seat_height in ((0, 'forward', 4), (34, 'rear', 3.3)):
                commands.extend([
                    command('solid.cylinder', diameter=16, height=14, base=[x, 0, 0],
                            axis=[0, 0, 1], operation='new', body_name=role),
                    command('solid.cylinder', diameter=11, height=seat_height + 1, base=[x, 0, -1],
                            axis=[0, 0, 1], operation='cut', targets=[role]),
                    command('solid.cylinder', diameter=5.2, height=16, base=[x, 0, -1],
                            axis=[0, 0, 1], operation='cut', targets=[role]),
                ])
            await call(session, 'batch', commands=commands, verbose=False, rollback=True)
            await call(session, 'save', path=str(paths[0]))
            await call(session, 'export', path=str(paths[1]))
            for file in paths:
                assert not (await call(session, 'open', path=str(file))).get('errors')
                selection = {}
                for role in ('forward', 'rear'):
                    topology = await call(session, 'body_topology', body=role, faces='all')
                    planes = [face for face in topology['faces'] if face.get('plane_normal')]
                    cap, = [face for face in planes if face['plane_normal'][2] > .99]
                    base, seat = sorted((face for face in planes if face['plane_normal'][2] < -.99),
                                        key=lambda face: face['point'][2])
                    assert cap['point'][2] - base['point'][2] == pytest.approx(14)
                    selection[f'{role}_boss'] = {
                        'caliper_face': {'body': role, 'face': cap['name']},
                        'washer_seat': {'body': role, 'face': seat['name']},
                        'uncertainty_mm': .02,
                        'evidence': 'Isolated CAD counterbore coupon',
                    }
                selections.append(selection)

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            for file, selection in zip(paths, selections):
                path = tmp_path / 'seats.json'
                path.write_text(json.dumps(selection))
                original = file.read_bytes()
                process = await asyncio.create_subprocess_exec(
                    sys.executable, '-m', 'bikecraft.cli', 'brake-rear-flat-mount-thickness',
                    '--nominal-thickness-mm', '10', '--cad', str(file), '--selection', str(path), env=env,
                    stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
                )
                stdout, stderr = await process.communicate()
                assert process.returncode == 0, stderr.decode()
                assert file.read_bytes() == original
                result = json.loads(stdout)
                assert result.pop('cad_measurement')['sha256'] == hashlib.sha256(original).hexdigest()
                assert result['bosses']['forward_boss']['thickness_mm'] == 10
                assert result['bosses']['forward_boss']['status'] == 'within'
                assert result['bosses']['rear_boss']['thickness_mm'] == 10.7
                assert result['bosses']['rear_boss']['status'] == result['status'] == 'outside'
                assert await call(session, 'brake_rear_flat_mount_thickness', nominal_thickness_mm=10,
                                  datums=result['datums']) == result
