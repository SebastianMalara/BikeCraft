//! The CAD gate's outside witnesses, shared by `cad_build.rs` and `cad_tasks.rs`:
//! SolidCraft and FreeCAD reopen a STEP; a missing tool fails.
#![allow(dead_code)]

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const TOLERANCE: f64 = 1e-3;

pub fn solidcraft() -> PathBuf {
    let path = std::env::var_os("BIKECRAFT_SOLIDCRAFT_CLI")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli".into());
    assert!(
        path.is_file(),
        "SolidCraft CLI not found at {} (set BIKECRAFT_SOLIDCRAFT_CLI)",
        path.display()
    );
    path
}

/// FreeCAD's Python and its module folder, as `bikecraft.freecad_runtime` finds them.
pub fn freecad() -> (PathBuf, PathBuf) {
    let python = std::env::var_os("BIKECRAFT_FREECAD_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/Applications/FreeCAD.app/Contents/Resources/bin/python".into());
    let lib = std::env::var_os("BIKECRAFT_FREECAD_LIB_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| python.parent().unwrap().parent().unwrap().join("lib"));
    assert!(
        python.is_file() && lib.join("FreeCAD.so").is_file(),
        "FreeCAD not found at {} (set BIKECRAFT_FREECAD_PYTHON)",
        python.display()
    );
    (python, lib)
}

/// Per body: name, volume (mm³) and bounds, measured by SolidCraft.
pub fn solidcraft_eval(step: &Path) -> Vec<(String, f64, [[f64; 3]; 2])> {
    let out = Command::new(solidcraft())
        .arg("eval")
        .arg("--in")
        .arg(step)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "solidcraft-cli eval: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    report["bodies"]
        .as_array()
        .unwrap_or_else(|| panic!("no bodies in {report}"))
        .iter()
        .map(|b| {
            assert_eq!(b["closed"], true, "{b}");
            let bbox = [
                serde_json::from_value(b["bbox"]["min"].clone()).unwrap(),
                serde_json::from_value(b["bbox"]["max"].clone()).unwrap(),
            ];
            (
                b["name"].as_str().unwrap().to_owned(),
                b["volume_mm3"].as_f64().unwrap(),
                bbox,
            )
        })
        .collect()
}

/// FreeCAD's own `BoundBox` follows the control points of trimmed spline edges and runs
/// a millimetre wide on a cut tube, so the box is the optimal one of the solid itself.
pub const FREECAD_SCRIPT: &str = r#"
import json, sys
sys.path.insert(0, sys.argv[1])
import FreeCAD, Part
shape = Part.Shape()
shape.read(sys.argv[2])

def tessellated_volume(solid, deflection):
    points, facets = solid.tessellate(deflection)
    return abs(sum(points[a].dot(points[b].cross(points[c])) for a, b, c in facets)) / 6

def volumes(solid):
    """The volume of the solid's tessellated surface, for faces whose integral is not a volume,
    and that volume extrapolated to a zero deflection. The tessellated volume falls short in
    proportion to the deflection over the thickness: 0.12 % on a 3 mm saddle at 0.005 mm. Two
    deflections give the limit (Richardson), the coarse one first, as the kernel keeps the
    finest mesh it has made."""
    coarse = tessellated_volume(solid, 0.01)
    fine = tessellated_volume(solid, 0.005)
    return fine, 2 * fine - coarse
print(json.dumps({"valid": shape.isValid(), "unit": FreeCAD.Units.Quantity(1, FreeCAD.Units.Length).getUserPreferred()[2],
  "solids": [{"valid": s.isValid(), "closed": s.isClosed(), "volume": s.Volume, "mesh_volume": v[0], "extrapolated_volume": v[1],
          "bbox": [[b.XMin, b.YMin, b.ZMin], [b.XMax, b.YMax, b.ZMax]]}
         for s in shape.Solids for b in [s.optimalBoundingBox(False, False)] for v in [volumes(s)]]}))
"#;

/// Per solid: volume and bounds as FreeCAD reads the STEP, every solid valid.
pub fn freecad_open(step: &Path) -> Vec<(f64, [[f64; 3]; 2])> {
    freecad_read(step).into_iter().map(|(volume, bounds, _, _)| (volume, bounds)).collect()
}

/// [freecad_open] with the volume of each solid's tessellated surface as a third value
/// (the kernel's integral of a bridge cut through trimmed spline faces runs 0.1 % off) and
/// that volume extrapolated to a zero deflection as a fourth (a lofted saddle is up to 20 %
/// off, and a thin one 0.1 % short on any tessellation).
pub fn freecad_read(step: &Path) -> Vec<(f64, [[f64; 3]; 2], f64, f64)> {
    let (python, lib) = freecad();
    let out = Command::new(python)
        .env("QT_QPA_PLATFORM", "offscreen")
        .args(["-I", "-c", FREECAD_SCRIPT])
        .arg(lib)
        .arg(step)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "FreeCAD: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    let report: Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
    assert_eq!(report["valid"], true, "{report}");
    report["solids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            assert!(s["valid"] == true && s["closed"] == true, "{s}");
            (
                s["volume"].as_f64().unwrap(),
                serde_json::from_value(s["bbox"].clone()).unwrap(),
                s["mesh_volume"].as_f64().unwrap(),
                s["extrapolated_volume"].as_f64().unwrap(),
            )
        })
        .collect()
}

/// Volume within 0.1 %, extents within 0.1 % and corners within 0.1 % of the diagonal.
pub fn close(what: &str, (va, a): (f64, [[f64; 3]; 2]), (vb, b): (f64, [[f64; 3]; 2])) -> f64 {
    let volume = (va - vb).abs() / vb;
    assert!(
        volume <= TOLERANCE,
        "{what}: volume {va} vs {vb} ({volume:e})"
    );
    let diagonal = (0..3)
        .map(|i| (b[1][i] - b[0][i]).powi(2))
        .sum::<f64>()
        .sqrt();
    for i in 0..3 {
        let (ea, eb) = (a[1][i] - a[0][i], b[1][i] - b[0][i]);
        assert!(
            (ea - eb).abs() <= TOLERANCE * eb.max(diagonal * 1e-3),
            "{what}: extent {i} {ea} vs {eb}"
        );
        for corner in 0..2 {
            assert!(
                (a[corner][i] - b[corner][i]).abs() <= TOLERANCE * diagonal,
                "{what}: corner {a:?} vs {b:?}"
            );
        }
    }
    volume
}
