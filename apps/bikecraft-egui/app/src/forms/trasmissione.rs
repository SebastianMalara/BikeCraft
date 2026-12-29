//! Drivetrain editing, configuration and indexing studies.

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use super::{no_instant, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, PlotSeries, TreeGroup, TreeRow, Unit};
use crate::app::BikeCraftApp;
use crate::i18n::Lang;

#[path = "../widgets/drive_grid.rs"]
mod drive_grid;
use drive_grid::{Edit, Grid, MAX_TEETH, MIN_TEETH};
#[path = "trasmissione/configurator.rs"]
pub mod lazy_drive;
pub use lazy_drive as configurator;
pub(crate) mod drive_door;
mod lazy_drive_table;

/// Whether the ribbon and the command search offer the drivetrain lab (#183).
/// Off until the lab says what it does and what Apply changes; its panel and
/// tests stay, and `open_command("drive_lab")` still opens it.
pub const DRIVE_LAB: bool = false;

#[rustfmt::skip]
pub const PANELS: &[Panel] = &[
    Panel { cmd: configurator::CMD, frame_lock: false, build: configurator_form, apply: no_edit, instant: no_instant, action: attach },
    Panel { cmd: "chainrings", frame_lock: false, build: gears, apply: apply_gears, instant: active_gear, action: gear_action },
    Panel { cmd: "cranks", frame_lock: false, build: cranks, apply: geometry, instant: no_instant, action: attach },
    Panel { cmd: "chain", frame_lock: false, build: chain, apply: apply_chain, instant: no_instant, action: attach },
    Panel { cmd: "chainline", frame_lock: false, build: chainline, apply: apply_chainline, instant: no_instant, action: attach },
    Panel { cmd: "derailleurs", frame_lock: false, build: derailleurs, apply: apply_derailleurs, instant: no_instant, action: attach },
    Panel { cmd: "pedals", frame_lock: false, build: pedals, apply: geometry, instant: no_instant, action: attach },
    Panel { cmd: "drive_lab", frame_lock: false, build: lab, apply: apply_lab, instant: lab_instant, action: lab_action },
    Panel { cmd: "gear_table", frame_lock: false, build: gear_table, apply: no_edit, instant: no_instant, action: attach },
    Panel { cmd: "drive_compat", frame_lock: false, build: compatibility, apply: no_edit, instant: no_instant, action: attach },
];

/// The configurator draws its own window ([`configurator::window`]); its form
/// only marks the panel as a window.
fn configurator_form(c: &Ctx) -> Form {
    use super::componenti::deferred::{self, Status};
    let mut form = Form { window: true, ..Default::default() };
    let status = deferred::module_status();
    if status == Status::Ready {
        form.notes.push(c.t("driveConfig.system"));
    } else {
        deferred::waiting_form(&mut form, status, c.t("driveConfig.loading"), c.t("driveConfig.loadFailed"), c.t("parts.retry"));
    }
    form
}

fn no_edit(_: &Draft) -> Outcome {
    Ok(None)
}

fn array(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn value(v: &Value) -> String {
    match v {
        Value::Null => "—".into(),
        Value::String(s) => s.clone(),
        _ => v.to_string(),
    }
}

fn index(v: &Value) -> usize {
    v.as_u64().unwrap_or_default() as usize
}

fn rows(c: &Ctx, labels: &[&str], data: Vec<Vec<String>>) -> Field {
    Field::new("table", "", Kind::Table { columns: labels.iter().map(|label| c.t(label)).collect(), rows: data }, "")
}

fn options(c: &Ctx, values: &[(&str, &str)]) -> Vec<(String, String)> {
    values.iter().map(|(id, label)| (id.to_string(), c.t(label))).collect()
}

fn button(c: &Ctx, key: &str, label: &str) -> Field {
    Field::new(key, c.t(label), Kind::Button, "")
}

fn installed(c: &Ctx, form: &mut Form) -> bool {
    if !c.scene()["drivetrain"]["parameters"].is_object() {
        // The notice names the button under it.
        form.notes.push(c.lang.f("driveWizard.missingHelp", &[("setup", c.lang.t("driveWizard.title"))]));
        form.push(button(c, "attach", "driveWizard.title"));
        // Only the button, which opens the configurator: nothing to apply here.
        form.read_only = true;
        return false;
    }
    true
}

fn attach(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == "parts.retry" {
        super::componenti::deferred::retry_module();
        return Ok(None);
    }
    app.open_command("drive_wizard");
    Ok(None)
}

/// What `key` holds in the open panel `cmd`, and what it showed before typing.
fn typed<'a>(c: &'a Ctx<'_>, cmd: &str, key: &str) -> Option<(&'a str, &'a str)> {
    let p = c.app.panel().filter(|p| p.cmd == cmd)?;
    let i = p.draft_keys.iter().position(|k| k == key)?;
    Some((p.draft.get(i)?, p.draft_base.get(i)?))
}

fn drive<'a>(c: &'a Ctx<'_>) -> &'a Value {
    &c.scene()["drivetrain"]["parameters"]
}

// studio.js: drivetrainChanges → previewPayload. A drivetrain-only edit
// leaves the frame solver's mode and values out of the request.
fn geometry_changes(d: &Draft, changes: Value) -> Outcome {
    geometry_changes_on(d, d.doc(), changes)
}

fn geometry_changes_on(d: &Draft, doc: &Value, changes: Value) -> Outcome {
    let mut payload = json!({
        "document":doc, "changes":{}, "wheel_changes":{},
        "drivetrain_changes":changes,
    });
    if d.doc()["front_end"].is_object() {
        payload["front_end_changes"] = json!({});
    }
    if !array(&d.scene()["constraints"]["locked_fields"]).is_empty() {
        payload["ground_targets"] = json!({});
    }
    d.engine().operation("project.geometry", payload).map(Some)
}

fn geometry(d: &Draft) -> Outcome {
    geometry_changes(d, Value::Object(d.pairs().into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}

fn dimensions(c: &Ctx, id: &'static str, specs: &[(&str, Unit)]) -> Form {
    let mut form = Form::default();
    if installed(c, &mut form) {
        form.diagram = Some(id);
        for (letter, &(key, unit)) in ('A'..='Z').zip(specs) {
            form.push(c.num(key, &format!("drive.{key}"), unit, drive(c)[key].as_f64()).letter(letter));
        }
    }
    form
}

fn cranks(c: &Ctx) -> Form {
    dimensions(
        c,
        "cranks",
        &[
            ("crank_length_mm", Unit::Mm),
            ("q_factor_mm", Unit::Mm),
            ("cadence_rpm", Unit::Plain),
            ("crank_phase_deg", Unit::Deg),
            ("crank_arm_width_mm", Unit::Mm),
            ("crank_arm_thickness_mm", Unit::Mm),
            ("spindle_diameter_mm", Unit::Mm),
        ],
    )
}

fn pedals(c: &Ctx) -> Form {
    dimensions(c, "pedals", &[("pedal_length_mm", Unit::Mm), ("pedal_width_mm", Unit::Mm), ("pedal_thickness_mm", Unit::Mm)])
}

#[derive(Clone, Copy)]
struct GearPart {
    key: &'static str,
    selection: &'static str,
    grid: &'static str,
    limit: usize,
    thickness: f64,
    step: f64,
    first: f64,
    outward: f64,
    presets: &'static [(&'static str, &'static [u64])],
}

const RINGS: GearPart = GearPart {
    key: "chainrings",
    selection: "selected_chainring",
    grid: "ring",
    limit: 3,
    thickness: 3.0,
    step: 5.0,
    first: 47.5,
    outward: 1.0,
    presets: &[("gravel1x", &[40]), ("mtb1x", &[32]), ("road2x", &[50, 34]), ("gravel2x", &[46, 30]), ("touring3x", &[48, 36, 26])],
};
const COGS: GearPart = GearPart {
    key: "cassette",
    selection: "selected_cog",
    grid: "cog",
    limit: 14,
    thickness: 2.0,
    step: 4.0,
    first: 42.0,
    outward: -1.0,
    presets: &[
        ("road", &[11, 12, 13, 14, 15, 17, 19, 21, 24, 28, 32]),
        ("gravel", &[11, 13, 15, 17, 19, 21, 24, 28, 32, 36, 42]),
        ("mtb", &[11, 13, 15, 18, 21, 24, 28, 32, 36, 42, 50]),
        ("mtb12", &[10, 12, 14, 16, 18, 21, 24, 28, 32, 36, 42, 52]),
    ],
};
const BOLTS: &[(&str, &str, Unit, f64)] = &[
    ("count", "drive.count", Unit::Plain, 4.0),
    ("bolt_circle_mm", "drive.bolt_circle_mm", Unit::Mm, 64.0),
    ("head_diameter_mm", "drive.head_diameter_mm", Unit::Mm, 10.0),
    ("inward_projection_mm", "drive.inward_projection_mm", Unit::Mm, 3.0),
    ("phase_offset_deg", "drive.phase_offset_deg", Unit::Deg, 0.0),
];

fn part(key: &str) -> GearPart {
    if key == COGS.key {
        COGS
    } else {
        RINGS
    }
}

fn gear_part(c: &Ctx) -> GearPart {
    part(&c.sel("part", RINGS.key))
}

fn teeth(v: &Value) -> u64 {
    v["teeth"].as_u64().unwrap_or(0)
}

impl GearPart {
    fn tooth_order(self, count: u64) -> u64 {
        if self.key == RINGS.key {
            u64::MAX - count
        } else {
            count
        }
    }

    // Studio's finish follows the selected row identity through a stable sort.
    fn finish(self, rows: Vec<Value>, selected_index: usize) -> Value {
        let mut ordered: Vec<_> = rows.into_iter().enumerate().collect();
        ordered.sort_by_key(|(_, row)| self.tooth_order(teeth(row)));
        let selected = ordered.iter().position(|(i, _)| *i == selected_index).unwrap_or(0);
        json!({self.key:ordered.into_iter().map(|(_, row)| row).collect::<Vec<_>>(), self.selection:selected})
    }

    // drivetrain-grid-model.js: placeChainline; preserve the physical ordering
    // where it fits, then search the same half-millimetre offsets for any free slot.
    fn place(self, rows: &[Value], count: u64, thickness: f64, preferred: Option<f64>) -> Option<f64> {
        let below = rows.iter().filter(|r| teeth(r) < count).min_by_key(|r| std::cmp::Reverse(teeth(r)));
        let above = rows.iter().filter(|r| teeth(r) > count).min_by_key(|r| teeth(r));
        let line = |r: &Value| r["chainline_mm"].as_f64().unwrap_or_default();
        let lower = below.map(line);
        let upper = above.map(line);
        let mut bases = Vec::new();
        bases.extend(preferred);
        bases.extend(lower.zip(upper).map(|(a, b)| (a + b) / 2.0));
        bases.extend(lower.map(|v| v + self.outward * self.step));
        bases.extend(upper.map(|v| v - self.outward * self.step));
        bases.push(self.first);
        let candidates = (0..300).flat_map(|offset| {
            let offset = f64::from(offset) / 2.0;
            bases.iter().flat_map(move |base| [base + offset, base - offset])
        });
        let mut free = candidates.filter(|v| {
            (0.0..150.0).contains(v)
                && rows.iter().all(|r| (line(r) - v).abs() >= (r["thickness_mm"].as_f64().unwrap_or_default() + thickness) / 2.0 - 1e-9)
        });
        let first = free.next()?;
        let in_order = |v: &f64| {
            lower.is_none_or(|lo| self.outward * v > self.outward * lo) && upper.is_none_or(|hi| self.outward * v < self.outward * hi)
        };
        Some((std::iter::once(first).chain(free).find(in_order).unwrap_or(first) * 1000.0).round() / 1000.0)
    }

    fn preset(self, app: &BikeCraftApp, drive: &Value, counts: &[u64], clear: bool) -> Result<Value, String> {
        let mut current: Vec<_> = if clear { Vec::new() } else { array(&drive[self.key]).iter().cloned().enumerate().collect() };
        current.sort_by_key(|(_, row)| self.tooth_order(teeth(row)));
        let active = index(&drive[self.selection]);
        let rank = current.iter().position(|(i, _)| *i == active).unwrap_or(0);
        if counts.is_empty() || counts.len() > self.limit || counts.iter().any(|n| !(MIN_TEETH..=MAX_TEETH).contains(n)) {
            return Err(gear_error(app, "driveGrid.range", 0));
        }
        let mut wanted = counts.to_vec();
        wanted.sort_by_key(|n| self.tooth_order(*n));
        let mut next: Vec<_> = current.into_iter().zip(&wanted).map(|((_, row), &n)| retarget(drive, row, n)).collect();
        for &n in wanted.iter().skip(next.len()) {
            next.push(self.new_row(app, &next, n)?);
        }
        let selected = rank.min(next.len() - 1);
        Ok(self.finish(next, selected))
    }

    // drivetrain-grid-model.js: moveElement preserves row data while finding
    // a free chainline. Explicit chainline edits leave placement to the core.
    fn moved_row(self, app: &BikeCraftApp, drive: &Value, list: &[Value], i: usize, n: u64, place: bool) -> Result<Value, String> {
        let row = &list[i];
        if teeth(row) == n {
            return Ok(row.clone());
        }
        let others: Vec<_> = list.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, r)| r.clone()).collect();
        if others.iter().any(|r| teeth(r) == n) {
            return Err(gear_error(app, "driveGrid.occupied", n));
        }
        let mut next = retarget(drive, row.clone(), n);
        if place {
            next["chainline_mm"] = json!(self
                .place(&others, n, next["thickness_mm"].as_f64().unwrap_or(self.thickness), next["chainline_mm"].as_f64())
                .ok_or_else(|| app.lang().t("quickDrive.noSpace").to_string())?);
        }
        Ok(next)
    }

    fn new_row(self, app: &BikeCraftApp, rows: &[Value], n: u64) -> Result<Value, String> {
        let line = self.place(rows, n, self.thickness, None).ok_or_else(|| app.lang().t("drive.noSpace").to_string())?;
        Ok(json!({"teeth":n,"chainline_mm":line,"thickness_mm":self.thickness}))
    }
}

fn retarget(drive: &Value, mut row: Value, count: u64) -> Value {
    let pitch = drive["chain_pitch_mm"].as_f64().unwrap_or(12.7) / (std::f64::consts::PI / count as f64).sin();
    if teeth(&row) != count && row["outer_diameter_mm"].as_f64().is_some_and(|d| d + 1e-9 < pitch) {
        row.as_object_mut().unwrap().remove("outer_diameter_mm");
    }
    row["teeth"] = json!(count);
    row
}

fn gear_rows(c: &Ctx, p: GearPart) -> Vec<(String, String)> {
    array(&drive(c)[p.key])
        .iter()
        .enumerate()
        .map(|(i, row)| (i.to_string(), c.lang.f("drive.gearTeeth", &[("count", &teeth(row).to_string())])))
        .collect()
}

pub(crate) const GRID_FIELD: &str = "drivetrain_grid";
pub(crate) const GRID_HEIGHT: f32 = 340.0;

fn gears(c: &Ctx) -> Form {
    if !drive(c).is_object() {
        let mut f = Form::default();
        installed(c, &mut f);
        return f;
    }
    let mut f = Form { window: true, ..Form::default() };
    f.push(Field::new(GRID_FIELD, "", Kind::Heading, ""));
    f.heading(&c.t("driveGrid.dimensions"));
    let p = gear_part(c);
    f.push(
        c.choice("part", "p3.part", options(c, &[(RINGS.key, "drive.chainrings"), (COGS.key, "drive.cassette")]), p.key)
            .behaviour(Behaviour::Instant),
    );
    f.diagram = Some(if p.key == RINGS.key { "chainrings" } else { "chainrings-cassette" });
    gear_dimensions(c, &mut f, p);
    f
}

fn grid_cleared(app: &BikeCraftApp, p: GearPart) -> bool {
    app.panel()
        .and_then(|panel| panel.sel.get(&format!("cleared/{}", p.key)))
        .is_some_and(|revision| revision == app.doc().history.revision())
}

pub(crate) fn draw_grid(app: &BikeCraftApp, ui: &mut egui::Ui) -> Option<String> {
    let doc = app.doc();
    let drive = &doc.document["drivetrain"];
    let lang = app.lang();
    let revision = doc.history.revision();
    let id = egui::Id::unique(("drive-grid", doc.id));
    ui.label(egui::RichText::new(lang.t("p3.grid_hint")).color(app.tokens.text_dim));
    let mut action = None;
    for (p, home, placeholder) in [(RINGS, 38, 50), (COGS, 9, 11)] {
        let counts: Vec<_> = array(&drive[p.key]).iter().map(teeth).collect();
        let grid = Grid {
            id: id.with(p.key),
            revision,
            lang,
            name: p.grid,
            counts: &counts,
            selected: index(&drive[p.selection]),
            cleared: grid_cleared(app, p),
            limit: p.limit,
            home,
            placeholder,
            presets: p.presets,
        };
        if let Some(edit) = grid.show(ui) {
            action = Some(format!("grid/{}/{}", p.key, edit.encode()));
        }
    }

    let ring = &drive[RINGS.key][index(&drive[RINGS.selection])];
    let cog = &drive[COGS.key][index(&drive[COGS.selection])];
    let metric = &doc.drawing.scene["drivetrain"]["metrics"]["selected"]["ratio"];
    if !grid_cleared(app, RINGS) && !grid_cleared(app, COGS) && !ring.is_null() && !cog.is_null() {
        let ratio = lang.number(metric.as_f64().unwrap_or_else(|| teeth(ring) as f64 / teeth(cog) as f64), 2);
        let internal = drive["catalog"]["internal_drive"].is_object() || drive["hub_drive"].is_object() || drive["crank_drive"].is_object();
        let text = if internal {
            format!("{} · {ratio}", lang.t("drive.ratio"))
        } else {
            lang.f("quickDrive.ratio", &[("front", &value(&ring["teeth"])), ("rear", &value(&cog["teeth"])), ("ratio", &ratio)])
        };
        ui.strong(text);
    }
    let status = app.panel().filter(|p| p.sel.get("grid_revision").is_some_and(|r| r == revision)).and_then(|p| p.sel.get("grid_status"));
    drive_grid::status(ui, status.map(String::as_str), app.panel().and_then(|p| p.error.as_deref()));
    action
}

fn gear_dimensions(c: &Ctx, f: &mut Form, p: GearPart) {
    let drivetrain = drive(c);
    let active = index(&drivetrain[p.selection]);
    let row_index =
        c.sel("row", &active.to_string()).parse::<usize>().ok().filter(|&i| i < array(&drivetrain[p.key]).len()).unwrap_or(active);
    let row = &drivetrain[p.key][row_index];
    f.push(c.choice("row", &format!("driveGrid.{}.title", p.grid), gear_rows(c, p), &row_index.to_string()).behaviour(Behaviour::Selector));
    if row_index != active {
        f.push(button(c, "make_active", "p3.make_active"));
    }
    f.push(c.num("teeth", &format!("driveWizard.edit.{}", p.grid), Unit::Plain, row["teeth"].as_f64()).letter('A'));
    for (letter, (field, label)) in ('B'..='D').zip([
        ("chainline_mm", "drive.chainline_mm"),
        ("thickness_mm", "drive.thickness_mm"),
        ("outer_diameter_mm", "drive.outerDiameter"),
    ]) {
        f.push(c.num(field, label, Unit::Mm, row[field].as_f64()).letter(letter));
    }
    if p.key == RINGS.key {
        f.push(c.check("bolts", "drive.boltEnable", row["bolt_heads"].is_object()));
        for (letter, &(key, label, unit, default)) in ('E'..='I').zip(BOLTS) {
            f.push(c.num(&format!("bolts/{key}"), label, unit, row["bolt_heads"][key].as_f64().or(Some(default))).letter(letter));
        }
    }
}

fn selected_row(app: &BikeCraftApp, p: GearPart, drive: &Value) -> usize {
    app.panel()
        .and_then(|panel| panel.sel.get("row"))
        .and_then(|r| r.parse().ok())
        .filter(|&i| i < array(&drive[p.key]).len())
        .unwrap_or_else(|| index(&drive[p.selection]))
}

fn gear_error(app: &BikeCraftApp, key: &str, n: u64) -> String {
    app.lang().f(key, &[("count", &n.to_string()), ("min", "8"), ("max", "100")])
}

fn apply_gears(d: &Draft) -> Outcome {
    let p = part(&d.sel("part", RINGS.key));
    let drive = &d.scene()["drivetrain"]["parameters"];
    let mut list = array(&drive[p.key]).to_vec();
    let i = selected_row(d.app, p, drive);
    let Some(row) = list.get_mut(i) else { return Ok(None) };
    for key in ["chainline_mm", "thickness_mm", "outer_diameter_mm"] {
        if let Some(v) = d.get(key) {
            row[key] = v.clone();
        }
    }
    if d.get("bolts").is_some() || d.touched("bolts/") {
        row["bolt_heads"] = if d.text("bolts").as_deref() == Some("true") || d.touched("bolts/") && d.get("bolts") != Some(&json!(false)) {
            Value::Object(
                BOLTS
                    .iter()
                    .map(|&(key, _, unit, _)| {
                        let field = format!("bolts/{key}");
                        let val = d.num(&field, unit);
                        (key.to_string(), if key == "count" { integer(val) } else { json!(val) })
                    })
                    .collect(),
            )
        } else {
            Value::Null
        };
    }
    if d.get("teeth").is_none() {
        return geometry_changes(d, json!({p.key:list}));
    }
    let n = d
        .num("teeth", Unit::Plain)
        .filter(|n| n.fract() == 0.0 && (8.0..=100.0).contains(n))
        .ok_or_else(|| gear_error(d.app, "driveGrid.range", 0))? as u64;
    list[i] = p.moved_row(d.app, drive, &list, i, n, d.get("chainline_mm").is_none())?;
    drive_edit(d.app, d.doc(), p.finish(list, index(&drive[p.selection]))).map(Some)
}

// studio.js: bindDrivetrainGrid's commit callback calls commitProjectEdit
// with "assembly.drivetrain" and these changes against the saved document.
fn drive_edit(app: &BikeCraftApp, doc: &Value, changes: Value) -> Result<Value, String> {
    app.engine.operation("assembly.drivetrain", json!({"document":doc,"changes":changes}))
}

fn active_gear(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    if let Some(panel) = app.panel_mut().filter(|_| key == "part") {
        panel.sel.remove("row");
        panel.sel.insert("part".into(), value.into());
    }
    Ok(None)
}

fn gear_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == "attach" {
        return attach(app, key);
    }
    if key == "make_active" {
        let p = part(app.panel().and_then(|p| p.sel.get("part")).map_or(RINGS.key, String::as_str));
        let drive = &app.doc().document["drivetrain"];
        return grid_edit(app, p, Edit::Select(selected_row(app, p, drive)));
    }
    let Some((part_key, encoded)) = key.strip_prefix("grid/").and_then(|key| key.split_once('/')) else { return Ok(None) };
    let Some(edit) = Edit::decode(encoded) else { return Ok(None) };
    grid_edit(app, part(part_key), edit)
}

fn grid_status(app: &mut BikeCraftApp, revision: String, status: String) {
    if let Some(panel) = app.panel_mut() {
        panel.sel.insert("grid_revision".into(), revision);
        panel.sel.insert("grid_status".into(), status);
    }
}

fn grid_edit(app: &mut BikeCraftApp, p: GearPart, edit: Edit) -> Outcome {
    if matches!(edit, Edit::Undo | Edit::Redo) {
        let history = &app.doc().history;
        let target = match edit {
            Edit::Undo if history.can_undo() => history.current() - 1,
            Edit::Redo if history.can_redo() => history.current() + 1,
            _ => return Ok(None),
        };
        if let Some(panel) = app.panel_mut() {
            panel.sel.retain(|key, _| !key.starts_with("grid_") && !key.starts_with("cleared/"));
        }
        app.go_to(target);
        return Ok(None);
    }
    let cleared = grid_cleared(app, p);
    let lang = app.lang();
    let label = |suffix: &str| format!("driveGrid.{}.{suffix}", p.grid);
    let clear_key = format!("cleared/{}", p.key);
    if matches!(edit, Edit::Clear | Edit::UndoClear | Edit::Cancel) {
        let revision = app.doc().history.revision().to_owned();
        if let Some(panel) = app.panel_mut() {
            match edit {
                Edit::Clear => {
                    panel.sel.insert(clear_key, revision.clone());
                }
                Edit::UndoClear => {
                    panel.sel.remove(&clear_key);
                }
                _ => {}
            }
        }
        let message = match edit {
            Edit::Clear => label("cleared"),
            Edit::UndoClear => "driveGrid.clearedUndone".into(),
            _ => "driveGrid.cancelled".into(),
        };
        grid_status(app, revision, lang.t(&message).into());
        app.reset_draft();
        return Ok(None);
    }

    let doc = &app.doc().document;
    let drive = &doc["drivetrain"];
    let active = index(&drive[p.selection]);
    let mut list = array(&drive[p.key]).to_vec();
    let with_count = |suffix, count: u64| lang.f(&label(suffix), &[("count", &count.to_string())]);
    let validate = |n| {
        if (MIN_TEETH..=MAX_TEETH).contains(&n) {
            Ok(())
        } else {
            Err(gear_error(app, "driveGrid.range", n))
        }
    };
    let (change, message) = match edit {
        Edit::Select(i) if !cleared && i < list.len() => {
            if i == active {
                grid_status(app, app.doc().history.revision().into(), with_count("selected", teeth(&list[i])));
                app.reset_draft();
                return Ok(None);
            }
            (json!({p.selection:i}), with_count("selected", teeth(&list[i])))
        }
        Edit::Move(i, n) if !cleared && i < list.len() => {
            validate(n)?;
            let previous = teeth(&list[i]);
            if n == previous {
                return Ok(None);
            }
            list[i] = p.moved_row(app, drive, &list, i, n, true)?;
            (p.finish(list, active), lang.f(&label("moved"), &[("from", &previous.to_string()), ("count", &n.to_string())]))
        }
        Edit::Remove(i) if !cleared && i < list.len() => {
            if list.len() <= 1 {
                return Err(lang.t(&label("minimum")).into());
            }
            let removed = teeth(&list.remove(i));
            let kept = if i < active { active - 1 } else { active.min(list.len() - 1) };
            (p.finish(list, kept), with_count("removed", removed))
        }
        Edit::Add(n) => {
            validate(n)?;
            if cleared {
                list.clear();
            }
            if list.len() >= p.limit {
                return Err(lang.f(&label("limit"), &[("max", &p.limit.to_string())]));
            }
            if list.iter().any(|r| teeth(r) == n) {
                return Err(gear_error(app, "driveGrid.occupied", n));
            }
            list.push(p.new_row(app, &list, n)?);
            (p.finish(list, if cleared { 0 } else { active }), with_count("added", n))
        }
        Edit::Preset(i) if i < p.presets.len() => {
            let (id, counts) = p.presets[i];
            (
                p.preset(app, drive, counts, cleared)?,
                lang.f("driveGrid.presetApplied", &[("preset", lang.t(&label(&format!("preset.{id}"))))]),
            )
        }
        _ => return Ok(None),
    };
    let next = drive_edit(app, doc, change)?;
    grid_status(app, bikecraft_host::json::revision(&next), message);
    if let Some(panel) = app.panel_mut() {
        if part(panel.sel.get("part").map_or(RINGS.key, String::as_str)).key == p.key {
            panel.sel.remove("row");
        }
        panel.sel.retain(|key, _| !key.starts_with("cleared/"));
    }
    Ok(Some(next))
}

fn chainline(c: &Ctx) -> Form {
    use std::fmt::Write;
    let mut f = Form::default();
    if !installed(c, &mut f) {
        f.heading(&c.t("line.none"));
        return f;
    }
    let metrics = &c.scene()["drivetrain"]["metrics"];
    let q = drive(c)["q_factor_mm"].as_f64().unwrap_or_default();
    let n = |key: &str| metrics[key].as_f64().unwrap_or_default();
    let front = [n("front_chainline_selected_mm"), n("front_chainline_mean_mm")];
    let rear = [n("rear_chainline_selected_mm"), n("rear_chainline_mean_mm")];
    let scale = 116. / front.into_iter().chain(rear).map(f64::abs).fold(q / 2., f64::max).max(1.);
    let signed = |v: f64| format!("{}{}", if v < 0. { "−" } else { "+" }, c.mm(Some(v.abs())));
    let face = scale * q / 2.;
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 180" font-size="14" fill="#24392d">
<path d="M150 5V154" stroke="#324539" stroke-dasharray="8 3 2 3"/>
<path d="M{} 125h{}v19H{}ZM{} 116v37m{} 0v-37" fill="#c6d9cd" stroke="#324539" stroke-width="2"/>
<path d="M{} 153h{}" stroke="#324539"/><text x="150" y="173" text-anchor="middle">Q {}</text>"##,
        150. - face,
        2. * face,
        150. - face,
        150. - face,
        2. * face,
        150. - face,
        2. * face,
        c.mm(Some(q))
    );
    // Two tracks per sprocket keep a coincident selection and mean legible.
    for (i, pair) in [front, rear].into_iter().enumerate() {
        for (j, v) in pair.into_iter().enumerate() {
            let y = 16 + i * 58 + j * 23;
            let x = 150. + v * scale;
            let stroke = if j == 0 {
                r##"stroke="#20756c" stroke-width="3""##
            } else {
                r##"stroke="#88562f" stroke-dasharray="4 3" stroke-width="2""##
            };
            write!(svg, r#"<path d="M150 {y}H{x}m0-8v16" {stroke}/><text x="45" y="{}">{}</text>"#, y + 5, signed(v)).unwrap();
        }
    }
    svg.push_str("</svg>");
    let title = format!("{} · + {}", c.t("line.rear"), c.t("plan.drive"));
    let legend = format!("━━ {}   ┄┄ {}", c.t("line.gear"), c.t("line.mean"));
    let marks = vec![('A', [0.07, 0.15]), ('B', [0.07, 0.47])];
    f.push(Field::new("chainline_view", title, Kind::Diagram { svg, height: 188., marks }, "").hint(legend));
    for (p, value, letter) in [(RINGS, front[0], 'A'), (COGS, rear[0], 'B')] {
        // No rule of the panel's own: the core's range for a chain line is the one rule.
        f.push(c.num(p.key, &format!("mounted.{}", p.key), Unit::Mm, Some(value)).letter(letter));
    }
    let offset = n("chainline_offset_mm");
    let side = if offset < 0. { "plan.left" } else { "plan.drive" };
    let mut shown = signed(offset);
    if offset != 0. {
        write!(shown, " · {}", c.t(side)).unwrap();
    }
    f.info("offset", &c.t("p3.chainline_offset"), shown);
    f.info("front_mean", &c.t("p3.front_mean"), signed(front[1]));
    f.info("rear_mean", &c.t("p3.rear_mean"), signed(rear[1]));
    f.info("q_factor", &c.t("library.field.q_factor_mm"), c.mm(Some(q)));
    f.notes.push(c.t("drive.chainlineHelp"));
    f
}

fn apply_chainline(d: &Draft) -> Outcome {
    let drive = &d.scene()["drivetrain"]["parameters"];
    let mut changes = json!({});
    for p in [RINGS, COGS] {
        if let Some(v) = d.get(p.key) {
            changes[p.key] = drive[p.key].clone();
            changes[p.key][index(&drive[p.selection])]["chainline_mm"] = v.clone();
        }
    }
    geometry_changes(d, changes)
}

fn integer(n: Option<f64>) -> Value {
    match n {
        Some(n) if n.fract() == 0.0 && n >= i64::MIN as f64 && n < i64::MAX as f64 => json!(n as i64),
        Some(n) => json!(n), // Leave fractional values for the core to reject.
        None => Value::Null,
    }
}

const SIZING: &[(&str, &str)] = &[("derailleur", "sizing.derailleur"), ("single_speed", "sizing.single"), ("belt", "sizing.belt")];

fn chain(c: &Ctx) -> Form {
    let mut f = dimensions(c, "chain", &[("chain_pitch_mm", Unit::Mm)]);
    if f.diagram.is_none() {
        return f;
    }
    let sizing = &drive(c)["sizing"];
    let mode = sizing["mode"].as_str().unwrap_or("derailleur");
    f.push(c.choice("mode", "sizing.mode", options(c, SIZING), mode));
    f.push(c.num("extra_pairs", "sizing.extra", Unit::Plain, sizing["extra_pairs"].as_f64()).letter('B'));
    f.push(c.num("belt_pitch_mm", "sizing.pitch", Unit::Mm, sizing["belt_pitch_mm"].as_f64().or(Some(11.0))).letter('C'));
    f.push(
        Field::new(
            "belt_teeth",
            c.t("sizing.counts"),
            Kind::Text,
            array(&sizing["belt_teeth"]).iter().map(value).collect::<Vec<_>>().join(", "),
        )
        .letter('D'),
    );
    // The mode chosen in the panel turns fields on and off, and the shared draft reader
    // skips a field that is off: drawing, checking and applying cannot disagree. A
    // catalogue belt works in belt mode only (`DriveSizing::validate`), so it locks both.
    let locked = !sizing["gates"].is_null();
    let belt = locked || typed(c, "chain", "mode").map_or(mode, |(text, _)| text) == "belt";
    for field in &mut f.fields {
        let why = match field.key.as_str() {
            "mode" | "belt_pitch_mm" | "belt_teeth" if locked => "sizing.locked",
            "belt_pitch_mm" | "belt_teeth" if !belt => "sizing.beltOnly",
            "extra_pairs" if belt => "sizing.chainOnly",
            _ => continue,
        };
        field.enabled = false;
        field.hint = Some(c.t(why));
    }
    sizing_results(c, &mut f, &c.scene()["drivetrain"]["metrics"]["sizing"]);
    f
}

fn sizing_results(c: &Ctx, f: &mut Form, sizing: &Value) {
    if !sizing.is_object() {
        return;
    }
    let status = sizing["status"].as_str().unwrap_or_default();
    let pair = c.lang.f("sizing.pair", &[("front", &value(&sizing["front_teeth"])), ("rear", &value(&sizing["rear_teeth"]))]);
    match status {
        "not_coplanar" => f.notes.push(c.lang.f("sizing.notCoplanar", &[("pair", &pair)])),
        "overlapping_sprockets" => f.notes.push(c.lang.f("sizing.overlap", &[("pair", &pair)])),
        _ if sizing["mode"] == "belt" => {
            if sizing["candidate_basis"] == "gates_catalog" {
                f.notes.push(c.lang.f(
                    "sizing.gates.summary",
                    &[
                        ("pair", &pair),
                        ("line", &value(&sizing["gates"]["product_line"])),
                        ("status", c.lang.t(&format!("sizing.gates.{status}"))),
                    ],
                ));
            } else {
                let basis = if sizing["candidate_basis"] == "theoretical" { "sizing.theoretical" } else { "sizing.entered" };
                f.notes.push(
                    c.lang.f("sizing.nominal", &[("pair", &pair), ("value", &value(&sizing["nominal_teeth"])), ("basis", c.lang.t(basis))]),
                );
            }
            f.push(rows(
                c,
                &["sizing.counts", "p3.length", "p3.center_distance", "p3.fit_status"],
                array(&sizing["candidates"])
                    .iter()
                    .map(|row| {
                        let range = match (&row["tensioning_range_ok"], &row["within_travel"]) {
                            (Value::Bool(true), _) => "sizing.gates.verified",
                            (Value::Bool(false), _) => "sizing.gates.incompatible",
                            (_, Value::Bool(true)) => "sizing.withinTravel",
                            (_, Value::Bool(false)) => "sizing.outsideTravel",
                            _ => "sizing.gates.unknown",
                        };
                        vec![
                            value(row.get("part_number").unwrap_or(&row["teeth"])),
                            c.mm(row["length_mm"].as_f64()),
                            c.mm(row["center_distance_mm"].as_f64()),
                            c.t(range),
                        ]
                    })
                    .collect(),
            ));
        }
        _ => {
            let warning = if status == "below_minimum" { c.lang.t("sizing.below") } else { "" };
            f.notes.push(c.lang.f(
                "sizing.chain",
                &[
                    ("pair", &pair),
                    ("count", &value(&sizing["links"])),
                    ("minimum", &value(&sizing["minimum_links"])),
                    ("warning", warning),
                ],
            ));
            if let Some(distance) = sizing["fixed_chain_fit"]["center_distance_mm"].as_f64() {
                f.info("sizing_distance", &c.t("p3.center_distance"), c.mm(Some(distance)));
            }
        }
    }
    let travel = &sizing["travel"];
    let key = if travel["kind"] == "slider" { "sizing.slider" } else { "sizing.fixed" };
    f.notes.push(c.lang.f(
        key,
        &[
            ("current", &decimal(c.lang, &sizing["center_distance_mm"], 2)),
            ("min", &decimal(c.lang, &travel["min_mm"], 2)),
            ("max", &decimal(c.lang, &travel["max_mm"], 2)),
            ("offset", &decimal(c.lang, &sizing["chainline_offset_mm"], 2)),
        ],
    ));
}

fn apply_chain(d: &Draft) -> Outcome {
    let sizing = &d.scene()["drivetrain"]["parameters"]["sizing"];
    let mut out = json!({});
    if let Some(pitch) = d.get("chain_pitch_mm") {
        out["chain_pitch_mm"] = pitch.clone();
    }
    // A refusal is about a value, not about the mode that brought it in.
    if let Some((field, _)) = d.edits.iter().find(|(f, _)| f.key != "mode") {
        d.field_error(&field.key, String::new());
    }
    if d.edits.iter().any(|(f, _)| f.key != "chain_pitch_mm") {
        let mut next = if sizing.is_object() {
            sizing.clone()
        } else {
            json!({"mode":"derailleur","extra_pairs":null,"belt_pitch_mm":11,"belt_teeth":[]})
        };
        // Only fields of the chosen mode are edits (see `chain`); the others keep their saved values.
        d.text("mode").into_iter().for_each(|mode| next["mode"] = mode.into()); // no field, no change
        if let Some(pitch) = d.get("belt_pitch_mm") {
            next["belt_pitch_mm"] = pitch.clone();
        }
        if let Some(text) = d.get("belt_teeth").and_then(Value::as_str) {
            let counts: Vec<_> =
                text.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|s| !s.is_empty()).map(str::parse::<u64>).collect();
            let valid = counts.iter().flatten().copied().collect::<std::collections::BTreeSet<_>>();
            if counts.len() != valid.len() || counts.len() > 30 || valid.iter().any(|n| !(8..=1000).contains(n)) {
                return Err(d.field_error("belt_teeth", d.app.lang().t("sizing.invalidCounts").into()));
            }
            next["belt_teeth"] = json!(counts.into_iter().flatten().collect::<Vec<_>>());
        }
        if d.get("extra_pairs").is_some() {
            next["extra_pairs"] = integer(d.num("extra_pairs", Unit::Plain));
        }
        out["sizing"] = next;
    }
    geometry_changes(d, out)
}

pub(crate) const FRONT: &[(&str, &str, Unit, f64)] = &[
    ("mount_height_mm", "frontShift.height", Unit::Mm, 105.0),
    ("direct_spacing_mm", "frontShift.spacing", Unit::Mm, 22.0),
    ("pitch_gap_mm", "frontShift.pitchGap", Unit::Mm, 4.0),
    ("cage_length_mm", "frontShift.cageLength", Unit::Mm, 65.0),
    ("cage_width_mm", "frontShift.cageWidth", Unit::Mm, 12.0),
    ("cage_angle_deg", "frontShift.cageAngle", Unit::Deg, 20.0),
    ("cage_yaw_deg", "frontShift.cageYaw", Unit::Deg, 0.0),
];
pub(crate) const REAR: &[(&str, &str, Unit, f64)] = &[
    ("pitch_gap_mm", "rearShift.pitchGap", Unit::Mm, 8.0),
    ("cage_length_mm", "rearShift.pulleySpacing", Unit::Mm, 75.0),
    ("cage_angle_deg", "rearShift.cageAngle", Unit::Deg, 35.0),
    ("guide_angle_deg", "rearShift.upperAngle", Unit::Deg, 20.0),
    ("guide_teeth", "rearShift.upperTeeth", Unit::Plain, 11.0),
    ("tension_teeth", "rearShift.lowerTeeth", Unit::Plain, 11.0),
];

pub(crate) fn derailleur_row_hint(lang: Lang, front: bool, family: &str, cage_on: bool, single_ring: bool, key: &str) -> Option<String> {
    if key == "clamp_diameter_mm" {
        return None;
    }
    let hint_key = if family == "none" {
        "diagram.derailleurs.state_absent_row"
    } else if front && key == "direct_spacing_mm" && family != "direct" {
        "diagram.derailleurs.state_direct_only"
    } else if front && matches!(key, "pitch_gap_mm" | "cage_length_mm" | "cage_width_mm" | "cage_angle_deg" | "cage_yaw_deg") {
        if !cage_on {
            "diagram.derailleurs.state_cage_hidden"
        } else if single_ring {
            "diagram.derailleurs.state_single_ring"
        } else {
            return None;
        }
    } else {
        return None;
    };
    lang.has(hint_key).then(|| lang.t(hint_key).to_owned())
}

fn derailleurs(c: &Ctx) -> Form {
    let mut f = Form::default();
    if !installed(c, &mut f) {
        return f;
    }
    let side = c.sel("side", "front_derailleur");
    let front = side == "front_derailleur";
    f.diagram = Some(if front { "derailleur_front" } else { "derailleur_rear" });
    let drive = drive(c);
    let pose = &drive[&side];
    let resolved = &c.scene()["drivetrain"][&side];
    let family_val = if front {
        pose["mount_family"].as_str().unwrap_or("none")
    } else if pose.is_null() {
        "none"
    } else {
        "study"
    };
    let cage_on = pose["show_cage"] != false;
    let single_ring = array(&drive["chainrings"]).len() < 2;
    f.push(
        c.choice(
            "side",
            "p3.part",
            options(c, &[("front_derailleur", "drive.frontDerailleur"), ("rear_derailleur", "drive.rearDerailleur")]),
            &side,
        )
        .behaviour(Behaviour::Selector),
    );
    part_fields(c, &mut f, &side);
    if front {
        f.push(c.choice(
            "family",
            "drive.frontMount",
            options(c, &[("none", "common.absent"), ("braze_on", "drive.brazeOn"), ("clamp", "drive.clamp"), ("direct", "drive.direct")]),
            pose["mount_family"].as_str().unwrap_or("none"),
        ));
        f.push(c.check("show_cage", "drive.showCage", pose["show_cage"] != false));
        f.push(c.choice(
            "swing",
            "drive.shiftMotion",
            options(c, &[("radial_and_lateral", "drive.radialLateral"), ("lateral", "drive.lateral")]),
            pose["swing"].as_str().unwrap_or("radial_and_lateral"),
        ));
        let mount = &resolved["mount"];
        let key = match mount["status"].as_str() {
            Some("resolved") if mount["clamp_diameter_mm"].is_number() => "frontShift.clampDiameter",
            Some("resolved") => "frontShift.positioned",
            Some("outside_seat_tube") => "frontShift.outside",
            Some("clamp_requires_straight_round_tube") => "frontShift.needsRound",
            _ => "",
        };
        if !key.is_empty() {
            f.notes.push(c.lang.f(key, &[("value", &decimal(c.lang, &mount["clamp_diameter_mm"], 2))]));
        }
        let key = match resolved["cage_status"].as_str() {
            Some("hidden") => "frontShift.hidden",
            Some("requires_multiple_chainrings") => "frontShift.needsRing",
            Some("resolved") => "frontShift.metrics",
            _ => "",
        };
        if !key.is_empty() {
            f.notes.push(c.lang.f(
                key,
                &[
                    ("count", &value(&drive["chainrings"][index(&resolved["active_chainring_index"])]["teeth"])),
                    ("gap", &decimal(c.lang, &resolved["active_pitch_gap_mm"], 2)),
                ],
            ));
        }
    } else {
        f.push(c.choice(
            "family",
            "drive.rearMounted",
            options(c, &[("none", "common.absent"), ("study", "drive.study")]),
            if pose.is_null() { "none" } else { "study" },
        ));
        if resolved.is_object() {
            f.notes.push(c.lang.f(
                "rearShift.metrics",
                &[
                    ("count", &value(&drive["cassette"][index(&drive["selected_cog"])]["teeth"])),
                    ("gap", &decimal(c.lang, &resolved["pitch_gap_mm"], 1)),
                    ("spacing", &decimal(c.lang, &resolved["cage_length_mm"], 1)),
                ],
            ));
            let route = &resolved["route"];
            let key = match route["status"].as_str() {
                Some("resolved") => "rearShift.route",
                Some("overlapping_pitch_circles") => "rearShift.overlap",
                Some("obstructed_projection") => "rearShift.obstructed",
                _ => "",
            };
            if !key.is_empty() {
                f.notes.push(c.lang.f(key, &[("length", &decimal(c.lang, &route["length_mm"], 1))]));
            }
        }
    }
    for (letter, &(key, copy, unit, default)) in ('A'..='Z').zip(if front { FRONT } else { REAR }) {
        let mut field = c.num(key, copy, unit, pose[key].as_f64().or(Some(default))).letter(letter);
        if let Some(hint) = derailleur_row_hint(c.lang, front, family_val, cage_on, single_ring, key) {
            field = field.hint(hint);
        }
        f.push(field);
    }
    f
}

fn apply_derailleurs(d: &Draft) -> Outcome {
    // front-derailleur.js / rear-derailleur.js: changes.
    let side = d.sel("side", "front_derailleur");
    let front = side == "front_derailleur";
    let part = d.edits.iter().any(|(f, _)| PART_FIELDS.contains(&f.key.as_str()));
    let doc = if part { bind_part(d, &side)? } else { d.doc().clone() };
    if d.edits.iter().all(|(f, _)| PART_FIELDS.contains(&f.key.as_str())) {
        return Ok((doc != *d.doc()).then_some(doc));
    }
    let scene = &d.scene()["drivetrain"]["parameters"][&side];
    let saved = if part && doc["drivetrain"][&side].is_object() { &doc["drivetrain"][&side] } else { scene };
    let family = d.text("family").unwrap_or_default();
    if family == "none" {
        return if saved.is_null() { Ok(part.then_some(doc)) } else { geometry_changes_on(d, &doc, json!({side: null})) };
    }
    let cage = d.text("show_cage").as_deref() == Some("true");
    let mut pose = json!({});
    if front {
        pose = json!({"mount_family":family,"show_cage":cage,"swing":d.text("swing")});
    }
    for &(key, _, unit, default) in if front { FRONT } else { REAR } {
        let read = !front || key == "mount_height_mm" || if key == "direct_spacing_mm" { family == "direct" } else { cage };
        let number = if read && d.get(key).is_some() { d.num(key, unit) } else { saved[key].as_f64().or(Some(default)) };
        pose[key] = if unit == Unit::Plain { integer(number) } else { json!(number) };
    }
    geometry_changes_on(d, &doc, json!({side:pose}))
}

/// The catalogue fields of the Derailleurs panel: the model, its mount on this
/// frame and (front, clamp band) the clamp diameter.
const PART_FIELDS: &[&str] = &["model", "mount", "clamp_diameter_mm"];

/// The catalogue model bound to `side` (`front_derailleur` or `rear_derailleur`).
fn bound_model<'a>(doc: &'a Value, side: &str) -> &'a str {
    doc["drivetrain"]["catalog"][format!("{side}_id")].as_str().or(doc["component_presets"][side]["id"].as_str()).unwrap_or("")
}

fn mount_ids(r: &Value) -> Vec<&str> {
    array(&r["drivetrain"]["mounts"]).iter().filter_map(Value::as_str).collect()
}

fn has_mount_control(r: &Value) -> bool {
    !mount_ids(r).is_empty()
}

fn has_clamp_control(side: &str, r: &Value, mount: &str) -> bool {
    side == "front_derailleur" && has_mount_control(r) && mount == "clamp_band"
}

/// The model in use and the choice of every catalogue model of this kind, so a
/// part can be picked even when the configurator's speed filter leaves it out
/// (a 12-speed derailleur on an 11-speed cassette); Compatibility then says
/// what does not match.
fn part_fields(c: &Ctx, f: &mut Form, side: &str) {
    let doc = &c.app.doc().document;
    let chosen = bound_model(doc, side);
    let mut models: Vec<(String, String)> =
        records().iter().filter(|r| r["kind"] == side).map(|r| (value(&r["id"]), bikecraft_core::drive_config::product_name(r))).collect();
    models.sort_by(|a, b| a.1.cmp(&b.1));
    models.insert(0, (String::new(), c.t("driveParts.noModel")));
    f.push(c.choice("model", "driveParts.model", models, chosen));
    let r = record(chosen);
    if r.is_null() {
        f.notes.push(c.lang.f("driveParts.modelHelp", &[("place", c.lang.t(&format!("cmd.{}", configurator::CMD)))]));
        return;
    }
    f.notes.push(c.lang.f(
        "driveParts.modelData",
        &[("name", &bikecraft_core::drive_config::product_name(r)), ("data", &drive_door::key_data(c.lang, r).unwrap_or_else(|| "…".into()))],
    ));
    let catalog = &doc["drivetrain"]["catalog"];
    if has_mount_control(r) {
        let mounts = mount_ids(r);
        let mut choices: Vec<(String, String)> = mounts.iter().map(|m| (m.to_string(), c.t(&format!("driveParts.mount.{m}")))).collect();
        choices.insert(0, (String::new(), c.t("driveParts.mountUnknown")));
        let mount = catalog[format!("{side}_mount")].as_str().unwrap_or("");
        f.push(c.choice("mount", "driveWizard.mount", choices, mount));
        if has_clamp_control(side, r, mount) {
            f.push(
                c.num("clamp_diameter_mm", "driveWizard.clampDiameter", Unit::Mm, catalog["front_clamp_diameter_mm"].as_f64()).letter('H'),
            );
        }
    }
    let status = c.scene()["drivetrain"]["catalog"][side]["status"].as_str().unwrap_or("unknown");
    if status != "compatible" {
        f.notes.push(c.lang.f("driveParts.fitNote", &[("place", c.lang.t("cmd.drive_compat"))]));
    }
}

/// Bind the chosen model (or none) with its mount, as the configurator does: the
/// catalogue binding, then the mount and clamp diameter in the drivetrain's catalogue.
fn bind_part(d: &Draft, side: &str) -> Result<Value, String> {
    let model = d.text("model").unwrap_or_default();
    let mut doc = d.doc().clone();
    if model.is_empty() {
        // `get_mut`: indexing would add a null `component_presets` the core rejects.
        if let Some(presets) = doc.get_mut("component_presets").and_then(Value::as_object_mut) {
            presets.remove(side);
        }
    } else if model != bound_model(&doc, side) {
        doc = d.engine().operation("component.catalog_apply", json!({"document":doc,"slot":side,"snapshot":{"id":model}}))?;
    }
    let mut catalog = doc["drivetrain"]["catalog"].as_object().cloned().unwrap_or_default();
    let mount_key = format!("{side}_mount");
    if side == "front_derailleur" {
        catalog.remove("front_clamp_diameter_mm");
    }
    catalog.remove(&mount_key);
    if model.is_empty() {
        catalog.remove(&format!("{side}_id"));
    } else {
        // A mount the new model does not list is dropped.
        let mount = d.text("mount").unwrap_or_default();
        if mount_ids(record(&model)).contains(&mount.as_str()) {
            if mount == "clamp_band" {
                if let Some(diameter) = d.num("clamp_diameter_mm", Unit::Mm) {
                    catalog.insert("front_clamp_diameter_mm".into(), json!(diameter));
                }
            }
            catalog.insert(mount_key, json!(mount));
        }
    }
    let catalog = if catalog.is_empty() { Value::Null } else { Value::Object(catalog) };
    if catalog == doc["drivetrain"]["catalog"] && doc != *d.doc() {
        return Ok(doc);
    }
    drive_edit(d.app, &doc, json!({"catalog":catalog}))
}

fn decimal(lang: crate::i18n::Lang, v: &Value, digits: usize) -> String {
    v.as_f64().map_or_else(|| value(v), |n| lang.number(n, digits))
}

fn gear_table(c: &Ctx) -> Form {
    let mut f = Form { read_only: true, ..Form::default() };
    if !installed(c, &mut f) {
        return f;
    }
    drive_door::gear_table(c, &mut f);
    f
}

fn check_label(key: &str) -> &str {
    match key {
        "rear_speeds" => "driveWizard.rearSpeeds",
        "crankset_rear_speeds" => "driveWizard.cranksetSpeeds",
        "front_speeds" => "driveWizard.frontSpeeds",
        "largest_ring" => "driveWizard.largestRing",
        "largest_cog" => "driveWizard.largestCog",
        "smallest_cog" => "driveWizard.smallestCog",
        "capacity" => "driveWizard.capacity",
        "front_difference" => "driveWizard.frontDifference",
        "chainline" => "driveWizard.chainline",
        "mount" => "driveWizard.mount",
        "clamp_diameter" => "driveWizard.clampDiameter",
        "shift_ecosystem" => "driveWizard.ecosystem",
        "chain_speeds" => "driveWizard.chainSpeeds",
        "cassette_chain" => "driveWizard.cassetteChain",
        "crankset_chain" => "driveWizard.cranksetChain",
        "front_derailleur_chain" => "driveWizard.frontChain",
        "rear_derailleur_chain" => "driveWizard.rearChain",
        "external_sprockets" => "driveCheck.external_sprockets",
        "primary_ratio" => "driveCheck.primary_ratio",
        "gearbox_mount" => "driveCheck.gearbox_mount",
        "gearbox_clearance" => "driveCheck.gearbox_clearance",
        "rear_old" => "driveCheck.rear_old",
        "rear_dropout" => "driveCheck.rear_dropout",
        "rear_axle" => "driveCheck.rear_axle",
        "rear_axle_diameter" => "driveCheck.rear_axle_diameter",
        "rear_torque_reaction" => "driveCheck.rear_torque_reaction",
        "drive_line" => "driveCheck.drive_line",
        "axle_interface" => "driveCheck.axle_interface",
        "cassette_pairing" => "driveCheck.cassette_pairing",
        "front_chainring_min" => "driveCheck.front_chainring_min",
        "cassette_range_and_ebike" => "driveCheck.cassette_range_and_ebike",
        "motor_torque" => "driveCheck.motor_torque",
        "ebike_application" => "driveCheck.ebike_application",
        "brake_and_torque_support" => "driveCheck.brake_and_torque_support",
        "shell_standard" => "driveCheck.shell_standard",
        "shell_width" => "driveCheck.shell_width",
        "shell_bore" => "driveCheck.shell_bore",
        "chamfer_diameter" => "driveCheck.chamfer_diameter",
        "mount_mode" => "driveCheck.mount_mode",
        "torque_reaction" => "driveCheck.torque_reaction",
        "chainring_interface" => "driveCheck.chainring_interface",
        "belt" => "driveCheck.belt",
        "front_sprocket" => "driveCheck.front_sprocket",
        "rear_sprocket" => "driveCheck.rear_sprocket",
        "frame_opening" => "driveCheck.frame_opening",
        "beltline" => "driveCheck.beltline",
        "application" => "driveCheck.application",
        "tensioner" => "driveCheck.tensioner",
        "center_distance_and_travel" => "driveCheck.center_distance_and_travel",
        _ => "",
    }
}

const MARKED_CHECK_KEYS: [&str; 15] = [
    "rear_speeds",
    "crankset_rear_speeds",
    "front_speeds",
    "largest_ring",
    "largest_cog",
    "smallest_cog",
    "capacity",
    "front_difference",
    "chainline",
    "clamp_diameter",
    "chain_speeds",
    "cassette_chain",
    "crankset_chain",
    "front_derailleur_chain",
    "rear_derailleur_chain",
];

fn fit_value(v: &Value) -> String {
    match v {
        Value::Array(values) => values.iter().map(fit_value).collect::<Vec<_>>().join(" / "),
        Value::Object(_) => match (v.get("min").filter(|v| !v.is_null()), v.get("max").filter(|v| !v.is_null())) {
            (Some(lo), Some(hi)) if lo != hi => format!("{}–{}", value(lo), value(hi)),
            (Some(lo), Some(_)) => value(lo),
            (Some(lo), None) => format!("≥ {}", value(lo)),
            (None, Some(hi)) => format!("≤ {}", value(hi)),
            _ => "—".into(),
        },
        _ => value(v),
    }
}

/// The panel that sets what a check needs, using the same condition that creates the control.
fn check_place(slot: &str, key: &str, rec: &Value, doc: &Value) -> Option<&'static str> {
    let drive = &doc["drivetrain"];
    let line_is_belt = drive["sizing"]["mode"] == "belt";
    let rings_len = array(&drive["chainrings"]).len();
    let cogs_len = array(&drive["cassette"]).len();
    let internal = record(drive["catalog"]["internal_drive"]["id"].as_str().unwrap_or(""));
    let sys = bikecraft_core::drive_config::system_type(internal);
    let rear_is_cassette = !matches!(sys, "gearbox" | "hub" | "cvt_hub") && cogs_len > 1;
    let rear_is_hub_cassette = matches!(sys, "hub" | "cvt_hub") && bikecraft_core::drive_config::is_classified(internal);
    let front_is_rings = !matches!(sys, "gearbox" | "bottom_bracket");
    match key {
        "mount" if matches!(slot, "front_derailleur" | "rear_derailleur") => has_mount_control(rec).then_some("derailleurs"),
        "clamp_diameter" if slot == "front_derailleur" => {
            let mount = drive["catalog"]["front_derailleur_mount"].as_str().unwrap_or("");
            has_clamp_control("front_derailleur", rec, mount).then_some("derailleurs")
        }
        "chainline" if slot != "internal_drive" => Some("chainline"),
        "drive_line" if slot == "internal_drive" => {
            // Configure writes frame_fit.drive_line when an internal drive is selected.
            // Skip if already declared, or if the catalogue lacks both chainline and beltline (e.g. Rohloff).
            let declared = drive["catalog"]["frame_fit"]["drive_line"].as_str().is_some_and(|s| !s.is_empty());
            let has_cat_line = rec["dimensions_mm"]["chainline"].is_number() || rec["dimensions_mm"]["beltline"].is_number();
            (!declared && has_cat_line && matches!(sys, "hub" | "cvt_hub" | "gearbox")).then_some(configurator::CMD)
        }
        "rear_old" if slot == "internal_drive" => matches!(sys, "hub" | "cvt_hub").then_some(configurator::CMD),
        "axle_interface" if slot == "internal_drive" => {
            // Wheels edits wheels.rear.axle_diameter_mm only when the rear wheel is mounted.
            let wheel_mounted = doc["wheels"]["rear"].is_object();
            let wheel_axle = doc["wheels"]["rear"]["axle_diameter_mm"].as_f64();
            let frame_axle = drive["catalog"]["frame_fit"]["rear_axle_diameter_mm"].as_f64();
            let req_axle = rec["dimensions_mm"]["axle_diameter"].as_f64();
            let wheel_can_fix = match (frame_axle, wheel_axle, req_axle) {
                (Some(f), Some(w), _) if (f - w).abs() > 1e-6 => true,
                (None, Some(w), Some(r)) if (w - r).abs() > 1e-6 => true,
                (None, None, Some(_)) => true,
                _ => false,
            };
            (wheel_mounted && wheel_can_fix).then_some("wheels")
        }
        "shell_width" if slot == "internal_drive" => {
            (rec["drivetrain"]["fit"]["bb_shell_width_mm"][0].is_number() && rec["drivetrain"]["fit"]["bb_shell_width_mm"][1].is_number())
                .then_some("sections")
        }
        "front_chainring_min" if slot == "internal_drive" => (!line_is_belt).then_some(configurator::CMD),
        "external_sprockets" | "primary_ratio" if slot == "internal_drive" => Some(configurator::CMD),
        "frame_opening" | "tensioner" if slot == "gates" => line_is_belt.then_some(configurator::CMD),
        _ if slot == "chain" => (!line_is_belt && rear_is_cassette).then_some(configurator::CMD),
        _ if slot == "rear_derailleur" => rear_is_cassette.then_some(configurator::CMD),
        _ if slot == "front_derailleur" => (rings_len > 1).then_some(configurator::CMD),
        _ if slot == "cassette" => (rear_is_cassette || rear_is_hub_cassette).then_some(configurator::CMD),
        _ if slot == "crankset" => (!line_is_belt && front_is_rings).then_some(configurator::CMD),
        _ => None,
    }
}

fn missing(v: &Value) -> bool {
    v.is_null() || v.as_array().is_some_and(Vec::is_empty) || v.as_object().is_some_and(|o| o.values().all(Value::is_null))
}

/// Every check that is not a pass: failing ones first, then warnings, then the
/// unverified ones, each with what is missing or wrong and the panel to fix it in.
/// A mount check's value by its name ("UDH with hanger"), not its catalogue id.
fn mount_value(c: &Ctx, v: &Value) -> String {
    match v {
        Value::String(m) => c.t(&format!("driveParts.mount.{m}")),
        Value::Array(all) => all.iter().map(|m| mount_value(c, m)).collect::<Vec<_>>().join(" / "),
        _ => fit_value(v),
    }
}

/// "Project: 11 · Catalogue: 12", the two sides of a check in one line.
fn compat_values(c: &Ctx, project: &str, catalog: &str) -> String {
    format!("{}: {project} · {}: {catalog}", c.t("driveCompat.project"), c.t("driveCompat.catalog"))
}

/// Real project/catalogue values for status-only internal_drive checks, matching the core's exact inputs.
fn derived_compat_values(c: &Ctx, slot: &str, key: &str, rec: &Value, verdict: &str) -> Option<String> {
    if slot != "internal_drive" {
        return None;
    }
    let doc = &c.app.doc().document;
    let drive = &doc["drivetrain"];
    let fit = &rec["drivetrain"]["fit"];
    let dims = &rec["dimensions_mm"];
    let frame_fit = &drive["catalog"]["frame_fit"];
    let pair = |proj: Option<String>, cat: Option<String>| match (proj, cat) {
        (Some(p), Some(k)) => Some(compat_values(c, &p, &k)),
        (Some(p), None) => Some(format!("{}: {p}", c.t("driveCompat.project"))),
        (None, Some(k)) => Some(format!("{}: {k}", c.t("driveCompat.catalog"))),
        (None, None) => None,
    };
    match key {
        "axle_interface" => {
            let req = dims["axle_diameter"].as_f64();
            let obs = frame_fit["rear_axle_diameter_mm"].as_f64().or_else(|| doc["wheels"]["rear"]["axle_diameter_mm"].as_f64());
            pair(obs.map(|v| c.mm(Some(v))), req.map(|v| c.mm(Some(v))))
        }
        "rear_axle_diameter" => {
            // Legacy path (drivetrain_catalog.rs:672-682) does not read wheels.rear.axle_diameter_mm.
            let req = dims["axle_diameter"].as_f64();
            let obs = frame_fit["rear_axle_diameter_mm"].as_f64();
            pair(obs.map(|v| c.mm(Some(v))), req.map(|v| c.mm(Some(v))))
        }
        "shell_width" => {
            let (low, high) = (fit["bb_shell_width_mm"][0].as_f64()?, fit["bb_shell_width_mm"][1].as_f64()?);
            let obs = c.scene()["effective_geometry"]["bb_width"].as_f64().or_else(|| doc["frame"]["geometry"]["bb_width"].as_f64())?;
            let cat = if (low - high).abs() <= 1e-6 {
                c.mm(Some(low))
            } else {
                format!("{}–{} {}", c.units.format(low, c.lang), c.units.format(high, c.lang), c.units.suffix())
            };
            Some(compat_values(c, &c.mm(Some(obs)), &cat))
        }
        "drive_line" => {
            let sys = bikecraft_core::drive_config::system_type(rec);
            if !matches!(sys, "hub" | "cvt_hub" | "gearbox") {
                return None;
            }
            let declared = frame_fit["drive_line"].as_str().filter(|s| !s.is_empty());
            let field = match declared {
                Some("chain") => "chainline",
                Some("belt") => "beltline",
                _ if !dims["chainline"].is_number() && !dims["beltline"].is_number() => {
                    if drive["sizing"]["mode"] == "belt" { "beltline" } else { "chainline" }
                }
                _ => return None,
            };
            if dims[field].is_number() {
                return None;
            }
            let measured = if sys == "gearbox" {
                array(&drive["chainrings"]).get(index(&drive["selected_chainring"])).and_then(|r| r["chainline_mm"].as_f64())
            } else {
                array(&drive["cassette"]).get(index(&drive["selected_cog"])).and_then(|r| r["chainline_mm"].as_f64())
            };
            measured.map(|v| format!("{}: {}", c.t("driveCompat.project"), c.mm(Some(v))))
        }
        "front_chainring_min" => {
            let req = fit["min_chainring_teeth"].as_u64()?;
            let min_ring = array(&drive["chainrings"]).iter().filter_map(|r| r["teeth"].as_u64()).min()?;
            Some(compat_values(c, &format!("{min_ring}T"), &format!("≥ {req}T")))
        }
        "cassette_range_and_ebike" if verdict == "error" => {
            let max_cog = array(&drive["cassette"]).iter().filter_map(|r| r["teeth"].as_u64()).max()?;
            let ebike = frame_fit["ebike"].as_bool();
            let limit = if fit["single_sprocket_pair"] == true {
                fit["max_rear_sprocket_teeth"].as_u64()
            } else if ebike == Some(true) {
                fit["max_cassette_teeth_ebike"].as_u64().or_else(|| fit["max_cassette_teeth"].as_u64())
            } else {
                fit["max_cassette_teeth"].as_u64()
            }?;
            (max_cog > limit).then(|| compat_values(c, &format!("{max_cog}T"), &format!("≤ {limit}T")))
        }
        _ => None,
    }
}

pub(crate) const COMPAT_CONFIGURE: &str = "open_configurator";

#[derive(Clone, Copy)]
enum CompatKind {
    Comparison,
    RearOld,
    Chainline,
    ChainlineSpec,
    Links,
    SprocketOverlap,
    CapacityFront,
    CapacityRear,
    CablePull,
}

impl CompatKind {
    fn key(self) -> &'static str {
        match self {
            Self::Comparison => "comparison",
            Self::RearOld => "rear_old",
            Self::Chainline => "chainline",
            Self::ChainlineSpec => "chainline_spec",
            Self::Links => "links",
            Self::SprocketOverlap => "sprocket_overlap",
            Self::CapacityFront => "capacity_front",
            Self::CapacityRear => "capacity_rear",
            Self::CablePull => "cable_pull",
        }
    }
}

struct CompatRow {
    cells: Vec<String>,
    mark: Option<(CompatKind, String, String)>,
}

/// One numeric table row and the values its diagram caption explains.
pub(crate) struct CompatMark<'a> {
    pub row: usize,
    pub letter: char,
    pub kind: &'a str,
    pub label: &'a str,
    pub required: &'a str,
    pub actual: &'a str,
    pub status: &'a str,
}

pub(crate) fn compat_row_id(row: usize) -> egui::Id {
    egui::Id::NULL.with(("drive-compat-row", row))
}

pub(crate) fn compat_caption_id(row: usize) -> egui::Id {
    egui::Id::NULL.with(("drive-compat-caption", row))
}

/// Hidden fields carry row metadata without changing the shared `Form` shape or the table.
pub(crate) fn compat_marks(form: &Form) -> Vec<CompatMark<'_>> {
    let table_rows: Option<&Vec<Vec<String>>> = form.fields.iter().find_map(|f| match &f.kind {
        Kind::Table { rows, .. } => Some(rows),
        _ => None,
    });
    form.fields
        .iter()
        .filter_map(|f| {
            let (row, kind) = f.key.strip_prefix("compat_row:")?.split_once(':')?;
            let row: usize = row.parse().ok()?;
            let status = table_rows.and_then(|rows| rows.get(row)).and_then(|cells| cells.get(1)).map_or("", String::as_str);
            Some(CompatMark {
                row,
                letter: f.letter?,
                kind,
                label: &f.label,
                required: &f.value,
                actual: f.hint.as_deref().unwrap_or(""),
                status,
            })
        })
        .collect()
}

fn numeric_value(v: &Value) -> bool {
    match v {
        Value::Number(_) => true,
        Value::Array(values) => !values.is_empty() && values.iter().all(numeric_value),
        Value::Object(values) => ["min", "max"].into_iter().filter_map(|key| values.get(key)).any(numeric_value),
        _ => false,
    }
}

fn compat_letter(index: usize) -> char {
    // Long reports reuse the alphabets; stable row ids and full accessible names keep marks distinct.
    let base = if (index / 26).is_multiple_of(2) { b'A' } else { b'a' };
    char::from_u32(base as u32 + (index % 26) as u32).expect("ASCII letter")
}

/// Each check that is not met or still unknown, failures first: the check, its
/// status, and in one wrapping column the part, both values and what to do, so
/// the table still reads in a narrow panel.
fn compatibility_rows(c: &Ctx, drivetrain: &Value) -> Vec<CompatRow> {
    // drivetrain-wizard.js: reportRows and checkValues.
    let sizing = &drivetrain["metrics"]["sizing"];
    let reports =
        drivetrain["catalog"].as_object().into_iter().flatten().map(|(k, v)| (k.as_str(), v)).chain([("gates", &sizing["gates"])]);
    let mut result = Vec::new();
    for (slot, report) in reports {
        let rec = record(report["id"].as_str().unwrap_or(""));
        let component_kind = rec["kind"].as_str().unwrap_or("");
        let part = if rec.is_null() {
            report["id"].as_str().unwrap_or("").to_owned()
        } else {
            bikecraft_core::drive_config::product_name(rec)
        };
        for (key, check) in report["checks"].as_object().into_iter().flatten() {
            let verdict = match check["status"].as_str() {
                Some("compatible" | "verified") => continue,
                Some("warning") => "warning",
                Some("incompatible") => "error",
                _ => "unknown",
            };
            let copy = check_label(key);
            let label = if copy.is_empty() { key.replace('_', " ") } else { c.t(copy) };
            if check["reason"] == "check_cable_pull" {
                let required = fit_value(&check["required"]);
                let actual = fit_value(&check["component"]);
                let what = c.lang.f("driveCompat.cablePull", &[("speeds", &actual), ("count", &required)]);
                let mut details = Vec::new();
                if !part.is_empty() {
                    details.push(part.clone());
                }
                details.push(what);
                result.push((
                    1,
                    CompatRow {
                        cells: vec![label, c.t("driveCompat.toVerify"), details.join("\n")],
                        mark: Some((CompatKind::CablePull, required, actual)),
                    },
                ));
                continue;
            }
            let req_missing = missing(&check["required"]);
            let cat_missing = missing(&check["component"]);
            let place = check_place(slot, key, rec, &c.app.doc().document).map(|cmd| c.lang.t(&format!("cmd.{cmd}")));
            let mut what = match verdict {
                "unknown" => match (req_missing, cat_missing) {
                    (true, true) => place.map(|p| c.lang.f("driveCompat.unverified", &[("place", p)])),
                    (true, false) => place.map(|p| c.lang.f("driveCompat.missingProject", &[("place", p)])),
                    (false, true) if !part.is_empty() => Some(c.lang.f("driveCompat.missingCatalog", &[("part", &part)])),
                    (false, true) => place.map(|p| c.lang.f("driveCompat.unverified", &[("place", p)])),
                    (false, false) => place.map(|p| c.lang.f("driveCompat.unverified", &[("place", p)])),
                },
                "warning" if check["reason"] == "within_derailleur_margin" => Some(c.t("driveWizard.margin").to_owned()),
                _ => place.map(|p| c.lang.f("driveCompat.differs", &[("place", p)])),
            };
            let rank = match verdict {
                "error" => 0,
                "warning" => 1,
                _ => 2,
            };
            let shown = |v: &Value| if key == "mount" { mount_value(c, v) } else { fit_value(v) };
            let required = shown(&check["required"]);
            let actual = shown(&check["component"]);
            // Checks whose core payload carries only status still have real project/catalogue operands.
            let rear_old_pair = if key == "rear_old" && req_missing && cat_missing {
                if let Some(cat_old) = rec["dimensions_mm"]["hub_spacing"].as_f64() {
                    c.app.doc().document["wheels"]["rear"]["hub_old_mm"].as_f64().map(|proj| (proj, cat_old))
                } else {
                    rec["dimensions_mm"]["old"]
                        .as_f64()
                        .and_then(|cat_old| c.scene()["effective_geometry"]["rear_old"].as_f64().map(|proj| (proj, cat_old)))
                }
            } else {
                None
            };
            let rear_old_shown = rear_old_pair.map(|(proj, cat)| (c.mm(Some(proj)), c.mm(Some(cat))));
            let values = match (&rear_old_shown, req_missing, cat_missing) {
                (Some((proj, cat)), true, true) => Some(compat_values(c, proj, cat)),
                (_, true, true) => derived_compat_values(c, slot, key, rec, verdict),
                (_, true, false) => Some(format!("{}: {actual}", c.t("driveCompat.catalog"))),
                (_, false, true) => Some(format!("{}: {required}", c.t("driveCompat.project"))),
                (_, false, false) => Some(compat_values(c, &required, &actual)),
            };
            if key == "drive_line" && verdict == "unknown" && req_missing && cat_missing && values.is_some() && what.is_none() && !part.is_empty() {
                what = Some(c.lang.f("driveCompat.missingCatalog", &[("part", &part)]));
            }
            if values.is_none() && what.is_none() {
                what = Some(c.t("driveCompat.checkDocs").to_owned());
            }
            let has_mark = !matches!(key.as_str(), "mount" | "shift_ecosystem")
                && (!req_missing || !cat_missing)
                && (MARKED_CHECK_KEYS.contains(&key.as_str()) || numeric_value(&check["required"]) || numeric_value(&check["component"]));
            let mark = if let Some((proj, cat)) = rear_old_shown {
                Some((CompatKind::RearOld, proj, cat))
            } else {
                has_mark.then(|| {
                    let kind = match key.as_str() {
                        "chainline" => CompatKind::ChainlineSpec,
                        "capacity" if component_kind == "front_derailleur" => CompatKind::CapacityFront,
                        "capacity" => CompatKind::CapacityRear,
                        _ => CompatKind::Comparison,
                    };
                    (kind, required.clone(), actual.clone())
                })
            };
            let mut details = Vec::new();
            if !part.is_empty() {
                details.push(part.clone());
            }
            if let Some(values) = values {
                details.push(values);
            }
            if let Some(what) = what {
                details.push(what);
            }
            result.push((
                rank,
                CompatRow { cells: vec![label, c.t(&format!("driveWizard.verdict.{verdict}")), details.join("\n")], mark },
            ));
        }
    }
    if let Some(status @ ("not_coplanar" | "overlapping_sprockets" | "below_minimum")) = sizing["status"].as_str() {
        let (required, actual) = if status == "not_coplanar" {
            ("0".into(), c.mm(sizing["chainline_offset_mm"].as_f64()))
        } else {
            (value(&sizing["minimum_links"]), value(&sizing["links"]))
        };
        let label = match status {
            "not_coplanar" => "driveWizard.chainline",
            "overlapping_sprockets" => "sizing.title",
            _ => "sizing.extra",
        };
        let message = match status {
            "not_coplanar" => "sizing.notCoplanar",
            "overlapping_sprockets" => "sizing.overlap",
            _ => "sizing.below",
        };
        let pair = c.lang.f("sizing.pair", &[("front", &value(&sizing["front_teeth"])), ("rear", &value(&sizing["rear_teeth"]))]);
        let what = c.lang.f(message, &[("pair", &pair)]);
        let values = compat_values(c, &required, &actual);
        let kind = match status {
            "not_coplanar" => CompatKind::Chainline,
            "overlapping_sprockets" => CompatKind::SprocketOverlap,
            _ => CompatKind::Links,
        };
        result.push((
            0,
            CompatRow {
                cells: vec![c.t(label), c.t("driveWizard.verdict.error"), format!("{values}\n{what}")],
                mark: Some((kind, required, actual)),
            },
        ));
    }
    result.sort_by_key(|(rank, _)| *rank);
    result.into_iter().map(|(_, row)| row).collect()
}

fn compatibility(c: &Ctx) -> Form {
    let mut f = Form { read_only: true, diagram: Some("drive_compat"), ..Form::default() };
    let configure = c.lang.f("cad.open", &[("panel", c.lang.t(&format!("cmd.{}", configurator::CMD)))]);
    f.push(Field::new(COMPAT_CONFIGURE, configure, Kind::Button, ""));
    if !c.scene()["drivetrain"]["parameters"].is_object() {
        f.notes.push(c.lang.f("driveWizard.missingHelp", &[("setup", c.lang.t(&format!("cmd.{}", configurator::CMD)))]));
        return f;
    }
    let drivetrain = &c.scene()["drivetrain"];
    let checked = drivetrain["catalog"].as_object().is_some_and(|o| o.values().any(|r| r["checks"].is_object()))
        || drivetrain["metrics"]["sizing"]["gates"]["checks"].is_object();
    let open = compatibility_rows(c, drivetrain);
    if !checked && open.is_empty() {
        f.notes.push(c.lang.f("driveCompat.nothing", &[("place", c.lang.t(&format!("cmd.{}", configurator::CMD)))]));
    } else if open.is_empty() {
        f.notes.push(c.t("driveWizard.compatible"));
    } else {
        f.notes.push(c.lang.f("driveCompat.open", &[("count", &open.len().to_string())]));
        let mut table = Vec::new();
        let mut metadata = Vec::new();
        for (row_index, row) in open.into_iter().enumerate() {
            if let Some((kind, required, actual)) = row.mark {
                metadata.push(
                    Field::new(format!("compat_row:{row_index}:{}", kind.key()), row.cells[0].clone(), Kind::Hidden, required)
                        .letter(compat_letter(metadata.len()))
                        .hint(actual),
                );
            }
            table.push(row.cells);
        }
        f.push(rows(c, &["p3.check", "p3.fit_status", "driveCompat.what"], table));
        for field in metadata {
            f.push(field);
        }
    }
    f
}

pub fn tree(app: &BikeCraftApp) -> Vec<TreeGroup> {
    let drivetrain = &app.doc().drawing.scene["drivetrain"];
    let params = &drivetrain["parameters"];
    if params.is_null() {
        return Vec::new();
    }
    let l = app.lang();
    let mut rows = Vec::new();
    for (i, ring) in array(&params["chainrings"]).iter().enumerate() {
        rows.push(TreeRow {
            label: l.t("drive.ring").into(),
            value: l.f("drive.gearTeeth", &[("count", &value(&ring["teeth"]))]),
            cmd: "chainrings",
            sel: vec![("part".into(), RINGS.key.into()), ("row".into(), i.to_string())],
            eye: None,
        });
    }
    let c = Ctx { lang: l, units: app.settings.units, app, sel: &BTreeMap::new() };
    let sizing = &drivetrain["metrics"]["sizing"];
    for (label, reading, cmd, sel) in [
        (
            "drive.cassette",
            array(&params["cassette"]).iter().map(|r| value(&r["teeth"])).collect::<Vec<_>>().join(" / "),
            "chainrings",
            vec![("part".into(), COGS.key.into())],
        ),
        ("drive.crankset", c.mm(params["crank_length_mm"].as_f64()), "cranks", vec![]),
        (
            if params["sizing"]["mode"] == "belt" { "sizing.belt" } else { "driveWizard.chain" },
            value(sizing.get("links").unwrap_or(&sizing["nominal_teeth"])),
            "chain",
            vec![],
        ),
    ] {
        rows.push(TreeRow { label: l.t(label).into(), value: reading, cmd, sel, eye: None });
    }
    vec![TreeGroup { icon: "cog", label: l.t("tab.trasmissione").into(), rows }]
}

const BINDINGS: &[&str] = &["crankset", "cassette", "front_derailleur", "rear_derailleur"];

fn records() -> &'static [Value] {
    &crate::engine::catalog_records().components
}

fn record(id: &str) -> &'static Value {
    records().iter().find(|r| r["id"] == id).unwrap_or(&Value::Null)
}

fn name(r: &Value) -> String {
    [r["brand"].as_str(), r["model"].as_str().or(r["name"].as_str()), r["variant"].as_str().or(r["sku"].as_str())]
        .into_iter()
        .flatten()
        .fold(Vec::new(), |mut parts, part| {
            if !part.is_empty() && !parts.contains(&part) {
                parts.push(part);
            }
            parts
        })
        .join(" ")
}

fn snapshots(r: &Value) -> Vec<Value> {
    let front = r["kind"] == "crankset";
    let mm = &r["dimensions_mm"];
    let interfaces = &r["interfaces"];
    let mut params = Map::new();
    if front {
        for (src, dst) in [
            ("crank_length", "crank_length_mm"),
            ("chainline", "chainline_mm"),
            ("q_factor", "q_factor_mm"),
            ("spindle_diameter", "spindle_diameter_mm"),
        ] {
            if let Some(v) = mm.get(src) {
                params.insert(dst.into(), v.clone());
            }
        }
    }
    let tooth_key = if front { "chainring_teeth" } else { "cassette_teeth" };
    let spec = if front { "chainring_combination" } else { "sprocket_teeth" };
    let teeth = if !front && r["drivetrain"][tooth_key].is_array() {
        array(&r["drivetrain"][tooth_key]).to_vec()
    } else {
        interfaces[spec]
            .as_str()
            .unwrap_or("")
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|s| s.parse::<u64>().ok())
            .map(Value::from)
            .collect()
    };
    if !teeth.is_empty() {
        params.insert(tooth_key.into(), json!(teeth));
    }
    if params.is_empty() {
        return Vec::new();
    }
    let sources: Vec<_> =
        array(&r["source_ids"]).iter().filter_map(|id| crate::engine::catalog_records().sources.iter().find(|s| &s["id"] == id)).collect();
    let mut snapshot = json!({"catalog_version":1,"id":r["id"],"brand":r["brand"],
        "model":r.get("model").unwrap_or(&r["name"]),"variant":r["variant"].as_str().or(r["sku"].as_str()).unwrap_or(""),
        "parameters":params,"sources":sources,"interfaces":{},"other":{}});
    if let Some(position) = interfaces.get("position") {
        snapshot["position"] = position.clone();
    }
    if let Some(lengths) = interfaces["crank_arm_lengths"].as_str().filter(|_| front) {
        return lengths
            .replace("mm", "")
            .split(" / ")
            .filter_map(|s| s.trim().parse::<f64>().ok())
            .map(|length| {
                let mut variant = snapshot.clone();
                variant["variant"] = json!(format!("{length} mm · {}", interfaces[spec].as_str().unwrap_or("undefined")));
                variant["parameters"]["crank_length_mm"] = json!(length);
                variant
            })
            .collect();
    }
    vec![snapshot]
}

fn snapshot_id(s: &Value) -> String {
    if s.is_null() {
        return String::new();
    }
    format!("{}|{}", s["id"].as_str().unwrap_or(""), s["variant"].as_str().unwrap_or(""))
}

fn snapshot(option: &str) -> Value {
    let Some((id, _)) = option.split_once('|') else { return Value::Null };
    snapshots(record(id)).into_iter().find(|s| snapshot_id(s) == option).unwrap_or(Value::Null)
}

fn part_number(r: &Value) -> &Value {
    r.get("sku").or(r.get("model")).unwrap_or(&r["id"])
}

// component-catalog.js: gearRows, shared by catalog application and the pickers.
fn catalog_rows(app: &BikeCraftApp, drive: &Value, part: GearPart, parameters: &Value) -> Result<Option<Vec<Value>>, String> {
    let key = if part.key == RINGS.key { "chainring_teeth" } else { "cassette_teeth" };
    let counts: Vec<_> = array(&parameters[key]).iter().filter_map(Value::as_u64).collect();
    let line = parameters["chainline_mm"].as_f64();
    if counts.is_empty() && line.is_none() {
        return Ok(None);
    }
    let mut list = if counts.is_empty() {
        array(&drive[part.key]).to_vec()
    } else {
        array(&part.preset(app, drive, &counts, false)?[part.key]).to_vec()
    };
    if let Some(line) = line {
        let mean = list.iter().filter_map(|r| r["chainline_mm"].as_f64()).sum::<f64>() / list.len() as f64;
        for row in &mut list {
            row["chainline_mm"] = json!(row["chainline_mm"].as_f64().unwrap_or_default() + (line - mean));
        }
    }
    Ok(Some(list))
}

fn drive_snapshot(doc: &Value) -> Value {
    let bindings: Map<_, _> =
        BINDINGS.iter().filter_map(|&slot| doc["component_presets"].get(slot).map(|p| (slot.into(), p.clone()))).collect();
    let mut snapshot = json!({"drivetrain":doc["drivetrain"]});
    if !bindings.is_empty() {
        snapshot["component_presets"] = json!(bindings);
    }
    snapshot
}

fn replace_bindings(doc: &mut Value, bindings: &Value) {
    if !doc["component_presets"].is_object() {
        doc["component_presets"] = json!({});
    }
    let presets = doc["component_presets"].as_object_mut().unwrap();
    for &slot in BINDINGS {
        presets.remove(slot);
    }
    if let Some(bindings) = bindings.as_object() {
        presets.extend(bindings.clone());
    }
}

const LAB_PARAMS: &[(&str, Unit)] = &[
    ("fixing_mm", Unit::Mm),
    ("alignment_gear", Unit::Plain),
    ("datum_gear", Unit::Plain),
    ("diameter_mm", Unit::Mm),
    ("effective_radius_mm", Unit::Mm),
    ("travel_mm", Unit::Mm),
    ("reserve_mm", Unit::Mm),
    ("offset_mm", Unit::Mm),
    ("adjustment_max_mm", Unit::Mm),
    ("uncertainty_mm", Unit::Mm),
];
const LAB_POSITIONS: &[(&str, &str, Unit)] = &[
    ("target_mm", "target", Unit::Mm),
    ("take_up_mm", "take_up_mm", Unit::Mm),
    ("release_mm", "release_mm", Unit::Mm),
    ("engagement_min_mm", "engagement_min_mm", Unit::Mm),
    ("engagement_max_mm", "engagement_max_mm", Unit::Mm),
    ("detent_deg", "detent_deg", Unit::Deg),
];

fn lab_study(app: &BikeCraftApp) -> Option<Value> {
    app.panel().and_then(|p| p.sel.get("study")).and_then(|s| serde_json::from_str(s).ok())
}

fn lab_analyze(app: &BikeCraftApp, doc: &Value, study: Option<&Value>) -> Result<Value, String> {
    // drivetrain-lab.js: update({study, document}).
    let mut payload = json!({"document":doc});
    if let Some(study) = study {
        payload["study"] = study.clone();
    }
    app.engine.query("drivetrain.lab.analyze", payload)
}

fn lab(c: &Ctx) -> Form {
    let doc = &c.app.doc().document;
    let transient_draft = c.sel("temporary", "") == "true" || doc["assembly_version"].is_null();
    let mut f = Form { window: true, transient_draft, ..Form::default() };
    let study = c.sel.get("study").and_then(|s| serde_json::from_str(s).ok());
    let report = match lab_analyze(c.app, doc, study.as_ref()) {
        Ok(report) => report,
        Err(e) => {
            f.notes.push(e);
            f.push(button(c, "reset", "p3.reset_lab"));
            return f;
        }
    };
    let current = &report["study"];
    let equal = current["shifter"] == "equal";
    f.heading(&c.t(&format!("drivetrainLab.{}", value(&report["verdict"]["reason"]))));
    if report["baseline_changed"] == true {
        f.notes.push(c.t("drivetrainLab.baselineChanged"));
    }
    let view = c.sel("view", "inputs");
    f.push(
        c.choice(
            "view",
            "view",
            options(
                c,
                &[
                    ("inputs", "drivetrainLab.inputs"),
                    ("overrides", "drivetrainLab.overrides"),
                    ("results", "drivetrainLab.results"),
                    ("sources", "drivetrainLab.sources"),
                    ("files", "drivetrainLab.more"),
                ],
            ),
            &view,
        )
        .behaviour(Behaviour::Instant),
    );
    let sources = &report["source_data"];
    match view.as_str() {
        "inputs" => {
            for (field, group) in [("hub", "hubs"), ("shifter", "shifters"), ("drum", "drums"), ("plate", "plates")] {
                if field == "plate" && !equal {
                    continue;
                }
                let mut choices: Vec<_> = array(&sources[group])
                    .iter()
                    .map(|row| {
                        let id = value(&row["id"]);
                        let label = if let Some(label) = row["label"].as_str() {
                            label.into()
                        } else if field == "drum" {
                            format!("{} mm", decimal(c.lang, &row["diameter_mm"], 2))
                        } else if field == "plate" {
                            format!("{id} · {}", value(&row["series"]))
                        } else {
                            c.t("drivetrainLab.custom")
                        };
                        (id, label)
                    })
                    .collect();
                if field == "plate" {
                    choices.insert(0, ("".into(), c.t("drivetrainLab.noPlate")));
                }
                f.push(
                    c.choice(field, &format!("drivetrainLab.{field}"), choices, current[field].as_str().unwrap_or(""))
                        .behaviour(Behaviour::Instant),
                );
            }
            if equal {
                f.push(Field::new(
                    "lever_revision",
                    c.t("drivetrainLab.revision"),
                    Kind::Text,
                    current["lever_revision"].as_str().unwrap_or(""),
                ));
                if current["lever_revision"] == "0101" {
                    f.notes.push(c.t("drivetrainLab.revisionHelp"));
                }
                f.notes.push(c.t("drivetrainLab.frictionHelp"));
            }
            f.notes.push(c.t("drivetrainLab.marginHelp"));
        }
        "overrides" => {
            for &(key, unit) in LAB_PARAMS {
                if !equal && matches!(key, "diameter_mm" | "effective_radius_mm" | "travel_mm" | "reserve_mm") {
                    continue;
                }
                let measured = &current["overrides"][key];
                let selected = array(&report["drums"]).iter().find(|r| r["selected"] == true).unwrap_or(&Value::Null);
                let base = report["hub"].get(key).or(selected["drum"].get(key)).or(report.get(key)).unwrap_or(&Value::Null);
                let mut field = c.num(key, &format!("drivetrainLab.{key}"), unit, measured.as_f64());
                if !base.is_null() {
                    field = field.hint(c.lang.f("drivetrainLab.original", &[("value", &decimal(c.lang, base, 2))]));
                }
                f.push(field);
            }
            let gear = c.sel("lab_gear", "1").parse::<usize>().unwrap_or(1).clamp(1, 11);
            f.push(
                c.choice("lab_gear", "drivetrainLab.gear", (1..=11).map(|i| (i.to_string(), i.to_string())).collect(), &gear.to_string())
                    .behaviour(Behaviour::Instant),
            );
            for &(key, label, unit) in LAB_POSITIONS {
                if key == "detent_deg" && !equal {
                    continue;
                }
                let mut field = c.num(
                    &format!("{key}/{}", gear - 1),
                    &format!("drivetrainLab.{label}"),
                    unit,
                    current["overrides"][key][gear - 1].as_f64(),
                );
                let baseline = &sources["reference"]["positions_mm"][gear - 1];
                if key == "target_mm" && !baseline.is_null() {
                    field = field.hint(c.lang.f("drivetrainLab.original", &[("value", &decimal(c.lang, baseline, 2))]));
                }
                f.push(field);
            }
            f.push(Field::new("note", c.t("drivetrainLab.note"), Kind::Text, current["overrides"]["note"].as_str().unwrap_or("")));
            f.notes.push(c.t("drivetrainLab.positionHelp"));
            if equal {
                f.notes.push(c.t("drivetrainLab.detentHelp"));
            }
        }
        "results" => {
            f.info("required_mm", &c.t("p3.lab_travel"), c.mm(report["required_mm"].as_f64()));
            f.info("offset_mm", &c.t("drivetrainLab.offset_mm"), c.mm(report["offset_mm"].as_f64()));
            for key in ["fixing_mm", "alignment_gear", "datum_gear"] {
                f.info(key, &c.t(&format!("drivetrainLab.{key}")), decimal(c.lang, &report[key], 2));
            }
            for key in [if equal { "selected_travel" } else { "support" }, "engagement", "plate_check"] {
                if let Some(reason) = report[key]["reason"].as_str() {
                    f.notes.push(c.t(&format!("drivetrainLab.{reason}")));
                }
            }
            if report["requested_reserve_met"] == false {
                f.notes.push(c.t("drivetrainLab.reserveShortfall"));
            }
            f.push(cable_plot(c, &report));
            let result_keys = [
                ("gear", "drivetrainLab.gear"),
                ("target_mm", "drivetrainLab.target"),
                ("signed_step_mm", "drivetrainLab.step"),
                ("take_up_mm", "drivetrainLab.take_up_mm"),
                ("release_mm", "drivetrainLab.release_mm"),
                ("take_up_error_mm", "drivetrainLab.pullError"),
                ("release_error_mm", "drivetrainLab.releaseError"),
                ("detent_mm", "drivetrainLab.detent_mm"),
                ("detent_error_mm", "drivetrainLab.detentError"),
            ];
            let result_keys = &result_keys[..if equal { 9 } else { 7 }];
            f.push(rows(
                c,
                &result_keys.iter().map(|(_, label)| *label).collect::<Vec<_>>(),
                array(&report["rows"])
                    .iter()
                    .map(|r| {
                        result_keys
                            .iter()
                            .map(|(key, _)| if *key == "gear" { value(&r[key]) } else { decimal(c.lang, &r[key], 2) })
                            .collect()
                    })
                    .collect(),
            ));
            f.heading(&c.t("drivetrainLab.drum"));
            f.push(rows(
                c,
                &[
                    "drivetrainLab.drum",
                    "drivetrainLab.pulleyLimit",
                    "drivetrainLab.currentGap",
                    "drivetrainLab.shortfallPercent",
                    "drivetrainLab.travelResult",
                ],
                array(&report["drums"])
                    .iter()
                    .map(|r| {
                        vec![
                            format!("{}{}", if r["selected"] == true { "● " } else { "" }, c.mm(r["diameter_mm"].as_f64())),
                            c.mm(r["check"]["available_mm"].as_f64()),
                            c.mm(r["check"]["headroom_mm"].as_f64()),
                            decimal(c.lang, &r["check"]["overshoot_percent"], 2),
                            c.t(&format!("drivetrainLab.{}", value(&r["check"]["reason"]))),
                        ]
                    })
                    .collect(),
            ));
            f.notes.push(c.t("drivetrainLab.referenceHelp"));
        }
        "sources" => {
            let ids: std::collections::BTreeSet<_> = [&report["hub"], &report["shifter"], &sources["reference"]]
                .into_iter()
                .flat_map(|r| array(&r["source_ids"]).iter().filter_map(Value::as_str))
                .chain(["growtac_manual", "growtac_lineup"])
                .collect();
            f.push(rows(
                c,
                &["drivetrainLab.sources", "p3.publisher", "p3.section", "p3.source_url"],
                ids.into_iter()
                    .map(|id| {
                        let r = &sources["sources"][id];
                        vec![value(&r["document"]), value(&r["publisher"]), value(&r["section"]), value(&r["url"])]
                    })
                    .collect(),
            ));
            f.heading(&c.t("drivetrainLab.plateList"));
            f.push(rows(
                c,
                &["drivetrainLab.plate", "drivetrainLab.diameter_mm", "driveWizard.rearSpeeds", "catalogPreset.model"],
                array(&sources["plates"])
                    .iter()
                    .map(|r| {
                        vec![
                            format!("{} · {}", value(&r["id"]), value(&r["series"])),
                            c.mm(r["diameter_mm"].as_f64()),
                            value(&r["cassette_speeds"]),
                            array(&r["models"]).iter().map(value).collect::<Vec<_>>().join(", "),
                        ]
                    })
                    .collect(),
            ));
        }
        _ => {
            // The native dialog or the browser's file chooser (BikeCraftApp::pick_panel_file).
            f.push(button(c, IMPORT_FILE, "drivetrainLab.open"));
            f.push(button(c, "export_study", "drivetrainLab.portable"));
            f.push(button(c, "export_json", "p3.export_json"));
            f.push(button(c, "export_csv", "p3.export_csv"));
            if doc["assembly_version"].is_number() && c.sel("temporary", "") != "true" {
                f.push(button(c, "project_copy", "drivetrainLab.projectCopy"));
            }
        }
    }
    if transient_draft {
        if view != "files" {
            f.push(button(c, "export_study", "drivetrainLab.portable"));
        }
    } else {
        f.push(button(c, "save", "drivetrainLab.save"));
    }
    f
}

fn read_lab(app: &BikeCraftApp) -> Result<Value, String> {
    let doc = &app.doc().document;
    let mut study = lab_analyze(app, doc, lab_study(app).as_ref())?["study"].clone();
    if let Some((form, panel)) = app.form().zip(app.panel()) {
        for (f, s) in form.fields.iter().zip(&panel.draft) {
            if s.trim() == f.value.trim() {
                continue;
            }
            let text = s.trim();
            let key = f.key.as_str();
            match key {
                "lever_revision" => study[key] = if text.is_empty() { Value::Null } else { json!(text) },
                "note" => study["overrides"][key] = json!(text),
                _ => {
                    let Some(unit) = f.unit() else { continue };
                    let n = if text.is_empty() {
                        None
                    } else {
                        Some(
                            super::parse(app.settings.units, unit, text)
                                .ok_or_else(|| app.lang().f("field_invalid", &[("field", &f.label), ("text", text)]))?,
                        )
                    };
                    let v = if unit == Unit::Plain { integer(n) } else { json!(n) };
                    if let Some((part, i)) = key.split_once('/') {
                        study["overrides"][part][i.parse::<usize>().unwrap_or(0)] = v;
                    } else {
                        study["overrides"][key] = v;
                    }
                }
            }
        }
    }
    Ok(study)
}

fn variant(study: &Value) -> String {
    ["hub", "shifter", "drum"].iter().map(|field| value(&study[field])).collect::<Vec<_>>().join("/")
}

fn lab_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    let mut study = read_lab(app)?;
    let previous = variant(&study);
    let Some(mut selection) = app.panel().map(|p| p.sel.clone()) else { return Ok(None) };
    if matches!(key, "view" | "lab_gear") {
        selection.insert(key.into(), value.into());
    } else {
        study[key] = if value.is_empty() { Value::Null } else { json!(value) };
        let next = variant(&study);
        if next != previous {
            // drivetrain-lab.js: keep measurements with their equipment combination.
            let old = study["overrides"].clone();
            selection.insert(format!("variant/{previous}"), old.to_string());
            if let Some(saved) = selection.get(&format!("variant/{next}")).and_then(|s| serde_json::from_str::<Value>(s).ok()) {
                study["overrides"] = saved;
            } else if let Some(overrides) = study["overrides"].as_object_mut() {
                for (field, val) in overrides {
                    let hub = matches!(
                        field.as_str(),
                        "target_mm" | "engagement_min_mm" | "engagement_max_mm" | "fixing_mm" | "alignment_gear" | "datum_gear"
                    );
                    let drum = matches!(field.as_str(), "diameter_mm" | "effective_radius_mm" | "travel_mm");
                    let traces = matches!(field.as_str(), "take_up_mm" | "release_mm");
                    let keep = key == "drum" && !drum && !traces || key != "hub" && hub || key != "drum" && drum;
                    if !keep {
                        *val = if val.is_array() {
                            json!(vec![Value::Null; 11])
                        } else if field == "note" {
                            json!("")
                        } else {
                            Value::Null
                        };
                    }
                }
            }
        }
    }
    let report = lab_analyze(app, &app.doc().document, Some(&study))?;
    selection.insert("study".into(), report["study"].to_string());
    if let Some(panel) = app.panel_mut() {
        panel.sel = selection;
    }
    Ok(None)
}

fn lab_save(app: &BikeCraftApp, study: Value) -> Outcome {
    app.engine.operation("project.drivetrain_lab.save", json!({"document":app.doc().document,"study":study})).map(Some)
}

fn apply_lab(d: &Draft) -> Outcome {
    let study = read_lab(d.app)?;
    if d.sel("temporary", "") == "true" || d.doc()["assembly_version"].is_null() {
        lab_export(d.app, study, "study")?;
        Ok(None)
    } else {
        lab_save(d.app, study)
    }
}

fn lab_export(app: &BikeCraftApp, study: Value, format: &str) -> Result<(), String> {
    let export = app.engine.query("drivetrain.lab.export", json!({"study":study, "format":format}))?;
    crate::io::export_file(value(&export["filename"]).as_str(), value(&export["content"]).as_bytes())
}

/// The lab's Open button: one key asks for the file and then imports it.
pub const IMPORT_FILE: &str = "import_file";

/// drivetrain-lab.js `plot()`: cable positions by gear, the target as is and the
/// lever's take-up, release (and detent) moved by the offset.
fn cable_plot(c: &Ctx, report: &Value) -> Field {
    let offset = report["offset_mm"].as_f64().unwrap_or(0.0);
    let rows = array(&report["rows"]);
    let x = |i: usize, r: &Value| r["gear"].as_f64().unwrap_or((i + 1) as f64);
    let mut series = Vec::new();
    for (key, label, shift) in [
        ("target_mm", "drivetrainLab.target", 0.0),
        ("take_up_mm", "drivetrainLab.take_up_mm", offset),
        ("release_mm", "drivetrainLab.release_mm", offset),
        ("detent_mm", "drivetrainLab.detent_mm", offset),
    ] {
        let points: Vec<[f64; 2]> = rows.iter().enumerate().filter_map(|(i, r)| r[key].as_f64().map(|v| [x(i, r), v + shift])).collect();
        if !points.is_empty() {
            series.push(PlotSeries { name: c.t(label), group: None, points });
        }
    }
    Field::new("cable_plot", c.t("drivetrainLab.plot"), Kind::Plot { x: c.t("drivetrainLab.gear"), y: "mm".into(), series }, "")
}

fn import_study(app: &mut BikeCraftApp, bytes: &[u8]) -> Outcome {
    let invalid = || app.lang().t("drivetrainLab.fileError").to_string();
    if bytes.len() > 480_000 {
        return Err(invalid());
    }
    let parsed: Value = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    let study = parsed.get("study").unwrap_or(&parsed);
    if study["format"] != "bikecraft-drivetrain-lab-v1" {
        return Err(invalid());
    }
    let report = lab_analyze(app, &app.doc().document, Some(study))?;
    if let Some(panel) = app.panel_mut() {
        panel.sel.retain(|key, _| !key.starts_with("variant/"));
        panel.sel.insert("study".into(), report["study"].to_string());
        panel.sel.insert("view".into(), "inputs".into());
    }
    app.reset_draft();
    Ok(None)
}

fn lab_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    match key {
        "save" => {
            let next = lab_save(app, read_lab(app)?)?;
            if let Some(panel) = app.panel_mut() {
                panel.sel.remove("study");
            }
            return Ok(next);
        }
        "reset" => {
            if let Some(panel) = app.panel_mut() {
                panel.sel.clear();
            }
            app.reset_draft();
        }
        "export_study" | "export_json" | "export_csv" => {
            lab_export(app, read_lab(app)?, key.trim_start_matches("export_"))?;
        }
        "project_copy" => {
            let mut doc = app.doc().document.clone();
            if let Some(o) = doc.as_object_mut() {
                o.remove("drivetrain_lab");
            }
            crate::io::export_file("bikecraft-project-without-lab.json", &bikecraft_host::project::save(&doc))?;
        }
        IMPORT_FILE => {
            let Some((_, bytes)) = app.take_panel_file() else {
                app.pick_panel_file(IMPORT_FILE);
                return Ok(None);
            };
            return import_study(app, &bytes);
        }
        _ => {}
    }
    Ok(None)
}

#[cfg(test)]
mod check_label_tests {
    use super::*;

    const NEW_CHECK_ROWS: [(&str, [&str; 6]); 32] = [
        ("external_sprockets", ["Numero di pignoni esterni", "External sprocket count", "Anzahl externer Ritzel", "Número de piñones externos", "Nombre de pignons externes", "Número de carretos externos"]),
        ("primary_ratio", ["Rapporto primario", "Primary ratio", "Primärübersetzung", "Relación primaria", "Rapport primaire", "Relação primária"]),
        ("gearbox_mount", ["Attacco del cambio centrale al telaio", "Gearbox mount", "Getriebeaufnahme", "Anclaje de la caja de cambios", "Fixation de la boîte de vitesses", "Fixação da caixa de velocidades"]),
        ("gearbox_clearance", ["Spazio attorno al cambio centrale", "Gearbox clearance", "Freiraum für das Getriebe", "Holgura de la caja de cambios", "Dégagement de la boîte de vitesses", "Folga da caixa de velocidades"]),
        ("rear_old", ["Battuta mozzo posteriore (OLD)", "Rear hub spacing (OLD)", "Nabeneinbaubreite hinten (OLD)", "Ancho del buje trasero entre contratuercas (OLD)", "Entraxe du moyeu arrière (OLD)", "Largura do cubo traseiro entre contraporcas (OLD)"]),
        ("rear_dropout", ["Forcellino posteriore", "Rear dropout", "Hinteres Ausfallende", "Puntera trasera", "Patte arrière", "Ponteira traseira"]),
        ("rear_axle", ["Tipo di asse posteriore", "Rear axle type", "Hinterachstyp", "Tipo de eje trasero", "Type d’axe arrière", "Tipo de eixo traseiro"]),
        ("rear_axle_diameter", ["Diametro asse posteriore", "Rear axle diameter", "Durchmesser der Hinterachse", "Diámetro del eje trasero", "Diamètre de l’axe arrière", "Diâmetro do eixo traseiro"]),
        ("rear_torque_reaction", ["Vincolo anticoppia del mozzo", "Hub torque support", "Drehmomentabstützung der Nabe", "Apoyo de reacción de par del buje", "Appui de reprise de couple du moyeu", "Apoio de reação ao binário do cubo"]),
        ("drive_line", ["Linea catena o cinghia", "Chainline or beltline", "Ketten- oder Riemenlinie", "Línea de cadena o correa", "Ligne de chaîne ou de courroie", "Linha de corrente ou correia"]),
        ("axle_interface", ["Compatibilità asse e forcellino", "Axle and dropout fit", "Passung von Achse und Ausfallende", "Compatibilidad de eje y puntera", "Compatibilité axe et patte", "Compatibilidade do eixo e da ponteira"]),
        ("cassette_pairing", ["Compatibilità pignone o cassetta", "Sprocket or cassette fit", "Ritzel- oder Kassettenkompatibilität", "Compatibilidad de piñón o casete", "Compatibilité du pignon ou de la cassette", "Compatibilidade do carreto ou da cassete"]),
        ("front_chainring_min", ["Minimo denti corona", "Minimum chainring teeth", "Mindestzähnezahl am Kettenblatt", "Mínimo de dientes del plato", "Nombre minimal de dents du plateau", "Mínimo de dentes do prato"]),
        ("cassette_range_and_ebike", ["Limite pignone e idoneità e-bike", "Rear sprocket limit and e-bike suitability", "Ritzelgrenze und E-Bike-Eignung", "Límite del piñón y aptitud para e-bike", "Limite du pignon et compatibilité VAE", "Limite do carreto e compatibilidade com e-bike"]),
        ("motor_torque", ["Coppia del motore", "Motor torque", "Motordrehmoment", "Par del motor", "Couple du moteur", "Binário do motor"]),
        ("ebike_application", ["Compatibilità del mozzo con e-bike", "Hub e-bike suitability", "E-Bike-Eignung der Nabe", "Aptitud del buje para e-bike", "Compatibilité VAE du moyeu", "Compatibilidade do cubo com e-bike"]),
        ("brake_and_torque_support", ["Freno posteriore e vincolo anticoppia", "Rear brake and torque support", "Hinterradbremse und Drehmomentabstützung", "Freno trasero y apoyo de reacción de par", "Frein arrière et reprise de couple", "Travão traseiro e apoio de reação ao binário"]),
        ("shell_standard", ["Standard scatola movimento", "BB shell standard", "Tretlagergehäusestandard", "Estándar de la caja del pedalier", "Standard du boîtier de pédalier", "Padrão da caixa do movimento pedaleiro"]),
        ("shell_width", ["Larghezza scatola", "Shell width", "Gehäusebreite", "Ancho de la caja", "Largeur du boîtier", "Largura da caixa"]),
        ("shell_bore", ["Foro BB", "BB shell bore", "Tretlagergehäusebohrung", "Diámetro interior de la caja del pedalier", "Alésage du boîtier de pédalier", "Diâmetro interior da caixa do movimento pedaleiro"]),
        ("chamfer_diameter", ["Diametro esterno dello smusso", "Chamfer outside diameter", "Fasenaußendurchmesser", "Diámetro exterior del chaflán", "Diamètre extérieur du chanfrein", "Diâmetro exterior do chanfro"]),
        ("mount_mode", ["Tipo di vincolo anticoppia", "Torque support type", "Art der Drehmomentabstützung", "Tipo de apoyo de reacción de par", "Type de reprise de couple", "Tipo de apoio de reação ao binário"]),
        ("torque_reaction", ["Vincolo anticoppia al movimento centrale", "Bottom-bracket torque support", "Drehmomentabstützung am Tretlager", "Apoyo de reacción de par en el pedalier", "Reprise de couple au pédalier", "Apoio de reação ao binário no movimento pedaleiro"]),
        ("chainring_interface", ["Compatibilità corona", "Chainring fit", "Kettenblatt-Kompatibilität", "Compatibilidad del plato", "Compatibilité du plateau", "Compatibilidade do prato"]),
        ("belt", ["Cinghia", "Belt", "Riemen", "Correa", "Courroie", "Correia"]),
        ("front_sprocket", ["Puleggia anteriore", "Front sprocket", "Riemenscheibe vorn", "Polea delantera", "Pignon avant", "Polia dianteira"]),
        ("rear_sprocket", ["Puleggia posteriore", "Rear sprocket", "Riemenscheibe hinten", "Polea trasera", "Pignon arrière", "Polia traseira"]),
        ("frame_opening", ["Apertura del telaio per la cinghia", "Frame opening for the belt", "Rahmenöffnung für den Riemen", "Apertura del cuadro para la correa", "Ouverture du cadre pour la courroie", "Abertura do quadro para a correia"]),
        ("beltline", ["Linea cinghia", "Beltline", "Riemenlinie", "Línea de correa", "Ligne de courroie", "Linha de correia"]),
        ("application", ["Uso previsto (Gates)", "Intended use (Gates)", "Einsatzbereich (Gates)", "Uso previsto (Gates)", "Usage prévu (Gates)", "Utilização prevista (Gates)"]),
        ("tensioner", ["Sistema di tensionamento", "Tensioning system", "Spannmechanismus", "Sistema de tensado", "Système de tension", "Sistema de tensionamento"]),
        ("center_distance_and_travel", ["Interasse e corsa di regolazione", "Centre distance and adjustment travel", "Achsabstand und Verstellweg", "Distancia entre centros y recorrido de ajuste", "Entraxe et course de réglage", "Distância entre centros e curso de ajuste"]),
    ];

    #[test]
    fn every_drive_check_key_has_a_six_language_label() {
        let langs = [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt];
        for key in bikecraft_core::DRIVE_CHECK_KEYS {
            let label_key = check_label(key);
            assert!(!label_key.is_empty(), "missing check_label arm for {key}");
            for lang in langs {
                assert!(lang.has(label_key), "missing {} translation for {key} ({label_key})", lang.code());
            }
        }
        let table: Value = serde_json::from_str(include_str!("../../assets/i18n/shell-trasmissione.json")).unwrap();
        for (key, expected) in NEW_CHECK_ROWS {
            let label_key = check_label(key);
            let row = table.get(label_key).unwrap_or_else(|| panic!("missing shell key {label_key} for {key}"));
            for (lang, text) in langs.into_iter().zip(expected) {
                assert_eq!(row[lang.code()].as_str(), Some(text), "literal column {key} [{}]", lang.code());
                assert_eq!(lang.t(label_key), text, "emitted label {key} [{}]", lang.code());
            }
        }
    }

    #[test]
    fn pt_cable_drawings_use_mp_and_it_keeps_mc() {
        assert_eq!(Lang::Pt.t("diagram.cable_guide.joint_bb_short"), "MP");
        assert_eq!(Lang::Pt.t("diagram.cable_route.bb"), "MP (0,0,0)");
        assert!(Lang::Pt.t("diagram.cable_overview.idle").contains("(origem MP 0,0,0)"));
        assert_eq!(Lang::It.t("diagram.cable_guide.joint_bb_short"), "MC");
        assert_eq!(Lang::It.t("diagram.cable_route.bb"), "MC (0,0,0)");
    }

    #[test]
    fn import_sketch_seat_stay_drop_starts_at_top_tube_junction() {
        let import_json: Value = serde_json::from_str(include_str!("../../assets/i18n/shell-diagram-import.json")).unwrap();
        let svg = import_json["diagram.import_frame.svg"]["*"].as_str().unwrap();
        let drop_line = svg.lines().find(|l| l.contains("data-d=\"seat_stay_drop\"") && l.contains("stroke-dasharray")).unwrap();
        assert!(drop_line.contains("M122 88"), "drop must start at top-tube junction: {drop_line}");
        assert!(!drop_line.contains("M118 73"), "drop must not start at seat-tube top: {drop_line}");
        let inset_line = svg.lines().find(|l| l.contains("data-d=\"seat_joint_inset\"") && l.contains("stroke-dasharray")).unwrap();
        assert!(inset_line.contains("M118 73"), "inset still starts at seat-tube top: {inset_line}");
        assert_eq!(
            Lang::It.t("diagram.import_frame.seat_stay_drop"),
            "Ribassamento foderi alti: distanza lungo il piantone dall’attacco del tubo orizzontale a quello dei foderi alti."
        );
        assert_eq!(
            Lang::En.t("diagram.import_frame.seat_stay_drop"),
            "Seatstay drop: distance along the seat tube from the top-tube junction down to the seatstay junction."
        );
        assert_eq!(
            Lang::Pt.t("diagram.import_frame.seat_stay_drop"),
            "Rebaixamento das escoras superiores: distância ao longo do tubo do selim, da união do tubo superior à união das escoras superiores."
        );
    }

    #[test]
    fn drive_compat_summary_ends_with_period() {
        assert_eq!(Lang::It.f("driveCompat.open", &[("count", "3")]), "Verifiche da controllare (3).");
        assert_eq!(Lang::En.f("driveCompat.open", &[("count", "3")]), "Checks to review (3).");
        for lang in Lang::ALL {
            let note = lang.f("driveCompat.open", &[("count", "1")]);
            assert!(note.ends_with('.') && !note.ends_with(':'), "{lang:?}: {note}");
        }
    }

    #[test]
    fn rear_old_and_status_only_compat_rows() {
        let base_doc: Value = serde_json::from_str(include_str!("../../../../../examples/gravel-drivetrain.json")).unwrap();
        let make = |lang, units, doc: Value| {
            let mut app = BikeCraftApp::new(&egui::Context::default(), crate::settings::Settings { lang, units, ..Default::default() }, false);
            assert!(app.load(doc, None, "opened", true));
            app
        };
        let table_rows = |form: &Form| -> Vec<Vec<String>> {
            form.fields.iter().find_map(|f| match &f.kind { Kind::Table { rows, .. } => Some(rows.clone()), _ => None }).unwrap_or_default()
        };

        // Legacy hub path: frame rear_old (142) vs catalog old (135).
        let mut legacy = base_doc.clone();
        legacy["drivetrain"]["chainrings"] = json!([{"teeth": 38, "chainline_mm": 45.0, "thickness_mm": 3.0}]);
        legacy["drivetrain"]["selected_chainring"] = json!(0);
        legacy["drivetrain"]["cassette"] = json!([{"teeth": 19, "chainline_mm": 45.0, "thickness_mm": 2.0}]);
        legacy["drivetrain"]["selected_cog"] = json!(0);
        legacy["drivetrain"]["catalog"] = json!({"internal_drive": {"id": "kindernay-vii-135-integrated"}});
        let legacy_app = make(Lang::En, crate::settings::Units::Millimetres, legacy.clone());
        let form = compatibility(&Ctx { lang: Lang::En, units: crate::settings::Units::Millimetres, app: &legacy_app, sel: &BTreeMap::new() });
        let rows = table_rows(&form);
        let old_row = rows.iter().find(|r| r[0] == Lang::En.t("driveCheck.rear_old")).expect("legacy rear_old row");
        assert!(old_row[2].contains("142 mm") && old_row[2].contains("135 mm"), "legacy OLD: {:?}", old_row[2]);
        assert!(form.fields.iter().any(|f| f.key.starts_with("compat_row:") && f.key.ends_with(":rear_old") && f.label == Lang::En.t("driveCheck.rear_old")), "rear_old mark on legacy rear_old");

        // Modern hub path: rear wheel hub_old_mm (148) vs catalog hub_spacing (142).
        let mut modern = base_doc.clone();
        modern["frame"]["geometry"]["rear_old"] = json!(148.0);
        modern["wheels"]["rear"]["hub_old_mm"] = json!(148.0);
        modern["drivetrain"]["catalog"] = json!({"internal_drive": {"id": "classified-powershift-hub-142-cd27"}});
        let modern_app = make(Lang::En, crate::settings::Units::Millimetres, modern);
        let form = compatibility(&Ctx { lang: Lang::En, units: crate::settings::Units::Millimetres, app: &modern_app, sel: &BTreeMap::new() });
        let rows = table_rows(&form);
        let old_row = rows.iter().find(|r| r[0] == Lang::En.t("driveCheck.rear_old")).expect("modern rear_old row");
        assert!(old_row[2].contains("148 mm") && old_row[2].contains("142 mm"), "modern OLD: {:?}", old_row[2]);
        assert!(form.fields.iter().any(|f| f.key.starts_with("compat_row:") && f.key.ends_with(":rear_old") && f.label == Lang::En.t("driveCheck.rear_old")), "rear_old mark on modern rear_old");

        // Legacy hub in inches.
        let inch_app = make(Lang::En, crate::settings::Units::Inches, legacy);
        let form_in = compatibility(&Ctx { lang: Lang::En, units: crate::settings::Units::Inches, app: &inch_app, sel: &BTreeMap::new() });
        let old_in = table_rows(&form_in).into_iter().find(|r| r[0] == Lang::En.t("driveCheck.rear_old")).unwrap();
        assert!(old_in[2].contains("5.59 in") && old_in[2].contains("5.31 in"), "inch OLD: {:?}", old_in[2]);

        // Status-only Effigear and Gates rows omit empty Project/Catalogue dashes and fake "—" part name.
        let mut gates = base_doc;
        gates["drivetrain"]["chainrings"] = json!([{"teeth": 39, "chainline_mm": 45.0, "thickness_mm": 3.0}]);
        gates["drivetrain"]["selected_chainring"] = json!(0);
        gates["drivetrain"]["cassette"] = json!([{"teeth": 19, "chainline_mm": 45.0, "thickness_mm": 2.0}]);
        gates["drivetrain"]["selected_cog"] = json!(0);
        gates["drivetrain"]["catalog"] = json!({"internal_drive": {"id": "effigear-mimic-evo-6"}});
        gates["drivetrain"]["sizing"] = json!({
            "mode": "belt",
            "belt_pitch_mm": 11.0,
            "gates": {
                "product_line": "CDX",
                "belt_part_number": "11M-108T-12CTS BLUE",
                "front_sprocket_part_number": "CT11394AA",
                "rear_sprocket_part_number": "CT1119SMN"
            }
        });
        let gates_app = make(Lang::It, crate::settings::Units::Millimetres, gates);
        let form = compatibility(&Ctx { lang: Lang::It, units: crate::settings::Units::Millimetres, app: &gates_app, sel: &BTreeMap::new() });
        let rows = table_rows(&form);
        for row in &rows {
            assert!(!row[2].contains("Progetto: — · Catalogo: —"), "empty dashes in {}: {:?}", row[0], row[2]);
            assert!(!row[2].starts_with("—\n") && row[2] != "—", "lone dash part in {}: {:?}", row[0], row[2]);
            assert!(!row[2].contains("di — "), "fake part name in {}: {:?}", row[0], row[2]);
        }
        let open_row = rows.iter().find(|r| r[0] == Lang::It.t("driveCheck.frame_opening")).unwrap();
        assert!(open_row[2].contains(Lang::It.t(&format!("cmd.{}", configurator::CMD))), "frame_opening points to Configurator: {:?}", open_row[2]);
    }

    #[test]
    fn drive_compat_hub_pictogram_lights_only_inner_face_dimension() {
        let raw = include_str!("../../assets/i18n/shell-diagram-sc2-home.json");
        let table: Value = serde_json::from_str(raw).unwrap();
        let svg = table["diagram.drive_compat.svg"]["*"].as_str().unwrap();
        let marks = table["diagram.drive_compat.marks"]["*"].as_str().unwrap();
        // Main's comparison pictogram and all existing mark positions stay untouched.
        assert!(svg.contains("<path data-d=\"comparison\" d=\"M20 30H90M20 30l8-5m-8 5 8 5M90 45H20m70-5-8-5m8 5-8 5\"/>"), "comparison restored");
        assert_eq!(
            marks,
            "comparison 0.15 0.21;chainline 0.47 0.19;chainline_spec 0.81 0.19;links 0.15 0.62;sprocket_overlap 0.47 0.58;rear_old 0.153 0.94;capacity_front 0.81 0.86;capacity_rear 0.47 0.86;cable_pull 0.83 0.58"
        );
        // Neutral dropouts and hub carry no data-d; only the inner-face dimension is tagged rear_old.
        assert!(svg.contains("<path d=\"M22 140h6v24h-6zM82 140h6v24h-6z"), "missing neutral dropouts/hub");
        assert_eq!(svg.matches("data-d=\"rear_old\"").count(), 1, "only the rear_old dimension may light: {svg}");
        assert!(svg.contains("<path data-d=\"rear_old\" d=\"M28 164v10M82 164v10M28 169h54"), "dimension must span inner faces");
        // All 6 languages carry the rear_old caption.
        for code in ["it", "en", "de", "es", "fr", "pt"] {
            assert!(table["diagram.drive_compat.caption.rear_old"][code].as_str().is_some_and(|s| !s.is_empty()), "{code}");
        }
    }
}
