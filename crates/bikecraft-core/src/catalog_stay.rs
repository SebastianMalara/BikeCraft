//! Pre-bent catalogue stays (issues #135 and #165).
//!
//! A project snapshots either the Columbus tip-relative deflections or the
//! source stations and headings of a stay measured in the pair datum. Both
//! become ordinary 3D vertex bends for drawing, workshop reports and CAD.
use crate::rear_triangle::Bend;
use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

type P = [f64; 3];
type Q = [f64; 2];
type CutRange = Option<Q>;

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: P) -> CoreResult<P> {
    let n = dot(a, a).sqrt();
    if n < 1e-8 {
        return Err(CoreError::geometry("Degenerate catalogue stay frame"));
    }
    Ok(mul(a, 1. / n))
}
fn norm(a: P) -> f64 {
    dot(a, a).sqrt()
}
fn transverse(axis: P, direction: P) -> CoreResult<P> {
    unit(sub(direction, mul(axis, dot(direction, axis))))
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CatalogBend {
    pub from_tip_mm: f64,
    pub radius_mm: f64,
    pub angle_deg: f64,
    pub turn: i8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle_label: Option<String>,
}

/// Absolute headings in the two drawing views, ordered tip to joint. A
/// positive heading points outwards in plan or upwards in elevation.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PairAxis {
    pub headings_deg: Vec<Q>,
    pub bends: Vec<PairBend>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<PairLayout>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PairBend {
    pub station_mm: f64,
    pub radius_mm: f64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub along_tip: bool,
}

/// The drawing gives horizontal stations and the closed pair's span and gap,
/// with headings measured relative to an inclined middle straight.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PairLayout {
    pub span_mm: f64,
    pub tip_gap_mm: f64,
}

fn is_false(value: &bool) -> bool {
    !value
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CatalogTube {
    pub code: String,
    pub source: String,
    pub stock_length_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bends: Vec<CatalogBend>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pair_axis: Option<PairAxis>,
    /// Material removed at the tapered tip, which sits at the dropout end.
    #[serde(default)]
    pub tip_cut_mm: f64,
    /// Roll of the bend plane about the chord: 0 lateral (plan), 90 upward.
    #[serde(default)]
    pub plane_deg: f64,
}

impl CatalogTube {
    pub fn validate(&self) -> CoreResult<()> {
        let bad = |m: &str| Err(CoreError::validation(m));
        if self.code.trim().is_empty() || self.code.len() > 40 || self.source.len() > 160 {
            return bad("Invalid catalogue stay code or source");
        }
        if self
            .stock_length_mm
            .is_some_and(|s| !s.is_finite() || s <= 0. || s > 2000.)
            || self.bends.is_empty() == self.pair_axis.is_none()
            || self.bends.len() > 3
        {
            return bad("Invalid catalogue stay stock");
        }
        let mut last = 0.;
        for b in &self.bends {
            if !b.from_tip_mm.is_finite()
                || b.from_tip_mm <= last
                || self.stock_length_mm.is_some_and(|s| b.from_tip_mm >= s)
                || !b.radius_mm.is_finite()
                || b.radius_mm <= 0.
                || b.radius_mm > 2000.
                || !b.angle_deg.is_finite()
                || b.angle_deg <= 0.
                || b.angle_deg >= 90.
                || !(b.turn == 1 || b.turn == -1)
                || b.angle_label.as_ref().is_some_and(|l| l.len() > 4)
            {
                return bad("Invalid catalogue stay bend");
            }
            last = b.from_tip_mm;
        }
        if !self.tip_cut_mm.is_finite()
            || self.tip_cut_mm < -500.
            || self
                .stock_length_mm
                .map_or(self.tip_cut_mm != 0., |s| self.tip_cut_mm > s)
            || !self.plane_deg.is_finite()
            || self.plane_deg.abs() > 180.
        {
            return bad("Invalid catalogue stay cut or bend plane");
        }
        if let Some(pair) = &self.pair_axis {
            pair.validate()?;
        }
        Ok(())
    }
    fn label(&self, i: usize) -> String {
        self.bends
            .get(i)
            .and_then(|b| b.angle_label.clone())
            .unwrap_or_else(|| format!("{}", i + 1))
    }
}

impl PairAxis {
    pub fn validate(&self) -> CoreResult<()> {
        let last = self.bends.last().map_or(0., |b| b.station_mm);
        if !(1..=3).contains(&self.bends.len())
            || self.headings_deg.len() != self.bends.len() + 1
            || self
                .headings_deg
                .iter()
                .flatten()
                .any(|a| !a.is_finite() || a.abs() >= 75.)
            || self.bends.iter().enumerate().any(|(i, b)| {
                !b.station_mm.is_finite()
                    || b.station_mm <= 0.
                    || b.station_mm > 2000.
                    || !b.radius_mm.is_finite()
                    || b.radius_mm <= 0.
                    || b.radius_mm > 2000.
                    || (i != 0 && b.along_tip)
            })
            || self
                .bends
                .windows(2)
                .any(|w| w[0].station_mm >= w[1].station_mm)
            || self.layout.as_ref().is_some_and(|l| {
                self.bends.len() != 2
                    || !self.bends[0].along_tip
                    || self
                        .headings_deg
                        .iter()
                        .any(|h| h[1] != 0. || h[0].abs() >= 30.)
                    || !l.span_mm.is_finite()
                    || l.span_mm <= last
                    || l.span_mm > 2000.
                    || !l.tip_gap_mm.is_finite()
                    || l.tip_gap_mm <= 0.
                    || l.tip_gap_mm > 2000.
            })
        {
            return Err(CoreError::validation(
                "Invalid pair-axis catalogue stay dimensions",
            ));
        }
        Ok(())
    }

    fn datum_angle(&self) -> CoreResult<f64> {
        let Some(layout) = &self.layout else {
            return Ok(0.);
        };
        let [tip, middle, exit] = [0, 1, 2].map(|i| self.headings_deg[i][0].to_radians());
        let first = self.bends[0].station_mm;
        let second = self.bends[1].station_mm;
        // In the lower half of the plan the tip starts half the gap outboard.
        // Add the three signed transverse runs until the far end reaches y=0.
        let residual = |offset: f64| {
            let (sin, cos) = (tip + offset).sin_cos();
            layout.tip_gap_mm / 2.
                + first * sin
                + (second - first * cos) * (middle + offset).tan()
                + (layout.span_mm - second) * (exit + offset).tan()
        };
        // All sections advance along x over this bracket. The residual is
        // strictly increasing: the first two terms involving `first` combine
        // to first*sin(tip-middle)/cos(middle+offset).
        let (mut lo, mut hi) = (-45f64.to_radians(), 45f64.to_radians());
        if residual(lo) > 0. || residual(hi) < 0. {
            return Err(CoreError::validation(
                "Catalogue stay pair dimensions do not close",
            ));
        }
        for _ in 0..60 {
            let mid = (lo + hi) / 2.;
            if residual(mid) < 0. {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Ok((lo + hi) / 2.)
    }
}

/// The unmounted shape, with the printed tip at the origin.
struct Shape {
    vertices: Vec<P>,
    radii: Vec<f64>,
    tip: P,
    exit: P,
    tangents: Vec<f64>,
    arc_saving: f64,
}

fn shape(tube: &CatalogTube) -> CoreResult<Shape> {
    let (stations, radii, directions): (Vec<_>, Vec<_>, Vec<_>) =
        if let Some(pair) = &tube.pair_axis {
            let datum = pair.datum_angle()?;
            let directions: Vec<P> = pair
                .headings_deg
                .iter()
                .map(|[plan, side]| {
                    // Top and side headings are projections, not Euler rotations.
                    unit([
                        1.,
                        (plan.to_radians() + datum).tan(),
                        side.to_radians().tan(),
                    ])
                })
                .collect::<CoreResult<_>>()?;
            let stations = pair
                .bends
                .iter()
                .map(|b| b.station_mm * if b.along_tip { directions[0][0] } else { 1. })
                .collect();
            (
                stations,
                pair.bends.iter().map(|b| b.radius_mm).collect(),
                directions,
            )
        } else {
            let mut heading: f64 = 0.;
            let mut directions = vec![[1., 0., 0.]];
            for b in &tube.bends {
                heading += f64::from(b.turn) * b.angle_deg.to_radians();
                directions.push([heading.cos(), heading.sin(), 0.]);
            }
            (
                tube.bends.iter().map(|b| b.from_tip_mm).collect(),
                tube.bends.iter().map(|b| b.radius_mm).collect(),
                directions,
            )
        };
    let mut origin = [0.; 3];
    let mut vertices = Vec::new();
    for (&station, &direction) in stations.iter().zip(&directions) {
        if direction[0] < 0.2 || station <= origin[0] {
            return Err(CoreError::validation("Catalogue stay bends turn too far"));
        }
        origin = add(origin, mul(direction, (station - origin[0]) / direction[0]));
        vertices.push(origin);
    }
    let mut tangents = Vec::new();
    let mut arc_saving = 0.;
    for (i, &radius) in radii.iter().enumerate() {
        let (a, b) = (directions[i], directions[i + 1]);
        let angle = norm(cross(a, b)).atan2(dot(a, b));
        if !(1e-8..std::f64::consts::FRAC_PI_2).contains(&angle) && tube.pair_axis.is_some() {
            return Err(CoreError::validation(
                "Invalid pair-axis catalogue stay turn",
            ));
        }
        let angle = tube
            .bends
            .get(i)
            .map_or(angle, |b| b.angle_deg.to_radians());
        let tangent = radius * (angle / 2.).tan();
        if i > 0 && norm(sub(vertices[i], vertices[i - 1])) <= tangent + tangents[i - 1] + 1e-7 {
            return Err(CoreError::validation("Catalogue stay bends overlap"));
        }
        tangents.push(tangent);
        arc_saving += 2. * tangent - radius * angle;
    }
    Ok(Shape {
        vertices,
        radii,
        tip: directions[0],
        exit: *directions.last().unwrap(),
        tangents,
        arc_saving,
    })
}

#[derive(Clone, Copy)]
struct Closure {
    far_run: f64,
    tip_straight: f64,
    far_straight: f64,
    used: f64,
    far_cut: Option<f64>,
}

/// Close the free far straight on the sphere of radius `chord` around the tip.
fn close(s: &Shape, tube: &CatalogTube, cut: f64, chord: f64) -> Option<Closure> {
    let last = *s.vertices.last().unwrap();
    let a = sub(last, mul(s.tip, cut));
    let b = dot(a, s.exit);
    let disc = b * b - dot(a, a) + chord * chord;
    if !disc.is_finite() || disc < 0. {
        return None;
    }
    let far_run = -b + disc.sqrt();
    if far_run <= 0. {
        return None;
    }
    let first = norm(s.vertices[0]) - cut;
    let inner: f64 = s.vertices.windows(2).map(|w| norm(sub(w[0], w[1]))).sum();
    let used = first + inner + far_run - s.arc_saving;
    Some(Closure {
        far_run,
        tip_straight: first - s.tangents[0],
        far_straight: far_run - s.tangents.last().unwrap(),
        used,
        far_cut: tube.stock_length_mm.map(|stock| stock - cut - used),
    })
}

fn geometric(p: &Option<Closure>) -> bool {
    p.is_some_and(|p| p.tip_straight > 1e-6 && p.far_straight > 1e-6)
}
fn stock(p: &Option<Closure>, cut: f64) -> bool {
    geometric(p) && p.is_some_and(|p| cut >= 0. && p.far_cut.is_some_and(|far| far >= 0.))
}

/// Contiguous tip-cut interval satisfying `ok`, scanned on a fixed grid and
/// refined by bisection. Both engines use the same grid and iteration count.
fn interval(s: &Shape, tube: &CatalogTube, chord: f64, use_stock: bool) -> Option<[f64; 2]> {
    let stock_length = tube.stock_length_mm?;
    let ok = |cut: f64| {
        let p = close(s, tube, cut, chord);
        if use_stock {
            stock(&p, cut)
        } else {
            geometric(&p)
        }
    };
    let lo = -stock_length;
    let hi = norm(s.vertices[0]);
    let steps = 600;
    let at = |i: usize| lo + (hi - lo) * i as f64 / steps as f64;
    let mut first = None;
    let mut last = None;
    for i in 0..=steps {
        if ok(at(i)) {
            if first.is_none() {
                first = Some(i);
            }
            last = Some(i);
        } else if first.is_some() {
            break;
        }
    }
    let (first, last) = (first?, last?);
    let refine = |mut good: f64, mut bad: f64| {
        for _ in 0..60 {
            let mid = (good + bad) / 2.;
            if ok(mid) {
                good = mid;
            } else {
                bad = mid;
            }
        }
        good
    };
    let a = if first == 0 {
        at(0)
    } else {
        refine(at(first), at(first - 1))
    };
    let b = if last == steps {
        at(steps)
    } else {
        refine(at(last), at(last + 1))
    };
    // Bisection toward an exact zero bound leaves round-off; report zero.
    let snap = |x: f64| if x.abs() < 1e-9 { 0. } else { x };
    Some([snap(a), snap(b)])
}

pub struct Fit {
    pub bends: Vec<Bend>,
    tube: CatalogTube,
    closure: Closure,
    geometric_range: Option<[f64; 2]>,
    stock_range: Option<[f64; 2]>,
}

impl Fit {
    pub fn report(&self) -> Value {
        let p = &self.closure;
        let mut issues = vec![];
        if self.tube.tip_cut_mm < 0. {
            issues.push(json!({"code":"stock_short_tip","amount_mm":-self.tube.tip_cut_mm}));
        }
        if let Some(far) = p.far_cut.filter(|far| *far < 0.) {
            issues.push(json!({"code":"stock_short_far","amount_mm":-far}));
        }
        let mut report = json!({
            "code": self.tube.code,
            "source": self.tube.source,
            "stock_length_mm": self.tube.stock_length_mm,
            "tip_cut_mm": self.tube.stock_length_mm.map(|_| self.tube.tip_cut_mm),
            "far_cut_mm": p.far_cut,
            "plane_deg": self.tube.plane_deg,
            "used_length_mm": p.used,
            "tip_straight_mm": p.tip_straight,
            "far_straight_mm": p.far_straight,
            "far_run_mm": p.far_run,
            "bends": self.bends,
            "tip_cut_range_mm": self.geometric_range,
            "stock_range_mm": self.stock_range,
            "issues": issues,
        });
        if self.tube.pair_axis.is_some() {
            report["angle_reference"] = json!("pair_axis");
        }
        report
    }
}

/// Valid tip cuts for a tube between two end points, without a document.
pub fn ranges(tube: &CatalogTube, start: P, end: P) -> CoreResult<(CutRange, CutRange)> {
    tube.validate()?;
    let s = shape(tube)?;
    let chord = dot(sub(start, end), sub(start, end)).sqrt();
    Ok((
        interval(&s, tube, chord, false),
        interval(&s, tube, chord, true),
    ))
}

/// Fit the locked shape between `start` (joint end) and `end` (dropout end).
/// `side` is +1 for the left stay and -1 for the drive stay; the two fits mirror.
pub fn fit(tube: &CatalogTube, start: P, end: P, side: f64) -> CoreResult<Fit> {
    tube.validate()?;
    let s = shape(tube)?;
    let chord_vec = sub(start, end);
    let chord = dot(chord_vec, chord_vec).sqrt();
    let cut = tube.tip_cut_mm;
    let p = close(&s, tube, cut, chord)
        .ok_or_else(|| CoreError::geometry("The catalogue stay shape cannot span this stay"))?;
    if p.tip_straight <= 1e-6 {
        if tube.stock_length_mm.is_none() {
            return Err(CoreError::geometry(
                "The catalogue stay's first bend reaches the dropout end",
            ));
        }
        return Err(CoreError::geometry(format!(
            "The dropout-end cut falls inside catalogue bend {}",
            tube.label(0)
        )));
    }
    if p.far_straight <= 1e-6 {
        if tube.stock_length_mm.is_none() {
            return Err(CoreError::geometry(
                "The catalogue stay's last bend reaches the joint end",
            ));
        }
        return Err(CoreError::geometry(format!(
            "The far-end cut falls inside catalogue bend {}",
            tube.label(s.vertices.len() - 1)
        )));
    }
    let e1 = unit(chord_vec)?;
    let lateral = transverse(e1, [0., side, 0.])?;
    let upward = mul(cross(e1, lateral), side);
    let roll = tube.plane_deg.to_radians();
    let e2 = add(mul(lateral, roll.cos()), mul(upward, roll.sin()));
    let e3 = mul(cross(e1, e2), side);
    let tip = mul(s.tip, cut);
    let far = add(*s.vertices.last().unwrap(), mul(s.exit, p.far_run));
    let local_chord = unit(sub(far, tip))?;
    let local_lateral = transverse(local_chord, [0., 1., 0.])?;
    let local_up = cross(local_chord, local_lateral);
    let place = |q: P| {
        let d = sub(q, tip);
        add(
            add(
                add(end, mul(e1, dot(d, local_chord))),
                mul(e2, dot(d, local_lateral)),
            ),
            mul(e3, dot(d, local_up)),
        )
    };
    let span = end[0] - start[0];
    if span.abs() < 1. {
        return Err(CoreError::geometry(
            "A catalogue stay needs a longitudinal chord",
        ));
    }
    let mut bends = vec![];
    for k in (0..s.vertices.len()).rev() {
        let point = place(s.vertices[k]);
        let fraction = (point[0] - start[0]) / span;
        let base = add(start, mul(sub(end, start), fraction));
        bends.push(Bend {
            fraction,
            offset_y_mm: point[1] - base[1],
            offset_z_mm: point[2] - base[2],
            radius_mm: s.radii[k],
        });
    }
    let fits = bends.iter().all(|b| {
        b.fraction > 0.
            && b.fraction < 1.
            && b.offset_y_mm.abs() <= 200.
            && b.offset_z_mm.abs() <= 200.
    }) && bends.windows(2).all(|v| v[0].fraction < v[1].fraction);
    if !fits {
        return Err(CoreError::geometry(
            "The catalogue stay shape does not fit this stay",
        ));
    }
    Ok(Fit {
        bends,
        tube: tube.clone(),
        closure: p,
        geometric_range: interval(&s, tube, chord, false),
        stock_range: interval(&s, tube, chord, true),
    })
}

/// Straight length from `origin` along `dir` before leaving the open
/// rectangle |x-cx|<hx, |z-cz|<hz (zero when the origin is outside).
fn exit_box(origin: P, dir: P, center: P, hx: f64, hz: f64) -> f64 {
    if (origin[0] - center[0]).abs() >= hx || (origin[2] - center[2]).abs() >= hz {
        return 0.;
    }
    let mut t = f64::INFINITY;
    for (i, h) in [(0, hx), (2, hz)] {
        if dir[i].abs() > 1e-12 {
            let target = center[i] + h * dir[i].signum();
            t = t.min((target - origin[i]) / dir[i]);
        }
    }
    t.max(0.)
}

/// Straight length from `origin` along `dir` before leaving an infinite
/// cylinder (zero when the origin is outside).
fn exit_cylinder(origin: P, dir: P, point: P, axis: P, radius: f64) -> f64 {
    let rel = sub(origin, point);
    let r = sub(rel, mul(axis, dot(rel, axis)));
    let d = sub(dir, mul(axis, dot(dir, axis)));
    let c = dot(r, r) - radius * radius;
    if c >= 0. {
        return 0.;
    }
    let a = dot(d, d);
    if a < 1e-12 {
        return f64::INFINITY;
    }
    let b = dot(r, d);
    (-b + (b * b - a * c).sqrt()) / a
}

/// Joint zone at the stay start: a cylinder (BB shell or seat tube).
pub struct Joint {
    pub point: P,
    pub axis: P,
    pub radius: f64,
}

/// Flag a bend whose tangent point lies inside the dropout plate outline or
/// inside the joint cylinder at the stay start.
pub fn zone_issues(stay: &mut Value, dropouts: &Value, joint: &Joint) {
    if !stay["catalog_tube"].is_object() {
        return;
    }
    let v = |x: &Value| -> P {
        [
            x[0].as_f64().unwrap_or(0.),
            x[1].as_f64().unwrap_or(0.),
            x[2].as_f64().unwrap_or(0.),
        ]
    };
    let segments = stay["segments"].as_array().cloned().unwrap_or_default();
    let (Some(first), Some(last)) = (segments.first(), segments.last()) else {
        return;
    };
    let start = v(&first["start_mm"]);
    let start_dir = sub(v(&first["end_mm"]), start);
    let end = v(&last["end_mm"]);
    let end_dir = sub(v(&last["start_mm"]), end);
    let (Ok(start_dir), Ok(end_dir)) = (unit(start_dir), unit(end_dir)) else {
        return;
    };
    let carrier = v(&dropouts["carrier_origin_mm"]);
    let hx = dropouts["plate_length_mm"].as_f64().unwrap_or(0.) / 2.;
    let hz = dropouts["plate_height_mm"].as_f64().unwrap_or(0.) / 2.;
    let dropout_zone = exit_box(end, end_dir, carrier, hx, hz);
    let joint_zone = exit_cylinder(start, start_dir, joint.point, joint.axis, joint.radius);
    let report = &mut stay["catalog_tube"];
    report["dropout_zone_mm"] = json!(dropout_zone);
    report["joint_zone_mm"] = json!(joint_zone);
    let tip = report["tip_straight_mm"].as_f64().unwrap_or(0.);
    let far = report["far_straight_mm"].as_f64().unwrap_or(0.);
    let issues = report["issues"].as_array_mut().unwrap();
    if tip < dropout_zone {
        issues.push(json!({"code":"bend_in_dropout","zone_mm":dropout_zone,"straight_mm":tip}));
    }
    if far < joint_zone {
        issues.push(json!({"code":"bend_in_joint","zone_mm":joint_zone,"straight_mm":far}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tube(cut: f64) -> CatalogTube {
        CatalogTube {
            code: "ZON615560133".into(),
            source: "columbus-2021 p. 29".into(),
            stock_length_mm: Some(560.),
            pair_axis: None,
            bends: vec![
                CatalogBend {
                    from_tip_mm: 220.,
                    radius_mm: 320.,
                    angle_deg: 8.,
                    turn: 1,
                    angle_label: Some("Y".into()),
                },
                CatalogBend {
                    from_tip_mm: 335.,
                    radius_mm: 320.,
                    angle_deg: 15.,
                    turn: -1,
                    angle_label: Some("X".into()),
                },
            ],
            tip_cut_mm: cut,
            plane_deg: 0.,
        }
    }

    #[test]
    fn converts_dedacciai_headings_and_station_projections() {
        let t: CatalogTube = serde_json::from_value(json!({
            "code":"MPV160B208", "source":"dedacciai-steel-2025 p. 14",
            "pair_axis":{"headings_deg":[[-8., 0.],[0., 0.],[-21., 0.]],
                         "bends":[{"station_mm":220.,"radius_mm":220.},
                                  {"station_mm":370.,"radius_mm":150.}]}
        }))
        .unwrap();
        let s = shape(&t).unwrap();
        // Both outer straights point inboard. Their deflections from the
        // middle straight are +8° and -21°, not a combined 29° turn.
        let y = -220. * 8f64.to_radians().tan();
        for (v, expected_x) in s.vertices.iter().zip([220., 370.]) {
            assert!(norm(sub(*v, [expected_x, y, 0.])) < 1e-10);
        }
        assert!((s.tangents[0] - 220. * 4f64.to_radians().tan()).abs() < 1e-10);
        assert!((s.tangents[1] - 150. * 10.5f64.to_radians().tan()).abs() < 1e-10);
    }

    #[test]
    fn headings_in_two_projections_define_true_3d_deflections() {
        let t: CatalogTube = serde_json::from_value(json!({
            "code":"test only", "source":"Analytic two-plane fixture",
            "pair_axis":{"headings_deg":[[0., 0.],[30., 0.],[30., 45.]],
                         "bends":[{"station_mm":100.,"radius_mm":60.},
                                  {"station_mm":220.,"radius_mm":50.}]}
        }))
        .unwrap();
        let s = shape(&t).unwrap();
        // The middle tangent is proportional to (1, 1/√3, 0); the exit
        // tangent adds a z component of 1. Its turn is atan(√3/2).
        let angle = (3f64.sqrt() / 2.).atan();
        assert!(norm(sub(s.vertices[1], [220., 120. / 3f64.sqrt(), 0.])) < 1e-10);
        assert!((s.tangents[0] - 60. * 15f64.to_radians().tan()).abs() < 1e-10);
        assert!((s.tangents[1] - 50. * (angle / 2.).tan()).abs() < 1e-10);
        let fitted = fit(&t, [0., 30., 65.], [-420., 66., 0.], 1.)
            .unwrap()
            .report();
        for key in [
            "tip_cut_mm",
            "far_cut_mm",
            "stock_length_mm",
            "tip_cut_range_mm",
            "stock_range_mm",
        ] {
            assert!(fitted[key].is_null());
        }
    }

    #[test]
    fn fitted_shape_keeps_printed_vertices_and_closes_on_the_chord() {
        let start = [-20., 60., 480.];
        let end = [-420., 66., 0.];
        let t = tube(10.);
        let fit = fit(&t, start, end, 1.).unwrap();
        let chord = sub(end, start);
        let points: Vec<P> = fit
            .bends
            .iter()
            .map(|b| {
                add(
                    add(start, mul(chord, b.fraction)),
                    [0., b.offset_y_mm, b.offset_z_mm],
                )
            })
            .collect();
        // Vertex spacing is the printed projection divided by the cosine of the
        // tip-side heading, independent of the slide.
        let gap = dot(sub(points[0], points[1]), sub(points[0], points[1])).sqrt();
        assert!((gap - 115. / 8f64.to_radians().cos()).abs() < 1e-9);
        // The first vertex is L1 - tip cut from the dropout end.
        let first = dot(sub(points[1], end), sub(points[1], end)).sqrt();
        assert!((first - 210.).abs() < 1e-9);
        let r = fit.report();
        let used = r["used_length_mm"].as_f64().unwrap();
        let far = r["far_cut_mm"].as_f64().unwrap();
        assert!((used + far + 10. - 560.).abs() < 1e-9);
    }

    #[test]
    fn rigid_slide_moves_cuts_and_the_left_and_drive_fits_mirror() {
        let start = [-20., 60., 480.];
        let end = [-420., 66., 0.];
        let a = fit(&tube(0.), start, end, 1.).unwrap().report();
        let b = fit(&tube(20.), start, end, 1.).unwrap().report();
        assert!(b["far_cut_mm"].as_f64().unwrap() > a["far_cut_mm"].as_f64().unwrap() - 25.);
        let left = fit(&tube(5.), start, end, 1.).unwrap();
        let drive = fit(
            &tube(5.),
            [start[0], -start[1], start[2]],
            [end[0], -end[1], end[2]],
            -1.,
        )
        .unwrap();
        for (l, d) in left.bends.iter().zip(&drive.bends) {
            assert!((l.fraction - d.fraction).abs() < 1e-12);
            assert!((l.offset_y_mm + d.offset_y_mm).abs() < 1e-9);
            assert!((l.offset_z_mm - d.offset_z_mm).abs() < 1e-9);
        }
    }

    #[test]
    fn a_cut_inside_a_bend_is_rejected_and_ranges_bound_the_slide() {
        let start = [-60., 60., 300.];
        let end = [-420., 66., 0.];
        let error = fit(&tube(200.), start, end, 1.).err().unwrap();
        assert!(error.message.contains("inside catalogue bend Y"));
        let (geometric, stock) = ranges(&tube(0.), start, end).unwrap();
        let [lo, hi] = geometric.unwrap();
        assert!(hi < 220. - 320. * 4f64.to_radians().tan() + 1e-6 && lo < hi);
        let [slo, shi] = stock.unwrap();
        assert!(slo >= 0. && slo <= shi && shi <= hi);
        let inside = fit(&tube((slo + shi) / 2.), start, end, 1.)
            .unwrap()
            .report();
        assert!(inside["issues"].as_array().unwrap().is_empty());
    }

    #[test]
    fn short_stock_is_reported_not_rejected() {
        let start = [-20., 60., 600.];
        let end = [-480., 66., 0.];
        let r = fit(&tube(-5.), start, end, 1.).unwrap().report();
        let codes: Vec<&str> = r["issues"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["code"].as_str().unwrap())
            .collect();
        assert!(codes.contains(&"stock_short_tip"));
        assert!(codes.contains(&"stock_short_far"));
    }
}
