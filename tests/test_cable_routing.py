"""Contract, fabrication evidence and round trips for issue 122."""
import csv
import io
import json
import math
import os
from pathlib import Path
import subprocess
import sys

import pytest

from bikecraft import native_runtime, reference_engine
from bikecraft.assembly import AssemblyDocument
from bikecraft.solidcraft import mass_bom_csv


@pytest.fixture(params=[reference_engine.execute, native_runtime.execute], ids=['python', 'rust'])
def call(request):
    def run(op, **payload):
        reply = request.param({'contract_version': 1, 'operation': op, 'payload': payload})
        assert reply['ok'], reply
        return reply['result']
    return run


GUIDES = [{'id':'port-a','kind':'port','distance_mm':130},
          {'id':'port-b','kind':'port','distance_mm':290},
          {'id':'support','kind':'clip','distance_mm':70,'opening_mm':2}]


def example(call):
    frame = call('project.new', preset='road')['document']
    doc = call('assembly.cables', document=frame, changes={'guides':GUIDES})['document']
    a, b, _ = call('assembly.solve', document=doc)['cables']['guides']
    entry, end = a['surface_mm'], b['surface_mm']
    before = [x - (y-x)/2 for x,y in zip(entry,end)]
    after = [y + (y-x)/2 for x,y in zip(entry,end)]
    routes = [{'id':'power','purpose':'motor','routing':'mixed','internal_spans':[{'entry':'port-a','exit':'port-b'}],
               'waypoints':[before,{'guide':'port-a'},{'guide':'port-b'},after]},
              {'id':'brake','purpose':'rear_brake','routing':'internal','waypoints':[{'guide':'port-a'},{'guide':'port-b'}]},
              {'id':'line-a','routing':'external','waypoints':[{'guide':'support'},[0,30,0]]},
              {'id':'line-b','waypoints':[[0,0,0],{'guide':'support'},[0,40,10]]}]
    return call('assembly.cables', document=doc, changes={'routes':routes})['document']


def test_resolved_sections_bom_and_drill_schedule(call):
    doc = example(call)
    solved = call('assembly.solve', document=doc)
    cables = solved['cables']
    assert [s['routing'] for s in cables['routes'][0]['sections']] == ['external','internal','external']
    assert cables['routes'][0]['length_mm'] == pytest.approx(320.)
    assert [r['id'] for r in cables['drillings'][0]['routes']] == ['power','brake']
    clip = cables['guides'][2]['primitives'][0]
    assert clip['kind'] == 'extruded_outline'
    assert math.dist(clip['outline_mm'][49], clip['outline_mm'][-1]) == pytest.approx(2)
    rows = list(csv.DictReader(io.StringIO(mass_bom_csv(solved['mass_properties']))))
    parts = [r for r in rows if r['id'].startswith('cable_')]
    assert [r['id'] for r in parts] == ['cable_clip:support','cable_route:power','cable_route:brake','cable_route:line-a','cable_route:line-b']
    assert parts[0]['quantity'] == '1' and parts[0]['unit_mass_g'] == ''
    assert float(parts[1]['nominal_length_mm']) == pytest.approx(320)
    assert parts[-1]['route_status'] == 'sharp_waypoint' and parts[-1]['nominal_length_mm'] == ''
    measured = call('assembly.mass_properties', document=doc, changes={'components':{'cable_clip:support':{
        'basis':'measured','source':'scale','mass_g':9}}})['document']
    updated = call('assembly.cables',document=measured,changes={'guides':[*GUIDES[:2],{**GUIDES[2],'opening_mm':3}]})['document']
    inventory = call('assembly.solve',document=updated)['mass_properties']['inventory']
    assert next(r for r in inventory if r['id']=='cable_clip:support')['status']=='stale'


def test_legacy_round_trip(call):
    legacy = json.loads(Path('tests/fixtures/core_contract/v1/assembly_flat.json').read_text())
    edited = call('assembly.cables',document=legacy,changes={'guides':[{'id':'holder'}],
        'routes':[{'id':'old','waypoints':[[0,0,0],{'guide':'holder'}]}]})['document']
    saved = json.loads(json.dumps(edited))
    again = call('assembly.cables', document=saved, changes={})['document']
    assert again == saved
    assert not {'routing','internal_spans'} & saved['cables']['routes'][0].keys()
    assert 'opening_mm' not in saved['cables']['guides'][0]


@pytest.mark.parametrize('execute', [reference_engine.execute, native_runtime.execute])
def test_mixed_spans_cannot_silently_change_ends(execute):
    from copy import deepcopy
    raw = json.loads(Path('tests/fixtures/cable-routing.json').read_text())
    frame = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
    def edit(changes):
        return execute({'contract_version':1, 'operation':'assembly.cables', 'payload':{'document':frame,'changes':changes}})
    assert edit(raw)['ok']
    for points in ([{'guide':'port-b'},{'guide':'port-a'},[0,0,0]],
                   [[0,0,0],{'guide':'port-a'},{'guide':'port-a'},{'guide':'port-b'}],
                   [[0,0,0],{'guide':'support'},{'guide':'port-b'}]):
        invalid = deepcopy(raw)
        invalid['routes'][0]['waypoints'] = points
        assert not edit(invalid)['ok']
    raw['routes'][0]['waypoints'].insert(0,[200,100,0])
    assert edit(raw)['ok']



def test_cli_mcp_and_svg(tmp_path):
    from bikecraft.server import assembly_cables
    from bikecraft.drawing import draw_assembly
    doc = example(lambda op, **payload: native_runtime.run(op,payload))
    path = tmp_path/'cables.json'
    path.write_text(json.dumps(doc))
    cli = subprocess.run([sys.executable,'-m','bikecraft.cli','cables',str(path),'--changes','{}'],
                         capture_output=True,check=True,text=True)
    assert json.loads(cli.stdout)['cables'] == doc['cables']
    assert assembly_cables(doc, {})['document']['cables'] == doc['cables']
    sheet = native_runtime.drawing_sheet(doc, paper='a3', scale=10)['svg']
    for svg in (native_runtime.preview(doc,'side')['svg'], sheet, draw_assembly(AssemblyDocument.model_validate(doc))):
        for mark in ('data-routing="internal"', 'data-cable-schedule', '12 3 2 3', '7 4', 'port-a', 'power'):
            assert mark in svg


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
async def test_clip_and_internal_housing_cad(tmp_path):
    from bikecraft.solidcraft import build_assembly
    doc = example(lambda op, **payload: native_runtime.run(op,payload))
    doc['cables']['routes'] = [doc['cables']['routes'][1]]
    result = await build_assembly(AssemblyDocument.model_validate(doc), root=tmp_path)
    folder = Path(result['directory'])
    report = json.loads((folder/'validation.json').read_text())
    down = next(r for r in report['tube_checks'] if r['body']=='down_tube')
    assert down['cable_port_topology_passed'] and len(down['cable_ports']) == 2
    assert any(r['body']=='cables_support_1_clip' and r['passed'] for r in report['cable_checks'])
    assert any(r['body']=='cable_housing_brake_1' and r['passed'] for r in report['cable_housing']['body_checks'])
    assert all(r['passed'] and r['closed'] for r in report['step_roundtrip']['body_checks'])


def test_project_clip_preset_and_inventory_revision(call):
    doc = example(call)
    slot = 'cable_clip:support'
    preset = call('component.extract', document=doc, slot=slot, id='open-clip', name='Open clip', revision=3)
    preset = preset.get('preset', preset)
    assert preset['parameters'] == {'length_mm':12, 'width_mm':5, 'opening_mm':2}
    applied = call('component.apply', document=doc, slot=slot, preset=preset)['document']
    inventory = call('assembly.solve', document=applied)['mass_properties']['inventory']
    clip = next(row for row in inventory if row['id']==slot)
    assert (clip['preset_id'],clip['preset_revision'],clip['quantity']) == ('open-clip', 3, 1)
    assert applied['cables']['guides'][2]['distance_mm'] == 70
