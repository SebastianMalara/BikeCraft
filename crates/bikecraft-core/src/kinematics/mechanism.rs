use super::{Attachment, Body, InstantCentre, Layout, Point, LENGTH_EPS};
use crate::{CoreError, CoreResult};
use std::f64::consts::PI;

const ANGLE_EPS: f64 = 1e-12;

pub(super) struct Mechanism {
    a: Point,
    loop_geometry: Option<FourBar>,
}

struct FourBar {
    b: Point,
    c: Point,
    d: Point,
    coupler_length: f64,
    rocker_length: f64,
    branch: f64,
}

#[derive(Clone, Copy)]
struct Motion {
    top_out_origin: Point,
    origin: Point,
    origin_rate: Point,
    sin: f64,
    cos: f64,
    angular_rate: f64,
}

impl Motion {
    fn pin(origin: Point, sin: f64, cos: f64) -> Self {
        Self {
            top_out_origin: origin,
            origin,
            origin_rate: Point::default(),
            sin,
            cos,
            angular_rate: 1.0,
        }
    }

    fn from_link(
        top_out_origin: Point,
        origin: Point,
        origin_rate: Point,
        initial: Point,
        current: Point,
        angular_rate: f64,
    ) -> Self {
        let scale = initial.norm() * current.norm();
        Self {
            top_out_origin,
            origin,
            origin_rate,
            sin: initial.cross(current) / scale,
            cos: initial.dot(current) / scale,
            angular_rate,
        }
    }

    fn at(self, point: Point) -> (Point, Point) {
        let offset = (point - self.top_out_origin).rotate(self.sin, self.cos);
        (
            self.origin + offset,
            self.origin_rate + offset.perpendicular() * self.angular_rate,
        )
    }
}

pub(super) struct Geometry {
    driver: Motion,
    closed: Option<ClosedLoop>,
}

struct ClosedLoop {
    coupler: Motion,
    rocker: Motion,
    c: Point,
}

impl Mechanism {
    pub(super) fn new(layout: Layout, end_angle: f64) -> CoreResult<Self> {
        match layout {
            Layout::SinglePivot { a } => {
                a.check()?;
                Ok(Self {
                    a,
                    loop_geometry: None,
                })
            }
            Layout::FourBar { a, b, c, d } => {
                for point in [a, b, c, d] {
                    point.check()?;
                }
                let coupler_length = (c - b).norm();
                let rocker_length = (c - d).norm();
                let start_driver = b - a;
                let ground = d - a;
                if [
                    start_driver.norm(),
                    ground.norm(),
                    rocker_length,
                    coupler_length,
                ]
                .into_iter()
                .any(|length| length <= LENGTH_EPS)
                {
                    return Err(CoreError::validation(
                        "Four-bar links must have nonzero length",
                    ));
                }
                let loop_geometry = FourBar {
                    b,
                    c,
                    d,
                    coupler_length,
                    rocker_length,
                    branch: (d - b).cross(c - b).signum(),
                };
                // |B-D| is extremal when AB and AD are parallel or antiparallel.
                // Between those angles the closure distance is monotone.
                let first_extremum = start_driver.cross(ground).atan2(start_driver.dot(ground));
                let (low, high) = (end_angle.min(0.0), end_angle.max(0.0));
                let interior = (-2..=2)
                    .map(|k| first_extremum + f64::from(k) * PI)
                    .filter(|&angle| angle > low && angle < high);
                for angle in [0.0, end_angle].into_iter().chain(interior) {
                    let (sin, cos) = angle.sin_cos();
                    loop_geometry.close(a + start_driver.rotate(sin, cos))?;
                }
                Ok(Self {
                    a,
                    loop_geometry: Some(loop_geometry),
                })
            }
        }
    }

    pub(super) fn check_attachment(&self, attachment: Attachment) -> CoreResult<()> {
        attachment.top_out.check()?;
        if self.loop_geometry.is_none() && matches!(attachment.body, Body::Coupler | Body::Rocker) {
            return Err(CoreError::validation(
                "Single pivot has only a frame and a driver",
            ));
        }
        Ok(())
    }

    pub(super) fn at(&self, angle: f64) -> CoreResult<Geometry> {
        let (sin, cos) = angle.sin_cos();
        let driver = Motion::pin(self.a, sin, cos);
        let closed = self
            .loop_geometry
            .as_ref()
            .map(|four_bar| {
                let (b, b_rate) = driver.at(four_bar.b);
                let c = if angle == 0.0 {
                    four_bar.c
                } else {
                    four_bar.close(b)?
                };
                let coupler_vector = c - b;
                let rocker_vector = c - four_bar.d;
                // From |C-B|² = const and C' = ω_r J(C-D).
                let rocker_rate =
                    coupler_vector.dot(b_rate) / coupler_vector.dot(rocker_vector.perpendicular());
                let c_rate = rocker_vector.perpendicular() * rocker_rate;
                let coupler_rate =
                    coupler_vector.cross(c_rate - b_rate) / coupler_vector.dot(coupler_vector);
                let coupler = Motion::from_link(
                    four_bar.b,
                    b,
                    b_rate,
                    four_bar.c - four_bar.b,
                    coupler_vector,
                    coupler_rate,
                );
                let rocker = Motion::from_link(
                    four_bar.d,
                    four_bar.d,
                    Point::default(),
                    four_bar.c - four_bar.d,
                    rocker_vector,
                    rocker_rate,
                );
                Ok::<_, CoreError>(ClosedLoop { coupler, rocker, c })
            })
            .transpose()?;
        Ok(Geometry { driver, closed })
    }
}

impl FourBar {
    fn close(&self, b: Point) -> CoreResult<Point> {
        let span = self.d - b;
        let distance = span.norm();
        let sum = self.coupler_length + self.rocker_length;
        let difference = (self.coupler_length - self.rocker_length).abs();
        if distance >= sum - LENGTH_EPS || distance <= difference + LENGTH_EPS {
            return Err(CoreError::validation(
                "Four-bar sweep encounters a toggle or an unreachable position",
            ));
        }
        let axis = span * (1.0 / distance);
        let along = (self.coupler_length.powi(2) - self.rocker_length.powi(2) + distance.powi(2))
            / (2.0 * distance);
        // Triangle altitude from Heron's formula, factored to avoid a subtractive square root.
        let height = ((sum - distance)
            * (sum + distance)
            * (distance - difference)
            * (distance + difference))
            .sqrt()
            / (2.0 * distance);
        Ok(b + axis * along + axis.perpendicular() * (height * self.branch))
    }
}

impl Geometry {
    pub(super) fn attachment(&self, attachment: Attachment) -> (Point, Point) {
        match attachment.body {
            Body::Frame => (attachment.top_out, Point::default()),
            Body::Driver => self.driver.at(attachment.top_out),
            Body::Coupler => self
                .closed
                .as_ref()
                .expect("validated attachment")
                .coupler
                .at(attachment.top_out),
            Body::Rocker => self
                .closed
                .as_ref()
                .expect("validated attachment")
                .rocker
                .at(attachment.top_out),
        }
    }

    pub(super) fn pivots(&self) -> Vec<Point> {
        let a = self.driver.origin;
        match &self.closed {
            Some(loop_pose) => vec![
                a,
                loop_pose.coupler.origin,
                loop_pose.c,
                loop_pose.rocker.origin,
            ],
            None => vec![a],
        }
    }

    pub(super) fn instant_centre(&self, body: Body) -> InstantCentre {
        if body == Body::Driver {
            return InstantCentre::Finite {
                point: self.driver.origin,
            };
        }
        let closed = self.closed.as_ref().expect("validated axle body");
        let d = closed.rocker.origin;
        if body == Body::Rocker {
            return if closed.rocker.angular_rate.abs() <= ANGLE_EPS {
                InstantCentre::Stationary
            } else {
                InstantCentre::Finite { point: d }
            };
        }
        // Kennedy's two collinear triples give lines AB and DC.
        let a = self.driver.origin;
        let driver = closed.coupler.origin - a;
        let rocker = closed.c - d;
        let determinant = driver.cross(rocker);
        if determinant.abs() <= ANGLE_EPS * driver.norm() * rocker.norm() {
            InstantCentre::AtInfinity {
                direction: driver * (1.0 / driver.norm()),
            }
        } else {
            InstantCentre::Finite {
                point: a + driver * ((d - a).cross(rocker) / determinant),
            }
        }
    }
}
