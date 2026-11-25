"""Witness the datum placement and the packaged reference build."""

import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys
from zipfile import ZipFile

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.catalog_schema import AssetDatum
from bikecraft.reference_mount import _placement
from bikecraft.solidcraft import decode_result


def in_ground_coordinates(document, datum):
    operation = 'assembly.solve' if 'assembly_version' in document else 'frame.solve'
    solved = native_runtime.run(operation, {'document': document})
    frame = solved.get('geometry', solved)
    angle = math.radians(frame['ground_pitch_deg'])
    c, s = math.cos(angle), math.sin(angle)

    def rotate(vector):
        x, y, z = vector
        return [x*c - z*s, y, x*s + z*c]

    return {key: rotate(value) for key, value in datum.items()}


def test_reference_placement_maps_origin_and_axes_to_project_datum():
    source = AssetDatum(origin_mm=(497.5, 0., 55.5), x_axis=(-1., 0., 0.),
                        y_axis=(0., 0., 1.), z_axis=(0., 1., 0.))
    target = (-403.98, 71., 70.)
    matrix = _placement(source, target)

    def move(point):
        return [sum(a * b for a, b in zip(matrix[i:i+3], point, strict=True)) + matrix[i+3]
                for i in (0, 4, 8)]

    assert move(source.origin_mm) == pytest.approx(target)
    for index, axis in enumerate((source.x_axis, source.y_axis, source.z_axis)):
        point = [a + b for a, b in zip(source.origin_mm, axis, strict=True)]
        assert move(point) == pytest.approx([value + (i == index) for i, value in enumerate(target)])


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires SolidCraft')
async def test_mcp_mounts_openframe_reference_without_editing_project(tmp_path):
    document = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
    before = json.dumps(document)
    environment = {**os.environ, 'BIKECRAFT_OUTPUT_DIR': str(tmp_path), 'PYTHONPATH': str(Path('src').resolve())}
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=environment)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            operation = 'project_task_mount_catalog_reference'
            rejected = await session.call_tool(operation, {'document': document, 'component_id': '../outside'})
            assert rejected.isError
            response = await session.call_tool(operation, {'document': document, 'component_id': 'openframe-dl0009-v02'})
            assert not response.isError, response
            report = decode_result(response)

    assert json.dumps(document) == before
    target = in_ground_coordinates(document, {'origin_mm': [-403.9801975, 71., 70.]})
    assert report['target_point_mm'] == pytest.approx(target['origin_mm'])
    assert report['evidence'] == {
        'original_bodies': 9, 'reference_bodies': 1, 'native_reopened': True, 'step_reopened': True,
    }
    directory = Path(report['directory'])
    assert directory.parent == tmp_path.resolve()
    assert not list(tmp_path.glob('.reference-*'))
    assert json.loads(Path(report['report']).read_text()) == report
    for name, artifact in report['artifacts'].items():
        content = (directory / name).read_bytes()
        assert len(content) == artifact['bytes']
        assert hashlib.sha256(content).hexdigest() == artifact['sha256']
    assert b'openframe-cc' in Path(report['license']).read_bytes()
    digest = report['component']['asset']['sha256']
    with ZipFile(report['native']) as archive:
        assert hashlib.sha256(archive.read(f'blobs/{digest}.step')).hexdigest() == digest


@pytest.mark.asyncio
@pytest.mark.parametrize('fixture', ['tests/fixtures/core_contract/v1/road.json', 'examples/albarda-custom-assembly.json'])
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires SolidCraft')
async def test_mcp_mounts_supplied_yoke_at_declared_rotated_datum(tmp_path, fixture):
    import base64
    from test_project_tasks import original_yoke

    data = await original_yoke(tmp_path / 'input.step')
    digest = hashlib.sha256(data).hexdigest()
    source = {'origin_mm': [10, 5, 2], 'x_axis': [1, 0, 0],
              'y_axis': [0, 1, 0], 'z_axis': [0, 0, 1]}
    target = {'origin_mm': [-30, -15, 25], 'x_axis': [0, 1, 0],
              'y_axis': [-1, 0, 0], 'z_axis': [0, 0, 1]}
    parameters = {'metadata': {'sha256': digest, 'unit': 'mm', 'license_id': 'CC0-1.0',
                                'rights_source_id': 'bikecraft-test', 'attribution': 'BikeCraft test',
                                'datum': source}, 'expected_size_mm': [40, 70, 8],
                  'size_tolerance_mm': .01}
    document = json.loads(Path(fixture).read_text())
    before = json.dumps(document)
    environment = {**os.environ, 'BIKECRAFT_OUTPUT_DIR': str(tmp_path), 'PYTHONPATH': str(Path('src').resolve())}
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=environment)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            args = {'document': document, 'parameters': parameters, 'target': target,
                    'step_base64': base64.b64encode(data).decode()}
            bad = {**args, 'parameters': {**parameters, 'expected_size_mm': [39, 70, 8]}}
            assert (await session.call_tool('project_task_mount_supplied_yoke', bad)).isError
            assert not list(tmp_path.glob('yoke-reference-*'))
            response = await session.call_tool('project_task_mount_supplied_yoke', args)
            assert not response.isError, response
            report = decode_result(response)
    assert json.dumps(document) == before
    assert report['measurement']['status'] == 'passed'
    assert report['measurement']['volume_mm3'] == pytest.approx(10400, abs=.01)
    assert not report['measurement']['asset_verification']['rights_verified']
    assert report['placement']['origin_residual_mm'] < 1e-8
    assert report['matrix_row_major_3x4'] == pytest.approx([0, -1, 0, -25, 1, 0, 0, -25, 0, 0, 1, 23])
    assert report['evidence']['original_bodies'] >= 9
    assert report['evidence']['reference_bodies'] == 1
    assert report['evidence']['native_reopened'] and report['evidence']['step_reopened']
    directory = Path(report['directory'])
    assert not list(tmp_path.glob('.yoke-reference-*'))
    assert json.loads(Path(report['report']).read_text()) == report
    for name, artifact in report['artifacts'].items():
        content = (directory / name).read_bytes()
        assert hashlib.sha256(content).hexdigest() == artifact['sha256']
        assert len(content) == artifact['bytes']
    with ZipFile(report['native']) as archive:
        assert hashlib.sha256(archive.read(f'blobs/{digest}.step')).hexdigest() == digest
    if fixture.endswith('/road.json'):
        parameter_file = tmp_path / 'parameters.json'
        target_file = tmp_path / 'target.json'
        parameter_file.write_text(json.dumps(parameters))
        target_file.write_text(json.dumps(target))
        cli = json.loads(subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'mount-yoke',
            fixture, str(tmp_path / 'input.step'), '--parameters', str(parameter_file),
            '--target', str(target_file)], env=environment))
        for key in ('measurement', 'placement', 'target_datum', 'matrix_row_major_3x4', 'evidence'):
            assert cli[key] == report[key]


def test_clearance_classifier_refuses_unchecked_or_ambiguous_queries():
    from bikecraft.reference_mount import _classify_clearance
    base = {'pairs_checked': 1, 'truncated': False, 'unchecked': [], 'overlaps': [],
            'near': [{'a': 'yoke', 'b': 'disc', 'distance_mm': 2}]}
    assert _classify_clearance(base, 'yoke', 'disc')['status'] == 'separated'
    assert _classify_clearance({**base, 'unchecked': [{'a': 'yoke'}]}, 'yoke', 'disc')['status'] == 'unknown'
    assert _classify_clearance({**base, 'truncated': True}, 'yoke', 'disc')['status'] == 'unknown'
    assert _classify_clearance({**base, 'near': [{**base['near'][0], 'exact': False}]}, 'yoke', 'disc')['status'] == 'unknown'
    assert _classify_clearance({**base, 'near': [{**base['near'][0], 'distance_mm': 0}]}, 'yoke', 'disc')['status'] == 'contact_or_near'
    assert _classify_clearance({**base, 'near': [], 'overlaps': [{'a':'yoke', 'b':'disc', 'volume_mm3': 5}]}, 'yoke', 'disc')['status'] == 'envelope_overlap'


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires SolidCraft')
async def test_supplied_yoke_chainring_envelope_against_analytic_witness(tmp_path):
    import base64
    from test_project_tasks import original_yoke
    from bikecraft import native_runtime

    data = await original_yoke(tmp_path / 'yoke.step')
    identity = {'origin_mm': [0, 0, 0], 'x_axis': [1, 0, 0],
                'y_axis': [0, 1, 0], 'z_axis': [0, 0, 1]}
    parameters = {'metadata': {'sha256': hashlib.sha256(data).hexdigest(), 'unit': 'mm',
        'license_id': 'CC0-1.0', 'rights_source_id': 'bikecraft-test',
        'attribution': 'BikeCraft test', 'datum': identity},
        'expected_size_mm': [40, 70, 8], 'size_tolerance_mm': .01}
    document = json.loads(Path('examples/albarda-custom-assembly.json').read_text())
    document = native_runtime.run('assembly.drivetrain', {'document': document})['document']
    document['drivetrain']['chainrings'][0].update(outer_diameter_mm=180, thickness_mm=2, chainline_mm=50)
    environment = {**os.environ, 'BIKECRAFT_OUTPUT_DIR': str(tmp_path), 'PYTHONPATH': str(Path('src').resolve())}
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=environment)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            args = {'document': document, 'parameters': parameters, 'target': identity,
                    'step_base64': base64.b64encode(data).decode(), 'chainring_id': 'chainring_0_outer'}
            assert (await session.call_tool('project_task_mount_supplied_yoke', {**args, 'chainring_id': 'chainring_1_outer'})).isError
            for chainline, status, value_key, expected in [(50, 'separated', 'distance_mm', 14),
                                                            (30, 'envelope_overlap', 'overlap_volume_mm3', 640),
                                                            (36, 'contact_or_near', 'distance_mm', 0)]:
                document['drivetrain']['chainrings'][0]['chainline_mm'] = chainline
                response = await session.call_tool('project_task_mount_supplied_yoke', args)
                assert not response.isError, response
                report = decode_result(response)
                clearance = report['evidence']['chainring_envelope']
                assert clearance['status'] == status
                assert clearance[value_key] == pytest.approx(expected, abs=.001)
                assert clearance['envelope']['center_mm'] == [0, -chainline, 0]
                with ZipFile(report['native']) as archive:
                    assert hashlib.sha256(archive.read(f'blobs/{parameters["metadata"]["sha256"]}.step')).hexdigest() == parameters['metadata']['sha256']

    # Exercise the same optional selection through the CLI.
    document['drivetrain']['chainrings'][0]['chainline_mm'] = 50
    document_file, params_file, target_file = (tmp_path / name for name in ('assembly.json', 'yoke-params.json', 'datum.json'))
    document_file.write_text(json.dumps(document))
    params_file.write_text(json.dumps(parameters))
    target_file.write_text(json.dumps(identity))
    cli = json.loads(subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'mount-yoke',
        str(document_file), str(tmp_path / 'yoke.step'), '--parameters', str(params_file),
        '--target', str(target_file), '--chainring-id', 'chainring_0_outer'], env=environment))
    assert cli['evidence']['chainring_envelope']['status'] == 'separated'
    assert cli['evidence']['chainring_envelope']['distance_mm'] == pytest.approx(14, abs=.001)
    mesh = tmp_path / 'published.obj'
    subprocess.run(['solidcraft-cli', 'run', '--in', cli['native'], '--out', str(mesh), '--quiet'],
                   check=True, timeout=60)
    objects = [line for line in mesh.read_text().splitlines() if line.startswith('o ')]
    assert any('yoke' in line.lower() for line in objects)
    assert all('BikeCraft_envelope_' not in line for line in objects)


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires SolidCraft')
async def test_supplied_yoke_checks_mounted_tire_and_crank_solids(tmp_path):
    import base64
    import math
    from test_project_tasks import original_yoke
    from bikecraft import native_runtime

    asset = tmp_path / 'yoke.step'
    data = await original_yoke(asset)
    identity = {'origin_mm': [0, 0, 0], 'x_axis': [1, 0, 0],
                'y_axis': [0, 1, 0], 'z_axis': [0, 0, 1]}
    parameters = {'metadata': {'sha256': hashlib.sha256(data).hexdigest(), 'unit': 'mm',
        'license_id': 'CC0-1.0', 'rights_source_id': 'bikecraft-test',
        'attribution': 'BikeCraft test', 'datum': identity},
        'expected_size_mm': [40, 70, 8], 'size_tolerance_mm': .01}
    document = json.loads(Path('examples/albarda-custom-assembly.json').read_text())
    document = native_runtime.run('assembly.drivetrain', {'document': document, 'changes': {
        'crank_phase_deg': 0, 'q_factor_mm': 150, 'crank_arm_thickness_mm': 15,
        'crank_arm_width_mm': 25}})['document']
    wheel = document['wheels']['rear']
    outer_radius = wheel['tire_bsd_mm'] / 2 + wheel['tire_height_mm']
    geometry = native_runtime.preview(document, 'side')['effective_geometry']
    drop = geometry['bb_drop']
    axle_x = -math.sqrt(geometry['chainstay'] ** 2 - drop ** 2)
    # The yoke web starts at local X=0 and includes Y=Z=0.
    # At the mid-plane the tire reaches axle_x + outer_radius at Z=drop.
    target = {**identity, 'origin_mm': [axle_x + outer_radius + 14, 0, drop]}
    ground_target = in_ground_coordinates(document, target)
    ground_axle = in_ground_coordinates(document, {'origin_mm': [axle_x, 0, drop]})['origin_mm']
    env = {**os.environ, 'BIKECRAFT_OUTPUT_DIR': str(tmp_path), 'PYTHONPATH': str(Path('src').resolve())}
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            args = {'document': document, 'parameters': parameters, 'target': ground_target,
                    'step_base64': base64.b64encode(data).decode(), 'check_rear_tire': True, 'check_crank_arms': True}
            result = await session.call_tool('project_task_mount_supplied_yoke', args)
            assert not result.isError, result
            evidence = decode_result(result)['evidence']
            separated = evidence['rear_tire_clearance']
            assert separated['status'] == 'separated', separated
            assert separated['distance_mm'] == pytest.approx(14, abs=.02)
            assert separated['envelope_body'] == 'wheel_rear_tire'
            assert separated['tire']['center_mm'] == pytest.approx(ground_axle)
            cranks = evidence['crank_arm_clearance']
            assert cranks['phase_deg'] == 0
            x, _, z = target['origin_mm']
            axial_gap = 75 - 15 - 35
            vertical_gap = z - 4 - 12.5
            for side, fore_aft_gap in [('left', 0), ('right', max(0, -x - 40))]:
                row = cranks['sides'][side]
                assert row['status'] == 'separated', row
                assert row['envelope_body'] == 'drivetrain_crank_' + side
                assert row['distance_mm'] == pytest.approx(math.hypot(fore_aft_gap, axial_gap, vertical_gap), abs=.02)

            # Move the yoke web into the left crank box, retaining the saved crank phase.
            colliding_target = {**identity, 'origin_mm': [-50, 67.5, 0]}
            result = await session.call_tool('project_task_mount_supplied_yoke', {
                **args, 'target': in_ground_coordinates(document, colliding_target), 'check_rear_tire': False})
            assert not result.isError, result
            arms = decode_result(result)['evidence']['crank_arm_clearance']['sides']
            assert arms['left']['status'] == 'envelope_overlap', arms
            assert arms['left']['overlap_volume_mm3'] == pytest.approx(10 * 15 * 8, abs=.01)
            assert arms['right']['status'] == 'separated'

    # Shift the web to encompass the interior tire point at radius R−1.
    target['origin_mm'][0] -= 16
    document_file, params_file, target_file = (tmp_path / name for name in ('assembly.json', 'params.json', 'datum.json'))
    for file, content in ((document_file, document), (params_file, parameters),
                          (target_file, in_ground_coordinates(document, target))):
        file.write_text(json.dumps(content))
    cli = json.loads(subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'mount-yoke',
        str(document_file), str(asset), '--parameters', str(params_file),
        '--target', str(target_file), '--check-rear-tire', '--check-crank-arms'], env=env, timeout=150))
    overlapping = cli['evidence']['rear_tire_clearance']
    assert overlapping['status'] == 'envelope_overlap', overlapping
    assert overlapping['overlap_volume_mm3'] > 0
    assert overlapping['tire'] == separated['tire']
    assert cli['evidence']['crank_arm_clearance']['phase_deg'] == 0
    assert cli['evidence']['native_reopened'] and cli['evidence']['step_reopened']


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires SolidCraft')
async def test_supplied_yoke_crank_sweep_detects_overlap_missed_at_saved_phase(tmp_path):
    import base64
    import math
    from test_project_tasks import original_yoke
    from bikecraft import native_runtime

    asset = tmp_path / 'yoke.step'
    data = await original_yoke(asset)
    identity = {'origin_mm': [0, 0, 0], 'x_axis': [1, 0, 0],
                'y_axis': [0, 1, 0], 'z_axis': [0, 0, 1]}
    parameters = {'metadata': {'sha256': hashlib.sha256(data).hexdigest(), 'unit': 'mm',
        'license_id': 'CC0-1.0', 'rights_source_id': 'bikecraft-test',
        'attribution': 'BikeCraft test', 'datum': identity},
        'expected_size_mm': [40, 70, 8], 'size_tolerance_mm': .01}
    target = {**identity, 'origin_mm': [-50, 67.5, 40]}
    document = json.loads(Path('examples/albarda-custom-assembly.json').read_text())
    document = native_runtime.run('assembly.drivetrain', {'document': document, 'changes': {
        'crank_phase_deg': 0, 'crank_length_mm': 170, 'q_factor_mm': 150,
        'crank_arm_thickness_mm': 15, 'crank_arm_width_mm': 25}})['document']
    target = in_ground_coordinates(document, target)

    env = {**os.environ, 'BIKECRAFT_OUTPUT_DIR': str(tmp_path), 'PYTHONPATH': str(Path('src').resolve())}
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            response = await session.call_tool('project_task_mount_supplied_yoke', {
                'document': document, 'parameters': parameters, 'target': target,
                'step_base64': base64.b64encode(data).decode(),
                'check_crank_arms': True, 'check_crank_sweep': True})
            assert not response.isError, response
            report = decode_result(response)
    evidence = report['evidence']
    saved_left = evidence['crank_arm_clearance']['sides']['left']
    assert saved_left['status'] == 'separated', saved_left
    assert saved_left['distance_mm'] == pytest.approx(40 - 4 - 12.5, abs=.02)
    assert evidence['crank_sweep_clearance']['rotation_deg'] == 360
    sweeps = evidence['crank_sweep_clearance']['sides']
    # The yoke web is X [-50,-40], Z [36,44], inside the swept radius.
    # Only the web crosses the left sweep's Y [60,75] band.
    assert sweeps['left']['status'] == 'envelope_overlap', sweeps
    assert sweeps['left']['overlap_volume_mm3'] == pytest.approx(10 * 15 * 8, abs=.01)
    assert sweeps['left']['envelope']['center_mm'] == [0, 67.5, 0]
    assert sweeps['left']['envelope']['radius_mm'] == pytest.approx(math.hypot(170, 12.5))
    assert sweeps['right']['status'] == 'separated', sweeps
    assert sweeps['right']['distance_mm'] == pytest.approx(67.5 - 35 + 60, abs=.02)

    changed = native_runtime.run('assembly.drivetrain', {'document': document, 'changes': {
        'crank_phase_deg': 90}})['document']
    document_file, params_file, target_file = (tmp_path / name for name in ('assembly.json', 'params.json', 'datum.json'))
    for file, content in ((document_file, changed), (params_file, parameters), (target_file, target)):
        file.write_text(json.dumps(content))
    cli = json.loads(subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'mount-yoke',
        str(document_file), str(asset), '--parameters', str(params_file), '--target', str(target_file),
        '--check-crank-sweep'], env=env, timeout=150))
    assert 'crank_arm_clearance' not in cli['evidence']
    for side, row in cli['evidence']['crank_sweep_clearance']['sides'].items():
        assert {k: v for k, v in row.items() if k != 'envelope_body'} == {
            k: v for k, v in sweeps[side].items() if k != 'envelope_body'}
    for output in (report, cli):
        assert output['evidence']['native_reopened'] and output['evidence']['step_reopened']
        assert 'BikeCraft_envelope_' not in Path(output['step']).read_text()
        with ZipFile(output['native']) as package:
            assert all(b'BikeCraft_envelope_' not in package.read(entry) for entry in package.namelist())


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires SolidCraft')
async def test_tire_ring_and_crank_clearance_in_same_cad_study(tmp_path):
    import base64
    import math
    from test_project_tasks import original_yoke
    from bikecraft import native_runtime

    asset = tmp_path / 'yoke.step'
    data = await original_yoke(asset)
    datum = {'origin_mm': [0, 0, 0], 'x_axis': [1, 0, 0], 'y_axis': [0, 1, 0], 'z_axis': [0, 0, 1]}
    parameters = {'metadata': {'sha256': hashlib.sha256(data).hexdigest(), 'unit': 'mm',
        'license_id': 'CC0-1.0', 'rights_source_id': 'bikecraft-test',
        'attribution': 'BikeCraft test', 'datum': datum},
        'expected_size_mm': [40, 70, 8], 'size_tolerance_mm': .01}
    fixture = Path('tests/fixtures/rear_clearance_assumed_29.json')
    document = json.loads(fixture.read_text())
    wheel = document['wheels']['rear']
    geometry = document['frame']['geometry']
    axle_z = geometry['bb_drop']
    axle_x = -math.sqrt(geometry['chainstay']**2 - axle_z**2)
    outer_radius = wheel['tire_bsd_mm']/2 + wheel['tire_height_mm']
    # The web starts at local X=0 and contains local Y=Z=0. The tire's
    # forward support point lies at the same Y and Z, 14 mm behind it.
    target_x = axle_x + outer_radius + 14
    target = in_ground_coordinates(document, {**datum, 'origin_mm': [target_x, 0, axle_z]})
    ground_axle = in_ground_coordinates(document, {'origin_mm': [axle_x, 0, axle_z]})['origin_mm']
    # The near ring and yoke side planes also share an XZ point on the
    # outer wing at local X=39, Z=0, inside the declared disc radius.
    assert math.hypot(target_x + 39, axle_z) < 90
    env = {**os.environ, 'BIKECRAFT_OUTPUT_DIR': str(tmp_path), 'PYTHONPATH': str(Path('src').resolve())}
    server = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            response = await session.call_tool('project_task_mount_supplied_yoke', {
                'document': document, 'parameters': parameters, 'target': target,
                'step_base64': base64.b64encode(data).decode(), 'chainring_id': 'chainring_0_outer',
                'check_rear_tire': True, 'check_chainstay_crank_sweep': True})
            assert not response.isError, response
            mcp = decode_result(response)

    params_file, target_file = (tmp_path / name for name in ('params.json', 'datum.json'))
    params_file.write_text(json.dumps(parameters))
    target_file.write_text(json.dumps(target))
    cli = json.loads(subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'mount-yoke',
        str(fixture), str(asset), '--parameters', str(params_file), '--target', str(target_file),
        '--chainring-id', 'chainring_0_outer', '--check-rear-tire', '--check-chainstay-crank-sweep'], env=env, timeout=150))

    # The Y support planes bound these pairs. Their closest planes have a
    # common XZ point, so the plane gap is the exact solid-to-solid distance.
    solved = native_runtime.run('assembly.solve', {'document': document})
    left = solved['geometry']['rear_triangle']['stays']['chain_left']
    start, end = left['start_mm'], left['end_mm']
    assert len(left['segments']) == 1 and left['segments'][0]['kind'] == 'line'
    axis = [(b-a)/math.dist(start, end) for a, b in zip(start, end)]
    radius = left['diameter_mm']/2
    side_normal = [(axis[i]*axis[1] - (i == 1))/math.sqrt(1-axis[1]**2) for i in range(3)]
    closest = [a + radius*n for a, n in zip(start, side_normal)]
    assert axis[1] > 0 and math.hypot(closest[0], closest[2]) < 170
    expected_cross_gap = closest[1] + 60  # right crank cylinder's inboard plane is Y = −60

    def readings(report):
        evidence = report['evidence']
        assert evidence['native_reopened'] and evidence['step_reopened']
        assert 'BikeCraft_envelope_' not in Path(report['step']).read_text()
        with ZipFile(report['native']) as package:
            assert all(b'BikeCraft_envelope_' not in package.read(entry) for entry in package.namelist())
        tire = evidence['rear_tire_clearance']
        assert tire['status'] == 'separated'
        assert tire['envelope_body'] == 'wheel_rear_tire'
        assert tire['distance_mm'] == pytest.approx(14, abs=.002)
        assert tire['tire']['center_mm'] == pytest.approx(ground_axle)
        assert report['target_datum']['origin_mm'] == pytest.approx(target['origin_mm'])
        ring = evidence['chainring_envelope']
        assert ring['status'] == 'separated'
        assert ring['distance_mm'] == pytest.approx(47.5 - 1.5 - 35, abs=.002)
        sweep = evidence['chainstay_crank_sweep_clearance']
        assert sweep['rotation_deg'] == 360
        sides = sweep['sides']
        assert set(sides) == {'left', 'right'}
        assert all(set(rows) == {'rear_chain_left', 'rear_chain_drive'} for rows in sides.values())
        for rows in sides.values():
            assert all(row['status'] == 'separated' for row in rows.values()), rows
        assert sides['right']['rear_chain_left']['distance_mm'] == pytest.approx(expected_cross_gap, abs=.002)
        assert sides['left']['rear_chain_drive']['distance_mm'] == pytest.approx(expected_cross_gap, abs=.002)
        return [tire['distance_mm'], ring['distance_mm'],
                *[row['distance_mm'] for rows in sides.values() for row in rows.values()]]

    assert readings(cli) == readings(mcp)
