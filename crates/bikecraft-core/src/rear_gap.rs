//! Planar clearance for nominal seat-tube outlines.
use crate::{models::FrameSpec, tubing};
use serde_json::{json, Value};
use std::f64::consts::{PI, TAU};

type P = [f64; 2];
// For each side, the support is the norm of a two-component vector.
type Supports = [P; 2];
const OUTLINE_TOLERANCE_MM: f64 = 0.01;
const MAX_OUTLINE_EDGES: usize = 1024;
fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k]
}
fn lerp(a: P, b: P, t: f64) -> P {
    add(mul(a, 1. - t), mul(b, t))
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn norm(a: P) -> f64 {
    dot(a, a).sqrt()
}
fn pt(v: &Value) -> P {
    [v[0].as_f64().unwrap(), v[2].as_f64().unwrap()]
}
fn angle(v: P) -> f64 {
    v[1].atan2(v[0])
}
fn on_arc(a: f64, start: f64, sweep: f64) -> bool {
    if sweep >= 0. {
        (a - start).rem_euclid(TAU) <= sweep + 1e-12
    } else {
        (start - a).rem_euclid(TAU) <= -sweep + 1e-12
    }
}
#[derive(Clone)]
enum Edge {
    Line(P, P),
    Arc {
        center: P,
        r: f64,
        start: f64,
        sweep: f64,
    },
}
impl Edge {
    fn endpoints(&self) -> (P, P) {
        match *self {
            Self::Line(a, b) => (a, b),
            Self::Arc {
                center,
                r,
                start,
                sweep,
            } => (
                add(center, [r * start.cos(), r * start.sin()]),
                add(
                    center,
                    [r * (start + sweep).cos(), r * (start + sweep).sin()],
                ),
            ),
        }
    }
    fn nearest(&self, p: P) -> P {
        match *self {
            Self::Line(a, b) => {
                let d = sub(b, a);
                let squared = dot(d, d);
                if squared == 0. {
                    return a;
                }
                add(a, mul(d, (dot(sub(p, a), d) / squared).clamp(0., 1.)))
            }
            Self::Arc {
                center,
                r,
                start,
                sweep,
            } => {
                let d = sub(p, center);
                let a = angle(d);
                if norm(d) > 1e-12 && on_arc(a, start, sweep) {
                    add(center, mul(d, r / norm(d)))
                } else {
                    let (u, v) = self.endpoints();
                    if norm(sub(p, u)) <= norm(sub(p, v)) {
                        u
                    } else {
                        v
                    }
                }
            }
        }
    }
    fn min_x(&self) -> f64 {
        let (a, b) = self.endpoints();
        let mut x = a[0].min(b[0]);
        if let Self::Arc {
            center,
            r,
            start,
            sweep,
        } = *self
        {
            if on_arc(PI, start, sweep) {
                x = x.min(center[0] - r)
            }
        }
        x
    }
}
// The rear axle is constrained to one line at the chosen height above ground.
struct AxleLine {
    normal: P,
    tangent: P,
    level: f64,
    parameters: Vec<f64>,
    coincident_offset: bool,
}

impl AxleLine {
    fn point(&self, along: f64) -> P {
        add(mul(self.normal, self.level), mul(self.tangent, along))
    }

    fn intersect_circle(&mut self, center: P, radius: f64) {
        let offset = (dot(center, self.normal) - self.level).abs();
        if offset <= radius + 1e-10 {
            let span = ((radius - offset).max(0.) * (radius + offset)).sqrt();
            let along = dot(center, self.tangent);
            self.parameters.extend([along - span, along + span]);
        }
    }

    fn intersect_line(&mut self, normal: P, level: f64) {
        let denominator = dot(normal, self.tangent);
        let difference = level - self.level * dot(normal, self.normal);
        if denominator.abs() > 1e-12 {
            self.parameters.push(difference / denominator);
        } else if difference.abs() <= 1e-9 {
            self.coincident_offset = true;
        }
    }

    fn intersect_edge_offset(&mut self, edge: &Edge, distance: f64) {
        let (a, b) = edge.endpoints();
        // Endpoints are candidates where the orthogonal projection leaves a finite edge.
        for point in [a, b] {
            self.intersect_circle(point, distance);
        }
        match *edge {
            Edge::Line(_, _) => {
                let [x, z] = sub(b, a);
                let length = x.hypot(z);
                if length == 0. {
                    return;
                }
                let normal = mul([-z, x], 1. / length);
                let level = dot(a, normal);
                self.intersect_line(normal, level - distance);
                self.intersect_line(normal, level + distance);
            }
            Edge::Arc { center, r, .. } => {
                self.intersect_circle(center, r + distance);
                if r >= distance {
                    self.intersect_circle(center, r - distance);
                }
            }
        }
    }
}
struct Outline {
    edges: Vec<Edge>,
    left: f64,
    bb: f64,
    tire: f64,
    error_bound: f64,
}
impl Outline {
    fn new(spec: &FrameSpec, edges: Vec<Edge>, error_bound: f64) -> Self {
        let bb = spec.bb_od / 2.;
        let seat_left = edges.iter().map(Edge::min_x).fold(f64::INFINITY, f64::min);
        Self {
            edges,
            left: (seat_left - error_bound).min(-bb),
            bb,
            tire: spec.rear_bsd / 2. + spec.rear_tire_height,
            error_bound,
        }
    }

    fn nearest(&self, p: P) -> Result<(f64, &'static str, P), &'static str> {
        if p[0] >= self.left - 1e-9 {
            return Err("Rear axle must remain behind the complete seat tube and BB");
        }
        let mut point = [0., 0.];
        let mut dist = f64::INFINITY;
        for edge in &self.edges {
            let q = edge.nearest(p);
            let d = norm(sub(p, q));
            if d < dist {
                dist = d;
                point = q;
            }
        }
        let d = norm(p);
        let bb_dist = d - self.bb;
        let body = if bb_dist < dist {
            dist = bb_dist;
            point = mul(p, self.bb / d);
            "bb_shell"
        } else {
            "seat_tube"
        };
        Ok((dist, body, point))
    }

    fn measure(&self, p: P) -> Result<Value, &'static str> {
        let (dist, body, point) = self.nearest(p)?;
        let tire = add(p, mul(sub(point, p), self.tire / dist));
        let mut result = json!({"status":"available","reason":null,"rear_wheel_gap_mm":dist-self.tire,
            "limiting_body":body,"witness":{"tire_mm":tire,"body_mm":point}});
        if self.error_bound > 0. {
            result["outline_error_bound_mm"] = json!(self.error_bound);
        }
        Ok(result)
    }
}
fn build(spec: &FrameSpec) -> Result<Outline, &'static str> {
    let sa = spec.seat_angle.to_radians();
    let end = [-spec.seat_length * sa.cos(), spec.seat_length * sa.sin()];
    if let Some(stock) = spec.tube_overrides.get("seat_tube") {
        let resolved = tubing::resolve(stock, [0., 0., 0.], [end[0], 0., end[1]])
            .map_err(|_| "Seat tube path cannot be resolved")?;
        let segments = resolved["path"]["segments"].as_array().unwrap();
        let knots = projected_knots(&resolved, stock.roll_deg)?;
        let first = knots[0].1;
        if knots.iter().all(|(_, width)| *width == first) {
            return Ok(Outline::new(
                spec,
                constant_edges(segments, first.map(norm))?,
                0.,
            ));
        }
        let (edges, approximated) = variable_edges(segments, &knots)?;
        let bound = if approximated {
            OUTLINE_TOLERANCE_MM
        } else {
            0.
        };
        return Ok(Outline::new(spec, edges, bound));
    }
    let (segments, radius) = {
        let bend = [
            -spec.seat_bend_height / sa.tan() + spec.seat_bend_offset,
            spec.seat_bend_height,
        ];
        let incoming = mul(bend, 1. / norm(bend));
        let diff = sub(end, bend);
        let outgoing = mul(diff, 1. / norm(diff));
        let cross = incoming[0] * outgoing[1] - incoming[1] * outgoing[0];
        if cross.abs() < 1e-8 {
            (
                vec![json!({"kind":"line","start_mm":[0.,0.,0.],"end_mm":[end[0],0.,end[1]]})],
                spec.seat_od / 2.,
            )
        } else {
            let a = cross.abs().atan2(dot(incoming, outgoing));
            let h = (a / 2.).tan();
            let r = 80_f64.min(0.45 * norm(bend).min(norm(diff)) / h);
            let entry = sub(bend, mul(incoming, r * h));
            let exit = add(bend, mul(outgoing, r * h));
            let sign = cross.signum();
            let c = add(entry, mul([-incoming[1], incoming[0]], sign * r));
            (
                vec![
                    json!({"kind":"line","start_mm":[0.,0.,0.],"end_mm":[entry[0],0.,entry[1]]}),
                    json!({"kind":"arc","start_mm":[entry[0],0.,entry[1]],"end_mm":[exit[0],0.,exit[1]],"center_mm":[c[0],0.,c[1]],"normal":[0.,-sign,0.],"radius_mm":r,"angle_rad":a}),
                    json!({"kind":"line","start_mm":[exit[0],0.,exit[1]],"end_mm":[end[0],0.,end[1]]}),
                ],
                spec.seat_od / 2.,
            )
        }
    };
    Ok(Outline::new(
        spec,
        constant_edges(&segments, [radius; 2])?,
        0.,
    ))
}

fn projected_knots(resolved: &Value, roll_deg: f64) -> Result<Vec<(f64, Supports)>, &'static str> {
    let (sin, cos) = roll_deg.to_radians().sin_cos();
    let stations = resolved["stations"].as_array().unwrap();
    if stations[0]["section"]["kind"] == "aero" {
        return Ok(aero_knots(stations, cos));
    }
    if stations[0]["section"]["kind"] == "blend" {
        // A blended tube (#181) moves each outline point linearly between
        // stations, so its support in a fixed direction stays below the
        // linear interpolation of the station supports.
        return Ok(stations
            .iter()
            .map(|station| {
                let projected = station["section"]["outer"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|q| q[0].as_f64().unwrap() * sin + q[1].as_f64().unwrap() * cos);
                let (low, high) =
                    projected.fold((0_f64, 0_f64), |(lo, hi), x| (lo.max(-x), hi.max(x)));
                (station["s_mm"].as_f64().unwrap(), [[low, 0.], [high, 0.]])
            })
            .collect());
    }
    let (sin, cos) = (sin.abs(), cos.abs());
    stations
        .iter()
        .map(|station| {
            let section = &station["section"];
            let a = section["width_mm"].as_f64().unwrap() / 2.;
            let b = section["height_mm"].as_f64().unwrap() / 2.;
            let width = match section["kind"].as_str().unwrap() {
                "round" => [a, 0.],
                "oval" => [a * sin, b * cos],
                "rectangular" => {
                    let radius = section["corner_radius_mm"].as_f64().unwrap();
                    [(a - radius) * sin + (b - radius) * cos + radius, 0.]
                }
                _ => return Err("Seat tube path cannot be resolved"),
            };
            Ok((station["s_mm"].as_f64().unwrap(), [width; 2]))
        })
        .collect()
}

fn aero_knots(stations: &[Value], cos_roll: f64) -> Vec<(f64, Supports)> {
    // The teardrop is the convex hull of a disc and a tip. Both projected
    // extrema are maxima of affine functions between stock stations.
    let disc_and_tip = |station: &Value| {
        let section = &station["section"];
        let outer = &section["analytic_profile"]["outer"];
        let radius = section["width_mm"].as_f64().unwrap() / 2.;
        let center = outer["center"][1].as_f64().unwrap() * cos_roll;
        let tip = outer["tip"][1].as_f64().unwrap() * cos_roll;
        let side = |sign: f64| [radius + sign * center, sign * tip];
        (station["s_mm"].as_f64().unwrap(), [side(-1.), side(1.)])
    };
    let candidates: Vec<_> = stations.iter().map(disc_and_tip).collect();
    let supports = |sides: Supports| sides.map(|[disc, tip]| [disc.max(tip), 0.]);
    let mut knots = vec![(candidates[0].0, supports(candidates[0].1))];
    let tip_side = usize::from(cos_roll >= 0.);
    for pair in candidates.windows(2) {
        let [(a, first), (b, last)] = [pair[0], pair[1]];
        let delta = |sides: Supports| sides[tip_side][1] - sides[tip_side][0];
        let [lo, hi] = [delta(first), delta(last)];
        if (lo < 0. && hi > 0.) || (hi < 0. && lo > 0.) {
            let t = lo / (lo - hi);
            let s = a + (b - a) * t;
            if a < s && s < b {
                let branches = std::array::from_fn(|side| lerp(first[side], last[side], t));
                knots.push((s, supports(branches)));
            }
        }
        knots.push((b, supports(last)));
    }
    knots
}

// For a rolled ellipse the projected radius is the norm of two linearly
// interpolated semi-axes. The other profiles have piecewise linear supports.
fn variable_edges(
    segments: &[Value],
    knots: &[(f64, Supports)],
) -> Result<(Vec<Edge>, bool), &'static str> {
    let mut edges = Vec::new();
    let mut first = None;
    let mut last = None;
    let mut approximated = false;
    for seg in segments {
        let centerline = path_edge(seg);
        let s0 = seg["s0_mm"].as_f64().unwrap();
        let s1 = seg["s1_mm"].as_f64().unwrap();
        for pair in knots.windows(2) {
            let [(a, wa), (b, wb)] = [pair[0], pair[1]];
            let lo = s0.max(a);
            let hi = s1.min(b);
            if lo >= hi {
                continue;
            }
            let f = [lo, hi].map(|s| (s - s0) / (s1 - s0));
            let [qa, qb]: [Supports; 2] = [lo, hi]
                .map(|s| std::array::from_fn(|side| lerp(wa[side], wb[side], (s - a) / (b - a))));
            let endpoints = [
                offset_pair(&centerline, f[0], qa.map(norm)),
                offset_pair(&centerline, f[1], qb.map(norm)),
            ];
            first.get_or_insert(endpoints[0]);
            last = Some(endpoints[1]);
            if let Edge::Arc {
                center,
                r,
                start,
                sweep,
            } = centerline
            {
                if qa == qb {
                    for (side, sign) in [-1., 1.].into_iter().enumerate() {
                        edges.push(Edge::Arc {
                            center,
                            r: r - sweep.signum() * sign * norm(qa[side]),
                            start: start + sweep * f[0],
                            sweep: sweep * (f[1] - f[0]),
                        });
                    }
                    continue;
                }
            }
            let count = (0..2)
                .map(|side| subdivision_count(&centerline, f, qa[side], qb[side]))
                .max()
                .unwrap();
            // A valid cut ordinarily needs far fewer pieces. Reject an extreme
            // transition instead of reducing the declared accuracy or stalling Studio.
            if count > MAX_OUTLINE_EDGES.saturating_sub(edges.len()) / 2 {
                return Err("Seat tube outline exceeds the rear gap resolution limit");
            }
            approximated |= count > 1
                || matches!(centerline, Edge::Arc { .. })
                || (0..2).any(|side| cross(qa[side], qb[side]) != 0.);
            let mut previous = endpoints[0];
            for i in 1..=count {
                let t = i as f64 / count as f64;
                let widths = std::array::from_fn(|side| norm(lerp(qa[side], qb[side], t)));
                let current = offset_pair(&centerline, f[0] + t * (f[1] - f[0]), widths);
                for side in 0..2 {
                    edges.push(Edge::Line(previous[side], current[side]));
                }
                previous = current;
            }
        }
    }
    for [a, b] in [first, last].into_iter().flatten() {
        edges.push(Edge::Line(a, b));
    }
    Ok((edges, approximated))
}

fn cross(a: P, b: P) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn offset_pair(path: &Edge, t: f64, widths: P) -> [P; 2] {
    match *path {
        Edge::Line(a, b) => {
            let d = sub(b, a);
            let n = mul([-d[1], d[0]], 1. / norm(d));
            let p = add(a, mul(d, t));
            [sub(p, mul(n, widths[0])), add(p, mul(n, widths[1]))]
        }
        Edge::Arc {
            center,
            r,
            start,
            sweep,
        } => {
            let (sin, cos) = (start + sweep * t).sin_cos();
            let sign = sweep.signum();
            [r + sign * widths[0], r - sign * widths[1]]
                .map(|rho| add(center, mul([cos, sin], rho)))
        }
    }
}

fn subdivision_count(path: &Edge, fraction: [f64; 2], a: P, b: P) -> usize {
    // The chord error is at most max |p''| / (8 n²) on a unit interval.
    let area = cross(a, b);
    let delta = sub(b, a);
    let mut second = if area == 0. {
        0.
    } else {
        let closest = lerp(a, b, (-dot(a, delta) / dot(delta, delta)).clamp(0., 1.));
        let min_width = closest[0].hypot(closest[1]);
        (area / min_width).powi(2) / min_width
    };
    if let Edge::Arc { r, sweep, .. } = *path {
        let angle = sweep.abs() * (fraction[1] - fraction[0]);
        second += 2. * norm(delta) * angle + (r + norm(a).max(norm(b))) * angle * angle;
    }
    (second / (8. * OUTLINE_TOLERANCE_MM)).sqrt().ceil().max(1.) as usize
}

fn path_edge(segment: &Value) -> Edge {
    let a = pt(&segment["start_mm"]);
    if segment["kind"] == "line" {
        return Edge::Line(a, pt(&segment["end_mm"]));
    }
    let center = pt(&segment["center_mm"]);
    Edge::Arc {
        center,
        r: segment["radius_mm"].as_f64().unwrap(),
        start: angle(sub(a, center)),
        sweep: -segment["normal"][1].as_f64().unwrap().signum()
            * segment["angle_rad"].as_f64().unwrap(),
    }
}

fn constant_edges(segments: &[Value], widths: P) -> Result<Vec<Edge>, &'static str> {
    let mut edges = Vec::new();
    let mut first = None;
    let mut last = None;
    for seg in segments {
        let centerline = path_edge(seg);
        let a = offset_pair(&centerline, 0., widths);
        let b = offset_pair(&centerline, 1., widths);
        match centerline {
            Edge::Line(_, _) => {
                edges.extend((0..2).map(|side| Edge::Line(a[side], b[side])));
            }
            Edge::Arc {
                center,
                r,
                start,
                sweep,
            } => {
                if r <= widths[0].max(widths[1]) + 1e-8 {
                    return Err("Seat tube bend radius must exceed its radius");
                }
                let sign = sweep.signum();
                let mut radii = [r + sign * widths[0], r - sign * widths[1]];
                radii.sort_by(f64::total_cmp);
                for r in radii {
                    edges.push(Edge::Arc {
                        center,
                        r,
                        start,
                        sweep,
                    });
                }
            }
        }
        first.get_or_insert(a);
        last = Some(b);
    }
    let [a, b] = first.ok_or("Seat tube path cannot be resolved")?;
    edges.push(Edge::Line(a, b));
    let [a, b] = last.unwrap();
    edges.push(Edge::Line(a, b));
    Ok(edges)
}
pub fn measure(spec: &FrameSpec) -> Value {
    let outcome = build(spec).and_then(|o| {
        let x = -(spec.chainstay * spec.chainstay - spec.bb_drop * spec.bb_drop).sqrt();
        o.measure([x, spec.bb_drop])
    });
    outcome.unwrap_or_else(|reason|json!({"status":"unsupported","reason":reason,"rear_wheel_gap_mm":null,"limiting_body":null,"witness":null}))
}
pub fn inverse(spec: &FrameSpec, target: f64) -> Result<f64, &'static str> {
    if !target.is_finite() {
        return Err("Rear wheel gap must be finite");
    }
    if spec.rear_bsd / 2. + spec.rear_tire_height + target <= 0. {
        return Err("Rear wheel gap is outside the supported branch");
    }
    let o = build(spec)?;
    let drop = spec.bb_drop;
    let mut lo = ((200_f64 + 1e-7).powi(2) - drop * drop)
        .max(0.)
        .sqrt()
        .max(-o.left + 1e-7)
        .max(1e-7);
    let mut hi = ((700_f64 - 1e-7).powi(2) - drop * drop).sqrt();
    if lo >= hi {
        return Err("Rear wheel gap has no solution on the supported branch");
    }
    let gap = |h: f64| -> f64 { o.nearest([-h, drop]).unwrap().0 - o.tire };
    if target < gap(lo) - 1e-8 || target > gap(hi) + 1e-8 {
        return Err("Rear wheel gap has no solution on the supported branch");
    }
    for _ in 0..80 {
        let m = (lo + hi) / 2.;
        if gap(m) < target {
            lo = m
        } else {
            hi = m
        }
    }
    Ok(((lo + hi) / 2.).hypot(drop))
}

pub(crate) fn inverse_on_axle_line(
    spec: &FrameSpec,
    target: f64,
    normal: P,
    level: f64,
    front: P,
) -> Result<Vec<P>, &'static str> {
    let outline = build(spec)?;
    let distance = outline.tire + target;
    if !(0. < distance && distance < 700. - outline.bb) {
        return Err("Rear wheel gap is outside the supported branch");
    }
    let tangent = [normal[1], -normal[0]];
    let ahead = dot(front, tangent);
    let mut line = AxleLine {
        normal,
        tangent,
        level,
        parameters: Vec::new(),
        coincident_offset: false,
    };
    line.intersect_circle([0., 0.], outline.bb + distance);
    for edge in &outline.edges {
        line.intersect_edge_offset(edge, distance);
    }
    if line.coincident_offset {
        // An offset segment can lie on the axle line. Partition at the feature
        // intersections and model limits to detect an interval of solutions.
        line.parameters.push(ahead);
        line.intersect_line([1., 0.], outline.left);
        for drop in [-100., 150.] {
            line.intersect_line([0., 1.], drop);
        }
        for chain in [200., 700.] {
            line.intersect_circle([0., 0.], chain);
        }
        line.parameters.sort_by(f64::total_cmp);
        let interiors: Vec<_> = line
            .parameters
            .windows(2)
            .flat_map(|p| {
                let span = p[1] - p[0];
                [p[0] + span / 3., p[1] - span / 3.]
            })
            .collect();
        line.parameters.extend(interiors);
    }
    // Infinite offsets generate extra roots. Keep only solutions of the
    // original finite-outline distance in the same supported rear branch.
    Ok(line
        .parameters
        .iter()
        .filter(|&&t| t.is_finite() && t < ahead)
        .map(|&t| line.point(t))
        .filter(|&p| {
            // Reject extraneous roots outside the chainstay range before measuring.
            norm(p) > 200.
                && norm(p) < 700.
                && outline
                    .nearest(p)
                    .is_ok_and(|(dist, _, _)| (dist - distance).abs() <= 1e-7)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flat_end_and_curved_outline_have_exact_nearest_points() {
        let edge = Edge::Line([0., 0.], [0., 10.]);
        assert_eq!(edge.nearest([-3., -4.]), [0., 0.]);
        let arc = Edge::Arc {
            center: [0., 0.],
            r: 10.,
            start: 0.,
            sweep: PI / 2.,
        };
        let p = arc.nearest([10., 10.]);
        assert!((p[0] - 50_f64.sqrt()).abs() < 1e-10);
        assert!((p[1] - 50_f64.sqrt()).abs() < 1e-10);
        assert_eq!(arc.nearest([-1., -5.]), [10., 0.]);
    }
    #[test]
    fn inverse_round_trip_and_branch_limit() {
        let mut spec = FrameSpec::default();
        let initial = measure(&spec);
        assert_eq!(initial["status"], "available");
        let gap = initial["rear_wheel_gap_mm"].as_f64().unwrap();
        assert!((inverse(&spec, gap).unwrap() - spec.chainstay).abs() < 1e-8);
        assert!(inverse(&spec, -1000.).is_err());
        spec.chainstay = 201.;
        spec.seat_length = 600.;
        spec.seat_angle = 45.;
        assert_eq!(measure(&spec)["status"], "unsupported");
    }
    #[test]
    fn nonlinear_projected_width_respects_its_chord_bound() {
        let path = Edge::Line([0., 0.], [0., 400.]);
        let a = [15., 35.];
        let b = [40., 10.];
        let count = subdivision_count(&path, [0., 1.], a, b);
        assert!(count > 1);
        for i in 0..count {
            let start = i as f64 / count as f64;
            let end = (i + 1) as f64 / count as f64;
            let chord = Edge::Line(
                offset_pair(&path, start, [norm(lerp(a, b, start)); 2])[0],
                offset_pair(&path, end, [norm(lerp(a, b, end)); 2])[0],
            );
            for j in 1..10 {
                let t = start + (end - start) * j as f64 / 10.;
                let p = offset_pair(&path, t, [norm(lerp(a, b, t)); 2])[0];
                assert!(norm(sub(p, chord.nearest(p))) <= OUTLINE_TOLERANCE_MM);
            }
        }
    }
}
