//! Frame features in the CAD plan (#231), from the same resolved rows as the
//! drawing and the workshop: bosses, guides, stops and clips become named
//! bodies (`feature_<id>`); a boss's tube hole and each port, vent or drain is
//! cut through one wall of its tube. Missing walls stay named markers. The bottle,
//! cage and rail of a mount follow its equipment and are named
//! `envelope_<id>`. Cable housings are not modelled and are listed too.

use super::{array, number, text, Body, Shape};
use crate::{interfaces::vector, CoreResult};
use bikecraft_cad::WallHole;
use serde_json::{json, Value};

/// Keep the placement name on the report. CAD prefixes rear and extra bodies.
fn body_name(host: &str) -> String {
    let id = host.strip_prefix("extra_tube_").unwrap_or(host);
    if crate::topology::valid_member_id(id) {
        format!("extra_{id}")
    } else if matches!(
        host,
        "chain_left" | "chain_drive" | "seat_left" | "seat_drive"
    ) {
        format!("rear_{host}")
    } else {
        host.to_owned()
    }
}

pub(super) fn primitive(p: &Value) -> CoreResult<Shape> {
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
        #[cfg(not(target_family = "wasm"))]
        "fender_shell" => {
            // Python revolves the profile `[-y, radius]` about the wheel axis (0, -1, 0)
            // from `start_deg` in the x-z plane.
            let (start, sweep) = (number(p, "start_deg")?.to_radians(), number(p, "sweep_deg")?);
            let profile: Vec<[f64; 2]> = super::read(&p["profile_mm"], "fender profile")?;
            Shape::SweptRevolution {
                start_mm: v("center_mm")?,
                axis: [0., -1., 0.],
                radial: [start.cos(), 0., start.sin()],
                profile: profile.into_iter().map(|[y, r]| [-y, r]).collect(),
                sweep_deg: sweep,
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
        #[cfg(not(target_family = "wasm"))]
        "saddle_shell" => {
            let (origin, along) = (v("origin_mm")?, v("x_axis")?);
            let (lateral, vertical) = (v("y_axis")?, v("z_axis")?);
            let rows = array(p, "sections")?
                .iter()
                .map(|section| {
                    Ok([
                        number(section, "x_mm")?,
                        number(section, "half_width_mm")?,
                        number(section, "top_mm")?,
                        number(section, "bottom_mm")?,
                    ])
                })
                .collect::<CoreResult<Vec<_>>>()?;
            let sections = smooth_rows(&rows)
                .into_iter()
                .map(|[x, half_width, top, bottom]| {
                    let centre = (top + bottom) / 2.;
                    Ok(bikecraft_cad::EllipseSection {
                        origin_mm: std::array::from_fn(|k| {
                            origin[k] + x * along[k] + centre * vertical[k]
                        }),
                        axis_u: lateral,
                        axis_v: vertical,
                        a: half_width,
                        b: (top - bottom) / 2.,
                    })
                })
                .collect::<CoreResult<Vec<_>>>()?;
            Shape::SolidLoft { sections }
        }
        #[cfg(not(target_family = "wasm"))]
        "stepped_bore" => {
            let steps: Vec<[f64; 2]> = super::read(&p["steps_mm"], "bore steps")?;
            Shape::Revolution {
                start: v("origin_mm")?,
                end: None,
                axis: Some(v("axis")?),
                profile: stepped_bore_profile(
                    &steps,
                    number(p, "bore_length_mm")?,
                    number(p, "bore_radius_mm")?,
                ),
            }
        }
        other => {
            return Err(crate::CoreError::geometry(format!(
                "Unsupported feature primitive {other}"
            )))
        }
    })
}

/// Intermediate sections between each pair of saddle sections. Python lofts a smooth
/// solid through its sections; a ruled loft through the sections alone is 0.08 % too
/// small. With four steps per interval the ruled volume is within 0.01 % of the
/// integral of the Catmull-Rom curve through them, and the built saddle measures
/// 0.04 % from Python's (0.012 mm at the worst corner) for the default saddle: a
/// match of volume and box, not of the surfaces.
#[cfg(not(target_family = "wasm"))]
const SADDLE_SUBSTEPS: usize = 4;

/// Rows of `[x, half width, top, bottom]` with `SADDLE_SUBSTEPS` cubic Hermite steps
/// between each pair (tangents from finite differences, as a Catmull-Rom curve).
#[cfg(not(target_family = "wasm"))]
fn smooth_rows(rows: &[[f64; 4]]) -> Vec<[f64; 4]> {
    let n = rows.len();
    if n < 3 || rows.windows(2).any(|w| w[1][0] <= w[0][0]) {
        return rows.to_vec();
    }
    let slope = |i: usize, c: usize| {
        if i == 0 || i == n - 1 {
            let (a, b) = if i == 0 { (0, 1) } else { (n - 2, n - 1) };
            return (rows[b][c] - rows[a][c]) / (rows[b][0] - rows[a][0]);
        }
        let (hl, hr) = (rows[i][0] - rows[i - 1][0], rows[i + 1][0] - rows[i][0]);
        (hl * hl * rows[i + 1][c] - hr * hr * rows[i - 1][c] + (hr * hr - hl * hl) * rows[i][c])
            / (hl * hr * (hl + hr))
    };
    let mut out = Vec::with_capacity((n - 1) * SADDLE_SUBSTEPS + 1);
    for i in 0..n - 1 {
        let h = rows[i + 1][0] - rows[i][0];
        for j in 0..SADDLE_SUBSTEPS {
            let t = j as f64 / SADDLE_SUBSTEPS as f64;
            let (h00, h10) = (2. * t.powi(3) - 3. * t * t + 1., t.powi(3) - 2. * t * t + t);
            let (h01, h11) = (-2. * t.powi(3) + 3. * t * t, t.powi(3) - t * t);
            out.push(std::array::from_fn(|c| {
                if c == 0 {
                    rows[i][0] + t * h
                } else {
                    h00 * rows[i][c] + h10 * h * slope(i, c) + h01 * rows[i + 1][c] + h11 * h * slope(i + 1, c)
                }
            }));
        }
    }
    out.push(rows[n - 1]);
    out
}

#[cfg(not(target_family = "wasm"))]
/// Python's `stepped_bore_profile`: each `[length, radius]` step outward along
/// the axis, then the bore of `bore_radius` back from `bore_length` to the origin.
fn stepped_bore_profile(steps: &[[f64; 2]], depth: f64, bore_radius: f64) -> Vec<[f64; 2]> {
    let mut axial = 0.;
    let mut profile = Vec::new();
    for [length, radius] in steps {
        profile.extend([[axial, *radius], [axial + length, *radius]]);
        axial += length;
    }
    if depth < axial {
        profile.extend([[axial, 0.], [depth, 0.]]);
    }
    profile.extend([[depth, bore_radius], [0., bore_radius]]);
    profile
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
    Ok((
        text(placement, "host")?.to_owned(),
        WallHole {
            id: id.as_str().unwrap_or_default().to_owned(),
            center_mm: vector(&placement["surface_mm"])?,
            axis: vector(axis)?,
            normal: vector(&placement["normal"])?,
            long_axis: vector(long)?,
            length_mm: size[0],
            width_mm: size[1],
            end_radius_mm: size[2],
            depth_mm: 0.,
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
    for (host, mut h) in holes {
        let name = body_name(&host);
        let Some(body) = bodies.iter_mut().find(|b| b.name == name) else {
            markers.push(json!({"id":h.id,"host":host,"reason":"host"}));
            continue;
        };
        let base = match &body.shape {
            Shape::Drilled { base, .. } => base.as_ref(),
            shape => shape,
        };
        let Ok((_, depth)) = h.wall_span(base) else {
            markers.push(json!({"id":h.id,"host":host,"reason":"section"}));
            continue;
        };
        h.depth_mm = depth;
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
