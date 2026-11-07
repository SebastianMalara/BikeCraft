"""Numerical witnesses for the finite, variable-wall manufacturing study."""
from copy import deepcopy
import json
from math import cos, dist, pi, sin
from pathlib import Path
import xml.etree.ElementTree as ET

import pytest

from bikecraft import native_runtime


FIXTURES = Path(__file__).parent / 'fixtures/core_contract/v1'
SVG = '{http://www.w3.org/2000/svg}'


def fixture(name):
    return json.loads((FIXTURES / f'{name}.json').read_text())


def solve(document, joint, **options):
    return native_runtime.run('frame.miter', {'document':document, 'joint':joint, **options})


def add(a, b):
    return [x + y for x, y in zip(a, b, strict=True)]


def scale(a, s):
    return [x * s for x in a]


def test_miter_taper_against_numerical_surface_and_butting():
    result = solve(fixture('road'), 'top_head', head_diameters_mm=[55, 48])
    source, target = result['source'], result['target']
    start, end = target['start_mm'], target['end_mm']
    axis = scale(add(end, scale(start, -1)), 1 / dist(start, end))
    lower, upper = [v/2 for v in target['outside_diameters_mm']]
    stations = source['wall_stations_from_joint_mm']
    assert result['status'] == 'lateral_contact'
    assert target['diameter_basis'] == 'explicit_analysis_input'
    changed_wall = False
    for i in range(0, 720, 45):
        angle = i * pi / 360
        radial = add(scale(source['seam_direction'], cos(angle)),
                     scale(source['quarter_turn_direction'], sin(angle)))
        for side in ('outer','inner'):
            def point_and_residual(s):
                w = 0.
                if side == 'inner':
                    (a,w0),(b,w1) = next((p,q) for p,q in zip(stations, stations[1:]) if p[0] <= s <= q[0])
                    w = w0 + (w1-w0) * ((s-a)/(b-a))
                point = add(add(source['origin_mm'], scale(source['inward_axis'], s)),
                            scale(radial, source['diameter_mm']/2 - w))
                station = sum((v - o)*e for v,o,e in zip(point,start,axis,strict=True))
                projection = add(start, scale(axis, station))
                return point, dist(point,projection) - (lower + (upper-lower)*station/dist(start,end)), w
            lo, hi = 0., 80.
            assert point_and_residual(lo)[1] < 0 < point_and_residual(hi)[1]
            for _ in range(52):
                mid = (lo + hi)/2
                if point_and_residual(mid)[1] <= 0:
                    lo = mid
                else:
                    hi = mid
            actual = result['samples'][i][side]
            assert actual['axial_mm'] == pytest.approx((lo+hi)/2, abs=1e-8)
            point, _, wall = point_and_residual((lo+hi)/2)
            assert actual['point_mm'] == pytest.approx(point, abs=1e-8)
            if side == 'inner' and abs(wall-stations[0][1]) > 0.01:
                changed_wall = True
    assert changed_wall


def test_miter_finite_head_and_physical_svg_scale():
    result = solve(fixture('road'), 'down_head')
    assert result['status'] == 'target_end_contact'
    assert result['end_contact_generators'] > 0
    target = result['target']
    axis = scale(add(target['end_mm'], scale(target['start_mm'],-1)), 1/dist(target['start_mm'],target['end_mm']))
    for row in result['samples']:
        for side in ('outer','inner'):
            cut = row[side]
            station = sum((p-o)*a for p,o,a in zip(cut['point_mm'],target['start_mm'],axis,strict=True))
            assert -1e-7 <= station <= dist(target['start_mm'],target['end_mm'])+1e-7
            if cut['on_target_end']:
                assert station == pytest.approx(0., abs=1e-7)
    root = ET.fromstring(result['template_svg'])
    assert float(root.attrib['width'].removesuffix('mm')) == float(root.attrib['viewBox'].split()[2])
    assert float(root.attrib['height'].removesuffix('mm')) == float(root.attrib['viewBox'].split()[3])
    outer, inner = root.findall('.//' + SVG + 'polyline')
    outer_x = [float(p.split(',')[0]) for p in outer.attrib['points'].split()]
    assert outer_x[-1]-outer_x[0] == pytest.approx(pi*result['source']['diameter_mm'],abs=1e-6)
    assert len(outer_x) == 721
    assert 'stroke-dasharray' in inner.attrib
    ruler = root.find(f".//{SVG}path[@id='scale-100mm']")
    assert ' h100 ' in ruler.attrib['d']


def test_miter_assembly_and_unsupported_inputs():
    doc = fixture('assembly_flat')
    original = deepcopy(doc)
    result = solve(doc, 'down_bb')
    assert result['target']['diameter_basis'] == 'project'
    assert result['source']['origin_mm'] == [0,0,0]
    assert doc == original
    for options in ({'joint':'invalid'}, {'joint':'down_bb','head_diameters_mm':[52,44]},
                    {'joint':'top_head','head_diameters_mm':[52,2]}, {'joint':'top_head','head_diameters_mm':[52]}):
        response = native_runtime.execute({'contract_version':1,'operation':'frame.miter','payload':{'document':doc,**options}})
        assert not response['ok']
        assert 'result' not in response
    result = solve(fixture('road'), 'top_head', head_diameters_mm=[30,30])
    assert result['status'] == 'incomplete'
    assert result['template_svg'] is None


def test_miter_accepts_custom_round_stock_and_rejects_oval():
    doc = fixture('road')
    stations = [
        {'s_mm':s, 'kind':'round', 'width_mm':28, 'height_mm':28, 'wall_mm':w}
        for s,w in ((0,1.1),(485,0.6),(650,0.9))
    ]
    doc['geometry']['tube_overrides'] = {'top_tube': {
        'stock_length_mm':650, 'source':'Witness stock', 'stations':stations,
    }}
    result = solve(doc, 'top_head')
    assert result['source']['stock_code'] == 'CUSTOM'
    assert result['source']['stock_source'] == 'Witness stock'
    assert result['wrap_mm'] == pytest.approx(28*pi)
    for station in stations:
        station.update(kind='oval',width_mm=27)
    with pytest.raises(native_runtime.NativeCoreError, match='straight round source'):
        solve(doc, 'top_head')
