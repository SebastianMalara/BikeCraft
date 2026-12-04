use super::*;
fn resources() -> Resources {
    Resources::from_catalog(
        &serde_json::from_str(include_str!("../../../../src/bikecraft/data/catalog.json")).unwrap(),
    )
    .unwrap()
}
fn mounted() -> Value {
    let mut d: Value = serde_json::from_str(include_str!(
        "../../../../examples/albarda-custom-assembly.json"
    ))
    .unwrap();
    d["front_end"] = json!({});
    d["seating"] = json!({});
    d["drivetrain"] = json!({"front_derailleur":{},"rear_derailleur":{},"pedal_fit":{"right":{}}});
    d["rider"] = json!({});
    d["brakes"] = json!({"front":{},"rear":{"kind":"rim"}});
    d
}
#[test]
fn compact_fields_use_panel_transactions() {
    let res = resources();
    let mut bike = mounted();
    // Separate accessory fixtures avoid unrelated clearance calculations.
    for (id, key, new, config) in [
        ("wheel.front", "rim_bsd_mm", 624., json!({})),
        ("fork", "fork_offset", 54., json!({})),
        ("stem", "stem_angle_deg", 9., json!({})),
        ("headset", "spacer_stack_mm", 24., json!({})),
        ("handlebar", "handlebar_width_mm", 710., json!({})),
        ("saddle", "saddle_fore_aft_mm", 2., json!({})),
        ("post", "exposed_length_mm", 225., json!({})),
        ("crankset", "crank_length_mm", 171., json!({})),
        ("chainring:0", "teeth", 36., json!({})),
        ("cassette:4", "teeth", 20., json!({})),
        ("chain", "chain_pitch_mm", 13., json!({})),
        ("pedals", "pedal_width_mm", 91., json!({})),
        ("shoe_right", "fore_aft_mm", 96., json!({})),
        ("front-derailleur", "mount_height_mm", 106., json!({})),
        ("rear-derailleur", "cage_length_mm", 78., json!({})),
        ("brake:rear", "pad_drop_mm", 10., json!({})),
        ("brake:front", "rotor_diameter_mm", 180., json!({})),
        ("rider", "torso_deg", 41., json!({})),
        ("rack", "deck_height_mm", 390., json!({"rack":{}})),
        (
            "frame_bag",
            "offset_x_mm",
            2.,
            json!({"cargo":{"frame_bag":{}}}),
        ),
        (
            "rack_load",
            "height_mm",
            100.,
            json!({"rack":{},"cargo":{"rack_load":{}}}),
        ),
        (
            "pannier_left",
            "width_mm",
            100.,
            json!({"rack":{},"cargo":{"pannier_left":{}}}),
        ),
        (
            "fender:front",
            "gap_mm",
            16.,
            json!({"fenders":{"front":{}}}),
        ),
        ("pump", "distance_mm", 44., json!({"pump":{}})),
        (
            "accessory:bottle",
            "distance_mm",
            140.,
            json!({"accessories":[{"id":"bottle"}]}),
        ),
        (
            "guide:a",
            "distance_mm",
            135.,
            json!({"cables":{"guides":[{"id":"a"}]}}),
        ),
        (
            "route:a",
            "diameter_mm",
            5.,
            json!({"cables":{"routes":[{"id":"a","waypoints":[[0,-50,100],[250,-20,240]]}]}}),
        ),
    ] {
        let mut doc = bike.clone();
        doc.as_object_mut()
            .unwrap()
            .extend(config.as_object().unwrap().clone());
        let changed = change(
            &json!({"document":doc,"part":id,"field":key,"value":new}),
            &res,
        )
        .unwrap_or_else(|e| panic!("{id}/{key}: {e:?}"));
        let field = changed["editable_parts"][id]["primary"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["key"] == key)
            .unwrap();
        assert_eq!(field["value"].as_f64(), Some(new), "{id}/{key}");
        if key == "rim_bsd_mm" {
            assert_eq!(changed["document"]["wheels"]["front"]["tire_bsd_mm"], new);
        }
    }
    bike["frame"]["constraints"]["frame_locked"] = json!(true);
    assert!(change(
        &json!({"document":bike,"part":"stem","field":"stem_length_mm","value":120}),
        &res
    )
    .is_err());
}

#[test]
fn projections_and_rejected_edits_keep_component_identity() {
    let res = resources();
    let d = mounted();
    let r = preview_switchable(&d, "cockpit", &res).unwrap();
    let id = "component/handlebar/handlebar_width_mm";
    let mut desired = r["document"].clone();
    desired["front_end"]["handlebar_width_mm"] = json!(730.);
    let target =
        preview_switchable(&desired, "cockpit", &res).unwrap()["drawing_nodes"][id]["xy"].clone();
    let moved = change(
        &json!({"document":d,"view":"cockpit","node":id,"target":target}),
        &res,
    )
    .unwrap();
    assert!(
        (moved["document"]["front_end"]["handlebar_width_mm"]
            .as_f64()
            .unwrap()
            - 730.)
            .abs()
            < 0.01
    );
    assert!(change(
        &json!({"document":d,"part":"stem","field":"fork_length","value":400}),
        &res
    )
    .is_err());
    assert!(change(
        &json!({"document":d,"part":"stem","field":"stem_length_mm","value":-9}),
        &res
    )
    .is_err());
    let mut locked = d.clone();
    locked["frame"]["constraints"]["locked_fields"] = json!(["fork_length"]);
    assert!(change(
        &json!({"document":locked,"part":"fork","field":"fork_length","value":420}),
        &res
    )
    .is_err());
}

#[test]
fn study_wheels_and_forks_follow_their_own_ground_datums() {
    let res = resources();
    for (family, config, field) in [
        ("tandem", json!({"chain_pitch_mm":12.7}), "front_bsd"),
        (
            "long_john",
            json!({"front_offset_x_mm":720.}),
            "front_tire_radius_mm",
        ),
    ] {
        let doc = bikecraft_core::special_frames::apply(
            &json!({"family":family,"variant":"diamond","configuration":config}),
            &res,
        )
        .unwrap()["document"]
            .clone();
        let base = preview_switchable(&doc, "side", &res).unwrap();
        let id = format!("component/wheel.front/{field}");
        let start = &base["drawing_nodes"][&id]["xy"];
        assert!(start.is_array());
        let moved = change(&json!({"document":doc,"node":id,"increment":1}), &res).unwrap();
        assert_ne!(moved["drawing_nodes"][&id]["xy"], *start);
        assert_eq!(moved["document"]["special_frame"]["variant"], "diamond");
        assert!(moved["editable_parts"]["fork"]["component"] == true);
    }
}

#[test]
fn pannier_height_moves_the_free_edge_below_the_hooks() {
    let res = resources();
    let mut doc = mounted();
    doc["rack"] = json!({});
    doc["cargo"] = json!({"pannier_right":{}});
    let base = preview_switchable(&doc, "side", &res).unwrap();
    let node = "component/pannier_right/height_mm";
    let start = base["drawing_nodes"][node]["xy"].as_array().unwrap();
    let target = [start[0].as_f64().unwrap(), start[1].as_f64().unwrap() + 5.];
    let moved = change(&json!({"document":doc,"node":node,"target":target}), &res).unwrap();
    assert!(
        moved["document"]["cargo"]["pannier_right"]["height_mm"]
            .as_f64()
            .unwrap()
            > base["document"]["cargo"]["pannier_right"]["height_mm"]
                .as_f64()
                .unwrap()
                + 4.
    );
}

#[test]
fn rider_side_drawing_uses_profile_estimates_omits_plan_views_and_respects_ground_pitch() {
    let res = resources();
    let mut doc = mounted();
    // Sloped ground (different tire heights) ensures rider_point does not double-rotate.
    doc["wheels"]["front"]["tire_height_mm"] = json!(52.);
    doc["wheels"]["rear"]["tire_height_mm"] = json!(32.);
    let est = bikecraft_core::anthropometry::estimate_avatar_from_body(
        bikecraft_core::anthropometry::BodyInputs {
            height_mm: Some(1780.),
            inseam_mm: Some(842.),
            torso_mm: Some(610.),
            arm_mm: Some(640.),
            foot_mm: Some(271.),
            reference_group: None,
        },
    );
    doc["rider"] = json!({
        "avatar_basis": "profile_estimated",
        "thigh_mm": est.thigh_mm.unwrap(),
        "shank_mm": est.shank_mm.unwrap(),
        "torso_mm": est.torso_mm.unwrap(),
        "upper_arm_mm": est.upper_arm_mm.unwrap(),
        "forearm_mm": est.forearm_mm.unwrap(),
        "nominal_foot_mm": est.nominal_foot_mm.unwrap(),
        "nominal_heel_to_pedal_mm": est.nominal_heel_to_pedal_mm.unwrap(),
        "ankle_above_sole_mm": est.ankle_above_sole_mm.unwrap(),
        "body_measurements": {
            "protocol": "bikecraft-body-v1",
            "provenance": "self_measured",
            "height_mm": 1780.,
            "inseam_mm": 842.,
            "torso_mm": 610.,
            "arm_mm": 640.,
            "foot_mm": 271.
        }
    });
    let side = preview_switchable(&doc, "side", &res).unwrap();
    assert!(side["svg"]
        .as_str()
        .unwrap()
        .contains(r#"data-rider="rider" data-rider-basis="profile_estimated""#));
    assert_eq!(side["rider_drawing"]["status"], "ready");
    assert_eq!(side["rider_drawing"]["avatar_basis"], "profile_estimated");
    assert_eq!(side["rider_drawing"]["view_supported"], true);

    // Shoulder in preview matches rider_study ground coordinates exactly (no double pitch rotation).
    let study = bikecraft_core::rider_study(&doc, None, None, None, &res).unwrap();
    let study_shoulder = study["pose"]["shoulder_xz_mm"].as_array().unwrap();
    let preview_shoulder = side["rider_shoulder"].as_array().unwrap();
    assert!(
        (preview_shoulder[0].as_f64().unwrap() - study_shoulder[0].as_f64().unwrap()).abs() < 1e-9
    );
    assert!(
        (preview_shoulder[2].as_f64().unwrap() - study_shoulder[1].as_f64().unwrap()).abs() < 1e-9
    );

    // Plan views never draw the rider and report view_supported = false.
    for view in ["top", "seat_plan", "cockpit"] {
        let plan = preview_switchable(&doc, view, &res).unwrap();
        assert!(
            !plan["svg"].as_str().unwrap().contains("data-rider="),
            "{view} omits rider"
        );
        assert_eq!(plan["rider_drawing"]["view_supported"], false);
    }

    // Taller profile updates rendered shoulder coordinates.
    let mut taller = doc.clone();
    let tall = bikecraft_core::anthropometry::estimate_avatar_from_body(
        bikecraft_core::anthropometry::BodyInputs {
            torso_mm: Some(710.),
            inseam_mm: Some(920.),
            arm_mm: Some(700.),
            foot_mm: Some(285.),
            ..Default::default()
        },
    );
    taller["rider"]["torso_mm"] = json!(tall.torso_mm.unwrap());
    taller["rider"]["thigh_mm"] = json!(tall.thigh_mm.unwrap());
    taller["rider"]["shank_mm"] = json!(tall.shank_mm.unwrap());
    let side_tall = preview_switchable(&taller, "side", &res).unwrap();
    assert_ne!(side_tall["rider_shoulder"], side["rider_shoulder"]);

    // Missing contact points report exact missing list and draw no avatar.
    let mut bare = doc.clone();
    bare["seating"] = Value::Null;
    bare["drivetrain"] = Value::Null;
    let missing = preview_switchable(&bare, "side", &res).unwrap();
    assert!(!missing["svg"].as_str().unwrap().contains("data-rider="));
    assert_eq!(missing["rider_drawing"]["status"], "missing_components");
    assert_eq!(
        missing["rider_drawing"]["missing"],
        json!(["seating", "drivetrain"])
    );
}
