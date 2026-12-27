//! Gussets at the head-tube and BB joints (#244).
//!
//! A gusset sits in the inside corner of the front triangle at a named
//! joint: `top_head` (under the top tube, against the head tube),
//! `down_head` (over the down tube, against the head tube) or `down_bb`
//! (over the down tube, against the seat tube at the BB). A `plate` is a
//! flat plate in the frame's centre plane: `length_mm` along the member
//! tube and `height_mm` along the host from the corner where their outer
//! surfaces meet, `thickness_mm` thick, with a straight (`triangle`) or
//! inward-curved (`concave`) free edge. A `wrap` is a sheet wrapped on the
//! member tube from that corner: `length_mm` along it, `height_mm` around
//! it (developed at mid-thickness), centred on the generator facing the
//! corner. Each resolves to one extruded-outline body named after its id,
//! drawn in the side view and planned in CAD, and to its flat 1:1 pattern.
use crate::{
    geometry::{add, dot, norm, scale, sub, unit},
    interfaces::{cross, Vector as P},
    models::FrameSpec,
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    #[default]
    Plate,
    Wrap,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outline {
    #[default]
    Triangle,
    Concave,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gusset {
    pub id: String,
    pub joint: String,
    #[serde(default)]
    pub form: Form,
    pub length_mm: f64,
    pub height_mm: f64,
    pub thickness_mm: f64,
    #[serde(default)]
    pub outline: Outline,
}

pub const JOINTS: [&str; 3] = ["top_head", "down_head", "down_bb"];

pub(crate) fn validate(gussets: &[Gusset]) -> CoreResult<()> {
    for (i, g) in gussets.iter().enumerate() {
        let id_ok = !g.id.is_empty()
            && g.id.len() <= 40
            && g.id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        let refused = || {
            CoreError::validation(
                "Gusset: unique id, joint top_head, down_head or down_bb, length and height 10–250 mm, thickness 0.5–6 mm",
            )
        };
        if !id_ok || gussets[..i].iter().any(|o| o.id == g.id) || !JOINTS.contains(&g.joint.as_str())
        {
            return Err(refused());
        }
        for (key, value, lo, hi) in [
            ("length_mm", g.length_mm, 10., 250.),
            ("height_mm", g.height_mm, 10., 250.),
            ("thickness_mm", g.thickness_mm, 0.5, 6.),
        ] {
            if !(lo..=hi).contains(&value) {
                return Err(refused().range_of(&format!("gusset.{}.{key}", g.joint), lo, hi));
            }
        }
    }
    Ok(())
}

fn point(v: &Value) -> CoreResult<P> {
    crate::interfaces::vector(v)
}

/// The member tube's direction away from the joint, the host axis toward
/// the inside of the front triangle, where the axes cross, and the radii.
type Joint = (P, P, P, f64, f64, &'static str, &'static str);

fn joint(frame: &Value, spec: &FrameSpec, joint: &str) -> CoreResult<Joint> {
    let points = &frame["points"];
    let (member, host) = match joint {
        "top_head" => ("top_tube", "head_tube"),
        "down_head" => ("down_tube", "head_tube"),
        _ => ("down_tube", "seat_tube"),
    };
    let tube = &frame["tubes"][member];
    let (ms, me) = (point(&tube["start"])?, point(&tube["end"])?);
    let rm = tube["stock"]["od"]
        .as_f64()
        .ok_or_else(|| CoreError::geometry(format!("Gusset: no {member}")))?
        / 2.;
    // Up the host: the head tube's bottom to top, the BB to the seat top.
    let (hs, he, rh) = if host == "head_tube" {
        (
            point(&points["head_bottom"])?,
            point(&points["head_top"])?,
            spec.head_od / 2.,
        )
    } else {
        (
            point(&points["bb"])?,
            point(&points["seat_top"])?,
            spec.seat_od / 2.,
        )
    };
    let up = unit(sub(he, hs))?;
    // The member's end nearer the host axis is at the joint.
    let off = |p: P| norm(cross(sub(p, hs), up));
    let (near, far) = if off(ms) < off(me) {
        (ms, me)
    } else {
        (me, ms)
    };
    let m = unit(sub(far, near))?;
    // Inside the front triangle: down the head tube for the top tube, up
    // it for the down tube, up the seat tube at the BB.
    let h = if joint == "top_head" {
        scale(up, -1.)
    } else {
        up
    };
    let n = cross(m, h);
    let nn = dot(n, n);
    if nn < 1e-6 {
        return Err(CoreError::geometry(
            "Gusset: the joint's tubes are parallel",
        ));
    }
    let along = dot(cross(sub(hs, near), h), n) / nn;
    Ok((add(near, scale(m, along)), m, h, rm, rh, member, host))
}

/// Twice the signed area of a polygon, halved.
fn area(outline: &[[f64; 2]]) -> f64 {
    let n = outline.len();
    (0..n)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
        / 2.
}

pub(crate) fn resolve(gussets: &[Gusset], frame: &Value, spec: &FrameSpec) -> CoreResult<Value> {
    let mut items = Vec::new();
    let mut primitives = Vec::new();
    for g in gussets {
        let (c, m, h, rm, rh, member, host) = joint(frame, spec, &g.joint)?;
        let sine = norm(cross(m, h));
        let cosine = dot(m, h);
        // Where the outer surfaces meet in the centre plane.
        let k = add(c, add(scale(m, rh / sine), scale(h, rm / sine)));
        let y = unit(sub(h, scale(m, cosine)))?;
        let z = cross(m, y);
        let (l, w, t) = (g.length_mm, g.height_mm, g.thickness_mm);
        let (primitive, flat, area) = match g.form {
            Form::Plate => {
                let a = [l, 0.];
                let b = [w * cosine, w * sine];
                let mut outline = vec![[0., 0.], a];
                match g.outline {
                    Outline::Triangle => outline.push(b),
                    Outline::Concave => {
                        // A quadratic edge pulled toward the corner.
                        let q = [0.3 * (a[0] + b[0]), 0.3 * (a[1] + b[1])];
                        for i in 1..=16 {
                            let s = f64::from(i) / 16.;
                            outline.push(std::array::from_fn(|j| {
                                (1. - s).powi(2) * a[j] + 2. * s * (1. - s) * q[j] + s * s * b[j]
                            }));
                        }
                    }
                }
                let area = area(&outline);
                (
                    json!({"id": format!("gusset_{}", g.id), "gusset_id": g.id, "form": g.form, "kind": "extruded_outline",
                        "origin_mm": sub(k, scale(z, t / 2.)), "x_axis": m, "y_axis": y, "z_axis": z,
                        "outline_mm": outline, "height_mm": t}),
                    outline,
                    area,
                )
            }
            Form::Wrap => {
                let mid = rm + t / 2.;
                let half = w / 2. / mid;
                if half >= std::f64::consts::PI {
                    return Err(CoreError::geometry(format!(
                        "Gusset {}: the wrap is wider than the tube's circumference",
                        g.id
                    )));
                }
                let mut outline = Vec::new();
                for (r, sense) in [(rm + t, 1.), (rm, -1.)] {
                    for i in 0..=24 {
                        let phi = sense * (-half + 2. * half * f64::from(i) / 24.);
                        outline.push([r * phi.cos(), r * phi.sin()]);
                    }
                }
                // From the corner's station on the member axis.
                let start = add(c, scale(m, dot(sub(k, c), m)));
                let flat = vec![[0., 0.], [l, 0.], [l, w], [0., w]];
                (
                    json!({"id": format!("gusset_{}", g.id), "gusset_id": g.id, "form": g.form, "kind": "extruded_outline",
                        "origin_mm": start, "x_axis": y, "y_axis": z, "z_axis": m,
                        "outline_mm": outline, "height_mm": l}),
                    flat,
                    l * w,
                )
            }
        };
        items.push(
            json!({"id": g.id, "joint": g.joint, "form": g.form, "outline": g.outline,
            "member": member, "host": host, "corner_mm": k, "length_mm": l, "height_mm": w,
            "thickness_mm": t, "flat_mm": flat, "flat_area_mm2": area,
            "body": format!("gusset_{}", g.id)}),
        );
        primitives.push(primitive);
    }
    Ok(json!({"items": items, "primitives": primitives}))
}

/// The flat 1:1 pattern of one resolved gusset (`frame.miter` joint
/// `gusset:<id>`): a plate's outline, or a wrap's developed rectangle.
pub(crate) fn flat_study(
    id: &str,
    resolved: &Value,
    output: &crate::miter_exports::Options,
) -> CoreResult<Value> {
    let item = resolved["items"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|g| g["id"] == id)
        .ok_or_else(|| CoreError::validation(format!("No gusset {id}")))?;
    let outline: Vec<[f64; 2]> = serde_json::from_value(item["flat_mm"].clone())
        .map_err(|_| CoreError::geometry("Gusset: invalid flat pattern"))?;
    let language = output.language;
    // The tubes it was resolved against, whatever its id; an id the person
    // wrote (the app's is the joint's key) follows.
    let tube = |key: &str| {
        let host = item[key].as_str().unwrap_or_default();
        crate::hole_wrap::host_name(language, &Default::default(), host)
    };
    let mut named = format!("{}–{}", tube("member"), tube("host"));
    if item["joint"] != id {
        named = format!("{named} · {id}");
    }
    let label = format!(
        "{} · {named}",
        language.choose(
            "Fazzoletto",
            "Gusset",
            "Knotenblech",
            "Cartela",
            "Gousset",
            "Reforço",
        )
    );
    let template = crate::miter_exports::Template::flat(&label, language, &outline).identified(
        output,
        id,
        Default::default(),
    );
    let thickness = item["thickness_mm"].as_f64().unwrap_or_default();
    let mut result = json!({
        "joint": format!("gusset:{id}"), "status": "flat_pattern",
        "gusset": item, "template_svg": template.svg(),
        "limitations": ["The pattern is the gusset's flat size at 1:1; a wrap is developed at mid-thickness. Fit and trim it on the tubes before brazing."],
    });
    if output.geometry {
        result["template_geometry"] = template.geometry();
    }
    if let Some(format) = output.format {
        result["template_export"] = template.export(
            format,
            &format!("gusset-{id}"),
            &format!("{thickness} mm"),
            [0., 0.],
        );
    }
    Ok(result)
}
