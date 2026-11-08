//! Exact planar clearance for constant-round nominal seat-tube outlines.
use crate::{models::FrameSpec, tubing};
use serde_json::{json, Value};
use std::f64::consts::{PI, TAU};

type P = [f64; 2];
fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k]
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
                add(a, mul(d, (dot(sub(p, a), d) / dot(d, d)).clamp(0., 1.)))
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
                let normal = mul([-z, x], 1. / x.hypot(z));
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
}
impl Outline {
    fn measure(&self, p: P) -> Result<Value, &'static str> {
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
        let tire = add(p, mul(sub(point, p), self.tire / dist));
        Ok(
            json!({"status":"available","reason":null,"rear_wheel_gap_mm":dist-self.tire,"limiting_body":body,"witness":{"tire_mm":tire,"body_mm":point}}),
        )
    }
}
fn build(spec: &FrameSpec) -> Result<Outline, &'static str> {
    let sa = spec.seat_angle.to_radians();
    let end = [-spec.seat_length * sa.cos(), spec.seat_length * sa.sin()];
    let (segments, radius) = if let Some(stock) = spec.tube_overrides.get("seat_tube") {
        let resolved = tubing::resolve(stock, [0., 0., 0.], [end[0], 0., end[1]])
            .map_err(|_| "Seat tube path cannot be resolved")?;
        let stations = resolved["stations"]
            .as_array()
            .ok_or("Seat tube path cannot be resolved")?;
        let radius = stations[0]["section"]["width_mm"].as_f64().unwrap() / 2.;
        let (min_width, max_width) =
            stations
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| {
                    let width = s["section"]["width_mm"].as_f64().unwrap();
                    (lo.min(width), hi.max(width))
                });
        if stations.iter().any(|s| s["section"]["kind"] != "round") || max_width - min_width > 1e-9
        {
            return Err("Seat tube profile must be circular and constant diameter");
        }
        (
            resolved["path"]["segments"].as_array().unwrap().clone(),
            radius,
        )
    } else {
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
    let mut edges = Vec::new();
    let mut first = None;
    let mut last = None;
    for seg in &segments {
        let a = pt(&seg["start_mm"]);
        let b = pt(&seg["end_mm"]);
        if seg["kind"] == "line" {
            let d = sub(b, a);
            let n = mul([-d[1], d[0]], radius / norm(d));
            let aa = [add(a, n), sub(a, n)];
            let bb = [add(b, n), sub(b, n)];
            for i in [1, 0] {
                edges.push(Edge::Line(aa[i], bb[i]));
            }
            if first.is_none() {
                first = Some(aa)
            }
            last = Some(bb);
        } else {
            let c = pt(&seg["center_mm"]);
            let r = seg["radius_mm"].as_f64().unwrap();
            if r <= radius + 1e-8 {
                return Err("Seat tube bend radius must exceed its radius");
            };
            let start = angle(sub(a, c));
            let sweep =
                -seg["normal"][1].as_f64().unwrap().signum() * seg["angle_rad"].as_f64().unwrap();
            let sign = sweep.signum();
            let rr = [r - sign * radius, r + sign * radius];
            let aa = [
                add(c, [rr[0] * start.cos(), rr[0] * start.sin()]),
                add(c, [rr[1] * start.cos(), rr[1] * start.sin()]),
            ];
            let z = start + sweep;
            let bb = [
                add(c, [rr[0] * z.cos(), rr[0] * z.sin()]),
                add(c, [rr[1] * z.cos(), rr[1] * z.sin()]),
            ];
            for i in if sign > 0. { [0, 1] } else { [1, 0] } {
                edges.push(Edge::Arc {
                    center: c,
                    r: rr[i],
                    start,
                    sweep,
                });
            }
            if first.is_none() {
                first = Some(aa)
            }
            last = Some(bb);
        }
    }
    let a = first.ok_or("Seat tube path cannot be resolved")?;
    let b = last.unwrap();
    edges.push(Edge::Line(a[0], a[1]));
    edges.push(Edge::Line(b[0], b[1]));
    let bb = spec.bb_od / 2.;
    let left = edges.iter().map(Edge::min_x).fold(-bb, f64::min);
    Ok(Outline {
        edges,
        left,
        bb,
        tire: spec.rear_bsd / 2. + spec.rear_tire_height,
    })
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
    let gap = |h: f64| -> f64 {
        o.measure([-h, drop]).unwrap()["rear_wheel_gap_mm"]
            .as_f64()
            .unwrap()
    };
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
                && outline.measure(p).is_ok_and(|value| {
                    value["rear_wheel_gap_mm"]
                        .as_f64()
                        .is_some_and(|gap| (gap - target).abs() <= 1e-7)
                })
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
    fn cut_diameter_range_uses_full_span() {
        use crate::tubing::{Station, TubeOverride};
        let station = |s_mm, width_mm| Station {
            s_mm,
            kind: "round".into(),
            width_mm,
            height_mm: width_mm,
            wall_mm: 1.,
            corner_radius_mm: 0.,
        };
        let mut spec = FrameSpec::default();
        spec.tube_overrides.insert(
            "seat_tube".into(),
            TubeOverride {
                stock_length_mm: 600.,
                trim_start_mm: 0.,
                reverse: false,
                roll_deg: 0.,
                source: "test".into(),
                bends: vec![],
                stations: vec![
                    station(0., 30.),
                    station(100., 30. + 0.75e-9),
                    station(300., 30. - 0.75e-9),
                    station(600., 30.),
                ],
            },
        );
        let result = measure(&spec);
        assert_eq!(result["status"], "unsupported");
        assert_eq!(
            result["reason"],
            "Seat tube profile must be circular and constant diameter"
        );
    }
}
