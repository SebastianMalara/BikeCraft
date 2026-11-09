"""Witness the STEP-only cage and adapter study through CLI, MCP and SolidCraft."""

import asyncio
import base64
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
from zipfile import ZipFile

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.solidcraft import decode_result
from test_project_tasks import call, command


@pytest.mark.asyncio
@pytest.mark.parametrize(('kind', 'outline', 'size', 'volume'), [
    ('cage', [[0, 0], [40, 0], [40, 30], [36, 30], [36, 4], [4, 4], [4, 30], [0, 30]],
     [40, 30, 4], (40 * 30 - 32 * 26) * 4),
    ('adapter', [[0, 0], [32, 0], [32, 8], [8, 8], [8, 20], [0, 20]],
     [32, 20, 6], (32 * 8 + 8 * 12) * 6),
])
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires SolidCraft')
async def test_supplied_accessory_preserves_nominal_dimensions(tmp_path, kind, outline, size, volume):
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    cad = StdioServerParameters(command=executable,
                               args=['mcp', '--headless', '--allow-path', str(tmp_path)])
    original = tmp_path / 'input.step'
    async with stdio_client(cad) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            await call(session, 'new_design', name=f'BikeCraft synthetic {kind} witness')
            await call(session, 'batch', commands=[
                command('sketch.create', name='profile',
                        plane={'origin': [0, 0, 0], 'x_dir': [1, 0, 0], 'y_dir': [0, 1, 0]}),
                command('sketch.line', points=outline, closed=True, infer=False),
                command('sketch.finish'),
                command('solid.extrude', sketch='profile', distance=size[2], direction='symmetric',
                        operation='new', body_name=kind),
            ], verbose=False, rollback=True)
            await call(session, 'export', path=str(original))
    source_bytes = original.read_bytes()
    digest = hashlib.sha256(source_bytes).hexdigest()
    parameters = {
        'metadata': {
            'sha256': digest, 'unit': 'mm', 'license_id': 'CC0-1.0',
            'rights_source_id': 'bikecraft-synthetic-cad-test', 'attribution': 'BikeCraft test',
            'datum': {'origin_mm': [1, 2, 3], 'x_axis': [1, 0, 0],
                      'y_axis': [0, 1, 0], 'z_axis': [0, 0, 1]},
        },
        'expected_size_mm': size, 'size_tolerance_mm': .01,
    }
    target = {'origin_mm': [800, 120, 100], 'x_axis': [0, 1, 0],
              'y_axis': [-1, 0, 0], 'z_axis': [0, 0, 1]}
    fixture = Path('tests/fixtures/core_contract/v1/road.json')
    project_bytes = fixture.read_bytes()
    env = {**os.environ, 'BIKECRAFT_OUTPUT_DIR': str(tmp_path), 'PYTHONPATH': str(Path('src').resolve())}

    if kind == 'adapter':
        parameter_file = tmp_path / 'parameters.json'
        target_file = tmp_path / 'target.json'
        parameter_file.write_text(json.dumps(parameters))
        target_file.write_text(json.dumps(target))
        process = await asyncio.create_subprocess_exec(
            sys.executable, '-m', 'bikecraft.cli', 'mount-accessory', kind, str(fixture), str(original),
            '--parameters', str(parameter_file), '--target', str(target_file), env=env,
            stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
        )
        stdout, stderr = await process.communicate()
        assert process.returncode == 0, stderr.decode()
        report = json.loads(stdout)
    else:
        server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
        async with stdio_client(server) as (read, write):
            async with ClientSession(read, write) as session:
                await session.initialize()
                operation = 'project_task_mount_supplied_accessory'
                arguments = {'document': json.loads(project_bytes), 'kind': kind, 'parameters': parameters,
                             'target': target, 'step_base64': base64.b64encode(source_bytes).decode()}
                for bad_parameters in (
                    {**parameters, 'metadata': {**parameters['metadata'], 'sha256': 'a' * 64}},
                    {**parameters, 'expected_size_mm': [1, 1, 1]},
                ):
                    rejection = await session.call_tool(operation, {**arguments, 'parameters': bad_parameters})
                    assert rejection.isError, rejection
                    assert not list(tmp_path.glob(f'*{kind}-reference-*'))
                report = await call(session, operation, **arguments)

    assert fixture.read_bytes() == project_bytes
    assert original.read_bytes() == Path(report['source_step']).read_bytes() == source_bytes
    assert report['kind'] == kind
    assert report['measurement']['size_mm'] == pytest.approx(size, abs=1e-5)
    assert report['measurement']['volume_mm3'] == pytest.approx(volume, abs=1e-3)
    assert not report['measurement']['asset_verification']['rights_verified']
    assert report['matrix_row_major_3x4'] == pytest.approx([0, -1, 0, 802, 1, 0, 0, 119, 0, 0, 1, 97])
    assert report['evidence'] == {'original_bodies': 9, 'reference_bodies': 1,
                                  'native_reopened': True, 'step_reopened': True}
    assert json.loads(Path(report['report']).read_text()) == report
    for name, artifact in report['artifacts'].items():
        content = (Path(report['directory']) / name).read_bytes()
        assert artifact == {'bytes': len(content), 'sha256': hashlib.sha256(content).hexdigest()}
    with ZipFile(report['native']) as archive:
        assert archive.read(f'blobs/{digest}.step') == source_bytes

    # Reopen published artifacts independently of the mount session. The reference
    # is outside the frame bounds so it can be found even if STEP renames it.
    async with stdio_client(cad) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            for artifact in ('native', 'step'):
                await call(session, 'open', path=report[artifact])
                measured = await call(session, 'measure')
                assert len(measured['bodies']) == 10
                accessory, = [body for body in measured['bodies'] if body['bbox']['min'][0] > 700]
                assert accessory['closed']
                assert accessory['volume_mm3'] == pytest.approx(volume, abs=1e-3)
                assert accessory['bbox']['min'] == pytest.approx([802 - size[1], 119, 97 - size[2] / 2], abs=1e-5)
                assert accessory['bbox']['max'] == pytest.approx([802, 119 + size[0], 97 + size[2] / 2], abs=1e-5)
