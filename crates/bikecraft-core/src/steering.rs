//! Rigid steering about the head axis and bounded study-envelope clearance.
use crate::{
    interfaces::{add, cross, distance, scale, vector, Vector},
    CoreError, CoreResult,
};
use serde_json::{json, Map, Value};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BinaryHeap},
};

#[path = "front_clearance.rs"]
pub(crate) mod front_clearance;
#[path = "steering_mounted.rs"]
pub(crate) mod mounted;

const NODE_LIMIT: usize = 1600;
const EPSILON: f64 = 1e-7;
type Point = [f64; 2];

fn sub(a: Vector, b: Vector) -> Vector {
    add(a, scale(b, -1.))
}
fn dot(a: Vector, b: Vector) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

pub(crate) fn capsule_distance(start: Vector, end: Vector, radius: f64) -> impl Fn(Vector) -> f64 {
    let delta = sub(end, start);
    let length_squared = dot(delta, delta);
    move |point| {
        let offset = sub(point, start);
        let station = if length_squared > 0. {
            (dot(offset, delta) / length_squared).clamp(0., 1.)
        } else {
            0.
        };
        distance(offset, scale(delta, station)) - radius
    }
}

pub(crate) fn rotation(origin: Vector, axis: Vector, angle: f64) -> impl Fn(Vector) -> Vector {
    let (sn, cs) = angle.to_radians().sin_cos();
    move |point| {
        let v = sub(point, origin);
        add(
            origin,
            add(
                add(scale(v, cs), scale(cross(axis, v), sn)),
                scale(axis, dot(axis, v) * (1. - cs)),
            ),
        )
    }
}

pub(crate) fn signed_section_distance([x, y]: Point, profile: &[Point]) -> f64 {
    let mut inside = false;
    let mut closest = f64::INFINITY;
    for (&[ax, ay], &[bx, by]) in profile.iter().zip(profile.iter().cycle().skip(1)) {
        let (dx, dy) = (bx - ax, by - ay);
        let f = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
        closest = closest.min((x - ax - f * dx).hypot(y - ay - f * dy));
        if (ay > y) != (by > y) && x < ax + (y - ay) * dx / dy {
            inside = !inside;
        }
    }
    if inside {
        -closest
    } else {
        closest
    }
}

pub(crate) fn tire_distance(point: Vector, center: Vector, profile: &[Point]) -> f64 {
    let [x, y, z] = sub(point, center);
    signed_section_distance([y, x.hypot(z)], profile)
}

pub(crate) struct Prism {
    pub(crate) origin: Vector,
    pub(crate) axes: [Vector; 3],
    pub(crate) outline: Vec<Point>,
    pub(crate) height: f64,
}
impl Prism {
    pub(crate) fn parse(value: &Value) -> CoreResult<Self> {
        Ok(Self {
            origin: vector(&value["origin_mm"])?,
            axes: [
                vector(&value["x_axis"])?,
                vector(&value["y_axis"])?,
                vector(&value["z_axis"])?,
            ],
            outline: serde_json::from_value(value["outline_mm"].clone())
                .map_err(|_| CoreError::geometry("Invalid shoe outline"))?,
            height: value["height_mm"]
                .as_f64()
                .ok_or_else(|| CoreError::geometry("Invalid shoe height"))?,
        })
    }
    fn point(&self, [u, v]: Point, h: f64) -> Vector {
        [0, 1, 2].map(|i| {
            self.origin[i] + u * self.axes[0][i] + v * self.axes[1][i] + h * self.axes[2][i]
        })
    }
    fn vertices(&self) -> Vec<Vector> {
        self.outline
            .iter()
            .flat_map(|&point| [self.point(point, 0.), self.point(point, self.height)])
            .collect()
    }
}

struct Node {
    lower: f64,
    index: usize,
    triangle: [Point; 3],
    lo: f64,
    hi: f64,
}
impl PartialEq for Node {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Node {}
impl PartialOrd for Node {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Node {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .lower
            .total_cmp(&self.lower)
            .then_with(|| other.index.cmp(&self.index))
    }
}

pub(crate) fn status(lower: f64, upper: f64) -> &'static str {
    if lower > 0. {
        "separated"
    } else if upper < 0. {
        "overlap"
    } else {
        "indeterminate"
    }
}

pub(crate) fn motion_lower(a: f64, b: f64, drift: f64) -> f64 {
    (a - drift).max(b - drift).max((a + b - drift) / 2.)
}

struct Clearance {
    queue: BinaryHeap<Node>,
    count: usize,
    upper: f64,
    witness: Vector,
}
impl Clearance {
    fn insert(
        &mut self,
        triangle: [Point; 3],
        lo: f64,
        hi: f64,
        shoe: &Prism,
        distance_fn: &impl Fn(Vector) -> f64,
    ) {
        let midpoint = [0, 1].map(|i| triangle.iter().map(|p| p[i]).sum::<f64>() / 3.);
        let point = shoe.point(midpoint, (lo + hi) / 2.);
        let value = distance_fn(point);
        if value < self.upper - 1e-9 {
            self.upper = value;
            self.witness = point;
        }
        let horizontal = triangle
            .iter()
            .map(|[x, y]| (midpoint[0] - x).hypot(midpoint[1] - y))
            .fold(0., f64::max);
        let radius = horizontal.hypot((hi - lo) / 2.);
        let lower = ((value - radius - EPSILON) * 1e8).floor() / 1e8;
        self.queue.push(Node {
            lower,
            index: self.count,
            triangle,
            lo,
            hi,
        });
        self.count += 1;
    }
}
pub(crate) fn prism_clearance(
    shoe: &Prism,
    distance_fn: impl Fn(Vector) -> f64,
    tolerance: f64,
) -> Value {
    let mut calc = Clearance {
        queue: BinaryHeap::new(),
        count: 0,
        upper: f64::INFINITY,
        witness: [0.; 3],
    };
    let center =
        [0, 1].map(|i| shoe.outline.iter().map(|p| p[i]).sum::<f64>() / shoe.outline.len() as f64);
    for (&a, &b) in shoe.outline.iter().zip(shoe.outline.iter().cycle().skip(1)) {
        calc.insert([center, a, b], 0., shoe.height, shoe, &distance_fn);
    }
    while calc.count + 2 <= NODE_LIMIT && calc.upper - calc.queue.peek().unwrap().lower > tolerance
    {
        let Node {
            triangle: t,
            lo,
            hi,
            ..
        } = calc.queue.pop().unwrap();
        let edges = [0, 1, 2].map(|i| {
            let [a, b] = [t[i], t[(i + 1) % 3]];
            (a[0] - b[0]).hypot(a[1] - b[1])
        });
        let k = (0..3)
            .max_by_key(|&i| ((edges[i] * 1e8).round() as i64, std::cmp::Reverse(i)))
            .unwrap();
        if hi - lo >= edges[k] {
            let mid = (lo + hi) / 2.;
            calc.insert(t, lo, mid, shoe, &distance_fn);
            calc.insert(t, mid, hi, shoe, &distance_fn);
        } else {
            let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let mid = [0, 1].map(|i| (a[i] + b[i]) / 2.);
            calc.insert([a, mid, c], lo, hi, shoe, &distance_fn);
            calc.insert([mid, b, c], lo, hi, shoe, &distance_fn);
        }
    }
    let (lower, upper) = (calc.queue.peek().unwrap().lower, calc.upper + EPSILON);
    json!({"lower_mm":lower,"upper_mm":upper,"status":status(lower,upper),"witness_mm":calc.witness,
        "within_tolerance":upper-lower <= tolerance+2.*EPSILON})
}

fn sample_sweep(
    limit: f64,
    step: f64,
    key: &str,
    radii: &BTreeMap<String, f64>,
    at: impl Fn(f64) -> Map<String, Value>,
) -> Value {
    let n = (limit / step).ceil() as i32;
    let spacing = limit / f64::from(n);
    let mut rows = Vec::new();
    if !radii.is_empty() {
        for i in -n..=n {
            let a = limit * f64::from(i) / f64::from(n);
            let metrics = at(a);
            rows.push(json!({"angle_deg":a,(key):metrics}));
        }
    }
    let metrics: Map<_, _> = radii
        .iter()
        .map(|(name, &radius)| {
            let number = |row: &Value, field: &str| row[key][name][field].as_f64().unwrap();
            let worst = rows
                .iter()
                .min_by_key(|row| (number(row, "upper_mm") * 1e8).round() as i64)
                .unwrap();
            let upper = number(worst, "upper_mm");
            let drift = radius * spacing.to_radians();
            let lower = rows
                .windows(2)
                .map(|pair| {
                    let (a, b) = (number(&pair[0], "lower_mm"), number(&pair[1], "lower_mm"));
                    motion_lower(a, b, drift)
                })
                .fold(f64::INFINITY, f64::min);
            (
                name.clone(),
                json!({"lower_mm":lower,"upper_mm":upper,"status":status(lower,upper),
                "worst_sample_deg":worst["angle_deg"]}),
            )
        })
        .collect();
    json!({"step_deg":spacing,"samples":rows,(key):metrics})
}

pub(crate) fn tire_vertices(
    center: Vector,
    profile: &[Point],
    rotate: &impl Fn(Vector) -> Vector,
) -> Vec<Vector> {
    profile
        .iter()
        .flat_map(|&[y, r]| {
            (0..32)
                .map(|i| {
                    let (sn, cs) = (f64::from(i) * std::f64::consts::TAU / 32.).sin_cos();
                    rotate(add(center, [r * cs, y, r * sn]))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn toe_shoes(solved: &Value) -> CoreResult<BTreeMap<&str, Prism>> {
    solved["drivetrain"]["primitives"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|primitive| {
            let side = primitive["id"].as_str()?.strip_prefix("shoe_")?;
            Some(Prism::parse(primitive).map(|shoe| (side, shoe)))
        })
        .collect()
}

/// Find the first confirmed shoe–tyre overlap at the saved crank position,
/// sampling steering every 15° through ±60°. For a full study use project.steering.
pub fn first_toe_overlap(solved: &Value) -> CoreResult<Option<f64>> {
    Ok(toe_samples(solved)?["angle_deg"].as_f64())
}

/// The absence of a confirmed hit alone is not evidence of clearance.
pub(crate) fn toe_samples(solved: &Value) -> CoreResult<Value> {
    let shoes = toe_shoes(solved)?;
    if shoes.is_empty() {
        let missing = if solved["drivetrain"].is_null() {
            "drivetrain_and_shoes"
        } else {
            "shoes"
        };
        return Ok(json!({"status":"unchecked","missing":missing}));
    }
    let geometry = &solved["geometry"];
    let origin = vector(&geometry["points"]["head_top"])?;
    let axis = vector(&geometry["steering_axis"])?;
    let wheel = &solved["wheels"]["front"];
    let center = vector(&wheel["center_mm"])?;
    let profile: Vec<Point> = serde_json::from_value(wheel["profiles"]["tire"].clone())
        .map_err(|_| CoreError::geometry("Invalid tire section"))?;
    let mut result = json!({"status":"no_contact_in_samples","range_deg":[-60,60],
        "step_deg":15,"parts":["front_tire"],"shoes":shoes.keys().collect::<Vec<_>>(),
        "mudguard_tested":false});
    for angle in [0., 15., -15., 30., -30., 45., -45., 60., -60.] {
        let inverse = rotation(origin, axis, -angle);
        for (side, shoe) in &shoes {
            let clearance = prism_clearance(
                shoe,
                |point| tire_distance(inverse(point), center, &profile),
                1.,
            );
            match clearance["status"].as_str() {
                Some("overlap") => {
                    result["status"] = json!("overlap");
                    result["angle_deg"] = json!(angle);
                    result["side"] = json!(side);
                    return Ok(result);
                }
                Some("separated") => (),
                _ => result["status"] = json!("indeterminate"),
            }
        }
    }
    Ok(result)
}

pub(crate) fn analyze(
    solved: &Value,
    angle: f64,
    step: Option<f64>,
    tolerance: f64,
    front_analysis: bool,
) -> CoreResult<Value> {
    let geometry = &solved["geometry"];
    let origin = vector(&geometry["points"]["head_top"])?;
    let axis = vector(&geometry["steering_axis"])?;
    let wheel = &solved["wheels"]["front"];
    let center = vector(&wheel["center_mm"])?;
    let profile: Vec<Point> = serde_json::from_value(wheel["profiles"]["tire"].clone())
        .map_err(|_| CoreError::geometry("Invalid tire section"))?;
    let front = front_analysis
        .then(|| front_clearance::FrontStudy::parse(solved, origin, axis))
        .transpose()?;
    let (limit, key) = if front_analysis {
        (110., "front_clearances")
    } else {
        (70., "feet")
    };
    let shoes = if front_analysis {
        BTreeMap::new()
    } else {
        toe_shoes(solved)?
    };
    let vertices: BTreeMap<_, _> = shoes
        .iter()
        .map(|(&side, shoe)| (side, shoe.vertices()))
        .collect();
    let radii = if let Some(front) = &front {
        front.radii.clone()
    } else {
        vertices
            .iter()
            .map(|(&side, points)| {
                let r = points
                    .iter()
                    .map(|&p| distance(cross(sub(p, origin), axis), [0.; 3]))
                    .fold(0., f64::max);
                (side.to_owned(), r)
            })
            .collect()
    };
    let tire_distance = |p| tire_distance(p, center, &profile);
    let at = |deg: f64| {
        let inverse = rotation(origin, axis, -deg);
        let target = |p| tire_distance(inverse(p));
        if let Some(front) = &front {
            return front.at(target, &inverse, tolerance);
        }
        shoes
            .iter()
            .map(|(&side, shoe)| (side.to_owned(), prism_clearance(shoe, target, tolerance)))
            .collect::<Map<_, _>>()
    };

    let rotate = rotation(origin, axis, angle);
    let tire = tire_vertices(center, &profile, &rotate);
    let selected = at(angle);
    let sweep = step.map(|step| {
        sample_sweep(limit, step, key, &radii, |sample| {
            if sample == angle {
                selected.clone()
            } else {
                at(sample)
            }
        })
    });
    let datums = solved["front_end"]["datums"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(key, p)| Ok((key.clone(), json!(rotate(vector(p)?)))))
        .collect::<CoreResult<Map<_, _>>>()?;
    let cylinders = solved["front_end"]["primitives"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            let mut turned = p.clone();
            for key in ["start_mm", "end_mm"] {
                turned[key] = json!(rotate(vector(&p[key])?));
            }
            Ok(turned)
        })
        .collect::<CoreResult<Vec<_>>>()?;
    let mut result = json!({"axis_origin_mm":origin,"axis":axis,"angle_deg":angle,"tolerance_mm":tolerance,
        "front_axle_mm":rotate(center),"front_axis":sub(rotate(add(center,[0.,1.,0.])),rotate(center)),
        "fork_crown_mm":rotate(vector(&geometry["points"]["fork_crown"])?),
        "front_end_datums_mm":datums,"front_end_primitives":cylinders,"rear_axle_mm":geometry["points"]["rear_axle"],
        "tire_vertices_mm":tire,"shoe_vertices_mm":vertices,"feet":{},"sweep":sweep});
    if let Some(front) = front {
        front.scene(&mut result, selected, &rotate, tire_distance, tolerance)?;
    } else {
        result["feet"] = json!(selected);
    }
    Ok(result)
}
