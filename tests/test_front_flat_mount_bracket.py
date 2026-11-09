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


@pytest.mark.parametrize(('change', 'expected_upper'), [
    ({}, None),
    ({'upper_bore': None}, 'bore_missing_or_ambiguous'),
    ({'upper_bore': {'point_mm': [81, 40, 62], 'direction': [-1, 0, 0]}}, 'upper_and_lower_bore_share_axis'),
    ({'upper_bore': {'point_mm': [81, 43, 132], 'direction': [1, .1, 0]}}, 'bore_not_parallel_to_dropout_face'),
    ({'dropout_face': {'point_mm': [11, 41.7, 21], 'outward_normal': [.1, 1, 0]}}, 'axle_not_normal_to_dropout_face'),
])
def test_front_bracket_lateral_uses_signed_dropout_datum(change, expected_upper):
    payload = declared_datums(16.7, 32)
    original = front_flat_mount_bracket('160/180', FrontFlatMountBracketDatums.model_validate(payload))
    assert 'lateral' not in original and 'lateral' not in original['datums']
    payload['lateral'] = {
        'dropout_face': {'point_mm': [11, 41.7, 21], 'outward_normal': [0, 3, 0]},
        'upper_bore': {'point_mm': [81, 43, 132], 'direction': [2, 0, 0]},
        'uncertainty_mm': .03,
        **change,
    }
    report = front_flat_mount_bracket('160/180', FrontFlatMountBracketDatums.model_validate(payload))
    for key in ('dimension_a', 'dimension_b', 'status'):
        assert report[key] == original[key]
    bores = report['lateral']['bores']
    assert bores['upper_bore']['reason'] == expected_upper
    assert bores['upper_bore']['published_tolerance_mm'] is None
    if expected_upper is None:
        assert report['lateral']['status'] == 'measured'
        assert bores['upper_bore']['measured_mm'] == -1.3
        assert bores['upper_bore']['deviation_mm'] == -3
        assert bores['lower_bore']['interval_mm'] == [1.67, 1.73]
    else:
        assert report['lateral']['status'] == 'unknown'
        assert bores['upper_bore']['measured_mm'] is None


def depth(value, uncertainty, evidence='Complete thread depth measured axially with a depth gauge'):
    return {'depth_mm': value, 'uncertainty_mm': uncertainty, 'evidence': evidence}


@pytest.mark.parametrize(('upper', 'lower', 'states'), [
    (depth(10, 0), depth(10.1, .1), ('within', 'within', 'within')),
    (depth(9.9, .1), depth(12, .1), ('unknown', 'within', 'unknown')),
    (depth(9.8, .1), None, ('outside', 'unknown', 'outside')),
    (None, depth(0, 0), ('unknown', 'outside', 'outside')),
    (depth(12, None), depth(12, .1, None), ('unknown', 'unknown', 'unknown')),
    (None, None, ('unknown', 'unknown', 'unknown')),
])
def test_front_bracket_complete_thread_depth_minimum(upper, lower, states):
    datums = declared_datums(16.7, 32)
    baseline = front_flat_mount_bracket('160/180', FrontFlatMountBracketDatums.model_validate(datums))
    assert 'complete_thread_depth' not in baseline['datums'] and 'complete_thread_depth' not in baseline
    datums['complete_thread_depth'] = {'upper_bore': upper, 'lower_bore': lower}
    report = front_flat_mount_bracket('160/180', FrontFlatMountBracketDatums.model_validate(datums))
    for key in ('dimension_a', 'dimension_b', 'status'):
        assert report[key] == baseline[key]
    section = report['complete_thread_depth']
    assert section['published_minimum_mm'] == 10
    assert section['published_thread_designation'] == 'M5×0.8–6H'
    assert (section['bores']['upper_bore']['status'], section['bores']['lower_bore']['status'], section['status']) == states


@pytest.mark.parametrize('measurement', [depth(-1, 0), depth(0, 1), depth(None, 1), depth(12, .1, ' ')])
def test_front_bracket_rejects_invalid_complete_thread_depth(measurement):
    datums = declared_datums(16.7, 32)
    datums['complete_thread_depth'] = {'upper_bore': measurement}
    with pytest.raises(ValueError):
        front_flat_mount_bracket('160/180', FrontFlatMountBracketDatums.model_validate(datums))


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
    datums['complete_thread_depth'] = {'upper_bore': depth(10.2, .2), 'lower_bore': depth(9.5, .2)}
    source = tmp_path / 'datums.json'
    source.write_text(json.dumps(datums))
    code, stdout, stderr = await cli(env, '--rotor-pair', '160/180', '--datums', str(source))
    assert code == 0, stderr.decode()
    report = json.loads(stdout)
    assert report['dimension_b']['deviation_mm'] == 2
    assert report['dimension_a']['lower_face']['deviation_mm'] == 0
    threads = report['complete_thread_depth']
    assert threads['status'] == 'outside'
    assert threads['bores']['upper_bore']['measurement']['interval_mm'] == [10.0, 10.4]
    assert threads['bores']['upper_bore']['status'] == 'within'
    assert threads['bores']['lower_bore']['measurement']['interval_mm'] == [9.3, 9.7]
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
            for b, upper_y in ((32, 40), (34, 40), (32, 41)):
                await call(session, 'new_design', name=f'Bracket B {b}, upper Y {upper_y}')
                commands = [
                    command('solid.cylinder', diameter=18, height=8, base=[0, 33.7, 0],
                            axis=[0, 1, 0], operation='new', body_name='axle'),
                    command('solid.cylinder', diameter=12, height=10, base=[0, 32.7, 0],
                            axis=[0, 1, 0], operation='cut', targets=['axle']),
                ]
                for role, y, z in [('lower', 40, b), ('upper', upper_y, b + 70)]:
                    commands.extend([
                        command('solid.cylinder', diameter=26, height=10, base=[6.7, y, z],
                                axis=[1, 0, 0], operation='new', body_name=role),
                        command('solid.cylinder', diameter=5, height=12, base=[5.7, y, z],
                                axis=[1, 0, 0], operation='cut', targets=[role]),
                    ])
                # Same-diameter distractor on the lower boss to require a unique axis selector.
                commands.append(command('solid.cylinder', diameter=5, height=12, base=[5.7, 47, b],
                                        axis=[1, 0, 0], operation='cut', targets=['lower']))
                await call(session, 'batch', commands=commands, verbose=False, rollback=True)
                native = tmp_path / f'bracket-{b}-{upper_y}.solidcraft'
                step = tmp_path / f'bracket-{b}-{upper_y}.step'
                await call(session, 'save', path=str(native))
                await call(session, 'export', path=str(step))
                for file in (native, step):
                    assert not (await call(session, 'open', path=str(file))).get('errors')
                    selection = {'axle': {'body': 'axle', 'diameter_mm': 12},
                                 'uncertainty_mm': .02, 'evidence': 'Isolated CAD coupon'}
                    topology = await call(session, 'body_topology', body='axle', faces='all')
                    dropout, = [f for f in topology['faces'] if f.get('plane_normal') and f['plane_normal'][1] > .99]
                    selection['lateral'] = {'dropout_face': {'body': 'axle', 'face': dropout['name']},
                                            'uncertainty_mm': .03}
                    axes = []
                    for role, y in [('lower', 40), ('upper', upper_y)]:
                        topology = await call(session, 'body_topology', body=role, faces='all')
                        face, = [f for f in topology['faces'] if f.get('plane_normal') and f['plane_normal'][0] > .99]
                        selection[f'{role}_face'] = {'body': role, 'face': face['name']}
                        topology = await call(session, 'body_topology', body=role, faces='cylinders')
                        bore, = [c for c in topology['cylinders']
                                 if c['radius'] == pytest.approx(2.5) and c['origin'][1] == pytest.approx(y)]
                        axes.append(bore['origin'][2])
                        target = selection if role == 'lower' else selection['lateral']
                        target[f'{role}_bore'] = {'body': role, 'diameter_mm': 5, 'face': bore['names'][0]}
                    assert axes[1] - axes[0] == pytest.approx(70, abs=.001)
                    artifacts.append((file, b, upper_y, selection))

    for file, b, upper_y, selection in artifacts:
        selection_path.write_text(json.dumps(selection))
        original = file.read_bytes()
        code, stdout, stderr = await cli(env, '--rotor-pair', '160/180', '--cad', str(file),
                                         '--selection', str(selection_path))
        assert code == 0, stderr.decode()
        assert file.read_bytes() == original
        result = json.loads(stdout)
        assert result['cad_measurement']['sha256'] == hashlib.sha256(original).hexdigest()
        assert 'complete_thread_depth' not in result and 'complete_thread_depth' not in result['datums']
        assert result['status'] == 'measured'
        assert result['dimension_b']['measured_mm'] == b
        assert result['dimension_b']['deviation_mm'] == b - 32
        assert all(face['measured_mm'] == 16.7 for face in result['dimension_a'].values())

        assert result['lateral']['status'] == 'measured'
        bores = result['lateral']['bores']
        assert bores['lower_bore']['measured_mm'] == 1.7
        assert bores['upper_bore']['measured_mm'] == (1.7 if upper_y == 40 else .7)
        assert bores['upper_bore']['deviation_mm'] == 40 - upper_y

    file, _, _, selection = artifacts[0]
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
