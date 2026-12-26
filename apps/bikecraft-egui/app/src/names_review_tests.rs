//! Names must come from what a thing is, never from the look of its id: the
//! cases where an id could be taken for something else.
use serde_json::{json, Value};

use crate::app::BikeCraftApp;
use crate::commands::COMMANDS;
use crate::forms::Kind;
use crate::i18n::Lang;
use crate::settings::Settings;

fn app(lang: Lang) -> BikeCraftApp {
    BikeCraftApp::new(&egui::Context::default(), Settings { lang, ..Settings::default() }, false)
}

fn open(app: &mut BikeCraftApp, document: Value) {
    let opened = app.load(document.clone(), None, "opened", true);
    let request = json!({"contract_version":1,"operation":"assembly.accessories","payload":{"document":document,"mounts":document["accessories"]}});
    assert!(opened, "the fixture opens: {:?}", bikecraft_core::execute_typed(&request, app.engine.resources()).map(|r| r["errors"].clone()));
}

fn road(app: &BikeCraftApp) -> Value {
    app.engine.new_project("road", "it").unwrap()
}

/// Every text of the trees and of one command's panel.
fn texts(app: &mut BikeCraftApp, command: &'static str, pick: Option<(&str, &str)>) -> Vec<String> {
    app.open_command(command);
    if let Some((key, value)) = pick {
        app.form_select(key, value.into());
    }
    let form = app.form().unwrap_or_else(|| panic!("{command} has a panel"));
    let mut out = Vec::new();
    for field in &form.fields {
        if matches!(field.kind, Kind::Hidden) {
            continue;
        }
        out.push(field.label.clone());
        match &field.kind {
            Kind::Choice(options) | Kind::Chips(options) => out.extend(options.iter().map(|(_, label)| label.clone())),
            Kind::Table { rows, .. } => out.extend(rows.iter().flatten().cloned()),
            Kind::Info => out.push(field.value.clone()),
            _ => {}
        }
    }
    out.extend(form.notes.clone());
    app.close_panel();
    out
}

fn tree(app: &BikeCraftApp) -> Vec<String> {
    crate::forms::features::tree(app).into_iter().flat_map(|g| g.rows).map(|r| r.label).collect()
}

fn everything(app: &mut BikeCraftApp) -> Vec<String> {
    let mut out = tree(app);
    out.extend(crate::forms::officina::tree(app).into_iter().flat_map(|g| g.rows).map(|r| r.label));
    for command in COMMANDS {
        app.open_command(command.id);
        if app.form().is_some() {
            out.extend(texts(app, command.id, None));
        }
    }
    out
}

fn gusset(id: &str, joint: &str) -> Value {
    json!({"id":id,"joint":joint,"form":"plate","length_mm":60,"height_mm":40,"thickness_mm":1.2})
}

#[test]
fn a_gusset_is_named_by_its_joint_and_tubes_not_by_its_id() {
    let mut app = app(Lang::De);
    let mut document = road(&app);
    document["geometry"]["gussets"] = json!([gusset("top_head", "down_head"), gusset("down_bb", "down_bb")]);
    open(&mut app, document);
    let picks = texts(&mut app, "miter_templates", None);
    let of = |id: &str| picks.iter().find(|t| t.starts_with("Knotenblech") && t.contains(id)).cloned().unwrap_or_default();
    assert!(of("top_head").contains("Unterrohr–Steuerrohr"), "{picks:?}");
    assert!(of("Sitzrohr").contains("Unterrohr–Sitzrohr"), "{picks:?}");
    for (id, tubes) in [("top_head", "Unterrohr–Steuerrohr"), ("down_bb", "Unterrohr–Sitzrohr")] {
        let request = json!({"contract_version":1,"operation":"frame.miter",
            "payload":{"document":app.doc().document,"joint":format!("gusset:{id}"),"template_language":"de"}});
        let report = bikecraft_core::execute_typed(&request, app.engine.resources()).unwrap();
        let svg = report["result"]["template_svg"].as_str().or(report["template_svg"].as_str()).unwrap_or_else(|| panic!("{report}"));
        assert!(svg.contains(tubes), "{id}: {tubes}");
    }
}

#[test]
fn an_added_tube_keeps_its_own_id_whatever_it_looks_like() {
    let mut app = app(Lang::De);
    let mut document = road(&app);
    let tube = |id: &str, a: f64, b: f64| {
        json!({"id":id,"start":{"tube":"seat_tube","fraction":a},"end":{"tube":"down_tube","fraction":b},
            "diameter_mm":25.0,"wall_mm":1.0})
    };
    document["geometry"]["topology"] = json!({"extra_tubes":[tube("stoker-seat", 0.4, 0.7), tube("column-top", 0.6, 0.5)]});
    open(&mut app, document);
    let picks = texts(&mut app, "miter_templates", None);
    for id in ["stoker-seat", "column-top"] {
        assert!(picks.iter().any(|t| t.starts_with(&format!("{id} ·"))), "{id}: {picks:?}");
    }
    let tubes = bikecraft_core::FamilyTubes::of(
        &json!({"cargo_variant":"long_john","topology":{"extra_tubes":[{"id":"column-top"}]}}),
        &json!({"type":"cargo"}),
    );
    assert_eq!(crate::forms::telaio::extra_tube_label(Lang::De, &tubes, "column-top"), "column-top");
}

#[test]
fn linked_stops_and_the_seat_slot_are_in_words() {
    let mut app = app(Lang::De);
    let mut document = road(&app);
    document["geometry"]["seat_slot"] = json!({"length_mm":30,"width_mm":2,"relief_diameter_mm":5,"clamp":"binder_bosses"});
    document["geometry"]["joining"] = json!({"default":{"method":"tig","filler_alloy":"er4043"}});
    let pair = json!({"id":"shift","equipment":"bosses","thread":"M5","trunnions":{"routing":"stops","flat_deg":15,"hardware":"A"},
        "placement":{"reference":"joint","joint":"down_head_joint","offset_mm":-120,"angle_deg":90}});
    let request = json!({"contract_version":1,"operation":"assembly.accessories","payload":{"document":document,"mounts":[pair]}});
    let response = bikecraft_core::execute(&request, app.engine.resources());
    let document = response["result"]["document"].clone();
    assert!(document.is_object(), "{response}");
    open(&mut app, document);
    let mut seen = everything(&mut app);
    let model: Vec<String> = crate::forms::modello::tree(&app).into_iter().flat_map(|g| g.rows).map(|r| r.label).collect();
    seen.extend(model);
    for bad in ["_linked", "seat_collar", "seat_binder", "seat_slot"] {
        let found: Vec<_> = seen.iter().filter(|t| t.contains(bad)).collect();
        assert!(found.is_empty(), "{bad}: {found:?}");
    }
}

#[test]
fn typed_ids_that_look_generated_stay_as_typed_and_apart() {
    let mut app = app(Lang::De);
    let mut document = road(&app);
    open(&mut app, document.clone());
    for preset in ["bottle-bosses-m5-64", "port-entry-down-tube", "port-entry-down-tube"] {
        app.open_command("features");
        app.form_select("preset", preset.into());
        app.form_action("add");
        app.apply_panel();
        app.close_panel();
    }
    document = app.doc().document.clone();
    document["cables"]["guides"][0]["id"] = json!("attacco-1");
    document["cables"]["guides"][1]["id"] = json!("vent-top-tube-2");
    document["cables"]["guides"][1]["tube"] = json!("top_tube");
    for route in document["cables"]["routes"].as_array_mut().into_iter().flatten() {
        route["waypoints"] = json!([]);
    }
    open(&mut app, document);
    let rows = tree(&app);
    let read = |end: &str| rows.iter().filter(|r| r.ends_with(end)).count();
    assert_eq!((read("· attacco-1"), read("· Halterung 1")), (1, 1), "{rows:?}");
    assert_eq!(read("· vent-top-tube-2"), 1, "{rows:?}");
}

#[test]
fn a_cage_notice_names_the_mount_once() {
    let finding = json!({"kind":"cage_boss_count","subject":"attacco-1"});
    let text = crate::bottom::finding_text(Lang::De, Default::default(), &finding);
    assert_eq!(text, "Halterung 1 benötigt mindestens zwei Gewindebuchsen");
}

/// The German material warnings of a road frame with these joining settings.
fn warnings(edit: impl FnOnce(&mut BikeCraftApp, &mut Value)) -> Vec<String> {
    let mut app = app(Lang::De);
    let mut document = road(&app);
    edit(&mut app, &mut document);
    open(&mut app, document);
    crate::forms::officina::joint_checks(&app).into_iter().filter(|(warn, _)| *warn).map(|(_, text)| text).collect()
}

fn says(found: &[String], sentence: &str) {
    assert!(found.iter().any(|t| t == sentence), "{sentence}: {found:#?}");
}

#[test]
fn the_unknown_material_warning_is_in_words() {
    let found = warnings(|app, document| {
        let mut part: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/parts/v1/tube-datasheet.bcpart.json")).unwrap();
        part["record"]["material"] = json!("Mystery alloy");
        let request = json!({"contract_version":1,"operation":"part.apply","payload":{"document":document,"slot":"top_tube","part":part}});
        let response = bikecraft_core::execute(&request, app.engine.resources());
        assert!(response["result"]["document"].is_object(), "{response}");
        *document = response["result"]["document"].clone();
        document["geometry"]["joining"] = json!({"default":{"method":"fillet_brazed"}});
    });
    says(&found, "Oberrohr → Steuerrohr: Oberrohr hat keinen bekannten Werkstoff, daher wird die Verträglichkeit nicht geprüft");
}

#[test]
fn the_incompatible_material_warning_is_in_words() {
    let found = warnings(|_, document| {
        document["geometry"]["top_tube"]["code"] = json!("MTO317T101");
        document["geometry"]["joining"] = json!({"default":{"method":"lugged_brazed"}});
    });
    let method = Lang::De.t("joints.method.lugged_brazed");
    says(&found, &format!("Oberrohr → Steuerrohr: {method} kann Rohre aus Titan nicht verbinden"));
}

#[test]
fn the_dissimilar_metals_warning_is_in_words() {
    let found = warnings(|_, document| {
        // A titanium top tube on an aluminium seat tube.
        let station = |s: f64| json!({"s_mm":s,"kind":"round","width_mm":31.8,"height_mm":31.8,"wall_mm":0.9});
        document["geometry"]["tube_overrides"] = json!({"seat_tube":{"source":"Drawn by hand","stock_length_mm":1000,
            "stations":[station(0.), station(1000.)],"material":"aluminium"}});
        document["geometry"]["top_tube"]["code"] = json!("MTO317T101");
        document["geometry"]["joining"] = json!({"default":{"method":"tig"}});
    });
    says(&found, "Oberrohr → Sitzrohr: WIG kann Aluminium + Titan nicht miteinander verschmelzen");
}

#[test]
fn the_filler_warning_is_in_words_and_names_the_alloy() {
    let found = warnings(|_, document| {
        document["geometry"]["joining"] = json!({"default":{"method":"tig","filler_alloy":"er4043"}});
    });
    says(&found, "Unterrohr → Steuerrohr: Zusatzwerkstoff AWS A5.10 ER4043 passt nicht zu Rohren aus Stahl");
}
