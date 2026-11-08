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
