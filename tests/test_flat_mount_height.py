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
