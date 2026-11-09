"""Strict interior witnesses for nonlocal 3D annular wall overlap."""
import copy
import json
import math
from pathlib import Path

import pytest
from bikecraft import native_runtime, reference_engine
from bikecraft.models import FrameSpec
from bikecraft.specifications import from_geometry


def run(engine, operation, payload):
    response = engine({'contract_version':1, 'operation':operation, 'payload':payload})
    assert response['ok'], response
    return response['result']


def dot(a,b): return sum(x*y for x,y in zip(a,b))
def sub(a,b): return [x-y for x,y in zip(a,b)]
def cross(a,b): return [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]
def norm(a): return math.sqrt(dot(a,a))


def independent_section(segments, station):
    segment = next(item for item in segments if station <= item['s1_mm'])
    fraction = (station-segment['s0_mm'])/(segment['s1_mm']-segment['s0_mm'])
    if segment['kind'] == 'line':
        tangent = sub(segment['end_mm'],segment['start_mm'])
        tangent = [v/norm(tangent) for v in tangent]
        point = [a+(b-a)*fraction for a,b in zip(segment['start_mm'],segment['end_mm'])]
    else:
        # Independent sine interpolation between end radii, not the witness algorithm.
        angle = segment['angle_rad']
        left, right = math.sin(angle*(1-fraction))/math.sin(angle), math.sin(angle*fraction)/math.sin(angle)
        center = segment['center_mm']
        point = [c+left*(a-c)+right*(b-c) for c,a,b in zip(center,segment['start_mm'],segment['end_mm'])]
        tangent = cross(segment['normal'],sub(point,center))
        tangent = [v/norm(tangent) for v in tangent]
    return point,tangent


def test_noncoplanar_wall_overlap_witness_and_parity():
    doc = run(reference_engine.execute,'project.rear_triangle',{'document':from_geometry(FrameSpec()).model_dump(mode='json')})['document']
    patch = json.loads(Path('tests/fixtures/core_contract/v1/stay-envelope-close.json').read_text())
    doc['geometry']['rear_triangle']['stays']['chain_left'].update(patch)
    original = copy.deepcopy(doc)
    solutions = [run(engine,'frame.solve',{'document':doc})['rear_triangle']['stays']['chain_left']
                 for engine in (reference_engine.execute,native_runtime.execute)]
    assert doc == original
    for stay in solutions:
        assert stay['self_intersection_status'] == 'overlap'
        # Existing conservative envelope result remains an independent inconclusive result.
        assert stay['continuous_envelope']['status'] == 'inconclusive'
        witness = stay['self_intersection_witness']
        s,t = witness['stations_mm']; point = witness['point_mm']
        assert t-s > math.pi*min(b['radius_mm'] for b in patch['bends'])
        sections = [independent_section(stay['segments'],station) for station in (s,t)]
        assert norm(cross(sections[0][1], sections[1][1])) > .01
        for (center,tangent), radial in zip(sections,witness['radial_mm'],strict=True):
            delta = sub(point,center)
            assert abs(dot(delta,tangent)) < 1e-7
            assert norm(delta) == pytest.approx(radial, abs=1e-7)
            assert 33.00001 < radial < 34.99999
    a,b = [stay['self_intersection_witness'] for stay in solutions]
    assert a['stations_mm'] == pytest.approx(b['stations_mm'],abs=1e-7)
    assert a['point_mm'] == pytest.approx(b['point_mm'],abs=1e-7)


@pytest.mark.parametrize('engine',[reference_engine.execute,native_runtime.execute],ids=['reference','native'])
def test_no_positive_witness_is_not_a_clearance_claim(engine):
    doc = run(engine,'project.rear_triangle',{'document':from_geometry(FrameSpec()).model_dump(mode='json')})['document']
    separated = run(engine,'frame.solve',{'document':doc})['rear_triangle']['stays']['chain_left']
    assert separated['self_intersection_status'] == 'not_certified'
    assert 'self_intersection_witness' not in separated
    patch = json.loads(Path('tests/fixtures/core_contract/v1/stay-envelope-close.json').read_text())
    patch['wall_mm'] = 1e-6  # Below strict witness margin, deliberately never claimed as overlap.
    doc['geometry']['rear_triangle']['stays']['chain_left'].update(patch)
    thin = run(engine,'frame.solve',{'document':doc})['rear_triangle']['stays']['chain_left']
    assert thin['continuous_envelope']['status'] == 'inconclusive'
    assert thin['self_intersection_status'] == 'not_certified'
    assert 'self_intersection_witness' not in thin


def test_near_tangent_sections_are_not_promoted_to_proven_overlap():
    from bikecraft.rear_triangle import _stay_wall_intersection
    # Synthetic separated parameter intervals isolate the section predicate;
    # the intervening arc is deliberately distant and is not a bike fixture.
    segments = [
        {'kind':'line','start_mm':[0,0,-50], 'end_mm':[0,0,50], 's0_mm':0,'s1_mm':100},
        {'kind':'arc','start_mm':[1000100,1000000,1000000], 'center_mm':[1000000]*3,
         'normal':[0,0,1], 'radius_mm':100, 'angle_rad':3, 's0_mm':100,'s1_mm':400},
        {'kind':'line','start_mm':[-50,69.999999,0], 'end_mm':[50,69.999999,0], 's0_mm':400,'s1_mm':500},
    ]
    assert _stay_wall_intersection(segments,70,2) is None
    segments[-1]['start_mm'][1] = segments[-1]['end_mm'][1] = 69.9
    witness = _stay_wall_intersection(segments,70,2)
    assert witness is not None
    assert witness['radial_mm'] == pytest.approx([34.95,34.95],abs=1e-9)
