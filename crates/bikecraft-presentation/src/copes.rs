//! Technical silhouettes from the same world-space cut samples as the wraps.
use super::{
    convex_hull, cross_product, n, normalized, p, project, scaled, sum, svg_microns, union_outline,
};
use bikecraft_core::{ground::GroundPose, models::FrameSpec, resolved_miter_profile};
use serde_json::Value;
use std::collections::BTreeMap;

type Point = [f64; 3];
type Ring = Vec<(f64, f64)>;

pub(super) struct Copes {
    ends: BTreeMap<String, [Option<End>; 2]>,
    pose: GroundPose,
}

struct End {
    profile: Vec<(f64, Point)>,
    depth: f64,
    axis: Point,
    origin: Point,
    taper: [f64; 2],
    arc: Option<(Point, Point, f64)>,
}

impl Copes {
    pub(super) fn resolve(spec: &FrameSpec, frame: &Value, pose: GroundPose) -> Self {
        let mut ends = BTreeMap::new();
        let mut member = |role: &str, joints: [&str; 2], segments: &Value| {
            let cuts = [0, 1].map(|i| {
                let report = resolved_miter_profile(spec, frame, joints[i]).ok()?;
                End::read(&report, &segments[0], i == 1)
            });
            if cuts.iter().any(Option::is_some) {
                ends.insert(role.to_owned(), cuts);
            }
        };
        for (role, joints) in [
            ("top_tube", ["top_seat", "top_head"]),
            ("down_tube", ["down_bb_seat", "down_head"]),
        ] {
            if frame["tubes"][role].is_object() {
                member(role, joints, &Value::Null);
            }
        }
        let rear = &frame["rear_triangle"];
        for (role, bucket, suffixes) in [
            ("seat_left", "stays", ["seat", "dropout"]),
            ("seat_drive", "stays", ["seat", "dropout"]),
            ("chain_left", "stays", ["bb", "dropout"]),
            ("chain_drive", "stays", ["bb", "dropout"]),
            ("seat_bridge", "bridges", ["drive", "left"]),
            ("chain_bridge", "bridges", ["drive", "left"]),
        ] {
            if let Some(segments) = rear[bucket][role].get("segments") {
                let joints = suffixes.map(|end| format!("{role}_{end}"));
                member(role, joints.each_ref().map(String::as_str), segments);
            }
        }
        for tube in frame["extra_tubes"].as_array().into_iter().flatten() {
            if !tube["material"].is_null() {
                let id = tube["id"].as_str().unwrap();
                let joints = ["start", "end"].map(|end| format!("extra:{id}:{end}"));
                member(
                    &format!("extra_tube_{id}"),
                    joints.each_ref().map(String::as_str),
                    &Value::Null,
                );
            }
        }
        // The seat can still receive a top tube without a resolved BB cut.
        let base = resolved_miter_profile(spec, frame, "seat_bb")
            .ok()
            .and_then(|report| End::read(&report, &Value::Null, false));
        ends.insert("seat_tube".into(), [base, None]);
        Self { ends, pose }
    }

    // The projected rim can be concave and can stop just short of the host
    // at its centre (fit gap). Mask through the first full section, so the
    // host edge breaks once between the two outside generators.
    pub(super) fn masks(&self, host: &str) -> Vec<Vec<super::IntPoint>> {
        let joints: &[(&str, usize)] = match host {
            "head_tube" => &[("top_tube", 1), ("down_tube", 1)],
            "seat_tube" => &[("top_tube", 0), ("down_tube", 0), ("seat_drive", 0)],
            _ => return Vec::new(),
        };
        joints
            .iter()
            .filter_map(|&(role, i)| {
                let cut = self.ends.get(role)?[i].as_ref()?;
                let points = cut.profile.iter().flat_map(|&(at, pt)| {
                    [pt, cut.advance(pt, at, cut.depth)].map(|p| project(self.pose.place(p), true))
                });
                Some(super::outline_points(convex_hull(points.collect())))
            })
            .collect()
    }

    pub(super) fn round_outline(
        &self,
        role: &str,
        points: &[Point],
        radius: f64,
    ) -> Option<String> {
        self.ends.get(role)?;
        // A bent seat tube has several stations. Use the local tangent at
        // each one so the body meets the BB cut without straightening the bend.
        let mut sections = vec![0.];
        for pair in points.windows(2) {
            let [x, y, z] = sum(pair[1], scaled(pair[0], -1.));
            sections.push(sections.last()? + x.hypot(y).hypot(z));
        }
        let rings: Vec<_> = points
            .iter()
            .enumerate()
            .map(|(i, &center)| {
                let before = points[i.saturating_sub(1)];
                let after = points[(i + 1).min(points.len() - 1)];
                let axis = normalized(sum(after, scaled(before, -1.)));
                let u = if axis[0].abs() < 0.9 {
                    [1., 0., 0.]
                } else {
                    [0., 1., 0.]
                };
                let u = scaled(normalized(cross_product(axis, u)), radius);
                let v = cross_product(axis, u);
                (0..32)
                    .map(|i| {
                        let (sin, cos) = (f64::from(i) * std::f64::consts::TAU / 32.).sin_cos();
                        project(sum(center, sum(scaled(u, cos), scaled(v, sin))), true)
                    })
                    .collect()
            })
            .collect();
        self.outline(role, sections.into_iter(), &rings)
    }

    pub(super) fn outline(
        &self,
        role: &str,
        mut sections: impl DoubleEndedIterator<Item = f64>,
        rings: &[Ring],
    ) -> Option<String> {
        let [start, end] = self.ends.get(role)?;
        let length = sections.next_back()?;
        let sections = sections.chain([length]);
        let low = start.as_ref().map_or(0., |cut| cut.depth);
        let high = length - end.as_ref().map_or(0., |cut| cut.depth);
        if low >= high {
            return None;
        }
        // Snap before forming any hull. The strips and the body must use
        // identical anchor vertices even where a ring projects almost edge-on.
        let snap = |(x, y)| (svg_microns(x) / 1e3, svg_microns(y) / 1e3);
        let projection = |pt| snap(project(self.pose.place(pt), true));
        let mut strips = Vec::new();
        let mut add_end = |cut: &End| {
            let span = cut.arc.map_or(1, |(_, _, radius)| {
                (cut.depth / radius / 5_f64.to_radians()).ceil().max(1.) as usize
            });
            let mut last: Ring = cut.profile.iter().map(|&(_, pt)| projection(pt)).collect();
            for step in 1..=span {
                let ring: Ring = cut
                    .profile
                    .iter()
                    .map(|&(at, pt)| {
                        projection(cut.advance(
                            pt,
                            at,
                            at + (cut.depth - at) * step as f64 / span as f64,
                        ))
                    })
                    .collect();
                for i in 0..ring.len() {
                    let j = (i + 1) % ring.len();
                    strips.push(convex_hull(vec![last[i], last[j], ring[i], ring[j]]));
                }
                last = ring;
            }
            last
        };
        let start_ring = start.as_ref().map(&mut add_end);
        let end_ring = end.as_ref().map(add_end);
        let body: Vec<_> = start_ring
            .iter()
            .chain(sections.zip(rings).filter_map(|(s, ring)| {
                ((s > low || start.is_none()) && (s < high || end.is_none())).then_some(ring)
            }))
            .chain(end_ring.iter())
            .collect();
        strips.extend(
            body.windows(2).map(|pair| {
                convex_hull(pair[0].iter().chain(pair[1]).copied().map(snap).collect())
            }),
        );
        // The rim and the outside skin define the outline. In particular,
        // rounding slivers between projected strips cannot become weld lines.
        Some(union_outline(strips.into_iter(), true, &self.masks(role)))
    }
}

impl End {
    fn read(report: &Value, segment: &Value, reverse: bool) -> Option<Self> {
        let source = &report["source"];
        let profile: Vec<_> = if let Some(rim) = report["drawing_outer"].as_array() {
            rim.iter()
                .map(|sample| (n(&sample[0]), p(&sample[1])))
                .collect()
        } else {
            // Bridge studies can have a curved source. Their complete 3D
            // profile already describes the entire rim, including the seam twice.
            if source["study_scope"] != "bridge_start" && source["study_scope"] != "bridge_end" {
                return None;
            }
            report["samples"]
                .as_array()?
                .split_last()?
                .1
                .iter()
                .step_by(6)
                .map(|sample| {
                    let outer = &sample["outer"];
                    Some((outer["axial_mm"].as_f64()?, p(&outer["point_mm"])))
                })
                .collect::<Option<_>>()?
        };
        Some(Self {
            profile,
            depth: report["outer_depth_range_mm"][1].as_f64()?,
            axis: p(&source["inward_axis"]),
            origin: p(&source["origin_mm"]),
            taper: [0, 1].map(|i| report["taper"][i].as_f64().unwrap_or(0.)),
            arc: (source["path_kind"] == "arc").then(|| {
                (
                    p(&segment["center_mm"]),
                    scaled(p(&segment["normal"]), if reverse { -1. } else { 1. }),
                    n(&segment["radius_mm"]),
                )
            }),
        })
    }

    // Follow the same outside generator from the cut to a full section just
    // inside it. Only this end band needs individual surface strips.
    fn advance(&self, point: Point, from: f64, to: f64) -> Point {
        let distance = to - from;
        if let Some((center, axis, radius)) = self.arc {
            let (sin, cos) = (distance / radius).sin_cos();
            let offset = sum(point, scaled(center, -1.));
            let axial: f64 = offset.iter().zip(axis).map(|(a, b)| a * b).sum();
            return sum(
                center,
                sum(
                    scaled(offset, cos),
                    sum(
                        scaled(cross_product(axis, offset), sin),
                        scaled(axis, axial * (1. - cos)),
                    ),
                ),
            );
        }
        let mut tip = sum(point, scaled(self.axis, distance));
        let [radius, slope] = self.taper;
        if slope != 0. {
            let radial = sum(
                point,
                scaled(sum(self.origin, scaled(self.axis, from)), -1.),
            );
            tip = sum(
                tip,
                scaled(radial, slope * distance / (radius + slope * from)),
            );
        }
        tip
    }
}
