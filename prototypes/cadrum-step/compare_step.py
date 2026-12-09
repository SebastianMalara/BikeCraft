"""Compare the step_ocp reference STEP with the cadrum STEP, solid by solid (OCP re-read of both).

Usage: python compare_step.py plan.json reference.step cadrum.step [--json out.json]
Pass: same solid count, every solid valid (BRepCheck), per-solid and total volume within 0.1 %.
Volume is measured three ways because OCCT's adaptive integrator (eps 1e-7) does not converge on
revolved B-spline surfaces: `gauss` (default BRepGProp, the primary criterion), `adapt` (eps 1e-7,
informational) and `mesh` (signed tetrahedra over a 0.01 mm / 0.1 rad tessellation, an independent
arbiter; both files are meshed identically so the inscribed-polygon bias cancels).  Neither OCCT integrator is reliable on every B-spline solid (gauss is off by +0.36 % on a lofted
oval, adapt by +0.12 % on a revolved oval bend), so a solid passes when the mesh arbiter agrees
within 0.1 % AND at least one of gauss/adapt does too; the disagreeing integrator is shown, not hidden.
Solids are paired by file order (both writers keep plan order); the bbox column proves the pairing.
"""
import argparse
import json
import re
import sys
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

TOL = 1e-3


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


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("plan"); ap.add_argument("reference"); ap.add_argument("cadrum")
    ap.add_argument("--json")
    args = ap.parse_args()
    plan = json.loads(Path(args.plan).read_text())
    plan_bodies = [(b["name"], b["kind"]) for b in plan["bodies"]]
    ref, _ = read(args.reference)
    new, new_names = read(args.cadrum)
    ok = len(ref) == len(new) == len(plan_bodies)
    print(f"solids: plan {len(plan_bodies)}, reference {len(ref)}, cadrum {len(new)}  {'OK' if ok else 'MISMATCH'}")
    print(f"{'#':>2} {'name':<20} {'kind':<14} {'ref mm3':>14} {'cadrum mm3':>14} {'dV gauss%':>10} {'dV mesh%':>9} {'dV adapt%':>9} {'bbox d mm':>9} valid(r/c) cadrum-name")
    rows, tot_r, tot_c = [], 0.0, 0.0
    for i in range(min(len(ref), len(new))):
        r, c = ref[i], new[i]
        dv = 100 * (c["volume"] - r["volume"]) / r["volume"]
        db = max(abs(a - b) for ca, cb in zip(r["bbox"], c["bbox"]) for a, b in zip(ca, cb))
        name, kind = plan_bodies[i] if i < len(plan_bodies) else ("?", "?")
        dm = 100 * (c["mesh"] - r["mesh"]) / r["mesh"]
        da = 100 * (c["adapt"] - r["adapt"]) / r["adapt"]
        passed = abs(dm) <= 100 * TOL and min(abs(dv), abs(da)) <= 100 * TOL and r["valid"] and c["valid"]
        ok &= passed
        tot_r += r["volume"]; tot_c += c["volume"]
        rows.append({"name": name, "kind": kind, "ref": r["volume"], "cadrum": c["volume"], "dv_pct": dv, "dv_mesh_pct": dm, "dv_adaptive_pct": da,
                     "bbox_dmax_mm": db, "valid_ref": r["valid"], "valid_cadrum": c["valid"], "pass": passed,
                     "cadrum_step_name": new_names[i] if i < len(new_names) else None})
        print(f"{i:>2} {name:<20} {kind:<14} {r['volume']:>14.3f} {c['volume']:>14.3f} {dv:>+10.5f} {dm:>+9.5f} {da:>+9.5f} {db:>9.5f} "
              f"{r['valid']!s:>5}/{c['valid']!s:<5} {rows[-1]['cadrum_step_name']} {'' if passed else 'FAIL'}")
    dt = 100 * (tot_c - tot_r) / tot_r if tot_r else float("nan")
    # Total: same rule on the sums of the three measures.
    sums = {k: (sum(x[k] for x in ref), sum(x[k] for x in new)) for k in ("volume", "adapt", "mesh")}
    dts = {k: 100 * (b - a) / a for k, (a, b) in sums.items()}
    ok &= abs(dts["mesh"]) <= 100 * TOL and min(abs(dts["volume"]), abs(dts["adapt"])) <= 100 * TOL
    print("total dV %: gauss {volume:+.5f}  adapt {adapt:+.5f}  mesh {mesh:+.5f}".format(**dts))
    print(f"total ref {tot_r:.3f}  cadrum {tot_c:.3f}  dV {dt:+.5f} %  -> {'PASS' if ok else 'FAIL'}")
    if args.json:
        Path(args.json).write_text(json.dumps({"pass": ok, "total_dv_pct": dt, "total_dv_by_measure_pct": dts, "rows": rows}, indent=1))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
