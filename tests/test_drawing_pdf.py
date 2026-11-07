"""Witnesses for native and CLI multi-project vector sheets."""
import base64
import json
from pathlib import Path
import re
import subprocess
import sys

import pytest

from bikecraft import native_runtime

FIXTURES = Path('tests/fixtures/core_contract/v1')


def fixture(name):
    return json.loads((FIXTURES/f'{name}.json').read_text())


def pages():
    return [
        {'document':fixture('road'),'settings':{'scale':10,'title':'Strada · tavola'}},
        {'document':fixture('gravel'),'view':'top','settings':{
            'scale':10,'paper':'letter','orientation':'portrait','units':'in','title':'Gravel · confronto'}},
    ]


def decode(result):
    return base64.b64decode(result['content_base64'],validate=True)


def boxes(pdf):
    return [tuple(float(n) * 25.4 / 72 for n in match) for match in re.findall(
        rb'/MediaBox\s*\[\s*0\s+0\s+([0-9.]+)\s+([0-9.]+)\s*\]',pdf)]


def test_vector_pdf_preserves_order_sizes_and_revisions():
    requested = pages()
    result = native_runtime.drawing_pdf(requested)
    pdf = decode(result)
    assert result == native_runtime.drawing_pdf(requested)
    assert result['content_type'] == 'application/pdf'
    assert result['filename'] == 'tavole-bikecraft.pdf'
    assert pdf.startswith(b'%PDF-1.7')
    dimensions = boxes(pdf)
    assert len(dimensions) == 2
    assert dimensions[0] == pytest.approx((297,210),abs=.001)
    assert dimensions[1] == pytest.approx((215.9,279.4),abs=.001)
    assert re.search(rb'/FontFile2\s',pdf) and not re.search(rb'/Subtype\s*/Image\b',pdf)
    assert result['pages'][0]['revision'] != result['pages'][1]['revision']
    assert [page['view'] for page in result['pages']] == ['side','top']
    reversed_pdf = decode(native_runtime.drawing_pdf(requested[::-1]))
    assert boxes(reversed_pdf) == dimensions[::-1]


def test_reports_the_exact_page_that_prevents_export():
    first, second = pages()
    second['settings']['scale'] = 1
    with pytest.raises(native_runtime.NativeCoreError,match='Pagina 2') as error:
        native_runtime.drawing_pdf([first,second])
    assert error.value.errors[0]['path'] == '/payload/pages/1/settings/scale'
    second['settings'].update(scale=10,title='Etichetta 測')
    with pytest.raises(native_runtime.NativeCoreError,match=r'Pagina 2.*U\+6E2C'):
        native_runtime.drawing_pdf([first,second])
    for invalid in ([], [first]*21, [None]):
        with pytest.raises(native_runtime.NativeCoreError):
            native_runtime.drawing_pdf(invalid)


def test_cli_single_page_and_relative_project_manifest(tmp_path):
    cli = [sys.executable,'-m','bikecraft.cli']
    pdf = subprocess.check_output([*cli,'sheet',str(FIXTURES/'road.json'),'--format','pdf','--scale','10'])
    assert len(boxes(pdf)) == 1
    (tmp_path/'road.json').write_text(json.dumps(fixture('road')))
    manifest = tmp_path/'pdf.json'
    manifest.write_text(json.dumps([
        {'project':'road.json','settings':{'scale':10}},
        {'document':fixture('gravel'),'settings':{'scale':10,'paper':'letter'}},
    ]))
    pdf = subprocess.check_output([*cli,'sheet-pdf',str(manifest)])
    assert len(boxes(pdf)) == 2


def test_pdf_embeds_both_sheet_font_choices():
    document = fixture('road')
    settings = {'scale':10, 'title':'Bici · 385 mm'}
    plain = {'document':document, 'settings':settings}
    mono = {'document':document, 'settings':{**settings, 'font':'mono', 'language':'en'}}
    result = native_runtime.drawing_pdf([plain,mono])
    pdf = decode(result)
    fonts = re.findall(rb'/BaseFont\s*/([^\s/]+)',pdf)
    assert any(font.endswith(b'DejaVuSans') for font in fonts)
    assert any(font.endswith(b'DejaVuSansMono') for font in fonts)
    assert [page['font'] for page in result['pages']] == ['sans','mono']
    assert result['pages'][0]['revision'] == result['pages'][1]['revision']
