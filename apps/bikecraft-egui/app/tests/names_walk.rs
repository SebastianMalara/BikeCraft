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

/// One of each id the app makes for the things a person adds.
const MADE: [&str; 11] =
    ["attacco-", "guida-", "percorso-", "aggiuntivo-", "decal-", "vent-", "drain-", "top_head", "_boss_", "_linked", "extra_tube_"];
/// What the person typed: a mount, a line and a tube.
const TYPED: [&str; 3] = ["portaborraccia-mia", "linea-mia", "traverso-mio"];

type Screen = egui_kittest::Harness<'static, Option<BikeCraftApp>>;

fn screen(lang: Lang, document: Value) -> Screen {
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1650., 962.)).build_ui_state(
        move |ui, app: &mut Option<BikeCraftApp>| {
            app.get_or_insert_with(|| {
                let mut app = BikeCraftApp::new(ui.ctx(), Settings { lang, ..Settings::default() }, false);
                let opened = app.load(document.clone(), None, "opened", true);
                assert!(opened, "the fixture opens: {:?}", app.toasts.iter().map(|t| &t.text).collect::<Vec<_>>());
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

/// Adds a boss mount, a shifter pair, a port, the vents and a cable line with
/// the panels' own buttons, reading each notice on the way.
fn add_each_kind(h: &mut Screen, out: &mut Vec<(String, String)>) {
    for preset in ["bottle-bosses-m5-64", "down-tube-shifters", "port-entry-down-tube"] {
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
            Kind::Choice(options) | Kind::Chips(options) => options.iter().for_each(|(_, label)| add(label)),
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

/// The fixture with a tube of the app's, one the person named and a gusset.
fn start() -> Value {
    let mut document: Value = serde_json::from_str(include_str!("../../../../examples/albarda-custom-m.json")).unwrap();
    let tube = |id: &str, a: f64, b: f64| {
        json!({"id":id,"start":{"tube":"seat_tube","fraction":a},"end":{"tube":"down_tube","fraction":b},
            "diameter_mm":25.0,"wall_mm":1.0})
    };
    document["geometry"]["topology"] = json!({"extra_tubes":[tube("aggiuntivo-1", 0.6, 0.5), tube("traverso-mio", 0.3, 0.75)]});
    document["geometry"]["gussets"] = json!([{"id":"top_head","joint":"top_head","form":"plate",
        "length_mm":60.0,"height_mm":40.0,"thickness_mm":2.0,"outline":"triangle"}]);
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

        let mut h = screen(lang, document.clone());
        read(&h, "opened", &mut texts);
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
        for joint in &joints {
            let request = json!({"contract_version":1,"operation":"frame.miter",
                "payload":{"document":document,"joint":joint,"template_language":lang.code()}});
            let Ok(report) = bikecraft_core::execute_typed(&request, engine.resources()) else { continue };
            let Some(svg) = report["template_svg"].as_str() else { continue };
            printed += 1;
            texts.extend(svg.split('>').filter_map(|part| part.split('<').next()).map(|t| (format!("pack {joint}"), t.to_owned())));
        }
        assert!(printed > 10, "{printed} pages of {joints:?}");
        // The gusset's flat pattern.
        let request = json!({"contract_version":1,"operation":"frame.miter",
            "payload":{"document":document,"joint":"gusset:top_head","template_language":lang.code()}});
        let report = bikecraft_core::execute_typed(&request, engine.resources()).expect("the gusset develops");
        let svg = report["template_svg"].as_str().unwrap();
        texts.extend(svg.split('>').filter_map(|part| part.split('<').next()).map(|t| ("gusset sheet".into(), t.to_owned())));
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

        assert!(texts.len() > 1000, "only {} texts", texts.len());
        for (at, text) in texts {
            typed_seen.extend(TYPED.iter().filter(|name| text.contains(**name)));
            // A document or command id in a saved field is data, not a label.
            if MADE.iter().any(|id| text.contains(id)) || text.contains("· feasible") || text.contains("Traverso-mio") {
                raw.insert(format!("{} {at}: {}", lang.code(), text.chars().take(160).collect::<String>()));
            }
        }
    }
    assert_eq!(typed_seen.len(), TYPED.len(), "typed names lost: {typed_seen:?}");
    assert!(raw.is_empty(), "{} leaks: {raw:#?}", raw.len());
}
