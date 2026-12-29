//! Telaio tab: Carro posteriore, Riferimenti, Topologie (with Studio's
//! step-through layout), Aggiungi tubo, Blocca telaio, Modi di calcolo, Importa
//! geometria, Fonti delle quote (U2c); Telai speciali (U3 P1).

use bikecraft_core::FamilyTubes;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde_json::{json, Map, Value};

use super::tubi::{number_field, read_number};
use super::{no_action, no_instant, Anchor, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, Unit};
use crate::app::BikeCraftApp;
use crate::engine::{self, Engine, REFERENCE_FIELDS};
use crate::forms::{format, unit_text};
use crate::i18n::Lang;

pub(super) mod panel_diagram_special;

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
    Panel { cmd: "special", frame_lock: false, build: special, apply: apply_none, instant: no_instant, action: no_action },
];

/// Rows this tab adds to the project tree (none yet: Geometry and Dimensions are built in).
pub fn tree(_: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}

fn rear(c: &Ctx) -> Form {
    let mut f = Form { diagram: Some("rear"), ..Default::default() };
    let active = c.active();
    // The letters stay the same when a driver becomes a result or a reading is unavailable.
    for (letter, key) in [
        ('A', "chainstay"),
        ('B', "rear_horizontal"),
        ('C', "rear_wheel_gap"),
        ('D', "rear_axle_to_seat_tube"),
        ('E', "bb_drop"),
        ('F', "bb_height"),
        ('G', "pedal_axle_height"),
    ] {
        let Some(v) = c.value(key) else { continue };
        let field = c.geo(key, Unit::Mm);
        let field = if active.contains(&key) { field } else { Field::new(key, field.label, Kind::Info, c.mm(Some(v))) };
        f.push(field.letter(letter));
    }
    f.heading(&c.t("geometry.group.rear"));
    f.push(c.geo("rear_old", Unit::Mm).letter('H'));
    if c.geometry()["rear_tire_width"].is_number() {
        f.push(c.geo("rear_tire_width", Unit::Mm).letter('I'));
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
    if let Some(s) = standard {
        for (letter, key) in [('J', "bb_width"), ('L', "bb_bore")] {
            let field = c.geo(key, Unit::Mm);
            f.push(Field::new(key, field.label, Kind::Info, c.mm(geo[key].as_f64())).letter(letter));
        }
        let thread = s["thread"]["designation"]
            .as_str()
            .map_or_else(|| c.t(&format!("features.bb.kind.{}", s["kind"].as_str().unwrap_or(""))), str::to_string);
        f.info("bb_thread", &c.t("features.bb.thread"), thread);
    } else {
        f.push(c.geo("bb_width", Unit::Mm).letter('J'));
    }
    f.push(c.geo("bb_od", Unit::Mm).letter('K'));
    if standard.is_none() && geo["bb_bore"].is_number() {
        f.push(c.geo("bb_bore", Unit::Mm).letter('L'));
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
    Field::new(
        "reference",
        c.t("geometry.reference.entry"),
        Kind::Switch(vec![("ground", c.t("geometry.reference.ground")), ("frame", c.t("geometry.reference.frame"))]),
        if c.frame() { "frame" } else { "ground" },
    )
    .behaviour(Behaviour::Instant)
}

fn references(c: &Ctx) -> Form {
    let mut f = Form { diagram: Some("references"), ..Default::default() };
    f.push(reference_choice(c).hint(c.t("geometry.reference.note")));
    f.heading(&format!(
        "{} · {} / {}",
        c.t("geometry.reference.measure"),
        c.t("geometry.reference.frame"),
        c.t("geometry.reference.ground")
    ));
    let d = &c.app.doc().drawing;
    for (letter, key) in ('A'..='I').zip(REFERENCE_FIELDS) {
        let (Some(frame), Some(ground)) = (Engine::field_value(d, key, true), Engine::field_value(d, key, false)) else { continue };
        let unit = if key.ends_with("_angle") { Unit::Deg } else { Unit::Mm };
        let text =
            format!("{} / {} {}", format(c.lang, c.units, unit, frame), format(c.lang, c.units, unit, ground), unit_text(c.units, unit));
        f.push(Field::new(*key, c.t(&format!("geometry.field.{key}")), Kind::Info, text).letter(letter));
    }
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
    if step_through_shown(c) {
        step_through(c, &mut f);
    } else {
        f.push(c.check("omit_top_tube", "topology.omit", topo["omit_top_tube"] == true));
        f.push(c.check("omit_down_tube", "topology.omitDown", topo["omit_down_tube"] == true));
    }
    if current.is_empty() {
        f.notes.push(c.t("topology.configure"));
    } else {
        f.notes.push(format!("{}: {}", c.t("topology.preset.current"), c.t(&format!("topology.preset.{}.label", preset_key(current)))));
    }
    f
}

pub(super) const STANDARD_HOSTS: &[&str] = &["seat_tube", "down_tube", "head_tube", "top_tube", "bb_shell", "rear_axle"];

impl BikeCraftApp {
    pub fn tubes(&self) -> FamilyTubes {
        tubes_of(&self.doc().document)
    }
}

/// What the families made in this document: only those carry a family name.
pub fn tubes_of(document: &Value) -> FamilyTubes {
    FamilyTubes::of(engine::geometry(document), &engine::frame(document)["special_frame"])
}

/// An added tube's or joint's name: a family's own have one, the numbered ones
/// are translated, a typed one stays as typed.
pub fn extra_tube_label(lang: crate::i18n::Lang, tubes: &FamilyTubes, id: &str) -> String {
    let nominal = id.strip_prefix("joint:");
    let id = nominal.unwrap_or(id);
    // A tube and a family's joint may share an id: `joint:` says which is meant,
    // and without it a tube of the frame wins.
    let tube = id.strip_prefix("extra_tube_").unwrap_or(id);
    let joint = tubes.joint(tube) && (nominal.is_some() || !tubes.added(tube));
    let name = |id: &str| {
        if joint || tubes.made(id) {
            for key in [format!("shop.memberLabels.{id}"), format!("mine.joint.{id}")] {
                if lang.has(&key) {
                    return lang.t(&key).to_owned();
                }
            }
            // Joint names come with the deferred texts: the first ask starts
            // the load (native embeds them), and until then a general word.
            if joint {
                crate::forms::componenti::deferred::status_for(lang);
                return lang.t("extraTube.joint").to_owned();
            }
        }
        id.strip_prefix("aggiuntivo-")
            .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            .map_or_else(|| id.to_owned(), |n| lang.f("extraTube.name", &[("n", n)]))
    };
    // The joint's own name needs no telling apart from the tube's.
    if nominal.is_some() && joint {
        return name(id);
    }
    tubes.distinct(id, name)
}

/// Where the core's web startup module gets the name of a family tube, or a
/// fitting's word (`@<key>`): both are in the language file the app fetched,
/// so the module holds no second copy.
#[cfg(any(target_family = "wasm", test))]
pub(crate) fn family_tube_name(id: &str, language: usize) -> Option<&'static str> {
    let lang = *crate::i18n::Lang::ALL.get(language)?;
    if let Some(key) = id.strip_prefix('@') {
        return lang.find(key);
    }
    // The table's ids with `_` are standard members, which the core names itself.
    if id.contains('_') {
        return None;
    }
    let key = format!("shop.memberLabels.{id}");
    lang.has(&key).then(|| lang.t(&key))
}

fn add_tube(c: &Ctx) -> Form {
    super::diagram::add_tube(c)
}

pub(super) fn fixed_tube_marker(document: &Value) -> Option<(&str, &str)> {
    let marker = &engine::frame(document)["special_frame"];
    let family = marker["family"].as_str()?;
    matches!(family, "tandem" | "long_john").then(|| (family, marker["variant"].as_str().unwrap_or("diamond")))
}

pub(super) fn fixed_tube_note(app: &BikeCraftApp) -> Option<String> {
    let (family, variant) = fixed_tube_marker(&app.doc().document)?;
    let lang = app.lang();
    if !lang.has("extraTube.fixedVariant") {
        return None;
    }
    let key = family_def(family)?["label_key"].as_str()?;
    let label = lang.t(key);
    Some(lang.f("extraTube.fixedVariant", &[("family", label), ("variant", variant_label(lang, variant))]))
}

pub(crate) fn host_label_for(lang: crate::i18n::Lang, tubes: &FamilyTubes, host: &str) -> String {
    if host == "rear_axle" {
        return lang.t("annotation.datum.rear_axle").into();
    }
    if STANDARD_HOSTS.contains(&host) {
        crate::workspace::part_label(lang, tubes, host)
    } else {
        extra_tube_label(lang, tubes, host)
    }
}

pub(crate) fn tube_draft_value<'a>(app: &'a BikeCraftApp, key: &str) -> Option<&'a str> {
    let p = app.panel().filter(|p| p.cmd == "add_tube")?;
    let i = p.draft_keys.iter().position(|k| k == key)?;
    p.draft.get(i).map(String::as_str)
}

/// The fields a lock can hold (numeric frame inputs of the geometry panel).
pub const LOCKABLE: &[&str] =
    &["reach", "stack", "head_angle", "seat_angle", "head_length", "seat_length", "chainstay", "bb_drop", "rear_old", "bb_width"];

fn lock(c: &Ctx) -> Form {
    let mut f = Form { diagram: Some("frame_lock"), ..Form::default() };
    f.push(c.check("frame_locked", "inspector.lock", c.locked()).behaviour(Behaviour::Instant).letter('A'));
    f.heading(&c.t("geometry.locked"));
    let locked: Vec<&str> = c.scene()["constraints"]["locked_fields"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    for (letter, key) in ('B'..).zip(LOCKABLE) {
        f.push(
            c.check(&format!("lock:{key}"), &format!("geometry.field.{key}"), locked.contains(key))
                .behaviour(Behaviour::Instant)
                .enabled(!c.locked())
                .letter(letter),
        );
    }
    f.notes.push(c.t("geometry.lockFormHelp"));
    f
}

fn solve_modes(c: &Ctx) -> Form {
    let mut f = Form { diagram: Some("solve_modes"), ..Form::default() };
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
            .letter('A')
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
            .letter('B')
            .hint(c.t("geometry.rearModeHelp")),
    );
    let mut bb = vec![("bb_drop", "geometry.field.bb_drop"), ("bb_height", "geometry.groundHeight")];
    if c.scene()["ground_controls"]["pedal_axle_height"].is_number() {
        bb.push(("pedal_axle_height", "geometry.pedalLowest"));
    }
    f.push(
        c.choice("bb_mode", "geometry.bbMode", opts(&bb), k["bb_mode"].as_str().unwrap_or("bb_drop"))
            .behaviour(Behaviour::Instant)
            .letter('C')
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

/// Match complete starter notes. Project evidence stays in its original form.
fn evidence_note(lang: Lang, stored: &str) -> &str {
    let key = match stored {
        "Illustrative starting value; not a measured dimension." => "frameEvidence.starterNote",
        "Original size-specific fit target, measured from the bottom bracket to the head tube top." => "frameEvidence.metal.stack",
        "Original steering target selected with fork offset and tyre radius for the intended trail." => "frameEvidence.metal.head_angle",
        "Derived from the fit target, fork, headset and bottom bracket drop to put the axles at level ride height." => "frameEvidence.metal.head_length",
        "Original fit and standover target for this size. Seat angle follows the bottom bracket to seat tube top chord." => "frameEvidence.metal.seat_angle",
        "Original rear centre selected for the intended tyre section, handling and luggage space." => "frameEvidence.metal.chainstay",
        "Original bottom bracket drop selected to suit the nominal tyre radius and intended use." => "frameEvidence.metal.bb_drop",
        "Standard bead seat diameter. The rim and tyre use the same nominal diameter." => "frameEvidence.metal.front_bsd",
        "Nominal tyre envelope. Section height equals nominal width for this study." => "frameEvidence.metal.front_tire_height",
        "Nominal straight 44 mm bore head tube with a generic semi-integrated headset envelope." => "frameEvidence.metal.lower_headset_stack",
        "Nominal rear hub and bottom bracket shell envelope." => "frameEvidence.metal.rear_old",
        "Nominal round study sections selected for this material archetype." => "frameEvidence.metal.top_tube",
        "Original drop from the top tube junction along the seat tube." => "frameEvidence.metal.seat_stay_drop",
        "Axial inset from head tube top to top tube joint. The trail frame lowers this joint for standover." => "frameEvidence.metal.top_joint_inset",
        "Axial inset from seat tube top to top tube joint. The trail frame lowers this joint for standover." => "frameEvidence.metal.seat_joint_inset",
        "Original mirrored bends position the stays outside the nominal tyre envelope. Attachments and dropout envelope follow the nominal frame construction." => "frameEvidence.metal.rear_triangle",
        "Nominal rigid fork. Axle to crown is the straight crown-to-axle chord." => "frameEvidence.metal.rigidFork",
        "Nominal 530 mm unsagged crown to axle, 120 mm travel, 25% sag (30 mm along the steering axis). The saved fork length is the effective distance at sag." => "frameEvidence.metal.saggedFork",
        "Nominal study dimension using the default editable frame construction." => "frameEvidence.metal.nominal",
        _ => return stored,
    };
    lang.t(key)
}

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
    let stored = e["note"].as_str().unwrap_or("");
    f.push(Field::new("note", c.t("frameEvidence.note"), Kind::Text, evidence_note(c.lang, stored)));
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
    if d.touched("omit_") {
        let mut topo = d.geometry()["topology"].as_object().cloned().unwrap_or_default();
        for (f, v) in &d.edits {
            if f.key.starts_with("omit_") {
                topo.insert(f.key.clone(), v.clone());
            }
        }
        return d.engine().set_fields(d.doc(), d.scene(), &[("topology", tidy_topology(Value::Object(topo)))], false).map(Some);
    }
    if d.touched("st.") {
        return apply_step_through(d);
    }
    Ok(None)
}

fn apply_add_tube(d: &Draft) -> Outcome {
    super::diagram::apply_add_tube(d)
}

fn apply_sources(d: &Draft) -> Outcome {
    let field = d.sel.get("field").cloned().or_else(|| d.text("field")).unwrap_or_default();
    let reference = d.text("reference").unwrap_or_default();
    let doc = d.doc();
    let stored = &doc.get("frame").unwrap_or(doc)["evidence"][&field]["note"];
    let note = d.get("note").cloned().unwrap_or_else(|| json!(stored.as_str().unwrap_or("")));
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
pub(super) fn tidy_topology(mut topo: Value) -> Value {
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
    let locked = app.doc().drawing.scene["constraints"]["frame_locked"] == true;
    if key == "unlock" && locked {
        app.open_command("lock");
    } else if key == "remove" && !locked {
        if let Some(p) = app.panel_mut().filter(|p| p.cmd == "add_tube" && p.sel.get("member").is_some_and(|id| !id.is_empty())) {
            p.sel.insert("remove".into(), String::new());
            app.reset_draft();
        }
    }
    Ok(None)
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

fn families() -> impl Iterator<Item = &'static Value> {
    catalog()["families"].as_array().into_iter().flatten().filter(|fam| fam["apply"] == true)
}

fn family_def(id: &str) -> Option<&'static Value> {
    families().find(|f| f["id"] == id)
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

/// Family, variant and launch dimensions as stored by the core.
fn current_special(document: &Value) -> (&str, &str, Value) {
    let frame = engine::frame(document);
    let g = &frame["geometry"];
    let marker = &frame["special_frame"];
    if let Some(family) = marker["family"].as_str() {
        return (family, marker["variant"].as_str().unwrap_or("diamond"), marker["configuration"].clone());
    }
    if let Some(variant) = g["tandem_variant"].as_str() {
        let bb = &g["topology"]["joints"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|joint| joint["id"] == "captain-bb-drive")
            .unwrap_or(&Value::Null)["position_mm"];
        return (
            "tandem",
            variant,
            json!({
                "boom_x_mm": bb[0], "stoker_bb_z_mm": bb[2].as_f64().map(|z| -z),
                "stoker_seat_length_mm": g["seat_length"], "stoker_seat_angle_deg": g["seat_angle"]
            }),
        );
    }
    let cargo = &g["front_cargo"];
    if let Some(family) = cargo["family"].as_str() {
        let config = bikecraft_core::special_frames::cargo_configuration(g).unwrap_or_default();
        return (family, cargo["variant"].as_str().unwrap_or("diamond"), config);
    }
    if g["longtail"].is_object() {
        let topo = &g["topology"];
        let variant = if topo["omit_down_tube"] == true {
            "branched"
        } else if topo["extra_tubes"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|m| m["id"].as_str().is_some_and(|id| id.starts_with("longherone-")))
        {
            "mixte"
        } else if topo["omit_top_tube"] == true || topo["step_through"].is_object() {
            "step-through"
        } else {
            "diamond"
        };
        return ("longtail", variant, g["longtail"].clone());
    }
    ("", "", Value::Null)
}

pub(crate) fn special_locked(app: &BikeCraftApp) -> bool {
    let constraints = &engine::frame(&app.doc().document)["constraints"];
    constraints["frame_locked"] == true || constraints["locked_fields"].as_array().is_some_and(|v| !v.is_empty())
}

fn cargo_preset(presets: &[Value], config: &Value) -> String {
    presets
        .iter()
        .position(|p| {
            p["inputs"].as_object().is_some_and(|inputs| {
                inputs.iter().all(|(key, value)| config[key].as_f64().zip(value.as_f64()).is_some_and(|(a, b)| (a - b).abs() < 1e-8))
            })
        })
        .map_or_else(|| "custom".into(), |i| i.to_string())
}

fn special(c: &Ctx) -> Form {
    let mut f = Form { diagram: Some("frame_special"), ..Form::default() };
    let (active, variant, config) = current_special(&c.app.doc().document);
    let chosen = c.sel("family", active);
    let options = (active.is_empty())
        .then(|| (String::new(), c.t("special.choose")))
        .into_iter()
        .chain(families().map(|fam| (fam["id"].as_str().unwrap_or("").to_string(), c.t(fam["label_key"].as_str().unwrap_or("")))))
        .collect();
    f.push(
        c.choice("family", "special.catalog.title", options, &chosen)
            .behaviour(Behaviour::Selector)
            .enabled(!special_locked(c.app))
            .letter('S'),
    );
    let Some(fam) = family_def(&chosen) else { return f };
    f.diagram = match chosen.as_str() {
        "tandem" => Some("special_tandem"),
        "longtail" => Some("special_longtail"),
        "long_john" => Some("special_cargo"),
        "wheel_deck" => Some("special_wheel_deck"),
        _ => f.diagram,
    };
    let same = active == chosen;
    let variants = fam["variants"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|id| (id.to_string(), variant_label(c.lang, id).to_string()))
        .collect();
    let variant = if same { variant } else { fam["default_variant"].as_str().unwrap_or("diamond") };
    f.push(c.choice("variant", "topology.preset.group", variants, variant).hint(c.t("special.catalog.variantHelp")));
    for (letter, field) in ('A'..).zip(fam["launch_fields"].as_array().into_iter().flatten()) {
        let key = field["key"].as_str().unwrap_or("");
        let v = config[key].as_f64().filter(|_| same).or(field["default"].as_f64());
        f.push(number_field(c, &format!("cfg.{key}"), &c.t(field["label_key"].as_str().unwrap_or("")), field_unit(key), v).letter(letter));
    }
    if let Some(presets) = fam["cargo_presets"].as_array().filter(|a| !a.is_empty()) {
        let mut options: Vec<_> = presets
            .iter()
            .enumerate()
            .map(|(i, p)| (i.to_string(), c.t(p["label_key"].as_str().unwrap_or("cargo.preset.standard"))))
            .collect();
        let base = if same { cargo_preset(presets, &config) } else { "0".into() };
        if base == "custom" {
            options.insert(0, (base.clone(), c.t("special.custom")));
        }
        let chosen_preset = c.sel("cargo", &base);
        f.push(c.choice("cargo", "cargo.preset", options, &chosen_preset).behaviour(Behaviour::Selector));
        let inputs = cargo_inputs(presets, c.sel, same, &config);
        for (letter, (key, _)) in ('A'..).zip(cargo_bounds(&chosen)) {
            f.push(
                number_field(c, &format!("cfg.{key}"), &c.t(&format!("cargo.field.{key}")), field_unit(key), inputs[key].as_f64())
                    .letter(letter),
            );
        }
    }
    if let Some(desc) = fam["description_key"].as_str() {
        f.notes.push(c.t(desc));
    }
    if special_locked(c.app) {
        for field in &mut f.fields {
            field.enabled = false;
        }
    }
    f
}

fn cargo_inputs<'a>(presets: &'a [Value], sel: &BTreeMap<String, String>, same: bool, config: &'a Value) -> &'a Value {
    match sel.get("cargo").and_then(|s| s.parse::<usize>().ok()).and_then(|i| presets.get(i)) {
        Some(preset) => &preset["inputs"],
        None if same => config,
        None => &presets[0]["inputs"],
    }
}

fn variant_label(lang: Lang, variant: &str) -> &'static str {
    lang.t(&format!("topology.preset.{}.label", preset_key(variant)))
}

pub(crate) fn select_special(app: &mut BikeCraftApp, key: &str, value: String) {
    let p = app.panel().unwrap();
    let mut sel = p.sel.clone();
    let variant = p.draft_keys.iter().position(|id| id == "variant").map(|i| (i, p.draft[i].clone()));
    if key == "family" {
        sel.clear();
    } else {
        sel.remove(key);
    }
    let base = super::build(app, "special", &sel);
    if base.field(key).is_none_or(|f| f.value != value) {
        sel.insert(key.into(), value);
    }
    app.panel_mut().unwrap().sel = sel;
    app.reset_draft();
    if let Some((i, variant)) = variant.filter(|_| key == "cargo") {
        app.panel_mut().unwrap().draft[i] = variant;
    }
}

pub(crate) fn apply_special_panel(app: &mut BikeCraftApp) -> bool {
    if !app.panel_pending() {
        return true;
    }
    if special_locked(app) {
        return app.refuse_panel(None, app.lang().t("special.catalog.locked").into());
    }
    if !special_preview(app).is_some_and(|preview| preview.drawn) {
        return app.refuse_panel(None, special_review(app.lang()).into());
    }
    let preview = special_preview(app).unwrap();
    if let Err(error) = &preview.result {
        let (field, error) = (preview.field, error.clone());
        app.engine.put_back(&preview.failure);
        return app.refuse_panel(field, error);
    }
    let preview = app.panel_mut().unwrap().special_preview.take().unwrap();
    match preview.result {
        Ok(Some(candidate)) => {
            app.commit_special(candidate.document, &candidate.summary, candidate.dropped, candidate.headset_dropped);
            true
        }
        Ok(None) => {
            app.panel_mut().unwrap().sel.clear();
            app.reset_draft();
            true
        }
        Err(error) => {
            unreachable!("{error}")
        }
    }
}

pub(super) struct SpecialCandidate {
    document: Value,
    summary: String,
    dropped: bool,
    headset_dropped: bool,
}

#[derive(Default)]
pub(super) struct SpecialDelta {
    conversion: bool,
    parts: Vec<SpecialRow>,
    frame: Vec<SpecialRow>,
    other: Option<SpecialRow>,
    dimensions: Vec<String>,
    summary: String,
    #[cfg(test)]
    covered: std::collections::BTreeSet<String>,
    #[cfg(test)]
    unlisted: Vec<String>,
}

pub(super) struct SpecialRow {
    removed: bool,
    text: String,
}

pub(crate) struct SpecialPreview {
    key: egui::Id,
    drawn: bool,
    result: Result<Option<SpecialCandidate>, String>,
    field: Option<usize>,
    failure: Option<engine::Fail>,
    delta: SpecialDelta,
}

pub(crate) struct SpecialSchedule {
    key: egui::Id,
    numbers: egui::Id,
    choices: egui::Id,
    first_frame: u64,
    deadline: f64,
}

pub(crate) fn special_calculating(lang: Lang) -> &'static str {
    super::studi::study_text(lang, "diagram.special.preview.calculating", "diagram.loading")
}

pub(crate) fn special_see(lang: Lang) -> &'static str {
    super::studi::study_text(lang, "diagram.special.preview.see", "diagram.loading")
}

pub(crate) fn special_summary(app: &BikeCraftApp) -> Option<&str> {
    let preview = special_preview(app)?;
    (preview.drawn && matches!(preview.result, Ok(Some(_))) && !special_locked(app)).then_some(&preview.delta.summary)
}

pub(crate) fn special_reveal(opened: u64) -> egui::Id {
    egui::Id::NULL.with(("special-reveal", opened))
}

pub(crate) fn special_review(lang: Lang) -> &'static str {
    super::studi::study_text(lang, "diagram.special.preview.review", "diagram.loading")
}

fn special_key(app: &BikeCraftApp) -> Option<egui::Id> {
    let p = app.panel().filter(|p| p.cmd == "special")?;
    let doc = app.doc();
    Some(egui::Id::NULL.with((
        doc.id, p.opened, doc.history.revision(), app.generation, app.lang(), app.settings.units, crate::i18n::revision(),
        special_locked(app), &p.sel, &p.draft_keys, &p.draft,
    )))
}

fn special_preview(app: &BikeCraftApp) -> Option<&SpecialPreview> {
    let preview = app.panel()?.special_preview.as_deref()?;
    (special_key(app) == Some(preview.key)).then_some(preview)
}

pub(crate) fn update_special_preview(app: &mut BikeCraftApp, ui: &mut egui::Ui) {
    if !app.panel_pending() {
        let panel = app.panel_mut().unwrap();
        panel.special_preview = None;
        panel.special_schedule = None;
        panel.special_flush = false;
        return;
    }
    let key = special_key(app).unwrap();
    let panel = app.panel_mut().unwrap();
    let flush = std::mem::take(&mut panel.special_flush);
    if panel.special_preview.as_ref().is_some_and(|preview| preview.key == key) {
        draw_special_preview(app, ui);
        return;
    }
    panel.special_preview = None;
    let time = ui.input(|input| input.time);
    let frame = ui.ctx().cumulative_frame_nr();
    let mut numbers = egui::Id::NULL;
    let mut choices = egui::Id::NULL.with(&panel.sel);
    for ((field, value), base) in panel.draft_keys.iter().zip(&panel.draft).zip(&panel.draft_base) {
        if field.starts_with("cfg.") && value.trim() != base.trim() {
            numbers = numbers.with((field, value));
        } else if field == "variant" {
            choices = choices.with(value);
        }
    }
    let schedule = panel.special_schedule.get_or_insert(SpecialSchedule {
        key: egui::Id::NULL, numbers: egui::Id::NULL, choices, first_frame: frame, deadline: time,
    });
    let picked = schedule.choices != choices || schedule.key == egui::Id::NULL && numbers == egui::Id::NULL;
    if schedule.key != key {
        ui.ctx().request_repaint();
        let typed = !picked && schedule.numbers != numbers;
        *schedule = SpecialSchedule {
            key, numbers, choices, first_frame: frame,
            deadline: if typed { time + 0.3 } else { time },
        };
    }
    if flush && !picked {
        schedule.deadline = time;
        schedule.first_frame = frame.saturating_sub(1);
    }
    let delay = schedule.deadline - time;
    if delay > 0.0 {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(delay));
        return;
    }
    if schedule.first_frame == frame {
        ui.ctx().request_repaint();
        return;
    }
    if !super::diagram::special_ready(app.lang()) {
        return;
    }
    let Some(form) = app.form() else { return };
    prepare_special_preview(app, &form, key);
    draw_special_preview(app, ui);
    ui.ctx().request_repaint();
}

fn prepare_special_preview(app: &mut BikeCraftApp, form: &Form, key: egui::Id) {
    let p = app.panel().unwrap();
    let draft = Draft {
        app, cmd: "special", form, draft: &p.draft, sel: &p.sel, edits: Vec::new(), error_field: Default::default(),
    };
    let result = if p.draft_keys.len() == form.fields.len()
        && p.draft.len() == form.fields.len()
        && p.draft_keys.iter().zip(&form.fields).all(|(key, field)| *key == field.key)
    {
        let Some(result) = super::diagram::special_result(&draft) else { return };
        result
    } else {
        Err(special_review(app.lang()).into())
    };
    if let Err(error) = &result {
        if draft.error_field.get().is_some() && app.engine.failure(error.clone()).core.is_none() {
            app.engine.boxed(error);
        }
    }
    let failure = app.engine.taken(&result);
    let field = draft.error_field.get()
        .or_else(|| p.draft.iter().zip(&p.draft_base).position(|(text, base)| text.trim() != base.trim()));
    let delta = result.as_ref().ok().and_then(Option::as_ref)
        .and_then(|candidate| super::diagram::special_delta(app, form, &candidate.document)).unwrap_or_default();
    app.panel_mut().unwrap().special_preview = Some(Box::new(SpecialPreview {
        key, drawn: false, result, field, failure, delta,
    }));
}

pub(crate) fn special_caption(app: &BikeCraftApp) -> &'static str {
    let lang = app.lang();
    let conversion = special_preview(app).filter(|p| matches!(p.result, Ok(Some(_)))).map_or_else(
        || {
            let (family, variant, _) = current_special(&app.doc().document);
            app.panel().is_some_and(|p| {
                p.sel.get("family").is_some_and(|chosen| chosen != family)
                    || p.draft_keys.iter().position(|key| key == "variant").and_then(|i| p.draft.get(i)).is_some_and(|chosen| chosen != variant)
            })
        },
        |preview| preview.delta.conversion,
    );
    if conversion {
        super::studi::study_text(lang, "diagram.special.preview.confirm", "apply")
    } else {
        super::studi::study_text(lang, "diagram.special.preview.apply", "apply")
    }
}

pub(crate) fn special_confirm_ready(app: &BikeCraftApp) -> bool {
    special_preview(app).is_some_and(|p| p.drawn && matches!(p.result, Ok(Some(_)))) && !special_locked(app)
}

pub(crate) fn special_status(app: &BikeCraftApp) -> Option<(String, egui::Color32)> {
    let lang = app.lang();
    if special_locked(app) {
        return Some((lang.t("special.catalog.locked").into(), app.tokens.error));
    }
    let preview = special_preview(app)?;
    match &preview.result {
        Err(error) => {
            let message = preview.failure.as_ref().and_then(|failure| app.worded(Some(failure)).1).unwrap_or_else(|| error.clone());
            Some((message, app.tokens.error))
        }
        Ok(None) if lang.has("diagram.special.preview.noChange") => {
            Some((lang.t("diagram.special.preview.noChange").into(), app.tokens.text_dim))
        }
        Ok(_) => None,
    }
}

fn draw_special_preview(app: &mut BikeCraftApp, ui: &mut egui::Ui) {
    let Some(preview) = special_preview(app) else {
        return;
    };
    if matches!(preview.result, Ok(Some(_))) && !super::diagram::draw_special(app, ui, &preview.delta) {
        return;
    }
    if !ui.ctx().will_discard() {
        app.panel_mut().unwrap().special_preview.as_mut().unwrap().drawn = true;
    }
}

/// Starter titles carry assumed-name provenance. Imported and explicitly named
/// projects keep their title even when it happens to match a starter.
fn generated_frame_name(app: &BikeCraftApp, doc: &Value, active: &str) -> bool {
    let frame = engine::frame(doc);
    let evidence = &frame["evidence"];
    let source = frame["geometry"]["source_id"].as_str().unwrap_or_default();
    if evidence["name"]["basis"] != "assumed"
        || !(evidence["source_id"]["note"] == "Created as a new project."
            || source.starts_with("metal_")
                && evidence["source_id"]["basis"] == "declared"
                && evidence["source_id"]["reference"].is_string())
    {
        return false;
    }
    let Some(name) = frame["geometry"]["name"].as_str() else { return false };
    if let Some(key) = family_def(active).and_then(|f| f["label_key"].as_str()) {
        return bikecraft_core::projects::STARTER_LANGUAGES.into_iter().filter_map(Lang::from_code).any(|lang| lang.t(key) == name);
    }
    app.starters.iter().any(|(id, title, _)| {
        (source == "user-project" || id == source)
            && (title == name
                || bikecraft_core::projects::STARTER_LANGUAGES
                    .into_iter()
                    .any(|lang| bikecraft_core::projects::starter_title(id, lang).is_ok_and(|title| title == name)))
    })
}
