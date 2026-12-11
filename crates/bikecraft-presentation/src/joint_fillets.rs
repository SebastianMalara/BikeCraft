//! #234: the side view's joint fillets. Each modelled brazed fillet shows the
//! two sections that lie in the drawing plane (above and below the joint) as
//! outlines, with its radius; TIG beads (a few tenths of a millimetre on the
//! paper) are left out. Native builds only: the web drawing leaves
//! the rolling-ball geometry out of its startup module (decision Q170).
use bikecraft_core::{ground::GroundPose, models::FrameSpec, Resources};
use serde_json::{json, Value};
use std::fmt::Write;

use crate::sheet::Style;

type Point = [f64; 3];

/// The fillets to draw, in the drawing's space: `{joint, radius_mm,
/// outlines}`, two outlines per fillet.
pub(crate) fn outlines(spec: &FrameSpec, resources: &Resources, pose: GroundPose) -> Value {
    let mut rows = bikecraft_core::joining::resolve(spec, resources);
    rows.retain(|row| row.method == Some(bikecraft_core::joining::Method::FilletBrazed));
    let fillets = bikecraft_core::fillet::outlines(spec, resources, &rows);
    let drawn: Vec<Value> = fillets
        .iter()
        .filter_map(|fillet| {
            let profiles: Vec<Vec<Point>> =
                serde_json::from_value(fillet["profiles"].clone()).ok()?;
            // The sections nearest the drawing plane: the corner's distance
            // from it, on each side of the joint (above and below).
            let plane = |p: &Vec<Point>| p[0][1].abs();
            let first = profiles
                .iter()
                .min_by(|a, b| plane(a).total_cmp(&plane(b)))?;
            let gap = |p: &Vec<Point>| {
                let d = std::array::from_fn::<f64, 3, _>(|i| p[0][i] - first[0][i]);
                (d[0] * d[0] + d[2] * d[2]).sqrt()
            };
            let far = profiles.iter().map(gap).fold(0., f64::max);
            let second = profiles
                .iter()
                .filter(|p| gap(p) > far / 2.)
                .min_by(|a, b| plane(a).total_cmp(&plane(b)))?;
            let placed = |p: &Vec<Point>| p.iter().map(|q| pose.place(*q)).collect::<Vec<_>>();
            Some(
                json!({"joint": fillet["joint"], "radius_mm": fillet["radius_mm"],
                "outlines": [placed(first), placed(second)]}),
            )
        })
        .collect();
    json!(drawn)
}

/// The outlines and a radius label per fillet, in a `joint_fillets` part.
pub(crate) fn draw(m: &mut String, fillets: &Value, style: Style) {
    let Some(fillets) = fillets.as_array().filter(|f| !f.is_empty()) else {
        return;
    };
    m.push_str(r##"<g data-view-part="joint_fillets" fill="#d8c08a" stroke="#24392d" stroke-width="0.4">"##);
    let font = style.font(18.);
    for fillet in fillets {
        let joint = fillet["joint"].as_str().unwrap_or_default();
        write!(m, r#"<g data-joint-fillet="{joint}">"#).unwrap();
        // The label sits out along the first outline's bisector, from its
        // corner past the ball's arc, clear of both tubes.
        let mut label: Option<((f64, f64), (f64, f64))> = None;
        for outline in fillet["outlines"].as_array().into_iter().flatten() {
            let points: Vec<(f64, f64)> = outline
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| {
                    Some(crate::project(
                        serde_json::from_value(p.clone()).ok()?,
                        true,
                    ))
                })
                .collect();
            let coords: Vec<String> = points
                .iter()
                .map(|(x, y)| format!("{x:.3},{y:.3}"))
                .collect();
            write!(m, r#"<polygon points="{}"/>"#, coords.join(" ")).unwrap();
            if label.is_none() {
                label = points
                    .first()
                    .zip(points.get(points.len() / 2))
                    .map(|(a, b)| (*a, *b));
            }
        }
        if let (Some((corner, arc)), Some(r)) = (label, fillet["radius_mm"].as_f64()) {
            let (dx, dy) = (arc.0 - corner.0, arc.1 - corner.1);
            let length = dx.hypot(dy).max(1e-9);
            let (x, y) = (arc.0 + dx / length * font, arc.1 + dy / length * font);
            let anchor = if dx < 0. { "end" } else { "start" };
            write!(
                m,
                r##"<text x="{x:.3}" y="{:.3}" text-anchor="{anchor}" fill="#24392d" stroke="none" font-family="system-ui" font-size="{font}">R {}</text>"##,
                y + if dy > 0. { font } else { 0. },
                style.length(r, 1)
            )
            .unwrap();
        }
        m.push_str("</g>");
    }
    m.push_str("</g>");
}
