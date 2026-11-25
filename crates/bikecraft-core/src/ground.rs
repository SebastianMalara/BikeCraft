//! Rigid placement from frame construction axes to horizontal ground axes.
//! Both coordinate systems keep the bottom bracket at the origin. Keeping the
//! vertical datum separate also permits rotating directions with the same map.
use crate::{CoreError, CoreResult};

#[derive(Clone, Copy)]
pub struct GroundPose {
    pub pitch: f64,
    sin: f64,
    cos: f64,
}

impl GroundPose {
    pub fn solve(front: [f64; 3], rear: [f64; 3], rf: f64, rr: f64) -> CoreResult<Self> {
        let dx = front[0] - rear[0];
        let dz = front[2] - rear[2];
        let ratio = (rf - rr) / dx.hypot(dz);
        if !ratio.is_finite() || ratio.abs() >= 1. {
            return Err(CoreError::geometry(
                "Wheel envelopes cannot share a ground plane",
            ));
        }
        Ok(Self::from_pitch(ratio.asin() - dz.atan2(dx)))
    }

    pub fn from_pitch(pitch: f64) -> Self {
        let (sin, cos) = pitch.sin_cos();
        Self { pitch, sin, cos }
    }

    pub fn place(self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        [x * self.cos - z * self.sin, y, x * self.sin + z * self.cos]
    }
}

use serde_json::{json, Value};

impl GroundPose {
    pub fn for_geometry(geometry: &Value) -> Self {
        Self::from_pitch(
            geometry["ground_pitch_deg"]
                .as_f64()
                .expect("solved pitch")
                .to_radians(),
        )
    }

    fn vector(self, value: &mut Value) {
        if let Ok(point) = serde_json::from_value::<[f64; 3]>(value.clone()) {
            *value = json!(self.place(point));
        }
    }

    /// Project resolved geometry, never a document, a stock profile or a list
    /// of sizes. Section profiles and sketch coordinates stay in their local
    /// planes. Points and directions share the BB origin.
    pub(crate) fn spatial_fields(self, node: &mut Value) {
        if let Some(rows) = node.as_array_mut() {
            for row in rows {
                self.spatial_fields(row);
            }
            return;
        }
        let Some(object) = node.as_object_mut() else {
            return;
        };
        if object.get("kind").and_then(Value::as_str) == Some("fender_shell") {
            if let Some(angle) = object.get_mut("start_deg") {
                *angle = json!(angle.as_f64().unwrap() + self.pitch.to_degrees());
            }
        }
        if let Some(angle) = object.get_mut("center_angle_deg") {
            if let Some(value) = angle.as_f64() {
                *angle = json!(value + self.pitch.to_degrees());
            }
        }
        for (name, value) in object {
            match name.as_str() {
                "start"
                | "end"
                | "origin_mm"
                | "start_mm"
                | "end_mm"
                | "center_mm"
                | "carrier_origin_mm"
                | "rear_axle_mm"
                | "surface_mm"
                | "start_face_mm"
                | "end_face_mm"
                | "mouth_center_mm"
                | "floor_center_mm"
                | "axis_origin_mm"
                | "cage_center_mm"
                | "guide_center_mm"
                | "tension_center_mm"
                | "pedal_axis_point_mm"
                | "sole_reference_mm"
                | "heel_mm"
                | "toe_mm"
                | "pedal_contact_mm"
                | "axis"
                | "axis_u"
                | "axis_v"
                | "x_axis"
                | "y_axis"
                | "z_axis"
                | "normal"
                | "tangent"
                | "inward_axis"
                | "seam_direction"
                | "quarter_turn_direction"
                | "rotor_center_mm"
                | "mount_center_mm"
                | "host_center_mm"
                | "mount_axis"
                | "outward"
                | "deck_center_mm"
                | "upper_mm"
                | "lower_mm"
                | "upper_deck_mm"
                | "lower_deck_mm"
                | "base_mm"
                | "face_mm"
                | "eyelet_mm"
                | "shell_contact_mm"
                | "surface_anchor_mm"
                | "witness_mm"
                | "witness_center_mm"
                | "point_mm"
                | "steering_axis" => self.vector(value),
                "pad_centers_mm" | "axis_mm" | "bolt_centers_mm" | "points" | "samples"
                | "points_mm" | "seat_path" => {
                    if let Some(rows) = value.as_array_mut() {
                        for row in rows {
                            self.vector(row);
                        }
                    }
                }
                "datums" => {
                    if let Some(datums) = value.as_object_mut() {
                        for datum in datums.values_mut() {
                            if datum.is_object() {
                                self.spatial_fields(datum);
                            } else if datum.get(0).is_some_and(Value::is_array) {
                                for point in datum.as_array_mut().unwrap() {
                                    self.vector(point);
                                }
                            } else {
                                self.vector(datum);
                            }
                        }
                    }
                }
                "outline_xz_mm" => {
                    for point in value.as_array_mut().into_iter().flatten() {
                        let [x, z]: [f64; 2] =
                            serde_json::from_value(point.clone()).expect("sleeve outline");
                        let [x, _, z] = self.place([x, 0., z]);
                        *point = json!([x, z]);
                    }
                }
                "stock" | "configuration" | "parameters" | "section" | "profiles" | "profile"
                | "ground_points" | "ground_metrics" | "clearance" | "mass_properties" => {}
                _ if value.is_object() || value.is_array() => self.spatial_fields(value),
                _ => {}
            }
        }
    }

    pub fn geometry_in_axes(self, mut local: Value) -> Value {
        self.spatial_fields(&mut local);
        for point in local["points"].as_object_mut().unwrap().values_mut() {
            self.vector(point);
        }
        if let Some(dropouts) = local.pointer_mut("/rear_triangle/dropouts") {
            dropouts["plate_x_axis"] = json!(self.place([1., 0., 0.]));
            dropouts["plate_z_axis"] = json!(self.place([0., 0., 1.]));
        }
        local
    }

    pub fn geometry(self, local: Value) -> Value {
        let mut local = self.geometry_in_axes(local);
        local["coordinates"] =
            json!("BB origin; X horizontal forward, Y left, Z vertical; millimetres");
        local
    }

    pub fn components(self, assembly: &mut Value) {
        for family in [
            "wheels",
            "front_end",
            "seating",
            "brakes",
            "drivetrain",
            "accessories",
            "fenders",
            "pump",
            "rack",
            "cables",
            "cargo",
        ] {
            if let Some(component) = assembly.get_mut(family) {
                self.spatial_fields(component);
            }
        }
        let seat = &mut assembly["seating"];
        if seat.is_object() {
            let reference = seat["datums"]["saddle_reference"].clone();
            seat["metrics"]["saddle_vertical_mm"] = reference[2].clone();
            seat["metrics"]["saddle_setback_mm"] = json!(-reference[0].as_f64().unwrap());
        }
    }

    pub fn interfaces(self, mut datums: Value) -> Value {
        self.spatial_fields(&mut datums);
        for field in [
            "upper_seat_tangent_angle_deg",
            "declared_seat_chord_angle_deg",
        ] {
            datums[field] = json!(datums[field].as_f64().unwrap() - self.pitch.to_degrees());
        }
        datums
    }
}

/// Ground-referenced field values at the actual mounted pose, including sag.
/// Intrinsic lengths and joint fractions are invariant under the rigid pitch.
pub fn controls(
    spec: &crate::models::FrameSpec,
    geometry: &Value,
    assembly: Option<&Value>,
) -> Value {
    let metrics = &geometry["ground_metrics"];
    let points = &geometry["ground_points"];
    let angle = metrics["effective_seat_angle_deg"]
        .as_f64()
        .unwrap()
        .to_radians();
    let reach = metrics["reach_mm"].as_f64().unwrap();
    let stack = metrics["stack_mm"].as_f64().unwrap();
    let mut controls = json!({
        "head_angle":metrics["effective_head_angle_deg"], "seat_angle":metrics["effective_seat_angle_deg"],
        "stack":stack,"reach":reach,"effective_top_tube":reach+stack/angle.tan(),
        "front_center":metrics["front_center_ground_mm"],"rear_horizontal":metrics["rear_center_ground_mm"],
        "bb_drop":metrics["bb_drop_mm"],"bb_height":metrics["bb_height_mm"]
    });
    let start = if spec.has_top_tube() {
        &geometry["tubes"]["top_tube"]["start"]
    } else {
        &points["top_seat_joint"]
    };
    let end = &points["top_head_joint"];
    controls["top_tube_angle"] = json!((end[2].as_f64().unwrap() - start[2].as_f64().unwrap())
        .atan2(end[0].as_f64().unwrap() - start[0].as_f64().unwrap())
        .to_degrees());
    if let Some(assembly) = assembly {
        for (prefix, datum) in [
            ("saddle", "extended_saddle_reference"),
            ("clamp", "extended_clamp"),
        ] {
            let point = &assembly["seating"]["datums"][datum];
            if point.is_array() {
                controls[format!("{prefix}_x")] = point[0].clone();
                controls[format!("{prefix}_z")] = point[2].clone();
            }
        }
        let bar = &assembly["front_end"]["datums"]["handlebar_center"];
        if bar.is_array() {
            controls["handlebar_x"] = bar[0].clone();
            controls["handlebar_z"] = bar[2].clone();
            let hand = serde_json::from_value(assembly["front_end"]["datums"]["hand_left"].clone())
                .unwrap();
            controls["bb_to_hands_angle"] = json!(crate::frontend::hand_polar(hand).1);
        }
        if assembly["ground"]["pedal_axle_height_mm"].is_number() {
            controls["pedal_axle_height"] = assembly["ground"]["pedal_axle_height_mm"].clone();
        }
    }
    controls
}

fn measure(document: &Value, res: &crate::Resources) -> CoreResult<Value> {
    let effective = if document["assembly_version"].is_number() {
        crate::assembly::effective_geometry(document)?
    } else {
        document["geometry"].clone()
    };
    let spec = crate::models::frame_spec(&effective)?;
    let mut assembly = if document["assembly_version"].is_number() {
        Some(crate::assembly::solve(document, res)?)
    } else {
        None
    };
    let geometry = if let Some(a) = &mut assembly {
        a["geometry"].take()
    } else {
        crate::geometry::solve(&spec, res)?
    };
    let pose = GroundPose::for_geometry(&geometry);
    if let Some(a) = &mut assembly {
        pose.components(a);
    }
    Ok(controls(&spec, &pose.geometry(geometry), assembly.as_ref()))
}

pub fn check_locks(before: &Value, after: &Value, resources: &crate::Resources) -> CoreResult<()> {
    let frame = before.get("frame").unwrap_or(before);
    let Some(locks) = frame["constraints"]["locked_fields"]
        .as_array()
        .filter(|locks| !locks.is_empty())
    else {
        return Ok(());
    };
    let initial = measure(before, resources)?;
    let final_values = measure(after, resources)?;
    for key in locks.iter().filter_map(Value::as_str) {
        if let (Some(a), Some(b)) = (initial[key].as_f64(), final_values[key].as_f64()) {
            if (a - b).abs() > 1e-5 {
                return Err(CoreError::geometry(format!(
                    "Locked geometry fields cannot change: {key}"
                )));
            }
        }
    }
    Ok(())
}

/// Translate editable ground readings back to fabrication drivers by probing
/// ordinary, validated transactions on the original document. Iterations never
/// escape to undo history or persistence. A non-invertible request is atomic.
pub fn edit(document: &Value, payload: &Value, res: &crate::Resources) -> CoreResult<Value> {
    let targets = payload["ground_targets"]
        .as_object()
        .ok_or_else(|| CoreError::validation("Expected ground dimension targets"))?;
    let mut trial = payload.clone();
    trial.as_object_mut().unwrap().remove("ground_targets");
    let drivers = targets
        .iter()
        .map(|(key, value)| {
            let path = match key.as_str() {
                "saddle_x" | "clamp_x" => "/seating_changes/position_control/x_mm".to_owned(),
                "saddle_z" | "clamp_z" => "/seating_changes/position_control/z_mm".to_owned(),
                _ if trial["values"][key].is_number() => format!("/values/{key}"),
                _ => format!("/changes/{key}"),
            };
            if !trial.pointer(&path).is_some_and(Value::is_number) {
                return Err(CoreError::validation(
                    "Ground dimension needs an active numeric driver",
                ));
            }
            let target = value
                .as_f64()
                .filter(|x| x.is_finite())
                .ok_or_else(|| CoreError::validation("Invalid ground dimension"))?;
            if key == "bb_to_hands_angle" && (target <= -180. || target > 180.) {
                return Err(CoreError::geometry(
                    "Hand distance must be positive and angle in (-180, 180]",
                ));
            }
            Ok((path, key, target))
        })
        .collect::<CoreResult<Vec<_>>>()?;
    let solve = |p: &Value| -> CoreResult<(Value, Value)> {
        let doc = crate::assembly::apply_geometry(document, p, res)?;
        let readings = measure(&doc, res)?;
        Ok((doc, readings))
    };
    let (mut fitted, mut readings) = solve(&trial)?;
    for _ in 0..24 {
        let mut satisfied = true;
        for (path, key, target) in &drivers {
            let key = key.as_str();
            let current = readings[key]
                .as_f64()
                .ok_or_else(|| CoreError::validation("Unknown ground dimension"))?;
            let error = target - current;
            if error.abs() < 0.000001 {
                continue;
            }
            satisfied = false;
            let base = trial.pointer(path).unwrap().as_f64().unwrap();
            let mut probe = trial.clone();
            let mut slope = None;
            for h in [0.001, -0.001] {
                *probe.pointer_mut(path).unwrap() = json!(base + h);
                if let Ok((_, measured)) = solve(&probe) {
                    let gradient = (measured[key].as_f64().unwrap() - current) / h;
                    if gradient.abs() > 1e-8 {
                        slope = Some(gradient);
                        break;
                    }
                }
            }
            let step = error
                / slope.ok_or_else(|| {
                    CoreError::geometry(format!(
                        "Cannot satisfy ground dimension {key} with the active constraints"
                    ))
                })?;
            let mut found = None;
            for fraction in [1., 0.5, 0.25, 0.125, 0.0625] {
                *probe.pointer_mut(path).unwrap() = json!(base + fraction * step);
                if let Ok((d, m)) = solve(&probe) {
                    if (target - m[key].as_f64().unwrap()).abs() < error.abs() {
                        found = Some((d, m));
                        break;
                    }
                }
            }
            (fitted, readings) = found.ok_or_else(|| {
                CoreError::geometry(format!(
                    "Ground dimension {key} is outside the allowed geometry"
                ))
            })?;
            *trial.pointer_mut(path).unwrap() = probe.pointer(path).unwrap().clone();
        }
        if satisfied {
            check_locks(document, &fitted, res)?;
            return Ok(fitted);
        }
    }
    Err(CoreError::geometry(
        "Ground dimensions conflict with the active driving mode or locks",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{assembly, documents, geometry, models::frame_spec, Resources};

    #[test]
    fn tire_contacts_and_fabrication_lengths_survive_transactions_and_reopen() {
        let resources = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        for radius_difference in [0., 15., -22.] {
            let mut doc = documents::load_document(&json!({
                "rear_tire_height":44., "front_tire_height":44.+radius_difference,
                "chainstay_layout":"tubular","bb_drop":122.348
            }))
            .unwrap();
            doc["constraints"]["locked_fields"] = json!(["head_length"]);
            for changes in [
                json!({"reach":395.}),
                json!({"stack":620.}),
                json!({"seat_angle":71.}),
                json!({"bb_drop":96.}),
                json!({"chainstay":449.}),
                json!({"top_joint_inset":22.}),
                json!({"down_joint_inset":25.}),
                json!({"seat_joint_inset":12.}),
            ] {
                doc = assembly::apply_geometry(&doc, &json!({"changes":changes}), &resources)
                    .unwrap();
                let reopened = documents::load_document(&doc).unwrap();
                let spec = frame_spec(&reopened["geometry"]).unwrap();
                let local = geometry::solve(&spec, &resources).unwrap();
                let placed = GroundPose::for_geometry(&local).geometry(local.clone());
                let points = &placed["points"];
                let point = |key: &str| -> [f64; 3] {
                    serde_json::from_value(points[key].clone()).unwrap()
                };
                let f = point("front_axle");
                let r = point("rear_axle");
                assert!((f[2] - r[2] - radius_difference).abs() < 1e-9);
                assert!(
                    (geometry::norm(geometry::sub(point("fork_crown"), f)) - spec.fork_length)
                        .abs()
                        < 1e-9
                );
                assert!(
                    (geometry::norm(geometry::sub(point("head_top"), point("head_bottom")))
                        - spec.head_length)
                        .abs()
                        < 1e-9
                );
                assert_eq!(spec.head_length, 155.);
                assert!(
                    (placed["ground_metrics"]["wheelbase_mm"].as_f64().unwrap() - f[0] + r[0])
                        .abs()
                        < 1e-9
                );
            }
            assert!(assembly::apply_geometry(
                &doc,
                &json!({"changes":{"head_length":150.}}),
                &resources
            )
            .is_err());
            let g = &doc["geometry"];
            let targeted = assembly::apply_geometry(
                &doc,
                &json!({"changes":{"reach":g["reach"],"stack":g["stack"]},
                "ground_targets":{"reach":388.,"stack":615.}}),
                &resources,
            )
            .unwrap();
            let ground = measure(&targeted, &resources).unwrap();
            assert!((ground["reach"].as_f64().unwrap() - 388.).abs() < 1e-6);
            assert!((ground["stack"].as_f64().unwrap() - 615.).abs() < 1e-6);
            assert!(assembly::apply_geometry(
                &doc,
                &json!({"changes":{"reach":g["reach"]},"ground_targets":{"reach":4000.}}),
                &resources
            )
            .is_err());
        }
    }
}
