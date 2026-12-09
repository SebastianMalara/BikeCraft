//! Rear-suspension position and differential geometry in the frame XZ plane.
mod drive;
mod mechanism;
#[cfg(test)]
mod tests;

pub use drive::{Drive, DriveRoute, Idler, TangentSide, TangentSpan};

use crate::{CoreError, CoreResult};
use mechanism::Mechanism;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::ops::{Add, Mul, Sub};

const LENGTH_EPS: f64 = 1e-8;
const RATE_EPS: f64 = 1e-8;
const MAX_MM: f64 = 1e6;
const DEFAULT_SAMPLES: usize = 101;
const MAX_SAMPLES: usize = 1001;

/// Millimetres in the frame plane, positive X forward and positive Z up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub x: f64,
    pub z: f64,
}

impl Point {
    fn check(self) -> CoreResult<()> {
        if self.x.abs() <= MAX_MM && self.z.abs() <= MAX_MM {
            Ok(())
        } else {
            Err(CoreError::validation(
                "XZ coordinates must be finite and within ±1,000,000 mm",
            ))
        }
    }

    fn norm(self) -> f64 {
        self.x.hypot(self.z)
    }

    fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.z * other.z
    }

    fn cross(self, other: Self) -> f64 {
        self.perpendicular().dot(other)
    }

    fn perpendicular(self) -> Self {
        Self {
            x: -self.z,
            z: self.x,
        }
    }

    fn rotate(self, sin: f64, cos: f64) -> Self {
        self * cos + self.perpendicular() * sin
    }
}

impl Add for Point {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self {
            x: self.x + rhs.x,
            z: self.z + rhs.z,
        }
    }
}

impl Sub for Point {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        Self {
            x: self.x - rhs.x,
            z: self.z - rhs.z,
        }
    }
}

impl Mul<f64> for Point {
    type Output = Self;

    fn mul(self, rhs: f64) -> Self {
        Self {
            x: self.x * rhs,
            z: self.z * rhs,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Body {
    Frame,
    Driver,
    Coupler,
    Rocker,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Attachment {
    pub body: Body,
    pub top_out: Point,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Layout {
    SinglePivot {
        a: Point,
    },
    FourBar {
        a: Point,
        b: Point,
        c: Point,
        d: Point,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Study {
    pub version: u8,
    pub layout: Layout,
    pub axle: Attachment,
    pub shock_eyes: [Attachment; 2],
    /// Signed driver rotation from top-out. Positive turns +X toward +Z.
    pub end_angle_deg: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_limit_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drive: Option<Drive>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<String>,
}

/// Instant centre of the axle carrier relative to the frame.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InstantCentre {
    Finite {
        point: Point,
    },
    /// A unit normal to the translation. Either sign represents the same centre.
    AtInfinity {
        direction: Point,
    },
    Stationary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Diagnostic {
    WheelReversal,
    StationaryWheel,
    ShockReversal,
    StationaryShock,
    CoincidentShockEyes,
    Overstroke,
    OverlappingPitchCircles,
    ObstructedDriveSpan,
    UnsupportedIdlerWrap,
    MissingDriveReference,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Pose {
    pub fraction: f64,
    pub driver_angle_deg: f64,
    /// A for a single pivot, A–B–C–D for a four-bar.
    pub pivots: Vec<Point>,
    pub axle: Point,
    pub axle_shift_mm: Point,
    pub instant_centre: InstantCentre,
    pub shock_eyes: [Point; 2],
    pub shock_length_mm: f64,
    pub compression_mm: f64,
    pub leverage_ratio: Option<f64>,
    pub bb_to_axle_mm: f64,
    pub drive: Option<DriveRoute>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Sweep {
    pub poses: Vec<Pose>,
    /// True if every sampled wheel rate is positive (use travel as the slider axis).
    pub sampled_wheel_travel_increasing: bool,
    pub progression_percent: Option<f64>,
}

impl Study {
    pub(crate) fn read(value: &Value) -> CoreResult<Self> {
        serde_json::from_value(value.clone()).map_err(|error| {
            CoreError::new("validation_error", "/payload/study", error.to_string())
        })
    }

    pub fn validate(&self) -> CoreResult<()> {
        self.mechanism().map(|_| ())
    }

    fn mechanism(&self) -> CoreResult<Mechanism> {
        if self.version != 1 {
            return Err(CoreError::validation(
                "Unsupported suspension kinematics version; expected 1",
            ));
        }
        let angle = self.end_angle_deg;
        if !(1e-6..=360.0).contains(&angle.abs()) {
            return Err(CoreError::validation(
                "Driver sweep magnitude must be between 0.000001 and 360 degrees",
            ));
        }
        if self
            .stroke_limit_mm
            .is_some_and(|s| !(LENGTH_EPS..=MAX_MM).contains(&s))
        {
            return Err(CoreError::validation(
                "Shock stroke limit must be positive and within 1,000,000 mm",
            ));
        }

        let mechanism = Mechanism::new(self.layout, angle.to_radians())?;
        if self.axle.body == Body::Frame {
            return Err(CoreError::validation(
                "The axle must be attached to a moving body",
            ));
        }
        for attachment in [self.axle, self.shock_eyes[0], self.shock_eyes[1]] {
            mechanism.check_attachment(attachment)?;
        }
        if self.top_shock_length() <= LENGTH_EPS {
            return Err(CoreError::validation("Top-out shock eyes must be distinct"));
        }
        if let Some(drive) = self.drive {
            drive.validate(&mechanism)?;
        }
        Ok(mechanism)
    }

    fn top_shock_length(&self) -> f64 {
        (self.shock_eyes[1].top_out - self.shock_eyes[0].top_out).norm()
    }

    /// Resolve a single position, with 0 at top-out and 1 at the sweep end.
    pub fn pose(&self, fraction: f64) -> CoreResult<Pose> {
        if !(0.0..=1.0).contains(&fraction) {
            return Err(CoreError::validation("Sweep fraction must be in [0, 1]"));
        }
        let mechanism = self.mechanism()?;
        let reference_drive = self.reference_drive(&mechanism)?;
        self.sample(&mechanism, fraction, reference_drive)
    }

    /// Sample uniformly in driver rotation, including the two endpoints.
    pub fn solve(&self, sample_count: usize) -> CoreResult<Sweep> {
        if !(2..=MAX_SAMPLES).contains(&sample_count) {
            return Err(CoreError::validation(
                "Sample count must be between 2 and 1001",
            ));
        }
        let mechanism = self.mechanism()?;
        let reference_drive = self.reference_drive(&mechanism)?;
        let poses = (0..sample_count)
            .map(|index| {
                self.sample(
                    &mechanism,
                    index as f64 / (sample_count - 1) as f64,
                    reference_drive,
                )
            })
            .collect::<CoreResult<Vec<_>>>()?;
        let sampled_wheel_travel_increasing = poses.iter().all(|pose| {
            !pose.diagnostics.contains(&Diagnostic::WheelReversal)
                && !pose.diagnostics.contains(&Diagnostic::StationaryWheel)
        }) && poses
            .windows(2)
            .all(|pair| pair[0].axle_shift_mm.z < pair[1].axle_shift_mm.z);
        let progression_percent = poses[0]
            .leverage_ratio
            .zip(poses[sample_count - 1].leverage_ratio)
            .filter(|&(start, end)| start > 0.0 && end > 0.0)
            .map(|(start, end)| 100.0 * (1.0 - end / start));
        Ok(Sweep {
            poses,
            sampled_wheel_travel_increasing,
            progression_percent,
        })
    }

    fn reference_drive(&self, mechanism: &Mechanism) -> CoreResult<Option<f64>> {
        let Some(drive) = &self.drive else {
            return Ok(None);
        };
        let geometry = mechanism.at(0.0)?;
        Ok(drive
            .route(&geometry, self.axle.top_out)
            .ok()
            .map(|route| route.length_mm))
    }

    fn sample(
        &self,
        mechanism: &Mechanism,
        fraction: f64,
        reference_drive: Option<f64>,
    ) -> CoreResult<Pose> {
        let driver_angle_deg = fraction * self.end_angle_deg;
        let geometry = mechanism.at(driver_angle_deg.to_radians())?;
        let (axle, axle_rate) = geometry.attachment(self.axle);
        let [(first, first_rate), (second, second_rate)] =
            self.shock_eyes.map(|eye| geometry.attachment(eye));
        let shock = second - first;
        let shock_length_mm = shock.norm();
        let compression_mm = self.top_shock_length() - shock_length_mm;
        let direction = self.end_angle_deg.signum();
        let mut diagnostics = Vec::new();
        if axle_rate.z.abs() <= RATE_EPS {
            diagnostics.push(Diagnostic::StationaryWheel);
        } else if axle_rate.z * direction < 0.0 {
            diagnostics.push(Diagnostic::WheelReversal);
        }
        let leverage_ratio = if shock_length_mm <= LENGTH_EPS {
            diagnostics.push(Diagnostic::CoincidentShockEyes);
            None
        } else {
            let compression_rate = -shock.dot(second_rate - first_rate) / shock_length_mm;
            if compression_rate.abs() <= RATE_EPS {
                diagnostics.push(Diagnostic::StationaryShock);
                None
            } else {
                if compression_rate * direction < 0.0 {
                    diagnostics.push(Diagnostic::ShockReversal);
                }
                Some(axle_rate.z / compression_rate)
            }
        };
        if self
            .stroke_limit_mm
            .is_some_and(|limit| compression_mm > limit + LENGTH_EPS)
        {
            diagnostics.push(Diagnostic::Overstroke);
        }

        let drive = self
            .drive
            .as_ref()
            .and_then(|drive| match drive.route(&geometry, axle) {
                Ok(mut route) => {
                    route.growth_mm = reference_drive.map(|reference| route.length_mm - reference);
                    if reference_drive.is_none() {
                        diagnostics.push(Diagnostic::MissingDriveReference);
                    }
                    Some(route)
                }
                Err(diagnostic) => {
                    diagnostics.push(diagnostic);
                    None
                }
            });

        Ok(Pose {
            fraction,
            driver_angle_deg,
            pivots: geometry.pivots(),
            axle,
            axle_shift_mm: axle - self.axle.top_out,
            instant_centre: geometry.instant_centre(self.axle.body),
            shock_eyes: [first, second],
            shock_length_mm,
            compression_mm,
            leverage_ratio,
            bb_to_axle_mm: axle.norm(),
            drive,
            diagnostics,
        })
    }
}

pub(crate) fn solve_request(payload: &Value) -> CoreResult<Value> {
    let study = Study::read(crate::member(payload, "study")?)?;
    let count = payload
        .get("sample_count")
        .map(|count| {
            serde_json::from_value(count.clone())
                .map_err(|_| CoreError::validation("Sample count must be an integer"))
        })
        .transpose()?
        .unwrap_or(DEFAULT_SAMPLES);
    Ok(json!(study.solve(count)?))
}

pub(crate) fn pose_request(payload: &Value) -> CoreResult<Value> {
    let study = Study::read(crate::member(payload, "study")?)?;
    let fraction = crate::member(payload, "fraction")?
        .as_f64()
        .ok_or_else(|| CoreError::validation("Sweep fraction must be numeric"))?;
    Ok(json!(study.pose(fraction)?))
}
