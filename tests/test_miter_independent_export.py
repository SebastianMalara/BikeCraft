"""Independent PDF rendering witnesses; this does not verify a physical printer."""
import base64
import json
import math
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.solidcraft import decode_result

PDFTOCAIRO = shutil.which('pdftocairo')
ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / 'tests/fixtures/core_contract/v1'


def ellipse_perimeter(width, height):
    # Independent midpoint integration of the ellipse arc, not the exported samples.
    a, b = width / 2, height / 2
    count = 32768
    step = 2 * math.pi / count
    return sum(math.hypot(a * math.sin((i + .5) * step),
                          b * math.cos((i + .5) * step)) * step for i in range(count))


def poppler_curves_and_ruler(pdf, directory):
    output = directory / 'render.svg'
    subprocess.run([PDFTOCAIRO, '-svg', str(pdf), str(output)], check=True,
                   capture_output=True, timeout=20)
    svg = ET.parse(output).getroot()
    curves, ruler = [], []
    for path in svg.iter('{http://www.w3.org/2000/svg}path'):
        data = path.get('d', '')
        points = [tuple(map(float, match)) for match in re.findall(
            r'[ML]\s+(-?[\d.]+)\s+(-?[\d.]+)', data)]
        if not points:
            continue
        # Poppler can apply a common page conversion matrix. Compare each path
        # to the ruler using the same transform; absolute ruler scale is tested
        # independently by pdftoppm in test_miter_raster_scale.py.
        transform = path.get('transform')
        if transform is None:
            x_scale = 1.
        else:
            match = re.fullmatch(r'matrix\(([^)]+)\)', transform)
            if not match:
                continue
            matrix = [float(value) for value in re.split(r'[,\s]+', match.group(1).strip())]
            if len(matrix) != 6 or abs(matrix[1]) > 1e-9 or abs(matrix[2]) > 1e-9:
                continue
            x_scale = matrix[0]
        span = (max(x for x, _ in points) - min(x for x, _ in points)) * abs(x_scale)
        if len(points) > 100:
            curves.append((span, bool(path.get('stroke-dasharray'))))
        elif len(points) == 2 and abs(points[0][1] - points[1][1]) < 1e-5 and 275 < span < 290:
            ruler.append(span)
    assert len(curves) == 2 and len(ruler) == 1
    assert {dashed for _, dashed in curves} == {False, True}
    return [100 * span / ruler[0] for span, _ in curves]


@pytest.mark.skipif(PDFTOCAIRO is None, reason='Poppler pdftocairo is not installed')
@pytest.mark.parametrize('fixture, expected', [
    ('road.json', math.pi * 35),
    ('oval_miter.json', ellipse_perimeter(26, 34)),
])
@pytest.mark.parametrize('paper', ['a4', 'a3', 'letter'])
def test_poppler_contours_match_independent_stock_perimeter(tmp_path, fixture, expected, paper):
    document = json.loads((FIXTURES / fixture).read_text())
    result = native_runtime.run('frame.miter', {'document': document, 'joint': 'top_head',
                                               'template_format': 'pdf', 'paper': paper})
    assert result['template_export']['pages'] == 1
    pdf = tmp_path / 'miter.pdf'
    pdf.write_bytes(base64.b64decode(result['template_export']['content_base64'], validate=True))
    expected += math.tau * 0.10  # Office paper, on both curve traces.
    assert poppler_curves_and_ruler(pdf, tmp_path) == pytest.approx([expected, expected], abs=.01)


@pytest.mark.asyncio
async def test_cli_and_mcp_export_the_same_printable_pdf():
    document = json.loads((FIXTURES / 'oval_miter.json').read_text())
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    cli = subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'miter',
        str(FIXTURES / 'oval_miter.json'), 'top_head', '--format', 'pdf', '--paper', 'letter'], env=env)
    parameters = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(parameters) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            response = await session.call_tool('frame_miter', {'document': document, 'joint': 'top_head',
                                                                 'output': 'pdf', 'paper': 'letter'})
            assert not response.isError
            report = decode_result(response)
    assert base64.b64decode(report['template_export']['content_base64'], validate=True) == cli


@pytest.mark.parametrize('fixture, expected', [
    ('road.json', math.pi * 35),
    ('oval_miter.json', ellipse_perimeter(26, 34)),
])
def test_svg_physical_units_and_contour_perimeter(fixture, expected):
    document = json.loads((FIXTURES / fixture).read_text())
    svg = native_runtime.run('frame.miter', {'document': document, 'joint': 'top_head'})['template_svg']
    root = ET.fromstring(svg)
    width = float(root.attrib['width'].removesuffix('mm'))
    height = float(root.attrib['height'].removesuffix('mm'))
    x0, y0, view_width, view_height = map(float, root.attrib['viewBox'].split())
    assert (x0, y0) == (0, 0)
    assert width / view_width == pytest.approx(1)
    assert height / view_height == pytest.approx(1)
    shapes = root.findall('.//{http://www.w3.org/2000/svg}polyline')
    assert len(shapes) == 2
    expected += math.tau * 0.10
    for shape in shapes:
        points = [tuple(map(float, point.split(','))) for point in shape.attrib['points'].split()]
        assert (max(x for x, _ in points) - min(x for x, _ in points)) * width / view_width == pytest.approx(expected, abs=.01)
    ruler = root.find('.//*[@id="scale-100mm"]')
    assert ruler is not None and re.search(r'\bh100\b', ruler.attrib['d'])


@pytest.mark.skipif(shutil.which('pdftoppm') is None, reason='Poppler pdftoppm is not installed')
@pytest.mark.parametrize('paper, size_mm', [('a4', (210, 297)), ('a3', (297, 420)),
                                          ('letter', (215.9, 279.4))])
def test_poppler_raster_ruler_at_254dpi_for_each_paper(tmp_path, paper, size_mm):
    document = json.loads((FIXTURES / 'road.json').read_text())
    result = native_runtime.run('frame.miter', {'document': document, 'joint': 'top_head',
                                               'template_format': 'pdf', 'paper': paper})
    pdf = tmp_path / 'miter.pdf'
    pdf.write_bytes(base64.b64decode(result['template_export']['content_base64'], validate=True))
    output = tmp_path / 'page'
    subprocess.run([shutil.which('pdftoppm'), '-r', '254', '-gray', '-singlefile', str(pdf), str(output)],
                   check=True, capture_output=True, timeout=20)
    with output.with_suffix('.pgm').open('rb') as stream:
        assert stream.readline().strip() == b'P5'
        width, height = map(int, stream.readline().split())
        assert stream.readline().strip() == b'255'
        pixels = stream.read()
    assert (width, height) == pytest.approx(tuple(mm * 10 for mm in size_mm), abs=1)
    assert len(pixels) == width * height
    runs = []
    for y in range(height - 500, height):
        start = None
        for x, value in enumerate(pixels[y * width:(y + 1) * width] + b'\xff'):
            if value < 100 and start is None:
                start = x
            elif value >= 100 and start is not None:
                runs.append(x - start)
                start = None
    assert any(997 <= length <= 1004 for length in runs)
