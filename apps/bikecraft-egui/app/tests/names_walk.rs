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
        out.extend(mesh.bodies.iter().map(|b| ("3d".to_owned(), body_label(lang, &app.tubes(), &app.doc().document, &app.doc().drawing.scene, &b.id))));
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
        // has none: those are the skips that stay, listed per document.
        let before = printed;
        let mut skipped = Vec::new();
        for id in &tubes {
            for end in ["start", "end"] {
                let request = json!({"contract_version":1,"operation":"frame.miter",
                    "payload":{"document":document,"joint":format!("extra:{id}:{end}"),"template_language":"de"}});
                let report = bikecraft_core::execute_typed(&request, engine.resources());
                let Some(svg) = report.as_ref().ok().and_then(|report| report["template_svg"].as_str()) else {
                    let why = report.as_ref().map_or_else(|e| e.message.clone(), |r| r["status"].to_string());
                    skipped.push(format!("{id}:{end} ({why})"));
                    continue;
                };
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
            let texts = shown(&mut app, lang);
            let count = |at: &str| texts.iter().filter(|(found, _)| found == at).count();
            println!(
                "REACHED {name} {}: tree {}, 3d {}, panels {}, templates {} of {}; skipped {skipped:?}",
                lang.code(),
                count("tree"),
                count("3d"),
                texts.len() - count("tree") - count("3d") - count("handle"),
                printed - before,
                2 * tubes.len(),
            );
            assert!(count("tree") > 0, "{name}: the tree was not reached");
            if count("3d") == 0 {
                let mesh = bikecraft_core::cad::preview_mesh(&document, bikecraft_core::cad::Space::Ground, engine.resources());
                let why = mesh.err().map(|e| e.message).unwrap_or_default();
                println!("SKIPPED {name} {}: no 3D bodies: {why}", lang.code());
                // The one skip that stays: front cargo with no steering pivots has no CAD.
                assert!(why == "Front cargo CAD requires modeled steering linkage pivots", "{name}: no 3D list: {why}");
            }
            for (at, text) in texts {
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

/// One of each id prefix the app and core make for generated items.
const MADE: [&str; 20] = [
    "seat_slot",
    "seat_collar",
    "seat_binder",
    "attacco-",
    "guida-",
    "percorso-",
    "aggiuntivo-",
    "decal-",
    "vent-",
    "drain-",
    "top_head",
    "down_head",
    "down_bb",
    "_boss_",
    "_linked",
    "_adapter",
    "extra_tube_",
    "gusset_",
    "gusset-",
    "load_",
];
/// Known `kind:id` key namespaces the app/core must never show bare on screen.
const KEY_NAMESPACES: [&str; 22] = [
    "cable_guide:",
    "cable_route:",
    "cable_port:",
    "cable_stop:",
    "cable_clip:",
    "accessory_mount:",
    "accessory_cage:",
    "accessory_boss:",
    "extra:",
    "gusset:",
    "drill:",
    "joint:",
    "filler:",
    "shared:",
    "tube:",
    "stay:",
    "bridge:",
    "bend:",
    "dropout:",
    "axle:",
    "brake:",
    "fender:",
];
/// What the person typed: a mount, a line, a tube and a gusset.
const TYPED: [&str; 4] = ["portaborraccia-mia", "linea-mia", "traverso-mio", "rinforzo-mio"];

/// One output of the walk: it must have held some text to have been reached.
fn reach(lang: Lang, output: &str, found: Vec<String>, texts: &mut Vec<(String, String)>) {
    assert!(!found.is_empty(), "{output} was not reached");
    println!("REACHED fitted {} {output}: {} texts", lang.code(), found.len());
    texts.extend(found.into_iter().map(|t| (output.to_owned(), t)));
}

/// The `<text>` contents of an SVG: neither attributes nor metadata.
fn svg_texts(svg: &str) -> Vec<String> {
    let inner = |part: &str| part.split_once('>')?.1.split_once("</text>").map(|(text, _)| text.to_owned());
    svg.split("<text").skip(1).filter_map(inner).collect()
}

/// Every string a job carries; an embedded drawing gives its texts alone.
fn strings(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(s) if s.starts_with('<') => out.extend(svg_texts(s)),
        Value::String(s) => out.push(s.clone()),
        Value::Array(rows) => rows.iter().for_each(|v| strings(v, out)),
        // Ids kept for the program, and the document the shop sheets solve.
        Value::Object(map) => map
            .iter()
            .filter(|(key, _)| !matches!(key.as_str(), "id" | "joint" | "tube_id" | "shop_sheets" | "ink"))
            .for_each(|(_, v)| strings(v, out)),
        _ => {}
    }
}

// Tree entries that are no joint (parts, guides, mounts, lines), and two tubes with no hole.
const UNPRINTED: &[&str] = &[
    "component:accessory_mounts",
    "component:cable_clip:guida-21",
    "component:cable_guide:guida-2",
    "component:cable_route:linea-mia",
    "component:cable_route:percorso-1",
    "component:cable_stop:guida-20",
    "component:frame",
    "component:front_wheel",
    "component:rear_wheel",
    "drill:bb_shell",
    "drill:head_tube",
    "fillet_extra:aggiuntivo-1:start",
    "g:drain-seat-tube",
    "g:guida-1",
    "g:guida-2",
    "g:guida-20",
    "g:guida-21",
    "g:vent-down-tube",
    "g:vent-seat-tube",
    "generic-wheel-rear:1",
    "generic-wheel:1",
    "m:attacco-1",
    "m:attacco-2",
    "m:portaborraccia-mia",
    "r:linea-mia",
    "r:percorso-1",
];

/// The files the panels never show: the combined pack and its tube sheets, the
/// joint sheet's PDF, and the cable sheet.
fn files(app: &mut BikeCraftApp, document: &Value, lang: Lang, texts: &mut Vec<(String, String)>) {
    use bikecraft_egui::forms::officina;
    use bikecraft_egui::sheet_pdf::{self, job::Job};
    app.open_command("miter_templates");
    let (_, pdf) = officina::export_bytes(app, "pack").unwrap().expect("the pack is a file");
    assert!(pdf.starts_with(b"%PDF"));
    let data = officina::pack_preview(app).unwrap();
    let mut found = Vec::new();
    strings(&data, &mut found);
    reach(lang, "combined pack", found, texts);
    let request = &data["shop_sheets"];
    let catalog = bikecraft_core::Resources::from_catalog(&request["catalog"]).unwrap();
    let sheets = bikecraft_sheet_pdf::shop::sheets(&request["document"], &catalog, lang.code(), [210., 297.], None, "").unwrap();
    reach(lang, "tube sheets", sheets.iter().flat_map(|s| svg_texts(&s.svg)).collect(), texts);
    app.close_panel();
    app.open_command("cut_list");
    app.form_select("view", "joints".into());
    let Some(bikecraft_egui::export_job::Export::Encode { job: Job::Table { table }, .. }) = officina::export(app, "pdf").unwrap() else {
        panic!("the joint sheet is a table job")
    };
    let pages = sheet_pdf::table::pages(&table).unwrap();
    reach(lang, "joint sheet pdf", pages.iter().flat_map(|s| svg_texts(&s.svg)).collect(), texts);
    app.close_panel();
    for view in ["side", "top"] {
        let payload = json!({"document":document,"view":view,"settings":{"paper":"a3","orientation":"landscape","language":lang.code()}});
        let sheet = bikecraft_presentation::sheet::from_payload(&payload, app.engine.resources()).unwrap();
        reach(lang, &format!("cable sheet {view}"), svg_texts(sheet["svg"].as_str().unwrap()), texts);
    }
}

/// One record, one name: what the routing list calls a guide, port, stop, clip,
/// vent or drain is what the project tree and the side sheet call it.
fn one_name_per_fitting(app: &mut BikeCraftApp, document: &Value, lang: Lang) {
    app.open_command("routing");
    let form = app.form().expect("the routing panel");
    let field = form.fields.iter().find(|f| f.key == "item").expect("its element picker");
    let Kind::Choice(picks) = &field.kind else { panic!("a picker") };
    let picks: Vec<(String, String)> =
        picks.iter().filter_map(|(value, label)| Some((value.strip_prefix("g:")?.to_owned(), label.clone()))).collect();
    app.close_panel();
    let tree: Vec<(String, String)> = bikecraft_egui::forms::features::tree(app)
        .into_iter()
        .flat_map(|group| group.rows)
        .filter_map(|row| Some((row.sel.first()?.1.strip_prefix("g:")?.to_owned(), row.label)))
        .collect();
    let payload = json!({"document":document,"view":"side","settings":{"paper":"a3","orientation":"landscape","language":lang.code()}});
    let sheet = bikecraft_presentation::sheet::from_payload(&payload, app.engine.resources()).unwrap();
    let sheet = svg_texts(sheet["svg"].as_str().unwrap());
    let vents = document["cables"]["guides"].as_array().unwrap().iter().filter(|g| g["fitting"] == "vent").count();
    assert!(vents > 1 && picks.len() > 5, "{vents} vents, {picks:?}");
    for (id, name) in &picks {
        // The tree writes the tube first, the other two after a name that repeats.
        let kind = name.split(" · ").next().unwrap();
        let row = &tree.iter().find(|(of, _)| of == id).expect("its tree row").1;
        assert!(row.split(" · ").any(|part| part == kind), "{id}: the list says {name:?}, the tree {row:?}");
        assert!(sheet.iter().any(|text| text == name), "{id}: the list says {name:?}, not the side sheet: {sheet:?}");
    }
}

/// `text` holds `id` as a word of its own, ignoring letter case.
fn shows_ci(text: &str, id: &str) -> bool {
    if id.is_empty() {
        return false;
    }
    let text = text.to_lowercase();
    let id = id.to_lowercase();
    let word = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    text.match_indices(&id).any(|(at, _)| {
        !text[..at].chars().next_back().is_some_and(word) && !text[at + id.len()..].chars().next().is_some_and(word)
    })
}

/// Refuses bare `kind:id` key patterns (e.g. `cable_guide:guida-2`, `foo_bar:x-1`).
fn bare_kind_id(text: &str) -> Option<&str> {
    let lower = text.to_lowercase();
    for ns in KEY_NAMESPACES {
        if let Some(at) = lower.find(ns) {
            let before_ok = !lower[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-');
            let after_ok = lower[at + ns.len()..].chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_');
            if before_ok && after_ok {
                return Some(ns);
            }
        }
    }
    for token in text.split_whitespace() {
        let token = token.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | ';' | '.' | '"' | '\'' | '·'));
        let Some((kind, id)) = token.split_once(':') else { continue };
        if id.is_empty() || id.starts_with('/') || kind.len() < 3 {
            continue;
        }
        let kind_ok = kind.contains('_') && kind.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        let id_ok = id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b':');
        if kind_ok && id_ok {
            return Some(token);
        }
    }
    None
}

/// Collect every generated id of the open document (mounts, guides, routes,
/// extra tubes, gussets, inspection records, loads, decals).
fn doc_generated_ids(document: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let push_arr = |arr: &Value, out: &mut BTreeSet<String>| {
        for row in arr.as_array().into_iter().flatten() {
            if let Some(id) = row["id"].as_str() {
                if !TYPED.contains(&id) {
                    out.insert(id.to_owned());
                }
            }
        }
    };
    push_arr(&document["accessories"], &mut out);
    push_arr(&document["cables"]["guides"], &mut out);
    push_arr(&document["cables"]["routes"], &mut out);
    push_arr(&document["geometry"]["topology"]["extra_tubes"], &mut out);
    push_arr(&document["geometry"]["gussets"], &mut out);
    push_arr(&document["inspection"]["records"], &mut out);
    push_arr(&document["frame"]["inspection"]["records"], &mut out);
    push_arr(&document["mass_properties"]["loads"], &mut out);
    push_arr(&document["appearance"]["decals"], &mut out);
    out
}

type Screen = egui_kittest::Harness<'static, Option<BikeCraftApp>>;

fn screen(lang: Lang, document: Value) -> Screen {
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1650., 962.)).build_ui_state(
        move |ui, app: &mut Option<BikeCraftApp>| {
            app.get_or_insert_with(|| {
                let mut app = BikeCraftApp::new(ui.ctx(), Settings { lang, ..Settings::default() }, false);
                let opened = app.load(document.clone(), None, "opened", true);
                if !opened {
                    let check = app.engine.normalize(&document);
                    panic!(
                        "the fixture opens: {:?}; core: {check:?}",
                        app.toasts.iter().map(|t| &t.text).collect::<Vec<_>>()
                    );
                }
                app
            })
            .ui(ui);
        },
        None,
    );
    settle(&mut h);
    h
}

fn on(h: &mut Screen) -> &mut BikeCraftApp {
    h.state_mut().as_mut().unwrap()
}

fn open(h: &Screen) -> &BikeCraftApp {
    h.state().as_ref().unwrap()
}

fn settle(h: &mut Screen) {
    for _ in 0..3 {
        h.step();
    }
}

/// Every name, value and hint on the screen: tree, handles, panel, notices.
fn read(h: &Screen, at: &str, out: &mut Vec<(String, String)>) {
    use egui_kittest::kittest::NodeT;
    for node in h.root().children_recursive() {
        let node = node.accesskit_node();
        let texts = [node.label(), node.value(), node.data().description().map(str::to_owned)];
        out.extend(texts.into_iter().flatten().map(|t| (at.to_owned(), t)));
    }
    let history = open(h).doc().history.steps();
    out.extend(history.iter().map(|s| (format!("{at} history"), s.detail.clone())));
    out.extend(open(h).toasts.iter().map(|t| (format!("{at} notice"), t.text.clone())));
}

/// Adds a boss mount, a shifter pair, a port, a guide, vents, a cable line and
/// a decal with the panels' own buttons, reading each notice on the way.
fn add_each_kind(h: &mut Screen, out: &mut Vec<(String, String)>) {
    for preset in ["bottle-bosses-m5-64", "down-tube-shifters", "port-entry-down-tube", "guide-top-tube"] {
        let app = on(h);
        app.open_command("features");
        app.form_select("preset", preset.into());
        app.form_action("add");
        settle(h);
        read(h, "add feature", out);
        on(h).apply_panel();
        on(h).close_panel();
    }
    for (command, action) in [("vents", "add_vents"), ("routing", "add_route")] {
        on(h).open_command(command);
        on(h).form_action(action);
        settle(h);
        read(h, action, out);
        on(h).apply_panel();
        on(h).close_panel();
    }
    on(h).open_command("decals");
    on(h).form_action("add_text");
    settle(h);
    read(h, "add decal", out);
    on(h).apply_panel();
    on(h).close_panel();
    on(h).open_command("mass");
    on(h).form_action("enable");
    settle(h);
    read(h, "enable mass", out);
    on(h).close_panel();
    settle(h);
}

/// Every text of the open panel's form.
fn form_texts(app: &BikeCraftApp, at: &str, out: &mut Vec<(String, String)>) -> String {
    let Some(form) = app.form() else { return String::new() };
    let mut seen = String::new();
    for field in &form.fields {
        if matches!(field.kind, Kind::Hidden) {
            continue;
        }
        let mut add = |t: &str| {
            seen.push_str(t);
            out.push((format!("{at} {}", field.key), t.to_owned()));
        };
        add(&field.label);
        field.hint.iter().for_each(|h| add(h));
        match &field.kind {
            Kind::Choice(options) | Kind::Chips(options) => {
                // Two records in one picker never share a name.
                let mut labels = BTreeSet::new();
                for (value, label) in options {
                    assert!(labels.insert(label), "{at} {}: {value} reads like another pick, {label:?}", field.key);
                    add(label);
                }
            }
            Kind::Switch(options) => options.iter().for_each(|(_, label)| add(label)),
            Kind::Table { columns, rows } => columns.iter().chain(rows.iter().flatten()).for_each(|cell| add(cell)),
            Kind::Info => add(&field.value),
            // The text of a drawing, not its attributes.
            Kind::Svg { svg, .. } => svg.split('>').filter_map(|part| part.split('<').next()).for_each(&mut add),
            _ => {}
        }
    }
    for note in &form.notes {
        seen.push_str(note);
        out.push((format!("{at} note"), note.clone()));
    }
    seen
}

/// Opens `command` on `pick` and visits every view its choices, chips and
/// switches lead to, two picks deep, running each study on the way.
fn every_view(h: &mut Screen, command: &'static str, pick: &[(String, String)], out: &mut Vec<(String, String)>) {
    let mut queue = vec![pick.to_vec()];
    let mut visited = BTreeSet::new();
    while let Some(path) = queue.pop() {
        on(h).open_command(command);
        for (key, value) in &path {
            on(h).form_select(key, value.clone());
        }
        if open(h).form().is_none() {
            on(h).close_panel();
            continue;
        }
        if visited.insert(form_texts(open(h), command, out)) {
            let form = open(h).form().unwrap();
            for field in &form.fields {
                if path.len() < pick.len() + 2 && path.iter().all(|(key, _)| *key != field.key) {
                    let values: Vec<&str> = match &field.kind {
                        Kind::Choice(options) | Kind::Chips(options) => options.iter().map(|(v, _)| v.as_str()).collect(),
                        Kind::Switch(options) => options.iter().map(|(v, _)| *v).collect(),
                        _ => Vec::new(),
                    };
                    for value in values {
                        let mut next = path.clone();
                        next.push((field.key.to_string(), value.to_owned()));
                        queue.push(next);
                    }
                }
            }
            for field in &form.fields {
                if matches!(field.kind, Kind::Button) && field.key.starts_with("run") {
                    on(h).form_action(&field.key);
                    settle(h);
                    read(h, &format!("{command} {}", field.key), out);
                    form_texts(open(h), command, out);
                }
            }
        }
        on(h).close_panel();
    }
}

/// The fixture with a tube of the app's (with material), one the person named,
/// a gusset and an inspection record.
fn start() -> Value {
    let mut document: Value = serde_json::from_str(include_str!("../../../../examples/albarda-custom-m.json")).unwrap();
    let tube = |id: &str, a: f64, b: f64| {
        json!({"id":id,"start":{"tube":"top_tube","fraction":a},"end":{"tube":"down_tube","fraction":b},
            "diameter_mm":25.0,"wall_mm":1.0,"material":"steel"})
    };
    document["geometry"]["topology"] = json!({"extra_tubes":[tube("aggiuntivo-1", 0.35, 0.45), tube("traverso-mio", 0.65, 0.7)]});
    document["geometry"]["gussets"] = json!([{"id":"top_head","joint":"top_head","form":"plate",
        "length_mm":60.0,"height_mm":40.0,"thickness_mm":2.0,"outline":"triangle"},
        {"id":"rinforzo-mio","joint":"down_bb","form":"plate","length_mm":60.0,"height_mm":40.0,"thickness_mm":2.0}]);
    document["geometry"]["seat_slot"] = json!({"length_mm":30,"width_mm":2,"relief_diameter_mm":5,"clamp":"binder_bosses"});
    document["inspection"] = json!({
        "records": [{
            "id": "m1",
            "measured_on": "2026-12-20",
            "revision": "a".repeat(64),
            "readings": [
                {"id": "head_angle", "unit": "deg", "design": 69.5, "measured": 69.4, "tolerance": 0.5}
            ]
        }]
    });
    document
}

#[test]
fn no_generated_id_is_shown_in_italian() {
    no_generated_id_is_shown_and_typed_names_stay(Lang::It);
}

#[test]
fn no_generated_id_is_shown_in_german() {
    no_generated_id_is_shown_and_typed_names_stay(Lang::De);
}

fn no_generated_id_is_shown_and_typed_names_stay(lang: Lang) {
    let mut raw = BTreeSet::new();
    let mut typed_seen: BTreeSet<&str> = BTreeSet::new();
    {
        let engine = Engine::new().unwrap();
        let mut texts = Vec::new();
        let mut h = screen(lang, start());
        add_each_kind(&mut h, &mut texts);
        let mut document = open(&h).doc().document.clone();
        let ids = |v: &Value| v.as_array().into_iter().flatten().filter_map(|r| r["id"].as_str()).map(str::to_owned).collect::<Vec<_>>();
        let all = [ids(&document["accessories"]), ids(&document["cables"]["guides"]), ids(&document["cables"]["routes"])].concat();
        for made in ["attacco-1", "guida-1", "percorso-1", "vent-"] {
            assert!(all.iter().any(|id| id.starts_with(made)), "no {made} was added: {all:?}");
        }
        // The shifter pair brings its linked stops.
        let pair = document["accessories"].as_array_mut().unwrap().iter_mut().find(|m| m["trunnions"].is_object());
        pair.expect("a shifter pair was added")["trunnions"]["routing"] = json!("stops");
        // Copies under names the person typed.
        let mut mount = document["accessories"][0].clone();
        mount["id"] = json!(TYPED[0]);
        // Further along its tube, clear of the one it copies.
        let at = if mount["placement"].is_object() { &mut mount["placement"]["offset_mm"] } else { &mut mount["distance_mm"] };
        *at = json!(at.as_f64().unwrap_or(0.0) + 150.0);
        document["accessories"].as_array_mut().unwrap().push(mount);
        let mut line = document["cables"]["routes"][0].clone();
        line["id"] = json!(TYPED[1]);
        document["cables"]["routes"].as_array_mut().unwrap().push(line);
        // The app's vent for one tube, drilled on another: renamed, as the
        // bottom bracket's `vent-down-tube` is.
        let guides = document["cables"]["guides"].as_array_mut().unwrap();
        let vent = guides.iter_mut().find(|g| g["fitting"] == "vent" && g["tube"] != "down_tube").expect("a vent was added");
        vent["id"] = json!("vent-down-tube");
        // A second vent, on another tube: two records of one kind in every list.
        let mut second = vent.clone();
        second["id"] = json!("vent-seat-tube");
        second["tube"] = json!("seat_tube");
        guides.push(second);
        // Ensure a guide, stop, clip and drain all exist in the same document.
        let guide_id = guides
            .iter()
            .find(|g| g["kind"] == "guide")
            .and_then(|g| g["id"].as_str())
            .expect("a cable guide was added")
            .to_owned();
        guides.push(json!({
            "id": "guida-20",
            "tube": "down_tube",
            "placement": {"reference": "start", "offset_mm": 220.0, "around": "angle", "angle_deg": 0.0},
            "kind": "stop",
            "length_mm": 12.0,
            "width_mm": 5.0,
            "channels": 1,
            "stand_off_mm": 1.0,
            "fitting": "cable"
        }));
        guides.push(json!({
            "id": "guida-21",
            "tube": "top_tube",
            "placement": {"reference": "start", "offset_mm": 260.0, "around": "angle", "angle_deg": 0.0},
            "kind": "clip",
            "length_mm": 12.0,
            "width_mm": 5.0,
            "opening_mm": 2.0,
            "channels": 1,
            "stand_off_mm": 1.0,
            "fitting": "cable"
        }));
        guides.push(json!({
            "id": "drain-seat-tube",
            "tube": "seat_tube",
            "placement": {"reference": "start", "offset_mm": 35.0, "around": "angle", "angle_deg": 180.0},
            "kind": "port",
            "length_mm": 3.0,
            "width_mm": 3.0,
            "channels": 1,
            "stand_off_mm": 0.0,
            "fitting": "drain"
        }));
        // Attach the guide as a fixed waypoint on percorso-1 so the steering
        // study prints both the fixed row and the summary row.
        if let Some(route) = document["cables"]["routes"].as_array_mut().and_then(|rs| rs.iter_mut().find(|r| r["id"] == "percorso-1")) {
            route["waypoints"].as_array_mut().unwrap().push(json!({"guide": guide_id, "channel": 1}));
        }
        // Populate library slots for mounts and cable fittings.
        document["component_presets"] = json!({
            "accessory_mount:attacco-1": {
                "library_version": 1, "id": "generic-bottle", "revision": 1, "name": "Borraccia generica",
                "family": "bottle", "generator_version": "accessories-0.1.0", "geometry_level": "envelope",
                "parameters": {"bottle_diameter_mm": 74.0, "bottle_height_mm": 190.0},
                "evidence": {
                    "/parameters/bottle_diameter_mm": {"basis": "assumed", "reference": null, "note": "Generic bottle envelope."},
                    "/parameters/bottle_height_mm": {"basis": "assumed", "reference": null, "note": "Generic bottle envelope."}
                }
            },
            format!("cable_guide:{guide_id}"): {
                "library_version": 1, "id": "generic-cable-guide", "revision": 1, "name": "Guida cavo generica",
                "family": "cable_guide", "generator_version": "cables-0.1.0", "geometry_level": "envelope",
                "parameters": {"length_mm": 12.0, "width_mm": 5.0},
                "evidence": {
                    "/parameters/length_mm": {"basis": "assumed", "reference": null, "note": "Generic cable guide envelope."},
                    "/parameters/width_mm": {"basis": "assumed", "reference": null, "note": "Generic cable guide envelope."}
                }
            },
            "cable_stop:guida-20": {
                "library_version": 1, "id": "generic-cable-stop", "revision": 1, "name": "Fermaguaina generico",
                "family": "cable_stop", "generator_version": "cables-0.1.0", "geometry_level": "envelope",
                "parameters": {"length_mm": 12.0, "width_mm": 5.0},
                "evidence": {
                    "/parameters/length_mm": {"basis": "assumed", "reference": null, "note": "Generic cable stop envelope."},
                    "/parameters/width_mm": {"basis": "assumed", "reference": null, "note": "Generic cable stop envelope."}
                }
            },
            "cable_clip:guida-21": {
                "library_version": 1, "id": "generic-cable-clip", "revision": 1, "name": "Clip aperta generica",
                "family": "cable_clip", "generator_version": "cables-0.1.0", "geometry_level": "envelope",
                "parameters": {"length_mm": 12.0, "width_mm": 5.0, "opening_mm": 2.0},
                "evidence": {
                    "/parameters/length_mm": {"basis": "assumed", "reference": null, "note": "Generic cable clip envelope."},
                    "/parameters/width_mm": {"basis": "assumed", "reference": null, "note": "Generic cable clip envelope."},
                    "/parameters/opening_mm": {"basis": "assumed", "reference": null, "note": "Generic cable clip envelope."}
                }
            },
        });
        // Add a mass load record (load_1).
        if let Some(mp) = document["mass_properties"].as_object_mut() {
            mp.entry("loads").or_insert_with(|| json!([]));
            mp["loads"].as_array_mut().unwrap().push(json!({
                "id": "load_1",
                "label": "Borsa telaio",
                "category": "cargo",
                "record": {"basis": "declared", "source": "spec", "quantity": 1, "mass_g": 250.0}
            }));
        }
        // Add a joining override for the extra tube joint.
        let frame_obj = if document["frame"].is_object() { &mut document["frame"] } else { &mut document };
        frame_obj["geometry"]["joining"] = json!({"joints": {"extra:aggiuntivo-1:start": {"method": "fillet_brazed"}}});

        let mut h = screen(lang, document.clone());
        // Read the 3D Bodies tree including omitted sections and 3D markers (F-R7-02).
        {
            let mesh = bikecraft_core::cad::preview_mesh(&document, bikecraft_core::cad::Space::Ground, engine.resources())
                .expect("the CAD bodies build");
            on(&mut h).doc_mut().model.model = Some(bikecraft_egui::model3d::Model::from_preview(mesh).unwrap().into());
            for group in bikecraft_egui::forms::modello::tree(open(&h)) {
                texts.push(("3d tree".to_owned(), group.label));
                for row in group.rows {
                    texts.push(("3d tree".to_owned(), row.label));
                    texts.push(("3d tree".to_owned(), row.value));
                }
            }
        }
        // Also check cut_incomplete warning on a frame whose top tube is too short.
        let mut cut_doc = document.clone();
        let cut_frame = if cut_doc["frame"].is_object() { &mut cut_doc["frame"] } else { &mut cut_doc };
        cut_frame["geometry"]["top_tube"]["code"] = json!("nominal/35x1x750");
        let mut cut_h = screen(lang, cut_doc);
        on(&mut cut_h).open_command("workshop");
        settle(&mut cut_h);
        form_texts(open(&cut_h), "workshop(cut_incomplete)", &mut texts);
        read(&cut_h, "workshop(cut_incomplete)", &mut texts);

        read(&h, "opened", &mut texts);
        one_name_per_fitting(on(&mut h), &document, lang);
        let mounts = ids(&document["accessories"]);
        let guides = ids(&document["cables"]["guides"]);
        let routes = ids(&document["cables"]["routes"]);
        let items: Vec<String> = mounts.iter().map(|id| format!("m:{id}")).chain(guides.iter().map(|id| format!("g:{id}"))).collect();
        let lines: Vec<String> = guides.iter().map(|id| format!("g:{id}")).chain(routes.iter().map(|id| format!("r:{id}"))).collect();
        let mut joints = BTreeSet::new();
        for command in COMMANDS {
            let (key, picks) = match command.id {
                "features" => ("item", items.clone()),
                "routing" => ("item", lines.clone()),
                "bottles" => ("mount", mounts.clone()),
                _ => ("", vec![String::new()]),
            };
            for pick in picks {
                let pick = if key.is_empty() { Vec::new() } else { vec![(key.to_owned(), pick)] };
                every_view(&mut h, command.id, &pick, &mut texts);
                assert!(open(&h).lang() == lang, "{} changed the language", command.id);
            }
            on(&mut h).open_command(command.id);
            settle(&mut h);
            if let Some(form) = open(&h).form() {
                read(&h, command.id, &mut texts);
                for field in &form.fields {
                    if let Kind::Choice(options) = &field.kind {
                        joints.extend(options.iter().map(|(v, _)| v.clone()).filter(|v| v.contains(':') || v.contains("_bb")));
                    }
                }
            }
            on(&mut h).close_panel();
        }
        joints.extend(["bb_shell", "seat_tube", "down_tube", "top_tube", "head_tube"].map(|tube| format!("drill:{tube}")));
        // Every page the miter pack can print.
        let mut printed = 0;
        let mut unprinted = Vec::new();
        for joint in &joints {
            let request = json!({"contract_version":1,"operation":"frame.miter",
                "payload":{"document":document,"joint":joint,"template_language":lang.code()}});
            let report = bikecraft_core::execute_typed(&request, engine.resources()).ok();
            let Some(svg) = report.as_ref().and_then(|report| report["template_svg"].as_str()) else {
                unprinted.push(joint.clone());
                continue;
            };
            printed += 1;
            texts.extend(svg.split('>').filter_map(|part| part.split('<').next()).map(|t| (format!("pack {joint}"), t.to_owned())));
        }
        assert!(printed > 10, "{printed} pages of {joints:?}");
        // Exactly these have nothing to print: a page that goes missing fails here.
        assert_eq!(unprinted, UNPRINTED, "{}", lang.code());
        // Each gusset's flat pattern.
        for id in ["top_head", "rinforzo-mio"] {
            let request = json!({"contract_version":1,"operation":"frame.miter",
                "payload":{"document":document,"joint":format!("gusset:{id}"),"template_language":lang.code()}});
            let report = bikecraft_core::execute_typed(&request, engine.resources()).expect("the gusset develops");
            reach(lang, &format!("gusset sheet of {id}"), svg_texts(report["template_svg"].as_str().unwrap()), &mut texts);
        }
        files(on(&mut h), &document, lang, &mut texts);
        // Removing a line and a mount names what went.
        on(&mut h).open_command("routing");
        on(&mut h).form_select("item", "r:percorso-1".into());
        on(&mut h).form_action("remove_item");
        settle(&mut h);
        read(&h, "remove line", &mut texts);
        on(&mut h).apply_panel();
        on(&mut h).close_panel();
        on(&mut h).open_command("bottles");
        on(&mut h).form_select("mount", "attacco-1".into());
        on(&mut h).form_action("remove");
        settle(&mut h);
        read(&h, "remove mount", &mut texts);

        let gen_ids = doc_generated_ids(&document);
        assert!(texts.len() > 1000, "only {} texts", texts.len());
        for (at, text) in texts {
            typed_seen.extend(TYPED.iter().filter(|name| text.contains(**name)));
            let lower = text.to_lowercase();
            // Any generated id prefix, any generated id of this document (any
            // letter case), or any bare `kind:id` key pattern.
            let hit_prefix = MADE.iter().find(|id| lower.contains(*id)).copied();
            let hit_doc = gen_ids.iter().find(|id| shows_ci(&text, id)).map(String::as_str);
            let hit_key = bare_kind_id(&text);
            if hit_prefix.is_some()
                || hit_doc.is_some()
                || hit_key.is_some()
                || text.contains("· feasible")
                || text.contains("Traverso-mio")
            {
                let why = hit_prefix.or(hit_doc).or(hit_key).unwrap_or("literal");
                raw.insert(format!("{} {at} [{why}]: {}", lang.code(), text.chars().take(160).collect::<String>()));
            }
        }
    }
    assert_eq!(typed_seen.len(), TYPED.len(), "typed names lost: {typed_seen:?}");
    assert!(raw.is_empty(), "{} leaks: {raw:#?}", raw.len());
}
