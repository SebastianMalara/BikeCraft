//! The Beam study window on the Rust core (`beam.document.*`), its lazy diagram,
//! proactive localized eligibility messaging, and panel file hook; nothing here
//! edits the project or its history.

use std::path::PathBuf;

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::io::Msg;
use bikecraft_egui::settings::Settings;
use egui::{Id, Vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use serde_json::Value;

type State = Option<BikeCraftApp>;

fn harness(size: Vec2) -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings::default(), false));
            app.ui(ui);
        },
        None,
    );
    h.step();
    h
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..4 {
        h.step();
    }
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

/// A beam fixture of the host's parity tests: `{study, plan}`.
fn fixture(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../../crates/bikecraft-host/tests/fixtures/beam/{name}.json"));
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// The picked file the panel asked for arrives (as the dialog or the browser sends it).
fn pick(h: &mut Harness<'static, State>, bytes: Vec<u8>) {
    let purpose = app(h).panel_file_purpose("beam_open");
    let msg = Msg::Opened { purpose, label: "study.json".into(), path: None, bytes };
    app(h).tx.send(msg).unwrap();
    settle(h);
}

#[test]
fn beam_window_opens_documents_without_touching_the_project() {
    let mut h = harness(Vec2::new(1440.0, 900.0));
    app(&mut h).open_sample();
    settle(&mut h);
    app(&mut h).open_command("beam");
    settle(&mut h);
    let a = app(&mut h);
    let form = a.form().expect("beam form");
    assert!(form.window && form.read_only, "Beam opens as a read-only floating window");
    assert_eq!(form.diagram, Some("beam"));
    let open = form.field("beam_open").expect("open button");
    let create = form.field("beam_create").expect("create button");
    assert!(open.enabled);
    assert!(!create.enabled, "normal frame-only bike disables Create");
    assert!(
        create.hint.as_deref().is_some_and(|h| h.contains("assieme di riferimento") && h.contains("JSON")),
        "missing Italian reason beside Create: {:?}",
        create.hint
    );
    assert!(!open.label.to_lowercase().contains("beam"), "no mixed English in IT label: {}", open.label);
    assert!(!create.label.to_lowercase().contains("beam"), "no mixed English in IT label: {}", create.label);
    assert!(form.field("beam.status").is_none(), "no loaded study before opening one");
    let (document, steps) = (a.doc().document.clone(), a.doc().history.steps().len());

    // Direct create on a normal bike yields localized Italian, never raw English.
    app(&mut h).form_action("beam_create");
    settle(&mut h);
    let err = app(&mut h).panel().unwrap().error.clone().expect("localized error");
    assert!(err.contains("assieme di riferimento") && !err.contains("Beam study"), "{err}");

    // Focusing an example row highlights its guide and shows the localized caption.
    let lang = app(&mut h).lang();
    let row_c_label = format!("C — {}: {}", lang.t("study.beamOd"), lang.t("study.beamSectionValue"));
    let row_c = h.get_by_role_and_label(egui::Role::Button, &row_c_label);
    assert!(row_c.rect().height() >= 24.0, "single-line lettered row >= 24 pt: {:?}", row_c.rect());
    row_c.click();
    settle(&mut h);
    assert!(h.ctx.memory(|m| m.has_focus(Id::NULL.with(("form-field", "beam.od")))));
    assert!(h.query_by_label(&format!("{} · {}", lang.t("study.beamExampleTag"), lang.t("diagram.beam.beam_tube_od"))).is_some());

    // A rear-support study: every modeled body, rear axle Ø/length, plate sides and attachments linked by letter.
    let rear = fixture("beam-rear-support-study");
    pick(&mut h, serde_json::to_vec(&rear["study"]).unwrap());
    let a = app(&mut h);
    assert!(a.panel().unwrap().error.is_none(), "{:?}", a.panel().unwrap().error);
    let form = a.form().unwrap().clone();
    assert_eq!(form.diagram, Some("beam-rear"));
    assert_eq!(form.field("beam.head").unwrap().letter, Some('A'));
    assert_eq!(form.field("beam.bb").unwrap().letter, Some('B'));
    assert_eq!(form.field("beam.member.0.od").unwrap().letter, Some('C'));
    assert_eq!(form.field("beam.member.0.wall").unwrap().letter, Some('D'));
    assert_eq!(form.field("beam.seat").unwrap().letter, Some('E'));
    assert_eq!(form.field("beam.axle").unwrap().letter, Some('F'));
    assert_eq!(form.field("beam.plate.left").unwrap().letter, Some('G'));
    assert_eq!(form.field("beam.plate.drive").unwrap().letter, Some('G'));
    assert_eq!(form.field("beam.axle_od").unwrap().letter, Some('H'));
    assert_eq!(form.field("beam.axle_len").unwrap().letter, Some('I'));
    let connections = rear["study"]["rear_support"]["connections"].as_array().unwrap().len();
    for i in 0..connections {
        let side = rear["study"]["rear_support"]["connections"][i]["side"].as_str().unwrap();
        assert_eq!(form.field(&format!("beam.conn.{side}.{i}")).unwrap().letter, Some('J'));
    }
    let save_study = form.field("beam_save_study").expect("save study");
    assert!(!save_study.label.to_lowercase().contains("beam"), "no mixed English in IT save: {}", save_study.label);
    assert!(form.field("beam_save_plan").is_some());

    // Focusing a second member's reused wall row (D) and an attachment row (J) lights their captions.
    h.ctx.memory_mut(|m| m.request_focus(Id::NULL.with(("form-field", "beam.member.1.wall"))));
    settle(&mut h);
    assert!(h.query_by_label(lang.t("diagram.beam.beam_tube_wall")).is_some());
    let side = rear["study"]["rear_support"]["connections"][0]["side"].as_str().unwrap();
    h.ctx.memory_mut(|m| m.request_focus(Id::NULL.with(("form-field", format!("beam.conn.{side}.0")))));
    settle(&mut h);
    assert!(h.query_by_label(lang.t(&format!("diagram.beam-rear.beam_connections_{side}"))).is_some());

    // A broken replacement file is refused in Italian; the held rear-support study stays intact.
    pick(&mut h, b"{not json".to_vec());
    let a = app(&mut h);
    assert_eq!(a.panel().unwrap().error.as_deref(), Some(lang.t("beam.invalid")));
    assert_eq!(a.form().unwrap().diagram, Some("beam-rear"));
    assert!(a.form().unwrap().field(&format!("beam.conn.{side}.0")).is_some());

    // Opening a plain study clears error and all rear-only guides (G–J).
    let plain = fixture("explicit-beam-study");
    pick(&mut h, serde_json::to_vec(&plain["study"]).unwrap());
    let a = app(&mut h);
    assert!(a.panel().unwrap().error.is_none());
    let form = a.form().unwrap().clone();
    assert_eq!(form.diagram, Some("beam"));
    assert!(form.field("beam.plate.left").is_none());
    assert!(form.field("beam.axle_od").is_none());
    assert!(form.field("beam.axle_len").is_none());
    assert!(form.field(&format!("beam.conn.{side}.0")).is_none());
    let member_count = plain["plan"]["beam"]["members"].as_array().unwrap().len();
    for i in 0..member_count {
        assert_eq!(form.field(&format!("beam.member.{i}.od")).unwrap().letter, Some('C'));
        assert_eq!(form.field(&format!("beam.member.{i}.wall")).unwrap().letter, Some('D'));
    }

    assert_eq!(a.doc().document, document, "the project is untouched");
    assert_eq!(a.doc().history.steps().len(), steps, "no undo step");
}

#[test]
fn beam_studies_are_created_from_the_project() {
    let mut h = harness(Vec2::new(1440.0, 900.0));
    let plain = fixture("explicit-beam-study");
    // Compatible assembly with empty normalized collections (`accessories: []`, `component_presets: {}`) still allows Create.
    let mut reference = plain["study"]["reference_assembly"].clone();
    reference["accessories"] = serde_json::json!([]);
    reference["component_presets"] = serde_json::json!({});
    assert!(app(&mut h).load(reference.clone(), None, "opened", true), "the reference assembly opens as a project");
    settle(&mut h);
    let steps = app(&mut h).doc().history.steps().len();
    app(&mut h).open_command("beam");
    settle(&mut h);
    assert!(app(&mut h).form().unwrap().field("beam_create").unwrap().enabled);
    app(&mut h).form_action("beam_create");
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.panel().unwrap().error.is_none(), "{:?}", a.panel().unwrap().error);
    let form = a.form().unwrap().clone();
    assert_eq!(form.diagram, Some("beam"));
    assert!(form.field("beam.status").is_some());
    assert!(form.field("beam.member.0.od").is_some());
    assert_eq!(a.doc().history.steps().len(), steps, "creating a study records no undo step");

    // Keyboard Tab/Shift+Tab and Space/Enter work on lettered rows without losing focus.
    h.ctx.memory_mut(|m| m.request_focus(Id::NULL.with(("form-field", "beam.head"))));
    settle(&mut h);
    h.key_press(egui::Key::Tab);
    settle(&mut h);
    assert!(h.ctx.memory(|m| m.has_focus(Id::NULL.with(("form-field", "beam.bb")))));
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Tab);
    settle(&mut h);
    assert!(h.ctx.memory(|m| m.has_focus(Id::NULL.with(("form-field", "beam.head")))));
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert!(h.ctx.memory(|m| m.has_focus(Id::NULL.with(("form-field", "beam.head")))));

    // A disconnected nominal path (not pre-gated) maps cleanly to localized Italian.
    let mut disconnected = reference.clone();
    disconnected["frame"]["geometry"]["topology"]["extra_tubes"] = serde_json::json!([
        {"id": "bb-rear", "start": {"tube": "bb_shell", "fraction": 0.5}, "end": {"tube": "rear_axle", "fraction": 0.5}, "diameter_mm": 40.0, "wall_mm": 1.2},
        {"id": "head-rear", "start": {"tube": "head_tube", "fraction": 0.5}, "end": {"tube": "rear_axle", "fraction": 0.5}, "diameter_mm": 40.0, "wall_mm": 1.2}
    ]);
    app(&mut h).close_panel();
    assert!(app(&mut h).load(disconnected, None, "opened", true));
    settle(&mut h);
    app(&mut h).open_command("beam");
    settle(&mut h);
    assert!(app(&mut h).form().unwrap().field("beam_create").unwrap().enabled);
    app(&mut h).form_action("beam_create");
    settle(&mut h);
    let path_err = app(&mut h).panel().unwrap().error.clone().expect("path error");
    assert_eq!(path_err, app(&mut h).lang().t("study.beamNeedPath"));

    // Any other core beam error (e.g. unsupported seat_tube host, not pre-gated) falls back to localized Italian, never raw English.
    let mut bad_host = reference.clone();
    bad_host["frame"]["geometry"]["topology"]["extra_tubes"][0]["start"] = serde_json::json!({"tube": "seat_tube", "fraction": 0.5});
    app(&mut h).close_panel();
    assert!(app(&mut h).load(bad_host, None, "opened", true));
    settle(&mut h);
    app(&mut h).open_command("beam");
    settle(&mut h);
    app(&mut h).form_action("beam_create");
    settle(&mut h);
    let fallback_err = app(&mut h).panel().unwrap().error.clone().expect("fallback error");
    assert_eq!(fallback_err, app(&mut h).lang().t("study.beamCreateFailed"));

    // An assembly without an independent saddle reference blocks Create with localized Italian.
    let mut no_saddle = reference;
    no_saddle["seating"]["independent_fit_datum"] = Value::Null;
    app(&mut h).close_panel();
    assert!(app(&mut h).load(no_saddle, None, "opened", true));
    settle(&mut h);
    app(&mut h).open_command("beam");
    settle(&mut h);
    assert!(!app(&mut h).form().unwrap().field("beam_create").unwrap().enabled);
    app(&mut h).form_action("beam_create");
    settle(&mut h);
    let err = app(&mut h).panel().unwrap().error.clone().expect("saddle error");
    assert_eq!(err, app(&mut h).lang().t("study.beamNeedSaddle"));

    // A file picked while no panel is open goes nowhere.
    app(&mut h).close_panel();
    pick(&mut h, serde_json::to_vec(&plain["study"]).unwrap());
    assert!(app(&mut h).panel().is_none());
}

#[test]
fn beam_phone_sheet_shows_reason_before_scroll_and_keeps_chip_selection() {
    let mut h = harness(Vec2::new(390.0, 844.0));
    app(&mut h).open_sample();
    settle(&mut h);
    app(&mut h).open_command("beam");
    settle(&mut h);
    let lang = app(&mut h).lang();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(390.0, 844.0));
    // Folded diagram toggle, Open, Create, reason and Close are all visible without scrolling.
    assert!(h.query_by_role_and_label(egui::Role::Button, lang.t("diagram.show")).is_some());
    let create = h.get_by_role_and_label(egui::Role::Button, lang.t("study.beamCreate"));
    assert!(screen.contains_rect(create.rect()));
    assert!(h.query_by_label(lang.t("study.beamNeedAssembly")).is_some());
    let close = h
        .query_all_by_label(lang.t("close"))
        .find(|n| n.accesskit_node().role() == egui::Role::Button && screen.contains_rect(n.rect()))
        .expect("Close reachable on phone");
    assert!(close.rect().height() >= 24.0);

    // Tapping chip C opens the diagram and retains C's selection and caption.
    let chip_c_label = format!("C — {}", lang.t("study.beamOd"));
    let chip_c = h.get_by_role_and_label(egui::Role::Button, &chip_c_label);
    assert!(chip_c.rect().width() >= 24.0 && chip_c.rect().height() >= 24.0);
    chip_c.click();
    settle(&mut h);
    assert!(app(&mut h).settings.flags.get("diagram_open_beam").copied().unwrap_or(false));
    assert!(h.query_by_label(&format!("{} · {}", lang.t("study.beamExampleTag"), lang.t("diagram.beam.beam_tube_od"))).is_some());
    // Every shipped language renders cleanly at phone width with Open, Create, reason and Close on screen.
    for lang in bikecraft_egui::i18n::Lang::ALL {
        let mut hl = Harness::builder().with_size(Vec2::new(390.0, 844.0)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
            move |ui, app: &mut State| {
                let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang, ..Settings::default() }, false));
                app.ui(ui);
            },
            None,
        );
        hl.step();
        app(&mut hl).open_sample();
        settle(&mut hl);
        app(&mut hl).open_command("beam");
        settle(&mut hl);
        assert!(hl.query_by_label(lang.t("study.beamNeedAssembly")).is_some(), "{} reason visible", lang.code());
        let open = hl.get_by_role_and_label(egui::Role::Button, lang.t("beam.open"));
        let create = hl.get_by_role_and_label(egui::Role::Button, lang.t("study.beamCreate"));
        assert!(screen.contains_rect(open.rect()) && screen.contains_rect(create.rect()), "{} actions fit", lang.code());
    }
}
