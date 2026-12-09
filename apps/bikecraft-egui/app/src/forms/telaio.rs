//! Telaio tab: Carro posteriore, Riferimenti, Topologie, Aggiungi tubo, Blocca
//! telaio, Modi di calcolo, Importa geometria, Fonti delle quote (U2c). U3 adds
//! Telai speciali here.

use serde_json::{json, Map, Value};

use super::{no_action, no_instant, Anchor, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, Unit};
use crate::app::BikeCraftApp;
use crate::engine::{self, Engine, REFERENCE_FIELDS};
use crate::forms::{format, unit_text};
use crate::i18n::Lang;

pub const PANELS: &[Panel] = &[
    Panel { cmd: "rear", frame_lock: true, build: rear, apply: apply_fields, instant: no_instant, action: no_action },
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
    f.push(c.geo("bb_width", Unit::Mm).at(Anchor::Point("bb")));
    f.push(c.geo("bb_od", Unit::Mm));
    if c.geometry()["bb_bore"].is_number() {
        f.push(c.geo("bb_bore", Unit::Mm));
    }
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
    if let Some(st) = topo["step_through"].as_object() {
        f.heading(&c.t("topology.preset.stepThrough.label"));
        let n = |k: &str| st.get(k).and_then(Value::as_f64);
        f.push(c.num("step.spacing_diameters", "topology.stepThrough.spacing", Unit::Plain, n("spacing_diameters")));
        f.push(
            c.num("step.head_offset_mm", "topology.stepThrough.headOffset", Unit::Mm, n("head_offset_mm")).at(Anchor::Point("head_bottom")),
        );
        f.push(
            c.num("step.seat_offset_mm", "topology.stepThrough.seatOffset", Unit::Mm, n("seat_offset_mm")).at(Anchor::Point("seat_top")),
        );
    }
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
    f.notes.push(c.t("geometry.lock"));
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
    f.notes.push(c.t("bikegeocalc.intro"));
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
    let (doc, eng) = (d.doc(), d.engine());
    if let Some(preset) = d.get("preset").and_then(Value::as_str) {
        return eng
            .operation(
                "project.special_frame.apply",
                json!({"document": doc, "family": "ordinary", "variant": preset, "change_type": true}),
            )
            .map(Some);
    }
    let mut topo = d.geometry()["topology"].clone();
    for (f, v) in &d.edits {
        if let Some(k) = f.key.strip_prefix("step.") {
            topo["step_through"][k] = v.clone();
        }
    }
    eng.set_fields(doc, d.scene(), &[("topology", topo)], false).map(Some)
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
