//! Frame features in the CAD plan (#231), from the same resolved rows as the
//! drawing and the workshop: bosses, guides, stops and clips become named
//! bodies (`feature_<id>`); a boss's tube hole and each port, vent or drain is
//! cut through one wall of its host when the host is a round, oval or
//! BB-shell solid; anything else is a marker with its reason. The bottle,
//! cage and rail of a mount follow its equipment and are named
//! `envelope_<id>`. Cable housings are not modelled and are listed too.

use super::{array, number, text, Body, Shape};
use crate::{interfaces::vector, CoreResult};
use bikecraft_cad::WallHole;
use serde_json::{json, Value};
use std::f64::consts::TAU;

/// Hosts whose plan body has the same name.
const HOSTS: [&str; 5] = [
    "top_tube",
    "down_tube",
    "seat_tube",
    "head_tube",
    "bb_shell",
];

fn primitive(p: &Value) -> CoreResult<Shape> {
    let v = |key| vector(&p[key]);
    Ok(match text(p, "kind")? {
        "trunnion" => {
            let profile = &p["profile"];
            let oval = if profile["kind"] == "oval" {
                Some([
                    number(profile, "width_mm")? / 2.,
                    number(profile, "height_mm")? / 2.,
                ])
            } else {
                None
            };
            let polygon = if !profile.is_null() && oval.is_none() && profile["kind"] != "round" {
                super::read(&profile["outer"], "saddle profile")?
            } else {
                vec![]
            };
            Shape::Trunnion {
                saddle_sections: super::read(&p["saddle_sections"], "saddle")?,
                axis: v("axis")?,
                x_axis: v("x_axis")?,
                center_mm: v("center_mm")?,
                height_mm: number(p, "height_mm")?,
                radius_mm: number(p, "radius_mm")?,
                square: p["square"] == true,
                origin_mm: v("origin_mm")?,
                tangent: v("tangent")?,
                tube_radius_mm: number(p, "tube_radius_mm")?,
                axis_u: v("axis_u").ok(),
                oval,
                polygon,
            }
        }
        "annulus" => {
            let (axis, t) = (v("axis")?, number(p, "thickness_mm")?);
            let center = v("center_mm")?;
            let (inner, outer) = (number(p, "inner_radius_mm")?, number(p, "outer_radius_mm")?);
            Shape::Revolution {
                start: std::array::from_fn(|i| center[i] - axis[i] * t / 2.),
                end: Some(std::array::from_fn(|i| center[i] + axis[i] * t / 2.)),
                axis: None,
                profile: vec![[0., inner], [t, inner], [t, outer], [0., outer]],
            }
        }
        "oriented_box" => {
            let [l, w, h]: [f64; 3] = super::read(&p["dimensions_mm"], "box size")?;
            let (z, center) = (v("z_axis")?, v("center_mm")?);
            Shape::MountingPlate {
                origin_mm: std::array::from_fn(|i| center[i] - z[i] * h / 2.),
                x_axis: v("x_axis")?,
                y_axis: v("y_axis")?,
                normal_axis: z,
                length_mm: l,
                height_mm: w,
                thickness_mm: h,
                holes: Vec::new(),
            }
        }
        "cylinder" => {
            let (start, end) = (v("start_mm")?, v("end_mm")?);
            let (r, l) = (
                number(p, "diameter_mm")? / 2.,
                crate::geometry::norm(crate::geometry::sub(end, start)),
            );
            Shape::Revolution {
                start,
                end: Some(end),
                axis: None,
                profile: vec![[0., 0.], [0., r], [l, r], [l, 0.]],
            }
        }
        "extruded_outline" => Shape::Prism {
            origin_mm: v("origin_mm")?,
            x_axis: v("x_axis")?,
            y_axis: v("y_axis")?,
            z_axis: v("z_axis")?,
            outline_mm: super::read(&p["outline_mm"], "outline")?,
            height_mm: number(p, "height_mm")?,
        },
        other => {
            return Err(crate::CoreError::geometry(format!(
                "Unsupported feature primitive {other}"
            )))
        }
    })
}

/// A hole through the wall at a feature's resolved placement, `size` =
/// [length, width, end radius], along `axis` with its slot along `long`.
fn hole(
    id: &Value,
    placement: &Value,
    axis: &Value,
    long: &Value,
    size: [f64; 3],
) -> CoreResult<(String, WallHole)> {
    let (axis, radial) = (vector(axis)?, vector(&placement["radial"])?);
    // To about the centreline: the perimeter's equivalent radius along the tool.
    let radius = number(placement, "perimeter_length_mm")? / TAU;
    let reach = crate::geometry::dot(axis, radial).max(0.5);
    Ok((
        text(placement, "host")?.to_owned(),
        WallHole {
            id: id.as_str().unwrap_or_default().to_owned(),
            center_mm: vector(&placement["surface_mm"])?,
            axis,
            normal: vector(&placement["normal"])?,
            long_axis: vector(long)?,
            length_mm: size[0],
            width_mm: size[1],
            end_radius_mm: size[2],
            depth_mm: radius * reach,
        },
    ))
}

/// Add the feature bodies, cut the holes into their hosts and return the
/// plan's `features` report: bodies, holes (cut, with centre and axis) and
/// markers (with `host` and `reason`).
pub(super) fn add(bodies: &mut Vec<Body>, solved: &Value, frame: &Value) -> CoreResult<Value> {
    let mounts = solved["accessories"]["mounts"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut names = Vec::new();
    let mut holes = Vec::new();
    for m in mounts {
        if m["trunnions"].is_object()
            && array(m, "bosses")?
                .iter()
                .any(|b| !b["developed_mm"].is_array())
        {
            return Err(crate::CoreError::geometry(
                "Shifter saddle misses the tube wall",
            ));
        }
        let Some(size) = m["tube_hole_mm"].as_f64() else {
            continue;
        };
        for boss in array(m, "bosses")? {
            let p = &boss["placement"];
            holes.push(hole(
                &p["feature_id"],
                p,
                &boss["axis"],
                &p["tangent"],
                [size, size, size / 2.],
            )?);
        }
    }
    for g in solved["cables"]["guides"].as_array().into_iter().flatten() {
        if g["kind"] == "port" {
            let tool = &g["tool"];
            let size = [
                number(g, "length_mm")?,
                number(g, "width_mm")?,
                number(tool, "end_radius_mm")?,
            ];
            holes.push(hole(
                &g["id"],
                &g["placement"],
                &tool["tool_axis"],
                &tool["slot_axis"],
                size,
            )?);
        }
    }
    // #243: the relief hole, then the slot from just above the open top end.
    for row in frame["seat_slot"]["holes"].as_array().into_iter().flatten() {
        let mut p = row.clone();
        let size = if row["kind"] == "slot" {
            let t = vector(&row["tangent"])?;
            let at = vector(&row["surface_mm"])?;
            p["surface_mm"] = json!(crate::geometry::add(at, t));
            [number(row, "length_mm")? + 2., number(row, "width_mm")?, 0.]
        } else {
            let d = number(row, "diameter_mm")?;
            [d, d, d / 2.]
        };
        holes.push(hole(&row["id"], &p, &row["axis"], &row["tangent"], size)?);
    }
    let primitives = [
        solved["accessories"]["primitives"].as_array(),
        solved["cables"]["primitives"].as_array(),
        frame["seat_slot"]["primitives"].as_array(),
        frame["gussets"]["primitives"].as_array(),
    ];
    for p in primitives.into_iter().flatten().flatten() {
        let id = text(p, "id")?;
        // A mount's own primitives other than its bosses are study envelopes.
        let boss = p["kind"] == "trunnion"
            || p["guide_id"].is_string()
            || id.ends_with("_adapter")
            || holes.iter().any(|(_, h)| h.id == id);
        let name = if p["mount_id"].is_string() && !boss {
            format!("envelope_{id}")
        } else {
            format!("feature_{id}")
        };
        names.push(name.clone());
        bodies.push(Body::new(name, primitive(p)?));
    }

    let mut cut = Vec::new();
    let mut markers = Vec::new();
    for (host, h) in holes {
        let body = HOSTS
            .contains(&host.as_str())
            .then(|| bodies.iter_mut().find(|b| b.name == host))
            .flatten();
        let Some(body) = body else {
            markers.push(json!({"id":h.id,"host":host,"reason":"host"}));
            continue;
        };
        if !matches!(
            body.shape,
            Shape::Revolution { .. }
                | Shape::BbShell { .. }
                | Shape::BentTube { .. }
                | Shape::OvalLoft { .. }
                | Shape::CustomFillet { .. }
                | Shape::Drilled { .. }
        ) {
            markers.push(json!({"id":h.id,"host":host,"reason":"section"}));
            continue;
        }
        cut.push(
            json!({"id":h.id,"host":host,"center_mm":h.center_mm,"axis":h.axis,
            "long_axis":h.long_axis,"length_mm":h.length_mm,"width_mm":h.width_mm,
            "end_radius_mm":h.end_radius_mm}),
        );
        if let Shape::Drilled { holes, .. } = &mut body.shape {
            holes.push(h);
        } else {
            let base = std::mem::replace(
                &mut body.shape,
                Shape::BbShell {
                    width: 0.,
                    diameter: 0.,
                    bore: 0.,
                },
            );
            body.shape = Shape::Drilled {
                base: Box::new(base),
                holes: vec![h],
            };
        }
    }
    for route in solved["cables"]["routes"].as_array().into_iter().flatten() {
        markers.push(json!({"id":route["id"],"reason":"route"}));
    }
    Ok(json!({"bodies":names,"holes":cut,"markers":markers}))
}
