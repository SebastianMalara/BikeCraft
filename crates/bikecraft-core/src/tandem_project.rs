//! Material tandem. The ordinary BB and rear stays belong to the stoker.
use crate::{documents, geometry, models, projects, CoreError, CoreResult, Resources};
use serde_json::{json, Value};

pub(crate) fn apply(
    payload: &Value,
    family: &Value,
    variant: &str,
    resources: &Resources,
) -> CoreResult<Value> {
    let mut inputs = family["launch_fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["key"].as_str().unwrap().to_owned(), f["default"].clone()))
        .collect::<serde_json::Map<_, _>>();
    if let Some(config) = payload.get("configuration") {
        for (key, value) in config
            .as_object()
            .ok_or_else(|| CoreError::validation("Expected tandem dimensions"))?
        {
            let field = family["launch_fields"]
                .as_array()
                .unwrap()
                .iter()
                .find(|f| f["key"] == *key)
                .ok_or_else(|| CoreError::validation(format!("Unknown tandem dimension: {key}")))?;
            if !value.as_f64().is_some_and(|v| {
                (field["min"].as_f64().unwrap()..=field["max"].as_f64().unwrap()).contains(&v)
            }) {
                return Err(CoreError::validation(format!(
                    "Outside tandem layout range: {key}"
                )));
            }
            inputs.insert(key.clone(), value.clone());
        }
    }
    let mut doc = projects::new(
        "gravel",
        Some(payload["name"].as_str().unwrap_or("Tandem")),
        resources,
    )?;
    doc["geometry"]
        .as_object_mut()
        .unwrap()
        .remove("seat_stay_drop");
    doc["evidence"]
        .as_object_mut()
        .unwrap()
        .remove("seat_stay_drop");
    if let Some(patch) = payload.get("geometry") {
        doc = projects::apply_geometry(&doc, &json!({"changes":patch}), resources)?;
    }
    let g = &mut doc["geometry"];
    let spacing = inputs["boom_x_mm"].as_f64().unwrap();
    let captain_z = -inputs["stoker_bb_z_mm"].as_f64().unwrap();
    let captain_angle = g["seat_angle"].as_f64().unwrap().to_radians();
    let captain_length = g["seat_length"].as_f64().unwrap();
    let width = g["bb_width"].as_f64().unwrap();
    let joint = |id: &str, x: f64, y: f64, z: f64| json!({"id":id,"position_mm":[x,y,z]});
    let mut joints = vec![
        joint("captain-bb-left", spacing, width / 2., captain_z),
        joint("captain-bb-drive", spacing, -width / 2., captain_z),
        joint(
            "captain-seat-top",
            spacing - captain_length * captain_angle.cos(),
            0.,
            captain_z + captain_length * captain_angle.sin(),
        ),
    ];
    let at = |id: &str, f: f64| json!({"tube":id,"fraction":f});
    let tube = |id: &str, start: Value, end: Value, d: f64, w: f64| json!({"id":id,"start":start,"end":end,"diameter_mm":d,"wall_mm":w});
    let captain = at("captain-bb", 0.5);
    let rear = at("bb_shell", 0.5);
    let seat = at("captain-seat", 0.96);
    let stoker_seat_station = 1.
        - g["seat_joint_inset"].as_f64().unwrap()
            / inputs["stoker_seat_length_mm"].as_f64().unwrap();
    let mut tubes = vec![
        tube(
            "captain-bb",
            at("joint:captain-bb-drive", 0.),
            at("joint:captain-bb-left", 0.),
            54.,
            3.,
        ),
        tube(
            "captain-seat",
            captain.clone(),
            at("joint:captain-seat-top", 0.),
            35.,
            1.4,
        ),
        tube("timing-boom", rear.clone(), captain.clone(), 50., 1.8),
        tube(
            "stoker-upper",
            at("seat_tube", stoker_seat_station),
            seat.clone(),
            35.,
            1.3,
        ),
        tube("stoker-diagonal", rear, at("captain-seat", 0.86), 38., 1.5),
    ];
    if variant == "branched" {
        tubes.push(tube(
            "captain-beam",
            at("captain-seat", 0.7),
            at("head_tube", 0.8),
            44.,
            1.6,
        ));
        tubes.push(tube(
            "captain-brace",
            captain,
            at("captain-beam", 0.45),
            30.,
            1.3,
        ));
    } else {
        tubes.push(tube(
            "captain-down",
            captain,
            at("head_tube", 0.12),
            42.,
            1.6,
        ));
        if variant == "mixte" {
            for (side, y) in [("left", 18.), ("drive", -18.)] {
                let id = format!("mixte-{side}");
                joints.push(joint(&id, spacing + 140., y, captain_z + 390.));
                let mid = at(&format!("joint:{id}"), 0.);
                tubes.push(tube(
                    &format!("{id}-rear"),
                    at("captain-seat", 0.62),
                    mid.clone(),
                    19.,
                    1.,
                ));
                tubes.push(tube(
                    &format!("{id}-front"),
                    mid,
                    at("head_tube", 0.55),
                    19.,
                    1.,
                ));
            }
        } else if variant == "step-through" {
            tubes.push(tube(
                "captain-low",
                at("captain-seat", 0.48),
                at("captain-down", 0.72),
                30.,
                1.2,
            ));
        } else {
            tubes.push(tube("captain-top", seat, at("head_tube", 0.9), 35., 1.3));
        }
    }
    g["reach"] = json!(g["reach"].as_f64().unwrap() + spacing);
    g["stack"] = json!(g["stack"].as_f64().unwrap() + captain_z);
    g["seat_length"] = inputs["stoker_seat_length_mm"].clone();
    g["seat_angle"] = inputs["stoker_seat_angle_deg"].clone();
    g["tandem_variant"] = json!(variant);
    g["topology"] =
        json!({"omit_top_tube":true,"omit_down_tube":true,"joints":joints,"extra_tubes":tubes});
    crate::longtail_project::material_rear(g.as_object_mut().unwrap());
    doc = documents::load_document(&doc)?;
    let frame = geometry::solve(&models::frame_spec(&doc["geometry"])?, resources)?;
    let frame = crate::ground::GroundPose::for_geometry(&frame).geometry(frame);
    Ok(
        json!({"family":"tandem","variant":variant,"document":doc,"tandem":{"inputs":inputs,"points":frame["points"],"members":frame["extra_tubes"],"wheelbase_mm":frame["ground_metrics"]["wheelbase_mm"]}}),
    )
}
