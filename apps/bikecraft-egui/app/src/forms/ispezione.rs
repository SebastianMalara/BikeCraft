//! Finished-frame inspection (#242, Progetto › Verifiche › Collaudo): readings taken
//! on the welded frame against the design, with the signed deviation and a tolerance
//! per reading. Records live in the frame document (`inspection`,
//! `docs/specs/frame-inspection.md`), so they save, archive, share and undo with the
//! project; each keeps the revision it measured and that revision's design values.

use serde_json::{json, Value};

use super::ciclista::{button, cached, context, table};
use super::{Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Unit};
use crate::app::BikeCraftApp;

/// Readings in report order, with their unit and default tolerance.
const READINGS: [(&str, Unit, f64); 8] = [
    ("head_angle", Unit::Deg, 0.5),
    ("seat_angle", Unit::Deg, 0.5),
    ("reach", Unit::Mm, 1.),
    ("stack", Unit::Mm, 1.),
    ("chainstay", Unit::Mm, 1.),
    ("bb_drop", Unit::Mm, 1.),
    ("rear_left", Unit::Mm, 0.5),
    ("rear_right", Unit::Mm, 0.5),
];

fn is_assembly(document: &Value) -> bool {
    document.get("assembly_version").is_some()
}

/// The revision a record measures: the project without its readings, so adding a
/// record does not make the design look changed.
pub fn design_revision(document: &Value) -> String {
    let mut design = document.clone();
    let target = if is_assembly(document) { &mut design["frame"] } else { &mut design };
    if let Some(m) = target.as_object_mut() {
        m.remove("inspection");
    }
    bikecraft_host::json::revision(&design)
}

fn records(document: &Value) -> Vec<Value> {
    crate::engine::frame(document)["inspection"]["records"].as_array().cloned().unwrap_or_default()
}

/// The id a new record gets: the first free `m<n>`.
fn next_id(records: &[Value]) -> String {
    (1..).map(|n| format!("m{n}")).find(|id| records.iter().all(|r| r["id"] != id.as_str())).expect("free id")
}

/// A value in the display unit with one more decimal than the panels, trimmed.
fn number(ctx: &Ctx, unit: Unit, v: f64) -> String {
    let (v, decimals) = if unit == Unit::Mm { (ctx.units.show(v), ctx.units.decimals() + 1) } else { (v, 2) };
    ctx.lang.number(v, decimals)
}

fn shown(ctx: &Ctx, unit: Unit, v: Option<f64>, signed: bool) -> String {
    let Some(v) = v else { return "—".into() };
    let sign = if signed && v > 0. { "+" } else { "" };
    let suffix = if unit == Unit::Deg { "°".to_string() } else { format!(" {}", ctx.units.suffix()) };
    format!("{sign}{}{suffix}", number(ctx, unit, v))
}

fn reading<'a>(record: Option<&'a Value>, id: &str) -> Option<&'a Value> {
    record?["readings"].as_array()?.iter().find(|r| r["id"] == id)
}

/// The current design values from the workshop report.
fn design_now(ctx: &Ctx) -> Value {
    cached(ctx, "inspection", "frame.workshop", json!({})).map(|r| r["inspection"]["design"].clone()).unwrap_or_default()
}

#[inline(never)]
pub fn build(ctx: &Ctx) -> Form {
    let mut form = Form { window: true, diagram: Some("check_inspection"), ..Form::default() };
    let document = &ctx.app.doc().document;
    let records = records(document);
    let fresh = next_id(&records);
    let latest = records.last().and_then(|r| r["id"].as_str()).unwrap_or(fresh.as_str()).to_string();
    let selected = ctx.sel("record", &latest);
    let record = records.iter().find(|r| r["id"] == selected.as_str());
    let current = design_revision(document);
    let earlier = record.is_some_and(|r| r["revision"] != current.as_str());
    let mut options = vec![(fresh.clone(), ctx.t("inspection.new"))];
    for r in &records {
        let revision = r["revision"].as_str().unwrap_or_default();
        let date = r["measured_on"].as_str().filter(|d| !d.is_empty()).unwrap_or("—");
        options.push((r["id"].as_str().unwrap_or_default().into(), format!("{date} · {}", &revision[..revision.len().min(12)])));
    }
    let chosen = if record.is_some() { selected.as_str() } else { fresh.as_str() };
    form.push(ctx.choice("record", "inspection.record", options, chosen).behaviour(Behaviour::Selector));
    let design = design_now(ctx);
    let mut rows = Vec::new();
    for (id, unit, _) in READINGS {
        let stored = reading(record, id);
        let design = match (record, stored) {
            (_, Some(r)) => r["design"].as_f64(),
            (Some(_), None) if earlier => None,
            _ => design.as_array().into_iter().flatten().find(|d| d["id"] == id).and_then(|d| d["value"].as_f64()),
        };
        let measured = stored.and_then(|r| r["measured"].as_f64());
        let tolerance = stored.and_then(|r| r["tolerance"].as_f64());
        let deviation = measured.zip(design).map(|(m, d)| m - d);
        let status = match deviation.zip(tolerance) {
            Some((d, t)) if d.abs() <= t + 1e-9 => ctx.t("p4.pass"),
            Some(_) => ctx.t("p4.fail"),
            None => "—".into(),
        };
        let tolerance_text = tolerance.map_or_else(|| "—".into(), |t| format!("±{}", shown(ctx, unit, Some(t), false)));
        rows.push(vec![
            ctx.t(&format!("inspection.reading.{id}")),
            shown(ctx, unit, design, false),
            shown(ctx, unit, measured, false),
            shown(ctx, unit, deviation, true),
            tolerance_text,
            status,
        ]);
    }
    form.push(table(
        ctx,
        "readings",
        &["p4.measure", "inspection.design", "inspection.measured", "inspection.deviation", "inspection.tolerance", "p4.status"],
        rows,
    ));
    let revision = record.and_then(|r| r["revision"].as_str()).unwrap_or(current.as_str());
    let key = if earlier { "inspection.earlier" } else { "inspection.bound" };
    form.notes.push(ctx.lang.f(key, &[("revision", &revision[..12])]));
    form.notes.push(ctx.t("inspection.datum"));
    form.heading(&ctx.t("inspection.enter"));
    let text = |key: &str| record.and_then(|r| r[key].as_str()).unwrap_or_default().to_string();
    form.push(Field::new("measured_on", ctx.t("inspection.date"), Kind::Text, text("measured_on")));
    form.push(Field::new("note", ctx.t("inspection.note"), Kind::Text, text("note")));
    for (letter, (id, unit, default)) in ('A'..='H').zip(READINGS) {
        let stored = reading(record, id);
        // An earlier revision's design value for a reading it lacks is unknown.
        let open = !earlier || stored.is_some();
        let value = |key: &str, fallback: Option<f64>| {
            stored.and_then(|r| r[key].as_f64()).or(fallback).map_or_else(String::new, |v| number(ctx, unit, v))
        };
        let num = |key: String, label: String, v: String| Field::new(key, label, Kind::Number { unit, min: None, max: None }, v);
        let label = ctx.t(&format!("inspection.reading.{id}"));
        form.push(num(format!("m:{id}"), label.clone(), value("measured", None)).letter(letter).enabled(open));
        let tolerance = ctx.lang.f("inspection.toleranceOf", &[("reading", &label)]);
        form.push(num(format!("t:{id}"), tolerance, value("tolerance", Some(default))).enabled(open));
    }
    if record.is_some() {
        form.push(button(ctx, "remove", "inspection.remove"));
    }
    form
}

fn with_records(app: &BikeCraftApp, records: Vec<Value>) -> Outcome {
    let mut document = app.doc().document.clone();
    let target = if is_assembly(&document) { &mut document["frame"] } else { &mut document };
    if records.is_empty() {
        if let Some(m) = target.as_object_mut() {
            m.remove("inspection");
        }
    } else {
        target["inspection"] = json!({ "records": records });
    }
    app.engine.normalize(&document).map(Some).map_err(|e| e.message)
}

/// Whether a measured value is possible for its datum. Frame angles sit inside
/// an open 0°–180°; unsigned lengths are positive; signed datums (bb_drop) accept
/// any finite value. Untouched legacy readings bypass this check.
fn plausible(id: &str, value: f64) -> bool {
    if !value.is_finite() {
        return false;
    }
    match id {
        "head_angle" | "seat_angle" => value > 0.0 && value < 180.0,
        "bb_drop" => true,
        _ => value > 0.0,
    }
}

fn impossible_message(lang: crate::i18n::Lang, id: &str, label: &str) -> String {
    let key = if matches!(id, "head_angle" | "seat_angle") { "inspection.impossibleAngle" } else { "inspection.impossibleLength" };
    lang.f(key, &[("field", label)])
}

#[inline(never)]
pub fn save(d: &Draft) -> Outcome {
    let document = d.doc();
    let mut records = records(document);
    let selected = d.sel("record", records.last().and_then(|r| r["id"].as_str()).unwrap_or(""));
    let existing = records.iter().position(|r| r["id"] == selected.as_str());
    let current = design_revision(document);
    let lang = d.app.lang();
    let design = design_now(&context(d.app));
    let mut readings = Vec::new();
    for (id, unit, default) in READINGS {
        let (m, t) = (format!("m:{id}"), format!("t:{id}"));
        // An untouched field keeps the stored value: its text is rounded for display.
        let old = existing.and_then(|i| reading(Some(&records[i]), id));
        let kept = |key: &str, field: &str| old.filter(|_| d.get(field).is_none()).and_then(|r| r[key].as_f64());
        let edited = d.get(&m).is_some();
        let Some(measured) = kept("measured", &m).or_else(|| d.num(&m, unit)) else {
            if d.text(&m).is_some_and(|t| !t.is_empty()) {
                return Err(d.field_error(&m, lang.t("inspection.invalid").into()));
            }
            continue;
        };
        if edited && !plausible(id, measured) {
            let label = d.form.field(&m).map_or_else(|| id.to_string(), |f| f.label.clone());
            return Err(d.field_error(&m, impossible_message(lang, id, &label)));
        }
        let tolerance = match (kept("tolerance", &t), d.text(&t).filter(|t| !t.is_empty())) {
            (Some(kept), _) => kept,
            (None, None) => default,
            (None, Some(_)) => d
                .num(&t, unit)
                .filter(|t| (0. ..=100.).contains(t))
                .ok_or_else(|| d.field_error(&t, lang.t("inspection.invalid").into()))?,
        };
        let stored = existing.and_then(|i| reading(Some(&records[i]), id)).and_then(|r| r["design"].as_f64());
        let now = design.as_array().into_iter().flatten().find(|r| r["id"] == id).and_then(|r| r["value"].as_f64());
        let value = stored.or(now).ok_or_else(|| lang.t("inspection.invalid"))?;
        let unit = if unit == Unit::Deg { "deg" } else { "mm" };
        readings.push(json!({"id":id,"unit":unit,"design":value,"measured":measured,"tolerance":tolerance}));
    }
    if readings.is_empty() {
        return Err(lang.t("inspection.empty").into());
    }
    let (id, revision) = match existing {
        Some(i) => (records[i]["id"].clone(), records[i]["revision"].clone()),
        None => (json!(next_id(&records)), json!(current)),
    };
    let mut record = json!({"id":id,"revision":revision,"readings":readings});
    for key in ["measured_on", "note"] {
        if let Some(text) = d.text(key).filter(|t| !t.is_empty()) {
            if text.chars().count() > 120 || text.chars().any(char::is_control) {
                return Err(d.field_error(key, lang.f("inspection.invalidText", &[("field", &d.form.field(key).unwrap().label)])));
            }
            record[key] = json!(text);
        }
    }
    match existing {
        Some(i) => records[i] = record,
        None => records.push(record),
    }
    with_records(d.app, records)
}

#[inline(never)]
pub fn action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key != "remove" {
        return Ok(None);
    }
    let mut records = records(&app.doc().document);
    let latest = records.last().and_then(|r| r["id"].as_str()).unwrap_or("").to_string();
    let selected = context(app).sel("record", &latest);
    records.retain(|r| r["id"] != selected.as_str());
    let result = with_records(app, records)?;
    app.panel_mut().expect("active form").sel.remove("record");
    Ok(result)
}
