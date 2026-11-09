//! Generic study tubing; dimensions and stock stations are millimetres.
use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f64::consts::PI;

type P = [f64; 3];
fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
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
fn norm(a: P) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: P) -> CoreResult<P> {
    let n = norm(a);
    if n < 1e-8 {
        Err(CoreError::geometry("Degenerate tubing path"))
    } else {
        Ok(mul(a, 1. / n))
    }
}
fn invalid<T>(message: &str) -> CoreResult<T> {
    Err(CoreError::validation(message))
}
fn invalid_geometry<T>(message: &str) -> CoreResult<T> {
    Err(CoreError::geometry(message))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Station {
    pub s_mm: f64,
    pub kind: String,
    pub width_mm: f64,
    pub height_mm: f64,
    pub wall_mm: f64,
    #[serde(default)]
    pub corner_radius_mm: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bend {
    pub fraction: f64,
    pub offset_mm: f64,
    pub radius_mm: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TubeOverride {
    pub stock_length_mm: f64,
    #[serde(default)]
    pub trim_start_mm: f64,
    #[serde(default)]
    pub reverse: bool,
    #[serde(default)]
    pub roll_deg: f64,
    pub source: String,
    pub stations: Vec<Station>,
    #[serde(default)]
    pub bends: Vec<Bend>,
}
impl TubeOverride {
    pub fn validate(&self) -> CoreResult<()> {
        if !(self.stock_length_mm > 0. && self.stock_length_mm <= 5000.) {
            return invalid("Invalid tube stock");
        }
        if !self.trim_start_mm.is_finite()
            || self.trim_start_mm < 0.
            || !self.roll_deg.is_finite()
            || self.roll_deg.abs() > 180.
            || self.source.trim().is_empty()
            || self.source.len() > 500
            || !(2..=16).contains(&self.stations.len())
            || self.bends.len() > 3
        {
            return invalid("Invalid tube stock");
        }
        if self.stations[0].s_mm != 0.
            || self.stations.last().unwrap().s_mm != self.stock_length_mm
            || self.stations.windows(2).any(|w| w[0].s_mm >= w[1].s_mm)
        {
            return invalid("Stations must cover stock in strictly increasing order");
        }
        if self.stations[0].kind == "rectangular"
            && self
                .stations
                .iter()
                .any(|s| (s.corner_radius_mm > 0.) != (self.stations[0].corner_radius_mm > 0.))
        {
            return invalid("Rectangle corner topology must remain consistent along the stock");
        }
        for s in &self.stations {
            if ![
                s.s_mm,
                s.width_mm,
                s.height_mm,
                s.wall_mm,
                s.corner_radius_mm,
            ]
            .iter()
            .all(|x| x.is_finite())
                || s.s_mm < 0.
                || s.width_mm <= 0.
                || s.width_mm > 200.
                || s.height_mm <= 0.
                || s.height_mm > 200.
                || s.wall_mm <= 0.
                || 2. * s.wall_mm >= s.width_mm.min(s.height_mm)
                || s.corner_radius_mm < 0.
                || (s.corner_radius_mm > 0.
                    && s.corner_radius_mm >= s.width_mm.min(s.height_mm) / 2. - 1e-8)
                || !["round", "oval", "rectangular", "aero"].contains(&s.kind.as_str())
                || s.kind != self.stations[0].kind
                || (s.kind == "round" && (s.width_mm - s.height_mm).abs() > 1e-9)
                || (s.kind == "aero" && s.height_mm <= s.width_mm + 0.1)
                || (s.kind != "rectangular" && s.corner_radius_mm != 0.)
            {
                return invalid("Invalid tube section");
            }
        }
        if self.bends.iter().any(|b| {
            !b.fraction.is_finite()
                || b.fraction <= 0.
                || b.fraction >= 1.
                || !b.offset_mm.is_finite()
                || b.offset_mm.abs() > 200.
                || !b.radius_mm.is_finite()
                || b.radius_mm <= 0.
                || b.radius_mm > 2000.
        }) || self
            .bends
            .windows(2)
            .any(|w| w[0].fraction >= w[1].fraction)
        {
            return invalid("Invalid or unordered bends");
        }
        Ok(())
    }
}
#[derive(Clone)]
struct Segment {
    start: P,
    end: P,
    s0: f64,
    s1: f64,
    center: Option<P>,
    axis: P,
    radius: f64,
    angle: f64,
}
fn at(seg: &[Segment], s: f64) -> CoreResult<(P, P)> {
    let x = seg
        .iter()
        .find(|p| s <= p.s1 + 1e-9)
        .unwrap_or_else(|| seg.last().unwrap());
    let f = ((s - x.s0) / (x.s1 - x.s0)).clamp(0., 1.);
    if let Some(c) = x.center {
        let r = sub(x.start, c);
        let a = x.angle * f;
        let rr = add(mul(r, a.cos()), mul(cross(x.axis, r), a.sin()));
        Ok((add(c, rr), unit(cross(x.axis, rr))?))
    } else {
        Ok((
            add(x.start, mul(sub(x.end, x.start), f)),
            unit(sub(x.end, x.start))?,
        ))
    }
}
fn path(start: P, end: P, bends: &[Bend]) -> CoreResult<(Vec<P>, Vec<Segment>, f64)> {
    let direction = unit(sub(end, start))?;
    let transverse = unit([direction[2], 0., -direction[0]])?;
    let chord = sub(end, start);
    let mut points = vec![start];
    for b in bends {
        points.push(add(
            add(start, mul(chord, b.fraction)),
            mul(transverse, b.offset_mm),
        ));
    }
    points.push(end);
    let dirs: Vec<P> = points
        .windows(2)
        .map(|w| unit(sub(w[1], w[0])))
        .collect::<CoreResult<_>>()?;
    let mut fs = Vec::new();
    for (i, b) in bends.iter().enumerate() {
        let a = dirs[i];
        let c = dirs[i + 1];
        let axis = cross(a, c);
        let sine = norm(axis);
        if sine < 1e-8 {
            return invalid_geometry("Bend has no definable turning angle");
        }
        let axis = unit(axis)?;
        let angle = sine.atan2(dot(a, c));
        let t = b.radius_mm * (angle / 2.).tan();
        if !t.is_finite() {
            return invalid_geometry("Invalid bend angle");
        }
        let entry = sub(points[i + 1], mul(a, t));
        let exit = add(points[i + 1], mul(c, t));
        let center = add(entry, mul(cross(axis, a), b.radius_mm));
        fs.push((entry, exit, center, axis, angle, t));
    }
    for (i, w) in points.windows(2).enumerate() {
        let before = if i > 0 { fs[i - 1].5 } else { 0. };
        let after = if i < fs.len() { fs[i].5 } else { 0. };
        if before + after >= norm(sub(w[1], w[0])) - 1e-7 {
            return invalid_geometry("Bends overlap or leave no tangent length");
        }
    }
    let mut segments = vec![];
    let mut s = 0.;
    let mut cursor = start;
    for (i, (entry, exit, center, axis, angle, _)) in fs.iter().enumerate() {
        let l = norm(sub(*entry, cursor));
        segments.push(Segment {
            start: cursor,
            end: *entry,
            s0: s,
            s1: s + l,
            center: None,
            axis: [0.; 3],
            radius: 0.,
            angle: 0.,
        });
        s += l;
        let l = bends[i].radius_mm * angle;
        segments.push(Segment {
            start: *entry,
            end: *exit,
            s0: s,
            s1: s + l,
            center: Some(*center),
            axis: *axis,
            radius: bends[i].radius_mm,
            angle: *angle,
        });
        s += l;
        cursor = *exit;
    }
    let l = norm(sub(end, cursor));
    segments.push(Segment {
        start: cursor,
        end,
        s0: s,
        s1: s + l,
        center: None,
        axis: [0.; 3],
        radius: 0.,
        angle: 0.,
    });
    s += l;
    Ok((points, segments, s))
}

type Q = [f64; 2];
fn rounded(x: f64, y: f64, r: f64) -> Vec<Q> {
    if r < 1e-9 {
        return vec![[x, y], [-x, y], [-x, -y], [x, -y]];
    }
    let mut p = vec![];
    for (cx, cy, base) in [
        (x - r, y - r, 0.),
        (-x + r, y - r, 90.),
        (-x + r, -y + r, 180.),
        (x - r, -y + r, 270.),
    ] {
        for j in 0..8 {
            let a = (base + 90. * j as f64 / 8.) * PI / 180.;
            p.push([cx + r * a.cos(), cy + r * a.sin()]);
        }
    }
    p
}
fn teardrop(width: f64, height: f64, wall: f64) -> (Vec<Q>, Vec<Q>, f64, f64, Value) {
    let r = width / 2.;
    let center = -height / 2. + r;
    let d = height - r;
    let ratio = r / d;
    let q = r * ratio;
    let x = r * (1. - ratio * ratio).sqrt();
    let theta = q.atan2(x);
    let start = PI - theta;
    let sweep = PI + 2. * theta;
    let scale = (r - wall) / r;
    let outline = |radius: f64| {
        let mut out: Vec<Q> = (0..=30)
            .map(|i| {
                let a = start + sweep * i as f64 / 30.;
                [radius * a.cos(), center + radius * a.sin()]
            })
            .collect();
        out.push([0., center + d * radius / r]);
        out
    };
    let outer_area = PI * r * r - r * r * ratio.acos() + q * x + x * (d - q);
    let section_area = outer_area * (1. - scale * scale);
    let relative_moment = -2. * x.powi(3) / 3. + x * (d - q) * (2. * q + d) / 3.;
    let moment = center * section_area + relative_moment * (1. - scale.powi(3));
    let profile = |radius: f64| json!({"center":[0.,center],"start":[-x*radius/r,center+q*radius/r],"end":[x*radius/r,center+q*radius/r],"sweep_deg":sweep.to_degrees(),"tip":[0.,center+d*radius/r]});
    (
        outline(r),
        outline(r - wall),
        section_area,
        moment,
        json!({"outer":profile(r),"inner":profile(r-wall)}),
    )
}
fn contour(
    kind: &str,
    width: f64,
    height: f64,
    wall: f64,
    corner: f64,
) -> CoreResult<(Vec<Q>, Vec<Q>, f64)> {
    let (a, b) = (width / 2., height / 2.);
    if kind == "round" || kind == "oval" {
        let mut outer = vec![];
        let mut inner = vec![];
        for i in 0..32 {
            let t = 2. * PI * i as f64 / 32.;
            outer.push([a * t.cos(), b * t.sin()]);
            inner.push([(a - wall) * t.cos(), (b - wall) * t.sin()]);
        }
        Ok((outer, inner, PI * (a * b - (a - wall) * (b - wall))))
    } else if kind == "aero" {
        let (outer, inner, aa, _, _) = teardrop(width, height, wall);
        Ok((outer, inner, aa))
    } else {
        let outer = rounded(a, b, corner);
        let inner = rounded(a - wall, b - wall, (corner - wall).max(0.));
        if outer.len() != inner.len() {
            return invalid_geometry(
                "Inner corner topology changes; increase corner radius or use sharp corners",
            );
        }
        let inner_corner = (corner - wall).max(0.);
        let aa = width * height
            - (4. - PI) * corner.powi(2)
            - ((width - 2. * wall) * (height - 2. * wall) - (4. - PI) * inner_corner.powi(2));
        Ok((outer, inner, aa))
    }
}
struct Evaluated {
    value: Value,
    area: f64,
    moment: Q,
    tangent: P,
    u: P,
    v: P,
}
// Minimum support-function gap of two concentric axis-reduced ellipses.
fn elliptic_wall_minimum(width: f64, height: f64, wall: f64) -> f64 {
    let (a, b) = (width.max(height) / 2., width.min(height) / 2.);
    if a == b {
        return wall;
    }
    let total = a + b;
    let t =
        ((2. * b * total - wall * (a + 3. * b)) / (2. * total * (total - 2. * wall))).clamp(0., 1.);
    let outer = (b * b + (a * a - b * b) * t).sqrt();
    let inner = ((b - wall).powi(2) + ((a - wall).powi(2) - (b - wall).powi(2)) * t).sqrt();
    (wall * (2. * b - wall) + 2. * wall * (a - b) * t) / (outer + inner)
}

fn evaluate(stock: &TubeOverride, seg: &[Segment], s: f64) -> CoreResult<Evaluated> {
    let physical = stock.trim_start_mm + s;
    let original = if stock.reverse {
        stock.stock_length_mm - physical
    } else {
        physical
    };
    let i = (0..stock.stations.len() - 1)
        .find(|&i| original <= stock.stations[i + 1].s_mm)
        .unwrap_or(stock.stations.len() - 2);
    let (a, b) = (&stock.stations[i], &stock.stations[i + 1]);
    let t = (original - a.s_mm) / (b.s_mm - a.s_mm);
    let width = a.width_mm + (b.width_mm - a.width_mm) * t;
    let height = a.height_mm + (b.height_mm - a.height_mm) * t;
    let wall = a.wall_mm + (b.wall_mm - a.wall_mm) * t;
    let corner = a.corner_radius_mm + (b.corner_radius_mm - a.corner_radius_mm) * t;
    let (outer, inner, area) = contour(&a.kind, width, height, wall, corner)?;
    let moment = if a.kind == "aero" {
        [0., teardrop(width, height, wall).3]
    } else {
        [0., 0.]
    };
    let (origin, tangent) = at(seg, s)?;
    let u = [0., 1., 0.];
    let v = cross(tangent, u);
    let roll = stock.roll_deg.to_radians();
    let ur = add(mul(u, roll.cos()), mul(v, roll.sin()));
    let vr = add(mul(v, roll.cos()), mul(u, -roll.sin()));
    let wall_bound = if a.kind == "round" || a.kind == "oval" {
        wall * (width.min(height) - wall) / (width.max(height) - wall)
    } else {
        wall
    };
    let outline_bound = if a.kind == "rectangular" {
        corner * (1. - (PI / 32.).cos())
    } else if a.kind == "aero" {
        let r = width / 2.;
        let d = height - r;
        let q = r * r / d;
        let theta = q.atan2((r * r - q * q).sqrt());
        r * (1. - ((PI + 2. * theta) / 60.).cos())
    } else {
        width.max(height) / 2. * (1. - (PI / 32.).cos())
    };
    let mut section = json!({"kind":a.kind,"width_mm":width,"height_mm":height,"wall_mm":wall,"corner_radius_mm":corner,"outer":outer,"inner":inner,"area_mm2":area,"minimum_wall_bound_mm":wall_bound,"outer_outline_error_bound_mm":outline_bound});
    let planar = seg
        .iter()
        .all(|segment| segment.start[1] == seg[0].start[1] && segment.end[1] == seg[0].start[1]);
    if (a.kind == "round" || a.kind == "oval") && planar && tangent[1] == 0. {
        section["minimum_wall_exact_mm"] = json!(elliptic_wall_minimum(width, height, wall));
    }
    if a.kind == "aero" {
        section["analytic_profile"] = teardrop(width, height, wall).4;
    }
    let value = json!({"s_mm":s,"stock_s_mm":original,"origin_mm":origin,"tangent":tangent,"axis_u":ur,"axis_v":vr,"section":section});
    Ok(Evaluated {
        value,
        area,
        moment,
        tangent,
        u: ur,
        v: vr,
    })
}
fn unique(mut values: Vec<f64>) -> Vec<f64> {
    values.sort_by(|a, b| a.total_cmp(b));
    values.dedup_by(|a, b| *a == *b);
    values
}
pub(crate) fn end_corner(start: P, end: P, bends: &[Bend]) -> CoreResult<P> {
    let (points, _, _) = path(start, end, bends)?;
    Ok(points[points.len() - 2])
}

pub(crate) fn sample_section(stock: &TubeOverride, start: P, end: P, s: f64) -> CoreResult<Value> {
    let (_, segments, _) = path(start, end, &stock.bends)?;
    Ok(evaluate(stock, &segments, s)?.value)
}

pub(crate) fn terminal_start(stock: &TubeOverride, start: P, end: P) -> CoreResult<P> {
    let (_, segments, _) = path(start, end, &stock.bends)?;
    Ok(segments.last().expect("path always ends in a line").start)
}

// The minor tangent fillet stays in the forward tangent half-plane
// whenever both adjacent guide legs do. The caller has already proved
// that 1 - curvature * offset is positive throughout the outer envelope.
fn continuous_envelope(points: &[P], within_stock: bool) -> Value {
    let start = points[0];
    let chord = sub(points[points.len() - 1], start);
    let reason = if !within_stock {
        Some("cut_extends_past_stock")
    } else if points.iter().any(|point| point[1] != start[1]) {
        Some("non_planar_path")
    } else if points.windows(2).any(|pair| {
        let leg = sub(pair[1], pair[0]);
        dot(leg, chord) <= 1e-10 * norm(leg) * norm(chord)
    }) {
        Some("longitudinal_progress_unproven")
    } else {
        // At fixed normal offset, projected X is strictly increasing in s.
        // At fixed X, the admissible offsets form an interval (end X values
        // are affine in offset). The normal coordinate increases along this
        // interval with derivative 1/(tangent dot chord_direction).
        None
    };
    json!({"status":if reason.is_none() {"separated"} else {"inconclusive"},
        "method":"monotone_planar_sweep","reason":reason})
}

fn minimum_section_wall(stations: &[Value]) -> f64 {
    stations
        .windows(2)
        .map(|pair| {
            let [a, b] = [&pair[0]["section"], &pair[1]["section"]];
            let values = |key: &str| [a[key].as_f64().unwrap(), b[key].as_f64().unwrap()];
            let [w0, w1] = values("wall_mm");
            let wall = w0.min(w1);
            if a["kind"] != "oval" && a["kind"] != "round" {
                return wall;
            }
            // The inner ellipse lies inside the outer ellipse contracted by
            // wall/max_axis, so clearance is at least wall*min_axis/max_axis.
            // Positive width/height are linear here: their ratio is monotone,
            // and the reciprocal branches can only meet at their maximum 1.
            let [x0, x1] = values("width_mm");
            let [y0, y1] = values("height_mm");
            let ratio0 = x0.min(y0) / x0.max(y0);
            let ratio1 = x1.min(y1) / x1.max(y1);
            wall * ratio0.min(ratio1)
        })
        .fold(f64::INFINITY, f64::min)
}

fn stock_cut_bounds(stock: &TubeOverride, length: f64) -> (f64, f64) {
    if stock.reverse {
        (
            stock.stock_length_mm - (stock.trim_start_mm + length),
            stock.stock_length_mm - stock.trim_start_mm,
        )
    } else {
        (stock.trim_start_mm, stock.trim_start_mm + length)
    }
}

fn material_intervals_preserved(stock: &TubeOverride, length: f64, resolved: &[Value]) -> bool {
    let (start, end) = stock_cut_bounds(stock, length);
    let pad = 32. * f64::EPSILON * stock.stock_length_mm;
    // A source knot just outside a rounded endpoint cannot be assumed
    // excluded. The fallback uses the same padding in stock coordinates.
    if stock.stations.iter().any(|station| {
        let s = station.s_mm;
        (start - pad <= s && s < start) || (end < s && s <= end + pad)
    }) {
        return false;
    }
    let original: Vec<_> = std::iter::once(start)
        .chain(
            stock
                .stations
                .iter()
                .map(|station| station.s_mm)
                .filter(|s| start < *s && *s < end),
        )
        .chain(std::iter::once(end))
        .collect();
    if original.len() != resolved.len() {
        return false;
    }
    let intervals = original.windows(2).map(|pair| pair[1] - pair[0]);
    let intervals: Vec<_> = if stock.reverse {
        intervals.rev().collect()
    } else {
        intervals.collect()
    };
    resolved.windows(2).zip(intervals).all(|(pair, source)| {
        // Also detect an interval that survived as a knot but snapped back
        // to the wrong source coordinate when the section was evaluated.
        ["s_mm", "stock_s_mm"].iter().all(|key| {
            let actual = (pair[1][key].as_f64().unwrap() - pair[0][key].as_f64().unwrap()).abs();
            (actual - source).abs() <= source * 1e-8
        })
    })
}

fn cut_has_constant_section(stock: &TubeOverride, length: f64) -> bool {
    let (start, end) = stock_cut_bounds(stock, length);
    stock
        .stations
        .windows(2)
        .filter(|pair| pair[0].s_mm < end && pair[1].s_mm > start)
        .all(|pair| {
            let (a, b) = (&pair[0], &pair[1]);
            a.width_mm == b.width_mm && a.height_mm == b.height_mm && a.wall_mm == b.wall_mm
        })
}

fn inner_semiaxis_change(a: &Station, b: &Station) -> f64 {
    let wall_delta = b.wall_mm - a.wall_mm;
    let u = ((b.width_mm - a.width_mm) / 2. - wall_delta).abs();
    let v = ((b.height_mm - a.height_mm) / 2. - wall_delta).abs();
    u.max(v)
}

fn inner_profile_change(a: &Station, b: &Station) -> f64 {
    let da = (b.width_mm - a.width_mm) / 2.;
    let db = (b.height_mm - a.height_mm) / 2.;
    let dw = b.wall_mm - a.wall_mm;
    if a.kind == "rectangular" {
        let sharp = (da - dw).hypot(db - dw);
        if a.corner_radius_mm == 0. {
            return sharp;
        }
        let dc = b.corner_radius_mm - a.corner_radius_mm;
        // The inner section is a box plus a disk. Bound both branches of
        // max(corner - wall, 0) if the inner corner is rounded.
        return sharp.max((da - dc).hypot(db - dc) + (dc - dw).abs());
    }
    if a.kind == "aero" {
        // Convex hull of an inner disk and a tip. Disk-center motion is
        // bounded by |dr|+|dh|/2. The tip is at center + d*(1-wall/r).
        let center_change = da.abs() + db.abs();
        let min_r = a.width_mm.min(b.width_mm) / 2.;
        let max_d = (a.height_mm - a.width_mm / 2.).max(b.height_mm - b.width_mm / 2.);
        let max_wall = a.wall_mm.max(b.wall_mm);
        let tip_change =
            da.abs() + 2. * db.abs() + (max_d / min_r) * (dw.abs() + (max_wall / min_r) * da.abs());
        return center_change + tip_change.max(da.abs() + dw.abs());
    }
    inner_semiaxis_change(a, b)
}

fn curved_progress(stock: &TubeOverride, points: &[P], extent: f64) -> Option<f64> {
    let chord = unit(sub(*points.last()?, points[0])).ok()?;
    let progress = points.windows(2).try_fold(1.0_f64, |minimum, pair| {
        let tangent = unit(sub(pair[1], pair[0])).ok()?;
        Some(minimum.min(dot(tangent, chord)))
    })?;
    let radius = stock
        .bends
        .iter()
        .map(|bend| bend.radius_mm)
        .fold(f64::INFINITY, f64::min);
    // Subtract before dividing to retain the margin at a tight bend.
    let lambda = (progress - 1e-12) * ((radius - extent) / radius - 32. * f64::EPSILON);
    (progress > 1e-12 && lambda.is_finite() && lambda > 0.).then_some(lambda)
}

fn original_wall_limits(stock: &TubeOverride, length: f64, extent: f64) -> (f64, f64) {
    let (start, end) = stock_cut_bounds(stock, length);
    // Include full source intervals and pad cut comparisons for the few
    // floating-point additions/subtractions used to map either orientation.
    let pad = 32. * f64::EPSILON * stock.stock_length_mm;
    let (mut sectional, mut slope) = (f64::INFINITY, 0.0_f64);
    let ratio = |s: &Station| s.width_mm.min(s.height_mm) / s.width_mm.max(s.height_mm);
    for pair in stock
        .stations
        .windows(2)
        .filter(|p| p[0].s_mm <= end + pad && p[1].s_mm >= start - pad)
    {
        let (a, b) = (&pair[0], &pair[1]);
        let section_ratio = if a.kind == "round" || a.kind == "oval" {
            ratio(a).min(ratio(b))
        } else {
            1.
        };
        sectional = sectional.min(a.wall_mm.min(b.wall_mm) * section_ratio);
        // An absolute margin also covers cancellation in dimension differences.
        let change = inner_profile_change(a, b);
        let upper = if change.is_finite() {
            change * (1. + 64. * f64::EPSILON) + 32. * f64::EPSILON * extent
        } else {
            f64::INFINITY
        };
        slope = slope.max(upper / (b.s_mm - a.s_mm));
    }
    (sectional * (1. - 64. * f64::EPSILON), slope)
}

fn continuous_lateral_wall_bound(
    stock: &TubeOverride,
    length: f64,
    points: &[P],
    extent: f64,
) -> Option<f64> {
    let curved_rate = if stock.bends.is_empty() {
        None
    } else {
        Some(curved_progress(stock, points, extent)?)
    };
    let (sectional, slope) = original_wall_limits(stock, length, extent);
    // λ|s-t| <= 2D and b <= D + L|s-t|. Keep a downward arithmetic margin.
    let divisor = match curved_rate {
        Some(lambda) => 1. + 2. * (slope / lambda),
        None => 1.0_f64.hypot(slope),
    };
    let bound = sectional / divisor;
    (bound.is_normal() && bound > 0.).then_some(bound)
}

fn straight_elliptic_lateral_wall_bound(
    stock: &TubeOverride,
    length: f64,
    sectional_bound: f64,
    exact_section: Option<f64>,
) -> Option<f64> {
    if !stock.bends.is_empty() || !matches!(stock.stations[0].kind.as_str(), "round" | "oval") {
        return None;
    }
    if let Some(gap) = exact_section {
        return Some(gap);
    }
    let (cut_start, cut_end) = stock_cut_bounds(stock, length);
    // Pairing equal azimuths bounds the inner ellipse's displacement by
    // its fastest semiaxis. Use source knots to avoid differencing short,
    // interpolated intervals at a cut boundary.
    let slope = stock
        .stations
        .windows(2)
        .filter(|pair| pair[0].s_mm <= cut_end && pair[1].s_mm >= cut_start)
        .map(|pair| {
            let (a, b) = (&pair[0], &pair[1]);
            inner_semiaxis_change(a, b) / (b.s_mm - a.s_mm)
        })
        .fold(0., f64::max);
    // Minimize hypot(d, max(0, sectional_bound - slope*d)) over d >= 0.
    slope
        .is_finite()
        .then(|| sectional_bound / 1.0_f64.hypot(slope))
}

fn straight_round_lateral_wall(stations: &[Value]) -> Option<f64> {
    let mut outer = Vec::with_capacity(stations.len());
    let mut inner = Vec::with_capacity(stations.len());
    for station in stations {
        let section = &station["section"];
        if section["kind"] != "round" || section["width_mm"] != section["height_mm"] {
            return None;
        }
        let position = station["s_mm"].as_f64()?;
        let radius = section["width_mm"].as_f64()? / 2.;
        outer.push([position, radius, 0.]);
        inner.push([position, radius - section["wall_mm"].as_f64()?, 0.]);
    }

    // Coaxial surfaces attain their closest pair at the same azimuth. In
    // this meridian the disjoint polylines are closest at a vertex of either.
    let mut minimum = f64::INFINITY;
    for (source, target) in [(&outer, &inner), (&inner, &outer)] {
        for &point in source {
            for pair in target.windows(2) {
                let segment = sub(pair[1], pair[0]);
                let offset = sub(point, pair[0]);
                let length = segment[0].hypot(segment[1]);
                let direction = [segment[0] / length, segment[1] / length, 0.];
                let projection = dot(offset, direction).clamp(0., length);
                let delta = sub(offset, mul(direction, projection));
                minimum = minimum.min(delta[0].hypot(delta[1]));
            }
        }
    }
    Some(minimum)
}

pub fn resolve(stock: &TubeOverride, start: P, end: P) -> CoreResult<Value> {
    stock.validate()?;
    let (points, segments, length) = path(start, end, &stock.bends)?;
    if stock.trim_start_mm + length > stock.stock_length_mm + 1e-8 {
        return invalid_geometry("Tube stock is too short for the curved cut");
    }
    let mut max_extent: f64 = 0.;
    for s in &stock.stations {
        let extent = if s.kind == "round" || s.kind == "oval" {
            s.width_mm.max(s.height_mm) / 2.
        } else if s.kind == "rectangular" {
            (s.width_mm / 2. - s.corner_radius_mm).hypot(s.height_mm / 2. - s.corner_radius_mm)
                + s.corner_radius_mm
        } else {
            // The teardrop's rear circle and tip lie inside the disk of radius h/2.
            s.height_mm / 2.
        };
        max_extent = max_extent.max(extent);
    }
    if stock.bends.iter().any(|b| b.radius_mm <= max_extent + 1e-8) {
        return invalid_geometry("Bend radius is too small for section envelope");
    }
    let mut knots = vec![0., length];
    for station in &stock.stations {
        let x = if stock.reverse {
            stock.stock_length_mm - station.s_mm
        } else {
            station.s_mm
        };
        if x > stock.trim_start_mm && x < stock.trim_start_mm + length {
            knots.push(x - stock.trim_start_mm);
        }
    }
    let knots = unique(knots);
    let mut samples = knots.clone();
    samples.push(length / 2.);
    for segment in &segments {
        samples.extend([segment.s0, segment.s1]);
        if segment.center.is_some() {
            let n = ((segment.angle / (5_f64.to_radians())).ceil() as usize).max(2);
            if n > 49 {
                return invalid_geometry("Bend requires more than 50 section planes");
            }
            for i in 1..n {
                samples.push(segment.s0 + (segment.s1 - segment.s0) * i as f64 / n as f64);
            }
        }
    }
    let samples = unique(samples);
    if samples.len() > 150 {
        return invalid_geometry("Tubing requires more than 150 section planes");
    }
    for (i, s) in samples.iter().enumerate() {
        let p = at(&segments, *s)?.0;
        for t in &samples[i + 1..] {
            if t - s > 4. * max_extent && norm(sub(p, at(&segments, *t)?.0)) < 2. * max_extent {
                return invalid_geometry("Tubing centerline envelopes may self-intersect");
            }
        }
    }
    let within_stock = stock.trim_start_mm + length <= stock.stock_length_mm;
    let envelope = continuous_envelope(&points, within_stock);
    let section_values = samples
        .iter()
        .map(|s| Ok(evaluate(stock, &segments, *s)?.value))
        .collect::<CoreResult<Vec<_>>>()?;
    let station_values = knots
        .iter()
        .map(|s| Ok(evaluate(stock, &segments, *s)?.value))
        .collect::<CoreResult<Vec<_>>>()?;
    let section_kind = stock.stations[0].kind.as_str();
    let lost_intervals = within_stock
        && stock.bends.is_empty()
        && matches!(section_kind, "round" | "oval")
        && !material_intervals_preserved(stock, length, &station_values);
    let minimum_wall = if within_stock && envelope["reason"] != "non_planar_path" {
        if lost_intervals {
            let (bound, _) = original_wall_limits(stock, length, max_extent);
            (bound.is_normal() && bound > 0.).then_some(bound)
        } else {
            Some(minimum_section_wall(&station_values))
        }
    } else {
        None
    };
    // Original intervals detect variation even when reversed cut coordinates
    // round two very close material knots to the same resolved station.
    let exact_wall = if within_stock
        && !lost_intervals
        && envelope["reason"] != "non_planar_path"
        && cut_has_constant_section(stock, length)
    {
        let first = &station_values[0]["section"];
        let fields = ["kind", "width_mm", "height_mm", "wall_mm"];
        if first["minimum_wall_exact_mm"].is_number()
            && station_values.iter().all(|station| {
                let section = &station["section"];
                section["minimum_wall_exact_mm"].is_number()
                    && fields.iter().all(|field| section[*field] == first[*field])
            })
        {
            first["minimum_wall_exact_mm"].as_f64()
        } else {
            None
        }
    } else {
        None
    };
    // Extend a separated planar sweep by tangent end rays. Injective
    // normal offsets identify each point's signed distance to the extended
    // centerline. That distance is 1-Lipschitz, so together with the fixed
    // lateral coordinate it bounds cross-station pairs by the section gap.
    let lateral_wall = if !stock.bends.is_empty() && envelope["reason"].is_null() {
        exact_wall
    } else if within_stock && stock.bends.is_empty() && !lost_intervals {
        straight_round_lateral_wall(&station_values)
    } else {
        None
    };
    let lateral_wall_bound = if envelope["reason"].is_null()
        && exact_wall.is_none()
        && (lost_intervals
            || !stock.bends.is_empty()
            || matches!(section_kind, "rectangular" | "aero"))
    {
        continuous_lateral_wall_bound(stock, length, &points, max_extent)
    } else if lateral_wall.is_none() {
        minimum_wall.and_then(|bound| {
            straight_elliptic_lateral_wall_bound(stock, length, bound, exact_wall)
        })
    } else {
        None
    };
    let integrand = |s: f64| -> CoreResult<f64> {
        let item = evaluate(stock, &segments, s)?;
        let x = segments
            .iter()
            .find(|p| s <= p.s1 + 1e-9)
            .unwrap_or_else(|| segments.last().unwrap());
        if x.center.is_none() {
            return Ok(item.area);
        }
        let dt = mul(cross(x.axis, item.tangent), 1. / x.radius);
        Ok(item.area - dot(dt, item.u) * item.moment[0] - dot(dt, item.v) * item.moment[1])
    };
    let mut volume = 0.;
    for w in samples.windows(2) {
        let step = (w[1] - w[0]) / 8.;
        let mut sum = 0.;
        for i in 0..=8 {
            let factor = if i == 0 || i == 8 {
                1.
            } else if i % 2 == 1 {
                4.
            } else {
                2.
            };
            sum += factor * integrand(w[0] + i as f64 * step)?;
        }
        volume += step / 3. * sum;
    }
    let path_values:Vec<Value>=segments.iter().map(|x|{if let Some(c)=x.center{json!({"kind":"arc","start_mm":x.start,"end_mm":x.end,"center_mm":c,"normal":x.axis,"radius_mm":x.radius,"angle_rad":x.angle,"s0_mm":x.s0,"s1_mm":x.s1})}else{json!({"kind":"line","start_mm":x.start,"end_mm":x.end,"s0_mm":x.s0,"s1_mm":x.s1})}}).collect();
    Ok(
        json!({"path":{"points":points,"segments":path_values,"length_mm":length},"stations":station_values,"sections":section_values,"volume_mm3":volume,"volume_method":"composite Simpson integration of section area and curved-centroid Jacobian","volume_error_bound_mm3":null,"trim_start_mm":stock.trim_start_mm,"trim_end_mm":stock.stock_length_mm-stock.trim_start_mm-length,"source":stock.source,"self_intersection_status":"not_certified","continuous_envelope":envelope,"minimum_section_wall_bound_mm":minimum_wall,"minimum_section_wall_exact_mm":exact_wall,"minimum_lateral_wall_mm":lateral_wall,"minimum_lateral_wall_bound_mm":lateral_wall_bound,"warnings":["Generic study section; no vendor or manufacturing qualification.","The continuous envelope result applies to the analytic sweep. The sampled loft is not certified.","Rendered contours and curved loft planes are sampled approximations."]}),
    )
}

#[cfg(test)]
mod wall_minimum_tests {
    use super::elliptic_wall_minimum;

    #[test]
    fn elliptical_gap_agrees_with_independent_numeric_witness() {
        let expected = 0.788_951_576_929_486_4;
        assert!((elliptic_wall_minimum(36., 26., 0.8) - expected).abs() < 1e-12);
        assert!((elliptic_wall_minimum(26., 36., 0.8) - expected).abs() < 1e-12);
        assert_eq!(elliptic_wall_minimum(40., 40., 1.), 1.);
    }
}
