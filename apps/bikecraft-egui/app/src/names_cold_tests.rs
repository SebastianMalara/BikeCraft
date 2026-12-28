//! The web's cold start, or a late file that never comes: the tables that arrive
//! with the second module are held back, and every panel, the project tree and
//! the drill wraps of projects with fittings must still name each thing. No "?"
//! and no internal id.
use serde_json::{json, Value};

use crate::app::BikeCraftApp;
use crate::commands::COMMANDS;
use crate::forms::componenti::deferred::{Status, TEXTS};
use crate::forms::Kind;
use crate::i18n::Lang;
use crate::settings::Settings;

fn app(lang: Lang, document: Value) -> BikeCraftApp {
    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang, ..Settings::default() }, false);
    assert!(app.load(document, None, "opened", true), "the fixture opens");
    app
}

fn family(app: &BikeCraftApp, family: &str, variant: &str) -> Value {
    let base = app.engine.new_project("road", "it").unwrap();
    let payload = json!({"document": base, "family": family, "variant": variant, "change_type": true});
    bikecraft_core::special_frames::apply(&payload, app.engine.resources()).unwrap()["document"].clone()
}

/// A frame with a tube the person added and named, and one of the app's own.
fn added(app: &BikeCraftApp) -> Value {
    let mut document = app.engine.new_project("road", "it").unwrap();
    let tube = |id: &str, a: f64, b: f64| {
        json!({"id":id,"start":{"tube":"seat_tube","fraction":a},"end":{"tube":"down_tube","fraction":b},
            "diameter_mm":25.0,"wall_mm":1.0})
    };
    document["geometry"]["topology"] = json!({"extra_tubes":[tube("longtail-rail-left", 0.4, 0.7), tube("aggiuntivo-1", 0.6, 0.5)]});
    document
}

/// A boss, a shifter pair and a cable port, added as the panel does: a preset
/// whose tube the frame has not got is refused.
fn fit(app: &mut BikeCraftApp, host: Option<&str>) {
    for preset in ["bottle-bosses-m5-64", "down-tube-shifters", "port-entry-down-tube"] {
        app.open_command("features");
        app.form_select("preset", preset.into());
        app.form_action("add");
        app.apply_panel();
        app.close_panel();
    }
    let count = |v: &Value| v.as_array().map_or(0, Vec::len);
    let added = count(&app.doc().document["accessories"]) + count(&app.doc().document["cables"]["guides"]);
    // The tandem has no down tube: its tube names are what it brings.
    let tandem = app.tubes().made("captain-bb");
    assert!(tandem || added >= 3, "only {added} fittings");
    let Some(host) = host else { return };
    for item in ["m:attacco-1", "g:guida-1"] {
        app.open_command("features");
        app.form_select("item", item.into());
        let keys = |app: &BikeCraftApp| app.form().map(|f| f.fields.iter().map(|f| f.key.clone()).collect::<Vec<_>>()).unwrap_or_default();
        let at = keys(app).iter().position(|k| k == "tube").unwrap_or_else(|| panic!("{item}: no host choice in {:?}", keys(app)));
        app.panel_mut().unwrap().draft[at] = host.into();
        assert!(app.apply_panel(), "{item} on {host}: {:?}", app.panel().and_then(|p| p.error.clone()));
        app.close_panel();
    }
}

/// Every text of the tree and of every panel a command opens, with each feature
/// picked once.
fn shown(app: &mut BikeCraftApp) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = crate::forms::features::tree(app)
        .into_iter()
        .chain(crate::forms::officina::tree(app))
        .flat_map(|g| g.rows)
        .map(|r| ("tree".to_owned(), r.label))
        .collect();
    let items: Vec<String> = [("m", "accessories"), ("g", "guides")]
        .iter()
        .flat_map(|(prefix, key)| {
            let doc = &app.doc().document;
            let rows = if *key == "guides" { &doc["cables"]["guides"] } else { &doc[*key] };
            rows.as_array().into_iter().flatten().filter_map(|r| r["id"].as_str()).map(|id| format!("{prefix}:{id}")).collect::<Vec<_>>()
        })
        .collect();
    for command in COMMANDS {
        let picks = if command.id == "features" { items.clone() } else { vec![String::new()] };
        for pick in picks {
            app.open_command(command.id);
            if !pick.is_empty() {
                app.form_select("item", pick);
            }
            let Some(form) = app.form() else { continue };
            let mut add = |key: &str, text: &str| out.push((format!("{} {key}", command.id), text.to_owned()));
            for field in &form.fields {
                if matches!(field.kind, Kind::Hidden) {
                    continue;
                }
                add(&field.key, &field.label);
                field.hint.iter().for_each(|h| add(&field.key, h));
                match &field.kind {
                    Kind::Choice(options) | Kind::Chips(options) => options.iter().for_each(|(_, label)| add(&field.key, label)),
                    Kind::Table { columns, rows } => columns.iter().chain(rows.iter().flatten()).for_each(|cell| add(&field.key, cell)),
                    Kind::Info => add(&field.key, &field.value),
                    Kind::Svg { svg, .. } => svg.split('>').filter_map(|part| part.split('<').next()).for_each(|t| add(&field.key, t)),
                    _ => {}
                }
            }
            form.notes.iter().for_each(|n| add("note", n));
            app.close_panel();
        }
    }
    out
}

/// What the drill wraps print beside each hole.
fn captions(app: &BikeCraftApp, lang: Lang) -> Vec<(String, String)> {
    let mut hosts: Vec<String> = ["down_tube", "seat_tube", "top_tube"].map(str::to_owned).to_vec();
    let extra = &app.doc().document["geometry"]["topology"]["extra_tubes"];
    hosts.extend(extra.as_array().into_iter().flatten().filter_map(|t| t["id"].as_str()).map(|id| format!("extra_tube_{id}")));
    let mut out = Vec::new();
    for host in hosts {
        let request = json!({"contract_version":1,"operation":"frame.miter",
            "payload":{"document":app.doc().document,"joint":format!("drill:{host}"),"template_language":lang.code()}});
        let Ok(report) = bikecraft_core::execute_typed(&request, app.engine.resources()) else { continue };
        for hole in report["holes"].as_array().into_iter().chain(report["placements"].as_array()).flatten() {
            out.push((format!("drill {host}"), hole["caption"].as_str().unwrap_or_default().to_owned()));
        }
    }
    out
}

const IDS: [&str; 9] =
    ["attacco-", "guida-", "percorso-", "_boss_", "_linked", "_right", "extra_tube_", "captain-seat", "longtail-front"];

#[test]
fn cold_texts_name_every_fitting_and_tube() {
    let mut raw = std::collections::BTreeSet::new();
    let mut walked = 0;
    for lang in [Lang::De, Lang::It] {
        TEXTS.set(Status::Ready);
        let probe = BikeCraftApp::new(&egui::Context::default(), Settings::default(), false);
        let fixtures = [
            ("longtail", family(&probe, "longtail", "diamond"), None),
            ("tandem", family(&probe, "tandem", "diamond"), None),
            ("added", added(&probe), Some("extra_tube_aggiuntivo-1")),
        ];
        for (name, document, host) in fixtures {
            for status in [Status::Loading, Status::Failed] {
                TEXTS.set(Status::Ready);
                let mut app = app(lang, document.clone());
                fit(&mut app, host);
                TEXTS.set(status);
                let mut texts = shown(&mut app);
                texts.extend(captions(&app, lang));
                walked += texts.len();
                for (at, text) in texts {
                    let bare = text.trim() == "?" || text.contains("? ·") || text.contains("· ?");
                    if bare || IDS.iter().any(|id| text.contains(id)) {
                        raw.insert(format!("{name} {} {at}: {text}", lang.code()));
                    }
                }
            }
        }
    }
    TEXTS.set(Status::Ready);
    assert!(walked > 500, "only {walked} texts");
    assert!(raw.is_empty(), "{raw:#?}");
}
