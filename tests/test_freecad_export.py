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
from bikecraft.native_runtime import run
from bikecraft.solidcraft import decode_result


FIXTURES = Path(__file__).parent / 'fixtures/core_contract/v1'


def _fixture(name):
    return json.loads((FIXTURES / f'{name}.json').read_text())


def _custom_profile_frame():
    document = _fixture('road')
    document['geometry']['tube_overrides'] = {
        'top_tube': {
            'stock_length_mm': 650, 'trim_start_mm': 25, 'reverse': True, 'roll_deg': 25,
            'source': 'FreeCAD oval witness',
            'stations': [
                dict(s_mm=s, kind='oval', width_mm=width, height_mm=height, wall_mm=wall)
                for s, width, height, wall in [(0, 38, 29, 1), (270, 40, 30, .8), (650, 42, 31, 1.2)]
            ],
        },
        'down_tube': {
            'stock_length_mm': 750, 'trim_start_mm': 15, 'source': 'FreeCAD round witness',
            'stations': [
                dict(s_mm=s, kind='round', width_mm=diameter, height_mm=diameter, wall_mm=wall)
                for s, diameter, wall in [(0, 38, 1), (300, 34, .7), (750, 36, 1.2)]
            ],
        },
    }
    return document


def _constant_fillet_frame():
    document = _fixture('road')
    document['geometry']['tube_overrides'] = {
        name: {'stock_length_mm':900, 'trim_start_mm':12, 'reverse':True, 'roll_deg':roll,
               'source':'FreeCAD constant fillet witness',
               'bends':[{'fraction':.5, 'offset_mm':25, 'radius_mm':80}],
               'stations':[dict(s_mm=s, kind=kind, width_mm=width, height_mm=height, wall_mm=.8)
                           for s in (0,900)]}
        for name, kind, width, height, roll in (
            ('top_tube','oval',26,36,-23), ('down_tube','round',36,36,37))
    }
    return document


def test_freecad_rejects_a_cut_past_the_stock():
    document = _constant_fillet_frame()
    stock = document['geometry']['tube_overrides']['top_tube']
    solved = run('frame.solve', {'document':document})
    length = solved['tubing']['top_tube']['path']['length_mm']
    # The geometry kernel can still render this sub-tolerance overrun,
    # but the analytic sweep is inconclusive outside the exact stock.
    stock['trim_start_mm'] = stock['stock_length_mm'] - length + 5e-9
    result = run('frame.solve', {'document':document})['tubing']['top_tube']
    assert result['continuous_envelope']['reason'] == 'cut_extends_past_stock'
    with pytest.raises(ValueError, match='separated planar sweep'):
        make_freecad_plan(document)


def _curved_profile_cases():
    taper = _constant_fillet_frame()
    taper['geometry']['tube_overrides']['top_tube']['stations'][1]['width_mm'] += 1
    near_round = _constant_fillet_frame()
    for station in near_round['geometry']['tube_overrides']['top_tube']['stations']:
        station['height_mm'] = 26.0000001
    return {'taper': taper, 'near_round': near_round}


@pytest.mark.parametrize('scenario', ['taper', 'near_round'])
def test_freecad_lofts_curved_profiles_the_exact_sweeps_cannot_describe(scenario):
    # #166: a taper along a bend, or an oval with no distinct major axis, is
    # lofted through the resolved planes instead of being refused.
    document = _curved_profile_cases()[scenario]
    body = next(b for b in make_freecad_plan(document)['bodies'] if b['name'] == 'top_tube')
    assert body['kind'] == 'section_loft'
    tube = run('frame.solve', {'document':document})['tubing']['top_tube']
    assert body['volume_mm3'] == tube['volume_mm3']
    assert {piece['mode'] for piece in body['pieces']} <= {'ruled', 'revolve', 'smooth'}


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
@pytest.mark.parametrize('scenario', ['taper', 'near_round'])
def test_freecad_builds_lofted_curved_profiles(tmp_path, scenario):
    document = _curved_profile_cases()[scenario]
    report = build_freecad(document, tmp_path / f'{scenario}.FCStd')
    tube = run('frame.solve', {'document':document})['tubing']['top_tube']
    assert report['bodies']['top_tube']['volume_mm3'] == pytest.approx(tube['volume_mm3'], rel=1e-3)


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
async def test_constant_custom_fillet_cli_mcp_and_reopened_roll(tmp_path):
    document = _constant_fillet_frame()
    plan = make_freecad_plan(document)
    bodies = {body['name']:body for body in plan['bodies']}
    for name, major in [('top_tube','v'), ('down_tube',None)]:
        body = bodies[name]
        assert body['kind'] == 'custom_fillet' and body['major'] == major
        assert [segment['kind'] for segment in body['segments']] == ['line','arc','line']
    source, destination = tmp_path/'project.json', tmp_path/'curved.FCStd'
    source.write_text(json.dumps(document))
    cli = json.loads(subprocess.check_output([
        sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(source), str(destination),
    ], text=True, timeout=120))
    env = {**os.environ, 'BIKECRAFT_OUTPUT_DIR':str(tmp_path/'mcp')}
    async with stdio_client(StdioServerParameters(command=sys.executable, args=['-m','bikecraft.server'],
                                                  env=env)) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            response = await session.call_tool('freecad_build', {'document':document})
            assert not response.isError, response.content
            mcp = decode_result(response)
    assert cli['bodies'] == mcp['bodies']
    solved = run('frame.solve', {'document':document, 'space':'ground'})['tubing']
    for name, diameters in [('top_tube',(26,36)), ('down_tube',(36,36))]:
        a,b = [value/2 for value in diameters]
        expected_volume = math.pi*(a*b-(a-.8)*(b-.8))*solved[name]['path']['length_mm']
        assert cli['bodies'][name]['volume_mm3'] == pytest.approx(expected_volume, abs=1e-6)

    arc = solved['top_tube']['path']['segments'][1]
    sample = next(s for s in solved['top_tube']['sections'] if arc['s0_mm'] < s['s_mm'] < arc['s1_mm'])
    probe = tmp_path/'probe.py'
    probe.write_text("""import json, sys
import FreeCAD as App
import Part
doc = App.openDocument(sys.argv[1])
shape = doc.getObject(sys.argv[2]).Shape
shape.check(True)
sample = json.loads(sys.argv[3])
origin = App.Vector(*sample['origin_mm'])
radii = []
for key in ('axis_u','axis_v'):
    ray = Part.makeLine(origin, origin + 30 * App.Vector(*sample[key]))
    radii.append(sorted((point.Point-origin).Length for point in shape.section(ray).Vertexes))
print(json.dumps(radii))
""")
    for result in (cli,mcp):
        path = Path(result['path'])
        assert result['sha256'] == hashlib.sha256(path.read_bytes()).hexdigest()
        measurements = run_freecad_script(probe, [str(path), result['bodies']['top_tube']['object'], json.dumps(sample)])
        u, v = json.loads(measurements.stdout)
        assert u == pytest.approx([12.2,13], abs=1e-7)
        assert v == pytest.approx([17.2,18], abs=1e-7)


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
async def test_constant_custom_multiple_bends_native_reopen(tmp_path):
    document = _constant_fillet_frame()
    overrides = document['geometry']['tube_overrides']
    overrides['top_tube']['bends'] = [{'fraction':.3,'offset_mm':20,'radius_mm':80},
                                     {'fraction':.65,'offset_mm':-15,'radius_mm':75}]
    monotone = overrides['down_tube']
    monotone.update(roll_deg=37, bends=[{'fraction':.3,'offset_mm':20,'radius_mm':80},
                                       {'fraction':.65,'offset_mm':25,'radius_mm':75}])
    for station in monotone['stations']:
        station.update(kind='oval', width_mm=36, height_mm=26)
    solved = run('frame.solve', {'document':document, 'space':'ground'})['tubing']
    for name, expected_sign in [('top_tube',-1), ('down_tube',1)]:
        arc_normals = [segment['normal'][1] for segment in solved[name]['path']['segments']
                       if segment['kind'] == 'arc']
        assert len(arc_normals) == 2
        assert math.copysign(1, arc_normals[0]*arc_normals[1]) == expected_sign

    source, destination = tmp_path/'project.json', tmp_path/'multiple.FCStd'
    source.write_text(json.dumps(document))
    cli = json.loads(subprocess.check_output([
        sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(source), str(destination),
    ], text=True, timeout=120))
    env = {**os.environ, 'BIKECRAFT_OUTPUT_DIR':str(tmp_path/'mcp')}
    async with stdio_client(StdioServerParameters(command=sys.executable, args=['-m','bikecraft.server'],
                                                  env=env)) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            response = await session.call_tool('freecad_build', {'document':document})
            assert not response.isError, response.content
            mcp = decode_result(response)
    assert cli['bodies'] == mcp['bodies']

    # Independent ray/ellipse formula using resolved section orientation, not
    # the contour polygon or the FreeCAD worker's ellipse construction.
    probes = {}
    for name, dims in [('top_tube',(26,36)), ('down_tube',(36,26))]:
        tube = solved[name]
        a,b = [dimension/2 for dimension in dims]
        expected = math.pi*(a*b-(a-.8)*(b-.8))*tube['path']['length_mm']
        assert cli['bodies'][name]['volume_mm3'] == pytest.approx(expected, abs=1e-6)
        probes[name] = [next(s for s in tube['sections'] if segment['s0_mm'] < s['s_mm'] < segment['s1_mm'])
                        for segment in tube['path']['segments'] if segment['kind'] == 'arc']
    probe = tmp_path/'arc_rays.py'
    probe.write_text("""import json, math, sys
import FreeCAD as App
import Part
doc = App.openDocument(sys.argv[1])
radii = {}
for name, stations in json.loads(sys.argv[2]).items():
    shape = doc.getObject(name).Shape
    assert len(shape.Solids) == 1 and shape.isClosed() and shape.isValid()
    shape.check(True)
    radii[name] = []
    for station in stations:
        origin = App.Vector(*station['origin_mm'])
        u, v = (App.Vector(*station[key]) for key in ('axis_u','axis_v'))
        for angle in (0, math.pi/4, math.pi/2):
            ray = Part.makeLine(origin, origin + 30 * (math.cos(angle)*u + math.sin(angle)*v))
            radii[name].append(sorted((point.Point-origin).Length for point in shape.section(ray).Vertexes))
print(json.dumps(radii))
""")
    result = run_freecad_script(probe, [str(destination), json.dumps(probes)])
    measured = json.loads(result.stdout)
    for name, (a,b) in [('top_tube',(13,18)), ('down_tube',(18,13))]:
        assert len(measured[name]) == 6
        for ray, angle in zip(measured[name], (0,math.pi/4,math.pi/2)*2, strict=True):
            expected = [1/math.hypot(math.cos(angle)/(a-wall), math.sin(angle)/(b-wall)) for wall in (.8,0)]
            assert ray == pytest.approx(expected, abs=1e-7)


def test_freecad_plan_declares_scope_and_uses_resolved_reference_frames():
    plan = make_freecad_plan(_fixture('road'))
    assert plan['units'] == 'mm'
    assert len(plan['bodies']) == 9
    assert plan['datums']['bb_axis']['origin_mm'] == [0, 0, 0]
    assert plan['datums']['bb_axis']['z_axis'] == [0, 1, 0]
    assert {'chainstay_left', 'chainstay_drive'} <= {
        body['name'] for body in plan['bodies'] if body['kind'] == 'bent_tube'
    }
    assembly = _fixture('assembly_flat')
    plan = make_freecad_plan(assembly)
    assert plan['profile'] == 'frame_wheels_and_front_end'
    assert len(plan['bodies']) == 27
    with pytest.raises(ValueError, match='other attached geometry'):
        make_freecad_plan({**assembly, 'seating': {}})
    legacy = _fixture('road')
    legacy['geometry']['chainstay_layout'] = 'legacy_yoke'
    with pytest.raises(ValueError, match='tubular chainstays'):
        make_freecad_plan(legacy)


def test_freecad_existing_destination_is_preserved(tmp_path):
    path = tmp_path / 'existing.FCStd'
    path.write_bytes(b'existing file')
    with pytest.raises(FileExistsError):
        build_freecad(_fixture('road'), path)
    assert path.read_bytes() == b'existing file'


def test_freecad_custom_profile_lofts_an_oval_that_changes_major_axis():
    document = _custom_profile_frame()
    document['geometry']['tube_overrides']['top_tube']['stations'][-1]['height_mm'] = 44
    body = next(b for b in make_freecad_plan(document)['bodies'] if b['name'] == 'top_tube')
    assert body['kind'] == 'section_loft'
    assert {piece['mode'] for piece in body['pieces']} == {'ruled'}
    # Each plane keeps its own axes: the larger one switches between u and v.
    outers = [plane['outer'][0] for plane in body['sections']]
    assert any(e['a'] > e['b'] for e in outers) and any(e['a'] < e['b'] for e in outers)


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_freecad_reopens_straight_custom_round_and_oval_profiles(tmp_path):
    document = _custom_profile_frame()
    plan = make_freecad_plan(document)
    bodies = {body['name']: body for body in plan['bodies']}
    assert bodies['top_tube']['kind'] == 'oval_loft'
    assert bodies['down_tube']['kind'] == 'revolution'
    report = build_freecad(document, tmp_path / 'profiles.FCStd')
    assert len(report['bodies']) == 9
    tubing = run('frame.solve', {'document': document})['tubing']
    for name in ('top_tube', 'down_tube'):
        assert report['bodies'][name]['volume_mm3'] == pytest.approx(tubing[name]['volume_mm3'], rel=1e-6)


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
async def test_real_freecad_cli_and_mcp_native_documents_and_rebuild(tmp_path):
    target = tmp_path / 'frame.FCStd'
    cli = subprocess.check_output([
        sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(FIXTURES / 'road.json'), str(target)
    ], text=True, timeout=120)
    frame = json.loads(cli)
    assert len(frame['bodies']) == 9 and len(frame['datums']) == 6
    assert frame['sha256'] == hashlib.sha256(target.read_bytes()).hexdigest()
    assert frame['bodies']['bb_shell']['bbox_mm'] == [[-20, -34, -20], [20, 34, 20]]
    document = _fixture('assembly_flat')
    env = {**os.environ, 'BIKECRAFT_OUTPUT_DIR': str(tmp_path / 'mcp')}
    async with stdio_client(StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'],
                                                  env=env)) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            result = await session.call_tool('freecad_build', {'document': document})
            assert not result.isError
            assembly = decode_result(result)
    assert len(assembly['bodies']) == 27 and len(assembly['datums']) == 6
    assert {'front_end_fork_crown', 'front_end_headset_lower', 'front_end_handlebar_right'} <= assembly['bodies'].keys()
    expected_datums = make_freecad_plan(document)['datums']
    for name, expected in expected_datums.items():
        assert assembly['datums'][name]['origin_mm'] == pytest.approx(expected['origin_mm'])
        assert assembly['datums'][name]['z_axis'] == pytest.approx(expected['z_axis'], abs=1e-8)
    assert assembly['datums']['rear_axle']['origin_mm'] != frame['datums']['rear_axle']['origin_mm']
    native = Path(assembly['path'])
    assert assembly['sha256'] == hashlib.sha256(native.read_bytes()).hexdigest()
    assert not list(tmp_path.rglob('*.step'))

    edit = tmp_path / 'edit.py'
    edit.write_text("""import json, sys
import FreeCAD as App
document = App.openDocument(sys.argv[1])
document.BBOuter.Height = 72
document.recompute()
document.saveAs(sys.argv[2])
App.closeDocument(document.Name)
document = App.openDocument(sys.argv[2])
document.recompute()
shape = document.BBShell.Shape
shape.check(True)
print(json.dumps([shape.Volume, shape.BoundBox.YMin, shape.BoundBox.YMax]))
""")
    checked = run_freecad_script(edit, [str(native), str(tmp_path / 'edited.FCStd')])
    assert json.loads(checked.stdout) == pytest.approx([math.pi * 72 * (20**2 - 18**2), -36, 36])


def test_saved_long_john_plan_matches_solidcraft_sections_and_rejects_other_profiles(tmp_path):
    import copy
    from bikecraft.bakfiets_document import load_bakfiets_document
    from bikecraft.solidcraft import compile_bakfiets
    source=json.loads(Path('examples/bakfiets-study-document.json').read_text())
    snapshot=copy.deepcopy(source)
    loaded, _ = load_bakfiets_document(source)
    solid=compile_bakfiets(loaded.document.model_dump(mode='json'),loaded.configuration,loaded.handlebar_deg)
    plan=make_freecad_plan(source)
    assert source==snapshot and plan['profile']=='nominal-long-john-v1'
    assert len(plan['bodies'])==16 and len(plan['datums'])==6
    expected={'bakfiets_'+x for x in ('front_head','upper_boom','lower_boom','input_arm','output_arm','tie_rod','fork_proxy')}
    assert {b['name'] for b in plan['bodies'] if b['name'].startswith('bakfiets_')}==expected
    for body in (b for b in plan['bodies'] if b['name'] in expected):
        tube=solid['geometry']['tubes'][body['name']]
        assert body['kind']=='revolution' and body['start']==tube['start'] and body['end']==tube['end']
        assert body['profile'][0][1]*2==tube['stock']['od']
        assert body['profile'][0][1]-body['profile'][-1][1]==pytest.approx(tube['profile'][0][1])
    bucket=json.loads(Path('examples/bakfiets-bucket-study-document.json').read_text())
    bucket_plan=make_freecad_plan(bucket)
    assert bucket_plan['profile']=='nominal-long-john-bucket-v1'
    assert len(bucket_plan['bodies'])==17
    bucket_body=next(body for body in bucket_plan['bodies'] if body['name']=='bakfiets_bucket')
    assert bucket_body['kind']=='open_bucket'
    bucket_loaded,_=load_bakfiets_document(bucket)
    bucket_solid=compile_bakfiets(bucket_loaded.document.model_dump(mode='json'),bucket_loaded.configuration,
                                 bucket_loaded.handlebar_deg,bucket_loaded.bucket_wall_mm)['bakfiets_bucket']
    assert bucket_body['min_mm']==bucket_solid['min_mm']
    assert bucket_body['max_mm']==bucket_solid['max_mm']
    assert bucket_body['wall_mm']==bucket_solid['wall_mm']==5
    assert 'bakfiets_bucket' not in {body['name'] for body in plan['bodies']}
    unreachable=copy.deepcopy(source)
    unreachable['configuration'].update(handlebar_arm_mm=150,fork_arm_mm=25)
    unreachable['handlebar_deg']=65
    with pytest.raises(ValueError,match='unreachable or singular'):
        build_freecad(unreachable,tmp_path/'unreachable.FCStd')
    assert list(tmp_path.iterdir())==[]


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1', reason='Requires a local FreeCAD Python runtime')
async def test_real_freecad_long_john_cli_mcp_and_independent_bodies(tmp_path):
    import math
    from bikecraft.bakfiets_document import load_bakfiets_document
    source=Path('examples/bakfiets-study-document.json')
    document=json.loads(source.read_text())
    _,study=load_bakfiets_document(document)
    path=tmp_path/'cargo.FCStd'
    report=json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','freecad-build',str(source),str(path)],text=True,timeout=120))
    assert report['profile']=='nominal-long-john-v1' and len(report['bodies'])==16
    assert len(report['datums'])==6 and report['sha256']==hashlib.sha256(path.read_bytes()).hexdigest()
    anchors=study['frame_connectivity']['anchors_mm']
    specs=[('bakfiets_upper_boom',anchors['middle_top'],anchors['front_top'],38,1.2),
           ('bakfiets_tie_rod',study['input_pin_mm'],study['pose']['fork_pin_mm'],12,1)]
    for name,start,end,diameter,wall in specs:
        length=math.dist(start,end)
        assert report['bodies'][name]['volume_mm3']==pytest.approx(math.pi*wall*(diameter-wall)*length,rel=1e-6)
    probe=tmp_path/'independent.py'
    probe.write_text('''import FreeCAD as App, Part, json, sys, math
V=App.Vector
doc=App.openDocument(sys.argv[1]); rows=[]
for name,start,end,diameter,wall in json.loads(sys.argv[2]):
    shape=doc.getObject(name).Shape
    a,b=V(*start),V(*end);axis=(b-a).normalize();seed=V(0,1,0) if abs(axis.y)<.9 else V(1,0,0)
    radial=(seed-axis*seed.dot(axis)).normalize();mid=(a+b)*.5
    distances=[shape.distToShape(Part.Vertex(mid+radial*r))[0] for r in (0,diameter/2-wall/2,diameter/2+1)]
    rows.append({'name':name,'valid':shape.isValid(),'solids':len(shape.Solids),'distances':distances})
print(json.dumps(rows));App.closeDocument(doc.Name)
''')
    checked=json.loads(run_freecad_script(probe,[str(path),json.dumps(specs)]).stdout)
    for row,(_,_,_,_,wall) in zip(checked,specs,strict=True):
        assert row['valid'] and row['solids']==1
        assert row['distances']==pytest.approx([(38 if row['name'].endswith('upper_boom') else 12)/2-wall,0,1],abs=1e-6)
    env={**os.environ,'BIKECRAFT_OUTPUT_DIR':str(tmp_path/'mcp')}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            result=await session.call_tool('freecad_build',{'document':document})
            assert not result.isError
            mcp=decode_result(result)
    assert mcp['profile']==report['profile'] and set(mcp['bodies'])==set(report['bodies'])
    assert mcp['document_sha256']==report['document_sha256']


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_freecad_bucket_two_poses_fcstd_step_and_open_body(tmp_path):
    import copy
    from bikecraft.freecad_export import build_freecad_step

    source = json.loads(Path('examples/bakfiets-bucket-study-document.json').read_text())
    zero = copy.deepcopy(source)
    zero['handlebar_deg'] = 0
    bucket_by_pose = {}
    for angle, document in ((0, zero), (32, source)):
        native = build_freecad(document, tmp_path / f'bucket-{angle}.FCStd')
        assert native['profile'] == 'nominal-long-john-bucket-v1'
        assert len(native['bodies']) == 17
        bucket = native['bodies']['bakfiets_bucket']
        # The bucket sits at the neutral envelope, independent of the pose.
        lower, upper = bucket['bbox_mm']
        l, w, h = [b - a for a, b in zip(lower, upper)]
        wall = document['bucket_wall_mm']
        outer = l * w * h
        expected = outer - (l - 2 * wall) * (w - 2 * wall) * (h - wall)
        assert bucket['volume_mm3'] == pytest.approx(expected, rel=1e-9)
        assert bucket['volume_mm3'] < outer
        probe = tmp_path / 'bucket_probe.py'
        probe.write_text("""import FreeCAD as App, json, sys
from FreeCAD import Vector
doc=App.openDocument(sys.argv[1])
shape=doc.getObject('bakfiets_bucket').Shape
lo,hi,wall=json.loads(sys.argv[2]); x,y,z=lo; X,Y,Z=hi
cx,cy=(x+X)/2,(y+Y)/2
points=[[x+wall/2,cy,(z+Z)/2],[X-wall/2,cy,(z+Z)/2],
        [cx,y+wall/2,(z+Z)/2],[cx,Y-wall/2,(z+Z)/2],
        [cx,cy,z+wall/2],[cx,cy,(z+Z)/2],[cx,cy,Z+1]]
print(json.dumps({'solids':len(shape.Solids),'closed':shape.isClosed(),
 'valid':shape.isValid(),'probes':[shape.isInside(Vector(*p),1e-7,False) for p in points]}))
App.closeDocument(doc.Name)
""")
        checked = json.loads(run_freecad_script(
            probe, [str(tmp_path / f'bucket-{angle}.FCStd'),
                    json.dumps([lower, upper, wall])]).stdout)
        assert checked['solids'] == 1 and checked['closed'] and checked['valid']
        assert checked['probes'] == [True, True, True, True, True, False, False]
        step = build_freecad_step(document, tmp_path / f'bucket-{angle}.step')
        assert step['solid_count'] == 17 and step['validated_bodies'] == 17
        assert step['matching'] == 'geometry_multiset'
        bucket_by_pose[angle] = bucket
    assert bucket_by_pose[0]['volume_mm3'] == pytest.approx(bucket_by_pose[32]['volume_mm3'])
    assert all(abs(a - b) < 1e-7 for first, second in zip(bucket_by_pose[0]['bbox_mm'],
                                                          bucket_by_pose[32]['bbox_mm'])
               for a, b in zip(first, second))

    plain = json.loads(Path('examples/bakfiets-study-document.json').read_text())
    compatible = build_freecad(plain, tmp_path / 'plain.FCStd')
    assert compatible['profile'] == 'nominal-long-john-v1'
    assert len(compatible['bodies']) == 16
    assert 'bakfiets_bucket' not in compatible['bodies']
