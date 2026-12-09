//! The Beam study window on the Rust core (`beam.document.*`), and the panel file
//! hook it opens documents with: a picked file comes back to the panel's action;
//! nothing here edits the project or its history.

use std::path::PathBuf;

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::forms::Kind;
use bikecraft_egui::io::{Msg, Purpose};
use bikecraft_egui::settings::Settings;
use egui::Vec2;
use egui_kittest::Harness;
use serde_json::Value;

type State = Option<BikeCraftApp>;

fn harness() -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(Vec2::new(1440.0, 900.0)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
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
    let msg = Msg::Opened { purpose: Purpose::Panel("beam_open"), label: "study.json".into(), path: None, bytes };
    app(h).tx.send(msg).unwrap();
    settle(h);
}

fn rows(a: &BikeCraftApp, key: &str) -> Vec<Vec<String>> {
    let form = a.form().expect("beam form");
    match &form.field(key).unwrap_or_else(|| panic!("no {key}")).kind {
        Kind::Table { rows, .. } => rows.clone(),
        _ => panic!("{key} is not a table"),
    }
}

#[test]
fn beam_window_opens_documents_without_touching_the_project() {
    let mut h = harness();
    app(&mut h).open_sample();
    settle(&mut h);
    app(&mut h).open_command("beam");
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.form().unwrap().window, "Beam opens as a window");
    assert!(a.form().unwrap().field("beam_open").is_some());
    assert!(a.form().unwrap().field("beam.bodies").is_none(), "no study before opening one");
    let (document, steps) = (a.doc().document.clone(), a.doc().history.steps().len());

    // A rear-support study: every modeled body, the axle and the plate connections.
    let rear = fixture("beam-rear-support-study");
    pick(&mut h, serde_json::to_vec(&rear["study"]).unwrap());
    let a = app(&mut h);
    assert!(a.panel().unwrap().error.is_none(), "{:?}", a.panel().unwrap().error);
    let bodies = rear["plan"]["beam"]["modeled_bodies"].as_array().unwrap().len();
    assert_eq!(rows(a, "beam.bodies").len(), bodies);
    let lang = a.lang();
    assert!(rows(a, "beam.bodies").iter().any(|r| r[0] == lang.t("beam.head")));
    let connections = rear["study"]["rear_support"]["connections"].as_array().unwrap().len();
    assert_eq!(rows(a, "beam.connections").len(), connections);
    assert!(a.form().unwrap().field("beam_save_plan").is_some());

    // A broken file is refused with Studio's message; the held study stays.
    pick(&mut h, b"{not json".to_vec());
    let a = app(&mut h);
    assert_eq!(a.panel().unwrap().error.as_deref(), Some(lang.t("beam.invalid")));
    assert_eq!(rows(a, "beam.bodies").len(), bodies);

    // A study without rear support has no connections table.
    let plain = fixture("explicit-beam-study");
    pick(&mut h, serde_json::to_vec(&plain["study"]).unwrap());
    let a = app(&mut h);
    assert!(a.panel().unwrap().error.is_none());
    assert_eq!(rows(a, "beam.bodies").len(), plain["plan"]["beam"]["modeled_bodies"].as_array().unwrap().len());
    assert!(a.form().unwrap().field("beam.connections").is_none());

    assert_eq!(a.doc().document, document, "the project is untouched");
    assert_eq!(a.doc().history.steps().len(), steps, "no undo step");
}

#[test]
fn beam_studies_are_created_from_the_project() {
    let mut h = harness();
    let plain = fixture("explicit-beam-study");
    let reference = plain["study"]["reference_assembly"].clone();
    assert!(app(&mut h).load(reference, None, "opened", true), "the reference assembly opens as a project");
    settle(&mut h);
    app(&mut h).open_command("beam");
    settle(&mut h);
    app(&mut h).form_action("beam_create");
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.panel().unwrap().error.is_none(), "{:?}", a.panel().unwrap().error);
    assert_eq!(rows(a, "beam.bodies").len(), plain["plan"]["beam"]["modeled_bodies"].as_array().unwrap().len());

    // A file picked while no panel is open goes nowhere.
    app(&mut h).close_panel();
    pick(&mut h, serde_json::to_vec(&plain["study"]).unwrap());
    assert!(app(&mut h).panel().is_none());
}
