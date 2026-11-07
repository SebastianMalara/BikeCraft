"""Physical sheet sizes, shared curve coordinates and export boundaries."""
import base64
import json
from pathlib import Path
import re
import subprocess
import sys

import pytest

from bikecraft import native_runtime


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
    assert b'171.00' in data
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
