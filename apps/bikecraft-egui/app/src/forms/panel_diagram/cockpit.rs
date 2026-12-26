//! SC2-16 cockpit forms and edits. This module stays in the deferred WASM
//! chunk; `forms::diagram` is its only entry door.

use super::super::componenti::{
    catalog_rows, cockpit_panel, geometry, keep_cockpit_targets, selected_side, snapshot_name, string,
    WHEEL_SIZES,
};
use super::super::{parse, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Unit};
use crate::app::BikeCraftApp;
use crate::i18n::Lang;
use bikecraft_core::component_catalog::{manual_shis_fit, ShisDatum, ShisEndFit, ShisMateFit, SHIS_FIT_BAND_MM};
use bikecraft_core::documents::{HEADSET_LOWER_CODES, HEADSET_UPPER_CODES};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

#[inline(never)]
pub(crate) fn parse_etrto(text: &str) -> Option<(f64, f64)> {
    let (width, bsd) = text.trim().split_once('-')?;
    if bsd.contains('-') {
        return None;
    }
    let number = |text: &str| text.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0);
    Some((number(width)?, number(bsd)?))
}

#[inline(never)]
pub(crate) fn etrto_text(lang: Lang, width: f64, bsd: f64) -> String {
    format!("{}-{}", lang.number(width, 2), lang.number(bsd, 2))
}

#[inline(never)]
pub(crate) fn upsweep(front: &Value) -> f64 {
    let width = front["handlebar_width_mm"].as_f64().unwrap_or(720.0);
    let rise = front["handlebar_rise_mm"].as_f64().unwrap_or(20.0);
    (rise / (width / 2.0)).atan().to_degrees()
}

#[inline(never)]
pub(crate) fn rise_for_upsweep(width: f64, angle: f64) -> Option<f64> {
    // The angle itself must sit inside the width-dependent bound before the
    // tangent is applied: tan wraps every 180°, so 195° would otherwise read
    // as a valid 15° and commit a rise the range never allowed.
    let max = (150.0 / (width / 2.0)).atan().to_degrees();
    if !(angle >= 0.0 && angle < max) {
        return None;
    }
    let rise = width / 2.0 * angle.to_radians().tan();
    (rise.is_finite() && (0.0..150.0).contains(&rise)).then_some(rise)
}

fn draft_text(c: &Ctx, key: &str, fallback: &str) -> String {
    c.app
        .panel()
        .and_then(|p| p.draft_keys.iter().position(|k| k == key).and_then(|i| p.draft.get(i)))
        .filter(|text| !text.is_empty())
        .cloned()
        .unwrap_or_else(|| fallback.to_string())
}

/// Both SHIS interface codes of a catalogue headset. Rows that publish no
/// documented interface stay outside this standards picker: an option labelled
/// only "|" names nothing and cannot be announced or verified.
fn shis_codes(row: &Value) -> Option<(&str, &str)> {
    let upper = string(&row["interfaces"], "upper_shis");
    let lower = string(&row["interfaces"], "lower_shis");
    (!upper.is_empty() && !lower.is_empty()).then_some((upper, lower))
}

fn headset_row(app: &BikeCraftApp, value: &str) -> Option<&'static Value> {
    value.parse::<usize>().ok().and_then(|i| catalog_rows(app).get(i)).filter(|row| row["family"] == "headset" && shis_codes(row).is_some())
}

fn headset_current(c: &Ctx) -> String {
    let doc = &c.app.doc().document;
    let binding = &doc["component_presets"]["headset"];
    if binding["catalog_version"] != 1 {
        return "custom".into();
    }
    catalog_rows(c.app)
        .iter()
        .enumerate()
        .find(|(_, row)| {
            row["family"] == "headset"
                && shis_codes(row).is_some()
                && string(row, "id") == string(binding, "id")
                // The saved interface snapshot must agree with the catalogue
                // entry as well as the A/B stacks: equal heights alone never
                // identify an interface, and a conflicting saved SHIS code
                // means the binding no longer describes that catalogue row.
                && binding["interfaces"] == row["interfaces"]
                && ["lower_headset_stack", "upper_headset_stack_mm"].iter().all(|key| {
                    let actual = if *key == "lower_headset_stack" { c.geometry()[*key].as_f64() } else { doc["front_end"][*key].as_f64() };
                    actual.zip(row["parameters"][*key].as_f64()).is_some_and(|(a, b)| (a - b).abs() < 1e-6)
                })
        })
        .map(|(i, _)| i.to_string())
        .unwrap_or_else(|| "custom".into())
}

/// The declaration the draft pickers hold: a "none" end stays absent.
fn manual_declaration(d: &Draft<'_>) -> Value {
    let mut map = Map::new();
    for (end, key) in [("upper", "headset_upper"), ("lower", "headset_lower")] {
        if let Some(text) = d.text(key) {
            if text != "none" && !text.is_empty() {
                map.insert(end.into(), json!(text));
            }
        }
    }
    Value::Object(map)
}

/// The live line under a declaration picker: what the shared fit check found
/// for that end (D5 names only the dimension checked; D9 warnings never refuse).
fn shis_end_hint(c: &Ctx, end: Option<ShisEndFit>) -> Option<String> {
    let end = end?;
    let lang = c.lang;
    let mut lines = Vec::new();
    if end.bore_warning {
        lines.push(lang.t("diagram.cockpit.checkBores").to_string());
    }
    let number = |v: f64| lang.number(v, 2);
    match end.mate {
        ShisMateFit::Match { datum, .. } => {
            // D13 SHOULD 3: a match against a default or hand-typed steerer says
            // so, so it is not read as a published catalogue dimension.
            let model_only = matches!(datum, ShisDatum::Steerer) && !steerer_verified(c);
            lines.push(
                lang.t(match (datum, model_only) {
                    (ShisDatum::Steerer, false) => "diagram.cockpit.steererMatch",
                    (ShisDatum::Steerer, true) => "diagram.cockpit.steererMatchModel",
                    (ShisDatum::CrownRaceSeat, _) => "diagram.cockpit.crownRaceMatch",
                })
                .to_string(),
            );
        }
        ShisMateFit::Mismatch { datum, declared, actual } => lines.push(lang.f(
            match datum {
                ShisDatum::Steerer => "diagram.cockpit.steererMismatch",
                ShisDatum::CrownRaceSeat => "diagram.cockpit.crownRaceMismatch",
            },
            &[("declared", &number(declared)), ("actual", &number(actual))],
        )),
        ShisMateFit::Warning { datum, declared, actual } => lines.push(lang.f(
            match datum {
                ShisDatum::Steerer => "diagram.cockpit.steererUnverified",
                ShisDatum::CrownRaceSeat => "diagram.cockpit.crownRaceUnverified",
            },
            &[("declared", &number(declared)), ("actual", &number(actual))],
        )),
        ShisMateFit::Unknown { datum } => lines.push(
            lang.t(match datum {
                ShisDatum::Steerer => "diagram.cockpit.noSteererDatum",
                ShisDatum::CrownRaceSeat => "diagram.cockpit.noCrownRaceDatum",
            })
            .to_string(),
        ),
    }
    (!lines.is_empty()).then(|| lines.join(" "))
}

/// Whether the upper fit check compares against a published steerer of the
/// bound fork snapshot (D9); a default or hand-typed model value is not
/// published, so a match against it is named as the model's own (SHOULD 3).
fn steerer_verified(c: &Ctx) -> bool {
    let doc = &c.app.doc().document;
    let binding = &doc["component_presets"]["fork"];
    if binding["catalog_version"] != 1 {
        return false;
    }
    let published = binding["interfaces"]["upper_steerer"]
        .as_f64()
        .or_else(|| binding["parameters"]["steerer_diameter_mm"].as_f64());
    let model = doc["front_end"]["steerer_diameter_mm"].as_f64();
    match (published, model) {
        (Some(published), Some(model)) => (published - model).abs() <= SHIS_FIT_BAND_MM,
        (Some(_), None) => true,
        (None, _) => false,
    }
}

/// The selector a refused headset Apply belongs to: the mismatching manual
/// end, else the catalogue picker when its apply refused (MUST 7 focus).
pub(crate) fn headset_error_field(d: &Draft<'_>, _message: &str) -> Option<usize> {
    let fit = manual_shis_fit(d.doc(), &manual_declaration(d), None);
    let mismatched = |end: Option<ShisEndFit>| end.is_some_and(|end| matches!(end.mate, ShisMateFit::Mismatch { .. }));
    let key = if mismatched(fit.upper) {
        "headset_upper"
    } else if mismatched(fit.lower) {
        "headset_lower"
    } else if headset_mode(d.app, d.form, d.draft, d.sel) == crate::forms::HeadsetMode::Catalogue
        && d.text("headset_preset").is_some_and(|pick| pick != "custom")
    {
        "headset_preset"
    } else {
        return None;
    };
    d.form.fields.iter().position(|f| f.key == key)
}

/// Which declaration mode wins the headset panel's Apply (D6/D11): the last
/// control touched, else the dirty draft, else the saved state. A catalogue
/// binding saved in the document wins over a saved manual declaration (D3).
/// Startup callers reach this through `forms::diagram::cockpit_headset_mode`.
#[inline(never)]
pub(crate) fn headset_mode(app: &BikeCraftApp, form: &Form, draft: &[String], sel: &BTreeMap<String, String>) -> crate::forms::HeadsetMode {
    let text =
        |key: &str| -> &str { form.fields.iter().position(|f| f.key == key).and_then(|i| draft.get(i)).map(|t| t.trim()).unwrap_or("") };
    let value = |key: &str| -> &str { form.fields.iter().find(|f| f.key == key).map(|f| f.value.trim()).unwrap_or("") };
    let manual_dirty = ["headset_upper", "headset_lower"].iter().any(|key| !value(key).is_empty() && text(key) != value(key));
    let catalog_dirty = !value("headset_preset").is_empty() && text("headset_preset") != value("headset_preset");
    match sel.get("headset_mode").map(String::as_str) {
        Some("manual") => return crate::forms::HeadsetMode::Manual,
        Some("catalog") => return crate::forms::HeadsetMode::Catalogue,
        _ => {}
    }
    match (manual_dirty, catalog_dirty) {
        (true, false) => return crate::forms::HeadsetMode::Manual,
        (false, true) => return crate::forms::HeadsetMode::Catalogue,
        (true, true) => return crate::forms::HeadsetMode::Manual,
        (false, false) => {}
    }
    let document = &app.doc().document;
    let binding = &document["component_presets"]["headset"];
    if binding["catalog_version"] == 1 {
        return crate::forms::HeadsetMode::Catalogue;
    }
    let frame = document.get("frame").filter(|v| v.is_object()).unwrap_or(document);
    if frame["headset_standard"].as_object().is_some_and(|fields| !fields.is_empty()) {
        return crate::forms::HeadsetMode::Manual;
    }
    crate::forms::HeadsetMode::None
}

/// Record the headset pickers' draft texts as seen (D6 touch tracking).
/// Reached from startup through `forms::diagram::seen_headset_draft`.
#[inline(never)]
pub(crate) fn seen_headset_draft(app: &mut BikeCraftApp) {
    let Some(p) = app.panel() else { return };
    let rows: Vec<(String, String)> = ["headset_upper", "headset_lower", "headset_preset"]
        .iter()
        .map(|key| {
            let text = p.draft_keys.iter().position(|k| k == key).and_then(|i| p.draft.get(i)).cloned().unwrap_or_default();
            (format!("headset_seen.{key}"), text)
        })
        .collect();
    if let Some(p) = app.panel_mut() {
        for (key, text) in rows {
            p.sel.insert(key, text);
        }
    }
}

/// D6: the last headset control touched wins. A touch of one mode resets
/// the other mode's pending choice and shows a one-line note.
/// Reached from startup through `forms::diagram::watch_headset_mode`.
#[inline(never)]
pub(crate) fn watch_headset_mode(app: &mut BikeCraftApp) {
    if !app.panel().is_some_and(|p| p.cmd == "headset") {
        return;
    }
    const KEYS: [&str; 3] = ["headset_upper", "headset_lower", "headset_preset"];
    let mut touched = Vec::new();
    let mut initialize = Vec::new();
    {
        let p = app.panel().unwrap();
        for key in KEYS {
            let Some(i) = p.draft_keys.iter().position(|k| k == key) else { continue };
            let text = p.draft.get(i).cloned().unwrap_or_default();
            match p.sel.get(&format!("headset_seen.{key}")) {
                None => initialize.push((key, text)),
                Some(seen) if *seen != text => touched.push(key),
                _ => {}
            }
        }
    }
    let manual = touched.iter().any(|key| *key != "headset_preset");
    let p = app.panel_mut().unwrap();
    for (key, text) in initialize {
        p.sel.insert(format!("headset_seen.{key}"), text);
    }
    if touched.is_empty() {
        return;
    }
    p.sel.insert("headset_mode".into(), if manual { "manual" } else { "catalog" }.into());
    let mut reset = false;
    for key in KEYS {
        let other = if manual { key == "headset_preset" } else { key != "headset_preset" };
        if !other {
            continue;
        }
        if let Some(i) = p.draft_keys.iter().position(|k| k == key) {
            if p.draft.get(i) != p.draft_base.get(i) {
                if let Some(base) = p.draft_base.get(i).cloned() {
                    p.draft[i] = base;
                    reset = true;
                }
            }
        }
    }
    if reset {
        let note = if manual { "diagram.cockpit.modeSwitchManual" } else { "diagram.cockpit.modeSwitchCatalog" };
        p.sel.insert("headset_note".into(), note.into());
    }
    for key in KEYS {
        if let Some(i) = p.draft_keys.iter().position(|k| k == key) {
            let text = p.draft.get(i).cloned().unwrap_or_default();
            p.sel.insert(format!("headset_seen.{key}"), text);
        }
    }
}

#[inline(never)]
pub(crate) fn headset_form(c: &Ctx, form: &mut Form) {
    let doc = &c.app.doc().document;
    let frame = doc.get("frame").filter(|v| v.is_object()).unwrap_or(doc);
    let saved = &frame["headset_standard"];
    let saved_upper = saved["upper"].as_str().unwrap_or("none");
    let saved_lower = saved["lower"].as_str().unwrap_or("none");
    let mounted = !doc["front_end"].is_null();
    let upper = draft_text(c, "headset_upper", saved_upper);
    let lower = draft_text(c, "headset_lower", saved_lower);
    let options = |codes: &[&str]| {
        let mut options = vec![("none".into(), c.t("diagram.cockpit.undeclared"))];
        options.extend(codes.iter().map(|code| ((*code).into(), (*code).into())));
        options
    };
    // The live fit of the draft declaration against the document's fork data.
    let mut draft_declaration = Map::new();
    for (end, code) in [("upper", &upper), ("lower", &lower)] {
        if code != "none" {
            draft_declaration.insert(end.into(), json!(code));
        }
    }
    let fit = manual_shis_fit(doc, &Value::Object(draft_declaration), None);
    let hint = |end: Option<ShisEndFit>, code: &str| (code != "none").then(|| shis_end_hint(c, end)).flatten();

    let mut upper_picker = c.choice("headset_upper", "diagram.cockpit.shisUpper", options(HEADSET_UPPER_CODES), saved_upper).letter('D');
    if let Some(text) = hint(fit.upper, &upper) {
        upper_picker = upper_picker.hint(text);
    }
    let mut lower_picker = c.choice("headset_lower", "diagram.cockpit.shisLower", options(HEADSET_LOWER_CODES), saved_lower).letter('E');
    if let Some(text) = hint(fit.lower, &lower) {
        lower_picker = lower_picker.hint(text);
    }
    let mut fields = vec![upper_picker, lower_picker];
    // D13 MUST 1: the SHIS code is explained where the builder chooses it.
    fields.push(Field::new("headset_shis_legend", c.t("diagram.cockpit.shisLegend"), Kind::Info, ""));
    // The state line: what is declared and whose values A/B/C are (D3, D5).
    let binding = &doc["component_presets"]["headset"];
    // A bound catalogue headset drives A and B even while the manual pickers
    // are empty (D3 removed the manual declaration), so the binding wins the
    // provenance line before the empty-pickers branch (plan state 3).
    let status = if binding["catalog_version"] == 1 && upper == "none" && lower == "none" {
        c.t("diagram.cockpit.fromCatalog").to_string()
    } else if upper == "none" && lower == "none" {
        if mounted {
            c.t("diagram.cockpit.notDeclared").to_string()
        } else {
            c.t("diagram.cockpit.measureOnFork").to_string()
        }
    } else if binding["catalog_version"] == 1 {
        c.t("diagram.cockpit.fromCatalog").to_string()
    } else {
        c.t("diagram.cockpit.ownValues").to_string()
    };
    fields.push(Field::new("headset_status", status, Kind::Info, ""));
    if let Some(note) = c.sel.get("headset_note") {
        fields.push(Field::new("headset_mode_note", c.t(note.as_str()), Kind::Info, ""));
    }
    if mounted {
        let current = headset_current(c);
        let mut catalogue = vec![("custom".into(), c.t("diagram.cockpit.custom"))];
        catalogue.extend(
            catalog_rows(c.app).iter().enumerate().filter(|(_, row)| row["family"] == "headset" && shis_codes(row).is_some()).map(
                |(i, row)| {
                    let (upper, lower) = shis_codes(row).unwrap();
                    (i.to_string(), format!("{upper} | {lower}"))
                },
            ),
        );
        let selected = draft_text(c, "headset_preset", &current);
        let summary = headset_row(c.app, &selected).map_or_else(String::new, |row| {
            format!(
                "{} · A {} mm · B {} mm",
                snapshot_name(row),
                c.lang.number(row["parameters"]["lower_headset_stack"].as_f64().unwrap_or(0.0), 2),
                c.lang.number(row["parameters"]["upper_headset_stack_mm"].as_f64().unwrap_or(0.0), 2)
            )
        });
        fields.push(c.choice("headset_preset", "diagram.cockpit.shis", catalogue, &current).hint(c.t("diagram.cockpit.shisHint")));
        fields.push(Field::new("headset_preset_values", c.t("diagram.cockpit.shisValues"), Kind::Info, summary));
        fields.push(Field::new("open_fork", c.t("diagram.cockpit.openFork"), Kind::Button, ""));
    }
    fields.append(&mut form.fields);
    form.fields = fields;
}

#[inline(never)]
pub(crate) fn handlebar_form(c: &Ctx, form: &mut Form) {
    let front = &c.app.doc().document["front_end"];
    form.diagram = Some("handlebar-flat-upsweep");
    let upsweep = c.num("handlebar_upsweep_deg", "diagram.cockpit.upsweep", Unit::Deg, Some(upsweep(front))).letter('D');
    form.fields.insert(4, upsweep);
    for (index, letter) in [(5, 'E'), (6, 'F'), (7, 'G')] {
        form.fields[index].letter = Some(letter);
    }
}

#[inline(never)]
pub(crate) fn wheels_form(c: &Ctx, form: &mut Form, side: &'static str) {
    let wheel = &c.app.doc().document["wheels"][side];
    let mounted = wheel.is_object();
    let bsd = if mounted { wheel["rim_bsd_mm"].as_f64() } else { c.geometry()[format!("{side}_bsd")].as_f64() };
    let width = if mounted {
        wheel["tire_width_mm"].as_f64()
    } else if side == "rear" {
        c.geometry()["rear_tire_width"].as_f64().or_else(|| c.geometry()["rear_tire_height"].as_f64())
    } else {
        c.geometry()["front_tire_height"].as_f64()
    };
    let etrto = width.zip(bsd).map(|(width, bsd)| etrto_text(c.lang, width, bsd)).unwrap_or_default();
    // The raw draft text, an explicit blank included: a cleared field is a real
    // edit, so the preview judges it with the same changed-text semantics Apply
    // uses instead of silently falling back to the saved value.
    let typed = c
        .app
        .panel()
        .and_then(|p| p.draft_keys.iter().position(|k| k == "etrto").and_then(|i| p.draft.get(i)))
        .cloned()
        .unwrap_or_else(|| etrto.clone());
    // Only a changed, enabled field reaches Apply, so the preview applies the
    // same changed-text rule as the commit before any precedence.
    let editable = mounted || !c.locked();
    let etrto_changed = editable && typed.trim() != etrto.trim();
    let etrto_edit = if etrto_changed { parse_etrto(&typed) } else { None };
    let size_base =
        WHEEL_SIZES.iter().find(|(mm, _)| bsd == Some(f64::from(*mm))).map(|(mm, _)| mm.to_string()).unwrap_or_else(|| "custom".into());
    let size_typed = draft_text(c, "wheel_size", &size_base);
    let preset = if editable && size_typed.trim() != size_base.trim() {
        size_typed.trim().parse::<i32>().ok().filter(|mm| WHEEL_SIZES.iter().any(|(size, _)| mm == size)).map(f64::from)
    } else {
        None
    };
    // Manual number edits, changed against the same base the commit compares.
    let mut manual: Vec<(String, Value)> = Vec::new();
    for field in form.fields.iter() {
        if matches!(field.key.as_str(), "wheel_size" | "etrto" | "etrto_preview") || !field.enabled || field.behaviour != Behaviour::Draft {
            continue;
        }
        let Kind::Number { unit, .. } = &field.kind else { continue };
        let text = draft_text(c, &field.key, &field.value);
        if text.trim() == field.value.trim() {
            continue;
        }
        if let Some(value) = parse(c.units, *unit, &text) {
            manual.push((field.key.clone(), json!(value)));
        }
    }
    let changes = wheel_changes(mounted, side, etrto_edit, preset, &manual);
    let effective = |key: &str, saved: Option<f64>| -> Option<f64> {
        changes.iter().find(|(candidate, _)| *candidate == key).and_then(|(_, value)| value.as_f64()).or(saved)
    };
    let number = |value: Option<f64>| value.map_or_else(|| "—".into(), |v| c.lang.number(v, 2));
    let preview = if etrto_changed && etrto_edit.is_none() {
        c.t("diagram.cockpit.etrtoInvalid")
    } else if mounted {
        c.lang.f(
            "diagram.cockpit.etrtoPreviewMounted",
            &[
                ("w", &number(effective("tire_width_mm", wheel["tire_width_mm"].as_f64()))),
                ("a", &number(effective("tire_bsd_mm", wheel["tire_bsd_mm"].as_f64()))),
                ("b", &number(effective("rim_bsd_mm", wheel["rim_bsd_mm"].as_f64()))),
                ("h", &number(effective("tire_height_mm", wheel["tire_height_mm"].as_f64()))),
            ],
        )
    } else if side == "front" {
        let height = effective("front_tire_height", c.geometry()["front_tire_height"].as_f64());
        // While typing, C shows the ETRTO draft width; otherwise the nominal
        // estimate derived from the effective height B, manual override included.
        let nominal = etrto_edit.map(|(width, _)| width).or(height);
        c.lang.f(
            "diagram.cockpit.etrtoPreviewFront",
            &[("w", &number(nominal)), ("b", &number(effective("front_bsd", c.geometry()["front_bsd"].as_f64()))), ("h", &number(height))],
        )
    } else {
        c.lang.f(
            "diagram.cockpit.etrtoPreviewRear",
            &[
                ("w", &number(effective("rear_tire_width", c.geometry()["rear_tire_width"].as_f64()))),
                ("b", &number(effective("rear_bsd", c.geometry()["rear_bsd"].as_f64()))),
                ("h", &number(effective("rear_tire_height", c.geometry()["rear_tire_height"].as_f64()))),
            ],
        )
    };
    form.fields.insert(2, Field::new("etrto_preview", c.t("diagram.cockpit.preview"), Kind::Info, preview));
    form.fields.insert(
        2,
        Field::new("etrto", c.t("diagram.cockpit.etrto"), Kind::Text, &etrto)
            .enabled(mounted || !c.locked())
            .hint(c.t("diagram.cockpit.etrtoHint")),
    );
    if !mounted {
        let height = if side == "front" { "front_tire_height" } else { "rear_tire_height" };
        if let Some(field) = form.fields.iter_mut().find(|field| field.key == height) {
            field.letter = Some('B');
        }
        if side == "rear" {
            if let Some(field) = form.fields.iter_mut().find(|field| field.key == "rear_tire_width") {
                field.letter = Some('C');
            }
        } else {
            let saved = c.geometry()["front_tire_height"].as_f64();
            let height = effective("front_tire_height", saved);
            let nominal = etrto_edit.map(|(width, _)| width).or(height);
            form.push(
                Field::new("tire_width_mm", c.t("diagram.cockpit.nominalWidth"), Kind::Info, c.mm(nominal))
                    .letter('C')
                    .hint(c.t("diagram.cockpit.nominalWidthHint")),
            );
        }
    }
}

fn pending_key(cmd: &str, side: &str, key: &str) -> String {
    if cmd == "wheels" {
        format!("{side}/{key}")
    } else {
        key.to_string()
    }
}

#[inline(never)]
pub(crate) fn remember_cockpit_draft(app: &mut BikeCraftApp) {
    let Some(p) = app.panel() else { return };
    if !cockpit_panel(p.cmd) {
        return;
    }
    let (cmd, side, rows) = (
        p.cmd,
        selected_side(&p.sel),
        p.draft_keys
            .iter()
            .zip(&p.draft_base)
            .zip(&p.draft)
            .map(|((key, base), text)| (key.clone(), base.trim() != text.trim(), text.clone()))
            .collect::<Vec<_>>(),
    );
    let p = app.panel_mut().unwrap();
    for (key, dirty, text) in rows {
        let key = pending_key(cmd, side, &key);
        if dirty {
            p.pending_drafts.insert(key, text);
        } else {
            p.pending_drafts.remove(&key);
        }
    }
}

#[inline(never)]
pub(crate) fn restore_cockpit_draft(app: &mut BikeCraftApp) {
    let Some(p) = app.panel() else { return };
    if !cockpit_panel(p.cmd) {
        return;
    }
    let (cmd, side) = (p.cmd, selected_side(&p.sel));
    let restored: Vec<_> = p
        .draft_keys
        .iter()
        .enumerate()
        .filter_map(|(i, key)| p.pending_drafts.get(&pending_key(cmd, side, key)).map(|text| (i, text.clone())))
        .collect();
    let p = app.panel_mut().unwrap();
    for (i, text) in restored {
        if let Some(draft) = p.draft.get_mut(i) {
            *draft = text;
        }
    }
}

#[inline(never)]
pub(crate) fn clear_cockpit_draft(app: &mut BikeCraftApp) {
    let Some(p) = app.panel() else { return };
    if !cockpit_panel(p.cmd) {
        return;
    }
    let (cmd, side) = (p.cmd, selected_side(&p.sel));
    let p = app.panel_mut().unwrap();
    if cmd == "wheels" {
        let prefix = format!("{side}/");
        p.pending_drafts.retain(|key, _| !key.starts_with(&prefix));
    } else {
        p.pending_drafts.clear();
    }
}

#[inline(never)]
pub(crate) fn clear_all_cockpit_drafts(app: &mut BikeCraftApp) {
    if app.panel().is_some_and(|p| cockpit_panel(p.cmd)) {
        app.panel_mut().unwrap().pending_drafts.clear();
    }
}

#[inline(never)]
pub(crate) fn return_to_pending_wheel_side(app: &mut BikeCraftApp) -> bool {
    if app.panel().is_none_or(|p| p.cmd != "wheels") {
        return false;
    }
    remember_cockpit_draft(app);
    let p = app.panel().unwrap();
    let current = selected_side(&p.sel);
    let other = if current == "front" { "rear" } else { "front" };
    let prefix = format!("{other}/");
    if !p.pending_drafts.keys().any(|key| key.starts_with(&prefix)) {
        return false;
    }
    app.form_select("side", other.into());
    let lang = app.lang();
    let message = if lang.has("diagram.cockpit.pendingSide") {
        lang.f("diagram.cockpit.pendingSide", &[("side", lang.t(if other == "front" { "componenti.front" } else { "componenti.rear" }))])
    } else {
        lang.t("pending_body").to_string()
    };
    if let Some(p) = app.panel_mut() {
        p.error = Some(message);
        p.focus = p.draft_keys.iter().position(|key| key == "etrto");
    }
    true
}

#[inline(never)]
pub(crate) fn apply_mounted(d: &Draft<'_>) -> Outcome {
    let headset = d.cmd == "headset";
    let shis = headset.then(|| d.text("headset_preset")).flatten();
    // D6/D11: the winning draft mode decides which declaration path applies.
    let mode = headset.then(|| headset_mode(d.app, d.form, d.draft, d.sel));
    let rise_edit = d.get("handlebar_rise_mm").cloned();
    let upsweep_edit = d.get("handlebar_upsweep_deg").cloned();
    let mut frame = Vec::new();
    let mut changes = Map::new();
    let mut ordinary = false;
    let saved = &d.doc()["front_end"]["suspension"];
    let mut suspension = saved.as_object().cloned().unwrap_or_default();
    for (key, value) in d.pairs() {
        if matches!(key, "headset_preset" | "headset_upper" | "headset_lower") {
            continue;
        }
        ordinary = true;
        match key {
            "handlebar_upsweep_deg" => {}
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
    if let Some(angle) = upsweep_edit.as_ref().and_then(Value::as_f64).filter(|_| rise_edit.is_none()) {
        let width = d
            .get("handlebar_width_mm")
            .and_then(Value::as_f64)
            .or_else(|| d.doc()["front_end"]["handlebar_width_mm"].as_f64())
            .unwrap_or(720.0);
        let Some(rise) = rise_for_upsweep(width, angle) else {
            let max = (150.0 / (width / 2.0)).atan().to_degrees();
            return Err(d.app.lang().f("diagram.cockpit.upsweepRange", &[("max", &d.app.lang().number(max, 2))]));
        };
        changes.insert("handlebar_rise_mm".into(), json!(rise));
    }
    if d.get("fork_type") == Some(&json!("rigid")) {
        changes.insert("suspension".into(), Value::Null);
    } else if d.get("fork_type") == Some(&json!("suspension")) || d.touched("travel_mm") || d.touched("compression_mm") {
        suspension.entry("travel_mm").or_insert(json!(40));
        suspension.entry("compression_mm").or_insert(json!(0));
        changes.insert("suspension".into(), json!(suspension));
    }

    let apply_shis = mode == Some(crate::forms::HeadsetMode::Catalogue) && shis.as_deref().is_some_and(|value| value != "custom");
    // A manual declaration applies only when a picker actually changed (D6).
    let apply_manual = mode == Some(crate::forms::HeadsetMode::Manual)
        && (d.touched("headset_upper") || d.touched("headset_lower"))
        && d.form.field("headset_upper").is_some();
    if !ordinary && !apply_shis && !apply_manual {
        return Ok(None);
    }
    if apply_manual {
        // The shared fit check is authoritative here (D9/D11): a published
        // mismatch refuses; warnings and missing data never do.
        let declaration = manual_declaration(d);
        let fit = manual_shis_fit(d.doc(), &declaration, None);
        for end in [fit.upper, fit.lower].into_iter().flatten() {
            if let ShisMateFit::Mismatch { datum, declared, actual } = end.mate {
                let lang = d.app.lang();
                let key = match datum {
                    ShisDatum::Steerer => "diagram.cockpit.steererMismatch",
                    ShisDatum::CrownRaceSeat => "diagram.cockpit.crownRaceMismatch",
                };
                return Err(lang.f(key, &[("declared", &lang.number(declared, 2)), ("actual", &lang.number(actual, 2))]));
            }
        }
    }
    let mut extra = Map::new();
    if !changes.is_empty() {
        extra.insert("front_end_changes".into(), json!(changes));
        keep_cockpit_targets(d.scene(), &mut extra);
    }
    let next = match geometry(d.app, &frame, extra) {
        Ok(Some(next)) => next,
        Ok(None) => d.doc().clone(),
        Err(error) => return Err(error),
    };
    if apply_manual {
        // D3: declaring manually removes the catalogue binding; A/B values stay.
        let mut next = next;
        let declaration = manual_declaration(d);
        let frame = if next.get("frame").is_some() { &mut next["frame"] } else { &mut next };
        if let Some(fields) = frame.as_object_mut() {
            if declaration.as_object().is_some_and(|ends| !ends.is_empty()) {
                fields.insert("headset_standard".into(), declaration);
            } else {
                fields.remove("headset_standard");
            }
        }
        if let Some(presets) = next.get_mut("component_presets").and_then(Value::as_object_mut) {
            presets.remove("headset");
        }
        return Ok(Some(next));
    }
    if apply_shis {
        let Some(snapshot) = headset_row(d.app, shis.as_deref().unwrap_or("custom")).cloned() else { return Ok(None) };
        return d
            .app
            .engine
            .operation("component.catalog_apply", json!({"document":next,"slot":"headset","snapshot":snapshot}))
            .map(Some)
            .map_err(|error| {
                if error.contains("Catalog headset SHIS does not match the fork") && d.app.lang().has("catalogPreset.shisFit") {
                    d.app.lang().t("catalogPreset.shisFit").to_string()
                } else {
                    error
                }
            });
    }
    Ok(Some(next))
}

fn put_change<'a>(changes: &mut Vec<(&'a str, Value)>, key: &'a str, value: Value) {
    if let Some((_, current)) = changes.iter_mut().find(|(candidate, _)| *candidate == key) {
        *current = value;
    } else {
        changes.push((key, value));
    }
}

/// The wheel changes an Apply commits: the ETRTO quick-fill first, the size
/// preset second (BSD only), explicit manual edits last. The commit and the
/// live preview share this one precedence so the two cannot drift apart.
fn wheel_changes<'a>(
    mounted: bool,
    side: &str,
    etrto: Option<(f64, f64)>,
    preset: Option<f64>,
    manual: &'a [(String, Value)],
) -> Vec<(&'a str, Value)> {
    let mut changes: Vec<(&str, Value)> = Vec::new();
    if let Some((width, bsd)) = etrto {
        if mounted {
            for key in ["tire_bsd_mm", "rim_bsd_mm"] {
                put_change(&mut changes, key, json!(bsd));
            }
            put_change(&mut changes, "tire_width_mm", json!(width));
        } else {
            put_change(&mut changes, if side == "front" { "front_bsd" } else { "rear_bsd" }, json!(bsd));
            put_change(&mut changes, if side == "front" { "front_tire_height" } else { "rear_tire_height" }, json!(width));
            if side == "rear" {
                put_change(&mut changes, "rear_tire_width", json!(width));
            }
        }
    }
    if let Some(bsd) = preset {
        let keys: &[_] = if mounted {
            &["rim_bsd_mm", "tire_bsd_mm"]
        } else if side == "front" {
            &["front_bsd"]
        } else {
            &["rear_bsd"]
        };
        for &key in keys {
            put_change(&mut changes, key, json!(bsd));
        }
    }
    for (key, value) in manual {
        put_change(&mut changes, key, value.clone());
    }
    changes
}

#[inline(never)]
pub(crate) fn apply_wheels(d: &Draft<'_>) -> Outcome {
    let side = selected_side(d.sel);
    let mounted = d.doc()["wheels"][side].is_object();
    let etrto = match d.get("etrto").and_then(Value::as_str) {
        Some(text) => Some(parse_etrto(text).ok_or_else(|| d.field_error("etrto", d.app.lang().t("diagram.cockpit.etrtoInvalid").into()))?),
        None => None,
    };
    let preset = d
        .get("wheel_size")
        .and_then(Value::as_str)
        .and_then(|value| value.parse::<i32>().ok())
        .filter(|mm| WHEEL_SIZES.iter().any(|(size, _)| mm == size))
        .map(f64::from);
    let manual: Vec<(String, Value)> = d
        .pairs()
        .into_iter()
        .filter(|(key, _)| !matches!(*key, "wheel_size" | "etrto"))
        .map(|(key, value)| (key.to_string(), value))
        .collect();
    let changes = wheel_changes(mounted, side, etrto, preset, &manual);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etrto_and_upsweep_edges() {
        assert_eq!(parse_etrto(" 42-622 "), Some((42.0, 622.0)));
        assert_eq!(parse_etrto("42,5-622"), Some((42.5, 622.0)));
        for invalid in ["", "42", "42-622-x", "-622", "42-", "0-622", "42-0", "x-622"] {
            assert_eq!(parse_etrto(invalid), None, "{invalid}");
        }
        assert!((rise_for_upsweep(720.0, 10.0).unwrap() - 360.0 * 10_f64.to_radians().tan()).abs() < 1e-9);
        assert_eq!(rise_for_upsweep(720.0, -1.0), None);
        assert_eq!(rise_for_upsweep(200.0, 89.0), None);
        // The angle bound is checked before the tangent: 195° used to wrap
        // through tan(195°) = tan(15°) and commit a 96.5 mm rise at 720 mm.
        assert_eq!(rise_for_upsweep(720.0, 195.0), None);
        assert_eq!(rise_for_upsweep(720.0, 370.0), None);
        assert_eq!(rise_for_upsweep(720.0, 180.0), None);
        let max = (150.0f64 / 360.0).atan().to_degrees();
        assert!(rise_for_upsweep(720.0, max - 0.01).is_some(), "just under the bound commits");
        assert_eq!(rise_for_upsweep(720.0, max), None, "at the bound the rise would reach 150 mm");
        assert_eq!(rise_for_upsweep(720.0, max + 0.01), None);
    }

    #[test]
    fn wheel_changes_keep_etrto_then_size_then_manual_precedence() {
        let value =
            |changes: &Vec<(&str, Value)>, key: &str| changes.iter().find(|(candidate, _)| *candidate == key).and_then(|(_, v)| v.as_f64());
        let manual = vec![("tire_bsd_mm".to_string(), json!(507.0))];
        let changes = wheel_changes(true, "front", Some((50.0, 622.0)), Some(559.0), &manual);
        assert_eq!(value(&changes, "tire_width_mm"), Some(50.0));
        assert_eq!(value(&changes, "rim_bsd_mm"), Some(559.0), "size beats ETRTO for BSD");
        assert_eq!(value(&changes, "tire_bsd_mm"), Some(507.0), "manual beats both");
        let changes = wheel_changes(false, "front", Some((42.0, 622.0)), Some(584.0), &[]);
        assert_eq!(value(&changes, "front_bsd"), Some(584.0));
        assert_eq!(value(&changes, "front_tire_height"), Some(42.0), "ETRTO width is the height estimate");
        let changes = wheel_changes(false, "rear", Some((42.0, 622.0)), None, &[]);
        assert_eq!(value(&changes, "rear_tire_width"), Some(42.0));
        assert!(wheel_changes(true, "front", None, None, &[]).is_empty());
    }
}
