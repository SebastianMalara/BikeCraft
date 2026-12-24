//! Tube materials through Studio's one geometry edit: what a material-only and a
//! mixed edit send to the core, and what each leaves in the history.

use bikecraft_egui::engine::{self, Engine};
use bikecraft_host::history::History;
use serde_json::{json, Map, Value};

fn extra(entries: &[(&str, Value)]) -> Map<String, Value> {
    entries.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect()
}

fn edit(engine: &Engine, document: &Value, changes: &[(&str, Value)], more: &[(&str, Value)]) -> Result<Value, String> {
    let scene = engine.side(document, "en").unwrap().scene;
    engine.geometry_edit(document, &scene, changes, false, extra(more))
}

fn materials(document: &Value) -> &Value {
    &engine::geometry(document)["member_materials"]
}

#[test]
fn locked_frame_takes_a_material_only_edit() {
    let engine = Engine::new().unwrap();
    let doc = engine.new_project("road", "en").unwrap();
    let locked = engine.set_constraints(&doc, json!({"frame_locked": true, "locked_fields": ["reach"]})).unwrap();
    let next = edit(&engine, &locked, &[], &[("member_materials", json!({"head_tube": "carbon"}))]).unwrap();
    assert_eq!(materials(&next), &json!({"head_tube": "carbon"}));
    assert_eq!(engine::geometry(&next)["reach"], engine::geometry(&locked)["reach"]);
}

#[test]
fn a_material_map_does_not_change_how_the_rest_of_the_edit_solves() {
    let engine = Engine::new().unwrap();
    // Wheel edits need an assembled bicycle.
    let doc = serde_json::from_str(include_str!("../../../../examples/gravel-drivetrain.json")).unwrap();
    let held = engine.set_constraints(&doc, json!({"locked_fields": ["stack"]})).unwrap();
    let wheels = ("wheel_changes", json!({"front": {"tire_height_mm": 35.0}}));
    let plain = edit(&engine, &held, &[], std::slice::from_ref(&wheels)).unwrap();
    for map in [json!({"head_tube": "carbon"}), Value::Null] {
        let mut mapped = edit(&engine, &held, &[], &[wheels.clone(), ("member_materials", map.clone())]).unwrap();
        if !map.is_null() {
            assert_eq!(materials(&mapped), &map);
            mapped["frame"]["geometry"].as_object_mut().unwrap().remove("member_materials");
        }
        assert_eq!(mapped, plain, "{map}");
    }
}

#[test]
fn a_mixed_edit_is_one_undo_step_and_a_refused_one_leaves_no_step() {
    let engine = Engine::new().unwrap();
    let doc = engine.new_project("road", "en").unwrap();
    let mut history = History::new(doc.clone(), "new", "", true);
    let map = ("member_materials", json!({"head_tube": "titanium"}));

    let next = edit(&engine, &doc, &[("seat_od", json!(31.8))], std::slice::from_ref(&map)).unwrap();
    assert!(history.commit(next, "edit", ""));
    assert_eq!(history.steps().len(), 2);
    assert_eq!(engine::geometry(history.document())["seat_od"], 31.8);
    assert_eq!(materials(history.document()), &json!({"head_tube": "titanium"}));
    assert!(history.go_to(0));
    assert_eq!(history.document(), &doc);

    // Studio commits only what the engine returns.
    let refused = edit(&engine, &doc, &[("head_angle", json!(20.0))], std::slice::from_ref(&map));
    assert!(refused.is_err(), "the accepted map must not carry a refused geometry change");
    assert_eq!(history.steps().len(), 2);
}

#[test]
fn undo_restores_the_materials_a_frame_type_change_dropped() {
    let engine = Engine::new().unwrap();
    let change = |document: &Value, family: &str| {
        engine
            .operation(
                "project.special_frame.apply",
                json!({"document": document, "family": family, "variant": "diamond", "change_type": true}),
            )
            .unwrap()
    };
    let cargo = change(&engine.new_project("road", "en").unwrap(), "long_john");
    let both = json!({"head_tube": "carbon", "steering_column": "steel"});
    let cargo = edit(&engine, &cargo, &[], &[("member_materials", both.clone())]).unwrap();
    let mut history = History::new(cargo.clone(), "open", "", true);
    assert!(history.commit(change(&cargo, "ordinary"), "special", ""));
    assert_eq!(materials(history.document()), &json!({"head_tube": "carbon"}));
    assert!(history.go_to(0));
    assert_eq!(materials(history.document()), &both);
}
