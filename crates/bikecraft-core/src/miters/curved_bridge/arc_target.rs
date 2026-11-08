use super::{bisect_exit, BridgeStock};
use crate::{
    geometry::{add, cross, dot, norm, scale, sub},
    CoreError, CoreResult,
};
use std::f64::consts::TAU;

type Point = [f64; 3];

pub(in crate::miters) struct ArcTarget {
    pub center: Point,
    pub normal: Point,
    pub start: Point,
    pub end: Point,
    pub bend_radius: f64,
    pub tube_radius: f64,
    pub angle: f64,
    pub segment_index: usize,
}

pub(super) struct Distance {
    pub(super) offset: Point,
    pub(super) radial: f64,
}

impl ArcTarget {
    pub(super) fn distance(&self, point: Point) -> Distance {
        let relative = sub(point, self.center);
        let normal = scale(self.normal, dot(relative, self.normal));
        let in_plane = sub(relative, normal);
        let radial = norm(in_plane);
        // At the circle axis any centerline point is equally near.
        let offset = if radial > 0. {
            add(
                normal,
                scale(in_plane, (radial - self.bend_radius) / radial),
            )
        } else {
            sub(point, self.start)
        };
        Distance { offset, radial }
    }

    pub(super) fn cut_station(&self, stock: &BridgeStock, limit: f64, u: f64, v: f64) -> f64 {
        bisect_exit(limit, |s| {
            let point = add(stock.origin, stock.offset(s, u, v));
            let delta = self.distance(point).offset;
            dot(delta, delta) > self.tube_radius.powi(2)
        })
    }

    pub(super) fn contact_limit(&self, stock: &BridgeStock) -> CoreResult<f64> {
        let max_radius = stock.semiaxes[0].max(stock.semiaxes[1]);
        let end = add(stock.origin, stock.offset(stock.length, 0., 0.));
        if norm(self.distance(stock.origin).offset) + max_radius >= self.tube_radius - 1e-6
            || norm(self.distance(end).offset) <= self.tube_radius + max_radius + 1e-6
        {
            return Err(unproven());
        }
        let boundaries = [self.start, self.end].map(|point| {
            scale(
                cross(self.normal, sub(point, self.center)),
                1. / self.bend_radius,
            )
        });
        let mut verifier = Verifier {
            target: self,
            stock,
            max_radius,
            boundaries,
            remaining: 30_000,
            last_possible_exit: 0.,
        };
        for i in 0..8 {
            let step = TAU / 8.;
            verifier.check([
                [0., stock.length],
                [i as f64 * step, (i + 1) as f64 * step],
                [0., stock.wall],
            ])?;
        }
        Ok(verifier.last_possible_exit)
    }
}

struct Verifier<'a> {
    target: &'a ArcTarget,
    stock: &'a BridgeStock,
    max_radius: f64,
    boundaries: [Point; 2],
    remaining: usize,
    last_possible_exit: f64,
}

impl Verifier<'_> {
    fn check(&mut self, ranges: [[f64; 2]; 3]) -> CoreResult<()> {
        if self.remaining == 0 {
            return Err(unproven());
        }
        self.remaining -= 1;
        let [s, theta, inset] = ranges.map(|[a, b]| (a + b) / 2.);
        let [h_s, h_theta, h_inset] = ranges.map(|[a, b]| (b - a) / 2.);
        let max_speed = 1. + self.max_radius / self.stock.radius;
        let errors = [max_speed * h_s, self.max_radius * h_theta, h_inset];
        let position_error = errors.iter().sum::<f64>() + 1e-7;
        let (u, v) = self.stock.section_point(theta, inset);
        let point = add(self.stock.origin, self.stock.offset(s, u, v));
        let distance = self.target.distance(point);
        let radius = self.target.tube_radius;
        let magnitude = norm(distance.offset);
        // Distance to a circle is 1-Lipschitz in space.
        if magnitude - position_error > radius {
            return Ok(());
        }

        // Check that the complete box lies between the two finite end planes.
        let [t_start, t_end] = self.boundaries;
        let before = dot(sub(point, self.target.start), t_start);
        let after = -dot(sub(point, self.target.end), t_end);
        if before.min(after) > position_error {
            if magnitude + position_error < radius {
                return Ok(());
            }
            // The nearest centerline point is the radial projection onto the
            // circle. Bound its variation by R / min(rho) on this box.
            let min_radial = distance.radial - position_error;
            if min_radial > 0. {
                let offset_error = position_error * (1. + self.target.bend_radius / min_radial);
                let velocity_error = (errors.iter().sum::<f64>()) / self.stock.radius;
                let velocity = self.stock.velocity(s, u);
                if dot(distance.offset, velocity)
                    > offset_error * max_speed + magnitude * velocity_error + 1e-7
                {
                    self.last_possible_exit = self.last_possible_exit.max(ranges[0][1]);
                    return Ok(());
                }
            }
        }
        let split = (0..3)
            .max_by(|&a, &b| errors[a].total_cmp(&errors[b]))
            .unwrap();
        if errors[split] < 1e-4 {
            return Err(if before.min(after) <= position_error {
                CoreError::geometry("Bridge miter may reach a curved mating stay segment end")
            } else {
                unproven()
            });
        }
        let mid = [s, theta, inset][split];
        let mut first = ranges;
        let mut second = ranges;
        first[split][1] = mid;
        second[split][0] = mid;
        self.check(first)?;
        self.check(second)
    }
}

fn unproven() -> CoreError {
    CoreError::geometry("Bridge miter cannot prove one continuous cut on this stay bend")
}
