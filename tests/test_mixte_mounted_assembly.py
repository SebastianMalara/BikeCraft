"""A synthetic mixte assembly has real nominal bodies, not proven joints."""
import json
import math
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest
from bikecraft import native_runtime
from bikecraft.assembly import AssemblyDocument, load_project, resolve_assembly
from bikecraft.solidcraft import build_assembly, decode_result

ROOT=Path(__file__).resolve().parents[1]
FIXTURE=ROOT/'examples/mixte-mounted-assembly-study.json'


def test_mount_inventory_and_geometric_references_survive_reopen():
    source=json.loads(FIXTURE.read_text()); doc=load_project(source)
    assert isinstance(doc,AssemblyDocument)
    assert load_project(json.loads(doc.model_dump_json())) == doc
    assert doc.frame.geometry.topology.omit_top_tube
    assert doc.frame.geometry.rear_triangle is not None
    assert doc.front_end and doc.seating and doc.drivetrain and doc.brakes.front and doc.brakes.rear
    assert doc.wheels.front.tire_basis == doc.wheels.rear.tire_basis == 'assumed'
    assert all(e.basis != 'measured' for e in doc.frame.evidence.values())
    python=resolve_assembly(doc)
    native=native_runtime.run('assembly.solve',{'document':source})
    rails=python['geometry']['extra_tubes']; native_rails=native['geometry']['extra_tubes']
    assert len(rails)==2
    for rail, other, side in zip(rails,native_rails,('left','drive')):
        stay=python['geometry']['rear_triangle']['stays']['chain_'+side]
        expected=[a+.65*(b-a) for a,b in zip(stay['start_mm'],stay['end_mm'])]
        assert rail['end']==pytest.approx(expected)
        assert rail['start']==pytest.approx(other['start']) and rail['end']==pytest.approx(other['end'])
        assert rail['volume_mm3']==pytest.approx(math.pi*rail['wall_mm']*(rail['diameter_mm']-rail['wall_mm'])*rail['length_mm'])
    assert rails[0]['start']==pytest.approx(rails[1]['start'])
    assert rails[0]['end'][1]==pytest.approx(-rails[1]['end'][1])
    for family in ('front_end','seating','drivetrain','brakes'):
        assert python[family]['primitives'] and native[family]['primitives']


@pytest.mark.asyncio
async def test_cli_and_mcp_solve_same_saved_assembly(tmp_path):
    source=json.loads(FIXTURE.read_text()); env={**os.environ,'PYTHONPATH':str(ROOT/'src')}
    cli=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','assembly-solve',str(FIXTURE)],env=env,text=True))
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        result=await session.call_tool('assembly_solve',{'document':source})
        assert not result.isError
        assert decode_result(result)==cli


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='Requires SolidCraft')
async def test_mounted_assembly_solidcraft_and_step(tmp_path):
    doc=AssemblyDocument.model_validate_json(FIXTURE.read_text())
    result=await build_assembly(doc,root=tmp_path); folder=Path(result['directory'])
    assert result['body_count']==85
    measurements=json.loads((folder/'measurements.json').read_text())
    bodies={body['name']:body for body in measurements['bodies']}
    required={'rear_dropout_left','rear_dropout_drive','extra_tube_longherone_left','extra_tube_longherone_drive',
              'wheel_front_tire','wheel_rear_tire','front_end_fork_crown','front_end_handlebar_left',
              'seating_saddle','drivetrain_crank_left','drivetrain_pedal_right','brakes_front_rotor','brakes_rear_rotor',
              'brakes_front_caliper_ear_0','brakes_front_caliper_ear_1',
              'brakes_rear_caliper_ear_0','brakes_rear_caliper_ear_1'}
    assert required <= bodies.keys()
    checks=json.loads((folder/'validation.json').read_text())
    for kind in ('native_roundtrip','step_roundtrip'):
        assert len(checks[kind]['body_checks'])==85 and all(row['passed'] for row in checks[kind]['body_checks'])
