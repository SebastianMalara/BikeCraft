//! Disegno › Quote e note (U4 P2): added dimensions and notes with Studio's
//! `project.annotations` payload, the standard readings and visible parts on the
//! sheet, reset layout and the drawing settings.

use bikecraft_egui::{
    app::{BikeCraftApp, Pick},
    forms::{quote, Kind},
    i18n::Lang,
    settings::{Settings, ThemeMode},
    sheet::{self, Options},
};
use bikecraft_presentation::standard_dimensions as standards;
use egui::vec2;
use egui_kittest::Harness;
use serde_json::{json, Value};

type State = Option<BikeCraftApp>;

fn harness() -> Harness<'static, State> {
    let settings = Settings { lang: Lang::En, theme: ThemeMode::Light, ..Settings::default() };
    let mut h = Harness::builder().with_size(vec2(1440., 900.)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui),
        None,
    );
    let a = app(&mut h);
    a.open_sample();
    a.workspace = 1;
    settle(&mut h);
    h
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().unwrap()
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..4 {
        h.step();
    }
}

fn steps(app: &BikeCraftApp) -> usize {
    app.doc().history.steps().len()
}

fn pretty(value: &Value) -> String {
    bikecraft_host::json::pretty(value)
}

fn edit(app: &mut BikeCraftApp, field: &str, value: &str) {
    let index = app.form().unwrap().fields.iter().position(|f| f.key == field).unwrap_or_else(|| panic!("no field {field}"));
    app.panel_mut().unwrap().draft[index] = value.into();
}

fn error(app: &BikeCraftApp) -> Option<String> {
    app.panel().and_then(|p| p.error.clone())
}

/// Each kind applies with Studio's payload (`{document, annotations}` to
/// `project.annotations`) and leaves exactly the core's document; one undo step,
/// undone byte for byte.
#[test]
fn every_annotation_kind_applies_as_studio_and_undoes_in_one_step() {
    let mut h = harness();
    let a = app(&mut h);
    for kind in ["aligned", "horizontal", "vertical", "angle", "inclination", "note"] {
        let before = a.doc().document.clone();
        let count = steps(a);
        a.open_command(if kind == "note" { "add_note" } else { "add_dim" });
        a.form_instant("kind", kind);
        edit(a, "label", &format!("{kind} label"));
        if kind == "angle" {
            edit(a, "offset", "80");
        }
        a.form_action("save");
        assert_eq!(error(a), None, "{kind}");
        assert_eq!(steps(a), count + 1, "{kind}: one step");
        let saved = quote::items(&a.doc().document).last().cloned().expect("saved item");
        assert_eq!(saved["kind"], kind);
        // Studio's submit row for the same form.
        let datums = ["bb", "head_top", "seat_top"];
        let n = match kind {
            "note" => 1,
            "angle" => 3,
            _ => 2,
        };
        let anchors: Vec<Value> = datums[..n].iter().map(|d| json!({"kind":"datum","datum":d})).collect();
        let offset = if kind == "angle" { 80.0 } else { 55.0 };
        let row = json!({"id": saved["id"], "kind": kind, "label": format!("{kind} label"), "anchors": anchors, "offset_mm": offset});
        let mut all: Vec<Value> = quote::items(&before).to_vec();
        all.push(row);
        let expected = a.engine.operation("project.annotations", json!({"document": before, "annotations": all})).unwrap();
        assert_eq!(pretty(&a.doc().document), pretty(&expected), "{kind}: the core's document");
        let id = saved["id"].as_str().unwrap();
        assert!(id.starts_with("a-") && id.len() == 38, "{id}");
        a.go_to(count - 1);
        assert_eq!(pretty(&a.doc().document), pretty(&before), "{kind}: undo byte for byte");
        a.go_to(count);
        a.close_panel();
    }
    assert_eq!(quote::items(&a.doc().document).len(), 6);
}

/// Studio's messages for coincident anchors and a bad offset; nothing changes.
#[test]
fn bad_anchors_and_offsets_show_studios_messages() {
    let mut h = harness();
    let a = app(&mut h);
    let before = pretty(&a.doc().document);
    let count = steps(a);
    a.open_command("add_dim");
    a.form_instant("src1", "bb");
    a.form_action("save");
    assert_eq!(error(a).as_deref(), Some(a.lang().t("annotation.errorDistinct")));
    assert_eq!((pretty(&a.doc().document), steps(a)), (before.clone(), count));

    a.form_instant("src1", "head_top");
    a.form_instant("kind", "angle");
    edit(a, "offset", "5");
    a.form_action("save");
    assert_eq!(error(a).as_deref(), Some(a.lang().t("annotation.errorCount")));
    assert_eq!((pretty(&a.doc().document), steps(a)), (before, count));
}

/// Choose on drawing: a datum answer sets the anchor; a fixed point takes the
/// click's X/Z (the pick is in model millimetres, z up); typed texts survive the pick.
#[test]
fn picks_set_datums_and_fixed_points() {
    let mut h = harness();
    let a = app(&mut h);
    a.open_command("add_dim");
    a.form_action("pick0");
    a.answer_pick(Pick::Datum("bb".into()));
    assert!(!a.panel_holds(), "picking the same anchor leaves the draft clean");
    edit(a, "label", "Kept");
    a.form_action("pick0");
    assert_eq!(a.pick_request(), Some("pick0"));
    a.answer_pick(Pick::Datum("rear_axle".into()));
    let form = a.form().unwrap();
    assert_eq!(form.field("src0").unwrap().value, "rear_axle");
    assert_eq!(form.field("label").unwrap().value, "Kept");
    a.dismiss_panel();
    assert_eq!(a.pending_cmd, Some("dismiss"), "the picked datum and stashed text are still pending");
    a.answer_pending(None);

    a.form_instant("src1", "point");
    a.form_action("pick1");
    a.answer_pick(Pick::Point([123.4, 256.5]));
    let form = a.form().unwrap();
    assert_eq!(form.field("x1").unwrap().value, "123.4");
    assert_eq!(form.field("z1").unwrap().value, "256.5");
    let count = steps(a);
    a.form_action("save");
    assert_eq!(error(a), None);
    assert_eq!(steps(a), count + 1);
    let saved = quote::items(&a.doc().document).last().unwrap().clone();
    assert_eq!(saved["anchors"], json!([{"kind":"datum","datum":"rear_axle"},{"kind":"point","x_mm":123.4,"z_mm":256.5}]));
    assert_eq!(saved["label"], "Kept");
}

/// The tree lists every annotation; its editor changes or removes it, one step each.
#[test]
fn tree_rows_edit_and_remove_annotations() {
    let mut h = harness();
    let a = app(&mut h);
    a.open_command("add_note");
    edit(a, "label", "Weld here");
    a.form_action("save");
    a.close_panel();
    let groups = bikecraft_egui::forms::output_tree_groups(a, bikecraft_egui::commands::Env::Disegno);
    let group = groups.iter().find(|g| g.label == a.lang().t("quote.annotations")).expect("annotations group");
    let row = group.rows.iter().find(|r| r.label == "Weld here").expect("note row");
    assert_eq!(row.cmd, "add_note");
    let (cmd, sel) = (row.cmd, row.sel.clone());
    a.open_command(cmd);
    for (key, value) in sel {
        a.form_select(&key, value);
    }
    assert_eq!(a.form().unwrap().field("label").unwrap().value, "Weld here");
    edit(a, "label", "Weld there");
    let count = steps(a);
    a.form_action("save");
    assert_eq!(steps(a), count + 1);
    assert_eq!(quote::items(&a.doc().document).len(), 1);
    assert_eq!(quote::items(&a.doc().document)[0]["label"], "Weld there");
    a.form_action("remove");
    assert_eq!(steps(a), count + 2);
    assert!(quote::items(&a.doc().document).is_empty());
}

/// The sheet carries the chosen readings as annotations of a document copy, as
/// drawing-sheet.js renders it, and names the project's revision (#256);
/// switching readings off gives the plain sheet.
#[test]
fn standard_readings_on_the_sheet_follow_the_choice() {
    let mut h = harness();
    let a = app(&mut h);
    let options = Options::for_app(a);
    let revision = a.doc().history.revision().to_owned();
    let studio = |document: &Value| {
        let mut payload = sheet::payload(document, &options, sheet::View::Side, Lang::En, true);
        payload["revision"] = revision.clone().into();
        bikecraft_presentation::sheet::from_payload(&payload, a.engine.resources()).unwrap()["svg"].as_str().unwrap().to_owned()
    };
    let plain = studio(&a.doc().document);
    let mut scene = a.doc().drawing.scene.clone();
    scene["document"] = a.doc().document.clone();
    let chosen = standards::chosen(&scene, "side", &standards::Choice::default());
    let (standard, _) = standards::export_standards(&a.doc().document, &chosen, None);
    assert!(standard.codes.len() > 8, "{:?}", standard.codes);
    let mut expected = studio(&standard.document);
    if standard.codes.contains(&"BBD") {
        // withoutLegacyDrop
        let xml = usvg::roxmltree::Document::parse(&expected).unwrap();
        let range = xml.descendants().find(|n| n.attribute("data-view-part") == Some("dimensions")).map(|n| n.range());
        drop(xml);
        if let Some(range) = range {
            expected.replace_range(range, "");
        }
    }
    assert_eq!(sheet::current_page(a).unwrap().svg, expected);
    assert!(expected.contains("Horizontal front-centre ·"));

    // One reading off, then all off: no document change, no step.
    let count = steps(a);
    a.open_command("standard_dims");
    let form = a.form().unwrap();
    assert_eq!(form.field("r:stack").unwrap().label, "Stack");
    assert_eq!(form.field("r:reach").unwrap().label, "Reach");
    assert_eq!(form.field("r:wheelbase").unwrap().label, "WB · Wheelbase");
    a.form_instant("r:stack", "false");
    assert!(a.settings.hidden_readings.iter().any(|id| id == "stack"));
    let page = sheet::current_page(a).unwrap().svg.clone();
    assert_ne!(page, expected);
    a.form_instant("active", "false");
    assert_eq!(sheet::current_page(a).unwrap().svg, plain);
    assert_eq!(steps(a), count);
}

/// Reset layout puts moved readings back in one step; nothing to reset, no step.
#[test]
fn reset_layout_is_one_step() {
    let mut h = harness();
    let a = app(&mut h);
    let moved = standards::with_step(&a.doc().document, "stack", 2);
    a.commit(moved, "dimension_layout", "Stack");
    let count = steps(a);
    a.open_command("reset_dims");
    assert!(a.form().unwrap().notes.join(" ").contains("Adjust their positions in Project"));
    assert!(a.form().unwrap().field("reset_layout").unwrap().enabled);
    a.form_action("reset_layout");
    assert_eq!(steps(a), count + 1);
    assert!(standards::layout(&a.doc().document).is_empty());
    assert!(!a.form().unwrap().field("reset_layout").unwrap().enabled);
    a.form_action("reset_layout");
    assert_eq!(steps(a), count + 1);
}

fn element_ranges(svg: &str, test: impl Fn(&usvg::roxmltree::Node) -> bool) -> Vec<std::ops::Range<usize>> {
    let xml = usvg::roxmltree::Document::parse(svg).unwrap();
    let mut ranges: Vec<_> = xml.descendants().filter(|n| n.is_element() && test(n)).map(|n| n.range()).collect();
    ranges.sort_by_key(|r| r.start);
    let mut outer: Vec<std::ops::Range<usize>> = Vec::new();
    for r in ranges {
        if outer.last().is_none_or(|last| r.start >= last.end) {
            outer.push(r);
        }
    }
    outer
}

/// Hiding a part removes exactly its elements from the sheet, and nothing else;
/// the document and the history stay as they were.
#[test]
fn hiding_a_part_removes_exactly_its_elements_from_the_sheet() {
    let mut h = harness();
    let a = app(&mut h);
    let before = (pretty(&a.doc().document), steps(a));
    let plain = sheet::current_page(a).unwrap().svg.clone();
    a.open_command("visible_parts");
    let form = a.form().unwrap();
    for (part, attribute, value) in [("top-tube", "data-tube", "top_tube"), ("front-wheel", "data-wheel", "wheel.front")] {
        assert!(form.field(&format!("p:{part}")).is_some(), "{part} listed");
        let ranges = element_ranges(&plain, |n| n.attribute(attribute) == Some(value));
        assert!(!ranges.is_empty(), "{part} on the sheet");
        a.form_instant(&format!("p:{part}"), "false");
        let hidden = sheet::current_page(a).unwrap().svg.clone();
        let mut expected = plain.clone();
        for r in ranges.into_iter().rev() {
            expected.replace_range(r, "");
        }
        assert_eq!(hidden, expected, "{part}: only its elements go");
        a.form_instant(&format!("p:{part}"), "true");
        assert_eq!(sheet::current_page(a).unwrap().svg, plain);
    }
    // Bare frame hides everything but the frame and the fork, Reset brings it back.
    a.form_action("bare");
    let bare = sheet::current_page(a).unwrap().svg.clone();
    assert!(element_ranges(&bare, |n| n.attribute("data-wheel").is_some()).is_empty());
    assert!(!element_ranges(&bare, |n| n.attribute("data-tube").is_some()).is_empty());
    a.form_action("reset");
    assert_eq!(sheet::current_page(a).unwrap().svg, plain);
    assert_eq!((pretty(&a.doc().document), steps(a)), before);
}

/// Drawing settings: centerlines and grid change the sheet, never the document.
#[test]
fn drawing_settings_change_the_sheet_not_the_document() {
    let mut h = harness();
    let a = app(&mut h);
    let before = (pretty(&a.doc().document), steps(a));
    let with_axes = sheet::current_page(a).unwrap().svg.clone();
    assert!(a.doc().sheet.centerlines);
    a.open_command("drawing_settings");
    let form = a.form().unwrap();
    assert!(matches!(form.field("centerlines").unwrap().kind, Kind::Check));
    a.form_instant("centerlines", "false");
    assert!(!a.doc().sheet.centerlines);
    assert!(!sheet::current_page(a).unwrap().svg.contains("data-tube-centerline"));
    a.form_instant("centerlines", "true");
    a.form_instant("grid", "true");
    assert!(Options::for_app(a).grid);
    a.form_instant("grid", "false");
    assert_eq!(sheet::current_page(a).unwrap().svg, with_axes);
    assert_eq!((pretty(&a.doc().document), steps(a)), before);
}

/// Light and dark screenshots of every P2 panel at 1440 × 900 (`BIKECRAFT_SHOTS`).
#[test]
fn screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (theme, name) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        let settings = Settings { lang: Lang::En, theme, ..Settings::default() };
        let mut h = Harness::builder().with_size(vec2(1440., 900.)).with_pixels_per_point(1.0).with_max_steps(12).wgpu().build_ui_state(
            move |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui),
            None,
        );
        let a = app(&mut h);
        a.open_sample();
        a.workspace = 1;
        // An added dimension, a note and an earlier state to compare with.
        a.open_command("add_dim");
        edit(a, "label", "BB to head");
        a.form_action("save");
        a.open_command("add_note");
        a.form_instant("src0", "rear_axle");
        edit(a, "label", "Check dropout");
        a.form_action("save");
        let d = a.doc();
        let next = a.engine.set_reading(&d.document, &d.drawing.scene, "stack", a.reading_value("stack").unwrap() + 15.0).unwrap();
        a.commit(next, "dimension", "STK");
        a.close_panel();
        settle(&mut h);
        let shot = |h: &mut Harness<'static, State>, cmd: &'static str, prepare: &dyn Fn(&mut BikeCraftApp)| {
            let a = app(h);
            a.close_panel();
            // The app keeps a pick across panels (`pick_request` only checks that a panel is open).
            a.cancel_pick();
            a.open_command(cmd);
            prepare(a);
            settle(h);
            h.render().unwrap().save(dir.join(format!("{cmd}-{name}.png"))).unwrap();
        };
        shot(&mut h, "standard_dims", &|_| {});
        shot(&mut h, "reset_dims", &|_| {});
        shot(&mut h, "add_dim", &|a| {
            a.form_select("item", quote::items(&a.doc().document)[0]["id"].as_str().unwrap().into());
            a.form_action("pick1");
        });
        shot(&mut h, "add_note", &|a| {
            a.form_select("item", quote::items(&a.doc().document)[1]["id"].as_str().unwrap().into());
        });
        shot(&mut h, "visible_parts", &|a| {
            a.form_instant("p:front-wheel", "false");
            a.form_instant("p:fork", "false");
        });
        shot(&mut h, "drawing_settings", &|_| {});
        shot(&mut h, "vs_revision", &|a| a.form_action("use_history"));
        shot(&mut h, "deltas", &|_| {});
        shot(&mut h, "vs_photo", &|a| {
            let jpeg = include_bytes!("data/photo-16x8.jpg");
            bikecraft_egui::forms::confronta::load_photo(a, "photo.jpg", jpeg).unwrap();
            edit(a, "ax", "2");
            edit(a, "ay", "6");
            edit(a, "bx", "14");
            edit(a, "by", "6");
            a.form_action("calibrate");
        });
    }
}

#[test]
fn saved_part_defaults_restore_each_plan_profile_and_its_enabled_switch() {
    use sheet::View::{Chainstay, Cockpit, Seatstay, Side};

    let mut h = harness();
    let a = app(&mut h);
    a.open_command("visible_parts");
    a.form_instant("p:fork", "false");
    for (view, part, wheel, mode) in
        [(Chainstay, "chain-drive", "rear", "rim"), (Seatstay, "seat-left", "rear", "tire"), (Cockpit, "stem", "front", "rim")]
    {
        a.doc_mut().sheet.view = view;
        a.form_instant("separate", "true");
        a.form_instant(&format!("p:{part}"), "false");
        a.form_instant(&format!("w:{wheel}"), mode);
    }
    a.form_instant("separate", "false");
    a.form_action("save_defaults");
    assert!(!a.doc().history.can_undo());

    // Reload settings with eframe's format and open a fresh project.
    let persisted = ron::to_string(&a.settings).unwrap();
    a.settings = ron::from_str(&persisted).unwrap();
    a.open_sample();
    a.open_command("visible_parts");
    for (view, part, wheel, mode) in [(Chainstay, "chain-drive", "rear", "rim"), (Seatstay, "seat-left", "rear", "tire")] {
        a.doc_mut().sheet.view = view;
        let profile = quote::export_profile(a, true);
        assert!(profile.is_hidden(part));
        assert_eq!(profile.wheel_mode(wheel), mode);
    }
    a.doc_mut().sheet.view = Cockpit;
    assert!(!quote::export_profile(a, true).is_hidden("stem"));
    a.form_instant("separate", "true");
    let cockpit = quote::export_profile(a, true);
    assert!(cockpit.is_hidden("stem"));
    assert_eq!(cockpit.wheel_mode("front"), "rim");
    a.doc_mut().sheet.view = Side;
    assert!(quote::export_profile(a, true).is_hidden("fork"));

    a.form_action("remove_defaults");
    a.open_sample();
    a.open_command("visible_parts");
    assert!(!quote::export_profile(a, true).is_hidden("fork"));
    a.doc_mut().sheet.view = Chainstay;
    assert!(!quote::export_profile(a, true).is_hidden("chain-drive"));
    assert!(!a.doc().history.can_undo());
}

#[test]
fn annotation_actions_state_their_result() {
    let mut h = harness();
    let a = app(&mut h);
    for cmd in ["add_dim", "add_note"] {
        a.open_command(cmd);
        assert_eq!(a.form().unwrap().field("save").unwrap().label, "Add to drawing");
        edit(a, "label", "Check weld");
        a.form_action("save");
        assert_eq!(a.form().unwrap().field("save").unwrap().label, "Save changes");
        a.close_panel();
    }
}
