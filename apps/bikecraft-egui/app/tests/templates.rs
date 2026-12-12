//! #201: reusable project templates in the new interface, headless on the real app
//! frame. A template saved from a project starts a new project in another session,
//! a template applied to the open project is one undo step, and files in Studio's
//! format (`template_version: 1`, `kind`, `data`) are read with Studio's checks.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::archive;
use bikecraft_egui::commands::{self, Hit};
use bikecraft_egui::forms::quote;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::io::{Action, Msg, Purpose};
use bikecraft_egui::settings::Settings;
use bikecraft_egui::sheet;
use bikecraft_egui::store::Memory;
use egui::Vec2;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use serde_json::{json, Value};

type State = Option<BikeCraftApp>;

fn session() -> Harness<'static, State> {
    let settings = Settings { lang: Lang::En, ..Default::default() };
    let mut h = Harness::builder().with_size(Vec2::new(1650.0, 962.0)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| {
                let mut app = BikeCraftApp::new(ui.ctx(), settings.clone(), false);
                app.store = Box::new(Memory::default());
                app
            });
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

fn reach(a: &BikeCraftApp) -> f64 {
    a.doc().history.document()["geometry"]["reach"].as_f64().unwrap()
}

#[test]
fn a_saved_project_template_starts_a_new_project_in_another_session() {
    let mut h = session();
    app(&mut h).open_sample();
    settle(&mut h);
    let edited = {
        let a = app(&mut h);
        let doc = a.engine.set_geometry(a.doc().history.document(), &[("reach", reach(a) + 11.0)]).unwrap();
        a.commit(doc, "params", "");
        reach(a)
    };
    let ctx = h.ctx.clone();
    app(&mut h).run_command("templates", &ctx);
    settle(&mut h);
    assert_eq!(app(&mut h).templates.as_ref().expect("the templates command opens its window").kind, "project");
    let bytes = app(&mut h).save_template().expect("template file").expect("saved");
    let template: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(template["template_version"], 1);
    assert_eq!(template["kind"], "project");
    assert!(template["data"]["schema_version"].is_number());
    assert!(bytes.ends_with(b"}\n") && bytes.starts_with(b"{\n  \""), "Studio's pretty JSON with a final newline");

    // Another session (a reload): Start → templates → choose the file.
    let mut fresh = session();
    app(&mut fresh).send(Action::Templates);
    settle(&mut fresh);
    app(&mut fresh)
        .tx
        .send(Msg::Opened { purpose: Purpose::TemplateStart, label: "bikecraft-project.template.json".into(), path: None, bytes })
        .unwrap();
    settle(&mut fresh);
    let a = app(&mut fresh);
    assert!(a.has_doc(), "the template started a project");
    assert!(a.templates.is_none());
    assert_eq!(reach(a), edited);
    assert_eq!(a.doc_name(), "Albarda 3 M - reference");
    assert_eq!(a.doc().history.steps()[0].kind, "template_new");
}

#[test]
fn an_archived_template_starts_an_independent_project_after_reload() {
    let mut h = session();
    app(&mut h).open_sample();
    settle(&mut h);
    {
        let a = app(&mut h);
        let edited = a.engine.set_geometry(a.doc().history.document(), &[("reach", reach(a) + 11.0)]).unwrap();
        a.commit(edited, "params", "");
        a.open_templates();
    }
    settle(&mut h);
    h.get_by_label("Save as template in archive").click();
    settle(&mut h);
    let a = app(&mut h);
    let saved_reach = reach(a);
    assert!(a.doc().dirty(), "snapshotting does not mark the working project saved");
    let record = a.store.get(archive::KEY).unwrap().unwrap();

    let mut fresh = session();
    app(&mut fresh).store.set(archive::KEY, &record).unwrap();
    fresh.get_by_label("Reusable templates").click();
    settle(&mut fresh);
    fresh.get_by_label("Browse archive").click();
    settle(&mut fresh);
    fresh.get_by_label("Start from template").click();
    settle(&mut fresh);
    let a = app(&mut fresh);
    assert_eq!(reach(a), saved_reach);
    assert!(a.doc().dirty(), "the new copy has no save destination");
    assert_eq!(a.doc().history.steps()[0].kind, "template_new");
    let changed = a.engine.set_geometry(a.doc().history.document(), &[("reach", saved_reach + 5.0)]).unwrap();
    a.commit(changed, "params", "");
    assert_eq!(a.store.get(archive::KEY).unwrap().unwrap(), record, "the archived template can be reused again");
}

#[test]
fn a_geometry_template_applies_as_one_undo_step() {
    let mut h = session();
    app(&mut h).open_sample();
    settle(&mut h);
    let ctx = h.ctx.clone();
    let before = reach(app(&mut h));
    // A geometry template from a longer frame.
    let source = {
        let a = app(&mut h);
        a.engine.set_geometry(a.doc().history.document(), &[("reach", before + 25.0)]).unwrap()
    };
    let template = bikecraft_egui::templates::extract(&app(&mut h).engine, &source, "geometry").unwrap();
    assert_eq!(template["kind"], "geometry");
    app(&mut h).run_command("templates", &ctx);
    settle(&mut h);
    let file = bikecraft_egui::templates::file_bytes(&template);
    app(&mut h).tx.send(Msg::Opened { purpose: Purpose::Template, label: "geometry.json".into(), path: None, bytes: file }).unwrap();
    settle(&mut h);
    let status = app(&mut h).templates.as_ref().unwrap().status.clone();
    assert!(status.starts_with("Frame geometry. Replaces the frame shape"), "{status}");
    let steps = app(&mut h).doc().history.steps().len();
    assert!(app(&mut h).apply_template());
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(reach(a), before + 25.0);
    assert_eq!(a.doc().history.steps().len(), steps + 1);
    assert_eq!(a.doc().history.steps().last().unwrap().kind, "template");
    assert_eq!(a.doc_name(), "Albarda 3 M - reference", "a geometry template keeps the project's name");
    a.go_to(steps - 1);
    assert_eq!(reach(a), before, "one undo restores the project");
}

#[test]
fn template_files_are_checked_as_studio_did() {
    let mut h = session();
    app(&mut h).open_sample();
    settle(&mut h);
    app(&mut h).send(Action::Templates);
    settle(&mut h);
    for (bytes, message) in [
        (b"{".to_vec(), "The file is not valid JSON."),
        (br#"{"template_version":1,"kind":"wheels","data":{}}"#.to_vec(), "Invalid BikeCraft template file."),
    ] {
        app(&mut h).template_file("t.json".into(), bytes);
        let w = app(&mut h).templates.as_ref().unwrap();
        assert!(w.candidate.is_none());
        assert!(w.error.as_deref().unwrap().contains(message), "{:?}", w.error);
    }
    // A project template without a versioned project: the core refuses it and
    // nothing starts.
    let docs = app(&mut h).docs.len();
    let bad = serde_json::to_vec(&json!({"template_version": 1, "kind": "project", "data": {"name": "x"}})).unwrap();
    assert!(!app(&mut h).start_from_template("bad.json", &bad));
    assert_eq!(app(&mut h).docs.len(), docs);
}

#[test]
fn studio_drawing_templates_round_trip_without_editing_the_document() {
    let mut h = session();
    let a = app(&mut h);
    a.open_sample();
    let project = a.doc().history.document().clone();
    let visibility = json!({
        "template_version": 1, "kind": "visibility", "data": {
            "shared": {"hidden": ["front-wheel"], "wheels": {"rear": "rim"}},
            "top": {"enabled": false, "hidden": ["rear-wheel"], "wheels": {"front": "tire"}}
        }
    });
    let sheet = json!({
        "template_version": 1, "kind": "sheet", "data": {
            "paper": "a3", "orientation": "portrait", "scale": null, "units": "mm",
            "grid": true, "language": "en", "font": "mono", "title": "Workshop", "subtitle": "Prototype"
        }
    });
    for template in [visibility, sheet] {
        let bytes = serde_json::to_vec(&template).unwrap();
        assert!(!a.start_from_template("drawing.json", &bytes));
        assert_eq!(a.docs.len(), 1);
        a.template_file("drawing.json".into(), bytes);
        assert!(a.apply_template());
        assert_eq!(a.doc().history.document(), &project);
        assert_eq!(a.doc().history.steps().len(), 1);
        let kind = if template["kind"] == "visibility" { "visibility" } else { "sheet" };
        a.open_templates();
        a.templates.as_mut().unwrap().kind = kind;
        let exported = a.save_template().unwrap().unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&exported).unwrap(), template);

        let mut invalid = template.clone();
        if kind == "visibility" {
            invalid["data"]["top"]["wheels"]["front"] = json!("invalid");
        } else {
            invalid["data"]["scale"] = json!(0);
        }
        a.template_file("invalid.json".into(), serde_json::to_vec(&invalid).unwrap());
        assert!(!a.apply_template());
    }
    assert_eq!(quote::visibility_template(a)["data"]["top"]["wheels"]["front"], "tire");
    assert_eq!(sheet::Options::for_app(a).title, "Workshop");
}

#[test]
fn search_and_the_start_rail_reach_the_templates() {
    let found: Vec<&str> = commands::search("template", Lang::En, 20)
        .into_iter()
        .filter_map(|h| match h {
            Hit::Command(c) => Some(c.id),
            _ => None,
        })
        .collect();
    assert!(found.contains(&"templates"), "{found:?}");
    let mut h = session();
    h.get_by_label("Reusable templates").click();
    settle(&mut h);
    assert!(app(&mut h).templates.is_some());
}
