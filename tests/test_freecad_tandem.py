"""Saved tandem FreeCAD export reuses the nominal SolidCraft study."""
import copy
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft.freecad_export import build_freecad
from bikecraft.freecad_plan import make_freecad_plan
from bikecraft.freecad_runtime import run_freecad_script
from bikecraft.solidcraft import compile_tandem, decode_result
from bikecraft.tandem_document import load_tandem_document

STUDY = Path('examples/tandem-study-document.json')


def fixture():
    return json.loads(STUDY.read_text())


def test_tandem_plan_exact_inventory_datums_and_unsupported_frame(tmp_path):
    source=fixture(); snapshot=copy.deepcopy(source)
    study,solved=load_tandem_document(source)
    solid=compile_tandem(study.document.model_dump(mode='json'),study.configuration)
    plan=make_freecad_plan(source)
    assert source==snapshot and plan['profile']=='nominal-planar-tandem-v1'
    names={b['name'] for b in plan['bodies']}
    assert names=={'top_tube','down_tube','head_tube','bb_shell','seat_tube',
                   'tandem_boom','tandem_stoker_seat','tandem_stoker_top',
                   'tandem_seat_stay','tandem_chain_stay','tandem_stoker_bb'}
    assert len(plan['bodies'])==11 and len(plan['datums'])==7
    graph=solved['frame_connectivity'];anchors=graph['anchors_mm']
    assert plan['datums']['bb_axis']['origin_mm']==anchors['captain_bb']
    assert plan['datums']['stoker_bb_axis']['origin_mm']==anchors['stoker_bb']
    assert plan['datums']['rear_axle']['origin_mm']==anchors['rear_axle']
    assert plan['datums']['stoker_bb_axis']['z_axis']==plan['datums']['bb_axis']['z_axis']
    for body in (b for b in plan['bodies'] if b['name'].startswith('tandem_')):
        tube=solid['geometry']['tubes'][body['name']]
        assert body['kind']=='revolution' and (body['start'],body['end'])==(tube['start'],tube['end'])
        assert 2*body['profile'][0][1]==tube['stock']['od']
        assert body['profile'][0][1]-body['profile'][-1][1]==pytest.approx(tube['profile'][0][1])
    unsupported=copy.deepcopy(source)
    from bikecraft.assembly import load_project
    unsupported['document']=load_project(json.loads(Path('examples/step-through-study.json').read_text())).model_dump(mode='json')
    unsupported['document']['geometry']['topology']['extra_tubes'][0]['end']['tube']='rear_axle'
    target=tmp_path/'unsupported.FCStd'
    with pytest.raises(ValueError,match='straight diamond or supported step-through'):
        build_freecad(unsupported,target)
    assert not target.exists() and list(tmp_path.iterdir())==[]
    existing=tmp_path/'existing.FCStd';existing.write_bytes(b'preserve')
    with pytest.raises(FileExistsError): build_freecad(source,existing)
    assert existing.read_bytes()==b'preserve'


@pytest.mark.parametrize('defect',['inventory','axis'])
def test_tandem_preflight_rejects_plan_mismatch_without_output(monkeypatch,tmp_path,defect):
    from bikecraft import solidcraft
    original=solidcraft.compile_tandem
    def changed(*args,**kwargs):
        plan=original(*args,**kwargs)
        if defect=='inventory':
            plan['commands'].append({'command':'solid.revolve','params':{'body_name':'unexpected'}})
        else:
            plan['geometry']['tubes']['tandem_stoker_bb']['end'][0] += 1
        return plan
    monkeypatch.setattr(solidcraft,'compile_tandem',changed)
    path=tmp_path/'invalid.FCStd'
    with pytest.raises(ValueError,match='inventory differs' if defect=='inventory' else 'axis differs'):
        build_freecad(fixture(),path)
    assert not path.exists() and list(tmp_path.iterdir())==[]


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1', reason='Requires a local FreeCAD Python runtime')
async def test_real_freecad_tandem_cli_mcp_and_independent_sections(tmp_path):
    document=fixture(); _,study=load_tandem_document(document)
    path=tmp_path/'tandem.FCStd'
    report=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','freecad-build',str(STUDY),str(path)],text=True,timeout=120))
    assert report['profile']=='nominal-planar-tandem-v1' and len(report['bodies'])==11 and len(report['datums'])==7
    assert report['sha256']==hashlib.sha256(path.read_bytes()).hexdigest()
    a=study['frame_connectivity']['anchors_mm'];g=document['document']['geometry']
    width,diameter=g['bb_width'],g['bb_od'];wall=(diameter-g['bb_bore'])/2 if g['bb_bore'] is not None else 2
    stoker=a['stoker_bb']; start=[stoker[0],stoker[1]-width/2,stoker[2]]; end=[stoker[0],stoker[1]+width/2,stoker[2]]
    specs=[('tandem_boom',a['captain_bb'],a['stoker_bb'],38,1),('tandem_stoker_bb',start,end,diameter,wall)]
    for name,start,end,od,thickness in specs:
        assert report['bodies'][name]['volume_mm3']==pytest.approx(math.pi*thickness*(od-thickness)*math.dist(start,end),rel=1e-6)
    assert report['datums']['bb_axis']['origin_mm']==pytest.approx(a['captain_bb'])
    assert report['datums']['stoker_bb_axis']['origin_mm']==pytest.approx(stoker)
    assert report['datums']['rear_axle']['origin_mm']==pytest.approx(a['rear_axle'])
    probe=tmp_path/'probe.py'
    probe.write_text('''import FreeCAD as App, Part, json, sys
V=App.Vector; doc=App.openDocument(sys.argv[1]); rows=[]
for name,start,end,diameter,wall in json.loads(sys.argv[2]):
    shape=doc.getObject(name).Shape; a,b=V(*start),V(*end); axis=(b-a).normalize()
    seed=V(0,1,0) if abs(axis.y)<.9 else V(1,0,0);radial=(seed-axis*seed.dot(axis)).normalize();mid=(a+b)*.5
    distances=[shape.distToShape(Part.Vertex(mid+radial*r))[0] for r in (0,diameter/2-wall/2,diameter/2+1)]
    rows.append({'valid':shape.isValid(),'solids':len(shape.Solids),'distances':distances})
print(json.dumps(rows));App.closeDocument(doc.Name)
''')
    rows=json.loads(run_freecad_script(probe,[str(path),json.dumps(specs)]).stdout)
    for row,(_,_,_,od,thickness) in zip(rows,specs,strict=True):
        assert row['valid'] and row['solids']==1
        assert row['distances']==pytest.approx([od/2-thickness,0,1],abs=1e-6)
    env={**os.environ,'BIKECRAFT_OUTPUT_DIR':str(tmp_path/'mcp')}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            result=await session.call_tool('freecad_build',{'document':document})
            assert not result.isError
            mcp=decode_result(result)
    assert mcp['profile']==report['profile'] and set(mcp['bodies'])==set(report['bodies'])
    assert mcp['document_sha256']==report['document_sha256']
