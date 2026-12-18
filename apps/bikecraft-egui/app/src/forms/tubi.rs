//! Tubi tab: Tubi da catalogo, Profilo e curve (the station-by-station editor),
//! Sezioni, Manicotti, Foderi verticali e orizzontali, Carro (U2c); Materiale and
//! Instradamento cavi (U3 P1).
pub(crate) mod section;

pub(crate) mod plan;
mod plates;

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use super::{no_action, no_instant, Anchor, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, Unit};
use crate::app::BikeCraftApp;
use crate::forms::{format, parse};

pub const PANELS: &[Panel] = &[
    Panel { cmd: "tube_catalog", frame_lock: true, build: tube_catalog, apply: apply_catalog, instant: no_instant, action: catalog_action },
    Panel { cmd: "profile", frame_lock: true, build: profile, apply: apply_profile, instant: no_instant, action: profile_action },
    Panel { cmd: "sections", frame_lock: true, build: sections, apply: apply_fields, instant: no_instant, action: no_action },
    Panel { cmd: "sleeves", frame_lock: true, build: sleeves, apply: apply_sleeves, instant: no_instant, action: no_action },
    Panel { cmd: "seatstays", frame_lock: true, build: seatstays, apply: apply_stays, instant: stays_instant, action: stay_action },
    Panel { cmd: "chainstays", frame_lock: true, build: chainstays, apply: apply_stays, instant: stays_instant, action: stay_action },
    Panel {
        cmd: "rear_triangle",
        frame_lock: true,
        build: rear_triangle,
        apply: apply_rear_triangle,
        instant: rear_triangle_instant,
        action: rear_triangle_action,
    },
    Panel { cmd: "material", frame_lock: true, build: material, apply: apply_material, instant: no_instant, action: no_action },
    Panel { cmd: "routing", frame_lock: false, build: routing, apply: apply_routing, instant: no_instant, action: routing_action },
    super::giunzioni::PANEL,
];

/// Rows this tab adds to the project tree (none yet: the frame's tubes are built in).
pub fn tree(_: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}

// ----- shared helpers -----------------------------------------------------------------------

/// Change the panel's selector state (rows added to the draft, a study's last
/// result) without losing what was typed: the new form keeps every typed text
/// whose field still exists, and `extra` fills the new fields.
pub(crate) fn restructure(app: &mut BikeCraftApp, change: impl FnOnce(&mut BTreeMap<String, String>), extra: &[(String, String)]) {
    let Some(typed) = pending_edits(app) else { return };
    if let Some(p) = app.panel_mut() {
        change(&mut p.sel);
    }
    restore_edits(app, typed, extra);
}

// Keep the draft handling outside the generic selector callback so the
// WebAssembly build can share it across all selectors, including the view.
fn pending_edits(app: &BikeCraftApp) -> Option<BTreeMap<String, String>> {
    let (old, p) = (app.form()?, app.panel()?);
    Some(old.fields.into_iter().zip(&p.draft).filter(|(f, t)| t.trim() != f.value.trim()).map(|(f, t)| (f.key, t.clone())).collect())
}

fn restore_edits(app: &mut BikeCraftApp, typed: BTreeMap<String, String>, extra: &[(String, String)]) {
    let Some(new) = app.form() else { return };
    let draft: Vec<String> = new
        .fields
        .into_iter()
        .map(|f| extra.iter().find(|(k, _)| *k == f.key).map(|(_, v)| v.clone()).or_else(|| typed.get(&f.key).cloned()).unwrap_or(f.value))
        .collect();
    if let Some(p) = app.panel_mut() {
        p.draft = draft;
        p.error = None;
    }
}

/// The typed text of every field of the open panel, by key.
pub(super) fn typed(app: &BikeCraftApp) -> BTreeMap<String, String> {
    match (app.form(), app.panel()) {
        (Some(form), Some(p)) => form.fields.iter().zip(&p.draft).map(|(f, t)| (f.key.clone(), t.trim().to_string())).collect(),
        _ => BTreeMap::new(),
    }
}

/// A [`Ctx`] for an apply (the draft carries the app and the selectors).
pub(super) fn ctx<'a>(d: &'a Draft) -> Ctx<'a> {
    Ctx { lang: d.app.lang(), units: d.app.settings.units, app: d.app, sel: d.sel }
}

pub(super) fn number_field(c: &Ctx, key: &str, label: &str, unit: Unit, v: Option<f64>) -> Field {
    Field::new(key, label, Kind::Number { unit, min: None, max: None }, v.map_or(String::new(), |v| format(c.lang, c.units, unit, v)))
}

/// A typed number in model units: the exact model value when the text is the one
/// shown (so an untouched row is sent unchanged), else the parsed text; checked
/// against Studio's closed input range.
pub(super) fn read_number(d: &Draft, key: &str, exact: Option<f64>, range: (f64, f64)) -> Result<f64, String> {
    let lang = d.app.lang();
    let units = d.app.settings.units;
    let Some(f) = d.form.field(key) else { return exact.ok_or_else(|| key.to_string()) };
    let unit = f.unit().unwrap_or(Unit::Plain);
    let text = d.text(key).unwrap_or_default();
    let v = match exact {
        Some(v) if text == f.value.trim() => v,
        _ => parse(units, unit, &text).ok_or_else(|| lang.f("field_invalid", &[("field", &f.label), ("text", &text)]))?,
    };
    if v < range.0 - 1e-9 || v > range.1 + 1e-9 {
        let u = crate::forms::unit_text(units, unit);
        let (a, b) = (format!("{}{u}", format(lang, units, unit, range.0)), format!("{}{u}", format(lang, units, unit, range.1)));
        return Err(lang.f("geometry.range.closed", &[("field", &f.label), ("min", &a), ("max", &b)]));
    }
    Ok(v)
}

/// The numbers in a core message, in order ("1.5", "12").
fn numbers(message: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in message.chars().chain([' ']) {
        if ch.is_ascii_digit() || (ch == '.' && !cur.is_empty()) {
            cur.push(ch);
        } else if !cur.is_empty() {
            out.push(cur.trim_end_matches('.').to_string());
            cur.clear();
        }
    }
    out
}

// ----- U2c panels ---------------------------------------------------------------------------

fn seatstays(c: &Ctx) -> Form {
    stays(c, false)
}

fn chainstays(c: &Ctx) -> Form {
    stays(c, true)
}

fn tube_catalog(c: &Ctx) -> Form {
    use super::componenti::deferred;
    let mut f = Form { schematic: true, highlight: vec![("seat_top", "head_top"), ("bb", "head_bottom")], ..Default::default() };
    let tubes = c.app.engine.tubes();
    let mut suppliers: Vec<String> = tubes.iter().map(|t| t.supplier.clone()).filter(|s| !s.is_empty()).collect();
    suppliers.sort();
    suppliers.dedup();
    let mut waiting = false;
    for (member, anchor) in [("top_tube", Anchor::Between("seat_top", "head_top")), ("down_tube", Anchor::Between("bb", "head_bottom"))] {
        f.heading(&c.t(&format!("geometry.field.{member}")));
        let assigned = &c.geometry()[member];
        let code = assigned["code"].as_str().unwrap_or("").to_string();
        let pinned = bikecraft_core::parts::split_pin(&code);
        let own = if pinned.is_some() {
            "mine".into()
        } else {
            tubes.iter().find(|t| t.code == code).map(|t| t.supplier.clone()).unwrap_or_default()
        };
        let supplier = c.sel(&format!("{member}.supplier"), &own);
        let mut sup: Vec<(String, String)> = vec![(String::new(), "—".into())];
        sup.push(("mine".into(), c.t("parts.myTubes")));
        sup.extend(suppliers.iter().map(|s| {
            let label = match s.as_str() {
                "generic" => c.lang.t("catalog.supplier.generic"),
                "columbus" => "Columbus",
                "reynolds" => "Reynolds",
                "dedacciai" => "Dedacciai",
                "tange" => "Tange",
                _ => s.as_str(),
            };
            (s.clone(), label.to_owned())
        }));
        f.push(c.choice(&format!("{member}.supplier"), "catalog.tubeSupplier", sup, &supplier).behaviour(Behaviour::Selector));
        // My tubes (#311): the library's ready tubes, as `mine:<id>`, once My parts is here.
        let mine = (supplier == "mine").then(|| deferred::my_tubes(c));
        let mut codes: Vec<(String, String)> = if let Some(mine) = &mine {
            mine.clone().unwrap_or_default()
        } else {
            tubes
                .iter()
                .filter(|t| supplier.is_empty() || t.supplier == supplier || t.code == code)
                .map(|t| {
                    let family = match t.family.as_str() {
                        "plain" => c.lang.t("catalog.tubeSeries.plain"),
                        "butted" => c.lang.t("catalog.tubeSeries.butted"),
                        _ => &t.family,
                    };
                    (t.code.clone(), format!("{} · {family} · Ø{}", t.code, c.lang.number(t.od, 1)))
                })
                .collect()
        };
        if !code.is_empty() && !codes.iter().any(|(k, _)| *k == code) {
            // The pinned copy reads as its reference and the revision in use.
            let label = match (pinned, assigned["revision"].as_u64()) {
                (Some((reference, _)), Some(rev)) => format!("{reference} · {}", c.lang.f("parts.rev", &[("revision", &rev.to_string())])),
                _ => code.clone(),
            };
            codes.insert(0, (code.clone(), label));
        }
        match &mine {
            Some(None) => waiting = true,
            Some(Some(mine)) if mine.is_empty() => f.notes.push(c.t("mine.noTubes")),
            _ => {}
        }
        f.push(c.choice(member, "catalog.tubeCode", codes, &code).at(anchor));
        if let Some((reference, _)) = pinned {
            waiting |= deferred::pinned_block(c, &mut f, member, reference, assigned["revision"].as_u64(), &code);
        }
        f.push(Field::new(format!("mine.own.{member}"), c.t("parts.addOwnTube"), Kind::Button, ""));
    }
    // One loading note (or Try again) for both tubes.
    if waiting {
        deferred::waiting(c, &mut f);
    }
    f
}

fn catalog_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    use super::componenti::deferred;
    if let Some(member) = key.strip_prefix("mine.own.") {
        return deferred::add_own(app, member);
    }
    if key == "parts.retry" {
        return deferred::action(app, key);
    }
    deferred::pinned_action(app, key).unwrap_or(Ok(None))
}

/// The wall at a tube's start, from its butting profile (`[[s, wall], …]`).
fn end_wall(details: &Value) -> Option<f64> {
    details["profile"][0][1].as_f64().or_else(|| details["wall"].as_f64())
}

fn sections(c: &Ctx) -> Form {
    let mut f = Form { highlight: vec![("bb", "seat_top"), ("head_top", "head_bottom")], ..Default::default() };
    f.dimension_view("tube_sections");
    f.heading(&c.t("tube.role.seat_tube"));
    f.push(c.geo("seat_od", Unit::Mm).letter('A'));
    f.push(c.geo("seat_wall", Unit::Mm).letter('B'));
    f.heading(&crate::workspace::part_label(c.lang, "head_tube"));
    f.push(c.geo("head_od", Unit::Mm).letter('C'));
    f.push(c.geo("head_id", Unit::Mm).letter('D'));
    let upper = c.geometry()["head_upper_od"].is_number();
    if upper {
        f.push(c.geo("head_upper_od", Unit::Mm).letter('E'));
    }
    f.heading(&crate::workspace::part_label(c.lang, "bb_shell"));
    f.push(c.geo("bb_od", Unit::Mm).letter('F'));
    if c.geometry()["bb_bore"].is_number() {
        f.push(c.geo("bb_bore", Unit::Mm).letter('G'));
    }
    f.heading(&c.t("tube.section"));
    let details = &c.scene()["tube_details"];
    for member in ["top_tube", "down_tube", "chainstay_drive", "seatstay_drive"] {
        let d = &details[member];
        let Some(od) = d["diameters"][0].as_f64() else { continue };
        let wall = end_wall(d).map_or(String::new(), |w| format!(" × {}", c.units.format(w, c.lang)));
        f.info(
            member,
            &crate::workspace::part_label(c.lang, member),
            format!("Ø{}{wall} {}", c.units.format(od, c.lang), c.units.suffix()),
        );
    }
    f
}

fn sleeves(c: &Ctx) -> Form {
    let mut f = Form { schematic: true, highlight: vec![("bb", "seat_top")], ..Default::default() };
    for (key, title, datum, anchor, letters) in [
        ("seat_sleeve", "sleeve.titleUpper", "sleeve.datumUpper", Anchor::Point("seat_top"), ['A', 'D']),
        ("seat_sleeve_lower", "sleeve.titleLower", "sleeve.datumLower", Anchor::Point("bb"), ['B', 'E']),
    ] {
        let s = &c.geometry()[key];
        f.heading(&c.t(title));
        let on = s.is_object();
        f.push(c.check(&format!("{key}.on"), if key == "seat_sleeve" { "sleeve.addUpper" } else { "sleeve.addLower" }, on));
        f.push(super::giunzioni::section(c, &format!("{key}.section"), None, letters));
        let n = |k: &str, d: f64| Some(s[k].as_f64().unwrap_or(d));
        f.push(c.num(&format!("{key}.length_mm"), "sleeve.length", Unit::Mm, n("length_mm", 60.0)).at(anchor));
        f.push(c.num(&format!("{key}.wall_mm"), "sleeve.wall", Unit::Mm, n("wall_mm", 1.5)));
        f.push(c.num(&format!("{key}.setback_mm"), datum, Unit::Mm, n("setback_mm", 0.0)));
        f.push(c.num(&format!("{key}.radial_gap_mm"), "sleeve.gap", Unit::Mm, n("radial_gap_mm", 0.0)).letter(letters[1]));
    }
    seat_slot(c, &mut f);
    gussets(c, &mut f);
    f
}

/// #244: the joints a gusset can reinforce; the form edits the first one at
/// each joint.
const GUSSET_JOINTS: [&str; 3] = ["top_head", "down_head", "down_bb"];

fn gusset_at<'a>(geometry: &'a Value, joint: &str) -> &'a Value {
    geometry["gussets"].as_array().into_iter().flatten().find(|g| g["joint"] == joint).unwrap_or(&Value::Null)
}

/// #244: a plate or wrap gusset at the head-tube and BB joints.
fn gussets(c: &Ctx, f: &mut Form) {
    f.heading(&c.t("gusset.title"));
    for joint in GUSSET_JOINTS {
        let g = gusset_at(c.geometry(), joint);
        let key = |k: &str| format!("gusset.{joint}.{k}");
        f.push(c.check(&key("on"), &format!("gusset.add.{joint}"), g.is_object()));
        let options = |name: &str, values: [&str; 2]| -> Vec<(String, String)> {
            values.iter().map(|v| (v.to_string(), c.t(&format!("gusset.{name}.{v}")))).collect()
        };
        f.push(c.choice(&key("form"), "gusset.form", options("form", ["plate", "wrap"]), g["form"].as_str().unwrap_or("plate")));
        f.push(c.choice(
            &key("outline"),
            "gusset.outline",
            options("outline", ["triangle", "concave"]),
            g["outline"].as_str().unwrap_or("triangle"),
        ));
        let n = |k: &str, d: f64| Some(g[k].as_f64().unwrap_or(d));
        f.push(c.num(&key("length_mm"), "gusset.length", Unit::Mm, n("length_mm", 60.0)));
        f.push(c.num(&key("height_mm"), "gusset.height", Unit::Mm, n("height_mm", 40.0)));
        f.push(c.num(&key("thickness_mm"), "gusset.thickness", Unit::Mm, n("thickness_mm", 1.2)));
    }
}

/// The gussets list with the form's joints rebuilt and any others kept.
fn gussets_value(d: &Draft) -> Value {
    let current = d.geometry()["gussets"].as_array().cloned().unwrap_or_default();
    let mut out: Vec<Value> = current.iter().filter(|g| !GUSSET_JOINTS.iter().any(|j| g["joint"] == *j)).cloned().collect();
    for joint in GUSSET_JOINTS {
        let key = |k: &str| format!("gusset.{joint}.{k}");
        let old = gusset_at(d.geometry(), joint);
        if d.text(&key("on")).as_deref() != Some("true") {
            continue;
        }
        let n = |k: &str| d.num(&key(k), Unit::Mm).unwrap_or(0.0);
        out.push(json!({
            "id": old["id"].as_str().unwrap_or(joint), "joint": joint,
            "form": d.text(&key("form")).unwrap_or_else(|| "plate".into()),
            "length_mm": n("length_mm"), "height_mm": n("height_mm"), "thickness_mm": n("thickness_mm"),
            "outline": d.text(&key("outline")).unwrap_or_else(|| "triangle".into()),
        }));
        // Further gussets at the same joint stay as they are.
        out.extend(current.iter().filter(|g| g["joint"] == joint && g["id"] != old["id"]).cloned());
    }
    Value::Array(out)
}

/// #243: the seat-tube slot, its relief hole and the clamp, from the top end.
fn seat_slot(c: &Ctx, f: &mut Form) {
    let s = &c.geometry()["seat_slot"];
    f.heading(&c.t("slot.title"));
    f.push(c.check("seat_slot.on", "slot.add", s.is_object()));
    let n = |k: &str, d: f64| Some(s[k].as_f64().unwrap_or(d));
    f.push(c.num("seat_slot.length_mm", "slot.length", Unit::Mm, n("length_mm", 40.0)).at(Anchor::Point("seat_top")));
    f.push(c.num("seat_slot.width_mm", "slot.width", Unit::Mm, n("width_mm", 2.5)));
    f.push(c.num("seat_slot.angle_deg", "slot.angle", Unit::Deg, n("angle_deg", 180.0)));
    f.push(c.num("seat_slot.relief_diameter_mm", "slot.relief", Unit::Mm, n("relief_diameter_mm", 5.0)));
    let clamp = s["clamp"].as_str().unwrap_or("collar");
    let options = ["collar", "binder_bosses"].iter().map(|k| (k.to_string(), c.t(&format!("slot.clamp.{k}")))).collect();
    f.push(c.choice("seat_slot.clamp", "slot.clamp", options, clamp));
    for w in c.scene()["seat_slot"]["warnings"].as_array().into_iter().flatten() {
        let member = w["member"].as_str().unwrap_or("");
        let name = c.t(&format!("cables.tube.{member}"));
        let name = if name.starts_with("cables.") { member.to_string() } else { name.to_string() };
        let key = if w["code"] == "slot_through_sleeve" { "slot.warn.sleeve" } else { "slot.warn.joint" };
        f.notes.push(c.lang.f(key, &[("member", &name), ("reach", &c.mm(w["reach_mm"].as_f64()))]));
    }
}

fn stays(c: &Ctx, chain: bool) -> Form {
    let family = if chain { "chain" } else { "seat" };
    let per_side = plan::independent(c.app, family);
    let side = if per_side { c.sel("side", "drive") } else { "drive".into() };
    let member = format!("{family}stay_{side}");
    let axis = if chain { ("rear_axle", "bb") } else { ("rear_axle", "seat_top") };
    let mut f = Form { schematic: true, highlight: vec![axis], ..Default::default() };
    // One control per setting (#267): the per-side switch first, then which side to edit.
    f.push(c.check("per_side", "rear.perSide", per_side).behaviour(Behaviour::Instant));
    if per_side {
        let sides = [("drive", c.t("rear.side.drive")), ("left", c.t("rear.side.left"))];
        f.push(Field::new("side", c.t("rear.editSide"), Kind::Switch(sides), &side).behaviour(Behaviour::Selector));
    }
    let layout = c.scene()["effective_geometry"]["chainstay_layout"].as_str().unwrap_or("tubular");
    let stay = &c.scene()["effective_geometry"]["rear_triangle"]["stays"][format!("{family}_{side}")];
    if !chain {
        plan::view(c, &mut f);
        if layout != "legacy_yoke" && c.sel("diagram_view", "side") == "plan" {
            if let Some(action) = bend_action_field(c, stay) {
                f.push(action);
            }
        }
    }
    f.dimension_view(if chain { "chainstay_section" } else { "seatstay_section" });
    let d = &c.scene()["tube_details"][member.as_str()];
    let length = c.app.doc().drawing.parts.iter().find(|p| p.id == member).and_then(|p| p.length);
    f.info("length", &crate::workspace::part_label(c.lang, &member), c.mm(length));
    f.push(c.num("diameter_mm", "rear.field.stayDiameter", Unit::Mm, d["diameters"][0].as_f64()).letter('A'));
    f.push(c.num("wall_mm", "rear.field.stayWall", Unit::Mm, end_wall(d)).letter('B'));
    // A schematic yoke has no stays of its own to edit (the core refuses).
    if layout == "legacy_yoke" {
        for field in &mut f.fields {
            if matches!(field.key.as_str(), "diameter_mm" | "wall_mm" | "per_side") {
                field.enabled = false;
            }
        }
        f.notes.push(c.t("stays_tubular"));
    }
    if chain {
        f.push(c.geo("rear_old", Unit::Mm).letter('C'));
        f.push(c.choice(
            "chainstay_layout",
            "geometry.field.chainstay_layout",
            vec![("tubular".into(), c.t("geometry.tubular")), ("legacy_yoke".into(), c.t("geometry.yoke"))],
            layout,
        ));
        plan::view(c, &mut f);
    } else {
        let drop = c.geometry()["seat_stay_drop"].as_f64().or(Some(0.0));
        f.push(c.num("seat_stay_drop", "geometry.field.seat_stay_drop", Unit::Mm, drop).letter('C'));
    }
    if layout != "legacy_yoke" {
        stay_bends(c, &mut f, stay, family, &side);
        if chain {
            if let Some(action) = bend_action_field(c, stay) {
                f.push(action);
            }
        }
        if f.schematic {
            f.notes.push(plan::clearances(c.lang, c.units, c.scene(), &format!("{family}_{side}")).join(" · "));
        }
    }
    f
}

const BEND_FIELDS: [(&str, &str, Unit); 4] = [
    ("offset_y_mm", "plan.lateral", Unit::Mm),
    ("radius_mm", "plan.radius", Unit::Mm),
    ("offset_z_mm", "plan.vertical", Unit::Mm),
    ("fraction", "plan.fraction", Unit::Pct),
];

fn bend_action_field(c: &Ctx, stay: &Value) -> Option<Field> {
    let locked = plan::locked(c.scene());
    if stay["catalog_tube"]["code"].is_string() {
        Some(
            Field::new("unlock_catalog", c.t("rear.catalog.unlock"), Kind::Button, "")
                .enabled(!locked)
                .hint(c.t("rear.catalog.unlockHelp")),
        )
    } else {
        (stay["bends"].as_array().map_or(0, Vec::len) < MAX_BENDS)
            .then(|| Field::new("add_bend", c.t("plan.add"), Kind::Button, "").enabled(!locked))
    }
}

fn stay_bends(c: &Ctx, f: &mut Form, stay: &Value, family: &str, side: &str) {
    let locked = plan::locked(c.scene());
    if let Some(code) = stay["catalog_tube"]["code"].as_str() {
        f.notes.push(c.lang.f("plan.catalogue", &[("code", code)]));
    } else {
        for (i, bend) in stay["bends"].as_array().into_iter().flatten().enumerate() {
            let id = format!("bend:{family}stay_{side}:{i}");
            let focused = matches!(&c.app.drag, Some(crate::app::Drag { target: crate::app::DragTarget::PlanBend { id: active, .. }, .. }) if active == &id);
            f.heading(&format!("B{}", i + 1));
            if focused {
                f.fields.last_mut().expect("bend heading").icon = Some("circle-dot");
            }
            f.dimension_view(if family == "chain" { "stay_bend" } else { "stay_bend-seat" });
            for ((key, label, unit), letter) in BEND_FIELDS.into_iter().zip('D'..='G') {
                let value = bend[key].as_f64().or_else(|| matches!(key, "offset_y_mm" | "offset_z_mm").then_some(0.0));
                let value = if key == "offset_z_mm" { value.map(plan::vertical_offset) } else { value };
                let mut field = c.num(&format!("bend:{i}:{key}"), label, unit, value).enabled(!locked).letter(letter);
                if unit == Unit::Mm && c.units == crate::settings::Units::Inches {
                    if let Some(value) = value {
                        field.value = c.lang.number(c.units.show(value), 3);
                    }
                }
                f.push(field);
            }
            let label = c.lang.f("rear.stay.removeBend", &[("index", &(i + 1).to_string())]);
            f.push(Field::new(format!("remove_bend:{i}"), label, Kind::Button, "").enabled(!locked));
        }
    }
}

fn stay_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let Some(family) = app.panel().and_then(|p| plan::family(p.cmd)) else { return Ok(None) };
    let view = if family == "chain" { "top" } else { "seat_plan" };
    let edit = match key {
        "add_bend" => json!({"view":view}),
        "unlock_catalog" => json!({"unlock_catalog":true}),
        key => match key.strip_prefix("remove_bend:").and_then(|index| index.parse::<usize>().ok()) {
            Some(index) => json!({"remove":index}),
            None => return Ok(None),
        },
    };
    if app.panel_pending() {
        return Err(app.lang().t("plan.pending").into());
    }
    let side = plan::selected_side(app, family);
    let doc = app.doc();
    app.engine.stay_edit(&doc.document, &doc.drawing.scene, &format!("{family}stay_{side}"), edit).map(Some)
}

fn rear_triangle(c: &Ctx) -> Form {
    let mut f = Form::default();
    let r = &c.geometry()["rear_triangle"];
    if !r.is_object() {
        f.push(Field::new("seed", c.t("rear.configure"), Kind::Button, ""));
        f.notes.push(c.t("rear.panel"));
        return f;
    }
    let d = &r["dropouts"];
    let n = |k: &str| d[k].as_f64();
    let mode = d["mode"].as_str().unwrap_or("fixed");
    f.push(c.choice(
        "mode",
        "rear.dropout.type",
        vec![("fixed".into(), c.t("rear.dropout.fixed")), ("slider".into(), c.t("rear.dropout.slider"))],
        mode,
    ));
    if mode == "slider" {
        if c.app.doc().document["component_presets"]["rear_dropout"]["interfaces"]["motion"] == "horizontal" {
            f.fields.clear();
        }
        super::componenti::deferred::slider(c, &mut f, false);
        kickstand_fields(c, &mut f, &r["kickstand_plate"]);
        return f;
    }
    f.push(Field::new("slide.pick", c.t("library.family.rear_dropout"), Kind::Button, "").enabled(!c.locked()));
    let profile = mode == "fixed" && d["hub_seat_diameter_mm"].is_null();
    plates::dropout(c, &mut f, profile);
    f.push(c.num("left_reference_y_mm", "rear.field.leftY", Unit::Mm, n("left_reference_y_mm")));
    f.push(c.num("drive_reference_y_mm", "rear.field.driveY", Unit::Mm, n("drive_reference_y_mm")));
    for (key, label, letter) in [("plate_length_mm", "rear.field.plateLength", 'A'), ("plate_height_mm", "rear.field.plateHeight", 'B')] {
        let field = c.num(key, label, Unit::Mm, n(key));
        f.push(if profile { field.letter(letter) } else { field });
    }
    f.push(c.num("plate_thickness_mm", "rear.field.plateThickness", Unit::Mm, n("plate_thickness_mm")));
    f.push(c.num("axle_diameter_mm", "rear.field.axleHole", Unit::Mm, n("axle_diameter_mm")));
    // The plate profile (#239): fittings on a fixed plate, the fitted outline
    // and the 1:1 DXF of both plates.
    if profile {
        let hanger = &d["fittings"]["hanger"];
        f.push(c.check("fitting:hanger", "rear.plate.hanger", hanger.is_object()).behaviour(Behaviour::Instant));
        if hanger.is_object() {
            for (key, label) in [
                ("x_mm", "rear.plate.hangerX"),
                ("z_mm", "rear.plate.hangerZ"),
                ("length_mm", "rear.plate.hangerLength"),
                ("height_mm", "rear.plate.hangerHeight"),
                ("hole_diameter_mm", "rear.plate.hangerHole"),
            ] {
                f.push(c.num(&format!("hanger.{key}"), label, Unit::Mm, hanger[key].as_f64()));
            }
        }
        let eyelet = &d["fittings"]["eyelets"][0];
        f.push(c.check("fitting:eyelet", "rear.plate.eyelet", eyelet.is_object()).behaviour(Behaviour::Instant));
        if eyelet.is_object() {
            for (key, label) in
                [("x_mm", "rear.plate.eyeletX"), ("z_mm", "rear.plate.eyeletZ"), ("diameter_mm", "rear.plate.eyeletDiameter")]
            {
                f.push(c.num(&format!("eyelet.{key}"), label, Unit::Mm, eyelet[key].as_f64()));
            }
        }
        f.push(Field::new("fit_plate", c.t("rear.plate.fit"), Kind::Button, ""));
    }
    kickstand_fields(c, &mut f, &r["kickstand_plate"]);
    if c.locked() {
        for field in &mut f.fields {
            field.enabled = matches!(field.key.as_str(), "slider_position_mm" | "diagram_view");
        }
    }
    if profile {
        f.push(Field::new("export_dxf", c.t("rear.plate.dxf"), Kind::Button, ""));
        f.notes.push(c.t("rear.plate.generic"));
    }
    if r["kickstand_plate"].is_object() {
        f.notes.push(c.t("rear.kickstand.generic"));
        if c.scene()["rear_triangle"]["kickstand_plate"]["asymmetric"] == true {
            f.notes.push(c.t("rear.kickstand.asymmetric"));
        }
    }
    f
}

/// The kickstand plate (#246): on or off, its hole pair, position and size,
/// and the resolved clearance to the fitted tyre, chainrings and disc rotor.
fn kickstand_fields(c: &Ctx, f: &mut Form, plate: &Value) {
    f.push(c.check("kickstand", "rear.kickstand.on", plate.is_object()).behaviour(Behaviour::Instant));
    if !plate.is_object() {
        return;
    }
    let resolved = &c.scene()["rear_triangle"]["kickstand_plate"];
    let letter = if f.diagram.is_some() { 'D' } else { 'C' };
    plates::kickstand(c, f, resolved, letter);
    let spacing = format!("{}", plate["hole_spacing_mm"].as_f64().unwrap_or(18.0));
    let mut spacings: Vec<(String, String)> =
        bikecraft_core::kickstand_plate::SPACINGS_MM.iter().map(|s| (format!("{s}"), format!("{s} mm"))).collect();
    if !spacings.iter().any(|(v, _)| *v == spacing) {
        spacings.push((spacing.clone(), format!("{spacing} mm")));
    }
    f.push(c.choice("kickstand.hole_spacing_mm", "rear.kickstand.spacing", spacings, &spacing));
    f.push(c.num("kickstand.front_edge_mm", "rear.kickstand.frontEdge", Unit::Mm, plate["front_edge_mm"].as_f64()).letter(letter));
    f.push(c.num("kickstand.hole_diameter_mm", "rear.kickstand.hole", Unit::Mm, plate["hole_diameter_mm"].as_f64()));
    f.push(c.num("kickstand.thickness_mm", "rear.kickstand.thickness", Unit::Mm, plate["thickness_mm"].as_f64()));
    let length = plate["length_mm"].as_f64().or_else(|| resolved["length_mm"].as_f64());
    f.push(c.num("kickstand.length_mm", "rear.kickstand.length", Unit::Mm, length));
    let rows = resolved["clearance"]["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|row| {
            let id = row["target_id"].as_str().unwrap_or("");
            // Chainring rows are chainring_<i> (pitch circle) or chainring_<i>_outer
            // (declared outside diameter), shown counted from 1.
            let ring = id.strip_prefix("chainring_").map(|rest| {
                let (i, outer) = rest.strip_suffix("_outer").map_or((rest, false), |i| (i, true));
                (i.parse::<usize>().map_or_else(|_| i.to_string(), |i| (i + 1).to_string()), outer)
            });
            let target = match ring {
                Some((n, false)) => c.lang.f("rear.kickstand.target.chainring", &[("n", &n)]),
                Some((n, true)) => c.lang.f("rear.target.chainringOuter", &[("index", &n)]),
                None => c.t(&format!("rear.kickstand.target.{id}")),
            };
            // The status text says "mm", so the value stays in millimetres.
            let mm = row["lower_mm"].as_f64().map_or_else(String::new, |v| c.lang.number((v * 10.0).floor() / 10.0, 1));
            let status = row["status"].as_str().unwrap_or("unevaluated");
            vec![target, c.lang.f(&format!("rear.kickstand.status.{status}"), &[("mm", &mm)])]
        })
        .collect::<Vec<_>>();
    if rows.is_empty() {
        f.info("kickstand_clearance", &c.t("rear.kickstand.clearance"), c.t("plan.na"));
    } else {
        let columns = vec![c.t("rear.kickstand.target"), c.t("rear.kickstand.result")];
        f.push(Field::new("kickstand_clearance", c.t("rear.kickstand.clearance"), Kind::Table { columns, rows }, ""));
    }
}

/// Size the plate to the axle-centred outline [`dropout_plate::fit`] derives
/// from the axle, stay ends and fittings: exactly (`shrink`, the Fit button) or
/// only growing it to cover them (a fitting changed).
pub(super) fn fit_plate(rear: &mut Value, shrink: bool) {
    use bikecraft_core::{dropout_plate, rear_triangle::RearTriangle};
    let Ok(spec) = serde_json::from_value::<RearTriangle>(rear.clone()) else { return };
    let (length, height) = dropout_plate::fit(&spec);
    let d = &mut rear["dropouts"];
    for (key, fitted) in [("plate_length_mm", length), ("plate_height_mm", height)] {
        if shrink || d[key].as_f64().is_none_or(|v| v < fitted) {
            d[key] = Value::from(fitted);
        }
    }
}

fn apply_fields(d: &Draft) -> Outcome {
    d.engine().set_fields(d.doc(), d.scene(), &d.pairs(), d.app.reference_frame).map(Some)
}

fn apply_catalog(d: &Draft) -> Outcome {
    let chosen: Vec<(&str, &str)> = d
        .edits
        .iter()
        .filter(|(f, _)| f.key == "top_tube" || f.key == "down_tube")
        .filter_map(|(f, v)| Some((f.key.as_str(), v.as_str()?)))
        .collect();
    let pairs: Vec<(&str, Value)> = chosen
        .iter()
        .filter(|(_, v)| !v.starts_with("mine:"))
        .map(|(k, v)| (*k, json!({"code": v, "trim_start": 0, "reverse": false})))
        .collect();
    if chosen.is_empty() {
        return Ok(None);
    }
    let mut doc = if pairs.is_empty() { d.doc().clone() } else { d.engine().set_fields(d.doc(), d.scene(), &pairs, false)? };
    // A tube of My parts goes in through part.apply: the project pins a copy.
    for (slot, value) in chosen {
        let Some(id) = value.strip_prefix("mine:") else { continue };
        let part = super::componenti::deferred::ready_part(d.app, id).ok_or_else(|| d.app.lang().t("parts.gone").to_string())?;
        let payload = json!({"document":doc,"slot":slot,"part":part,"origin":"user","trim_start":0,"reverse":false});
        doc = d.engine().operation("part.apply", payload)?;
    }
    Ok(Some(doc))
}

fn apply_sleeves(d: &Draft) -> Outcome {
    let mut pairs = Vec::new();
    for key in ["seat_sleeve", "seat_sleeve_lower"] {
        if !d.touched(&format!("{key}.")) {
            continue;
        }
        let value = if d.text(&format!("{key}.on")).as_deref() == Some("true") {
            let n = |k: &str| d.num(&format!("{key}.{k}"), Unit::Mm).unwrap_or(0.0);
            json!({"length_mm": n("length_mm"), "wall_mm": n("wall_mm"), "setback_mm": n("setback_mm"), "radial_gap_mm": n("radial_gap_mm")})
        } else {
            Value::Null
        };
        pairs.push((key, value));
    }
    if d.touched("seat_slot.") {
        let value = if d.text("seat_slot.on").as_deref() == Some("true") {
            let n = |k: &str, unit| d.num(&format!("seat_slot.{k}"), unit).unwrap_or(0.0);
            json!({"length_mm": n("length_mm", Unit::Mm), "width_mm": n("width_mm", Unit::Mm),
                "angle_deg": n("angle_deg", Unit::Deg), "relief_diameter_mm": n("relief_diameter_mm", Unit::Mm),
                "clamp": d.text("seat_slot.clamp").unwrap_or_else(|| "collar".into())})
        } else {
            Value::Null
        };
        pairs.push(("seat_slot", value));
    }
    if d.touched("gusset.") {
        pairs.push(("gussets", gussets_value(d)));
    }
    d.engine().set_fields(d.doc(), d.scene(), &pairs, false).map(Some)
}

fn apply_stays(d: &Draft) -> Outcome {
    let family = if d.cmd == "chainstays" { "chain" } else { "seat" };
    let side = d.form.field("side").map_or("drive", |f| f.value.as_str());
    let member = format!("{family}stay_{side}");
    let eng = d.engine();
    let mut next = d.doc().clone();
    let mut scene = d.scene().clone();
    let mut edit = json!({});
    if d.get("diameter_mm").is_some() || d.get("wall_mm").is_some() {
        edit["set_section"] = json!({"diameter_mm": d.num("diameter_mm", Unit::Mm), "wall_mm": d.num("wall_mm", Unit::Mm)});
    }
    if d.touched("bend:") {
        let role = format!("{family}_{side}");
        let mut bends = d.scene()["effective_geometry"]["rear_triangle"]["stays"][&role]["bends"].clone();
        for (field, value) in &d.edits {
            let Some((index, key)) = field.key.strip_prefix("bend:").and_then(|path| path.split_once(':')) else { continue };
            let index: usize = index.parse().expect("bend field index");
            bends[index][key] = value.clone();
        }
        edit["set_bends"] = bends;
    }
    if edit != json!({}) {
        next = eng.stay_edit(&next, &scene, &member, edit)?;
        scene = eng.side(&next, d.app.lang().code())?.scene;
    }
    let others: Vec<(&str, Value)> =
        d.pairs().into_iter().filter(|(k, _)| !k.starts_with("bend:") && !matches!(*k, "diameter_mm" | "wall_mm")).collect();
    if !others.is_empty() {
        next = eng.set_fields(&next, &scene, &others, false)?;
    }
    Ok(Some(next))
}

fn apply_rear_triangle(d: &Draft) -> Outcome {
    let mut r = d.geometry()["rear_triangle"].clone();
    let mut fittings = false;
    for (f, v) in &d.edits {
        match f.key.split_once('.') {
            Some(("hanger", key)) => r["dropouts"]["fittings"]["hanger"][key] = v.clone(),
            Some(("eyelet", key)) => r["dropouts"]["fittings"]["eyelets"][0][key] = v.clone(),
            Some(("kickstand", key)) => {
                kickstand_edit(&mut r["kickstand_plate"], key, v, d.touched("kickstand.length_mm"));
                continue;
            }
            _ => {
                r["dropouts"][f.key.as_str()] = v.clone();
                continue;
            }
        }
        fittings = true;
    }
    if fittings {
        fit_plate(&mut r, false);
    }
    if d.edits.len() == 1 && d.touched("slider_position_mm") {
        // Only move the insert. Ground mode would also submit the old chainstay.
        return d.engine().operation("project.geometry", json!({"document":d.doc(),"changes":{"rear_triangle":r}})).map(Some);
    }
    d.engine().set_fields(d.doc(), d.scene(), &[("rear_triangle", r)], false).map(Some)
}

/// One kickstand plate edit. A new spacing drops the length unless this edit
/// also sets it, so the plate takes the derived length for its hole pair; a
/// cleared length does the same.
fn kickstand_edit(plate: &mut Value, key: &str, value: &Value, length_edited: bool) {
    let value = match value.as_str() {
        Some(text) => text.replace(',', ".").parse::<f64>().map_or(Value::Null, Value::from),
        None => value.clone(),
    };
    let Some(plate) = plate.as_object_mut() else { return };
    if key == "hole_spacing_mm" && !length_edited {
        plate.remove("length_mm");
    }
    if value.is_null() {
        plate.remove(key);
    } else {
        plate.insert(key.to_string(), value);
    }
}

/// Hanger area and eyelet on or off: a generic default that the plate grows to
/// cover. The kickstand plate on or off: the generic 18 mm default behind the shell.
fn rear_triangle_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    let on = value == "true";
    let d = app.doc();
    let mut r = crate::engine::geometry(&d.document)["rear_triangle"].clone();
    if key == "kickstand" {
        match r.as_object_mut() {
            Some(rear) if on => {
                rear.insert(
                    "kickstand_plate".into(),
                    serde_json::from_str(bikecraft_core::kickstand_plate::DEFAULT_JSON).unwrap_or_default(),
                );
            }
            Some(rear) => {
                rear.remove("kickstand_plate");
            }
            None => return Ok(None),
        }
        return app.engine.set_fields(&d.document, &d.drawing.scene, &[("rear_triangle", r)], false).map(Some);
    }
    let fittings = &mut r["dropouts"]["fittings"];
    let (slot, default) = match key {
        "fitting:hanger" => ("hanger", r#"{"x_mm":-6.0,"z_mm":-24.0,"length_mm":16.0,"height_mm":18.0,"hole_diameter_mm":10.0}"#),
        "fitting:eyelet" => ("eyelets", r#"[{"x_mm":-18.0,"z_mm":16.0,"diameter_mm":5.0}]"#),
        _ => return Ok(None),
    };
    if on {
        fittings[slot] = serde_json::from_str(default).unwrap_or_default();
    } else if let Some(map) = fittings.as_object_mut() {
        map.remove(slot);
    }
    if fittings.as_object().is_none_or(Map::is_empty) {
        if let Some(dropouts) = r["dropouts"].as_object_mut() {
            dropouts.remove("fittings");
        }
    }
    if on {
        fit_plate(&mut r, false);
    }
    app.engine.set_fields(&d.document, &d.drawing.scene, &[("rear_triangle", r)], false).map(Some)
}

fn stays_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    if key != "per_side" {
        return Ok(None);
    }
    let Some(cmd) = app.panel().map(|p| p.cmd) else { return Ok(None) };
    let family = if cmd == "chainstays" { "chain" } else { "seat" };
    let d = app.doc();
    app.engine.stay_edit(&d.document, &d.drawing.scene, &format!("{family}stay_drive"), json!({"set_per_side": value == "true"})).map(Some)
}

fn rear_triangle_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key.starts_with("slide.") || key == "parts.retry" {
        return super::componenti::deferred::slide_action(app, key);
    }
    let d = app.doc();
    match key {
        "seed" => app.engine.operation("project.rear_triangle", json!({"document": d.document})).map(Some),
        "fit_plate" => {
            let mut r = crate::engine::geometry(&d.document)["rear_triangle"].clone();
            fit_plate(&mut r, true);
            app.engine.set_fields(&d.document, &d.drawing.scene, &[("rear_triangle", r)], false).map(Some)
        }
        "export_dxf" => {
            let dropouts = &d.drawing.scene["rear_triangle"]["dropouts"];
            let text = bikecraft_core::dropout_plate::dxf(dropouts).map_err(|e| e.to_string())?;
            let name = crate::io::file_name_for(&app.doc_name()).replace(".json", "-dropout-plates.dxf");
            crate::io::export_file(&name, text.as_bytes())?;
            Ok(None)
        }
        _ => Ok(None),
    }
}

// ----- Profilo e curve: the station-by-station editor ----------------------------------------
//
// Studio's tube editor (`studio.js` `openTubeEditor`, `sectionFields`,
// `tubeStationRow`, `tubeDraft`, `applyTubeDraft`; `tube-sections.js`): one row
// per station (shape, position, outer size, wall, corner), stations added and
// removed in the draft, the whole profile applied as one `project.geometry`
// edit of `tube_overrides`.

pub const PROFILE_MEMBERS: &[&str] = &["top_tube", "down_tube", "seat_tube"];
/// `SECTION_PRESETS` of `tube-sections.js`.
pub const PRESETS: &[&str] = &["round", "oval", "aero", "rectangular", "d", "square"];
/// `TUBE_MATERIALS` of `tube-sections.js`.
pub const MATERIALS: &[&str] = &["steel", "aluminium", "titanium", "carbon"];
/// Studio's limit on station rows after the first (`#add-tube-station`).
const MAX_STATION_ROWS: usize = 15;
const MAX_BENDS: usize = 3;

fn tube_axis(member: &str) -> (&'static str, &'static str) {
    match member {
        "down_tube" => ("bb", "head_bottom"),
        "seat_tube" => ("bb", "seat_top"),
        _ => ("seat_top", "head_top"),
    }
}

/// Studio's `isTubeOmitted`.
fn omitted(c: &Ctx, member: &str) -> bool {
    let topo = &c.scene()["effective_geometry"]["topology"];
    (member == "top_tube" && topo["omit_top_tube"] == true) || (member == "down_tube" && topo["omit_down_tube"] == true)
}

/// The tube the editor shows: the chosen one, or the next present one as Studio's
/// `syncTubeInspector` falls back.
fn profile_member(c: &Ctx) -> String {
    let m = c.sel("member", "top_tube");
    if !omitted(c, &m) {
        return m;
    }
    if !omitted(c, "down_tube") { "down_tube" } else { "seat_tube" }.to_string()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Node {
    Start,
    Middle,
    End,
    Station,
}

#[derive(Clone, Debug)]
struct Section {
    preset: String,
    width: f64,
    height: f64,
    wall: f64,
    corner: f64,
}

impl Section {
    fn of(st: &Value) -> Self {
        let n = |k: &str| st[k].as_f64().unwrap_or(0.0);
        Section { preset: preset_of(st), width: n("width_mm"), height: n("height_mm"), wall: n("wall_mm"), corner: n("corner_radius_mm") }
    }
    /// `storedSection`: the kind and sizes stored for a preset.
    fn stored(&self) -> Map<String, Value> {
        let kind = stored_kind(&self.preset);
        let height = if matches!(self.preset.as_str(), "round" | "square") { self.width } else { self.height };
        let corner = if kind == "rectangular" { self.corner } else { 0.0 };
        let mut m = Map::new();
        m.insert("kind".into(), json!(kind));
        m.insert("width_mm".into(), json!(self.width));
        m.insert("height_mm".into(), json!(height));
        m.insert("wall_mm".into(), json!(self.wall));
        m.insert("corner_radius_mm".into(), json!(corner));
        m
    }
}

/// The kind a preset is stored as (a square is a rectangle).
fn stored_kind(preset: &str) -> &str {
    if preset == "square" {
        "rectangular"
    } else {
        preset
    }
}

/// `presetOf`: a rectangle with equal sides is a square.
fn preset_of(st: &Value) -> String {
    let kind = st["kind"].as_str().unwrap_or("round");
    let (w, h) = (st["width_mm"].as_f64().unwrap_or(0.0), st["height_mm"].as_f64().unwrap_or(-1.0));
    if kind == "rectangular" && (w - h).abs() < 1e-9 {
        "square".into()
    } else {
        kind.into()
    }
}

#[derive(Clone, Debug)]
struct StationRow {
    key: String,
    node: Node,
    /// `at` (0–1) on the centreline, or `s_mm` on the stock.
    pos: f64,
    section: Section,
    new: bool,
}

#[derive(Clone, Debug)]
struct BendRow {
    key: String,
    fraction: f64,
    offset: f64,
    radius: f64,
    new: bool,
}

/// The editor's model: the document's override (or Studio's default draft) as rows.
struct Profile {
    member: String,
    /// The override in the document (`null` when the tube follows the catalogue).
    current: Value,
    draft: Value,
    nodes: bool,
    rows: Vec<StationRow>,
    bends: Vec<BendRow>,
    uniform: bool,
    /// The selector stamp that keeps rows added to the draft (`base`).
    base: String,
}

/// Studio's `defaultTubeDraft(role)`: a new profile authored at the tube's nodes.
fn default_tube_draft(c: &Ctx, role: &str) -> Value {
    let spec = &c.scene()["effective_geometry"];
    let code = spec[role]["code"].as_str().unwrap_or("");
    // The stock the slot uses, a pinned part's copy included.
    let stock = bikecraft_core::parts::stock(spec["parts_used"].as_object(), code, c.app.engine.resources()).ok();
    let tube = stock.as_deref();
    let (diameter, wall) = if role == "seat_tube" {
        (spec["seat_od"].as_f64().unwrap_or(28.6), spec["seat_wall"].as_f64().unwrap_or(0.9))
    } else {
        (tube.map_or(35.0, |t| t.od), tube.map_or(0.8, |t| t.thickness[1]))
    };
    let section =
        |at: f64| json!({"kind": "round", "width_mm": diameter, "height_mm": diameter, "wall_mm": wall, "corner_radius_mm": 0, "at": at});
    let mut draft = json!({"roll_deg": 0, "source": c.t("tube.generatedSource"), "bends": [], "centreline_stations": [section(0.0), section(0.5), section(1.0)]});
    if let Some(material) = pinned_tube(c, role).and_then(|pin| bikecraft_core::parts::tube_material(&pin["part"]["record"])) {
        draft["material"] = json!(material);
    }
    draft
}

fn pinned_tube<'a>(c: &'a Ctx, member: &str) -> Option<&'a Value> {
    let spec = &c.scene()["effective_geometry"];
    spec["parts_used"].get(spec[member]["code"].as_str()?)
}

/// [`default_tube_draft`] at the stations of the tube's actual wall profile,
/// as trimmed and oriented: a butted stock keeps its butts.
fn trimmed_tube_draft(c: &Ctx, member: &str) -> Value {
    let mut draft = default_tube_draft(c, member);
    if let Some(length) = c.scene()["tube_details"][member]["profile"].as_array().and_then(|a| a.last()?[0].as_f64()).filter(|v| *v > 0.) {
        let rows = section::samples(c, member, length);
        draft["centreline_stations"] = Value::Array(rows.into_iter().map(|(at, s)| station("at", at, &s)).collect());
    }
    draft
}

fn profile_model(c: &Ctx) -> Profile {
    let member = profile_member(c);
    let current = c.scene()["effective_geometry"]["tube_overrides"][member.as_str()].clone();
    // Every tube starts from its trimmed, oriented walls in either entry point, so
    // a butted catalogue or pinned stock keeps its butts; without a wall profile
    // that is the default draft.
    let draft = if current.is_object() { current.clone() } else { trimmed_tube_draft(c, &member) };
    let centre = draft["centreline_stations"].as_array().filter(|a| !a.is_empty());
    let nodes = centre.is_some();
    let stations: Vec<Value> = centre.or(draft["stations"].as_array()).cloned().unwrap_or_default();
    let last = stations.len().saturating_sub(1);
    let mut rows: Vec<StationRow> = stations
        .iter()
        .enumerate()
        .map(|(i, st)| {
            let pos = if nodes { st["at"].as_f64().unwrap_or(0.0) } else { st["s_mm"].as_f64().unwrap_or(0.0) };
            let node = if i == 0 {
                Node::Start
            } else if i == last {
                Node::End
            } else if nodes && (pos - 0.5).abs() < 1e-12 {
                Node::Middle
            } else {
                Node::Station
            };
            StationRow { key: format!("s{i}"), node, pos, section: Section::of(st), new: false }
        })
        .collect();
    let keys = ["kind", "width_mm", "height_mm", "wall_mm", "corner_radius_mm"];
    let uniform = !stations.is_empty()
        && stations.len() == if nodes { 3 } else { 2 }
        && stations[1..].iter().all(|s| {
            keys.iter().all(|k| {
                s[*k].as_f64().unwrap_or(0.0) == stations[0][*k].as_f64().unwrap_or(0.0) && s[*k].as_str() == stations[0][*k].as_str()
            })
        });
    let mut bends: Vec<BendRow> = draft["bends"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, b)| BendRow {
            key: format!("b{i}"),
            fraction: b["fraction"].as_f64().unwrap_or(0.5),
            offset: b["offset_mm"].as_f64().unwrap_or(0.0),
            radius: b["radius_mm"].as_f64().unwrap_or(40.0),
            new: false,
        })
        .collect();
    // Rows added to the draft live while the document's profile is the one they were added to.
    let base = format!("{}:{member}:{current}", step_mark(c.app));
    if c.sel.get("rows.base") == Some(&base) {
        let count = |k: &str| c.sel.get(k).and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
        let end = rows.len().saturating_sub(1);
        for k in 0..count("rows.stations") {
            let template = rows.first().map(|r| r.section.clone()).unwrap_or(Section::of(&Value::Null));
            rows.insert(end + k, StationRow { key: format!("n{k}"), node: Node::Station, pos: f64::NAN, section: template, new: true });
        }
        for k in 0..count("rows.bends") {
            bends.push(BendRow { key: format!("nb{k}"), fraction: f64::NAN, offset: f64::NAN, radius: f64::NAN, new: true });
        }
    }
    Profile { member, current, draft, nodes, rows, bends, uniform, base }
}

fn kind_options(c: &Ctx) -> Vec<(String, String)> {
    PRESETS.iter().map(|k| (k.to_string(), if *k == "d" { "D".into() } else { c.t(&format!("tube.kind.{k}")) })).collect()
}

/// The width field's label for a preset (Studio's `syncTubeDraft`).
fn width_label(preset: &str) -> &'static str {
    match preset {
        "round" => "tube.diameter",
        "aero" => "tube.rearDiameter",
        "square" => "tube.authored.side",
        _ => "tube.width",
    }
}

fn profile(c: &Ctx) -> Form {
    let p = profile_model(c);
    let mut f = Form { window: true, diagram: Some("tube_profile"), ..Default::default() };
    let members: Vec<(String, String)> =
        PROFILE_MEMBERS.iter().filter(|m| !omitted(c, m)).map(|m| (m.to_string(), c.t(&format!("tube.role.{m}")))).collect();
    f.push(c.choice("member", "tube.member", members, &p.member).behaviour(Behaviour::Selector));
    let resolved = &c.scene()["tubing"][p.member.as_str()];
    f.push(Field::new("station", "", Kind::Chips(vec![]), "").behaviour(Behaviour::Selector));
    for (key, height) in [("longitudinal", 68.), ("sketch", 218.)] {
        f.push(Field::new(key, "", Kind::Diagram { svg: String::new(), height, marks: vec![] }, ""));
    }
    f.push(c.check("uniform", "tube.uniform", p.uniform));
    for row in &p.rows {
        let k = &row.key;
        let shown = |v: f64| if row.new { None } else { Some(v) };
        let shape = if row.new { String::new() } else { row.section.preset.clone() };
        f.push(Field::new(format!("{k}.shape"), c.t("tube.authored.rowShape"), Kind::Chips(kind_options(c)), shape));
        if row.node == Node::Station {
            let field = if p.nodes {
                number_field(c, &format!("{k}.pos"), &c.t("tube.authored.position"), Unit::Pct, shown(row.pos))
            } else {
                number_field(c, &format!("{k}.pos"), &c.t("tube.stockPosition"), Unit::Mm, shown(row.pos))
            };
            f.push(field);
        }
        let w = number_field(c, &format!("{k}.width_mm"), &c.t(width_label(&row.section.preset)), Unit::Mm, shown(row.section.width));
        f.push(w);
        let h_label = if row.section.preset == "aero" { "tube.chord" } else { "tube.height" };
        f.push(number_field(c, &format!("{k}.height_mm"), &c.t(h_label), Unit::Mm, shown(row.section.height)));
        f.push(number_field(c, &format!("{k}.wall_mm"), &c.t("tube.wall"), Unit::Mm, shown(row.section.wall)));
        f.push(number_field(c, &format!("{k}.corner_radius_mm"), &c.t("tube.cornerRadius"), Unit::Mm, shown(row.section.corner)));
        if row.node == Node::Station {
            f.push(c.check(&format!("{k}.remove"), "tube.remove", false));
        }
    }
    let material = p.draft["material"].as_str().unwrap_or("").to_string();
    let mut mats = vec![(String::new(), c.t("tube.authored.materialNone"))];
    mats.extend(MATERIALS.iter().map(|m| (m.to_string(), c.t(&format!("tube.authored.material.{m}")))));
    let mut material_field = c.choice("material", "tube.authored.material", mats, &material);
    if let Some(report) = material_report(c, resolved) {
        material_field = material_field.hint(report);
    }
    f.push(material_field);

    f.heading(&c.t("tube.stock"));
    let reference = if p.nodes { "nodes" } else { "stock" };
    f.push(
        c.choice(
            "reference",
            "tube.authored.reference",
            vec![("nodes".into(), c.t("tube.authored.referenceNodes")), ("stock".into(), c.t("tube.authored.referenceStock"))],
            reference,
        )
        .hint(c.t(if p.nodes { "tube.authored.referenceHelpNodes" } else { "tube.authored.referenceHelpStock" })),
    );
    let n = |k: &str, d: f64| Some(p.draft[k].as_f64().unwrap_or(d));
    f.push(
        number_field(c, "stock_length_mm", &c.t("tube.stockLength"), Unit::Mm, n("stock_length_mm", 1000.0)).enabled(!p.nodes).letter('C'),
    );
    f.push(number_field(c, "trim_start_mm", &c.t("tube.trim"), Unit::Mm, n("trim_start_mm", 0.0)).enabled(!p.nodes).letter('D'));
    f.push(c.check("reverse", "tube.reverse", p.draft["reverse"] == true).enabled(!p.nodes));
    f.push(number_field(c, "roll_deg", &c.t("tube.roll"), Unit::Deg, n("roll_deg", 0.0)).letter('A'));
    f.push(Field::new("source", c.t("tube.source"), Kind::Text, p.draft["source"].as_str().unwrap_or("")));

    f.heading(&c.t("tube.bends"));
    for (i, b) in p.bends.iter().enumerate() {
        let k = &b.key;
        let shown = |v: f64| if b.new { None } else { Some(v) };
        f.heading(&c.lang.f("tube.bend", &[("index", &(i + 1).to_string())]));
        let frac = number_field(c, &format!("{k}.fraction"), &c.t("tube.chordPosition"), Unit::Pct, shown(b.fraction));
        let off = number_field(c, &format!("{k}.offset_mm"), &c.t("tube.offset"), Unit::Mm, shown(b.offset));
        let rad = number_field(c, &format!("{k}.radius_mm"), &c.t("tube.radius"), Unit::Mm, shown(b.radius));
        f.push(if i == 0 { frac.letter('E') } else { frac });
        f.push(if i == 0 { off.letter('F') } else { off });
        f.push(if i == 0 { rad.letter('G') } else { rad });
        f.push(c.check(&format!("{k}.remove"), "tube.remove", false));
    }
    let add = Field::new("add_bend", c.t("tube.addBend"), Kind::Button, "").enabled(p.bends.len() < MAX_BENDS);
    f.push(if p.member == "seat_tube" { add.hint(c.t("tube.bendSeatHint")) } else { add });
    if p.current.is_object() {
        let reset = if p.member == "seat_tube" { "tube.resetStandard" } else { "tube.resetCatalogue" };
        f.push(Field::new("reset", c.t(reset), Kind::Button, ""));
    }
    f.notes.push(c.t("tube.editorHelp"));
    f
}

/// Studio's `tube.authored.materialReport` under the material of a resolved tube.
fn material_report(c: &Ctx, resolved: &Value) -> Option<String> {
    let material = resolved["material"].as_str()?;
    let mass = resolved["estimated_mass_g"].as_f64()?;
    let density = resolved["assumed_density_g_cm3"].as_f64()?;
    Some(c.lang.f(
        "tube.authored.materialReport",
        &[
            ("material", &c.t(&format!("tube.authored.material.{material}"))),
            ("density", &c.lang.number(density, 2)),
            ("mass", &format!("{mass:.0} g")),
        ],
    ))
}

/// Studio's `tubeErrorText`: the editor's own words for the core's section errors.
fn tube_error(lang: crate::i18n::Lang, message: &str) -> String {
    let n = numbers(message);
    if message.contains("The shape change between stations") && n.len() >= 5 {
        return lang.f("tube.authored.slopeError", &[("from", &n[0]), ("to", &n[1]), ("move", &n[2]), ("over", &n[3]), ("needed", &n[4])]);
    }
    if message.contains("Invalid tube section at station") && message.contains("leaves no bore") && n.len() >= 4 {
        return lang.f("tube.authored.boreError", &[("station", &n[0]), ("wall", &n[1]), ("size", &n[2]), ("limit", &n[3])]);
    }
    if message.contains("bore no longer surrounds the tube axis") {
        return lang.t("tube.authored.aeroBoreError").into();
    }
    if message.contains("Centreline stations need the start, middle and end nodes") {
        return lang.t("tube.authored.orderError").into();
    }
    match message {
        "Tube stock is too short for the curved cut" => lang.t("tube.stockError").into(),
        "Bend radius is too small for section envelope" => lang.t("tube.bendError").into(),
        _ => message.to_string(),
    }
}

/// One station row as typed: its section (exact when untouched).
fn read_section(d: &Draft, row: &StationRow) -> Result<Section, String> {
    let k = &row.key;
    let exact = |v: f64| (!row.new).then_some(v);
    let preset = d.text(&format!("{k}.shape")).filter(|s| PRESETS.contains(&s.as_str())).unwrap_or_else(|| row.section.preset.clone());
    Ok(Section {
        width: read_number(d, &format!("{k}.width_mm"), exact(row.section.width), (0.0, 200.0))?,
        height: read_number(d, &format!("{k}.height_mm"), exact(row.section.height), (0.0, 200.0))?,
        wall: read_number(d, &format!("{k}.wall_mm"), exact(row.section.wall), (0.0, 100.0))?,
        corner: read_number(d, &format!("{k}.corner_radius_mm"), exact(row.section.corner), (0.0, 100.0))?,
        preset,
    })
}

fn station(pos_key: &str, pos: f64, s: &Section) -> Value {
    let mut m = s.stored();
    m.insert(pos_key.into(), json!(pos));
    Value::Object(m)
}

/// The mean section of two of the same kind (Studio's midpoint and middle node).
fn mean(a: &Section, b: &Section) -> Section {
    if stored_kind(&a.preset) != stored_kind(&b.preset) {
        return a.clone();
    }
    Section {
        preset: a.preset.clone(),
        width: (a.width + b.width) / 2.0,
        height: (a.height + b.height) / 2.0,
        wall: (a.wall + b.wall) / 2.0,
        corner: (a.corner + b.corner) / 2.0,
    }
}

/// Studio's `tubeDraft()` from the typed rows: the override to send.
fn profile_draft(d: &Draft, p: &Profile) -> Result<Value, String> {
    let lang = d.app.lang();
    let to_nodes = d.text("reference").map_or(p.nodes, |r| r == "nodes");
    let uniform = d.text("uniform").as_deref() == Some("true");
    let stock = read_number(d, "stock_length_mm", Some(p.draft["stock_length_mm"].as_f64().unwrap_or(1000.0)), (0.0, 5000.0))?;
    let source = d.text("source").unwrap_or_default();
    if source.is_empty() {
        return Err(lang.f("field_invalid", &[("field", lang.t("tube.source")), ("text", "")]));
    }
    let mut bends = Vec::new();
    for b in &p.bends {
        if d.text(&format!("{}.remove", b.key)).as_deref() == Some("true") {
            continue;
        }
        let exact = |v: f64| (!b.new).then_some(v);
        let fraction = read_number(d, &format!("{}.fraction", b.key), exact(b.fraction), (0.0, 1.0))?;
        let offset = read_number(d, &format!("{}.offset_mm", b.key), exact(b.offset), (-200.0, 200.0))?;
        let radius = read_number(d, &format!("{}.radius_mm", b.key), exact(b.radius), (0.0, 2000.0))?;
        bends.push(json!({"fraction": fraction, "offset_mm": offset, "radius_mm": radius}));
    }
    // Order both saved and newly added bends by fraction, keeping each bend's offset and radius with it.
    bends.sort_by(|a, b| a["fraction"].as_f64().unwrap_or(0.0).total_cmp(&b["fraction"].as_f64().unwrap_or(0.0)));
    let mut common = Map::new();
    common.insert("roll_deg".into(), json!(read_number(d, "roll_deg", p.draft["roll_deg"].as_f64(), (-180.0, 180.0))?));
    common.insert("source".into(), json!(source));
    common.insert("bends".into(), json!(bends));
    if let Some(m) = d.text("material").filter(|m| MATERIALS.contains(&m.as_str())) {
        common.insert("material".into(), json!(m));
    }

    // Rows as typed: (node, position, section), the removed ones left out.
    let mut rows: Vec<(Node, f64, Section)> = Vec::new();
    for row in &p.rows {
        if row.node == Node::Station && d.text(&format!("{}.remove", row.key)).as_deref() == Some("true") {
            continue;
        }
        let section = read_section(d, row)?;
        let pos = match row.node {
            Node::Start => 0.0,
            Node::Middle => 0.5,
            Node::End => {
                if p.nodes {
                    1.0
                } else {
                    stock
                }
            }
            Node::Station => {
                let (exact, range) = if p.nodes { (row.pos, (0.0, 1.0)) } else { (row.pos, (0.0, 5000.0)) };
                read_number(d, &format!("{}.pos", row.key), (!row.new).then_some(exact), range)?
            }
        };
        rows.push((row.node, pos, section));
    }
    // Rows follow their positions (Studio's `sortStationRows`), the start and end fixed.
    if rows.len() > 2 {
        let end = rows.len() - 1;
        rows[1..end].sort_by(|a, b| a.1.total_cmp(&b.1));
    }
    let first = rows.first().map(|r| r.2.clone()).ok_or("stations")?;
    let last = rows.last().map(|r| r.2.clone()).unwrap_or(first.clone());

    let out = if to_nodes {
        let list: Vec<Value> = if uniform {
            vec![station("at", 0.0, &first), station("at", 0.5, &first), station("at", 1.0, &first)]
        } else if !p.nodes {
            // Switching the reference keeps the start and end sections and the middle node's shape.
            vec![station("at", 0.0, &first), station("at", 0.5, &mean(&first, &last)), station("at", 1.0, &last)]
        } else {
            rows.iter().map(|(_, pos, s)| station("at", *pos, s)).collect()
        };
        let mut m = common;
        m.insert("centreline_stations".into(), json!(list));
        Value::Object(m)
    } else {
        let list: Vec<Value> = if uniform {
            vec![station("s_mm", 0.0, &first), station("s_mm", stock, &first)]
        } else if p.nodes {
            vec![station("s_mm", 0.0, &first), station("s_mm", stock, &last)]
        } else {
            rows.iter().map(|(_, pos, s)| station("s_mm", *pos, s)).collect()
        };
        let mut m = common;
        m.insert("stock_length_mm".into(), json!(stock));
        m.insert(
            "trim_start_mm".into(),
            json!(read_number(d, "trim_start_mm", Some(p.draft["trim_start_mm"].as_f64().unwrap_or(0.0)), (0.0, 5000.0))?),
        );
        m.insert("reverse".into(), json!(d.text("reverse").as_deref() == Some("true")));
        m.insert("stations".into(), json!(list));
        Value::Object(m)
    };
    Ok(out)
}

/// The document's tube overrides with `member` set to `draft` (or removed).
fn with_override(scene: &Value, member: &str, draft: Option<Value>) -> Value {
    let mut all = scene["effective_geometry"]["tube_overrides"].as_object().cloned().unwrap_or_default();
    match draft {
        Some(v) => {
            all.insert(member.to_string(), v);
        }
        None => {
            all.remove(member);
        }
    }
    Value::Object(all)
}

/// Studio's `applyTubeDraft(tubeDraft())`.
fn apply_profile(d: &Draft) -> Outcome {
    let c = ctx(d);
    let p = profile_model(&c);
    let draft = profile_draft(d, &p)?;
    if draft == p.current {
        return Ok(None);
    }
    let overrides = with_override(d.scene(), &p.member, Some(draft));
    d.engine().set_fields(d.doc(), d.scene(), &[("tube_overrides", overrides)], false).map(Some).map_err(|e| tube_error(d.app.lang(), &e))
}

fn profile_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    match key {
        "reset" => {
            let p = {
                let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
                let c = Ctx { lang: app.lang(), units: app.settings.units, app, sel: &sel };
                profile_model(&c).member
            };
            let d = app.doc();
            // As Studio's `applyTubeDraft(null)`: the remaining overrides, an empty object when none is left.
            let overrides = with_override(&d.drawing.scene, &p, None);
            app.engine.set_fields(&d.document, &d.drawing.scene, &[("tube_overrides", overrides)], false).map(Some)
        }
        "add_station" => {
            add_station(app);
            Ok(None)
        }
        "add_bend" => {
            add_bend(app);
            Ok(None)
        }
        _ => Ok(None),
    }
}

/// Where the history stands: rows added to a draft belong to this step only, so an
/// undo, or an edit that brings the same profile back, does not bring them back.
/// The route's points in panel order: saved `w{i}` then added `nw{k}`, or the order
/// Move up / Move down left in `route.order` while the panel still shows that route.
fn point_order(sel: &BTreeMap<String, String>, base: &str, saved: usize, added: usize) -> Vec<String> {
    let mut keys: Vec<String> = (0..saved).map(|i| format!("w{i}")).chain((0..added).map(|k| format!("nw{k}"))).collect();
    if sel.get("route.base").map(String::as_str) == Some(base) {
        if let Some(order) = sel.get("route.order") {
            let chosen: Vec<String> = order.split(',').map(str::to_string).collect();
            let mut sorted = chosen.clone();
            sorted.sort();
            let mut all = keys.clone();
            all.sort();
            if sorted == all {
                keys = chosen;
            }
        }
    }
    keys
}

fn step_mark(app: &BikeCraftApp) -> String {
    let h = &app.doc().history;
    format!("{}/{}", h.current(), h.steps().len())
}

/// The rows as typed, for the add buttons: (key, position, section texts).
fn typed_rows(app: &BikeCraftApp, p: &Profile) -> Vec<(f64, BTreeMap<&'static str, String>, String)> {
    let t = typed(app);
    let units = app.settings.units;
    let mut out = Vec::new();
    for row in &p.rows {
        if t.get(&format!("{}.remove", row.key)).map(String::as_str) == Some("true") {
            continue;
        }
        let pos = match row.node {
            Node::Start => 0.0,
            Node::Middle => 0.5,
            Node::End => {
                if p.nodes {
                    1.0
                } else {
                    t.get("stock_length_mm")
                        .and_then(|s| parse(units, Unit::Mm, s))
                        .unwrap_or(p.draft["stock_length_mm"].as_f64().unwrap_or(1000.0))
                }
            }
            Node::Station => {
                let unit = if p.nodes { Unit::Pct } else { Unit::Mm };
                match t.get(&format!("{}.pos", row.key)).and_then(|s| parse(units, unit, s)) {
                    Some(v) => v,
                    None => continue,
                }
            }
        };
        let mut texts = BTreeMap::new();
        for k in ["width_mm", "height_mm", "wall_mm", "corner_radius_mm"] {
            texts.insert(k, t.get(&format!("{}.{k}", row.key)).cloned().unwrap_or_default());
        }
        let shape = t.get(&format!("{}.shape", row.key)).cloned().unwrap_or_else(|| row.section.preset.clone());
        out.push((pos, texts, shape));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Studio's `widestTubeInterval`: the first of the widest positive gaps (`(item, width)` pairs).
fn widest<T>(gaps: impl Iterator<Item = (T, f64)>) -> Option<(T, f64)> {
    gaps.fold(None, |best, (item, width)| match best {
        Some((_, w)) if width <= w => best,
        _ if width > 0.0 => Some((item, width)),
        _ => best,
    })
}

/// Studio's `#add-tube-station`: a station at the middle of the widest interval,
/// with the mean section of its neighbours when they share a shape.
fn add_station(app: &mut BikeCraftApp) {
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    let units = app.settings.units;
    let p = {
        let c = Ctx { lang: app.lang(), units, app, sel: &sel };
        profile_model(&c)
    };
    if p.rows.len().saturating_sub(1) >= MAX_STATION_ROWS {
        return;
    }
    let rows = typed_rows(app, &p);
    let Some((i, _)) = widest(rows.windows(2).enumerate().map(|(i, w)| (i, w[1].0 - w[0].0))) else {
        return;
    };
    let (left, right) = (&rows[i], &rows[i + 1]);
    let middle = (left.0 + right.0) / 2.0;
    let n = count(&sel, &p, "rows.stations");
    let key = format!("n{n}");
    let mut extra = vec![(format!("{key}.shape"), left.2.clone()), ("uniform".into(), "false".into())];
    let pos_unit = if p.nodes { Unit::Pct } else { Unit::Mm };
    extra.push((format!("{key}.pos"), format(app.lang(), units, pos_unit, middle)));
    let same = stored_kind(&left.2) == stored_kind(&right.2);
    for k in ["width_mm", "height_mm", "wall_mm", "corner_radius_mm"] {
        let (a, b) = (parse(units, Unit::Mm, &left.1[k]), parse(units, Unit::Mm, &right.1[k]));
        let v = match (a, b) {
            (Some(a), Some(b)) if same => format(app.lang(), units, Unit::Mm, (a + b) / 2.0),
            _ => left.1[k].clone(),
        };
        extra.push((format!("{key}.{k}"), v));
    }
    let base = p.base.clone();
    restructure(
        app,
        |s| {
            reset_rows_if_stale(s, &base);
            s.insert("rows.stations".into(), (n + 1).to_string());
            s.insert("station".into(), key);
        },
        &extra,
    );
}

/// How many rows of a kind the draft already added (0 when the document changed since).
fn count(sel: &BTreeMap<String, String>, p: &Profile, key: &str) -> usize {
    if sel.get("rows.base") != Some(&p.base) {
        return 0;
    }
    sel.get(key).and_then(|n| n.parse().ok()).unwrap_or(0)
}

fn reset_rows_if_stale(s: &mut BTreeMap<String, String>, base: &str) {
    if s.get("rows.base").map(String::as_str) != Some(base) {
        s.remove("rows.stations");
        s.remove("rows.bends");
        s.insert("rows.base".into(), base.to_string());
    }
}

/// Studio's `#add-tube-bend`: in the widest gap between bends, ±15 mm, radius 40 mm.
fn add_bend(app: &mut BikeCraftApp) {
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    let units = app.settings.units;
    let p = {
        let c = Ctx { lang: app.lang(), units, app, sel: &sel };
        profile_model(&c)
    };
    if p.bends.len() >= MAX_BENDS {
        return;
    }
    let t = typed(app);
    let mut cuts = vec![0.0];
    for b in &p.bends {
        if let Some(v) = t.get(&format!("{}.fraction", b.key)).and_then(|s| parse(units, Unit::Pct, s)) {
            cuts.push(v);
        }
    }
    cuts.push(1.0);
    cuts.sort_by(f64::total_cmp);
    let Some((mid, _)) = widest(cuts.windows(2).map(|w| ((w[0] + w[1]) / 2.0, w[1] - w[0]))) else {
        return;
    };
    let n = count(&sel, &p, "rows.bends");
    let key = format!("nb{n}");
    let offset = if p.bends.len() % 2 == 1 { -15.0 } else { 15.0 };
    let extra = vec![
        (format!("{key}.fraction"), format(app.lang(), units, Unit::Pct, mid)),
        (format!("{key}.offset_mm"), format(app.lang(), units, Unit::Mm, offset)),
        (format!("{key}.radius_mm"), format(app.lang(), units, Unit::Mm, 40.0)),
    ];
    let base = p.base.clone();
    restructure(
        app,
        |s| {
            reset_rows_if_stale(s, &base);
            s.insert("rows.bends".into(), (n + 1).to_string());
        },
        &extra,
    );
}

// ----- Materiale (#181) -----------------------------------------------------------------------
//
// The per-tube material of Studio's tube editor (`#tube-material`, stored as
// `tube_overrides[role].material`) and of fitted extra tubes
// (`frame-topology.js`), with the core's estimated mass (`tubing[role]`).

const FITTED_MATERIALS: &[&str] = &["steel", "aluminium", "titanium"];

fn material(c: &Ctx) -> Form {
    let mut f = Form { schematic: true, ..Default::default() };
    let overrides = &c.scene()["effective_geometry"]["tube_overrides"];
    let tubing = &c.scene()["tubing"];
    let mut rows = Vec::new();
    let mut total = 0.0;
    let mut opts = vec![(String::new(), c.t("tube.authored.materialNone"))];
    opts.extend(MATERIALS.iter().map(|m| (m.to_string(), c.t(&format!("tube.authored.material.{m}")))));
    let mass_text = |v: Option<f64>| v.map_or("—".to_string(), |m| format!("{m:.0} g"));
    for member in PROFILE_MEMBERS {
        if omitted(c, member) {
            continue;
        }
        let axis = tube_axis(member);
        f.highlight.push(axis);
        let current = overrides[*member]["material"].as_str().unwrap_or("").to_string();
        let label = c.t(&format!("tube.role.{member}"));
        f.push(
            Field::new(format!("mat.{member}"), label.clone(), Kind::Choice(opts.clone()), current.clone())
                .at(Anchor::Between(axis.0, axis.1)),
        );
        let resolved = &tubing[*member];
        let mass = resolved["estimated_mass_g"].as_f64();
        total += mass.unwrap_or(0.0);
        let mat = if current.is_empty() { c.t("tube.authored.materialNone") } else { c.t(&format!("tube.authored.material.{current}")) };
        let density = resolved["assumed_density_g_cm3"].as_f64().map_or("—".to_string(), |d| c.lang.number(d, 2));
        rows.push(vec![label, mat, density, mass_text(mass)]);
    }
    // Fitted extra tubes carry their own material (steel, aluminium or titanium).
    let extra = c.geometry()["topology"]["extra_tubes"].as_array().cloned().unwrap_or_default();
    let solved = c.scene()["effective_geometry"]["extra_tubes"].as_array().cloned().unwrap_or_default();
    let fitted: Vec<(usize, &Value)> = extra.iter().enumerate().filter(|(_, t)| t["material"].is_string()).collect();
    if !fitted.is_empty() {
        f.heading(&c.t("topology.add"));
    }
    for (i, t) in fitted {
        let id = t["id"].as_str().unwrap_or("").to_string();
        let current = t["material"].as_str().unwrap_or("").to_string();
        let options = FITTED_MATERIALS.iter().map(|m| (m.to_string(), c.t(&format!("tube.authored.material.{m}")))).collect();
        f.push(Field::new(format!("xmat.{i}"), id.clone(), Kind::Choice(options), current.clone()));
        let fab = solved.iter().find(|s| s["id"] == id.as_str()).map(|s| s["fabrication"].clone()).unwrap_or(Value::Null);
        let mass = fab["estimated_mass_g"].as_f64();
        total += mass.unwrap_or(0.0);
        let density = fab["assumed_density_g_cm3"].as_f64().map_or("—".to_string(), |d| c.lang.number(d, 2));
        rows.push(vec![id, c.t(&format!("tube.authored.material.{current}")), density, mass_text(mass)]);
    }
    rows.push(vec![c.t("tube_mass_total"), String::new(), String::new(), if total > 0.0 { format!("{total:.0} g") } else { "—".into() }]);
    f.push(Field::new(
        "masses",
        c.t("tube_mass"),
        Kind::Table { columns: vec![c.t("tube.member"), c.t("tube.authored.material"), "g/cm³".into(), c.t("tube_mass")], rows },
        "",
    ));
    f.notes.push(c.t("tube.authored.materialHelp"));
    f
}

/// The material choices as one `project.geometry` edit: each changed main tube's
/// override with its material (when the tube has none yet, the stations of its
/// trimmed wall profile, so a material never changes the walls), and the fitted
/// extra tubes' topology.
fn apply_material(d: &Draft) -> Outcome {
    let c = ctx(d);
    let scene = d.scene();
    let mut overrides = scene["effective_geometry"]["tube_overrides"].as_object().cloned().unwrap_or_default();
    let mut topology = d.geometry()["topology"].clone();
    let (mut tubes, mut extra) = (false, false);
    for (f, v) in &d.edits {
        let value = v.as_str().unwrap_or("");
        if let Some(member) = f.key.strip_prefix("mat.") {
            let mut o = match overrides.get(member) {
                Some(o) => o.clone(),
                None if value.is_empty() => continue,
                None => trimmed_tube_draft(&c, member),
            };
            match o.as_object_mut() {
                Some(m) if value.is_empty() => {
                    m.remove("material");
                }
                Some(m) => {
                    m.insert("material".into(), json!(value));
                }
                None => continue,
            }
            overrides.insert(member.to_string(), o);
            tubes = true;
        } else if let Some(i) = f.key.strip_prefix("xmat.").and_then(|i| i.parse::<usize>().ok()) {
            if topology["extra_tubes"][i].is_object() {
                topology["extra_tubes"][i]["material"] = json!(value);
                extra = true;
            }
        }
    }
    let mut changes: Vec<(&str, Value)> = Vec::new();
    if tubes {
        changes.push(("tube_overrides", Value::Object(overrides)));
    }
    if extra {
        changes.push(("topology", topology));
    }
    if changes.is_empty() {
        return Ok(None);
    }
    d.engine().set_fields(d.doc(), scene, &changes, false).map(Some).map_err(|e| tube_error(d.app.lang(), &e))
}

// ----- Instradamento cavi ----------------------------------------------------------------------
//
// Studio's `cables.js` (guides and routes through `assembly.cables`),
// `boss-access.js` (`project.boss_access`) and `cable-steering.js`
// (`project.cable_steering`). One view at a time: the lines, the boss access
// study or the steering sweep.

const GUIDE_TUBES: &[&str] = &["down_tube", "top_tube", "seat_tube", "head_tube", "chain_left", "chain_drive", "seat_left", "seat_drive"];
const PURPOSES: &[&str] = &["other", "front_shift", "rear_shift", "dropper", "rear_brake", "front_brake", "motor"];
const ROUTING_MODES: &[&str] = &["unspecified", "external", "internal", "clip_on", "mixed"];
const GUIDE_KINDS: &[&str] = &["guide", "stop", "port", "clip"];

/// Studio's `guideDefaults` and `routeDefaults`.
fn guide_defaults(tube: &str) -> Value {
    json!({"kind": "guide", "tube": tube, "reference": "start", "distance_mm": 130, "clock_deg": 0, "length_mm": 12, "width_mm": 5, "channels": 1, "stand_off_mm": 1})
}

fn cables_layout(c: &Ctx) -> Value {
    let doc = &c.app.doc().document;
    let l = &doc["cables"];
    if l.is_object() {
        l.clone()
    } else {
        json!({"guides": [], "routes": []})
    }
}

fn list<'a>(v: &'a Value, key: &str) -> Vec<&'a Value> {
    v[key].as_array().map(|a| a.iter().collect()).unwrap_or_default()
}

/// The tubes a guide can sit on (Studio's `availableTubes`).
fn guide_tubes(c: &Ctx) -> Vec<&'static str> {
    let rear = engine_rear(c);
    GUIDE_TUBES.iter().copied().filter(|t| (rear || t.ends_with("_tube")) && !omitted(c, t)).collect()
}

fn engine_rear(c: &Ctx) -> bool {
    crate::engine::geometry(&c.app.doc().document)["rear_triangle"].is_object()
}

fn opts(c: &Ctx, prefix: &str, ids: &[&str]) -> Vec<(String, String)> {
    ids.iter().map(|id| (id.to_string(), c.t(&format!("{prefix}{id}")))).collect()
}

fn item_label(c: &Ctx, kind_key: &str, id: &str) -> String {
    c.lang.f("cables.item", &[("kind", &c.t(kind_key)), ("id", id)])
}

fn routing(c: &Ctx) -> Form {
    let mut f = Form { window: true, ..Default::default() };
    let view = c.sel("view", "lines");
    f.push(
        c.choice(
            "view",
            "cables.routing.title",
            vec![
                ("lines".into(), c.t("cables.heading")),
                ("boss".into(), c.t("bossAccess.title")),
                ("steering".into(), c.t("cableStudy.title")),
            ],
            &view,
        )
        .behaviour(Behaviour::Selector),
    );
    match view.as_str() {
        "boss" => boss_view(c, &mut f),
        "steering" => steering_view(c, &mut f),
        _ => lines_view(c, &mut f),
    }
    f
}

fn lines_view(c: &Ctx, f: &mut Form) {
    let layout = cables_layout(c);
    let report = &c.scene()["cables"];
    let guides = list(&layout, "guides");
    let routes = list(&layout, "routes");
    // The list, as Studio's rows: what, where, how it solves.
    let mut rows = Vec::new();
    for g in &guides {
        let id = g["id"].as_str().unwrap_or("");
        let solved = report["guides"].as_array().into_iter().flatten().find(|r| r["id"] == id);
        let marker = if solved.is_some_and(|s| s["port_status"] == "marker_only") { c.t("cables.guide.marker") } else { String::new() };
        let tube = c.t(&format!("cables.tube.{}", g["tube"].as_str().unwrap_or("")));
        let station = solved.and_then(|s| s["placement"]["station_mm"].as_f64());
        let distance = c.lang.number(g["distance_mm"].as_f64().or(station).unwrap_or(0.0), 1);
        rows.push(vec![
            item_label(c, &format!("cables.kind.{}", g["kind"].as_str().unwrap_or("guide")), id),
            c.lang.f("cables.guide.row", &[("tube", &tube), ("distance", &distance), ("marker", &marker)]),
        ]);
    }
    for r in &routes {
        let id = r["id"].as_str().unwrap_or("");
        let solved = report["routes"].as_array().into_iter().flatten().find(|x| x["id"] == id).cloned().unwrap_or(Value::Null);
        let n1 = |k: &str| solved[k].as_f64().map_or(String::new(), |v| c.lang.number(v, 1));
        let points: Vec<String> = solved["sharp_waypoints"].as_array().into_iter().flatten().map(|v| v.to_string()).collect();
        let status = match solved["status"].as_str() {
            Some("feasible") => c.lang.f("cables.route.length", &[("length", &n1("length_mm"))]),
            Some("sharp_waypoint") => c.lang.f("cables.route.sharp", &[("points", &points.join(", "))]),
            Some("insufficient_length") => c.lang.f("cables.route.availableRadius", &[("radius", &n1("available_radius_mm"))]),
            _ => String::new(),
        };
        let mode = c.t(&format!("cables.routing.{}", r["routing"].as_str().unwrap_or("unspecified")));
        rows.push(vec![
            item_label(c, &format!("cables.purpose.{}", r["purpose"].as_str().unwrap_or("other")), id),
            format!("{mode} · {status}"),
        ]);
    }
    if !rows.is_empty() {
        f.push(Field::new(
            "lines",
            c.t("cables.heading"),
            Kind::Table { columns: vec![c.t("cables.heading"), c.t("cables.routing.label")], rows },
            "",
        ));
    }
    let mut items: Vec<(String, String)> = Vec::new();
    for g in &guides {
        let id = g["id"].as_str().unwrap_or("");
        items.push((format!("g:{id}"), item_label(c, &format!("cables.kind.{}", g["kind"].as_str().unwrap_or("guide")), id)));
    }
    for r in &routes {
        let id = r["id"].as_str().unwrap_or("");
        items.push((format!("r:{id}"), item_label(c, &format!("cables.purpose.{}", r["purpose"].as_str().unwrap_or("other")), id)));
    }
    let chosen = c.sel("item", items.first().map_or("", |(k, _)| k.as_str()));
    let chosen = if items.iter().any(|(k, _)| *k == chosen) { chosen } else { items.first().map(|(k, _)| k.clone()).unwrap_or_default() };
    if !items.is_empty() {
        f.push(c.choice("item", "cables.itemLabel", items, &chosen).behaviour(Behaviour::Selector));
    }
    f.push(Field::new("add_guide", c.t("cables.guide.add"), Kind::Button, "").enabled(guides.len() < 32));
    f.push(Field::new("add_route", c.t("cables.route.add"), Kind::Button, "").enabled(routes.len() < 12));
    if let Some(id) = chosen.strip_prefix("g:") {
        if let Some(g) = guides.iter().find(|g| g["id"] == id) {
            guide_fields(c, f, g);
        }
    } else if let Some(id) = chosen.strip_prefix("r:") {
        if let Some(r) = routes.iter().find(|r| r["id"] == id) {
            route_fields(c, f, r, &guides);
        }
    }
    f.notes.push(c.t("cables.routing.help"));
}

fn guide_fields(c: &Ctx, f: &mut Form, g: &Value) {
    let n = |k: &str| g[k].as_f64();
    let placed = g["placement"].is_object();
    f.diagram = Some(if placed { "cable_guide-placed" } else { "cable_guide" });
    f.heading(&c.t("cables.guide.title"));
    f.push(c.choice("g.kind", "cables.guide.type", opts(c, "cables.kind.", GUIDE_KINDS), g["kind"].as_str().unwrap_or("guide")));
    let mut tubes = opts(c, "cables.tube.", &guide_tubes(c));
    let tube = g["tube"].as_str().unwrap_or("down_tube");
    if !tubes.iter().any(|(k, _)| k == tube) {
        tubes.push((tube.to_string(), c.t(&format!("cables.tube.{tube}"))));
    }
    f.push(c.choice("g.tube", "cables.guide.tube", tubes, tube).letter('T'));
    // A feature placement (#225) is edited in the Features panel; the legacy
    // distance and clock stay for the guides that still use them.
    if placed {
        f.info("g.placement", &c.t("features.placement"), super::features::summary(c, &g["placement"]));
    } else {
        f.push(
            c.choice(
                "g.reference",
                "cables.guide.reference",
                vec![("start".into(), c.t("cables.guide.start")), ("end".into(), c.t("cables.guide.end"))],
                g["reference"].as_str().unwrap_or("start"),
            )
            .letter('A'),
        );
        f.push(number_field(c, "g.distance_mm", &c.t("cables.guide.distance"), Unit::Mm, n("distance_mm")).letter('B'));
    }
    f.heading(&c.t("cables.guide.dimensions"));
    if !placed {
        f.push(
            number_field(c, "g.clock_deg", &c.t("cables.guide.clock"), Unit::Deg, n("clock_deg"))
                .hint(c.t("cables.guide.orientation"))
                .letter('C'),
        );
    }
    f.push(number_field(c, "g.length_mm", &c.t("cables.guide.length"), Unit::Mm, n("length_mm")).letter('D'));
    let clip = g["kind"] == "clip";
    f.push(
        number_field(c, "g.width_mm", &c.t(if clip { "cables.clip.bore" } else { "cables.guide.width" }), Unit::Mm, n("width_mm"))
            .letter('E'),
    );
    f.push(number_field(c, "g.opening_mm", &c.t("cables.clip.opening"), Unit::Mm, Some(n("opening_mm").unwrap_or(2.0))).letter('F'));
    f.push(number_field(c, "g.channels", &c.t("cables.guide.channels"), Unit::Plain, n("channels")).letter('G'));
    f.push(number_field(c, "g.stand_off_mm", &c.t("cables.guide.standoff"), Unit::Mm, n("stand_off_mm")).letter('H'));
    f.push(Field::new("remove_item", c.t("cables.guide.remove"), Kind::Button, ""));
}

fn route_fields(c: &Ctx, f: &mut Form, r: &Value, guides: &[&Value]) {
    let n = |k: &str| r[k].as_f64();
    f.diagram = Some("cable_route");
    f.heading(&c.t("cables.route.title"));
    f.push(c.choice("r.purpose", "cables.route.purpose", opts(c, "cables.purpose.", PURPOSES), r["purpose"].as_str().unwrap_or("other")));
    f.push(c.choice(
        "r.routing",
        "cables.routing.label",
        opts(c, "cables.routing.", ROUTING_MODES),
        r["routing"].as_str().unwrap_or("unspecified"),
    ));
    f.push(number_field(c, "r.diameter_mm", &c.t("cables.route.diameter"), Unit::Mm, n("diameter_mm")).letter('A'));
    f.push(number_field(c, "r.bend_radius_mm", &c.t("cables.route.radius"), Unit::Mm, n("bend_radius_mm")).letter('B'));
    let mut hosts: Vec<(String, String)> = vec![(String::new(), "—".into())];
    hosts.extend(guides.iter().map(|g| {
        let id = g["id"].as_str().unwrap_or("");
        (id.to_string(), item_label(c, &format!("cables.kind.{}", g["kind"].as_str().unwrap_or("guide")), id))
    }));
    let ports: Vec<(String, String)> = std::iter::once((String::new(), "—".to_string()))
        .chain(guides.iter().filter(|g| g["kind"] == "port").map(|g| {
            let id = g["id"].as_str().unwrap_or("").to_string();
            (id.clone(), id)
        }))
        .collect();
    let id = r["id"].as_str().unwrap_or("");
    let base = format!("{}:{id}:{r}", step_mark(c.app));
    let added =
        |k: &str| if c.sel.get("route.base") == Some(&base) { c.sel.get(k).and_then(|n| n.parse::<usize>().ok()).unwrap_or(0) } else { 0 };
    let points = list(r, "waypoints");
    let mut index = 0;
    let mut point = |f: &mut Form, key: String, p: Option<&Value>| {
        index += 1;
        f.heading(&c.lang.f("cables.point.number", &[("index", &index.to_string())]));
        if index == 1 {
            if let Some(head) = f.fields.last_mut() {
                head.hint = Some(c.t("cables.route.origin").to_string());
            }
        }
        let free = p.is_none_or(Value::is_array);
        f.push(c.choice(
            &format!("{key}.type"),
            "cables.point.reference",
            vec![("free".into(), c.t("cables.point.free")), ("guide".into(), c.t("cables.point.guideChannel"))],
            if p.is_none() {
                ""
            } else if free {
                "free"
            } else {
                "guide"
            },
        ));
        let xyz = |i: usize| p.and_then(|p| p[i].as_f64()).filter(|_| free);
        for (i, (axis, letter)) in [("x", 'C'), ("y", 'D'), ("z", 'E')].iter().enumerate() {
            f.push(
                number_field(
                    c,
                    &format!("{key}.{axis}"),
                    &c.t(&format!("cables.point.{axis}")),
                    Unit::Mm,
                    if p.is_none() { None } else { Some(xyz(i).unwrap_or(0.0)) },
                )
                .letter(*letter),
            );
        }
        let host = p.filter(|_| !free).and_then(|p| p["guide"].as_str()).unwrap_or("");
        f.push(c.choice(&format!("{key}.guide"), "cables.point.guide", hosts.clone(), host));
        let channel = p.filter(|_| !free).map(|p| p["channel"].as_f64().unwrap_or(1.0));
        f.push(
            number_field(
                c,
                &format!("{key}.channel"),
                &c.t("cables.point.channel"),
                Unit::Plain,
                if p.is_none() { None } else { Some(channel.unwrap_or(1.0)) },
            )
            .letter('F'),
        );
        f.push(c.check(&format!("{key}.remove"), "cables.point.remove", false));
    };
    let order = point_order(c.sel, &base, points.len(), added("route.points"));
    for (at, key) in order.iter().enumerate() {
        let p = key.strip_prefix('w').and_then(|i| i.parse::<usize>().ok()).and_then(|i| points.get(i).copied());
        point(f, key.clone(), p);
        f.push(Field::new(format!("{key}.up"), c.t("cables.point.moveUp"), Kind::Button, "").enabled(at > 0));
        f.push(Field::new(format!("{key}.down"), c.t("cables.point.moveDown"), Kind::Button, "").enabled(at + 1 < order.len()));
    }
    f.push(Field::new("add_point", c.t("cables.route.addPoint"), Kind::Button, "").enabled(points.len() + added("route.points") < 32));
    // Mixed routing: its internal sections between two ports.
    let spans = list(r, "internal_spans");
    let span = |f: &mut Form, key: String, s: Option<&Value>| {
        f.heading(&c.t("cables.routing.addSpan"));
        for end in ["entry", "exit"] {
            let v = s.and_then(|s| s[end].as_str()).unwrap_or("");
            f.push(c.choice(&format!("{key}.{end}"), &format!("cables.routing.{end}"), ports.clone(), v));
        }
        f.push(c.check(&format!("{key}.remove"), "cables.routing.removeSpan", false));
    };
    for (i, s) in spans.iter().enumerate() {
        span(f, format!("sp{i}"), Some(s));
    }
    for k in 0..added("route.spans") {
        span(f, format!("nsp{k}"), None);
    }
    f.push(Field::new("add_span", c.t("cables.routing.addSpan"), Kind::Button, ""));
    f.push(Field::new("remove_item", c.t("cables.route.remove"), Kind::Button, ""));
    f.notes.push(c.t("cables.route.help"));
}

/// Studio's `cableError`: the core's cable messages in the user's words.
fn cable_error(lang: crate::i18n::Lang, message: &str) -> String {
    let key = match message {
        "Cable guides require unique IDs and at most 32 entries." => Some("cables.error.guideLimit"),
        "Cable routes require unique IDs and at most 12 entries." => Some("cables.error.routeLimit"),
        "Invalid cable guide parameters." => Some("cables.error.guideParameters"),
        "Invalid cable route parameters." => Some("cables.error.routeParameters"),
        "A cable port needs one channel and a length at least its width." => Some("cables.error.portLength"),
        "Only mixed routing requires internal spans."
        | "Each transition must reference one unique port waypoint."
        | "Internal spans must be ordered, separate and nonempty."
        | "Mixed routing needs an external section." => Some("cables.routing.spanError"),
        "A clip needs an opening smaller than its bore; only clips have openings." => Some("cables.clip.error"),
        "A clip-on line can reference only clips." => Some("cables.routing.clipError"),
        _ => None,
    };
    if let Some(k) = key {
        return lang.t(k).into();
    }
    for (prefix, suffix, key) in [
        ("Cable guide ", " exceeds the usable tube length.", "cables.error.guideTubeLength"),
        ("Cable guide ", " requires a modeled rear triangle.", "cables.error.guideRear"),
        ("Cable route ", " references a missing guide or channel.", "cables.error.missingChannel"),
        ("Cable route ", " is wider than its guide channel.", "cables.error.channelWidth"),
        ("Cable route ", " has coincident consecutive waypoints.", "cables.error.coincidentPoints"),
    ] {
        if let Some(id) = message.strip_prefix(prefix).and_then(|r| r.strip_suffix(suffix)).filter(|id| !id.contains(' ')) {
            return lang.f(key, &[("id", id)]);
        }
    }
    message.to_string()
}

/// `assembly.cables` with one list replaced, as Studio's `apply({[kind]: values})`.
fn cables_edit(app: &BikeCraftApp, kind: &str, values: Vec<Value>) -> Outcome {
    let changes = json!({ kind: values });
    app.engine
        .operation("assembly.cables", json!({"document": app.doc().document, "changes": changes}))
        .map(Some)
        .map_err(|e| cable_error(app.lang(), &e))
}

/// Studio's `nextId`: `guida-N` / `percorso-N`.
fn next_id(items: &[&Value], prefix: &str) -> String {
    (1..).map(|i| format!("{prefix}-{i}")).find(|id| !items.iter().any(|x| x["id"] == id.as_str())).unwrap_or_default()
}

fn apply_routing(d: &Draft) -> Outcome {
    let c = ctx(d);
    if c.sel("view", "lines") != "lines" {
        return Ok(None);
    }
    let layout = cables_layout(&c);
    let item = d.text("item").unwrap_or_default();
    let lang = d.app.lang();
    if let Some(id) = item.strip_prefix("g:") {
        let guides = list(&layout, "guides");
        let Some(old) = guides.iter().find(|g| g["id"] == id) else { return Ok(None) };
        let n = |k: &str, range: (f64, f64)| read_number(d, &format!("g.{k}"), old[k].as_f64(), range);
        let kind = d.text("g.kind").unwrap_or_else(|| "guide".into());
        // Studio's `readFields(dialog, guideDefaults)` plus the kind's own rules.
        let mut g = json!({
            "id": id,
            "kind": kind,
            "tube": d.text("g.tube").unwrap_or_default(),
            "length_mm": n("length_mm", (3.0, 60.0))?,
            "width_mm": n("width_mm", (2.0, 15.0))?,
            "channels": n("channels", (1.0, 4.0))?.round() as u64,
            "stand_off_mm": n("stand_off_mm", (0.0, 20.0))?,
        });
        // Keep what this panel does not edit: the feature placement, the port's
        // fitting and drilling tool and the catalogue preset it came from.
        if old["placement"].is_object() {
            g["placement"] = old["placement"].clone();
        } else {
            g["reference"] = json!(d.text("g.reference").unwrap_or_else(|| "start".into()));
            g["distance_mm"] = json!(n("distance_mm", (0.0, 2000.0))?);
            g["clock_deg"] = json!(n("clock_deg", (-180.0, 180.0))?);
        }
        if kind == "port" && old["fitting"].is_string() {
            g["fitting"] = old["fitting"].clone();
        }
        if kind == "port" && old["tool"].is_object() {
            g["tool"] = old["tool"].clone();
        }
        if old["preset"].is_string() {
            g["preset"] = old["preset"].clone();
        }
        match kind.as_str() {
            "clip" => {
                let opening = read_number(d, "g.opening_mm", Some(old["opening_mm"].as_f64().unwrap_or(2.0)), (0.0, 15.0))?;
                if !(opening > 0.0 && opening < g["width_mm"].as_f64().unwrap_or(0.0)) {
                    return Err(lang.t("cables.clip.error").into());
                }
                g["opening_mm"] = json!(opening);
            }
            "port" => {
                g["channels"] = json!(1);
                g["stand_off_mm"] = json!(0);
                if g["length_mm"].as_f64() < g["width_mm"].as_f64() {
                    return Err(lang.t("cables.error.portLength").into());
                }
            }
            _ => {}
        }
        let values: Vec<Value> = guides.iter().map(|x| if x["id"] == id { g.clone() } else { (*x).clone() }).collect();
        return cables_edit(d.app, "guides", values);
    }
    if let Some(id) = item.strip_prefix("r:") {
        let routes = list(&layout, "routes");
        let Some(old) = routes.iter().find(|r| r["id"] == id) else { return Ok(None) };
        let n = |k: &str, range: (f64, f64)| read_number(d, &format!("r.{k}"), old[k].as_f64(), range);
        let mut r = json!({
            "id": id,
            "purpose": d.text("r.purpose").unwrap_or_else(|| "other".into()),
            "diameter_mm": n("diameter_mm", (1.0, 12.0))?,
            "bend_radius_mm": n("bend_radius_mm", (5.0, 200.0))?,
        });
        let routing = d.text("r.routing").unwrap_or_else(|| "unspecified".into());
        if routing != "unspecified" {
            r["routing"] = json!(routing);
        }
        let mut waypoints = Vec::new();
        let old_points = list(old, "waypoints");
        // The points in the panel's order (Move up / Move down), each with its saved value.
        let keys: Vec<(String, Option<&Value>)> = d
            .form
            .fields
            .iter()
            .filter_map(|f| {
                f.key
                    .strip_suffix(".type")
                    .filter(|k| k.strip_prefix('w').or_else(|| k.strip_prefix("nw")).is_some_and(|n| n.parse::<usize>().is_ok()))
            })
            .map(|k| (k.to_string(), k.strip_prefix('w').and_then(|i| i.parse::<usize>().ok()).and_then(|i| old_points.get(i).copied())))
            .collect();
        for (key, p) in keys {
            if d.text(&format!("{key}.remove")).as_deref() == Some("true") {
                continue;
            }
            let free = d.text(&format!("{key}.type")).is_none_or(|t| t != "guide");
            if free {
                let exact = |i: usize| p.and_then(|p| p[i].as_f64());
                let xyz: Vec<f64> = ["x", "y", "z"]
                    .iter()
                    .enumerate()
                    .map(|(i, a)| read_number(d, &format!("{key}.{a}"), exact(i), (-2000.0, 2000.0)))
                    .collect::<Result<_, _>>()?;
                waypoints.push(json!(xyz));
            } else {
                let guide = d.text(&format!("{key}.guide")).unwrap_or_default();
                let channel = read_number(d, &format!("{key}.channel"), p.and_then(|p| p["channel"].as_f64()), (1.0, 4.0))?.round() as u64;
                waypoints.push(json!({"guide": guide, "channel": channel}));
            }
        }
        if waypoints.len() < 2 {
            return Err(lang.t("cables.error.needPoints").into());
        }
        r["waypoints"] = json!(waypoints);
        if routing == "mixed" {
            let old_spans = list(old, "internal_spans");
            let keys: Vec<String> = (0..old_spans.len())
                .map(|i| format!("sp{i}"))
                .chain(
                    d.form.fields.iter().filter_map(|f| f.key.strip_suffix(".entry").filter(|k| k.starts_with("nsp")).map(str::to_string)),
                )
                .collect();
            let spans: Vec<Value> = keys
                .iter()
                .filter(|k| d.text(&format!("{k}.remove")).as_deref() != Some("true"))
                .map(|k| json!({"entry": d.text(&format!("{k}.entry")).unwrap_or_default(), "exit": d.text(&format!("{k}.exit")).unwrap_or_default()}))
                .collect();
            r["internal_spans"] = json!(spans);
        }
        let values: Vec<Value> = routes.iter().map(|x| if x["id"] == id { r.clone() } else { (*x).clone() }).collect();
        return cables_edit(d.app, "routes", values);
    }
    Ok(None)
}

fn routing_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    let lang = app.lang();
    let (layout, tubes, item) = {
        let c = Ctx { lang, units: app.settings.units, app, sel: &sel };
        let item = routing(&c).field("item").map(|f| f.value.clone()).unwrap_or_default();
        (cables_layout(&c), guide_tubes(&c), item)
    };
    let guides = list(&layout, "guides");
    let routes = list(&layout, "routes");
    match key {
        "add_guide" => {
            let tube = if tubes.contains(&"down_tube") { "down_tube" } else { "seat_tube" };
            let id = next_id(&guides, "guida");
            let mut g = guide_defaults(tube);
            g["id"] = json!(id);
            let mut values: Vec<Value> = guides.iter().map(|x| (*x).clone()).collect();
            values.push(g);
            let out = cables_edit(app, "guides", values)?;
            select_after(app, &format!("g:{id}"));
            Ok(out)
        }
        "add_route" => {
            let id = next_id(&routes, "percorso");
            let r = json!({"id": id, "purpose": "other", "diameter_mm": 4, "bend_radius_mm": 30, "waypoints": [[0, 0, 0], [100, 0, 0]]});
            let mut values: Vec<Value> = routes.iter().map(|x| (*x).clone()).collect();
            values.push(r);
            let out = cables_edit(app, "routes", values)?;
            select_after(app, &format!("r:{id}"));
            Ok(out)
        }
        "remove_item" => {
            if let Some(id) = item.strip_prefix("g:") {
                if routes.iter().any(|r| list(r, "waypoints").iter().any(|p| p["guide"] == id)) {
                    return Err(lang.t("cables.error.inUse").into());
                }
                let values = guides.iter().filter(|g| g["id"] != id).map(|g| (*g).clone()).collect();
                return cables_edit(app, "guides", values);
            }
            if let Some(id) = item.strip_prefix("r:") {
                let values = routes.iter().filter(|r| r["id"] != id).map(|r| (*r).clone()).collect();
                return cables_edit(app, "routes", values);
            }
            Ok(None)
        }
        "add_point" | "add_span" => {
            let Some(id) = item.strip_prefix("r:") else { return Ok(None) };
            let Some(r) = routes.iter().find(|r| r["id"] == id) else { return Ok(None) };
            let base = format!("{}:{id}:{r}", step_mark(app));
            let counter = if key == "add_point" { "route.points" } else { "route.spans" };
            let n =
                if sel.get("route.base") == Some(&base) { sel.get(counter).and_then(|n| n.parse::<usize>().ok()).unwrap_or(0) } else { 0 };
            let extra: Vec<(String, String)> = if key == "add_point" {
                let k = format!("nw{n}");
                vec![
                    (format!("{k}.type"), "free".into()),
                    (format!("{k}.x"), "0".into()),
                    (format!("{k}.y"), "0".into()),
                    (format!("{k}.z"), "0".into()),
                    (format!("{k}.channel"), "1".into()),
                ]
            } else {
                Vec::new()
            };
            restructure(
                app,
                |s| {
                    if s.get("route.base") != Some(&base) {
                        s.remove("route.points");
                        s.remove("route.spans");
                        s.remove("route.order");
                        s.insert("route.base".into(), base.clone());
                    }
                    s.insert(counter.into(), (n + 1).to_string());
                    if let Some(order) = s.get("route.order").cloned() {
                        if key == "add_point" {
                            s.insert("route.order".into(), format!("{order},nw{n}"));
                        }
                    }
                },
                &extra,
            );
            Ok(None)
        }
        k if k.ends_with(".up") || k.ends_with(".down") => {
            let Some(id) = item.strip_prefix("r:") else { return Ok(None) };
            let Some(r) = routes.iter().find(|r| r["id"] == id) else { return Ok(None) };
            let base = format!("{}:{id}:{r}", step_mark(app));
            let same = sel.get("route.base") == Some(&base);
            let added = if same { sel.get("route.points").and_then(|n| n.parse::<usize>().ok()).unwrap_or(0) } else { 0 };
            let mut order = point_order(&sel, &base, list(r, "waypoints").len(), added);
            let (point, up) = k.strip_suffix(".up").map_or_else(|| (k.trim_end_matches(".down"), false), |p| (p, true));
            let Some(at) = order.iter().position(|p| p == point) else { return Ok(None) };
            let other = if up { at.checked_sub(1) } else { Some(at + 1).filter(|n| *n < order.len()) };
            let Some(other) = other else { return Ok(None) };
            order.swap(at, other);
            restructure(
                app,
                |s| {
                    if !same {
                        s.remove("route.points");
                        s.remove("route.spans");
                        s.insert("route.base".into(), base.clone());
                    }
                    s.insert("route.order".into(), order.join(","));
                },
                &[],
            );
            Ok(None)
        }
        "run_boss" => {
            run_boss(app);
            Ok(None)
        }
        "run_steering" => {
            run_steering(app);
            Ok(None)
        }
        _ => Ok(None),
    }
}

/// After adding a line, the item selector shows it (the commit resets the draft).
fn select_after(app: &mut BikeCraftApp, item: &str) {
    if let Some(p) = app.panel_mut() {
        p.sel.insert("item".into(), item.to_string());
    }
}

/// A study result kept in the panel while the document is the one it was run on.
fn study(c: &Ctx, key: &str) -> Option<Value> {
    let doc = c.app.doc().document.to_string();
    let stamp = c.sel.get(&format!("{key}.doc"))?;
    if *stamp != fingerprint(&doc) {
        return None;
    }
    c.sel.get(key).and_then(|s| serde_json::from_str(s).ok())
}

fn fingerprint(s: &str) -> String {
    // FNV-1a: cheap and stable; only compares a document with itself.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}:{}", s.len())
}

fn boss_view(c: &Ctx, f: &mut Form) {
    f.notes.push(c.t("bossAccess.help"));
    let mounts: Vec<Value> = c.app.doc().document["accessories"].as_array().cloned().unwrap_or_default();
    if mounts.is_empty() {
        f.notes.push(c.t("bossAccess.unavailable"));
        return;
    }
    let last: Value = c.sel.get("boss.config").and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null);
    let ids: Vec<(String, String)> = mounts.iter().filter_map(|m| m["id"].as_str()).map(|id| (id.to_string(), id.to_string())).collect();
    let mount = last["mount"].as_str().map(str::to_string).filter(|m| ids.iter().any(|(k, _)| k == m)).unwrap_or_else(|| ids[0].0.clone());
    f.push(c.choice("b.mount", "bossAccess.mount", ids, &mount));
    let n = |k: &str, d: f64| Some(last[k].as_f64().unwrap_or(d));
    f.push(number_field(c, "b.tool_radius_mm", &c.t("bossAccess.radius"), Unit::Mm, n("tool_radius_mm", 5.0)));
    f.push(number_field(c, "b.approach_length_mm", &c.t("bossAccess.length"), Unit::Mm, n("approach_length_mm", 100.0)));
    f.push(c.check("b.include_frame_tubes", "bossAccess.frame", last["include_frame_tubes"] == true));
    f.push(c.check("b.include_seat_tube", "bossAccess.seat", last["include_seat_tube"] == true));
    f.push(c.check("b.include_rear_rack", "bossAccess.rack", last["include_rear_rack"] == true).hint(c.t("bossAccess.rackHelp")));
    f.heading(&c.t("bossAccess.tool"));
    let tool = &last["tool_approach"];
    f.push(c.check("b.tool", "bossAccess.toolEnable", tool.is_object()).hint(c.t("bossAccess.toolHelp")));
    let count = mounts.iter().find(|m| m["id"] == mount.as_str()).and_then(|m| m["count"].as_u64()).unwrap_or(2).max(1);
    let bosses: Vec<(String, String)> = (1..=count).map(|i| (i.to_string(), i.to_string())).collect();
    f.push(c.choice("b.boss", "bossAccess.toolBoss", bosses, &tool["boss_index"].as_u64().unwrap_or(1).to_string()));
    for (i, axis) in ["x", "y", "z"].iter().enumerate() {
        let v = tool["outward_direction"][i].as_f64().unwrap_or(if i == 1 { 1.0 } else { 0.0 });
        f.push(number_field(c, &format!("b.{axis}"), &axis.to_uppercase(), Unit::Plain, Some(v)));
    }
    f.push(Field::new("run_boss", c.t("bossAccess.run"), Kind::Button, ""));
    if let Some(err) = c.sel.get("boss.error") {
        f.notes.push(c.t(err));
    }
    let Some(report) = study(c, "boss.report") else {
        if c.sel.contains_key("boss.report") {
            f.notes.push(c.t("bossAccess.stale"));
        }
        return;
    };
    let target = |pair: &Value| {
        if let Some(p) = pair["part_id"].as_str() {
            c.t(&format!("bossAccess.rackPart.{p}"))
        } else if let Some(t) = pair["tube_id"].as_str() {
            c.t(&format!("attachment.tube.{t}"))
        } else {
            c.lang.f("bossAccess.bottle", &[("id", pair["bottle_id"].to_string().trim_matches('"'))])
        }
    };
    let xyz = |v: &Value| {
        v.as_array()
            .map_or(String::new(), |a| a.iter().map(|x| c.lang.number(x.as_f64().unwrap_or(0.0), 2)).collect::<Vec<_>>().join(" · "))
    };
    let mut rows = Vec::new();
    let selected = last["mount"].as_str().unwrap_or("");
    for row in report["rows"].as_array().into_iter().flatten().filter(|r| r["mount_id"] == selected) {
        let boss = format!("{} · {}", row["boss_index"].as_u64().unwrap_or(0), xyz(&row["insertion_direction"]));
        let pairs: Vec<&Value> =
            ["bottle_pairs", "frame_tube_pairs", "rear_rack_pairs"].iter().flat_map(|k| row[*k].as_array().into_iter().flatten()).collect();
        if pairs.is_empty() {
            rows.push(vec![boss.clone(), c.t("bossAccess.noPairs"), String::new()]);
        }
        for pair in pairs {
            let bounds = match (pair["lower_mm"].as_f64(), pair["upper_mm"].as_f64()) {
                (Some(a), Some(b)) => format!("{} – {}", c.lang.number(a, 2), c.lang.number(b, 2)),
                _ => String::new(),
            };
            rows.push(vec![
                boss.clone(),
                format!("{} · {}", target(pair), c.t(&format!("bossAccess.{}", pair["status"].as_str().unwrap_or("not_evaluated")))),
                bounds,
            ]);
        }
        if row["rear_rack_status"] == "not_evaluated" {
            rows.push(vec![boss, c.t("bossAccess.rackMissing"), String::new()]);
        }
    }
    let done = c.lang.f(
        "bossAccess.done",
        &[("count", &report["rows"].as_array().map_or(0, |r| r.iter().filter(|x| x["mount_id"] == selected).count()).to_string())],
    );
    f.push(Field::new(
        "boss.results",
        done,
        Kind::Table {
            columns: vec![c.t("bossAccess.toolBoss"), c.t("bossAccess.mount"), format!("{} ({})", c.t("boss_clearance"), c.units.suffix())],
            rows,
        },
        "",
    ));
}

/// Studio's `#boss-access-run`: the configuration as typed, `project.boss_access`
/// on the current document; the report stays in the panel until the project changes.
fn run_boss(app: &mut BikeCraftApp) {
    let t = typed(app);
    let lang = app.lang();
    let units = app.settings.units;
    let num = |k: &str, unit: Unit| t.get(k).and_then(|s| parse(units, unit, s));
    let (Some(radius), Some(length)) = (num("b.tool_radius_mm", Unit::Mm), num("b.approach_length_mm", Unit::Mm)) else {
        set_error(app, lang.t("bossAccess.failed"));
        return;
    };
    if !(1.0..=30.0).contains(&radius) || !(5.0..=300.0).contains(&length) {
        set_error(app, lang.t("bossAccess.failed"));
        return;
    }
    let mount = t.get("b.mount").cloned().unwrap_or_default();
    let on = |k: &str| t.get(k).map(String::as_str) == Some("true");
    let mut configuration = json!({
        "tool_radius_mm": radius,
        "approach_length_mm": length,
        "include_frame_tubes": on("b.include_frame_tubes"),
        "include_seat_tube": on("b.include_seat_tube"),
        "include_rear_rack": on("b.include_rear_rack"),
    });
    if on("b.tool") {
        let outward: Vec<f64> = ["x", "y", "z"].iter().map(|a| num(&format!("b.{a}"), Unit::Plain).unwrap_or(f64::NAN)).collect();
        if ((outward[0].powi(2) + outward[1].powi(2) + outward[2].powi(2)).sqrt() - 1.0).abs() > 1e-6 {
            set_error(app, lang.t("bossAccess.toolUnit"));
            return;
        }
        let boss: u64 = t.get("b.boss").and_then(|s| s.parse().ok()).unwrap_or(1);
        configuration["tool_approach"] = json!({"mount_id": mount, "boss_index": boss, "outward_direction": outward});
    }
    let document = app.doc().document.clone();
    let response = bikecraft_core::execute(
        &json!({"contract_version": 1, "operation": "project.boss_access", "payload": {"document": document, "configuration": configuration}}),
        app.engine.resources(),
    );
    let mut last = configuration.clone();
    last["mount"] = json!(mount);
    let stamp = fingerprint(&document.to_string());
    let outward_error = response["errors"].as_array().into_iter().flatten().any(|e| e["path"] == "/payload/configuration/tool_approach");
    restructure(
        app,
        |s| {
            s.insert("boss.config".into(), last.to_string());
            s.remove("boss.error");
            if response["ok"] == true {
                s.insert("boss.report".into(), response["result"].to_string());
                s.insert("boss.report.doc".into(), stamp);
            } else {
                s.remove("boss.report");
                s.insert("boss.error".into(), if outward_error { "bossAccess.toolOutward" } else { "bossAccess.failed" }.into());
            }
        },
        &[],
    );
    // The typed values are now the shown ones: nothing pending.
    if let (Some(form), Some(p)) = (app.form(), app.panel_mut()) {
        p.draft = form.fields.iter().map(|f| f.value.clone()).collect();
    }
}

fn set_error(app: &mut BikeCraftApp, message: &str) {
    if let Some(p) = app.panel_mut() {
        p.error = Some(message.to_string());
    }
}

fn steering_view(c: &Ctx, f: &mut Form) {
    f.notes.push(c.t("cableStudy.help"));
    let layout = cables_layout(c);
    let routes = list(&layout, "routes");
    if !routes.iter().any(|r| list(r, "waypoints").iter().any(|p| p.is_array())) {
        f.notes.push(c.t("cableStudy.unavailable"));
        return;
    }
    let last: Value = c.sel.get("steer.config").and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null);
    let n = |k: &str, d: f64| Some(last[k].as_f64().unwrap_or(d));
    f.push(number_field(c, "s.from_deg", &c.t("cableStudy.from"), Unit::Deg, n("from_deg", -70.0)));
    f.push(number_field(c, "s.to_deg", &c.t("cableStudy.to"), Unit::Deg, n("to_deg", 70.0)));
    f.push(number_field(c, "s.step_deg", &c.t("cableStudy.step"), Unit::Deg, n("step_deg", 10.0)));
    for r in &routes {
        let id = r["id"].as_str().unwrap_or("");
        f.heading(&format!("{} · {id}", c.t(&format!("cables.purpose.{}", r["purpose"].as_str().unwrap_or("other")))));
        for (i, p) in list(r, "waypoints").iter().enumerate() {
            let index = (i + 1).to_string();
            if let Some(a) = p.as_array() {
                let xyz = a.iter().map(|v| c.lang.number(v.as_f64().unwrap_or(0.0), 1)).collect::<Vec<_>>().join(" · ");
                let moving = last["moving_waypoints"][id].as_array().is_some_and(|m| m.iter().any(|v| v.as_u64() == Some(i as u64 + 1)));
                f.push(Field::new(
                    format!("mv:{id}:{index}"),
                    c.lang.f("cableStudy.point", &[("index", &index), ("xyz", &xyz)]),
                    Kind::Check,
                    moving.to_string(),
                ));
            } else {
                let channel = p["channel"].as_u64().unwrap_or(1).to_string();
                f.info(
                    &format!("fixed:{id}:{index}"),
                    &c.lang
                        .f("cableStudy.fixed", &[("index", &index), ("guide", p["guide"].as_str().unwrap_or("")), ("channel", &channel)]),
                    String::new(),
                );
            }
        }
    }
    f.heading(&c.t("cableStudy.clearance"));
    f.push(c.check("s.bottles", "cableStudy.bottles", last["include_frame_bottles"] == true).hint(c.t("cableStudy.bottlesHelp")));
    f.push(Field::new("run_steering", c.t("cableStudy.run"), Kind::Button, ""));
    if let Some(err) = c.sel.get("steer.error") {
        f.notes.push(c.t(err));
    }
    f.notes.push(c.t("cableStudy.scope"));
    let Some(report) = study(c, "steer.report") else {
        if c.sel.contains_key("steer.report") {
            f.notes.push(c.t("cableStudy.projectChanged"));
        }
        return;
    };
    let mut rows = Vec::new();
    for route in report["routes"].as_array().into_iter().flatten() {
        let id = route["id"].as_str().unwrap_or("");
        rows.push(vec![
            c.lang.f(
                "cableStudy.summary",
                &[
                    ("id", id),
                    ("feasible", &route["feasible_pose_count"].as_u64().unwrap_or(0).to_string()),
                    ("failed", &route["failed_pose_count"].as_u64().unwrap_or(0).to_string()),
                ],
            ),
            String::new(),
        ]);
        for pose in route["poses"].as_array().into_iter().flatten() {
            let status = pose["status"].as_str().unwrap_or("");
            let known = ["feasible", "sharp_waypoint", "insufficient_length", "unresolved"].contains(&status);
            let mut text = c.lang.f(
                "cableStudy.pose",
                &[
                    ("angle", &c.lang.number(pose["angle_deg"].as_f64().unwrap_or(0.0), 2)),
                    ("status", &if known { c.t(&format!("cableStudy.status.{status}")) } else { status.to_string() }),
                ],
            );
            if let Some(l) = pose["length_mm"].as_f64() {
                text = format!("{text} · {}", c.lang.f("cableStudy.length", &[("value", &c.lang.number(l, 1))]));
            }
            let radius = pose["available_radius_mm"]
                .as_f64()
                .map_or(String::new(), |r| c.lang.f("cableStudy.radius", &[("value", &c.lang.number(r, 1))]));
            rows.push(vec![text, radius]);
        }
    }
    let step = c.lang.f("cableStudy.actualStep", &[("step", &c.lang.number(report["step_deg"].as_f64().unwrap_or(0.0), 2))]);
    f.push(Field::new("steer.results", step, Kind::Table { columns: vec![c.t("cableStudy.title"), String::new()], rows }, ""));
}

/// Studio's steering sweep: the checked free points turn with the steering.
fn run_steering(app: &mut BikeCraftApp) {
    let t = typed(app);
    let lang = app.lang();
    let units = app.settings.units;
    let num = |k: &str| t.get(k).and_then(|s| parse(units, Unit::Deg, s));
    let (Some(from), Some(to), Some(step)) = (num("s.from_deg"), num("s.to_deg"), num("s.step_deg")) else {
        set_error(app, lang.t("cableStudy.failed"));
        return;
    };
    if !(-70.0..=70.0).contains(&from) || !(-70.0..=70.0).contains(&to) || !(1.0..=35.0).contains(&step) {
        set_error(app, lang.t("cableStudy.failed"));
        return;
    }
    if from >= to {
        set_error(app, lang.t("cableStudy.badRange"));
        return;
    }
    let mut moving = Map::new();
    for (k, v) in &t {
        let Some((route, index)) = k.strip_prefix("mv:").and_then(|r| r.rsplit_once(':')) else { continue };
        if v == "true" {
            let list = moving.entry(route.to_string()).or_insert_with(|| json!([]));
            if let (Some(a), Ok(i)) = (list.as_array_mut(), index.parse::<u64>()) {
                a.push(json!(i));
            }
        }
    }
    if moving.is_empty() {
        set_error(app, lang.t("cableStudy.selectPoint"));
        return;
    }
    let mut configuration = json!({"moving_waypoints": moving, "from_deg": from, "to_deg": to, "step_deg": step});
    if t.get("s.bottles").map(String::as_str) == Some("true") {
        configuration["include_frame_bottles"] = json!(true);
    }
    let document = app.doc().document.clone();
    let response = bikecraft_core::execute(
        &json!({"contract_version": 1, "operation": "project.cable_steering", "payload": {"document": document, "configuration": configuration}}),
        app.engine.resources(),
    );
    let budget = response["errors"][0]["message"].as_str().is_some_and(|m| m.contains("Bottle clearance study exceeds"));
    let stamp = fingerprint(&document.to_string());
    restructure(
        app,
        |s| {
            s.insert("steer.config".into(), configuration.to_string());
            s.remove("steer.error");
            if response["ok"] == true {
                s.insert("steer.report".into(), response["result"].to_string());
                s.insert("steer.report.doc".into(), stamp);
            } else {
                s.remove("steer.report");
                s.insert("steer.error".into(), if budget { "cableStudy.bottleBudget" } else { "cableStudy.failed" }.into());
            }
        },
        &[],
    );
    if let (Some(form), Some(p)) = (app.form(), app.panel_mut()) {
        p.draft = form.fields.iter().map(|f| f.value.clone()).collect();
    }
}
