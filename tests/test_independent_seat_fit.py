"""Detached seat reference: position only, without a mounted seatpost."""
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
from bikecraft.assembly import add_mass_properties, add_seating, load_project, resolve_assembly
from bikecraft.project_edits import apply_project_changes
from bikecraft.projects import create_project
from bikecraft.solidcraft import build_assembly, compile_assembly, decode_result

ROOT=Path(__file__).resolve().parents[1]
DATUM={'origin_mm':[50,30,600],'axis':[-.5,0,1]}


def test_independent_fit_changes_saddle_and_omits_seatpost():
    original=add_seating(create_project('gravel'));before=original.model_dump(mode='json')
    detached=apply_project_changes(original,{}, {}, seating_changes={'independent_fit_datum':DATUM,'free_insertion_depth_mm':200})
    assert original.model_dump(mode='json')==before
    result=resolve_assembly(detached);seat=result['seating'];axis=[-.5/math.sqrt(1.25),0,1/math.sqrt(1.25)]
    assert seat['datums']['seat_axis_origin']==pytest.approx(DATUM['origin_mm'])
    assert seat['datums']['seat_axis']==pytest.approx(axis)
    assert seat['datums']['post_top']==pytest.approx([DATUM['origin_mm'][i]+220*axis[i] for i in range(3)])
    assert seat['metrics']['available_insertion']=='unavailable' and seat['metrics']['nominal_seat_bore_mm'] is None
    assert seat['metrics']['total_length_mm'] is None
    assert not any(p['id'].startswith('seatpost_') for p in seat['primitives'])
    assert any(p['id']=='saddle' for p in seat['primitives'])
    raw=detached.model_dump(mode='json',exclude_none=True)
    assert load_project(json.loads(json.dumps(raw))).seating.independent_fit_datum.origin_mm==tuple(DATUM['origin_mm'])
    native=native_runtime.run('assembly.solve',{'document':raw})['seating']
    assert native['datums']['saddle_reference']==pytest.approx(seat['datums']['saddle_reference'])
    assert native['metrics']['available_insertion']=='unavailable' and native['metrics']['nominal_seat_bore_mm'] is None
    assert native['metrics']['total_length_mm'] is None
    assert not any(p['id'].startswith('seatpost_') for p in native['primitives'])
    restored=apply_project_changes(detached,{}, {}, seating_changes={'independent_fit_datum':None})
    assert any(p['id']=='seatpost_body' for p in resolve_assembly(restored)['seating']['primitives'])


@pytest.mark.parametrize('mutation',[
    {'origin_mm':[0,0,0],'axis':[0,0,0]}, {'origin_mm':[0,0,0],'axis':[0,1,1]},
    {'origin_mm':[0,0,0],'axis':[0,0,-1]}, {'origin_mm':[True,0,0],'axis':[0,0,1]},
    {'origin_mm':[10001,0,0],'axis':[0,0,1]}])
def test_invalid_independent_fit_is_rejected_atomically(mutation):
    doc=add_seating(create_project('gravel')); before=doc.model_dump(mode='json')
    with pytest.raises(ValueError): apply_project_changes(doc,{}, {}, seating_changes={'independent_fit_datum':mutation})
    with pytest.raises(native_runtime.NativeCoreError): native_runtime.run('project.geometry',{'document':before,'seating_changes':{'independent_fit_datum':mutation}})
    assert doc.model_dump(mode='json')==before


def test_position_control_must_be_cleared_for_detached_reference():
    doc=add_seating(create_project('gravel'))
    with pytest.raises(ValueError,match='position control is unavailable'):
        apply_project_changes(doc,{}, {}, seating_changes={'independent_fit_datum':DATUM,'position_control':{'mode':'height','height_mm':750}})
    with pytest.raises(native_runtime.NativeCoreError,match='position control is unavailable'):
        native_runtime.run('project.geometry',{'document':doc.model_dump(mode='json'),'seating_changes':{'independent_fit_datum':DATUM,'position_control':{'mode':'height','height_mm':750}}})


def test_detached_seatpost_mass_is_preserved_as_orphan_not_mounted():
    doc=add_mass_properties(add_seating(create_project('gravel')))
    record={'basis':'measured','source':'fixture scale','mass_g':350,'mass_uncertainty_g':0,
            'center_mm':[0,0,400],'center_basis':'measured','center_source':'fixture','center_uncertainty_mm':[0,0,0]}
    doc=apply_project_changes(doc,{}, {},mass_properties_changes={'components':{'seatpost':record}})
    detached=apply_project_changes(doc,{}, {},seating_changes={'independent_fit_datum':DATUM})
    for report in (resolve_assembly(detached)['mass_properties'],
                   native_runtime.run('assembly.solve',{'document':detached.model_dump(mode='json',exclude_none=True)})['mass_properties']):
        assert not any(row['id']=='seatpost' for row in report['inventory'])
        assert any(row['id']=='seatpost' for row in report['orphan_components'])
    assert detached.mass_properties.components['seatpost'].mass_g == 350
    restored=apply_project_changes(detached,{}, {},seating_changes={'independent_fit_datum':None})
    row=next(row for row in resolve_assembly(restored)['mass_properties']['inventory'] if row['id']=='seatpost')
    assert row['status']=='current' and row['known_mass_g']==350


def test_legacy_control_still_solves_exposure_before_validating_dropper():
    doc=add_seating(create_project()).model_dump(mode='json',exclude_none=True)
    controlled=native_runtime.run('project.geometry',{'document':doc,'seating_changes':{'position_control':{'mode':'height','height_mm':750}}})['document']
    assert controlled['seating']['exposed_length_mm'] < 240
    changed=native_runtime.run('project.geometry',{'document':controlled,'changes':{'seat_length':400},'seating_changes':{'post_kind':'dropper','dropper_travel_mm':240}})['document']
    assert changed['seating']['exposed_length_mm'] >= 250


@pytest.mark.asyncio
async def test_independent_fit_cli_mcp(tmp_path):
    source=tmp_path/'assembly.json';source.write_text(add_seating(create_project('gravel')).model_dump_json())
    env={**os.environ,'PYTHONPATH':str(ROOT/'src')};changes={'independent_fit_datum':DATUM}
    cli=subprocess.run([sys.executable,'-m','bikecraft.cli','seating',str(source),'--changes',json.dumps(changes)],env=env,text=True,capture_output=True,check=True)
    document=json.loads(cli.stdout)
    params=StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer),ClientSession(reader,writer) as session:
        await session.initialize()
        result=await session.call_tool('assembly_seating',{'document':json.loads(source.read_text()),'changes':changes})
        assert not result.isError and decode_result(result)['document']==document
        solved=await session.call_tool('core_execute',{'request':{'contract_version':1,'operation':'assembly.solve','payload':{'document':document}}})
        assert decode_result(solved)['result']['seating']['metrics']['available_insertion']=='unavailable'


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION')!='1',reason='Requires SolidCraft')
async def test_independent_fit_cad_omits_seatpost(tmp_path):
    original=add_seating(create_project('gravel'))
    doc=apply_project_changes(original,{}, {}, seating_changes={'independent_fit_datum':DATUM})
    plan=compile_assembly(doc)
    assert not any('seatpost_' in json.dumps(c) for c in plan['commands'])
    result=await build_assembly(doc,root=tmp_path);folder=Path(result['directory'])
    bodies=json.loads((folder/'semantic-map.json').read_text())['bodies']
    assert not any('seatpost_' in name for name in bodies)
    checks=json.loads((folder/'validation.json').read_text())
    for kind in ('native_roundtrip','step_roundtrip'):
        assert checks[kind]['body_checks'] and all(c['closed'] and c['passed'] for c in checks[kind]['body_checks'])
