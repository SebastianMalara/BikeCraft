use super::{Attachment, Diagnostic, Mechanism, Point, LENGTH_EPS, MAX_MM};
use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

/// Side of a pitch circle contact radius relative to the ring-to-cog tangent.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TangentSide {
    Left,
    Right,
}

impl TangentSide {
    fn sign(self) -> f64 {
        match self {
            Self::Left => 1.0,
            Self::Right => -1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Idler {
    pub centre: Attachment,
    pub radius_mm: f64,
    pub side: TangentSide,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Drive {
    pub ring_radius_mm: f64,
    pub cog_radius_mm: f64,
    pub ring_side: TangentSide,
    pub cog_side: TangentSide,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idler: Option<Idler>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct TangentSpan {
    pub start: Point,
    pub end: Point,
    pub length_mm: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DriveRoute {
    pub spans: Vec<TangentSpan>,
    pub idler_centre: Option<Point>,
    /// Positive angles turn +X toward +Z from the incoming contact.
    pub idler_wrap_deg: Option<f64>,
    pub length_mm: f64,
    pub growth_mm: Option<f64>,
}

#[derive(Clone, Copy)]
struct Circle {
    centre: Point,
    radius: f64,
    side: TangentSide,
}

impl Circle {
    fn tangent_to(self, other: Self) -> TangentSpan {
        let span = other.centre - self.centre;
        let distance = span.norm();
        let offset = self.side.sign() * self.radius - other.side.sign() * other.radius;
        let axis = span * (1.0 / distance);
        let sin = offset / distance;
        let cos = (1.0 - sin * sin).sqrt();
        let normal = axis.perpendicular() * cos + axis * sin;
        TangentSpan {
            start: self.centre + normal * (self.radius * self.side.sign()),
            end: other.centre + normal * (other.radius * other.side.sign()),
            length_mm: distance * cos,
        }
    }

    fn overlaps(self, other: Self) -> bool {
        (self.centre - other.centre).norm() <= self.radius + other.radius + LENGTH_EPS
    }

    fn obstructs(self, span: TangentSpan) -> bool {
        let tangent = (span.end - span.start) * (1.0 / span.length_mm);
        let along = (self.centre - span.start)
            .dot(tangent)
            .clamp(0.0, span.length_mm);
        (self.centre - span.start - tangent * along).norm() <= self.radius + LENGTH_EPS
    }
}

impl Drive {
    pub(super) fn validate(&self, mechanism: &Mechanism) -> CoreResult<()> {
        let radii = [self.ring_radius_mm, self.cog_radius_mm];
        if radii
            .into_iter()
            .chain(self.idler.map(|idler| idler.radius_mm))
            .any(|radius| !(LENGTH_EPS..=MAX_MM).contains(&radius))
        {
            return Err(CoreError::validation(
                "Pitch radii must be positive and within 1,000,000 mm",
            ));
        }
        if let Some(idler) = self.idler {
            mechanism.check_attachment(idler.centre)?;
        }
        Ok(())
    }

    pub(super) fn route(
        &self,
        geometry: &super::mechanism::Geometry,
        axle: Point,
    ) -> Result<DriveRoute, Diagnostic> {
        let ring = Circle {
            centre: Point::default(),
            radius: self.ring_radius_mm,
            side: self.ring_side,
        };
        let cog = Circle {
            centre: axle,
            radius: self.cog_radius_mm,
            side: self.cog_side,
        };
        if ring.overlaps(cog) {
            return Err(Diagnostic::OverlappingPitchCircles);
        }
        let (spans, idler_centre, idler_wrap_deg, wrap_length) = if let Some(idler) = self.idler {
            let centre = geometry.attachment(idler.centre).0;
            let circle = Circle {
                centre,
                radius: idler.radius_mm,
                side: idler.side,
            };
            if circle.overlaps(ring) || circle.overlaps(cog) {
                return Err(Diagnostic::OverlappingPitchCircles);
            }
            let incoming = ring.tangent_to(circle);
            let outgoing = circle.tangent_to(cog);
            if cog.obstructs(incoming) || ring.obstructs(outgoing) {
                return Err(Diagnostic::ObstructedDriveSpan);
            }
            let first = incoming.end - centre;
            let last = outgoing.start - centre;
            let turn = first.cross(last).atan2(first.dot(last));
            // A left contact radius rotates clockwise along the directed tangent.
            let rotation = -idler.side.sign();
            let wrap = if turn.abs() <= 1e-12 {
                0.0
            } else {
                (turn * rotation).rem_euclid(TAU)
            };
            if wrap > PI + 1e-12 {
                return Err(Diagnostic::UnsupportedIdlerWrap);
            }
            (
                vec![incoming, outgoing],
                Some(centre),
                Some(rotation * wrap.to_degrees()),
                wrap * idler.radius_mm,
            )
        } else {
            (vec![ring.tangent_to(cog)], None, None, 0.0)
        };
        let length_mm = spans.iter().map(|span| span.length_mm).sum::<f64>() + wrap_length;
        Ok(DriveRoute {
            spans,
            idler_centre,
            idler_wrap_deg,
            length_mm,
            growth_mm: None,
        })
    }
}
