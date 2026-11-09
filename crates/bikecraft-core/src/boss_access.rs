//! A declared capsule against modeled finite bottle cylinders at the saved pose.
use crate::{
    interfaces::{add, distance, scale, vector, Vector},
    steering::{front_clearance::cylinder_distance, status},
    CoreError, CoreResult,
};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Configuration {
    tool_radius_mm: f64,
    approach_length_mm: f64,
}

pub(crate) fn analyze(solved: &Value, configuration: &Value) -> CoreResult<Value> {
    let invalid = || {
        CoreError::new(
            "validation_error",
            "/payload/configuration",
            "Tool radius must be 1–30 mm and approach length 5–300 mm",
        )
    };
    let config: Configuration =
        serde_json::from_value(configuration.clone()).map_err(|_| invalid())?;
    if !(1. ..=30.).contains(&config.tool_radius_mm)
        || !(5. ..=300.).contains(&config.approach_length_mm)
    {
        return Err(invalid());
    }
    let bottles = solved["accessories"]["primitives"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|part| part["kind"] == "cylinder")
        .map(|part| {
            let start = vector(&part["start_mm"])?;
            let delta = add(vector(&part["end_mm"])?, scale(start, -1.));
            let length = distance(delta, [0.; 3]);
            Ok((
                part["id"].as_str().unwrap_or("").to_owned(),
                start,
                scale(delta, 1. / length),
                length,
                part["diameter_mm"].as_f64().unwrap_or(0.) / 2.,
            ))
        })
        .collect::<CoreResult<Vec<_>>>()?;
    let mut rows = Vec::new();
    for mount in solved["accessories"]["mounts"]
        .as_array()
        .into_iter()
        .flatten()
    {
        for (index, boss) in mount["bosses"].as_array().into_iter().flatten().enumerate() {
            let face = vector(&boss["face_mm"])?;
            let axis = vector(&boss["axis"])?;
            let end = add(face, scale(axis, config.approach_length_mm));
            let mut pairs = Vec::new();
            for (id, start, direction, length, radius) in &bottles {
                let mut best = f64::INFINITY;
                let mut witness: Vector = face;
                const SEGMENTS: u32 = 128;
                for i in 0..=SEGMENTS {
                    let point = add(
                        face,
                        scale(
                            axis,
                            config.approach_length_mm * f64::from(i) / f64::from(SEGMENTS),
                        ),
                    );
                    let separation = cylinder_distance(point, *start, *direction, *length, *radius)
                        - config.tool_radius_mm;
                    if separation < best {
                        best = separation;
                        witness = point;
                    }
                }
                let lower = best - config.approach_length_mm / (2. * f64::from(SEGMENTS)) - 1e-7;
                let upper = best + 1e-7;
                pairs.push(json!({"bottle_id":id,"lower_mm":lower,"upper_mm":upper,"status":status(lower,upper),"witness_center_mm":witness}));
            }
            rows.push(json!({"mount_id":mount["id"],"boss_index":index+1,"face_mm":face,
                "insertion_direction":scale(axis,-1.), "corridor":{"kind":"capsule","start_mm":face,"end_mm":end,"radius_mm":config.tool_radius_mm,"end_caps":"hemispherical","inward_cap_depth_mm":config.tool_radius_mm},
                "bottle_status":if pairs.is_empty() {"not_evaluated"} else {"pairs_evaluated"},"bottle_pairs":pairs}));
        }
    }
    Ok(json!({"scope":"modeled_bottle_pairs_only", "rows":rows}))
}
