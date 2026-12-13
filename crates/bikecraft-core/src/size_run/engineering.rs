//! Member-specific engineering witnesses. Envelopes flag possible contact,
//! not structural approval. Missing hardware never becomes a positive fit.
use super::*;
use crate::{
    accessories::{Host, Piece},
    geometry::{add, cross, dot, norm, scale, sub, unit},
    interfaces::vector,
    models::FrameSpec,
};
use bikecraft_cad::cutter::{merge_intervals, Target};
use std::{f64::consts::TAU, ops::Range};

type Point = [f64; 3];
struct Tube {
    id: String,
    path: Vec<(Point, f64)>,
    cuts: Vec<EndCut>,
}

impl Tube {
    fn new(id: String, path: Vec<(Point, f64)>) -> Self {
        Self {
            id,
            path,
            cuts: Vec::new(),
        }
    }

    fn sample(id: String, host: Host) -> CoreResult<Self> {
        // Straight round tubes need only one segment. Subdivide curved,
        // varying or tapered sections, bounding each with the outer radius.
        let mut path = Vec::new();
        if let Host::Standard(pieces, radius) = &host {
            let mut s = 0.;
            path.push((host.sample(0.)?.origin, *radius));
            for piece in pieces {
                let n = if matches!(piece, Piece::Line(..)) {
                    1
                } else {
                    (piece.length() / 5.).ceil().max(1.) as usize
                };
                for i in 1..=n {
                    path.push((
                        host.sample(s + piece.length() * i as f64 / n as f64)?
                            .origin,
                        *radius,
                    ));
                }
                s += piece.length();
            }
            return Ok(Self::new(id, path));
        }
        let steps = (host.length() / 5.).ceil().clamp(1., 512.) as usize;
        for i in 0..=steps {
            let at = host.sample(host.length() * i as f64 / steps as f64)?;
            let radius = if let Some(section) = at.section {
                let outer: Vec<[f64; 2]> =
                    serde_json::from_value(section["section"]["outer"].clone())
                        .map_err(|_| CoreError::geometry("Missing section outline"))?;
                outer.iter().map(|[x, y]| x.hypot(*y)).fold(0., f64::max)
            } else {
                at.surface_radius([0., 1., 0.])?
            };
            path.push((at.origin, radius));
        }
        Ok(Self::new(id, path))
    }
}

struct EndCut {
    origin: Point,
    axis: Point,
    depth: f64,
    targets: Vec<Target>,
}

impl EndCut {
    fn resolve(spec: &FrameSpec, frame: &Value, joint: &str) -> Option<Self> {
        let report = crate::miters::study_resolved(
            spec,
            frame,
            joint,
            None,
            false,
            Default::default(),
            false,
        )
        .ok()?;
        if report["status"] == "incomplete" {
            return None;
        }
        let source = &report["source"];
        let targets = report["cut_profile"]["cutters"]
            .as_array()?
            .iter()
            .map(|row| {
                Target::new(
                    vector(&row["start_mm"]).ok()?,
                    vector(&row["end_mm"]).ok()?,
                    [
                        row["outside_diameters_mm"][0].as_f64()?,
                        row["outside_diameters_mm"][1].as_f64()?,
                    ],
                )
                .ok()
            })
            .collect::<Option<_>>()?;
        Some(Self {
            origin: vector(&source["origin_mm"]).ok()?,
            axis: vector(&source["inward_axis"]).ok()?,
            depth: report["outer_depth_range_mm"][1]
                .as_f64()?
                .max(report["inner_depth_range_mm"][1].as_f64()?),
            targets,
        })
    }

    fn subtract_along(
        &self,
        origin: Point,
        axis: Point,
        mut span: Range<f64>,
        removed: &mut Vec<Range<f64>>,
    ) {
        // A cope only removes material at this end. Do not cut a later
        // crossing where a bent tube returns to the same mating surface.
        let station = dot(sub(origin, self.origin), self.axis);
        let speed = dot(axis, self.axis);
        if speed.abs() > 1e-8 {
            let a = -station / speed;
            let b = (self.depth - station) / speed;
            span.start = span.start.max(a.min(b));
            span.end = span.end.min(a.max(b));
        } else if !(0. ..=self.depth).contains(&station) {
            return;
        }
        for target in &self.targets {
            target.intersection(origin, axis, span.clone(), removed);
        }
    }
}

/// Check for shared space along generators inside the two finite outer
/// envelopes after subtracting their resolved end cuts. Capsule overlap
/// alone also counts air in front of a flat or coped tube end.
fn overlap_after_cuts(
    source: &[(Point, f64)],
    other: &[(Point, f64)],
    toward_other: Point,
    cuts: &[EndCut],
    other_cuts: &[EndCut],
) -> bool {
    let [(a, r0), (b, r1)] = [source[0], source[1]];
    let delta = sub(b, a);
    let length = norm(delta);
    let Ok(axis) = unit(delta) else { return false };
    let Ok(target) = Target::new(other[0].0, other[1].0, [2. * other[0].1, 2. * other[1].1]) else {
        return false;
    };
    let reference = if axis[0].abs() < 0.9 {
        [1., 0., 0.]
    } else {
        [0., 1., 0.]
    };
    let u = unit(sub(toward_other, scale(axis, dot(toward_other, axis))))
        .unwrap_or_else(|_| unit(cross(axis, reference)).unwrap());
    let v = cross(axis, u);
    let mut hits = Vec::new();
    let mut removed = Vec::new();
    let mut overlaps = |radial: Point| {
        hits.clear();
        let origin = add(a, scale(radial, r0));
        let direction = add(axis, scale(radial, (r1 - r0) / length));
        target.intersection(origin, direction, 0. ..length, &mut hits);
        hits.iter().any(|span| {
            removed.clear();
            for cut in cuts.iter().chain(other_cuts) {
                cut.subtract_along(origin, direction, span.clone(), &mut removed);
            }
            merge_intervals(&mut removed);
            let mut start = span.start;
            for cut in &removed {
                if cut.start - start > 1e-5 {
                    return true;
                }
                start = start.max(cut.end);
            }
            span.end - start > 1e-5
        })
    };
    overlaps([0.; 3])
        || (0..32).any(|i| {
            let (sin, cos) = (f64::from(i) * TAU / 32.).sin_cos();
            let radial = add(scale(u, cos), scale(v, sin));
            overlaps(scale(radial, 0.9999)) || overlaps(scale(radial, 0.5))
        })
}

// Closest points on two finite segments, including parallel and endpoint cases.
fn closest(a: Point, b: Point, c: Point, d: Point) -> (Point, Point) {
    let (u, v, w) = (sub(b, a), sub(d, c), sub(a, c));
    let (uu, vv, uv, uw, vw) = (dot(u, u), dot(v, v), dot(u, v), dot(u, w), dot(v, w));
    let det = uu * vv - uv * uv;
    let mut s = if det > 1e-12 * uu * vv {
        ((uv * vw - vv * uw) / det).clamp(0., 1.)
    } else {
        0.
    };
    let t = ((uv * s + vw) / vv.max(1e-15)).clamp(0., 1.);
    if t == 0. || t == 1. {
        s = ((uv * t - uw) / uu.max(1e-15)).clamp(0., 1.)
    }
    (add(a, scale(u, s)), add(c, scale(v, t)))
}

pub(super) fn intersections(
    spec: &FrameSpec,
    g: &Value,
    warnings: &mut Vec<Value>,
) -> CoreResult<()> {
    let graph = crate::connectivity::report(spec)?;
    let mut tubes = Vec::new();
    for (id, joints) in [
        ("top_tube", &["top_seat", "top_head"][..]),
        ("down_tube", &["down_bb_seat", "down_head"][..]),
        ("head_tube", &[][..]),
        ("seat_tube", &["seat_bb"][..]),
        ("bb_shell", &[][..]),
    ] {
        if (id == "top_tube" && !spec.has_top_tube())
            || (id == "down_tube" && !spec.has_down_tube())
        {
            continue;
        }
        let mut tube = Tube::sample(id.into(), Host::for_tube(id, g, spec, &Value::Null)?)?;
        tube.cuts.extend(
            joints
                .iter()
                .filter_map(|joint| EndCut::resolve(spec, g, joint)),
        );
        tubes.push(tube);
    }
    for (role, _) in g["rear_triangle"]["stays"]
        .as_object()
        .into_iter()
        .flatten()
    {
        let mut tube = Tube::sample(
            format!("rear_{role}"),
            Host::for_member(role, g, spec, &Value::Null)?,
        )?;
        let (host, suffix) = if role.starts_with("chain_") {
            ("bb_shell", "bb")
        } else {
            ("seat_tube", "seat")
        };
        let declared_host = spec
            .rear_triangle
            .as_ref()
            .and_then(|rear| rear.stays.get(role))
            .and_then(|stay| stay.start_host.as_ref());
        if declared_host.is_none_or(|anchor| anchor.tube == host) {
            tube.cuts
                .extend(EndCut::resolve(spec, g, &format!("{role}_{suffix}")));
        }
        tubes.push(tube);
    }
    for extra in g["extra_tubes"].as_array().into_iter().flatten() {
        let r = number(extra, "diameter_mm")? / 2.;
        tubes.push(Tube::new(
            format!("extra_tube_{}", extra["id"].as_str().unwrap()),
            vec![(vector(&extra["start"])?, r), (vector(&extra["end"])?, r)],
        ));
    }
    for (i, tube) in tubes.iter().enumerate() {
        for other in &tubes[..i] {
            let connected = |a: &str, b: &str| {
                graph["connections"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|e| (e["a"] == a && e["b"] == b) || (e["b"] == a && e["a"] == b))
            };
            let trimmed = tube.id.starts_with("rear_")
                || matches!(
                    (tube.id.as_str(), other.id.as_str()),
                    ("down_tube", "top_tube") | ("seat_tube", "down_tube")
                );
            // The joint study covers nominal joins unless the modeled
            // stay cut lets us compare the envelopes beyond the joint.
            if (!trimmed || tube.cuts.is_empty()) && connected(&tube.id, &other.id) {
                continue;
            }
            let mut deepest = 0.;
            let mut witness = None;
            for x in tube.path.windows(2) {
                for y in other.path.windows(2) {
                    let (p, q) = closest(x[0].0, x[1].0, y[0].0, y[1].0);
                    let gap = norm(sub(p, q)) - x[0].1.max(x[1].1) - y[0].1.max(y[1].1);
                    if gap >= deepest {
                        continue;
                    }
                    if tube.id.starts_with("rear_")
                        && other.id.starts_with("rear_")
                        && norm(sub(p, tube.path.last().unwrap().0)) < 1e-6
                        && norm(sub(q, other.path.last().unwrap().0)) < 1e-6
                    {
                        continue;
                    }
                    if trimmed && !overlap_after_cuts(x, y, sub(q, p), &tube.cuts, &other.cuts) {
                        continue;
                    }
                    witness = Some((p, q));
                    deepest = gap;
                }
            }
            if let Some(pair) = witness {
                warnings.push(json!({"code":"tube_intersection","path":format!("/geometry/{}",tube.id),
                    "detail":{"member":tube.id,"other":other.id,"gap_mm":deepest,"points_mm":pair,
                        "basis":if trimmed {"sampled_trimmed_envelopes"} else {"sampled_outer_envelopes"}}}));
            }
        }
    }
    Ok(())
}

pub(super) fn seating(
    spec: &FrameSpec,
    solved: &Value,
    warnings: &mut Vec<Value>,
) -> CoreResult<Value> {
    let seat = &solved["seating"];
    let p = &seat["parameters"];
    let m = &seat["metrics"];
    if !p.is_object() || m["available_insertion"] == "unavailable" {
        return Ok(json!({"status":"unchecked"}));
    }
    let g = &solved["geometry"];
    let top = vector(&g["points"]["seat_top"])?;
    let straight = if let Some(custom) = spec.tube_overrides.get("seat_tube") {
        norm(sub(
            top,
            crate::tubing::terminal_start(custom, [0.; 3], top)?,
        ))
    } else if let Some(samples) = g["seat_curve"]["samples"]
        .as_array()
        .filter(|_| g["seat_curve"]["radius"].is_number())
    {
        norm(sub(top, vector(&samples[samples.len() - 2])?))
    } else {
        norm(top) - spec.bb_od * 0.5
    };
    let insertion = number(p, "insertion_mm")?;
    let min = number(p, "minimum_insertion_mm")?;
    let total = number(m, "total_length_mm")?;
    let limit = p["free_insertion_depth_mm"].as_f64();
    let max = limit
        .unwrap_or(straight)
        .min(straight)
        .min(total - number(p, "dropper_travel_mm")? - 10.);
    let height = |depth| {
        let point = vector(&seat["datums"]["extended_saddle_reference"])?;
        let axis = vector(&seat["datums"]["seat_axis"])?;
        Ok::<_, CoreError>(norm(add(point, scale(axis, insertion - depth))))
    };
    let bore = m["nominal_seat_bore_mm"].as_f64();
    let mut status = "within_declared_limits";
    for (issue, code, field) in [
        (
            limit.is_none(),
            "post_depth_unchecked",
            "free_insertion_depth_mm",
        ),
        (bore.is_none(), "post_bore_unchecked", "post_diameter_mm"),
        (
            bore.is_some_and(|b| p["post_diameter_mm"].as_f64().unwrap() > b),
            "post_bore",
            "post_diameter_mm",
        ),
        (insertion > straight, "post_obstruction", "insertion_mm"),
        (
            insertion > max || insertion < min,
            "post_range",
            "insertion_mm",
        ),
    ] {
        if issue {
            status = "review";
            warnings.push(json!({"code":code,"path":format!("/seating/{field}"),"detail":{"insertion_mm":insertion,"straight_mm":straight,"minimum_mm":min,"maximum_mm":max,"bore_mm":bore,"post_mm":p["post_diameter_mm"]}}));
        }
    }
    Ok(
        json!({"status":status,"straight_mm":straight,"insertion_mm":insertion,"max_insertion_mm":max,"min_insertion_mm":min,
        "max_extension_mm":total-min,"min_extension_mm":total-max,
        "saddle_range_mm":if max>=min {Some([height(max)?,height(min)?])} else {None},
        "depth_declared":limit.is_some(),"saddle_height_mm":m["saddle_height_mm"],"saddle_setback_mm":m["saddle_setback_mm"]}),
    )
}
