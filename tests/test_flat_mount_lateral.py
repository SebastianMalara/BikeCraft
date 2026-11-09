"""Independent evidence for the SRAM rear Flat Mount lateral datum."""
import asyncio
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.brake_evidence import RearFlatMountLateralDatums, rear_flat_mount_lateral
from test_project_tasks import call, command


@pytest.mark.parametrize('spacing,nominal', [(135, 3.55), (142, 7.05), (148, 7.05), (157, 7.05)])
def test_lateral_datum_reports_signed_distance_without_a_published_tolerance(spacing, nominal):
    inputs = {'dropout_face': {'point_mm': [15, 12, 6], 'outward_normal': [0, 2, 0]},
              'forward_slot': {'point_mm': [49, 12 + nominal, 28], 'direction': [0, 0, -1]},
              'rear_slot': {'point_mm': [15, 12 - nominal, 28], 'direction': [0, 0, 1]},
              'uncertainty_mm': .1, 'evidence': 'Independent lateral datum'}
    result = rear_flat_mount_lateral(spacing, RearFlatMountLateralDatums.model_validate(inputs))
    assert result['status'] == 'measured'
    assert result['published_tolerance_mm'] is None
    assert result['slots']['forward_slot']['deviation_mm'] == 0
    assert result['slots']['rear_slot']['deviation_mm'] == -2 * nominal
    assert result['slots']['rear_slot']['offset_mm'] == -nominal

    inputs['rear_slot']['direction'] = [0, .1, 1]
    result = rear_flat_mount_lateral(spacing, RearFlatMountLateralDatums.model_validate(inputs))
    assert result['status'] == 'unknown'
    assert result['slots']['rear_slot']['interval_mm'] is None
    assert result['slots']['forward_slot']['offset_mm'] == nominal


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires SolidCraft')
async def test_slot_offsets_from_reopened_cad_match_mcp(tmp_path):
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    cad = StdioServerParameters(command=executable, args=['mcp', '--headless', '--allow-path', str(tmp_path)])
    files = (tmp_path / 'mount.solidcraft', tmp_path / 'mount.step')
    selections = []
    async with stdio_client(cad) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            await call(session, 'new_design', name='Flat Mount C slot and face coupons')
            commands = [
                command('solid.cylinder', diameter=20, height=5, base=[-20, 15, 0],
                        axis=[0, 1, 0], operation='new', body_name='dropout'),
                command('solid.box', length=54, width=16, height=10, corner=[35, 20, 11],
                        operation='new', body_name='mount'),
            ]
            # Same mounting face height. The rear slot is shifted 1 mm laterally.
            for role, x, y in (('forward', 79, 27.05), ('rear', 45, 28.05)):
                commands.extend([
                    command('sketch.create', name=role + '_slot', plane={'origin': [x, y, 10],
                            'x_dir': [1, 0, 0], 'y_dir': [0, 1, 0]}),
                    command('sketch.slot.center_point', center=[0, 0], end=[0, 1.2], width=5.2),
                    command('sketch.finish'),
                    command('solid.extrude', sketch=role + '_slot', distance=12,
                            direction='positive', operation='cut', targets=['mount']),
                ])
            await call(session, 'batch', commands=commands, verbose=False, rollback=True)
            await call(session, 'save', path=str(files[0]))
            await call(session, 'export', path=str(files[1]))
            for file in files:
                assert not (await call(session, 'open', path=str(file))).get('errors')
                topology = await call(session, 'body_topology', body='dropout', faces='all')
                face, = [f for f in topology['faces'] if f.get('plane_normal') and f['plane_normal'][1] > .99]
                assert face['point'][1] == pytest.approx(20)
                selection = {'dropout_face': {'body': 'dropout', 'face': face['name']},
                             'uncertainty_mm': .02, 'evidence': 'Reopened native and STEP test coupons'}
                topology = await call(session, 'body_topology', body='mount', faces='cylinders')
                for role, x in (('forward', 79), ('rear', 45)):
                    caps = [row for row in topology['cylinders'] if row['origin'][0] == pytest.approx(x)]
                    assert len(caps) == 2 and all(cap['radius'] == pytest.approx(2.6) for cap in caps)
                    assert abs(caps[0]['origin'][1] - caps[1]['origin'][1]) == pytest.approx(2.4)
                    selection[f'{role}_slot'] = {'body': 'mount', 'end_faces': [cap['names'][0] for cap in caps]}
                selections.append(selection)

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            for file, selection in zip(files, selections, strict=True):
                profile = tmp_path / 'selection.json'
                profile.write_text(json.dumps(selection))
                original = file.read_bytes()
                process = await asyncio.create_subprocess_exec(
                    sys.executable, '-m', 'bikecraft.cli', 'brake-rear-flat-mount-lateral',
                    '--hub-spacing-mm', '142', '--cad', str(file), '--selection', str(profile), env=env,
                    stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
                )
                stdout, stderr = await process.communicate()
                assert process.returncode == 0, stderr.decode()
                assert file.read_bytes() == original
                result = json.loads(stdout)
                assert result.pop('cad_measurement')['sha256'] == hashlib.sha256(original).hexdigest()
                assert result['slots']['forward_slot']['offset_mm'] == 7.05
                assert result['slots']['rear_slot']['offset_mm'] == 8.05
                assert result['slots']['rear_slot']['deviation_mm'] == 1
                assert await call(session, 'brake_rear_flat_mount_lateral', hub_spacing_mm=142,
                                  datums=result['datums']) == result


    selection = selections[-1]
    selection['rear_slot']['end_faces'][1] = selection.pop('forward_slot')['end_faces'][0]
    profile.write_text(json.dumps(selection))
    process = await asyncio.create_subprocess_exec(
        sys.executable, '-m', 'bikecraft.cli', 'brake-rear-flat-mount-lateral',
        '--hub-spacing-mm', '142', '--cad', str(files[-1]), '--selection', str(profile), env=env,
        stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
    )
    stdout, stderr = await process.communicate()
    assert process.returncode == 2 and not stdout and b'share two exact opposed sidewalls' in stderr
