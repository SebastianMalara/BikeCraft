//! A declared tool capsule against modeled obstructions at the saved pose.
use crate::{
    interfaces::{add, distance, scale, vector},
    steering::{
        capsule_distance,
        front_clearance::{cylinder_distance, FixedTube},
        status,
    },
    CoreError, CoreResult,
};
use serde_json::{json, Value};

pub(crate) fn analyze(
    solved: &Value,
    configuration: &Value,
    accessories: &Value,
    head_diameters: Option<[f64; 2]>,
    seat_diameter: Option<f64>,
) -> CoreResult<Value> {
    let field_error = |field, message| {
        CoreError::new(
            "validation_error",
            format!("/payload/configuration/{field}"),
            message,
        )
    };
    let dimension = |field, min, max, message| {
        configuration[field]
            .as_f64()
            .filter(|value| (min..=max).contains(value))
            .ok_or_else(|| field_error(field, message))
    };
    let tool_radius_mm = dimension("tool_radius_mm", 1., 30., "Tool radius must be 1–30 mm")?;
    let approach_length_mm = dimension(
        "approach_length_mm",
        5.,
        300.,
        "Approach length must be 5–300 mm",
    )?;
    let include_frame_tubes = configuration
        .get("include_frame_tubes")
        .map(|value| {
            value
                .as_bool()
                .ok_or_else(|| field_error("include_frame_tubes", "Expected true or false"))
        })
        .transpose()?
        .unwrap_or(false);
    let include_seat_tube = configuration
        .get("include_seat_tube")
        .map(|value| {
            value
                .as_bool()
                .ok_or_else(|| field_error("include_seat_tube", "Expected true or false"))
        })
        .transpose()?
        .unwrap_or(false);
    let seat = match seat_diameter {
        Some(diameter) => FixedTube::seat(&solved["geometry"], diameter)?,
        None => None,
    };
    let tubes = match head_diameters {
        Some(diameters) => FixedTube::frame(&solved["geometry"], diameters)?,
        None => Vec::new(),
    };
    if let Some(field) = configuration
        .as_object()
        .into_iter()
        .flat_map(|fields| fields.keys())
        .find(|key| {
            !matches!(
                key.as_str(),
                "tool_radius_mm"
                    | "approach_length_mm"
                    | "include_frame_tubes"
                    | "include_seat_tube"
            )
        })
    {
        return Err(field_error(field, "Unknown boss access field"));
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
        let host = accessories
            .as_array()
            .into_iter()
            .flatten()
            .find(|entry| entry["id"] == mount["id"])
            .and_then(|entry| entry["tube"].as_str());
        for (index, boss) in mount["bosses"].as_array().into_iter().flatten().enumerate() {
            let face = vector(&boss["face_mm"])?;
            let axis = vector(&boss["axis"])?;
            let end = add(face, scale(axis, approach_length_mm));
            const SEGMENTS: u32 = 128;
            const NUMERIC_MARGIN_MM: f64 = 1e-7;
            let points: Vec<_> = (0..=SEGMENTS)
                .map(|i| {
                    add(
                        face,
                        scale(
                            axis,
                            approach_length_mm * f64::from(i) / f64::from(SEGMENTS),
                        ),
                    )
                })
                .collect();
            let mut pairs = Vec::new();
            for (id, start, direction, length, radius) in &bottles {
                let samples: Vec<_> = points
                    .iter()
                    .map(|&point| {
                        cylinder_distance(point, *start, *direction, *length, *radius)
                            - tool_radius_mm
                    })
                    .collect();
                let best = samples.iter().copied().fold(f64::INFINITY, f64::min);
                let index = samples
                    .iter()
                    .position(|&value| value <= best + NUMERIC_MARGIN_MM)
                    .ok_or_else(|| CoreError::geometry("Missing finite boss access witness"))?;
                let witness = points[index];
                let lower =
                    best - approach_length_mm / (2. * f64::from(SEGMENTS)) - NUMERIC_MARGIN_MM;
                let upper = samples[index] + NUMERIC_MARGIN_MM;
                pairs.push(json!({"bottle_id":id,"lower_mm":lower,"upper_mm":upper,"status":status(lower,upper),"witness_center_mm":witness}));
            }
            let mut row = json!({"mount_id":mount["id"],"boss_index":index+1,"face_mm":face,
                "insertion_direction":scale(axis,-1.), "corridor":{"kind":"capsule","start_mm":face,"end_mm":end,"radius_mm":tool_radius_mm,"end_caps":"hemispherical","inward_cap_depth_mm":tool_radius_mm},
                "bottle_status":if pairs.is_empty() {"not_evaluated"} else {"pairs_evaluated"},"bottle_pairs":pairs});
            if include_frame_tubes || include_seat_tube {
                let mut frame_pairs: Vec<_> = tubes
                    .iter()
                    .filter(|(id, _)| Some(*id) != host)
                    .map(|(id, tube)| {
                        let mut clearance =
                            tube.clearance(capsule_distance(face, end, tool_radius_mm), 1.);
                        clearance["tube_id"] = json!(id);
                        clearance["tube_basis"] = json!(tube.basis());
                        clearance
                    })
                    .collect();
                if include_seat_tube && host != Some("seat_tube") {
                    let entry = if let Some(tube) = &seat {
                        let mut value =
                            tube.clearance(capsule_distance(face, end, tool_radius_mm), 1.);
                        value["tube_id"] = json!("seat_tube");
                        value["tube_basis"] = json!(tube.basis());
                        value
                    } else {
                        json!({"tube_id":"seat_tube", "status":"not_evaluated",
                            "reason":"standard_bent_seat_not_supported"})
                    };
                    frame_pairs.push(entry);
                }
                row["frame_tube_pairs"] = json!(frame_pairs);
            }
            rows.push(row);
        }
    }
    let scope = if include_frame_tubes || include_seat_tube {
        "modeled_bottle_and_frame_tube_pairs"
    } else {
        "modeled_bottle_pairs_only"
    };
    Ok(json!({"scope":scope, "rows":rows}))
}
