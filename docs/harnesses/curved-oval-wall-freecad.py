"""Measure inner-to-outer distances on a curved oval STEP witness."""
import hashlib
import json
import math
from pathlib import Path
import sys

import FreeCAD as App
import Part
from BOPTools import SplitAPI


def lateral_wall_witness(shape, faces_per_wall, solidcraft_points=()):
    # Removing the two annular caps leaves two edge-connected wall surfaces.
    caps = [face for face in shape.Faces if isinstance(face.Surface, Part.Plane)]
    walls = [face for face in shape.Faces if not isinstance(face.Surface, Part.Plane)]
    assert len(caps) == 2 and all(len(cap.Wires) == 2 for cap in caps)
    assert len(walls) == 2 * faces_per_wall and all(isinstance(face.Surface, Part.BSplineSurface) for face in walls)
    wall_edges = [face.Edges for face in walls]
    adjacency = [set() for face in walls]
    for index, edges in enumerate(wall_edges):
        for other_index, other_edges in enumerate(wall_edges[:index]):
            if any(edge.isSame(other) for edge in edges for other in other_edges):
                adjacency[index].add(other_index)
                adjacency[other_index].add(index)

    def incident_faces(wire):
        return {index for index, edges in enumerate(wall_edges)
                if any(edge.isSame(rim_edge) for edge in edges for rim_edge in wire.Edges)}

    def connected_to(wire):
        remaining = incident_faces(wire)
        connected = set()
        while remaining:
            index = remaining.pop()
            connected.add(index)
            remaining.update(adjacency[index] - connected)
        return connected

    first_inner, first_outer = sorted(caps[0].Wires, key=lambda wire: wire.Length)
    second_inner, second_outer = sorted(caps[1].Wires, key=lambda wire: wire.Length)
    inner_faces, outer_faces = connected_to(first_inner), connected_to(first_outer)
    assert len(inner_faces) == len(outer_faces) == faces_per_wall
    assert inner_faces.isdisjoint(outer_faces)
    assert incident_faces(second_inner) and incident_faces(second_inner) <= inner_faces
    assert incident_faces(second_outer) and incident_faces(second_outer) <= outer_faces

    inner = Part.makeCompound([walls[index] for index in sorted(inner_faces)])
    outer = Part.makeCompound([walls[index] for index in sorted(outer_faces)])
    distance, pairs, _ = outer.distToShape(inner)
    assert pairs and distance > 0
    for outer_point, inner_point in pairs:
        assert abs((outer_point - inner_point).Length - distance) < 1e-7
        assert Part.Vertex(outer_point).distToShape(outer)[0] < 1e-6
        assert Part.Vertex(inner_point).distToShape(inner)[0] < 1e-6
    report = {'distance_mm': distance, 'faces_per_wall': len(inner_faces),
              'pairs_mm': [[list(a), list(b)] for a, b in pairs]}
    if solidcraft_points:
        report['solidcraft_step_measurements'] = [
            {'distance_mm': row['min'],
             'outer_point_residual_mm': Part.Vertex(App.Vector(*row['from'])).distToShape(outer)[0],
             'inner_point_residual_mm': Part.Vertex(App.Vector(*row['to'])).distToShape(inner)[0]}
            for row in solidcraft_points
        ]
    return report


def section_witness(shape, tube):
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
            assert 600 < Part.Face(inner).Area < Part.Face(outer).Area < 850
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


def nominal_oval_gap(width, height, wall):
    # Independent stationary point of the support gap for these fixtures.
    # The derivative equates a²−b² divided by each support.
    a, b = width / 2, height / 2
    ai, bi = a - wall, b - wall
    outer_delta, inner_delta = a*a - b*b, ai*ai - bi*bi
    slope_ratio_squared = (outer_delta / inner_delta)**2
    t = (slope_ratio_squared * bi*bi - b*b) / (outer_delta - slope_ratio_squared * inner_delta)
    assert 0 < t < 1
    gap = math.sqrt(b*b + outer_delta*t) - math.sqrt(bi*bi + inner_delta*t)
    assert 0 < gap < wall
    return gap


def stock_dimensions(stations, stock_station):
    keys = ('width_mm', 'height_mm', 'wall_mm')
    for left, right in zip(stations, stations[1:]):
        if left['s_mm'] <= stock_station <= right['s_mm']:
            fraction = (stock_station - left['s_mm']) / (right['s_mm'] - left['s_mm'])
            return [left[key] + fraction * (right[key] - left[key]) for key in keys]
    raise ValueError('Section is outside the witness stock')


def main(folder, output, solidcraft_report=None):
    plan = json.loads((folder / 'plan.json').read_text())
    tube = plan['geometry']['tubing']['seat_tube']
    stock = json.loads((folder / 'spec.json').read_text())['tube_overrides']['seat_tube']
    stations = stock['stations']
    assert not stock['reverse'] and stock['roll_deg'] == 15 and stock['trim_start_mm'] == 20
    assert all(row['section']['kind'] == 'oval' for row in tube['sections'])
    variable = len(stations) == 4
    assert variable or len(stations) == 2
    faces_per_wall = 24 if variable else 20
    volume_low, volume_high = (39_000, 40_000) if variable else (37_000, 39_000)
    comparison_stock_station = 300 if variable else 20
    lateral_reference = nominal_oval_gap(*stock_dimensions(stations, comparison_stock_station))
    step = folder / 'frame.step'
    digest = hashlib.sha256(step.read_bytes()).hexdigest()
    solids = Part.read(str(step)).Solids
    # Fixed index for the two curved oval fixtures in curved-section-generate.py.
    assert len(solids) == 10
    shape = solids[4]
    assert shape.isValid() and shape.isClosed() and volume_low < shape.Volume < volume_high
    shape.check(True)
    rows = list(section_witness(shape, tube))
    solidcraft_points = ()
    if solidcraft_report is not None:
        comparison = json.loads(solidcraft_report.read_text())
        assert comparison['step_sha256'] == digest
        solidcraft_points = comparison['measurements']['step_roundtrip']
    lateral = lateral_wall_witness(shape, faces_per_wall, solidcraft_points)
    assert hashlib.sha256(step.read_bytes()).hexdigest() == digest
    for row in rows:
        stock_station = row['station_mm'] + stock['trim_start_mm']
        row['nominal_gap_mm'] = nominal_oval_gap(*stock_dimensions(stations, stock_station))
    error = max(abs(half['distance_mm'] - row['nominal_gap_mm']) for row in rows for half in row['halves'])
    report = {'step_sha256': digest, 'max_difference_mm': error, 'sections': rows,
              'lateral_wall': lateral, 'lateral_reference_stock_station_mm': comparison_stock_station,
              'lateral_reference_section_gap_mm': lateral_reference}
    if not variable:
        report['nominal_section_minimum_mm'] = lateral_reference
    output.write_text(json.dumps(report, indent=2) + '\n')
    assert error < .002, f'CAD section distance differs from nominal by {error:.6g} mm'
    lateral_error = abs(lateral['distance_mm'] - lateral_reference)
    assert lateral_error < .002, f'CAD lateral wall differs from the section reference by {lateral_error:.6g} mm'


if __name__ == '__main__':
    main(*(Path(value) for value in sys.argv[1:]))
