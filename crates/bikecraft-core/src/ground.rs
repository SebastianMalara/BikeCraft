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

    pub(crate) fn solve_forward(
        front: [f64; 3],
        rear: [f64; 3],
        rf: f64,
        rr: f64,
        message: &str,
    ) -> CoreResult<Self> {
        if front[0] <= rear[0] {
            return Err(CoreError::geometry(message));
        }
        Self::solve(front, rear, rf, rr).map_err(|_| CoreError::geometry(message))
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
                | "tool_axis"
                | "slot_axis"
                | "axis_u"
                | "axis_v"
                | "x_axis"
                | "y_axis"
                | "z_axis"
                | "normal"
                | "radial"
                | "corner_mm"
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
                | "flat_axis"
                | "tip_mm"
                | "pivot_mm"
                | "direction"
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
                "saddle_sections" => {
                    for section in value.as_array_mut().into_iter().flatten() {
                        for point in section.as_array_mut().into_iter().flatten() {
                            self.vector(point);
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

pub(crate) fn measure(document: &Value, res: &crate::Resources) -> CoreResult<Value> {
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
    let mut readings = controls(&spec, &pose.geometry(geometry), assembly.as_ref());
    if let Some(a) = assembly {
        if let Ok(hand) = serde_json::from_value(a["front_end"]["datums"]["hand_left"].clone()) {
            readings["bb_to_hands"] = json!(crate::frontend::hand_polar(hand).0);
        }
        if let (Ok(bar), Ok(seat)) = (
            serde_json::from_value(a["front_end"]["datums"]["handlebar_center"].clone()),
            serde_json::from_value(a["seating"]["datums"]["extended_saddle_reference"].clone()),
        ) {
            let (bb, saddle) = crate::frontend::handlebar_distances(bar, seat);
            readings["bb_to_handlebar"] = json!(bb);
            readings["saddle_to_handlebar"] = json!(saddle);
        }
    }
    readings["rear_axle_to_seat_tube"] = json!(crate::projects::rear_axle_to_seat_tube(&spec));
    if frame(document)["constraints"]["rear_mode"] == "rear_wheel_gap" {
        readings["rear_wheel_gap"] = crate::rear_gap::measure(&spec)["rear_wheel_gap_mm"].clone();
    }
    Ok(readings)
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

mod inverse;
pub use inverse::edit;

fn frame(document: &Value) -> &Value {
    document.get("frame").unwrap_or(document)
}

fn frame_mut(document: &mut Value) -> &mut Value {
    if document.get("frame").is_some() {
        &mut document["frame"]
    } else {
        document
    }
}

#[cfg(test)]
mod lock_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{assembly, documents, geometry, models::frame_spec, Resources};

    #[test]
    fn solve_forward_enforces_forward_axle_and_shared_validation() {
        let rear = [-420., 0., 70.];
        let front = [640., 0., 55.];
        let msg = "Family wheels cannot share a forward ground plane";
        let forward = GroundPose::solve_forward(front, rear, 251., 340., msg).unwrap();
        let shared = GroundPose::solve(front, rear, 251., 340.).unwrap();
        assert_eq!(forward.pitch, shared.pitch);
        assert_eq!(forward.place(rear), shared.place(rear));

        for (bad_front, bad_rear, rf, rr) in [
            ([rear[0], 0., 55.], rear, 251., 340.),
            ([rear[0] - 10., 0., 55.], rear, 251., 340.),
            ([rear[0] + 50., 0., 70.], rear, 250., 300.),
            ([f64::NAN, 0., 55.], rear, 251., 340.),
            (front, rear, f64::INFINITY, 340.),
        ] {
            let err = GroundPose::solve_forward(bad_front, bad_rear, rf, rr, msg)
                .err()
                .expect("invalid wheel pose must fail");
            assert_eq!(err.code, "geometry_error");
            assert_eq!(err.message, msg);
        }
    }

    #[test]
    fn ground_pose_rotates_feature_points_and_tool_directions_together() {
        let pose = GroundPose::from_pitch(15_f64.to_radians());
        let vector = [0., 0., 1.];
        let corner = [30., 0., 50.];
        let mut features = json!({
            "gussets": {"items": [{"corner_mm": corner}]},
            "cables": {"guides": [{
                "placement": {"radial": vector},
                "tool": {"tool_axis": vector, "slot_axis": [1., 0., 0.]}
            }]}
        });
        pose.spatial_fields(&mut features);
        let guide = &features["cables"]["guides"][0];
        assert_eq!(
            features["gussets"]["items"][0]["corner_mm"],
            json!(pose.place(corner))
        );
        assert_eq!(guide["placement"]["radial"], json!(pose.place(vector)));
        assert_eq!(guide["tool"]["tool_axis"], json!(pose.place(vector)));
        assert_eq!(guide["tool"]["slot_axis"], json!(pose.place([1., 0., 0.])));
    }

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
