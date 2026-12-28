//! Tubi › Officina › Giunzioni (#232): the frame's joining method, a frame
//! default plus one override per joint, read and written through the core's
//! `project.joining`, which resolves inheritance and rejects invalid edits.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Map, Value};

use super::{member_mass_door, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, Unit};
use crate::app::BikeCraftApp;
use bikecraft_core::joining::{Method, FILLERS, LUG_MATERIALS, METHODS, NUMBERS, SOCKET_CUTS};

pub const PANEL: Panel = Panel { cmd: "joints", frame_lock: false, build, apply, instant, action: reset };

/// Gaps are shown with hundredths; the other lengths as any millimetre field.
const FINE: [&str; 2] = ["gap_mm", "adhesive_gap_mm"];

/// The `project.joining` report (or the core's error), shared by the form's builds.
type Report = Rc<Result<Value, String>>;
/// A report beside its project's revision and the whole of its failure.
type Kept = ((u64, u64), Report, Option<crate::engine::Fail>);

thread_local! {
    static REPORT: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

/// Whose report is kept and what it says, for a test that proves a check leaves it alone.
#[cfg(test)]
pub(crate) fn kept() -> String {
    REPORT.with_borrow(|cache| cache.as_ref().map_or_else(String::new, |(rev, out, _)| format!("{rev:?} {out:?}")))
}

/// The `project.joining` report of the active document, once per revision.
fn report(app: &BikeCraftApp) -> Report {
    let revision = (app.doc().id, app.generation);
    REPORT.with_borrow_mut(|cache| {
        if let Some((_, out, fail)) = cache.as_ref().filter(|(rev, ..)| *rev == revision) {
            app.engine.put_back(fail);
            return out.clone();
        }
        let out = Rc::new(app.engine.query("project.joining", json!({"document": app.doc().document})).map(|r| r["joining"].clone()));
        if !super::ciclista::asking() {
            *cache = Some((revision, out.clone(), app.engine.taken(&out)));
        }
        out
    })
}

fn method_label(c: &Ctx, method: &Value) -> String {
    method.as_str().map_or_else(|| c.t("joints.unset"), |m| c.t(&format!("joints.method.{m}")))
}

fn reset(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == "parts.retry" {
        member_mass_door::retry();
    }
    if key == "reset_joint" {
        instant(app, "joint_method", "")
    } else {
        Ok(None)
    }
}

/// The parameter fields of one setting (`prefix` "d." or "j."), showing the
/// effective values and where each comes from. Limits come from the core's tables.
fn parameters(c: &Ctx, f: &mut Form, prefix: &str, method: &str, values: &Map<String, Value>) {
    let Some(m) = METHODS.into_iter().find(|m| m.id() == method) else { return };
    let units = c.units;
    let letters = if prefix == "d." { ['D', 'E'] } else { ['F', 'G'] };
    for (&(_, key, _, lo, hi), letter) in NUMBERS.iter().filter(|n| n.0 == m).zip(letters) {
        let v = values.get(key).and_then(|v| v["value"].as_f64());
        let label = if m == Method::Tig && key == "fillet_radius_mm" { "joints.weld".to_string() } else { format!("joints.{key}") };
        let mut field = c.num(&format!("{prefix}{key}"), &label, Unit::Mm, v).letter(letter);
        // Gaps are fractions of a millimetre: the field and its limits keep more decimals,
        // so a limit shown in inches is never one the core rejects.
        let fine = FINE.contains(&key).then_some(if units == crate::settings::Units::Millimetres { 2 } else { 4 });
        if let Some(decimals) = fine {
            field.value = v.map_or_else(String::new, |v| c.lang.number(units.show(v), decimals));
        }
        let from = values.get(key).and_then(|v| v["source"].as_str()).unwrap_or("method");
        let bound = |x: f64| match fine {
            Some(decimals) => c.lang.number(units.show(x), decimals),
            None => super::format(c.lang, units, Unit::Plain, units.show(x)),
        };
        field = field.hint(format!("{}–{} {} · {}", bound(lo), bound(hi), units.suffix(), c.t(&format!("joints.source.{from}"))));
        f.push(field);
    }
    let value = |key: &str| values.get(key).and_then(|v| v["value"].as_str()).unwrap_or_default().to_string();
    if FILLERS.iter().any(|a| a.2.contains(&m)) {
        let options = FILLERS.iter().filter(|a| a.2.contains(&m)).map(|a| (a.0.to_string(), a.1.to_string())).collect();
        f.push(c.choice(&format!("{prefix}filler_alloy"), "joints.filler_alloy", options, &value("filler_alloy")));
    }
    if m == Method::Bonded {
        let options = LUG_MATERIALS.iter().map(|m| (m.to_string(), c.t(&format!("tube.authored.material.{m}")))).collect();
        f.push(c.choice(&format!("{prefix}lug_material"), "joints.lug_material", options, &value("lug_material")));
    }
    // #233: how a lug or bonded socket end is cut.
    if matches!(m, Method::LuggedBrazed | Method::Bonded) {
        let options = SOCKET_CUTS.iter().map(|k| (k.to_string(), c.t(&format!("joints.socket_cut.{k}")))).collect();
        f.push(c.choice(&format!("{prefix}socket_cut"), "joints.socket_cut", options, &value("socket_cut")));
    }
}

/// The frame default's effective values: stored ones, else the method's defaults.
fn default_values(stored: &Value, method: &str) -> Map<String, Value> {
    let mut out = Map::new();
    for &(m, key, default, ..) in NUMBERS {
        if m.id() == method {
            let (value, from) = stored.get(key).map_or((json!(default), "method"), |v| (v.clone(), "frame"));
            out.insert(key.into(), json!({"value": value, "source": from}));
        }
    }
    for key in ["filler_alloy", "lug_material", "socket_cut"] {
        if let Some(v) = stored.get(key) {
            out.insert(key.into(), json!({"value": v, "source": "frame"}));
        }
    }
    out
}

fn build(c: &Ctx) -> Form {
    let mut f = Form { diagram: Some("frame_joints"), ..Form::default() };
    let report = report(c.app);
    let r = match report.as_ref() {
        Ok(r) => r,
        Err(e) => {
            f.notes.push(format!("{} · {e}", c.t("joints.missing")));
            return f;
        }
    };
    let methods = |unset: String| -> Vec<(String, String)> {
        std::iter::once((String::new(), unset))
            .chain(METHODS.iter().map(|m| (m.id().to_string(), c.t(&format!("joints.method.{}", m.id())))))
            .collect()
    };
    // Frame default.
    f.push(Field::new("frame_heading", c.t("joints.default"), Kind::Heading, "").icon("wrench"));
    let stored = &r["default"];
    let default_method = stored["method"].as_str().unwrap_or_default();
    f.push(
        c.choice("frame_method", "joints.method", methods(c.t("joints.unset")), default_method).behaviour(Behaviour::Instant).letter('A'),
    );
    if !default_method.is_empty() {
        let mut values = default_values(stored, default_method);
        if let Some(row) = r["joints"].as_array().and_then(|j| {
            j.iter().find(|j| j["source"] == "frame" && j["materials"].as_array().is_some_and(|materials| !materials.is_empty()))
        }) {
            // The resolved filler of an inheriting joint follows its tube material.
            for key in ["filler_alloy", "lug_material", "socket_cut"] {
                values.entry(key).or_insert_with(|| row["parameters"][key].clone());
            }
        }
        parameters(c, &mut f, "d.", default_method, &values);
    }
    // One joint.
    let rows: &[Value] = r["joints"].as_array().map_or(&[], Vec::as_slice);
    if let Some(first) = rows.first() {
        let chosen = c.sel("joint", "");
        let row = rows.iter().find(|j| j["id"] == chosen.as_str()).unwrap_or(first);
        let id = row["id"].as_str().unwrap_or_default();
        let overridden = r["overrides"][id].is_object();
        let title = if overridden { "joints.override" } else { "joints.joint" };
        f.dimension_view("frame_joint_override");
        f.push(Field::new("joint_heading", c.t(title), Kind::Heading, "").icon("wrench"));
        let options = rows
            .iter()
            .map(|j| {
                (
                    j["id"].as_str().unwrap_or_default().to_string(),
                    super::officina::joint_name(c.lang, &c.app.tubes(), j["id"].as_str().unwrap_or_default()),
                )
            })
            .collect();
        f.push(c.choice("joint", "joints.joint", options, id).behaviour(Behaviour::Selector).letter('B'));
        let own = r["overrides"][id]["method"].as_str().unwrap_or_default();
        let inherit = format!("{} ({})", c.t("joints.default"), method_label(c, &stored["method"]));
        f.push(c.choice("joint_method", "joints.method", methods(inherit), own).behaviour(Behaviour::Instant).letter('C'));
        if overridden {
            f.push(Field::new("reset_joint", c.t("joints.reset"), Kind::Button, ""));
        }
        {
            let (geometry, angle) = match super::officina::joint_angle(c.app, id) {
                Ok(Some(angle)) => {
                    (format!("{} · {}°", super::officina::joint_name(c.lang, &c.app.tubes(), id), c.lang.number(angle, 1)), angle.to_string())
                }
                other => (format!("{} · {}", c.t("joints.missing"), other.err().unwrap_or_else(|| c.t("joints.noCut"))), String::new()),
            };
            f.push(Field::new("j.angle", geometry, Kind::Info, "").letter('H'));
            f.push(Field::new("j.angle_raw", "", Kind::Hidden, angle));
        }
        if let (Some(method), Some(values)) = (row["method"].as_str(), row["parameters"].as_object()) {
            parameters(c, &mut f, "j.", method, values);
        }
    }
    if rows.is_empty() {
        f.heading(&format!("{} · {}", c.t("joints.missing"), c.t("joints.noCut")));
    }
    // Every joint.
    let summary = |row: &Value| -> String {
        row["parameters"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, v)| match v["value"].as_f64() {
                Some(n) => {
                    format!("{} {}", c.t(&format!("joints.short.{k}")), super::format(c.lang, c.units, Unit::Plain, c.units.show(n)))
                }
                None if k == "socket_cut" => c.t(&format!("joints.socket_cut.{}", v["value"].as_str().unwrap_or_default())),
                // A filler by its classification, as the picker lists it.
                None if k == "filler_alloy" => super::officina::filler_name(v["value"].as_str().unwrap_or_default()).to_owned(),
                None => v["value"].as_str().unwrap_or_default().replace('_', "-"),
            })
            .collect::<Vec<_>>()
            .join(" · ")
    };
    let table = rows
        .iter()
        .map(|row| {
            vec![
                super::officina::joint_name(c.lang, &c.app.tubes(), row["id"].as_str().unwrap_or_default()),
                // The method with where it comes from, so the table keeps three columns.
                match row["source"].as_str() {
                    Some(from @ ("frame" | "joint")) => {
                        format!("{} ({})", method_label(c, &row["method"]), c.t(&format!("joints.source.{from}")))
                    }
                    _ => method_label(c, &row["method"]),
                },
                summary(row),
            ]
        })
        .collect();
    let columns = ["joints.joint", "joints.method", "joints.parameters"].iter().map(|k| c.t(k)).collect();
    f.push(Field::new("table", c.t("joints.all"), Kind::Table { columns, rows: table }, ""));
    // The material warnings as the joint sheet words them; until those texts
    // are here, one general sentence.
    if r["diagnostics"].as_array().is_some_and(|d| !d.is_empty()) {
        match member_mass_door::joint_causes(c.app, &c.app.doc().document) {
            Some(causes) => {
                for joint in r["joints"].as_array().into_iter().flatten() {
                    let notes = member_mass_door::joint_warnings(c.lang, &c.app.tubes(), joint, Some(&causes), false);
                    f.notes.extend(notes.into_iter().map(|note| format!("⚠ {note}")));
                }
            }
            None => {
                f.notes.push(format!("⚠ {}", c.t("joints.materialWarnings")));
                if let Some(line) = member_mass_door::hold_part(c.lang, &mut f) {
                    f.notes.push(line);
                }
            }
        }
    }
    let inactive: Vec<&str> = r["inactive_overrides"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if !inactive.is_empty() {
        let names: Vec<String> = inactive.iter().map(|id| super::officina::joint_name(c.lang, &c.app.tubes(), id)).collect();
        f.notes.push(c.lang.f("joints.inactive", &[("ids", &names.join(", "))]));
    }
    f.notes.push(c.t("joints.help"));
    f.notes.push(c.t("joints.cutHelp"));
    f
}

/// Send `changes` to `project.joining`; the core validates them.
fn send(app: &BikeCraftApp, changes: Value) -> Outcome {
    app.engine.operation("project.joining", json!({"document": app.doc().document, "changes": changes})).map(Some)
}

fn selected(app: &BikeCraftApp, r: &Value) -> Option<String> {
    let chosen = app.panel().and_then(|p| p.sel.get("joint").cloned());
    let rows = r["joints"].as_array()?;
    chosen.filter(|id| rows.iter().any(|j| j["id"] == id.as_str())).or_else(|| rows.first()?["id"].as_str().map(str::to_string))
}

/// A method choice acts at once. A new frame method keeps no parameters of the
/// old one; "frame default" removes the joint's override.
fn instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    let method = if value.is_empty() { Value::Null } else { json!({"method": value}) };
    match key {
        "frame_method" => send(app, json!({"default": method})),
        "joint_method" => {
            let report = report(app);
            let Ok(r) = report.as_ref() else { return Ok(None) };
            let Some(id) = selected(app, r) else { return Ok(None) };
            send(app, json!({"joints": {id: method}}))
        }
        _ => Ok(None),
    }
}

/// Typed parameters: the frame default's go to the default, a joint's become
/// (or extend) its override.
fn apply(d: &Draft) -> Outcome {
    let report = report(d.app);
    let r = report.as_ref().as_ref().map_err(Clone::clone)?;
    let mut default = r["default"].clone();
    let id = selected(d.app, r);
    let mut own = id.as_ref().map(|id| r["overrides"][id].clone()).filter(Value::is_object).unwrap_or_else(|| json!({}));
    let (mut d_changed, mut j_changed) = (false, false);
    for (field, value) in &d.edits {
        if let Some(key) = field.key.strip_prefix("d.") {
            default[key] = value.clone();
            d_changed = true;
        } else if let Some(key) = field.key.strip_prefix("j.") {
            own[key] = value.clone();
            j_changed = true;
        }
    }
    let mut changes = json!({});
    if d_changed {
        changes["default"] = default;
    }
    if let (true, Some(id)) = (j_changed, id) {
        changes["joints"] = json!({ id: own });
    }
    send(d.app, changes)
}
