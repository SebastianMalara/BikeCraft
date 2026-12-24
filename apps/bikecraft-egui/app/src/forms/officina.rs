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

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use serde_json::{json, Value};

use super::{format, no_instant, parse, Behaviour, Ctx, Field, Form, Kind, Outcome, Panel, TreeGroup, TreeRow, Unit};
use crate::app::BikeCraftApp;
use crate::export_job::Export;
use crate::form_ui::WINDOW_APPLY;
use crate::i18n::Lang;
use crate::sheet_pdf::{job::Job, table::Table};

mod inventory;

pub const PANELS: &[Panel] = &[
    Panel { cmd: "tube_stock", frame_lock: false, build: workshop, apply: |_| Ok(None), instant: no_instant, action: workshop_action },
    Panel { cmd: "cut_list", frame_lock: false, build: workshop, apply: |_| Ok(None), instant: no_instant, action: workshop_action },
    Panel { cmd: "miter_templates", frame_lock: false, build: miter, apply: |_| Ok(None), instant: miter_instant, action: miter_action },
    // Tubi › Officina › Miters (Progetto) opens the same window (the U3 leftover).
    Panel { cmd: "miters", frame_lock: false, build: miter, apply: |_| Ok(None), instant: miter_instant, action: miter_action },
    // Disegno › Esporta › Disegno lists the all-templates pack too (#294): its
    // command opens the same window, where the paper choice and the pack are.
    Panel { cmd: "export_miter_pack", frame_lock: false, build: miter, apply: |_| Ok(None), instant: miter_instant, action: miter_action },
    Panel { cmd: "cnc", frame_lock: false, build: cnc, apply: |_| Ok(None), instant: no_instant, action: cnc_action },
    Panel { cmd: "frame_bag", frame_lock: false, build: bag, apply: |_| Ok(None), instant: no_instant, action: bag_action },
];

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
                label: member_label(lang, id),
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

thread_local! {
    // Forms rebuild during layout and for dirty checks; one result per slot, keyed by
    // the document revision and the request, keeps them from rerunning the core.
    static REPORTS: RefCell<BTreeMap<&'static str, (String, Value, Report)>> = const { RefCell::new(BTreeMap::new()) };
}

/// `op` on the active document with `params` (every payload key but `document`).
fn cached(app: &BikeCraftApp, slot: &'static str, op: &str, params: &Value) -> Report {
    let revision = app.doc().history.revision();
    REPORTS.with_borrow_mut(|reports| {
        if let Some((rev, p, out)) = reports.get(slot) {
            if rev == revision && p == params {
                return out.clone();
            }
        }
        let mut payload = params.clone();
        payload["document"] = app.doc().document.clone();
        let out = app.engine.query(op, payload).map(Rc::new);
        reports.insert(slot, (revision.to_owned(), params.clone(), out.clone()));
        out
    })
}

fn array(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// JavaScript truthiness of a report value (`Boolean(x)`).
fn truthy(v: &Value) -> bool {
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

fn decimal(lang: Lang, n: f64) -> String {
    bikecraft_presentation::standard_dimensions::number(n, 2, lang.code())
}

/// `workshop.js: length`.
fn length(lang: Lang, v: &Value) -> String {
    if v.is_null() {
        "—".into()
    } else {
        format!("{} mm", number(lang, v))
    }
}

/// `workshop.js: range`.
fn range(lang: Lang, v: &Value) -> String {
    match v.as_array() {
        Some(values) => format!("{} mm", values.iter().map(|x| number(lang, x)).collect::<Vec<_>>().join("–")),
        None => "—".into(),
    }
}

/// A Studio message when the key exists, the fallback otherwise (`pointLabels[id] ? text(…) : id`).
fn label_or(lang: Lang, key: &str, fallback: &str) -> String {
    lang.find(key).filter(|text| !text.is_empty()).unwrap_or(fallback).to_string()
}

pub(crate) fn member_label(lang: Lang, id: &str) -> String {
    let full = label_or(lang, &format!("shop.memberLabels.{id}"), "");
    if !full.is_empty() {
        return full;
    }
    if let Some(slug) = id.strip_prefix("extra_tube_") {
        let label = label_or(lang, &format!("shop.memberLabels.{slug}"), "");
        if !label.is_empty() {
            return label;
        }
    }
    id.to_string()
}

/// Studio's `fileWord` (`i18n.js`): ASCII words joined by hyphens.
pub fn file_word(s: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in s.replace('ß', "ss").chars().flat_map(char::to_lowercase).map(fold) {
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

/// The letter a lowercase accented letter decomposes to (NFD without its marks).
fn fold(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' => 'i',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ō' | 'ő' => 'o',
        'ř' => 'r',
        'ś' | 'š' => 's',
        'ť' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        c => c,
    }
}

/// Studio's `fileName(id, values, extension)`.
pub fn file_name(lang: Lang, id: &str, values: &[(&str, &str)], extension: &str) -> String {
    let words: Vec<(&str, String)> = values.iter().map(|(k, v)| (*k, file_word(v))).collect();
    let pairs: Vec<(&str, &str)> = words.iter().map(|(k, v)| (*k, v.as_str())).collect();
    format!("{}.{extension}", file_word(&lang.f(id, &pairs)))
}

/// The typed text of a field of the open panel.
fn typed(app: &BikeCraftApp, key: &str) -> Option<String> {
    let form = app.form()?;
    let i = form.fields.iter().position(|f| f.key == key)?;
    app.panel()?.draft.get(i).map(|s| s.trim().to_string())
}

fn sel_of(app: &BikeCraftApp, key: &str) -> Option<String> {
    app.panel().and_then(|p| p.sel.get(key).cloned())
}

fn store(app: &mut BikeCraftApp, key: &str, value: impl Into<String>) {
    if let Some(p) = app.panel_mut() {
        p.sel.insert(key.into(), value.into());
    }
}

/// A new action replaces the message of the last one (Studio's status line).
fn clear_error(app: &mut BikeCraftApp) {
    if let Some(p) = app.panel_mut() {
        p.error = None;
    }
}

fn forget(app: &mut BikeCraftApp, keys: &[&str]) {
    if let Some(p) = app.panel_mut() {
        for k in keys {
            p.sel.remove(*k);
        }
    }
}

fn choices(lang: Lang, options: &[(&str, &str)]) -> Vec<(String, String)> {
    options.iter().map(|(v, k)| (v.to_string(), lang.t(k).to_string())).collect()
}

fn selector(key: &str, label: &str, options: Vec<(String, String)>, value: &str) -> Field {
    Field::new(key, label, Kind::Choice(options), value).behaviour(Behaviour::Selector)
}

fn button(key: &str, label: impl Into<String>) -> Field {
    Field::new(key, label, Kind::Button, "")
}

/// A heading whose hint carries a line of results (Studio's status paragraphs).
fn line(key: &str, label: impl Into<String>, text: impl Into<String>) -> Field {
    Field::new(key, label, Kind::Heading, "").hint(text)
}

/// Every file a P3 panel writes: (Studio's file name, bytes) for the button `key`
/// of the open panel, or `None` when that key is not an export. The panel's
/// action saves it with `io::export_file`; the tests compare it with Studio's.
pub fn export_bytes(app: &mut BikeCraftApp, key: &str) -> Result<Option<(String, Vec<u8>)>, String> {
    export(app, key)?.map(Export::into_bytes).transpose()
}

/// The file for the button `key`: bytes, or the encoder job (U5: the frame-bag
/// and joint sheet PDFs encode in the web build's export worker).
pub fn export(app: &mut BikeCraftApp, key: &str) -> Result<Option<Export>, String> {
    let out = export_member(app, key)?;
    Ok(out.map(|file| crate::family_files::identify(&app.doc().document, file)))
}

pub(crate) fn cut_diagnostic(lang: Lang, d: &Value) -> String {
    let member = member_label(lang, d["member"].as_str().unwrap_or_default());
    match d["code"].as_str() {
        Some("tube_intersection") => {
            return format!(
                "{} · {member} / {}",
                lang.t("run.tube_intersection"),
                member_label(lang, d["other"].as_str().unwrap_or_default())
            )
        }
        Some("stock_short") => return format!("{} · {member} · {} mm", lang.t("run.stock_short"), number(lang, &d["shortfall_mm"])),
        Some(code @ ("intersections_unchecked" | "rear_tire_overlap" | "front_clearance" | "rear_clearance" | "fender_tire_overlap")) => {
            return lang.t(&format!("run.{code}")).into()
        }
        Some("cut_incomplete") => {
            return format!("{} · {member} · {}", lang.t("run.cut_incomplete"), d["joint"].as_str().unwrap_or_default())
        }
        _ => (),
    }
    if d["code"] == "sockets_overlap" {
        return lang.f("shop.socketsOverlap", &[("member", &member), ("finished", &number(lang, &d["finished_mm"]))]);
    }
    let joint = lang.t(&format!("shop.jointLabels.{}", d["joint"].as_str().unwrap_or_default()));
    lang.f("shop.buttShort", &[("member", &member), ("joint", joint), ("short", &number(lang, &d["shortfall_mm"]))])
}

fn check_cut(app: &BikeCraftApp, key: &str) -> Result<(), String> {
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
            return Err(cut_diagnostic(app.lang(), d));
        }
    }
    Ok(())
}

fn export_member(app: &mut BikeCraftApp, key: &str) -> Result<Option<Export>, String> {
    let Some(cmd) = app.panel().map(|p| p.cmd) else { return Ok(None) };
    check_cut(app, key)?;
    let ready = |file: Option<(String, Vec<u8>)>| file.map(|(name, bytes)| Export::ready(name, bytes));
    match cmd {
        "cut_list" | "tube_stock" if key == "inventory.export" => inventory::export(app).map(Some),
        "cut_list" | "tube_stock" if key == "pdf" => joint_pdf(app).map(Some),
        "cut_list" | "tube_stock" if key == "tube_sheets" => Ok(Some(Export::encode("tube-shop-sheets.pdf", shop_sheets_job(app, None)))),
        "cut_list" | "tube_stock" => workshop_file(app, key),
        #[cfg(not(target_family = "wasm"))]
        "miter_templates" | "miters" | "export_miter_pack" if key == "pack" => pack_export_now(app).map(Some),
        "miter_templates" | "miters" | "export_miter_pack" => miter_file(app, key),
        "cnc" => cnc_file(app, key).map(ready),
        "frame_bag" => bag_file(app, key),
        _ => Ok(None),
    }
}

fn save(app: &mut BikeCraftApp, key: &str) -> Result<bool, String> {
    match export(app, key)? {
        Some(file) => {
            crate::export_job::save(app, file, None)?;
            Ok(true)
        }
        None => Ok(false),
    }
}

// ----- workshop: fixture and cut list (`workshop.js`) ---------------------------------------------

const ORIGINS: &[(&str, &str)] = &[("bb", "shop.bb"), ("rear_axle", "shop.rear")];

fn default_setup() -> Value {
    json!({"origin": "bb", "tilt_deg": 0, "head_lower_extension_mm": 0, "head_upper_extension_mm": 0})
}

/// The fixture setup last applied (Studio's form values at Calculate).
fn setup_of(sel: &BTreeMap<String, String>) -> Value {
    sel.get("setup").and_then(|s| serde_json::from_str(s).ok()).unwrap_or_else(default_setup)
}

/// `workshop.js: calculate`'s error mapping.
fn workshop_error(lang: Lang, e: &str) -> String {
    let key = match e {
        "Invalid fixture tilt, extension or support spacing" | "Invalid facing or reaming allowance" => "shop.invalidFixture",
        _ => "shop.failure",
    };
    lang.t(key).into()
}

fn workshop_view(app: &BikeCraftApp) -> &str {
    let Some(panel) = app.panel() else { return "fixture" };
    panel.sel.get("view").map(String::as_str).unwrap_or(if panel.cmd == "tube_stock" { "inventory" } else { "fixture" })
}

pub(crate) fn fixture_rows(lang: Lang, report: &Value) -> (Vec<String>, Vec<Vec<String>>) {
    let rows = array(&report["fixture"]["points"])
        .iter()
        .map(|p| {
            let id = p["id"].as_str().unwrap_or_default();
            let mut row = vec![label_or(lang, &format!("shop.pointLabels.{id}"), id)];
            row.extend(array(&p["point_mm"]).iter().map(|v| number(lang, v)));
            row
        })
        .collect();
    let columns = vec![lang.t("shop.reference").to_owned(), "X".into(), "Y".into(), "Z".into()];
    (columns, rows)
}

fn workshop(ctx: &Ctx) -> Form {
    let lang = ctx.lang;
    let view = workshop_view(ctx.app);
    let mut form = Form { window: true, transient_draft: view != "inventory", ..Default::default() };
    let setup = setup_of(ctx.sel);
    form.push(selector(
        "view",
        &ctx.t("shop.view"),
        choices(
            lang,
            &[
                ("fixture", "shop.fixture"),
                ("cutlist", "shop.cutlist"),
                ("joints", "joints.sheet"),
                ("inventory", "cmd.tube_stock"),
                ("stock", "shop.plan"),
                ("inspection", "group.collaudo"),
                ("tube_sheets", "shop.tubeSheets"),
            ],
        ),
        view,
    ));
    let report = cached(ctx.app, "workshop", "frame.workshop", &json!({"setup": setup}));
    if view == "inventory" {
        inventory::view(ctx, &mut form, report.as_deref().unwrap_or(&Value::Null));
        return form;
    }
    if view == "fixture" {
        form.diagram = Some("guide_fixture");
        form.heading(&ctx.t("shop.setup"));
        let origin = setup["origin"].as_str().unwrap_or("bb");
        form.push(Field::new("origin", ctx.t("shop.origin"), Kind::Choice(choices(lang, ORIGINS)), origin));
        let num = |key: &str, label: &str, unit: Unit, v: &Value| {
            Field::new(
                key,
                ctx.t(label),
                Kind::Number { unit, min: None, max: None },
                format(ctx.lang, ctx.units, unit, v.as_f64().unwrap_or(0.0)),
            )
        };
        form.push(num("tilt", "shop.tilt", Unit::Deg, &setup["tilt_deg"]).letter('A'));
        form.push(num("lower", "shop.lower", Unit::Mm, &setup["head_lower_extension_mm"]).letter('B'));
        form.push(num("upper", "shop.upper", Unit::Mm, &setup["head_upper_extension_mm"]).letter('C').hint(ctx.t("shop.setupHelp")));
        form.push(button("reset", ctx.t("shop.reset")));
        form.push(button(WINDOW_APPLY, ctx.t("shop.apply")));
    }
    let report = match report {
        Ok(r) => r,
        Err(e) => {
            form.notes.push(workshop_error(lang, &e));
            return form;
        }
    };
    if let Some(status) = ctx.sel.get("status") {
        form.notes.push(lang.t(status).into());
    }
    if view == "fixture" {
        form.push(line("fixture.title", ctx.t("shop.fixtureTitle"), ctx.t("shop.coordinates")));
        let (columns, rows) = fixture_rows(lang, &report);
        form.push(Field::new("fixture.points", ctx.t("shop.table"), Kind::Table { columns, rows }, ""));
        form.heading(&ctx.t("shop.angles"));
        for (i, s) in array(&report["fixture"]["settings"]).iter().enumerate() {
            let id = s["id"].as_str().unwrap_or_default();
            let unit = if s["unit"] == "deg" { "°" } else { " mm" };
            form.info(
                &format!("fixture.setting.{i}"),
                &label_or(lang, &format!("shop.settingLabels.{id}"), id),
                format!("{}{unit}", number(lang, &s["value"])),
            );
        }
        form.push(button("download", ctx.t("shop.downloadFixture")));
    } else if view == "inspection" {
        inspection_view(ctx, &mut form, &report);
    } else if view == "joints" {
        let (columns, rows, notes) = joint_sheet(lang, &report, ctx.app.doc().history.revision());
        form.push(Field::new("joints.rows", ctx.t("joints.sheet"), Kind::Table { columns, rows }, ""));
        form.notes.extend(notes.into_iter().map(|(warn, text)| if warn { format!("⚠ {text}") } else { text }));
        form.push(button("pdf", ctx.t("joints.pdf")));
    } else if view == "tube_sheets" {
        tube_sheets_view(ctx, &mut form, &report);
    } else if view == "stock" {
        stock_view(ctx, &mut form, &report);
    } else {
        // #245: facing and reaming stock, added to the head tube and BB shell cuts.
        form.heading(&ctx.t("shop.allowance"));
        form.diagram = Some("guide_cut");
        for (letter, (key, field, unit, _)) in ('A'..).zip(&SETUP_FIELDS[3..]) {
            let v = setup[*field].as_f64().unwrap_or(0.0);
            let field = Field::new(
                *key,
                ctx.t(&format!("shop.allow.{key}")),
                Kind::Number { unit: *unit, min: Some(0.0), max: Some(50.0) },
                format(ctx.lang, ctx.units, *unit, v),
            )
            .letter(letter);
            // The help sits under the last field: Apply moves to the window's footer.
            form.push(if *key == "bb_drive" { field.hint(ctx.t("shop.allowHelp")) } else { field });
        }
        form.push(button(WINDOW_APPLY, ctx.t("shop.apply")));
        form.push(line("cutlist.title", ctx.t("shop.cutlist"), ctx.t("shop.cutHelp")));
        let members = array(&report["cutlist"]["members"]);
        let rows = members
            .iter()
            .map(|m| {
                let id = m["id"].as_str().unwrap_or_default();
                let mut row = vec![member_label(lang, id)];
                let lengths = &m["lengths"];
                row.extend(
                    [
                        &m["center_to_center_mm"],
                        &m["developed_length_mm"],
                        &lengths["finished_mm"],
                        &lengths["cut_mm"],
                        &m["stock"]["length_mm"],
                    ]
                    .map(|v| number(lang, v)),
                );
                row
            })
            .collect();
        let columns =
            ["shop.tube", "shop.cc", "shop.developed", "shop.finishedLength", "shop.cutLength", "shop.stock"].map(|k| ctx.t(k)).to_vec();
        form.push(
            Field::new("cutlist.members", ctx.t("shop.tubeTable"), Kind::Table { columns, rows }, "").hint(ctx.t("shop.lengthsHelp")),
        );
        // #235: where a butted tube's thin middle reaches a joint, or sockets leave no tube.
        for d in array(&report["cutlist"]["diagnostics"]) {
            form.notes.push(format!("⚠ {}", cut_diagnostic(lang, d)));
        }
        // `render`: keep the inspected tube, else the down tube, else the first.
        let ids: Vec<&str> = members.iter().filter_map(|m| m["id"].as_str()).collect();
        let chosen = ctx.sel.get("member").map(String::as_str).filter(|id| ids.contains(id));
        let chosen = chosen.or_else(|| ids.iter().copied().find(|id| *id == "down_tube")).or_else(|| ids.first().copied());
        if let Some(id) = chosen {
            form.heading(&ctx.t("shop.detail"));
            let options = ids.iter().map(|id| (id.to_string(), member_label(lang, id))).collect();
            form.push(selector("member", &ctx.t("shop.member"), options, id));
            let row = members.iter().find(|m| m["id"] == id).expect("chosen member");
            for (i, (label, value)) in member_summary(lang, row).into_iter().enumerate() {
                form.info(&format!("member.{i}"), &label, value);
            }
            let role = bikecraft_core::member_mass::member_role_id(id);
            if bikecraft_core::member_mass::REPORT_ORDER.contains(&role) {
                match crate::forms::member_mass_door::report(ctx.app) {
                    Some(Ok(rep)) => {
                        if let Some(mrow) = crate::forms::member_mass_door::find_row(&rep, role) {
                            let val = match mrow["mass_g"].as_f64() {
                                Some(g) => format!(
                                    "{} · {}",
                                    lang.f("section.mass", &[("mass", &format!("{g:.1}"))]),
                                    mrow["basis"].as_str().unwrap_or_default()
                                ),
                                None => format!(
                                    "{} · {}",
                                    lang.t("section.materialUnknown"),
                                    mrow["unavailable_reason"].as_str().unwrap_or_default()
                                ),
                            };
                            form.info("member.mass", &ctx.t("strip.loads"), val);
                            if let Some(note) = crate::forms::member_mass_door::conflict_summary(&mrow["conflict"]) {
                                form.notes.push(format!("⚠ {note}"));
                            }
                        }
                    }
                    Some(Err(err)) => form.notes.push(err),
                    None => {
                        let status = crate::forms::member_mass_door::status();
                        crate::forms::componenti::deferred::waiting_form(
                            &mut form,
                            status,
                            ctx.t("parts.loading"),
                            ctx.t("parts.failed"),
                            ctx.t("parts.retry"),
                        );
                    }
                }
            }
        }
        form.push(button("download", ctx.t("shop.downloadCutlist")));
        // #241: a label per cut tube end, printed at 1:1 on a label sheet.
        let paper = ctx.sel.get("labels.paper").map_or("a4", String::as_str);
        let papers = choices(lang, &[("a4", "shop.labelPaper.a4"), ("letter", "shop.labelPaper.letter")]);
        form.push(selector("labels.paper", &ctx.t("shop.labelPaper"), papers, paper));
        form.push(button("labels", ctx.t("shop.printLabels")).hint(ctx.t("shop.labelsHelp")));
    }
    form
}

fn shop_sheets_job(app: &BikeCraftApp, preview: Option<String>) -> Job {
    Job::ShopSheets {
        date: print_date(),
        document: app.doc().document.clone(),
        catalog: json!({"tubes": app.engine.resources().tubes}),
        language: app.lang().code().into(),
        preview,
    }
}

fn tube_sheets_view(ctx: &Ctx, form: &mut Form, report: &Value) {
    let choices: Vec<_> = array(&report["cutlist"]["members"])
        .iter()
        .filter(|row| !array(&row["cuts"]).is_empty())
        .filter_map(|row| row["id"].as_str())
        .map(|id| (id.to_owned(), member_label(ctx.lang, id)))
        .collect();
    let selected = ctx.sel("member", "top_tube");
    let Some((id, _)) = choices.iter().find(|(id, _)| id == &selected).or_else(|| choices.first()) else {
        form.notes.push(ctx.t("miter.error.development"));
        return;
    };
    let id = id.clone();
    form.push(selector("member", &ctx.t("shop.member"), choices, &id));
    form.push(button("tube_sheets", ctx.t("shop.downloadTubeSheets")));
    let key = format!("tube-sheet:{}:{}:{id}", ctx.app.doc().history.revision(), ctx.lang.code());
    match crate::export_job::computed(&key, || shop_sheets_job(ctx.app, Some(id))) {
        Some(Ok(bytes)) => {
            if let Ok(svg) = String::from_utf8(bytes) {
                form.push(Field::new("tube_sheet", ctx.t("shop.tubeSheets"), Kind::Svg { svg, height: 480. }, ""));
            }
        }
        Some(Err(error)) => form.notes.push(error),
        None => form.notes.push(ctx.lang.f("export.worker.loading", &[("file", ctx.lang.t("shop.tubeSheets"))])),
    }
}

/// #240: one row per stock piece with its cuts and offcut (what the CSV and the
/// printed plan list).
fn plan_rows(lang: Lang, plan: &Value) -> Vec<Vec<String>> {
    crate::sheet_pdf::workshop::plan_rows(
        plan,
        |v| number(lang, v),
        |id| member_label(lang, id),
        |source| lang.t(&format!("shop.source.{source}")).into(),
    )
}

pub(crate) fn plan_columns(lang: Lang) -> Vec<String> {
    ["shop.piece", "shop.spec", "shop.sourceCol", "shop.stock", "shop.cuts", "shop.offcut"].map(|k| lang.t(k).to_string()).to_vec()
}

/// #240: the plan of the stock in hand `stock` (`{"kerf_mm", "hand": [[spec,
/// text]]}`, as typed) for the report's cut list: `{"plan", "csv"}` from the
/// export worker (at once on native), `None` while it runs.
fn stock_plan(app: &BikeCraftApp, report: &Value, stock: &Value) -> Option<Result<Value, String>> {
    let request = json!({
        "project": report["project"], "members": report["cutlist"]["members"],
        "kerf_mm": stock.get("kerf_mm").unwrap_or(&json!(2.5)), "hand": stock["hand"],
        "unit_mm": app.settings.units.parse(1.0), "inventory": stock["inventory"],
    });
    let result = crate::export_job::computed(&request.to_string(), || Job::StockPlan { request });
    result.map(|r| r.and_then(|bytes| serde_json::from_slice(&bytes).map_err(|e| e.to_string())))
}

/// #240: the stock the fields show (the one last tried, as typed, else the
/// one last accepted) and the plan shown: the tried one once the worker
/// accepts it, else the last accepted one, with a note while the worker runs
/// or when it refused the pieces.
fn shown_plan(app: &BikeCraftApp, sel: &BTreeMap<String, String>, report: &Value) -> (Value, Option<Value>, Option<&'static str>) {
    let get = |k: &str| sel.get(k).and_then(|s| serde_json::from_str::<Value>(s).ok());
    let mut stock = get("stock").unwrap_or_default();
    let mut note = None;
    if stock["hand"].is_null() {
        match inventory::read(app) {
            Ok(rows) => stock["inventory"] = json!(rows),
            Err(_) => note = Some("inventory.storage"),
        }
    }
    if let Some(tried) = get("stock_try") {
        let note = match stock_plan(app, report, &tried) {
            Some(Ok(plan)) => return (tried, Some(plan), None),
            Some(Err(_)) => Some("shop.invalidStock"),
            None => Some("shop.planPending"),
        };
        return match stock_plan(app, report, &stock) {
            Some(Ok(plan)) => (tried, Some(plan), note),
            _ => (tried, None, note),
        };
    }
    match stock_plan(app, report, &stock) {
        Some(Ok(plan)) => (stock, Some(plan), note),
        Some(Err(_)) => (stock, None, Some("shop.invalidStock")),
        None => (stock, None, Some("shop.planPending")),
    }
}

fn stock_view(ctx: &Ctx, form: &mut Form, report: &Value) {
    let lang = ctx.lang;
    let (stock, result, note) = shown_plan(ctx.app, ctx.sel, report);
    form.notes.extend(note.map(|n| ctx.t(n)));
    let Some(result) = result else { return };
    let plan = &result["plan"];
    inventory::comparison(ctx, form, &result);
    let hand = stock.get("hand").unwrap_or(&result["hand"]);
    form.heading(&ctx.t("shop.inHand"));
    for (i, spec) in array(&plan["specs"]).iter().filter_map(Value::as_str).enumerate() {
        let text = array(hand).iter().find(|p| p[0] == spec).and_then(|p| p[1].as_str()).unwrap_or_default();
        form.push(Field::new(format!("hand.{i}"), spec, Kind::Text, text));
    }
    let kerf = stock["kerf_mm"].as_f64().or(plan["kerf_mm"].as_f64()).unwrap_or(2.5);
    let kerf = format(ctx.lang, ctx.units, Unit::Mm, kerf);
    form.push(
        Field::new("kerf", ctx.t("shop.kerf"), Kind::Number { unit: Unit::Mm, min: Some(0.0), max: Some(10.0) }, kerf)
            .hint(ctx.t("shop.inHandHelp")),
    );
    form.push(button(WINDOW_APPLY, ctx.t("shop.apply")));
    let rows = plan_rows(lang, plan);
    form.push(
        Field::new("stock.pieces", ctx.t("shop.plan"), Kind::Table { columns: plan_columns(lang), rows }, "").hint(ctx.t("shop.planHelp")),
    );
    form.push(button("download", ctx.t("shop.downloadPlan")));
    form.push(button("print", ctx.t("shop.printPlan")));
}

/// #240: the stock in hand typed in the window: the text per specification
/// (the export worker reads the pieces) and the saw kerf.
fn typed_stock(app: &mut BikeCraftApp) -> Result<Value, String> {
    let lang = app.lang();
    let invalid = || lang.t("shop.invalidStock").to_string();
    let form = app.form().ok_or_else(invalid)?;
    let panel = app.panel().ok_or_else(invalid)?;
    let unit_mm = app.settings.units.parse(1.0);
    let mut total = 0;
    let mut hand = Vec::new();
    for (field, text) in form.fields.iter().zip(&panel.draft).filter(|(field, _)| field.key.starts_with("hand.")) {
        let text = text.trim();
        let Some(qty) = bikecraft_stock::typed_quantity(&field.label, text, unit_mm).filter(|qty| total + qty <= 500) else {
            let message = format!("{}\n{}", field.label, invalid());
            return Err(app.invalid_panel_field(&field.key, message));
        };
        total += qty;
        hand.push([field.label.clone(), text.to_owned()]);
    }
    let kerf = typed(app, "kerf")
        .and_then(|t| parse(app.settings.units, Unit::Mm, &t))
        .filter(|value| (0.0..=10.0).contains(value))
        .ok_or_else(|| app.invalid_panel_field("kerf", invalid()))?;
    Ok(json!({"kerf_mm": kerf, "hand": hand}))
}

/// #241: one label per cut tube end: tube, end (its joint), side and cut length.
pub(crate) fn tube_labels(lang: Lang, members: &Value) -> Vec<[String; 4]> {
    let mut out = Vec::new();
    for m in array(members) {
        let id = m["id"].as_str().unwrap_or_default();
        let side = ["left", "drive"].into_iter().find(|s| id.ends_with(&format!("_{s}")));
        let side = side.map_or(String::new(), |s| lang.t(&format!("rear.sides.{s}")).to_string());
        let cut = if m["lengths"]["cut_mm"].is_null() { &m["developed_length_mm"] } else { &m["lengths"]["cut_mm"] };
        for joint in array(&m["cuts"]).iter().filter_map(|c| c["joint"].as_str()) {
            let end = label_or(lang, &format!("miter.joint.{joint}"), joint);
            out.push([member_label(lang, id), end, side.clone(), format!("{}: {}", lang.t("shop.cutLength"), length(lang, cut))]);
        }
    }
    out
}

/// #242: the finished-frame readings of every record, as the workshop CSV lists them.
fn inspection_view(ctx: &Ctx, form: &mut Form, report: &Value) {
    let lang = ctx.lang;
    let mut rows = Vec::new();
    for record in array(&report["inspection"]["records"]) {
        let name = format!("{} · {}", record["id"].as_str().unwrap_or_default(), record["measured_on"].as_str().unwrap_or("—"));
        for r in array(&record["readings"]) {
            let unit = if r["unit"] == "deg" { "°" } else { " mm" };
            let value = |key: &str| format!("{}{unit}", number(lang, &r[key]));
            let sign = if r["deviation"].as_f64().is_some_and(|d| d > 0.) { "+" } else { "" };
            rows.push(vec![
                name.clone(),
                ctx.t(&format!("inspection.reading.{}", r["id"].as_str().unwrap_or_default())),
                value("design"),
                value("measured"),
                format!("{sign}{}", value("deviation")),
                format!("±{}", value("tolerance")),
                ctx.t(if r["within"] == true { "p4.pass" } else { "p4.fail" }),
            ]);
        }
    }
    let columns = ["inspection.record", "p4.measure", "inspection.design", "inspection.measured", "inspection.deviation"]
        .into_iter()
        .chain(["inspection.tolerance", "p4.status"])
        .map(|key| ctx.t(key))
        .collect();
    form.push(Field::new("inspection.rows", ctx.t("group.collaudo"), Kind::Table { columns, rows }, ""));
    form.notes.push(ctx.t("inspection.datum"));
    form.push(button("download", ctx.t("inspection.download")));
}

type Notes = Vec<(bool, String)>;

/// #236: the joint sheet of a `frame.workshop` report, as the panel and its PDF
/// show it: columns, one row per joint, then notes (`true` for a material
/// diagnostic, `false` for a fabrication note, jig note or the guidance line).
pub(crate) fn joint_sheet(lang: Lang, report: &Value, revision: &str) -> (Vec<String>, Vec<Vec<String>>, Notes) {
    let t = |k: &str| lang.t(k).to_string();
    let joints = array(&report["joints"]["joints"]);
    let rows = joints
        .iter()
        .map(|j| {
            let p = &j["parameters"];
            let mut row = vec![
                joint_name(lang, j["id"].as_str().unwrap_or_default()),
                j["method"].as_str().map_or_else(|| t("joints.unset"), |m| t(&format!("joints.method.{m}"))),
            ];
            // Gap (or bondline), fillet radius, socket depth (or overlap).
            for keys in [["gap_mm", "adhesive_gap_mm"], ["fillet_radius_mm"; 2], ["socket_depth_mm", "overlap_mm"]] {
                row.push(length(lang, keys.iter().map(|k| &p[*k]["value"]).find(|v| !v.is_null()).unwrap_or(&Value::Null)));
            }
            row.push(p["filler_alloy"]["value"].as_str().unwrap_or("—").into());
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
        notes.push((true, format!("{} · {feature} · Rev {:.10}", t("features.preset.down-tube-shifters"), revision)));
        notes.push((true, t("pair.noDrill")));
        notes.push((
            true,
            format!(
                "{} {} · {} · R {} / L {}",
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
            .collect::<Vec<_>>()
            .join(" / ");
        notes.push((false, format!("{} · {links} → BB", key(&hw["routing"]))));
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
    notes.extend(joint_findings(lang, report));
    (columns, rows, notes)
}

fn joint_name(lang: Lang, id: &str) -> String {
    match id.strip_prefix("extra:").and_then(|r| r.rsplit_once(':')) {
        Some((tube, end)) => format!("{tube} · {}", lang.t(&format!("cables.guide.{end}"))),
        None => lang.t(&format!("miter.joint.{id}")).to_string(),
    }
}

/// The joint sheet's material diagnostics (`true`) and fabrication notes, also
/// listed by Project checks.
fn joint_findings(lang: Lang, report: &Value) -> Notes {
    let mut out = Vec::new();
    for j in array(&report["joints"]["joints"]) {
        out.extend(array(&j["diagnostics"]).iter().map(|d| (true, d["message"].as_str().unwrap_or_default().to_string())));
        for conflict in array(&j["material_conflicts"]) {
            if let Some(note) = crate::forms::member_mass_door::conflict_summary(conflict) {
                let member = conflict["member"].as_str().unwrap_or_default();
                out.push((true, format!("{member}: {note}")));
            }
        }
        let joint = joint_name(lang, j["id"].as_str().unwrap_or_default());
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
        Some(Ok(report)) => joint_findings(app.lang(), &report),
        _ => Vec::new(),
    }
}

/// `workshop.js: showMember`.
fn member_summary(lang: Lang, row: &Value) -> Vec<(String, String)> {
    let t = |k: &str| lang.t(k).to_string();
    let stock = &row["stock"];
    let basis = row["basis"].as_str().unwrap_or_default();
    let text_or_dash = |v: &Value| v.as_str().map_or("—".to_string(), str::to_string);
    let reversed = match stock["reversed"].as_bool() {
        None => "—".into(),
        Some(true) => t("shop.label4"),
        Some(false) => t("shop.label5"),
    };
    let mut out = vec![
        (t("shop.label0"), label_or(lang, &format!("shop.basisLabels.{basis}"), basis)),
        (t("shop.label1"), text_or_dash(&stock["code"])),
        (t("shop.label2"), text_or_dash(&stock["source"])),
        (t("shop.label3"), reversed),
        (t("shop.label6"), length(lang, &stock["trim_start_mm"])),
        (t("shop.label7"), length(lang, &stock["trim_end_mm"])),
    ];
    for cut in array(&row["cuts"]) {
        let joint = cut["joint"].as_str().unwrap_or_default();
        let name = match joint.strip_prefix("extra:") {
            Some(rest) => t(&format!("cables.guide.{}", rest.split(':').nth(1).unwrap_or_default())),
            None => t(&format!("shop.jointLabels.{joint}")),
        };
        let flange = format!("shop.flangeLabels.{}", cut["flange_status"].as_str().unwrap_or_default());
        let status = if lang.find(&flange).is_some() && cut["flange_status"].is_string() {
            t(&flange)
        } else {
            t(&format!("shop.statusLabels.{}", cut["status"].as_str().unwrap_or_default()))
        };
        out.push((name, status));
        if truthy(&cut["outer_depth_mm"]) {
            out.push((t("shop.label8"), range(lang, &cut["outer_depth_mm"])));
        }
        if truthy(&cut["inner_depth_mm"]) {
            out.push((t("shop.label9"), range(lang, &cut["inner_depth_mm"])));
        }
        // #235: the joint method's cut and the socket depth or overlap it adds.
        if let Some(method) = cut["method"].as_str() {
            let mut text = format!(
                "{} · {}",
                t(&format!("joints.method.{method}")),
                t(&format!("miter.cut.{}", cut["kind"].as_str().unwrap_or("miter")))
            );
            if let Some(kind) = cut["depth_kind"].as_str() {
                let key = if kind == "overlap" { "joints.short.overlap_mm" } else { "joints.short.socket_depth_mm" };
                text = format!("{text} · {} {}", t(key), length(lang, &cut["depth_mm"]));
            }
            out.push((t("miter.cut.title"), text));
        }
    }
    let lengths = &row["lengths"];
    if truthy(lengths) {
        out.push((t("shop.finishedLength"), length(lang, &lengths["finished_mm"])));
        if lengths["rough_cut_mm"].is_number() {
            out.push((t("shop.roughCut"), length(lang, &lengths["rough_cut_mm"])));
            out.push((t("shop.tipToTip"), length(lang, &lengths["cut_mm"])));
        } else {
            out.push((t("shop.cutLength"), length(lang, &lengths["cut_mm"])));
        }
    }
    if let [a, b] = array(&lengths["allowance_mm"]) {
        out.push((t("shop.allowance"), format!("{} + {} mm", number(lang, a), number(lang, b))));
    }
    let finished = &row["finished"];
    if truthy(finished) {
        out.push((t("shop.label10"), range(lang, &finished["pointwise_span_mm"])));
        out.push((t("shop.label11"), length(lang, &finished["axial_envelope_mm"])));
    }
    if let [top, bottom] = array(&row["outer_edges_mm"]) {
        out.push((t("shop.label12"), length(lang, top)));
        out.push((t("shop.label13"), length(lang, bottom)));
    } else {
        let developed = row["developed_length_mm"].as_f64().unwrap_or(0.0);
        let cc = row["center_to_center_mm"].as_f64().unwrap_or(0.0);
        let curved = basis == "declared_path" && developed - cc > 1e-6;
        let id = row["id"].as_str().unwrap_or_default();
        let key = if curved && array(&row["cuts"]).len() == 2 {
            if id.ends_with("_bridge") {
                "shop.label15"
            } else {
                "shop.label16"
            }
        } else {
            "shop.label17"
        };
        out.push((t("shop.label14"), t(key)));
    }
    out
}

/// The setup typed in the window over the last one applied, range-checked as
/// Studio's inputs (tilt ±45°, extensions ±100 mm; #245 allowances 0–50 mm). A
/// view shows only some of these fields; the others keep their applied values.
fn typed_setup(app: &mut BikeCraftApp) -> Result<Value, String> {
    let lang = app.lang();
    let units = app.settings.units;
    let invalid = || lang.t("shop.invalidFixture").to_string();
    let mut setup = setup_of(&app.panel().map(|p| p.sel.clone()).unwrap_or_default());
    for (key, field, unit, [min, max]) in SETUP_FIELDS {
        if let Some(text) = typed(app, key) {
            let v =
                parse(units, *unit, &text).filter(|v| (*min..=*max).contains(v)).ok_or_else(|| app.invalid_panel_field(key, invalid()))?;
            setup[*field] = json!(v);
        }
    }
    if let Some(origin) = typed(app, "origin").filter(|o| ORIGINS.iter().any(|(v, _)| v == o)) {
        setup["origin"] = json!(origin);
    }
    Ok(setup)
}

/// (field key, setup key, unit, range) of the typed setup.
const SETUP_FIELDS: &[(&str, &str, Unit, [f64; 2])] = &[
    ("tilt", "tilt_deg", Unit::Deg, [-45.0, 45.0]),
    ("lower", "head_lower_extension_mm", Unit::Mm, [-100.0, 100.0]),
    ("upper", "head_upper_extension_mm", Unit::Mm, [-100.0, 100.0]),
    ("head_top", "head_top_allowance_mm", Unit::Mm, [0.0, 50.0]),
    ("head_bottom", "head_bottom_allowance_mm", Unit::Mm, [0.0, 50.0]),
    ("bb_left", "bb_left_allowance_mm", Unit::Mm, [0.0, 50.0]),
    ("bb_drive", "bb_drive_allowance_mm", Unit::Mm, [0.0, 50.0]),
];

fn workshop_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    clear_error(app);
    if workshop_view(app) == "inventory" && key != "inventory.export" {
        return inventory::action(app, key);
    }
    if key == "parts.retry" {
        crate::forms::member_mass_door::retry();
        return Ok(None);
    }
    let lang = app.lang();
    match key {
        WINDOW_APPLY => {
            let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
            if sel.get("view").is_some_and(|v| v == "stock") {
                // Pieces the worker refuses keep the last plan; on the web the
                // answer comes later, and the view shows the tried stock once accepted.
                let stock = typed_stock(app)?;
                let report =
                    cached(app, "workshop", "frame.workshop", &json!({"setup": setup_of(&sel)})).map_err(|e| workshop_error(lang, &e))?;
                match stock_plan(app, &report, &stock) {
                    Some(Err(_)) => return Err(lang.t("shop.invalidStock").into()),
                    Some(Ok(_)) => {
                        store(app, "stock", stock.to_string());
                        forget(app, &["stock_try"]);
                    }
                    // The view's note tells whether the worker took it.
                    None => {
                        if let Some(previous) = sel.get("stock_try") {
                            if serde_json::from_str(previous)
                                .ok()
                                .is_some_and(|value| matches!(stock_plan(app, &report, &value), Some(Ok(_))))
                            {
                                store(app, "stock", previous.clone());
                            }
                        }
                        store(app, "stock_try", stock.to_string());
                        forget(app, &["status"]);
                        app.reset_draft();
                        return Ok(None);
                    }
                }
            } else {
                // A setup the core refuses keeps the last report, as Studio does.
                let setup = typed_setup(app)?;
                cached(app, "workshop", "frame.workshop", &json!({"setup": setup})).map_err(|e| workshop_error(lang, &e))?;
                store(app, "setup", setup.to_string());
            }
            store(app, "status", "shop.updated");
            app.reset_draft();
        }
        "reset" => {
            forget(app, &["setup", "stock", "stock_try", "status"]);
            app.reset_draft();
        }
        _ => {
            save(app, key)?;
        }
    }
    Ok(None)
}

/// #236: the joint sheet PDF, encoded like the other sheets (the export worker on the web).
fn joint_pdf(app: &BikeCraftApp) -> Result<Export, String> {
    let lang = app.lang();
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    let report = cached(app, "workshop", "frame.workshop", &json!({"setup": setup_of(&sel)})).map_err(|e| workshop_error(lang, &e))?;
    let table = joint_table(lang, &report, app.doc().history.revision());
    Ok(Export::encode(file_name(lang, "file.jointSheet", &[], "pdf"), Job::Table { table }))
}

pub(crate) fn joint_table(lang: Lang, report: &Value, revision: &str) -> Table {
    let title = format!("{} · {}", report["project"].as_str().unwrap_or_default(), lang.t("joints.sheet"));
    let (columns, rows, notes) = joint_sheet(lang, report, revision);
    Table { title, columns, widths: vec![40., 30., 28., 20., 30., 32.], rows, notes }
}

fn workshop_file(app: &mut BikeCraftApp, key: &str) -> Result<Option<Export>, String> {
    if !["download", "print", "labels"].contains(&key) {
        return Ok(None);
    }
    let lang = app.lang();
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    let report = cached(app, "workshop", "frame.workshop", &json!({"setup": setup_of(&sel)})).map_err(|e| workshop_error(lang, &e))?;
    if key == "labels" {
        let paper = sel.get("labels.paper").map_or("a4", String::as_str).into();
        let seam = format!("0° {}", lang.t("shop.labelSeam"));
        let job = Job::Labels { paper, seam, labels: tube_labels(lang, &report["cutlist"]["members"]) };
        return Ok(Some(Export::encode(file_name(lang, "file.tubeLabels", &[], "pdf"), job)));
    }
    let shown = (sel.get("view").is_some_and(|v| v == "stock")).then(|| shown_plan(app, &sel, &report).1);
    let result = match shown {
        Some(Some(result)) => result,
        Some(None) => return Err(lang.t("shop.planPending").into()),
        None => Value::Null,
    };
    if key == "print" {
        let plan = &result["plan"];
        let title = format!("{} · {}", lang.t("shop.plan"), report["project"].as_str().unwrap_or_default());
        let kerf = format!("{}: {}", lang.t("shop.kerf"), length(lang, &plan["kerf_mm"]));
        let job = Job::CutPlan { title, kerf, header: plan_columns(lang), rows: plan_rows(lang, plan) };
        return Ok(Some(Export::encode(file_name(lang, "file.stockPlan", &[], "pdf"), job)));
    }
    // `workshop.js`: the button exports the view on screen.
    let (csv, id) = match sel.get("view").map(String::as_str) {
        Some("cutlist") => (&report["cutlist_csv"], "file.cutlist"),
        Some("stock") => (&result["csv"], "file.stockPlan"),
        Some("inspection") => (&report["inspection_csv"], "file.inspection"),
        _ => (&report["fixture_csv"], "file.fixture"),
    };
    Ok(Some(Export::ready(file_name(lang, id, &[], "csv"), csv.as_str().unwrap_or_default().as_bytes().to_vec())))
}

// ----- miter templates (`studio.js`, the miter dialog) ------------------------------------------

const MAIN_JOINTS: &[&str] = &["seat_bb", "top_head", "top_seat", "down_head", "down_bb", "down_bb_seat"];
const STAY_JOINTS: &[&str] = &["seat_left_seat", "seat_drive_seat", "chain_left_bb", "chain_drive_bb"];
const DROPOUT_JOINTS: &[&str] = &["seat_left_dropout", "seat_drive_dropout", "chain_left_dropout", "chain_drive_dropout"];
const BRIDGE_JOINTS: &[(&str, &str)] = &[
    ("chain_bridge_drive", "chain_bridge"),
    ("chain_bridge_left", "chain_bridge"),
    ("seat_bridge_drive", "seat_bridge"),
    ("seat_bridge_left", "seat_bridge"),
];
const FORMATS: &[(&str, &str)] = &[("svg", "miter.export.svg"), ("pdf", "miter.export.pdf"), ("dxf", "miter.export.dxf")];
const PAPERS: &[&str] = &["a4", "a3", "letter"];

/// Every joint in the project, including disabled choices and proxy stays.
pub fn miter_joints(app: &BikeCraftApp) -> Vec<(String, String)> {
    scene_joints(app.lang(), &app.doc().drawing.scene, &app.doc().document)
}

pub(crate) fn scene_joints(lang: Lang, scene: &Value, document: &Value) -> Vec<(String, String)> {
    joint_choices(lang, scene, document, true)
}

fn joint_choices(lang: Lang, scene: &Value, document: &Value, show_stock: bool) -> Vec<(String, String)> {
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
            let name = if id == "stoker-seat" { stoker } else { id };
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
        let tube = pack_tube_label(lang, host, "");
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
        out.push((format!("gusset:{id}"), lang.f("miter.gusset.joint", &[("id", id)])));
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

fn dropout_role(id: &str) -> &str {
    id.strip_suffix("_dropout").unwrap_or(id)
}

/// A dropout joint is offered with a flange on its stay or a hood envelope on its side.
fn dropout_offered(rear: &Value, id: &str) -> bool {
    let role = dropout_role(id);
    let side = if role.ends_with("_left") { "left" } else { "drive" };
    truthy(&rear["stays"][role]["dropout_flange"]) || truthy(&rear["dropouts"]["hood_envelopes"][side])
}

fn bridge_segment<'a>(rear: &'a Value, bridge: &str) -> Option<&'a Value> {
    rear["bridges"][bridge]["segments"].get(0).filter(|s| truthy(s))
}

fn is_bridge(id: &str) -> bool {
    BRIDGE_JOINTS.iter().any(|(j, _)| *j == id)
}

fn is_rear(id: &str) -> bool {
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
fn template_report(app: &BikeCraftApp, slot: &'static str, params: &Value, document: &Value) -> Option<Report> {
    let revision = app.doc().history.revision();
    REPORTS.with_borrow_mut(|reports| {
        if let Some((rev, p, report)) = reports.get(slot) {
            if rev == revision && p == params {
                return Some(report.clone());
            }
        }
        let result = template_study(app, slot, params, document, revision)?.map(Rc::new);
        reports.insert(slot, (revision.to_string(), params.clone(), result.clone()));
        Some(result)
    })
}

/// The joint shown: the chosen one while offered, else the first offered.
fn miter_joint(app: &BikeCraftApp, sel: &BTreeMap<String, String>) -> Option<(String, Vec<(String, String)>)> {
    let joints = miter_joints(app);
    let chosen = sel.get("joint").filter(|j| joints.iter().any(|(id, _)| id == *j)).cloned();
    let joint = chosen.or_else(|| joints.first().map(|(id, _)| id.clone()))?;
    Some((joint, joints))
}

/// The project's head-tube diameters (`effective_geometry.head_od`, `head_upper_od ?? head_od`).
fn head_diameters(scene: &Value) -> [f64; 2] {
    let g = &scene["effective_geometry"];
    let lower = g["head_od"].as_f64().unwrap_or(f64::NAN);
    [lower, g["head_upper_od"].as_f64().unwrap_or(lower)]
}

/// The request last calculated (Studio's `currentMiterPayload` without the document).
fn miter_request(sel: &BTreeMap<String, String>, joint: &str) -> Option<Value> {
    sel.get("computed").and_then(|s| serde_json::from_str::<Value>(s).ok()).filter(|p| p["joint"] == joint)
}

/// The miter report of the last calculation, when it is for the joint shown.
fn miter_report(app: &BikeCraftApp, sel: &BTreeMap<String, String>) -> Option<(Value, Report)> {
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

/// Height of the template previews, in points.
const PREVIEW_HEIGHT: f32 = 220.0;

/// The template as a read-only preview (`Kind::Svg`), when there is one.
fn push_preview(form: &mut Form, label: String, svg: Option<String>) {
    if let Some(svg) = svg {
        form.push(Field::new("template", label, Kind::Svg { svg, height: PREVIEW_HEIGHT }, ""));
    }
}

/// Studio's mapping of the core's miter errors.
fn miter_error(lang: Lang, e: &str) -> String {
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

/// The miter window: the joint's template, then the all-templates pack of #294.
/// `export_miter_pack` lands pack-first with the single-joint study folded (MUST 6).
fn miter(ctx: &Ctx) -> Form {
    let pack_first = ctx.app.panel().is_some_and(|p| p.cmd == "export_miter_pack");
    let mut form =
        if !pack_first || ctx.sel.contains_key("study_open") { miter_body(ctx) } else { Form { window: true, ..Default::default() } };
    if form.field("paper").is_none() {
        form.push(paper_selector(ctx));
    }
    push_pack(ctx, &mut form);
    super::diagram::tubes_decorate(ctx.app, "miter", &mut form);
    form
}

fn paper_wrap(lang: Lang, nominal: &Value) -> String {
    let Some(mm) = nominal.as_f64() else { return "—".into() };
    let paper = bikecraft_presentation::standard_dimensions::number(bikecraft_core::bench::paper_wrap_mm(mm), 1, lang.code());
    lang.f("miter.paperWrap", &[("paper", &paper), ("nominal", &number(lang, nominal))])
}

fn miter_body(ctx: &Ctx) -> Form {
    let lang = ctx.lang;
    let app = ctx.app;
    let scene = ctx.scene();
    let mut form = Form { window: true, ..Default::default() };
    let Some((joint, joints)) = miter_joint(app, ctx.sel) else {
        form.notes.push(ctx.t("miter.error.development"));
        return form;
    };
    form.diagram = Some(if joint.starts_with("drill:") || joint.starts_with("gusset:") { "miter_joint-wrap" } else { "miter_joint" });
    let rear = &scene["rear_triangle"];
    let ids: Vec<_> = joints.iter().map(|(id, _)| id).filter(|id| !id.starts_with("drill:") && !id.starts_with("gusset:")).collect();
    let menu = template_report(app, "joint_menu", &json!({"joints":ids}), &app.doc().document);
    let help = if joint.starts_with("drill:") { "miter.drill.align" } else { "miter.help" };
    let mut field = selector("joint", &ctx.t("miter.joint"), joints, &joint).hint(ctx.t(help)).letter('T');
    match menu {
        Some(Ok(errors)) => {
            for (id, error) in errors.as_object().into_iter().flatten() {
                let reason = error.as_str().map_or_else(|| ctx.t(miter_status_key(id, error)), |e| miter_error(lang, e));
                field.unavailable.insert(id.clone(), reason);
            }
        }
        Some(Err(message)) => form.notes.push(message),
        None => field.hint = Some(ctx.t("miter.status.calculating")),
    }
    let unavailable = field.unavailable.get(&joint).cloned();
    form.push(field);
    if joint == "down_bb_seat" {
        // #295: the down tube clears the seat tube, so fit the seat tube first.
        form.notes.push(ctx.t("miter.hint.down_bb_seat"));
    }
    if !truthy(rear) && is_rear(&joint) {
        form.notes.push(ctx.t("miter.proxy"));
    } else if truthy(rear) && !is_bridge(&joint) && DROPOUT_JOINTS.iter().any(|id| !dropout_offered(rear, id)) {
        form.notes.push(ctx.t("miter.hoodHint"));
    }
    if truthy(rear) && joint.ends_with("_dropout") {
        // `syncMiterBuild`: the hood note follows the flange and its wall.
        let flange = &rear["stays"][dropout_role(&joint)]["dropout_flange"];
        let key = if !truthy(flange) {
            "miter.hood.cylinder"
        } else if flange["wall_mm"].is_null() {
            "miter.hood.thickness"
        } else {
            "miter.hood.sector"
        };
        form.notes.push(ctx.t(key));
    }
    if joint.ends_with("_head") {
        let on = ctx.sel.get("head_override").is_some_and(|v| v == "true");
        form.heading(&ctx.t("miter.head.options"));
        form.push(Field::new("head_override", ctx.t("miter.head.override"), Kind::Check, on.to_string()).behaviour(Behaviour::Instant));
        let typed: Option<[f64; 2]> = ctx.sel.get("head_diameters").and_then(|d| serde_json::from_str(d).ok());
        let [lower, upper] = typed.filter(|_| on).unwrap_or_else(|| head_diameters(scene));
        let mm = |key: &str, label: &str, v: f64| {
            Field::new(key, ctx.t(label), Kind::Number { unit: Unit::Mm, min: None, max: None }, format(ctx.lang, ctx.units, Unit::Mm, v))
                .enabled(on)
        };
        form.push(mm("head_lower", "miter.head.lower", lower).letter('A'));
        form.push(mm("head_upper", "miter.head.upper", upper).hint(ctx.t("miter.head.optionsHelp")).letter('B'));
    }
    let compute = button("compute", ctx.t("miter.compute.template"));
    if let Some(reason) = unavailable.filter(|_| !joint.ends_with("_head")) {
        form.push(compute.enabled(false).hint(reason));
        return form;
    }
    let Some((request, report)) = miter_report(app, ctx.sel) else {
        form.push(if miter_request(ctx.sel, &joint).is_some() {
            compute.enabled(false).hint(ctx.t("miter.status.calculating"))
        } else {
            compute
        });
        return form;
    };
    let result = match report {
        Ok(r) => r,
        Err(e) => {
            form.push(compute.hint(miter_error(lang, &e)));
            return form;
        }
    };
    let curved_bridge = result["source"]["path_kind"] == "arc" && result["status"] == "lateral_contact";
    let status = miter_status_key(&joint, &result);
    if result["template_svg"].as_str().is_none() {
        form.push(compute.hint(ctx.t(status)));
        return form;
    }
    if !array(&result["placements"]).is_empty() {
        form.push(line("braze", ctx.t("features.type.trunnions"), ctx.t("pair.noDrill")));
    }
    if joint.starts_with("drill:") {
        form.push(compute);
        let wrap = paper_wrap(lang, &result["wrap_mm"]);
        let text = match array(&result["holes"]) {
            [hole] => lang.f("miter.drill.single", &[("wrap", &wrap), ("hole", hole["caption"].as_str().unwrap_or_default())]),
            holes => lang.f("miter.drill.summary", &[("wrap", &wrap), ("holes", &holes.len().to_string())]),
        };
        if let Some(reason) = skipped_holes(lang, &result) {
            form.notes.push(reason);
        }
        let title = if array(&result["placements"]).is_empty() { "miter.drill.title" } else { "pair.wrap" };
        form.push(line("result", ctx.t(title), text));
        push_preview(&mut form, ctx.t(title), miter_preview_svg(app));
        push_export(ctx, &mut form);
        return form;
    }
    form.push(compute.hint(ctx.t(status)));
    if joint.starts_with("gusset:") {
        let g = &result["gusset"];
        let size = [&g["length_mm"], &g["height_mm"], &g["thickness_mm"]].map(|v| number(lang, v));
        let text = lang.f(
            "miter.gusset.summary",
            &[("length", &size[0]), ("height", &size[1]), ("thickness", &size[2]), ("area", &number(lang, &g["flat_area_mm2"]))],
        );
        form.push(line("result", ctx.t("miter.gusset.title"), text));
        push_preview(&mut form, ctx.t("miter.gusset.title"), miter_preview_svg(app));
        push_export(ctx, &mut form);
        return form;
    }
    let depth = array(&result["outer_depth_range_mm"]);
    let low = number(lang, depth.first().unwrap_or(&Value::Null));
    let high = number(lang, depth.get(1).unwrap_or(&Value::Null));
    let target = &result["target"];
    let host = match target["path_kind"].as_str() {
        Some("blend") => ctx.t("miter.measure.blend"),
        Some("arc") => lang.f("miter.measure.curvedStay", &[("radius", &number(lang, &target["radius_mm"]))]),
        _ => String::new(),
    };
    if curved_bridge {
        let source = lang.f("miter.measure.curvedSource", &[("radius", &number(lang, &result["source"]["bend_radius_mm"]))]);
        let depth = lang.f("miter.measure.curvedDepth", &[("low", &low), ("high", &high)]);
        let text = [source, host, depth].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        form.push(line("result", ctx.t("miter.preview.curvedTitle"), text));
        push_preview(&mut form, ctx.t("miter.preview.curvedTitle"), miter_preview_svg(app));
        push_export(ctx, &mut form);
        return form;
    }
    let section = &result["source"]["outside_section"];
    let conical = section["kind"] == "round_taper";
    let size = |k: &str| number(lang, &section[k]);
    let dims = [("width", size("width_mm")), ("height", size("height_mm"))];
    let dims: Vec<(&str, &str)> = dims.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let source = if is_bridge(&joint) && section["kind"] == "oval" {
        lang.f("miter.measure.ovalBridge", &dims)
    } else if is_rear(&joint) {
        lang.f("miter.measure.straightSpan", &[("span", &number(lang, &result["source"]["straight_span_mm"]))])
    } else if conical {
        lang.f("miter.measure.taper", &[("from", &size("joint_diameter_mm")), ("to", &size("far_diameter_mm"))])
    } else if truthy(section) {
        lang.f("miter.measure.oval", &dims)
    } else {
        String::new()
    };
    let diameters = array(&target["outside_diameters_mm"]);
    let study = !request["head_diameters_mm"].is_null();
    let target_text = if !host.is_empty() {
        host
    } else if study || (joint.ends_with("_head") && diameters.first() != diameters.get(1)) {
        let list = diameters.iter().map(|d| number(lang, d)).collect::<Vec<_>>().join(" / ");
        lang.f(if study { "miter.measure.studyHead" } else { "miter.measure.projectHead" }, &[("diameters", &list)])
    } else {
        String::new()
    };
    let development = if conical {
        lang.f("miter.measure.sector", &[("angle", &number(lang, &section["sector_angle_deg"]))])
    } else {
        paper_wrap(lang, &result["wrap_mm"])
    };
    let depth = lang.f("miter.measure.depth", &[("low", &low), ("high", &high)]);
    let text = [source, target_text, development, depth].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    form.push(line("result", ctx.t("miter.preview.title"), text));
    // #233: the cut the joint's method gives (gap, square socket cut and mark).
    let cut = &result["cut_profile"];
    if let Some(method) = cut["method"].as_str() {
        let mut parts =
            vec![ctx.t(&format!("joints.method.{method}")), ctx.t(&format!("miter.cut.{}", cut["kind"].as_str().unwrap_or("miter")))];
        if cut["gap_mm"].as_f64().is_some_and(|g| g > 0.) {
            parts.push(lang.f("miter.cut.gap", &[("gap", &number(lang, &cut["gap_mm"]))]));
        }
        if cut["socket_mark_mm"].is_number() {
            parts.push(
                lang.f(
                    "miter.cut.mark",
                    &[("cut", &number(lang, &cut["end_station_mm"])), ("mark", &number(lang, &cut["socket_mark_mm"]))],
                ),
            );
        }
        form.push(line("cut", ctx.t("miter.cut.title"), parts.join(" · ")));
    }
    let holes: Vec<&str> = array(&result["holes"]).iter().filter_map(|h| h["id"].as_str()).collect();
    if !holes.is_empty() {
        form.push(line("holes", ctx.t("miter.holes.title"), holes.join(", ")));
    }
    push_preview(&mut form, ctx.t("miter.preview.title"), miter_preview_svg(app));
    let setup = &result["head_setup"];
    if truthy(setup) {
        let edge = |e: &Value| {
            let size = number(lang, &e["target_diameter_mm"]);
            if e["on_target_end"] == true {
                lang.f("miter.head.endFace", &[("size", &size)])
            } else {
                format!("{size} mm")
            }
        };
        let edges = lang.f("miter.head.edges", &[("top", &edge(&setup["outer_top"])), ("bottom", &edge(&setup["outer_bottom"]))]);
        let precut = &setup["precut_reference"];
        let reference = if truthy(precut) {
            let angle = number(lang, &precut["angle_to_source_axis_deg"]);
            let diameter = number(lang, &precut["sampled_target_diameter_range_mm"][0]);
            lang.f("miter.head.precutReference", &[("angle", &angle), ("diameter", &diameter)])
        } else {
            ctx.t("miter.head.precutUnavailable")
        };
        form.push(line("head_setup", ctx.t("miter.head.precut"), format!("{edges}\n{reference}")));
    }
    push_export(ctx, &mut form);
    form
}

/// The window's paper size: the single-template PDF and the pack both use it.
fn paper_selector(ctx: &Ctx) -> Field {
    let options = PAPERS.iter().map(|p| (p.to_string(), if *p == "letter" { "Letter".into() } else { p.to_uppercase() })).collect();
    selector("paper", &ctx.t("miter.export.paper"), options, &ctx.sel("paper", "a4"))
}

/// The format, paper and download controls under a calculated template.
fn push_export(ctx: &Ctx, form: &mut Form) {
    let lang = ctx.lang;
    let fmt = ctx.sel("format", "svg");
    form.push(selector("format", &ctx.t("miter.export.format"), choices(lang, FORMATS), &fmt));
    form.push(paper_selector(ctx));
    let download = button("download", lang.f("miter.export.download", &[("format", &fmt.to_uppercase())]));
    // One export at a time: while the pack prepares, the single download waits.
    form.push(download.enabled(pack_progress(ctx.app).is_none()).hint(ctx.t(&format!("miter.export.{fmt}Help"))));
    if let Some(status) = ctx.sel.get("export_status").and_then(|s| s.strip_prefix(&export_tag(ctx.sel))) {
        form.notes.push(status.to_string());
    }
}

/// What an export status message belongs to: the calculation, format and paper.
fn export_tag(sel: &BTreeMap<String, String>) -> String {
    format!(
        "{}|{}|{}|",
        sel.get("computed").map_or("", String::as_str),
        sel.get("format").map_or("svg", String::as_str),
        sel.get("paper").map_or("a4", String::as_str)
    )
}

fn miter_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    if key == "head_override" {
        store(app, key, value);
        forget(app, &["computed", "export_status", "head_diameters"]);
    }
    Ok(None)
}

/// The miter request from the window (Studio's submit): joint, language and the
/// study head diameters when set.
fn typed_miter_request(app: &BikeCraftApp) -> Result<Value, String> {
    let lang = app.lang();
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    let (joint, _) = miter_joint(app, &sel).ok_or_else(|| lang.t("miter.error.development").to_string())?;
    let mut request = json!({"joint": joint, "template_language": lang.code(), "print_date": print_date()});
    if joint.ends_with("_head") && sel.get("head_override").is_some_and(|v| v == "true") {
        request["head_diameters_mm"] = json!(typed_head(app)?);
    }
    Ok(request)
}

fn miter_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    clear_error(app);
    if key == "zoom_preview" {
        if super::componenti::deferred::status_for(app.lang()) == super::componenti::deferred::Status::Ready {
            store(app, "preview_zoom", "true");
        }
        return Ok(None);
    }
    if key == "toggle_study" {
        if app.panel().is_some_and(|p| p.sel.contains_key("study_open")) {
            forget(app, &["study_open", "preview_zoom"]);
        } else {
            store(app, "study_open", "true");
        }
        app.refresh_draft();
        return Ok(None);
    }
    if key == "pack" {
        pack_start(app)?;
        app.refresh_draft();
        return Ok(None);
    }
    if key == "pack_cancel" {
        pack_cancel(app);
        app.refresh_draft();
        return Ok(None);
    }
    if key == "compute" {
        let request = typed_miter_request(app).map_err(|error| {
            if let Some(key) = ["head_lower", "head_upper"].into_iter().find(|key| head_diameter(app, key).is_none()) {
                if error == app.lang().t("miter.error.headRange") {
                    return app.invalid_panel_field(key, error);
                }
            }
            error
        })?;
        store(app, "computed", request.to_string());
        // The typed study diameters stay in their fields, as in Studio's form.
        match request.get("head_diameters_mm") {
            Some(d) => store(app, "head_diameters", d.to_string()),
            None => forget(app, &["head_diameters"]),
        }
        forget(app, &["export_status"]);
        if app.probe.layout.is_some_and(|l| l.forced_sheet) {
            app.settings.flags.insert("diagram_open_miters".into(), false);
        }
        app.reset_draft();
        return Ok(None);
    }
    if let Some(file) = miter_file(app, key)? {
        crate::export_job::save(app, file, Some(miter_saved))?;
    }
    app.refresh_draft();
    Ok(None)
}

fn miter_saved(app: &mut BikeCraftApp) {
    if let Some(status) = sel_of(app, "export_meta") {
        store(app, "export_status", status);
    }
}

/// Studio's `miterFileName(joint, extension, paper)`: the joint's label (and
/// the paper) in the interface language.
fn miter_file_name(app: &BikeCraftApp, joint: &str, extension: &str, paper: Option<&str>) -> String {
    let lang = app.lang();
    let label = miter_joints(app).into_iter().find(|(id, _)| id == joint).map_or_else(|| joint.to_string(), |(_, l)| l);
    let joint = match paper {
        Some(p) => format!("{label} {p}"),
        None => label,
    };
    file_name(lang, "file.miterName", &[("joint", &joint)], extension)
}

pub fn miter_print_palette(app: &BikeCraftApp) -> [[u8; 3]; 3] {
    let light = bikecraft_ui_kit::theme::Tokens::new(false, app.settings.accent);
    [light.drawing.frame, light.drawing.dimension, light.accent].map(|color| [color.r(), color.g(), color.b()])
}

fn miter_file(app: &mut BikeCraftApp, key: &str) -> Result<Option<Export>, String> {
    if key != "download" {
        return Ok(None);
    }
    let lang = app.lang();
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    let unavailable = || lang.t("miter.export.unavailable").to_string();
    let (request, report) = miter_report(app, &sel).ok_or_else(unavailable)?;
    let result = report.map_err(|e| miter_error(lang, &e))?;
    let svg = result["template_svg"].as_str().ok_or_else(unavailable)?;
    let joint = result["joint"].as_str().unwrap_or_default().to_string();
    let format = sel.get("format").cloned().unwrap_or_else(|| "svg".into());
    if format == "svg" {
        forget(app, &["export_meta"]);
        return Ok(Some(Export::ready(miter_file_name(app, &joint, "svg", None), crate::preview::paper_svg(app, svg)?.into_bytes())));
    }
    // `miterDownload`: the same request with the template format (and paper).
    let mut payload = request;
    payload["template_format"] = json!(format);
    if format == "pdf" {
        payload["template_palette"] = json!(miter_print_palette(app));
        payload["paper"] = json!(sel.get("paper").cloned().unwrap_or_else(|| "a4".into()));
    }
    let (data, pages, overlap) = bikecraft_core::prepared_template_file(&result, &payload).map_err(|_| unavailable())?;
    let name = miter_file_name(app, &joint, &format, payload["paper"].as_str());
    let status = if pages > 1 {
        lang.f("miter.export.tiled", &[("pages", &number(lang, &json!(pages))), ("overlap", &number(lang, &json!(overlap)))])
    } else {
        lang.f("miter.export.ready", &[("format", &format.to_uppercase())])
    };
    store(app, "export_meta", format!("{}{status}", export_tag(&sel)));
    Ok(Some(Export::encode(name, Job::MiterTemplate { data })))
}

// ----- all templates in one PDF (UX review of #294) ----------------------------------------------

fn print_date() -> String {
    // The byte-for-byte export fixtures must survive a change of day.
    if cfg!(test) || crate::app::env("export_smoke").is_some() {
        return "2026-01-01".into();
    }
    crate::app::date(crate::app::unix_now())
}

/// Every joint the window offers, in build order.
pub fn pack_joints(app: &BikeCraftApp) -> Vec<(String, String)> {
    let mut joints = joint_choices(pack_language(app), &app.doc().drawing.scene, &app.doc().document, false);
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

fn head_diameter(app: &BikeCraftApp, key: &str) -> Option<f64> {
    parse(app.settings.units, Unit::Mm, &typed(app, key)?).filter(|v| (30.0..=90.0).contains(v))
}

fn typed_head(app: &BikeCraftApp) -> Result<[f64; 2], String> {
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

fn pack_language(app: &BikeCraftApp) -> Lang {
    if app.lang() == Lang::It {
        Lang::It
    } else {
        Lang::En
    }
}

fn new_pack(app: &BikeCraftApp) -> Result<PackRun, String> {
    let lang = pack_language(app);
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

fn pack_start(app: &mut BikeCraftApp) -> Result<(), String> {
    forget(app, &["pack_status"]);
    check_cut(app, "pack")?;
    let run = new_pack(app)?;
    if let Some(diameters) = run.head {
        store(app, "head_diameters", json!(diameters).to_string());
    }
    PACK.with_borrow_mut(|slot| *slot = Some(run));
    Ok(())
}

fn pack_cancel(app: &mut BikeCraftApp) {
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
fn pack_export_now(app: &BikeCraftApp) -> Result<Export, String> {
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

fn skipped_holes(lang: Lang, report: &Value) -> Option<String> {
    let ids: Vec<_> = array(&report["skipped_holes"]).iter().filter_map(|h| h["id"].as_str()).collect();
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
    let (mut tube, spec, end) = pack_tube(lang, joint, result.as_ref().ok());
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
            let skipped = skipped_holes(lang, &report);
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
                let mut template = json!({"row": index, "joint": label, "tube": tube, "end": end});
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
fn miter_status_key(joint: &str, result: &Value) -> &'static str {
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
fn pack_tube(lang: Lang, joint: &str, result: Option<&Value>) -> (String, String, String) {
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
    let tube = if role.is_empty() { dash() } else { pack_tube_label(lang, role, joint) };
    let mut spec = pack_spec(lang, source);
    if spec == dash() {
        if let Some(wrap) = result["wrap_mm"].as_f64() {
            spec = lang.f("miter.pack.specDiameter", &[("diameter", &number(lang, &json!(wrap / std::f64::consts::PI)))]);
        }
    }
    (tube, spec, end)
}

fn pack_tube_label(lang: Lang, role: &str, joint: &str) -> String {
    if let Some(extra) = joint.strip_prefix("extra:") {
        if let Some((id, _)) = extra.rsplit_once(':') {
            return id.to_string();
        }
    }
    let role = match role {
        "seat_left" => "seatstay_left",
        "seat_drive" => "seatstay_drive",
        "chain_left" => "chainstay_left",
        "chain_drive" => "chainstay_drive",
        other => other,
    };
    member_label(lang, role.strip_prefix("extra_tube_").unwrap_or(role))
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

/// The all-templates control under the single-joint download, in the window
/// footer area: disabled with the progress while preparing, with Cancel beside it.
fn push_pack(ctx: &Ctx, form: &mut Form) {
    let lang = ctx.lang;
    if let Some((done, total)) = pack_progress(ctx.app) {
        let done = done.max(1);
        let label = lang.f("miter.pack.preparing", &[("done", &done.to_string()), ("total", &total.to_string())]);
        form.push(button("pack", label).enabled(false));
        form.push(button("pack_cancel", lang.t("miter.pack.cancel")));
        return;
    }
    let paper = ctx.sel("paper", "a4");
    let paper = if paper == "letter" { "Letter".into() } else { paper.to_uppercase() };
    form.push(
        button("pack", lang.t("miter.pack.download"))
            .enabled(!crate::export_job::busy())
            .hint(lang.f("miter.pack.help", &[("paper", &paper)])),
    );
    if let Some(status) = ctx.sel.get("pack_status").filter(|_| ctx.app.panel().is_none_or(|p| p.error.is_none())) {
        form.notes.push(status.clone());
    }
}

// ----- CNC (`miter-cnc.js`) ----------------------------------------------------------------------

const CNC_REAR: &[&str] = &[
    "seat_left_seat",
    "seat_drive_seat",
    "chain_left_bb",
    "chain_drive_bb",
    "seat_left_dropout",
    "seat_drive_dropout",
    "chain_left_dropout",
    "chain_drive_dropout",
];
/// Studio's limit for a machine profile.
const PROFILE_MAX_BYTES: usize = 32_000;
const CNC_EXAMPLE: &str = include_str!("../../../../../src/bikecraft/studio_assets/miter-cnc-example.json");
const CNC_DRILL_EXAMPLE: &str = include_str!("../../../../../src/bikecraft/studio_assets/miter-cnc-drill-example.json");
/// The panel file key the machine profile comes back on.
pub const CNC_PROFILE: &str = "profile";

/// `miter-cnc.js: stayRole`.
fn stay_role(joint: &str) -> &str {
    for suffix in ["_bb", "_seat", "_dropout"] {
        if let Some(role) = joint.strip_suffix(suffix) {
            return role;
        }
    }
    joint
}

/// `syncJoints`: a rear joint is eligible when its stay exists and, at the dropout,
/// it has a flange or a hood envelope.
fn cnc_eligible(rear: &Value, joint: &str) -> bool {
    let role = stay_role(joint);
    let side = if role.ends_with("_left") { "left" } else { "drive" };
    truthy(&rear["stays"][role])
        && (!joint.ends_with("_dropout")
            || truthy(&rear["stays"][role]["dropout_flange"])
            || truthy(&rear["dropouts"]["hood_envelopes"][side]))
}

/// The CNC window's joints (main, then the eligible stays).
pub fn cnc_joints(app: &BikeCraftApp) -> Vec<String> {
    let rear = &app.doc().drawing.scene["rear_triangle"];
    let mut out: Vec<String> = MAIN_JOINTS.iter().map(|s| s.to_string()).collect();
    if truthy(rear) {
        out.extend(CNC_REAR.iter().filter(|j| cnc_eligible(rear, j)).map(|s| s.to_string()));
    }
    out
}

/// `syncPairOptions`: the second ends offered for `joint`.
fn cnc_pairs(app: &BikeCraftApp, joint: &str) -> Vec<String> {
    let main: &[&str] = match joint {
        "top_head" => &["top_seat"],
        "top_seat" => &["top_head"],
        "down_head" => &["down_bb", "down_bb_seat"],
        "down_bb" | "down_bb_seat" => &["down_head"],
        _ => &[],
    };
    if MAIN_JOINTS.contains(&joint) {
        return main.iter().map(|s| s.to_string()).collect();
    }
    let rear = &app.doc().drawing.scene["rear_triangle"];
    if array(&rear["stays"][stay_role(joint)]["segments"]).len() != 1 {
        return Vec::new();
    }
    CNC_REAR.iter().filter(|j| **j != joint && cnc_eligible(rear, j) && stay_role(j) == stay_role(joint)).map(|s| s.to_string()).collect()
}

fn cnc_inputs(app: &BikeCraftApp, sel: &BTreeMap<String, String>) -> (String, String, Vec<String>) {
    let joints = cnc_joints(app);
    let joint = sel.get("joint").filter(|j| joints.contains(j)).cloned().unwrap_or_else(|| "top_head".into());
    let pairs = cnc_pairs(app, &joint);
    let end = sel.get("end_joint").filter(|e| pairs.contains(e)).cloned().unwrap_or_default();
    (joint, end, pairs)
}

/// The CNC request for the window's joint, second end and profile.
fn cnc_request(app: &BikeCraftApp, sel: &BTreeMap<String, String>) -> Option<Value> {
    let machine: Value = serde_json::from_str(sel.get("machine")?).ok()?;
    let (joint, end, _) = cnc_inputs(app, sel);
    let mut request = json!({"joint": joint, "machine": machine});
    if !end.is_empty() {
        request["end_joint"] = json!(end);
    }
    Some(request)
}

/// The last calculated report, when it is for the inputs shown.
fn cnc_report(app: &BikeCraftApp, sel: &BTreeMap<String, String>) -> Option<Report> {
    let request = cnc_request(app, sel)?;
    let computed: Value = serde_json::from_str(sel.get("computed")?).ok()?;
    (computed == request).then(|| cached(app, "cnc", "frame.miter_cnc", &request))
}

/// `miter-cnc.js: failureId`: the core's Italian messages name the problem.
fn cnc_error(lang: Lang, e: &str) -> String {
    const KNOWN: &[&str] = &[
        "cnc.machineInvalid",
        "cnc.machineSettings",
        "cnc.axisStraight",
        "cnc.sectionRound",
        "cnc.completeMiter",
        "cnc.toolRadius",
        "cnc.contourIncomplete",
        "cnc.feedInvalid",
        "cnc.pairOpposite",
        "cnc.curvedStay",
        "cnc.pairAxis",
        "cnc.pairDiameter",
        "cnc.pairOverlap",
        "cnc.drillInvalid",
        "cnc.drillSettings",
        "cnc.drillMount",
        "cnc.drillRadial",
        "cnc.drillTool",
        "cnc.drillMiter",
        "cnc.drillOverlap",
    ];
    let key = if e.contains("prima parete") {
        "cnc.drillWall"
    } else if e.contains("corsa dichiarata") {
        "cnc.range"
    } else {
        KNOWN.iter().copied().find(|k| e.contains(Lang::It.t(k))).unwrap_or("cnc.failure")
    };
    lang.t(key).into()
}

/// The program shown: one of a pair's programs, or the report itself.
fn cnc_program<'a>(report: &'a Value, sel: &BTreeMap<String, String>) -> &'a Value {
    match report["programs"].as_array() {
        Some(programs) => {
            let i = sel.get("program").and_then(|p| p.parse::<usize>().ok()).filter(|i| *i < programs.len()).unwrap_or(0);
            &programs[i]
        }
        None => report,
    }
}

fn cnc(ctx: &Ctx) -> Form {
    let lang = ctx.lang;
    let app = ctx.app;
    let mut form = Form { window: true, ..Default::default() };
    form.notes.push(ctx.t("cnc.help"));
    let (joint, end, pairs) = cnc_inputs(app, ctx.sel);
    let joint_label = |j: &str| lang.t(&format!("shop.jointLabels.{j}")).to_string();
    let joints = cnc_joints(app).into_iter().map(|j| (j.clone(), joint_label(&j))).collect();
    form.push(selector("joint", &ctx.t("cnc.joint"), joints, &joint));
    if !pairs.is_empty() {
        let mut options = vec![(String::new(), ctx.t("cnc.single"))];
        options.extend(pairs.iter().map(|j| (j.clone(), joint_label(j))));
        form.push(selector("end_joint", &ctx.t("cnc.end"), options, &end).hint(ctx.t("cnc.pairHelp")));
    }
    let profile = button(CNC_PROFILE, ctx.t("cnc.profile"));
    form.push(match ctx.sel.get("machine_name") {
        Some(name) => profile.hint(format!("{name} · {}", ctx.t("cnc.loaded"))),
        None => profile,
    });
    form.push(button("example", ctx.t("cnc.example")));
    form.push(button("drill_example", ctx.t("cnc.drillExample")));
    form.push(button("calculate", ctx.t("cnc.calculate")).enabled(ctx.sel.contains_key("machine")));
    let report = match cnc_report(app, ctx.sel) {
        None => return form,
        Some(Err(e)) => {
            form.notes.push(cnc_error(lang, &e));
            return form;
        }
        Some(Ok(r)) => r,
    };
    form.notes.push(ctx.t("cnc.ready"));
    form.heading(&ctx.t("cnc.result"));
    if let Some(programs) = report["programs"].as_array() {
        let options =
            programs.iter().enumerate().map(|(i, p)| (i.to_string(), joint_label(p["joint"].as_str().unwrap_or_default()))).collect();
        form.push(selector("program", &ctx.t("cnc.program"), options, &ctx.sel("program", "0")));
    }
    let program = cnc_program(&report, ctx.sel);
    let points = array(&program["points"]);
    let series = [("cut_axial_mm", "cnc.contour"), ("center_axial_mm", "cnc.tool")]
        .iter()
        .map(|(k, label)| {
            let line = points.iter().filter_map(|p| Some([p["wrap_mm"].as_f64()?, p[*k].as_f64()?])).collect();
            (ctx.t(label), line)
        })
        .collect();
    form.push(Field::new("plot", ctx.t("cnc.plot"), Kind::Plot { x: ctx.t("officina.wrap"), y: ctx.t("officina.axial"), series }, ""));
    let xs: Vec<f64> = points.iter().filter_map(|p| p["x_mm"].as_f64()).collect();
    let min = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let a = |p: Option<&Value>| number(lang, p.map_or(&Value::Null, |p| &p["a_deg"]));
    let summary = lang.f(
        "cnc.summary",
        &[
            ("min", &number(lang, &json!(min))),
            ("max", &number(lang, &json!(max))),
            ("a0", &a(points.first())),
            ("a1", &a(points.last())),
            ("minutes", &number(lang, &program["contour_feed_minutes"])),
        ],
    );
    let scope = program["source"]["study_scope"].as_str();
    let setup = if report["programs"].is_array() {
        Some(lang.f("cnc.pairSetup", &[("span", &number(lang, &report["datum_span_mm"]))]))
    } else {
        scope.map(|s| {
            let key = if s == "end_segment" { "cnc.dropoutSetup" } else { "cnc.frameSetup" };
            lang.f(key, &[("span", &number(lang, &program["source"]["straight_span_mm"]))])
        })
    };
    let summary = match setup {
        Some(s) => format!("{summary}\n{s}"),
        None => summary,
    };
    form.push(line("summary", format!("{} · {}", ctx.t("cnc.contour"), ctx.t("cnc.tool")), summary));
    let drill = &report["drill"];
    if truthy(drill) {
        let s = &drill["settings"];
        let surface = s["surface_z_mm"].as_f64().unwrap_or(0.0);
        let depth = lang.f(
            "cnc.drillDepth",
            &[
                ("surface", &number(lang, &s["surface_z_mm"])),
                ("bottom", &decimal(lang, surface - s["depth_mm"].as_f64().unwrap_or(0.0))),
                ("retract", &number(lang, &s["retract_z_mm"])),
            ],
        );
        form.push(line("drill", ctx.t("cnc.drill"), depth));
        let rows = array(&drill["holes"])
            .iter()
            .map(|h| {
                vec![lang.f(
                    "cnc.drillPoint",
                    &[
                        ("mount", h["mount_id"].as_str().unwrap_or_default()),
                        ("boss", h["boss"].to_string().trim_matches('"')),
                        ("x", &number(lang, &h["x_mm"])),
                        ("a", &number(lang, &h["a_deg"])),
                    ],
                )]
            })
            .collect();
        form.push(Field::new("drill.holes", ctx.t("cnc.drill"), Kind::Table { columns: vec![ctx.t("cnc.drill")], rows }, ""));
    }
    form.push(button("gcode", ctx.t("cnc.gcode")));
    if truthy(drill) {
        form.push(button("drill_gcode", ctx.t("cnc.drillGcode")));
    }
    form.push(button("report", ctx.t("cnc.report")));
    form
}

/// The CNC window's buttons; the fields shown follow the profile and the result,
/// so the draft is realigned after each (the error is set after this returns).
fn cnc_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let out = cnc_step(app, key);
    app.reset_draft();
    out
}

fn cnc_step(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let lang = app.lang();
    match key {
        CNC_PROFILE => {
            let Some((name, bytes)) = app.take_panel_file() else {
                app.pick_panel_file(CNC_PROFILE);
                return Ok(None);
            };
            forget(app, &["machine", "machine_name", "computed", "program"]);
            if bytes.len() > PROFILE_MAX_BYTES {
                return Err(lang.t("cnc.profileLarge").into());
            }
            let parsed: Value = serde_json::from_slice(&bytes).map_err(|_| lang.t("cnc.profileInvalid").to_string())?;
            if !parsed.is_object() {
                return Err(lang.t("cnc.profileObject").into());
            }
            store(app, "machine", parsed.to_string());
            store(app, "machine_name", name);
        }
        "calculate" => {
            let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
            let request = cnc_request(app, &sel).ok_or_else(|| lang.t("cnc.machineInvalid").to_string())?;
            store(app, "computed", request.to_string());
            forget(app, &["program"]);
            if let Err(e) = cached(app, "cnc", "frame.miter_cnc", &request) {
                return Err(cnc_error(lang, &e));
            }
        }
        _ => {
            save(app, key)?;
        }
    }
    Ok(None)
}

fn cnc_file(app: &mut BikeCraftApp, key: &str) -> Result<Option<(String, Vec<u8>)>, String> {
    match key {
        "example" => return Ok(Some(("miter-cnc-example.json".into(), CNC_EXAMPLE.as_bytes().to_vec()))),
        "drill_example" => return Ok(Some(("miter-cnc-drill-example.json".into(), CNC_DRILL_EXAMPLE.as_bytes().to_vec()))),
        "gcode" | "drill_gcode" | "report" => {}
        _ => return Ok(None),
    }
    let lang = app.lang();
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    let report = cnc_report(app, &sel).ok_or_else(|| lang.t("cnc.failure").to_string())?.map_err(|e| cnc_error(lang, &e))?;
    let file = |v: &Value| {
        (v["filename"].as_str().unwrap_or("bikecraft-cnc.ngc").to_string(), v["gcode"].as_str().unwrap_or_default().as_bytes().to_vec())
    };
    Ok(Some(match key {
        "gcode" => file(cnc_program(&report, &sel)),
        "drill_gcode" if truthy(&report["drill"]) => file(&report["drill"]),
        "drill_gcode" => return Ok(None),
        // `JSON.stringify(report, null, 2) + "\n"`.
        _ => ("bikecraft-cnc-simulation.json".into(), bikecraft_host::json::pretty(&report).into_bytes()),
    }))
}

// ----- frame-bag template (`bindCargo.exportBag`) --------------------------------------------------

/// The frame-bag template (`project.frame_bag_template`): the full-scale SVG and its size.
fn bag_template(app: &BikeCraftApp) -> Report {
    cached(app, "bag", "project.frame_bag_template", &json!({}))
}

/// The template the frame-bag panel would preview, for `Kind::Svg` (step 0.2).
pub fn frame_bag_preview_svg(app: &BikeCraftApp) -> Option<String> {
    bag_template(app).ok()?["svg"].as_str().map(str::to_string)
}

/// The sheet Studio sends to `studio.frame_bag_pdf`: the page size rounded with
/// `Number(x.toFixed(6))`, read as the wasm adapter reads it.
fn bag_sheet(template: &Value) -> Result<crate::sheet_pdf::Sheet, String> {
    let round = |v: &Value| v.as_f64().map(|x| format!("{x:.6}").parse::<f64>().unwrap_or(x)).unwrap_or(f64::NAN);
    let page = json!({"svg": template["svg"], "page_mm": [round(&template["width_mm"]), round(&template["height_mm"])]});
    serde_json::from_value(page).map_err(|_| "Sagoma non valida.".to_string())
}

type Tiles = Result<[usize; 2], String>;

/// The A4 tiles of the template: (columns, rows), cached per revision.
pub fn bag_tiles(app: &BikeCraftApp) -> Result<[usize; 2], String> {
    thread_local! {
        static TILES: RefCell<Option<(String, Tiles)>> = const { RefCell::new(None) };
    }
    let revision = app.doc().history.revision().to_owned();
    TILES.with_borrow_mut(|cache| {
        if let Some((rev, out)) = cache.as_ref() {
            if *rev == revision {
                return out.clone();
            }
        }
        let out = bag_template(app).and_then(|t| crate::sheet_pdf::bag_a4_grid(&bag_sheet(&t)?));
        *cache = Some((revision, out.clone()));
        out
    })
}

fn bag(ctx: &Ctx) -> Form {
    let lang = ctx.lang;
    let mut form = Form::default();
    let template = match bag_template(ctx.app) {
        Ok(t) => t,
        Err(e) => {
            // `updateButtons`: Studio hides the template without a saved bag.
            let missing = ctx.app.doc().document["assembly_version"].is_null() || e.contains("Add a frame bag");
            form.notes.push(if missing { ctx.t("officina.bagMissing") } else { e });
            form.push(button("configure", ctx.t("cargo.bag.configure")));
            return form;
        }
    };
    let size = format!("{} × {} mm", number(lang, &template["width_mm"]), number(lang, &template["height_mm"]));
    form.info("size", &ctx.t("cargo.bag.title"), size);
    push_preview(&mut form, ctx.t("cargo.bag.title"), frame_bag_preview_svg(ctx.app));
    let paper = ctx.sel("paper", "full");
    form.push(selector(
        "paper",
        &ctx.t("cargo.bag.pdfPaper"),
        choices(lang, &[("full", "cargo.bag.pdfFull"), ("a4", "cargo.bag.pdfA4")]),
        &paper,
    ));
    if paper == "a4" {
        let tiles = match bag_tiles(ctx.app) {
            Ok([columns, rows]) => {
                let n = |v: usize| v.to_string();
                lang.f("officina.bagTiles", &[("count", &n(columns * rows)), ("columns", &n(columns)), ("rows", &n(rows))])
            }
            Err(e) => e,
        };
        form.info("tiles", &ctx.t("cargo.bag.pdfA4"), tiles);
    }
    form.push(button("pdf", ctx.t("cargo.bag.pdfExport")).hint(ctx.t("cargo.bag.pdfHelp")));
    form.push(button("svg", ctx.t("cargo.bag.templateExport")).hint(ctx.t("cargo.bag.templateHelp")));
    form
}

fn bag_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    clear_error(app);
    if key == "configure" {
        app.open_command("bags");
        return Ok(None);
    }
    save(app, key)?;
    app.reset_draft();
    Ok(None)
}

fn bag_file(app: &mut BikeCraftApp, key: &str) -> Result<Option<Export>, String> {
    if !matches!(key, "pdf" | "svg") {
        return Ok(None);
    }
    let lang = app.lang();
    let template = bag_template(app)?;
    if key == "svg" {
        let svg = template["svg"].as_str().unwrap_or_default();
        return Ok(Some(Export::ready(file_name(lang, "file.bagTemplate", &[], "svg"), crate::preview::paper_svg(app, svg)?)));
    }
    let a4 = sel_of(app, "paper").as_deref() == Some("a4");
    let outside = |v: &Value| v.as_f64().is_none_or(|v| !(100.0..=2000.0).contains(&v));
    if !a4 && (outside(&template["width_mm"]) || outside(&template["height_mm"])) {
        return Err(lang.t("cargo.bag.pdfTooLarge").into());
    }
    let mut sheet = bag_sheet(&template)?;
    sheet.svg = crate::preview::paper_svg(app, &sheet.svg)?;
    let job = if a4 { Job::BagA4 { sheet } } else { Job::BagTemplate { sheet } };
    let name = file_name(lang, "file.bagTemplate", &[], "pdf");
    let name = if a4 { name.replace(".pdf", "-a4.pdf") } else { name };
    Ok(Some(Export::encode(name, job)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_words_follow_studio() {
        assert_eq!(file_word("Obliquo → movimento e piantone a4"), "obliquo-movimento-e-piantone-a4");
        assert_eq!(file_word("  Straße – Größe "), "strasse-grosse");
        assert_eq!(file_word("Tube oblique → boîtier de pédalier"), "tube-oblique-boitier-de-pedalier");
        assert_eq!(file_word("ªœ"), "");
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
        assert_eq!(member_label(Lang::It, "extra_tube_captain-bb"), "Movimento anteriore");
        assert_eq!(member_label(Lang::En, "custom_id"), "custom_id");
        assert_eq!(member_label(Lang::En, "extra_tube_custom-id"), "extra_tube_custom-id");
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
        let table = joint_table(Lang::It, &report, "abcdef012345");
        let pages = bikecraft_sheet_pdf::table::pages(&table).unwrap();
        let svg = &pages[0].svg;
        for value in ["112,5 mm", "-21,3 mm", "13 mm", "4,2 mm", "-3,5 mm"] {
            assert!(svg.contains(value), "{value}: {svg}");
        }
        assert!(svg.contains("R 0 mm / L 0 mm"), "{svg}");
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
        let sheets = crate::sheet_pdf::workshop::cut_plan_sheets("Cut plan", "Kerf", &plan_columns(Lang::En), &plan_rows(Lang::En, &plan));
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
            let labels = tube_labels(lang, members);
            let top = labels.iter().find(|l| l[1] == lang.t("miter.joint.top_head")).expect("a label on the top tube's head end");
            assert_eq!(top[0], member_label(lang, "top_tube"));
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
