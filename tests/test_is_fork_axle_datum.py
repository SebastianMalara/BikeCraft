"""Axle-relative IS drawing evidence on explicit CAD bores."""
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
from pydantic import ValidationError
import pytest

from bikecraft import native_runtime
from bikecraft.assembly import AssemblyDocument
from bikecraft.brake_evidence import ISForkAxleDatums, is_fork_axle_datum
from bikecraft.solidcraft import compile_assembly
from test_project_tasks import call, command


CONFIGURATION = 'sram_is_fork_mount'


def _declarations(axle, upper, lower):
    return dict(axle=axle, upper_hole=upper, lower_hole=lower, upper_uncertainty_mm=.01,
                lower_uncertainty_mm=.01, evidence='Measured test fixture axes')


def test_datum_intervals_and_input_guard():
    axle = {'point_mm': [11, 12, 13], 'direction': [0, 2, 0]}
    upper = {'point_mm': [11, 29, 100.3], 'direction': [0, -1, 0]}
    lower = {'point_mm': [60.7, -3, 13], 'direction': [0, 1, 0]}
    inputs = _declarations(axle, upper, lower)
    assert is_fork_axle_datum(CONFIGURATION)['status'] == 'unknown'
    assert is_fork_axle_datum('rear_is', ISForkAxleDatums.model_validate(inputs))['status'] == 'unknown'
    report = is_fork_axle_datum(CONFIGURATION, ISForkAxleDatums.model_validate(inputs))
    assert report['status'] == 'within'
    assert report['dimensions']['upper']['interval_mm'] == [87.29, 87.31]
    boundary = {**inputs, 'upper_uncertainty_mm': .11}
    assert is_fork_axle_datum(CONFIGURATION, ISForkAxleDatums.model_validate(boundary))['status'] == 'unknown'
    tilted = {**inputs, 'upper_hole': {**upper, 'direction': [.001, 1, 0]}}
    report = is_fork_axle_datum(CONFIGURATION, ISForkAxleDatums.model_validate(tilted))
    assert report['status'] == 'unknown'
    assert not report['dimensions']['upper']['parallel_for_projection']
    for direction in ([0, 0, 0], [0, math.inf, 0], [0, True, 0]):
        invalid = {**inputs, 'axle': {**axle, 'direction': direction}}
        with pytest.raises(ValidationError):
            ISForkAxleDatums.model_validate(invalid)


def test_generic_is_cad_is_an_unverified_solid_envelope_on_the_fork_leg():
    frame = native_runtime.run('project.new', {'preset': 'road'})['document']
    document = native_runtime.run('assembly.front_end', {'document': frame})['document']
    document = native_runtime.run('assembly.brakes', {'document': document, 'changes': {
        'front': {'mount_family': 'is_mount'},
    }})['document']
    plan = compile_assembly(AssemblyDocument.model_validate(document))
    brake = plan['assembly']['brakes']['sides']['front']
    first, second = brake['bolt_centers_mm']
    assert math.dist(first, second) == pytest.approx(51)
    blade, = [p for p in plan['assembly']['front_end']['primitives']
              if p['id'] == 'fork_blade_left']
    dx, dz = [blade['start_mm'][i] - blade['end_mm'][i] for i in (0, 2)]
    length = math.hypot(dx, dz)
    axis = [dx / length, 0, dz / length]
    assert [(b-a)/51 for a,b in zip(first,second)] == pytest.approx(axis)
    for bolt in (first,second):
        # The generic mount follows the actual fork leg in side projection;
        # it does not claim the independent OEM axle-radius dimensions.
        x,z = [bolt[i] - blade['end_mm'][i] for i in (0,2)]
        assert x*axis[2] - z*axis[0] == pytest.approx(0, abs=1e-9)
    primitive, = [p for p in plan['assembly']['brakes']['primitives'] if p['id'] == 'front_mount']
    assert primitive['kind'] == 'oriented_box'
    assert primitive['dimensions_mm'] == [8, 6, 63]
    assert primitive['z_axis'] == pytest.approx(axis)
    assert brake['fit'] == 'not_evaluated'


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires SolidCraft')
async def test_is_axle_from_reopened_cad_and_cli_mcp(tmp_path):
    # Geometry witnesses only. Place two nominal cylindrical lugs with opposed
    # faces and an axle bore. Choose one clocking of the three published lengths.
    upper_x = (87.3**2 + 49.7**2 - 51**2) / (2 * 49.7)
    upper_z = math.sqrt(87.3**2 - upper_x**2)
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    cad = StdioServerParameters(command=executable,
                               args=['mcp', '--headless', '--allow-path', str(tmp_path)])
    arguments = []
    artifacts = []
    async with stdio_client(cad) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            for name, shift in (('nominal', 0), ('displaced', 1)):
                await call(session, 'new_design', name=name)
                commands = []
                for body, x, z, diameter in (
                    ('axle', 0, 0, 10),
                    ('upper', upper_x + shift, upper_z, 6.2),
                    ('lower', 49.7 + shift, 0, 6.2),
                ):
                    commands.extend([
                        command('solid.cylinder', diameter=diameter + 6, height=4, base=[x, 10, z],
                                axis=[0, 1, 0], operation='new', body_name=body),
                        command('solid.cylinder', diameter=diameter, height=6, base=[x, 9, z],
                                axis=[0, 1, 0], operation='cut', targets=[body]),
                    ])
                await call(session, 'batch', commands=commands, verbose=False, rollback=True)
                native = tmp_path / f'{name}.solidcraft'
                step = tmp_path / f'{name}.step'
                await call(session, 'save', path=str(native))
                await call(session, 'export', path=str(step))
                reopened_datums = []
                for file in (native, step):
                    assert not (await call(session, 'open', path=str(file))).get('errors')
                    datums = []
                    for body, radius in (('axle', 5), ('upper', 3.1), ('lower', 3.1)):
                        topology = await call(session, 'body_topology', body=body, faces='cylinders')
                        bore, = [row for row in topology['cylinders'] if math.isclose(row['radius'], radius)]
                        assert abs(bore['extent'][1] - bore['extent'][0]) == pytest.approx(4)
                        faces = await call(session, 'body_topology', body=body, faces='all')
                        planes = [face for face in faces['faces'] if face.get('plane_normal')]
                        assert len(planes) == 2
                        assert all(face['exact'] and abs(face['plane_normal'][1]) == pytest.approx(1)
                                   for face in planes)
                        assert sorted(face['point'][1] for face in planes) == pytest.approx([10, 14])
                        datums.append({'point_mm': bore['origin'], 'direction': bore['axis']})
                    reopened_datums.append(datums)
                for native_axis, step_axis in zip(*reopened_datums):
                    assert native_axis['point_mm'][::2] == pytest.approx(step_axis['point_mm'][::2])
                upper, lower = [axis['point_mm'] for axis in datums[1:]]
                assert math.hypot(upper[0] - lower[0], upper[2] - lower[2]) == pytest.approx(51)
                arguments.append(_declarations(*datums))
                artifacts.append((native, step))

            await call(session, 'new_design', name='Two competing axle candidates')
            await call(session, 'batch', commands=[
                command('solid.cylinder', diameter=40, height=4, base=[0, 10, 0],
                        axis=[0, 1, 0], operation='new', body_name='ambiguous'),
                *[command('solid.cylinder', diameter=6.2, height=6, base=[x, 9, 0],
                          axis=[0, 1, 0], operation='cut', targets=['ambiguous']) for x in (-8, 8)],
            ], verbose=False, rollback=True)
            ambiguous_file = tmp_path / 'ambiguous.step'
            await call(session, 'export', path=str(ambiguous_file))

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            for datums, expected in zip(arguments, ('within', 'outside')):
                path = tmp_path / f'{expected}.json'
                path.write_text(json.dumps(datums))
                process = await asyncio.create_subprocess_exec(
                    sys.executable, '-m', 'bikecraft.cli', 'brake-is-fork-axle-check',
                    '--configuration', CONFIGURATION, '--datums', str(path), env=env,
                    stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
                )
                stdout, stderr = await process.communicate()
                assert process.returncode == 0, stderr.decode()
                result = await call(session, 'brake_is_fork_axle_check', configuration=CONFIGURATION, datums=datums)
                assert result == json.loads(stdout)
                assert result['status'] == expected
                assert result['dimensions']['lower']['offset_mm'] == pytest.approx(
                    49.7 if expected == 'within' else 50.7)

    selection = {
        'axle': {'body': 'axle', 'diameter_mm': 10},
        'upper_hole': {'body': 'upper', 'diameter_mm': 6.2},
        'lower_hole': {'body': 'lower', 'diameter_mm': 6.2},
        'upper_uncertainty_mm': .01, 'lower_uncertainty_mm': .01,
        'evidence': 'SolidCraft isolated CAD',
    }

    async def cad_cli(file, request):
        path = tmp_path / 'selection.json'
        path.write_text(json.dumps(request))
        original = file.read_bytes()
        process = await asyncio.create_subprocess_exec(
            sys.executable, '-m', 'bikecraft.cli', 'brake-is-fork-cad-check', str(file),
            '--configuration', CONFIGURATION, '--selection', str(path), env=env,
            stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
        )
        stdout, stderr = await process.communicate()
        assert file.read_bytes() == original
        return process.returncode, stdout, stderr, hashlib.sha256(original).hexdigest()

    for files, expected in zip(artifacts, ('within', 'outside')):
        for file in files:
            code, stdout, stderr, digest = await cad_cli(file, selection)
            assert code == 0, stderr.decode()
            result = json.loads(stdout)
            assert result['status'] == expected
            assert result['cad_measurement']['sha256'] == digest
            assert result['cad_measurement']['axes']['lower_hole']['diameter_mm'] == pytest.approx(6.2)
            assert result['dimensions']['lower']['offset_mm'] == pytest.approx(
                49.7 if expected == 'within' else 50.7)

    for file, axle, error in (
        (ambiguous_file, {'body': 'ambiguous', 'diameter_mm': 6.2}, b'found 2'),
        (artifacts[0][0], {'body': 'axle', 'diameter_mm': 16}, b'verified bore void'),
    ):
        code, stdout, stderr, _ = await cad_cli(file, {**selection, 'axle': axle})
        assert code == 2
        assert not stdout and error in stderr
        assert b'Traceback' not in stderr
