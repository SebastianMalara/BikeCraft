//! Disegno exports, following Studio's drawing-export.js, drawing-sheet.js,
//! construction-export.js and component-export.js.

use super::{componenti::deferred::Status, member_mass_door, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, Unit};
use crate::preview::paper_svg;
use crate::{
    app::BikeCraftApp,
    export_job::{self, Export as FileExport},
    i18n::Lang,
    sheet, sheet_pdf,
};
use bikecraft_presentation::{
    component_export, construction,
    export_variant::{self, Export},
    standard_dimensions::{self as standards, Choice, Screen},
    technical_dxf_source,
};
use serde_json::{json, Value};
use sheet_pdf::job::Job;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
};
use usvg::roxmltree::Document;

pub const PANELS: &[Panel] = &[
    panel("export_svg", svg_form),
    panel("export_dxf", dxf_form),
    panel("export_png", image_form),
    panel("export_pdf", pdf_form),
    panel("export_csv", construction_form),
    panel("export_components", component_form),
    panel("export_bom", bom_form),
];

const fn panel(cmd: &'static str, build: fn(&Ctx) -> Form) -> Panel {
    Panel { cmd, frame_lock: false, build, apply: no_apply, instant, action }
}

fn no_apply(_: &Draft) -> Outcome {
    Ok(None)
}

pub fn tree(_: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}

fn option_pairs(c: &Ctx, pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for &(value, label) in pairs {
        let label = if label.contains('.') { c.t(label) } else { label.to_owned() };
        out.push((value.to_owned(), label));
    }
    out
}

fn choice(c: &Ctx, key: &str, label: &str, pairs: &[(&str, &str)], default: &str) -> Field {
    c.choice(key, label, option_pairs(c, pairs), &c.sel(key, default)).behaviour(Behaviour::Instant)
}

fn check(c: &Ctx, key: &str, label: &str, default: bool) -> Field {
    c.check(key, label, c.sel(key, if default { "true" } else { "false" }) == "true").behaviour(Behaviour::Selector)
}

fn number(c: &Ctx, key: &str, label: &str, default: &str) -> Field {
    Field::new(key, c.t(label), Kind::Number { unit: Unit::Plain, min: None, max: None }, c.sel(key, default))
        .behaviour(Behaviour::Selector)
}

pub const SWITCH_TO_SIDE: &str = "switch_to_side";
pub(crate) const COCKPIT_SHORTCUTS: &str = "cockpit_shortcuts";

fn button(c: &Ctx, key: &str, label: &str, enabled: bool) -> Field {
    Field::new(key, c.t(label), Kind::Button, "").enabled(enabled)
}

pub(crate) fn deferred_text(lang: Lang, key: &str, fallback: &'static str) -> &'static str {
    if lang.has(key) {
        lang.t(key)
    } else {
        let _ = crate::forms::componenti::deferred::status_for(lang);
        fallback
    }
}

/// Returns `true` when the active view can render; otherwise pushes the
/// disabled download button (with the specific reason), the one-click switch
/// to Side view, and (on Cockpit plan) the three front-end shortcuts at the
/// top of the form.
fn unavailable_header(c: &Ctx, form: &mut Form, download_key: &str, download_label: &str) -> bool {
    let Some(reason) = sheet::view_unavailable_reason(c.app) else {
        return true;
    };
    let mut dl = button(c, download_key, download_label, false);
    dl.hint = Some(reason);
    form.push(dl);
    let switch_label = deferred_text(c.lang, "diagram.exp.side", sheet::View::Side.label(c.lang));
    form.push(Field::new(SWITCH_TO_SIDE, switch_label.to_owned(), Kind::Button, ""));
    if c.app.doc().sheet.view == sheet::View::Cockpit {
        let opts = option_pairs(c, &[("fork", "cmd.fork"), ("stem", "cmd.stem"), ("handlebar", "cmd.handlebar")]);
        let group = deferred_text(c.lang, "diagram.exp.add", c.lang.t("tab.componenti")).to_owned();
        form.push(Field::new(COCKPIT_SHORTCUTS, group, Kind::Chips(opts), "").behaviour(Behaviour::Instant));
    }
    false
}

fn current_settings(c: &Ctx, form: &mut Form) {
    let options = sheet::Options::for_app(c.app);
    form.info("paper", &c.t("common.format"), options.paper_label().into());
    form.info("scale", &c.t("sheet.scale"), options.scale.map_or_else(|| c.t("sheet.auto"), |n| n.to_string()));
}

fn drawing_scope(c: &Ctx, form: &mut Form, viewport: bool) -> String {
    let mut scopes = vec![("sheet", "tab.tavola"), ("view", "export.whole")];
    if viewport && c.app.doc().sheet.view == sheet::View::Side {
        scopes.push(("viewport", "esporta.framedView"));
    }
    form.push(choice(c, "scope", "export.scope", &scopes, "sheet"));
    let scope = c.sel("scope", "sheet");
    if scope == "sheet" {
        current_settings(c, form);
    }
    include_standards(c, form);
    scope
}

fn include_standards(c: &Ctx, form: &mut Form) {
    let view = c.app.doc().sheet.view;
    let enabled = (view == sheet::View::Side && !standards::chosen(c.scene(), "side", &standard_choice(c.app)).rows.is_empty())
        || sheet::builder_readings(&c.app.settings, view).next().is_some();
    if enabled {
        form.push(check(c, "standards", "export.standardInclude", c.app.settings.readings));
    }
}

fn svg_form(c: &Ctx) -> Form {
    let mut form = Form::default();
    let dl_label = if c.sel("scope", "sheet") == "sheet" { "sheet.downloadSvg" } else { "export.svg" };
    let available = unavailable_header(c, &mut form, "download_svg", dl_label);
    drawing_scope(c, &mut form, false);
    if available {
        form.push(button(c, "download_svg", dl_label, true));
    }
    form
}

fn dxf_form(c: &Ctx) -> Form {
    let mut form = Form { notes: vec![c.t("export.dxfHelp")], ..Form::default() };
    let available = unavailable_header(c, &mut form, "download_dxf", "export.dxf");
    include_standards(c, &mut form);
    if available {
        form.push(button(c, "download_dxf", "export.dxf", true));
    }
    form
}

fn image_form(c: &Ctx) -> Form {
    let mut form = Form::default();
    let available = unavailable_header(c, &mut form, "download_image", "export.downloadImage");
    let scope = drawing_scope(c, &mut form, true);
    form.push(choice(c, "format", "sheet.imageFormat", &[("png", "PNG"), ("jpg", "JPG"), ("bmp", "BMP")], "png"));
    if scope == "sheet" {
        form.push(number(c, "dpi", "sheet.dpi", "150").hint(c.t("sheet.dpiLimit")));
    } else {
        let width = if scope == "viewport" { format!("{:.0}", canvas_size(c.app)[0]) } else { "1600".into() };
        form.push(number(c, "width", "export.width", &width).hint(c.t("export.sizeLimit")));
    }
    if available {
        form.push(button(c, "download_image", "export.downloadImage", true));
    }
    form
}

fn pdf_form(c: &Ctx) -> Form {
    let mut form = Form { read_only: true, ..Form::default() };
    let available = unavailable_header(c, &mut form, "download_pdf", "sheet.downloadPdf");
    current_settings(c, &mut form);
    include_standards(c, &mut form);
    if available {
        form.push(button(c, "download_pdf", "sheet.downloadPdf", !export_job::busy()));
    }
    let pages = c.app.doc().sheet.imported().len() + 1;
    if pages > 1 {
        let mut heading = Field::new("collection", c.lang.f("sheet.collection.other", &[("count", &pages.to_string())]), Kind::Heading, "");
        if !available {
            heading.hint = Some(deferred_text(c.lang, "diagram.exp.batch", c.lang.t("tavola.cockpitNeeds")).to_owned());
        }
        form.push(heading);
        form.push(button(c, "download_multi_pdf", "sheet.batchPdf", available));
        form.push(choice(c, "archive", "sheet.batchFormat", &[("pdf", "PDF"), ("svg", "SVG")], "pdf"));
        form.push(button(c, "download_zip", "sheet.downloadZip", available));
    }
    form
}

fn construction_form(c: &Ctx) -> Form {
    let mut form = Form { window: true, ..Form::default() };
    form.push(button(c, "download_construction", "export.downloadConstruction", true));
    form.push(button(c, "reset_columns", "export.resetColumns", true));
    let catalog = construction::catalog();
    let mut group = "";
    for field in array(&catalog["fields"]) {
        let next = field["group"].as_str().unwrap_or_default();
        if group != next {
            group = next;
            let title = match group {
                "Telaio" => "construction.group.frame",
                "Quote a terra" => "construction.group.ground",
                _ => "construction.group.wheels",
            };
            form.heading(&c.t(title));
        }
        let id = field["id"].as_str().unwrap_or_default();
        form.push(check(c, id, &format!("construction.field.{id}"), field["default"] == true));
    }
    form
}

const COMPONENT_GROUPS: &[(&str, &[&str])] = &[
    ("frame", &["frame"]),
    ("wheels", &["front_wheel", "rear_wheel"]),
    ("front", &["fork", "headset", "spacers", "stem", "handlebar", "seatpost", "saddle"]),
    ("drive", &["crankset", "cassette", "front_derailleur", "rear_derailleur", "pedals", "chain", "front_brake", "rear_brake"]),
    ("accessories", &["accessory_mounts", "fender_set", "frame_pump", "rear_rack", "cables", "cargo"]),
];

fn component_form(c: &Ctx) -> Form {
    let mut form = Form { window: true, ..Form::default() };
    let scene = c.scene();
    if c.app.doc().document["assembly_version"].is_null() {
        form.notes.push(c.t("esporta.noAssembly"));
        return form;
    }
    let raw = scene["svg"].as_str().unwrap_or_default();
    let inventory = array(&scene["mass_properties"]["inventory"]);
    let ids: Vec<_> = inventory.iter().filter_map(|row| row["id"].as_str()).collect();
    // Studio's component-export.js combines the inventory with SVG-only parts.
    let available = |id: &str| match id {
        "pedals" => ids.contains(&"pedal_left") || ids.contains(&"pedal_right"),
        "cables" => ids.iter().any(|id| id.starts_with("cable_")) || raw.contains("data-cable-guide"),
        "chain" => raw.contains("data-drivetrain-part=\"chain_route\""),
        "cargo" => raw.contains("data-cargo="),
        _ => ids.contains(&id),
    };
    let has_selection = c.sel.iter().any(|(key, value)| value == "true" && (key.starts_with("group:") || available(key)));
    let has_inventory = !inventory.is_empty();
    if unavailable_header(c, &mut form, "download_components_svg", "export.svg") {
        form.push(button(c, "download_components_svg", "export.svg", has_selection));
    }
    form.push(button(c, "download_components_bom", "componentExport.bom", has_selection && has_inventory));
    if !has_selection {
        form.info("selection", &c.t("componentExport.choose"), c.t("componentExport.empty"));
    }
    for (group, ids) in COMPONENT_GROUPS {
        let shown: Vec<_> = ids.iter().copied().filter(|id| available(id)).collect();
        if shown.is_empty() {
            continue;
        }
        form.heading(&c.t(&format!("drawingLayers.group.{group}")));
        if shown.len() > 1 {
            form.push(check(c, &format!("group:{group}"), "componentExport.all", false));
        }
        for id in shown {
            let prefix = if matches!(id, "pedals" | "chain" | "cables" | "cargo") { "drawingLayers.part." } else { "mass.part." };
            form.push(check(c, id, &format!("{prefix}{id}"), false));
        }
    }
    form
}

fn bom_form(c: &Ctx) -> Form {
    let enabled = !c.scene()["mass_properties"].is_null();
    let mut form = Form::default();
    form.heading(&c.t("tubeBom.massHeading"));
    // Without mass records the reason sits under the disabled button, not at the form's end.
    let hint = if enabled { "tubeBom.massHint" } else { "esporta.noBom" };
    form.push(button(c, "download_bom", "mass.downloadCsv", enabled).hint(c.t(hint)));
    // Tube procurement (#208): the cut list's members with their sizes and stock.
    form.heading(&c.t("tubeBom.heading"));
    let allowance = c.sel(TUBE_ALLOWANCE, &super::format(c.lang, c.units, Unit::Mm, DEFAULT_ALLOWANCE_MM));
    form.push(
        Field::new(TUBE_ALLOWANCE, c.t("tubeBom.allowance"), Kind::Number { unit: Unit::Mm, min: Some(0.0), max: Some(200.0) }, allowance)
            .behaviour(Behaviour::Selector)
            .hint(c.t("tubeBom.allowanceHint")),
    );
    // A chosen material needs the tube weights: the file waits, with the reason beside it.
    let download = button(c, "download_tubes", "tubeBom.download", true);
    match member_mass_door::hold(c.lang).filter(|_| member_mass_door::has_member_materials(&c.app.doc().document)) {
        Some((state, line)) => {
            form.push(download.enabled(false).hint(line));
            if state == Status::Failed {
                form.push(button(c, "parts.retry", "parts.retry", true));
            }
        }
        None => form.push(download),
    }
    form.notes.push(c.t("tubeBom.note"));
    form
}

const TUBE_ALLOWANCE: &str = "allowance";
/// Cutting allowance at each end of a tube, millimetres.
pub const DEFAULT_ALLOWANCE_MM: f64 = 10.0;
/// The tube procurement file's columns.
pub const TUBE_COLUMNS: &[&str] = &[
    "member",
    "label",
    "quantity",
    "material",
    "stock_code",
    "stock_source",
    "od_mm",
    "wall_end_mm",
    "wall_middle_mm",
    "butting",
    "developed_length_mm",
    "cut_allowance_mm",
    "cut_length_mm",
    "stock_length_mm",
    "stock_fits",
    "basis",
    "needs",
];

/// One purchasable tube: a cut-list member with its section and stock.
struct TubeLine {
    members: Vec<String>,
    label: String,
    material: String,
    stock_code: String,
    stock_source: String,
    od: Option<f64>,
    wall_end: Option<f64>,
    wall_middle: Option<f64>,
    butting: &'static str,
    developed: f64,
    stock_length: Option<f64>,
    basis: String,
    needs: Vec<&'static str>,
    conflict: Option<String>,
}

/// The walls along a member: from a butting profile (`[[s, wall], …]`), a single
/// wall, or a bore and outside diameter.
fn walls(details: &Value) -> Vec<f64> {
    let profile: Vec<f64> = array(&details["profile"]).iter().filter_map(|p| p[1].as_f64()).collect();
    if !profile.is_empty() {
        return profile;
    }
    if let Some(wall) = details["wall"].as_f64() {
        return vec![wall];
    }
    match (details["diameters"][0].as_f64(), details["bore"].as_f64()) {
        (Some(od), Some(bore)) if od > bore => vec![(od - bore) / 2.0],
        _ => Vec::new(),
    }
}

/// End wall, middle (thinnest) wall and the butting the profile shows.
fn butting(walls: &[f64]) -> (Option<f64>, Option<f64>, &'static str) {
    let (Some(first), Some(last)) = (walls.first().copied(), walls.last().copied()) else { return (None, None, "") };
    let thin = walls.iter().copied().fold(f64::INFINITY, f64::min);
    let thick = |w: f64| w > thin + 1e-6;
    let kind = match (thick(first), thick(last)) {
        _ if walls.iter().all(|w| (w - thin).abs() <= 1e-6) => "plain",
        (true, true) => "double",
        (true, false) | (false, true) => "single",
        (false, false) => "custom",
    };
    (Some(first.max(last)), Some(thin), kind)
}

/// The material of a member: an added tube's own, else the frame's mass record.
fn material(document: &Value, details: &Value) -> String {
    let frame = &document["mass"]["components"]["frame"]["material"]["name"];
    details["material"].as_str().or(frame.as_str()).unwrap_or_default().to_owned()
}

/// The tube procurement CSV: one line per purchasable tube (identical left and
/// right stays share a line with quantity 2), with outside diameter, wall and
/// butting, developed length plus `allowance_mm` at each end, material and stock.
/// `needs` names what the project must still say before ordering: `material`,
/// `tube_size`, `stock`. Built from the workshop cut list (`frame.workshop`) and
/// the drawing's tube details, so it agrees with Workshop → Cut list.
pub fn tube_purchase_csv(workshop: &Value, details: &Value, document: &Value, allowance_mm: f64, lang: Lang) -> String {
    let mut lines: Vec<TubeLine> = Vec::new();
    for m in array(&workshop["cutlist"]["members"]) {
        let id = m["id"].as_str().unwrap_or_default();
        let d = &details[id];
        let stock = &m["stock"];
        let walls = walls(d);
        let (wall_end, wall_middle, kind) = butting(&walls);
        let od = d["diameters"][0].as_f64();
        let mass_row = if crate::forms::member_mass_door::has_member_materials(document) {
            crate::forms::member_mass_door::find_row(lang, &workshop["member_masses"], document, id)
        } else {
            None
        };
        let chosen_row = mass_row.filter(|row| row["material_source"] == "chosen");
        let material = chosen_row.and_then(|row| row["material"].as_str()).map(str::to_owned).unwrap_or_else(|| material(document, d));
        let mut needs = Vec::new();
        if material.is_empty() {
            needs.push("material");
        }
        if od.is_none() || walls.is_empty() {
            needs.push("tube_size");
        }
        let stock_length = stock["length_mm"].as_f64();
        if stock_length.is_none() && !matches!(id, "head_tube" | "bb_shell") {
            needs.push("stock");
        }
        let conflict = chosen_row.and_then(|row| crate::forms::member_mass_door::conflict_summary(lang, &row["conflict"]));
        if conflict.is_some() {
            needs.push("material_conflict");
        }
        let stock_code =
            chosen_row.and_then(|row| row["stock_code"].as_str()).or_else(|| stock["code"].as_str()).unwrap_or_default().to_owned();
        let stock_source =
            chosen_row.and_then(|row| row["stock_source"].as_str()).or_else(|| stock["source"].as_str()).unwrap_or_default().to_owned();
        let line = TubeLine {
            members: vec![id.to_owned()],
            label: crate::workspace::part_label(lang, id),
            material,
            stock_code,
            stock_source,
            od,
            wall_end,
            wall_middle,
            butting: kind,
            developed: m["developed_length_mm"].as_f64().unwrap_or_default(),
            stock_length,
            basis: m["basis"].as_str().unwrap_or_default().to_owned(),
            needs,
            conflict,
        };
        // A left and a right member of the same tube, size and length is one line.
        let pair = |a: &TubeLine| {
            let base = |s: &str| s.trim_end_matches("_left").trim_end_matches("_drive").to_owned();
            base(&a.members[0]) == base(id)
                && a.members[0] != id
                && (id.ends_with("_left") || id.ends_with("_drive"))
                && a.od == line.od
                && a.wall_end == line.wall_end
                && a.wall_middle == line.wall_middle
                && a.stock_code == line.stock_code
                && a.stock_length == line.stock_length
                && a.needs == line.needs
                && a.material == line.material
                && (a.developed - line.developed).abs() < 0.5
        };
        match lines.iter_mut().find(|a| pair(a)) {
            Some(existing) => existing.members.push(id.to_owned()),
            None => lines.push(line),
        }
    }
    let number = |v: Option<f64>| v.map_or(Value::Null, |v| Value::from((v * 10.0).round() / 10.0));
    let mut out = String::new();
    push_csv_header(&mut out, TUBE_COLUMNS);
    for l in lines {
        let cut = l.developed + 2.0 * allowance_mm;
        let fits = l.stock_length.map_or(Value::Null, |s| Value::from(if cut <= s + 1e-6 { "yes" } else { "no" }));
        // A pair is named by the plural ("Chainstays"); the quantity column counts it.
        let plural = match l.members[0].trim_end_matches("_left").trim_end_matches("_drive") {
            "chainstay" => Some("frame.chainStays"),
            "seatstay" => Some("frame.seatStays"),
            _ => None,
        };
        let label = match plural {
            Some(key) if l.members.len() > 1 => lang.t(key).to_string(),
            _ if l.members.len() > 1 => format!("{} ×{}", l.label, l.members.len()),
            _ => l.label,
        };
        let row = [
            Value::String(l.members.join("+")),
            Value::String(label),
            Value::from(l.members.len()),
            Value::String(l.material),
            Value::String(l.stock_code),
            Value::String(l.stock_source),
            number(l.od),
            number(l.wall_end),
            number(l.wall_middle),
            Value::from(l.butting),
            number(Some(l.developed)),
            number(Some(allowance_mm)),
            number(Some(cut)),
            number(l.stock_length),
            fits,
            Value::String(match &l.conflict {
                Some(note) if l.basis.is_empty() => note.clone(),
                Some(note) => format!("{} · {note}", l.basis),
                None => l.basis,
            }),
            Value::String(l.needs.join(";")),
        ];
        push_csv_row(&mut out, &row);
    }
    #[cfg(not(target_family = "wasm"))]
    filler_lines(&mut out, workshop, lang);
    out
}

/// #234: one line per filler alloy of the modelled fillets and beads, after
/// the tubes: its joints, the alloy and, as the basis, its nominal mass. The
/// filler lies outside the tubes, so no tube material is counted twice.
/// Joints with no automatic alloy get one more line: their names, no mass and why.
/// Native builds only (Q170): the web report has no fillers.
#[cfg(not(target_family = "wasm"))]
fn filler_lines(out: &mut String, workshop: &Value, lang: Lang) {
    let mut alloys: Vec<(&str, &str, Vec<&str>, f64)> = Vec::new();
    for joint in array(&workshop["fillers"]["joints"]) {
        let filler = &joint["filler"];
        let (Some(alloy), Some(mass)) = (filler["alloy"].as_str(), filler["mass_g"].as_f64()) else { continue };
        let id = joint["joint"].as_str().unwrap_or_default();
        match alloys.iter_mut().find(|a| a.0 == alloy) {
            Some(line) => {
                line.2.push(id);
                line.3 += mass;
            }
            None => alloys.push((alloy, filler["density_basis"].as_str().unwrap_or(alloy), vec![id], mass)),
        }
    }
    for (alloy, label, joints, mass) in alloys {
        let mut row = vec![Value::Null; TUBE_COLUMNS.len()];
        row[0] = json!(format!("filler:{}", joints.join("+")));
        row[1] = json!(label);
        row[2] = json!(joints.len());
        row[3] = json!(alloy);
        row[15] = json!(format!("filler {:.1} g: nominal fillet volume × alloy density", mass));
        out.push_str(&row.iter().map(quote).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
    let missing: Vec<&str> = array(&workshop["fillers"]["joints"])
        .iter()
        .filter(|joint| joint["filler_unavailable_reason"].is_string())
        .filter_map(|joint| joint["joint"].as_str())
        .collect();
    if !missing.is_empty() {
        let mut row = vec![Value::Null; TUBE_COLUMNS.len()];
        row[0] = json!(format!("filler:{}", missing.join("+")));
        row[1] = json!(missing.iter().map(|id| super::officina::joint_name(lang, id)).collect::<Vec<_>>().join(" + "));
        row[2] = json!(missing.len());
        row[15] = json!(lang.t("diagram.mass.filler.line"));
        out.push_str(&row.iter().map(quote).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
}

/// The tube procurement file of the open project.
fn tube_file(app: &BikeCraftApp) -> Result<FileExport, String> {
    let lang = app.lang();
    let default = super::format(app.lang(), app.settings.units, Unit::Mm, DEFAULT_ALLOWANCE_MM);
    let typed = typed_number(app, TUBE_ALLOWANCE, &default);
    // The untouched field keeps the exact default: in inches its rounded text reads back as 9.906 mm.
    let parsed = if typed == default { Some(DEFAULT_ALLOWANCE_MM) } else { super::parse(app.settings.units, Unit::Mm, &typed) };
    let allowance = parsed.filter(|v| (0.0..=200.0).contains(v)).ok_or_else(|| lang.t("tubeBom.allowanceRange").to_owned())?;
    let doc = app.doc();
    let setup = json!({"origin": "bb", "tilt_deg": 0, "head_lower_extension_mm": 0, "head_upper_extension_mm": 0});
    let mut workshop = app
        .engine
        .query("frame.workshop", json!({"document": &doc.document, "setup": setup, "fillers": true}))
        .map_err(|_| lang.t("shop.failure").to_owned())?;
    // A chosen material takes deferred texts into the file, on the web also its weights.
    if member_mass_door::has_member_materials(&doc.document) {
        if let Some((_, line)) = member_mass_door::hold(lang) {
            return Err(line);
        }
        if workshop.get("member_masses").is_none() {
            workshop["member_masses"] = (*member_mass_door::report(app).ok_or_else(|| lang.t("shop.failure").to_owned())??).clone();
        }
    }
    let csv = tube_purchase_csv(&workshop, &doc.drawing.scene["tube_details"], &doc.document, allowance, lang);
    Ok(FileExport::ready(TUBE_FILE, csv))
}

/// The tube procurement file's name.
pub const TUBE_FILE: &str = "bikecraft-tubes.csv";

fn array(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn standard_choice(app: &BikeCraftApp) -> Choice {
    Choice { active: app.settings.readings, hidden: app.settings.hidden_readings.iter().cloned().collect() }
}

fn scene(app: &BikeCraftApp) -> Result<Value, String> {
    let doc = app.doc();
    let ids = export_builder_readings(app);
    if ids.is_empty() {
        bikecraft_presentation::technical_preview(&doc.document, doc.sheet.view.id(), app.engine.resources()).map_err(|error| error.message)
    } else {
        bikecraft_presentation::technical_preview_with_readings(
            &doc.document,
            doc.sheet.view.id(),
            app.engine.resources(),
            app.lang().code(),
            &json!(ids),
        )
        .map_err(|error| error.message)
    }
}

fn canvas_size(app: &BikeCraftApp) -> [f64; 2] {
    app.probe.canvas.filter(|rect| rect.is_positive()).map_or([1440., 900.], |rect| [rect.width().into(), rect.height().into()])
}

fn draw_variant(app: &BikeCraftApp, scene: &Value, framed: bool) -> Result<Export, String> {
    let view = app.doc().sheet.view.id();
    let grid = sheet::Options::for_app(app).grid;
    // The visible parts of Disegno › Quote e note (P2).
    let mut parts = super::quote::export_profile(app, grid);
    if app.settings.flags.get("show_rider") == Some(&false) {
        parts.set_visible("rider", false);
    }
    let svg = scene["svg"].as_str().ok_or_else(|| app.lang().t("tavola.renderError").to_owned())?;
    let [width, height] = canvas_size(app);
    let bounds = if framed {
        app.probe.canvas.zip(app.doc().views[0]).map(|(rect, transform)| transform.visible(rect).map(f64::from))
    } else {
        None
    };
    // C4 places the export readings in CSS pixels. Fit the chosen raw drawing
    // in the viewport, or use the saved side view's transform for a framed image.
    let invalid = || app.lang().t("tavola.renderError").to_owned();
    let xml = Document::parse(svg).map_err(|_| invalid())?;
    let view_box = xml.root_element().attribute("viewBox").and_then(parse_view_box).ok_or_else(invalid)?;
    let mut export = export_variant::export_variant(
        scene,
        &export_variant::Options {
            view,
            language: app.lang().code(),
            parts: &parts,
            centerlines: app.doc().sheet.centerlines,
            grid,
            choice: &standard_choice(app),
            rear_clear_plan: false,
            component_selection: None,
            screen: Screen::fit(width, height, bounds.unwrap_or(view_box)),
            large_text: false,
            narrow: width < 600.,
            text_width: &|label| label.chars().count() as f64 * 7.,
            text_box: &export_variant::estimate_text_box,
        },
    )
    .map_err(|error| error.message)?;
    let framed_box = bounds.map(|bounds| bounds.map(|n| n.to_string()).join(" "));
    for variant in [&mut export.plain, &mut export.standard] {
        clean_drawing(&mut variant.svg, None).map_err(|_| invalid())?;
        clean_drawing(&mut variant.viewport_svg, framed_box.as_deref()).map_err(|_| invalid())?;
    }
    Ok(export)
}

// C4 regards display/visibility as render state. Drop hidden subtrees from
// standalone files as well, preserving the original bytes of visible nodes.
fn clean_drawing(svg: &mut String, framed_box: Option<&str>) -> Result<(), usvg::roxmltree::Error> {
    let xml = Document::parse(svg)?;
    let root = xml.root_element();
    let hidden =
        |node: usvg::roxmltree::Node<'_, '_>| node.attribute("display") == Some("none") || node.attribute("visibility") == Some("hidden");
    let removals: Vec<_> =
        root.descendants().skip(1).filter(|node| hidden(*node) && !node.ancestors().skip(1).any(hidden)).map(|node| node.range()).collect();
    let view_box = root.attributes().find(|attr| attr.name() == "viewBox").map(|attr| attr.range_value());
    for range in removals.into_iter().rev() {
        svg.replace_range(range, "");
    }
    if let Some((view_box, framed_box)) = view_box.zip(framed_box) {
        svg.replace_range(view_box, framed_box);
    }
    Ok(())
}

fn parse_view_box(text: &str) -> Option<[f64; 4]> {
    let values = text.split_whitespace().map(str::parse).collect::<Result<Vec<f64>, _>>().ok()?;
    values.try_into().ok()
}

fn selection<'a>(app: &'a BikeCraftApp, key: &str, default: &'a str) -> &'a str {
    app.panel().and_then(|panel| panel.sel.get(key)).map_or(default, String::as_str)
}

fn typed_number(app: &BikeCraftApp, key: &str, default: &str) -> String {
    app.form()
        .and_then(|form| form.fields.iter().position(|field| field.key == key))
        .and_then(|index| app.panel()?.draft.get(index))
        .cloned()
        .unwrap_or_else(|| default.to_owned())
}

fn integer(app: &BikeCraftApp, field: &str, default: &str, range: std::ops::RangeInclusive<u16>) -> Option<u16> {
    let text = typed_number(app, field, default);
    super::parse(app.settings.units, Unit::Plain, &text)
        .filter(|value| value.fract() == 0. && (f64::from(*range.start())..=f64::from(*range.end())).contains(value))
        .map(|value| value as u16)
}

fn instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    // Choice changes rebuild the form. Keep a typed resolution/width while
    // changing format or readings, and give each scope its own initial size.
    let dimension = if selection(app, "scope", "sheet") == "sheet" { "dpi" } else { "width" };
    let typed = if app.panel().is_some_and(|panel| panel.cmd == "export_png") { typed_number(app, dimension, "") } else { String::new() };
    if let Some(panel) = app.panel_mut() {
        if key == "scope" {
            panel.sel.remove("width");
            panel.sel.remove("dpi");
        } else if !typed.is_empty() {
            panel.sel.insert(dimension.into(), typed);
        }
        panel.sel.insert(key.into(), value.into());
    }
    Ok(None)
}

fn use_standards(app: &BikeCraftApp, default: bool) -> bool {
    selection(app, "standards", if default { "true" } else { "false" }) == "true"
}

fn export_builder_readings(app: &BikeCraftApp) -> Vec<&'static str> {
    if use_standards(app, app.settings.readings) {
        sheet::builder_readings(&app.settings, app.doc().sheet.view).collect()
    } else {
        Vec::new()
    }
}

fn current_sheet(app: &BikeCraftApp) -> Result<std::sync::Arc<sheet::Page>, String> {
    // drawing-sheet.js exports the standard readings as annotations on a copy;
    // the canvas sheet already carries them (P2's look), with the visible parts.
    if use_standards(app, app.settings.readings) {
        sheet::current_page(app)
    } else {
        sheet::plain_page(app)
    }
}

/// Drawing export panels that can add the shared SVG preview field.
pub fn supports_preview(cmd: &str) -> bool {
    matches!(cmd, "export_svg" | "export_dxf" | "export_png" | "export_pdf" | "export_components")
}

/// Height of the export preview, in points.
const PREVIEW_HEIGHT: f32 = 200.0;
/// Compact landscape-matched preview height for SVG and raster export panels so their
/// download CTA stays cleanly inside the body clip at both 1440×900 and 1280×800.
const COMPACT_PREVIEW_HEIGHT: f32 = 132.0;

thread_local! {
    // The last preview and the state it was drawn from: forms are rebuilt every
    // frame, the export behind a preview only when its inputs change.
    static PREVIEW: RefCell<Option<(u64, Result<String, String>)>> = const { RefCell::new(None) };
    // Set while a preview is drawn: the component preview reads the form again.
    static DRAWING: Cell<bool> = const { Cell::new(false) };
}

/// The preview field of the active drawing export panel `cmd`: the file the
/// download makes, or why there is none. Kept first so draft indices stay put.
pub fn preview_field(app: &BikeCraftApp, cmd: &str, sel: &BTreeMap<String, String>) -> Option<Field> {
    if !supports_preview(cmd) || app.panel().map(|p| p.cmd) != Some(cmd) || DRAWING.get() {
        return None;
    }
    // Unavailable views explain the specific reason once under the disabled download button.
    if sheet::view_unavailable_reason(app).is_some() {
        return None;
    }
    let key = preview_key(app, cmd, sel);
    let cached = PREVIEW.with_borrow(|last| last.as_ref().filter(|(k, _)| *k == key).map(|(_, svg)| svg.clone()));
    let svg = cached.unwrap_or_else(|| {
        DRAWING.set(true);
        let svg = preview_svg(app);
        DRAWING.set(false);
        PREVIEW.set(Some((key, svg.clone())));
        svg
    });
    let label = app.lang().t("esporta.preview").to_owned();
    let height = if matches!(cmd, "export_svg" | "export_png") { COMPACT_PREVIEW_HEIGHT } else { PREVIEW_HEIGHT };
    Some(match svg {
        Ok(svg) => Field::new("preview", label, Kind::Svg { svg, height }, ""),
        Err(error) => Field::new("preview", label, Kind::Info, error),
    })
}

fn preview_key(app: &BikeCraftApp, cmd: &str, sel: &BTreeMap<String, String>) -> u64 {
    let doc = app.doc();
    let mut h = DefaultHasher::new();
    (doc.id, doc.history.revision(), cmd, sel, app.lang().code()).hash(&mut h);
    (doc.sheet.view.id(), doc.sheet.centerlines, doc.sheet.imported().len()).hash(&mut h);
    (app.settings.readings, &app.settings.hidden_readings, app.settings.flags.get("show_rider")).hash(&mut h);
    let options = sheet::Options::for_app(app);
    options.hash(&mut h);
    super::quote::export_profile(app, options.grid).snapshot().to_string().hash(&mut h);
    // panel_content runs before the canvas gets its size. A paper PDF is
    // independent of it: alternating between the fallback and actual size
    // would solve the plain sheet twice per frame and stall input.
    if cmd != "export_pdf" {
        canvas_size(app).map(f64::to_bits).hash(&mut h);
    }
    h.finish()
}

/// SVG for the P0 preview field. Call when preparing a preview for the active
/// export panel. This returns the same sheet or drawing the download uses.
pub fn preview_svg(app: &BikeCraftApp) -> Result<String, String> {
    match app.panel().map(|p| p.cmd) {
        Some("export_components") => {
            let components = selected_components(app)?;
            let export = draw_variant(app, &scene(app)?, false)?;
            component_svg(app, &export.plain.svg, &components)
        }
        Some("export_dxf") => Ok(dxf_drawing(app)?["svg"].as_str().unwrap_or_default().into()),
        Some("export_pdf") => Ok(current_sheet(app)?.svg.clone()),
        Some("export_svg" | "export_png") => drawing_svg(app, selection(app, "scope", "sheet")),
        _ => Err(app.lang().t("core.exportFailed").into()),
    }
}

fn drawing_svg(app: &BikeCraftApp, scope: &str) -> Result<String, String> {
    if scope == "sheet" {
        return Ok(current_sheet(app)?.svg.clone());
    }
    let export = draw_variant(app, &scene(app)?, scope == "viewport")?;
    let variant = if use_standards(app, export.standard_by_default) { export.standard } else { export.plain };
    let svg = if scope == "viewport" { variant.viewport_svg } else { variant.svg };
    component_visibility(app, svg)
}

fn component_visibility(app: &BikeCraftApp, svg: String) -> Result<String, String> {
    if sheet::Options::for_app(app).show_components {
        Ok(svg)
    } else {
        bikecraft_presentation::drawing_parts::without_components(&svg).map_err(|error| error.message)
    }
}

fn dxf_drawing(app: &BikeCraftApp) -> Result<Value, String> {
    let text = |error: String| match error.as_str() {
        "Cockpit view requires a mounted front end" => app.lang().t("tavola.cockpitDxfMissing").to_owned(),
        "Cockpit view requires stem and handlebar geometry" => app.lang().t("tavola.cockpitDxfIncomplete").to_owned(),
        _ => error,
    };
    let scene = scene(app).map_err(&text)?;
    let export = draw_variant(app, &scene, false)?;
    let doc = app.doc();
    let view = doc.sheet.view.id();
    let chosen = standards::chosen(&scene, view, &standard_choice(app));
    let document = if use_standards(app, export.standard_by_default) {
        standards::export_standards(&doc.document, &chosen, Some(&export.drawn)).0.document
    } else {
        doc.document.clone()
    };
    // DXF uses the sheet linework in model space at 1:1.
    // The copy may carry the readings; the DXF names the project's revision (#256).
    let payload = json!({"document": document, "view": view, "language": app.lang().code(),
        "builder_readings": export_builder_readings(app), "revision": doc.history.revision()});
    let mut source = technical_dxf_source(&payload, app.engine.resources(), doc.sheet.centerlines).map_err(|error| text(error.message))?;
    let mut svg = source["svg"].as_str().unwrap_or_default().to_owned();
    super::quote::Look::for_doc(&app.settings, doc).apply_visibility(&mut svg);
    source["svg"] = json!(component_visibility(app, svg)?);
    Ok(source)
}

fn selected_components(app: &BikeCraftApp) -> Result<Value, String> {
    let form = app.form().unwrap_or_default();
    let ids: Vec<_> = form.fields.iter().filter(|f| f.kind == Kind::Check && f.value == "true").map(|f| f.key.as_str()).collect();
    if ids.is_empty() {
        return Err(app.lang().t("componentExport.empty").into());
    }
    Ok(json!(ids))
}

fn component_svg(app: &BikeCraftApp, svg: &str, components: &Value) -> Result<String, String> {
    component_export::filter_svg(svg, components).map_err(|error| {
        if error.path == "/payload/components" && error.message == "The selected components have no geometry in this view." {
            app.lang().t("componentExport.noGeometry").into()
        } else {
            error.message
        }
    })
}

/// The selected format's default name and encoded file, shared with the
/// export action so encoder parity can be checked without opening a dialog.
pub struct File {
    pub name: String,
    pub bytes: Vec<u8>,
}

fn sheet_name(lang: Lang, view: sheet::View, extension: &str) -> String {
    let label = file_word(view.label(lang));
    format!("{}.{extension}", file_word(&lang.f("file.sheetName", &[("view", &label)])))
}

// Studio's fileWord for the six shipped filename translations.
fn file_word(text: &str) -> String {
    let mut word = String::new();
    for c in text.to_lowercase().chars() {
        match c {
            'a'..='z' | '0'..='9' => word.push(c),
            'à' | 'á' | 'â' | 'ã' | 'ä' => word.push('a'),
            'è' | 'é' | 'ê' | 'ë' => word.push('e'),
            'ì' | 'í' | 'î' | 'ï' => word.push('i'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => word.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => word.push('u'),
            'ç' => word.push('c'),
            'ñ' => word.push('n'),
            'ß' => word.push_str("ss"),
            _ if !word.is_empty() && !word.ends_with('-') => word.push('-'),
            _ => {}
        }
    }
    word.trim_end_matches('-').into()
}

fn image_file(app: &BikeCraftApp, scope: &str) -> Result<FileExport, String> {
    use sheet_pdf::raster::{Format, Size};
    let format = match selection(app, "format", "png") {
        "jpg" => Format::Jpg,
        "bmp" => Format::Bmp,
        _ => Format::Png,
    };
    let lang = app.lang();
    let (svg, size) = if scope == "sheet" {
        let dpi = integer(app, "dpi", "150", 72..=300).ok_or_else(|| lang.t("sheet.dpiLimit").to_owned())?;
        let page = current_sheet(app)?;
        let page_mm = serde_json::from_value(page.metadata["page_mm"].clone()).map_err(|_| lang.t("tavola.renderError").to_owned())?;
        (page.svg.clone(), Size::Paper { dpi, page_mm })
    } else {
        let [w, h] = canvas_size(app);
        let default = if scope == "viewport" { format!("{w:.0}") } else { "1600".into() };
        let width_px = u32::from(integer(app, "width", &default, 1..=6000).ok_or_else(|| lang.t("export.sizeLimit").to_owned())?);
        let size = if scope == "viewport" {
            Size::Viewport { width_px, height_px: (f64::from(width_px) * h / w).round() as u32 }
        } else {
            Size::Width { width_px }
        };
        (drawing_svg(app, scope)?, size)
    };
    let view = app.doc().sheet.view;
    let extension = format.extension();
    let name = if scope == "sheet" { sheet_name(lang, view, extension) } else { format!("bikecraft-{}.{extension}", view.id()) };
    let svg = paper_svg(app, &svg)?;
    Ok(FileExport::encode(name, Job::Raster { svg, format, size, background: Some(bikecraft_ui_kit::theme::PAPER.to_array()) }))
}

fn paper_page(app: &BikeCraftApp, page: &sheet::Page) -> Result<sheet_pdf::Sheet, String> {
    Ok(sheet_pdf::Sheet { svg: paper_svg(app, &page.svg)?, page_mm: page.page_mm })
}

fn pdf_file(app: &BikeCraftApp, key: &str) -> Result<FileExport, String> {
    use sheet_pdf::batch;
    let lang = app.lang();
    if key == "download_pdf" {
        let page = current_sheet(app)?;
        let sheet = paper_page(app, &page)?;
        return Ok(FileExport::encode(sheet_name(lang, app.doc().sheet.view, "pdf"), Job::Pdf { sheets: vec![sheet] }));
    }
    let mut pages = sheet::batch_pages(app)?;
    pages[0] = current_sheet(app)?;
    let base = file_word(lang.t("file.sheetBatch"));
    if key == "download_multi_pdf" {
        let sheets = pages.iter().map(|page| paper_page(app, page)).collect::<Result<_, _>>()?;
        return Ok(FileExport::encode(format!("{base}.pdf"), Job::Pdf { sheets }));
    }
    let format = if selection(app, "archive", "pdf") == "svg" { batch::Format::Svg } else { batch::Format::Pdf };
    let entries = pages
        .iter()
        .map(|page| {
            let label = &page.label;
            let base = label.get(..label.len().saturating_sub(5));
            let suffix = base.and_then(|base| label.get(base.len()..));
            let label = if suffix.is_some_and(|suffix| suffix.eq_ignore_ascii_case(".json")) { base.unwrap_or(label) } else { label };
            Ok(batch::Entry { label: label.to_owned(), svg: paper_svg(app, &page.svg)?, sheet: page.metadata.clone() })
        })
        .collect::<Result<_, String>>()?;
    Ok(FileExport::encode(format!("{base}.zip"), Job::Archive { entries, format }))
}

fn construction_file(app: &BikeCraftApp) -> Result<FileExport, String> {
    let form = app.form().unwrap_or_default();
    let fields: Vec<_> = form.fields.iter().filter(|f| f.kind == Kind::Check && f.value == "true").map(|f| f.key.as_str()).collect();
    // construction-export.js sends the selected column ids in UI order.
    let payload = json!({"documents": [&app.doc().document], "fields": fields});
    let result = construction::from_payload(&payload, app.engine.resources()).map_err(|error| error.message)?;
    Ok(FileExport::ready(result["filename"].as_str().unwrap_or_default(), result["csv"].as_str().unwrap_or_default()))
}

/// The selected format's file: encoded here (native, tests) for parity checks.
pub fn encode(app: &BikeCraftApp, key: &str) -> Result<File, String> {
    let (name, bytes) = export(app, key)?.into_bytes()?;
    Ok(File { name, bytes })
}

/// The selected format's default name and its bytes or encoder job (U5: the web
/// build encodes in the export worker).
pub fn export(app: &BikeCraftApp, key: &str) -> Result<FileExport, String> {
    let out = export_member(app, key)?;
    Ok(crate::family_files::identify(&app.doc().document, out))
}

fn export_member(app: &BikeCraftApp, key: &str) -> Result<FileExport, String> {
    let view = app.doc().sheet.view;
    let lang = app.lang();
    let scope = selection(app, "scope", "sheet");
    match key {
        "download_svg" => {
            let name = if scope == "sheet" { sheet_name(lang, view, "svg") } else { format!("bikecraft-{}.svg", view.id()) };
            Ok(FileExport::ready(name, paper_svg(app, &drawing_svg(app, scope)?)?))
        }
        "download_dxf" => {
            let source = dxf_drawing(app)?;
            let text = |key: &str| source[key].as_str().unwrap_or_default().to_owned();
            let job = Job::Dxf { svg: text("svg"), view: text("view"), revision: text("revision") };
            Ok(FileExport::encode(format!("bikecraft-{}.dxf", view.id()), job))
        }
        "download_image" => image_file(app, scope),
        "download_pdf" | "download_multi_pdf" | "download_zip" => pdf_file(app, key),
        "download_construction" => construction_file(app),
        "download_components_svg" => Ok(FileExport::ready(format!("bikecraft-{}.svg", view.id()), paper_svg(app, &preview_svg(app)?)?)),
        "download_components_bom" => {
            let components = selected_components(app)?;
            let report = component_export::filter_inventory(&app.doc().drawing.scene["mass_properties"], &components)
                .map_err(|error| error.message)?;
            if array(&report["inventory"]).is_empty() {
                return Err(lang.t("esporta.noBom").into());
            }
            Ok(FileExport::ready("bikecraft-components.csv", mass_csv(&report, &[])))
        }
        "download_tubes" => tube_file(app),
        "download_bom" => {
            let scene = &app.doc().drawing.scene;
            let report = &scene["mass_properties"];
            if report.is_null() {
                return Err(lang.t("esporta.noBom").into());
            }
            Ok(FileExport::ready("bikecraft-distinta.csv", mass_csv(report, &catalog_evidence(scene, lang))))
        }
        _ => Err(lang.t("core.exportFailed").into()),
    }
}

fn action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == "parts.retry" {
        crate::forms::member_mass_door::retry();
        return Ok(None);
    }
    if key == SWITCH_TO_SIDE {
        sheet::select_view(app, sheet::View::Side);
        let mut target = None;
        if let Some(form) = app.form() {
            for (i, f) in form.fields.iter().enumerate() {
                if !f.enabled {
                    continue;
                }
                if f.key.starts_with("download_") {
                    target = Some(i);
                    break;
                }
                if target.is_none() && matches!(f.kind, Kind::Check) {
                    target = Some(i);
                }
            }
        }
        if let Some(panel) = app.panel_mut() {
            panel.focus = target;
        }
        return Ok(None);
    }
    if key == "reset_columns" {
        if let Some(panel) = app.panel_mut() {
            panel.sel.clear();
        }
        app.reset_draft();
        return Ok(None);
    }
    let file = export(app, key)?;
    export_job::save(app, file, None)?;
    let size_field = if selection(app, "scope", "sheet") == "sheet" { "dpi" } else { "width" };
    let size = typed_number(app, size_field, "");
    if !size.is_empty() {
        app.form_select(size_field, size);
    } else if let Some(panel) = app.panel_mut() {
        panel.error = None;
    }
    Ok(None)
}

/// studio.js massCatalogEvidence. Object iteration follows the preview's order.
pub fn catalog_evidence(scene: &Value, lang: Lang) -> Vec<Value> {
    scene["drivetrain"]["catalog"]
        .as_object()
        .into_iter()
        .flat_map(|catalog| catalog.values())
        .flat_map(|row| {
            row["unofficial_values"].as_object().into_iter().flatten().map(move |(field, item)| {
                let mut evidence = json!({
                    "component_id": row["id"], "component_name": row["name"], "field": field,
                    "provenance": "third_party", "label": lang.t("catalogEvidence.unofficial"),
                });
                if let (Some(target), Some(source)) = (evidence.as_object_mut(), item.as_object()) {
                    target.extend(source.clone());
                }
                evidence
            })
        })
        .collect()
}

fn compact_json(value: &Value) -> String {
    // Reuse the host's JS number printing and JS object key order. Strip the
    // pretty printer's layout whitespace, keeping whitespace in strings.
    let mut in_string = false;
    let mut escaped = false;
    bikecraft_host::json::pretty(value)
        .chars()
        .filter(|&ch| {
            if in_string {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_string = false;
                }
                true
            } else {
                in_string = ch == '"';
                !ch.is_ascii_whitespace()
            }
        })
        .collect()
}

fn quote(value: &Value) -> String {
    let value_text = match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) => bikecraft_host::json::js_number(n.as_f64().unwrap_or_default()),
        _ => value.to_string(),
    };
    // JavaScript trimStart uses BOM as whitespace and excludes NEL.
    let whitespace = |c: char| (c.is_whitespace() && c != '\u{0085}') || c == '\u{feff}';
    let needs_prefix = value.is_string()
        && (value_text.chars().take_while(|c| whitespace(*c)).any(|ch| matches!(ch, '\t' | '\r' | '\n'))
            || value_text.trim_start_matches(whitespace).starts_with(['=', '+', '-', '@', '−']));
    let prefix = if needs_prefix { "'" } else { "" };
    format!("\"{prefix}{}\"", value_text.replace('"', "\"\""))
}

fn push_csv_row(out: &mut String, values: &[Value]) {
    for (i, value) in values.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&quote(value));
    }
    out.push_str("\r\n");
}

fn push_csv_header(out: &mut String, columns: &[&str]) {
    for (i, column) in columns.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('"');
        out.push_str(column);
        out.push('"');
    }
    out.push_str("\r\n");
}

/// studio.js massCsv, including its optional cable and catalogue columns,
/// spreadsheet escaping and CRLF line endings. Reused by the 3D reports.
pub fn mass_csv(report: &Value, evidence: &[Value]) -> String {
    const BASE: &[&str] = &[
        "row_type",
        "id",
        "label",
        "category",
        "variant",
        "quantity",
        "status",
        "unit_mass_g",
        "known_mass_g",
        "mass_min_g",
        "mass_max_g",
        "center_x_mm",
        "center_y_mm",
        "center_z_mm",
        "record_json",
    ];
    let cables: &[&str] = if array(&report["inventory"]).iter().any(|row| row.get("preset_id").is_some()) {
        &["preset_id", "preset_revision", "nominal_length_mm", "route_status", "routing"]
    } else {
        &[]
    };
    let catalog: &[&str] =
        if evidence.is_empty() { &[] } else { &["catalog_field", "catalog_value", "catalog_notice", "catalog_citations_json"] };
    let columns = [BASE, cables, catalog].concat();
    let mut output = String::new();
    push_csv_header(&mut output, &columns);
    let mut values = Vec::new();
    for (kind, key) in [("inventory", "inventory"), ("orphan", "orphan_components"), ("load", "loads")] {
        for row in array(&report[key]) {
            values.clear();
            values.push(Value::from(kind));
            for &k in &BASE[1..9] {
                values.push(row[k].clone());
            }
            for i in 0..2 {
                values.push(row["mass_interval_g"][i].clone());
            }
            for i in 0..3 {
                values.push(row["center_mm"][i].clone());
            }
            values.push(if row["record"].is_null() { Value::Null } else { Value::String(compact_json(&row["record"])) });
            for &k in cables {
                values.push(row[k].clone());
            }
            for _ in catalog {
                values.push(Value::Null);
            }
            push_csv_row(&mut output, &values);
        }
    }
    for entry in evidence {
        values.clear();
        for &col in &columns {
            values.push(match col {
                "row_type" => Value::from("catalog"),
                "id" => entry["component_id"].clone(),
                "label" => entry["component_name"].clone(),
                "status" => Value::from(if entry["note_only"] == true { "reference_only" } else { "active" }),
                "catalog_field" => entry["field"].clone(),
                "catalog_value" => entry["citations"][0]["printed"].clone(),
                "catalog_notice" => entry["label"].clone(),
                "catalog_citations_json" => Value::String(compact_json(&entry["citations"])),
                _ => Value::Null,
            });
        }
        push_csv_row(&mut output, &values);
    }
    output
}
