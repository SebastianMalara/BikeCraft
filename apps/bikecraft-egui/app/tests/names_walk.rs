//! Walks every preset and every family variant and requires that no tube or
//! joint of the frame is shown by its internal id: tree, drawing handles, 3D
//! list and every panel any command opens. A new family with an unnamed id
//! fails here.
use std::collections::BTreeSet;

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::commands::COMMANDS;
use bikecraft_egui::engine::Engine;
use bikecraft_egui::forms::Kind;
use bikecraft_egui::forms::modello::body_label;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::Settings;
use bikecraft_egui::workspace::{extra_tube_name, node_name, part_label};
use serde_json::{json, Value};

/// Families the catalogue describes and cannot build.
const NOT_APPLIED: [&str; 4] = ["beam", "power_unit", "seatless", "free_graph"];

/// Every preset, and every variant of every family that can be applied.
fn documents(engine: &Engine) -> Vec<(String, Value)> {
    let resources = engine.resources();
    let presets = bikecraft_core::projects::presets(resources).unwrap();
    let mut out: Vec<(String, Value)> = presets
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["size"].is_null() || p["size"] == "M")
        .map(|p| {
            let id = p["id"].as_str().unwrap();
            (id.to_owned(), engine.new_project(id, "it").unwrap())
        })
        .collect();
    let base = out.iter().find(|(id, _)| id.starts_with("road")).unwrap_or(&out[0]).1.clone();
    for family in bikecraft_core::special_frames::catalog()["families"].as_array().unwrap() {
        let id = family["id"].as_str().unwrap();
        // Nothing to build: listed by name, so a new one is seen.
        if family["apply"] != true {
            assert!(NOT_APPLIED.contains(&id), "{id} cannot be applied and is not listed");
            continue;
        }
        for variant in family["variants"].as_array().unwrap() {
            let name = format!("{} {}", family["id"].as_str().unwrap(), variant.as_str().unwrap());
            let payload = json!({"document": base, "family": family["id"], "variant": variant, "change_type": true});
            let result = bikecraft_core::special_frames::apply(&payload, resources).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            out.push((name, result["document"].clone()));
        }
    }
    out
}

/// The ids of the added tubes and joints anywhere in `value`.
fn ids(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, v) in map {
                if matches!(key.as_str(), "extra_tubes" | "joints" | "generated_tubes") {
                    out.extend(v.as_array().into_iter().flatten().filter_map(|row| row["id"].as_str()).map(str::to_owned));
                }
                ids(v, out);
            }
        }
        Value::Array(rows) => rows.iter().for_each(|v| ids(v, out)),
        _ => {}
    }
}

/// The ids of the added tubes alone.
fn tube_ids(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, v) in map {
                if matches!(key.as_str(), "extra_tubes" | "generated_tubes") {
                    out.extend(v.as_array().into_iter().flatten().filter_map(|row| row["id"].as_str()).map(str::to_owned));
                }
                tube_ids(v, out);
            }
        }
        Value::Array(rows) => rows.iter().for_each(|v| tube_ids(v, out)),
        _ => {}
    }
}

/// `text` holds `id` as a word of its own.
fn shows(text: &str, id: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    text.match_indices(id).any(|(at, _)| {
        !text[..at].chars().next_back().is_some_and(word) && !text[at + id.len()..].chars().next().is_some_and(word)
    })
}

/// Everything the app shows for the open document, as (where, text).
fn shown(app: &mut BikeCraftApp, lang: Lang) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let drawing = app.doc().drawing.clone();
    out.extend(drawing.parts.iter().map(|p| ("tree".to_owned(), part_label(lang, &app.tubes(), &p.id))));
    out.extend(drawing.nodes.iter().map(|n| ("handle".to_owned(), node_name(lang, &app.tubes(), n))));
    if let Ok(mesh) = bikecraft_core::cad::preview_mesh(&app.doc().document, bikecraft_core::cad::Space::Ground, app.engine.resources()) {
        out.extend(mesh.bodies.iter().map(|b| ("3d".to_owned(), body_label(lang, &app.tubes(), &b.id))));
    }
    for command in COMMANDS {
        app.open_command(command.id);
        let Some(form) = app.form() else { continue };
        let at = command.id;
        let mut add = |text: &str| out.push((at.to_owned(), text.to_owned()));
        for field in &form.fields {
            if matches!(field.kind, Kind::Hidden) {
                continue;
            }
            add(&field.label);
            field.hint.iter().for_each(|h| add(h));
            match &field.kind {
                Kind::Choice(options) | Kind::Chips(options) => options.iter().for_each(|(_, label)| add(label)),
                Kind::Table { rows, .. } => rows.iter().flatten().for_each(|cell| add(cell)),
                Kind::Info => add(&field.value),
                // The text of a drawing, not its attributes.
                Kind::Svg { svg, .. } => svg.split('>').filter_map(|part| part.split('<').next()).for_each(&mut add),
                _ => {}
            }
        }
        form.notes.iter().for_each(|n| add(n));
        app.close_panel();
    }
    out
}

#[test]
fn an_added_tube_prints_the_name_the_panels_show() {
    for (index, lang) in Lang::ALL.into_iter().enumerate() {
        let shown = extra_tube_name(lang, &Default::default(), "aggiuntivo-2");
        assert_eq!(bikecraft_core::numbered_name("extra_tube_aggiuntivo-2", index), Some(shown));
    }
    assert_eq!(bikecraft_core::numbered_name("aggiuntivo-x", 0), None);
}

#[test]
fn no_tube_or_joint_of_any_family_is_shown_by_its_id() {
    let engine = Engine::new().unwrap();
    let mut raw = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut printed = 0;
    for (name, document) in documents(&engine) {
        let mut all = BTreeSet::new();
        ids(&document, &mut all);
        // A single plain word ("brace", "heel") can be the name itself.
        all.retain(|id| id.contains('-') || id.contains('_'));
        // Names no panel happens to show today, the printed ones included.
        let mut tubes = BTreeSet::new();
        tube_ids(&document, &mut tubes);
        let made = bikecraft_egui::forms::telaio::tubes_of(&document);
        for id in &all {
            for (index, lang) in Lang::ALL.into_iter().enumerate() {
                let label = extra_tube_name(lang, &made, id);
                if label == *id {
                    raw.insert(format!("{id} has no {} name", lang.code()));
                }
                let printed = tubes.contains(id);
                if printed && bikecraft_core::family_name(id, index) != Some(label.as_str()) {
                    raw.insert(format!("{id} prints another {} name than the app's {label}", lang.code()));
                }
            }
        }
        // The printed templates of the added tubes. An end with nothing to cope
        // has none.
        let before = printed;
        for id in &tubes {
            for end in ["start", "end"] {
                let request = json!({"contract_version":1,"operation":"frame.miter",
                    "payload":{"document":document,"joint":format!("extra:{id}:{end}"),"template_language":"de"}});
                let Ok(report) = bikecraft_core::execute_typed(&request, engine.resources()) else { continue };
                let Some(svg) = report["template_svg"].as_str() else { continue };
                printed += 1;
                for text in svg.split('>').filter_map(|part| part.split('<').next()) {
                    raw.extend(all.iter().filter(|id| shows(text, id)).map(|id| format!("{id} @ template")));
                }
            }
        }
        // A frame with added tubes must print a template for at least one.
        if !tubes.is_empty() && printed == before {
            raw.insert(format!("{name}: none of {tubes:?} printed a template"));
        }
        for lang in [Lang::It, Lang::De] {
            let settings = Settings { lang, ..Settings::default() };
            let mut app = BikeCraftApp::new(&egui::Context::default(), settings, false);
            assert!(app.load(document.clone(), None, "opened", true), "{name} does not open");
            for (at, text) in shown(&mut app, lang) {
                raw.extend(all.iter().filter(|id| shows(&text, id)).map(|id| format!("{id} @ {at}")));
            }
        }
        seen.extend(all);
    }
    println!("ids walked: {seen:?}");
    assert!(seen.iter().any(|id| id.starts_with("longtail-")) && seen.iter().any(|id| id.starts_with("captain-")));
    assert!(raw.is_empty(), "{raw:#?}");
    assert!(printed > 20, "only {printed} templates were read");
}
