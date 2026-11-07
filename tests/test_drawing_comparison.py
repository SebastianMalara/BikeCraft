"""Geometric witnesses for revision alignment and photo calibration."""
import json
import math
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
    assert dz == 5
    assert result['current']['revision'] == native_runtime.drawing_sheet(current)['sheet']['revision']
    assert result['reference']['revision'] != result['current']['revision']
    assert next(row for row in result['deltas'] if row['id']=='bb_drop')['delta'] == 5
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


def test_current_layer_and_validation():
    result = native_runtime.drawing_compare(load('road'))
    assert result['reference'] is None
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
    a,b,c,d,e,f = result['matrix_svg']
    x,y = src[2]
    assert (a*x+c*y+e, b*x+d*y+f) == pytest.approx(truth(src[2]),abs=1e-10)
    for pixels, targets in [([(0,0),(0,0)],dst[:2]), ([(0,0),(1201,1)],dst[:2]),
                             (src[:2],[(0,0),(0,0)])]:
        with pytest.raises(native_runtime.NativeCoreError):
            native_runtime.photo_calibration((1200,800),pixels,targets)
