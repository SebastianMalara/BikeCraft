import json
import os
from pathlib import Path
import subprocess
import sys

import pytest
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from bikecraft import native_runtime, reference_engine
from bikecraft.accessories import dot
from bikecraft.geometry import sub
from bikecraft.solidcraft import decode_result


@pytest.fixture(params=[reference_engine.execute, native_runtime.execute], ids=['reference', 'native'])
def core(request):
    def call(operation, payload, error=None):
        response = request.param({'contract_version': 1, 'operation': operation, 'payload': payload})
        if error:
            assert not response['ok'] and error in response['errors'][0]['message'], response
        else:
            assert response['ok'], response
            return response['result']
    return call


def edit(core, document, changes, error=None):
    payload = {'document': document, 'changes': changes}
    if error is not None:
        return core('assembly.cargo', payload, error)
    return core('assembly.cargo', payload)['document']


def solve(core, document):
    return core('assembly.solve', {'document': document})


def test_generated_bag_clearance(core):
    frame = core('project.new', {'preset':'road'})['document']
    document = edit(core, frame, {'frame_bag':{}})
    bag = solve(core, document)['cargo']['frame_bag']
    row = bag['clearance']['down_tube']
    assert row['basis'] == 'finite_cylinder'
    assert row['lower_mm'] <= 12 <= row['upper_mm']
    assert all(value['status'] == 'separated' for value in bag['clearance'].values())
    assert bag['placement'] == 'inside_reference'
    lowered = edit(core, document, {'frame_bag':{'offset_z_mm':-24}})
    assert solve(core, lowered)['cargo']['frame_bag']['clearance']['down_tube']['status'] == 'overlap'
    changed = core('project.geometry', {'document': document, 'changes':{'reach':410}})['document']
    after = solve(core, changed)['cargo']['frame_bag']
    assert after['primitives'][0]['outline_mm'] != bag['primitives'][0]['outline_mm']
    assert changed['cargo'] == document['cargo']


def outline_area(outline):
    return abs(sum(x1 * z2 - x2 * z1 for (x1, z1), (x2, z2)
                   in zip(outline, outline[1:] + outline[:1]))) / 2


def test_generated_bag_area_is_an_area_ratio_after_inset(core):
    frame = core('project.new', {'preset':'road'})['document']
    full = edit(core, frame, {'frame_bag':{'gap_mm':14, 'width_mm':67}})
    assert 'area_percent' not in full['cargo']['frame_bag']
    full_bag = solve(core, full)['cargo']['frame_bag']
    source = full_bag['primitives'][0]['outline_mm']
    scaled = edit(core, full, {'frame_bag':{'area_percent':75, 'offset_x_mm':10, 'offset_z_mm':-4}})
    bag = solve(core, scaled)['cargo']['frame_bag']
    outline = bag['primitives'][0]['outline_mm']
    assert bag['available_side_area_mm2'] == pytest.approx(outline_area(source))
    assert bag['side_area_mm2'] == pytest.approx(outline_area(outline))
    assert outline_area(outline) / outline_area(source) == pytest.approx(.75)
    assert bag['generated_side_area_percent'] == pytest.approx(75)
    assert bag['primitives'][0]['height_mm'] == 67
    changed = core('project.geometry', {'document':scaled, 'changes':{'reach':410}})['document']
    changed_bag = solve(core, changed)['cargo']['frame_bag']
    assert changed_bag['available_side_area_mm2'] != pytest.approx(bag['available_side_area_mm2'])
    assert changed_bag['generated_side_area_percent'] == pytest.approx(75)
    triangle = [[75,145],[145,275],[-10,280]]
    edit(core, scaled, {'frame_bag':{'outline_mm':triangle}}, error='cannot use an area percentage')
    custom = edit(core, scaled, {'frame_bag':{'outline_mm':triangle, 'area_percent':None}})
    custom_bag = solve(core, custom)['cargo']['frame_bag']
    assert custom_bag['generated_side_area_percent'] is None
    assert custom_bag['available_side_area_mm2'] is None
    assert custom_bag['side_area_mm2'] == pytest.approx(outline_area(triangle))
    reset = edit(core, scaled, {'frame_bag':{'area_percent':None, 'offset_x_mm':0, 'offset_z_mm':0}})
    assert reset == full
    assert solve(core, reset)['cargo']['frame_bag'] == full_bag


@pytest.mark.asyncio
async def test_frame_bag_area_in_cli_and_mcp():
    fixture = Path(__file__).parent / 'fixtures/core_contract/v1/road.json'
    document = json.loads(fixture.read_text())
    changes = {'frame_bag':{'area_percent':80}}
    cli = subprocess.check_output([sys.executable,'-m','bikecraft.cli','cargo',str(fixture),
                                   '--changes',json.dumps(changes)])
    expected = json.loads(cli)
    expected_bag = native_runtime.run('assembly.solve', {'document':expected})['cargo']['frame_bag']
    server = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=os.environ.copy())
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            result = await session.call_tool('assembly_cargo', {'document':document,'changes':changes})
            assert not result.isError
            actual = decode_result(result)
    assert actual['document'] == expected
    assert actual['cargo']['frame_bag'] == expected_bag
    assert expected_bag['generated_side_area_percent'] == pytest.approx(80)


def test_custom_bag_and_bottles(core):
    frame = core('project.new', {'preset':'road'})['document']
    frame = core('assembly.accessories', {'document':frame, 'mounts':[{'id':'main','tube':'down_tube'}]})['document']
    outline = [[75,145],[145,275],[-10,280]]
    document = edit(core, frame, {'frame_bag':{'outline_mm':outline}})
    bag = solve(core, document)['cargo']['frame_bag']
    assert bag['outline_basis'] == 'custom'
    assert bag['primitives'][0]['outline_mm'] == outline
    assert 'main_bottle' in bag['clearance']
    assert bag['clearance']['main_bottle']['status'] == 'overlap'
    edited = edit(core, document, {'frame_bag':{'offset_x_mm':-300}})
    assert solve(core, edited)['cargo']['frame_bag']['placement'] == 'extends_beyond_reference'
    edit(core, document, {'frame_bag':{'outline_mm':[[0,0],[5,5],[5,0],[0,5]]}}, error='strictly convex')
    reset = edit(core, document, {'frame_bag':{'outline_mm':None}})
    assert solve(core, reset)['cargo']['frame_bag']['outline_basis'] == 'generated'


def test_rack_load_coverage_and_dependency(core):
    frame = core('project.new', {'preset':'road'})['document']
    edit(core, frame, {'rack_load':{}}, error='requires a configured rear rack')
    rack = core('assembly.rack', {'document':frame,'changes':{'deck_pitch_deg':8}})['document']
    rack = core('assembly.fenders', {'document':rack,'changes':{'rear':{}}})['document']
    doc = edit(core, rack, {'rack_load':{'length_mm':200,'width_mm':100,'offset_mm':100}})
    result = solve(core, doc)
    load = result['cargo']['rack_load']
    assert load['support'] == 'overhang'
    assert load['deck_coverage_fraction'] == pytest.approx(.75)
    assert set(load['clearance']) == {'rear_fender','rear_tire'}
    box = load['primitives'][0]
    deck = result['rack']['primitives'][0]
    delta = sub(box['center_mm'], deck['center_mm'])
    assert dot(delta, deck['z_axis']) == pytest.approx((6+120)/2)
    assert dot(delta, deck['x_axis']) == pytest.approx(100)
    core('assembly.rack', {'document':doc,'changes':None}, error='requires a configured rear rack')
    off = edit(core, doc, {'rack_load':{'offset_mm':350}})
    assert solve(core, off)['cargo']['rack_load']['support'] == 'no_contact'
    assert 'cargo' not in edit(core, off, {'rack_load':None})
    low_rack = core('assembly.rack', {'document':rack,'changes':{'deck_pitch_deg':0,'deck_height_mm':342}})['document']
    low_load = edit(core, low_rack, {'rack_load':{}})
    clearance = solve(core, low_load)['cargo']['rack_load']['clearance']
    assert clearance['rear_tire']['status'] == 'separated'
    assert clearance['rear_fender']['status'] == 'overlap'



def test_curved_stock_reports_bounded_sections(core):
    frame = core('project.new', {'preset':'gravel'})['document']
    frame = core('project.geometry', {'document':frame, 'changes':{'seat_bend_offset':16}})['document']
    document = edit(core, frame, {'frame_bag':{}})
    seat = solve(core, document)['cargo']['frame_bag']['clearance']['seat_tube']
    assert seat['basis'] == 'section_envelope'
    assert seat['lower_mm'] < seat['upper_mm']


def test_pannier_mount_symmetry_and_dependency(core):
    frame = core('project.new', {'preset':'road'})['document']
    edit(core, frame, {'pannier_left':{}}, error='requires a configured rear rack')
    rack = core('assembly.rack', {'document':frame, 'changes':{'deck_pitch_deg':12}})['document']
    rack = core('assembly.fenders', {'document':rack, 'changes':{'rear':{}}})['document']
    doc = edit(core, rack, {'pannier_left':{}, 'pannier_right':{}})
    result = solve(core, doc)
    left, right = (result['cargo'][f'pannier_{side}'] for side in ('left','right'))
    assert left['inner_y_mm'] == -right['inner_y_mm'] == 74.5
    assert set(left['clearance']) == {'rear_tire','rear_fender'}
    assert left['shoe_sweep'] == right['shoe_sweep'] == {'status':'not_evaluated','basis':'missing_shoe'}
    left_box = left['primitives'][0]
    right_box = right['primitives'][0]
    x, y, z = left_box['center_mm']
    assert right_box['center_mm'] == pytest.approx([x,-y,z])
    deck = result['rack']['primitives'][0]
    delta = sub(left_box['center_mm'], deck['center_mm'])
    assert dot(delta, deck['x_axis']) == pytest.approx(-15)
    assert dot(delta, deck['z_axis']) == pytest.approx(3 - 25 - 150)
    core('assembly.rack', {'document':doc, 'changes':None}, error='requires a configured rear rack')
    remaining = edit(core, doc, {'pannier_left':None})
    assert 'pannier_left' not in remaining['cargo']
    assert remaining['cargo']['pannier_right'] == doc['cargo']['pannier_right']
    packed = edit(core, doc, {'rack_load':{}, 'pannier_right':{'drop_mm':-35, 'rail_gap_mm':-30}})
    bag = solve(core, packed)['cargo']['pannier_right']
    assert bag['clearance']['rack_load']['status'] == 'overlap'


def test_pannier_full_crank_sweep_and_phase_invariance(core):
    from bikecraft.cargo import box_distance
    from bikecraft.steering import prism_clearance

    frame = core('project.new', {'preset':'road'})['document']
    rack = core('assembly.rack', {'document':frame, 'changes':{}})['document']
    drive = core('assembly.drivetrain', {'document':rack, 'changes':{
        'crank_length_mm':170, 'q_factor_mm':150, 'pedal_fit':{'right':{'length_mm':280,'width_mm':98}}}})['document']
    doc = edit(core, drive, {'pannier_right':{'offset_mm':65},'pannier_left':{}})
    solved = solve(core, doc)
    right = solved['cargo']['pannier_right']
    result = right['shoe_sweep']
    assert solved['cargo']['pannier_left']['shoe_sweep']['status'] == 'not_evaluated'
    assert result['status'] == 'overlap'
    assert 100 < result['witness_angle_deg'] < 190 and result['upper_mm'] < 0
    box = right['primitives'][0]
    axes = [box[f'{axis}_axis'] for axis in 'xyz']
    shoe = next(p for p in solved['drivetrain']['primitives'] if p['id'] == 'shoe_right')
    at_zero = prism_clearance(shoe, lambda p: box_distance(p, box['center_mm'], axes, box['dimensions_mm']), .5)
    assert at_zero['status'] == 'separated'

    moved_crank = core('assembly.drivetrain', {'document':doc, 'changes':{'crank_phase_deg':175}})['document']
    after = solve(core, moved_crank)['cargo']['pannier_right']['shoe_sweep']
    assert after['status'] == result['status']
    for key in ('lower_mm','upper_mm','witness_angle_deg'):
        assert after[key] == pytest.approx(result[key], abs=1e-6)
    moved_bag = edit(core, doc, {'pannier_right':{'rail_gap_mm':120}})
    positive = solve(core, moved_bag)['cargo']['pannier_right']['shoe_sweep']
    assert positive['status'] == 'separated' and positive['lower_mm'] > 0


@pytest.mark.asyncio
@pytest.mark.skipif(os.environ.get('BIKECRAFT_INTEGRATION') != '1', reason='Requires installed SolidCraft')
async def test_cargo_solidcraft_and_step(tmp_path):
    from bikecraft.assembly import AssemblyDocument
    from bikecraft.solidcraft import build_assembly

    frame = native_runtime.run('project.new', {'preset':'road'})['document']
    frame = native_runtime.run('assembly.rack', {'document':frame, 'changes':{'deck_pitch_deg':7}})['document']
    full = edit(native_runtime.run, frame, {'frame_bag':{}})
    outline = native_runtime.preview(full)['cargo']['frame_bag']['primitives'][0]['outline_mm']
    doc = edit(native_runtime.run, full, {'frame_bag':{'area_percent':75},'rack_load':{},
                                           'pannier_left':{},'pannier_right':{}})
    for view in ('side','top'):
        svg = native_runtime.preview(doc, view)['svg']
        assert all(f'data-cargo="{part}"' in svg for part in ('frame_bag','rack_load','pannier_left','pannier_right'))
    result = await build_assembly(AssemblyDocument.model_validate(doc), root=tmp_path)
    folder = Path(result['directory'])
    checks = json.loads((folder / 'validation.json').read_text())
    assert {c['body'] for c in checks['cargo_checks']} == {'cargo_frame_bag','cargo_rack_load','cargo_pannier_left','cargo_pannier_right'}
    assert all(row['passed'] for row in checks['cargo_checks'])
    bag = next(row for row in checks['cargo_checks'] if row['body'] == 'cargo_frame_bag')
    assert bag['expected_volume_mm3'] == pytest.approx(outline_area(outline) * .75 * 64, rel=1e-9)
    assert bag['relative_volume_error'] < 1e-6
    assert all(row['passed'] and row['closed'] for row in checks['step_roundtrip']['body_checks'])


@pytest.mark.asyncio
async def test_saved_frame_bag_template_has_physical_scale_and_matches_cli_and_mcp(tmp_path):
    from xml.etree import ElementTree

    frame = native_runtime.run('project.new', {'preset': 'road'})['document']
    document = native_runtime.run('assembly.cargo', {'document':frame, 'changes':{'frame_bag':{
        'outline_mm': [[0, 240], [250, 240], [250, 340], [0, 340]],
        'offset_x_mm': 9.25, 'offset_z_mm': -2.5, 'width_mm': 67.5,
    }}})['document']
    result = native_runtime.run('project.frame_bag_template', {'document':document})
    root = ElementTree.fromstring(result['svg'])
    namespace = {'s':'http://www.w3.org/2000/svg'}
    _, _, width, height = map(float, root.attrib['viewBox'].split())
    assert (float(root.attrib['width'].removesuffix('mm')), float(root.attrib['height'].removesuffix('mm'))) == (width, height)
    assert (result['width_mm'], result['height_mm'], result['bag_width_mm']) == (width, height, 67.5)
    outline = root.find("s:polygon[@id='frame-bag-outline']", namespace)
    assert [tuple(map(float, point.split(','))) for point in outline.attrib['points'].split()] == [
        (9.25, -237.5), (259.25, -237.5), (259.25, -337.5), (9.25, -337.5),
    ]
    assert root.find("s:path[@id='bb-datum']", namespace).attrib['d'] == 'M -4 0 H 4 M 0 -4 V 4'
    assert ' h 100 ' in root.find("s:path[@id='scale-check']", namespace).attrib['d']
    assert result['outline_basis'] == 'custom'
    assert result['scope'] == 'nominal_outline'
    with pytest.raises(native_runtime.NativeCoreError, match='Add a frame bag'):
        native_runtime.run('project.frame_bag_template', {'document':frame})

    source = tmp_path / 'bag.json'
    source.write_text(json.dumps(document))
    cli = [sys.executable, '-m', 'bikecraft.cli', 'frame-bag-template', str(source)]
    assert subprocess.check_output(cli, text=True).rstrip() == result['svg']
    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(parameters) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        response = await session.call_tool('frame_bag_template', {'document':document})
        assert not response.isError and decode_result(response) == result

@pytest.mark.asyncio
async def test_frame_bag_pdf_is_vector_custom_page_shared_by_cli_mcp(tmp_path):
    import base64
    import re
    for name in ('road','gravel'):
        frame=native_runtime.run('project.new',{'preset':name})['document']
        document=native_runtime.run('assembly.cargo',{'document':frame,'changes':{'frame_bag':{}}})['document']
        svg=native_runtime.run('project.frame_bag_template',{'document':document})
        result=native_runtime.run('studio.frame_bag_pdf',{'document':document})
        pdf=base64.b64decode(result['content_base64'],validate=True)
        assert pdf.startswith(b'%PDF-') and b'/Subtype /Image' not in pdf
        box=re.search(rb'/MediaBox\s*\[\s*0\s+0\s+([0-9.]+)\s+([0-9.]+)\s*\]',pdf)
        assert box
        assert [float(x)*25.4/72 for x in box.groups()]==pytest.approx([svg['width_mm'],svg['height_mm']],abs=0.01)
        assert result['scope']=='nominal_outline'
    source=tmp_path/'bag.json';source.write_text(json.dumps(document))
    output=subprocess.check_output([sys.executable,'-m','bikecraft.cli','frame-bag-template',str(source),'--format','pdf'])
    assert output==pdf
    env={**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    async with stdio_client(StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        response=await session.call_tool('frame_bag_template_pdf',{'document':document})
        assert not response.isError and decode_result(response)==result
        tiled = native_runtime.run('studio.frame_bag_pdf', {'document': document, 'paper': 'a4'})
        response = await session.call_tool('frame_bag_template_pdf', {'document': document, 'paper': 'a4'})
        assert not response.isError and decode_result(response) == tiled
    a4_pdf = base64.b64decode(tiled['content_base64'], validate=True)
    assert b'/Subtype /Image' not in a4_pdf
    assert tiled['pages'] == tiled['rows'] * tiled['columns'] > 1
    assert [tiled['width_mm'], tiled['height_mm'], tiled['overlap_mm']] == [210, 297, 10]
    boxes = re.findall(rb'/MediaBox\s*\[\s*0\s+0\s+([0-9.]+)\s+([0-9.]+)\s*\]', a4_pdf)
    assert len(boxes) == tiled['pages']
    for box in boxes:
        assert [float(x) * 25.4 / 72 for x in box] == pytest.approx([210, 297], abs=0.01)
    cli = [sys.executable, '-m', 'bikecraft.cli', 'frame-bag-template', str(source), '--format', 'pdf-a4']
    assert subprocess.check_output(cli) == a4_pdf
    with pytest.raises(native_runtime.NativeCoreError, match='Expected full or a4'):
        native_runtime.run('studio.frame_bag_pdf', {'document': document, 'paper': 'letter'})
    too_large=native_runtime.run('assembly.cargo',{'document':frame,'changes':{'frame_bag':{
        'outline_mm':[[-1100,100],[1100,100],[1100,200],[-1100,200]]}}})['document']
    assert native_runtime.run('project.frame_bag_template',{'document':too_large})['width_mm']>2000
    with pytest.raises(native_runtime.NativeCoreError,match='between 100 and 2000'):
        native_runtime.run('studio.frame_bag_pdf',{'document':too_large})


def raster_bag_pdf(poppler, path, page, output):
    subprocess.run(
        [poppler, '-f', str(page), '-l', str(page), '-r', '254', '-gray',
         '-singlefile', str(path), str(output)],
        check=True, capture_output=True, timeout=30,
    )
    with output.with_suffix('.pgm').open('rb') as stream:
        assert stream.readline().strip() == b'P5'
        width, height = map(int, stream.readline().split())
        assert stream.readline().strip() == b'255'
        return width, height, stream.read()


def assert_bag_ruler(width, height, pixels, bottom_margin_mm):
    runs = []
    ruler_y = height - 10 * bottom_margin_mm
    for y in range(ruler_y - 4, ruler_y + 5):
        row = pixels[y * width:(y + 1) * width]
        start = None
        for x, value in enumerate(row + bytes([255])):
            if value < 100 and start is None:
                start = x
            elif value >= 100 and start is not None:
                runs.append(x - start)
                start = None
    assert any(997 <= run <= 1004 for run in runs)


@pytest.mark.parametrize('paper', ['full', 'a4'])
def test_frame_bag_pdf_scale_and_seams_independent_poppler(tmp_path, paper):
    import base64
    import shutil
    poppler = shutil.which('pdftoppm')
    if not poppler:
        pytest.skip('Poppler is not installed')
    frame = native_runtime.run('project.new', {'preset': 'road'})['document']
    document = native_runtime.run(
        'assembly.cargo', {'document': frame, 'changes': {'frame_bag': {'area_percent': 77}}},
    )['document']
    result = native_runtime.run('studio.frame_bag_pdf', {'document': document, 'paper': paper})
    path = tmp_path / 'bag.pdf'
    path.write_bytes(base64.b64decode(result['content_base64'], validate=True))
    first = raster_bag_pdf(poppler, path, 1, tmp_path / 'first')
    assert first[:2] == pytest.approx([result['width_mm'] * 10, result['height_mm'] * 10], abs=2)
    assert_bag_ruler(*first, 7 if paper == 'a4' else 15)
    if paper == 'a4':
        assert result['columns'] > 1 and result['rows'] > 1
        # At 254 dpi, 1 mm is 10 px. Insets skip antialiasing at the clip
        # edges and threshold 70 excludes the gray registration crosses.
        for page, shift, xs, ys in [
            (2, (1760, 0), range(122, 218), range(122, 2848)),
            (result['columns'] + 1, (0, 2630), range(122, 1978), range(122, 218)),
        ]:
            adjacent = raster_bag_pdf(poppler, path, page, tmp_path / 'adjacent')
            assert adjacent[:2] == first[:2]
            assert_bag_ruler(*adjacent, 7)
            width = first[0]
            dx, dy = shift
            common = mismatched = 0
            for y in ys:
                for x in xs:
                    left = first[2][(y + dy) * width + x + dx] < 70
                    right = adjacent[2][y * width + x] < 70
                    common += left and right
                    mismatched += left != right
            assert common > 50
            assert mismatched <= max(10, common // 20)
