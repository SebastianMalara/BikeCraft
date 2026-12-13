//! A finite mating envelope (round, optionally tapered) and where a line runs
//! inside it. The miter study (`bikecraft-core` `miters.rs`, the 2D wraps), the
//! STEP end cuts and the preview's coped tube ends (#265) all use this math.
use std::ops::Range;

use crate::mesh::{dot, scale, sub};
use crate::Vector;

const EPS: f64 = 1e-8;

pub struct Target {
    pub origin: Vector,
    pub axis: Vector,
    pub length: f64,
    pub radius: f64,
    pub taper: f64,
}

impl Target {
    /// The envelope from `start` to `end` with outside diameters at each end.
    pub fn new(start: Vector, end: Vector, diameters: [f64; 2]) -> Result<Self, &'static str> {
        let delta = sub(end, start);
        let length = dot(delta, delta).sqrt();
        if !length.is_finite() || length < 1e-12 {
            return Err("Degenerate path");
        }
        Ok(Self {
            origin: start,
            axis: scale(delta, 1. / length),
            length,
            radius: diameters[0] / 2.,
            taper: (diameters[1] - diameters[0]) / (2. * length),
        })
    }

    /// Append the parameter spans of `point + t * direction`, `t` in `range`,
    /// that lie inside the envelope. A side tangency has a zero-length span.
    pub fn intersection(
        &self,
        point: Vector,
        direction: Vector,
        range: Range<f64>,
        hits: &mut Vec<Range<f64>>,
    ) {
        let relative = sub(point, self.origin);
        let station = dot(relative, self.axis);
        let speed = dot(direction, self.axis);
        let mut span = range;
        if speed.abs() < EPS {
            if station < -EPS || station > self.length + EPS {
                return;
            }
        } else {
            let first = -station / speed;
            let last = (self.length - station) / speed;
            span.start = span.start.max(first.min(last));
            span.end = span.end.min(first.max(last));
        }
        if span.end - span.start <= EPS {
            return;
        }

        let p = sub(relative, scale(self.axis, station));
        let v = sub(direction, scale(self.axis, speed));
        let r = self.radius + self.taper * station;
        let dr = self.taper * speed;
        let a = dot(v, v) - dr * dr;
        let b = dot(p, v) - r * dr;
        let c = dot(p, p) - r * r;
        let mut bounds = vec![span.start, span.end];
        let mut insert = |root: f64| {
            if span.contains(&root) {
                bounds.push(root);
            }
        };
        if a.abs() < 1e-12 {
            if b.abs() >= 1e-12 {
                insert(-c / (2. * b));
            }
        } else {
            let discriminant = b * b - a * c;
            // Equal round tubes touch at the sides of the saddle. The
            // double root cuts no volume, but it is a point on the wrap.
            // Bound cancellation in b² - ac, including the subtraction in c.
            let roundoff = 32. * f64::EPSILON * (b * b + a * (dot(p, p) + r * r));
            if a > 0. && discriminant.abs() <= roundoff {
                let t = -b / a;
                if t >= span.start - EPS && t <= span.end + EPS {
                    let t = t.clamp(span.start, span.end);
                    hits.push(t..t);
                }
                return;
            }
            if discriminant > 0. {
                let q = -b - discriminant.sqrt().copysign(b);
                insert(q / a);
                insert(c / q);
            }
        }
        bounds.sort_by(f64::total_cmp);
        let first_hit = hits.len();
        for pair in bounds.windows(2) {
            let [start, end] = [pair[0], pair[1]];
            let mid = (start + end) / 2.;
            if end - start > EPS && (a * mid + 2. * b) * mid + c <= 0. {
                if let Some(last) = hits
                    .get_mut(first_hit..)
                    .and_then(|current| current.last_mut())
                    .filter(|last| start <= last.end + EPS)
                {
                    last.end = end;
                } else {
                    hits.push(start..end);
                }
            }
        }
    }

    pub fn on_end(&self, point: Vector) -> bool {
        let station = dot(sub(point, self.origin), self.axis);
        station.abs() <= EPS || (station - self.length).abs() <= EPS
    }
}

/// Sort the spans and join the ones that touch or overlap.
pub fn merge_intervals(hits: &mut Vec<Range<f64>>) {
    hits.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut count = 0;
    for i in 0..hits.len() {
        if count > 0 && hits[i].start <= hits[count - 1].end + EPS {
            hits[count - 1].end = hits[count - 1].end.max(hits[i].end);
        } else {
            hits[count] = hits[i].clone();
            count += 1;
        }
    }
    hits.truncate(count);
}
