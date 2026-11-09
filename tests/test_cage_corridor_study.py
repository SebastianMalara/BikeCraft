"""Reproducible CAD experiment: a supplied cage against two declared cylinders.

This is not the capsule used by project.boss_access and is not a physical access
claim. The source is an original synthetic U-section exported to STEP here.
"""
import hashlib
import json
import math
import os
from pathlib import Path
import shutil

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.reference_mount import _check_clearance, mount_supplied_accessory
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
