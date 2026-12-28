"""Independent physical scale, typography and revision witnesses for technical sheets."""
import base64
import json
import os
from pathlib import Path
import subprocess
import sys
from xml.etree import ElementTree as ET

import pytest

from bikecraft import native_runtime

FIXTURES = Path('tests/fixtures/core_contract/v1')
SVG = '{http://www.w3.org/2000/svg}'


def fixture(name='road'):
    return json.loads((FIXTURES / f'{name}.json').read_text())


def annotated():
    return native_runtime.run('project.annotations', {'document':fixture(), 'annotations':[
        {'id':'reach','kind':'horizontal','label':'Reach','offset_mm':100,
         'anchors':[{'kind':'datum','datum':'bb'},{'kind':'datum','datum':'head_top'}]},
        {'id':'missing','kind':'aligned','label':'Cockpit','offset_mm':55,
         'anchors':[{'kind':'datum','datum':'saddle_reference'},{'kind':'datum','datum':'bb'}]},
    ]})['document']


@pytest.mark.parametrize('paper,orientation,size', [
    ('a4','landscape',[297,210]), ('a3','portrait',[297,420]), ('letter','portrait',[215.9,279.4]),
])
def test_svg_physical_dimensions_and_inner_scale(paper,orientation,size):
    result = native_runtime.drawing_sheet(fixture(),paper=paper,orientation=orientation,scale=10)
    info = result['sheet']
    assert info['page_mm'] == size and info['scale'] == 10
    xml = ET.fromstring(result['svg'])
    physical = [float(xml.attrib[key].removesuffix('mm')) for key in ('width','height')]
    assert physical == size
    model = xml.find(f'{SVG}svg')
    viewbox = [float(v) for v in model.attrib['viewBox'].split()]
    drawn = [float(model.attrib[key]) for key in ('width','height')]
    assert drawn == pytest.approx([viewbox[2]/10,viewbox[3]/10],abs=1e-6)
    ruler = xml.find(f".//{SVG}path[@id='paper-ruler-50mm']")
    assert ruler is not None and 'h50 ' in ruler.attrib['d']
    assert json.loads(xml.find(f'{SVG}metadata').text) == info
    assert 'data-drag=' not in result['svg'] and 'bike-grid' not in result['svg']


def test_auto_fit_rejects_a_fixed_scale_without_silently_resizing():
    with pytest.raises(native_runtime.NativeCoreError, match='Il foglio A4 orizzontale offre') as exc:
        native_runtime.drawing_sheet(fixture(), scale=5)
    assert exc.value.errors[0]['code'] == 'sheet_does_not_fit'
    with pytest.raises(native_runtime.NativeCoreError, match='Choose a larger sheet') as localized:
        native_runtime.run('studio.sheet', {'document':fixture(), 'settings':{'scale':5}, 'ui_language':'en'})
    assert localized.value.errors[0]['code'] == 'sheet_does_not_fit'
    assert localized.value.errors[0]['path'] == exc.value.errors[0]['path']
    automatic = native_runtime.drawing_sheet(fixture())
    assert automatic['sheet']['scale'] == 8
    assert automatic == native_runtime.drawing_sheet(fixture(), scale=8)
    assert automatic == native_runtime.run('studio.sheet', {'document':fixture(), 'settings':{'scale':8}, 'ui_language':'en'})


def test_units_escaped_title_and_physical_font_keep_the_same_revision():
    document = annotated()
    title = '<telaio> & Test'
    first = native_runtime.drawing_sheet(document,scale=10,units='in',title=title)
    second = native_runtime.drawing_sheet(document,scale=20,units='mm',grid=True)
    assert first['sheet']['revision'] == second['sheet']['revision']
    assert first['sheet']['omitted_annotations'] == ['missing']
    for rendered, scale, expected in [(first,10,'15,19 in'),(second,20,'385,9 mm')]:
        root = ET.fromstring(rendered['svg'])
        label = root.find(f".//{SVG}g[@data-annotation='reach']/{SVG}text")
        assert label.text.endswith(expected)
        assert float(label.attrib['font-size']) / scale == 3
    assert ET.fromstring(first['svg']).find(f'{SVG}title').text == title
    assert 'id="bike-grid"' in second['svg']
    def reverse(value):
        if isinstance(value, dict):
            return {key:reverse(child) for key, child in reversed(list(value.items()))}
        if isinstance(value, list):
            return [reverse(item) for item in value]
        return value
    assert first == native_runtime.drawing_sheet(reverse(document),scale=10,units='in',title=title)
    edited = native_runtime.run('project.geometry',{'document':document,'changes':{'reach':400}})['document']
    assert native_runtime.drawing_sheet(edited)['sheet']['revision'] != first['sheet']['revision']


@pytest.mark.parametrize('view,name,content', [
    ('top','road','OLD 5,59 in'), ('cockpit','assembly_flat','Larghezza'),
])
def test_auxiliary_views_export_in_paper_units(view,name,content):
    result = native_runtime.drawing_sheet(fixture(name),view,units='in',grid=True)
    assert result['sheet']['view'] == view
    assert content in result['svg'] and 'id="bike-grid"' in result['svg']
    assert ' mm</text>' not in result['svg'].split('<svg x=',1)[1].split('</svg>',1)[0]


def test_cli_emits_physical_svg_and_validation_reports_a_bad_setting():
    output = subprocess.check_output([sys.executable,'-m','bikecraft.cli','sheet',
        str(FIXTURES/'road.json'),'--scale','10','--paper','a3','--title','Tavola test',
        '--font','mono','--language','en'])
    assert ET.fromstring(output).attrib['width'] == '420mm'
    assert b'DejaVu Sans Mono' in output and b'50 mm on paper' in output
    for bad in ({'scale':0}, {'scale':2.5}, {'title':'split\nline'}, {'paper':'custom'}):
        with pytest.raises(native_runtime.NativeCoreError):
            native_runtime.drawing_sheet(fixture(), **bad)


def test_monospaced_english_sheet_preserves_revision_and_scale():
    document = annotated()
    neutral = native_runtime.drawing_sheet(document, scale=10)
    rendered = native_runtime.drawing_sheet(document, scale=10, font='mono', language='en')
    assert rendered['sheet']['revision'] == neutral['sheet']['revision']
    assert rendered['sheet']['scale'] == neutral['sheet']['scale']
    assert rendered['sheet']['drawn_mm'] == neutral['sheet']['drawn_mm']
    assert rendered['sheet']['font'] == 'mono'
    assert rendered['sheet']['language'] == 'en'
    root = ET.fromstring(rendered['svg'])
    assert root.get('aria-label') == 'Technical drawing'
    assert 'Side view · A4 landscape · 1:10 · dimensions in mm' in list(root.itertext())
    label = root.find(f".//{SVG}g[@data-annotation='reach']/{SVG}text")
    assert label.get('font-family') == 'DejaVu Sans Mono,monospace'
    assert label.text == 'Reach · 385.9 mm'
    for bad in ({'font':'unknown'}, {'language':'unknown'}):
        with pytest.raises(native_runtime.NativeCoreError):
            native_runtime.drawing_sheet(document, **bad)


@pytest.mark.asyncio
async def test_sheet_template_cli_mcp_and_target_revision(tmp_path):
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result

    data = dict(paper='a3', orientation='portrait', scale=10, units='in',
                title='', subtitle='Officina A&B', grid=True, font='mono', language='en')
    template = dict(template_version=1, kind='sheet', data=data)
    target = fixture('assembly_flat')
    expected = native_runtime.drawing_sheet(target, 'top', **data)
    assert expected['sheet']['revision'] == native_runtime.drawing_sheet(target, 'top')['sheet']['revision']
    assert ET.fromstring(expected['svg']).find(f'{SVG}title').text == target['frame']['geometry']['name']
    assert native_runtime.drawing_sheet(target, 'top', **template) == expected
    for bad in (dict(template, kind='visibility'), dict(template, template_version=2),
                dict(template, data={key: value for key,value in data.items() if key != 'grid'}),
                dict(template, data=dict(data, scale=0))):
        with pytest.raises(native_runtime.NativeCoreError):
            native_runtime.drawing_sheet(target, 'top', **bad)

    path = tmp_path/'sheet.template.json'
    path.write_text(json.dumps(template))
    cli = [sys.executable,'-m','bikecraft.cli','sheet',
           str(FIXTURES/'assembly_flat.json'),'--view','top','--template',str(path)]
    assert subprocess.check_output(cli, text=True).strip() == expected['svg']
    pdf = native_runtime.drawing_pdf([dict(document=target,view='top',settings=template)])
    assert subprocess.check_output([*cli,'--format','pdf']) == base64.b64decode(pdf['content_base64'])
    with pytest.raises(subprocess.CalledProcessError):
        subprocess.check_output([*cli,'--paper','a4'], stderr=subprocess.PIPE)

    env = {**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    server = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(server) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            response = await session.call_tool('drawing_sheet', {
                'document':target,'view':'top','template':template,
            })
            assert not response.isError
            assert decode_result(response) == expected
