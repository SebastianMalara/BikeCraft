"""Reproducible CAD experiment: a supplied cage against two declared cylinders.

This is not the capsule used by project.boss_access and is not a physical access
claim. The source is an original synthetic U-section exported to STEP here.
"""
import hashlib
import base64
import json
import math
import os
from pathlib import Path
import shutil
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.reference_mount import _check_clearance, mount_supplied_accessory
from bikecraft import native_runtime
from bikecraft.solidcraft import decode_result
from test_project_tasks import call, command


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='requires SolidCraft')
async def test_supplied_cage_against_declared_cylindrical_corridors(tmp_path, monkeypatch):
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    server = StdioServerParameters(command=executable, args=['mcp','--headless','--allow-path',str(tmp_path)])
    source = tmp_path/'cage.step'
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            await call(session, 'new_design', name='Synthetic U cage')
            await call(session, 'batch', commands=[
                command('sketch.create', name='profile', plane={'origin':[0,0,0], 'x_dir':[1,0,0], 'y_dir':[0,1,0]}),
                command('sketch.line', points=[[0,0],[40,0],[40,30],[36,30],[36,4],[4,4],[4,30],[0,30]], closed=True, infer=False),
                command('sketch.finish'),
                command('solid.extrude', sketch='profile', distance=4, direction='symmetric', operation='new', body_name='cage'),
            ], verbose=False, rollback=True)
            await call(session, 'export', path=str(source))
    data = source.read_bytes()
    identity = {'origin_mm':[0,0,0], 'x_axis':[1,0,0], 'y_axis':[0,1,0], 'z_axis':[0,0,1]}
    from bikecraft.catalog_schema import AssetDatum
    from bikecraft.project_tasks import SuppliedStep
    parameters = SuppliedStep.model_validate({'metadata':{'sha256':hashlib.sha256(data).hexdigest(),
        'unit':'mm', 'license_id':'CC0-1.0', 'rights_source_id':'bikecraft-synthetic-cad-test',
        'attribution':'BikeCraft test', 'datum':identity}, 'expected_size_mm':[40,30,4], 'size_tolerance_mm':.01})
    target = AssetDatum.model_validate({**identity, 'origin_mm':[800,120,100]})
    monkeypatch.setenv('BIKECRAFT_OUTPUT_DIR', str(tmp_path))
    document = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
    mounted = await mount_supplied_accessory(document, 'cage', parameters, target, data)
    assert mounted['evidence']['reference_bodies'] == 1
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            await call(session, 'open', path=mounted['native'])
            inspection = await call(session, 'inspect_design', measure=False, sketches=False)
            bodies = [b['name'] for b in inspection['bodies'] if b['name'] == 'cage']
            assert len(bodies) == 1, ','.join(b['name'] for b in inspection['bodies'])
            cage = bodies[0]
            measured = await call(session, 'measure')
            placed, = [body for body in measured['bodies'] if body['name'] == cage]
            assert placed['bbox']['min'] == pytest.approx([800, 120, 98], abs=1e-5)
            assert placed['bbox']['max'] == pytest.approx([840, 150, 102], abs=1e-5)
            for name, x in [('corridor_overlap',802), ('corridor_separated',820)]:
                await call(session, 'execute', command='solid.cylinder', verbose=False, params={
                    'diameter':4, 'height':40, 'base':[x,135,80], 'axis':[0,0,1],
                    'operation':'new', 'body_name':name})
            async def query(name, arguments):
                return decode_result(await session.call_tool(name, arguments))
            scope = 'Synthetic cage STEP and declared finite cylinder only; not physical tool access.'
            overlap = await _check_clearance(query, cage, 'corridor_overlap', scope)
            separated = await _check_clearance(query, cage, 'corridor_separated', scope)
            assert overlap['status'] == 'envelope_overlap'
            # Cylinder lies entirely in the flat side over thickness 4: volume = pi * 2² * 4.
            assert overlap['overlap_volume_mm3'] == pytest.approx(math.pi * 16, abs=.02)
            assert separated['status'] == 'separated'
            # Closest to the inner edge y=124, not either vertical side.
            assert separated['distance_mm'] == pytest.approx(135 - 124 - 2, abs=1e-5)

    # Resolve a real modeled boss, then align the synthetic cage so that the
    # boss cylinder crosses its side; move it into the U opening for separation.
    from bikecraft.project_tasks import AccessoryCorridorCheck
    assembly = native_runtime.run('assembly.accessories', {'document':document, 'mounts':[
        {'id':'water', 'tube':'down_tube', 'equipment':'bosses'}]})['document']
    config = AccessoryCorridorCheck(mount_id='water', boss_index=1, tool_radius_mm=2, approach_length_mm=40)
    boss = native_runtime.run('project.boss_access', {'document':assembly, 'configuration':{
        'tool_radius_mm':2, 'approach_length_mm':40}})['rows'][0]
    start, end = boss['corridor']['start_mm'], boss['corridor']['end_mm']
    z = [(b-a)/40 for a,b in zip(start,end,strict=True)]
    x = [0.,1.,0.]
    y = [z[1]*x[2]-z[2]*x[1], z[2]*x[0]-z[0]*x[2], z[0]*x[1]-z[1]*x[0]]
    def datum(local_x):
        origin = [start[i] + 20*z[i] - local_x*x[i] - 15*y[i] for i in range(3)]
        return AssetDatum.model_validate({'origin_mm':origin, 'x_axis':x, 'y_axis':y, 'z_axis':z})
    for local_x, status in [(2,'envelope_overlap'), (20,'separated')]:
        result = await mount_supplied_accessory(assembly, 'cage', parameters, datum(local_x), data, config)
        evidence = result['evidence']['boss_cylinder_clearance']
        assert evidence['status'] == status
        assert evidence['mount_id'] == 'water' and evidence['boss_index'] == 1
        assert evidence['cylinder']['start_mm'] == pytest.approx(start)
        assert evidence['insertion_direction'] == pytest.approx(boss['insertion_direction'])
        assert evidence['cylinder']['length_mm'] == pytest.approx(40)
        assert evidence['cylinder']['radius_mm'] == 2
        assert result['evidence']['native_reopened'] and result['evidence']['step_reopened']
        with __import__('zipfile').ZipFile(result['native']) as archive:
            assert archive.read(f'blobs/{hashlib.sha256(data).hexdigest()}.step') == data
        async with stdio_client(server) as (read, write):
            async with ClientSession(read, write) as session:
                await session.initialize()
                for artifact in ('native', 'step'):
                    await call(session, 'open', path=result[artifact])
                    bodies = (await call(session, 'inspect_design', measure=False, sketches=False))['bodies']
                    assert len(bodies) == result['evidence']['original_bodies'] + 1
                    assert not any(body['name'].startswith('BikeCraft_tool_cylinder_') for body in bodies)
    # A cage side is entirely beyond the cylinder end, but intersects its spherical cap.
    cap_origin = [end[i] + 2.5*z[i] - 2*x[i] - 15*y[i] for i in range(3)]
    cap_datum = AssetDatum.model_validate({'origin_mm':cap_origin, 'x_axis':x, 'y_axis':y, 'z_axis':z})
    cylinder_only = await mount_supplied_accessory(assembly, 'cage', parameters, cap_datum, data, config)
    capsule_result = await mount_supplied_accessory(assembly, 'cage', parameters, cap_datum, data,
                                                    capsule_check=config)
    assert cylinder_only['evidence']['boss_cylinder_clearance']['status'] == 'separated'
    assert cylinder_only['evidence']['boss_cylinder_clearance']['distance_mm'] == pytest.approx(.5, abs=.001)
    report = capsule_result['evidence']['boss_capsule_clearance']
    assert report['status'] == 'envelope_overlap'
    assert report['capsule']['start_mm'] == pytest.approx(start)
    assert report['capsule']['end_mm'] == pytest.approx(end)
    assert report['capsule']['end_caps'] == 'hemispherical'
    assert report['parts']['cylinder']['status'] == 'separated'
    assert report['parts']['start_sphere']['status'] == 'separated'
    assert report['parts']['end_sphere']['status'] == 'envelope_overlap'
    # Spherical cap height 1.5, radius 2: pi*h²*(r-h/3).
    assert report['parts']['end_sphere']['overlap_volume_mm3'] == pytest.approx(math.pi * 1.5**2 * 1.5, abs=.02)
    assert 'overlap_volume_mm3' not in report
    assert capsule_result['evidence']['native_reopened'] and capsule_result['evidence']['step_reopened']
    separated_capsule = await mount_supplied_accessory(assembly, 'cage', parameters, datum(20), data,
                                                        capsule_check=config)
    separated_report = separated_capsule['evidence']['boss_capsule_clearance']
    assert separated_report['status'] == 'separated'
    assert separated_report['distance_mm'] == pytest.approx(9, abs=.001)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            for artifact in ('native', 'step'):
                await call(session, 'open', path=capsule_result[artifact])
                bodies = (await call(session, 'inspect_design', measure=False, sketches=False))['bodies']
                assert not any(body['name'].startswith('BikeCraft_tool_capsule_') for body in bodies)
    with pytest.raises(ValueError, match='either'):
        await mount_supplied_accessory(assembly, 'cage', parameters, cap_datum, data, config, config)

    fastener = {'mount_id':'water', 'boss_index':1, 'seated_head_offset_mm':2,
                'head_diameter_mm':4, 'head_height_mm':4, 'shank_diameter_mm':2,
                'shank_length_mm':10, 'insertion_travel_mm':20}

    narrow_tool = config.model_copy(update={'tool_radius_mm':1}).model_dump(mode='json')

    # The named MCP route accepts exactly the same declared boss and pose.
    mcp = StdioServerParameters(command=__import__('sys').executable, args=['-m','bikecraft.server'],
                                env={**os.environ, 'PYTHONPATH':str(Path('src').resolve())})
    async with stdio_client(mcp) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            answer = await session.call_tool('project_task_mount_supplied_accessory', {
                'document':assembly, 'kind':'cage', 'parameters':parameters.model_dump(mode='json'),
                'target':datum(20).model_dump(mode='json'), 'step_base64':base64.b64encode(data).decode(),
                'corridor_check':config.model_dump(mode='json')})
            assert not answer.isError
            assert decode_result(answer)['evidence']['boss_cylinder_clearance']['status'] == 'separated'
            capsule_answer = await session.call_tool('project_task_mount_supplied_accessory', {
                'document':assembly, 'kind':'cage', 'parameters':parameters.model_dump(mode='json'),
                'target':cap_datum.model_dump(mode='json'), 'step_base64':base64.b64encode(data).decode(),
                'capsule_check':config.model_dump(mode='json')})
            assert not capsule_answer.isError
            assert decode_result(capsule_answer)['evidence']['boss_capsule_clearance']['status'] == 'envelope_overlap'
            fastener_answer = await session.call_tool('project_task_mount_supplied_accessory', {
                'document':assembly, 'kind':'cage', 'parameters':parameters.model_dump(mode='json'),
                'target':datum(20).model_dump(mode='json'), 'step_base64':base64.b64encode(data).decode(),
                'fastener_check':fastener})
            assert not fastener_answer.isError, fastener_answer.content
            fastener_clearance = decode_result(fastener_answer)['evidence']['boss_fastener_clearance']
            assert fastener_clearance['seated']['status'] == 'separated'
            assert fastener_clearance['insertion_sweep']['status'] == 'separated'
            assert fastener_clearance['insertion_sweep']['distance_mm'] == pytest.approx(9, abs=.001)
            combined_answer = await session.call_tool('project_task_mount_supplied_accessory', {
                'document':assembly, 'kind':'cage', 'parameters':parameters.model_dump(mode='json'),
                'target':datum(5.5).model_dump(mode='json'), 'step_base64':base64.b64encode(data).decode(),
                'fastener_check':fastener, 'corridor_check':narrow_tool})
            assert not combined_answer.isError, combined_answer.content
            combined = decode_result(combined_answer)['evidence']
            tool = combined['boss_cylinder_clearance']
            bolt = combined['boss_fastener_clearance']
            assert tool['status'] == 'separated'
            assert tool['distance_mm'] == pytest.approx(.5, abs=.001)
            assert bolt['seated']['distance_mm'] == pytest.approx(12, abs=.001)
            assert bolt['insertion_sweep']['status'] == 'envelope_overlap'
            assert tool['cylinder']['start_mm'] == pytest.approx(bolt['boss_face_mm'])
            assert tool['insertion_direction'] == pytest.approx(bolt['insertion_direction'])
            assert tool['reference_body'] == bolt['insertion_sweep']['parts']['head']['reference_body']
    for name, value in [('project',assembly), ('parameters',parameters.model_dump(mode='json')),
                        ('target',datum(2).model_dump(mode='json')), ('corridor',config.model_dump(mode='json'))]:
        (tmp_path/f'{name}.json').write_text(json.dumps(value))
    cli = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'mount-accessory', 'cage',
        str(tmp_path/'project.json'), str(source), '--parameters', str(tmp_path/'parameters.json'),
        '--target', str(tmp_path/'target.json'), '--boss-cylinder', str(tmp_path/'corridor.json')],
        check=True, capture_output=True, text=True, env={**os.environ, 'PYTHONPATH':str(Path('src').resolve())})
    assert json.loads(cli.stdout)['evidence']['boss_cylinder_clearance']['status'] == 'envelope_overlap'
    (tmp_path/'target-cap.json').write_text(cap_datum.model_dump_json())
    capsule_cli = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'mount-accessory', 'cage',
        str(tmp_path/'project.json'), str(source), '--parameters', str(tmp_path/'parameters.json'),
        '--target', str(tmp_path/'target-cap.json'), '--boss-capsule', str(tmp_path/'corridor.json')],
        check=True, capture_output=True, text=True, env={**os.environ, 'PYTHONPATH':str(Path('src').resolve())})
    assert json.loads(capsule_cli.stdout)['evidence']['boss_capsule_clearance']['status'] == 'envelope_overlap'

    (tmp_path/'target-fastener.json').write_text(datum(5.5).model_dump_json())
    (tmp_path/'fastener.json').write_text(json.dumps(fastener))
    (tmp_path/'narrow-tool.json').write_text(json.dumps(narrow_tool))
    fastener_cli = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'mount-accessory', 'cage',
        str(tmp_path/'project.json'), str(source), '--parameters', str(tmp_path/'parameters.json'),
        '--target', str(tmp_path/'target-fastener.json'), '--boss-fastener', str(tmp_path/'fastener.json'),
        '--boss-capsule', str(tmp_path/'narrow-tool.json')],
        check=True, capture_output=True, text=True, env={**os.environ, 'PYTHONPATH':str(Path('src').resolve())})
    mounted_fastener = json.loads(fastener_cli.stdout)
    fastener_clearance = mounted_fastener['evidence']['boss_fastener_clearance']
    tool_capsule = mounted_fastener['evidence']['boss_capsule_clearance']
    assert tool_capsule['status'] == 'separated'
    assert tool_capsule['distance_mm'] == pytest.approx(.5, abs=.001)
    assert tool_capsule['capsule']['start_mm'] == pytest.approx(fastener_clearance['boss_face_mm'])
    assert tool_capsule['insertion_direction'] == pytest.approx(fastener_clearance['insertion_direction'])
    assert tool_capsule['parts']['cylinder']['reference_body'] == fastener_clearance['insertion_sweep']['parts']['head']['reference_body']
    assert fastener_clearance['boss_face_mm'] == pytest.approx(start)
    assert fastener_clearance['insertion_direction'] == pytest.approx([-component for component in z])
    assert fastener_clearance['seated']['status'] == 'separated'
    assert fastener_clearance['seated']['distance_mm'] == pytest.approx(12, abs=.001)
    sweep = fastener_clearance['insertion_sweep']
    assert sweep['status'] == 'envelope_overlap'
    assert sweep['parts']['shank']['distance_mm'] == pytest.approx(.5, abs=.001)
    # Through the side, the swept head intersects a circular segment of
    # radius 2 and centre-to-chord distance 1.5 over the 4 mm plate thickness.
    expected = 4 * (4 * math.acos(1.5 / 2) - 1.5 * math.sqrt(4 - 1.5**2))
    assert sweep['parts']['head']['overlap_volume_mm3'] == pytest.approx(expected, abs=.02)
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            for artifact in ('native', 'step'):
                await call(session, 'open', path=mounted_fastener[artifact])
                bodies = (await call(session, 'inspect_design', measure=False, sketches=False))['bodies']
                assert len(bodies) == mounted_fastener['evidence']['original_bodies'] + 1
                assert not any(body['name'].startswith(('BikeCraft_fastener_', 'BikeCraft_tool_capsule_')) for body in bodies)


@pytest.mark.asyncio
async def test_missing_boss_is_rejected_before_inspecting_asset(monkeypatch):
    from bikecraft.catalog_schema import AssetDatum
    from bikecraft.project_tasks import AccessoryCorridorCheck, SuppliedStep
    import bikecraft.reference_mount as module
    document = native_runtime.run('project.new', {'preset':'road'})['document']
    datum = {'origin_mm':[0,0,0], 'x_axis':[1,0,0], 'y_axis':[0,1,0], 'z_axis':[0,0,1]}
    parameters = SuppliedStep.model_validate({'metadata':{'sha256':'0'*64, 'unit':'mm',
        'license_id':'CC0-1.0', 'rights_source_id':'test', 'attribution':'test', 'datum':datum},
        'expected_size_mm':[40,30,4], 'size_tolerance_mm':.01})
    async def unexpected(*args):
        pytest.fail('Asset measurement must not run for a missing boss')
    monkeypatch.setattr(module, '_measure_supplied_step', unexpected)
    with pytest.raises(ValueError, match='boss must exist'):
        await module.mount_supplied_accessory(document, 'cage', parameters, AssetDatum.model_validate(datum), b'',
            AccessoryCorridorCheck(mount_id='absent', boss_index=1, tool_radius_mm=2, approach_length_mm=40))

    def unresolved(operation, payload):
        if operation == 'document.normalize':
            return {'document':document}
        return {'rows':[{'mount_id':'water', 'boss_index':1, 'insertion_direction':[0,0,-1],
                         'corridor':{'start_mm':[0,0,0], 'end_mm':[0,0,0], 'radius_mm':2}}]}
    monkeypatch.setattr(module.native_runtime, 'run', unresolved)
    with pytest.raises(ValueError, match='no valid resolved approach pose'):
        await module.mount_supplied_accessory(document, 'cage', parameters, AssetDatum.model_validate(datum), b'',
            AccessoryCorridorCheck(mount_id='water', boss_index=1, tool_radius_mm=2, approach_length_mm=40))


def test_capsule_status_fails_closed_for_incomplete_results():
    from bikecraft.reference_mount import _capsule_status
    def parts(*statuses): return {str(i): {'status': status} for i, status in enumerate(statuses)}
    assert _capsule_status(parts('separated', 'separated', 'separated')) == 'separated'
    assert _capsule_status(parts('separated', 'envelope_overlap', 'separated')) == 'envelope_overlap'
    assert _capsule_status(parts('separated', 'contact_or_near', 'separated')) == 'contact_or_near'
    assert _capsule_status(parts('envelope_overlap', 'unknown', 'separated')) == 'unknown'
    assert _capsule_status(parts('separated', 'separated')) == 'unknown'


def test_capsule_rejects_malformed_primitive_measurements():
    from bikecraft.reference_mount import _valid_capsule_primitive
    cylinder = {'start_mm':[0, 0, 0], 'axis':[0, 0, 1], 'length_mm':10, 'radius_mm':2}
    body = {'closed':True, 'kernel':{'shells':1}, 'face_types':{'sphere':1},
            'volume_mm3':4*math.pi*2**3/3, 'bbox':{'min':[-2,-2,-2], 'max':[2,2,2]}}
    assert _valid_capsule_primitive({'bodies':[body]}, 'start_sphere', cylinder)
    assert not _valid_capsule_primitive({'bodies':[body]}, 'end_sphere', cylinder)
    assert not _valid_capsule_primitive({'bodies':[{**body, 'closed':False}]}, 'start_sphere', cylinder)
    assert not _valid_capsule_primitive({'bodies':[{**body, 'volume_mm3':1}]}, 'start_sphere', cylinder)
    assert not _valid_capsule_primitive({'bodies':[]}, 'start_sphere', cylinder)


def test_fastener_declared_seated_datums_and_validation():
    from pydantic import ValidationError
    from bikecraft.project_tasks import AccessoryFastenerCheck
    from bikecraft.reference_mount import _fastener_cylinders

    data = {'mount_id':'water', 'boss_index':1, 'seated_head_offset_mm':3,
            'head_diameter_mm':8, 'head_height_mm':4, 'shank_diameter_mm':5,
            'shank_length_mm':12, 'insertion_travel_mm':30}
    model = AccessoryFastenerCheck.model_validate(data)
    assert _fastener_cylinders(model, [10,20,30], [0,-1,0]) == {
        'head':{'start_mm':[10,17,30], 'axis':[0,-1,0], 'length_mm':4, 'radius_mm':4},
        'shank':{'start_mm':[10,29,30], 'axis':[0,-1,0], 'length_mm':12, 'radius_mm':2.5},
    }
    for name, invalid in [('head_height_mm', 0), ('seated_head_offset_mm', -1),
                          ('shank_diameter_mm', True), ('insertion_travel_mm', float('inf'))]:
        with pytest.raises(ValidationError):
            AccessoryFastenerCheck.model_validate({**data, name:invalid})


@pytest.mark.asyncio
@pytest.mark.parametrize('mismatch', [{'mount_id':'other'}, {'boss_index':2}])
async def test_combined_checks_require_same_boss_before_cad(monkeypatch, mismatch):
    from bikecraft.project_tasks import AccessoryCorridorCheck, AccessoryFastenerCheck
    import bikecraft.reference_mount as module

    async def unexpected(*args):
        pytest.fail('Asset measurement must not run for mismatched boss targets')
    monkeypatch.setattr(module, '_measure_supplied_step', unexpected)
    tool = AccessoryCorridorCheck(mount_id='water', boss_index=1, tool_radius_mm=1, approach_length_mm=40)
    bolt_data = {'mount_id':'water', 'boss_index':1, 'seated_head_offset_mm':2,
                 'head_diameter_mm':4, 'head_height_mm':4, 'shank_diameter_mm':2,
                 'shank_length_mm':10, 'insertion_travel_mm':20, **mismatch}
    bolt = AccessoryFastenerCheck.model_validate(bolt_data)
    with pytest.raises(ValueError, match='must target the same boss'):
        await mount_supplied_accessory({}, 'cage', None, None, b'', capsule_check=tool, fastener_check=bolt)
