//! #201: reusable project templates in the new interface, headless on the real app
//! frame. A template saved from a project starts a new project in another session,
//! a template applied to the open project is one undo step, and files in Studio's
//! format (`template_version: 1`, `kind`, `data`) are read with Studio's checks.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::archive;
use bikecraft_egui::commands::{self, Hit};
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::io::{Action, Msg, Purpose};
use bikecraft_egui::settings::Settings;
use bikecraft_egui::store::Memory;
use egui::Vec2;
use egui_kittest::kittest::{NodeT, Queryable};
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
    let document = a.doc().history.document();
    document.get("frame").unwrap_or(document)["geometry"]["reach"].as_f64().unwrap()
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
    let assembly: Value = serde_json::from_str(include_str!("../../../../examples/albarda-custom-assembly.json")).unwrap();
    assert!(app(&mut h).load(assembly, None, "opened", true));
    settle(&mut h);
    let ctx = h.ctx.clone();
    let before = app(&mut h).doc().history.document().clone();
    // A geometry template from a longer frame.
    let source = {
        let a = app(&mut h);
        a.engine.set_geometry(&before, &[("reach", reach(a) + 10.0)]).unwrap()
    };
    let template = bikecraft_egui::templates::extract(&app(&mut h).engine, &source, "geometry").unwrap();
    assert_eq!(template["kind"], "geometry");
    app(&mut h).run_command("templates", &ctx);
    settle(&mut h);
    let file = bikecraft_egui::templates::file_bytes(&template);
    app(&mut h).tx.send(Msg::Opened { purpose: Purpose::Template, label: "geometry.json".into(), path: None, bytes: file }).unwrap();
    settle(&mut h);
    let summary = h.get_by_label("Frame geometry. Replaces the frame shape and dimensions. Keeps the name, locks and components.");
    assert!(summary.rect().bottom() <= h.get_by_label("Apply template").rect().top());
    assert!(app(&mut h).templates.as_ref().unwrap().status.is_empty());
    let steps = app(&mut h).doc().history.steps().len();
    assert!(app(&mut h).apply_template());
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(reach(a), source["frame"]["geometry"]["reach"].as_f64().unwrap());
    assert_eq!(a.doc().history.steps().len(), steps + 1);
    assert_eq!(a.doc().history.steps().last().unwrap().kind, "template");
    let after = a.doc().history.document();
    assert_eq!(after["frame"]["geometry"]["name"], before["frame"]["geometry"]["name"]);
    assert_eq!(after["wheels"], before["wheels"], "a geometry template keeps the mounted wheels");
    h.get_by_label("Undo").focus();
    settle(&mut h);
    assert!(h.get_by_label("Undo").is_focused());
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(app(&mut h).doc().history.document(), &before, "Undo in the toast restores the project");

    let a = app(&mut h);
    a.open_templates();
    a.template_file("geometry.json".into(), serde_json::to_vec(&template).unwrap());
    assert!(a.apply_template());
    assert!(a.toasts.iter().any(|toast| toast.undo == Some(a.doc().id)));
    let next = a.engine.set_geometry(a.doc().history.document(), &[("reach", reach(a) + 1.0)]).unwrap();
    a.commit(next, "params", "");
    assert!(a.toasts.iter().all(|toast| toast.undo.is_none()), "a later edit clears the template's Undo");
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
fn the_save_menu_selects_the_entire_project_and_offers_only_project_kinds() {
    let mut h = session();
    app(&mut h).open_sample();
    settle(&mut h);
    h.get_by_label("Project menu").click();
    settle(&mut h);
    h.get_by_label("Save as template…").click();
    settle(&mut h);
    assert_eq!(app(&mut h).templates.as_ref().unwrap().kind, "project");
    let bytes = app(&mut h).save_template().unwrap().unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap()["kind"], "project");
    assert!(!bikecraft_egui::templates::KINDS.iter().any(|kind| matches!(*kind, "sheet" | "visibility")));
}

#[test]
fn applying_an_entire_project_keeps_the_original_tab_and_recent_entry() {
    let mut h = session();
    let source = bikecraft_egui::engine::Engine::sample_document();
    let bytes = serde_json::to_vec(&source).unwrap();
    app(&mut h)
        .tx
        .send(Msg::Opened { purpose: Purpose::Project, label: "original.json".into(), path: Some("original.json".into()), bytes })
        .unwrap();
    settle(&mut h);
    let a = app(&mut h);
    let before = a.doc().history.document().clone();
    let prior = reach(a);
    let edited = a.engine.set_geometry(&before, &[("reach", prior + 15.0)]).unwrap();
    let template = bikecraft_egui::templates::extract(&a.engine, &edited, "project").unwrap();
    a.open_templates();
    a.template_file("entire.json".into(), serde_json::to_vec(&template).unwrap());
    assert!(a.apply_template());
    assert_eq!(a.docs.len(), 2);
    assert!(a.doc().dirty());
    assert_eq!(reach(a), prior + 15.0);
    assert_eq!(a.docs[0].history.document(), &before);
    assert_eq!(a.docs[0].history.steps().len(), 1);
    assert_eq!(a.recent_projects().next().unwrap().path, "original.json");
}

#[test]
fn drawing_template_files_explain_the_refusal_and_keep_the_project() {
    let mut h = session();
    let a = app(&mut h);
    a.open_sample();
    let project = a.doc().history.document().clone();
    a.open_templates();
    for kind in ["visibility", "sheet"] {
        let template = json!({"template_version": 1, "kind": kind, "data": {}});
        a.template_file("old.json".into(), serde_json::to_vec(&template).unwrap());
        let w = a.templates.as_ref().unwrap();
        assert!(w.candidate.is_none());
        assert!(w.error.as_deref().unwrap().contains("drawing settings"));
        assert!(!a.apply_template());
        assert_eq!(a.doc().history.document(), &project);
        assert_eq!(a.doc().history.steps().len(), 1);
    }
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

#[test]
fn keyboard_focus_cycles_in_the_dialog_and_returns_to_search() {
    let mut h = session();
    app(&mut h).open_sample();
    settle(&mut h);
    let search = egui::Id::NULL.with("command-search");
    h.ctx.memory_mut(|m| m.request_focus(search));
    settle(&mut h);
    let ctx = h.ctx.clone();
    app(&mut h).run_command("templates", &ctx);
    settle(&mut h);
    let layer = h.ctx.memory(|m| m.top_modal_layer()).unwrap();
    for _ in 0..18 {
        h.key_press(egui::Key::Tab);
        settle(&mut h);
        let id = h.ctx.memory(|m| m.focused()).expect("focus stays in the dialog");
        assert_eq!(h.ctx.read_response(id).unwrap().layer_id, layer);
    }
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.ctx.memory(|m| m.has_focus(search)));
}

#[test]
fn missing_geometry_field_is_localized_and_clears_on_import() {
    let mut h = session();
    let a = app(&mut h);
    a.open_sample();
    a.open_templates();
    a.template_file("broken.json".into(), br#"{"template_version":1,"kind":"geometry","data":{"geometry":{}}}"#.to_vec());
    assert!(!a.apply_template());
    assert_eq!(a.templates.as_ref().unwrap().error.as_deref(), Some("The geometry template is missing the evidence field."));
    a.template_file("next.json".into(), br#"{"template_version":1,"kind":"notes","data":{}}"#.to_vec());
    assert!(a.templates.as_ref().unwrap().error.is_none());
}

#[test]
fn project_import_choices_close_before_the_parent_menu() {
    let mut h = session();
    app(&mut h).open_sample();
    settle(&mut h);
    h.get_by_label("Project menu").click();
    settle(&mut h);
    for label in ["Save as…", "Import…", "Save as template…", "Revisions", "Encrypted sharing", "Close project"] {
        assert!(h.get_by_label(label).rect().height() >= 24.0);
    }
    h.get_by_label("Import…").click();
    settle(&mut h);
    for label in ["Import geometry: exported file…", "Import geometry: share link…", ".bcad file…", "CSV table…"] {
        assert!(h.get_by_label(label).rect().height() >= 24.0);
    }
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.query_by_label("CSV table…").is_none());
    assert!(h.get_by_label("Import…").is_focused());
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.get_by_label("Project menu").is_focused());
}

#[test]
fn closing_an_edited_project_from_the_menu_can_be_cancelled() {
    let mut h = session();
    let a = app(&mut h);
    a.open_sample();
    a.open_command("primary");
    a.panel_mut().unwrap().draft[0] = "390".into();
    assert!(a.apply_panel());
    a.close_panel();
    settle(&mut h);
    h.get_by_label("Project menu").click();
    settle(&mut h);
    h.get_by_label("Close project").click();
    settle(&mut h);
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert!(app(&mut h).doc().dirty());
    assert!(h.get_by_label("Project menu").is_focused());
}

#[test]
fn unavailable_search_does_not_dismiss_on_enter() {
    let mut h = session();
    h.key_press(egui::Key::S);
    settle(&mut h);
    app(&mut h).search = "Save as".into();
    settle(&mut h);
    assert!(h.get_by_label("Save as…").accesskit_node().is_disabled());
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(app(&mut h).search, "Save as");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(app(&mut h).search.is_empty());
}
