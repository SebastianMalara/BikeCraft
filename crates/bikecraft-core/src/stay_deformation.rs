//! Local crimps and dimples on stays (#167).
//!
//! A deformation pushes one face of a stay's section inwards over a stretch of
//! its developed centreline, as a forming die does for tyre or chainring
//! clearance. It is declared like a section station, from the uncut tip of the
//! tube: its centre, its full length (transitions included), its depth at the
//! face and its shape:
//!
//! * `flat`: a crimp, the face is flattened by a plane die;
//! * `dimple`: the face is pressed in by a round die of `radius_mm`, leaving a
//!   concave outline.
//!
//! `face_deg` turns the pressed face about the centreline from the inboard
//! direction (towards the frame's centre plane, so towards the wheel):
//! 0 inboard, 90 upwards, 180 outboard, −90 downwards. Being side-relative,
//! the same declaration mirrors onto the other stay of a family.
//!
//! The depth rises from zero over `transition_mm` at both ends (a cosine
//! ramp, default a quarter of the length each side) and holds in between.
//! Each pressed outline is the undeformed outer ellipse, and the inner ellipse
//! of the stay's wall, with the points beyond the die surface moved back onto
//! it along the pressing direction; the inner surface follows a die offset by
//! the wall, so the wall keeps its thickness under the die. The die's edges
//! are rounded with a `BLEND_MM` blend (a forming radius the model assumes).
//! The perimeter is not conserved: the lateral bulge of real forming is not
//! modelled.
use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

type P = [f64; 3];
pub type Q = [f64; 2];

/// Points of every resolved outline, from +u counter-clockwise.
pub const OUTLINE_POINTS: usize = 96;
/// Rounding of the die edges.
pub const BLEND_MM: f64 = 1.5;
/// Smallest bore a deformation may leave along its pressing direction.
pub const MIN_BORE_MM: f64 = 1.;
pub const MAX_DEFORMATIONS: usize = 4;
/// Planes resolved in each transition.
pub const TRANSITION_PLANES: usize = 6;
/// Largest plane interval at full depth.
pub const HOLD_INTERVAL_MM: f64 = 10.;

fn is_zero(value: &f64) -> bool {
    *value == 0.
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn unit(a: P) -> Option<P> {
    let n = dot(a, a).sqrt();
    (n > 1e-6).then(|| mul(a, 1. / n))
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Flat,
    Dimple,
}

impl Shape {
    pub fn name(self) -> &'static str {
        match self {
            Shape::Flat => "flat",
            Shape::Dimple => "dimple",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Deformation {
    /// Centre of the deformation from the uncut tip of the tube.
    pub from_tip_mm: f64,
    /// Full affected length, transitions included.
    pub length_mm: f64,
    /// Inward displacement of the pressed face at full depth.
    pub depth_mm: f64,
    pub shape: Shape,
    /// Radius of the round die of a dimple.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_mm: Option<f64>,
    /// Length of each end ramp; a quarter of the length when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition_mm: Option<f64>,
    /// Pressed face, from inboard towards upwards.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub face_deg: f64,
}

impl Deformation {
    pub fn transition(&self) -> f64 {
        self.transition_mm.unwrap_or(self.length_mm / 4.)
    }

    /// Zone along the developed centreline from the uncut tip.
    pub fn zone(&self) -> (f64, f64) {
        (
            self.from_tip_mm - self.length_mm / 2.,
            self.from_tip_mm + self.length_mm / 2.,
        )
    }

    /// Die radius, infinite for a flat crimp.
    pub fn radius(&self) -> f64 {
        self.radius_mm.unwrap_or(f64::INFINITY)
    }

    pub fn validate(&self) -> CoreResult<()> {
        let bad = |message: &str| Err(CoreError::validation(message));
        let finite = |x: f64, lo: f64, hi: f64| x.is_finite() && x >= lo && x <= hi;
        if !finite(self.from_tip_mm, 0., 2000.)
            || !finite(self.length_mm, 4., 600.)
            || !finite(self.depth_mm, 0.05, 30.)
            || !finite(self.face_deg, -180., 180.)
        {
            return bad("Invalid stay deformation dimensions");
        }
        if let Some(t) = self.transition_mm {
            if !t.is_finite() || t < 0.5 || t > self.length_mm / 2. {
                return bad("A deformation transition must lie between 0.5 mm and half its length");
            }
        }
        match (self.shape, self.radius_mm) {
            (Shape::Flat, Some(_)) => bad("A flat crimp takes no die radius"),
            (Shape::Dimple, None) => bad("A dimple needs its die radius"),
            (Shape::Dimple, Some(r)) if !finite(r, 1., 500.) => {
                bad("A dimple die radius must lie between 1 and 500 mm")
            }
            _ => Ok(()),
        }
    }

    /// Depth at a distance from the uncut tip: a cosine ramp at both ends.
    pub fn depth_at(&self, from_tip: f64) -> f64 {
        let (start, end) = self.zone();
        let x = (from_tip - start).min(end - from_tip);
        if x <= 0. {
            return 0.;
        }
        let t = self.transition();
        if x >= t {
            self.depth_mm
        } else {
            self.depth_mm * (1. - (PI * x / t).cos()) / 2.
        }
    }
}

/// Validate a stay's list on its own; placement is checked once resolved.
pub fn validate_all(deformations: &[Deformation]) -> CoreResult<()> {
    if deformations.len() > MAX_DEFORMATIONS {
        return Err(CoreError::validation(
            "A stay takes at most four deformations",
        ));
    }
    for deformation in deformations {
        deformation.validate()?;
    }
    let mut zones: Vec<_> = deformations.iter().map(Deformation::zone).collect();
    zones.sort_by(|a, b| a.0.total_cmp(&b.0));
    if zones.windows(2).any(|pair| pair[1].0 < pair[0].1 - 1e-9) {
        return Err(CoreError::validation("Stay deformations must not overlap"));
    }
    Ok(())
}

/// C1 soft `max(0, x)`, quadratic over `[-width, width]`.
fn soft_positive(x: f64, width: f64) -> f64 {
    if width <= 0. || x >= width {
        x.max(0.)
    } else if x <= -width {
        0.
    } else {
        (x + width) * (x + width) / (4. * width)
    }
}

pub fn ellipse(a: f64, b: f64) -> Vec<Q> {
    (0..OUTLINE_POINTS)
        .map(|i| {
            let angle = 2. * PI * i as f64 / OUTLINE_POINTS as f64;
            [a * angle.cos(), b * angle.sin()]
        })
        .collect()
}

/// Move the points beyond the die surface back onto it along `-d`.
fn press(points: &[Q], level: f64, d: Q, depth: f64, radius: f64) -> Vec<Q> {
    let e = [-d[1], d[0]];
    let width = BLEND_MM.min(depth);
    points
        .iter()
        .map(|p| {
            let along = p[0] * d[0] + p[1] * d[1];
            let across = p[0] * e[0] + p[1] * e[1];
            let surface = if radius.is_infinite() {
                level
            } else if across.abs() >= radius {
                return *p;
            } else {
                level + radius - (radius * radius - across * across).sqrt()
            };
            let t = soft_positive(along - surface, width);
            [p[0] - d[0] * t, p[1] - d[1] * t]
        })
        .collect()
}

/// A pressed section: outlines, material area and its first moment in (u, v).
pub struct Pressed {
    pub outer: Vec<Q>,
    pub inner: Vec<Q>,
    pub area: f64,
    pub moment: Q,
    /// Bore left along the pressing direction.
    pub bore: f64,
}

pub fn polygon_area_moment(points: &[Q]) -> (f64, Q) {
    let (mut area, mut mx, mut my) = (0., 0., 0.);
    for (i, p) in points.iter().enumerate() {
        let q = points[(i + 1) % points.len()];
        let cross = p[0] * q[1] - q[0] * p[1];
        area += cross;
        mx += (p[0] + q[0]) * cross;
        my += (p[1] + q[1]) * cross;
    }
    (area / 2., [mx / 6., my / 6.])
}

/// Press a section of outer semi-axes `(a, b)` and wall `wall` along the unit
/// in-plane direction `d` by `depth`. The material area is the exact elliptic
/// annulus less the polygon area the die removes, so undeformed parts keep
/// their exact area.
pub fn press_section(a: f64, b: f64, wall: f64, d: Q, depth: f64, radius: f64) -> Pressed {
    let (ai, bi) = (a - wall, b - wall);
    let level = (a * d[0]).hypot(b * d[1]) - depth;
    let (outer0, inner0) = (ellipse(a, b), ellipse(ai, bi));
    let outer = press(&outer0, level, d, depth, radius);
    let inner = press(&inner0, level - wall, d, depth, radius + wall);
    let (ao0, mo0) = polygon_area_moment(&outer0);
    let (ao, mo) = polygon_area_moment(&outer);
    let (ai0, mi0) = polygon_area_moment(&inner0);
    let (ain, min) = polygon_area_moment(&inner);
    let area = PI * (a * b - ai * bi) - (ao0 - ao) + (ai0 - ain);
    let moment = [
        -(mo0[0] - mo[0]) + (mi0[0] - min[0]),
        -(mo0[1] - mo[1]) + (mi0[1] - min[1]),
    ];
    // The inner ellipse meets the pressing axis at ±r; the die reaches its
    // near side only.
    let r = 1. / ((d[0] / ai).powi(2) + (d[1] / bi).powi(2)).sqrt();
    let top = r - soft_positive(r - (level - wall), BLEND_MM.min(depth));
    Pressed {
        outer,
        inner,
        area,
        moment,
        bore: top + r,
    }
}

fn orient(p: Q, q: Q, r: Q) -> f64 {
    (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
}

/// True when two edges of the outer and inner outlines cross.
pub fn outlines_cross(outer: &[Q], inner: &[Q]) -> bool {
    let edges: Vec<(Q, Q, usize, usize)> = [outer, inner]
        .iter()
        .enumerate()
        .flat_map(|(ring, points)| {
            (0..points.len()).map(move |i| (points[i], points[(i + 1) % points.len()], ring, i))
        })
        .collect();
    for (k, &(p1, p2, ring, i)) in edges.iter().enumerate() {
        for &(p3, p4, other, j) in &edges[k + 1..] {
            if ring == other {
                let n = if ring == 0 { outer.len() } else { inner.len() };
                if j == i + 1 || (i == 0 && j == n - 1) {
                    continue;
                }
            }
            if orient(p1, p2, p3) * orient(p1, p2, p4) < 0.
                && orient(p3, p4, p1) * orient(p3, p4, p2) < 0.
            {
                return true;
            }
        }
    }
    false
}

/// The pressing direction in a plane's (u, v): from the inboard direction
/// (towards y = 0, `inboard` its sign) towards upwards by `face_deg`.
pub fn face_direction(tangent: P, u: P, v: P, inboard: f64, face_deg: f64) -> CoreResult<Q> {
    let lost = || CoreError::geometry("A deformation needs a stay that leaves the centre plane");
    let y = [0., inboard, 0.];
    let w = unit(sub(y, mul(tangent, dot(y, tangent)))).ok_or_else(lost)?;
    let flat = |axis: P| {
        sub(
            sub(axis, mul(tangent, dot(axis, tangent))),
            mul(w, dot(axis, w)),
        )
    };
    let up = unit(flat([0., 0., 1.]))
        .or_else(|| unit(flat([1., 0., 0.])))
        .ok_or_else(lost)?;
    let (sin, cos) = face_deg.to_radians().sin_cos();
    let d = add(mul(w, cos), mul(up, sin));
    let (x, y) = (dot(d, u), dot(d, v));
    let n = x.hypot(y);
    Ok([x / n, y / n])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dimple() -> Deformation {
        Deformation {
            from_tip_mm: 150.,
            length_mm: 60.,
            depth_mm: 3.,
            shape: Shape::Dimple,
            radius_mm: Some(20.),
            transition_mm: None,
            face_deg: 0.,
        }
    }

    #[test]
    fn depth_ramps_and_holds() {
        let d = dimple();
        d.validate().unwrap();
        assert_eq!(d.depth_at(120.), 0.);
        assert!((d.depth_at(127.5) - 1.5).abs() < 1e-12);
        assert_eq!(d.depth_at(150.), 3.);
        assert_eq!(d.depth_at(181.), 0.);
    }

    #[test]
    fn a_pressed_face_moves_by_its_depth_and_keeps_the_wall() {
        let pressed = press_section(8., 8., 0.9, [0., 1.], 3., 20.);
        // Point 24 sits on +v, the pressing axis.
        assert!((pressed.outer[24][1] - 5.).abs() < 1e-12);
        assert!((pressed.inner[24][1] - 4.1).abs() < 1e-12);
        assert!((pressed.bore - (4.1 + 7.1)).abs() < 1e-12);
        assert!(!outlines_cross(&pressed.outer, &pressed.inner));
        let round = PI * (64. - 7.1 * 7.1);
        assert!(pressed.area < round && pressed.area > 0.8 * round);
        // The material moves away from the pressed face.
        assert!(pressed.moment[1] < 0. && pressed.moment[0].abs() < 1e-9);
    }

    #[test]
    fn an_excessive_crimp_folds_or_collapses() {
        let pressed = press_section(8., 8., 0.9, [0., 1.], 13., f64::INFINITY);
        assert!(pressed.bore < MIN_BORE_MM || outlines_cross(&pressed.outer, &pressed.inner));
    }

    #[test]
    fn invalid_declarations_are_refused() {
        let mut d = dimple();
        d.radius_mm = None;
        assert!(d.validate().is_err());
        let mut d = dimple();
        d.shape = Shape::Flat;
        assert!(d.validate().is_err());
        let mut d = dimple();
        d.transition_mm = Some(31.);
        assert!(d.validate().is_err());
        let mut other = dimple();
        other.from_tip_mm = 200.;
        assert!(validate_all(&[dimple(), other]).is_err());
    }
}
