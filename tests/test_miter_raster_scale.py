"""Independent Poppler raster check; physical printer scaling remains unverified."""
import base64
import json
from pathlib import Path
import shutil
import subprocess

import pytest

from bikecraft import native_runtime


POPPLER = shutil.which('pdftoppm')


@pytest.mark.skipif(POPPLER is None, reason='Poppler pdftoppm is not installed')
def test_pdf_ruler_rasterizes_at_100mm_on_each_tiled_sheet(tmp_path):
    document = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
    document['geometry'].update(head_od=89, top_joint_inset=42, tube_overrides={
        'top_tube': {'source':'Wide test stock', 'stock_length_mm':680, 'stations':[
            {'s_mm':s, 'kind':'round', 'width_mm':72, 'height_mm':72, 'wall_mm':1}
            for s in (0, 680)]}})
    report = native_runtime.run('frame.miter', {
        'document':document, 'joint':'top_head', 'template_format':'pdf', 'paper':'a4'})
    assert report['template_export']['pages'] == 2
    pdf = tmp_path/'template.pdf'
    pdf.write_bytes(base64.b64decode(report['template_export']['content_base64'], validate=True))
    # 254 dpi = 10 pixels/mm. The target is the dark horizontal 100 mm
    # ruler near the page foot, including at most a couple of antialiased pixels.
    for page in (1, 2):
        output = tmp_path/f'page-{page}'
        subprocess.run([POPPLER, '-f', str(page), '-l', str(page),
                        '-r', '254', '-gray', '-singlefile', str(pdf), str(output)],
                       check=True, capture_output=True, timeout=20)
        with output.with_suffix('.pgm').open('rb') as stream:
            assert stream.readline().strip() == b'P5'
            width, height = map(int, stream.readline().split())
            assert stream.readline().strip() == b'255'
            pixels = stream.read()
        assert width == pytest.approx(2100, abs=1) and height == pytest.approx(2970, abs=1)
        assert len(pixels) == width*height
        runs = []
        for y in range(height-500, height):
            row = pixels[y*width:(y+1)*width]
            start = None
            for x, value in enumerate(row + b'\xff'):
                if value < 100 and start is None:
                    start = x
                elif value >= 100 and start is not None:
                    runs.append(x-start)
                    start = None
        assert any(997 <= run <= 1004 for run in runs), 'Rasterized 100 mm ruler not found at 254 dpi'


@pytest.mark.skipif(POPPLER is None, reason='Poppler pdftoppm is not installed')
def test_tiled_pdf_registration_on_physical_page_coordinates(tmp_path):
    """Measure printed registration marks, not metadata or PDF-writing code.

    Poppler renders 254 dpi = 10 pixels/mm. Paper overlap differs from the
    15 mm overlap of the usable windows because both side margins remain.
    No printer or physical measurement is implied.
    """
    import os
    import sys
    from collections import Counter

    document = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
    document['geometry'].update(head_od=89, top_joint_inset=42, tube_overrides={
        'top_tube': {'source':'Independent tiled fixture', 'stock_length_mm':680, 'stations':[
            {'s_mm':s, 'kind':'round', 'width_mm':72, 'height_mm':72, 'wall_mm':1}
            for s in (0,680)]}})
    project = tmp_path/'project.json'
    project.write_text(json.dumps(document))
    pdf = tmp_path/'template.pdf'
    pdf.write_bytes(subprocess.check_output([sys.executable,'-m','bikecraft.cli','miter',str(project),
                                             'top_head','--format','pdf','--paper','a4'],
                                            env={**os.environ},timeout=30))

    def groups(indices):
        result = []
        for value in sorted(indices):
            if not result or value > result[-1][-1] + 1:
                result.append([value])
            else:
                result[-1].append(value)
        return result

    def crosses(page):
        output = tmp_path/f'tiled-{page}'
        subprocess.run([POPPLER,'-f',str(page),'-l',str(page),'-r','254','-singlefile',str(pdf),str(output)],
                       check=True,capture_output=True,timeout=20)
        with output.with_suffix('.ppm').open('rb') as stream:
            assert stream.readline().strip() == b'P6'
            width,height = map(int,stream.readline().split())
            assert stream.readline().strip() == b'255'
            pixels = stream.read()
        assert (width,height) == pytest.approx((2100,2970),abs=1)
        assert len(pixels) == 3*width*height
        rows,columns = Counter(),Counter()
        for i in range(0,len(pixels),3):
            red,green,blue = pixels[i],pixels[i+1],pixels[i+2]
            if blue*5 > red*7 and blue*10 > green*11 and blue-red > 30:
                y,x = divmod(i//3,width)
                rows[y] += 1
                columns[x] += 1
        horizontal = groups(y for y,n in rows.items() if n >= 28)
        vertical = groups(x for x,n in columns.items() if n >= 35)
        assert len(horizontal) == 2 and len(vertical) == 1
        assert all(max(rows[y] for y in group) == pytest.approx(40,abs=2) for group in horizontal)
        return (sum(vertical[0])/len(vertical[0]),
                [sum(group)/len(group) for group in horizontal])

    x1, y1 = crosses(1)
    x2, y2 = crosses(2)
    # A4 sheet width is 210 mm. The measured center shift is 171 mm;
    # alignment therefore overlaps whole sheets by 39 mm. The 15 mm refers
    # to the usable areas after both 12 mm side margins are excluded.
    shift_mm = (x1-x2)/10
    assert shift_mm == pytest.approx(171,abs=.2)
    assert y1 == pytest.approx(y2,abs=1)
    assert (210-shift_mm) == pytest.approx(39,abs=.2)
    assert (210-2*12-shift_mm) == pytest.approx(15,abs=.2)


@pytest.mark.skipif(shutil.which('pdftotext') is None, reason='Poppler pdftotext is not installed')
@pytest.mark.parametrize('language, message', [
    ('it','Allinea le croci. Area utile sovrapposta: 15 mm.'),
    ('en','Align crosses. Content overlap: 15 mm.'),
    ('de','Passkreuze ausrichten. Druckbereich überlappt um 15 mm.'),
    ('es','Alinee las cruces. Solape del área útil: 15 mm.'),
    ('fr','Alignez les croix. Zone utile superposée : 15 mm.'),
    ('pt','Alinhe as cruzes. Sobreposição da área útil: 15 mm.'),
])
def test_tiled_pdf_distinguishes_content_overlap(tmp_path,language,message):
    document = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
    document['geometry'].update(head_od=89, top_joint_inset=42, tube_overrides={
        'top_tube': {'source':'Wide test stock', 'stock_length_mm':680, 'stations':[
            {'s_mm':s, 'kind':'round', 'width_mm':72, 'height_mm':72, 'wall_mm':1}
            for s in (0,680)]}})
    report = native_runtime.run('frame.miter', {'document':document,'joint':'top_head',
        'template_format':'pdf','paper':'a4','template_language':language})
    pdf = tmp_path/'template.pdf'
    pdf.write_bytes(base64.b64decode(report['template_export']['content_base64'],validate=True))
    text = subprocess.check_output([shutil.which('pdftotext'),'-f','1','-l','1','-layout',str(pdf),'-'],text=True)
    assert message in text
