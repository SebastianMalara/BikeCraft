"""Generate and reopen an FCStd inside FreeCAD's headless Python runtime."""
import json
import math
from pathlib import Path
import sys

import FreeCAD as App
import Part


V = App.Vector


def _unit(vector):
    return vector * (1 / vector.Length)


def _revolution(body):
    origin = V(*body['start'])
    axis = _unit(V(*body['axis']) if 'axis' in body else V(*body['end']) - origin)
    seed = V(1, 0, 0) if abs(axis.x) < .9 else V(0, 1, 0)
    radial = _unit(seed - axis * seed.dot(axis))
    points = [origin + axis * station + radial * radius for station, radius in body['profile']]
    return Part.Face(Part.makePolygon([*points, points[0]])).revolve(origin, axis, 360)


def _annulus(origin, direction, diameter, wall):
    def disk(radius):
        return Part.Face(Part.Wire([Part.makeCircle(radius, origin, direction)]))

    return disk(diameter / 2).cut(disk(diameter / 2 - wall)).Faces[0]


def _oval_wire(station, major, inner):
    origin, u, v = (V(*station[key]) for key in ('origin_mm', 'axis_u', 'axis_v'))
    section = station['section']
    wall = section['wall_mm'] if inner else 0
    first, second = u * (section['width_mm'] / 2 - wall), v * (section['height_mm'] / 2 - wall)
    if major == 'v':
        first, second = second, -first
    ellipse = Part.Ellipse(origin + first, origin + second, origin)
    return Part.Wire([ellipse.toShape()])


def _fitted_tube(body):
    solid = _revolution(body)
    for cut in body['cuts']:
        start, end = [App.Vector(*cut[key]) for key in ('start_mm', 'end_mm')]
        axis = end - start
        r1, r2 = [d / 2 for d in cut['outside_diameters_mm']]
        tool = (Part.makeCylinder(r1, axis.Length, start, axis) if r1 == r2 else
                Part.makeCone(r1, r2, axis.Length, start, axis))
        solid = solid.cut(tool)
    return solid.removeSplitter()


def _oval_loft(body):
    outer, inner = (Part.makeLoft([_oval_wire(station, body['major'], hollow)
                                  for station in body['stations']], True, True)
                    for hollow in (False, True))
    return outer.cut(inner).removeSplitter()


def _outline_wire(plane, key):
    origin, u, v, tangent = (V(*plane[k]) for k in ('origin_mm', 'axis_u', 'axis_v', 'tangent'))

    def world(point):
        return origin + u * point[0] + v * point[1]

    edges = []
    for edge in plane[key]:
        if edge['kind'] == 'ellipse':
            a, b = edge['a'], edge['b']
            # Every outline starts at +u and runs towards +v, so lofts pair seams.
            if abs(a - b) <= 1e-9:
                curve, first = Part.Circle(origin, tangent, a), 0.
                curve.XAxis = u
            elif a > b:
                curve, first = Part.Ellipse(origin + u * a, origin + v * b, origin), 0.
            else:
                curve, first = Part.Ellipse(origin + v * b, origin - u * a, origin), -math.pi / 2
            edges.append(curve.toShape(first, first + 2 * math.pi))
        elif edge['kind'] == 'line':
            edges.append(Part.LineSegment(world(edge['start']), world(edge['end'])).toShape())
        elif edge['kind'] == 'arc':
            circle = Part.Circle(world(edge['center']), tangent, edge['radius'])
            circle.XAxis = u
            start = math.radians(edge['start_deg'])
            edges.append(circle.toShape(start, start + math.radians(edge['sweep_deg'])))
        else:
            spline = Part.BSplineCurve()
            spline.interpolate([world(point) for point in edge['points']], PeriodicFlag=True)
            edges.append(spline.toShape())
    return Part.Wire(edges)


def _section_loft(body):
    """Sew the lateral surfaces of every piece and the two end faces into one
    solid; hollowing and joining B-spline lofts by Boolean operations takes
    minutes on pressed outlines (#167), sewing takes seconds."""
    planes = body['sections']
    faces = []

    def end_face(plane):
        return Part.Face(Part.Face(_outline_wire(plane, 'outer')).cut(Part.Face(_outline_wire(plane, 'inner'))).Faces[0])

    for piece in body['pieces']:
        chain = planes[piece['first']:piece['last'] + 1]
        for key in ('outer', 'inner'):
            if piece['mode'] == 'revolve':
                surface = _outline_wire(chain[0], key).revolve(V(*piece['center_mm']), V(*piece['normal']),
                                                               math.degrees(piece['angle_rad']))
            else:
                lofted = (chain[0], chain[-1]) if piece.get('linear') else chain
                surface = Part.makeLoft([_outline_wire(plane, key) for plane in lofted], False,
                                        piece['mode'] == 'ruled')
            faces.extend(surface.Faces)
    faces += [end_face(planes[0]), end_face(planes[-1])]
    shell = Part.Shell(faces)
    shell.sewShape()
    solid = Part.Solid(shell)
    if solid.Volume < 0:
        solid.reverse()
    return solid


def _custom_fillet(body):
    solids = []
    for segment in body['segments']:
        station = segment['station']
        section = station['section']
        if body['major'] is None:
            profile = _annulus(V(*station['origin_mm']), V(*station['tangent']),
                               section['width_mm'], section['wall_mm'])
        else:
            outer, inner = (Part.Face(_oval_wire(station, body['major'], hollow))
                            for hollow in (False, True))
            profile = outer.cut(inner).Faces[0]
        if segment['kind'] == 'arc':
            solid = profile.revolve(V(*segment['center_mm']), V(*segment['normal']),
                                    math.degrees(segment['angle_rad']))
        else:
            solid = profile.extrude(V(*segment['end_mm']) - V(*segment['start_mm']))
        solids.append(solid)
    fused = solids[0]
    for solid in solids[1:]:
        fused = fused.fuse(solid)
    return fused.removeSplitter()


def _bent_tube(body):
    samples = [V(*point) for point in body['samples']]
    start, entry, exit, end = samples[0], samples[1], samples[-2], samples[-1]
    incoming, outgoing = _unit(entry - start), _unit(end - exit)
    normal = _unit(incoming.cross(outgoing))
    angle = math.degrees(math.atan2(incoming.cross(outgoing).Length, incoming.dot(outgoing)))
    center = entry + normal.cross(incoming) * body['radius']
    diameter, wall = body['diameter'], body['wall']
    first = _annulus(start, incoming, diameter, wall).extrude(entry - start)
    middle = _annulus(entry, incoming, diameter, wall).revolve(center, normal, angle)
    last = _annulus(exit, outgoing, diameter, wall).extrude(end - exit)
    return first.fuse(middle).fuse(last).removeSplitter()


def _open_bucket(body):
    lower, upper = V(*body['min_mm']), V(*body['max_mm'])
    length, width, height = (upper - lower).x, (upper - lower).y, (upper - lower).z
    wall = body['wall_mm']
    outer = Part.makeBox(length, width, height, lower)
    cavity = Part.makeBox(length - 2 * wall, width - 2 * wall, height - wall + 1,
                          V(lower.x + wall, lower.y + wall, lower.z + wall))
    return outer.cut(cavity).removeSplitter()


def _dropout_plate(body):
    origin = V(*body['origin'])
    x, y = _unit(V(*body['x_axis'])), _unit(V(*body['y_axis']))
    normal = _unit(x.cross(y))
    half_length, half_height = body['length'] / 2, body['height'] / 2
    corners = [origin + x * u + y * v for u, v in (
        (-half_length, -half_height), (half_length, -half_height),
        (half_length, half_height), (-half_length, half_height))]
    plate = Part.Face(Part.makePolygon([*corners, corners[0]])).extrude(normal * body['thickness'])
    hole = Part.makeCylinder(body['hole_diameter'] / 2, body['thickness'] + 2,
                             origin - normal, normal)
    return plate.cut(hole).removeSplitter()


def _mounting_plate(body):
    origin = V(*body['origin_mm'])
    x, y = _unit(V(*body['x_axis'])), _unit(V(*body['y_axis']))
    normal = _unit(V(*body['normal_axis']))
    half_length, half_height = body['length_mm'] / 2, body['height_mm'] / 2
    corners = [origin + x * u + y * v for u, v in (
        (-half_length, -half_height), (half_length, -half_height),
        (half_length, half_height), (-half_length, half_height))]
    plate = Part.Face(Part.makePolygon([*corners, corners[0]])).extrude(normal * body['thickness_mm'])
    for hole in body['holes']:
        centre = origin + x * hole['x_mm'] + y * hole['y_mm']
        cutter = Part.makeCylinder(hole['diameter_mm'] / 2, body['thickness_mm'] + 2,
                                   centre - normal, normal)
        plate = plate.cut(cutter)
    return plate.removeSplitter()


def _bottom_bracket(document, body):
    outer = document.addObject('Part::Cylinder', 'BBOuter')
    bore = document.addObject('Part::Cylinder', 'BBBore')
    outer.Label, bore.Label = 'BB outer cylinder (edit width)', 'BB bore cylinder'
    outer.Radius, bore.Radius = body['diameter'] / 2, body['bore'] / 2
    outer.Height = body['width']
    for cylinder in (outer, bore):
        cylinder.Placement.Rotation = App.Rotation(V(0, 0, 1), V(0, 1, 0))
        cylinder.Visibility = False
    outer.setExpression('Placement.Base.y', '-Height / 2')
    bore.setExpression('Height', 'BBOuter.Height')
    bore.setExpression('Placement.Base.y', 'BBOuter.Placement.Base.y')
    shell = document.addObject('Part::Cut', 'BBShell')
    shell.Base, shell.Tool = outer, bore
    return shell


def _datum(document, name, datum):
    point = V(*datum['origin_mm'])
    x, z = V(*datum['x_axis']), V(*datum['z_axis'])
    reference = document.addObject('PartDesign::CoordinateSystem', 'Datum_' + name)
    reference.Label = name
    reference.Placement = App.Placement(point, App.Rotation(x, z.cross(x), z, 'ZXY'))
    reference.Visibility = False
    return reference.Name


def _inspect(document, bodies, datums):
    measurements = {}
    for name, object_name in bodies.items():
        shape = document.getObject(object_name).Shape
        if len(shape.Solids) != 1 or not shape.isClosed() or not shape.isValid() or shape.Volume <= 0:
            raise ValueError(f'{name}: expected one valid closed solid')
        shape.check(True)
        box = shape.optimalBoundingBox(False, False)
        measurements[name] = {'object': object_name, 'volume_mm3': shape.Volume,
                              'bbox_mm': [[box.XMin, box.YMin, box.ZMin], [box.XMax, box.YMax, box.ZMax]]}
    references = {}
    for name, object_name in datums.items():
        placement = document.getObject(object_name).Placement
        references[name] = {'object': object_name, 'origin_mm': list(placement.Base),
                            'x_axis': list(placement.Rotation.multVec(V(1, 0, 0))),
                            'z_axis': list(placement.Rotation.multVec(V(0, 0, 1)))}
    return measurements, references


def build(plan, path):
    if plan['version'] != 1 or plan['units'] != 'mm':
        raise ValueError('Unsupported FreeCAD plan version or units')
    document = App.newDocument('BikeCraft')
    document.Label = plan['label']
    if plan.get('omitted'):
        document.Comment = 'Partial model. Omitted: ' + ', '.join(plan['omitted'])
    bodies = {}
    for body in plan['bodies']:
        name = body['name']
        if body['kind'] == 'bb_shell':
            feature = _bottom_bracket(document, body)
        else:
            shape = {'fitted_tube': _fitted_tube, 'revolution': _revolution, 'bent_tube': _bent_tube, 'oval_loft': _oval_loft,
                     'custom_fillet': _custom_fillet, 'open_bucket': _open_bucket,
                     'section_loft': _section_loft,
                     'dropout_plate': _dropout_plate,
                     'mounting_plate': _mounting_plate}[body['kind']](body)
            feature = document.addObject('Part::Feature', name)
            feature.Shape = shape
        feature.Label = name
        bodies[name] = feature.Name
    datums = {name: _datum(document, name, datum) for name, datum in plan['datums'].items()}
    document.recompute()
    original = _inspect(document, bodies, datums)
    document.saveAs(str(path))
    App.closeDocument(document.Name)
    reopened = App.openDocument(str(path))
    try:
        reopened.recompute()
        measurements, references = _inspect(reopened, bodies, datums)
        for name, body in measurements.items():
            previous = original[0][name]
            if not math.isclose(body['volume_mm3'], previous['volume_mm3'], rel_tol=1e-9):
                raise ValueError(f'{name}: volume changed on native reopen')
            if any(abs(actual - expected) > 1e-7 for current, saved in
                   zip(body['bbox_mm'], previous['bbox_mm']) for actual, expected in zip(current, saved)):
                raise ValueError(f'{name}: bounds changed on native reopen')
        return {'freecad_version': '.'.join(App.Version()[:3]), 'units': 'mm',
                'bodies': measurements, 'datums': references, 'editable_bb_width': 'BBOuter.Height'}
    finally:
        App.closeDocument(reopened.Name)


if __name__ == '__main__':
    source, destination = map(Path, sys.argv[1:])
    print(json.dumps(build(json.loads(source.read_text()), destination), allow_nan=False))
