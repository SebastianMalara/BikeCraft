//! Clearance over a telescopic fork's full axial travel at a fixed steering angle.
use crate::{
    interfaces::{add, scale, vector},
    steering::{
        front_clearance::FrontStudy, motion_lower, rotation, status, tire_distance, tire_vertices,
    },
    CoreError, CoreResult,
};
use serde_json::{json, Map, Value};

pub(crate) fn analyze(
    solved: &Value,
    max_step: f64,
    tolerance: f64,
    angle: f64,
) -> CoreResult<Value> {
    let suspension = &solved["front_end"]["suspension"];
    let travel = suspension["travel_mm"]
        .as_f64()
        .ok_or_else(|| CoreError::geometry("Mount a telescopic fork before studying its travel"))?;
    let configured = suspension["compression_mm"].as_f64().unwrap();
    let geometry = &solved["geometry"];
    let origin = vector(&geometry["points"]["head_top"])?;
    let axis = vector(&geometry["steering_axis"])?;
    let turn = rotation(origin, axis, angle);
    let unturn = rotation(origin, axis, -angle);
    let rotate = |point| if angle == 0. { point } else { turn(point) };
    let inverse = |point| if angle == 0. { point } else { unturn(point) };
    let wheel = &solved["wheels"]["front"];
    let center = vector(&wheel["center_mm"])?;
    let profile: Vec<[f64; 2]> = serde_json::from_value(wheel["profiles"]["tire"].clone())
        .map_err(|_| CoreError::geometry("Invalid tire section"))?;
    let radius = profile.iter().map(|p| p[1]).fold(0., f64::max);
    let front = FrontStudy::parse(solved, origin, axis)?;
    let crown = vector(&geometry["points"]["fork_crown"])?;
    let primitives = solved["front_end"]["primitives"].as_array().unwrap();
    let blade = primitives
        .iter()
        .find(|p| p["id"] == "fork_blade_left")
        .ok_or_else(|| CoreError::geometry("Missing suspension slider envelope"))?;
    let slider_top = vector(&blade["start_mm"])?;
    let slider_end = vector(&blade["end_mm"])?;

    let divisions = ((travel / max_step).ceil() as u32).max(1);
    let mut positions: Vec<f64> = (0..=divisions)
        .map(|i| travel * (f64::from(i) / f64::from(divisions)))
        .collect();
    positions.push(configured);
    positions.sort_by(f64::total_cmp);
    positions.dedup();
    let selected = positions.iter().position(|&p| p == configured).unwrap();
    let samples = positions
        .iter()
        .map(|&compression| {
            // Compression along the steering axis commutes with rotation about that axis.
            let shift = scale(axis, compression - configured);
            let axle = add(center, shift);
            let clearances = front.tire_clearances(
                |p| tire_distance(p, axle, &profile),
                &inverse,
                &rotate,
                tolerance,
            )?;
            let path = [crown, add(slider_top, shift), add(slider_end, shift), axle].map(rotate);
            Ok(
                json!({"compression_mm":compression, "front_axle_mm":path[3],
                "fork_path_mm":path, "clearances":clearances}),
            )
        })
        .collect::<CoreResult<Vec<_>>>()?;
    let clearances: Map<String, Value> = ["tire_to_down_tube", "crown_to_tire"]
        .into_iter()
        .map(|pair| {
            let bound = |row: &Value, key: &str| row["clearances"][pair][key].as_f64().unwrap();
            let (index, worst) = samples
                .iter()
                .enumerate()
                .min_by_key(|(_, row)| (bound(row, "upper_mm") * 1e8).round() as i64)
                .unwrap();
            let upper = bound(worst, "upper_mm");
            // Translating a signed distance field by d changes its value by at most d.
            let lower = samples
                .windows(2)
                .zip(positions.windows(2))
                .map(|(rows, positions)| {
                    motion_lower(
                        bound(&rows[0], "lower_mm"),
                        bound(&rows[1], "lower_mm"),
                        positions[1] - positions[0],
                    )
                })
                .fold(f64::INFINITY, f64::min);
            (
                pair.into(),
                json!({"lower_mm":lower, "upper_mm":upper, "status":status(lower, upper),
                "worst_sample_index":index, "worst_sample_mm":positions[index],
                "within_tolerance":upper-lower <= tolerance}),
            )
        })
        .collect();
    let mut result = json!({"travel_mm":travel, "configured_sample_index":selected,
        "max_step_mm":max_step, "tolerance_mm":tolerance, "samples":samples,
        "clearances":clearances, "tire_radius_mm":radius, "down_tube":front.tube_scene()});
    if angle != 0. {
        let rotate_offset = rotation([0.; 3], axis, angle);
        result["steering_angle_deg"] = json!(angle);
        result["tire_outline_offsets_mm"] = json!(tire_vertices([0.; 3], &profile, &rotate_offset));
    }
    Ok(result)
}
