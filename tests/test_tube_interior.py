"""Independent section witnesses on temporary native and STEP copies."""
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys

import pytest
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from bikecraft.models import FrameSpec
from bikecraft.solidcraft import build_frame, decode_result
from bikecraft.tube_interior import InteriorSectionError, _section_spec, verify_tube_interior


def stock(reverse=False):
    return {'stock_length_mm':900,'trim_start_mm':20,'reverse':reverse,'source':'independent study',
            'stations':[{'s_mm':s,'kind':'round','width_mm':d,'height_mm':d,'wall_mm':w}
                        for s,d,w in [(0,32,1.2),(300,40,.8),(900,56,1.4)]]}


def test_section_input_rejects_unsupported_shapes_and_fractions():
    plan = {'geometry':{'tubing':{}}}
    for role,fraction in [('top_tube',0),('top_tube',float('nan')),('top_tube',True),('other',.5)]:
        with pytest.raises(InteriorSectionError): _section_spec(plan,role,fraction)
    with pytest.raises(InteriorSectionError,match='uncut straight tapered'):
        _section_spec(plan,'top_tube',.5)


@pytest.mark.asyncio
async def test_invalid_bundle_fails_without_creating_artifacts(tmp_path):
    with pytest.raises(InteriorSectionError,match='Invalid or incompatible'):
        await verify_tube_interior(tmp_path,'top_tube')
    assert list(tmp_path.iterdir()) == []


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1',reason='Requires SolidCraft')
@pytest.mark.parametrize('reverse',[False,True])
async def test_interior_section_native_step_and_source_unchanged(tmp_path,reverse):
    result = await build_frame(FrameSpec(tube_overrides={'top_tube':stock(reverse)}), root=tmp_path)
    folder = Path(result['directory'])
    before = {p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in folder.iterdir() if p.is_file()}
    plan = json.loads((folder/'plan.json').read_text())
    length = plan['geometry']['tubing']['top_tube']['path']['length_mm']
    # Independent material coordinate and piecewise linear wall evaluation.
    for fraction in (.25,.75):
        s = 880-length*fraction if reverse else 20+length*fraction
        expected_wall = 1.2-.4*s/300 if s <= 300 else .8+.6*(s-300)/600
        expected_outer = (32+8*s/300)/2
        report = await verify_tube_interior(folder,'top_tube',fraction)
        assert report['station_mm'] == pytest.approx(length*fraction)
        for form in ('native','step'):
            for half in ('left','right'):
                row = report[form][half]
                assert row['wall_mm'] == pytest.approx(expected_wall,abs=1e-7)
                assert row['outer_radius_mm'] == pytest.approx(expected_outer,abs=1e-7)
                assert row['passed'] is True
    assert before == {p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in folder.iterdir() if p.is_file()}


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1',reason='Requires SolidCraft')
async def test_interior_cli_and_mcp_and_tampered_bundle(tmp_path):
    built = await build_frame(FrameSpec(tube_overrides={'top_tube':stock()}),root=tmp_path)
    folder = Path(built['directory'])
    env = {**os.environ,'PYTHONPATH':str(Path(__file__).resolve().parents[1]/'src')}
    completed = subprocess.run([sys.executable,'-m','bikecraft.cli','tube-interior-check',str(folder),
                                '--tube','top_tube','--fraction','.25'],check=True,capture_output=True,text=True,env=env)
    cli = json.loads(completed.stdout)
    params = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            assert 'tube_interior_check' in {tool.name for tool in (await session.list_tools()).tools}
            response = await session.call_tool('tube_interior_check',{'bundle':str(folder),'role':'top_tube','fraction':.25})
            assert not response.isError
            assert decode_result(response) == cli
    before_multi = {p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in folder.iterdir() if p.is_file()}
    multi_cli = json.loads(subprocess.run([sys.executable,'-m','bikecraft.cli','tube-interior-check',str(folder),
                                '--tube','top_tube','--fractions','.25','.75'],check=True,capture_output=True,text=True,env=env).stdout)
    assert [row['status'] for row in multi_cli['stations']] == ['verified','verified']
    async with stdio_client(params) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            response = await session.call_tool('tube_interior_check_stations',{'bundle':str(folder),'role':'top_tube','fractions':[.25,.75]})
            assert not response.isError
            assert decode_result(response) == multi_cli
    assert before_multi == {p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in folder.iterdir() if p.is_file()}
    (folder/'frame.step').write_bytes(b'altered')
    with pytest.raises(InteriorSectionError,match='integrity'):
        await verify_tube_interior(folder,'top_tube')


@pytest.mark.asyncio
async def test_split_warning_rejects_without_claiming_a_section():
    from bikecraft.tube_interior import _check_file
    async def call(name, args):
        if name == 'open': return {}
        return {'warning':'boolean retry','changed_bodies':['top_tube'],
                'created_bodies':['top_tube (1)'],'removed_bodies':[]}
    with pytest.raises(InteriorSectionError, match='unambiguous'):
        await _check_file(call,Path('/unused'),'top_tube',{'center_mm':[0,0,0],'axis':[1,0,0]})


@pytest.mark.asyncio
async def test_multiple_stations_preserve_unverified_and_source(monkeypatch, tmp_path):
    import bikecraft.tube_interior as interior
    source = {'manifest_sha256':'manifest-a'}
    monkeypatch.setattr(interior, '_preflight', lambda bundle, role, fractions: (tmp_path, source, [], 'cad'))
    async def witness(bundle, role, fraction):
        if fraction == .5:
            raise InteriorSectionError('The CAD split did not produce exactly two unambiguous bodies')
        return {'fraction':fraction, 'source_manifest_sha256':'manifest-a', 'native':{'passed':True}, 'step':{'passed':True}}
    monkeypatch.setattr(interior, 'verify_tube_interior', witness)
    report = await interior.verify_tube_interior_stations(tmp_path, 'top_tube', [.25,.5,.75])
    assert [row['status'] for row in report['stations']] == ['verified','unverified','verified']
    assert 'witness' not in report['stations'][1] and 'unambiguous' in report['stations'][1]['reason']
    assert 'global minimum' in report['scope']
    for fractions in ([], [.5,.5], [.5]*9):
        with pytest.raises(InteriorSectionError):
            await interior.verify_tube_interior_stations(tmp_path, 'top_tube', fractions)
    with pytest.raises(InteriorSectionError):
        await interior.verify_tube_interior_stations(tmp_path, 'top_tube', None)


@pytest.mark.asyncio
async def test_multi_rechecks_global_preflight_after_station_failure(monkeypatch, tmp_path):
    import bikecraft.tube_interior as interior
    calls = 0
    def preflight(bundle, role, fractions):
        nonlocal calls
        calls += 1
        if calls > 1:
            raise InteriorSectionError('Invalid or incompatible CAD bundle: integrity')
        return tmp_path, {'manifest_sha256':'a'}, [], 'cad'
    async def failed(*args):
        raise InteriorSectionError('failed split')
    monkeypatch.setattr(interior, '_preflight', preflight)
    monkeypatch.setattr(interior, 'verify_tube_interior', failed)
    with pytest.raises(InteriorSectionError, match='integrity'):
        await interior.verify_tube_interior_stations(tmp_path, 'top_tube', [.25,.75])
