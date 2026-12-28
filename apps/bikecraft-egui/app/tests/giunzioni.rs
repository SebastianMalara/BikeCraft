//! #232: Tubi › Officina › Joints. The panel lists every resolved joint of the
//! project, an old project reads "method not set" without any edit, and the
//! frame default and per-joint overrides change through `project.joining` as
//! one undo step per panel opening, with the core's limits and incompatibilities enforced.

use std::{fs, path::Path};

use bikecraft_egui::{app::BikeCraftApp, engine, forms::Kind, i18n::Lang, settings::Settings};
use serde_json::{json, Value};

/// A road frame with a declared rear triangle (core contract fixture).
fn rear_frame() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/core_contract/v1/rear_miters.json");
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn open(document: Value) -> BikeCraftApp {
    let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false);
    assert!(a.load(document, None, "opened", true));
    a.open_command("joints");
    a
}

fn table(a: &BikeCraftApp) -> Vec<Vec<String>> {
    match &a.form().unwrap().field("table").expect("joint table").kind {
        Kind::Table { rows, .. } => rows.clone(),
        _ => panic!("not a table"),
    }
}

fn set(a: &mut BikeCraftApp, key: &str, text: &str) {
    let i = a.form().unwrap().fields.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("no field {key}"));
    a.panel_mut().unwrap().draft[i] = text.to_owned();
}

fn steps(a: &BikeCraftApp) -> usize {
    a.doc().history.steps().len()
}

fn joining(a: &BikeCraftApp) -> Value {
    engine::geometry(&a.doc().document)["joining"].clone()
}

fn error(a: &BikeCraftApp) -> Option<String> {
    a.panel().unwrap().error.clone()
}

#[test]
fn an_old_project_lists_every_joint_as_method_not_set() {
    let a = open(rear_frame());
    let document = a.doc().document.clone();
    let rows = table(&a);
    let expected = a.engine.query("project.joining", json!({"document": document})).unwrap()["joining"]["joints"].as_array().unwrap().len();
    assert_eq!(rows.len(), expected);
    assert!(rows.len() >= 8, "main triangle and stay joints: {rows:?}");
    assert_eq!(rows[0][0], "Seat tube → bottom bracket");
    assert!(rows.iter().all(|r| r[1] == "Method not set" && r[2].is_empty()), "{rows:?}");
    assert!(joining(&a).is_null());
    assert_eq!(steps(&a), 1, "opening the panel edits nothing (the one step is the load)");
    assert_eq!(a.doc().document, document);
}

#[test]
fn frame_default_and_joint_override_edit_as_single_steps() {
    let mut a = open(rear_frame());
    let s0 = steps(&a);
    // The frame default: TIG, then a typed gap.
    a.form_instant("frame_method", "tig");
    assert_eq!(steps(&a), s0, "{:?}", error(&a));
    assert_eq!(joining(&a)["default"], json!({"method": "tig"}));
    // The frame default reads the filler of a real frame joint, not the
    // material-less seat-tube cope that now leads the table.
    let filler = a.form().unwrap().field("d.filler_alloy").expect("frame filler").value.clone();
    assert_eq!(filler, "er70s_2");
    set(&mut a, "d.gap_mm", "0.15");
    assert!(a.apply_panel(), "{:?}", error(&a));
    assert_eq!(steps(&a), s0 + 1);
    assert_eq!(joining(&a)["default"]["gap_mm"], 0.15);
    // One fillet-brazed head joint.
    a.form_select("joint", "top_head".into());
    a.form_instant("joint_method", "fillet_brazed");
    assert_eq!(steps(&a), s0 + 1, "{:?}", error(&a));
    set(&mut a, "j.fillet_radius_mm", "8");
    assert!(a.apply_panel(), "{:?}", error(&a));
    assert_eq!(steps(&a), s0 + 2);
    assert_eq!(joining(&a)["joints"]["top_head"], json!({"method": "fillet_brazed", "fillet_radius_mm": 8.0}));
    let rows = table(&a);
    let top = rows.iter().find(|r| r[0] == "Top tube → head tube").unwrap();
    assert_eq!(top[1], "Fillet brazing (joint override)");
    assert!(top[2].contains("R 8") && top[2].contains("AWS A5.27 RBCuZn-C"), "{top:?}");
    let down = rows.iter().find(|r| r[0] == "Down tube → head tube").unwrap();
    assert_eq!(down[1], "TIG welding (frame default)");
    assert!(down[2].contains("gap 0.15"), "{down:?}");
    let overridden = a.doc().document.clone();
    // Out of the documented limits: refused, nothing changes.
    set(&mut a, "j.fillet_radius_mm", "16");
    assert!(!a.apply_panel());
    assert_eq!(error(&a).as_deref(), Some("This joint (override) · Fillet radius: use a value from 0 mm to 15 mm."));
    assert_eq!(steps(&a), s0 + 2);
    a.reset_draft();
    // Back to the frame default removes the override.
    a.form_instant("joint_method", "");
    assert_eq!(steps(&a), s0 + 2);
    assert!(joining(&a)["joints"].is_null());
    // Clearing the default leaves the document without `joining`, as before.
    a.form_instant("frame_method", "");
    assert!(joining(&a).is_null());
    assert!(a.apply_panel());
    assert_eq!(steps(&a), s0 + 3);
    a.go_to(s0 + 1);
    assert_eq!(a.doc().document, overridden);
}

#[test]
fn incompatible_pairs_are_refused_and_existing_ones_reported() {
    let mut road = rear_frame();
    road["geometry"]["top_tube"]["code"] = json!("MTO317T101");
    let mut a = open(road.clone());
    a.form_instant("frame_method", "lugged_brazed");
    assert_eq!(steps(&a), 1, "refused: only the load step");
    // Refused in the warning's own words, which name the joint.
    let refusal = "Top tube → head tube: material does not suit the method (Titanium, Lugged brazing)";
    assert_eq!(error(&a).as_deref(), Some(refusal));
    // An imported project that already has the pair opens and lists the diagnostic.
    road["geometry"]["joining"] = json!({"default": {"method": "lugged_brazed"}});
    let a = open(road);
    let notes = a.form().unwrap().notes;
    // Worded as the joint sheet words it, never the core's sentence.
    let warning = "⚠ Top tube → head tube: material does not suit the method (Titanium, Lugged brazing)";
    assert!(notes.iter().any(|n| n == warning), "{notes:?}");
}

/// #233: lugged and bonded settings choose how the socket end is cut.
#[test]
fn a_lugged_default_chooses_its_socket_cut() {
    let mut a = open(rear_frame());
    a.form_instant("frame_method", "lugged_brazed");
    assert!(a.form().unwrap().field("d.socket_cut").is_some());
    set(&mut a, "d.socket_cut", "partial");
    assert!(a.apply_panel(), "{:?}", error(&a));
    assert_eq!(joining(&a)["default"]["socket_cut"], "partial");
    assert!(table(&a).iter().all(|r| r[2].contains("Partial miter on the inner tube")), "{:?}", table(&a));
    // TIG has no socket.
    a.form_instant("frame_method", "tig");
    assert!(a.form().unwrap().field("d.socket_cut").is_none());
}

#[test]
fn diagrams_follow_the_method_and_reset_in_one_step() {
    let mut a = open(rear_frame());
    let form = a.form().unwrap();
    assert_eq!(form.diagram, Some("frame_joints"));
    let Kind::Choice(methods) = &form.field("frame_method").unwrap().kind else { panic!("methods") };
    assert_eq!(methods.len(), 6);
    a.form_instant("frame_method", "tig");
    assert_eq!(a.form().unwrap().field("d.fillet_radius_mm").unwrap().label, "TIG bead radius");
    a.form_instant("joint_method", "fillet_brazed");
    let f = a.form().unwrap();
    assert_eq!(f.field("joint_heading").unwrap().label, "This joint (override)");
    assert!(f.fields.iter().any(|field| matches!(field.kind, Kind::PanelDiagram("frame_joint_override"))));
    assert_eq!(f.field("j.fillet_radius_mm").unwrap().label, "Fillet radius");
    assert!(f.field("j.angle").unwrap().label.contains('°'));
    let count = steps(&a);
    a.form_action("reset_joint");
    assert_eq!(steps(&a), count);
    assert!(a.form().unwrap().field("reset_joint").is_none());
    for (method, key) in [("lugged_brazed", "socket_depth_mm"), ("bonded", "socket_depth_mm"), ("sleeved", "overlap_mm")] {
        a.form_instant("frame_method", method);
        assert_eq!(a.form().unwrap().field(&format!("d.{key}")).unwrap().letter, Some('E'));
    }
    assert!(a.apply_panel());
    assert_eq!(steps(&a), count + 1);
    a.go_to(0);
    assert!(joining(&a).is_null());
    a.go_to(1);
    assert_eq!(joining(&a)["default"]["method"], "sleeved");
    a.open_command("sleeves");
    let sleeves = a.form().unwrap();
    assert_eq!(sleeves.diagram, Some("frame_sleeves"));
    assert_eq!(sleeves.field("seat_sleeve.radial_gap_mm").unwrap().letter, Some('E'));
    assert_eq!(sleeves.field("seat_sleeve_lower.radial_gap_mm").unwrap().letter, Some('J'));
    a.open_command("rear");
    let rear = a.form().unwrap();
    assert_eq!(rear.diagram, Some("rear"));
    assert!(rear.field("bb_shell").is_none());
    assert_eq!(rear.field("bb_width").unwrap().letter, Some('J'));
    assert_eq!(rear.field("bb_od").unwrap().letter, Some('K'));
}
