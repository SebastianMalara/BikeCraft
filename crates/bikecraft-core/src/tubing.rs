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
pub struct CentrelineStation {
    /// Fraction of the developed centreline from the start node (0 start,
    /// 0.5 middle, 1 end).
    pub at: f64,
    pub kind: String,
    pub width_mm: f64,
    pub height_mm: f64,
    pub wall_mm: f64,
    #[serde(default)]
    pub corner_radius_mm: f64,
}
/// A simple per-tube material (#181). Densities are nominal assumptions for
/// a mass estimate; carbon is a generic composite tube, not a laminate.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TubeMaterial {
    Steel,
    Aluminium,
    Titanium,
    Carbon,
}
impl TubeMaterial {
    pub fn density_g_cm3(self) -> f64 {
        match self {
            TubeMaterial::Steel => 7.85,
            TubeMaterial::Aluminium => 2.70,
            TubeMaterial::Titanium => 4.51,
            TubeMaterial::Carbon => 1.55,
        }
    }
}
fn is_zero(value: &f64) -> bool {
    *value == 0.
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TubeOverride {
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stock_length_mm: f64,
    #[serde(default)]
    pub trim_start_mm: f64,
    #[serde(default)]
    pub reverse: bool,
    #[serde(default)]
    pub roll_deg: f64,
    pub source: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stations: Vec<Station>,
    /// Sections authored at the start, middle and end nodes and at extra
    /// positions along the developed centreline (#181), instead of stock
    /// stations.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub centreline_stations: Vec<CentrelineStation>,
    #[serde(default)]
    pub bends: Vec<Bend>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<TubeMaterial>,
}
const SECTION_KINDS: [&str; 5] = ["round", "oval", "rectangular", "aero", "d"];
/// Why a station's section cannot be built, in words a user can act on.
fn section_problem(kind: &str, width: f64, height: f64, wall: f64, corner: f64) -> Option<String> {
    let smaller = width.min(height);
    if !invalid_section(kind, width, height, wall, corner) {
        None
    } else if wall > 0. && 2. * wall >= smaller && smaller > 0. && smaller <= 200. {
        Some(format!(
            "a {wall} mm wall leaves no bore in a {smaller} mm section; keep it under {} mm",
            smaller / 2.
        ))
    } else if kind == "aero" && height <= width + 0.1 {
        Some("the chord must exceed the rear diameter by more than 0.1 mm".into())
    } else if corner > 0. && corner >= smaller / 2. - 1e-8 {
        Some(format!(
            "the corner radius must stay under {} mm",
            smaller / 2.
        ))
    } else {
        Some("sizes must be positive and at most 200 mm".into())
    }
}

fn invalid_section(kind: &str, width: f64, height: f64, wall: f64, corner: f64) -> bool {
    ![width, height, wall, corner].iter().all(|x| x.is_finite())
        || width <= 0.
        || width > 200.
        || height <= 0.
        || height > 200.
        || wall <= 0.
        || 2. * wall >= width.min(height)
        || corner < 0.
        || (corner > 0. && corner >= width.min(height) / 2. - 1e-8)
        || !SECTION_KINDS.contains(&kind)
        || (kind == "round" && (width - height).abs() > 1e-9)
        || (kind == "aero" && height <= width + 0.1)
        || (kind != "rectangular" && corner != 0.)
}
impl TubeOverride {
    /// Stations authored along the developed centreline rather than on stock.
    pub fn on_centreline(&self) -> bool {
        !self.centreline_stations.is_empty()
    }
    /// The stock form used by every resolver: centreline stations become a
    /// stock exactly as long as the developed centreline, uncut, unreversed.
    pub(crate) fn effective(&self, length: f64) -> TubeOverride {
        if !self.on_centreline() {
            return self.clone();
        }
        let stations = self
            .centreline_stations
            .iter()
            .map(|c| Station {
                s_mm: if c.at == 1. { length } else { c.at * length },
                kind: c.kind.clone(),
                width_mm: c.width_mm,
                height_mm: c.height_mm,
                wall_mm: c.wall_mm,
                corner_radius_mm: c.corner_radius_mm,
            })
            .collect();
        TubeOverride {
            stock_length_mm: length,
            trim_start_mm: 0.,
            reverse: false,
            roll_deg: self.roll_deg,
            source: self.source.clone(),
            stations,
            centreline_stations: Vec::new(),
            bends: self.bends.clone(),
            material: self.material,
        }
    }
    /// Different shapes and D sections share the radial polygon loft.
    fn radial_loft(&self) -> bool {
        self.stations.iter().any(|s| s.kind == "d")
            || self.centreline_stations.iter().any(|s| s.kind == "d")
            || self.stations.windows(2).any(|w| w[0].kind != w[1].kind)
            || self
                .centreline_stations
                .windows(2)
                .any(|w| w[0].kind != w[1].kind)
    }
    /// Local plane at a developed station, in the same frame used by placement.
    pub fn section_at(&self, start: P, end: P, station: f64) -> CoreResult<Value> {
        self.validate()?;
        let (_, segments, length) = path(start, end, &self.bends)?;
        if !(0.0..=length).contains(&station) {
            return invalid("Section outside the tube");
        }
        Ok(evaluate(&self.effective(length), &segments, station)?.value)
    }

    pub fn validate(&self) -> CoreResult<()> {
        if !self.trim_start_mm.is_finite()
            || self.trim_start_mm < 0.
            || !self.roll_deg.is_finite()
            || self.roll_deg.abs() > 180.
            || self.source.trim().is_empty()
            || self.source.len() > 500
            || self.bends.len() > 3
        {
            return invalid("Invalid tube stock");
        }
        if self.on_centreline() != self.stations.is_empty() {
            return invalid("Give a tube either stock stations or centreline stations");
        }
        if self.on_centreline() {
            let c = &self.centreline_stations;
            if self.stock_length_mm != 0. || self.trim_start_mm != 0. || self.reverse {
                return invalid(
                    "Centreline stations follow the tube itself: remove the stock length, trim and reversal",
                );
            }
            if !(3..=16).contains(&c.len())
                || !c.iter().all(|s| s.at.is_finite())
                || c[0].at != 0.
                || c.last().unwrap().at != 1.
                || !c.iter().any(|s| s.at == 0.5)
                || c.windows(2).any(|w| w[0].at >= w[1].at)
            {
                return invalid(
                    "Centreline stations need the start, middle and end nodes, in increasing order, and at most 13 more",
                );
            }
            if c.iter().all(|s| s.kind == "rectangular")
                && c.iter()
                    .any(|s| (s.corner_radius_mm > 0.) != (c[0].corner_radius_mm > 0.))
            {
                return invalid("Rectangle corner topology must remain consistent along the tube");
            }
            for (index, s) in c.iter().enumerate() {
                if let Some(problem) = section_problem(
                    &s.kind,
                    s.width_mm,
                    s.height_mm,
                    s.wall_mm,
                    s.corner_radius_mm,
                ) {
                    return invalid(&format!(
                        "Invalid tube section at station {}: {problem}",
                        index + 1
                    ));
                }
            }
        } else {
            if !(self.stock_length_mm > 0.
                && self.stock_length_mm <= 5000.
                && (2..=16).contains(&self.stations.len()))
            {
                let mut refused = invalid("Invalid tube stock");
                if !(self.stock_length_mm > 0. && self.stock_length_mm <= 5000.) {
                    refused = refused.map_err(|error| {
                        error
                            .range("stock_length_mm", 0., 5000., false)
                            .half_open(false)
                    });
                }
                return refused;
            }
            if self.stations[0].s_mm != 0.
                || self.stations.last().unwrap().s_mm != self.stock_length_mm
                || self.stations.windows(2).any(|w| w[0].s_mm >= w[1].s_mm)
            {
                return invalid("Stations must cover stock in strictly increasing order");
            }
            if self.stations.iter().all(|s| s.kind == "rectangular")
                && self
                    .stations
                    .iter()
                    .any(|s| (s.corner_radius_mm > 0.) != (self.stations[0].corner_radius_mm > 0.))
            {
                return invalid("Rectangle corner topology must remain consistent along the stock");
            }
            for (index, s) in self.stations.iter().enumerate() {
                if !s.s_mm.is_finite() || s.s_mm < 0. {
                    return invalid("Invalid tube section");
                }
                if let Some(problem) = section_problem(
                    &s.kind,
                    s.width_mm,
                    s.height_mm,
                    s.wall_mm,
                    s.corner_radius_mm,
                ) {
                    return invalid(&format!(
                        "Invalid tube section at station {}: {problem}",
                        index + 1
                    ));
                }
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
impl Station {
    /// Local outlines for a single draft station, before its neighbours
    /// and the tube path are ready to solve.
    pub fn preview(&self) -> CoreResult<Value> {
        let (kind, w, h, t, r) = (
            &self.kind,
            self.width_mm,
            self.height_mm,
            self.wall_mm,
            self.corner_radius_mm,
        );
        if let Some(reason) = section_problem(kind, w, h, t, r) {
            return invalid_geometry(&reason);
        }
        let (outer, inner) = if kind == "d" {
            outlines(self)
        } else {
            let (o, i, _) = contour(kind, w, h, t, r)?;
            (o, i)
        };
        Ok(json!({"outer":outer,"inner":inner}))
    }
}

/// Points on each outline of a blended (mixed-shape) tube plane (#181).
pub const BLEND_POINTS: usize = 128;
/// The steepest outline change allowed across a shape transition.
const BLEND_SLOPE: f64 = 1.;

/// Distance from the section centre to a convex outline along direction
/// (c, s). Every preset contains the centre, so the ray meets it once.
fn ray(kind: &str, width: f64, height: f64, wall: f64, corner: f64, c: f64, s: f64) -> f64 {
    let (a, b) = (width / 2., height / 2.);
    // A D uses the upper half of the oval and the lower half of the box.
    let kind = if kind == "d" {
        if s > 0. {
            "oval"
        } else {
            "rectangular"
        }
    } else {
        kind
    };
    match kind {
        "round" | "oval" => {
            let (a, b) = (a - wall, b - wall);
            a * b / (b * c).hypot(a * s)
        }
        "rectangular" => {
            let (x, y, r) = (a - wall, b - wall, (corner - wall).max(0.));
            let (ca, sa) = (c.abs(), s.abs());
            let flat = if ca < 1e-15 {
                y / sa
            } else if sa < 1e-15 {
                x / ca
            } else {
                (x / ca).min(y / sa)
            };
            if r > 0. && flat * ca > x - r && flat * sa > y - r {
                let (cx, cy) = (x - r, y - r);
                let along = ca * cx + sa * cy;
                along + (along * along - cx * cx - cy * cy + r * r).sqrt()
            } else {
                flat
            }
        }
        _ => {
            // The teardrop: a rear circle and two tangents to the tip, the
            // inner one homothetic about the circle centre (see `teardrop`).
            let r = a;
            let centre = -b + r;
            let d = height - r;
            let ratio = r / d;
            let scale = (r - wall) / r;
            let radius = r - wall;
            let tx = r * (1. - ratio * ratio).sqrt() * scale;
            let ty = centre + r * ratio * scale;
            let tip = centre + d * scale;
            let along = s * centre;
            let hit = along + (along * along - centre * centre + radius * radius).sqrt();
            if hit * s <= ty {
                return hit;
            }
            let side = if c >= 0. { tx } else { -tx };
            let (dx, dy) = (-side, tip - ty);
            // hit * (c, s) = (side, ty) + k * (dx, dy)
            let det = dx * s - c * dy;
            (dx * ty - side * dy) / det
        }
    }
}

/// The outer and inner outlines of one station, sampled from +u
/// counter-clockwise at fixed angles, and the largest radial gap between
/// the exact outer outline and its polygon.
fn sampled(station: &Station) -> (Vec<Q>, Vec<Q>, f64) {
    let (outer, inner) = outlines(station);
    let error = outline_error(station, &outer);
    (outer, inner, error)
}

fn outlines(station: &Station) -> (Vec<Q>, Vec<Q>) {
    let (k, w, h, t, r) = (
        station.kind.as_str(),
        station.width_mm,
        station.height_mm,
        station.wall_mm,
        station.corner_radius_mm,
    );
    let at = |wall: f64, angle: f64| {
        let (s, c) = angle.sin_cos();
        let rho = ray(k, w, h, wall, r, c, s);
        [rho * c, rho * s]
    };
    let step = 2. * PI / BLEND_POINTS as f64;
    let outer: Vec<Q> = (0..BLEND_POINTS).map(|i| at(0., step * i as f64)).collect();
    let inner: Vec<Q> = (0..BLEND_POINTS).map(|i| at(t, step * i as f64)).collect();
    (outer, inner)
}

fn outline_error(station: &Station, outer: &[Q]) -> f64 {
    let (k, w, h, r) = (
        station.kind.as_str(),
        station.width_mm,
        station.height_mm,
        station.corner_radius_mm,
    );
    let step = 2. * PI / BLEND_POINTS as f64;
    // Probe each chord at sub-angles and at the corners of the shape.
    let mut error: f64 = 0.;
    for i in 0..BLEND_POINTS {
        let (p, q) = (outer[i], outer[(i + 1) % BLEND_POINTS]);
        let mut probes: Vec<f64> = (1..8).map(|j| step * (i as f64 + j as f64 / 8.)).collect();
        if matches!(k, "rectangular" | "d") {
            for quadrant in 0..4 {
                let corner = (h / 2.).atan2(w / 2.);
                let angle = [corner, PI - corner, PI + corner, 2. * PI - corner][quadrant];
                if angle > step * i as f64 && angle < step * (i + 1) as f64 {
                    probes.push(angle);
                }
            }
        }
        for angle in probes {
            let (s, c) = angle.sin_cos();
            let exact = ray(k, w, h, 0., r, c, s);
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let det = c * dy - s * dx;
            if det.abs() > 1e-15 {
                let chord = (p[0] * dy - p[1] * dx) / det;
                error = error.max(exact - chord);
            }
        }
    }
    error
}

/// Area and first moments (about u and v) of a counter-clockwise polygon.
fn polygon_area_moment(points: &[Q]) -> (f64, f64, f64) {
    let (mut area, mut mu, mut mv) = (0., 0., 0.);
    for (i, p) in points.iter().enumerate() {
        let q = points[(i + 1) % points.len()];
        let cross = p[0] * q[1] - q[0] * p[1];
        area += cross;
        mu += (p[0] + q[0]) * cross;
        mv += (p[1] + q[1]) * cross;
    }
    (area / 2., mu / 6., mv / 6.)
}

/// The smallest distance between two closed outlines, vertex to edge both
/// ways: the sampled wall of a blended plane.
pub(crate) fn sampled_wall(outer: &[Q], inner: &[Q]) -> f64 {
    // Both outlines are sampled at the same angles; the nearest edge of the
    // other outline lies within a quarter turn of the same index.
    const WINDOW: usize = BLEND_POINTS / 8;
    let n = outer.len();
    let gap = |points: &[Q], outline: &[Q]| {
        let mut best = f64::INFINITY;
        for (index, p) in points.iter().enumerate() {
            for offset in 0..2 * WINDOW {
                let i = (index + n + offset - WINDOW) % n;
                let a = outline[i];
                let b = outline[(i + 1) % n];
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let length = dx * dx + dy * dy;
                let t = if length > 0. {
                    (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0., 1.)
                } else {
                    0.
                };
                best = best.min((p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy));
            }
        }
        best
    };
    gap(outer, inner).min(gap(inner, outer))
}

/// Where a shape changes between two stations, each outline point moves in
/// a straight line between its sampled positions: refuse a change steeper
/// than 45° and an aero bore that no longer contains the centreline.
fn check_blend(stock: &TubeOverride) -> CoreResult<()> {
    for (index, w) in stock.stations.windows(2).enumerate() {
        for station in w {
            if station.kind == "aero" {
                let r = station.width_mm / 2.;
                let centre = -station.height_mm / 2. + r;
                let scale = (r - station.wall_mm) / r;
                let tip = centre + (station.height_mm - r) * scale;
                if tip <= 0. && -centre >= r - station.wall_mm {
                    return invalid_geometry(
                        "An aero section's bore no longer surrounds the tube axis; reduce its wall or its chord to join it to another shape",
                    );
                }
            }
        }
        if w[0].kind == w[1].kind {
            continue;
        }
        let (a, b) = (sampled(&w[0]), sampled(&w[1]));
        let moved =
            a.0.iter()
                .zip(&b.0)
                .chain(a.1.iter().zip(&b.1))
                .map(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1]))
                .fold(0., f64::max);
        let span = w[1].s_mm - w[0].s_mm;
        if moved > BLEND_SLOPE * span {
            return Err(CoreError::geometry(format!(
                "The shape change between stations {} and {} moves the outline {:.1} mm over {:.1} mm; place them at least {:.1} mm apart",
                index + 1,
                index + 2,
                moved,
                span,
                moved / BLEND_SLOPE
            )));
        }
    }
    Ok(())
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
    if stock.radial_loft() {
        return evaluate_blend(stock, seg, s, original, a, b, t, wall);
    }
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
/// The roll-rotated section frame at developed position s.
fn frame(stock: &TubeOverride, seg: &[Segment], s: f64) -> CoreResult<(P, P, P, P)> {
    let (origin, tangent) = at(seg, s)?;
    let u = [0., 1., 0.];
    let v = cross(tangent, u);
    let roll = stock.roll_deg.to_radians();
    let ur = add(mul(u, roll.cos()), mul(v, roll.sin()));
    let vr = add(mul(v, roll.cos()), mul(u, -roll.sin()));
    Ok((origin, tangent, ur, vr))
}

/// A plane of a tube whose shape changes (#181): both outlines move point by
/// point in a straight line between the sampled outlines of the bracketing
/// stations, so the loft between stations is ruled and its sections are the
/// polygons declared here.
#[allow(clippy::too_many_arguments)]
fn evaluate_blend(
    stock: &TubeOverride,
    seg: &[Segment],
    s: f64,
    original: f64,
    a: &Station,
    b: &Station,
    t: f64,
    wall: f64,
) -> CoreResult<Evaluated> {
    let (pa, pb) = (sampled(a), sampled(b));
    let mix = |p: &[Q], q: &[Q]| -> Vec<Q> {
        p.iter()
            .zip(q)
            .map(|(p, q)| [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t])
            .collect()
    };
    let (outer, inner) = (mix(&pa.0, &pb.0), mix(&pa.1, &pb.1));
    let (outer_area, outer_u, outer_v) = polygon_area_moment(&outer);
    let (inner_area, inner_u, inner_v) = polygon_area_moment(&inner);
    let area = outer_area - inner_area;
    let half = |axis: usize| outer.iter().map(|p| p[axis].abs()).fold(0., f64::max);
    let (origin, tangent, ur, vr) = frame(stock, seg, s)?;
    let section = json!({"kind":"blend","from_kind":a.kind,"to_kind":b.kind,"blend":t,
        "width_mm":2.*half(0),"height_mm":2.*half(1),"wall_mm":wall,"corner_radius_mm":0.,
        "outer":outer,"inner":inner,"area_mm2":area,
        "outer_outline_error_bound_mm":pa.2.max(pb.2)});
    let value = json!({"s_mm":s,"stock_s_mm":original,"origin_mm":origin,"tangent":tangent,"axis_u":ur,"axis_v":vr,"section":section});
    Ok(Evaluated {
        value,
        area,
        moment: [outer_u - inner_u, outer_v - inner_v],
        tangent,
        u: ur,
        v: vr,
    })
}

fn unique(mut values: Vec<f64>) -> Vec<f64> {
    values.sort_by(|a, b| a.total_cmp(b));
    // A station at the middle node and the middle sample can differ by an
    // ulp; one plane serves both.
    values.dedup_by(|a, b| (*a - *b).abs() <= 1e-9);
    values
}
pub(crate) fn end_corner(start: P, end: P, bends: &[Bend]) -> CoreResult<P> {
    let (points, _, _) = path(start, end, bends)?;
    Ok(points[points.len() - 2])
}

pub(crate) fn sample_section(stock: &TubeOverride, start: P, end: P, s: f64) -> CoreResult<Value> {
    let (_, segments, length) = path(start, end, &stock.bends)?;
    Ok(evaluate(&stock.effective(length), &segments, s)?.value)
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

pub fn resolve(declared: &TubeOverride, start: P, end: P) -> CoreResult<Value> {
    declared.validate()?;
    let (points, segments, length) = path(start, end, &declared.bends)?;
    let effective = declared.effective(length);
    let stock = &effective;
    let mixed = stock.radial_loft();
    if mixed {
        check_blend(stock)?;
    }
    if stock.trim_start_mm + length > stock.stock_length_mm + 1e-8 {
        return invalid_geometry("Tube stock is too short for the curved cut");
    }
    let mut max_extent: f64 = 0.;
    for s in &stock.stations {
        let extent = if s.kind == "round" || s.kind == "oval" {
            s.width_mm.max(s.height_mm) / 2.
        } else if matches!(s.kind.as_str(), "rectangular" | "d") {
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
    let section_kind = if mixed {
        "blend"
    } else {
        stock.stations[0].kind.as_str()
    };
    let lost_intervals = !mixed
        && within_stock
        && stock.bends.is_empty()
        && matches!(section_kind, "round" | "oval")
        && !material_intervals_preserved(stock, length, &station_values);
    let minimum_wall = if mixed {
        None
    } else if within_stock && envelope["reason"] != "non_planar_path" {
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
    let exact_wall = if !mixed
        && within_stock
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
    let lateral_wall = if mixed {
        None
    } else if !stock.bends.is_empty() && envelope["reason"].is_null() {
        exact_wall
    } else if within_stock && stock.bends.is_empty() && !lost_intervals {
        straight_round_lateral_wall(&station_values)
    } else {
        None
    };
    let lateral_wall_bound = if mixed {
        None
    } else if envelope["reason"].is_null()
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
    // Every window lies on one segment (the samples include the segment
    // ends); take it from the window's middle so the shared end points of a
    // bend are integrated with the bend, or the straight, they belong to.
    let integrand = |s: f64, x: &Segment| -> CoreResult<f64> {
        let item = evaluate(stock, &segments, s)?;
        if x.center.is_none() {
            return Ok(item.area);
        }
        let dt = mul(cross(x.axis, item.tangent), 1. / x.radius);
        Ok(item.area - dot(dt, item.u) * item.moment[0] - dot(dt, item.v) * item.moment[1])
    };
    let mut volume = 0.;
    for w in samples.windows(2) {
        let middle = (w[0] + w[1]) / 2.;
        let x = segments
            .iter()
            .find(|p| middle <= p.s1)
            .unwrap_or_else(|| segments.last().unwrap());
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
            sum += factor * integrand(w[0] + i as f64 * step, x)?;
        }
        volume += step / 3. * sum;
    }
    let path_values:Vec<Value>=segments.iter().map(|x|{if let Some(c)=x.center{json!({"kind":"arc","start_mm":x.start,"end_mm":x.end,"center_mm":c,"normal":x.axis,"radius_mm":x.radius,"angle_rad":x.angle,"s0_mm":x.s0,"s1_mm":x.s1})}else{json!({"kind":"line","start_mm":x.start,"end_mm":x.end,"s0_mm":x.s0,"s1_mm":x.s1})}}).collect();
    let mut station_values = station_values;
    let mut section_values = section_values;
    let mut sampled_minimum = f64::INFINITY;
    if mixed {
        for plane in station_values.iter_mut().chain(section_values.iter_mut()) {
            let section = &mut plane["section"];
            let outline = |key: &str| -> Vec<Q> {
                serde_json::from_value(section[key].clone()).expect("blended outline")
            };
            let wall = sampled_wall(&outline("outer"), &outline("inner"));
            section["minimum_wall_sampled_mm"] = json!(wall);
            sampled_minimum = sampled_minimum.min(wall);
        }
    }
    if declared.on_centreline() {
        // Name the start, middle and end nodes of the authored stations.
        for plane in &mut station_values {
            let at = plane["s_mm"].as_f64().unwrap() / length;
            let node = declared
                .centreline_stations
                .iter()
                .find(|c| (c.at * length - at * length).abs() < 1e-9)
                .map(|c| match c.at {
                    0. => json!("start"),
                    0.5 => json!("middle"),
                    1. => json!("end"),
                    _ => json!("station"),
                });
            plane["at"] = json!(at);
            plane["node"] = node.unwrap_or(Value::Null);
        }
    }
    let join = join_report(stock, length);
    let mut out = json!({"path":{"points":points,"segments":path_values,"length_mm":length},"stations":station_values,"sections":section_values,"volume_mm3":volume,"volume_method":"composite Simpson integration of section area and curved-centroid Jacobian","volume_error_bound_mm3":null,"trim_start_mm":stock.trim_start_mm,"trim_end_mm":stock.stock_length_mm-stock.trim_start_mm-length,"source":stock.source,"self_intersection_status":"not_certified","continuous_envelope":envelope,"minimum_section_wall_bound_mm":minimum_wall,"minimum_section_wall_exact_mm":exact_wall,"minimum_lateral_wall_mm":lateral_wall,"minimum_lateral_wall_bound_mm":lateral_wall_bound,"warnings":["Generic study section; no vendor or manufacturing qualification.","The continuous envelope result applies to the analytic sweep. The sampled loft is not certified.","Rendered contours and curved loft planes are sampled approximations."]});
    out["join"] = join;
    out["station_reference"] = json!(if declared.on_centreline() {
        "centreline"
    } else {
        "stock"
    });
    if mixed {
        out["minimum_section_wall_sampled_mm"] = json!(sampled_minimum);
        out["warnings"].as_array_mut().unwrap().push(json!(
            "Shape transitions are lofts between outlines sampled at 128 points; the polygons are the geometry."
        ));
    }
    if let Some(material) = declared.material {
        let density = material.density_g_cm3();
        out["material"] = json!(material);
        out["assumed_density_g_cm3"] = json!(density);
        out["estimated_mass_g"] = json!(volume * density / 1000.);
    }
    Ok(out)
}

/// How the sections join (#181): one constant section is swept; otherwise a
/// loft joins consecutive stations, tapering within one shape and blending
/// point by point between different shapes.
fn join_report(stock: &TubeOverride, length: f64) -> Value {
    let key = |s: &Station| {
        (
            s.kind.clone(),
            s.width_mm,
            s.height_mm,
            s.wall_mm,
            s.corner_radius_mm,
        )
    };
    // The preset a station was authored with: a rectangle with equal sides is a square.
    let shape = |s: &Station| {
        if s.kind == "rectangular" && s.width_mm == s.height_mm {
            "square".to_string()
        } else {
            s.kind.clone()
        }
    };
    let constant = stock.stations.windows(2).all(|w| key(&w[0]) == key(&w[1]));
    let to_cut = |x: f64| {
        let physical = if stock.reverse {
            stock.stock_length_mm - x
        } else {
            x
        } - stock.trim_start_mm;
        (-1e-9..=length + 1e-9)
            .contains(&physical)
            .then_some(physical.clamp(0., length))
    };
    let transitions: Vec<Value> = stock
        .stations
        .windows(2)
        .enumerate()
        .map(|(index, w)| {
            let kind = if key(&w[0]) == key(&w[1]) {
                "constant"
            } else if w[0].kind == w[1].kind {
                "taper"
            } else {
                "blend"
            };
            json!({"from_station":index,"to_station":index+1,"kind":kind,
                "from_shape":shape(&w[0]),"to_shape":shape(&w[1]),
                "from_stock_s_mm":w[0].s_mm,"to_stock_s_mm":w[1].s_mm,
                "from_s_mm":to_cut(w[0].s_mm),"to_s_mm":to_cut(w[1].s_mm)})
        })
        .collect();
    json!({"mode":if constant {"sweep"} else {"loft"},"transitions":transitions})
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

#[cfg(test)]
mod authored_section_tests {
    use super::*;

    fn station(s_mm: f64, kind: &str, width: f64, height: f64, wall: f64, corner: f64) -> Station {
        Station {
            s_mm,
            kind: kind.into(),
            width_mm: width,
            height_mm: height,
            wall_mm: wall,
            corner_radius_mm: corner,
        }
    }

    #[test]
    fn rays_meet_the_exact_contours() {
        // Every vertex of the exact contours lies on the ray outline.
        for (kind, w, h, wall, corner) in [
            ("oval", 30., 18., 1., 0.),
            ("rectangular", 40., 24., 1.2, 4.),
            ("rectangular", 40., 24., 1.2, 0.),
            ("aero", 22., 48., 0.9, 0.),
        ] {
            let (outer, inner, _) = contour(kind, w, h, wall, corner).unwrap();
            for (points, t) in [(outer, 0.), (inner, wall)] {
                for p in points {
                    let rho = p[0].hypot(p[1]);
                    let hit = ray(kind, w, h, t, corner, p[0] / rho, p[1] / rho);
                    assert!((hit - rho).abs() < 1e-9, "{kind} {t}: {hit} vs {rho}");
                }
            }
        }
    }

    #[test]
    fn a_round_to_aero_blend_is_ruled_and_exactly_integrated() {
        let stock = TubeOverride {
            stock_length_mm: 0.,
            trim_start_mm: 0.,
            reverse: false,
            roll_deg: 0.,
            source: "test".into(),
            stations: vec![],
            centreline_stations: [
                (0., "round", 32., 32.),
                (0.5, "oval", 30., 40.),
                (1., "aero", 24., 48.),
            ]
            .map(|(at, kind, w, h)| CentrelineStation {
                at,
                kind: kind.into(),
                width_mm: w,
                height_mm: h,
                wall_mm: 1.,
                corner_radius_mm: 0.,
            })
            .to_vec(),
            bends: vec![],
            material: Some(TubeMaterial::Titanium),
        };
        let out = resolve(&stock, [0., 0., 0.], [500., 0., 0.]).unwrap();
        assert_eq!(out["join"]["mode"], "loft");
        assert_eq!(out["join"]["transitions"][1]["kind"], "blend");
        assert_eq!(out["station_reference"], "centreline");
        let nodes: Vec<_> = out["stations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["node"].clone())
            .collect();
        assert_eq!(nodes, [json!("start"), json!("middle"), json!("end")]);
        // The volume of a ruled loft between parallel polygons is the
        // prismatoid formula on each interval.
        let effective = stock.effective(500.);
        let area = |s: &Station| {
            let (o, i) = outlines(s);
            polygon_area_moment(&o).0 - polygon_area_moment(&i).0
        };
        let mid = |a: &Station, b: &Station| {
            let ((oa, ia), (ob, ib)) = (outlines(a), outlines(b));
            let m = |p: &[Q], q: &[Q]| -> Vec<Q> {
                p.iter()
                    .zip(q)
                    .map(|(p, q)| [(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.])
                    .collect()
            };
            polygon_area_moment(&m(&oa, &ob)).0 - polygon_area_moment(&m(&ia, &ib)).0
        };
        let st = &effective.stations;
        let expected: f64 = st
            .windows(2)
            .map(|w| {
                (w[1].s_mm - w[0].s_mm) / 6. * (area(&w[0]) + 4. * mid(&w[0], &w[1]) + area(&w[1]))
            })
            .sum();
        let volume = out["volume_mm3"].as_f64().unwrap();
        assert!(
            (volume - expected).abs() < 1e-9 * expected,
            "{volume} {expected}"
        );
        assert!((out["estimated_mass_g"].as_f64().unwrap() - volume * 4.51 / 1000.).abs() < 1e-9);
        let wall = out["minimum_section_wall_sampled_mm"].as_f64().unwrap();
        assert!(wall > 0.9 && wall <= 1. + 1e-9, "{wall}");
    }

    #[test]
    fn an_abrupt_shape_change_is_refused_with_the_distance_needed() {
        let stock = TubeOverride {
            stock_length_mm: 100.,
            trim_start_mm: 0.,
            reverse: false,
            roll_deg: 0.,
            source: "test".into(),
            stations: vec![
                station(0., "round", 30., 30., 1., 0.),
                station(5., "rectangular", 60., 20., 1., 2.),
                station(100., "rectangular", 60., 20., 1., 2.),
            ],
            centreline_stations: vec![],
            bends: vec![],
            material: None,
        };
        let error = resolve(&stock, [0., 0., 0.], [100., 0., 0.])
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("between stations 1 and 2") && error.contains("apart"),
            "{error}"
        );
    }

    #[test]
    fn centreline_stations_require_the_three_nodes() {
        let mut stock = TubeOverride {
            stock_length_mm: 0.,
            trim_start_mm: 0.,
            reverse: false,
            roll_deg: 0.,
            source: "test".into(),
            stations: vec![],
            centreline_stations: [0., 1.]
                .map(|at| CentrelineStation {
                    at,
                    kind: "round".into(),
                    width_mm: 30.,
                    height_mm: 30.,
                    wall_mm: 1.,
                    corner_radius_mm: 0.,
                })
                .to_vec(),
            bends: vec![],
            material: None,
        };
        assert!(stock.validate().is_err());
        let middle = CentrelineStation {
            at: 0.5,
            ..stock.centreline_stations[0].clone()
        };
        stock.centreline_stations.insert(1, middle);
        stock.validate().unwrap();
        stock.stock_length_mm = 400.;
        assert!(stock.validate().is_err());
    }
}
