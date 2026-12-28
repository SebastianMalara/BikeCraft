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
    // Picked as a joint, it is the joint: the tube of the same id does not rename it.
    let tubes = bikecraft_core::FamilyTubes::of(&json!({"topology":{"extra_tubes":[{"id":"column-top"}]}}), &json!({"family":"long_john"}));
    assert_eq!(crate::forms::telaio::extra_tube_label(Lang::De, &tubes, "column-top"), "column-top");
    assert_eq!(crate::forms::telaio::extra_tube_label(Lang::De, &tubes, "joint:column-top"), "Oberes Ende der Lenksäule");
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
    crate::forms::officina::joint_checks(&app).0.into_iter().filter(|(warn, _)| *warn).map(|(_, text)| text).collect()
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
    says(&found, "Oberrohr → Steuerrohr: für Oberrohr ist kein Werkstoff bekannt, Verträglichkeit nicht geprüft");
}

#[test]
fn the_incompatible_material_warning_is_in_words() {
    let found = warnings(|_, document| {
        document["geometry"]["top_tube"]["code"] = json!("MTO317T101");
        document["geometry"]["joining"] = json!({"default":{"method":"lugged_brazed"}});
    });
    let method = Lang::De.t("joints.method.lugged_brazed");
    says(&found, &format!("Oberrohr → Steuerrohr: Werkstoff passt nicht zum Verfahren (Titan, {method})"));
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
    says(&found, "Oberrohr → Sitzrohr: Mit WIG kannst du Aluminium, Titan nicht miteinander verschweißen");
}

#[test]
fn the_filler_warning_is_in_words_and_names_the_alloy() {
    let found = warnings(|_, document| {
        document["geometry"]["joining"] = json!({"default":{"method":"tig","filler_alloy":"er4043"}});
    });
    says(&found, "Unterrohr → Steuerrohr: der Zusatzwerkstoff AWS A5.10 ER4043 passt nicht zu Stahl");
}

/// A road frame with a housing stop and a vent on each of two tubes.
fn fitted_road(lang: Lang) -> BikeCraftApp {
    let mut app = app(lang);
    let mut document = road(&app);
    let guide = |id: &str, tube: &str, kind: &str, fitting: &str, reference: &str, offset: f64| {
        json!({"id":id,"tube":tube,"placement":{"reference":reference,"offset_mm":offset,"around":"angle","angle_deg":180},
            "kind":kind,"length_mm":12,"width_mm":5,"channels":1,"stand_off_mm":if kind == "port" { 0 } else { 1 },"fitting":fitting})
    };
    let vent = |id: &str, tube: &str, reference: &str| {
        let mut vent = guide(id, tube, "port", "vent", reference, 40.);
        vent["length_mm"] = json!(2);
        vent["width_mm"] = json!(2);
        vent
    };
    let guides = json!([
        vent("vent-top-tube", "top_tube", "end"),
        vent("vent-seat-tube", "seat_tube", "start"),
        guide("guida-5", "top_tube", "stop", "cable", "start", 300.),
    ]);
    document = app.engine.operation("assembly.cables", json!({"document":document,"changes":{"guides":guides}})).unwrap();
    document["accessories"] = json!([]);
    open(&mut app, document);
    app
}

fn picks(app: &mut BikeCraftApp) -> Vec<String> {
    app.open_command("routing");
    let form = app.form().unwrap();
    let field = form.fields.iter().find(|f| f.key == "item").unwrap();
    let Kind::Choice(options) = &field.kind else { panic!("a picker") };
    let out = options.iter().map(|(_, label)| label.clone()).collect();
    app.close_panel();
    out
}

#[test]
fn two_vents_in_one_picker_say_their_tubes() {
    let mut app = fitted_road(Lang::It);
    let names = picks(&mut app);
    assert!(names.contains(&"Foro di sfiato · Orizzontale".to_owned()), "{names:?}");
    assert!(names.contains(&"Foro di sfiato · Piantone".to_owned()), "{names:?}");
}

#[test]
fn a_stop_is_a_stop_in_the_list_and_in_the_tree() {
    let mut app = fitted_road(Lang::It);
    let names = picks(&mut app);
    assert!(names.contains(&"Fermaguaina 5".to_owned()), "{names:?}");
    let rows = tree(&app);
    assert!(rows.contains(&"Orizzontale · Fermaguaina 5".to_owned()), "{rows:?}");
    // And the part picked in 3D.
    let part = crate::workspace::component_name(Lang::It, &app.tubes(), &app.doc().document, "guide:guida-5");
    assert_eq!(part, "Fermaguaina 5");
}

#[test]
fn the_joint_sheet_names_the_filler_as_its_picker_does() {
    let mut app = app(Lang::It);
    let mut document = road(&app);
    document["geometry"]["joining"] = json!({"default":{"method":"tig","filler_alloy":"er4043"}});
    open(&mut app, document);
    let report = app.engine.query("frame.workshop", json!({"document":app.doc().document})).unwrap();
    let (_, rows, _) = crate::forms::lazy_officina::joint_sheet(Lang::It, &app.tubes(), &report, None, "0123456789");
    assert!(rows.iter().all(|row| row.last().unwrap() == "AWS A5.10 ER4043"), "{rows:?}");
}

#[test]
fn the_bom_file_calls_each_part_what_the_screen_does() {
    let mut app = app(Lang::It);
    let document = road(&app);
    let answer = app.engine.query("assembly.mass_properties", json!({"document":document})).unwrap();
    open(&mut app, answer["document"].clone());
    let file = crate::forms::esporta::encode(&app, "download_bom").unwrap();
    let text = String::from_utf8(file.bytes).unwrap();
    assert!(text.contains(r#""inventory","frame","Telaio""#), "{text}");
    assert!(text.contains(r#""inventory","front_wheel","Ruota anteriore""#), "{text}");
}

/// M6: the CSV is read by programs; the printed plan is the one with names.
#[test]
fn the_cutting_plan_file_keeps_the_tube_ids_in_every_language() {
    for lang in Lang::ALL {
    let mut app = app(lang);
    let document = road(&app);
    open(&mut app, document);
    app.open_command("cut_list");
    app.form_select("view", "stock".into());
    let (_, bytes) = crate::forms::officina::export_bytes(&mut app, "download").unwrap().expect("a file");
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("down_tube "), "{}: {text}", lang.code());
    }
}

fn shifter_road(lang: Lang) -> BikeCraftApp {
    let mut app = app(lang);
    let mut document = road(&app);
    document["geometry"]["joining"] = json!({"default":{"method":"tig"}});
    let pair = json!({"id":"shift","equipment":"bosses","thread":"M5","trunnions":{"routing":"stops","flat_deg":15,"hardware":"A"},
        "placement":{"reference":"joint","joint":"down_head_joint","offset_mm":-120,"angle_deg":92.5}});
    let request = json!({"contract_version":1,"operation":"assembly.accessories","payload":{"document":document,"mounts":[pair]}});
    let document = bikecraft_core::execute(&request, app.engine.resources())["result"]["document"].clone();
    open(&mut app, document);
    app
}

/// The pair's panel, in every language: its drawings say top, bottom bracket
/// and head tube in that language, and its numbers use that decimal mark.
#[test]
fn the_shifter_pair_is_drawn_in_every_language() {
    for (lang, top, way) in [
        (Lang::It, "ALTO · 0°", "MC → Sterzo"),
        (Lang::En, "TOP · 0°", "BB → HT"),
        (Lang::De, "OBEN · 0°", "TL → Steuerrohr"),
        (Lang::Es, "ARRIBA · 0°", "Ped. → Dirección"),
        (Lang::Fr, "HAUT · 0°", "Péd. → Douille"),
        (Lang::Pt, "CIMA · 0°", "MC → Direção"),
    ] {
        let mut app = shifter_road(lang);
        app.open_command("features");
        app.form_select("item", "m:shift".into());
        let form = app.form().unwrap();
        let drawings: String = form
            .fields
            .iter()
            .filter_map(|f| match &f.kind {
                Kind::Diagram { svg, .. } => Some(svg.as_str()),
                _ => None,
            })
            .collect();
        assert!(drawings.contains(top), "{top}: {drawings}");
        assert!(drawings.contains(way), "{way}: {drawings}");
        if lang != Lang::En {
            assert!(!drawings.contains(">HT<") && !drawings.contains("BB → HT"), "{drawings}");
        }
        for side in ["r.right", "r.left"] {
            let value = &form.fields.iter().find(|f| f.key == side).expect(side).value;
            let degrees = value.split('°').next().unwrap();
            let mark = if lang == Lang::En { '.' } else { ',' };
            assert!(degrees.ends_with(&format!("92{mark}5")), "{value}");
        }
    }
}

#[test]
fn the_joint_sheet_names_the_sides_in_its_language() {
    for (lang, right, left) in [(Lang::De, "RECHTS", "LINKS"), (Lang::En, "RIGHT", "LEFT"), (Lang::Pt, "DIR", "ESQ")] {
        let app = shifter_road(lang);
        let report = app.engine.query("frame.workshop", json!({"document":app.doc().document})).unwrap();
        let (_, _, notes) = crate::forms::lazy_officina::joint_sheet(lang, &app.tubes(), &report, None, "0123456789");
        let edges = notes.iter().map(|(_, note)| note).find(|note| note.contains(" / ")).cloned().unwrap_or_default();
        assert!(edges.contains(&format!("{right} ")) && edges.contains(&format!("/ {left} ")), "{edges}");
    }
}

/// The threaded fitting reads as the type column calls it, on every text.
#[test]
fn a_boss_has_one_word_in_each_language() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/i18n");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let Some(name) = name.strip_suffix(".json") else { continue };
        let table: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let own = name.split_once('.').map(|(_, code)| code);
        for (key, value) in table.as_object().unwrap() {
            // Brake pivots and the seat binder are other parts.
            if !key.to_lowercase().contains("boss") && !key.starts_with("attachment.") {
                continue;
            }
            for (code, words) in [("it", ["boss", "borchi"]), ("de", ["Gewindeöse", "Sockel"]), ("es", ["casquillo", "anclaje"]), ("pt", ["inserto", "ressalto"])] {
                let text = match own {
                    Some(own) if own == code => value.as_str(),
                    Some(_) => None,
                    None => value[code].as_str(),
                };
                let text = text.unwrap_or_default().to_lowercase().replace("{boss}", "");
                let brake = key.starts_with("diagram.acc_rim") || key.starts_with("brake.");
                if !brake {
                    found.extend(words.iter().filter(|word| text.contains(&word.to_lowercase())).map(|word| format!("{name} {key} {code}: {word}")));
                }
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

/// One word for each main tube in each language, in every text of the app.
#[test]
fn a_main_tube_has_one_word_in_each_language() {
    let rivals: [(&str, &[&str]); 5] = [
        ("it", &["tubo superiore", "tubo inferiore", "tubo sella", "tubo di sterzo"]),
        ("de", &["Sattelrohr"]),
        ("es", &["tubo inferior", "tubo horizontal"]),
        ("fr", &["tube horizontal", "tube de direction", "tubes de direction", "tube inférieur"]),
        ("pt", &["tubo inferior", "tubo horizontal"]),
    ];
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/i18n");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let Some(name) = name.strip_suffix(".json") else { continue };
        let table: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        // `studio.<code>.json` holds one language, a shell table all six.
        let own = name.split_once('.').map(|(_, code)| code);
        for (key, value) in table.as_object().unwrap() {
            for (code, words) in rivals {
                let text = match own {
                    Some(own) if own == code => value.as_str(),
                    Some(_) => None,
                    None => value[code].as_str(),
                };
                let text = text.unwrap_or_default().to_lowercase();
                found.extend(words.iter().filter(|word| text.contains(&word.to_lowercase())).map(|word| format!("{name} {key} {code}: {word}")));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}
