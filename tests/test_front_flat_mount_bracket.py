"""SRAM front bracket dimensions from declared and measured CAD datums."""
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

from bikecraft.brake_evidence import FrontFlatMountBracketDatums, front_flat_mount_bracket
from test_project_tasks import call, command


def declared_datums(a, b):
    return {
        'axle': {'point_mm': [100, 20, 30], 'direction': [0, -2, 0]},
        'upper_face': {'point_mm': [100 + a, 40, 120], 'outward_normal': [2, 0, 0]},
        'lower_face': {'point_mm': [100 + a, 40, 40], 'outward_normal': [1, 0, 0]},
        'lower_bore': {'point_mm': [65, 40, 30 + b], 'direction': [-4, 0, 0]},
        'uncertainty_mm': .1,
        'evidence': 'Declared offset from axle, with different origins along both lines',
    }


@pytest.mark.parametrize(('rotor_pair', 'a', 'b'), [
    ('140/160', 11, 23.5), ('160/180', 16.7, 32), ('180/200', 22.4, 40.5), ('200/220', 28.1, 49),
])
def test_front_bracket_nominals(rotor_pair, a, b):
    report = front_flat_mount_bracket(rotor_pair, FrontFlatMountBracketDatums.model_validate(declared_datums(a, b)))
    assert report['source']['page'] == 83
    assert report['source']['revision'] == 'J'
    assert report['status'] == 'measured'
    for result, expected in [(report['dimension_b'], b), *[(x, a) for x in report['dimension_a'].values()]]:
        assert result['nominal_mm'] == expected
        assert result['measured_mm'] == expected
        assert result['deviation_mm'] == 0
        assert result['interval_mm'] == pytest.approx([expected - .1, expected + .1])
        assert result['published_tolerance_mm'] is None


def test_front_bracket_a_preserves_signed_offsets_on_both_faces():
    datums = declared_datums(16.7, 32)
    datums['upper_face']['point_mm'][0] += .25
    datums['lower_face']['point_mm'][0] = 95
    report = front_flat_mount_bracket('160/180', FrontFlatMountBracketDatums.model_validate(datums))
    assert report['dimension_a']['upper_face']['deviation_mm'] == .25
    assert report['dimension_a']['lower_face']['measured_mm'] == -5
    assert report['dimension_a']['lower_face']['deviation_mm'] == -21.7
    assert report['dimension_b']['deviation_mm'] == 0


@pytest.mark.parametrize(('change', 'reason'), [
    ({'lower_bore': None}, 'lower_bore_missing_or_ambiguous'),
    ({'lower_bore': {'point_mm': [100, 0, 62], 'direction': [1, 0, .1]}}, 'lower_bore_not_normal_to_mount_face'),
    ({'lower_face': {'point_mm': [116.7, 0, 62], 'outward_normal': [-1, 0, 0]}}, 'inconsistent_mount_face_normals'),
    ({'axle': {'point_mm': [100, 0, 30], 'direction': [.1, 1, 0]}}, 'axle_not_parallel_to_mount_face'),
])
def test_front_bracket_reports_unknown_geometry(change, reason):
    report = front_flat_mount_bracket('160/180', FrontFlatMountBracketDatums.model_validate({
        **declared_datums(16.7, 32), **change,
    }))
    assert report['status'] == 'unknown'
    assert report['dimension_b']['reason'] == reason
    assert report['dimension_b']['measured_mm'] is None
    if 'lower_bore' in change:
        assert report['dimension_a']['lower_face']['measured_mm'] == 16.7


async def cli(env, *arguments):
    proc = await asyncio.create_subprocess_exec(
        sys.executable, '-m', 'bikecraft.cli', 'brake-front-flat-mount-bracket', *arguments, env=env,
        stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
    )
    stdout, stderr = await proc.communicate()
    return proc.returncode, stdout, stderr


@pytest.mark.asyncio
async def test_front_bracket_declared_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    datums = declared_datums(16.7, 34)
    source = tmp_path / 'datums.json'
    source.write_text(json.dumps(datums))
    code, stdout, stderr = await cli(env, '--rotor-pair', '160/180', '--datums', str(source))
    assert code == 0, stderr.decode()
    report = json.loads(stdout)
    assert report['dimension_b']['deviation_mm'] == 2
    assert report['dimension_a']['lower_face']['deviation_mm'] == 0
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            assert await call(session, 'brake_front_flat_mount_bracket', rotor_pair='160/180', datums=datums) == report
    code, _, _ = await cli(env, '--rotor-pair', '160', '--datums', str(source))
    assert code == 2


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires SolidCraft')
async def test_front_bracket_from_native_and_step(tmp_path):
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    cad = StdioServerParameters(command=executable, args=['mcp', '--headless', '--allow-path', str(tmp_path)])
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    selection_path = tmp_path / 'selection.json'
    artifacts = []
    async with stdio_client(cad) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            for b in (32, 34):
                await call(session, 'new_design', name=f'Bracket B {b}')
                commands = [
                    command('solid.cylinder', diameter=18, height=8, base=[0, 20, 0],
                            axis=[0, 1, 0], operation='new', body_name='axle'),
                    command('solid.cylinder', diameter=12, height=10, base=[0, 19, 0],
                            axis=[0, 1, 0], operation='cut', targets=['axle']),
                ]
                for role, z in [('lower', b), ('upper', b + 70)]:
                    commands.extend([
                        command('solid.cylinder', diameter=26, height=10, base=[6.7, 40, z],
                                axis=[1, 0, 0], operation='new', body_name=role),
                        command('solid.cylinder', diameter=5, height=12, base=[5.7, 40, z],
                                axis=[1, 0, 0], operation='cut', targets=[role]),
                    ])
                # Same-diameter distractor on the lower boss to require a unique axis selector.
                commands.append(command('solid.cylinder', diameter=5, height=12, base=[5.7, 47, b],
                                        axis=[1, 0, 0], operation='cut', targets=['lower']))
                await call(session, 'batch', commands=commands, verbose=False, rollback=True)
                native = tmp_path / f'bracket-{b}.solidcraft'
                step = tmp_path / f'bracket-{b}.step'
                await call(session, 'save', path=str(native))
                await call(session, 'export', path=str(step))
                for file in (native, step):
                    assert not (await call(session, 'open', path=str(file))).get('errors')
                    selection = {'axle': {'body': 'axle', 'diameter_mm': 12},
                                 'uncertainty_mm': .02, 'evidence': 'Isolated CAD coupon'}
                    axes = []
                    for role in ('lower', 'upper'):
                        topology = await call(session, 'body_topology', body=role, faces='all')
                        face, = [f for f in topology['faces'] if f.get('plane_normal') and f['plane_normal'][0] > .99]
                        selection[f'{role}_face'] = {'body': role, 'face': face['name']}
                        topology = await call(session, 'body_topology', body=role, faces='cylinders')
                        bore, = [c for c in topology['cylinders']
                                 if c['radius'] == pytest.approx(2.5) and c['origin'][1] == pytest.approx(40)]
                        axes.append(bore['origin'][2])
                        if role == 'lower':
                            selection['lower_bore'] = {'body': role, 'diameter_mm': 5, 'face': bore['names'][0]}
                    assert axes[1] - axes[0] == pytest.approx(70, abs=.001)
                    artifacts.append((file, b, selection))

    for file, b, selection in artifacts:
        selection_path.write_text(json.dumps(selection))
        original = file.read_bytes()
        code, stdout, stderr = await cli(env, '--rotor-pair', '160/180', '--cad', str(file),
                                         '--selection', str(selection_path))
        assert code == 0, stderr.decode()
        assert file.read_bytes() == original
        result = json.loads(stdout)
        assert result['cad_measurement']['sha256'] == hashlib.sha256(original).hexdigest()
        assert result['status'] == 'measured'
        assert result['dimension_b']['measured_mm'] == b
        assert result['dimension_b']['deviation_mm'] == b - 32
        assert all(face['measured_mm'] == 16.7 for face in result['dimension_a'].values())

    file, _, selection = artifacts[0]
    del selection['lower_bore']['face']
    selection_path.write_text(json.dumps(selection))
    code, stdout, stderr = await cli(env, '--rotor-pair', '160/180', '--cad', str(file),
                                     '--selection', str(selection_path))
    assert code == 2 and not stdout and b'lower_bore: expected one cylindrical axis, found 2' in stderr

    result.pop('cad_measurement')
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            assert await call(session, 'brake_front_flat_mount_bracket', rotor_pair='160/180',
                              datums=result['datums']) == result
