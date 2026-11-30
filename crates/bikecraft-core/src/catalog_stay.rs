//! Pre-bent catalogue stays (issue #135).
//!
//! The document keeps a snapshot of the printed shape: bend vertices measured
//! from the tapered tip parallel to the tip straight, radii, deflections and turn
//! directions in one plane. The shape is locked. Only the tip cut (a rigid slide
//! of the shape along the stay) and the roll of the bend plane about the chord are
//! free. The fit produces ordinary vertex bends, so drawings, miters, mass and CAD
//! use the existing stay path. The Python reference mirrors this module.
use crate::rear_triangle::Bend;
use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

type P = [f64; 3];
type Q = [f64; 2];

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
fn dist2(a: Q, b: Q) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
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

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CatalogTube {
    pub code: String,
    pub source: String,
    pub stock_length_mm: f64,
    pub bends: Vec<CatalogBend>,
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
        if !self.stock_length_mm.is_finite()
            || self.stock_length_mm <= 0.
            || self.stock_length_mm > 2000.
            || self.bends.is_empty()
            || self.bends.len() > 3
        {
            return bad("Invalid catalogue stay stock");
        }
        let mut last = 0.;
        for b in &self.bends {
            if !b.from_tip_mm.is_finite()
                || b.from_tip_mm <= last
                || b.from_tip_mm >= self.stock_length_mm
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
            || self.tip_cut_mm > self.stock_length_mm
            || !self.plane_deg.is_finite()
            || self.plane_deg.abs() > 180.
        {
            return bad("Invalid catalogue stay cut or bend plane");
        }
        Ok(())
    }
    fn label(&self, i: usize) -> String {
        self.bends[i]
            .angle_label
            .clone()
            .unwrap_or_else(|| format!("{}", i + 1))
    }
}

/// The printed shape in its own plane: tip at the origin, tip straight along +x.
struct Shape {
    vertices: Vec<Q>,
    exit: Q,
    tangents: Vec<f64>,
    arc_saving: f64,
}

fn shape(tube: &CatalogTube) -> CoreResult<Shape> {
    let n = tube.bends.len();
    let angles: Vec<f64> = tube
        .bends
        .iter()
        .map(|b| b.angle_deg.to_radians())
        .collect();
    let mut heading = 0.;
    let mut vertices = vec![[tube.bends[0].from_tip_mm, 0.]];
    for k in 1..n {
        heading += f64::from(tube.bends[k - 1].turn) * angles[k - 1];
        let c = heading.cos();
        if c < 0.2 {
            return Err(CoreError::validation("Catalogue stay bends turn too far"));
        }
        let run = (tube.bends[k].from_tip_mm - tube.bends[k - 1].from_tip_mm) / c;
        let last = vertices[k - 1];
        vertices.push([last[0] + run * heading.cos(), last[1] + run * heading.sin()]);
    }
    heading += f64::from(tube.bends[n - 1].turn) * angles[n - 1];
    let tangents: Vec<f64> = tube
        .bends
        .iter()
        .zip(&angles)
        .map(|(b, a)| b.radius_mm * (a / 2.).tan())
        .collect();
    for k in 1..n {
        if dist2(vertices[k], vertices[k - 1]) <= tangents[k] + tangents[k - 1] + 1e-7 {
            return Err(CoreError::validation("Catalogue stay bends overlap"));
        }
    }
    let arc_saving = tube
        .bends
        .iter()
        .zip(&angles)
        .zip(&tangents)
        .map(|((b, a), t)| 2. * t - b.radius_mm * a)
        .sum();
    Ok(Shape {
        vertices,
        exit: [heading.cos(), heading.sin()],
        tangents,
        arc_saving,
    })
}

#[derive(Clone, Copy)]
struct Planar {
    far_run: f64,
    tip_straight: f64,
    far_straight: f64,
    used: f64,
    far_cut: f64,
}

/// Place the tip end at `cut` on the tip axis and close the far straight on a
/// circle of radius `chord` around it: the free far run follows in closed form.
fn planar(s: &Shape, tube: &CatalogTube, cut: f64, chord: f64) -> Option<Planar> {
    let last = *s.vertices.last().unwrap();
    let a = [last[0] - cut, last[1]];
    let b = a[0] * s.exit[0] + a[1] * s.exit[1];
    let disc = b * b - (a[0] * a[0] + a[1] * a[1]) + chord * chord;
    if !disc.is_finite() || disc < 0. {
        return None;
    }
    let far_run = -b + disc.sqrt();
    if far_run <= 0. {
        return None;
    }
    let first = tube.bends[0].from_tip_mm - cut;
    let inner: f64 = s.vertices.windows(2).map(|w| dist2(w[0], w[1])).sum();
    let used = first + inner + far_run - s.arc_saving;
    Some(Planar {
        far_run,
        tip_straight: first - s.tangents[0],
        far_straight: far_run - s.tangents.last().unwrap(),
        used,
        far_cut: tube.stock_length_mm - cut - used,
    })
}

fn geometric(p: &Option<Planar>) -> bool {
    p.is_some_and(|p| p.tip_straight > 1e-6 && p.far_straight > 1e-6)
}
fn stock(p: &Option<Planar>, cut: f64) -> bool {
    geometric(p) && p.is_some_and(|p| cut >= 0. && p.far_cut >= 0.)
}

/// Contiguous tip-cut interval satisfying `ok`, scanned on a fixed grid and
/// refined by bisection. Both engines use the same grid and iteration count.
fn interval(s: &Shape, tube: &CatalogTube, chord: f64, use_stock: bool) -> Option<[f64; 2]> {
    let ok = |cut: f64| {
        let p = planar(s, tube, cut, chord);
        if use_stock {
            stock(&p, cut)
        } else {
            geometric(&p)
        }
    };
    let lo = -tube.stock_length_mm;
    let hi = tube.bends[0].from_tip_mm;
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
    planar: Planar,
    geometric_range: Option<[f64; 2]>,
    stock_range: Option<[f64; 2]>,
}

impl Fit {
    pub fn report(&self) -> Value {
        let p = &self.planar;
        let mut issues = vec![];
        if self.tube.tip_cut_mm < 0. {
            issues.push(json!({"code":"stock_short_tip","amount_mm":-self.tube.tip_cut_mm}));
        }
        if p.far_cut < 0. {
            issues.push(json!({"code":"stock_short_far","amount_mm":-p.far_cut}));
        }
        json!({
            "code": self.tube.code,
            "source": self.tube.source,
            "stock_length_mm": self.tube.stock_length_mm,
            "tip_cut_mm": self.tube.tip_cut_mm,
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
        })
    }
}

/// Valid tip cuts for a tube between two end points, without a document.
pub fn ranges(
    tube: &CatalogTube,
    start: P,
    end: P,
) -> CoreResult<(Option<[f64; 2]>, Option<[f64; 2]>)> {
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
    let p = planar(&s, tube, cut, chord)
        .ok_or_else(|| CoreError::geometry("The catalogue stay shape cannot span this stay"))?;
    if p.tip_straight <= 1e-6 {
        return Err(CoreError::geometry(format!(
            "The dropout-end cut falls inside catalogue bend {}",
            tube.label(0)
        )));
    }
    if p.far_straight <= 1e-6 {
        return Err(CoreError::geometry(format!(
            "The far-end cut falls inside catalogue bend {}",
            tube.label(tube.bends.len() - 1)
        )));
    }
    let e1 = unit(chord_vec)?;
    let out = [0., side, 0.];
    let lateral = unit(sub(out, mul(e1, dot(out, e1))))?;
    let upward = mul(cross(e1, lateral), side);
    let roll = tube.plane_deg.to_radians();
    let e2 = add(mul(lateral, roll.cos()), mul(upward, roll.sin()));
    let last = *s.vertices.last().unwrap();
    let far = [
        last[0] + p.far_run * s.exit[0],
        last[1] + p.far_run * s.exit[1],
    ];
    let w = [far[0] - cut, far[1]];
    let wn = w[0].hypot(w[1]);
    let w = [w[0] / wn, w[1] / wn];
    let place = |q: Q| {
        let d = [q[0] - cut, q[1]];
        add(
            add(end, mul(e1, d[0] * w[0] + d[1] * w[1])),
            mul(e2, -d[0] * w[1] + d[1] * w[0]),
        )
    };
    let span = end[0] - start[0];
    if span.abs() < 1. {
        return Err(CoreError::geometry(
            "A catalogue stay needs a longitudinal chord",
        ));
    }
    let mut bends = vec![];
    for k in (0..tube.bends.len()).rev() {
        let point = place(s.vertices[k]);
        let fraction = (point[0] - start[0]) / span;
        let base = add(start, mul(sub(end, start), fraction));
        bends.push(Bend {
            fraction,
            offset_y_mm: point[1] - base[1],
            offset_z_mm: point[2] - base[2],
            radius_mm: tube.bends[k].radius_mm,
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
        planar: p,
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
            stock_length_mm: 560.,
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
