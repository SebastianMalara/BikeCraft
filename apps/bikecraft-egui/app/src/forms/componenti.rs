//! Component editors and the catalog and parts-library windows.

use super::{Anchor, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, TreeRow, Unit};
use crate::app::BikeCraftApp;
use crate::engine;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

macro_rules! panel {
    ($cmd:literal, $build:ident, $apply:ident, $instant:ident, $action:ident) => {
        Panel { cmd: $cmd, frame_lock: false, build: $build, apply: $apply, instant: $instant, action: $action }
    };
}

use super::{no_action, no_instant};

pub mod deferred;
mod lazy_parts_shapes;
pub mod my_parts;
mod my_parts_slider;
pub(crate) mod parts_tabs;

pub const PANELS: &[Panel] = &[
    panel!("fork", fork, apply_mounted, no_instant, mount),
    panel!("headset", headset, apply_mounted, no_instant, mount),
    panel!("stem", stem, apply_mounted, no_instant, mount),
    panel!("handlebar", handlebar, apply_mounted, no_instant, mount),
    panel!("saddle", saddle, apply_seating, seating_mode, mount),
    panel!("seatpost", seatpost, apply_seating, seating_mode, mount),
    panel!("wheels", wheels, apply_wheels, no_instant, no_action),
    panel!("brakes", brakes, apply_brakes, brake_instant, brake_action),
    panel!("bottles", bottles, apply_accessory, no_instant, accessory_action),
    panel!("fenders", fenders, apply_accessory, no_instant, accessory_action),
    panel!("pump", pump, apply_accessory, no_instant, accessory_action),
    panel!("rack", rack, apply_accessory, no_instant, accessory_action),
    panel!("bags", bags, apply_accessory, no_instant, accessory_action),
    panel!("from_catalog", catalog, unchanged, catalog_instant, catalog_action),
];

#[inline(never)]
pub(crate) fn accessory_panel(cmd: &str) -> bool {
    matches!(cmd, "bottles" | "fenders" | "pump" | "rack" | "bags" | "brakes")
}

fn unchanged(_: &Draft<'_>) -> Outcome {
    Ok(None)
}

fn edit(app: &BikeCraftApp, name: &str, key: &str, value: Value) -> Outcome {
    app.engine.operation(name, json!({"document":app.doc().document,(key):value})).map(Some)
}

pub(super) fn geometry(app: &BikeCraftApp, fields: &[(&str, Value)], extra: Map<String, Value>) -> Outcome {
    let doc = app.doc();
    app.engine.geometry_edit(&doc.document, &doc.drawing.scene, fields, app.reference_frame, extra).map(Some)
}

fn translated(c: &Ctx, options: &[(&str, &str)]) -> Vec<(String, String)> {
    options.iter().map(|(value, key)| ((*value).into(), c.t(key))).collect()
}

fn choice(c: &Ctx, key: &str, label: &str, options: &[(&str, &str)], current: &str) -> Field {
    c.choice(key, label, translated(c, options), current)
}

fn selector(c: &Ctx, key: &str, label: &str, options: Vec<(String, String)>, default: &str) -> Field {
    let value = c.sel(key, default);
    let value = if options.iter().any(|(k, _)| k == &value) { &value } else { default };
    c.choice(key, label, options, value).behaviour(Behaviour::Selector)
}

pub(crate) fn cockpit_panel(cmd: &str) -> bool {
    matches!(cmd, "headset" | "handlebar" | "wheels")
}

pub(crate) fn cockpit_blocked(app: &BikeCraftApp) -> bool {
    app.panel().is_some_and(|p| cockpit_panel(p.cmd)) && deferred::status_for(app.lang()) != deferred::Status::Ready
}

pub(crate) fn cockpit_block_error(app: &BikeCraftApp) -> Option<String> {
    cockpit_blocked(app).then(|| {
        let key = if deferred::status_for(app.lang()) == deferred::Status::Failed { "diagram.failed" } else { "diagram.loading" };
        app.lang().t(key).to_string()
    })
}

pub(crate) fn freeze_cockpit(c: &Ctx, form: &mut Form) {
    if !cockpit_blocked(c.app) {
        return;
    }
    // MUST 9-10: the headset mount button keeps working while the deferred
    // module loads or has failed; every other field stays frozen.
    let headset_mount = c.app.panel().is_some_and(|p| p.cmd == "headset");
    for field in &mut form.fields {
        if headset_mount && field.key == "mount_front" {
            continue;
        }
        field.enabled = false;
    }
    let key = if deferred::status_for(c.lang) == deferred::Status::Failed { "diagram.failed" } else { "diagram.loading" };
    form.notes.insert(0, c.t(key));
}

fn action(c: &Ctx, form: &mut Form, key: &str, label: &str) {
    form.push(Field::new(key, c.t(label), Kind::Button, ""));
}

fn numbers(c: &Ctx, form: &mut Form, record: &Value, fields: &[(&str, &str)]) {
    for &(key, label) in fields {
        let unit = if key.ends_with("_deg") { Unit::Deg } else { Unit::Mm };
        form.push(c.num(key, label, unit, record[key].as_f64()));
    }
}

#[inline(never)]
fn accessory_numbers(c: &Ctx, form: &mut Form, record: &Value, fields: &[(&str, &str)], first: u8) {
    let start = form.fields.len();
    numbers(c, form, record, fields);
    for (field, letter) in form.fields[start..].iter_mut().zip(first..) {
        field.letter = Some(char::from(letter));
    }
}

fn labelled_numbers(c: &Ctx, form: &mut Form, record: &Value, prefix: &str, keys: &[&str]) {
    for &key in keys {
        numbers(c, form, record, &[(key, &format!("{prefix}.{key}"))]);
    }
}

fn table(c: &Ctx, form: &mut Form, key: &str, label: &str, columns: &[&str], rows: Vec<Vec<String>>) {
    if !rows.is_empty() {
        form.push(Field::new(key, c.t(label), Kind::Table { columns: columns.iter().map(|k| c.t(k)).collect(), rows }, ""));
    }
}

const SIDES: [(&str, &str); 2] = [("front", "componenti.front"), ("rear", "componenti.rear")];

fn side(c: &Ctx, form: &mut Form) -> &'static str {
    let field = selector(c, "side", "componenti.side", translated(c, &SIDES), "front");
    let side = if field.value == "rear" { "rear" } else { "front" };
    form.push(field);
    side
}

pub(super) fn selected_side(sel: &BTreeMap<String, String>) -> &'static str {
    if sel.get("side").is_some_and(|s| s == "rear") {
        "rear"
    } else {
        "front"
    }
}

fn supported(c: &Ctx, form: &mut Form) -> bool {
    if c.app.doc().document["special_frame"].is_null() {
        true
    } else {
        form.notes.push(c.t("componenti.special"));
        false
    }
}

/// The editable drawing part exposed by Fork or Wheels on marker-based special
/// frames (`special_frame`): tandem (fork, both wheels) and long john (rear wheel).
/// Ordinary-geometry special frames (no `special_frame` marker, including wheel
/// deck, material tandem and material long john) keep the normal Fork/Wheels forms.
fn special_part(doc: &Value, cmd: &str, side: &str) -> Option<&'static str> {
    match (doc["special_frame"]["family"].as_str()?, cmd, side) {
        ("tandem", "fork", _) => Some("fork"),
        ("tandem", "wheels", "front") => Some("wheel.front"),
        ("tandem" | "long_john", "wheels", "rear") => Some("wheel.rear"),
        _ => None,
    }
}

/// Deferred guidance naming the Long John study command on screen without
/// growing startup texts.
fn long_john_study_note(c: &Ctx) -> String {
    let _ = deferred::status_for(c.lang);
    if c.lang.has("diagram.wheels.longJohnStudy") {
        c.lang.f("diagram.wheels.longJohnStudy", &[("study", c.lang.t("cmd.long_john"))])
    } else {
        c.t("componenti.special")
    }
}

/// Numbers from the drawing's own part list that actually have a handle on screen.
fn special_handles(c: &Ctx, part: &str) -> Vec<(String, f64)> {
    let drawing = &c.app.doc().drawing;
    c.scene()["editable_parts"][part]["primary"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let key = row["key"].as_str()?;
            let value = row["value"].as_f64()?;
            let node_id = format!("component/{part}/{key}");
            drawing
                .component_nodes
                .iter()
                .any(|n| n.component.as_deref() == Some(part) && n.id == node_id)
                .then(|| (key.to_owned(), value))
        })
        .collect()
}

fn special_field_label(c: &Ctx, key: &str) -> String {
    let wheel_key = format!("wheel.{key}");
    if c.lang.has(&wheel_key) { wheel_key } else { format!("geometry.field.{key}") }
}

fn apply_special_component(d: &Draft<'_>, part: &str) -> Outcome {
    let mut next = d.doc().clone();
    for (field, value) in &d.edits {
        let Some(v) = value.as_f64() else {
            return Err(d.field_error(&field.key, d.app.lang().f("refusal.empty", &[("field", &field.label)])));
        };
        next = d.engine().change_component(&next, d.scene(), part, &field.key, v).map_err(|err| d.field_error(&field.key, err))?;
    }
    Ok(Some(next))
}

fn fork(c: &Ctx) -> Form {
    let mut form = Form::default();
    if let Some(part) = special_part(&c.app.doc().document, "fork", "") {
        let rows = special_handles(c, part);
        if rows.is_empty() {
            form.notes.push(c.t("componenti.special"));
            return form;
        }
        form.diagram = Some("fork");
        if c.locked() {
            form.notes.push(c.t("drawing.sideLocked"));
        }
        for (i, (key, value)) in rows.into_iter().enumerate() {
            let letter = match key.as_str() {
                "fork_length" => 'A',
                "fork_offset" => 'B',
                _ => char::from(b'A' + i as u8),
            };
            let label = special_field_label(c, &key);
            form.push(c.num(&key, &label, Unit::Mm, Some(value)).letter(letter).enabled(!c.locked()));
        }
        return form;
    }
    if c.app.doc().document["special_frame"]["family"] == "long_john" {
        form.notes.push(long_john_study_note(c));
        return form;
    }
    if !supported(c, &mut form) {
        return form;
    }
    form.diagram = Some("fork");
    let doc = &c.app.doc().document;
    let front = &doc["front_end"];
    let mounted = !front.is_null();
    let suspension = &front["suspension"];
    let length_label = if suspension.is_object() { "geometry.extendedFork" } else { "geometry.field.fork_length" };
    for (letter, key, label) in [('A', "fork_length", length_label), ('B', "fork_offset", "geometry.field.fork_offset")] {
        form.push(c.num(key, label, Unit::Mm, c.geometry()[key].as_f64()).letter(letter).enabled(!c.locked()));
    }
    if !mounted {
        action(c, &mut form, "mount_front", "equipment.attachFront");
    }
    for (letter, key, label) in [
        ('C', "steerer_diameter_mm", "front.steerer_diameter_mm"),
        ('D', "fork_hub_old_mm", "front.fork_hub_old_mm"),
        ('E', "fork_axle_diameter_mm", "front.axleDiameter"),
        ('F', "fork_blade_diameter_mm", "front.fork_blade_diameter_mm"),
    ] {
        let field =
            if mounted { c.num(key, label, Unit::Mm, front[key].as_f64()) } else { Field::new(key, c.t(label), Kind::Info, c.mm(None)) };
        form.push(field.letter(letter));
    }
    if mounted {
        form.push(choice(
            c,
            "fork_type",
            "front.forkType",
            &[("rigid", "front.rigid"), ("suspension", "front.suspension")],
            if suspension.is_null() { "rigid" } else { "suspension" },
        ));
        if suspension.is_object() {
            for (letter, key) in [('G', "travel_mm"), ('H', "compression_mm")] {
                form.push(c.num(key, &format!("front.{key}"), Unit::Mm, suspension[key].as_f64()).letter(letter));
            }
            let resolved = &c.scene()["front_end"]["suspension"];
            if let Some(length) = resolved["crown_to_axle_mm"].as_f64() {
                form.push(Field::new("actual_length", c.t("geometry.field.fork_length"), Kind::Info, c.mm(Some(length))).letter('I'));
            }
        }
        let hub = match c.scene()["front_hub_fit"].as_str() {
            Some("matched_old_only") => Some("front.hubSpacing"),
            Some("matched_old_and_axle") => Some("front.hubAndAxle"),
            _ => None,
        };
        if let Some(key) = hub {
            form.notes.push(c.t(key));
        }
    }
    inspector(c, &mut form, &["fork", "suspension_fork"]);
    pinned(c, &mut form, "fork");
    action(c, &mut form, "mine.own.fork", "parts.addOwnFork");
    form
}

/// The pinned My parts revision of a slot's binding, with Update, Keep or Add.
fn pinned(c: &Ctx, form: &mut Form, slot: &str) {
    let binding = &c.app.doc().document["component_presets"][slot];
    let (Some(reference), Some(digest)) = (binding["id"].as_str(), binding["part"]["digest"].as_str()) else { return };
    if deferred::pinned_block(c, form, slot, reference, binding["part"]["revision"].as_u64(), &format!("{reference}@{digest}")) {
        deferred::waiting(c, form);
    }
}

fn headset(c: &Ctx) -> Form {
    let mut form = Form::default();
    if !supported(c, &mut form) {
        return form;
    }
    form.diagram = Some("headset");
    let front = &c.app.doc().document["front_end"];
    // The declaration pickers stay behind the deferred door in both states;
    // the door prepends its fields, so the startup fields are placed around it.
    if !cockpit_blocked(c.app) {
        super::diagram::cockpit_headset(c, &mut form);
    }
    let key = "lower_headset_stack";
    let a_field = c.num(key, "geometry.field.lower_headset_stack", Unit::Mm, c.geometry()[key].as_f64()).letter('A').enabled(!c.locked());
    if front.is_null() {
        // D13 MUST 3: the no-fork notice and the mount action come first in
        // the card, visible without scrolling; the pickers and A follow.
        let mut top = Form::default();
        top.push(Field::new("headset_declare_hint", c.t("headset.declareWithoutFork"), Kind::Info, ""));
        action(c, &mut top, "mount_front", "equipment.attachFront");
        top.fields.append(&mut form.fields);
        form.fields = top.fields;
        form.push(a_field);
    } else {
        form.push(a_field);
        for (letter, key) in [('B', "upper_headset_stack_mm"), ('C', "spacer_stack_mm")] {
            form.push(c.num(key, &format!("front.{key}"), Unit::Mm, front[key].as_f64()).letter(letter));
        }
    }
    inspector(c, &mut form, &["headset"]);
    form
}

/// Whether the Attacco panel shows its stem diagram (shared by form and layout).
pub fn mounted_cockpit(doc: &Value) -> bool {
    doc["special_frame"].is_null() && !doc["front_end"].is_null()
}

fn stem(c: &Ctx) -> Form {
    let mut form = Form::default();
    if !supported(c, &mut form) {
        return form;
    }
    let doc = &c.app.doc().document;
    let front = &doc["front_end"];
    if !mounted_cockpit(doc) {
        action(c, &mut form, "mount_front", "equipment.attachFront");
    } else {
        form.diagram = Some("stem");
        for (letter, key) in [
            ('A', "stem_length_mm"),
            ('B', "stem_angle_deg"),
            ('C', "stem_clamp_height_mm"),
            ('D', "stem_steerer_clamp_diameter_mm"),
            ('E', "stem_bar_clamp_diameter_mm"),
        ] {
            let unit = if key.ends_with("_deg") { Unit::Deg } else { Unit::Mm };
            form.push(c.num(key, &format!("front.{key}"), unit, front[key].as_f64()).letter(letter));
        }
    }
    inspector(c, &mut form, &["stem"]);
    form
}

fn handlebar(c: &Ctx) -> Form {
    let mut form = Form::default();
    if !supported(c, &mut form) {
        return form;
    }
    let doc = &c.app.doc().document;
    if !mounted_cockpit(doc) {
        action(c, &mut form, "mount_front", "equipment.attachFront");
        return form;
    }
    let front = &doc["front_end"];
    let kind = front["handlebar_kind"].as_str().unwrap_or("flat");
    let drop = kind == "drop";
    form.diagram = Some(if drop { "handlebar-drop" } else { "handlebar-flat" });
    form.push(choice(c, "handlebar_kind", "front.barType", &[("flat", "front.flat"), ("drop", "front.drop")], kind).letter('T'));
    let keys: &[&str] = if drop {
        &["drop_width_mm", "drop_reach_mm", "drop_depth_mm", "drop_flare_deg", "drop_tail_mm"]
    } else {
        &["handlebar_width_mm", "handlebar_sweep_deg", "handlebar_rise_mm"]
    };
    labelled_numbers(c, &mut form, front, "front", keys);
    for (field, letter) in form.fields[1..].iter_mut().zip('A'..) {
        field.letter = Some(letter);
    }
    if drop {
        form.push(
            choice(
                c,
                "drop_hand_position",
                "front.handPosition",
                &[("tops", "front.tops"), ("hoods", "front.hoods"), ("drops", "front.drops")],
                front["drop_hand_position"].as_str().unwrap_or("hoods"),
            )
            .letter('F'),
        );
    }
    for (key, letter) in ["handlebar_clamp_diameter_mm", "hand_offset_x_mm", "hand_offset_z_mm"].into_iter().zip(if drop {
        ['G', 'H', 'I']
    } else {
        ['D', 'E', 'F']
    }) {
        form.push(c.num(key, &format!("front.{key}"), Unit::Mm, front[key].as_f64()).letter(letter));
    }
    if !drop && !cockpit_blocked(c.app) {
        super::diagram::cockpit_handlebar(c, &mut form);
    }
    inspector(c, &mut form, &["handlebar"]);
    form
}

fn mount(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == "mine.own.fork" {
        return deferred::add_own(app, "fork");
    }
    if key == "parts.retry" {
        return deferred::action(app, key);
    }
    if key == "open_fork" {
        app.open_command("fork");
        return Ok(None);
    }
    if let Some(outcome) = deferred::pinned_action(app, key) {
        return outcome;
    }
    let name = match key {
        "mount_front" => "assembly.front_end",
        "mount_seat" => "assembly.seating",
        _ => return Ok(None),
    };
    let source = engine::geometry(&app.doc().document)["source_id"].as_str();
    let road = key == "mount_front" && (source == Some("road") || source.is_some_and(|id| id.starts_with("metal_endurance_road_")));
    let changes = if road { json!({"handlebar_kind":"drop"}) } else { json!({}) };
    app.engine.operation(name, json!({"document":app.doc().document,"changes":changes})).map(Some)
}

fn apply_mounted(d: &Draft<'_>) -> Outcome {
    if d.cmd == "fork" {
        if let Some(part) = special_part(d.doc(), "fork", "") {
            return apply_special_component(d, part);
        }
    }
    if cockpit_panel(d.cmd) {
        if let Some(outcome) = super::diagram::cockpit_apply_mounted(d) {
            return outcome;
        }
    }
    apply_mounted_base(d)
}

fn apply_mounted_base(d: &Draft<'_>) -> Outcome {
    // Studio's previewPayload and frontEndChanges: frame dimensions stay in
    // changes; front-end edits go in front_end_changes, with a merged suspension.
    let mut frame = Vec::new();
    let mut changes = Map::new();
    let saved = &d.doc()["front_end"]["suspension"];
    let mut suspension = saved.as_object().cloned().unwrap_or_default();
    for (key, value) in d.pairs() {
        match key {
            "fork_length" | "fork_offset" | "lower_headset_stack" => frame.push((key, value)),
            "travel_mm" | "compression_mm" => {
                suspension.insert(key.into(), value);
            }
            "fork_type" => {}
            _ => {
                changes.insert(key.into(), value);
            }
        }
    }
    if d.get("fork_type") == Some(&json!("rigid")) {
        changes.insert("suspension".into(), Value::Null);
    } else if d.get("fork_type") == Some(&json!("suspension")) || d.touched("travel_mm") || d.touched("compression_mm") {
        suspension.entry("travel_mm").or_insert(json!(40));
        suspension.entry("compression_mm").or_insert(json!(0));
        changes.insert("suspension".into(), json!(suspension));
    }

    let mut extra = Map::new();
    if !changes.is_empty() {
        extra.insert("front_end_changes".into(), json!(changes));
        keep_cockpit_targets(d.scene(), &mut extra);
    }
    geometry(d.app, &frame, extra)
}

/// Studio's previewPayload keeps ground-position handles fixed in the two
/// cockpit modes when a front-end or wheel edit moves the front contact.
pub(super) fn keep_cockpit_targets(scene: &Value, extra: &mut Map<String, Value>) {
    if scene["constraints"]["frame_locked"] == true
        || !matches!(scene["constraints"]["mode"].as_str(), Some("handlebar_xy" | "hand_polar"))
        || scene["constraints"]["locked_fields"].as_array().into_iter().flatten().any(|v| v == "reach" || v == "stack")
    {
        return;
    }
    let targets: Map<_, _> = engine::active_controls(scene)
        .into_iter()
        .filter(|key| matches!(*key, "handlebar_x" | "handlebar_z" | "bb_to_hands_angle"))
        .filter_map(|key| scene["ground_controls"][key].as_f64().map(|value| (key.into(), json!(value))))
        .collect();
    if !targets.is_empty() {
        extra.insert("ground_targets".into(), json!(targets));
    }
}

const SEATING_MODES: &[(&str, &str)] = &[
    ("manual", "equipment.manualExposure"),
    ("height", "equipment.radialSaddle"),
    ("saddle_xy", "equipment.saddleXY"),
    ("clamp_xy", "equipment.clampXY"),
];

/// Whether Sella and Reggisella show their diagrams (shared by form and layout).
pub fn mounted_seating(doc: &Value) -> bool {
    doc["special_frame"].is_null() && !doc["seating"].is_null()
}

fn seating_xy_value(scene: &Value, mode: &str, axis: char) -> Value {
    let (prefix, datum, index) = match (mode == "clamp_xy", axis) {
        (true, 'x') => ("clamp", "extended_clamp", 0),
        (true, _) => ("clamp", "extended_clamp", 2),
        (false, 'x') => ("saddle", "extended_saddle_reference", 0),
        (false, _) => ("saddle", "extended_saddle_reference", 2),
    };
    let key = format!("{prefix}_{axis}");
    if scene["ground_controls"][&key].is_number() {
        scene["ground_controls"][&key].clone()
    } else {
        scene["seating_setup_datums"][datum][index].clone()
    }
}

fn localize_seating_error(lang: crate::i18n::Lang, err: String) -> String {
    let key = if err.contains("Insertion is less than the minimum insertion") {
        "diagram.seating.err_min_insertion"
    } else if err.contains("Dropper compression exceeds travel") {
        "diagram.seating.err_dropper_compression"
    } else if err.contains("Dropper travel leaves less than 10 mm above the collar") {
        "diagram.seating.err_dropper_collar"
    } else if err.contains("Saddle position has no unique valid solution") || err.contains("Invalid ground dimension") {
        "diagram.seating.err_no_solution"
    } else {
        return err;
    };
    if lang.has(key) {
        lang.t(key).to_owned()
    } else {
        err
    }
}

fn saddle(c: &Ctx) -> Form {
    seating(c, true)
}
fn seatpost(c: &Ctx) -> Form {
    seating(c, false)
}

fn seating(c: &Ctx, saddle: bool) -> Form {
    let mut form = Form::default();
    if !supported(c, &mut form) {
        return form;
    }
    let doc = &c.app.doc().document;
    if !mounted_seating(doc) {
        action(c, &mut form, "mount_seat", "equipment.attachSeating");
        return form;
    }
    let seat = &doc["seating"];
    let detached = !seat["independent_fit_datum"].is_null();
    let control = &seat["position_control"];
    let mode = if detached { "manual" } else { control["mode"].as_str().unwrap_or("manual") };
    if saddle {
        form.diagram = Some(if detached {
            "saddle-detached"
        } else {
            match mode {
                "height" => "saddle-height",
                "saddle_xy" => "saddle-xy",
                "clamp_xy" => "saddle-clamp",
                _ => "saddle",
            }
        });
        labelled_numbers(
            c,
            &mut form,
            seat,
            "seat",
            &[
                "saddle_fore_aft_mm",
                "saddle_tilt_deg",
                "saddle_length_mm",
                "saddle_width_mm",
                "saddle_thickness_mm",
                "rail_to_top_mm",
                "saddle_reference_offset_x_mm",
                "saddle_reference_offset_z_mm",
            ],
        );
        for (field, letter) in form.fields.iter_mut().zip('A'..) {
            field.letter = Some(letter);
        }
        form.push(
            choice(c, "position_control", "equipment.saddleControl", SEATING_MODES, mode)
                .letter('M')
                .enabled(!detached)
                .behaviour(Behaviour::Instant),
        );
        match mode {
            "height" => {
                form.push(c.num("height_mm", "equipment.saddleHeight", Unit::Mm, control["height_mm"].as_f64()).letter('I'));
            }
            "saddle_xy" | "clamp_xy" => {
                let x = seating_xy_value(c.scene(), mode, 'x').as_f64();
                let z = seating_xy_value(c.scene(), mode, 'z').as_f64();
                form.push(c.num("x_mm", "mounted.positionX", Unit::Mm, x).letter('I'));
                form.push(c.num("z_mm", "mounted.positionZ", Unit::Mm, z).letter('J'));
            }
            _ => {}
        }
    } else {
        let kind = seat["post_kind"].as_str().unwrap_or("rigid");
        let dropper = kind == "dropper";
        let derived = !detached && mode != "manual";
        form.diagram = Some(match (dropper, detached, derived) {
            (false, false, false) => "seatpost-rigid",
            (false, false, true) => "seatpost-rigid-calc",
            (false, true, _) => "seatpost-rigid-detached",
            (true, false, false) => "seatpost-dropper",
            (true, false, true) => "seatpost-dropper-calc",
            (true, true, _) => "seatpost-dropper-detached",
        });
        form.push(choice(c, "post_kind", "seat.post_kind", &[("rigid", "seat.rigid"), ("dropper", "seat.dropper")], kind).letter('T'));
        form.push(
            c.num(
                "exposed_length_mm",
                if derived { "seat.exposureDerived" } else { "seat.exposed_length_mm" },
                Unit::Mm,
                seat["exposed_length_mm"].as_f64(),
            )
            .letter('A')
            .enabled(!derived),
        );
        labelled_numbers(
            c,
            &mut form,
            seat,
            "seat",
            &["post_setback_mm", "post_diameter_mm", "insertion_mm", "minimum_insertion_mm", "free_insertion_depth_mm"],
        );
        if dropper {
            labelled_numbers(c, &mut form, seat, "seat", &["dropper_travel_mm", "dropper_compression_mm"]);
        }
        for (field, letter) in form.fields[2..].iter_mut().zip('B'..) {
            field.letter = Some(letter);
        }
        if detached {
            form.notes.push(c.t("seat.independentPostHelp"));
            form.notes.push(c.t("seat.unavailable"));
        } else {
            let status = match (seat["free_insertion_depth_mm"].as_f64(), seat["insertion_mm"].as_f64()) {
                (None, _) => "seat.unknown",
                (Some(depth), Some(insertion)) if insertion <= depth => "seat.fits",
                _ => "seat.exceeds",
            };
            // No "fits" beside a refused value: it is of the values saved before.
            if status != "seat.fits" || c.app.panel().is_none_or(|p| p.error.is_none()) {
                form.notes.push(c.t(status));
            }
        }
    }
    inspector(c, &mut form, &[if saddle { "saddle" } else { "seatpost" }]);
    form
}

fn seating_mode(app: &mut BikeCraftApp, key: &str, mode: &str) -> Outcome {
    if key != "position_control" {
        return Ok(None);
    }
    // Studio's seatingPositionMode handler seeds the mode from the extended setup.
    let setup = &app.doc().drawing.scene["seating_setup_datums"];
    let point = &setup[if mode == "clamp_xy" { "extended_clamp" } else { "extended_saddle_reference" }];
    let position = match mode {
        "manual" => Value::Null,
        "height" => {
            json!({"mode":mode,"height_mm":point.as_array().into_iter().flatten().filter_map(Value::as_f64).map(|x| x*x).sum::<f64>().sqrt()})
        }
        _ => json!({"mode":mode,"x_mm":point[0],"z_mm":point[2]}),
    };
    let lang = app.lang();
    geometry(app, &[], Map::from_iter([("seating_changes".into(), json!({"position_control":position}))]))
        .map_err(|err| localize_seating_error(lang, err))
}

fn apply_seating(d: &Draft<'_>) -> Outcome {
    // Studio's previewPayload: a height target is a position_control change;
    // XY targets use the ground solver. A rigid post clears the dropper travel.
    let control = &d.doc()["seating"]["position_control"];
    let mut changes: Map<_, _> =
        d.pairs().into_iter().filter(|(k, _)| !matches!(*k, "height_mm" | "x_mm" | "z_mm")).map(|(k, v)| (k.into(), v)).collect();
    if changes.get("post_kind") == Some(&json!("rigid")) {
        changes.extend([("dropper_travel_mm".into(), json!(0)), ("dropper_compression_mm".into(), json!(0))]);
    }
    let mut extra = Map::new();
    if let Some(height) = d.get("height_mm") {
        changes.insert("position_control".into(), json!({"mode":"height","height_mm":height}));
    } else if d.get("x_mm").is_some() || d.get("z_mm").is_some() {
        let mode = control["mode"].as_str().unwrap_or("saddle_xy");
        let prefix = if mode == "clamp_xy" { "clamp" } else { "saddle" };
        let fallback_x = seating_xy_value(d.scene(), mode, 'x');
        let fallback_z = seating_xy_value(d.scene(), mode, 'z');
        let x = d.get("x_mm").unwrap_or(&fallback_x);
        let z = d.get("z_mm").unwrap_or(&fallback_z);
        changes.insert("position_control".into(), control.clone());
        extra.insert("ground_targets".into(), json!({(format!("{prefix}_x")):x,(format!("{prefix}_z")):z}));
    }
    extra.insert("seating_changes".into(), json!(changes));
    geometry(d.app, &[], extra).map_err(|err| localize_seating_error(d.app.lang(), err))
}

pub(super) const WHEEL_SIZES: &[(i32, &str)] = &[(622, "700c / 29″"), (584, "650b / 27.5″"), (559, "26″"), (406, "20″"), (451, "20″")];

fn wheels(c: &Ctx) -> Form {
    let mut form = Form::default();
    let long_john = c.app.doc().document["special_frame"]["family"] == "long_john";
    // On marker-based Long John only the rear wheel is editable here: omit the
    // front/rear selector so a pending rear draft cannot be parked behind a
    // read-only refusal view.
    let side = if long_john { "rear" } else { side(c, &mut form) };
    if let Some(part) = special_part(&c.app.doc().document, "wheels", side) {
        let rows = special_handles(c, part);
        if rows.is_empty() {
            form.notes.push(if long_john { long_john_study_note(c) } else { c.t("componenti.special") });
            return form;
        }
        form.diagram = Some("wheels");
        if c.locked() {
            form.notes.push(c.t("drawing.sideLocked"));
        }
        if long_john {
            form.notes.push(long_john_study_note(c));
        }
        let has_rim = rows.iter().any(|(k, _)| k == "rim_bsd_mm");
        let anchor = Anchor::Point(if side == "front" { "front_axle" } else { "rear_axle" });
        let bsd_help = c.t("wheelGuide.bsd");
        let height_help = c.t("wheelGuide.height");
        for (i, (key, value)) in rows.into_iter().enumerate() {
            let letter = match key.as_str() {
                "front_bsd" | "rear_bsd" | "tire_bsd_mm" => 'A',
                "rim_bsd_mm" => 'B',
                "front_tire_height" | "rear_tire_height" | "tire_height_mm" => {
                    if has_rim {
                        'C'
                    } else {
                        'B'
                    }
                }
                _ => char::from(b'A' + i as u8),
            };
            let label = special_field_label(c, &key);
            let mut field = c.num(&key, &label, Unit::Mm, Some(value)).letter(letter).enabled(!c.locked());
            if key.ends_with("_bsd") || key.ends_with("_bsd_mm") {
                field.anchor = Some(anchor);
                field.hint = Some(bsd_help.clone());
            } else if key.ends_with("_tire_height") || key == "tire_height_mm" {
                field.hint = Some(height_help.clone());
            }
            form.push(field);
        }
        return form;
    }
    if !supported(c, &mut form) {
        return form;
    }
    let anchor = Anchor::Point(if side == "front" { "front_axle" } else { "rear_axle" });
    form.diagram = Some("wheels");
    let wheel = &c.app.doc().document["wheels"][side];
    let mounted = wheel.is_object();
    let bsd = if mounted { wheel["rim_bsd_mm"].as_f64() } else { c.geometry()[format!("{side}_bsd")].as_f64() };
    let mut sizes: Vec<_> = WHEEL_SIZES.iter().map(|(mm, name)| (mm.to_string(), format!("{name} · {mm} mm"))).collect();
    let current = WHEEL_SIZES.iter().find(|(mm, _)| bsd == Some(f64::from(*mm))).map(|(mm, _)| mm.to_string());
    sizes.push(("custom".into(), c.t("wheelGuide.custom")));
    form.push(
        c.choice("wheel_size", "wheelGuide.size", sizes, current.as_deref().unwrap_or("custom"))
            .enabled(mounted || !c.locked())
            .hint(c.t("wheelGuide.applySize")),
    );
    if mounted {
        let first = form.fields.len();
        labelled_numbers(
            c,
            &mut form,
            wheel,
            "wheel",
            &[
                "tire_bsd_mm",
                "rim_bsd_mm",
                "tire_height_mm",
                "tire_width_mm",
                "rim_internal_width_mm",
                "rim_width_mm",
                "rim_depth_mm",
                "hub_old_mm",
                "hub_diameter_mm",
                "axle_diameter_mm",
            ],
        );
        for (field, letter) in form.fields[first..].iter_mut().zip('A'..) {
            field.letter = Some(letter);
        }
        form.fields[first].anchor = Some(anchor);
    } else {
        let (bsd, height) = if side == "front" { ("front_bsd", "front_tire_height") } else { ("rear_bsd", "rear_tire_height") };
        form.push(
            c.num(bsd, &format!("geometry.field.{bsd}"), Unit::Mm, c.geometry()[bsd].as_f64()).at(anchor).enabled(!c.locked()).letter('A'),
        );
        form.push(c.geo(height, Unit::Mm).enabled(!c.locked()).letter('C'));
        if side == "rear" {
            form.push(c.geo("rear_tire_width", Unit::Mm).enabled(!c.locked()).letter('D'));
        }
    }
    if !cockpit_blocked(c.app) {
        super::diagram::cockpit_wheels(c, &mut form, side);
    }
    let bsd_help = c.t("wheelGuide.bsd");
    let height_help = c.t("wheelGuide.height");
    for field in &mut form.fields {
        if field.key.ends_with("_bsd") || field.key.ends_with("_bsd_mm") {
            field.hint = Some(bsd_help.clone());
        } else if field.key.ends_with("_tire_height") || field.key == "tire_height_mm" {
            field.hint = Some(height_help.clone());
        }
    }
    inspector(c, &mut form, &[&format!("wheel_{side}"), &format!("hub_{side}"), &format!("rim_{side}"), &format!("tire_{side}")]);
    form
}

fn apply_wheels(d: &Draft<'_>) -> Outcome {
    let side = if d.doc()["special_frame"]["family"] == "long_john" { "rear" } else { selected_side(d.sel) };
    if let Some(part) = special_part(d.doc(), "wheels", side) {
        return apply_special_component(d, part);
    }
    if let Some(outcome) = super::diagram::cockpit_apply_wheels(d) {
        return outcome;
    }
    apply_wheels_base(d)
}

fn apply_wheels_base(d: &Draft<'_>) -> Outcome {
    // Studio's previewPayload separates the frame-only wheel fields from the
    // two mounted wheels, whose inputChanges are nested by position.
    let side = selected_side(d.sel);
    let chosen = d.get("wheel_size").and_then(Value::as_str).and_then(|value| value.parse::<i32>().ok());
    let bsd = chosen.filter(|mm| WHEEL_SIZES.iter().any(|(size, _)| mm == size));
    let mut changes = d.pairs();
    changes.retain(|(key, _)| *key != "wheel_size");
    let mounted = d.doc()["wheels"][side].is_object();
    if let Some(bsd) = bsd {
        let keys: &[_] = if mounted {
            &["rim_bsd_mm", "tire_bsd_mm"]
        } else if side == "front" {
            &["front_bsd"]
        } else {
            &["rear_bsd"]
        };
        changes.retain(|(key, _)| !keys.contains(key));
        changes.extend(keys.iter().map(|key| (*key, json!(bsd))));
    }
    if changes.is_empty() {
        return Ok(None);
    }
    if !mounted {
        return geometry(d.app, &changes, Map::new());
    }
    let changes: Map<_, _> = changes.into_iter().map(|(k, v)| (k.into(), v)).collect();
    let mut extra = Map::from_iter([("wheel_changes".into(), json!({(side):changes}))]);
    keep_cockpit_targets(d.scene(), &mut extra);
    geometry(d.app, &[], extra).map_err(|error| {
        // A rule that names its field and limit is worded from its data (`localize_refusal`).
        if matches!(d.app.engine.failure(error.clone()).core, Some(Some(_))) {
            return error;
        }
        let translations = [
            ("Wheel label or dimensions are out of bounds", "diagram.wheels.bounds"),
            ("Tire BSD differs from rim BSD", "diagram.wheels.mismatch"),
            ("Rim internal width must fit within the rim and tire widths", "diagram.wheels.channel"),
            ("Hub, axle and rim dimensions leave no valid radial section", "diagram.wheels.radial"),
            ("Measured tire dimensions require a measurement reference", "diagram.wheels.reference"),
        ];
        translations
            .iter()
            .find(|(message, key)| error.contains(message) && d.app.lang().has(key))
            .map_or(error, |(_, key)| d.app.lang().t(key).to_owned())
    })
}

const DISC_MOUNTS: &[(&str, &str)] = &[
    ("flat_mount", "componenti.flatMount"),
    ("flat_thru", "componenti.flatThru"),
    ("post_mount", "componenti.postMount"),
    ("is_mount", "componenti.isMount"),
];
const CALIPER: &[(&str, &str)] = &[
    ("radial_length_mm", "brake.caliperRadial"),
    ("cheek_thickness_mm", "brake.caliperCheek"),
    ("tangential_width_mm", "brake.caliperWidth"),
];
const HARDWARE: &[(&str, &str)] = &[
    ("stud_diameter_mm", "brake.studDiameter"),
    ("stud_length_mm", "brake.studLength"),
    ("stud_threaded_length_mm", "brake.studThread"),
    ("nut_head_diameter_mm", "brake.nutHead"),
    ("nut_barrel_diameter_mm", "brake.nutBarrel"),
    ("nut_barrel_length_mm", "brake.nutLength"),
    ("nut_thread_depth_mm", "brake.nutThread"),
    ("min_engagement_mm", "brake.minEngagement"),
    ("nut_bore_depth_mm", "brake.blindDepth"),
];

fn brakes(c: &Ctx) -> Form {
    let mut form = Form::default();
    let side = side(c, &mut form);
    if !supported(c, &mut form) {
        return form;
    }
    let brake = &c.app.doc().document["brakes"][side];
    let kinds = [("disc", "brake.disc"), ("rim", "brake.rim")];
    let kind = brake["kind"].as_str().unwrap_or("disc");
    if brake.is_null() {
        let kind = selector(c, "kind", "brake.type", translated(c, &kinds), "disc");
        form.dimension_view(if kind.value == "rim" { "acc_rim" } else { "acc_disc" });
        form.push(kind);
        action(c, &mut form, "add", "brake.add");
        return form;
    }
    let solved = &c.scene()["brakes"]["sides"][side];
    form.push(choice(c, "kind", "brake.type", &kinds, kind));
    if kind == "rim" {
        form.dimension_view("acc_rim");
        let mount = brake["mount_family"].as_str().unwrap_or("central");
        form.push(choice(c, "mount_family", "brake.rimMount", &[("central", "brake.central"), ("cantilever", "brake.cantilever")], mount));
        accessory_numbers(
            c,
            &mut form,
            brake,
            &[
                ("pad_drop_mm", "brake.padDrop"),
                ("pad_gap_mm", "brake.padGap"),
                ("pad_height_mm", "brake.padHeight"),
                ("pad_length_mm", "brake.padLength"),
            ],
            b'A',
        );
        if mount == "cantilever" {
            accessory_numbers(c, &mut form, brake, &[("boss_spacing_mm", "brake.bossSpacing")], b'E');
        }
        let bridge = &brake["bridge_mount"];
        if bridge.is_null() {
            form.dimension_view("acc_rim_mount");
            accessory_numbers(
                c,
                &mut form,
                brake,
                &[("mount_radius_mm", "brake.rimRadius"), ("mount_setback_mm", "brake.rimSetback"), ("angle_deg", "brake.rimAngle")],
                b'F',
            );
        }
        if side == "rear" {
            form.push(
                choice(
                    c,
                    "bridge",
                    "brake.rearReference",
                    &[("", "brake.free"), ("seat_bridge", "brake.seatBridge"), ("chain_bridge", "brake.chainBridge")],
                    bridge["bridge"].as_str().unwrap_or(""),
                )
                .behaviour(Behaviour::Instant),
            );
            if let Some(face) = bridge["body_side"].as_str() {
                form.push(
                    choice(c, "body_side", "brake.face", &[("positive", "brake.positive"), ("negative", "brake.negative")], face)
                        .behaviour(Behaviour::Instant),
                );
                form.heading(&c.t("brake.hardware"));
                form.dimension_view("acc_brake_stud");
                accessory_numbers(c, &mut form, &bridge["hardware"], &HARDWARE[..3], b'I');
                accessory_numbers(c, &mut form, &bridge["hardware"], &HARDWARE[7..8], b'L');
                form.dimension_view("acc_brake_nut");
                accessory_numbers(c, &mut form, &bridge["hardware"], &HARDWARE[3..7], b'M');
                accessory_numbers(c, &mut form, &bridge["hardware"], &HARDWARE[8..], b'Q');
                let shape = &bridge["hardware"]["nut_shape"];
                form.push(choice(
                    c,
                    "bore_kind",
                    "brake.boreType",
                    &[("", "brake.noShape"), ("through", "brake.through"), ("blind", "brake.blind")],
                    shape["bore_kind"].as_str().unwrap_or(""),
                ));
                form.dimension_view("acc_brake_bore");
                accessory_numbers(
                    c,
                    &mut form,
                    shape,
                    &[("head_height_mm", "brake.headHeight"), ("bore_diameter_mm", "brake.boreDiameter")],
                    b'R',
                );
                if bridge["hardware"].is_object() {
                    action(c, &mut form, "clear_hardware", "brake.clearHardware");
                }
            }
        }
        inspector(c, &mut form, &[&format!("rim_pad_{side}")]);
    } else {
        form.push(choice(c, "mount_family", "brake.mountFamily", DISC_MOUNTS, brake["mount_family"].as_str().unwrap_or("flat_mount")));
        form.dimension_view("acc_disc");
        accessory_numbers(
            c,
            &mut form,
            brake,
            &[
                ("rotor_diameter_mm", "brake.rotorDiameter"),
                ("rotor_thickness_mm", "brake.rotorThickness"),
                ("track_width_mm", "brake.trackWidth"),
                ("rotor_inset_mm", "brake.rotorInset"),
                ("mount_inset_mm", "brake.mountInset"),
                ("mount_radius_mm", "brake.mountRadius"),
            ],
            b'A',
        );
        form.dimension_view("acc_caliper");
        let automatic = brake["caliper_angle_deg"].is_null();
        form.push(c.check("auto_angle", "brake.automaticPlacement", automatic).behaviour(Behaviour::Instant));
        form.push(
            c.num(
                "caliper_angle_deg",
                "brake.caliperAngle",
                Unit::Deg,
                brake["caliper_angle_deg"].as_f64().or_else(|| solved["caliper_angle_deg"].as_f64()),
            )
            .enabled(!automatic)
            .letter('G'),
        );
        form.push(c.check("adapter", "brake.adapter", brake["adapter"] == true));
        form.heading(&c.t("brake.caliperEnvelope"));
        let envelope = envelope(brake);
        accessory_numbers(c, &mut form, &envelope, CALIPER, b'H');
        inspector(c, &mut form, &[&format!("brake_{side}"), &format!("rotor_{side}"), &format!("caliper_{side}")]);
    }
    action(c, &mut form, "remove", "brake.remove");
    form
}

fn envelope(brake: &Value) -> Value {
    brake
        .get("caliper_envelope")
        .filter(|v| v.is_object())
        .cloned()
        .unwrap_or_else(|| json!({"radial_length_mm":16,"cheek_thickness_mm":6,"tangential_width_mm":34}))
}

fn brake_action(app: &mut BikeCraftApp, action: &str) -> Outcome {
    // Studio's bindBrakes calls editSide for add, remove and hardware clear.
    let p = app.panel().unwrap();
    let side = selected_side(&p.sel);
    let change = match action {
        "add" => {
            if p.sel.get("kind").is_some_and(|k| k == "rim") {
                json!({"kind":"rim"})
            } else {
                json!({})
            }
        }
        "remove" => Value::Null,
        "clear_hardware" => {
            let mut bridge = app.doc().document["brakes"][side]["bridge_mount"].clone();
            bridge.as_object_mut().unwrap().remove("hardware");
            json!({"bridge_mount":bridge})
        }
        _ => return Ok(None),
    };
    edit(app, "assembly.brakes", "changes", json!({(side):change}))
}

fn brake_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    let side = selected_side(&app.panel().unwrap().sel);
    let change = match key {
        "auto_angle" => {
            json!({"caliper_angle_deg":if value == "true" { Value::Null } else { app.doc().drawing.scene["brakes"]["sides"][side]["caliper_angle_deg"].clone() }})
        }
        "bridge" | "body_side" => {
            let mut mount = app.doc().document["brakes"][side]["bridge_mount"].clone();
            if key == "bridge" && value.is_empty() {
                mount = Value::Null;
            } else {
                if mount.is_null() {
                    mount = json!({"body_side":"positive"});
                }
                mount[key] = json!(value);
            }
            json!({"bridge_mount":mount})
        }
        _ => return Ok(None),
    };
    edit(app, "assembly.brakes", "changes", json!({(side):change}))
}

fn apply_brakes(d: &Draft<'_>) -> Outcome {
    // Studio's brakes.changes: a type change seeds the new kind, and caliper
    // envelope or bridge hardware edits send the complete nested object.
    let side = selected_side(d.sel);
    let brake = &d.doc()["brakes"][side];
    let mut changes = Map::new();
    if let Some(kind) = d.get("kind") {
        changes.insert("kind".into(), kind.clone());
    } else {
        let mut caliper = envelope(brake);
        let mut mount = brake["bridge_mount"].clone();
        let mut hardware = mount["hardware"].clone();
        let mut shape = hardware["nut_shape"].clone();
        let mut caliper_dirty = false;
        let mut hardware_dirty = false;
        for (key, value) in d.pairs() {
            if CALIPER.iter().any(|(k, _)| k == &key) {
                caliper[key] = value;
                caliper_dirty = true;
            } else if HARDWARE.iter().any(|(k, _)| k == &key) {
                hardware[key] = value;
                hardware_dirty = true;
            } else if matches!(key, "bore_kind" | "head_height_mm" | "bore_diameter_mm") {
                shape[key] = value;
                hardware_dirty = true;
            } else {
                changes.insert(key.into(), value);
            }
        }
        if caliper_dirty {
            changes.insert("caliper_envelope".into(), caliper);
        }
        if hardware_dirty {
            // The core needs every dimension once there is hardware (none after "Clear
            // hardware"): name the missing ones rather than send a partial object.
            let lang = d.app.lang();
            let missing: Vec<&str> = HARDWARE
                .iter()
                .filter(|(k, _)| *k != "nut_bore_depth_mm" && !hardware[*k].is_number())
                .map(|(_, label)| lang.t(label))
                .collect();
            if !missing.is_empty() {
                return Err(lang.f("fit.missing", &[("labels", &missing.join(", "))]));
            }
            if shape["bore_kind"] == "through" {
                if let Some(fields) = hardware.as_object_mut() {
                    fields.remove("nut_bore_depth_mm");
                }
            }
            if shape["bore_kind"].as_str().is_some_and(|v| !v.is_empty()) {
                hardware["nut_shape"] = shape;
            } else if let Some(fields) = hardware.as_object_mut() {
                fields.remove("nut_shape");
            }
            mount["hardware"] = hardware;
            changes.insert("bridge_mount".into(), mount);
            return edit(d.app, "assembly.brakes", "changes", json!({(side):changes}));
        }
    }
    geometry(d.app, &[], Map::from_iter([("brake_changes".into(), json!({(side):changes}))]))
}

const TUBES: &[(&str, &str)] = &[
    ("down_tube", "attachment.tube.down_tube"),
    ("seat_tube", "attachment.tube.seat_tube"),
    ("top_tube", "attachment.tube.top_tube"),
    ("head_tube", "attachment.tube.head_tube"),
    ("fork_left", "attachment.tube.fork_left"),
    ("fork_right", "attachment.tube.fork_right"),
];
const REFERENCE: &[(&str, &str)] = &[("start", "attachment.start"), ("end", "attachment.end")];
pub(crate) const FENDER: &[(&str, &str)] = &[
    ("gap_mm", "fender.gap"),
    ("inner_width_mm", "fender.width"),
    ("start_deg", "fender.start"),
    ("sweep_deg", "fender.sweep"),
    ("lip_depth_mm", "fender.edgeDepth"),
    ("fixed_inner_radius_mm", "fender.radius"),
    ("thickness_mm", "fender.thickness"),
];
const FENDER_STAY: &[(&str, &str)] = &[
    ("angle_deg", "fender.contact"),
    ("diameter_mm", "fender.rod"),
    ("eyelet_x_mm", "fender.eyeletX"),
    ("eyelet_z_mm", "fender.eyeletZ"),
    ("eyelet_outboard_mm", "fender.eyeletY"),
];
pub(crate) const PUMP: &[(&str, &str)] = &[
    ("distance_mm", "pump.distance"),
    ("offset_mm", "pump.offset"),
    ("extended_length_mm", "pump.length"),
    ("compression_mm", "pump.compression"),
    ("travel_mm", "pump.travel"),
    ("barrel_diameter_mm", "pump.diameter"),
    ("clock_deg", "pump.clock"),
    ("tilt_deg", "pump.tilt"),
    ("head_roll_deg", "pump.headRoll"),
];
pub(crate) const RACK: &[(&str, &str)] = &[
    ("deck_height_mm", "rack.height"),
    ("deck_offset_mm", "rack.offset"),
    ("deck_length_mm", "rack.length"),
    ("deck_width_mm", "rack.width"),
    ("lower_radius_mm", "rack.lowerRadius"),
    ("lower_angle_deg", "rack.lowerAngle"),
    ("lower_outboard_mm", "rack.lowerOffset"),
    ("upper_outboard_mm", "rack.upperOffset"),
    ("rod_diameter_mm", "rack.rod"),
    ("deck_thickness_mm", "rack.deckThickness"),
    ("deck_pitch_deg", "rack.tilt"),
];
pub(crate) const BOTTLE: &[(&str, &str)] = &[
    ("distance_mm", "attachment.distance"),
    ("clock_deg", "attachment.clock"),
    ("spacing_mm", "attachment.spacing"),
    ("boss_diameter_mm", "attachment.bossDiameter"),
    ("boss_height_mm", "attachment.bossHeight"),
    ("bottle_diameter_mm", "attachment.bottleDiameter"),
    ("bottle_height_mm", "attachment.bottleHeight"),
    ("bottle_offset_mm", "attachment.bottleBase"),
];
const BAGS: &[(&str, &str)] = &[
    ("frame_bag", "cargo.bag.title"),
    ("rack_load", "cargo.load.title"),
    ("pannier_left", "cargo.pannier.left"),
    ("pannier_right", "cargo.pannier.right"),
];

pub(crate) fn default_accessory(cmd: &str, subject: &str, doc: &Value) -> Value {
    let topo = &engine::geometry(doc)["topology"];
    let tube = |default: &str, omitted: &str| if topo[omitted] == true { json!("seat_tube") } else { json!(default) };
    match cmd {
        "bottles" => {
            let host = tube("down_tube", "omit_down_tube");
            json!({"tube":host,"equipment":"bottle","count":2,"reference":"start","distance_mm":130,
                "clock_deg":if host == "seat_tube" {-90} else {90},"spacing_mm":64,"boss_diameter_mm":10,
                "boss_height_mm":6,"bottle_diameter_mm":74,"bottle_height_mm":190,"bottle_offset_mm":-20})
        }
        "fenders" => json!({"gap_mm":10,"inner_width_mm":60,"start_deg":35,"sweep_deg":150,"lip_depth_mm":12,
            "thickness_mm":1.5,"fixed_inner_radius_mm":null,"stay":null}),
        "pump" => json!({"tube":tube("top_tube","omit_top_tube"),"reference":"start","distance_mm":40,"offset_mm":6,
            "extended_length_mm":390,"compression_mm":10,"travel_mm":30,"barrel_diameter_mm":26,"clock_deg":-90,
            "tilt_deg":0,"head_roll_deg":0,"head_at_anchor":true}),
        "rack" => json!({"deck_height_mm":380,"deck_offset_mm":-55,"deck_length_mm":300,"deck_width_mm":125,
            "lower_reference":"dropout","lower_radius_mm":16,"lower_angle_deg":135,"lower_outboard_mm":4,
            "upper_fraction":0.32,"upper_outboard_mm":5,"rod_diameter_mm":10,"deck_thickness_mm":6,"deck_pitch_deg":0}),
        "bags" => match subject {
            "frame_bag" => json!({"width_mm":64,"gap_mm":12,"offset_x_mm":0,"offset_z_mm":0,"outline_mm":null,"area_percent":null}),
            "rack_load" => json!({"length_mm":240,"width_mm":100,"height_mm":120,"offset_mm":0,"lateral_mm":0}),
            _ => json!({"length_mm":260,"width_mm":110,"height_mm":300,"offset_mm":-15,"drop_mm":25,"rail_gap_mm":12}),
        },
        _ => Value::Null,
    }
}

fn fender_stay() -> Value {
    json!({"angle_deg":140,"diameter_mm":4,"eyelet_x_mm":0,"eyelet_z_mm":0,"eyelet_outboard_mm":5})
}

fn mounts(doc: &Value) -> Vec<Value> {
    doc["accessories"].as_array().cloned().unwrap_or_default()
}

fn accessory<'a>(cmd: &str, subject: &str, doc: &'a Value) -> &'a Value {
    match cmd {
        "bottles" => doc["accessories"].as_array().into_iter().flatten().find(|row| row["id"] == subject).unwrap_or(&Value::Null),
        "fenders" => &doc["fenders"][subject],
        "bags" => &doc["cargo"][subject],
        "rack" => &doc["rack"],
        _ => &doc["pump"],
    }
}

fn accessory_subject(cmd: &str, sel: &BTreeMap<String, String>, doc: &Value) -> String {
    match cmd {
        "bottles" => sel.get("mount").filter(|id| accessory(cmd, id, doc).is_object()).cloned().unwrap_or_default(),
        "fenders" => selected_side(sel).into(),
        "bags" => sel.get("cargo").filter(|id| BAGS.iter().any(|(key, _)| key == id)).cloned().unwrap_or_else(|| "frame_bag".into()),
        _ => String::new(),
    }
}

fn tube_options(c: &Ctx, pump: bool) -> Vec<(String, String)> {
    let topo = &c.geometry()["topology"];
    TUBES
        .iter()
        .filter(|(tube, _)| match *tube {
            "top_tube" => topo["omit_top_tube"] != true,
            "down_tube" => topo["omit_down_tube"] != true,
            "seat_tube" => true,
            "head_tube" => !pump,
            _ => !pump && c.app.doc().document["front_end"].is_object(),
        })
        .map(|(key, label)| ((*key).into(), c.t(label)))
        .collect()
}

fn accessory_controls(c: &Ctx, form: &mut Form, cmd: &str, subject: &str, saved: &Value) {
    if saved.is_null() {
        let label = match cmd {
            "bottles" => "attachment.new",
            "fenders" => "componenti.add",
            "pump" => "pump.configure",
            "rack" => "rack.configure",
            "bags" if subject == "frame_bag" => "cargo.bag.configure",
            "bags" if subject == "rack_load" => "cargo.load.configure",
            _ => "componenti.add",
        };
        action(c, form, "add", label);
    } else {
        action(c, form, "remove", "componenti.remove");
    }
}

fn bottles(c: &Ctx) -> Form {
    let mut form = Form::default();
    let doc = &c.app.doc().document;
    let mut options = vec![(String::new(), c.t("attachment.new"))];
    options.extend(mounts(doc).into_iter().filter(|row| !row["trunnions"].is_object()).filter_map(|row| {
        let id = row["id"].as_str()?;
        let tube = row["tube"].as_str()?;
        Some((id.into(), format!("{} · {}", super::record_names::record(c.lang, doc, super::record_names::Of::Mount, id), super::features::tube_label(c, tube))))
    }));
    let pick = selector(c, "mount", "componenti.mount", options, "");
    let subject = pick.value.clone();
    form.push(pick);
    if !supported(c, &mut form) {
        return form;
    }
    let saved = accessory("bottles", &subject, doc);
    if saved.is_null() && mounts(doc).len() >= 24 {
        form.notes.push(c.t("componenti.mountLimit"));
        return form;
    }
    let fallback = default_accessory("bottles", &subject, doc);
    let row = if saved.is_null() { &fallback } else { saved };
    form.push(c.choice("tube", "attachment.tube", tube_options(c, false), row["tube"].as_str().unwrap_or("")));
    form.push(choice(
        c,
        "equipment",
        "attachment.equipment",
        &[("bosses", "attachment.bosses"), ("cage", "attachment.cage"), ("bottle", "attachment.bottle")],
        row["equipment"].as_str().unwrap_or("bottle"),
    ));
    form.push(choice(
        c,
        "count",
        "attachment.bossCount",
        &[("1", "attachment.one"), ("2", "attachment.two"), ("3", "attachment.three")],
        &row["count"].to_string(),
    ));
    form.dimension_view("acc_bottle");
    // A feature placement (#225) owns its tube position and rotation.
    if row["placement"].is_object() {
        form.info("placement", &c.t("features.placement"), super::features::summary(c, &row["placement"]));
        accessory_numbers(c, &mut form, row, &BOTTLE[2..5], b'C');
    } else {
        form.push(choice(c, "reference", "attachment.reference", REFERENCE, row["reference"].as_str().unwrap_or("start")));
        accessory_numbers(c, &mut form, row, &BOTTLE[..5], b'A');
    }
    form.dimension_view("acc_bottle_body");
    accessory_numbers(c, &mut form, row, &BOTTLE[5..], b'F');
    accessory_controls(c, &mut form, "bottles", &subject, saved);
    let report = c.scene()["accessories"]["mounts"].as_array().into_iter().flatten().find(|m| m["id"] == subject);
    if let Some(r) = report {
        let key = match r["equipment_status"].as_str() {
            Some("incompatible") if row["count"] == 1 => "attachment.needsBosses",
            Some("incompatible") => "attachment.misaligned",
            Some("aligned") => "attachment.aligned",
            _ => "attachment.m5",
        };
        form.notes.push(c.lang.f(key, &[("mm", &r["max_center_error_mm"].to_string()), ("degrees", &r["max_axis_error_deg"].to_string())]));
    }
    inspector(
        c,
        &mut form,
        &[&format!("accessory_mount:{subject}"), &format!("accessory_boss:{subject}"), &format!("accessory_cage:{subject}")],
    );
    form
}

fn fenders(c: &Ctx) -> Form {
    let mut form = Form::default();
    let side = side(c, &mut form);
    if !supported(c, &mut form) {
        return form;
    }
    let doc = &c.app.doc().document;
    let saved = accessory("fenders", side, doc);
    let fallback = default_accessory("fenders", side, doc);
    let row = if saved.is_null() { &fallback } else { saved };
    form.dimension_view("acc_fender");
    for (letter, index) in (b'A'..).zip([0, 2, 3, 5]) {
        accessory_numbers(c, &mut form, row, &FENDER[index..=index], letter);
    }
    form.dimension_view("acc_fender_section");
    for (letter, index) in (b'E'..).zip([1, 4, 6]) {
        accessory_numbers(c, &mut form, row, &FENDER[index..=index], letter);
    }
    form.dimension_view("acc_fender_stay");
    form.push(c.check("with_stays", "fender.withStays", row["stay"].is_object()));
    accessory_numbers(c, &mut form, &row.get("stay").filter(|v| v.is_object()).cloned().unwrap_or_else(fender_stay), FENDER_STAY, b'H');
    let result = &c.scene()["fenders"]["sides"][side];
    if let Some(crown) = result["crown_clearance_mm"].as_f64() {
        let clearance = &result["shell_clearance"];
        let mut state = clearance["status"].as_str().unwrap_or("clear");
        if state == "overlap" && crown >= 0.0 {
            state = "overlapSides";
        }
        let value = if state == "overlap" { crown } else { clearance["minimum_mm"].as_f64().unwrap_or(crown) };
        let shown = super::format(c.lang, c.units, Unit::Mm, value);
        form.notes.push(c.lang.f(&format!("fender.state.{state}"), &[("mm", &shown)]));
    }
    accessory_controls(c, &mut form, "fenders", side, saved);
    inspector(c, &mut form, &[&format!("fender_{side}")]);
    form
}

fn pump(c: &Ctx) -> Form {
    let mut form = Form::default();
    if !supported(c, &mut form) {
        return form;
    }
    let doc = &c.app.doc().document;
    let saved = accessory("pump", "", doc);
    let fallback = default_accessory("pump", "", doc);
    let row = if saved.is_null() { &fallback } else { saved };
    form.push(c.choice("tube", "attachment.tube", tube_options(c, true), row["tube"].as_str().unwrap_or("")));
    form.push(choice(c, "reference", "attachment.reference", REFERENCE, row["reference"].as_str().unwrap_or("start")));
    form.dimension_view("acc_pump");
    accessory_numbers(c, &mut form, row, &PUMP[..5], b'A');
    form.push(c.check("head_at_anchor", "pump.headAtAnchor", row["head_at_anchor"] == true));
    form.dimension_view("acc_pump_angles");
    accessory_numbers(c, &mut form, row, &PUMP[5..], b'F');
    if let Some(length) = c.scene()["pump"]["installed_length_mm"].as_f64() {
        form.notes.push(c.lang.f("pump.installedLength", &[("mm", &super::format(c.lang, c.units, Unit::Mm, length))]));
    }
    accessory_controls(c, &mut form, "pump", "", saved);
    clearance_table(c, &mut form, &c.scene()["pump"]["clearance"], "pump.stage.", "attachment.clearance.");
    inspector(c, &mut form, &["frame_pump"]);
    form
}

fn rack(c: &Ctx) -> Form {
    let mut form = Form::default();
    if !supported(c, &mut form) {
        return form;
    }
    let doc = &c.app.doc().document;
    let saved = accessory("rack", "", doc);
    let fallback = default_accessory("rack", "", doc);
    let row = if saved.is_null() { &fallback } else { saved };
    form.dimension_view("acc_rack");
    accessory_numbers(c, &mut form, row, &RACK[..4], b'A');
    accessory_numbers(c, &mut form, row, &RACK[9..], b'E');
    form.dimension_view("acc_rack_stays");
    accessory_numbers(c, &mut form, row, &RACK[4..9], b'G');
    form.push(choice(
        c,
        "lower_reference",
        "rack.lowerReference",
        &[("dropout", "rack.dropout"), ("axle", "rack.axle")],
        row["lower_reference"].as_str().unwrap_or("dropout"),
    ));
    form.push(c.num("upper_fraction", "rack.upperPosition", Unit::Pct, row["upper_fraction"].as_f64()).letter('L'));
    accessory_controls(c, &mut form, "rack", "", saved);
    clearance_table(c, &mut form, &c.scene()["rack"]["clearance"], "rack.target.", "attachment.clearance.");
    inspector(c, &mut form, &["rear_rack"]);
    form
}

fn front_deck_length(app: &BikeCraftApp) -> Option<f64> {
    let rail = app.doc().drawing.parts.iter().find(|part| matches!(part.id.as_str(), "deck-rail-left" | "extra:deck-rail-left"))?;
    Some(rail.length? + 30.0)
}

fn front_deck(c: &Ctx, form: &mut Form) {
    // Studio's front-cargo.js shows deck dimensions and the solved wheelbase
    // in the frame launch editor. After launch the topology owns the deck.
    let geo = c.geometry();
    let scene = c.scene();
    let title = geo["front_cargo"]["family"].as_str().unwrap_or("long_john");
    form.dimension_view("acc_front_deck");
    form.heading(&c.t(&format!("cargo.family.{title}")));
    let joint = geo["topology"]["joints"].as_array().into_iter().flatten().find(|row| row["id"] == "deck-back-left");
    let height = joint
        .and_then(|row| row["position_mm"][2].as_f64())
        .zip(scene["ground_controls"]["bb_height"].as_f64())
        .map(|(z, bb)| z + bb + 15.0);
    for ((key, value), letter) in [
        ("deck_length_mm", front_deck_length(c.app)),
        ("deck_height_mm", height),
        ("front_bsd", geo["front_bsd"].as_f64()),
        ("wheelbase_mm", scene["metrics"]["wheelbase_mm"].as_f64()),
    ]
    .into_iter()
    .zip('A'..='D')
    {
        form.push(Field::new(key, c.t(&format!("cargo.field.{key}")), Kind::Info, c.mm(value)).letter(letter));
    }
    if let Some(angle) = geo["head_angle"].as_f64() {
        form.push(
            Field::new(
                "head_angle",
                c.t("cargo.field.head_angle"),
                Kind::Info,
                format!("{}°", super::format(c.lang, c.units, Unit::Deg, angle)),
            )
            .letter('E'),
        );
    }
}

fn bags(c: &Ctx) -> Form {
    let mut form = Form::default();
    let mut options = translated(c, BAGS);
    let default = if let Some(family) = c.geometry()["front_cargo"]["family"].as_str() {
        options.insert(0, ("front_deck".into(), c.t(&format!("cargo.family.{family}"))));
        "front_deck"
    } else {
        "frame_bag"
    };
    let pick = selector(c, "cargo", "componenti.cargo", options, default);
    let subject = pick.value.clone();
    form.push(pick);
    if subject == "front_deck" {
        front_deck(c, &mut form);
        return form;
    }
    if !supported(c, &mut form) {
        return form;
    }
    let doc = &c.app.doc().document;
    form.dimension_view(match subject.as_str() {
        "frame_bag" => "acc_bag",
        "rack_load" => "acc_load",
        _ => "acc_pannier",
    });
    if subject != "frame_bag" && doc["rack"].is_null() {
        form.notes.push(c.t("cargo.error.rack"));
        return form;
    }
    let saved = accessory("bags", &subject, doc);
    let fallback = default_accessory("bags", &subject, doc);
    let row = if saved.is_null() { &fallback } else { saved };
    let report = &c.scene()["cargo"][&subject];
    if subject == "frame_bag" {
        accessory_numbers(
            c,
            &mut form,
            row,
            &[
                ("width_mm", "cargo.field.width"),
                ("gap_mm", "cargo.bag.gap"),
                ("offset_x_mm", "cargo.field.forward"),
                ("offset_z_mm", "cargo.bag.up"),
            ],
            b'A',
        );
        form.push(
            c.num("area_percent", "cargo.bag.areaPercent", Unit::Percent, row["area_percent"].as_f64())
                .hint(c.t("cargo.bag.areaHelp"))
                .letter('E'),
        );
        if let Some(area) = report["available_side_area_mm2"].as_f64() {
            form.push(
                Field::new(
                    "available_area",
                    if c.lang.has("diagram.acc_bag.available_label") {
                        c.t("diagram.acc_bag.available_label")
                    } else {
                        super::clean(&c.t("cargo.bag.areaPercent"))
                    },
                    Kind::Info,
                    format!("{} cm²", c.lang.number(area / 100.0, 1)),
                )
                .letter('F'),
            );
        }
        let custom = row["outline_mm"].is_array();
        let mode = c.sel("outline_editor", if custom { "custom" } else { "auto" });
        form.push(selector(
            c,
            "outline_editor",
            "cargo.bag.custom",
            translated(c, &[("auto", "componenti.no"), ("custom", "componenti.yes")]),
            if custom { "custom" } else { "auto" },
        ));
        if custom && mode == "auto" {
            action(c, &mut form, "clear_outline", "componenti.clearOutline");
        }
        let solved = report["primitives"][0]["outline_mm"].as_array();
        let source = row["outline_mm"].as_array().or(solved);
        if mode == "custom" {
            let count = source.map_or(3, Vec::len).clamp(3, 12);
            let field = selector(
                c,
                "vertices",
                "componenti.vertices",
                (3..=12).map(|i| (i.to_string(), i.to_string())).collect(),
                &count.to_string(),
            );
            let count = field.value.parse::<usize>().unwrap_or(count);
            form.push(field);
            for i in 0..count {
                form.dimension_view("acc_vertex");
                let point = source.and_then(|rows| rows.get(i)).unwrap_or(&Value::Null);
                for (index, label, offset) in [(0, "cargo.bag.vertexX", "offset_x_mm"), (1, "cargo.bag.vertexZ", "offset_z_mm")] {
                    let v = point[index].as_f64().map(|n| if custom { n } else { n - row[offset].as_f64().unwrap_or(0.0) });
                    let mut field = c.num(&format!("vertex_{i}_{index}"), label, Unit::Mm, v);
                    field.label = format!("{} · {}", i + 1, field.label);
                    form.push(field.letter(if index == 0 { 'X' } else { 'Z' }));
                }
            }
            action(c, &mut form, "save_outline", "cargo.bag.save");
        }
    } else {
        accessory_numbers(
            c,
            &mut form,
            row,
            &[
                ("length_mm", "cargo.field.length"),
                ("width_mm", "cargo.field.width"),
                ("height_mm", "cargo.field.height"),
                ("offset_mm", "cargo.field.forward"),
            ],
            b'A',
        );
        if subject == "rack_load" {
            accessory_numbers(c, &mut form, row, &[("lateral_mm", "cargo.load.left")], b'E');
        } else {
            accessory_numbers(c, &mut form, row, &[("drop_mm", "cargo.pannier.drop"), ("rail_gap_mm", "cargo.pannier.edgeGap")], b'E');
            let mirror = if subject == "pannier_left" { "pannier_right" } else { "pannier_left" };
            if doc["cargo"][mirror].is_object() {
                action(c, &mut form, "mirror", "cargo.pannier.copy");
            }
        }
    }
    accessory_controls(c, &mut form, "bags", &subject, saved);
    clearance_table(c, &mut form, &report["clearance"], "cargo.target.", "cargo.clearance.");
    inspector(c, &mut form, &[&subject]);
    form
}

fn clearance_table(c: &Ctx, form: &mut Form, report: &Value, targets: &str, statuses: &str) {
    let rows = report
        .as_object()
        .into_iter()
        .flatten()
        .map(|(id, result)| {
            let label = match (c.lang.find(&format!("{targets}{id}")), id.strip_suffix("_bottle")) {
                (Some(label), _) => label.into(),
                (None, Some(mount)) => c.lang.f("cargo.target.bottle", &[("id", &super::record_names::id_in_text(c.lang, &c.app.doc().document, super::record_names::Of::Mount, mount))]),
                (None, None) => id.clone(),
            };
            let lower = result["lower_mm"].as_f64();
            let shown = lower.map_or_else(String::new, |v| super::format(c.lang, c.units, Unit::Mm, (v * 100.0).floor() / 100.0));
            let state = result["status"].as_str().unwrap_or("");
            let key = format!("{statuses}{state}");
            let text = c.lang.f(&key, &[("distance", &shown), ("mm", &shown)]);
            vec![label, if text == key && state == "overlap" { c.lang.f("pump.overlap", &[("mm", &shown)]) } else { text }]
        })
        .collect();
    table(c, form, "clearance", "componenti.clearance", &["catalogPreset.component", "componenti.clearance"], rows);
}

fn save_accessory(app: &BikeCraftApp, cmd: &str, subject: &str, value: Value) -> Outcome {
    // Studio's bindAccessories sends the full mounts list. bindFenders and
    // bindCargo send a record by slot. bindRack and bindPump send a single record.
    let doc = &app.doc().document;
    match cmd {
        "bottles" => {
            let mut list = mounts(doc);
            let existing = list.iter().position(|row| row["id"] == subject);
            if value.is_null() {
                if let Some(index) = existing {
                    list.remove(index);
                }
            } else {
                let mut value = value;
                if let Some(index) = existing {
                    value["id"] = json!(subject);
                    list[index] = value;
                } else {
                    let id = (1..=25)
                        .map(|i| format!("attacco-{i}"))
                        .find(|id| list.iter().all(|row| row["id"] != *id))
                        .ok_or_else(|| app.lang().t("componenti.mountLimit").to_string())?;
                    value["id"] = json!(id);
                    list.push(value);
                }
            }
            edit(app, "assembly.accessories", "mounts", json!(list))
        }
        "fenders" => edit(app, "assembly.fenders", "changes", json!({(subject):value})),
        "pump" => edit(app, "assembly.pump", "changes", value),
        "rack" => edit(app, "assembly.rack", "changes", value),
        _ => edit(app, "assembly.cargo", "changes", json!({(subject):value})),
    }
}

fn accessory_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let p = app.panel().unwrap();
    let cmd = p.cmd;
    let current = &app.doc().document;
    let subject = accessory_subject(cmd, &p.sel, current);
    let form = super::build(app, cmd, &p.sel);
    if matches!(key, "add" | "save_outline" | "clear_outline") {
        if let Some((document, _)) = super::apply(app, cmd, &form, &p.draft, &p.sel)? {
            return Ok(Some(document));
        }
    }
    let value = match key {
        "add" => default_accessory(cmd, &subject, current),
        "save_outline" | "clear_outline" => {
            let saved = accessory(cmd, &subject, current);
            let mut record = if saved.is_null() { default_accessory(cmd, &subject, current) } else { saved.clone() };
            update_outline(app, &form, &p.draft, &mut record)?;
            record
        }
        "remove" => Value::Null,
        "mirror" => {
            let mirror = if subject == "pannier_left" { "pannier_right" } else { "pannier_left" };
            let source = &current["cargo"][mirror];
            let mut copied = p.draft.clone();
            for (field, text) in form.fields.iter().zip(&mut copied) {
                if let (Some(unit), Some(value)) = (field.unit(), source[&field.key].as_f64()) {
                    *text = super::format(app.lang(), app.settings.units, unit, value);
                }
            }
            // Studio fills the editor from the opposite pannier for review.
            app.panel_mut().unwrap().draft = copied;
            return Ok(None);
        }
        _ => return Ok(None),
    };
    save_accessory(app, cmd, &subject, value)
}

fn apply_accessory(d: &Draft<'_>) -> Outcome {
    let subject = accessory_subject(d.cmd, d.sel, d.doc());
    let saved = accessory(d.cmd, &subject, d.doc());
    let mut record = if saved.is_null() { default_accessory(d.cmd, &subject, d.doc()) } else { saved.clone() };
    let mut stay = record.get("stay").filter(|v| v.is_object()).cloned().unwrap_or_else(fender_stay);
    for (key, value) in d.pairs() {
        match key {
            "count" => record[key] = json!(value.as_str().and_then(|v| v.parse::<u8>().ok())),
            "with_stays" | "custom_outline" => {}
            _ if key.starts_with("vertex_") => {}
            _ if d.cmd == "fenders" && FENDER_STAY.iter().any(|(k, _)| k == &key) => stay[key] = value,
            _ => record[key] = value,
        }
    }
    if d.cmd == "bottles" && d.get("tube").is_some() && d.get("clock_deg").is_none() {
        let clock = |tube: &Value| match tube.as_str() {
            Some("down_tube") => 90,
            Some("seat_tube" | "top_tube") => -90,
            Some("fork_right") => 180,
            _ => 0,
        };
        let original = if saved.is_null() { default_accessory(d.cmd, &subject, d.doc()) } else { saved.clone() };
        if original["clock_deg"].as_f64() == Some(f64::from(clock(&original["tube"]))) {
            record["clock_deg"] = json!(clock(&record["tube"]));
        }
    }
    if d.cmd == "fenders" {
        record["stay"] = if d.text("with_stays").as_deref() == Some("true") { stay } else { Value::Null };
        if record["fixed_inner_radius_mm"].is_number() && record["gap_mm"].as_f64().is_some_and(|v| !(-12.0..=75.0).contains(&v)) {
            record.as_object_mut().unwrap().remove("gap_mm");
        }
    }
    if subject == "frame_bag" {
        update_outline(d.app, d.form, d.draft, &mut record)?;
    }
    save_accessory(d.app, d.cmd, &subject, record)
}

fn update_outline(app: &BikeCraftApp, form: &Form, draft: &[String], record: &mut Value) -> Result<(), String> {
    if form.field("outline_editor").is_some_and(|field| field.value == "custom") {
        let vertices = form.fields.iter().zip(draft).filter(|(f, _)| f.key.starts_with("vertex_"));
        let points: Vec<_> = vertices
            .map(|(field, text)| {
                if field.value == *text && record["outline_mm"].is_array() {
                    let mut key = field.key.split('_').skip(1).filter_map(|v| v.parse::<usize>().ok());
                    if let Some(v) = key.next().zip(key.next()).and_then(|(i, axis)| record["outline_mm"][i][axis].as_f64()) {
                        return Ok(v);
                    }
                }
                super::parse(app.settings.units, Unit::Mm, text).ok_or_else(|| app.lang().t("componenti.vertexRequired").to_string())
            })
            .collect::<Result<_, _>>()?;
        record["outline_mm"] = json!(points.as_chunks::<2>().0);
        record["area_percent"] = Value::Null;
    } else {
        record["outline_mm"] = Value::Null;
    }
    Ok(())
}

type Inspection = Result<Vec<Vec<String>>, String>;
/// The last inspection: document, language, slots and its rows.
type Inspected = Option<(Value, String, Vec<String>, Inspection)>;

thread_local! {
    // Forms are rebuilt every frame: keep the inspector's rows for the last
    // document, language and slots, so inspect and validate run once per change.
    static INSPECTED: std::cell::RefCell<Inspected> = const { std::cell::RefCell::new(None) };
    static INSPECTIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many times the inspector has run the core on this thread (tests:
/// repaints must not).
#[doc(hidden)]
pub fn inspections() -> usize {
    INSPECTIONS.get()
}

fn inspector(c: &Ctx, form: &mut Form, slots: &[&str]) {
    let doc = &c.app.doc().document;
    let has_binding = slots.iter().any(|slot| doc["component_presets"].get(*slot).is_some());
    if !has_binding {
        return;
    }
    let lang = c.app.lang().code();
    let inspection = INSPECTED.with_borrow_mut(|cached| {
        if let Some((document, language, keys, rows)) = cached.as_ref() {
            if document == doc && language == lang && keys.iter().map(String::as_str).eq(slots.iter().copied()) {
                return rows.clone();
            }
        }
        let rows = inspect(c, doc, slots);
        if !super::ciclista::asking() {
            *cached = Some((doc.clone(), lang.into(), slots.iter().map(|slot| slot.to_string()).collect(), rows.clone()));
        }
        rows
    });
    match inspection {
        Ok(rows) => {
            table(c, form, "binding", "library.parameters", &["catalogPreset.component", "library.part", "componenti.status"], rows)
        }
        Err(message) => form.notes.push(message),
    }
}

fn inspect(c: &Ctx, doc: &Value, slots: &[&str]) -> Inspection {
    // The Studio library calls inspect for mounted bindings. Validate each
    // portable preset of the active part, and show its status alongside its name.
    INSPECTIONS.set(INSPECTIONS.get() + 1);
    let result = c.app.engine.query("component.inspect", json!({"document":doc}))?;
    let mut rows = Vec::new();
    for &slot in slots {
        let binding = &doc["component_presets"][slot];
        if binding.is_null() {
            continue;
        }
        if binding["catalog_version"] == 1 {
            let name = snapshot_name(binding);
            let status = if catalog_matches(doc, slot, binding) { "library.state.matching" } else { "library.state.modified" };
            rows.push(vec![slot_label(c, slot), name, c.t(status)]);
            continue;
        }
        let status = result["bindings"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|row| row["slot"] == slot)
            .and_then(|row| row["status"].as_str())
            .unwrap_or("unsupported_generator");
        let valid = c.app.engine.query("component.validate", json!({"preset":binding}));
        rows.push(vec![
            slot_label(c, slot),
            string(binding, "name").into(),
            match valid {
                Ok(_) => c.t(&format!("library.state.{status}")),
                Err(error) => error,
            },
        ]);
    }
    Ok(rows)
}

const CATALOG_SLOTS: &[&str] = &[
    "rear_dropout",
    "fork",
    "headset",
    "stem",
    "handlebar",
    "seatpost",
    "hub_front",
    "hub_rear",
    "rotor_front",
    "rotor_rear",
    "caliper_front",
    "caliper_rear",
    "crankset",
    "cassette",
];

pub(super) fn string<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}

fn family(slot: &str) -> &str {
    slot.strip_suffix("_front").or_else(|| slot.strip_suffix("_rear")).unwrap_or(slot)
}

fn slot_label(c: &Ctx, slot: &str) -> String {
    if let Some((_, id)) = slot.split_once(':') {
        let document = &c.app.doc().document;
        // A fitting is told apart from the others, by the tube it is on now.
        let guides = document["cables"]["guides"].as_array();
        if guides.is_some_and(|rows| rows.iter().any(|row| row["id"] == id)) {
            return super::record_names::guide(c.lang, &c.app.tubes(), document, id);
        }
        return super::record_names::part(c.lang, document, id);
    }
    let library = format!("library.family.{slot}");
    let translated = c.t(&library);
    if translated != library {
        return translated;
    }
    let catalog = format!("catalogPreset.slot.{slot}");
    let translated = c.t(&catalog);
    if translated == catalog {
        slot.into()
    } else {
        translated
    }
}

pub(super) fn registry(app: &BikeCraftApp) -> &'static Value {
    static REGISTRY: OnceLock<Value> = OnceLock::new();
    REGISTRY.get_or_init(|| app.engine.query("component.library", json!({})).unwrap_or_default())
}

pub(super) fn catalog_rows(app: &BikeCraftApp) -> &'static [Value] {
    static ROWS: OnceLock<Vec<Value>> = OnceLock::new();
    ROWS.get_or_init(|| {
        // The curated facts in Studio's component references are extracted from
        // the engine's catalogue records, retaining only selectable snapshots.
        let catalog = engine::catalog_records();
        let sources: BTreeMap<_, _> = catalog.sources.iter().map(|s| (string(s, "id"), s)).collect();
        let refs: BTreeMap<_, _> = catalog.components.iter().map(|v| (string(v, "id"), v)).collect();
        let built_in: BTreeMap<_, _> = registry(app)["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|preset| {
                library_snapshot(preset, refs.get(string(preset, "id")).copied()).map(|snapshot| (string(preset, "id"), snapshot))
            })
            .collect();
        let mut rows: Vec<_> = catalog
            .components
            .iter()
            .filter(|row| row["interfaces"]["motion"] != "horizontal" && !built_in.contains_key(string(row, "id")))
            .flat_map(|row| bikecraft_core::parts::reference_snapshots(row, &sources))
            .collect();
        rows.extend(built_in.into_values());
        rows.sort_by_cached_key(|row| snapshot_name(row).to_lowercase());
        rows
    })
}

fn library_snapshot(preset: &Value, reference: Option<&Value>) -> Option<Value> {
    // Studio's fromLibrary converts only the sourced stem and rotor presets.
    let id = string(preset, "id");
    let family = match string(preset, "family") {
        "stem" if id.starts_with("ritchey-") => "stem",
        "disc_rotor" if id.starts_with("shimano-") || id.starts_with("sram-") => "rotor",
        _ => return None,
    };
    let (brand, tail) = string(preset, "name").split_once(' ')?;
    let (head, suffix) = tail.split_once(" mm")?;
    let (model, size) = head.rsplit_once(' ')?;
    if !size.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let suffix = suffix.trim();
    let variant = if suffix.is_empty() { format!("{size} mm") } else { format!("{size} mm · {suffix}") };
    let mut interfaces = Map::new();
    if family == "rotor" && !suffix.is_empty() {
        interfaces.insert("rotor_mount".into(), json!(suffix));
    }
    if let Some(values) = reference.and_then(|r| r["interfaces"].as_object()) {
        interfaces.extend(values.clone());
    }
    let mut urls = std::collections::BTreeSet::new();
    let sources: Vec<_> = preset["evidence"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(_, e)| e["reference"].as_str())
        .filter(|url| urls.insert(*url))
        .map(|url| json!({"url":url,"title":format!("{brand} {model}")}))
        .collect();
    Some(json!({"catalog_version":1,"id":id,"brand":brand,"model":model,"variant":variant,"family":family,
        "parameters":preset["parameters"],"interfaces":interfaces,"sources":sources}))
}

pub(super) fn snapshot_name(row: &Value) -> String {
    ["brand", "model", "variant"].iter().map(|k| string(row, k)).filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" · ")
}

fn catalog_match(slot: &str, row: &Value) -> bool {
    if row["family"] != family(slot) {
        return false;
    }
    match row["position"].as_str() {
        Some(side) if !side.is_empty() => slot.ends_with(&format!("_{side}")),
        _ => true,
    }
}

fn catalog_matches(doc: &Value, slot: &str, snapshot: &Value) -> bool {
    // Studio's isCurrent compares the saved catalog parameters to the mounted part.
    if slot == "rear_dropout" {
        let d = &engine::geometry(doc)["rear_triangle"]["dropouts"];
        return d["mode"] == "slider"
            && ["slider_min_mm", "slider_max_mm", "axle_diameter_mm"].iter().all(|k| d[*k] == snapshot["parameters"][*k]);
    }
    let (kind, side) = slot.split_once('_').unwrap_or((slot, ""));
    let component = match kind {
        "fork" | "headset" | "stem" | "handlebar" => &doc["front_end"],
        "seatpost" => &doc["seating"],
        "hub" => &doc["wheels"][side],
        "rotor" | "caliper" => &doc["brakes"][side],
        _ => &doc["drivetrain"],
    };
    if component.is_null() || kind == "fork" && component["suspension"].is_object() {
        return false;
    }
    snapshot["parameters"].as_object().into_iter().flatten().all(|(key, value)| {
        let equal = |actual: &Value| actual == value || actual.as_f64().zip(value.as_f64()).is_some_and(|(a, b)| (a - b).abs() < 1e-6);
        match key.as_str() {
            "fork_length" | "fork_offset" | "lower_headset_stack" => equal(&engine::geometry(doc)[key]),
            "chainring_teeth" | "cassette_teeth" => {
                let field = if key == "chainring_teeth" { "chainrings" } else { "cassette" };
                let mut actual: Vec<_> =
                    component[field].as_array().into_iter().flatten().filter_map(|row| row["teeth"].as_u64()).collect();
                let mut desired: Vec<_> = value.as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
                actual.sort_unstable();
                desired.sort_unstable();
                actual == desired
            }
            "chainline_mm" => equal(&json!(mean_chainline(component["chainrings"].as_array().map_or(&[], Vec::as_slice)))),
            "mount_family" if value == "flat_mount" && component[key] == "flat_thru" => true,
            _ => equal(&component[key]),
        }
    })
}

fn catalog(c: &Ctx) -> Form {
    let mut form = Form { window: true, ..Form::default() };
    let view = c.sel("view", "catalog");
    form.push(Field::new("view", "", Kind::Hidden, &view));
    match view.as_str() {
        "mine" => deferred::build(c, &mut form),
        "shapes" => deferred::shapes(c, &mut form),
        _ => return catalog_view(c, form),
    }
    form
}

fn catalog_view(c: &Ctx, mut form: Form) -> Form {
    if !supported(c, &mut form) {
        return form;
    }
    let slots = CATALOG_SLOTS.iter().map(|slot| ((*slot).into(), slot_label(c, slot))).collect();
    let slot = selector(c, "slot", "catalogPreset.component", slots, "fork");
    if slot.value == "rear_dropout" {
        // The proposal has its own explicit Apply button in the scrolling body.
        form.read_only = true;
        form.push(slot);
        deferred::slider(c, &mut form, true);
        return form;
    }
    let rows = catalog_rows(c.app);
    let doc = &c.app.doc().document;
    let selected_slot = slot.value.clone();
    form.push(slot);
    let saved = &doc["component_presets"][&selected_slot];
    let allowed = !matches!(selected_slot.as_str(), "crankset" | "cassette") || doc["drivetrain"].is_object();
    let brands: std::collections::BTreeSet<_> =
        rows.iter().filter(|r| catalog_match(&selected_slot, r)).map(|r| string(r, "brand")).collect();
    let brand_options: Vec<(String, String)> = brands.into_iter().map(|brand| (brand.into(), brand.into())).collect();
    let default_brand = saved["brand"]
        .as_str()
        .filter(|s| brand_options.iter().any(|(k, _)| k == s))
        .or_else(|| brand_options.first().map(|(key, _)| key.as_str()))
        .unwrap_or("")
        .to_owned();
    let brand = selector(c, "brand", "catalogPreset.vendor", brand_options, &default_brand);
    let vendor = brand.value.clone();
    form.push(brand);
    let mut options = vec![(String::new(), c.t("catalogPreset.choose"))];
    options.extend(
        rows.iter()
            .enumerate()
            .filter(|(_, row)| catalog_match(&selected_slot, row) && row["brand"] == vendor)
            .map(|(i, row)| (i.to_string(), format!("{} · {}", string(row, "model"), string(row, "variant")))),
    );
    let pick = selector(c, "catalog_part", "catalogPreset.variant", options, "");
    let selected =
        pick.value.parse::<usize>().ok().and_then(|i| rows.get(i)).filter(|r| catalog_match(&selected_slot, r) && r["brand"] == vendor);
    form.push(pick);
    if !allowed {
        form.notes.push(c.t("catalogPreset.mountFirst"));
    } else {
        if selected.is_some() {
            action(c, &mut form, "catalog_apply", "catalogPreset.apply");
        }
        let bound = if saved["catalog_version"] == 1 { Some(saved.clone()) } else { library_snapshot(saved, None) };
        if let Some(binding) = bound.as_ref() {
            form.info("mounted", &c.t("catalogPreset.component"), snapshot_name(binding));
            pinned(c, &mut form, &selected_slot);
            if !catalog_matches(doc, &selected_slot, binding) {
                action(c, &mut form, "catalog_restore", "catalogPreset.restore");
            }
        }
        if let Some(snapshot) = selected.or(bound.as_ref()) {
            deferred::catalog_details(c, &mut form, snapshot);
        }
    }
    form
}

fn mean_chainline(rows: &[Value]) -> f64 {
    rows.iter().filter_map(|row| row["chainline_mm"].as_f64()).sum::<f64>() / rows.len() as f64
}

fn catalog_gear_rows(app: &BikeCraftApp, slot: &str, snapshot: &Value) -> Result<Option<Vec<Value>>, String> {
    // Studio's gearRows and drivetrain-grid-model applyPreset preserve the
    // existing rank's measurements and fill new ranks with space between parts.
    let rings = slot == "crankset";
    if !rings && slot != "cassette" {
        return Ok(None);
    }
    let parameters = &snapshot["parameters"];
    let teeth = parameters[if rings { "chainring_teeth" } else { "cassette_teeth" }].as_array();
    let mean = parameters["chainline_mm"].as_f64();
    if teeth.is_none() && mean.is_none() {
        return Ok(None);
    }
    let drive = &app.doc().document["drivetrain"];
    let mut rows = drive[if rings { "chainrings" } else { "cassette" }]
        .as_array()
        .cloned()
        .ok_or_else(|| app.lang().t("catalogPreset.mountFirst").to_string())?;
    if let Some(wanted) = teeth {
        let order = |teeth: u64| if rings { std::cmp::Reverse(teeth) } else { std::cmp::Reverse(u64::MAX - teeth) };
        let mut wanted: Vec<_> = wanted.iter().filter_map(Value::as_u64).collect();
        wanted.sort_by_key(|v| order(*v));
        rows.sort_by_key(|r| order(r["teeth"].as_u64().unwrap_or_default()));
        let mut next = Vec::new();
        let pitch = drive["chain_pitch_mm"].as_f64().unwrap_or(12.7);
        let (thickness, step, first, sign) = if rings { (3.0, 5.0, 47.5, 1.0) } else { (2.0, 4.0, 42.0, -1.0) };
        for (index, teeth) in wanted.into_iter().enumerate() {
            if let Some(row) = rows.get(index) {
                let mut row = row.clone();
                if row["teeth"] != teeth
                    && row["outer_diameter_mm"].as_f64().is_some_and(|v| v + 1e-9 < pitch / (std::f64::consts::PI / teeth as f64).sin())
                {
                    row.as_object_mut().unwrap().remove("outer_diameter_mm");
                }
                row["teeth"] = json!(teeth);
                next.push(row);
            } else {
                let lower = next
                    .iter()
                    .filter(|r| r["teeth"].as_u64().is_some_and(|v| v < teeth))
                    .max_by_key(|r| r["teeth"].as_u64())
                    .and_then(|r| r["chainline_mm"].as_f64());
                let upper = next
                    .iter()
                    .filter(|r| r["teeth"].as_u64().is_some_and(|v| v > teeth))
                    .min_by_key(|r| r["teeth"].as_u64())
                    .and_then(|r| r["chainline_mm"].as_f64());
                let targets: Vec<_> = [
                    lower.zip(upper).map(|(a, b)| (a + b) / 2.0),
                    lower.map(|v| v + sign * step),
                    upper.map(|v| v - sign * step),
                    Some(first),
                ]
                .into_iter()
                .flatten()
                .collect();
                let candidates = || {
                    (0..300)
                        .flat_map(|offset| targets.iter().flat_map(move |base| [base + offset as f64 / 2.0, base - offset as f64 / 2.0]))
                };
                let free = |x: f64| {
                    (0.0..150.0).contains(&x)
                        && next.iter().all(|r| {
                            let line = r["chainline_mm"].as_f64().unwrap_or(0.0);
                            (line - x).abs() >= (r["thickness_mm"].as_f64().unwrap_or(thickness) + thickness) / 2.0 - 1e-9
                        })
                };
                let line = candidates()
                    .find(|&x| free(x) && lower.is_none_or(|v| sign * x > sign * v) && upper.is_none_or(|v| sign * x < sign * v))
                    .or_else(|| candidates().find(|&x| free(x)))
                    .ok_or_else(|| app.lang().t("componenti.noChainline").to_string())?;
                next.push(json!({"teeth":teeth,"chainline_mm":(line*1000.0).round()/1000.0,"thickness_mm":thickness}));
            }
        }
        rows = next;
    }
    if let Some(mean) = mean {
        let offset = mean - mean_chainline(&rows);
        for row in &mut rows {
            row["chainline_mm"] = json!(row["chainline_mm"].as_f64().unwrap_or(0.0) + offset);
        }
    }
    Ok(Some(rows))
}

pub(crate) fn in_saved_shapes(app: &BikeCraftApp) -> bool {
    app.panel().is_some_and(|p| p.cmd == "from_catalog" && p.sel.get("view").is_some_and(|v| v == "shapes"))
}

fn catalog_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    if key == "view" {
        if in_saved_shapes(app) {
            remember_shape_input(app);
        }
        if app.panel().is_none_or(|p| p.sel.get("view").is_none_or(|view| view != "mine")) {
            if let Some(p) = app.panel_mut() {
                p.sel.insert(key.into(), value.into());
            }
            return Ok(None);
        }
    }
    deferred::instant_choice(app, key, value)
}

// Keys are exclusive to the shapes tab. Keep the entered text even when the
// active form's draft is rebuilt to show a different tab.
pub(crate) fn remember_shape_input(app: &mut BikeCraftApp) {
    if let Some(p) = app.panel_mut() {
        for (key, text) in p.draft_keys.iter().zip(&p.draft) {
            if matches!(key.as_str(), "roll_deg" | "offset_mm" | "facing" | "library_json" | "name" | "id" | "revision") {
                p.sel.insert(key.clone(), text.clone());
            }
        }
    }
}

fn catalog_action(app: &mut BikeCraftApp, action: &str) -> Outcome {
    if action.starts_with("library_") && in_saved_shapes(app) {
        return deferred::shapes_action(app, action);
    }
    if action.starts_with("slide.") {
        return deferred::slide_action(app, action);
    }
    if let Some(outcome) = deferred::pinned_action(app, action) {
        return outcome;
    }
    if action.starts_with("mine.") || action == "parts.retry" || action == crate::form_ui::WINDOW_APPLY {
        return deferred::action(app, action);
    }
    // Studio's component-catalog use() applies the exact selected snapshot
    // and, where needed, the gear rows built for the current drivetrain.
    let p = app.panel().unwrap();
    let slot = p.sel.get("slot").map_or("fork", String::as_str);
    let doc = &app.doc().document;
    let snapshot = match action {
        "catalog_apply" => p
            .sel
            .get("catalog_part")
            .and_then(|idx| idx.parse::<usize>().ok())
            .and_then(|idx| catalog_rows(app).get(idx))
            .filter(|row| catalog_match(slot, row))
            .cloned(),
        "catalog_restore" => {
            let saved = &doc["component_presets"][slot];
            if saved.get("part").is_some() {
                // A pinned part restores from the project's copy, not the preset.
                bikecraft_core::parts::pinned_binding(doc, saved)
            } else if saved["catalog_version"] == 1 {
                Some(saved.clone())
            } else {
                library_snapshot(saved, None)
            }
        }
        _ => None,
    };
    let Some(snapshot) = snapshot else { return Ok(None) };
    let mut payload = json!({"document":doc,"slot":slot,"snapshot":snapshot});
    if let Some(rows) = catalog_gear_rows(app, slot, &snapshot)? {
        payload["gear_rows"] = json!(rows);
    }
    app.engine.operation("component.catalog_apply", payload).map(Some)
}

pub fn tree(app: &BikeCraftApp) -> Vec<TreeGroup> {
    let doc = &app.doc().document;
    if doc["special_frame"].is_object() {
        return Vec::new();
    }
    let lang = app.lang();
    let units = app.settings.units;
    let scene = &app.doc().drawing.scene;
    let geo = engine::geometry(doc);
    let mut rows = Vec::new();
    let mut add = |cmd, label: &str, value: Option<f64>, selector: Option<(&str, &str)>| {
        rows.push(TreeRow {
            cmd,
            label: selector
                .filter(|(key, _)| *key == "mount")
                .map_or_else(
                    || lang.t(label).into(),
                    |(_, id)| format!("{} · {}", lang.t(label), super::record_names::record(lang, doc, super::record_names::Of::Mount, id)),
                ),
            value: value.map_or_else(String::new, |v| format!("{} {}", units.format(v, lang), units.suffix())),
            sel: selector.into_iter().map(|(k, v)| (k.into(), v.into())).collect(),
            eye: None,
        });
    };
    if geo["fork_length"].is_number() {
        add(
            "fork",
            "cmd.fork",
            scene["front_end"]["suspension"]["crown_to_axle_mm"].as_f64().or_else(|| geo["fork_length"].as_f64()),
            None,
        );
    }
    if scene["front_end"].is_object() {
        add("headset", "cmd.headset", doc["front_end"]["upper_headset_stack_mm"].as_f64(), None);
        add("stem", "cmd.stem", doc["front_end"]["stem_length_mm"].as_f64(), None);
        let width = if doc["front_end"]["handlebar_kind"] == "drop" { "drop_width_mm" } else { "handlebar_width_mm" };
        add("handlebar", "cmd.handlebar", doc["front_end"][width].as_f64(), None);
    }
    if scene["seating"].is_object() {
        add("saddle", "cmd.saddle", doc["seating"]["saddle_length_mm"].as_f64(), None);
        add("seatpost", "cmd.seatpost", doc["seating"]["exposed_length_mm"].as_f64(), None);
    }
    for (side, label) in SIDES {
        if let Some(bsd) = doc["wheels"][side]["rim_bsd_mm"].as_f64().or_else(|| geo[format!("{side}_bsd")].as_f64()) {
            add("wheels", label, Some(bsd), Some(("side", side)));
        }
        if scene["brakes"]["sides"][side].is_object() {
            let label = if side == "front" { "brake.front" } else { "brake.rear" };
            let brake = &doc["brakes"][side];
            add("brakes", label, brake["rotor_diameter_mm"].as_f64().or_else(|| brake["pad_drop_mm"].as_f64()), Some(("side", side)));
        }
        if scene["fenders"]["sides"][side].is_object() {
            let label = if side == "front" { "fender.front" } else { "fender.rear" };
            add("fenders", label, scene["fenders"]["sides"][side]["crown_clearance_mm"].as_f64(), Some(("side", side)));
        }
    }
    if scene["pump"].is_object() {
        add("pump", "cmd.pump", scene["pump"]["installed_length_mm"].as_f64(), None);
    }
    if scene["rack"].is_object() {
        add("rack", "cmd.rack", doc["rack"]["deck_length_mm"].as_f64(), None);
    }
    if let Some(family) = geo["front_cargo"]["family"].as_str() {
        add("bags", &format!("cargo.family.{family}"), front_deck_length(app), Some(("cargo", "front_deck")));
    }
    for &(kind, label) in BAGS {
        if scene["cargo"][kind].is_object() {
            let dimension = if kind == "frame_bag" { "width_mm" } else { "length_mm" };
            add("bags", label, doc["cargo"][kind][dimension].as_f64(), Some(("cargo", kind)));
        }
    }
    for mount in scene["accessories"]["mounts"].as_array().into_iter().flatten() {
        if let Some(id) = mount["id"].as_str() {
            let saved = accessory("bottles", id, doc);
            let label = format!("attachment.{}", string(saved, "equipment"));
            add("bottles", &label, saved["spacing_mm"].as_f64(), Some(("mount", id)));
        }
    }
    if rows.is_empty() {
        Vec::new()
    } else {
        vec![TreeGroup { icon: "cog", label: lang.t("components").into(), rows }]
    }
}
