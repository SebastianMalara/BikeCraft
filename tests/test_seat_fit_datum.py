"""Fit datum is a separate result from the physical centerline representation."""
import copy
import json
import math
import os
from pathlib import Path
import subprocess
import sys

import pytest
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from bikecraft import native_runtime
from bikecraft.assembly import add_seating, load_project, resolve_assembly
from bikecraft.geometry import solve
from bikecraft.models import FrameSpec
from bikecraft.seating import resolve_seating
from bikecraft.solidcraft import decode_result
from bikecraft.specifications import from_geometry


@pytest.mark.parametrize('straight',[True,False])
def test_fit_datum_drives_seating_without_reading_physical_path(straight):
    document=load_project(json.loads(Path('tests/fixtures/core_contract/v1/bent_seat.json').read_text()))
    if straight:
        document.geometry.seat_bend_offset=0
    assembly=add_seating(document)
    geometry=solve(assembly.frame.geometry)
    top=geometry['points']['seat_top']; previous=geometry['seat_path'][-2]
    axis=[(a-b)/math.dist(top,previous) for a,b in zip(top,previous)]
    datum=geometry['seat_fit_datum']
    assert datum['basis']=='seat_parameters'
    assert datum['origin_mm']==pytest.approx(top)
    assert datum['axis']==pytest.approx(axis)
    first=resolve_seating(assembly.seating,geometry,assembly.frame.geometry)
    detached=copy.deepcopy(geometry)
    detached.pop('seat_path');detached.pop('seat_curve')
    second=resolve_seating(assembly.seating,detached,assembly.frame.geometry)
    assert second==first
    result=resolve_assembly(assembly)
    assert result['seating']['datums']['seat_axis']==pytest.approx(axis)
    native=native_runtime.run('assembly.solve',{'document':assembly.model_dump(mode='json',exclude_none=True)})
    assert native['geometry']['seat_fit_datum']['axis']==pytest.approx(axis)
    assert native['seating']['datums']['seat_axis']==pytest.approx(axis)


def test_custom_multibend_fit_datum_uses_terminal_tangent():
    stock={'stock_length_mm':1200,'trim_start_mm':40,'reverse':True,'roll_deg':12,'source':'user study',
           'stations':[{'s_mm':s,'kind':'round','width_mm':30,'height_mm':30,'wall_mm':1} for s in (0,600,1200)],
           'bends':[{'fraction':.3,'offset_mm':15,'radius_mm':70},{'fraction':.65,'offset_mm':-10,'radius_mm':80}]}
    spec=FrameSpec(tube_overrides={'seat_tube':stock})
    frame=solve(spec); top=frame['seat_path'][-1]; previous=frame['seat_path'][-2]
    expected=[(a-b)/math.dist(top,previous) for a,b in zip(top,previous)]
    assert frame['seat_fit_datum']['axis']==pytest.approx(expected)
    native=native_runtime.run('frame.solve',{'document':spec.model_dump(mode='json')})
    assert native['seat_fit_datum']['axis']==pytest.approx(expected)
    assembly=add_seating(from_geometry(spec))
    reference=resolve_assembly(assembly)
    native_assembly=native_runtime.run('assembly.solve',{'document':assembly.model_dump(mode='json',exclude_none=True)})
    assert reference['seating']['datums']['seat_axis']==pytest.approx(expected)
    assert native_assembly['seating']['datums']['seat_axis']==pytest.approx(expected)


@pytest.mark.asyncio
async def test_fit_datum_cli_and_mcp():
    path=Path('tests/fixtures/core_contract/v1/bent_seat.json').resolve()
    document=json.loads(path.read_text())
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    cli=subprocess.run([sys.executable,'-m','bikecraft.cli','solve',str(path)],env=env,text=True,capture_output=True,check=True)
    datum=json.loads(cli.stdout)['seat_fit_datum']
    params=StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer),ClientSession(reader,writer) as session:
        await session.initialize()
        result=await session.call_tool('core_execute',{'request':{'contract_version':1,'operation':'frame.solve','payload':{'document':document}}})
        assert not result.isError
        assert decode_result(result)['result']['seat_fit_datum']==datum
