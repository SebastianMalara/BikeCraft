use super::*;
use crate::{assembly, documents, Resources};

fn resources() -> Resources {
    Resources::from_catalog(
        &serde_json::from_str(include_str!("../../../../src/bikecraft/data/catalog.json")).unwrap(),
    )
    .unwrap()
}

fn tilted_mixte() -> Value {
    let mut doc: Value = serde_json::from_str(include_str!(
        "../../../../examples/mixte-mounted-assembly-study.json"
    ))
    .unwrap();
    // An altered frame on the original running gear makes this a pitched fixture.
    doc["frame"]["geometry"]["stack"] = json!(595.);
    doc
}

fn reading(doc: &Value, measured: &Value, key: &str) -> f64 {
    measured[key]
        .as_f64()
        .or_else(|| frame(doc)["geometry"][key].as_f64())
        .or_else(|| (key == "seat_stay_drop").then_some(0.))
        .unwrap()
}

#[test]
fn every_numeric_field_lock_against_every_field_edit() {
    let res = resources();
    let input = json!({"seat_joint_inset":12., "bb_bore":35., "head_upper_od":50., "rear_tire_width":42.,
        "seat_bend_offset":0., "chainstay_layout":"tubular"});
    let nominal = documents::load_document(&input).unwrap();
    let mut level = nominal.clone();
    let (_, front_z) = crate::projects::axle(&level["geometry"]).unwrap();
    level["geometry"]["stack"] = json!(
        level["geometry"]["stack"].as_f64().unwrap()
            + level["geometry"]["bb_drop"].as_f64().unwrap()
            - front_z
    );
    let mixte: Value = tilted_mixte();
    let effective = assembly::effective_geometry(&mixte).unwrap();
    let mut mixed = documents::load_document(&effective).unwrap();
    for key in ["bb_bore", "head_upper_od", "seat_joint_inset"] {
        mixed["geometry"][key] = nominal["geometry"][key].clone();
    }
    for mut base in [nominal, level, mixed] {
        let initial = measure(&base, &res).unwrap();
        for &locked in documents::NUMERIC {
            base["constraints"]["locked_fields"] = json!([locked]);
            for &edited in documents::NUMERIC {
                let raw = &base["geometry"][edited];
                let target = reading(&base, &initial, edited) + 0.1;
                let mut tx = json!({"changes":{edited:target},"ground_targets":{}});
                if initial[edited].is_number() {
                    tx["changes"][edited] = raw.clone();
                    tx["ground_targets"][edited] = json!(target);
                }
                let changed = assembly::apply_geometry(&base, &tx, &res);
                if locked == edited {
                    assert!(changed.unwrap_err().message.contains(locked), "{locked}");
                    continue;
                }
                let changed =
                    changed.unwrap_or_else(|e| panic!("{locked} × {edited}: {}", e.message));
                let reopened = documents::load_document(&changed).unwrap();
                let after = measure(&reopened, &res).unwrap();
                assert!(
                    (reading(&reopened, &after, edited) - target).abs() < 1e-7,
                    "{locked} × {edited}"
                );
                assert!(
                    (reading(&reopened, &after, locked) - reading(&base, &initial, locked)).abs()
                        < 1e-7,
                    "{locked} × {edited}"
                );
                for component in [
                    "fork_length",
                    "fork_offset",
                    "lower_headset_stack",
                    "front_bsd",
                    "rear_bsd",
                    "front_tire_height",
                    "rear_tire_height",
                    "rear_tire_width",
                ] {
                    if edited != component {
                        assert_eq!(
                            reopened["geometry"][component], base["geometry"][component],
                            "{locked} × {edited} changed {component}"
                        );
                    }
                }
                assert_eq!(reopened["constraints"], base["constraints"]);
            }
        }
    }
}

#[test]
fn active_inputs_and_locks_survive_reopen_at_zero_pitch_and_on_mounted_bikes() {
    let res = resources();
    let mut level =
        documents::load_document(&json!({"front_tire_height":35.,"rear_tire_height":35.})).unwrap();
    let (_, front_z) = crate::projects::axle(&level["geometry"]).unwrap();
    level["geometry"]["stack"] = json!(
        level["geometry"]["stack"].as_f64().unwrap()
            + level["geometry"]["bb_drop"].as_f64().unwrap()
            - front_z
    );
    assert!(
        crate::geometry::solve(
            &crate::models::frame_spec(&level["geometry"]).unwrap(),
            &res
        )
        .unwrap()["ground_pitch_deg"]
            .as_f64()
            .unwrap()
            .abs()
            < 1e-9
    );
    for mut doc in [
        level,
        assembly::normalize(
            &serde_json::from_str(include_str!(
                "../../../../tests/fixtures/historical/albarda-custom-assembly.json"
            ))
            .unwrap(),
        )
        .unwrap(),
        assembly::normalize(&tilted_mixte()).unwrap(),
    ] {
        let initial = measure(&doc, &res).unwrap();
        let g = frame(&doc)["geometry"].clone();
        for locked in [
            "reach",
            "stack",
            "head_angle",
            "seat_angle",
            "bb_drop",
            "chainstay",
        ] {
            frame_mut(&mut doc)["constraints"]["locked_fields"] = json!([locked]);
            for edited in [
                "reach",
                "stack",
                "head_angle",
                "seat_angle",
                "bb_drop",
                "chainstay",
            ] {
                if locked == edited {
                    continue;
                }
                let target = reading(&doc, &initial, edited) + 0.3;
                let mut tx = json!({"mode":"reach_stack","values":{
                    "reach":g["reach"],"stack":g["stack"],"bb_drop":g["bb_drop"],"chainstay":g["chainstay"]},
                    "changes":{},"ground_targets":{}});
                if initial[edited].is_number() {
                    tx["ground_targets"][edited] = json!(target);
                    if tx["values"][edited].is_null() {
                        tx["changes"][edited] = g[edited].clone();
                    }
                } else {
                    tx["values"][edited] = json!(target);
                }
                let changed = assembly::apply_geometry(&doc, &tx, &res)
                    .unwrap_or_else(|e| panic!("{locked} × {edited}: {}", e.message));
                let reopened = if doc["assembly_version"].is_number() {
                    assembly::normalize(&changed)
                } else {
                    documents::load_document(&changed)
                }
                .unwrap();
                let after = measure(&reopened, &res).unwrap();
                assert!((reading(&reopened, &after, edited) - target).abs() < 1e-7);
                assert!(
                    (reading(&reopened, &after, locked) - reading(&doc, &initial, locked)).abs()
                        < 1e-7
                );
            }
        }
    }
}

#[test]
fn locked_head_coordinates_with_alternate_front_drivers() {
    let res = resources();
    let mut doc = assembly::normalize(&tilted_mixte()).unwrap();
    let base = measure(&doc, &res).unwrap();
    let raw = assembly::solve(&doc, &res).unwrap();
    let g = &doc["frame"]["geometry"];
    let geometry = &raw["geometry"];
    let a = g["seat_angle"].as_f64().unwrap().to_radians();
    let reach = g["reach"].as_f64().unwrap();
    let stack = g["stack"].as_f64().unwrap();
    let bar = &raw["front_end"]["datums"]["handlebar_center"];
    let (hand, polar) = crate::frontend::hand_polar(
        serde_json::from_value(raw["front_end"]["datums"]["hand_left"].clone()).unwrap(),
    );
    let start = &geometry["points"]["top_seat_joint"];
    let end = &geometry["points"]["top_head_joint"];
    let slope = (end[2].as_f64().unwrap() - start[2].as_f64().unwrap())
        .atan2(end[0].as_f64().unwrap() - start[0].as_f64().unwrap())
        .to_degrees();
    for (mode, values) in [
        (
            "effective_top_tube_stack",
            json!({"effective_top_tube":reach+stack/a.tan(),"stack":stack}),
        ),
        (
            "effective_top_tube_angle",
            json!({"effective_top_tube":reach+stack/a.tan(),"top_tube_angle":slope}),
        ),
        (
            "front_center_head_length",
            json!({"front_center":geometry["points"]["front_axle"][0],"head_length":g["head_length"]}),
        ),
        (
            "handlebar_xy",
            json!({"handlebar_x":bar[0],"handlebar_z":bar[2]}),
        ),
        (
            "hand_polar",
            json!({"bb_to_hands":hand,"bb_to_hands_angle":polar}),
        ),
        (
            "handlebar_distances",
            json!({"bb_to_handlebar":base["bb_to_handlebar"],"saddle_to_handlebar":base["saddle_to_handlebar"]}),
        ),
    ] {
        doc["frame"]["constraints"]["mode"] = json!(mode);
        for lock in ["reach", "stack"] {
            doc["frame"]["constraints"]["locked_fields"] = json!([lock]);
            for edited in values
                .as_object()
                .unwrap()
                .keys()
                .filter(|k| k.as_str() != lock)
            {
                let target = reading(&doc, &base, edited) + 0.1;
                let mut tx = json!({"mode":mode,"values":values,"ground_targets":{}});
                if matches!(
                    edited.as_str(),
                    "bb_to_hands" | "bb_to_handlebar" | "saddle_to_handlebar" | "head_length"
                ) {
                    tx["values"][edited] = json!(target);
                } else {
                    tx["ground_targets"][edited] = json!(target);
                }
                // With fork, head angle, rear axle and bar installation fixed,
                // both heights are functions of the same pitch. Holding stack
                // fixes the bar height for this driving mode.
                if mode == "handlebar_xy" && lock == "stack" && edited == "handlebar_z" {
                    assert!(assembly::apply_geometry(&doc, &tx, &res)
                        .unwrap_err()
                        .message
                        .contains("stack"));
                    continue;
                }
                let out = assembly::apply_geometry(&doc, &tx, &res).unwrap_or_else(|e| {
                    panic!("{mode}, lock {lock}, edit {edited}: {}", e.message)
                });
                assert_eq!(out["wheels"], doc["wheels"]);
                assert_eq!(out["front_end"], doc["front_end"]);
                for key in ["fork_length", "fork_offset", "lower_headset_stack"] {
                    assert_eq!(
                        frame(&out)["geometry"][key],
                        frame(&doc)["geometry"][key],
                        "{mode}: {key}"
                    );
                }
                let actual = measure(&out, &res).unwrap();
                assert!(
                    (reading(&out, &actual, edited) - target).abs() < 1e-7,
                    "{mode}, lock {lock}, edit {edited}"
                );
                assert!((reading(&out, &actual, lock) - reading(&doc, &base, lock)).abs() < 1e-7);
            }
        }
    }
}

#[test]
fn component_edit_uses_active_cockpit_and_seating_controls_for_locks() {
    let res = resources();
    let mut doc = assembly::normalize(&tilted_mixte()).unwrap();
    let local = assembly::solve(&doc, &res).unwrap();
    let saddle = &local["seating"]["datums"]["extended_saddle_reference"];
    doc["seating"]["position_control"] =
        json!({"mode":"saddle_xy","x_mm":saddle[0],"z_mm":saddle[2]});
    doc["frame"]["constraints"]["mode"] = json!("handlebar_xy");
    doc["frame"]["constraints"]["locked_fields"] = json!(["reach", "seat_angle"]);
    let before = measure(&doc, &res).unwrap();
    let length = doc["front_end"]["stem_length_mm"].as_f64().unwrap() + 2.;
    let next = assembly::apply_geometry(
        &doc,
        &json!({"ground_targets":{},"front_end_changes":{"stem_length_mm":length}}),
        &res,
    )
    .unwrap();
    assert_eq!(next["front_end"]["stem_length_mm"], length);
    let after = measure(&next, &res).unwrap();
    for key in ["reach", "seat_angle"] {
        assert!((before[key].as_f64().unwrap() - after[key].as_f64().unwrap()).abs() < 1e-8);
    }
    assert_eq!(next["frame"]["constraints"], doc["frame"]["constraints"]);
}

#[test]
fn ground_mode_propagates_stock_short_without_blaming_locked_dimensions() {
    let res = resources();
    let base: Value = serde_json::from_str(include_str!("../../../../examples/albarda-m.json")).unwrap();
    // Valid starting doc with ZONM12650 on down_tube (650 mm stock fits at 382 mm with trim 0, fails at 420 mm).
    let mut short_base = base.clone();
    short_base["down_tube"]["code"] = json!("ZONM12650");
    short_base["down_tube"]["trim_start"] = json!(0.0);
    let short = documents::load_document(&short_base).unwrap();
    assembly::apply_geometry(&short, &json!({"changes": {}}), &res).expect("starting pose must fit inside ZONM12650");
    let err = assembly::apply_geometry(
        &short,
        &json!({
            "mode": "reach_stack",
            "values": {"reach": short["geometry"]["reach"], "stack": short["geometry"]["stack"]},
            "changes": {},
            "ground_targets": {"reach": 420.0}
        }),
        &res,
    )
    .expect_err("ZONM12650 at ground Reach 420 must fail");
    eprintln!("ZONM12650(down_tube,trim=0)@420 => {err:?}");
    assert_eq!(err.refusal.as_deref().map(|r| r.rule), Some("stock_short"), "{err:?}");
    assert_eq!(err.refusal.as_deref().unwrap().words.as_deref().unwrap()[0], "ZONM12650");

    // Original tube at ground Reach 560: genuinely blocked by top_tube ZONL12670 stock length.
    let orig = documents::load_document(&base).unwrap();
    let err_560 = assembly::apply_geometry(
        &orig,
        &json!({
            "mode": "reach_stack",
            "values": {"reach": orig["geometry"]["reach"], "stack": orig["geometry"]["stack"]},
            "changes": {},
            "ground_targets": {"reach": 560.0}
        }),
        &res,
    )
    .expect_err("original tube at ground Reach 560 must fail");
    assert_eq!(err_560.refusal.as_deref().map(|r| r.rule), Some("stock_short"), "{err_560:?}");
    assert_eq!(err_560.refusal.as_deref().unwrap().words.as_deref().unwrap()[0], "ZONL12670");

    // Impossible target for a non-stock reason (reach out of bounds): never blame stock_short.
    let err_oob = assembly::apply_geometry(
        &orig,
        &json!({
            "mode": "reach_stack",
            "values": {"reach": orig["geometry"]["reach"], "stack": orig["geometry"]["stack"]},
            "changes": {},
            "ground_targets": {"reach": 4000.0}
        }),
        &res,
    )
    .expect_err("reach 4000 must fail");
    assert_eq!(err_oob.refusal.as_deref().map(|r| r.rule), Some("unreachable"), "{err_oob:?}");
}
