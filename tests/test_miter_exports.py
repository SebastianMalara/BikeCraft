"""Physical sheet sizes, shared curve coordinates and export boundaries."""
import base64
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.solidcraft import decode_result


ROAD = Path('tests/fixtures/core_contract/v1/road.json')
MM_PER_POINT = 25.4 / 72.


def study(document, fmt, **options):
    return native_runtime.run('frame.miter', {
        'document':document, 'joint':'top_head', 'template_format':fmt, **options,
    })


def decode(report):
    return base64.b64decode(report['template_export']['content_base64'], validate=True)


def pdf_sizes(data):
    boxes = re.findall(rb'/MediaBox\s*\[\s*0\s+0\s+([0-9.]+)\s+([0-9.]+)\s*\]', data)
    return [tuple(float(v) * MM_PER_POINT for v in box) for box in boxes]


def dxf_polylines(data):
    tokens = data.decode('ascii').splitlines()
    tags = list(zip(tokens[::2], tokens[1::2], strict=True))
    starts = [i for i, tag in enumerate(tags) if tag == ('0','LWPOLYLINE')]
    for start in starts:
        body = tags[start+1:next(i for i in range(start+1,len(tags)) if tags[i][0] == '0')]
        header = dict(body)
        xs = [float(value) for code,value in body if code == '10']
        ys = [float(value) for code,value in body if code == '20']
        assert len(xs) == len(ys) == int(header['90']) and header['70'] == '0'
        yield header['8'], list(zip(xs,ys,strict=True))


@pytest.mark.parametrize('paper,size', [('a4',(210,297)), ('a3',(297,420)), ('letter',(215.9,279.4))])
def test_pdf_page_size_ruler_and_print_preferences(paper,size):
    report = study(json.loads(ROAD.read_text()), 'pdf', paper=paper)
    template = report['template_export']
    data = decode(report)
    assert template['pages'] == 1 and template['paper'] == paper
    assert data.startswith(b'%PDF-1.7') and b'/PrintScaling /None' in data
    assert pdf_sizes(data)[0] == pytest.approx(size,abs=.001)
    horizontal = re.findall(rb'([0-9.]+) ([0-9.]+) m\s+([0-9.]+) \2 l',data)
    assert any(abs((float(end) - float(start)) * MM_PER_POINT - 100) < .001
               for start,_,end in horizontal)


def test_large_profile_tiles_without_changing_scale():
    document = json.loads(ROAD.read_text())
    document['geometry'].update(head_od=89,top_joint_inset=42,tube_overrides={
        'top_tube':{'source':'Wide test stock','stock_length_mm':680,'stations':[
            {'s_mm':s,'kind':'round','width_mm':72,'height_mm':72,'wall_mm':1} for s in (0,680)
        ]},
    })
    report = study(document,'pdf')
    template = report['template_export']
    data = decode(report)
    assert [template[k] for k in ('pages','tile_columns','tile_rows','overlap_mm')] == [2,2,1,15]
    for size in pdf_sizes(data):
        assert size == pytest.approx((210,297),abs=.001)
    assert len(pdf_sizes(data)) == 2
    assert b'Foglio 1/2' in data and b'Foglio 2/2' in data
    assert b'171,0' in data
    assert study(document,'pdf',paper='a3')['template_export']['pages'] == 1


def test_dxf_metric_layers_and_exact_sample_coordinates():
    report = study(json.loads(ROAD.read_text()), 'dxf')
    data = decode(report)
    assert b'\n$INSUNITS\n70\n4\n' in data
    assert b'\nTABLE\n2\nLAYER\n5\n1\n' in data
    assert report['template_export']['units'] == 'mm'
    lines = list(dxf_polylines(data))
    for key,(layer,path) in zip(('outer','inner'),lines[:2],strict=True):
        assert layer == key.upper()
        assert len(path) == 721
        for (x,y),row in zip(path,report['samples'],strict=True):
            assert x == pytest.approx(row['wrap_mm'],abs=.000001)
            assert y == pytest.approx(-row[key]['axial_mm'],abs=.000001)
    assert len([line for layer,line in lines if layer == 'CLOCK']) == 5
    ruler = next(path for layer,path in lines if layer == 'SCALE')
    assert ruler[1][0] - ruler[0][0] == 100.


def test_export_rejects_invalid_paper_and_omits_incomplete_template():
    document = json.loads(ROAD.read_text())
    for fmt,opts in [('png',{}), ('dxf',{'paper':'a4'}), ('pdf',{'paper':'tabloid'})]:
        with pytest.raises(native_runtime.NativeCoreError):
            study(document,fmt,**opts)
    assert study(document,'pdf',paper=None)['template_export']['paper'] == 'a4'
    for fmt in ('pdf','dxf'):
        assert study(document,fmt,head_diameters_mm=[30,30])['template_export'] is None


def test_cli_writes_pdf_and_dxf_bytes():
    base = [sys.executable,'-m','bikecraft.cli','miter',str(ROAD),'top_head','--format']
    pdf = subprocess.check_output([*base,'pdf','--paper','letter'])
    assert pdf_sizes(pdf)[0] == pytest.approx((215.9,279.4),abs=.001)
    dxf = subprocess.check_output([*base,'dxf'])
    assert next(dxf_polylines(dxf))[0] == 'OUTER'


def test_oval_clock_and_perimeter_are_shared_by_svg_pdf_and_dxf():
    document = json.loads(ROAD.with_name('oval_miter.json').read_text())
    pdf = study(document,'pdf')
    dxf = study(document,'dxf')
    pdf_bytes = decode(pdf)
    assert '26,0 × 34,0 mm' in pdf['template_svg']
    assert pdf_sizes(pdf_bytes)[0] == pytest.approx((210,297),abs=.001)
    assert pdf['clock_wrap_mm'] == dxf['clock_wrap_mm']
    clock = dxf['clock_wrap_mm']
    lines = list(dxf_polylines(decode(dxf)))
    assert [line[0][0] for layer,line in lines if layer == 'CLOCK'] == pytest.approx(clock,abs=1e-6)
    assert lines[0][1][-1][0] == pytest.approx(clock[-1],abs=1e-6)
    svg_offsets = re.findall(r'<path d="M([0-9.]+),30 V', pdf['template_svg'])
    # Looking in from the head, rider LEFT is on the right. With the
    # printed face out and the tube body below the cut, paper x decreases.
    printed = [(clock[-1] - x) * (1 + math.tau * .10 / clock[-1]) for x in clock]
    assert [float(value)-10 for value in svg_offsets] == pytest.approx(printed,abs=1e-6)
    vertical = re.findall(rb'([0-9.]+) ([0-9.]+) m\s+\1 ([0-9.]+) l',pdf_bytes)
    x_values = [float(x)*MM_PER_POINT for x,top,bottom in vertical
                if (float(top)-float(bottom))*MM_PER_POINT > 10]
    assert x_values[:5] == pytest.approx([12+s for s in printed],abs=.001)


@pytest.mark.asyncio
async def test_oval_taper_pdf_agrees_between_cli_and_mcp():
    path = ROAD.with_name('oval_miter.json')
    env = {**os.environ, 'PYTHONPATH':str(Path('src').resolve())}
    cli = [sys.executable, '-m', 'bikecraft.cli', 'miter', str(path), 'top_head',
           '--head-diameters','55','48','--format','pdf']
    expected = subprocess.check_output(cli,env=env)
    parameters = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(parameters) as (reader,writer):
        async with ClientSession(reader,writer) as session:
            await session.initialize()
            report = decode_result(await session.call_tool('frame_miter', {
                'document':json.loads(path.read_text()), 'joint':'top_head',
                'head_diameters_mm':[55,48], 'output':'pdf',
            }))
    assert report['source']['outside_section']['kind'] == 'oval'
    assert report['target']['diameter_basis'] == 'explicit_analysis_input'
    assert decode(report) == expected

@pytest.mark.parametrize('reverse',[False,True])
def test_conical_source_preserves_sector_metric_and_shared_exports(reverse):
    document = json.loads(ROAD.with_name('round_taper_miter.json').read_text())
    document['geometry']['tube_overrides']['top_tube']['reverse'] = reverse
    pdf = study(document,'pdf')
    dxf = study(document,'dxf')
    source = dxf['source']['outside_section']
    assert source['kind'] == 'round_taper'
    assert dxf['source']['diameter_mm'] is None
    assert pdf['template_export']['pages'] == 1
    assert 'Sviluppo' in pdf['template_svg']
    svg_paths = re.findall(r'<polyline[^>]+points="([^"]+)"', dxf['template_svg'])
    pdf_paths = re.findall(rb'([0-9.]+ [0-9.]+ m\n(?:[0-9.]+ [0-9.]+ l\n){720})', decode(pdf))
    assert len(pdf_paths) == 2
    lines = list(dxf_polylines(decode(dxf)))
    reference_length = dxf['source']['center_to_center_mm']
    radius = source['joint_diameter_mm']/2
    slope = (source['far_diameter_mm']/2-radius)/reference_length
    assert slope == pytest.approx((1 if reverse else -1)*4/660)
    slant = math.hypot(1,slope)
    sector = 2*math.pi*abs(slope)/slant
    assert source['sector_angle_deg'] == pytest.approx(math.degrees(sector))

    for k, trace in enumerate(('outer','inner')):
        layer, points = lines[k]
        assert layer.lower() == trace and len(points)==721
        svg_points = [tuple(map(float,item.split(','))) for item in svg_paths[k].split()]
        pdf_points = [tuple(float(value)*MM_PER_POINT for value in line.split()[:2])
                      for line in pdf_paths[k].splitlines()]
        # Remove the page translation. PDF and DXF both use a Y-up plane.
        for i in (0,1,90,180,360,540,719,720):
            # Offset every parallel by the paper thickness and reverse x
            # for the printed-side-out layout. A translation cancels out.
            def printed(n):
                theta = sector*(n/720 - .5)
                z = dxf['samples'][n][trace]['axial_mm']
                radial = (radius + slope*z + .10)*slant/abs(slope)
                return (-radial*math.sin(theta), math.copysign(1, slope)*radial*math.cos(theta))
            expected = tuple(a-b for a,b in zip(printed(i), printed(0)))
            assert tuple(svg_points[i][j]-svg_points[0][j] for j in range(2)) == pytest.approx(expected,abs=2e-6)
            assert tuple(pdf_points[i][j]-pdf_points[0][j] for j in range(2)) == pytest.approx(
                (expected[0], -expected[1]), abs=.0002)
        for i,j in ((0,1),(0,180),(1,719),(0,720),(180,540),(360,540)):
            z1,z2 = (dxf['samples'][n][trace]['axial_mm'] for n in (i,j))
            l1,l2 = ((radius+slope*z)*slant/abs(slope) for z in (z1,z2))
            expected = math.hypot((z2-z1)*slant,2*math.sqrt(l1*l2)*math.sin(sector*(j-i)/1440))
            assert math.dist(points[i],points[j]) == pytest.approx(expected,abs=2e-6)

    clock = [line for layer,line in lines if layer=='CLOCK']
    assert len(clock)==5 and clock[0][0][0] != clock[0][1][0]
    scale = next(line for layer,line in lines if layer=='SCALE')
    assert math.dist(*scale) == pytest.approx(100,abs=1e-6)


def test_template_language_preserves_geometry_and_canonical_dxf(tmp_path):
    document = json.loads(ROAD.read_text())
    default = study(document, 'pdf')
    italian = study(document, 'pdf', template_language='it')
    english = study(document, 'pdf', template_language='en')
    assert decode(default) == decode(italian)
    assert b'Controllo stampa: 100 mm' in decode(default)
    assert b'Print check: 100 mm' in decode(english)
    assert b'File to whichever line is closer to the tube body at each point.' in decode(english)
    assert pdf_sizes(decode(default)) == pdf_sizes(decode(english))
    # Compare vector commands, including the 100 mm scale.
    commands = rb'[-0-9.]+ [-0-9.]+ [ml]|[-0-9.]+ [-0-9.]+ [-0-9.]+ [-0-9.]+ re'
    assert re.findall(commands, decode(default)) == re.findall(commands, decode(english))
    paths = lambda svg: re.findall(r'<polyline[^>]+points="([^"]+)"', svg)
    assert paths(default['template_svg']) == paths(english['template_svg'])
    assert 'Print check · 100 mm' in english['template_svg']
    assert 'Controllo stampa · 100 mm' in default['template_svg']
    assert decode(study(document, 'dxf')) == decode(study(document, 'dxf', template_language='en'))
    assert default['samples'] == english['samples']
    # Extract PDF text with an independent reader when available.
    import shutil
    if shutil.which('pdftotext'):
        output = tmp_path/'english.pdf'
        output.write_bytes(decode(english))
        extracted = subprocess.check_output(['pdftotext', str(output), '-'], text=True)
        assert 'Print check: 100 mm' in extracted
        assert 'Print at 100%' in extracted


def test_english_tiled_registration_and_instructions():
    document = json.loads(ROAD.read_text())
    document['geometry'].update(head_od=89, top_joint_inset=42, tube_overrides={
        'top_tube': {'source':'Wide test stock', 'stock_length_mm':680, 'stations':[
            {'s_mm':s, 'kind':'round', 'width_mm':72, 'height_mm':72, 'wall_mm':1}
            for s in (0, 680)]}})
    it = study(document, 'pdf')
    en = study(document, 'pdf', template_language='en')
    assert en['template_export']['pages'] == 2
    assert b'Sheet 1/2' in decode(en) and b'Sheet 2/2' in decode(en)
    assert b'Align crosses. Content overlap: 15 mm.' in decode(en)
    commands = rb'[-0-9.]+ [-0-9.]+ [ml]|[-0-9.]+ [-0-9.]+ [-0-9.]+ [-0-9.]+ re'
    assert re.findall(commands, decode(it)) == re.findall(commands, decode(en))
    assert en['template_export']['overlap_mm'] == it['template_export']['overlap_mm'] == 15



def test_german_miter_templates_keep_print_scale_and_machine_data(tmp_path):
    document = json.loads(ROAD.read_text())
    default = study(document, 'pdf')
    german = study(document, 'pdf', template_language='de')
    assert 'Oberrohr → Steuerrohr' in german['template_svg']
    assert re.search(r'Abwicklung \d+,\d mm', german['template_svg'])
    assert 'Druckkontrolle · 100 mm' in german['template_svg']
    assert german['samples'] == default['samples']
    assert pdf_sizes(decode(default)) == pdf_sizes(decode(german))
    commands = rb'[-0-9.]+ [-0-9.]+ [ml]|[-0-9.]+ [-0-9.]+ [-0-9.]+ [-0-9.]+ re'
    assert re.findall(commands, decode(default)) == re.findall(commands, decode(german))
    assert german['template_export']['filename'] == default['template_export']['filename']
    assert decode(study(document, 'dxf')) == decode(study(document, 'dxf', template_language='de'))
    import shutil
    if shutil.which('pdftotext'):
        output = tmp_path/'german.pdf'
        output.write_bytes(decode(german))
        extracted = subprocess.check_output(['pdftotext', str(output), '-'], text=True)
        assert 'Außen durchgezogen / innen gestrichelt.' in extracted
        assert 'Druckkontrolle: 100 mm' in extracted



def test_spanish_miter_print_copy_preserves_machine_geometry(tmp_path):
    document = json.loads(ROAD.read_text())
    italian = study(document, 'pdf')
    spanish = study(document, 'pdf', template_language='es')
    assert 'Tubo superior → tubo de dirección' in spanish['template_svg']
    assert 'Control de impresión · 100 mm' in spanish['template_svg']
    assert re.search(r'Desarrollo [0-9]+,[0-9] mm', spanish['template_svg'])
    assert spanish['samples'] == italian['samples']
    assert pdf_sizes(decode(italian)) == pdf_sizes(decode(spanish))
    commands = rb'[-0-9.]+ [-0-9.]+ [ml]|[-0-9.]+ [-0-9.]+ [-0-9.]+ [-0-9.]+ re'
    assert re.findall(commands, decode(italian)) == re.findall(commands, decode(spanish))
    assert decode(study(document, 'dxf')) == decode(study(document, 'dxf', template_language='es'))
    import shutil
    if shutil.which('pdftotext'):
        output = tmp_path/'spanish.pdf'
        output.write_bytes(decode(spanish))
        extracted = subprocess.check_output(['pdftotext', str(output), '-'], text=True)
        assert 'Control de impresión: 100 mm' in extracted
        assert 'Imprima al 100 %' in extracted



def test_french_miter_print_copy_preserves_scale_and_accents(tmp_path):
    document = json.loads(ROAD.read_text())
    italian = study(document, 'pdf')
    french = study(document, 'pdf', template_language='fr')
    assert 'Tube supérieur → douille de direction' in french['template_svg']
    assert 'Contrôle d’impression · 100 mm' in french['template_svg']
    assert re.search(r'Développé [0-9]+,[0-9] mm', french['template_svg'])
    assert french['samples'] == italian['samples']
    assert pdf_sizes(decode(italian)) == pdf_sizes(decode(french))
    commands = rb'[-0-9.]+ [-0-9.]+ [ml]|[-0-9.]+ [-0-9.]+ [-0-9.]+ [-0-9.]+ re'
    assert re.findall(commands, decode(italian)) == re.findall(commands, decode(french))
    assert decode(study(document, 'dxf')) == decode(study(document, 'dxf', template_language='fr'))
    import shutil
    if shutil.which('pdftotext'):
        output = tmp_path/'french.pdf'
        output.write_bytes(decode(french))
        extracted = subprocess.check_output(['pdftotext', str(output), '-'], text=True)
        assert 'Contrôle d’impression : 100 mm' in extracted
        assert 'Imprimez à 100 %' in extracted


def test_portuguese_miter_print_copy_preserves_scale_and_accents(tmp_path):
    document = json.loads(ROAD.read_text())
    italian = study(document, 'pdf')
    portuguese = study(document, 'pdf', template_language='pt')
    assert 'Tubo superior → tubo de direção' in portuguese['template_svg']
    assert 'Controlo de impressão · 100 mm' in portuguese['template_svg']
    assert re.search(r'Desenvolvimento [0-9]+,[0-9] mm', portuguese['template_svg'])
    assert portuguese['samples'] == italian['samples']
    assert pdf_sizes(decode(italian)) == pdf_sizes(decode(portuguese))
    commands = rb'[-0-9.]+ [-0-9.]+ [ml]|[-0-9.]+ [-0-9.]+ [-0-9.]+ [-0-9.]+ re'
    assert re.findall(commands, decode(italian)) == re.findall(commands, decode(portuguese))
    assert decode(study(document, 'dxf')) == decode(study(document, 'dxf', template_language='pt'))
    import shutil
    if shutil.which('pdftotext'):
        output = tmp_path/'portuguese.pdf'
        output.write_bytes(decode(portuguese))
        extracted = subprocess.check_output(['pdftotext', str(output), '-'], text=True)
        assert 'Controlo de impressão: 100 mm' in extracted
        assert 'Imprima a 100 %' in extracted


def test_unknown_template_language_is_rejected():
    with pytest.raises(native_runtime.NativeCoreError, match='Template language must be it, en, de, es, fr or pt'):
        study(json.loads(ROAD.read_text()), 'pdf', template_language='nl')
