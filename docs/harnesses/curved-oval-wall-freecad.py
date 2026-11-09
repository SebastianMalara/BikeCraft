"""Measure complete inner-to-outer STEP section distance inside both bends."""
import hashlib
import json
import math
from pathlib import Path
import sys

import FreeCAD as App
import Part
from BOPTools import SplitAPI


def witness(step, tube):
    solids = Part.read(str(step)).Solids
    # Fixed index for curved-section-generate.py --curved-oval only.
    assert len(solids) == 10
    shape = solids[4]
    assert shape.isValid() and 37_000 < shape.Volume < 39_000
    segments = [segment for segment in tube['path']['segments'] if segment['kind'] == 'arc']
    assert len(segments) == 2
    assert all(segment['radius_mm'] == 80 for segment in segments)
    for arc in segments:
        station = (arc['s0_mm'] + arc['s1_mm']) / 2
        # This measures the loft between two supplied sections.
        assert all(abs(section['s_mm'] - station) > 1 for section in tube['sections'])
        center = App.Vector(*arc['center_mm'])
        axis = App.Vector(*arc['normal'])
        start = App.Vector(*arc['start_mm']) - center
        radial = App.Rotation(axis, math.degrees(arc['angle_rad']) / 2).multVec(start)
        point = center + radial
        normal = axis.cross(radial)
        normal.normalize()
        plane = Part.makePlane(2000, 2000, point, normal)
        plane.translate(point - plane.CenterOfMass)
        halves = SplitAPI.slice(shape, [plane], 'Split').Solids
        assert len(halves) == 2 and all(half.isValid() and half.isClosed() for half in halves)
        measured = []
        for half in halves:
            face, = [face for face in half.Faces if isinstance(face.Surface, Part.Plane)
                     and abs((face.CenterOfMass - point).dot(normal)) < 1e-5
                     and abs(face.normalAt(0, 0).dot(normal)) > 1 - 1e-8]
            assert len(face.Wires) == 2 and all(wire.isClosed() and wire.isValid() for wire in face.Wires)
            inner, outer = sorted(face.Wires, key=lambda wire: Part.Face(wire).Area)
            assert 650 < Part.Face(inner).Area < 665
            assert 730 < Part.Face(outer).Area < 740
            distance, pairs, _ = outer.distToShape(inner)
            assert pairs and distance > 0
            for outer_point, inner_point in pairs:
                assert abs((outer_point - inner_point).Length - distance) < 1e-7
                assert abs((outer_point - point).dot(normal)) < 1e-6
                assert abs((inner_point - point).dot(normal)) < 1e-6
            measured.append({'distance_mm': distance, 'normal_sign': face.normalAt(0, 0).dot(normal),
                             'pairs_mm': [[list(a), list(b)] for a, b in pairs]})
        assert measured[0]['normal_sign'] * measured[1]['normal_sign'] < 0
        assert abs(measured[0]['distance_mm'] - measured[1]['distance_mm']) < 1e-6
        yield {'station_mm': station, 'point_mm': list(point), 'tangent': list(normal), 'halves': measured}


def main(folder, output):
    plan = json.loads((folder / 'plan.json').read_text())
    tube = plan['geometry']['tubing']['seat_tube']
    for row in tube['sections']:
        section = row['section']
        assert (section['kind'], section['width_mm'], section['height_mm'], section['wall_mm']) == (
            'oval', 36, 26, .8)
    # Independent stationary point of the support gap for these fixed
    # semi-axes. The derivative equates a²−b² divided by each support.
    a, b, ai, bi = 18, 13, 17.2, 12.2
    outer_delta, inner_delta = a*a - b*b, ai*ai - bi*bi
    slope_ratio_squared = (outer_delta / inner_delta)**2
    t = (slope_ratio_squared * bi*bi - b*b) / (outer_delta - slope_ratio_squared * inner_delta)
    assert 0 < t < 1
    expected = math.sqrt(b*b + outer_delta*t) - math.sqrt(bi*bi + inner_delta*t)
    assert expected < min(a-ai, b-bi)
    step = folder / 'frame.step'
    digest = hashlib.sha256(step.read_bytes()).hexdigest()
    rows = list(witness(step, tube))
    assert hashlib.sha256(step.read_bytes()).hexdigest() == digest
    error = max(abs(half['distance_mm'] - expected) for row in rows for half in row['halves'])
    report = {'step_sha256': digest, 'nominal_section_minimum_mm': expected,
              'max_difference_mm': error, 'sections': rows}
    output.write_text(json.dumps(report, indent=2) + '\n')
    assert error < .002, f'CAD section distance differs from nominal by {error:.6g} mm'


if __name__ == '__main__':
    main(*(Path(value) for value in sys.argv[1:]))
