"""Drivetrain display and CAD use the resolved study primitives."""
import math
import re
from pathlib import Path

import pytest

from bikecraft.assembly import AssemblyDocument, resolve_assembly
from bikecraft.drawing import draw_assembly
from bikecraft.solidcraft import validate_drivetrain_bounds, BuildValidationError


def sample():
    document=AssemblyDocument.model_validate_json(Path('examples/albarda-custom-assembly.json').read_text())
    resolved=resolve_assembly(document)
    resolved['drivetrain']={'primitives':[
        {'id':'chainring_0','kind':'annulus','center_mm':[0,-45,0],'axis':[0,1,0],
         'outer_radius_mm':100,'inner_radius_mm':95,'thickness_mm':2},
        {'id':'cog_0','kind':'annulus','center_mm':[-500,-45,70],'axis':[0,1,0],
         'outer_radius_mm':40,'inner_radius_mm':35,'thickness_mm':2},
        {'id':'crank_right','kind':'oriented_box','center_mm':[60,-70,60],
         'x_axis':[2**-.5,0,2**-.5],'y_axis':[0,1,0],'z_axis':[-2**-.5,0,2**-.5],
         'dimensions_mm':[170,12,18]},
        {'id':'spindle','kind':'cylinder','start_mm':[0,-35,0],'end_mm':[0,35,0],'diameter_mm':24}]}
    return document,resolved


@pytest.mark.parametrize('view', ['side','top'])
def test_study_primitives_are_selectable_and_inside_view(view):
    document,resolved=sample()
    svg=draw_assembly(document,view,resolved=resolved)
    assert 'data-drivetrain="crankset"' in svg and 'data-drivetrain="cassette"' in svg
    assert 'data-drivetrain-part="crank_right"' in svg
    assert 'data-drivetrain-part="chainring_0" data-drive-index="0"' in svg
    assert 'data-drivetrain-part="cog_0" data-drive-index="0"' in svg
    x0,y0,w,h=map(float,re.search(r'viewBox="([^"]+)"',svg).group(1).split())
    polygon=re.search(r'data-drivetrain-part="crank_right"><polygon points="([^"]+)"',svg).group(1)
    for pair in polygon.split():
        x,y=map(float,pair.split(',')); assert x0<=x<=x0+w and y0<=y<=y0+h


def test_validation_checks_annulus_hole_and_volume():
    _,resolved=sample(); ring=resolved['drivetrain']['primitives'][0]
    volume=math.pi*(100**2-95**2)*2
    body={'name':'drivetrain_chainring_0','closed':True,'bbox':{'min':[-100,-46,-100],'max':[100,-44,100]},'volume_mm3':volume}
    subset={'drivetrain':{'primitives':[ring]}}
    assert validate_drivetrain_bounds(subset,{'bodies':[body]})[0]['passed']
    body['volume_mm3']=math.pi*100**2*2
    with pytest.raises(BuildValidationError): validate_drivetrain_bounds(subset,{'bodies':[body]})


@pytest.mark.parametrize('view',['side','top'])
@pytest.mark.parametrize('phase',[0,37])
def test_native_reference_views_share_drivetrain_geometry(view,phase):
    import xml.etree.ElementTree as ET
    from bikecraft import native_runtime
    from bikecraft.assembly import add_drivetrain
    from bikecraft.reference_preview import reference_preview
    frame=AssemblyDocument.model_validate_json(Path('examples/albarda-custom-assembly.json').read_text())
    document=add_drivetrain(frame)
    document=document.model_copy(update={'drivetrain':document.drivetrain.model_copy(update={'crank_phase_deg':phase})})
    py=reference_preview(document,view)
    native=native_runtime.preview(document.model_dump(mode='json'),view)
    assert native['drivetrain']['metrics']['selected']['ratio']==pytest.approx(py['drivetrain']['metrics']['selected']['ratio'])
    a=ET.fromstring(native['svg']); b=ET.fromstring(py['svg']); ns={'s':'http://www.w3.org/2000/svg'}
    assert [float(x) for x in a.get('viewBox').split()]==pytest.approx([float(x) for x in b.get('viewBox').split()],abs=.001)
    for part in ('chainring_0','cog_0','crank_right','pedal_left','spindle'):
        nodes=[root.find(f'.//s:g[@data-drivetrain-part="{part}"]',ns) for root in (a,b)]
        assert all(node is not None for node in nodes)
        assert nodes[0][0].tag==nodes[1][0].tag
        if nodes[0][0].tag.endswith('polygon'):
            coords=lambda node: [float(v) for pair in node[0].get('points').split() for v in pair.split(',')]
            assert coords(nodes[0])==pytest.approx(coords(nodes[1]),abs=.001)
