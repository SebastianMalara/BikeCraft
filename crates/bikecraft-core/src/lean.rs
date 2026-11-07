//! Rigid roll with exact support of two revolved polygonal tire profiles.
use crate::{
    interfaces::{vector, Vector},
    CoreError, CoreResult,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_2;

pub const LIMIT_DEG: f64 = 80.;
const EPSILON: f64 = 1e-9;
type Line = [f64; 2];
type Parts = BTreeMap<&'static str, Vec<Vector>>;
const PART_IDS: [&str; 4] = ["crank_left", "crank_right", "pedal_left", "pedal_right"];

fn support(lines: &[Line], t: f64, sign: f64) -> Line {
    let mut best = lines[0];
    for &[r, slope] in &lines[1..] {
        if r + sign * slope * t > best[0] + sign * best[1] * t {
            best = [r, slope];
        }
    }
    [best[0], sign * best[1]]
}

fn bisect_crossing(mut start: f64, mut end: f64, value: impl Fn(f64) -> f64) -> f64 {
    for _ in 0..45 {
        let mid = (start + end) / 2.;
        if value(mid) > 0. {
            start = mid;
        } else {
            end = mid;
        }
    }
    end
}

struct Ground {
    rear: Vector,
    front: Vector,
    length: f64,
    axis: [f64; 2],
    sign: f64,
    tires: [Vec<Line>; 2],
}

impl Ground {
    fn new(wheels: &Value, sign: f64) -> CoreResult<Self> {
        fn tire(wheel: &Value) -> CoreResult<Vec<Line>> {
            wheel["profiles"]["tire"]
                .as_array()
                .filter(|rows| !rows.is_empty())
                .ok_or_else(|| CoreError::geometry("Missing resolved tire profile"))?
                .iter()
                .map(|row| Ok([number(&row[1])?, number(&row[0])?]))
                .collect()
        }
        let rear = vector(&wheels["rear"]["center_mm"])?;
        let front = vector(&wheels["front"]["center_mm"])?;
        let (dx, dz) = (front[0] - rear[0], front[2] - rear[2]);
        let length = dx.hypot(dz);
        Ok(Self {
            rear,
            front,
            length,
            axis: [dx / length, dz / length],
            sign,
            tires: [tire(&wheels["rear"])?, tire(&wheels["front"])?],
        })
    }

    fn tangency(&self, t: f64) -> (Line, f64, f64) {
        let [rear, front] = self
            .tires
            .each_ref()
            .map(|tire| support(tire, t, self.sign));
        (
            rear,
            (front[0] - rear[0]) / self.length,
            (front[1] - rear[1]) / self.length,
        )
    }

    fn point(&self, [x, y, z]: Vector) -> Vector {
        let (x, z) = (x - self.rear[0], z - self.rear[2]);
        let [ax, az] = self.axis;
        [x * ax + z * az, z * ax - x * az, self.sign * y]
    }

    fn cuts(&self) -> Vec<f64> {
        let max_t = LIMIT_DEG.to_radians().tan();
        let mut cuts = vec![0., max_t];
        for tire in &self.tires {
            for (i, &[a, b]) in tire.iter().enumerate() {
                for &[c, d] in &tire[i + 1..] {
                    if b != d {
                        let t = (c - a) / (self.sign * (b - d));
                        if t > 0. && t < max_t {
                            cuts.push(t);
                        }
                    }
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        cuts
    }
}

fn number(value: &Value) -> CoreResult<f64> {
    value
        .as_f64()
        .ok_or_else(|| CoreError::geometry("Missing resolved lean dimension"))
}

fn part_vertices(drivetrain: &Value, side: &str, lowest: bool, pitch: f64) -> CoreResult<Parts> {
    let Some(primitives) = drivetrain["primitives"].as_array() else {
        return Ok(Parts::new());
    };
    let primitive = |key: &str| {
        primitives
            .iter()
            .find(|p| p["id"] == key)
            .ok_or_else(|| CoreError::geometry("Missing resolved crank or pedal"))
    };
    let mut delta = 0.;
    if lowest {
        let [x, _, z] = vector(&primitive(&format!("crank_{side}"))?["x_axis"])?;
        delta = -FRAC_PI_2 - pitch - z.atan2(x);
    }
    let (s, c) = delta.sin_cos();
    let rotate = |[x, y, z]: Vector| [c * x - s * z, y, s * x + c * z];
    PART_IDS
        .into_iter()
        .map(|key| {
            let p = primitive(key)?;
            let center = rotate(vector(&p["center_mm"])?);
            let mut axes = [
                vector(&p["x_axis"])?,
                vector(&p["y_axis"])?,
                vector(&p["z_axis"])?,
            ];
            if key.starts_with("crank") {
                axes = axes.map(rotate);
            }
            let dims = vector(&p["dimensions_mm"])?;
            let vertices = (0..8)
                .map(|index| {
                    std::array::from_fn(|i| {
                        center[i]
                            + (0..3)
                                .map(|j| {
                                    let sign = if index & (4 >> j) == 0 { -1. } else { 1. };
                                    sign * axes[j][i] * dims[j] / 2.
                                })
                                .sum::<f64>()
                    })
                })
                .collect();
            Ok((key, vertices))
        })
        .collect()
}

fn first_contact(ground: &Ground, parts: &Parts) -> CoreResult<Value> {
    if parts.is_empty() {
        return Ok(Value::Null);
    }
    let points: Vec<_> = parts
        .iter()
        .flat_map(|(&key, points)| points.iter().map(move |&v| (key, ground.point(v))))
        .collect();
    for cut in ground.cuts().windows(2) {
        let (start, end) = (cut[0], cut[1]);
        let ([r, slope], k0, k1) = ground.tangency((start + end) / 2.);
        if (k0 + k1 * start).abs().max((k0 + k1 * end).abs()) >= 1. {
            return Err(CoreError::geometry(
                "Both tires cannot be tangent over the lean study range",
            ));
        }
        let mut first: Option<(f64, &str)> = None;
        for &(key, [u, v, y]) in &points {
            let (a, b) = (r + u * k0, slope + u * k1 - y);
            let height = |t| {
                let k: f64 = k0 + k1 * t;
                a + b * t + v * (1. - k * k).sqrt()
            };
            let crossing = if height(start) <= EPSILON {
                start
            } else {
                let mut candidate = end;
                // A convex height can reach a lower interior minimum.
                if v < 0. && k1 != 0. {
                    let negative_derivative = |t| {
                        let k: f64 = k0 + k1 * t;
                        v * k * k1 / (1. - k * k).sqrt() - b
                    };
                    if negative_derivative(start) <= 0. {
                        continue;
                    }
                    if negative_derivative(end) < 0. {
                        candidate = bisect_crossing(start, end, negative_derivative);
                    }
                }
                if height(candidate) > EPSILON {
                    continue;
                }
                bisect_crossing(start, candidate, |t| height(t) - EPSILON)
            };
            if first.is_none_or(|(t, _)| crossing < t - EPSILON) {
                first = Some((crossing, key));
            }
        }
        if let Some((t, part)) = first {
            return Ok(json!({"angle_deg": t.atan().to_degrees(), "part": part}));
        }
    }
    Ok(Value::Null)
}

pub fn analyze(solved: &Value, side: &str, angle: f64, phase: &str) -> CoreResult<Value> {
    let ground = Ground::new(&solved["wheels"], if side == "left" { 1. } else { -1. })?;
    let t = angle.to_radians().tan();
    let ([r, slope], k0, k1) = ground.tangency(t);
    let k = k0 + k1 * t;
    if k.abs() >= 1. {
        return Err(CoreError::geometry(
            "Both tires cannot be tangent at this lean angle",
        ));
    }
    let [ax, az] = ground.axis;
    let root = (1. - k * k).sqrt();
    let (nx, nz) = (ax * k - az * root, az * k + ax * root);
    let c = 1. / 1_f64.hypot(t);
    let s = ground.sign * t * c;
    let offset = c * (r + slope * t);
    let project = |y, z| [c * y + s * z, c * z - s * y + offset];
    let z_in_plane = |[x, _, z]: Vector| nx * (x - ground.rear[0]) + nz * (z - ground.rear[2]);
    let view = |p: Vector| project(p[1], z_in_plane(p));
    let section = |i: usize, center| {
        let z = z_in_plane(center);
        ground.tires[i]
            .iter()
            .map(|&[r, y]| project(y, z - r))
            .collect::<Vec<_>>()
    };
    let parts = part_vertices(
        &solved["drivetrain"],
        side,
        phase == "lowest",
        number(&solved["ground"]["pitch_deg"])?.to_radians(),
    )?;
    let pose: BTreeMap<_, Vec<_>> = parts
        .iter()
        .map(|(&key, vertices)| (key, vertices.iter().copied().map(view).collect()))
        .collect();
    let distances: BTreeMap<_, _> = pose
        .iter()
        .map(|(&key, vertices)| {
            (
                key,
                vertices.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
            )
        })
        .collect();
    let bb = view([0.; 3]);
    Ok(json!({
        "side": side, "phase": phase, "angle_deg": angle, "limit_deg": LIMIT_DEG,
        "pitch_deg": nx.atan2(nz).to_degrees(), "bb_height_mm": bb[1], "bb_point_yz_mm": bb,
        "tire_sections_yz_mm": {"rear": section(0, ground.rear), "front": section(1, ground.front)},
        "part_vertices_yz_mm": pose, "part_clearances_mm": distances,
        "has_drivetrain": !parts.is_empty(), "first_contact": first_contact(&ground, &parts)?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_contact_between_positive_interval_endpoints() {
        let ground = Ground {
            rear: [0.; 3],
            front: [1., 0., 0.],
            length: 1.,
            axis: [1., 0.],
            sign: 1.,
            tires: [vec![[139., 0.]], vec![[139., 0.15]]],
        };
        let parts = BTreeMap::from([("pedal_left", vec![[0., 15., -100.]])]);
        // Height is 139 - 15t - 100 sqrt(1 - (0.15t)^2). The smaller
        // quadratic root is the first of two crossings within the interval.
        let t = (4170. - (4170_f64.powi(2) - 4. * 450. * 9321.).sqrt()) / 900.;
        let angle = first_contact(&ground, &parts).unwrap()["angle_deg"]
            .as_f64()
            .unwrap();
        assert!((angle - t.atan().to_degrees()).abs() < 1e-7);
    }
}
