"""Read real workshop exports and compare with independently derived geometry.

The digital checks do not measure a printer or certify a physical joint.
"""
import io
import json
import math
from pathlib import Path
import re
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET

import pytest


ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / 'tests/fixtures/core_contract/v1/road.json'


@pytest.fixture
def stock_document(tmp_path):
    document = json.loads(FIXTURE.read_text())
    # Known cylindrical source and target; no dimensions are read from the
    # generated miter report or its production geometry.
    document['geometry']['tube_overrides'] = {'top_tube': {
        'source':'Independent circular stock', 'stock_length_mm':700,
        'stations':[{'s_mm':s, 'kind':'round', 'width_mm':35,
                     'height_mm':35, 'wall_mm':1} for s in (0,700)],
    }}
    filename = tmp_path/'input.json'
    filename.write_text(json.dumps(document))
    return filename, document['geometry']


def export(document_path, kind):
    return subprocess.check_output([sys.executable, '-m', 'bikecraft.cli', 'miter',
        str(document_path), 'top_head', '--format', kind], timeout=30)


def analytic_depth(geometry, source_radius, angle):
    # BB=(0,0), X forward, Z up. The fixture has a straight seat tube.
    # The centerline starts 40 mm below its cap by default (miter-templates.md).
    head = math.radians(geometry['head_angle'])
    seat = math.radians(geometry['seat_angle'])
    joint = (geometry['reach'] + geometry['top_joint_inset'] * math.cos(head),
             geometry['stack'] - geometry['top_joint_inset'] * math.sin(head))
    seat_station = geometry['seat_length'] - geometry.get('seat_joint_inset', 40)
    seat_joint = (-seat_station * math.cos(seat), seat_station * math.sin(seat))
    dx, dz = (seat_joint[0] - joint[0], seat_joint[1] - joint[1])
    length = math.hypot(dx,dz)
    axis = (dx/length,dz/length)
    seam = (axis[1],-axis[0])
    head_normal = (math.sin(head),math.cos(head))
    axis_projection = sum(a*b for a,b in zip(axis,head_normal))
    seam_projection = sum(a*b for a,b in zip(seam,head_normal))
    assert axis_projection < 0
    target_radius = geometry['head_od']/2
    # For a circular source generator, Y=r sin(theta). Projecting its point
    # onto the head-axis normal gives (axis_projection*t + r*cos(theta)*
    # seam_projection)^2 + Y^2 = target_radius^2. The inward root is below.
    return (-math.sqrt(target_radius**2 - (source_radius*math.sin(angle))**2)
            - source_radius*math.cos(angle)*seam_projection) / axis_projection


def expected_offsets(geometry, radius):
    base = analytic_depth(geometry,radius,0)
    return [-(analytic_depth(geometry,radius,angle)-base)
            for angle in (0,math.pi/2,math.pi,3*math.pi/2,2*math.pi)]


def assert_dxf_paths(paths, geometry):
    assert len(paths['OUTER']) == len(paths['INNER']) == 1
    assert any(len(points)==2 and math.dist(*points)==pytest.approx(100,abs=1e-6)
               for points in paths['SCALE'])
    for name,radius in (('OUTER',17.5),('INNER',16.5)):
        points = paths[name][0]
        assert len(points)==721
        assert points[-1][0]-points[0][0] == pytest.approx(math.pi*35,abs=1e-5)
        assert [points[i][1]-points[0][1] for i in (0,180,360,540,720)] == pytest.approx(
            expected_offsets(geometry,radius),abs=2e-5)


def test_dxf_metric_ruler_and_analytic_joint_contours(stock_document):
    filename, geometry = stock_document
    lines=export(filename,'dxf').decode('ascii').splitlines()
    tags=list(zip(lines[::2],lines[1::2],strict=True))
    assert any(tags[i]==('9','$INSUNITS') and tags[i+1]==('70','4') for i in range(len(tags)-1))
    paths={layer:[] for layer in ('OUTER','INNER','SCALE')}
    for index,tag in enumerate(tags):
        if tag != ('0','LWPOLYLINE'): continue
        end=next(i for i in range(index+1,len(tags)) if tags[i][0]=='0')
        body=tags[index+1:end];layer=next(value for code,value in body if code=='8')
        if layer not in paths: continue
        xs=[float(value) for code,value in body if code=='10']
        ys=[float(value) for code,value in body if code=='20']
        assert len(xs)==len(ys)==int(next(value for code,value in body if code=='90'))
        paths[layer].append(list(zip(xs,ys,strict=True)))
    assert_dxf_paths(paths,geometry)


def test_ezdxf_reads_metric_ruler_and_analytic_joint_contours(stock_document):
    ezdxf = pytest.importorskip('ezdxf', reason='Install ezdxf for independent DXF verification')
    filename, geometry = stock_document
    dxf = ezdxf.read(io.StringIO(export(filename,'dxf').decode('ascii')))
    audit = dxf.audit()
    assert not audit.errors and not audit.fixes
    assert dxf.header['$INSUNITS'] == 4  # millimetres
    entities = list(dxf.modelspace().query('LWPOLYLINE'))
    paths = {layer:[list(entity.get_points('xy')) for entity in entities if entity.dxf.layer == layer]
             for layer in ('OUTER','INNER','SCALE')}
    assert_dxf_paths(paths,geometry)


@pytest.mark.skipif(shutil.which('pdftocairo') is None, reason='Requires Poppler pdftocairo')
def test_poppler_reads_same_analytic_joint_contours_from_actual_pdf(stock_document,tmp_path):
    filename, geometry = stock_document
    pdf=tmp_path/'actual.pdf'; pdf.write_bytes(export(filename,'pdf'))
    svg=tmp_path/'rendered.svg'
    subprocess.run([shutil.which('pdftocairo'),'-svg',str(pdf),str(svg)],check=True,capture_output=True,timeout=20)
    root=ET.parse(svg).getroot()
    paths=[];ruler=[]
    for node in root.iter('{http://www.w3.org/2000/svg}path'):
        values=[tuple(map(float,p)) for p in re.findall(r'[ML]\s+(-?[\d.]+)\s+(-?[\d.]+)',node.get('d',''))]
        if len(values)>100: paths.append((values,bool(node.get('stroke-dasharray')),node.get('transform')))
        elif len(values)==2 and abs(values[0][1]-values[1][1])<1e-5 and 275<abs(values[1][0]-values[0][0])<290:
            ruler.append((abs(values[1][0]-values[0][0]),node.get('transform')))
    assert len(paths)==2 and len(ruler)==1
    assert {dashed for _,dashed,_ in paths} == {False,True}
    assert {transform for _,_,transform in paths} == {ruler[0][1]}
    transform=ruler[0][1]
    if transform:
        match=re.fullmatch(r'matrix\(([^)]+)\)',transform)
        assert match
        a,b,c,d,_,_=map(float,re.split(r'[,\s]+',match.group(1).strip()))
        assert abs(b)<1e-9 and abs(c)<1e-9 and abs(a)==pytest.approx(abs(d),abs=1e-9)
    scale=100/ruler[0][0]
    for points,dashed,_ in paths:
        radius=16.5 if dashed else 17.5
        start=points[0][0]; end=points[-1][0]
        # Paper is 0.10 mm thick. Looking in from the head with the
        # printed face out, increasing quarter turns run to the left.
        assert (start-end)*scale == pytest.approx(math.pi*(35+2*.10),abs=.01)
        measured=[]
        for fraction in (0,.25,.5,.75,1):
            x=start+(end-start)*fraction
            for left,right in zip(points,points[1:]):
                if right[0]-1e-6 <= x <= left[0]+1e-6 and right[0]<left[0]:
                    t=(x-left[0])/(right[0]-left[0]); measured.append((left[1]+t*(right[1]-left[1])-points[0][1])*scale);break
            else: raise AssertionError('Missing monotone contour interval')
        assert measured==pytest.approx(expected_offsets(geometry,radius),abs=.02)


def test_fixture_csv_contains_independently_calculated_setup_coordinates():
    import csv
    geometry=json.loads(FIXTURE.read_text())['geometry']
    text=subprocess.check_output([sys.executable,'-m','bikecraft.cli','workshop',str(FIXTURE),
        '--format','fixture-csv','--origin','rear_axle','--tilt-deg','12',
        '--head-lower-extension-mm','15','--head-upper-extension-mm','7'],text=True,timeout=30)
    rows={row['id']:row for row in csv.DictReader(io.StringIO(text))}
    def point(name):return tuple(float(rows[name][key]) for key in ('x_mm','y_mm','z_mm'))
    theta=math.radians(12);head=math.radians(geometry['head_angle'])
    rear_x=-math.sqrt(geometry['chainstay']**2-geometry['bb_drop']**2)
    def fixture(x,y,z):
        x-=rear_x;z-=geometry['bb_drop']
        return (x*math.cos(theta)-z*math.sin(theta),y,x*math.sin(theta)+z*math.cos(theta))
    assert point('rear_axle') == (0,0,0)
    assert point('bb_left') == pytest.approx(fixture(0,geometry['bb_width']/2,0),abs=1e-6)
    assert point('rear_drive') == pytest.approx((0,-geometry['rear_old']/2,0),abs=1e-6)
    lower=(geometry['reach']+(geometry['head_length']+15)*math.cos(head),0,
           geometry['stack']-(geometry['head_length']+15)*math.sin(head))
    upper=(geometry['reach']-7*math.cos(head),0,geometry['stack']+7*math.sin(head))
    assert point('head_lower_support') == pytest.approx(fixture(*lower),abs=1e-6)
    assert point('head_upper_support') == pytest.approx(fixture(*upper),abs=1e-6)
    assert math.dist(point('head_lower_support'),point('head_upper_support')) == pytest.approx(
        geometry['head_length']+22,abs=2e-6)
