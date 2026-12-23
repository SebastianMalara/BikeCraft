//! The Features section (#226): presets, the editor on the shared placement
//! (#225), duplicates with fresh IDs, deletes that keep routes valid, the
//! panels that show placed features without dropping them, and the markers.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::forms::{self, features};
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::Settings;
use egui::{Vec2, pos2};
use egui_kittest::Harness;
use serde_json::{Value, json};

type State = Option<BikeCraftApp>;

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().unwrap()
}

fn harness() -> Harness<'static, State> {
    let settings = Settings { lang: Lang::En, ..Settings::default() };
    let mut h = Harness::builder().with_size(Vec2::new(1440.0, 900.0)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
            app.ui(ui);
        },
        None,
    );
    h.step();
    let document = serde_json::from_str(include_str!("../../../../examples/gravel-mass.json")).unwrap();
    assert!(app(&mut h).load(document, None, "opened", true));
    h
}

fn set(a: &mut BikeCraftApp, key: &str, value: &str) {
    let index = a.form().unwrap().fields.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("missing field {key}"));
    a.panel_mut().unwrap().draft[index] = value.into();
}

fn error(a: &BikeCraftApp) -> Option<String> {
    a.panel().and_then(|p| p.error.clone())
}

fn add(a: &mut BikeCraftApp, preset: &str) {
    a.open_command("features");
    a.form_select("preset", preset.into());
    a.form_action("add");
    assert!(error(a).is_none(), "{preset}: {:?}", error(a));
}

fn mount<'a>(a: &'a BikeCraftApp, id: &str) -> &'a Value {
    a.doc().document["accessories"].as_array().unwrap().iter().find(|m| m["id"] == id).unwrap_or(&Value::Null)
}

fn guide<'a>(a: &'a BikeCraftApp, id: &str) -> &'a Value {
    a.doc().document["cables"]["guides"].as_array().into_iter().flatten().find(|g| g["id"] == id).unwrap_or(&Value::Null)
}

fn solved<'a>(a: &'a BikeCraftApp, list: &str, id: &str) -> &'a Value {
    let scene = &a.doc().drawing.scene;
    let rows = if list == "mounts" { &scene["accessories"]["mounts"] } else { &scene["cables"]["guides"] };
    rows.as_array().into_iter().flatten().find(|r| r["id"] == id).unwrap_or(&Value::Null)
}

fn point(v: &Value) -> [f64; 3] {
    [0, 1, 2].map(|i| v[i].as_f64().unwrap())
}

// The solved geometry's `tubes` only holds the top and down tubes: a new axial
// reference on the seat tube kept the old offset and moved the bosses.
#[test]
fn a_new_axial_reference_keeps_seat_tube_bosses_in_place() {
    let mut h = harness();
    let a = app(&mut h);
    add(a, "bottle-bosses-m5-64-seat");
    let station = |a: &BikeCraftApp| solved(a, "mounts", "attacco-1")["placement"]["station_mm"].as_f64().unwrap();
    let start = station(a);
    a.form_instant("axial", "end");
    assert!(error(a).is_none(), "{:?}", error(a));
    assert!((station(a) - (start + 64.0)).abs() < 0.02, "end: {} from {start}", station(a));
    a.form_instant("axial", "joint");
    assert!(error(a).is_none(), "{:?}", error(a));
    assert!((station(a) - start).abs() < 0.5, "joint: {} from {start}", station(a));
    a.form_instant("axial", "percent");
    assert!((station(a) - start).abs() < 0.5, "percent: {} from {start}", station(a));
}

#[test]
fn preset_actions_preview_and_changed_applies_are_undoable() {
    let mut h = harness();
    let a = app(&mut h);
    let initial = a.doc().document.clone();
    let steps = a.doc().history.steps().len();
    add(a, "bottle-bosses-m5-64");
    // Built-in preset names follow the interface language, not the library's Italian.
    let form = a.form().unwrap();
    let field = form.fields.iter().find(|f| f.key == "preset").unwrap();
    let forms::Kind::Choice(options) = &field.kind else { panic!("preset is a choice") };
    assert!(options.iter().any(|(id, name)| id == "bottle-bosses-m5-64" && name == "Bottle bosses M5 · down tube · 64 mm"), "{options:?}");
    let m = mount(a, "attacco-1");
    assert_eq!(m["preset"], "bottle-bosses-m5-64");
    assert_eq!(m["thread"], "M5");
    assert_eq!(m["spacing_mm"], 64.0);
    assert_eq!(m["placement"]["reference"], "start");
    assert!(m.get("distance_mm").is_none() && m.get("clock_deg").is_none());
    assert_eq!(a.doc().history.steps().len(), steps);
    assert!(a.apply_panel());
    assert_eq!(a.doc().history.steps().len(), steps + 1);
    assert_eq!(a.panel().unwrap().sel["item"], "m:attacco-1");

    // The editor writes the placement, in model units, and drops nothing else.
    set(a, "offset_mm", "150");
    set(a, "angle_deg", "-20");
    assert!(a.apply_panel(), "{:?}", error(a));
    let m = mount(a, "attacco-1").clone();
    assert_eq!(m["placement"], json!({"reference":"start","offset_mm":150.0,"around":"angle","angle_deg":-20.0}));
    assert_eq!(m["preset"], "bottle-bosses-m5-64");
    let r = &solved(a, "mounts", "attacco-1")["placement"];
    assert!((r["station_mm"].as_f64().unwrap() - 150.0).abs() < 1e-6, "{r}");
    assert!((r["angle_deg"].as_f64().unwrap() + 20.0).abs() < 1e-6, "{r}");

    // Out of range: refused before solving, the document stays.
    set(a, "angle_deg", "200");
    assert!(!a.apply_panel());
    assert!(error(a).is_some_and(|e| e.contains("180")), "{:?}", error(a));
    assert_eq!(*mount(a, "attacco-1"), m);
    a.reset_draft();

    // Mode fields act at once with the defaults they need; a new axial
    // reference keeps the bosses where they are.
    let station = |a: &BikeCraftApp| solved(a, "mounts", "attacco-1")["placement"]["station_mm"].as_f64().unwrap();
    a.form_instant("axial", "joint");
    assert!(error(a).is_none(), "{:?}", error(a));
    let p = &mount(a, "attacco-1")["placement"];
    assert_eq!(p["reference"], "joint");
    assert_eq!(p["joint"], "down_head_joint", "{p}");
    assert!((station(a) - 150.0).abs() < 0.02, "{}", station(a));
    a.form_instant("axial", "end");
    assert!(error(a).is_none(), "{:?}", error(a));
    assert!((station(a) - (150.0 + 64.0)).abs() < 0.02, "{}", station(a));
    a.form_instant("axial", "percent");
    assert!(error(a).is_none(), "{:?}", error(a));
    assert!((station(a) - 150.0).abs() < 0.5, "{}", station(a));
    assert!(mount(a, "attacco-1")["placement"]["percent"].as_f64().is_some_and(|p| p > 0.0 && p < 100.0));
    assert!(mount(a, "attacco-1")["placement"].get("joint").is_none());
    a.form_instant("around", "perimeter");
    let p = &mount(a, "attacco-1")["placement"];
    assert!(p["perimeter_mm"].is_number() && p.get("angle_deg").is_none(), "{p}");
    a.form_instant("thread", "plain");
    assert_eq!(mount(a, "attacco-1")["bore_diameter_mm"].as_f64(), Some(5.0));
    assert_eq!(solved(a, "mounts", "attacco-1")["thread"], "plain");
    a.form_instant("thread", "M5_rivnut");
    assert!(mount(a, "attacco-1").get("bore_diameter_mm").is_none());
    assert_eq!(solved(a, "mounts", "attacco-1")["tube_hole_mm"], 7.0);

    // A bad draft stays open, and a valid draft applies to both records atomically.
    let before = a.doc().document.clone();
    set(a, "spacing_mm", "bad");
    a.form_action("duplicate");
    assert!(error(a).is_some());
    assert_eq!(a.doc().document, before);
    assert_eq!(a.panel().unwrap().sel["item"], "m:attacco-1");
    assert!(a.panel().unwrap().draft.iter().any(|text| text == "bad"));
    set(a, "spacing_mm", "65");
    a.form_action("duplicate");
    assert!(error(a).is_none(), "{:?}", error(a));
    assert_eq!(mount(a, "attacco-1")["spacing_mm"], 65.0);
    let copy = mount(a, "attacco-2").clone();
    let mut expected = mount(a, "attacco-1").clone();
    expected["id"] = json!("attacco-2");
    assert_eq!(copy, expected);
    assert_eq!(a.panel().unwrap().sel["item"], "m:attacco-2");
    a.form_action("delete");
    assert!(mount(a, "attacco-2").is_null());
    assert!(mount(a, "attacco-1").is_object());

    let latest = a.doc().document.clone();
    assert_eq!(a.doc().history.steps().len(), steps + 2);
    assert!(a.apply_panel());
    assert_eq!(a.doc().history.steps().len(), steps + 3);
    a.go_to(steps - 1);
    assert_eq!(a.doc().document, initial);
    a.go_to(steps + 2);
    assert_eq!(a.doc().document, latest);
}

#[test]
fn duplicate_at_capacity_preserves_the_valid_source_draft() {
    let mut h = harness();
    let a = app(&mut h);
    add(a, "bottle-bosses-m5-64");
    assert!(a.apply_panel(), "{:?}", error(a));
    let source = mount(a, "attacco-1").clone();
    let mounts: Vec<_> = (1..=24)
        .map(|i| {
            let mut record = source.clone();
            record["id"] = json!(format!("attacco-{i}"));
            record
        })
        .collect();
    let full = a.engine.operation("assembly.accessories", json!({"document": a.doc().document,"mounts": mounts})).unwrap();
    a.commit(full, "features", "Full list");
    a.form_select("item", "m:attacco-1".into());
    set(a, "spacing_mm", "65");
    let form = a.form().unwrap();
    let panel = a.panel().unwrap();
    let draft = panel.draft.clone();
    let selection = panel.sel.clone();
    let edited = forms::apply(a, "features", &form, &draft, &selection).unwrap().unwrap().0;
    assert_eq!(edited["accessories"][0]["spacing_mm"], 65.0);
    let revision = a.doc().history.revision().to_owned();

    a.form_action("duplicate");
    assert_eq!(error(a).as_deref(), Some(a.lang().t("componenti.mountLimit")));
    assert_eq!(a.doc().history.revision(), revision);
    assert_eq!(mount(a, "attacco-1")["spacing_mm"], 64.0);
    assert_eq!(a.panel().unwrap().sel, selection);
    assert_eq!(a.panel().unwrap().draft, draft);
}

#[test]
fn ports_keep_routes_and_refuse_deletes_that_would_break_them() {
    let mut h = harness();
    let a = app(&mut h);
    add(a, "port-entry-down-tube");
    add(a, "port-exit-down-tube");
    add(a, "vent-2");
    assert!(a.apply_panel(), "{:?}", error(a));
    assert_eq!(guide(a, "guida-3")["fitting"], "vent");
    let routes = json!([{"id":"percorso-1","purpose":"rear_brake","diameter_mm":5,"bend_radius_mm":30,"routing":"mixed",
        "waypoints":[[300,0,600],{"guide":"guida-1","channel":1},{"guide":"guida-2","channel":1},[-100,0,250]],
        "internal_spans":[{"entry":"guida-1","exit":"guida-2"}]}]);
    let next = a
        .engine
        .operation("assembly.cables", json!({"document":a.doc().document,"changes":{"routes":routes}}))
        .unwrap_or_else(|e| panic!("{e}"));
    a.commit(next, "features", "route");
    let route = a.doc().document["cables"]["routes"][0].clone();

    // A route through a vent is refused by the core.
    let bad =
        json!([{"id":"x","purpose":"other","diameter_mm":2,"bend_radius_mm":30,"waypoints":[[300,0,600],{"guide":"guida-3","channel":1}]}]);
    let refused = a.engine.operation("assembly.cables", json!({"document":a.doc().document,"changes":{"routes":bad}}));
    assert!(refused.is_err_and(|e| e.contains("vent or drain")));

    a.form_select("item", "g:guida-1".into());
    let before = a.doc().document.clone();
    a.form_action("delete");
    assert!(error(a).is_some());
    assert_eq!(a.doc().document, before);

    // Editing and duplicating the port keeps the route's references.
    set(a, "offset_mm", "95");
    assert!(a.apply_panel(), "{:?}", error(a));
    assert_eq!(guide(a, "guida-1")["placement"]["offset_mm"], 95.0);
    a.form_action("duplicate");
    assert_eq!(guide(a, "guida-4")["preset"], "port-entry-down-tube");
    assert_eq!(a.doc().document["cables"]["routes"][0], route);

    // Changing the kind away from a port drops its fitting.
    a.form_select("item", "g:guida-3".into());
    a.form_instant("kind", "guide");
    assert!(guide(a, "guida-3").get("fitting").is_none());

    assert!(a.apply_panel(), "{:?}", error(a));

    // The Cable routing panel edits a placed port without losing what it does not show.
    a.open_command("routing");
    a.form_select("item", "g:guida-1".into());
    let form = a.form().unwrap();
    assert!(form.field("g.distance_mm").is_none() && form.field("g.clock_deg").is_none());
    set(a, "g.width_mm", "6");
    assert!(a.apply_panel(), "{:?}", error(a));
    let g = guide(a, "guida-1");
    assert_eq!(g["width_mm"], 6.0);
    assert_eq!(g["placement"]["offset_mm"], 95.0);
    assert_eq!(g["preset"], "port-entry-down-tube");
    assert!(g.get("distance_mm").is_none());
}

#[test]
fn legacy_features_migrate_to_the_same_point() {
    let mut h = harness();
    let a = app(&mut h);
    a.open_command("bottles");
    a.form_action("add");
    assert!(a.apply_panel(), "{:?}", error(a));
    let legacy = mount(a, "attacco-1").clone();
    assert!(legacy["distance_mm"].is_number() && legacy.get("placement").is_none());
    let before = point(&solved(a, "mounts", "attacco-1")["bosses"][1]["placement"]["surface_mm"]);

    a.open_command("features");
    a.form_select("item", "m:attacco-1".into());
    assert!(a.form().unwrap().notes.iter().any(|n| n.contains("distance and clock")));
    set(a, "boss_height_mm", "7");
    assert!(a.apply_panel(), "{:?}", error(a));
    let m = mount(a, "attacco-1");
    assert!(m["placement"].is_object() && m.get("distance_mm").is_none() && m.get("clock_deg").is_none(), "{m}");
    assert_eq!(m["boss_height_mm"], 7.0);
    let after = point(&solved(a, "mounts", "attacco-1")["bosses"][1]["placement"]["surface_mm"]);
    for i in 0..3 {
        assert!((before[i] - after[i]).abs() < 1e-6, "{before:?} {after:?}");
    }

    // The Bottles panel now shows the placement and keeps it on its own edits.
    a.open_command("bottles");
    a.form_select("mount", "attacco-1".into());
    let form = a.form().unwrap();
    assert!(form.field("distance_mm").is_none() && form.field("placement").is_some());
    set(a, "spacing_mm", "70");
    assert!(a.apply_panel(), "{:?}", error(a));
    let m = mount(a, "attacco-1");
    assert_eq!(m["spacing_mm"], 70.0);
    assert!(m["placement"].is_object() && m.get("distance_mm").is_none());
}

#[test]
fn markers_open_the_editor_and_the_tree_groups_features_by_tube() {
    let mut h = harness();
    let a = app(&mut h);
    add(a, "bottle-bosses-m5-64");
    add(a, "port-exit-down-tube");
    add(a, "guide-top-tube");
    assert!(a.apply_panel(), "{:?}", error(a));
    let markers = features::markers(a);
    // Two bosses, one port, one guide.
    assert_eq!(markers.len(), 4, "{markers:?}");
    assert_eq!(markers.iter().filter(|m| m.2).count(), 3);
    let surface = point(&solved(a, "guides", "guida-1")["placement"]["surface_mm"]);
    let at = markers.iter().find(|(k, ..)| k == "g:guida-1").unwrap().1;
    assert_eq!(at.map(f64::from), surface.map(|v| f64::from(v as f32)));

    // A side projection: the marker under the pointer wins; elsewhere, none.
    let project = |p: [f32; 3]| pos2(p[0], -p[2]);
    let screen = project(at);
    assert_eq!(features::hit(&markers, screen + egui::vec2(3.0, 2.0), project).as_deref(), Some("g:guida-1"));
    assert_eq!(features::hit(&markers, pos2(5000.0, 5000.0), project), None);
    a.open_command("bottles");
    features::open(a, "g:guida-1");
    let p = a.panel().unwrap();
    assert_eq!((p.cmd, p.sel["item"].as_str()), ("features", "g:guida-1"));

    let group = features::tree(a).pop().unwrap();
    let rows: Vec<_> = group.rows.iter().map(|r| (r.cmd, r.sel[0].1.as_str())).collect();
    // Down tube first (the bosses and the port), then the top tube.
    assert_eq!(rows, [("features", "m:attacco-1"), ("features", "g:guida-1"), ("features", "g:guida-2")]);
    assert!(forms::has_form("features"));
}

/// Angled ports (#227): the editor writes the drilling tool, the resolved part
/// shows the tool angle, the wall opening and why it is still a marker, and
/// changing the kind away from a port drops the tool.
#[test]
fn a_port_takes_a_tilted_tool_and_shows_its_opening() {
    let mut h = harness();
    let a = app(&mut h);
    add(a, "port-entry-down-tube");
    let id = "guida-1";
    assert!(guide(a, id).get("tool").is_none());
    assert!(a.form().unwrap().field("r.axis").is_none());
    set(a, "tilt_along_deg", "30");
    set(a, "end_radius_mm", "2");
    assert!(a.apply_panel(), "{:?}", error(a));
    // The core stores the whole tool: the axis and untouched angles included.
    let saved = json!({"axis":"normal","tilt_along_deg":30.0,"tilt_side_deg":0.0,"slot_angle_deg":0.0,"end_radius_mm":2.0});
    assert_eq!(guide(a, id)["tool"], saved);
    let tool = &solved(a, "guides", id)["tool"];
    assert!((tool["tool_angle_deg"].as_f64().unwrap() - 30.0).abs() < 1e-6, "{tool}");
    // The CAD feature adapter (#231) cuts a tilted, radiused slot too.
    assert_eq!(tool["cut_limits"], json!([]));
    let form = a.form().unwrap();
    let info = |key: &str| form.fields.iter().find(|f| f.key == key).map(|f| f.value.clone()).unwrap_or_default();
    assert_eq!(info("r.tool"), "30°");
    assert!(form.field("r.axis").is_some());
    assert_eq!(info("r.cut"), "Planned CAD cut");
    // Out of range: refused before solving.
    set(a, "tilt_side_deg", "75");
    assert!(!a.apply_panel());
    assert_eq!(guide(a, id)["tool"], saved);
    // A guide has no drilling tool.
    a.form_instant("kind", "guide");
    assert!(error(a).is_none(), "{:?}", error(a));
    assert!(guide(a, id).get("tool").is_none());
}

fn frame_geometry(a: &BikeCraftApp) -> &Value {
    &a.doc().document["frame"]["geometry"]
}

/// BB shell standards (#228): the rear panel writes a standard with its width,
/// bore and outside diameter in one edit and shows them as values; custom
/// makes them editable again; the generic shell keeps its note. A feature
/// moved onto the shell lands under it, on the centre plane.
#[test]
fn a_bb_standard_sets_the_shell_and_features_sit_on_it() {
    let mut h = harness();
    let a = app(&mut h);
    a.open_command("rear");
    let generic = a.form().unwrap();
    assert!(generic.fields.iter().any(|f| f.key == "bb_width"));
    assert!(generic.notes.iter().any(|n| n.contains("not verified")), "{:?}", generic.notes);
    let before = a.doc().history.current();
    a.form_instant("bb_standard", "t47-68");
    assert!(error(a).is_none(), "{:?}", error(a));
    let g = frame_geometry(a);
    assert_eq!(g["bb_standard"], "t47-68");
    assert_eq!((g["bb_width"].as_f64(), g["bb_bore"].as_f64(), g["bb_od"].as_f64()), (Some(68.0), Some(45.92), Some(50.8)));
    assert_eq!(a.doc().history.current(), before);
    assert!(a.apply_panel());
    assert_eq!(a.doc().history.current(), before + 1);
    let form = a.form().unwrap();
    let info = |key: &str| form.fields.iter().find(|f| f.key == key).map(|f| f.value.clone()).unwrap_or_default();
    assert_eq!(info("bb_thread"), "M47 × 1.0");
    assert!(form.notes.iter().all(|n| !n.contains("not verified")));
    // Width and bore are values now: the panel has no editable width.
    set(a, "bb_od", "52");
    assert!(a.apply_panel(), "{:?}", error(a));
    assert_eq!(frame_geometry(a)["bb_od"].as_f64(), Some(52.0));
    a.form_instant("bb_standard", "custom");
    set(a, "bb_width", "70");
    assert!(a.apply_panel(), "{:?}", error(a));
    assert_eq!((frame_geometry(a)["bb_standard"].as_str(), frame_geometry(a)["bb_width"].as_f64()), (Some("custom"), Some(70.0)));
    a.form_instant("bb_standard", "generic");
    assert!(a.apply_panel(), "{:?}", error(a));
    assert!(frame_geometry(a)["bb_standard"].is_null());

    // A drain moved onto the shell: centre plane, underneath.
    add(a, "drain-4");
    set(a, "tube", "bb_shell");
    assert!(a.apply_panel(), "{:?}", error(a));
    let placement = &guide(a, "guida-1")["placement"];
    assert_eq!((placement["reference"].as_str(), placement["joint"].as_str()), (Some("joint"), Some("bb")));
    let at = point(&solved(a, "guides", "guida-1")["placement"]["surface_mm"]);
    let od = frame_geometry(a)["bb_od"].as_f64().unwrap();
    // The scene is in the ground pose: a slight pitch moves the point by microns.
    assert!(at[0].abs() < 0.01 && at[1].abs() < 1e-6 && (at[2] + od / 2.0).abs() < 0.01, "{at:?}");
}

/// Vents and drains (#229): the panel previews one vent per sealed tube
/// without one, adds them in one undo step, proposes nothing twice, takes the
/// user's marks and adds the low-point drains.
#[test]
fn vents_are_previewed_added_in_one_step_and_never_twice() {
    let mut h = harness();
    let a = app(&mut h);
    a.open_command("vents");
    let venting = |a: &BikeCraftApp| a.doc().drawing.scene["venting"].clone();
    let guides = |a: &BikeCraftApp| a.doc().document["cables"]["guides"].as_array().map_or(0, Vec::len);
    assert_eq!(venting(a)["unvented"], json!(["top_tube", "down_tube"]));
    let form = a.form().unwrap();
    let field = |form: &forms::Form, key: &str| form.fields.iter().find(|f| f.key == key).map(|f| (f.label.clone(), f.value.clone()));
    assert!(field(&form, "add_vents").unwrap().0.ends_with("(2)"));
    assert!(field(&form, "vent:down_tube").unwrap().1.starts_with("Hidden in the shell"), "{:?}", field(&form, "vent:down_tube"));
    let before = a.doc().history.current();
    a.form_action("add_vents");
    assert!(error(a).is_none(), "{:?}", error(a));
    assert_eq!((a.doc().history.current(), guides(a)), (before, 2));
    assert!(a.apply_panel());
    assert_eq!((a.doc().history.current(), guides(a)), (before + 1, 2));
    assert_eq!(venting(a)["proposed_vents"], json!([]));
    assert!(field(&a.form().unwrap(), "add_vents").is_none());
    a.go_to(before);
    assert_eq!(guides(a), 0);

    // Marks: the top tube marked open needs no vent; automatic again infers it.
    a.form_instant("seal:top_tube", "open");
    assert_eq!(a.doc().document["cables"]["sealed_tubes"], json!({"top_tube": false}));
    assert_eq!(venting(a)["unvented"], json!(["down_tube"]));
    a.form_instant("seal:top_tube", "auto");
    assert_eq!(venting(a)["unvented"], json!(["top_tube", "down_tube"]));

    // The seal and proposals share one preview and confirmation.
    a.close_panel();
    a.open_command("vents");
    let initial = a.doc().document.clone();
    let before = a.doc().history.current();
    a.form_instant("seal:top_tube", "open");
    a.form_action("add_vents");
    let drains = venting(a)["proposed_drains"].as_array().unwrap().len();
    assert!(drains >= 2, "{drains}");
    a.form_action("add_drains");
    assert_eq!(a.doc().history.current(), before);
    assert!(a.apply_panel());
    assert_eq!(a.doc().history.current(), before + 1);
    assert_eq!(venting(a)["proposed_drains"], json!([]));
    assert_eq!(venting(a)["low_points"][0]["drains"], json!(["drain-bb-shell"]));
    let latest = a.doc().document.clone();
    a.go_to(before);
    assert_eq!(a.doc().document, initial);
    a.go_to(before + 1);
    assert_eq!(a.doc().document, latest);
}

#[test]
fn a_frame_without_features_shows_and_adds_its_vents() {
    let mut h = harness();
    let frame = serde_json::from_str(include_str!("../../../../examples/albarda-m.json")).unwrap();
    assert!(app(&mut h).load(frame, None, "opened", true));
    let a = app(&mut h);
    assert!(a.doc().document.get("assembly_version").is_none());
    a.open_command("vents");
    let proposed = a.doc().drawing.scene["venting"]["proposed_vents"].as_array().map_or(0, Vec::len);
    assert!(proposed >= 1, "{:?}", a.doc().drawing.scene["venting"]);
    let before = a.doc().history.current();
    a.form_action("add_vents");
    assert!(a.apply_panel(), "{:?}", error(a));
    assert!(error(a).is_none(), "{:?}", error(a));
    assert_eq!(a.doc().history.current(), before + 1);
    assert_eq!(a.doc().document["cables"]["guides"].as_array().map_or(0, Vec::len), proposed);
    assert_eq!(a.doc().drawing.scene["venting"]["proposed_vents"], json!([]));
}

#[test]
fn project_click_selects_the_same_record_and_quarter_turn_as_the_hole_table() {
    let mut h = harness();
    let a = app(&mut h);
    add(a, "guide-top-tube");
    assert_eq!(a.form().unwrap().field("r.status").unwrap().value, "Marker only: not cut in 3D");
    add(a, "bottle-bosses-m5-64");
    set(a, "angle_deg", "90");
    assert!(a.apply_panel(), "{:?}", error(a));
    let f = a.form().unwrap();
    let field = f.field("r.section").unwrap();
    assert_eq!(field.label, "Viewed from start towards end");
    let forms::Kind::Diagram { svg, .. } = &field.kind else { panic!() };
    assert!(svg.contains("cx=\"169.60\" cy=\"98.00\""), "{svg}");
    assert_eq!(f.field("r.status").unwrap().value, "Real hole");
    assert_eq!(solved(a, "mounts", "attacco-1")["placement"]["angle_deg"], 90.);
    a.close_panel();
    for _ in 0..4 {
        h.step();
    }
    let a = app(&mut h);
    let at = features::markers(a).into_iter().find(|(k, ..)| k == "m:attacco-1").unwrap().1;
    let sheet = a.probe.sheet.unwrap();
    let vb = a.doc().drawing.view_box;
    let pos = sheet.min + egui::vec2(at[0] - vb[0], -at[2] - vb[1]) * (sheet.width() / vb[2]);
    h.event(egui::Event::PointerMoved(pos));
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.step();
    }
    let panel = app(&mut h).panel().unwrap();
    assert_eq!(panel.cmd, "features");
    assert_eq!(panel.sel["item"], "m:attacco-1");
}

#[test]
fn placement_follows_the_local_oval_and_names_a_flat_face() {
    for (shape, angle) in [("oval", "90"), ("rectangular", "0")] {
        let mut h = harness();
        let a = app(&mut h);
        a.open_command("profile");
        a.form_select("member", "down_tube".into());
        set(a, "s0.shape", shape);
        set(a, "s0.width_mm", "30");
        set(a, "s0.height_mm", "40");
        set(a, "uniform", "true");
        assert!(a.apply_panel(), "{:?}", error(a));
        add(a, "bottle-bosses-m5-64");
        set(a, "angle_deg", angle);
        assert!(a.apply_panel(), "{:?}", error(a));
        let f = a.form().unwrap();
        let forms::Kind::Diagram { svg, .. } = &f.field("r.section").unwrap().kind else { panic!() };
        if shape == "oval" {
            // 30 × 40, so the 90° point is 15 × (112 / 50) to the right.
            assert!(svg.contains("cx=\"163.60\" cy=\"98.00\""), "{svg}");
            assert!(f.field("r.face").is_none());
        } else {
            assert_eq!(f.field("r.face").unwrap().value, Lang::En.t("features.face.top"));
            assert_eq!(f.field("r.status").unwrap().value, "Marker only: not cut in 3D");
            assert!(features::outlines(a).is_empty());
        }
    }
}

#[test]
fn shifter_pair_shares_selection_and_undo_without_duplicate_stops() {
    let mut h = harness();
    let a = app(&mut h);
    add(a, "down-tube-shifters");
    let id = "attacco-1";
    let markers = features::markers(a);
    assert_eq!(markers.iter().filter(|(k, ..)| k == "m:attacco-1").count(), 2);
    for (_, point, _) in &markers {
        for project in [|p: [f32; 3]| pos2(p[0], -p[2]), |p: [f32; 3]| pos2(p[1], -p[2])] {
            let at = project(*point) + egui::vec2(11.9, 0.);
            assert_eq!(features::hit(&markers, at, project).as_deref(), Some("m:attacco-1"));
        }
    }
    assert!(features::outlines(a).is_empty());
    assert!(a.form().unwrap().field("r.section").is_some());
    set(a, "from_head", "135");
    set(a, "pair.flat_deg", "20");
    assert!(a.apply_panel(), "{:?}", error(a));
    assert_eq!(mount(a, id)["placement"]["offset_mm"], -135.);
    assert_eq!(mount(a, id)["trunnions"]["flat_deg"], 20.);
    let applied = a.doc().history.steps().len();
    for mode in ["stops", "adapters", "continuous", "stops"] {
        a.form_instant("pair.routing", mode);
        assert!(error(a).is_none(), "{:?}", error(a));
        assert_eq!(mount(a, id)["trunnions"]["routing"], mode);
        let m = solved(a, "mounts", id);
        assert_eq!(m["routes"].as_array().unwrap().len(), if mode == "continuous" { 2 } else { 4 });
        assert_eq!(
            m["primitives"].as_array().unwrap().len(),
            match mode {
                "stops" => 8,
                "adapters" => 4,
                _ => 2,
            }
        );
    }
    // The intermediate routing modes remain a preview. The final choice becomes a separate confirmation.
    assert_eq!(a.doc().history.steps().len(), applied);
    assert!(a.apply_panel());
    assert_eq!(a.doc().history.steps().len(), applied + 1);
    a.go_to(applied - 2);
    assert!(a.doc().document["accessories"].as_array().is_none_or(|mounts| mounts.iter().all(|mount| mount["id"] != id)));
    a.go_to(applied);
    assert_eq!(mount(a, id)["trunnions"]["routing"], "stops");
    assert_eq!(mount(a, id)["trunnions"]["flat_deg"], 20.);
}

#[test]
fn project_click_routes_shifters_to_features_and_bottles_to_mounts() {
    for (preset, command, selector, target) in
        [("down-tube-shifters", "features", "item", "m:attacco-1"), ("bottle-bosses-m5-64", "bottles", "mount", "attacco-1")]
    {
        let mut h = harness();
        let a = app(&mut h);
        add(a, preset);
        assert!(a.apply_panel(), "{:?}", error(a));
        a.close_panel();
        for _ in 0..4 {
            h.step();
        }
        let a = app(&mut h);
        let drawing = &a.doc().drawing;
        let node = drawing.component_nodes.iter().find(|n| n.component.as_deref() == Some("accessory:attacco-1")).unwrap();
        let [x, y, width, _] = drawing.view_box;
        let sheet = a.probe.sheet.unwrap();
        let pos = sheet.min + egui::vec2(node.xy[0] - x, node.xy[1] - y) * (sheet.width() / width);
        h.event(egui::Event::PointerMoved(pos));
        h.step();
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.step();
        }
        let panel = app(&mut h).panel().unwrap();
        assert_eq!(panel.cmd, command);
        assert_eq!(panel.sel[selector], target);
    }
}
