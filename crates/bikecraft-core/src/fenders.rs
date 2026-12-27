//! Wheel-relative fender shells and exact section clearance against the tire.
use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Stay {
    angle_deg: f64,
    eyelet_x_mm: f64,
    eyelet_z_mm: f64,
    eyelet_outboard_mm: f64,
    diameter_mm: f64,
}
impl Default for Stay {
    fn default() -> Self {
        Self {
            angle_deg: 140.,
            eyelet_x_mm: 0.,
            eyelet_z_mm: 0.,
            eyelet_outboard_mm: 5.,
            diameter_mm: 4.,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Fender {
    start_deg: f64,
    sweep_deg: f64,
    gap_mm: f64,
    fixed_inner_radius_mm: Option<f64>,
    inner_width_mm: f64,
    lip_depth_mm: f64,
    thickness_mm: f64,
    stay: Option<Stay>,
}
impl Default for Fender {
    fn default() -> Self {
        Self {
            start_deg: 35.,
            sweep_deg: 150.,
            gap_mm: 10.,
            fixed_inner_radius_mm: None,
            inner_width_mm: 60.,
            lip_depth_mm: 12.,
            thickness_mm: 1.5,
            stay: None,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Fenders {
    front: Option<Fender>,
    rear: Option<Fender>,
}

impl Fenders {
    fn sides(&self) -> [(&'static str, Option<&Fender>); 2] {
        [("front", self.front.as_ref()), ("rear", self.rear.as_ref())]
    }

    pub(crate) fn validate(&self) -> CoreResult<()> {
        for (_, f) in self
            .sides()
            .into_iter()
            .filter_map(|(side, value)| value.map(|f| (side, f)))
        {
            let mut fields = vec![
                ("start_deg", f.start_deg, -180., 180.),
                ("sweep_deg", f.sweep_deg, 20., 270.),
                ("gap_mm", f.gap_mm, -12., 75.),
                ("inner_width_mm", f.inner_width_mm, 20., 180.),
                ("lip_depth_mm", f.lip_depth_mm, 0., 45.),
                ("thickness_mm", f.thickness_mm, 0.5, 5.),
            ];
            if let Some(radius) = f.fixed_inner_radius_mm {
                fields.push(("fixed_inner_radius_mm", radius, 50., 800.));
            }
            if let Some(s) = &f.stay {
                fields.extend([
                    ("angle_deg", s.angle_deg, -180., 180.),
                    ("eyelet_x_mm", s.eyelet_x_mm, -40., 40.),
                    ("eyelet_z_mm", s.eyelet_z_mm, -40., 40.),
                    ("eyelet_outboard_mm", s.eyelet_outboard_mm, 0., 30.),
                    ("diameter_mm", s.diameter_mm, 2., 8.),
                ]);
            }
            for (field, n, min, max) in fields {
                if !(min..=max).contains(&n) {
                    let unit = if matches!(field, "start_deg" | "sweep_deg" | "angle_deg") {
                        "deg"
                    } else {
                        "mm"
                    };
                    return Err(CoreError::validation("Invalid fender dimensions")
                        .range(field, min, max, true)
                        .unit(unit));
                }
            }
        }
        Ok(())
    }

    pub(crate) fn apply(previous: Option<&Self>, changes: &Value) -> CoreResult<Option<Self>> {
        let edits = changes
            .as_object()
            .ok_or_else(|| CoreError::geometry("Expected fender changes."))?;
        let mut next = previous.map_or_else(|| json!({}), |fenders| json!(fenders));
        for (side, patch) in edits {
            if !matches!(side.as_str(), "front" | "rear")
                || (!patch.is_object() && !patch.is_null())
            {
                return Err(CoreError::geometry(
                    "Expected front and/or rear fender changes.",
                ));
            }
            if let Some(fields) = patch.as_object() {
                if !next[side].is_object() {
                    next[side] = json!({});
                }
                next[side].as_object_mut().unwrap().extend(fields.clone());
            } else {
                next[side] = Value::Null;
            }
        }
        if next["front"].is_null() && next["rear"].is_null() {
            return Ok(None);
        }
        let result: Self =
            serde_json::from_value(next).map_err(|e| CoreError::validation(e.to_string()))?;
        result.validate()?;
        Ok(Some(result))
    }

    pub(crate) fn resolve(&self, wheels: &Value) -> CoreResult<Value> {
        let mut sides = serde_json::Map::new();
        let mut primitives = Vec::new();
        for (name, value) in self.sides() {
            if let Some(fender) = value {
                let row = resolve_side(name, fender, &wheels[name])?;
                primitives.extend(row["primitives"].as_array().unwrap().iter().cloned());
                sides.insert(name.into(), row);
            }
        }
        Ok(json!({"sides":sides,"primitives":primitives}))
    }
}

type Point = [f64; 2];
fn edges(poly: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    poly.iter()
        .copied()
        .zip(poly.iter().copied().cycle().skip(1))
}

fn clip(poly: &[Point], axis: usize, bound: f64, sign: f64) -> Vec<Point> {
    let mut result = Vec::new();
    for (a, b) in edges(poly) {
        let (da, db) = (sign * (a[axis] - bound), sign * (b[axis] - bound));
        if da >= 0. {
            result.push(a);
        }
        if (da >= 0.) != (db >= 0.) {
            let t = da / (da - db);
            result.push(std::array::from_fn(|i| a[i] + t * (b[i] - a[i])));
        }
    }
    result
}

fn segment_distance([x, y]: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let denom = dx * dx + dy * dy;
    let t = if denom == 0. {
        0.
    } else {
        (((x - a[0]) * dx + (y - a[1]) * dy) / denom).clamp(0., 1.)
    };
    (x - a[0] - t * dx).hypot(y - a[1] - t * dy)
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Clearance {
    Separated,
    Touching,
    Overlap,
}
impl Clearance {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Separated => "separated",
            Self::Touching => "touching",
            Self::Overlap => "overlap",
        }
    }
}

fn rectangle_clearance(poly: &[Point], [left, right, bottom, top]: [f64; 4]) -> (f64, Clearance) {
    let clipped = [
        (0, left, 1.),
        (0, right, -1.),
        (1, bottom, 1.),
        (1, top, -1.),
    ]
    .into_iter()
    .fold(poly.to_vec(), |points, (axis, bound, sign)| {
        clip(&points, axis, bound, sign)
    });
    if let Some(&[x, y]) = clipped.first() {
        let twice_area = edges(&clipped)
            .map(|(a, b)| (a[0] - x) * (b[1] - y) - (b[0] - x) * (a[1] - y))
            .sum::<f64>()
            .abs();
        return (
            0.,
            if twice_area > 1e-8 {
                Clearance::Overlap
            } else {
                Clearance::Touching
            },
        );
    }
    let edge_gap = poly
        .iter()
        .map(|&[x, r]| {
            (left - x)
                .max(x - right)
                .max(0.)
                .hypot((bottom - r).max(r - top).max(0.))
        })
        .fold(f64::INFINITY, f64::min);
    let mut distance = edge_gap;
    for x in [left, right] {
        for r in [bottom, top] {
            for (a, b) in edges(poly) {
                distance = distance.min(segment_distance([x, r], a, b));
            }
        }
    }
    if distance <= 1e-8 {
        (0., Clearance::Touching)
    } else {
        (distance, Clearance::Separated)
    }
}

fn resolve_side(name: &str, f: &Fender, wheel: &Value) -> CoreResult<Value> {
    let center = crate::interfaces::vector(&wheel["center_mm"])?;
    let tire: Vec<Point> = serde_json::from_value(wheel["profiles"]["tire"].clone())
        .map_err(|_| CoreError::geometry("Missing resolved tire profile"))?;
    let tire_radius = tire.iter().map(|p| p[1]).fold(0., f64::max);
    let inner = f.fixed_inner_radius_mm.unwrap_or(tire_radius + f.gap_mm);
    let outer = inner + f.thickness_mm;
    let low = inner - f.lip_depth_mm;
    let half = f.inner_width_mm / 2.;
    let width = half + f.thickness_mm;
    let mut rectangles = vec![[-width, width, inner, outer]];
    let profile = if f.lip_depth_mm > 0. {
        rectangles.extend([[-width, -half, low, inner], [half, width, low, inner]]);
        vec![
            [-width, low],
            [-half, low],
            [-half, inner],
            [half, inner],
            [half, low],
            [width, low],
            [width, outer],
            [-width, outer],
        ]
    } else {
        vec![
            [-width, inner],
            [width, inner],
            [width, outer],
            [-width, outer],
        ]
    };
    let (minimum, status) = rectangles
        .into_iter()
        .map(|r| rectangle_clearance(&tire, r))
        .fold(
            (f64::INFINITY, Clearance::Separated),
            |(distance, status), (d, s)| (distance.min(d), status.max(s)),
        );
    let mut primitives = vec![json!({"id":format!("{name}_shell"),"kind":"fender_shell",
        "center_mm":center,"profile_mm":profile,"start_deg":f.start_deg,"sweep_deg":f.sweep_deg})];
    let mut stays = Vec::new();
    if let Some(stay) = &f.stay {
        if (stay.angle_deg - f.start_deg).rem_euclid(360.) > f.sweep_deg {
            return Err(CoreError::geometry(format!(
                "{name} fender stay must meet the shell within its angular span."
            )));
        }
        let (sn, cs) = stay.angle_deg.to_radians().sin_cos();
        let [x, y, z] = center;
        let eyelet = wheel["parameters"]["hub_old_mm"]
            .as_f64()
            .ok_or_else(|| CoreError::geometry("Missing resolved wheel OLD"))?
            / 2.
            + stay.eyelet_outboard_mm;
        for (side, sign) in [("left", 1.), ("right", -1.)] {
            let start = [
                x + stay.eyelet_x_mm,
                y + sign * eyelet,
                z + stay.eyelet_z_mm,
            ];
            let end = [x + inner * cs, y + sign * width, z + inner * sn];
            if crate::interfaces::distance(start, end) <= 1e-6 {
                return Err(CoreError::geometry(format!(
                    "{name} fender stay needs a nonzero length."
                )));
            }
            stays.push(json!({"side":side,"eyelet_mm":start,"shell_contact_mm":end}));
            primitives.push(json!({"id":format!("{name}_stay_{side}"),"kind":"cylinder",
                "start_mm":start,"end_mm":end,"diameter_mm":stay.diameter_mm}));
        }
    }
    let status = status.as_str();
    Ok(
        json!({"shell_clearance":{"status":status,"minimum_mm":minimum},
        "tire_radius_mm":tire_radius,"inner_radius_mm":inner,"crown_clearance_mm":inner-tire_radius,"outer_width_mm":2.*width,
        "mount_fit":"not_evaluated","stays":stays,"primitives":primitives}),
    )
}
