"""Read independent OCP measurements from a saved STEP for CAD parity."""
import re
from pathlib import Path

from OCP.Bnd import Bnd_Box
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRep import BRep_Tool
from OCP.BRepGProp import BRepGProp
from OCP.BRepMesh import BRepMesh_IncrementalMesh
from OCP.TopLoc import TopLoc_Location
from OCP.TopAbs import TopAbs_FACE, TopAbs_REVERSED
from OCP.GProp import GProp_GProps
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import TopAbs_SOLID
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS


def mesh_volume(solid):
    BRepMesh_IncrementalMesh(solid, 0.01, False, 0.1, True)
    total = 0.0
    faces = TopExp_Explorer(solid, TopAbs_FACE)
    while faces.More():
        face = TopoDS.Face(faces.Current())
        loc = TopLoc_Location()
        tri = BRep_Tool.Triangulation_s(face, loc)
        if tri is not None:
            tr = loc.Transformation()
            for i in range(1, tri.NbTriangles() + 1):
                a, b, c = tri.Triangle(i).Get()
                if face.Orientation() == TopAbs_REVERSED:
                    b, c = c, b
                (ax, ay, az), (bx, by, bz), (cx, cy, cz) = [tri.Node(k).Transformed(tr).Coord() for k in (a, b, c)]
                total += (ax * (by * cz - bz * cy) - ay * (bx * cz - bz * cx) + az * (bx * cy - by * cx)) / 6
        faces.Next()
    return total


def read(path):
    reader = STEPControl_Reader()
    if reader.ReadFile(str(path)) != IFSelect_RetDone:
        raise SystemExit(f"cannot read {path}")
    reader.TransferRoots()
    shape = reader.OneShape()
    out = []
    ex = TopExp_Explorer(shape, TopAbs_SOLID)
    while ex.More():
        solid = TopoDS.Solid_s(ex.Current()) if hasattr(TopoDS, "Solid_s") else TopoDS.Solid(ex.Current())
        gauss = GProp_GProps()
        BRepGProp.VolumeProperties_s(solid, gauss)
        props = GProp_GProps()
        BRepGProp.VolumeProperties_s(solid, props, 1e-7)
        box = Bnd_Box()
        BRepBndLib.AddOptimal_s(solid, box, False, False)
        out.append({"volume": gauss.Mass(), "adapt": props.Mass(), "mesh": mesh_volume(solid), "valid": BRepCheck_Analyzer(solid).IsValid(),
                    "bbox": [list(box.CornerMin().Coord()), list(box.CornerMax().Coord())]})
        ex.Next()
    names = re.findall(r"MANIFOLD_SOLID_BREP\('([^']*)'", Path(path).read_text(errors="replace"))
    return out, names
