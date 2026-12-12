//! Telaio tab: Carro posteriore, Riferimenti, Topologie (with Studio's
//! step-through layout), Aggiungi tubo, Blocca telaio, Modi di calcolo, Importa
//! geometria, Fonti delle quote (U2c); Telai speciali (U3 P1).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde_json::{json, Map, Value};

use super::tubi::{number_field, read_number};
use super::{no_action, no_instant, Anchor, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, Unit};
use crate::app::BikeCraftApp;
use crate::engine::{self, Engine, REFERENCE_FIELDS};
use crate::forms::{format, unit_text};
use crate::i18n::Lang;

pub const PANELS: &[Panel] = &[
    Panel { cmd: "rear", frame_lock: true, build: rear, apply: apply_fields, instant: rear_instant, action: no_action },
    Panel { cmd: "references", frame_lock: false, build: references, apply: apply_none, instant: no_instant, action: no_action },
    Panel { cmd: "topology", frame_lock: true, build: topology, apply: apply_topology, instant: no_instant, action: no_action },
    Panel { cmd: "add_tube", frame_lock: true, build: add_tube, apply: apply_add_tube, instant: no_instant, action: add_tube_action },
    Panel { cmd: "lock", frame_lock: false, build: lock, apply: apply_none, instant: lock_instant, action: no_action },
    Panel { cmd: "solve_modes", frame_lock: true, build: solve_modes, apply: apply_none, instant: solve_modes_instant, action: no_action },
    Panel {
        cmd: "import_geometry",
        frame_lock: true,
        build: import_geometry,
        apply: apply_none,
        instant: no_instant,
        action: import_action,
    },
    Panel { cmd: "sources", frame_lock: false, build: sources, apply: apply_sources, instant: no_instant, action: no_action },
    Panel { cmd: "special", frame_lock: true, build: special, apply: apply_special, instant: no_instant, action: special_action },
];

/// Rows this tab adds to the project tree (none yet: Geometry and Dimensions are built in).
pub fn tree(_: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}

fn rear(c: &Ctx) -> Form {
    let mut f = Form { schematic: true, highlight: vec![("rear_axle", "bb")], ..Default::default() };
    let active = c.active();
    // The paired drivers: only the active one is typed, the others follow.
    for (key, anchor) in [
        ("chainstay", Some(Anchor::Between("rear_axle", "bb"))),
        ("rear_horizontal", None),
        ("rear_wheel_gap", None),
        ("rear_axle_to_seat_tube", None),
        ("bb_drop", Some(Anchor::Point("bb"))),
        ("bb_height", None),
        ("pedal_axle_height", None),
    ] {
        let Some(v) = c.value(key) else { continue };
        let field = c.geo(key, Unit::Mm);
        if active.contains(&key) {
            let field = if let Some(a) = anchor { field.at(a) } else { field };
            f.push(field);
        } else {
            f.info(key, &field.label, c.mm(Some(v)));
        }
    }
    f.heading(&c.t("geometry.group.rear"));
    f.push(c.geo("rear_old", Unit::Mm).at(Anchor::Point("rear_axle")));
    if c.geometry()["rear_tire_width"].is_number() {
        f.push(c.geo("rear_tire_width", Unit::Mm));
    }
    bb_shell(c, &mut f);
    let layout = c.scene()["effective_geometry"]["chainstay_layout"].as_str().unwrap_or("tubular").to_string();
    f.push(c.choice(
        "chainstay_layout",
        "geometry.field.chainstay_layout",
        vec![("tubular".into(), c.t("geometry.tubular")), ("legacy_yoke".into(), c.t("geometry.yoke"))],
        &layout,
    ));
    f.notes.push(c.t("geometry.rearModeHelp"));
    f
}

/// The BB shell (#228): a sourced standard fixes the width and bore, which
/// then show as values; generic and custom shells keep them editable.
fn bb_shell(c: &Ctx, f: &mut Form) {
    let geo = c.geometry();
    let id = geo["bb_standard"].as_str().unwrap_or("generic");
    let table = bikecraft_core::bb_standards()["standards"].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut options = vec![("generic".to_string(), c.t("features.bb.generic"))];
    for s in table {
        let label = if s["kind"] == "eccentric" {
            format!("{} Ø{} × {}", c.t("features.bb.eccentric"), s["bore_mm"], s["width_mm"])
        } else {
            s["label"].as_str().unwrap_or_default().to_string()
        };
        options.push((s["id"].as_str().unwrap_or_default().to_string(), label));
    }
    options.push(("custom".into(), c.t("features.bb.custom")));
    f.push(c.choice("bb_standard", "features.bb.standard", options, id).behaviour(Behaviour::Instant));
    let standard = table.iter().find(|s| s["id"] == id);
    f.push(super::giunzioni::section(c, "bb_shell", None, ['D', 'E']));
    if let Some(s) = standard {
        for key in ["bb_width", "bb_bore"] {
            let field = c.geo(key, Unit::Mm);
            f.info(key, &field.label, c.mm(geo[key].as_f64()));
        }
        let thread = s["thread"]["designation"]
            .as_str()
            .map_or_else(|| c.t(&format!("features.bb.kind.{}", s["kind"].as_str().unwrap_or(""))), str::to_string);
        f.info("bb_thread", &c.t("features.bb.thread"), thread);
    } else {
        f.push(c.geo("bb_width", Unit::Mm).letter('D'));
    }
    f.push(c.geo("bb_od", Unit::Mm).letter('E'));
    if standard.is_none() && geo["bb_bore"].is_number() {
        f.push(c.geo("bb_bore", Unit::Mm));
    }
    if id == "generic" {
        f.notes.push(c.t("features.bb.genericNote"));
    }
}

/// Choosing a BB standard writes it with its width and bore, and a shell
/// outside diameter at least the standard's, in one edit.
fn rear_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    if key != "bb_standard" {
        return Ok(None);
    }
    let d = app.doc();
    let geo = engine::geometry(&d.document);
    let table = bikecraft_core::bb_standards()["standards"].as_array().cloned().unwrap_or_default();
    let mut changes: Vec<(&str, Value)> = vec![("bb_standard", if value == "generic" { Value::Null } else { json!(value) })];
    if let Some(s) = table.iter().find(|s| s["id"] == value) {
        let od = geo["bb_od"].as_f64().unwrap_or(0.0).max(s["od_mm"].as_f64().unwrap_or(0.0));
        changes.extend([("bb_width", s["width_mm"].clone()), ("bb_bore", s["bore_mm"].clone()), ("bb_od", json!(od))]);
    }
    app.engine.set_fields(&d.document, &d.drawing.scene, &changes, false).map(Some)
}

fn reference_choice(c: &Ctx) -> Field {
    c.choice(
        "reference",
        "geometry.reference.entry",
        vec![("ground".into(), c.t("geometry.reference.ground")), ("frame".into(), c.t("geometry.reference.frame"))],
        if c.frame() { "frame" } else { "ground" },
    )
    .behaviour(Behaviour::Instant)
}

fn references(c: &Ctx) -> Form {
    let mut f = Form::default();
    f.push(reference_choice(c).hint(c.t("geometry.reference.note")));
    f.heading(&format!(
        "{} · {} / {}",
        c.t("geometry.reference.measure"),
        c.t("geometry.reference.frame"),
        c.t("geometry.reference.ground")
    ));
    let d = &c.app.doc().drawing;
    for key in REFERENCE_FIELDS {
        let (Some(frame), Some(ground)) = (Engine::field_value(d, key, true), Engine::field_value(d, key, false)) else { continue };
        let unit = if key.ends_with("_angle") { Unit::Deg } else { Unit::Mm };
        let text = format!("{} / {} {}", format(c.units, unit, frame), format(c.units, unit, ground), unit_text(c.units, unit));
        f.info(key, &c.t(&format!("geometry.field.{key}")), text);
    }
    f.notes.push(c.t("geometry.reference.help"));
    f
}

/// The topology preset a document matches (Studio's `topology-presets.js`).
fn current_preset(topology: &Value) -> &'static str {
    if topology.is_null() || topology.as_object().is_some_and(|o| o.is_empty()) {
        return "diamond";
    }
    if topology["step_through"].is_object() {
        return "step-through";
    }
    match (topology["omit_top_tube"] == true, topology["omit_down_tube"] == true) {
        (true, true) => "branched",
        (true, false) => "mixte",
        _ if topology["extra_tubes"].as_array().is_none_or(|t| t.is_empty()) => "diamond",
        _ => "",
    }
}

fn preset_key(id: &str) -> &'static str {
    match id {
        "step-through" => "stepThrough",
        "mixte" => "mixte",
        "branched" => "branched",
        _ => "diamond",
    }
}

fn topology(c: &Ctx) -> Form {
    let mut f = Form { schematic: true, ..Default::default() };
    let g = c.scene()["ground_controls"].clone();
    f.info("reach", &c.t("geometry.field.reach"), c.mm(g["reach"].as_f64()));
    f.info("stack", &c.t("geometry.field.stack"), c.mm(g["stack"].as_f64()));
    let topo = &c.geometry()["topology"];
    let current = current_preset(topo);
    let options: Vec<(String, String)> = ["diamond", "step-through", "mixte", "branched"]
        .iter()
        .map(|id| (id.to_string(), c.t(&format!("topology.preset.{}.label", preset_key(id)))))
        .collect();
    let chosen = c.sel("preset", if current.is_empty() { "diamond" } else { current });
    f.push(
        c.choice("preset", "topology.preset.group", options, current)
            .hint(c.t(&format!("topology.preset.{}.description", preset_key(&chosen)))),
    );
    step_through(c, &mut f);
    if current.is_empty() {
        f.notes.push(c.t("topology.configure"));
    } else {
        f.notes.push(format!("{}: {}", c.t("topology.preset.current"), c.t(&format!("topology.preset.{}.label", preset_key(current)))));
    }
    f
}

fn hosts(c: &Ctx, own: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = ["seat_tube", "down_tube", "head_tube", "top_tube", "bb_shell", "rear_axle"]
        .iter()
        .map(|h| (h.to_string(), crate::workspace::part_label(c.lang, h)))
        .collect();
    for t in c.geometry()["topology"]["extra_tubes"].as_array().into_iter().flatten() {
        if let Some(id) = t["id"].as_str().filter(|id| *id != own) {
            out.push((id.to_string(), id.to_string()));
        }
    }
    out
}

fn add_tube(c: &Ctx) -> Form {
    let mut f = Form::default();
    let topo = &c.geometry()["topology"];
    f.push(c.check("omit_top_tube", "topology.omit", topo["omit_top_tube"] == true));
    f.push(c.check("omit_down_tube", "topology.omitDown", topo["omit_down_tube"] == true));
    for (i, t) in topo["extra_tubes"].as_array().into_iter().flatten().enumerate() {
        let id = t["id"].as_str().unwrap_or("");
        f.heading(id);
        let host = |end: &str| t[end]["tube"].as_str().unwrap_or("").to_string();
        f.push(c.choice(&format!("x{i}.start"), "topology.startAnchor", hosts(c, id), &host("start")));
        f.push(c.num(&format!("x{i}.start_fraction"), "topology.startPosition", Unit::Pct, t["start"]["fraction"].as_f64()));
        f.push(c.choice(&format!("x{i}.end"), "topology.endAnchor", hosts(c, id), &host("end")));
        f.push(c.num(&format!("x{i}.end_fraction"), "topology.endPosition", Unit::Pct, t["end"]["fraction"].as_f64()));
        f.push(c.num(&format!("x{i}.diameter_mm"), "tube.diameter", Unit::Mm, t["diameter_mm"].as_f64()));
        f.push(c.num(&format!("x{i}.wall_mm"), "tube.wall", Unit::Mm, t["wall_mm"].as_f64()));
        f.push(Field::new(format!("remove:{i}"), c.t("topology.remove"), Kind::Button, ""));
    }
    f.push(Field::new("add", c.t("topology.add"), Kind::Button, ""));
    f
}

/// The fields a lock can hold (numeric frame inputs of the geometry panel).
pub const LOCKABLE: &[&str] =
    &["reach", "stack", "head_angle", "seat_angle", "head_length", "seat_length", "chainstay", "bb_drop", "rear_old", "bb_width"];

fn lock(c: &Ctx) -> Form {
    let mut f = Form::default();
    f.push(c.check("frame_locked", "inspector.lock", c.locked()).behaviour(Behaviour::Instant));
    f.heading(&c.t("geometry.locked"));
    let locked: Vec<&str> = c.scene()["constraints"]["locked_fields"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    for key in LOCKABLE {
        f.push(
            c.check(&format!("lock:{key}"), &format!("geometry.field.{key}"), locked.contains(key))
                .behaviour(Behaviour::Instant)
                .enabled(!c.locked()),
        );
    }
    f.notes.push(c.t("geometry.lockFormHelp"));
    f
}

fn solve_modes(c: &Ctx) -> Form {
    let mut f = Form::default();
    let k = &c.scene()["constraints"];
    let controls = &c.scene()["controls"];
    let opts = |list: &[(&str, &str)]| -> Vec<(String, String)> { list.iter().map(|(v, l)| (v.to_string(), c.t(l))).collect() };
    let mut modes = vec![
        ("reach_stack", "geometry.mode.reach_stack"),
        ("effective_top_tube_stack", "geometry.mode.effective_top_tube_stack"),
        ("effective_top_tube_angle", "geometry.mode.effective_top_tube_angle"),
        ("front_center_head_length", "geometry.mode.front_center_head_length"),
    ];
    // Cockpit modes need a rider set-up (their controls exist only then).
    for (m, key) in [("handlebar_xy", "handlebar_x"), ("handlebar_distances", "bb_to_handlebar"), ("hand_polar", "bb_to_hands")] {
        if c.scene()["ground_controls"][key].is_number() || controls[key].is_number() {
            modes.push((m, Box::leak(format!("geometry.mode.{m}").into_boxed_str())));
        }
    }
    let mode = k["mode"].as_str().unwrap_or("reach_stack");
    f.push(
        c.choice("mode", "geometry.frontMode", opts(&modes), mode)
            .behaviour(Behaviour::Instant)
            .hint(c.t(&format!("geometry.modeHelp.{mode}"))),
    );
    let mut rear = vec![("chainstay", "metrics.chainstay"), ("rear_horizontal", "metrics.rearHorizontal")];
    if controls["rear_wheel_gap"].as_f64().is_some_and(f64::is_finite) {
        rear.push(("rear_wheel_gap", "geometry.field.rear_wheel_gap"));
    }
    if controls["rear_axle_to_seat_tube"].as_f64().is_some_and(f64::is_finite) {
        rear.extend([("rear_axle_seat_direct", "geometry.axleSeatDirect"), ("rear_axle_seat_horizontal", "geometry.axleSeatHorizontal")]);
    }
    f.push(
        c.choice("rear_mode", "geometry.rearMode", opts(&rear), k["rear_mode"].as_str().unwrap_or("chainstay"))
            .behaviour(Behaviour::Instant)
            .hint(c.t("geometry.rearModeHelp")),
    );
    let mut bb = vec![("bb_drop", "geometry.field.bb_drop"), ("bb_height", "geometry.groundHeight")];
    if c.scene()["ground_controls"]["pedal_axle_height"].is_number() {
        bb.push(("pedal_axle_height", "geometry.pedalLowest"));
    }
    f.push(
        c.choice("bb_mode", "geometry.bbMode", opts(&bb), k["bb_mode"].as_str().unwrap_or("bb_drop"))
            .behaviour(Behaviour::Instant)
            .hint(c.t("geometry.bbModeHelp")),
    );
    if c.locked() {
        for field in &mut f.fields {
            field.enabled = false;
        }
    }
    f
}

fn import_geometry(c: &Ctx) -> Form {
    let mut f = Form::default();
    f.push(Field::new("file", c.t("bikegeocalc.file"), Kind::Button, ""));
    f.push(Field::new("link", c.t("bikegeocalc.link"), Kind::Button, ""));
    // CSV tables with a mapping preset and explicit units (docs/IMPORT_PRESETS.md).
    f.heading(&c.t("import.csv"));
    f.push(Field::new("csv", c.t("import_csv").trim_end_matches('…'), Kind::Button, ""));
    f.notes.push(c.t("import.csvIntro"));
    f
}

const BASES: &[&str] = &["assumed", "declared", "measured", "imported", "catalog"];

fn sources(c: &Ctx) -> Form {
    let mut f = Form::default();
    let evidence = &c.app.doc().document.get("frame").unwrap_or(&c.app.doc().document)["evidence"];
    let g = c.geometry();
    // Studio lists the frame's numeric fields that have evidence and a label.
    let keys: Vec<String> = g
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, v)| v.is_number() && evidence[k.as_str()].is_object() && Lang::It.has(&format!("geometry.field.{k}")))
        .map(|(k, _)| k.clone())
        .collect();
    if keys.is_empty() {
        f.notes.push(c.t("frameEvidence.title"));
        return f;
    }
    let label = |k: &str| c.t(&format!("geometry.field.{k}"));
    let field = c.sel("field", &keys[0]);
    let field = if keys.contains(&field) { field } else { keys[0].clone() };
    f.push(
        c.choice("field", "frameEvidence.field", keys.iter().map(|k| (k.clone(), label(k))).collect(), &field)
            .behaviour(Behaviour::Selector),
    );
    let e = &evidence[field.as_str()];
    f.push(c.choice(
        "basis",
        "frameEvidence.basis",
        BASES.iter().map(|b| (b.to_string(), c.t(&format!("comparison.evidenceBasis.{b}")))).collect(),
        e["basis"].as_str().unwrap_or("declared"),
    ));
    f.push(Field::new("reference", c.t("frameEvidence.reference"), Kind::Text, e["reference"].as_str().unwrap_or("")));
    f.push(Field::new("note", c.t("frameEvidence.note"), Kind::Text, e["note"].as_str().unwrap_or("")));
    f
}

// ----- applying ----------------------------------------------------------------------------

fn apply_none(_: &Draft) -> Outcome {
    Ok(None)
}

/// Geometry fields straight to `project.geometry`, in the panel's reference.
fn apply_fields(d: &Draft) -> Outcome {
    d.engine().set_fields(d.doc(), d.scene(), &d.pairs(), d.app.reference_frame).map(Some)
}

fn apply_topology(d: &Draft) -> Outcome {
    if let Some(preset) = d.get("preset").and_then(Value::as_str) {
        return d
            .engine()
            .operation(
                "project.special_frame.apply",
                json!({"document": d.doc(), "family": "ordinary", "variant": preset, "change_type": true}),
            )
            .map(Some);
    }
    if d.touched("st.") {
        return apply_step_through(d);
    }
    Ok(None)
}

fn apply_add_tube(d: &Draft) -> Outcome {
    let mut topo = d.geometry()["topology"].clone();
    if !topo.is_object() {
        topo = json!({});
    }
    for (f, v) in &d.edits {
        match f.key.as_str() {
            "omit_top_tube" | "omit_down_tube" => topo[f.key.as_str()] = v.clone(),
            key => {
                let Some((i, k)) = key.strip_prefix('x').and_then(|r| r.split_once('.')) else { continue };
                let Ok(i) = i.parse::<usize>() else { continue };
                let t = &mut topo["extra_tubes"][i];
                match k {
                    "start" | "end" => t[k]["tube"] = v.clone(),
                    "start_fraction" => t["start"]["fraction"] = v.clone(),
                    "end_fraction" => t["end"]["fraction"] = v.clone(),
                    _ => t[k] = v.clone(),
                }
            }
        }
    }
    d.engine().set_fields(d.doc(), d.scene(), &[("topology", tidy_topology(topo))], false).map(Some)
}

fn apply_sources(d: &Draft) -> Outcome {
    let field = d.sel.get("field").cloned().or_else(|| d.text("field")).unwrap_or_default();
    let reference = d.text("reference").unwrap_or_default();
    let note = d.text("note").unwrap_or_default();
    let basis = d.text("basis").unwrap_or_else(|| "declared".into());
    if reference.is_empty() && matches!(basis.as_str(), "measured" | "imported" | "catalog") {
        return Err(d.app.lang().t("frameEvidence.referenceRequired").to_string());
    }
    let entry = json!({
        "basis": basis,
        "reference": if reference.is_empty() { Value::Null } else { json!(reference) },
        "note": note,
    });
    let mut changes = Map::new();
    changes.insert(field, entry);
    d.engine().operation("project.evidence", json!({"document": d.doc(), "changes": changes})).map(Some)
}

/// A topology with nothing left in it is no topology (Studio sends `null`).
fn tidy_topology(mut topo: Value) -> Value {
    if let Some(o) = topo.as_object_mut() {
        if o.get("extra_tubes").and_then(Value::as_array).is_some_and(|t| t.is_empty()) {
            o.remove("extra_tubes");
        }
        o.retain(|_, v| *v != Value::Bool(false));
        if o.is_empty() {
            return Value::Null;
        }
    }
    topo
}

fn solve_modes_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    if !matches!(key, "mode" | "rear_mode" | "bb_mode") {
        return Ok(None);
    }
    app.engine.set_constraints(&app.doc().document, json!({ key: value })).map(Some)
}

fn lock_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    let d = app.doc();
    let (doc, scene, eng) = (&d.document, &d.drawing.scene, &app.engine);
    if key == "frame_locked" {
        return eng.set_constraints(doc, json!({"frame_locked": value == "true"})).map(Some);
    }
    let Some(field) = key.strip_prefix("lock:") else { return Ok(None) };
    let mut locked: Vec<Value> = scene["constraints"]["locked_fields"].as_array().cloned().unwrap_or_default();
    locked.retain(|f| f != field);
    if value == "true" {
        locked.push(json!(field));
    }
    eng.set_constraints(doc, json!({"locked_fields": locked})).map(Some)
}

fn import_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    match key {
        "file" => app.send(crate::io::Action::ImportBikegeocalc),
        "link" => app.link_dialog = Some(String::new()),
        "csv" => app.send(crate::io::Action::ImportCsv),
        _ => {}
    }
    Ok(None)
}

fn add_tube_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let d = app.doc();
    let (doc, scene, eng) = (&d.document, &d.drawing.scene, &app.engine);
    let g = engine::geometry(doc);
    if key == "add" {
        let mut topo = if g["topology"].is_object() { g["topology"].clone() } else { json!({}) };
        let mut tubes = topo["extra_tubes"].as_array().cloned().unwrap_or_default();
        let mut n = tubes.len() + 1;
        while tubes.iter().any(|t| t["id"] == format!("aggiuntivo-{n}")) {
            n += 1;
        }
        let end = if topo["omit_down_tube"] == true { "head_tube" } else { "down_tube" };
        tubes.push(json!({"id": format!("aggiuntivo-{n}"), "start": {"tube": "seat_tube", "fraction": 0.48},
            "end": {"tube": end, "fraction": 0.72}, "diameter_mm": 28.6, "wall_mm": 1.0}));
        topo["extra_tubes"] = json!(tubes);
        return eng.set_fields(doc, scene, &[("topology", topo)], false).map(Some);
    }
    let Some(i) = key.strip_prefix("remove:").and_then(|i| i.parse::<usize>().ok()) else { return Ok(None) };
    let mut topo = g["topology"].clone();
    if let Some(t) = topo["extra_tubes"].as_array_mut() {
        if i < t.len() {
            t.remove(i);
        }
    }
    eng.set_fields(doc, scene, &[("topology", tidy_topology(topo))], false).map(Some)
}

// ----- Topologie: Studio's step-through layout (`step-through.js`) ------------------------------

const BRIDGE_ID: &str = "step-through-bridge";

/// The form is shown for an ordinary frame with a step-through or a legacy
/// open front (Studio's `bindStepThrough().sync`).
fn step_through_shown(c: &Ctx) -> bool {
    let frame = engine::frame(&c.app.doc().document);
    let g = c.geometry();
    let topo = &g["topology"];
    let ordinary = topo.is_object()
        && frame["special_frame"].is_null()
        && g["front_cargo"].is_null()
        && g["tandem_variant"].is_null()
        && topo["omit_down_tube"] != true
        && topo["omit_seat_tube"] != true;
    let legacy = topo["omit_top_tube"] == true
        && !topo["extra_tubes"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|t| t["start"]["tube"] == "rear_axle" || t["end"]["tube"] == "rear_axle");
    ordinary && (topo["step_through"].is_object() || legacy)
}

fn step_through(c: &Ctx, f: &mut Form) {
    if !step_through_shown(c) {
        return;
    }
    let topo = &c.geometry()["topology"];
    let layout = &topo["step_through"];
    let bridge = topo["extra_tubes"].as_array().into_iter().flatten().find(|t| t["id"] == BRIDGE_ID);
    let n = |v: Option<f64>, d: f64| Some(v.unwrap_or(d));
    f.heading(&c.t("stepThrough.layout"));
    f.push(c.check("st.single", "stepThrough.single", topo["omit_top_tube"] == true));
    f.push(
        number_field(c, "st.spacing", &c.t("stepThrough.spacing"), Unit::Plain, n(layout["spacing_diameters"].as_f64(), 1.5))
            .hint(c.t("stepThrough.help")),
    );
    f.push(
        number_field(c, "st.head", &c.t("stepThrough.head"), Unit::Mm, n(layout["head_offset_mm"].as_f64(), 0.0))
            .at(Anchor::Point("head_bottom")),
    );
    f.push(
        number_field(c, "st.seat", &c.t("stepThrough.seat"), Unit::Mm, n(layout["seat_offset_mm"].as_f64(), 0.0))
            .at(Anchor::Point("seat_top")),
    );
    f.push(c.check("st.bridge", "stepThrough.bridge", bridge.is_some()));
    let b = |k: &str| bridge.and_then(|b| b[k].as_f64());
    let fr = |end: &str| bridge.and_then(|b| b[end]["fraction"].as_f64());
    f.push(number_field(c, "st.upper", &c.t("stepThrough.upper"), Unit::Pct, n(fr("start"), 0.5)));
    f.push(number_field(c, "st.lower", &c.t("stepThrough.lower"), Unit::Pct, n(fr("end"), 0.55)));
    f.push(number_field(c, "st.diameter", &c.t("stepThrough.diameter"), Unit::Mm, n(b("diameter_mm"), 16.0)));
    f.push(number_field(c, "st.wall", &c.t("stepThrough.wall"), Unit::Mm, n(b("wall_mm"), 1.0)));
}

/// Studio's step-through submit: the topology with the open front, the layout
/// and the optional bridge, as one `project.geometry` edit.
fn apply_step_through(d: &Draft) -> Outcome {
    let lang = d.app.lang();
    let topo = d.geometry()["topology"].clone();
    let layout = &topo["step_through"];
    let current = topo["extra_tubes"].as_array().into_iter().flatten().find(|t| t["id"] == BRIDGE_ID).cloned();
    let single = d.text("st.single").as_deref() == Some("true");
    let bridge = d.text("st.bridge").as_deref() == Some("true");
    let spacing = read_number(d, "st.spacing", Some(layout["spacing_diameters"].as_f64().unwrap_or(1.5)), (0.1, 10.0))?;
    let head = read_number(d, "st.head", Some(layout["head_offset_mm"].as_f64().unwrap_or(0.0)), (-500.0, 500.0))?;
    let seat = read_number(d, "st.seat", Some(layout["seat_offset_mm"].as_f64().unwrap_or(0.0)), (-500.0, 500.0))?;
    let mut extra: Vec<Value> = topo["extra_tubes"].as_array().into_iter().flatten().filter(|t| t["id"] != BRIDGE_ID).cloned().collect();
    if !single && bridge {
        let fr = |end: &str| current.as_ref().and_then(|b| b[end]["fraction"].as_f64());
        let upper = read_number(d, "st.upper", Some(fr("start").unwrap_or(0.5)), (0.0, 1.0))?;
        let lower = read_number(d, "st.lower", Some(fr("end").unwrap_or(0.55)), (0.0, 1.0))?;
        let diameter =
            read_number(d, "st.diameter", Some(current.as_ref().and_then(|b| b["diameter_mm"].as_f64()).unwrap_or(16.0)), (6.0, 90.0))?;
        let wall = read_number(d, "st.wall", Some(current.as_ref().and_then(|b| b["wall_mm"].as_f64()).unwrap_or(1.0)), (0.2, 5.0))?;
        if 2.0 * wall >= diameter {
            return Err(lang.t("topology.invalidWall").into());
        }
        let mut tube = current.clone().unwrap_or_else(|| json!({}));
        tube["id"] = json!(BRIDGE_ID);
        let mut start = current.as_ref().map_or(json!({}), |b| b["start"].clone());
        start["tube"] = json!("top_tube");
        start["fraction"] = json!(upper);
        let mut end = current.as_ref().map_or(json!({}), |b| b["end"].clone());
        end["tube"] = json!("down_tube");
        end["fraction"] = json!(lower);
        tube["start"] = start;
        tube["end"] = end;
        tube["diameter_mm"] = json!(diameter);
        tube["wall_mm"] = json!(wall);
        extra.push(tube);
    }
    let mut next = if topo.is_object() { topo.clone() } else { json!({}) };
    next["omit_top_tube"] = json!(single);
    next["extra_tubes"] = json!(extra);
    next["step_through"] = json!({"spacing_diameters": spacing, "head_offset_mm": head, "seat_offset_mm": seat});
    d.engine().set_fields(d.doc(), d.scene(), &[("topology", next)], false).map(Some).map_err(|e| {
        if e.contains("Step-through joints must lie") {
            lang.t("stepThrough.invalid").to_string()
        } else {
            e
        }
    })
}

// ----- Telai speciali (`special-frames.js`) -----------------------------------------------------

/// `project.special_frame.catalog`: the families, their variants and launch fields.
fn catalog() -> &'static Value {
    static CATALOG: OnceLock<Value> = OnceLock::new();
    CATALOG.get_or_init(bikecraft_core::special_frames::catalog)
}

fn families() -> Vec<&'static Value> {
    catalog()["families"].as_array().map(|a| a.iter().collect()).unwrap_or_default()
}

fn family_def(id: &str) -> Option<&'static Value> {
    families().into_iter().find(|f| f["id"] == id)
}

/// Studio's cargo bounds (`front-cargo.js`): deck length, deck height, front BSD, head angle.
fn cargo_bounds(family: &str) -> [(&'static str, (f64, f64)); 4] {
    [
        ("deck_length_mm", (450.0, 1050.0)),
        ("deck_height_mm", if family == "wheel_deck" { (555.0, 720.0) } else { (210.0, 390.0) }),
        ("front_bsd", (349.0, 451.0)),
        ("head_angle", (65.0, 79.0)),
    ]
}

fn field_unit(key: &str) -> Unit {
    if key.ends_with("_deg") || key == "head_angle" {
        Unit::Deg
    } else if key.ends_with("_mm") {
        Unit::Mm
    } else {
        Unit::Plain
    }
}

/// The special family the project already is, and its configuration.
fn current_special(c: &Ctx) -> (Option<String>, Value) {
    let frame = engine::frame(&c.app.doc().document);
    let g = c.geometry();
    if let Some(family) = frame["special_frame"]["family"].as_str() {
        return (Some(family.to_string()), frame["special_frame"]["configuration"].clone());
    }
    if g["tandem_variant"].is_string() {
        return (Some("tandem".into()), Value::Null);
    }
    if let Some(family) = g["front_cargo"]["family"].as_str() {
        return (Some(family.to_string()), g["front_cargo"]["inputs"].clone());
    }
    if g["longtail"].is_object() {
        return (Some("longtail".into()), g["longtail"].clone());
    }
    (None, Value::Null)
}

fn special(c: &Ctx) -> Form {
    let mut f = Form::default();
    let (current, config) = current_special(c);
    let chosen = c.sel("family", current.as_deref().unwrap_or("tandem"));
    let options =
        families().iter().map(|fam| (fam["id"].as_str().unwrap_or("").to_string(), c.t(fam["label_key"].as_str().unwrap_or("")))).collect();
    f.push(c.choice("family", "special.catalog.title", options, &chosen).behaviour(Behaviour::Selector).hint(c.t("frame.typeHelp")));
    let Some(fam) = family_def(&chosen) else { return f };
    if let Some(desc) = fam["description_key"].as_str() {
        f.notes.push(c.t(desc));
    }
    if fam["apply"] != true {
        // Study-only families open their own study.
        match chosen.as_str() {
            "beam" => f.push(Field::new("study:beam", c.t("beam.open"), Kind::Button, "")),
            "power_unit" => f.push(Field::new("study:power_unit", c.t("special.power.open"), Kind::Button, "")),
            _ => {}
        }
        return f;
    }
    let same = current.as_deref() == Some(chosen.as_str());
    let variants: Vec<(String, String)> = fam["variants"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|id| {
            let label =
                catalog()["variants"].as_array().into_iter().flatten().find(|v| v["id"] == id).and_then(|v| v["label_key"].as_str());
            (id.to_string(), c.t(label.unwrap_or("special.catalog.studyOnly")))
        })
        .collect();
    let frame = engine::frame(&c.app.doc().document);
    let variant = frame["special_frame"]["variant"].as_str().filter(|_| same).or(fam["default_variant"].as_str()).unwrap_or("diamond");
    f.push(c.choice("variant", "topology.preset.group", variants, variant).hint(c.t("special.catalog.variantHelp")));
    if let Some(fields) = fam["launch_fields"].as_array().filter(|a| !a.is_empty()) {
        for field in fields {
            let key = field["key"].as_str().unwrap_or("");
            let v = config[key].as_f64().filter(|_| same).or(field["default"].as_f64());
            f.push(number_field(c, &format!("cfg.{key}"), &c.t(field["label_key"].as_str().unwrap_or("")), field_unit(key), v));
        }
    }
    if let Some(presets) = fam["cargo_presets"].as_array().filter(|a| !a.is_empty()) {
        let options: Vec<(String, String)> = presets
            .iter()
            .enumerate()
            .map(|(i, p)| (i.to_string(), c.t(p["label_key"].as_str().unwrap_or("cargo.preset.standard"))))
            .collect();
        let chosen_preset = c.sel("cargo", "0");
        let from_doc = same && !c.sel.contains_key("cargo");
        f.push(c.choice("cargo", "cargo.preset", options, &chosen_preset).behaviour(Behaviour::Selector));
        let inputs = &presets[chosen_preset.parse::<usize>().unwrap_or(0).min(presets.len() - 1)]["inputs"];
        for (key, _) in cargo_bounds(&chosen) {
            let v = config[key].as_f64().filter(|_| from_doc).or(inputs[key].as_f64());
            f.push(number_field(c, &format!("cfg.{key}"), &c.t(&format!("cargo.field.{key}")), field_unit(key), v));
        }
    }
    let label = if fam["launch_fields"].as_array().is_some_and(|a| !a.is_empty()) || fam["cargo_presets"].is_array() {
        "special.catalog.applyConfiguration"
    } else {
        "special.catalog.apply"
    };
    f.push(Field::new("apply_special", c.t(label), Kind::Button, ""));
    f.notes.push(c.t("special.catalog.replace"));
    if current.is_some() {
        f.notes.push(c.t("special.catalog.active"));
    }
    f
}

/// Typed values of a panel: the form with its draft texts.
struct Typed<'a> {
    form: &'a Form,
    texts: BTreeMap<String, String>,
    app: &'a BikeCraftApp,
}

impl Typed<'_> {
    fn text(&self, key: &str) -> Option<String> {
        self.texts.get(key).cloned()
    }
    /// A number in model units: the field's exact value when untouched, else the
    /// parsed text, inside Studio's closed input range.
    fn num(&self, key: &str, exact: Option<f64>, range: (f64, f64)) -> Result<f64, String> {
        let lang = self.app.lang();
        let units = self.app.settings.units;
        let f = self.form.field(key).ok_or_else(|| key.to_string())?;
        let unit = f.unit().unwrap_or(Unit::Plain);
        let text = self.text(key).unwrap_or_default();
        let v = match exact {
            Some(v) if text == f.value.trim() => v,
            _ => crate::forms::parse(units, unit, &text).ok_or_else(|| lang.f("field_invalid", &[("field", &f.label), ("text", &text)]))?,
        };
        if v < range.0 - 1e-9 || v > range.1 + 1e-9 {
            let u = unit_text(units, unit);
            let (a, b) = (format!("{}{u}", format(units, unit, range.0)), format!("{}{u}", format(units, unit, range.1)));
            return Err(lang.f("geometry.range.closed", &[("field", &f.label), ("min", &a), ("max", &b)]));
        }
        Ok(v)
    }
}

/// The payload Studio's `changeFrameType` sends for the chosen family:
/// `{document, family, variant, configuration, change_type: true}`.
fn special_payload(app: &BikeCraftApp, sel: &BTreeMap<String, String>, typed: &Typed) -> Result<Value, String> {
    let c = Ctx { lang: app.lang(), units: app.settings.units, app, sel };
    let (current, config) = current_special(&c);
    let family = typed.text("family").unwrap_or_else(|| c.sel("family", current.as_deref().unwrap_or("tandem")));
    let fam = family_def(&family).ok_or("family")?;
    if fam["apply"] != true {
        return Err(c.t(fam["description_key"].as_str().unwrap_or("special.catalog.studyOnly")));
    }
    let same = current.as_deref() == Some(family.as_str());
    let variant = typed.text("variant").unwrap_or_else(|| fam["default_variant"].as_str().unwrap_or("diamond").to_string());
    let mut configuration = Map::new();
    for field in fam["launch_fields"].as_array().into_iter().flatten() {
        let key = field["key"].as_str().unwrap_or("");
        let range = (field["min"].as_f64().unwrap_or(f64::MIN), field["max"].as_f64().unwrap_or(f64::MAX));
        let exact = config[key].as_f64().filter(|_| same).or(field["default"].as_f64());
        configuration.insert(key.to_string(), json!(typed.num(&format!("cfg.{key}"), exact, range)?));
    }
    if let Some(presets) = fam["cargo_presets"].as_array().filter(|a| !a.is_empty()) {
        let chosen = sel.get("cargo").and_then(|s| s.parse::<usize>().ok()).unwrap_or(0).min(presets.len() - 1);
        let from_doc = same && !sel.contains_key("cargo");
        for (key, range) in cargo_bounds(&family) {
            let exact = config[key].as_f64().filter(|_| from_doc).or(presets[chosen]["inputs"][key].as_f64());
            configuration.insert(key.to_string(), json!(typed.num(&format!("cfg.{key}"), exact, range)?));
        }
    }
    let mut payload = json!({"document": app.doc().document, "family": family, "variant": variant, "change_type": true});
    if !configuration.is_empty() {
        payload["configuration"] = Value::Object(configuration);
    }
    Ok(payload)
}

/// The core's refusals of a special frame, in Studio's words.
fn special_error(lang: Lang, message: String) -> String {
    match message.as_str() {
        "Unlock the frame and its dimensions before applying a special frame" => lang.t("special.catalog.locked").into(),
        "Special frame replacement requires a frame document, not an assembly" => lang.t("special.catalog.assembly").into(),
        // Studio's longtail wording (`longtail.js`); the cargo dialog shows other core messages as they are.
        m if m.contains("behind the rear axle") => lang.t("longtail.error.deckBehind").into(),
        _ => message,
    }
}

fn run_special(app: &BikeCraftApp, sel: &BTreeMap<String, String>, typed: &Typed) -> Outcome {
    let payload = special_payload(app, sel, typed)?;
    app.engine.operation("project.special_frame.apply", payload).map(Some).map_err(|e| special_error(app.lang(), e))
}

fn apply_special(d: &Draft) -> Outcome {
    let texts = d.form.fields.iter().zip(d.draft).map(|(f, t)| (f.key.clone(), t.trim().to_string())).collect();
    run_special(d.app, d.sel, &Typed { form: d.form, texts, app: d.app })
}

fn special_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if let Some(study) = key.strip_prefix("study:") {
        if let Some(cmd) = crate::commands::find(study) {
            app.open_command(cmd.id);
        }
        return Ok(None);
    }
    if key != "apply_special" {
        return Ok(None);
    }
    let Some(form) = app.form() else { return Ok(None) };
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    let texts = super::tubi::typed(app);
    run_special(app, &sel, &Typed { form: &form, texts, app })
}
