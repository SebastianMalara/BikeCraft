//! #234: one nominal fillet or bead body per joint whose method has a radius,
//! from the fillet geometry of `fillet::outlines`. Native builds only: the web preview leaves the
//! rolling-ball geometry out of its startup module (decision Q170).
use bikecraft_cad::{Body, Shape, Vector};
use serde_json::{json, Value};

use super::{present, read, vector};
use crate::{CoreResult, Resources};

/// The frame-space point `p` in the space of `placed`: the rigid turn about
/// the Y axis and shift that carry the BB and head-top points of `frame` onto
/// those of `placed` (the identity in frame space).
fn pose(frame: &Value, placed: &Value) -> CoreResult<impl Fn(Vector) -> Vector> {
    let point = |points: &Value, key: &str| vector(&points[key]);
    let (bb, top) = (point(frame, "bb")?, point(frame, "head_top")?);
    let (to_bb, to_top) = (point(placed, "bb")?, point(placed, "head_top")?);
    let angle = |a: Vector, b: Vector| (b[2] - a[2]).atan2(b[0] - a[0]);
    let (sin, cos) = (angle(to_bb, to_top) - angle(bb, top)).sin_cos();
    Ok(move |p: Vector| {
        let [x, y, z] = [p[0] - bb[0], p[1] - bb[1], p[2] - bb[2]];
        [
            to_bb[0] + x * cos - z * sin,
            to_bb[1] + y,
            to_bb[2] + x * sin + z * cos,
        ]
    })
}

/// Add a `fillet_<joint>` body for each modelled fillet of a project that
/// sets joining, and return the fillet rows (joint, radius, status, body)
/// for the plan's study, or `None` without joining. The volume integral and
/// filler mass (most of the cost) stay in the workshop report's `fillers`,
/// so the preview that rebuilds the plan on each edit does not pay for them.
pub(super) fn add(
    bodies: &mut Vec<Body>,
    geometry: &Value,
    resolved: &Value,
    resources: &Resources,
) -> CoreResult<Option<Value>> {
    if !present(&geometry["joining"]) {
        return Ok(None);
    }
    let spec = crate::models::frame_spec(geometry)?;
    let rows = crate::joining::resolve(&spec, resources);
    let frame = crate::geometry::solve(&spec, resources)?;
    let place = pose(&frame["points"], &resolved["points"])?;
    let mut out = Vec::new();
    for mut fillet in crate::fillet::outlines(&spec, resources, &rows) {
        if let Some(profiles) = fillet.get("profiles").filter(|p| p.is_array()) {
            let sections: Vec<Vec<Vector>> = read(profiles, "fillet sections")?;
            let sections = sections
                .into_iter()
                .map(|s| s.into_iter().map(&place).collect())
                .collect();
            let name = format!("fillet_{}", fillet["joint"].as_str().unwrap_or_default());
            bodies.push(Body::new(&name, Shape::JointFillet { sections }));
            fillet["body"] = json!(name);
        } else if fillet["status"] == "modeled" {
            // The ball does not reach round the whole joint: no closed ring.
            fillet["status"] = json!("unsupported");
        }
        for key in ["profiles", "sections", "volume_mm3"] {
            if let Some(object) = fillet.as_object_mut() {
                object.remove(key);
            }
        }
        out.push(fillet);
    }
    Ok(Some(json!(out)))
}
