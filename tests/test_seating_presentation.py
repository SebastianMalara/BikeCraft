"""The generic seating proxy uses the same resolved datums in views and CAD."""
import json
import math
import re
from pathlib import Path

import pytest

from bikecraft.assembly import AssemblyDocument, resolve_assembly
from bikecraft.drawing import draw_assembly
from bikecraft.seating import SeatingSpec
from bikecraft.solidcraft import validate_seating_bounds


def seating_document():
    doc = AssemblyDocument.model_validate_json(Path('examples/albarda-custom-assembly.json').read_text())
    return doc.model_copy(update={'seating': SeatingSpec(saddle_tilt_deg=12, saddle_fore_aft_mm=30,
                                                         saddle_width_mm=260, exposed_length_mm=320)})


@pytest.mark.parametrize('view', ['side', 'top'])
def test_seating_is_selectable_and_inside_viewbox(view):
    doc=seating_document()
    resolved=resolve_assembly(doc)
    svg=draw_assembly(doc, view, resolved=resolved)
    assert 'data-seating="post"' in svg and 'data-seating="saddle"' in svg
    x0,y0,width,height=map(float,re.search(r'viewBox="([^"]+)"',svg).group(1).split())
    path=re.search(r'data-saddle-shell="true" d="([^"]+)"',svg).group(1)
    values=[float(v) for v in re.findall(r'-?\d+\.\d+',path)]
    for x,y in zip(values[::2],values[1::2]):
        assert x0 <= x <= x0+width and y0 <= y <= y0+height


def test_cad_seating_bounds_checks_fail_for_changed_measurement():
    resolved=resolve_assembly(seating_document())
    post=next(p for p in resolved['seating']['primitives'] if p['id']=='seatpost_body')
    start,end=post['start_mm'],post['end_mm']
    length=math.dist(start,end)
    axis=[(b-a)/length for a,b in zip(start,end)]
    ext=[post['diameter_mm']/2*math.sqrt(max(0,1-v*v)) for v in axis]
    lower=[min(a,b)-e for a,b,e in zip(start,end,ext)]
    upper=[max(a,b)+e for a,b,e in zip(start,end,ext)]
    measured={'bodies':[{'name':'seating_seatpost_body','bbox':{'min':lower,'max':upper}}]}
    subset={'seating':{'primitives':[post]}}
    assert validate_seating_bounds(subset,measured)[0]['passed']
    upper[0] += 1
    with pytest.raises(RuntimeError,match='seating_seatpost_body'):
        validate_seating_bounds(subset,measured)


@pytest.mark.parametrize('view', ['side', 'top'])
def test_native_and_reference_share_seating_projection(view):
    import xml.etree.ElementTree as ET
    from bikecraft import native_runtime
    from bikecraft.reference_preview import reference_preview
    document=seating_document()
    reference=reference_preview(document, view)
    actual=native_runtime.preview(document.model_dump(mode='json'), view)
    assert actual['seating']['datums']['saddle_reference'] == pytest.approx(reference['seating']['datums']['saddle_reference'])
    a=ET.fromstring(actual['svg']); b=ET.fromstring(reference['svg'])
    assert list(map(float,a.attrib['viewBox'].split())) == pytest.approx(list(map(float,b.attrib['viewBox'].split())), abs=.001)
    ns={'svg':'http://www.w3.org/2000/svg'}
    saddle_a=a.find('.//svg:g[@data-seating="saddle"]/svg:path[@data-saddle-shell]',ns)
    saddle_b=b.find('.//svg:g[@data-seating="saddle"]/svg:path[@data-saddle-shell]',ns)
    assert saddle_a is not None and saddle_b is not None
    coords=lambda node: [float(value) for value in re.findall(r'-?\d+\.\d+',node.attrib['d'])]
    assert coords(saddle_a)==pytest.approx(coords(saddle_b), abs=.001)


def test_generic_shell_has_wide_rear_narrow_nose_and_raised_tail():
    seating=resolve_assembly(seating_document())['seating']
    shell=next(p for p in seating['primitives'] if p['kind']=='saddle_shell')
    sections=shell['sections']
    rear=max((p for p in sections if p['x_mm'] < 0), key=lambda p:p['half_width_mm'])
    nose=min(sections,key=lambda p:abs(p['x_mm']-.4*shell['length_mm']))
    center=min(sections,key=lambda p:abs(p['x_mm']))
    assert rear['half_width_mm'] > 2*nose['half_width_mm']
    assert rear['top_mm'] > center['top_mm']
    assert rear['top_mm']-rear['bottom_mm'] > nose['top_mm']-nose['bottom_mm']
    rails=[p for p in seating['primitives'] if p['id'].startswith('saddle_rail_')]
    assert len(rails)==20 and all(p['diameter_mm'] < 10 for p in rails)


def test_tilted_thick_saddle_top_contains_section_projections():
    doc=seating_document().model_copy(update={'seating': SeatingSpec(saddle_tilt_deg=44,
        saddle_length_mm=499, saddle_width_mm=31, saddle_thickness_mm=149)})
    resolved=resolve_assembly(doc)
    shell=next(p for p in resolved['seating']['primitives'] if p['kind']=='saddle_shell')
    svg=draw_assembly(doc,'top',resolved=resolved)
    x0,y0,w,h=map(float,re.search(r'viewBox="([^"]+)"',svg).group(1).split())
    assert svg.count('<ellipse ') == len(shell['sections'])
    for section in shell['sections']:
        z=(section['top_mm']+section['bottom_mm'])/2
        cx=shell['origin_mm'][0]+section['x_mm']*shell['x_axis'][0]+z*shell['z_axis'][0]
        cy=-(shell['origin_mm'][1]+section['x_mm']*shell['x_axis'][1]+z*shell['z_axis'][1])
        rx=abs(shell['z_axis'][0])*(section['top_mm']-section['bottom_mm'])/2
        ry=abs(shell['y_axis'][1])*section['half_width_mm']
        assert x0 <= cx-rx and cx+rx <= x0+w
        assert y0 <= cy-ry and cy+ry <= y0+h


def test_smoothing_control_hulls_stay_between_resolved_points():
    from bikecraft.drawing import _smooth_closed_path
    points=[(0,0),(1,3),(50,3),(51,-10),(0,-9)]
    _,controls=_smooth_closed_path(points)
    for index,point in enumerate(points):
        following=points[(index+1)%len(points)]
        for control in controls[index*2:index*2+2]:
            for axis in (0,1):
                assert min(point[axis],following[axis]) <= control[axis] <= max(point[axis],following[axis])
