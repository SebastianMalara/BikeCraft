"""Geometric witnesses for revision alignment and photo calibration."""
from copy import deepcopy
import csv
import io
import json
import math
import os
from pathlib import Path
import subprocess
import sys
from xml.etree import ElementTree as ET

import pytest

from bikecraft import native_runtime

FIXTURES = Path('tests/fixtures/core_contract/v1')


def load(name):
    return json.loads((FIXTURES / f'{name}.json').read_text())


def test_rear_axle_alignment_preserves_revisions_and_reports_original_dimensions():
    current, reference = load('gravel'), load('road')
    result = native_runtime.drawing_compare(current, reference, 'rear_axle')
    a, b = [result[key]['datums_mm']['rear_axle'] for key in ('current','reference')]
    dx, dz = result['reference_offset_mm']
    assert [b[0]+dx, b[1]+dz] == pytest.approx(a)
    assert dz == pytest.approx(5.511448, abs=1e-6)
    assert result['current']['revision'] == native_runtime.drawing_sheet(current)['sheet']['revision']
    assert result['reference']['revision'] != result['current']['revision']
    assert next(row for row in result['deltas'] if row['id']=='bb_drop')['delta'] == pytest.approx(dz)
    root = ET.fromstring(result['svg'])
    [ref, active] = [node for node in root if node.attrib.get('data-comparison-layer')]
    assert ref.attrib['data-comparison-layer'] == 'reference'
    assert active.attrib['data-comparison-layer'] == 'current'
    x,y,w,h = result['reference']['view_box']
    assert [float(ref[0].attrib[key]) for key in ('x','y','width','height')] == pytest.approx([x+dx,y-dz,w,h])
    assert all(token not in result['svg'] for token in ('data-drag=', 'bike-grid', '>BB '))
    cli = [sys.executable,'-m','bikecraft.cli','drawing-compare',str(FIXTURES/'gravel.json'),
           str(FIXTURES/'road.json'),'--format','svg','--anchor','rear_axle']
    assert subprocess.check_output(cli,text=True).strip() == result['svg']


@pytest.mark.asyncio
async def test_delta_csv_has_revision_identity_and_matches_cli_and_mcp(tmp_path):
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from bikecraft.solidcraft import decode_result

    current, reference = load('gravel'), load('road')
    name = '=HYPERLINK("A","B")'
    current['geometry']['name'] = name
    reference['geometry']['name'] = 'Strada, prova'
    result = native_runtime.drawing_compare(current, reference, 'rear_axle')
    parsed = list(csv.DictReader(io.StringIO(result['csv'], newline='')))
    assert len(parsed) == len(result['deltas'])
    for row, delta in zip(parsed, result['deltas'], strict=True):
        assert row['reference_project'] == 'Strada, prova'
        assert row['current_project'] == "'" + name
        assert row['reference_revision'] == result['reference']['revision']
        assert row['current_revision'] == result['current']['revision']
        assert row['anchor'] == 'rear_axle'
        assert (row['field'], row['label'], row['unit']) == (delta['id'], delta['label'], delta['unit'])
        for key in ('reference', 'current', 'delta'):
            assert float(row[key]) == pytest.approx(delta[key], abs=0.0000005)
    assert next(row for row in parsed if row['field'] == 'bb_drop')['delta'] == '5.511448'

    current_path, reference_path = tmp_path/'current.json', tmp_path/'reference.json'
    current_path.write_text(json.dumps(current))
    reference_path.write_text(json.dumps(reference))
    args = [sys.executable,'-m','bikecraft.cli','drawing-compare',str(current_path),str(reference_path),
            '--anchor','rear_axle','--format','csv']
    assert subprocess.check_output(args) == result['csv'].encode('utf-8')
    english = native_runtime.drawing_compare(current, reference, 'rear_axle', language='en')
    assert native_runtime.drawing_compare(current, reference, 'rear_axle', language='it') == result
    assert english['view_box'] == result['view_box']
    assert english['reference_offset_mm'] == result['reference_offset_mm']
    assert ET.fromstring(english['svg']).attrib['aria-label'] == 'Geometry comparison'
    def paths(result):
        return [node.attrib['d'] for node in ET.fromstring(result['svg']).iter('{http://www.w3.org/2000/svg}path')]
    assert paths(english) == paths(result)
    for row, original in zip(csv.DictReader(io.StringIO(english['csv'])), parsed, strict=True):
        assert {key: value for key, value in row.items() if key != 'label'} == {
            key: value for key, value in original.items() if key != 'label'}
    assert 'Wheelbase' in english['csv']
    assert subprocess.check_output([*args, '--language', 'en']) == english['csv'].encode('utf-8')
    env = {**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    server = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(server) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            response = await session.call_tool('drawing_compare', {
                'current':current, 'reference':reference, 'anchor':'rear_axle',
            })
            assert not response.isError
            assert decode_result(response)['csv'] == result['csv']
            response = await session.call_tool('drawing_compare', {
                'current':current, 'reference':reference, 'anchor':'rear_axle', 'language':'en',
            })
            assert not response.isError
            assert decode_result(response) == english


@pytest.mark.parametrize('fixture', ['road', 'assembly_flat'])
def test_compare_reports_frame_evidence_separately_from_geometry(fixture):
    reference = native_runtime.run('document.normalize', {'document':load(fixture)})['document']
    current = deepcopy(reference)
    frame = current.get('frame', current)
    before = deepcopy(frame['evidence']['reach'])
    measurement = {'basis':'measured', 'reference':'Workshop log 17', 'note':'Reach from the fixture datum.'}
    frame['evidence']['reach'] = measurement
    result = native_runtime.drawing_compare(current, reference)
    assert result['evidence_changes'] == [{'field':'reach', 'before':before, 'after':measurement}]
    assert all(row['delta'] == 0 for row in result['deltas'])
    assert result['current']['revision'] != result['reference']['revision']
    assert all('Workshop log 17' not in result[key] for key in ('svg','csv'))
    assert native_runtime.drawing_compare(current, current)['evidence_changes'] == []


def test_current_layer_and_validation():
    result = native_runtime.drawing_compare(load('road'))
    assert result['reference'] is None
    assert result['evidence_changes'] == []
    assert 'csv' not in result
    assert result['current']['datums_mm']['bb'] == [0,0]
    assert result['view_box'] == result['current']['view_box']
    with pytest.raises(native_runtime.NativeCoreError,match='Riferimento'):
        native_runtime.drawing_compare(load('road'), {'document_version':42})
    with pytest.raises(native_runtime.NativeCoreError):
        native_runtime.drawing_compare(load('road'), load('gravel'), 'not-an-anchor')


def test_calibration_recovers_rotation_scale_and_third_point():
    src = [(250,180), (695,284), (402,470)]
    scale, angle, tx, ty = 0.8, 0.19, -230, -700

    def truth(p):
        x,y=p
        return (tx+scale*(x*math.cos(angle)-y*math.sin(angle)),
                ty+scale*(x*math.sin(angle)+y*math.cos(angle)))

    dst = [(x,-y) for x,y in map(truth,src)]
    result = native_runtime.photo_calibration((1200,800), src[:2], dst[:2])
    assert result['scale_mm_per_px'] == pytest.approx(scale)
    assert result['rotation_svg_deg'] == pytest.approx(math.degrees(angle))
    assert native_runtime.photo_calibration((1200,800), src[:2], dst[:2], language='en') == result
    a,b,c,d,e,f = result['matrix_svg']
    x,y = src[2]
    assert (a*x+c*y+e, b*x+d*y+f) == pytest.approx(truth(src[2]),abs=1e-10)
    for pixels, targets in [([(0,0),(0,0)],dst[:2]), ([(0,0),(1201,1)],dst[:2]),
                             (src[:2],[(0,0),(0,0)])]:
        with pytest.raises(native_runtime.NativeCoreError):
            native_runtime.photo_calibration((1200,800),pixels,targets)
    with pytest.raises(native_runtime.NativeCoreError, match='at least one pixel apart'):
        native_runtime.photo_calibration((1200,800), [src[0]] * 2, dst[:2], language='en')
