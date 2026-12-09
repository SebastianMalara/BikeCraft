"""Reopen a STEP file with OCP and slice its tubes (#181).

For every authored tube the solid is found by volume, then cut by planes
normal to the path at every resolved plane and midway along straights. On each
cut, rays from the tube axis along +-u and +-v give the inner and outer
distances, which must match the core's own section outlines (interpolated
point by point midway): orientation, wall and cavity in one measure.
"""
import math

from bikecraft.native_runtime import run
from bikecraft.section_loft import outline, polygon

# Turned by 1e-5 rad so no ray passes exactly through an outline vertex (a teardrop tip).
_TURN = 1e-5
DIRECTIONS = {key: (math.cos(angle + _TURN), math.sin(angle + _TURN))
              for key, angle in (('+u', 0.), ('+v', math.pi / 2), ('-u', math.pi), ('-v', -math.pi / 2))}


def _hits(points, direction, closed):
    hits = []
    dx, dy = direction
    pairs = zip(points, points[1:] + points[:1]) if closed else zip(points, points[1:])
    for (x0, y0), (x1, y1) in pairs:
        ex, ey = x1 - x0, y1 - y0
        den = dx * ey - dy * ex
        if abs(den) < 1e-15:
            continue
        t, s = (x0 * ey - y0 * ex) / den, (x0 * dy - y0 * dx) / den
        if t > 0 and -1e-9 <= s <= 1 + 1e-9:
            hits.append(t)
    return sorted(hits)


def solids(path):
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    from OCP.STEPControl import STEPControl_Reader
    from OCP.TopAbs import TopAbs_SOLID
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopoDS import TopoDS
    reader = STEPControl_Reader()
    reader.ReadFile(str(path))
    reader.TransferRoots()
    found = []
    explorer = TopExp_Explorer(reader.OneShape(), TopAbs_SOLID)
    while explorer.More():
        solid = TopoDS.Solid(explorer.Current())
        props = GProp_GProps()
        BRepGProp.VolumeProperties_s(solid, props, 1e-7)
        found.append((solid, props.Mass()))
        explorer.Next()
    return found


def _faces(solid):
    """Each face with its bounding box corners, so a cut only meets nearby faces."""
    from OCP.BRepBndLib import BRepBndLib
    from OCP.Bnd import Bnd_Box
    from OCP.TopAbs import TopAbs_FACE
    from OCP.TopExp import TopExp_Explorer
    faces = []
    explorer = TopExp_Explorer(solid, TopAbs_FACE)
    while explorer.More():
        box = Bnd_Box()
        BRepBndLib.Add_s(explorer.Current(), box)
        lo, hi = box.CornerMin(), box.CornerMax()
        corners = [(x, y, z) for x in (lo.X(), hi.X()) for y in (lo.Y(), hi.Y()) for z in (lo.Z(), hi.Z())]
        faces.append((explorer.Current(), corners))
        explorer.Next()
    return faces


def _measured(faces, origin, tangent, u, v):
    from OCP.BRep import BRep_Builder
    from OCP.BRepAdaptor import BRepAdaptor_Curve
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Section
    from OCP.TopAbs import TopAbs_EDGE
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopoDS import TopoDS, TopoDS_Compound
    from OCP.gp import gp_Dir, gp_Pln, gp_Pnt
    builder, near = BRep_Builder(), TopoDS_Compound()
    builder.MakeCompound(near)
    for face, corners in faces:
        sides = [sum((c - o) * t for c, o, t in zip(corner, origin, tangent)) for corner in corners]
        if min(sides) <= 1e-6 and max(sides) >= -1e-6:
            builder.Add(near, face)
    section = BRepAlgoAPI_Section(near, gp_Pln(gp_Pnt(*origin), gp_Dir(*tangent)))
    section.Build()
    lines = []
    explorer = TopExp_Explorer(section.Shape(), TopAbs_EDGE)
    while explorer.More():
        curve = BRepAdaptor_Curve(TopoDS.Edge(explorer.Current()))
        first, last = curve.FirstParameter(), curve.LastParameter()
        line = []
        for i in range(401):
            p = curve.Value(first + (last - first) * i / 400)
            d = [p.X() - origin[0], p.Y() - origin[1], p.Z() - origin[2]]
            line.append((sum(a * b for a, b in zip(d, u)), sum(a * b for a, b in zip(d, v))))
        lines.append(line)
        explorer.Next()
    result = {}
    for key, direction in DIRECTIONS.items():
        hits = sorted(h for line in lines for h in _hits(line, direction, closed=False))
        result[key] = (hits[0], hits[-1]) if len(hits) >= 2 else None
    return result


def _expected(plane_a, plane_b, t):
    shapes = [(polygon(outline(p['section'], inner=True)), polygon(outline(p['section']))) for p in (plane_a, plane_b)]
    result = {}
    for key, direction in DIRECTIONS.items():
        values = [(_hits(inner, direction, True)[-1], _hits(outer, direction, True)[-1]) for inner, outer in shapes]
        result[key] = tuple(a + (b - a) * t for a, b in zip(*values))
    return result


def check_tubes(document, step_path, roles):
    """Per tube: volume relative error against the core and the worst slice error (mm)."""
    tubing = run('frame.solve', {'document': document, 'space': 'ground'})['tubing']
    found = solids(step_path)
    report = {}
    for role in roles:
        tube = tubing[role]
        solid, volume = min(found, key=lambda f: abs(f[1] - tube['volume_mm3']))
        planes, worst, slices, faces = tube['sections'], 0., 0, _faces(solid)
        for index, plane in enumerate(planes):
            for t in (0., .5):
                if t and index + 1 == len(planes):
                    continue
                following = planes[index + 1] if t else plane
                s = plane['s_mm'] + t * (following['s_mm'] - plane['s_mm'])
                segment = next(seg for seg in tube['path']['segments'] if seg['s0_mm'] - 1e-9 <= s <= seg['s1_mm'] + 1e-9)
                if t and segment['kind'] != 'line':
                    continue  # midway on a bend the plane frame is not the chord's
                origin = [a + (b - a) * t for a, b in zip(plane['origin_mm'], following['origin_mm'])]
                shift = .02 if index == 0 and not t else -.02 if index + 1 == len(planes) else 0.
                origin = [o + shift * k for o, k in zip(origin, plane['tangent'])]
                measured = _measured(faces, origin, plane['tangent'], plane['axis_u'], plane['axis_v'])
                expected = _expected(plane, following, t)
                for key in DIRECTIONS:
                    worst = max(worst, math.inf if measured[key] is None else
                                max(abs(m - e) for m, e in zip(measured[key], expected[key])))
                slices += 1
        report[role] = {'volume_rel_error': abs(volume - tube['volume_mm3']) / tube['volume_mm3'],
                        'section_max_error_mm': worst, 'slices': slices,
                        'stations': len(tube['stations']), 'smooth': any(seg['kind'] == 'arc' for seg in tube['path']['segments'])}
    return report
