//! Cockpit-attached study shapes against fixed frame tubes and bottles.
use super::{
    capsule_distance,
    front_clearance::{cylinder_distance, FixedTube},
    rotation, sample_sweep, status, sub, Prism, EPSILON,
};
use crate::{
    cargo::shape_distance,
    interfaces::{add, cross, distance, scale, vector, Vector},
    CoreError, CoreResult,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lever {
    start_offset_mm: Vector,
    end_offset_mm: Vector,
    radius_mm: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Side {
    hand_radius_mm: Option<f64>,
    lever: Option<Lever>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Configuration {
    left: Option<Side>,
    right: Option<Side>,
    #[serde(default)]
    include_frame_tubes: bool,
    #[serde(default)]
    include_frame_bag: bool,
    #[serde(default)]
    include_frame_pump: bool,
}

struct Capsule {
    id: String,
    start: Vector,
    end: Vector,
    radius: f64,
}

struct Bottle<'a> {
    id: &'a str,
    start: Vector,
    axis: Vector,
    length: f64,
    radius: f64,
}

fn invalid(message: &str) -> CoreError {
    CoreError::new("validation_error", "/payload/mounted_clearance", message)
}

fn capsules(solved: &Value, config: Configuration) -> CoreResult<Vec<Capsule>> {
    let mut shapes = Vec::new();
    for (side, model) in [("left", config.left), ("right", config.right)] {
        let Some(model) = model else { continue };
        if model.hand_radius_mm.is_none() && model.lever.is_none() {
            return Err(invalid(
                "Each configured side requires a hand radius or lever capsule",
            ));
        }
        let datum = vector(&solved["front_end"]["datums"][format!("hand_{side}")])
            .map_err(|_| invalid("Mounted clearance requires a fitted cockpit"))?;
        if let Some(radius) = model.hand_radius_mm {
            if !(5. ..=100.).contains(&radius) {
                return Err(
                    invalid("Hand radius must be between 5 and 100 mm").range_of(
                        &format!("{side}:hand"),
                        5.,
                        100.,
                    ),
                );
            }
            shapes.push(Capsule {
                id: format!("hand_{side}"),
                start: datum,
                end: datum,
                radius,
            });
        }
        if let Some(lever) = model.lever {
            let refused = |field: String, min, max| {
                Err(invalid("Lever radius must be 1–50 mm, offsets within ±250 mm and centerline length 1–250 mm")
                    .range_of(&field, min, max))
            };
            if !(1. ..=50.).contains(&lever.radius_mm) {
                return refused(format!("{side}:radius"), 1., 50.);
            }
            for (end, offset) in [
                ("start", lever.start_offset_mm),
                ("end", lever.end_offset_mm),
            ] {
                if let Some(axis) = offset.iter().position(|v| !(-250. ..=250.).contains(v)) {
                    return refused(format!("{side}:{end}{axis}"), -250., 250.);
                }
            }
            if !(1. ..=250.).contains(&distance(lever.start_offset_mm, lever.end_offset_mm)) {
                // No box of its own: the side says which lever's two ends to look at.
                return refused(format!("{side}:lever_length"), 1., 250.);
            }
            shapes.push(Capsule {
                id: format!("lever_{side}"),
                start: add(datum, lever.start_offset_mm),
                end: add(datum, lever.end_offset_mm),
                radius: lever.radius_mm,
            });
        }
    }
    if shapes.is_empty() {
        return Err(invalid("Configure at least one hand or lever capsule"));
    }
    Ok(shapes)
}

fn bottles<'a>(
    solved: &'a Value,
    document: &Value,
    include_pump: bool,
) -> CoreResult<Vec<Bottle<'a>>> {
    let fixed_ids: Vec<_> = document["accessories"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| {
            matches!(
                m["tube"].as_str().unwrap_or("down_tube"),
                "down_tube" | "top_tube" | "seat_tube" | "head_tube"
            )
        })
        .filter_map(|m| m["id"].as_str())
        .collect();
    let mut parts: Vec<_> = solved["accessories"]["primitives"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| {
            p["kind"] == "cylinder"
                && p["mount_id"]
                    .as_str()
                    .is_some_and(|id| fixed_ids.contains(&id))
        })
        .map(|p| {
            let start = vector(&p["start_mm"])?;
            let delta = sub(vector(&p["end_mm"])?, start);
            let length = distance(delta, [0.; 3]);
            Ok(Bottle {
                id: p["id"].as_str().unwrap(),
                start,
                axis: scale(delta, 1. / length),
                length,
                radius: p["diameter_mm"].as_f64().unwrap() / 2.,
            })
        })
        .collect::<CoreResult<_>>()?;
    if include_pump {
        for p in solved["pump"]["primitives"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let start = vector(&p["start_mm"])?;
            let delta = sub(vector(&p["end_mm"])?, start);
            let length = distance(delta, [0.; 3]);
            parts.push(Bottle {
                id: "frame_pump",
                start,
                axis: scale(delta, 1. / length),
                length,
                radius: p["diameter_mm"].as_f64().unwrap() / 2.,
            });
        }
    }
    Ok(parts)
}

pub(crate) fn analyze(
    solved: &Value,
    document: &Value,
    angle: f64,
    step: Option<f64>,
    tolerance: f64,
    input: &Value,
    head_diameters: [f64; 2],
) -> CoreResult<Value> {
    let origin = vector(&solved["geometry"]["points"]["head_top"])?;
    let axis = vector(&solved["geometry"]["steering_axis"])?;
    let config: Configuration = serde_json::from_value(input.clone()).map_err(|_| {
        invalid("Expected left or right hand radius or lever capsule with numeric dimensions")
    })?;
    let tubes = if config.include_frame_tubes {
        FixedTube::frame(&solved["geometry"], head_diameters)?
    } else {
        Vec::new()
    };
    let include_frame_bag = config.include_frame_bag;
    let include_frame_pump = config.include_frame_pump;
    let shapes = capsules(solved, config)?;
    let bottles = bottles(solved, document, include_frame_pump)?;
    let bag_value = &solved["cargo"]["frame_bag"]["primitives"][0];
    let bag = if include_frame_bag && bag_value.is_object() {
        Some(Prism::parse(bag_value)?)
    } else {
        None
    };
    let at = |deg: f64| {
        let rotate = rotation(origin, axis, deg);
        let mut pairs = Map::new();
        for shape in &shapes {
            let start = rotate(shape.start);
            let end = rotate(shape.end);
            let delta = sub(end, start);
            let length = distance(shape.start, shape.end);
            let segments = (length / (2. * tolerance)).ceil().clamp(1., 64.) as u32;
            for (id, tube) in &tubes {
                let mut row = tube.clearance(capsule_distance(start, end, shape.radius), tolerance);
                row["moving_id"] = json!(shape.id);
                row["fixed_id"] = json!(id);
                row["fixed_basis"] = json!(tube.basis());
                pairs.insert(format!("{}:{id}", shape.id), row);
            }
            if let Some(bag) = &bag {
                let mut witness = start;
                let mut best = f64::INFINITY;
                for i in 0..=segments {
                    let point = add(start, scale(delta, f64::from(i) / f64::from(segments)));
                    let clearance = shape_distance(point, bag) - shape.radius;
                    if clearance < best {
                        best = clearance;
                        witness = point;
                    }
                }
                let lower = best - length / (2. * f64::from(segments)) - EPSILON;
                let upper = best + EPSILON;
                pairs.insert(format!("{}:frame_bag", shape.id), json!({
                    "moving_id":shape.id, "fixed_id":"frame_bag", "fixed_basis":"extruded_outline",
                    "lower_mm":lower, "upper_mm":upper, "status":status(lower, upper),
                    "witness_center_mm":witness, "witness_radius_mm":shape.radius,
                }));
            }
            for bottle in &bottles {
                let mut witness = start;
                let mut best = f64::INFINITY;
                for i in 0..=segments {
                    let point = add(start, scale(delta, f64::from(i) / f64::from(segments)));
                    let clearance = cylinder_distance(
                        point,
                        bottle.start,
                        bottle.axis,
                        bottle.length,
                        bottle.radius,
                    ) - shape.radius;
                    if clearance < best {
                        best = clearance;
                        witness = point;
                    }
                }
                let lower = best - length / (2. * f64::from(segments)) - EPSILON;
                let upper = best + EPSILON;
                let key = format!("{}:{}", shape.id, bottle.id);
                if bottle.id == "frame_pump" {
                    if let Some(previous) = pairs.get_mut(&key) {
                        let old_lower = previous["lower_mm"].as_f64().unwrap();
                        let old_upper = previous["upper_mm"].as_f64().unwrap();
                        if upper < old_upper {
                            previous["witness_center_mm"] = json!(witness);
                        }
                        let lo = lower.min(old_lower);
                        let hi = upper.min(old_upper);
                        previous["lower_mm"] = json!(lo);
                        previous["upper_mm"] = json!(hi);
                        previous["status"] = json!(status(lo, hi));
                        continue;
                    }
                }
                let mut row = json!({
                    "moving_id":shape.id, "fixed_id":bottle.id, "lower_mm":lower, "upper_mm":upper,
                    "status":status(lower, upper), "witness_center_mm":witness, "witness_radius_mm":shape.radius,
                });
                if bottle.id == "frame_pump" {
                    row["fixed_basis"] = json!("installed_cylinders");
                }
                pairs.insert(key, row);
            }
        }
        pairs
    };
    let selected = at(angle);
    let sweep = step.map(|step| {
        let radii = shapes
            .iter()
            .flat_map(|shape| {
                let radius = [shape.start, shape.end]
                    .into_iter()
                    .map(|p| distance(cross(sub(p, origin), axis), [0.; 3]))
                    .fold(0., f64::max);
                bottles
                    .iter()
                    .map(|bottle| bottle.id)
                    .chain(tubes.iter().map(|(id, _)| *id))
                    .chain(bag.iter().map(|_| "frame_bag"))
                    .map(move |id| (format!("{}:{id}", shape.id), radius))
            })
            .collect();
        sample_sweep(70., step, "mounted_clearances", &radii, |sample| {
            if sample == angle {
                selected.clone()
            } else {
                at(sample)
            }
        })
    });
    let rotate = rotation(origin, axis, angle);
    let shapes: Vec<_> = shapes.iter().map(|shape| json!({
        "id":shape.id,"start_mm":rotate(shape.start),"end_mm":rotate(shape.end),"radius_mm":shape.radius,
    })).collect();
    Ok(
        json!({"analysis":"mounted","angle_deg":angle,"axis_origin_mm":origin,"axis":axis,
        "tolerance_mm":tolerance,"moving_shapes":shapes,"mounted_clearances":selected,"sweep":sweep}),
    )
}
