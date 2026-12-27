//! Disegno › Officina (U4 P3), plus Progetto's Tubi › Officina › Miters: the
//! workshop dimensions and cut list (`frame.workshop`, Studio's `workshop.js`), the
//! miter templates (`frame.miter`, the miter dialog in `studio.js`), the CNC
//! simulation (`frame.miter_cnc`, `miter-cnc.js`) and the frame-bag template
//! (`project.frame_bag_template` and `studio.frame_bag_pdf`, `bindCargo.exportBag`).
//!
//! None of these panels edits the project: results are read-only reports and files.
//! Core reports are cached per document revision and request, so a form rebuilt on
//! every frame never reruns the core. Every file goes through [`export_bytes`]
//! (what the tests compare with Studio's bytes) and then `io::export_file`.
//!
//! The panels themselves and their file chain live in [`lazy_officina`] and load
//! on first open through [`officina_door`] (dt3 headroom); this module keeps what
//! the startup download needs: the Disegno tree group, the all-templates pack run
//! driven from `app.rs` every frame, the shared helpers and the joint sheet.

use bikecraft_core::FamilyTubes;
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use serde_json::{json, Value};

use super::{parse, Behaviour, Field, Kind, TreeGroup, TreeRow, Unit};
use crate::app::BikeCraftApp;
use crate::export_job::Export;
use crate::i18n::Lang;
use crate::sheet_pdf::{job::Job, table::Table};

// The panel code moved to [`lazy_officina`]; these re-exports keep the paths the
// native tests and the export smoke reference (dt3 headroom).
pub use super::lazy_officina::{bag_tiles, export, export_bytes, frame_bag_preview_svg, CNC_PROFILE};

/// Workshop group in the Disegno tree: the frame's tubes with their developed
/// lengths (the cut list at the default fixture setup); a row opens the cut list
/// on that tube.
pub fn tree(app: &BikeCraftApp) -> Vec<TreeGroup> {
    if !app.has_doc() {
        return Vec::new();
    }
    let lang = app.lang();
    let Ok(report) = cached(app, "tree", "frame.workshop", &json!({"setup": default_setup()})) else { return Vec::new() };
    let rows: Vec<TreeRow> = array(&report["cutlist"]["members"])
        .iter()
        .map(|m| {
            let id = m["id"].as_str().unwrap_or_default();
            TreeRow {
                label: member_label(lang, &app.tubes(), id),
                value: length(lang, &m["developed_length_mm"]),
                cmd: "cut_list",
                sel: vec![("view".into(), "cutlist".into()), ("member".into(), id.into())],
                eye: None,
            }
        })
        .collect();
    if rows.is_empty() {
        return Vec::new();
    }
    vec![TreeGroup { icon: "scissors", label: lang.t("shop.entry").into(), rows }]
}

// ----- shared helpers -------------------------------------------------------------------------

type Report = Result<Rc<Value>, String>;
/// A result beside its revision, its request and the whole of its failure.
type Kept = (String, Value, Report, Option<crate::engine::Fail>);

thread_local! {
    // Forms rebuild during layout and for dirty checks; one result per slot, keyed by
    // the document revision and the request, keeps them from rerunning the core.
    static REPORTS: RefCell<BTreeMap<&'static str, Kept>> = const { RefCell::new(BTreeMap::new()) };
}

/// `op` on the active document with `params` (every payload key but `document`).
pub(crate) fn cached(app: &BikeCraftApp, slot: &'static str, op: &str, params: &Value) -> Report {
    let revision = app.doc().history.revision();
    REPORTS.with_borrow_mut(|reports| {
        if let Some((rev, p, out, fail)) = reports.get(slot) {
            if rev == revision && p == params {
                app.engine.put_back(fail);
                return out.clone();
            }
        }
        let mut payload = params.clone();
        payload["document"] = app.doc().document.clone();
        let out = app.engine.query(op, payload).map(Rc::new);
        reports.insert(slot, (revision.to_owned(), params.clone(), out.clone(), app.engine.taken(&out)));
        out
    })
}

pub(crate) fn array(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// JavaScript truthiness of a report value (`Boolean(x)`).
pub(crate) fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// Studio's `number(x, 2)` (`i18n.js`): at most two decimals, no grouping, the
/// language's decimal mark; "—" when not a number.
pub fn number(lang: Lang, v: &Value) -> String {
    match v.as_f64().filter(|n| n.is_finite()) {
        Some(n) => decimal(lang, n),
        None => "—".into(),
    }
}

pub(crate) fn decimal(lang: Lang, n: f64) -> String {
    bikecraft_presentation::standard_dimensions::number(n, 2, lang.code())
}

/// `workshop.js: length`.
pub(crate) fn length(lang: Lang, v: &Value) -> String {
    if v.is_null() {
        "—".into()
    } else {
        format!("{} mm", number(lang, v))
    }
}

/// `workshop.js: range`.
pub(crate) fn range(lang: Lang, v: &Value) -> String {
    match v.as_array() {
        Some(values) => format!("{} mm", values.iter().map(|x| number(lang, x)).collect::<Vec<_>>().join("–")),
        None => "—".into(),
    }
}

/// A Studio message when the key exists, the fallback otherwise (`pointLabels[id] ? text(…) : id`).
pub(crate) fn label_or(lang: Lang, key: &str, fallback: &str) -> String {
    lang.find(key).filter(|text| !text.is_empty()).unwrap_or(fallback).to_string()
}

pub(crate) fn member_label(lang: Lang, tubes: &FamilyTubes, id: &str) -> String {
    let slug = id.strip_prefix("extra_tube_").unwrap_or(id);
    if slug == id && !tubes.added(id) {
        let full = label_or(lang, &format!("shop.memberLabels.{id}"), "");
        return if full.is_empty() { id.to_string() } else { full };
    }
    super::telaio::extra_tube_label(lang, tubes, slug)
}

/// Studio's `fileWord` (`i18n.js`): ASCII words joined by hyphens.
pub fn file_word(s: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    // Plain letters by the drawings' own table, so no letter is left out.
    for c in bikecraft_core::plain(s).chars().map(|c| c.to_ascii_lowercase()) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap && !out.is_empty() {
                out.push('-');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out
}

/// Studio's `fileName(id, values, extension)`.
pub fn file_name(lang: Lang, id: &str, values: &[(&str, &str)], extension: &str) -> String {
    let words: Vec<(&str, String)> = values.iter().map(|(k, v)| (*k, file_word(v))).collect();
    let pairs: Vec<(&str, &str)> = words.iter().map(|(k, v)| (*k, v.as_str())).collect();
    format!("{}.{extension}", file_word(&lang.f(id, &pairs)))
}

/// The typed text of a field of the open panel.
pub(crate) fn typed(app: &BikeCraftApp, key: &str) -> Option<String> {
    let form = app.form()?;
    let i = form.fields.iter().position(|f| f.key == key)?;
    app.panel()?.draft.get(i).map(|s| s.trim().to_string())
}

pub(crate) fn sel_of(app: &BikeCraftApp, key: &str) -> Option<String> {
    app.panel().and_then(|p| p.sel.get(key).cloned())
}

pub(crate) fn store(app: &mut BikeCraftApp, key: &str, value: impl Into<String>) {
    if let Some(p) = app.panel_mut() {
        p.sel.insert(key.into(), value.into());
    }
}

/// A new action replaces the message of the last one (Studio's status line).
pub(crate) fn clear_error(app: &mut BikeCraftApp) {
    if let Some(p) = app.panel_mut() {
        p.error = None;
    }
}

pub(crate) fn forget(app: &mut BikeCraftApp, keys: &[&str]) {
    if let Some(p) = app.panel_mut() {
        for k in keys {
            p.sel.remove(*k);
        }
    }
}

pub(crate) fn choices(lang: Lang, options: &[(&str, &str)]) -> Vec<(String, String)> {
    options.iter().map(|(v, k)| (v.to_string(), lang.t(k).to_string())).collect()
}

pub(crate) fn selector(key: &str, label: &str, options: Vec<(String, String)>, value: &str) -> Field {
    Field::new(key, label, Kind::Choice(options), value).behaviour(Behaviour::Selector)
}

pub(crate) fn button(key: &str, label: impl Into<String>) -> Field {
    Field::new(key, label, Kind::Button, "")
}

/// A heading whose hint carries a line of results (Studio's status paragraphs).
pub(crate) fn line(key: &str, label: impl Into<String>, text: impl Into<String>) -> Field {
    Field::new(key, label, Kind::Heading, "").hint(text)
}

/// The fixture setup last applied (Studio's form values at Calculate).
pub(crate) fn setup_of(sel: &BTreeMap<String, String>) -> Value {
    sel.get("setup").and_then(|s| serde_json::from_str(s).ok()).unwrap_or_else(default_setup)
}

/// A draft may have a cut warning: check the current member and actual setup
/// again before issuing production files, even after manual edits. Stays in the
/// startup module because the pack run (`pack_start`) checks here too.
pub(crate) fn check_cut(app: &BikeCraftApp, key: &str) -> Result<(), String> {
    let Some(panel) = app.panel() else { return Ok(()) };
    let cmd = panel.cmd;
    let workshop = matches!(cmd, "cut_list" | "tube_stock");
    let cutting_csv = key == "download" && matches!(panel.sel.get("view").map(String::as_str), Some("cutlist" | "stock"));
    // A draft may have a cut warning. Check the current member and actual
    // setup again before issuing production files, even after manual edits.
    if crate::size_run::active(&app.doc().document).is_some()
        && (matches!(cmd, "miter_templates" | "miters" | "export_miter_pack" | "cnc")
            || (workshop && (cutting_csv || matches!(key, "print" | "labels" | "tube_sheets"))))
    {
        let setup = if workshop { setup_of(&panel.sel) } else { default_setup() };
        let report = cached(app, "workshop", "frame.workshop", &json!({"setup":setup}))?;
        if let Some(d) = array(&report["cutlist"]["diagnostics"]).first() {
            return Err(cut_diagnostic(app.lang(), &app.tubes(), d));
        }
    }
    Ok(())
}

pub(crate) fn cut_diagnostic(lang: Lang, tubes: &FamilyTubes, d: &Value) -> String {
    let member = |id: &str| member_label(lang, tubes, id);
    diagnostic(lang, d, &member, &|id| joint_name(lang, tubes, id))
}

/// The same as `manifest.json` records it, as main wrote it: a tube without a
/// word of its own and the joint are their ids.
pub(crate) fn recorded_diagnostic(lang: Lang, d: &Value) -> String {
    let member = |id: &str| {
        let word = |key: &str| lang.find(&format!("shop.memberLabels.{key}")).map(str::to_owned);
        word(id).or_else(|| word(id.strip_prefix("extra_tube_")?)).unwrap_or_else(|| id.to_owned())
    };
    diagnostic(lang, d, &member, &str::to_owned)
}

fn diagnostic(lang: Lang, d: &Value, label: &dyn Fn(&str) -> String, joint: &dyn Fn(&str) -> String) -> String {
    let member = label(d["member"].as_str().unwrap_or_default());
    match d["code"].as_str() {
        Some("tube_intersection") => {
            return format!(
                "{} · {member} / {}",
                lang.t("run.tube_intersection"),
                label(d["other"].as_str().unwrap_or_default())
            )
        }
        Some("stock_short") => return format!("{} · {member} · {} mm", lang.t("run.stock_short"), number(lang, &d["shortfall_mm"])),
        Some(code @ ("intersections_unchecked" | "rear_tire_overlap" | "front_clearance" | "rear_clearance" | "fender_tire_overlap")) => {
            return lang.t(&format!("run.{code}")).into()
        }
        Some("cut_incomplete") => {
            let joint = joint(d["joint"].as_str().unwrap_or_default());
            return format!("{} · {member} · {joint}", lang.t("run.cut_incomplete"))
        }
        _ => (),
    }
    if d["code"] == "sockets_overlap" {
        return lang.f("shop.socketsOverlap", &[("member", &member), ("finished", &number(lang, &d["finished_mm"]))]);
    }
    let joint = lang.t(&format!("shop.jointLabels.{}", d["joint"].as_str().unwrap_or_default()));
    lang.f("shop.buttShort", &[("member", &member), ("joint", joint), ("short", &number(lang, &d["shortfall_mm"]))])
}

// ----- workshop: fixture and cut list (`workshop.js`) ---------------------------------------------

pub(crate) fn default_setup() -> Value {
    json!({"origin": "bb", "tilt_deg": 0, "head_lower_extension_mm": 0, "head_upper_extension_mm": 0})
}

pub(crate) fn fixture_rows(lang: Lang, tubes: &FamilyTubes, report: &Value) -> (Vec<String>, Vec<Vec<String>>) {
    let rows = array(&report["fixture"]["points"])
        .iter()
        .map(|p| {
            let id = p["id"].as_str().unwrap_or_default();
            // The ends of an added tube come as `extra_tube_<id>_<start|end>`.
            let name = match id.strip_prefix("extra_tube_").and_then(|s| s.rsplit_once('_')) {
                Some((tube, end)) => {
                    format!("{} · {}", super::telaio::extra_tube_label(lang, tubes, tube), lang.t(&format!("cables.guide.{end}")))
                }
                None => label_or(lang, &format!("shop.pointLabels.{id}"), id),
            };
            let mut row = vec![name];
            row.extend(array(&p["point_mm"]).iter().map(|v| number(lang, v)));
            row
        })
        .collect();
    let columns = vec![lang.t("shop.reference").to_owned(), "X".into(), "Y".into(), "Z".into()];
    (columns, rows)
}

pub(crate) fn plan_columns(lang: Lang) -> Vec<String> {
    ["shop.piece", "shop.spec", "shop.sourceCol", "shop.stock", "shop.cuts", "shop.offcut"].map(|k| lang.t(k).to_string()).to_vec()
}

/// #241: one label per cut tube end: tube, end (its joint), side and cut length.
pub(crate) fn tube_labels(lang: Lang, tubes: &FamilyTubes, members: &Value) -> Vec<[String; 4]> {
    let mut out = Vec::new();
    for m in array(members) {
        let id = m["id"].as_str().unwrap_or_default();
        let side = ["left", "drive"].into_iter().find(|s| id.ends_with(&format!("_{s}")));
        let side = side.map_or(String::new(), |s| lang.t(&format!("rear.sides.{s}")).to_string());
        let cut = if m["lengths"]["cut_mm"].is_null() { &m["developed_length_mm"] } else { &m["lengths"]["cut_mm"] };
        for joint in array(&m["cuts"]).iter().filter_map(|c| c["joint"].as_str()) {
            let end = label_or(lang, &format!("miter.joint.{joint}"), joint);
            out.push([member_label(lang, tubes, id), end, side.clone(), format!("{}: {}", lang.t("shop.cutLength"), length(lang, cut))]);
        }
    }
    out
}

type Notes = Vec<(bool, String)>;

/// A filler by its classification, as the filler picker lists it.
fn filler_name(key: &str) -> &str {
    bikecraft_core::joining::FILLERS.iter().find(|f| f.0 == key).map_or(key, |f| f.1)
}

/// #236: the joint sheet of a `frame.workshop` report, as the panel and its PDF
/// show it: columns, one row per joint, then notes (`true` for a material
/// diagnostic, `false` for a fabrication note, jig note or the guidance line).
pub(crate) fn joint_sheet(lang: Lang, tubes: &FamilyTubes, report: &Value, revision: &str) -> (Vec<String>, Vec<Vec<String>>, Notes) {
    let t = |k: &str| lang.t(k).to_string();
    let joints = array(&report["joints"]["joints"]);
    let rows = joints
        .iter()
        .map(|j| {
            let p = &j["parameters"];
            let mut row = vec![
                joint_name(lang, tubes, j["id"].as_str().unwrap_or_default()),
                j["method"].as_str().map_or_else(|| t("joints.unset"), |m| t(&format!("joints.method.{m}"))),
            ];
            // Gap (or bondline), fillet radius, socket depth (or overlap).
            for keys in [["gap_mm", "adhesive_gap_mm"], ["fillet_radius_mm"; 2], ["socket_depth_mm", "overlap_mm"]] {
                row.push(length(lang, keys.iter().map(|k| &p[*k]["value"]).find(|v| !v.is_null()).unwrap_or(&Value::Null)));
            }
            row.push(p["filler_alloy"]["value"].as_str().map_or("—", filler_name).into());
            row
        })
        .collect();
    let columns = ["joints.joint", "joints.method", "joints.gap_mm", "joints.fillet_radius_mm", "joints.depth", "joints.filler_alloy"]
        .map(t)
        .to_vec();
    let mut notes = vec![(false, t("joints.sheetBasis"))];
    // One jig note per method in use, in the methods' order.
    for m in bikecraft_core::joining::METHODS.map(|m| m.id()).into_iter().filter(|m| joints.iter().any(|j| j["method"] == *m)) {
        notes.push((false, format!("{}: {}", t(&format!("joints.method.{m}")), t(&format!("joints.jig.{m}")))));
    }
    for m in array(&report["trunnions"]) {
        let hw = &m["hardware"];
        let key = |v: &Value| t(&format!("pair.{}", v.as_str().unwrap_or_default()));
        let pair_length =
            |v: &Value| v.as_f64().filter(|n| n.is_finite()).map_or_else(|| "—".into(), |n| format!("{} mm", lang.number(n, 1)));
        let feature = m["id"].as_str().unwrap_or_default();
        let mount = feature;
        let feature = bikecraft_core::record_name(lang.index(), bikecraft_core::Named::Mount(mount));
        notes.push((true, format!("{} · {feature} · Rev {:.10}", t("features.preset.down-tube-shifters"), revision)));
        notes.push((true, t("pair.noDrill")));
        let [.., left, right] = bikecraft_core::short_terms(lang.index());
        notes.push((
            true,
            format!(
                "{} {} · {} · {right} {} / {left} {}",
                t("features.station"),
                pair_length(&m["station_mm"]),
                t("pair.edge"),
                pair_length(&m["edges_mm"][0]),
                pair_length(&m["edges_mm"][1])
            ),
        ));
        notes.push((
            false,
            format!(
                "{} · M5 · Ø{} × {} · {}",
                key(&hw["style"]),
                number(lang, &m["diameter_mm"]),
                length(lang, &m["height_mm"]),
                hw["hardware"].as_str().filter(|s| !s.is_empty()).unwrap_or("—")
            ),
        ));
        notes.push((
            false,
            format!(
                "{} · {}° · {}",
                t("pair.flat_deg"),
                lang.signed_number(hw["flat_deg"].as_f64().unwrap_or_default(), 1),
                t("pair.outside")
            ),
        ));
        let links = array(&m["routes"])
            .iter()
            .filter(|r| r["entry_deg"].is_number())
            .filter_map(|r| r["fittings"][0].as_str())
            .map(|id| {
                // A saved stop, else the one this mount's side brings with it.
                match id.strip_prefix(mount).filter(|rest| matches!(*rest, "_right_linked" | "_left_linked")) {
                    Some(rest) => super::record_names::mount_part(lang, mount, rest).unwrap_or_else(|| id.to_owned()),
                    // A pair's saved fitting is a stop on the down tube.
                    None => bikecraft_core::record_name(
                        lang.index(),
                        bikecraft_core::Named::Guide { id, kind: "stop", fitting: "cable", tube: "down_tube" },
                    ),
                }
            })
            .collect::<Vec<_>>()
            .join(" / ");
        notes.push((false, format!("{} · {links} → {}", key(&hw["routing"]), t("features.bbShort"))));
        if m["coaxial"] == false {
            notes.push((true, t("pair.axes")));
        }
        if m["supported"] == false {
            notes.push((true, t("pair.support")));
        }
        if m["spacing_mm"].is_number() {
            notes.push((m["spacing_mm"].as_f64().unwrap() < 0., format!("{} {}", t("pair.gap"), pair_length(&m["spacing_mm"]))));
        }
        let check = &m["clearance"];
        if hw["routing"] != "adapters" {
            notes.push((check["status"] != "clear", key(&check["status"])));
            if let Some(id) = check["obstacle"].as_str() {
                let id = super::features::obstacle_label(lang, id);
                notes.push((
                    check["contact"] == true,
                    format!(
                        "{} · {id} · {} · {} {}° · {} {}°",
                        key(&check["side"]),
                        pair_length(&check["gap_mm"]),
                        t("pair.lever"),
                        number(lang, &check["lever_deg"]),
                        t("pair.steer"),
                        number(lang, &check["steering_deg"])
                    ),
                ));
            }
        }
        notes.push((false, t("pair.sequence")));
    }
    notes.extend(joint_findings(lang, tubes, report));
    (columns, rows, notes)
}

pub(super) fn joint_name(lang: Lang, tubes: &FamilyTubes, id: &str) -> String {
    match id.strip_prefix("extra:").and_then(|r| r.rsplit_once(':')) {
        Some((tube, end)) => format!("{} · {}", super::telaio::extra_tube_label(lang, tubes, tube), lang.t(&format!("cables.guide.{end}"))),
        None => lang.t(&format!("miter.joint.{id}")).to_string(),
    }
}

/// A material warning in words, from its code and the joint's own data. The
/// core's message, with its ids, stays as it is for programs.
pub(crate) fn joint_warning(lang: Lang, tubes: &FamilyTubes, row: &Value, diagnostic: &Value) -> String {
    let message = diagnostic["message"].as_str().unwrap_or_default();
    let code = diagnostic["code"].as_str().unwrap_or_default();
    // What the sentence is about: the member of an unknown material, the one
    // material a method cannot join, else the joint's materials.
    let (list, unknown) = if code == "unknown_material" { (&row["members"], true) } else { (&row["materials"], false) };
    let value = array(list)
        .iter()
        .filter_map(Value::as_str)
        .filter(|id| match code {
            "unknown_material" => message.contains(&format!("the {id} has")),
            "incompatible_material" => message.ends_with(&format!("join {id} tubes")),
            _ => true,
        })
        .map(|id| if unknown { member_label(lang, tubes, id) } else { label_or(lang, &format!("joints.material.{id}"), id) })
        .collect::<Vec<_>>()
        .join(" + ");
    if value.is_empty() {
        return message.to_owned();
    }
    let joint = joint_name(lang, tubes, row["id"].as_str().unwrap_or_default());
    let method = label_or(lang, &format!("joints.method.{}", row["method"].as_str().unwrap_or_default()), "");
    // The alloy by its classification, as the filler picker lists it.
    let alloy = filler_name(row["parameters"]["filler_alloy"]["value"].as_str().unwrap_or_default());
    lang.f(&format!("joints.warn.{code}"), &[("joint", &joint), ("value", &value), ("method", &method), ("alloy", alloy)])
}

/// The joint sheet's material diagnostics (`true`) and fabrication notes, also
/// listed by Project checks.
fn joint_findings(lang: Lang, tubes: &FamilyTubes, report: &Value) -> Notes {
    let mut out = Vec::new();
    for j in array(&report["joints"]["joints"]) {
        out.extend(array(&j["diagnostics"]).iter().map(|d| (true, joint_warning(lang, tubes, j, d))));
        let joint = joint_name(lang, tubes, j["id"].as_str().unwrap_or_default());
        for n in array(&j["notes"]) {
            let key = format!("joints.note.{}", n["code"].as_str().unwrap_or_default());
            out.push((false, lang.f(&key, &[("joint", &joint), ("value", &number(lang, &n["value"]))])));
        }
    }
    out
}

pub(super) fn joint_angle(app: &BikeCraftApp, id: &str) -> Result<Option<f64>, String> {
    let report = cached(app, "tree", "frame.workshop", &json!({"setup": default_setup()}))?;
    Ok(array(&report["joints"]["joints"]).iter().find(|row| row["id"] == id).and_then(|row| row["angle_deg"].as_f64()))
}

/// Project checks: the joint findings at the default fixture setup, when the
/// project sets joining methods.
pub fn joint_checks(app: &BikeCraftApp) -> Notes {
    let doc = &app.doc().document;
    let geometry = if doc["frame"].is_object() { &doc["frame"]["geometry"] } else { &doc["geometry"] };
    match geometry.get("joining").map(|_| cached(app, "tree", "frame.workshop", &json!({"setup": default_setup()}))) {
        Some(Ok(report)) => joint_findings(app.lang(), &app.tubes(), &report),
        _ => Vec::new(),
    }
}

pub(crate) fn joint_table(lang: Lang, tubes: &FamilyTubes, report: &Value, revision: &str) -> Table {
    let title = format!("{} · {}", report["project"].as_str().unwrap_or_default(), lang.t("joints.sheet"));
    let (columns, rows, notes) = joint_sheet(lang, tubes, report, revision);
    Table { title, columns, widths: vec![40., 30., 28., 20., 30., 32.], rows, notes }
}

pub(crate) const MAIN_JOINTS: &[&str] = &["seat_bb", "top_head", "top_seat", "down_head", "down_bb", "down_bb_seat"];
const STAY_JOINTS: &[&str] = &["seat_left_seat", "seat_drive_seat", "chain_left_bb", "chain_drive_bb"];
pub(crate) const DROPOUT_JOINTS: &[&str] = &["seat_left_dropout", "seat_drive_dropout", "chain_left_dropout", "chain_drive_dropout"];
const BRIDGE_JOINTS: &[(&str, &str)] = &[
    ("chain_bridge_drive", "chain_bridge"),
    ("chain_bridge_left", "chain_bridge"),
    ("seat_bridge_drive", "seat_bridge"),
    ("seat_bridge_left", "seat_bridge"),
];

/// Every joint in the project, including disabled choices and proxy stays.
pub fn miter_joints(app: &BikeCraftApp) -> Vec<(String, String)> {
    scene_joints(app.lang(), &app.doc().drawing.scene, &app.doc().document)
}

pub(crate) fn scene_joints(lang: Lang, scene: &Value, document: &Value) -> Vec<(String, String)> {
    joint_choices(lang, scene, document, true)
}

fn joint_choices(lang: Lang, scene: &Value, document: &Value, show_stock: bool) -> Vec<(String, String)> {
    let tubes = &super::telaio::tubes_of(document);
    let topology = &scene["effective_geometry"]["topology"];
    let mut out: Vec<(String, String)> = MAIN_JOINTS
        .iter()
        .filter(|id| !(id.starts_with("top_") && truthy(&topology["omit_top_tube"])))
        .filter(|id| !(id.starts_with("down_") && truthy(&topology["omit_down_tube"])))
        .filter(|id| !(**id == "seat_bb" && truthy(&topology["omit_seat_tube"])))
        .map(|id| (id.to_string(), lang.t(&format!("miter.joint.{id}")).to_string()))
        .collect();
    let rear = &scene["rear_triangle"];
    let study = document["special_frame"]["family"] == "tandem";
    if !study {
        for id in STAY_JOINTS.iter().chain(DROPOUT_JOINTS) {
            out.push((id.to_string(), lang.t(&format!("miter.joint.{id}")).into()));
        }
        for (id, bridge) in BRIDGE_JOINTS {
            if !truthy(rear) || bridge_segment(rear, bridge).is_some() {
                out.push((id.to_string(), lang.t(&format!("miter.joint.{id}")).into()));
            }
        }
    }
    let stock = |d: &Value, w: &Value| lang.f("miter.pack.spec", &[("diameter", &number(lang, d)), ("wall", &number(lang, w))]);
    let stoker = lang.t("tandem.connectivity.tandem_stoker_seat");
    let g = &scene["effective_geometry"];
    if g["tandem_variant"].is_string() || document["geometry"]["tandem_variant"].is_string() {
        if let Some((_, label)) = out.iter_mut().find(|(id, _)| id == "seat_bb") {
            let bb = lang.t("miter.pack.end.bb");
            *label = if show_stock {
                format!("{stoker} · {} · {bb}", stock(&g["seat_od"], &g["seat_wall"]))
            } else {
                format!("{stoker} → {bb}")
            };
        }
    }
    let mut extra = |id: &str, dimensions: String| {
        for end in ["start", "end"] {
            let name = if id == "stoker-seat" && tubes.made(id) { stoker.to_string() } else { super::telaio::extra_tube_label(lang, tubes, id) };
            let mut label = format!("{name} · {}", lang.t(&format!("cables.guide.{end}")));
            if show_stock {
                label.push_str(&format!(" · {dimensions}"));
            }
            out.push((format!("extra:{id}:{end}"), label));
        }
    };
    for tube in array(&topology["extra_tubes"]) {
        extra(tube["id"].as_str().unwrap_or_default(), stock(&tube["diameter_mm"], &tube["wall_mm"]));
    }
    if study {
        for (id, d, w, _, _) in bikecraft_core::TANDEM_STOCK {
            extra(id, stock(&json!(d), &json!(w)));
        }
        for tube in array(&scene["special_frame"]["geometry"]["generated_tubes"]) {
            extra(tube["id"].as_str().unwrap_or_default(), stock(&tube["diameter_mm"], &tube["wall_mm"]));
        }
    }
    for host in drill_hosts(scene) {
        let tube = pack_tube_label(lang, tubes, host, "");
        let label = if host == "down_tube" && array(&scene["accessories"]["mounts"]).iter().any(|m| m["trunnions"].is_object()) {
            lang.t("pair.wrap").to_owned()
        } else {
            lang.f("miter.drill.joint", &[("tube", &tube)])
        };
        out.push((format!("drill:{host}"), label));
    }
    // #244: each gusset's flat 1:1 pattern.
    for item in array(&scene["gussets"]["items"]) {
        let id = item["id"].as_str().unwrap_or_default();
        out.push((format!("gusset:{id}"), super::record_names::gusset(lang, tubes, item)));
    }
    out
}

/// Stays and extras also have a direct drill entry. The pack omits a
/// duplicate sheet when end wraps already carry every hole.
fn drill_hosts(scene: &Value) -> Vec<&str> {
    let bosses = array(&scene["accessories"]["mounts"]).iter().flat_map(|m| array(&m["bosses"]));
    let ports = array(&scene["cables"]["guides"]).iter().filter(|g| g["kind"] == "port");
    let mut hosts = Vec::new();
    for p in bosses.map(|b| &b["placement"]).chain(ports.map(|g| &g["placement"])) {
        let Some(host) = p["host"].as_str().filter(|h| !h.starts_with("fork_")) else { continue };
        let templated = matches!(host, "top_tube" | "down_tube")
            && p["section_kind"] == "round"
            && array(&scene["effective_geometry"]["tube_overrides"][host]["bends"]).is_empty();
        if !templated && !hosts.contains(&host) {
            hosts.push(host);
        }
    }
    // #243: the seat slot and its relief hole.
    if !array(&scene["seat_slot"]["holes"]).is_empty() && !hosts.contains(&"seat_tube") {
        hosts.push("seat_tube");
    }
    hosts
}

pub(crate) fn dropout_role(id: &str) -> &str {
    id.strip_suffix("_dropout").unwrap_or(id)
}

/// A dropout joint is offered with a flange on its stay or a hood envelope on its side.
pub(crate) fn dropout_offered(rear: &Value, id: &str) -> bool {
    let role = dropout_role(id);
    let side = if role.ends_with("_left") { "left" } else { "drive" };
    truthy(&rear["stays"][role]["dropout_flange"]) || truthy(&rear["dropouts"]["hood_envelopes"][side])
}

fn bridge_segment<'a>(rear: &'a Value, bridge: &str) -> Option<&'a Value> {
    rear["bridges"][bridge]["segments"].get(0).filter(|s| truthy(s))
}

pub(crate) fn is_bridge(id: &str) -> bool {
    BRIDGE_JOINTS.iter().any(|(j, _)| *j == id)
}

pub(crate) fn is_rear(id: &str) -> bool {
    is_bridge(id) || STAY_JOINTS.contains(&id) || DROPOUT_JOINTS.contains(&id)
}

fn template_study(app: &BikeCraftApp, slot: &str, params: &Value, document: &Value, revision: &str) -> Option<Result<Value, String>> {
    let key = format!("{slot}:{revision}:{params}");
    let bytes = crate::export_job::computed(&key, || {
        let mut request = params.clone();
        request["document"] = document.clone();
        request["template_revision"] = json!(revision);
        request["prepare_template"] = json!(slot == "miter");
        let mut catalog = json!({"tubes":app.engine.resources().tubes});
        // Only the assembly solve for feature placements can look up a
        // drivetrain. Avoid sending the component library with every joint.
        if slot != "joint_menu" && document["drivetrain"].is_object() {
            let records = crate::engine::catalog_records();
            catalog["components"] = json!(records.components);
            catalog["sources"] = json!(records.sources);
        }
        Job::MiterStudy { request, catalog }
    })?;
    Some(bytes.and_then(|data| serde_json::from_slice(&data).map_err(|e| e.to_string())))
}

/// A worker result is pending until the next repaint. Keep the parsed menu and
/// preview across repaints, even while the pack runs through its own jobs.
pub(crate) fn template_report(app: &BikeCraftApp, slot: &'static str, params: &Value, document: &Value) -> Option<Report> {
    let revision = app.doc().history.revision();
    REPORTS.with_borrow_mut(|reports| {
        if let Some((rev, p, report, _)) = reports.get(slot) {
            if rev == revision && p == params {
                return Some(report.clone());
            }
        }
        let result = template_study(app, slot, params, document, revision)?.map(Rc::new);
        // A worker's answer comes without rule data.
        reports.insert(slot, (revision.to_string(), params.clone(), result.clone(), None));
        Some(result)
    })
}

/// The joint shown: the chosen one while offered, else the first offered.
pub(crate) fn miter_joint(app: &BikeCraftApp, sel: &BTreeMap<String, String>) -> Option<(String, Vec<(String, String)>)> {
    let joints = miter_joints(app);
    let chosen = sel.get("joint").filter(|j| joints.iter().any(|(id, _)| id == *j)).cloned();
    let joint = chosen.or_else(|| joints.first().map(|(id, _)| id.clone()))?;
    Some((joint, joints))
}

/// The request last calculated (Studio's `currentMiterPayload` without the document).
pub(crate) fn miter_request(sel: &BTreeMap<String, String>, joint: &str) -> Option<Value> {
    sel.get("computed").and_then(|s| serde_json::from_str::<Value>(s).ok()).filter(|p| p["joint"] == joint)
}

/// The miter report of the last calculation, when it is for the joint shown.
pub(crate) fn miter_report(app: &BikeCraftApp, sel: &BTreeMap<String, String>) -> Option<(Value, Report)> {
    let (joint, _) = miter_joint(app, sel)?;
    let request = miter_request(sel, &joint)?;
    let report = template_report(app, "miter", &request, &app.doc().document)?;
    Some((request, report))
}

/// The template the miter window shows (Studio's `miterPreview.innerHTML`), for
/// `Kind::Svg` (step 0.2): `None` before a calculation or when the joint has none.
pub fn miter_preview_svg(app: &BikeCraftApp) -> Option<String> {
    let sel = &app.panel()?.sel;
    let (_, report) = miter_report(app, sel)?;
    report.ok()?["template_svg"].as_str().map(str::to_string)
}

/// Studio's mapping of the core's miter errors.
pub(crate) fn miter_error(lang: Lang, e: &str) -> String {
    const ERRORS: &[(&str, &str)] = &[
        ("No finite mating surface", "miter.noHost"),
        ("declared hood cylinder", "miter.hoodHint"),
        ("Unsupported mating section", "miter.hostShape"),
        ("constant round outside diameter for this bottom bracket wrap", "miter.error.seatSource"),
        ("round seat target", "miter.error.seat"),
        ("Miter development requires", "miter.error.development"),
        ("straight mating stay segment", "miter.error.stay"),
        ("curved mating stay segment end", "miter.error.curvedEdge"),
        ("may reach a mating stay segment end", "miter.error.straightEdge"),
        ("cannot prove one continuous cut", "miter.error.continuity"),
    ];
    ERRORS.iter().find(|(m, _)| e.contains(m)).map_or_else(|| e.to_string(), |(_, k)| lang.t(k).to_string())
}

pub(crate) fn miter_saved(app: &mut BikeCraftApp) {
    if let Some(status) = sel_of(app, "export_meta") {
        store(app, "export_status", status);
    }
}

pub fn miter_print_palette(app: &BikeCraftApp) -> [[u8; 3]; 3] {
    let light = bikecraft_ui_kit::theme::Tokens::new(false, app.settings.accent);
    [light.drawing.frame, light.drawing.dimension, light.accent].map(|color| [color.r(), color.g(), color.b()])
}

pub(crate) fn print_date() -> String {
    // The byte-for-byte export fixtures must survive a change of day.
    if cfg!(test) || crate::app::env("export_smoke").is_some() {
        return "2026-01-01".into();
    }
    crate::app::date(crate::app::unix_now())
}

/// Every joint the window offers, in build order.
pub fn pack_joints(app: &BikeCraftApp) -> Vec<(String, String)> {
    let mut joints = joint_choices(app.lang(), &app.doc().drawing.scene, &app.doc().document, false);
    // Keep the two ends of each extra together in declaration order.
    joints.sort_by_key(|(id, _)| match bikecraft_core::bench::order(id) {
        (9, _) => (9, 0),
        key => key,
    });
    joints
}

/// The preparation the window shows while it runs: joints done and total.
struct PackRun {
    /// The panel opening it belongs to: another window drops it.
    opened: u64,
    /// The joints offered when it started, with their labels: an undo mid-run
    /// must not mix two documents in one file.
    joints: Vec<(String, String)>,
    /// The document and cache key when it started.
    document: Value,
    revision: String,
    lang: Lang,
    paper: String,
    rows: Vec<Value>,
    templates: Vec<Value>,
    notes: Vec<String>,
    /// Features already printed on this member's end wraps.
    marked: BTreeMap<String, BTreeMap<String, usize>>,
    /// The study head diameters, when the head-tube override is set.
    head: Option<[f64; 2]>,
}

thread_local! {
    static PACK: RefCell<Option<PackRun>> = const { RefCell::new(None) };
}

/// Progress of the pack being prepared: (joints done, joints total).
pub fn pack_progress(app: &BikeCraftApp) -> Option<(usize, usize)> {
    PACK.with_borrow(|slot| {
        slot.as_ref().filter(|run| app.panel().is_some_and(|p| p.opened == run.opened)).map(|run| (run.rows.len(), run.joints.len()))
    })
}

/// One core request for a joint: the same as the window's, plus the 1:1 geometry
/// the export worker tiles onto paper.
fn pack_request(lang: Lang, joint: &str, head: Option<[f64; 2]>) -> Value {
    let mut request = json!({"joint": joint, "template_language": lang.code(), "include_template_geometry": true});
    if let (Some(diameters), true) = (head, joint.ends_with("_head")) {
        request["head_diameters_mm"] = json!(diameters);
    }
    request
}

pub(crate) fn head_diameter(app: &BikeCraftApp, key: &str) -> Option<f64> {
    parse(app.settings.units, Unit::Mm, &typed(app, key)?).filter(|v| (30.0..=90.0).contains(v))
}

pub(crate) fn typed_head(app: &BikeCraftApp) -> Result<[f64; 2], String> {
    let diameter = |key| head_diameter(app, key).ok_or_else(|| app.lang().t("miter.error.headRange").to_owned());
    Ok([diameter("head_lower")?, diameter("head_upper")?])
}

fn pack_head(app: &BikeCraftApp) -> Result<Option<[f64; 2]>, String> {
    if sel_of(app, "head_override").as_deref() != Some("true") {
        return Ok(None);
    }
    // Never silently substitute the last calculation for an invalid edit.
    if typed(app, "head_lower").is_some() {
        return typed_head(app).map(Some);
    }
    Ok(sel_of(app, "head_diameters").and_then(|d| serde_json::from_str(&d).ok()))
}

/// The added tubes the pack has a template for but no shop sheet: a sheet needs
/// the tube's material. `printed` keeps only the tubes that got a template.
pub(crate) fn no_sheet_note(app: &BikeCraftApp, lang: Lang, joints: &[(String, String)], printed: Option<&[Value]>) -> Option<String> {
    let added = array(&app.doc().drawing.scene["effective_geometry"]["topology"]["extra_tubes"]);
    // By tube id: two tubes may share a label, one tube has two ends.
    let mut ids: Vec<&str> = Vec::new();
    for (joint, _) in joints {
        let Some((id, _)) = joint.strip_prefix("extra:").and_then(|s| s.rsplit_once(':')) else { continue };
        // A tandem's stoker seat tube is its seat tube, which has a sheet.
        if (id == "stoker-seat" && app.tubes().made(id)) || added.iter().any(|t| t["id"] == id && t["material"].is_string()) {
            continue;
        }
        if !ids.contains(&id) && printed.is_none_or(|p| p.iter().any(|t| t["tube_id"] == id)) {
            ids.push(id);
        }
    }
    let tubes = app.tubes();
    let names: Vec<String> = ids.iter().map(|id| super::telaio::extra_tube_label(lang, &tubes, id)).collect();
    (!names.is_empty()).then(|| lang.f("officina.noShopSheet", &[("tubes", &names.join(", "))]))
}

fn new_pack(app: &BikeCraftApp) -> Result<PackRun, String> {
    let lang = app.lang();
    let head = pack_head(app)?;
    let joints = pack_joints(app);
    if joints.is_empty() {
        return Err(lang.t("miter.pack.none").to_string());
    }
    let document = app.doc().document.clone();
    let opened = app.panel().map(|p| p.opened).unwrap_or(0);
    let paper = sel_of(app, "paper").unwrap_or_else(|| "a4".into());
    let revision = app.doc().history.revision().to_owned();
    Ok(PackRun {
        opened,
        joints,
        document,
        revision,
        lang,
        paper,
        rows: Vec::new(),
        templates: Vec::new(),
        notes: Vec::new(),
        marked: BTreeMap::new(),
        head,
    })
}

pub(crate) fn pack_start(app: &mut BikeCraftApp) -> Result<(), String> {
    forget(app, &["pack_status"]);
    check_cut(app, "pack")?;
    let run = new_pack(app)?;
    if let Some(diameters) = run.head {
        store(app, "head_diameters", json!(diameters).to_string());
    }
    PACK.with_borrow_mut(|slot| *slot = Some(run));
    Ok(())
}

pub(crate) fn pack_cancel(app: &mut BikeCraftApp) {
    PACK.with_borrow_mut(|slot| *slot = None);
    let text = app.lang().t("miter.pack.cancelled").to_string();
    if let Some(p) = app.panel_mut() {
        p.sel.insert("pack_status".into(), text);
    }
}

/// One joint per frame (called once per frame from `app.rs`), so the window can
/// show "Preparing 6 of 18…" and Cancel. At the end it hands the pack to the
/// export worker (web) or the encoders (native).
pub fn pack_step(app: &mut BikeCraftApp, ctx: &egui::Context) {
    let finished = PACK.with_borrow_mut(|slot| {
        let opened = slot.as_ref()?.opened;
        if !app.panel().is_some_and(|p| p.opened == opened) {
            *slot = None;
            return None;
        }
        let run = slot.as_mut()?;
        prepare_joint(app, run)?;
        ctx.request_repaint();
        if run.rows.len() < run.joints.len() {
            return None;
        }
        slot.take()
    });
    if let Some(run) = finished {
        // Remove the progress/cancel rows before reporting an error. Otherwise
        // form_panel sees the wrong draft length and resets the error with it.
        app.refresh_draft();
        let saved = pack_export(app, run).and_then(|file| {
            let file = crate::family_files::identify(&app.doc().document, file);
            crate::export_job::save(app, file, Some(pack_saved))
        });
        if let (Err(error), Some(panel)) = (saved, app.panel_mut()) {
            panel.error = Some(error);
        }
    }
}

/// The status line after the worker wrote the file.
fn pack_saved(app: &mut BikeCraftApp) {
    let text = app.lang().t("miter.pack.exported").to_string();
    if let Some(p) = app.panel_mut() {
        p.sel.insert("pack_status".into(), text);
        p.error = None;
    }
}

/// Every joint prepared in one go: the same requests the per-frame preparation
/// sends (tests, and the one-shot export `export_bytes` asks for).
#[cfg(not(target_family = "wasm"))]
fn prepared_run(app: &BikeCraftApp) -> Result<PackRun, String> {
    let mut run = new_pack(app)?;
    while run.rows.len() < run.joints.len() {
        prepare_joint(app, &mut run).expect("native template requests are synchronous");
    }
    Ok(run)
}

/// The pack's job data, prepared in one go (tests read the contents rows here).
#[cfg(not(target_family = "wasm"))]
pub fn pack_preview(app: &BikeCraftApp) -> Result<Value, String> {
    let run = prepared_run(app)?;
    pack_data(app, run)
}

#[cfg(not(target_family = "wasm"))]
pub(crate) fn pack_export_now(app: &BikeCraftApp) -> Result<Export, String> {
    let run = prepared_run(app)?;
    pack_export(app, run)
}

fn pack_export(app: &BikeCraftApp, run: PackRun) -> Result<Export, String> {
    let project = document_name(&run.document);
    let name = file_name(run.lang, "file.miterPackName", &[("project", &project), ("paper", &run.paper.to_uppercase())], "pdf");
    let data = pack_data(app, run)?;
    Ok(Export::encode(name, Job::MiterPack { data }))
}

/// The project's name as Studio shows it: `geometry.name` of the frame.
pub fn project_name(app: &BikeCraftApp) -> String {
    document_name(&app.doc().document)
}

fn document_name(document: &Value) -> String {
    let frame = document.get("frame").filter(|f| f.is_object()).unwrap_or(document);
    frame["geometry"]["name"].as_str().unwrap_or_default().to_string()
}

pub(crate) fn skipped_holes(lang: Lang, document: &Value, report: &Value) -> Option<String> {
    let ids: Vec<_> = array(&report["skipped_holes"])
        .iter()
        .filter_map(|h| h["id"].as_str())
        .map(|id| super::record_names::part(lang, document, id))
        .collect();
    (!ids.is_empty()).then(|| lang.f("miter.drill.skipped", &[("holes", &ids.join(", "))]))
}

/// Keep only the contents row and printable geometry. Drop the study's SVG
/// and hundreds of sample points before calculating the next joint.
fn prepare_joint(app: &BikeCraftApp, run: &mut PackRun) -> Option<()> {
    let index = run.rows.len();
    let (joint, label) = &run.joints[index];
    let lang = run.lang;
    let payload = pack_request(lang, joint, run.head);
    let result = template_study(app, "pack_joint", &payload, &run.document, &run.revision)?;
    let (mut tube, spec, end) = pack_tube(lang, &super::telaio::tubes_of(&run.document), joint, result.as_ref().ok());
    if joint == "seat_bb" && run.document["geometry"]["tandem_variant"].is_string() {
        tube = lang.t("tandem.connectivity.tandem_stoker_seat").into();
    }
    let mut end_rows = Vec::new();
    let (status, reason) = match result {
        Ok(mut report) if !report["template_geometry"].is_null() => {
            let holes = array(&report["holes"]);
            let role = report["source"]["role"].as_str().unwrap_or_default();
            let host = role.strip_prefix("extra_tube_").unwrap_or(role);
            let marked = run.marked.entry(host.into()).or_default();
            let skipped = skipped_holes(lang, &run.document, &report);
            if joint.starts_with("drill:")
                && skipped.is_none()
                && !holes.is_empty()
                && holes.iter().all(|h| h["id"].as_str().is_some_and(|id| marked.contains_key(id)))
            {
                end_rows.extend(holes.iter().filter_map(|h| marked.get(h["id"].as_str()?).copied()));
                end_rows.sort_unstable();
                end_rows.dedup();
                ("miter.onEndWrap", None)
            } else {
                for id in holes.iter().filter_map(|h| h["id"].as_str()) {
                    marked.entry(id.into()).or_insert(index);
                }
                let status = if let Some(reason) = skipped {
                    run.notes.push(format!("{label} · {reason}"));
                    "miter.drill.partial"
                } else if report["status"] == "target_end_contact" {
                    "miter.pack.checkEdge"
                } else {
                    "miter.pack.ready"
                };
                let tube_id = joint.strip_prefix("extra:").and_then(|s| s.rsplit_once(':')).map(|(id, _)| id);
                let mut template = json!({"row": index, "joint": label, "tube": tube, "tube_id": tube_id, "end": end});
                template["geometry"] = report["template_geometry"].take();
                run.templates.push(template);
                (status, None)
            }
        }
        Ok(report) => ("miter.pack.skipped", Some(lang.t(miter_status_key(joint, &report)).to_string())),
        Err(error) => ("miter.pack.skipped", Some(miter_error(lang, &error))),
    };
    run.rows.push(json!({
        "joint": label, "tube": tube, "spec": spec, "end": end, "status": lang.t(status), "reason": reason, "end_rows": end_rows,
    }));
    Some(())
}

fn pack_data(app: &BikeCraftApp, run: PackRun) -> Result<Value, String> {
    if run.templates.is_empty() {
        return Err(run.lang.t("miter.pack.none").to_string());
    }
    let mut notes = run.notes;
    if run.head.is_some() {
        notes.push(run.lang.t("miter.pack.customHead").into());
    }
    // With study head diameters the pack has no shop sheets at all.
    if run.head.is_none() {
        notes.extend(no_sheet_note(app, run.lang, &run.joints, Some(&run.templates)));
    }
    let mut data = json!({
        "project": document_name(&run.document),
        "stamp": bikecraft_core::bench::stamp(&run.document, &print_date()),
        "paper": run.paper,
        "ink": miter_print_palette(app),
        "language": run.lang.code(),
        "notes": notes,
    });
    data["rows"] = Value::Array(run.rows);
    data["templates"] = Value::Array(run.templates);
    // Shop sheets solve the project's head tube. Never mix them with custom study diameters.
    if run.head.is_none() {
        data["shop_sheets"] = json!({"catalog": {"tubes": app.engine.resources().tubes}});
        data["shop_sheets"]["document"] = run.document;
    }
    Ok(data)
}

/// The window's `miter.status.*` key for a calculated joint, as the form picks it.
pub(crate) fn miter_status_key(joint: &str, result: &Value) -> &'static str {
    let sector = &result["target"]["flange_sector"];
    let curved_bridge = result["source"]["path_kind"] == "arc" && result["status"] == "lateral_contact";
    if result["template_svg"].as_str().is_none() {
        return match sector["status"].as_str() {
            Some("outside_sector") => "miter.status.outsideSector",
            Some("axial_edge") => "miter.status.axialEdge",
            Some("unresolved_footprint") => "miter.status.unresolvedFootprint",
            _ if joint.ends_with("_dropout") => "miter.status.incompleteDropout",
            _ if is_bridge(joint) => "miter.status.incompleteBridge",
            _ if is_rear(joint) => "miter.status.incompleteRear",
            _ => "miter.status.incomplete",
        };
    }
    if curved_bridge {
        "miter.status.curved"
    } else if result["status"] == "target_end_contact" {
        "miter.status.targetEdge"
    } else if sector["status"] == "within_sector" {
        "miter.status.withinSector"
    } else {
        "miter.status.calculated"
    }
}

/// The tube's name, section and the end the joint cuts, for the contents page.
fn pack_tube(lang: Lang, tubes: &FamilyTubes, joint: &str, result: Option<&Value>) -> (String, String, String) {
    let mut end = pack_end(lang, joint);
    let (_, n) = bikecraft_core::bench::order(joint);
    if n > 0 {
        end = format!("{n} · {end}");
    }
    let dash = || "—".to_string();
    if joint.starts_with("gusset:") {
        return (dash(), dash(), end);
    }
    let Some(result) = result else { return (dash(), dash(), end) };
    let source = &result["source"];
    let role = source["role"].as_str().unwrap_or_default();
    let tube = if role.is_empty() { dash() } else { pack_tube_label(lang, tubes, role, joint) };
    let mut spec = pack_spec(lang, source);
    if spec == dash() {
        if let Some(wrap) = result["wrap_mm"].as_f64() {
            spec = lang.f("miter.pack.specDiameter", &[("diameter", &number(lang, &json!(wrap / std::f64::consts::PI)))]);
        }
    }
    (tube, spec, end)
}

fn pack_tube_label(lang: Lang, tubes: &FamilyTubes, role: &str, joint: &str) -> String {
    if let Some(extra) = joint.strip_prefix("extra:") {
        if let Some((id, _)) = extra.rsplit_once(':') {
            return super::telaio::extra_tube_label(lang, tubes, id);
        }
    }
    let role = match role {
        "seat_left" => "seatstay_left",
        "seat_drive" => "seatstay_drive",
        "chain_left" => "chainstay_left",
        "chain_drive" => "chainstay_drive",
        other => other,
    };
    member_label(lang, tubes, role.strip_prefix("extra_tube_").unwrap_or(role))
}

fn pack_spec(lang: Lang, source: &Value) -> String {
    let dash = || "—".to_string();
    let wall = source["wall_stations_from_joint_mm"][0][1].as_f64();
    let diameter = source["diameter_mm"].as_f64().or_else(|| source["outside_section"]["joint_diameter_mm"].as_f64());
    if let (Some(diameter), Some(wall)) = (diameter, wall) {
        return lang.f("miter.pack.spec", &[("diameter", &number(lang, &json!(diameter))), ("wall", &number(lang, &json!(wall)))]);
    }
    let section = &source["outside_section"];
    if let (Some(width), Some(height)) = (section["width_mm"].as_f64(), section["height_mm"].as_f64()) {
        let mut height = decimal(lang, height);
        if let Some(wall) = wall {
            height.push_str(&format!(" × {}", decimal(lang, wall)));
        }
        return lang.f("miter.pack.specSection", &[("width", &decimal(lang, width)), ("height", &height)]);
    }
    dash()
}

fn pack_end(lang: Lang, joint: &str) -> String {
    let key = if joint.ends_with("_head") {
        "miter.pack.end.head"
    } else if matches!(joint, "down_bb" | "down_bb_seat" | "chain_left_bb" | "chain_drive_bb" | "seat_bb") {
        "miter.pack.end.bb"
    } else if matches!(joint, "top_seat" | "seat_left_seat" | "seat_drive_seat") {
        "miter.pack.end.seat"
    } else if joint.ends_with("_dropout") {
        "miter.pack.end.dropout"
    } else if is_bridge(joint) {
        "miter.pack.end.bridge"
    } else if let Some(rest) = joint.strip_prefix("extra:") {
        if rest.ends_with(":end") {
            "miter.pack.end.end"
        } else {
            "miter.pack.end.start"
        }
    } else {
        "miter.pack.end.none"
    };
    lang.t(key).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forms::lazy_officina::plan_rows;

    /// An app in `lang` with a longtail open (its added tubes have no material).
    fn longtail(lang: Lang) -> BikeCraftApp {
        let mut app = BikeCraftApp::new(&egui::Context::default(), crate::settings::Settings { lang, ..Default::default() }, false);
        let project =
            app.engine.query("project.special_frame.apply", json!({"family": "longtail", "variant": "diamond"})).unwrap();
        assert!(app.load(project["document"].clone(), None, "opened", true));
        app
    }

    /// The text of the pages of what the panel's own button writes (poppler).
    fn pack_text(app: &mut BikeCraftApp) -> (String, String) {
        app.open_command("miter_templates");
        let (name, bytes) = export_bytes(app, "pack").unwrap().expect("a file");
        let path = std::env::temp_dir().join(format!("bikecraft-pack-{}-{}.pdf", std::process::id(), app.lang().code()));
        std::fs::write(&path, bytes).unwrap();
        let out = std::process::Command::new("pdftotext").arg(&path).arg("-").output().expect("this test needs pdftotext");
        std::fs::remove_file(path).unwrap();
        assert!(out.status.success(), "pdftotext: {}", String::from_utf8_lossy(&out.stderr));
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(!text.trim().is_empty(), "no text in {name}");
        (name, text)
    }

    #[test]
    fn the_pack_button_prints_in_the_apps_language() {
        const ENGLISH: [&str; 14] = [
            "All miter templates",
            "Contents",
            "Page 1 of",
            "Print at 100",
            "Print check",
            "Tile row",
            "Skipped joints",
            "shop sheet",
            "Host round",
            "Square cut",
            "WASTE",
            "BOTTOM",
            "Seat tube",
            "Head tube",
        ];
        let mut wrong = Vec::new();
        for lang in Lang::ALL {
            let mut app = longtail(lang);
            let (name, text) = pack_text(&mut app);
            let project = project_name(&app);
            let expected = file_name(lang, "file.miterPackName", &[("project", &project), ("paper", "A4")], "pdf");
            assert_eq!(name, expected, "{}", lang.code());
            // The contents heading, so a pack in no language at all cannot pass.
            let heading = ["Contenuti", "Contents", "Inhalt", "Contenido", "Sommaire", "Conteúdo"][lang.index()];
            assert!(text.contains(heading), "{}: no {heading} in {text}", lang.code());
            if lang == Lang::En {
                assert!(text.contains("All miter templates") && text.contains("Host round"), "{text}");
                continue;
            }
            wrong.extend(ENGLISH.iter().filter(|w| text.contains(*w)).map(|w| format!("{}: {w}", lang.code())));
            // A decimal point before a millimetre sign.
            let words: Vec<&str> = text.split_whitespace().collect();
            wrong.extend(
                words
                    .windows(2)
                    .filter(|w| w[1].starts_with("mm") && w[0].contains('.') && w[0].parse::<f64>().is_ok())
                    .map(|w| format!("{}: {} mm", lang.code(), w[0])),
            );
        }
        wrong.sort();
        wrong.dedup();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn tubes_without_a_shop_sheet_are_named_before_and_in_the_pack() {
        for lang in Lang::ALL {
            let mut app = longtail(lang);
            let rail = super::super::telaio::extra_tube_label(lang, &app.tubes(), "longtail-rail-left");
            let lead = lang.f("officina.noShopSheet", &[("tubes", "|")]);
            let lead = lead.split('|').next().unwrap().to_owned();
            app.open_command("miter_templates");
            let notes = app.form().unwrap().notes;
            assert!(notes.iter().any(|n| n.starts_with(&lead) && n.contains(&rail)), "{}: {notes:?}", lang.code());
            let data = pack_preview(&app).unwrap();
            let printed = data["notes"].to_string();
            assert!(printed.contains(&lead) && printed.contains(&rail), "{}: {printed}", lang.code());
        }
        let mut app = BikeCraftApp::new(&egui::Context::default(), crate::settings::Settings::default(), false);
        let document: Value = serde_json::from_str(include_str!("../../../../../examples/albarda-m.json")).unwrap();
        assert!(app.load(document, None, "opened", true));
        app.open_command("miter_templates");
        let lead = Lang::It.f("officina.noShopSheet", &[("tubes", "|")]);
        let lead = lead.split('|').next().unwrap();
        assert!(app.form().unwrap().notes.iter().all(|n| !n.starts_with(lead)));
        assert!(!pack_preview(&app).unwrap()["notes"].to_string().contains(lead));
    }

    #[test]
    fn the_fixture_table_names_tube_ends() {
        for lang in Lang::ALL {
            let app = longtail(lang);
            let report = app.engine.query("frame.workshop", json!({"document": app.doc().document})).unwrap();
            let rows = fixture_rows(lang, &app.tubes(), &report).1;
            let raw: Vec<_> = rows.iter().map(|r| &r[0]).filter(|name| name.contains('_') || name.contains("longtail-")).collect();
            assert!(raw.is_empty(), "{}: {raw:?}", lang.code());
        }
    }

    #[test]
    fn the_italian_head_tube_is_tubo_sterzo_in_every_joint_name() {
        for key in ["miter.joint.top_head", "miter.joint.down_head", "shop.jointLabels.top_head", "shop.jointLabels.down_head"] {
            assert!(Lang::It.t(key).ends_with("→ tubo sterzo"), "{key}: {}", Lang::It.t(key));
        }
        let engine = crate::engine::Engine::new().unwrap();
        let road: Value = serde_json::from_str(include_str!("../../../../../tests/fixtures/core_contract/v1/road.json")).unwrap();
        for joint in ["top_head", "down_head"] {
            let report = engine.query("frame.miter", json!({"document": road, "joint": joint, "template_language": "it"})).unwrap();
            let svg = report["template_svg"].as_str().unwrap();
            assert!(svg.to_lowercase().contains("tubo sterzo") && !svg.contains("→ sterzo"), "{joint}");
        }
    }

    #[test]
    fn the_shop_sheets_file_is_named_in_the_apps_language() {
        let names = [
            "schede-taglio-tubi",
            "tube-shop-sheets",
            "rohr-werkstattzeichnungen",
            "planos-taller-tubos",
            "fiches-coupe-tubes",
            "folhas-oficina-tubos",
        ];
        for (lang, expected) in Lang::ALL.into_iter().zip(names) {
            let mut app = longtail(lang);
            app.open_command("cut_list");
            app.choose_form_selector("view", "tube_sheets".into());
            let (name, _) = export_bytes(&mut app, "tube_sheets").unwrap().expect("a file");
            assert_eq!(name, format!("{expected}.pdf"), "{}", lang.code());
        }
    }

    /// The web startup module has no table of its own: what the app answers
    /// must be what the other builds of the core print.
    #[test]
    fn the_app_names_every_family_tube_as_the_core_prints_it() {
        let ids: Vec<&str> = bikecraft_core::family_ids().collect();
        assert_eq!(ids.len(), 53);
        for id in ids {
            for (index, lang) in Lang::ALL.into_iter().enumerate() {
                let app = super::super::telaio::family_tube_name(id, index);
                assert_eq!(app, bikecraft_core::family_name(id, index), "{} {id}", lang.code());
            }
        }
        let shell: Value = serde_json::from_str(include_str!("../../assets/i18n/shell-telaio.json")).unwrap();
        // Every name the app has, the core has too, bare or prefixed.
        let all = FamilyTubes::of(&json!({"longtail":{},"front_cargo":{},"tandem_variant":"diamond"}), &Value::Null);
        for key in shell.as_object().unwrap().keys() {
            let Some(id) = key.strip_prefix("shop.memberLabels.") else { continue };
            for (index, lang) in Lang::ALL.into_iter().enumerate() {
                assert_eq!(super::super::telaio::family_tube_name(id, index), bikecraft_core::family_name(id, index), "{id}");
                if all.made(id) {
                    assert_eq!(Some(member_label(lang, &all, &format!("extra_tube_{id}")).as_str()), bikecraft_core::family_name(id, index), "{id}");
                }
            }
        }
    }

    /// The workshop door waits for the module, not for the deferred texts, and
    /// only the web build has any: a key of theirs would print as "?" there.
    #[test]
    fn the_workshop_reads_no_deferred_text() {
        let source = include_str!("officina.rs");
        assert!(!source.contains(concat!("\"mi", "ne.")) && !source.contains(concat!("\"parts.", "review.")));
    }

    #[test]
    fn file_words_follow_studio() {
        assert_eq!(file_word("Obliquo → movimento e piantone a4"), "obliquo-movimento-e-piantone-a4");
        assert_eq!(file_word("  Straße – Größe "), "strasse-grosse");
        assert_eq!(file_word("Tube oblique → boîtier de pédalier"), "tube-oblique-boitier-de-pedalier");
        // F-R15-03: the file name keeps every letter, by the drawings' own table.
        assert_eq!(file_word("Łódź Ångström Ærø ½ ß"), "lodz-angstrom-aero-1-2-ss");
        assert_eq!(file_word("ªœ"), "aoe");
    }

    #[test]
    fn numbers_follow_studio() {
        assert_eq!(decimal(Lang::En, 12.0), "12");
        assert_eq!(decimal(Lang::En, 12.345), "12.35");
        assert_eq!(decimal(Lang::It, 1234.5), "1234,5");
        assert_eq!(number(Lang::It, &Value::Null), "—");
    }

    #[test]
    fn extra_member_labels_keep_unrelated_fallbacks() {
        assert_eq!(member_label(Lang::It, &FamilyTubes::of(&json!({"tandem_variant":"diamond"}), &Value::Null), "extra_tube_captain-bb"), "Movimento anteriore");
        assert_eq!(member_label(Lang::En, &Default::default(), "custom_id"), "custom_id");
        assert_eq!(member_label(Lang::En, &Default::default(), "extra_tube_custom-id"), "custom-id");
    }

    #[test]
    fn joint_sheet_prints_pair_lengths_with_locale_rounding() {
        let report = json!({"trunnions":[{
            "id":"shift", "hardware":{"style":"flats", "routing":"exposed"},
            "station_mm":112.47, "edges_mm":[-21.26, 13.0], "spacing_mm":4.24,
            "clearance":{"status":"contact", "side":"left", "obstacle":"frame",
            "contact":true, "gap_mm":-3.46, "lever_deg":10.25, "steering_deg":-2.}
        },{
            "id":"touching", "hardware":{"style":"flats", "routing":"exposed"},
            "station_mm":212., "edges_mm":[-0.0, -0.04], "spacing_mm":-0.04,
            "clearance":{"status":"contact", "side":"left", "obstacle":"frame",
                "contact":true, "gap_mm":-0.04, "lever_deg":10., "steering_deg":-2.}
        }]});
        let table = joint_table(Lang::It, &Default::default(), &report, "abcdef012345");
        let pages = bikecraft_sheet_pdf::table::pages(&table).unwrap();
        let svg = &pages[0].svg;
        for value in ["112,5 mm", "-21,3 mm", "13 mm", "4,2 mm", "-3,5 mm"] {
            assert!(svg.contains(value), "{value}: {svg}");
        }
        assert!(svg.contains("DX 0 mm / SX 0 mm"), "{svg}");
        assert!(!svg.contains("-0 mm"), "{svg}");
        assert!(table.notes.iter().any(|(warning, note)| *warning && note == "Luce minima 0 mm"));
    }

    /// #240: the printed plan lists the same pieces, sources, stock and offcuts
    /// as the CSV of the same plan, with the cuts in the same order.
    #[test]
    fn printed_plan_agrees_with_the_csv() {
        let engine = crate::engine::Engine::new().unwrap();
        let doc: Value = serde_json::from_str(include_str!("../../../../../tests/fixtures/core_contract/v1/road.json")).unwrap();
        let stock = json!({"kerf_mm": 2, "pieces": [{"spec": "ZONL12670", "length_mm": 670, "location": "wall"}]});
        let report = engine.query("frame.workshop", json!({"document": doc})).unwrap();
        let (plan, csv) = bikecraft_stock::plan("Road", &report["cutlist"]["members"], &stock).unwrap();
        let sheets = crate::sheet_pdf::workshop::cut_plan_sheets("Cut plan", "Kerf", &plan_columns(Lang::En), &plan_rows(Lang::En, &Default::default(), &plan));
        let svg: String = sheets.iter().map(|s| s.svg.as_str()).collect();
        let rows: Vec<Vec<&str>> = csv.lines().skip(1).map(|l| l.trim_matches('"').split("\",\"").collect()).collect();
        let pieces: Vec<_> = rows.iter().filter(|r| !r[1].is_empty()).collect();
        assert_eq!(pieces.len(), plan["pieces"].as_array().unwrap().len());
        for r in pieces {
            let source = if r[3] == "hand" { "In hand · wall" } else { "To buy" };
            for cell in [r[1], r[2], source] {
                assert!(svg.contains(&format!(">{cell}<")), "{cell} in the print");
            }
            // Stock and offcut: the CSV's two decimals, the print's mm text.
            for (i, n) in [(5, r[5]), (8, r[8])] {
                let mm = format!(">{} mm<", decimal(Lang::En, n.parse().unwrap()));
                assert!(svg.contains(&mm), "column {i}: {mm}");
            }
        }
        // The members without stock are rows of both.
        let unplanned = rows.iter().filter(|r| r[3] == "no_stock").count();
        assert!(unplanned > 0 && svg.matches(">No stock declared<").count() == unplanned);
    }

    /// #241: every label's 0° arrow carries the word the miter template prints
    /// at its seam origin (wrap x = 0) for the same tube end, in each language.
    #[test]
    fn tube_label_arrow_matches_the_template_seam() {
        let engine = crate::engine::Engine::new().unwrap();
        let doc: Value = serde_json::from_str(include_str!("../../../../../tests/fixtures/core_contract/v1/road.json")).unwrap();
        let report = engine.query("frame.workshop", json!({"document": doc})).unwrap();
        let members = &report["cutlist"]["members"];
        for (lang, code) in [(Lang::It, "it"), (Lang::En, "en"), (Lang::De, "de"), (Lang::Es, "es"), (Lang::Fr, "fr"), (Lang::Pt, "pt")] {
            let template = engine.query("frame.miter", json!({"document": doc, "joint": "top_head", "template_language": code})).unwrap();
            // The same TOP generator is labelled at both paper edges.
            let svg = template["template_svg"].as_str().unwrap();
            let seam = svg.split(r#"y="78" text-anchor="middle">"#).nth(1).and_then(|s| s.split('<').next()).unwrap();
            let word = lang.t("shop.labelSeam");
            assert_eq!(seam, format!("{word} 0°"), "{code}: the printed template marks the label's zero angle");
            let labels = tube_labels(lang, &Default::default(), members);
            let top = labels.iter().find(|l| l[1] == lang.t("miter.joint.top_head")).expect("a label on the top tube's head end");
            assert_eq!(top[0], member_label(lang, &Default::default(), "top_tube"));
            for paper in ["a4", "letter"] {
                let sheets = crate::sheet_pdf::workshop::label_sheets(paper, &format!("0° {word}"), &labels);
                let arrows: usize = sheets.iter().map(|s| s.svg.matches(&format!(">0° {word}<")).count()).sum();
                assert_eq!(arrows, labels.len(), "{code} {paper}: one arrow per label");
            }
        }
    }

    /// #294: no computed template means an inline error and no file.
    #[test]
    fn a_pack_with_no_computed_template_is_an_error() {
        let mut app =
            BikeCraftApp::new(&egui::Context::default(), crate::settings::Settings { lang: Lang::En, ..Default::default() }, false);
        let document: Value = serde_json::from_str(include_str!("../../../../../examples/albarda-m.json")).unwrap();
        assert!(app.load(document, None, "opened", true));
        app.open_command("miter_templates");
        app.form_action("pack");
        // Even a frame without explicit stays now offers their proxy wraps.
        // Isolate a single unavailable joint to exercise the empty pack.
        PACK.with_borrow_mut(|slot| {
            slot.as_mut().unwrap().joints = vec![("unknown".into(), "Unavailable".into())];
        });
        pack_step(&mut app, &egui::Context::default());
        assert_eq!(pack_progress(&app), None);
        let panel = app.panel().unwrap();
        assert_eq!(panel.draft.len(), app.form().unwrap().fields.len());
        assert_eq!(panel.error.as_deref(), Some(app.lang().t("miter.pack.none")));
        {
            use egui_kittest::kittest::Queryable;
            let message = app.lang().t("miter.pack.none");
            let mut h = egui_kittest::Harness::new_ui(|ui| crate::a11y::update(&mut app, ui.ctx()));
            h.run();
            h.get_by_role_and_label(egui::Role::Alert, message);
        }
        app.form_select("paper", "letter".into());
        assert!(app.panel().unwrap().error.is_none());
    }

    /// A curved bridge has a tangent wrap when the contact is continuous.
    #[test]
    fn curved_bridges_distinguish_tangent_wraps_from_an_incomplete_cut() {
        let report = json!({"source":{"path_kind":"arc"}, "status":"lateral_contact",
            "template_svg": "<svg/>", "target": {}});
        assert_eq!(miter_status_key("chain_bridge_drive", &report), "miter.status.curved");
        let incomplete = json!({"target":{"flange_sector":{"status":"outside_sector"}}, "template_svg": null});
        assert_eq!(miter_status_key("chain_bridge_drive", &incomplete), "miter.status.outsideSector");
    }
}
