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
    points=re.search(r'data-seating="saddle"><polygon points="([^"]+)"',svg).group(1)
    for point in points.split():
        x,y=map(float,point.split(','))
        assert x0 <= x <= x0+width and y0 <= y <= y0+height


def test_cad_seating_bounds_checks_fail_for_changed_measurement():
    resolved=resolve_assembly(seating_document())
    bodies=[]
    for p in resolved['seating']['primitives']:
        if p['kind']=='ellipsoid':
            axes=[p['x_axis'],p['y_axis'],p['z_axis']]
            radii=[p['length_mm']/2,p['width_mm']/2,p['thickness_mm']/2]
            ext=[math.sqrt(sum((r*a[i])**2 for r,a in zip(radii,axes))) for i in range(3)]
            lower=[c-e for c,e in zip(p['center_mm'],ext)]
            upper=[c+e for c,e in zip(p['center_mm'],ext)]
        else:
            start,end=p['start_mm'],p['end_mm']
            length=math.dist(start,end)
            axis=[(b-a)/length for a,b in zip(start,end)]
            ext=[p['diameter_mm']/2*math.sqrt(max(0,1-v*v)) for v in axis]
            lower=[min(a,b)-e for a,b,e in zip(start,end,ext)]
            upper=[max(a,b)+e for a,b,e in zip(start,end,ext)]
        bodies.append({'name':'seating_'+p['id'],'bbox':{'min':lower,'max':upper}})
    assert len(validate_seating_bounds(resolved,{'bodies':bodies}))==len(bodies)
    bodies[-1]['bbox']['max'][0] += 1
    with pytest.raises(RuntimeError,match='seating_saddle'):
        validate_seating_bounds(resolved,{'bodies':bodies})


@pytest.mark.parametrize('view', ['side', 'top'])
def test_native_and_reference_share_seating_projection(view):
    import xml.etree.ElementTree as ET
    from bikecraft import native_runtime
    from bikecraft.studio import reference_preview
    document=seating_document()
    reference=reference_preview(document, view)
    actual=native_runtime.preview(document.model_dump(mode='json'), view)
    assert actual['seating']['datums']['saddle_reference'] == pytest.approx(reference['seating']['datums']['saddle_reference'])
    a=ET.fromstring(actual['svg']); b=ET.fromstring(reference['svg'])
    assert list(map(float,a.attrib['viewBox'].split())) == pytest.approx(list(map(float,b.attrib['viewBox'].split())), abs=.001)
    ns={'svg':'http://www.w3.org/2000/svg'}
    saddle_a=a.find('.//svg:g[@data-seating="saddle"]/svg:polygon',ns)
    saddle_b=b.find('.//svg:g[@data-seating="saddle"]/svg:polygon',ns)
    assert saddle_a is not None and saddle_b is not None
    coords=lambda node: [float(value) for point in node.attrib['points'].split() for value in point.split(',')]
    assert coords(saddle_a)==pytest.approx(coords(saddle_b), abs=.001)
