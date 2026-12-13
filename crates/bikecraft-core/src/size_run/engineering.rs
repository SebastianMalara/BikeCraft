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
use std::{cell::OnceCell, f64::consts::TAU, ops::Range};

type Point = [f64; 3];
type Envelope = (Point, Point, [f64; 2]);

#[derive(Clone, Copy)]
struct Station {
    point: Point,
    radius: f64,
    along: f64,
}

#[derive(Default)]
struct TubeEnd {
    joint: Option<String>,
    at_bb: bool,
    cut: OnceCell<Option<EndCut>>,
}

impl TubeEnd {
    fn cut(&self, spec: &FrameSpec, frame: &Value) -> Option<&EndCut> {
        let joint = self.joint.as_deref()?;
        self.cut
            .get_or_init(|| EndCut::resolve(spec, frame, joint))
            .as_ref()
    }
}

struct Tube {
    id: String,
    path: Vec<Station>,
    ends: [TubeEnd; 2],
}

impl Tube {
    fn sample(id: String, host: Host) -> CoreResult<Self> {
        // Keep straight round pieces whole and sample the curved or profiled stock.
        let mut path = Vec::new();
        if let Host::Standard(pieces, radius) = &host {
            let mut s = 0.;
            path.push(Station {
                point: host.sample(0.)?.origin,
                radius: *radius,
                along: 0.,
            });
            for piece in pieces {
                let length = piece.length();
                let steps = if matches!(piece, Piece::Line(..)) {
                    1
                } else {
                    (length / 5.).ceil().max(1.) as usize
                };
                for i in 1..=steps {
                    let along = s + length * i as f64 / steps as f64;
                    path.push(Station {
                        point: host.sample(along)?.origin,
                        radius: *radius,
                        along,
                    });
                }
                s += length;
            }
        } else {
            let length = host.length();
            let steps = (length / 5.).ceil().clamp(1., 512.) as usize;
            for i in 0..=steps {
                let along = length * i as f64 / steps as f64;
                let at = host.sample(along)?;
                let radius = if let Some(section) = at.section {
                    let section = &section["section"];
                    if let Some(outline) = section["outer"].as_array() {
                        outline.iter().try_fold(0_f64, |radius, p| {
                            let [x, y] = serde_json::from_value::<[f64; 2]>(p.clone())
                                .map_err(|_| CoreError::geometry("Invalid section outline"))?;
                            Ok::<_, CoreError>(radius.max(x.hypot(y)))
                        })?
                    } else {
                        number(section, "width_mm")?.max(number(section, "height_mm")?) / 2.
                    }
                } else {
                    at.surface_radius([0., 1., 0.])?
                };
                path.push(Station {
                    point: at.origin,
                    radius,
                    along,
                });
            }
        }
        Ok(Self {
            id,
            path,
            ends: Default::default(),
        })
    }

    fn distance_from_end(&self, end: usize, station: f64) -> f64 {
        if end == 0 {
            station
        } else {
            self.path.last().unwrap().along - station
        }
    }

    fn bb_ends(&self, segment: &[Station], point: Point, bb_radius: f64) -> [bool; 2] {
        let delta = sub(segment[1].point, segment[0].point);
        let fraction = (dot(sub(point, segment[0].point), delta) / dot(delta, delta)).clamp(0., 1.);
        let station = segment[0].along + fraction * (segment[1].along - segment[0].along);
        std::array::from_fn(|end| {
            self.ends[end].at_bb
                && self.distance_from_end(end, station)
                    <= bb_radius + segment[0].radius.max(segment[1].radius)
        })
    }

    fn segment_cuts<'a>(
        &'a self,
        segment: &[Station],
        cuts: [Option<&'a EndCut>; 2],
    ) -> impl Iterator<Item = SegmentCut<'a>> {
        let segment = [segment[0], segment[1]];
        cuts.into_iter().enumerate().filter_map(move |(end, cut)| {
            let cut = cut?;
            let [a, b] = [segment[end], segment[1 - end]];
            let offset = self.distance_from_end(end, a.along);
            let remaining = cut.scope.length - offset;
            if remaining <= 0. {
                return None;
            }
            let fraction = remaining / (b.along - a.along).abs();
            let delta = sub(b.point, a.point);
            let plane = (fraction < 1.).then(|| (add(a.point, scale(delta, fraction)), delta));
            Some(SegmentCut { cut, plane })
        })
    }
}

struct EndCut {
    scope: Target,
    targets: Vec<Target>,
}

impl EndCut {
    fn resolve(spec: &FrameSpec, frame: &Value, joint: &str) -> Option<Self> {
        let cut = crate::miters::intersection_cut(spec, frame, joint).ok()?;
        let target = |(start, end, diameters): Envelope| Target::new(start, end, diameters).ok();
        Some(Self {
            scope: target(serde_json::from_value(cut["scope"].clone()).ok()?)?,
            targets: serde_json::from_value::<Vec<Envelope>>(cut["cutters"].clone())
                .ok()?
                .into_iter()
                .map(target)
                .collect::<Option<_>>()?,
        })
    }
}

// The plane bounds curvilinear distance on the owning segment. The finite
// stock scope separately bounds the cut along and around its original axis.
struct SegmentCut<'a> {
    cut: &'a EndCut,
    plane: Option<(Point, Point)>,
}

impl SegmentCut<'_> {
    fn subtract_along(
        &self,
        origin: Point,
        direction: Point,
        mut span: Range<f64>,
        scope_spans: &mut Vec<Range<f64>>,
        removed: &mut Vec<Range<f64>>,
    ) {
        if let Some((point, inward)) = self.plane {
            let offset = dot(sub(origin, point), inward);
            let speed = dot(direction, inward);
            if speed.abs() > 1e-10 {
                let crossing = -offset / speed;
                if speed > 0. {
                    span.end = span.end.min(crossing);
                } else {
                    span.start = span.start.max(crossing);
                }
            } else if offset > 1e-8 {
                return;
            }
        }
        scope_spans.clear();
        self.cut
            .scope
            .intersection(origin, direction, span, scope_spans);
        for span in scope_spans.iter() {
            for target in &self.cut.targets {
                target.intersection(origin, direction, span.clone(), removed);
            }
        }
    }
}

struct Witness {
    gap: f64,
    points: (Point, Point),
}

impl Witness {
    fn strongest(best: &mut Option<Self>, candidate: Option<Self>) {
        if let Some(hit) = candidate.filter(|hit| best.as_ref().is_none_or(|old| hit.gap < old.gap))
        {
            *best = Some(hit);
        }
    }
}

/// Find a common span on one of the generators after both end cuts.
/// Its endpoints and length describe the same residual interference.
fn overlap_after_cuts(
    source: &[Station],
    other: &[Station],
    toward_other: Point,
    cuts: &[SegmentCut<'_>],
) -> Option<Witness> {
    let [a, b] = [source[0], source[1]];
    let delta = sub(b.point, a.point);
    let length = norm(delta);
    let axis = unit(delta).ok()?;
    let target = Target::new(
        other[0].point,
        other[1].point,
        [2. * other[0].radius, 2. * other[1].radius],
    )
    .ok()?;
    let reference = if axis[0].abs() < 0.9 {
        [1., 0., 0.]
    } else {
        [0., 1., 0.]
    };
    let u = unit(sub(toward_other, scale(axis, dot(toward_other, axis))))
        .unwrap_or_else(|_| unit(cross(axis, reference)).unwrap());
    let v = cross(axis, u);
    let mut hits = Vec::new();
    let mut scope_spans = Vec::new();
    let mut removed = Vec::new();
    let mut best = None;
    let mut sample = |radial: Point| {
        hits.clear();
        let origin = add(a.point, scale(radial, a.radius));
        let direction = add(axis, scale(radial, (b.radius - a.radius) / length));
        target.intersection(origin, direction, 0. ..length, &mut hits);
        let mut record = |start, end| {
            if end - start > 1e-5 {
                let at = |t| add(origin, scale(direction, t));
                let points = (at(start), at(end));
                Witness::strongest(
                    &mut best,
                    Some(Witness {
                        gap: -norm(sub(points.1, points.0)),
                        points,
                    }),
                );
            }
        };
        for span in &hits {
            removed.clear();
            for cut in cuts {
                cut.subtract_along(
                    origin,
                    direction,
                    span.clone(),
                    &mut scope_spans,
                    &mut removed,
                );
            }
            merge_intervals(&mut removed);
            let mut start = span.start;
            for cut in &removed {
                record(start, cut.start);
                start = start.max(cut.end);
            }
            record(start, span.end);
        }
    };
    sample([0.; 3]);
    for i in 0..32 {
        let (sin, cos) = (f64::from(i) * TAU / 32.).sin_cos();
        let radial = add(scale(u, cos), scale(v, sin));
        sample(scale(radial, 0.9999));
        sample(scale(radial, 0.5));
    }
    best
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
    let connections = graph["connections"].as_array().unwrap();
    let connected = |a: &str, b: &str| {
        connections
            .iter()
            .any(|e| (e["a"] == a && e["b"] == b) || (e["b"] == a && e["a"] == b))
    };
    let mut tubes = Vec::new();
    for (id, joints) in [
        ("top_tube", [Some("top_seat"), Some("top_head")]),
        ("down_tube", [Some("down_bb_seat"), Some("down_head")]),
        ("head_tube", [None, None]),
        ("seat_tube", [Some("seat_bb"), None]),
        ("bb_shell", [None, None]),
    ] {
        if (id == "top_tube" && !spec.has_top_tube())
            || (id == "down_tube" && !spec.has_down_tube())
        {
            continue;
        }
        let mut tube = Tube::sample(id.into(), Host::for_tube(id, g, spec, &Value::Null)?)?;
        tube.ends[0].at_bb = matches!(id, "seat_tube" | "down_tube");
        for (end, joint) in tube.ends.iter_mut().zip(joints) {
            end.joint = joint.map(str::to_owned);
        }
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
        let chain = role.starts_with("chain_");
        let (host, suffix) = if chain {
            ("bb_shell", "bb")
        } else {
            ("seat_tube", "seat")
        };
        let declared_host = spec
            .rear_triangle
            .as_ref()
            .and_then(|rear| rear.stays.get(role))
            .and_then(|stay| stay.start_host.as_ref());
        tube.ends[0].at_bb = declared_host.map_or(chain, |anchor| anchor.tube == "bb_shell");
        if declared_host.is_none_or(|anchor| anchor.tube == host) {
            tube.ends[0].joint = Some(format!("{role}_{suffix}"));
        }
        tubes.push(tube);
    }
    for extra in g["extra_tubes"].as_array().into_iter().flatten() {
        let id = format!("extra_tube_{}", extra["id"].as_str().unwrap());
        let mut tube = Tube::sample(id.clone(), Host::for_member(&id, g, spec, &Value::Null)?)?;
        for (end, endpoint) in tube.ends.iter_mut().zip(["start", "end"]) {
            end.at_bb = extra[format!("{endpoint}_host")] == "bb_shell"
                || graph["anchors"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|anchor| {
                        anchor["member"] == id
                            && anchor["endpoint"] == endpoint
                            && (anchor["host"] == "bb_shell"
                                || anchor["joint_host"]["tube"] == "bb_shell")
                    });
        }
        tubes.push(tube);
    }
    let bb_radius = spec.bb_od.max(spec.bb_width) / 2.;
    for (i, tube) in tubes.iter().enumerate() {
        for other in &tubes[..i] {
            let rear = tube.id.starts_with("rear_");
            let trimmed = rear
                || matches!(
                    (tube.id.as_str(), other.id.as_str()),
                    ("down_tube", "top_tube") | ("seat_tube", "down_tube")
                );
            let nominal = connected(&tube.id, &other.id);
            if nominal && (!trimmed || tube.ends[0].joint.is_none()) {
                continue;
            }

            let mut best = None;
            for x in tube.path.windows(2) {
                for y in other.path.windows(2) {
                    let (p, q) = closest(x[0].point, x[1].point, y[0].point, y[1].point);
                    let gap = norm(sub(p, q))
                        - x[0].radius.max(x[1].radius)
                        - y[0].radius.max(y[1].radius);
                    if gap >= 0. {
                        continue;
                    }
                    if rear
                        && other.id.starts_with("rear_")
                        && norm(sub(p, tube.path.last().unwrap().point)) < 1e-6
                        && norm(sub(q, other.path.last().unwrap().point)) < 1e-6
                    {
                        continue;
                    }

                    let (tube_cuts, other_cuts) = if trimmed {
                        (
                            tube.ends.each_ref().map(|end| end.cut(spec, g)),
                            other.ends.each_ref().map(|end| end.cut(spec, g)),
                        )
                    } else {
                        ([None; 2], [None; 2])
                    };
                    // An unavailable cut leaves the old nominal shell exemption
                    // in force only at the two BB ends, within the shell region.
                    if norm(p).max(norm(q)) <= bb_radius {
                        let at_bb = tube.bb_ends(x, p, bb_radius);
                        let other_at_bb = other.bb_ends(y, q, bb_radius);
                        let incident = |member: &Tube, ends: [bool; 2]| {
                            member.id == "bb_shell" || ends.contains(&true)
                        };
                        let missing = |ends: [bool; 2], cuts: [Option<&EndCut>; 2]| {
                            ends.into_iter()
                                .zip(cuts)
                                .any(|(at_bb, cut)| at_bb && cut.is_none())
                        };
                        if incident(tube, at_bb)
                            && incident(other, other_at_bb)
                            && (missing(at_bb, tube_cuts) || missing(other_at_bb, other_cuts))
                        {
                            continue;
                        }
                    }
                    if nominal && tube_cuts[0].is_none() && other.id != "bb_shell" {
                        continue;
                    }

                    let candidate = if trimmed {
                        let active: Vec<_> = tube
                            .segment_cuts(x, tube_cuts)
                            .chain(other.segment_cuts(y, other_cuts))
                            .collect();
                        overlap_after_cuts(x, y, sub(q, p), &active)
                    } else {
                        Some(Witness {
                            gap,
                            points: (p, q),
                        })
                    };
                    Witness::strongest(&mut best, candidate);
                }
            }
            if let Some(witness) = best {
                warnings.push(json!({"code":"tube_intersection","path":format!("/geometry/{}",tube.id),
                    "detail":{"member":tube.id,"other":other.id,"gap_mm":witness.gap,"points_mm":witness.points,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn round_tube(id: &str, path: &[Point], radius: f64) -> Tube {
        let pieces = path.windows(2).map(|p| Piece::Line(p[0], p[1])).collect();
        Tube::sample(id.into(), Host::Standard(pieces, radius)).unwrap()
    }

    #[test]
    fn chainstay_return_on_the_drive_side_is_outside_the_left_bb_cut() {
        let origin = [0., 25., 0.];
        let stay = round_tube(
            "rear_chain_left",
            &[
                origin,
                [-45., 25., 0.],
                [-45., -25., 0.],
                [-12., -25., 0.],
                [-8., -25., 0.],
            ],
            6.,
        );
        let shell = round_tube("bb_shell", &[[0., -34., 0.], [0., 34., 0.]], 22.);
        let cut = EndCut {
            scope: Target::new(origin, [-22., 25., 0.], [12.; 2]).unwrap(),
            targets: vec![Target::new(shell.path[0].point, shell.path[1].point, [44.; 2]).unwrap()],
        };
        let first = &stay.path[..2];
        let returning = &stay.path[3..];
        let test = |segment: &[Station]| {
            let cuts: Vec<_> = stay.segment_cuts(segment, [Some(&cut), None]).collect();
            overlap_after_cuts(segment, &shell.path, [0.; 3], &cuts)
        };
        assert!(test(first).is_none());
        let witness = test(returning).expect("return crosses the shell on the drive side");
        assert!(witness.points.0[1] < -19. && witness.gap < -3.9);
    }

    #[test]
    fn seatstay_return_far_down_the_seat_tube_is_outside_the_seat_cut() {
        let origin = [0., 0., 350.];
        let stay = round_tube(
            "rear_seat_left",
            &[
                origin,
                [-60., 0., 350.],
                [-60., 0., 150.],
                [-12., 0., 150.],
                [-12., 0., 140.],
            ],
            7.,
        );
        let seat = round_tube("seat_tube", &[[0., 0., 0.], [0., 0., 500.]], 16.);
        let cut = EndCut {
            scope: Target::new(origin, [-16., 0., 350.], [14.; 2]).unwrap(),
            targets: vec![Target::new(seat.path[0].point, seat.path[1].point, [32.; 2]).unwrap()],
        };
        let test = |segment: &[Station]| {
            let cuts: Vec<_> = stay.segment_cuts(segment, [Some(&cut), None]).collect();
            overlap_after_cuts(segment, &seat.path, [0.; 3], &cuts)
        };
        assert!(test(&stay.path[..2]).is_none());
        let witness =
            test(&stay.path[3..]).expect("return crosses the seat tube 200 mm below the joint");
        assert!(witness.points.0[2] <= 150. && witness.gap < -9.9);
    }

    #[test]
    fn witness_at_the_cut_reports_only_the_remaining_overlap() {
        let tube = round_tube("tube", &[[0., 0., 0.], [40., 0., 0.]], 2.);
        let other = round_tube("other", &[[10., 0., -10.], [10., 0., 10.]], 0.5);
        let cut = EndCut {
            scope: Target::new([0.; 3], [10., 0., 0.], [4.; 2]).unwrap(),
            targets: vec![Target::new([-1., 0., 0.], [10., 0., 0.], [10.; 2]).unwrap()],
        };
        let cuts: Vec<_> = tube.segment_cuts(&tube.path, [Some(&cut), None]).collect();
        let hit = overlap_after_cuts(&tube.path, &other.path, [0.; 3], &cuts).unwrap();
        assert!((hit.gap + 0.5).abs() < 1e-8);
        assert!((hit.points.0[0] - 10.).abs() < 1e-8);
        assert!((hit.points.1[0] - 10.5).abs() < 1e-8);
        assert!((norm(sub(hit.points.1, hit.points.0)) + hit.gap).abs() < 1e-8);
    }

    #[test]
    fn cut_never_subtracts_material_outside_its_stock_radius() {
        let cut = EndCut {
            scope: Target::new([0., 25., 0.], [-22., 25., 0.], [12.; 2]).unwrap(),
            targets: vec![Target::new([0., -34., 0.], [0., 34., 0.], [44.; 2]).unwrap()],
        };
        let segment = SegmentCut {
            cut: &cut,
            plane: None,
        };
        let mut scope = Vec::new();
        let mut removed = Vec::new();
        segment.subtract_along(
            [0., -25., 0.],
            [-1., 0., 0.],
            0. ..12.,
            &mut scope,
            &mut removed,
        );
        assert!(removed.is_empty());
        segment.subtract_along(
            [0., 25., 0.],
            [-1., 0., 0.],
            0. ..12.,
            &mut scope,
            &mut removed,
        );
        assert_eq!(removed, [0. ..12.]);
    }
}
