"""Drawing p. 84 limits verified independently on declared and reopened CAD slots."""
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

from bikecraft.brake_evidence import FrontFlatThruSlots, front_flat_thru_slots
from test_project_tasks import call, command


@pytest.mark.parametrize(('overall', 'minor', 'status'), [
    ((7.3, .1), (5.2, .1), 'within'),
    ((8.6, .1), (5.2, .1), 'within'),
    ((7.2, .1), (5.2, .05), 'unknown'),
    ((7.0, .1), (5.2, .05), 'outside'),
    ((7.6, .05), (5.4, .05), 'outside'),
    ((None, None), (None, None), 'unknown'),
])
def test_front_flat_thru_limits(overall, minor, status):
    def measure(value):
        return dict(value_mm=value[0], uncertainty_mm=value[1], evidence='Measured slot cross-section')

    datums = FrontFlatThruSlots.model_validate({
        'lower_slot': {'overall_width': measure(overall), 'minor_dimension': measure(minor)},
    })
    result = front_flat_thru_slots(datums)
    assert result['source']['revision'] == 'J' and result['source']['page'] == 84
    assert result['slots']['upper_slot']['status'] == 'unknown'
    assert result['slots']['lower_slot']['status'] == status
    assert result['status'] == ('outside' if status == 'outside' else 'unknown')


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires SolidCraft')
async def test_front_flat_thru_real_cad_and_mcp(tmp_path):
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    cad = StdioServerParameters(command=executable, args=['mcp', '--headless', '--allow-path', str(tmp_path)])
    files = (tmp_path / 'fork.solidcraft', tmp_path / 'fork.step')
    selections = []
    # Drawing controls two dimensions. Hold cap diameter 5.2 and change only
    # the distance between caps, from 2.4 to 3.8 mm.
    async with stdio_client(cad) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            await call(session, 'new_design', name='Front Flat Thru width coupons')
            commands = [command('solid.box', length=54, width=16, height=10, corner=[0, 0, 0],
                                operation='new', body_name='mount')]
            for role, x, half_length in (('upper', 44, 1.2), ('lower', 10, 1.9)):
                commands.extend([
                    command('sketch.create', name=role, plane={'origin': [x, 8, -1],
                            'x_dir': [1, 0, 0], 'y_dir': [0, 1, 0]}),
                    command('sketch.slot.center_point', center=[0, 0], end=[0, half_length], width=5.2),
                    command('sketch.finish'),
                    command('solid.extrude', sketch=role, distance=12,
                            direction='positive', operation='cut', targets=['mount']),
                ])
            await call(session, 'batch', commands=commands, verbose=False, rollback=True)
            await call(session, 'save', path=str(files[0]))
            await call(session, 'export', path=str(files[1]))
            for file in files:
                assert not (await call(session, 'open', path=str(file))).get('errors')
                topology = await call(session, 'body_topology', body='mount', faces='cylinders')
                selection = {'uncertainty_mm': .02, 'evidence': 'Reopened native and STEP slot coupons'}
                for role, x in (('upper', 44), ('lower', 10)):
                    ends = [cap['names'][0] for cap in topology['cylinders'] if cap['origin'][0] == pytest.approx(x)]
                    assert len(ends) == 2
                    selection[role + '_slot'] = {'body': 'mount', 'end_faces': ends}
                selections.append(selection)

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            for file, selection in zip(files, selections, strict=True):
                selector = tmp_path / 'selection.json'
                selector.write_text(json.dumps(selection))
                original = file.read_bytes()
                process = await asyncio.create_subprocess_exec(
                    sys.executable, '-m', 'bikecraft.cli', 'brake-front-flat-thru-slots',
                    '--cad', str(file), '--selection', str(selector), env=env,
                    stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
                )
                stdout, stderr = await process.communicate()
                assert process.returncode == 0, stderr.decode()
                result = json.loads(stdout)
                assert file.read_bytes() == original
                assert result.pop('cad_measurement')['sha256'] == hashlib.sha256(original).hexdigest()
                for role, width, state in [('upper_slot', 7.6, 'within'), ('lower_slot', 9.0, 'outside')]:
                    dimensions = result['slots'][role]['dimensions']
                    assert dimensions['minor_dimension']['measurement']['value_mm'] == 5.2
                    assert dimensions['minor_dimension']['status'] == 'within'
                    assert dimensions['overall_width']['measurement']['value_mm'] == width
                    assert dimensions['overall_width']['status'] == state
                assert await call(session, 'brake_front_flat_thru_slots', datums=result['datums']) == result
                datum_file = tmp_path / 'datums.json'
                datum_file.write_text(json.dumps(result['datums']))
                process = await asyncio.create_subprocess_exec(
                    sys.executable, '-m', 'bikecraft.cli', 'brake-front-flat-thru-slots',
                    '--datums', str(datum_file), env=env, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
                )
                stdout, stderr = await process.communicate()
                assert process.returncode == 0, stderr.decode()
                assert json.loads(stdout) == result
