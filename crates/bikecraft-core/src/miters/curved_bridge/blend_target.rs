//! Continuous cut on a tangent line and circular arc sharing an end plane.
use super::{arc_target::ArcTarget, bisect_exit, decode_point, BridgeStock};
use crate::{
    geometry::{add, cross, dot, norm, scale, sub, unit},
    CoreError, CoreResult,
};
use serde_json::{json, Value};
use std::f64::consts::TAU;

type Point = [f64; 3];

pub(in crate::miters) struct BlendTarget {
    parts: [Part; 2],
    seam: Point,
    tangent: Point,
    radius: f64,
}

struct Part {
    start: Point,
    end: Point,
    tangents: [Point; 2],
    arc: Option<ArcTarget>,
    index: usize,
}

impl Part {
    fn new(segment: &Value, index: usize, tube_radius: f64) -> CoreResult<Self> {
        let [start, end] = ["start_mm", "end_mm"].map(|key| decode_point(&segment[key]));
        let (tangents, arc) = if segment["kind"] == "arc" {
            let center = decode_point(&segment["center_mm"]);
            let normal = decode_point(&segment["normal"]);
            let tangents = [start, end].map(|p| unit(cross(normal, sub(p, center))));
            let arc = ArcTarget {
                start,
                end,
                center,
                normal,
                tube_radius,
                segment_index: index,
                bend_radius: segment["radius_mm"].as_f64().unwrap(),
                angle: segment["angle_rad"].as_f64().unwrap(),
            };
            let [first, last] = tangents;
            ([first?, last?], Some(arc))
        } else {
            ([unit(sub(end, start))?; 2], None)
        };
        Ok(Self {
            start,
            end,
            tangents,
            arc,
            index,
        })
    }

    fn caps(&self, point: Point) -> [f64; 2] {
        [
            dot(sub(point, self.start), self.tangents[0]),
            -dot(sub(point, self.end), self.tangents[1]),
        ]
    }

    fn offset(&self, point: Point, error: f64) -> (Point, f64) {
        if let Some(arc) = &self.arc {
            let distance = arc.distance(point);
            let min_radial = distance.radial - error;
            let projection = if min_radial > 0. {
                arc.bend_radius / min_radial
            } else {
                f64::INFINITY
            };
            (distance.offset, error * (1. + projection))
        } else {
            let rel = sub(point, self.start);
            let axis = self.tangents[0];
            (sub(rel, scale(axis, dot(rel, axis))), error)
        }
    }

    fn finite_distance(&self, point: Point) -> f64 {
        let caps = self.caps(point);
        if caps[0].min(caps[1]) >= 0. {
            norm(self.offset(point, 0.).0)
        } else {
            norm(sub(point, self.start)).min(norm(sub(point, self.end)))
        }
    }

    fn report(&self, radius: f64, host: &str) -> Value {
        let mut result = json!({
            "start_mm":self.start,"end_mm":self.end,"outside_diameters_mm":[2.*radius,2.*radius],
            "diameter_basis":"project","mating_stay_role":host,"mating_segment_index":self.index
        });
        if let Some(arc) = &self.arc {
            result["path_kind"] = json!("arc");
            result["center_mm"] = json!(arc.center);
            result["normal"] = json!(arc.normal);
            result["radius_mm"] = json!(arc.bend_radius);
            result["angle_rad"] = json!(arc.angle);
        }
        result
    }
}

impl BlendTarget {
    pub(in crate::miters) fn near(
        frame: &Value,
        host: &str,
        origin: Point,
        stock_radius: f64,
    ) -> Option<Self> {
        let stay = &frame["rear_triangle"]["stays"][host];
        let segments = stay["segments"].as_array()?;
        let radius = stay["diameter_mm"].as_f64()? / 2.;
        let (index, parts) = segments
            .windows(2)
            .enumerate()
            .filter(|(_, pair)| (pair[0]["kind"] == "arc") != (pair[1]["kind"] == "arc"))
            .filter_map(|(index, pair)| {
                let distance = norm(sub(origin, decode_point(&pair[0]["end_mm"])));
                (distance <= 1.5 * (radius + stock_radius)).then_some((index, pair, distance))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(index, pair, _)| (index, pair))?;
        let first = Part::new(&parts[0], index, radius).ok()?;
        let last = Part::new(&parts[1], index + 1, radius).ok()?;
        if norm(sub(first.end, last.start)) > 1e-6
            || norm(sub(first.tangents[1], last.tangents[0])) > 1e-6
        {
            return None;
        }
        Some(Self {
            seam: first.end,
            tangent: first.tangents[1],
            parts: [first, last],
            radius,
        })
    }

    pub(super) fn report(&self, host: &str) -> Value {
        json!({
            "path_kind":"blend","mating_stay_role":host,
            "mating_segment_indices":self.parts.each_ref().map(|part| part.index),
            "segments":self.parts.each_ref().map(|part| part.report(self.radius, host)),
            "outside_diameters_mm":[2.*self.radius,2.*self.radius]
        })
    }

    fn distance(&self, point: Point) -> f64 {
        self.parts[0]
            .finite_distance(point)
            .min(self.parts[1].finite_distance(point))
    }

    pub(super) fn cut_station(&self, stock: &BridgeStock, limit: f64, u: f64, v: f64) -> f64 {
        bisect_exit(limit, |s| {
            self.distance(add(stock.origin, stock.offset(s, u, v))) > self.radius
        })
    }

    pub(super) fn contact_limit(&self, stock: &BridgeStock) -> CoreResult<f64> {
        let max_radius = stock.semiaxes[0].max(stock.semiaxes[1]);
        let end = add(stock.origin, stock.offset(stock.length, 0., 0.));
        let attachment_error = self.distance(stock.origin);
        if attachment_error > 1e-6
            || attachment_error + max_radius >= self.radius - 1e-6
            || self.distance(end) <= self.radius + max_radius + 1e-6
        {
            return Err(unproven());
        }
        let mut verifier = Verifier {
            target: self,
            stock,
            max_radius,
            remaining: 30_000,
            limit: 0.,
        };
        for i in 0..8 {
            let step = TAU / 8.;
            verifier.check([
                [0., stock.length],
                [i as f64 * step, (i + 1) as f64 * step],
                [0., stock.wall],
            ])?;
        }

        // Require a visible lateral cut on each side of the seam before
        // creating a two-segment cutter. Single-surface cuts use the old path.
        let limit = verifier.limit;
        let [lo, hi] = (0..96)
            .map(|i| {
                let (u, v) = stock.section_point(TAU * i as f64 / 96., stock.wall / 2.);
                let s = self.cut_station(stock, limit, u, v);
                dot(
                    sub(add(stock.origin, stock.offset(s, u, v)), self.seam),
                    self.tangent,
                )
            })
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], d| {
                [lo.min(d), hi.max(d)]
            });
        if lo >= -0.05 || hi <= 0.05 {
            return Err(unproven());
        }
        Ok(limit)
    }
}

struct Verifier<'a> {
    target: &'a BlendTarget,
    stock: &'a BridgeStock,
    max_radius: f64,
    remaining: usize,
    limit: f64,
}

impl Verifier<'_> {
    fn check(&mut self, ranges: [[f64; 2]; 3]) -> CoreResult<()> {
        if self.remaining == 0 {
            return Err(unproven());
        }
        self.remaining -= 1;
        let mids = ranges.map(|[a, b]| (a + b) / 2.);
        let [s, theta, inset] = mids;
        let [hs, ht, hi] = ranges.map(|[a, b]| (b - a) / 2.);
        let speed = 1. + self.max_radius / self.stock.radius;
        let errors = [speed * hs, self.max_radius * ht, hi];
        let e = errors.iter().sum::<f64>() + 1e-7;
        let (u, v) = self.stock.section_point(theta, inset);
        let point = add(self.stock.origin, self.stock.offset(s, u, v));
        let r = self.target.radius;

        // The joined sweep is the radius offset of the centerline wherever
        // its exterior end caps are clear. The seam disks coincide because
        // the two centerline tangents coincide at their shared endpoint.
        if self.target.distance(point) - e > r {
            return Ok(());
        }
        let caps_clear = [
            norm(sub(point, self.target.parts[0].start)),
            norm(sub(point, self.target.parts[1].end)),
        ]
        .into_iter()
        .all(|d| d - e > r);
        if caps_clear {
            if self.target.distance(point) + e < r {
                return Ok(());
            }
            let velocity = self.stock.velocity(s, u);
            let derivative_error = e / self.stock.radius;
            // At any boundary of the union, at least one contributing
            // lateral surface has radius r with its foot inside its segment.
            // Prove that every such surface is exited in increasing station.
            if self.target.parts.iter().all(|part| {
                let [first, last] = part.caps(point);
                if first.min(last) < -e {
                    return true;
                }
                let (offset, offset_error) = part.offset(point, e);
                let distance = norm(offset);
                (distance - r).abs() > e
                    || dot(offset, velocity)
                        > offset_error * speed + distance * derivative_error + 1e-7
            }) {
                self.limit = self.limit.max(ranges[0][1]);
                return Ok(());
            }
        }
        let split = (0..3)
            .max_by(|&a, &b| errors[a].total_cmp(&errors[b]))
            .unwrap();
        if errors[split] < 1e-4 {
            return Err(unproven());
        }
        let mut left = ranges;
        let mut right = ranges;
        left[split][1] = mids[split];
        right[split][0] = mids[split];
        self.check(left)?;
        self.check(right)
    }
}

fn unproven() -> CoreError {
    CoreError::geometry("Bridge miter cannot prove one continuous cut across this stay blend")
}
