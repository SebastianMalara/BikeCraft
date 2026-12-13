use super::*;
use crate::documents;

fn resources() -> Resources {
    Resources::from_catalog(
        &serde_json::from_str(include_str!("../../../../src/bikecraft/data/catalog.json")).unwrap(),
    )
    .unwrap()
}
fn preview(size: &str, res: &Resources) -> Value {
    let doc = projects::new(&format!("metal_endurance_road_{size}"), Some("Ridge"), res).unwrap();
    json!({"document":doc,"action":"preview","rules":{"height":1756,"height_step":50,"group":"male","clearance":50}})
}
fn apply(mut p: Value, res: &Resources) -> Value {
    let before = run(&p, res).unwrap();
    for row in before["rows"].as_array().unwrap() {
        if row["selected"] == true {
            assert!(row["error"].is_null(), "{} {}", row["label"], row["error"])
        }
    }
    p["action"] = json!("apply");
    p["expected"] = before["expected"].clone();
    run(&p, res).unwrap()["document"].take()
}

#[test]
fn every_starter_has_complete_miters() {
    let res = resources();
    for preset in projects::presets(&res).unwrap().as_array().unwrap() {
        let id = preset["id"].as_str().unwrap();
        let doc = projects::new(id, None, &res).unwrap();
        let spec = crate::models::frame_spec(&doc["geometry"]).unwrap();
        let frame = crate::geometry::solve(&spec, &res).unwrap();
        let mut joints = vec![
            "top_seat",
            "top_head",
            "down_head",
            "down_bb",
            "down_bb_seat",
            "seat_bb",
        ];
        if spec.rear_triangle.is_some() {
            joints.extend([
                "chain_left_bb",
                "chain_drive_bb",
                "seat_left_seat",
                "seat_drive_seat",
            ]);
        }
        for joint in joints {
            let report = crate::miters::study_resolved(
                &spec,
                &frame,
                joint,
                None,
                false,
                Default::default(),
                false,
            )
            .unwrap();
            assert_eq!(report["missing_generators"], 0, "{id} {joint}");
            assert_ne!(report["status"], "incomplete", "{id} {joint}");
        }
    }
}

#[test]
fn endurance_run_checks_ground_and_independent_rider_measurements() {
    let res = resources();
    let mut p = preview("m", &res);
    let result = run(&p, &res).unwrap();
    assert!(result.get("document").is_none());
    let rows = &result["rows"];
    for (i, (name, head, stand)) in [
        ("XS", 108.6, 726.8),
        ("S", 135.9, 755.7),
        ("M", 163.1, 784.6),
        ("L", 191.4, 815.5),
        ("XL", 219.6, 846.3),
    ]
    .into_iter()
    .enumerate()
    {
        let r = &rows[i];
        assert_eq!(r["label"], name);
        assert!(r["error"].is_null(), "{}", r["error"]);
        assert!(
            warning(r, "cut_incomplete").is_none(),
            "{name} {}",
            r["warnings"]
        );
        assert_eq!(r["repeated"], i == 0 || i == 4);
        for (k, v) in [
            ("head_length", head),
            ("head_angle", 72.75),
            ("seat_angle", 73.5),
            ("standover", stand),
            ("chainstay", 421.),
            ("bb_drop", 76.),
        ] {
            let actual = r["solved"][k].as_f64().unwrap();
            assert!((actual - v).abs() < 0.1, "{name} {k} {actual} expected {v}");
        }
        assert_eq!(r["toe"]["status"], "unchecked");
    }
    for (k, n) in [
        ("inseam", 845.),
        ("arm", 660.),
        ("torso", 593.),
        ("foot", 271.),
    ] {
        assert_eq!(rows[2]["rider"][k].as_f64(), Some(n));
    }
    p["rules"]["rows"] = json!({"-2":{"inseam":770}});
    let amended = run(&p, &res).unwrap();
    assert_eq!(amended["rows"][0]["solved"], rows[0]["solved"]);
    assert!((amended["rows"][0]["rider"]["shortfall"].as_f64().unwrap() - 6.8).abs() < 0.1);
    p["rules"]["group"] = json!("female");
    p["rules"]["height"] = json!(1829);
    p["rules"]["height_step"] = json!(1);
    let female = run(&p, &res).unwrap();
    assert!(female["rows"][2]["rider"]["estimate"].is_object());
    assert!(female["rows"][3]["rider"]["estimate"].is_null());
    assert_eq!(female["rows"][0]["rider"]["inseam"], 770.);
}

#[test]
fn any_base_numeric_one_sided_duplicates_and_locks() {
    let res = resources();
    let mut p = preview("l", &res);
    let result = run(&p, &res).unwrap();
    let rows = result["rows"].as_array().unwrap();
    assert_eq!(
        rows.iter()
            .map(|r| r["label"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["S", "M", "L", "XL", "XXL"]
    );
    assert_eq!(rows[0]["repeated"], false);
    assert_eq!(rows[3]["repeated"], true);
    assert!((number(&rows[0]["targets"], "stack").unwrap() - 555.).abs() < 0.01);
    p["rules"] = json!({"base":"54","larger":0,"rows":{"-1":{"label":"54"}}});
    assert!(run(&p, &res).unwrap_err().path.ends_with("/-1/label"));
    p["rules"]["rows"] = json!({});
    assert_eq!(run(&p, &res).unwrap()["rows"][0]["label"], "52");
    p["document"]["constraints"]["locked_fields"] = json!(["head_length"]);
    let locked = run(&p, &res).unwrap();
    assert_eq!(locked["failed"], 2);
    assert!(locked["rows"][0]["error"]["message"]
        .as_str()
        .unwrap()
        .contains("head_length"));
    p["action"] = json!("apply");
    p["expected"] = locked["expected"].clone();
    assert!(run(&p, &res).is_err());
}

#[test]
fn family_reopens_rejects_stale_and_protects_manual_changes() {
    let res = resources();
    let p = preview("m", &res);
    let first = apply(p.clone(), &res);
    assert_eq!(single(&first), p["document"]);
    let parsed: Value = serde_json::from_str(&crate::json::pretty(&first)).unwrap();
    let doc = documents::load_document(&parsed).unwrap();
    assert_eq!(revision(&first), revision(&doc));
    let mut edit = activate(&doc, -1).unwrap();
    assert_eq!(activate(&edit, 0).unwrap(), doc);
    edit["geometry"]["reach"] = json!(374.);
    let mut base = activate(&edit, 0).unwrap();
    let old = run(&json!({"document":base,"action":"preview"}), &res).unwrap();
    base["geometry"]["reach"] = json!(388.);
    assert_eq!(
        run(
            &json!({"document":base,"action":"apply","expected":old["expected"]}),
            &res
        )
        .unwrap_err()
        .code,
        "stale_revision"
    );
    let updated = apply(
        json!({"document":base,"action":"preview","rules":{"rows":{"-1":{"label":"Small"}}}}),
        &res,
    );
    let again = apply(json!({"document":updated,"action":"preview"}), &res);
    assert_eq!(again["size_family"]["members"].as_array().unwrap().len(), 5);
    assert_eq!(again["size_family"]["members"][1]["label"], "Small");
    assert!(
        (activate(&again, -1).unwrap()["geometry"]["reach"]
            .as_f64()
            .unwrap()
            - 374.)
            .abs()
            < 0.01
    );
    assert_eq!(revision(&updated), revision(&again));
}

#[test]
fn assembly_wheel_override_and_explicit_exclusion() {
    let res = resources();
    let mut p = preview("m", &res);
    p["document"] = assembly::promote_document(&p["document"]).unwrap();
    p["rules"]["rows"] = json!({"-2":{"wheel_bsd":584},"2":{"stack":-10}});
    let preview = run(&p, &res).unwrap();
    assert_eq!(preview["failed"], 1);
    assert_eq!(preview["rows"][0]["toe"]["status"], "unchecked");
    p["selected"] = json!([-2, -1, 1]);
    let family = apply(p, &res);
    assert_eq!(
        family["frame"]["size_family"]["members"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    let xs = activate(&family, -2).unwrap();
    assert_eq!(xs["wheels"]["front"]["rim_bsd_mm"], 584.);
    assert_eq!(family["wheels"]["front"]["rim_bsd_mm"], 622.);
    assert_eq!(assembly::normalize(&xs).unwrap(), xs);
}

#[test]
fn toe_samples_distinguish_missing_contact_and_clear_samples() {
    let angle = 15_f64.to_radians();
    let mut solved = json!({"geometry":{"points":{"head_top":[0.,0.,0.]},"steering_axis":[0.,0.,1.]},
        "wheels":{"front":{"center_mm":[0.,0.,0.],"profiles":{"tire":[[-5.,95.],[5.,95.],[5.,105.],[-5.,105.]]}}},
        "drivetrain":{"primitives":[{"id":"shoe_left","origin_mm":[100.*angle.cos(),100.*angle.sin(),0.],
        "x_axis":[1.,0.,0.],"y_axis":[0.,1.,0.],"z_axis":[0.,0.,1.],
        "outline_mm":[[-1.,-1.],[1.,-1.],[1.,1.],[-1.,1.]],"height_mm":2.}]}});
    let sample = crate::steering::toe_samples(&solved).unwrap();
    assert_eq!(sample["side"], "left");
    assert_eq!(sample["angle_deg"], 15.);
    solved["drivetrain"]["primitives"][0]["origin_mm"] = json!([200., 0., 0.]);
    assert_eq!(
        crate::steering::toe_samples(&solved).unwrap()["status"],
        "no_contact_in_samples"
    );
    solved["drivetrain"]["primitives"] = json!([]);
    assert_eq!(
        crate::steering::toe_samples(&solved).unwrap()["missing"],
        "shoes"
    );
}

#[test]
fn loose_templates_and_cut_lists_identify_the_selected_member() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let res = resources();
    let family = apply(preview("m", &res), &res);
    let doc = activate(&family, -1).unwrap();
    let hash = revision(&single(&doc));
    let mark = format!("Ridge / S (-1) / r{}", &hash[..12]);
    let shop = crate::dispatch("frame.workshop", &json!({"document":doc}), &res).unwrap();
    assert!(shop["cutlist_csv"].as_str().unwrap().contains(&mark));
    // An oversized top tube must still withhold the incomplete wrap.
    let mut invalid = doc.clone();
    invalid["geometry"]["top_tube"]["code"] = json!("nominal/35x1x750");
    let blocked = crate::dispatch("frame.workshop", &json!({"document":invalid}), &res).unwrap();
    assert!(blocked["cutlist"]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["code"] == "cut_incomplete"
            && d["member"] == "top_tube"
            && d["joint"] == "top_seat"));
    for fmt in ["pdf", "dxf"] {
        let payload = json!({"document":doc,"joint":"top_seat","template_format":fmt});
        let miter = crate::dispatch("frame.miter", &payload, &res).unwrap();
        assert!(miter["template_svg"].as_str().unwrap().contains(&mark));
        let out = &miter["template_export"];
        assert!(out["filename"].as_str().unwrap().contains(&hash[..12]));
        let bytes = STANDARD
            .decode(out["content_base64"].as_str().unwrap())
            .unwrap();
        let data = String::from_utf8_lossy(&bytes);
        assert!(data.contains(&hash[..12]));
    }
}

fn warning<'a>(row: &'a Value, code: &str) -> Option<&'a Value> {
    row["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["code"] == code)
}

#[test]
fn gravel_checks_the_coped_ends_but_still_flags_a_crossed_stay() {
    let res = resources();
    let mut doc = projects::new("metal_aluminium_gravel_m", None, &res).unwrap();
    let preview = run(
        &json!({"document":doc, "action":"preview",
            "rules":{"base":"54", "smaller":12, "larger":12, "down":[1,1,1], "up":[1,1,1]}}),
        &res,
    )
    .unwrap();
    let rows = preview["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 25);
    for row in rows {
        assert!(row["error"].is_null(), "{} {}", row["label"], row["error"]);
        assert!(
            warning(row, "tube_intersection").is_none()
                && warning(row, "intersections_unchecked").is_none(),
            "{} {}",
            row["label"],
            row["warnings"]
        );
    }

    doc["geometry"]["rear_triangle"]["stays"]["chain_left"]["bends"][0]["offset_y_mm"] =
        json!(-100.);
    let crossed = run(
        &json!({"document":doc, "action":"preview", "rules":{"smaller":1, "larger":0}}),
        &res,
    )
    .unwrap();
    let base = &crossed["rows"][1];
    assert_eq!(base["id"], 0);
    assert!(base["error"].is_null(), "{}", base["error"]);
    assert!(
        base["warnings"].as_array().unwrap().iter().any(|w| {
            w["code"] == "tube_intersection"
                && w["detail"]["member"] == "rear_chain_left"
                && w["detail"]["other"] == "rear_chain_drive"
                && w["detail"]["points_mm"][0][0].as_f64().unwrap() < -40.
        }),
        "{}",
        base["warnings"]
    );
}

#[test]
fn nominal_bb_contacts_do_not_block_when_a_cut_is_unavailable() {
    let res = resources();
    let mut doc = projects::new("road", None, &res).unwrap();
    doc["geometry"]["tube_overrides"]["down_tube"] = json!({
        "source":"Bent round stock",
        "stock_length_mm":750,
        "stations":[
            {"s_mm":0,"kind":"round","width_mm":35,"height_mm":35,"wall_mm":1},
            {"s_mm":750,"kind":"round","width_mm":35,"height_mm":35,"wall_mm":1}
        ],
        "bends":[{"fraction":0.5,"offset_mm":12,"radius_mm":100}]
    });
    let spec = crate::models::frame_spec(&doc["geometry"]).unwrap();
    let frame = crate::geometry::solve(&spec, &res).unwrap();
    assert!(crate::miters::intersection_cut(&spec, &frame, "down_bb_seat").is_err());
    let mut warnings = Vec::new();
    engineering::intersections(&spec, &frame, &mut warnings).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");

    doc["geometry"]["topology"]["extra_tubes"] = json!([{
        "id":"low-brace", "start":{"tube":"rear_axle","fraction":0.5},
        "end":{"tube":"bb_shell","fraction":0.5}, "diameter_mm":20, "wall_mm":1
    }]);
    let spec = crate::models::frame_spec(&doc["geometry"]).unwrap();
    let frame = crate::geometry::solve(&spec, &res).unwrap();
    engineering::intersections(&spec, &frame, &mut warnings).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn short_head_spacing_is_checked_only_on_the_affected_size() {
    let res = resources();
    let mut p = preview("m", &res);
    p["rules"]["rows"]["-2"] = json!({"stack":502.});
    let result = run(&p, &res).unwrap();
    let xs = &result["rows"][0];
    assert!(xs["error"].is_null(), "{}", xs["error"]);
    let hit = warning(xs, "tube_intersection").unwrap();
    assert_eq!(hit["detail"]["member"], "down_tube");
    assert_eq!(hit["detail"]["other"], "top_tube");
    assert!(hit["detail"]["gap_mm"].as_f64().unwrap() < 0.);
    assert!(warning(&result["rows"][1], "tube_intersection").is_none());
    p["rules"]["rows"]["-2"]["stack"] = json!(529.);
    let fixed = run(&p, &res).unwrap();
    assert!(warning(&fixed["rows"][0], "tube_intersection").is_none());
}

#[test]
fn post_and_contact_limits_are_rechecked_without_applying_a_fit() {
    let res = resources();
    let mut p = preview("m", &res);
    let bare = run(&p, &res).unwrap();
    assert_eq!(bare["rows"][0]["post"]["status"], "unchecked");
    let seat = assembly::add_seating(
        &p["document"],
        &json!({"free_insertion_depth_mm":90.,"post_diameter_mm":32.}),
        &res,
    )
    .unwrap();
    p["document"] = assembly::add_front_end(&seat, &json!({}), &res).unwrap();
    p["rules"]["rows"]["-2"] = json!({"fit":{"saddle_height":975.,"hands_x":480.}});
    let checked = run(&p, &res).unwrap();
    let xs = &checked["rows"][0];
    assert!(warning(xs, "post_range").is_some());
    assert!(warning(xs, "post_bore").is_some());
    assert!(warning(xs, "fit_target").is_some());
    assert!(xs["solved"]["effective_reach"].is_number());
    assert_eq!(xs["fit"][0]["status"], "unmet");
    assert_eq!(xs["fit"][3]["status"], "incomplete");
    assert_eq!(xs["post"]["max_extension_mm"], 260.);
    p["document"]["seating"]["free_insertion_depth_mm"] = json!(180.);
    p["document"]["seating"]["post_diameter_mm"] = json!(27.2);
    let fixed = run(&p, &res).unwrap();
    assert!(warning(&fixed["rows"][0], "post_range").is_none());
    assert!(warning(&fixed["rows"][0], "post_bore").is_none());
    let saved = apply(p.clone(), &res);
    assert_eq!(
        activate(&saved, -2).unwrap()["seating"],
        p["document"]["seating"]
    );
}

#[test]
fn reset_one_field_preserves_another_edit_and_unselected_members() {
    let res = resources();
    let mut p = preview("m", &res);
    p["rules"]["rows"] =
        json!({"-1":{"stack":552.,"reach":367.,"wheel_bsd":584.},"1":{"stack":603.}});
    let family = apply(p, &res);
    let mut edited = activate(&family, -1).unwrap();
    edited["geometry"]["reach"] = json!(375.);
    let request = json!({"document":edited,"action":"preview","selected":[-1],"rules":{"rows":{"-1":{"reset":["stack","wheel_bsd"]},"1":{"reset":["stack"]}}}});
    let updated = apply(request, &res);
    let s = activate(&updated, -1).unwrap();
    assert_eq!(s["geometry"]["front_bsd"], 622.);
    assert_eq!(s["geometry"]["rear_bsd"], 622.);
    assert!((number(&s["geometry"], "stack").unwrap() - 555.).abs() < 0.01);
    assert!((number(&s["geometry"], "reach").unwrap() - 375.).abs() < 0.01);
    let rows = &s["size_family"]["rules"]["rows"];
    assert_eq!(rows["1"]["stack"], 603.);
    assert!(rows["-1"]["stack"].is_null());
    let again = run(&json!({"document":s,"action":"preview"}), &res).unwrap();
    assert_eq!(again["rows"][1]["origins"]["reach"], "manual");
    assert_eq!(again["rows"][1]["origins"]["stack"], "rule");
}

#[test]
fn tyre_conflict_and_angle_limit_clear_on_a_valid_recheck() {
    let res = resources();
    let mut p = preview("m", &res);
    p["rules"]["head_angle_limit"] = json!(0.5);
    p["rules"]["rows"]["-1"] =
        json!({"head_angle":71.75,"rear_tire_height":90.,"front_tire_height":90.});
    let result = run(&p, &res).unwrap();
    let s = &result["rows"][1];
    assert!(s["error"].is_null(), "{}", s["error"]);
    assert!(
        warning(s, "rear_tire_overlap").is_some(),
        "{}",
        s["warnings"]
    );
    assert!(warning(s, "angle_limit").is_some());
    assert!(warning(&result["rows"][2], "rear_tire_overlap").is_none());
    let family = apply(p.clone(), &res);
    for id in [-1, 0] {
        let doc = activate(&family, id).unwrap();
        let shop = crate::dispatch("frame.workshop", &json!({"document":doc}), &res).unwrap();
        let blocked = shop["cutlist"]["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["code"] == "rear_tire_overlap");
        assert_eq!(blocked, id == -1);
    }
    p["rules"]["rows"]["-1"] = json!({});
    let result = run(&p, &res).unwrap();
    let s = &result["rows"][1];
    assert!(warning(s, "angle_limit").is_none());
    assert!(warning(s, "rear_tire_overlap").is_none());
    assert!(s["outline"]["standover"].is_array());
}

#[test]
fn short_butt_names_the_joint_and_clears_after_a_member_only_correction() {
    let res = resources();
    let family = apply(preview("m", &res), &res);
    let mut member = activate(&family, -1).unwrap();
    let stations: Vec<_> = [
        [0., 0.9],
        [45., 0.9],
        [60., 0.6],
        [470., 0.6],
        [485., 0.9],
        [660., 0.9],
    ]
    .into_iter()
    .map(|[s, w]| json!({"s_mm":s,"kind":"round","width_mm":28.6,"height_mm":28.6,"wall_mm":w}))
    .collect();
    member["geometry"]["tube_overrides"] =
        json!({"top_tube":{"source":"butt witness","stock_length_mm":660,"stations":stations}});
    member["geometry"]["joining"] =
        json!({"default":{"method":"lugged_brazed","socket_depth_mm":60}});
    let before = run(&json!({"document":member,"action":"preview"}), &res).unwrap();
    let s = &before["rows"][1];
    let d = warning(s, "butt_short").unwrap_or_else(|| panic!("{} {}", s["error"], s["warnings"]));
    assert_eq!(d["detail"]["member"], "top_tube");
    assert!(d["detail"]["joint"].is_string());
    assert!(d["detail"]["shortfall_mm"].as_f64().unwrap() > 0.);
    assert!(warning(&before["rows"][2], "butt_short").is_none());
    member["geometry"]["joining"] = json!({"default":{"method":"tig"}});
    let after = run(&json!({"document":member,"action":"preview"}), &res).unwrap();
    assert!(warning(&after["rows"][1], "butt_short").is_none());
}
