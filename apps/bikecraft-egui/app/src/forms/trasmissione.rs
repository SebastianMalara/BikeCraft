//! Drivetrain editing, configuration and indexing studies.

use std::{collections::BTreeMap, sync::OnceLock};

use serde_json::{json, Map, Value};

use super::{no_instant, Anchor, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, TreeRow, Unit};
use crate::{app::BikeCraftApp, engine::Engine};

#[path = "../widgets/drive_grid.rs"]
mod drive_grid;
use drive_grid::{Edit, Grid, MAX_TEETH, MIN_TEETH};

#[rustfmt::skip]
pub const PANELS: &[Panel] = &[
    Panel { cmd: "drive_wizard", frame_lock: false, build: wizard, apply: apply_wizard, instant: wizard_instant, action: wizard_action },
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
        form.notes.push(c.lang.f("driveWizard.missingHelp", &[("setup", c.lang.t("driveWizard.title"))]));
        form.push(button(c, "attach", "driveWizard.title"));
        return false;
    }
    true
}

fn attach(app: &mut BikeCraftApp, _: &str) -> Outcome {
    app.open_command("drive_wizard");
    Ok(None)
}

fn drive<'a>(c: &'a Ctx<'_>) -> &'a Value {
    &c.scene()["drivetrain"]["parameters"]
}

fn solve(engine: &Engine, op: &str, payload: Value) -> Result<Value, String> {
    let reply = bikecraft_core::execute(&json!({"contract_version":1,"operation":op,"payload":payload}), engine.resources());
    if reply["ok"] == true {
        Ok(reply["result"].clone())
    } else {
        Err(value(&reply["errors"][0]["message"]))
    }
}

// studio.js: drivetrainChanges → previewPayload. A drivetrain-only edit
// leaves the frame solver's mode and values out of the request.
fn geometry_changes(d: &Draft, changes: Value) -> Outcome {
    let mut payload = json!({
        "document":d.doc(), "changes":{}, "wheel_changes":{},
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

fn schematic() -> Form {
    Form { schematic: true, ..Form::default() }
}

fn dimensions(c: &Ctx, form: &mut Form, specs: &[(&str, Unit, Anchor)]) {
    for &(key, unit, anchor) in specs {
        form.push(c.num(key, &format!("drive.{key}"), unit, drive(c)[key].as_f64()).at(anchor));
    }
}

fn cranks(c: &Ctx) -> Form {
    let mut f = schematic();
    if installed(c, &mut f) {
        use Anchor::{Between, Point};
        dimensions(
            c,
            &mut f,
            &[
                ("crank_length_mm", Unit::Mm, Point("bb")),
                ("q_factor_mm", Unit::Mm, Between("bb", "seat_top")),
                ("cadence_rpm", Unit::Plain, Point("seat_top")),
                ("crank_phase_deg", Unit::Deg, Between("bb", "rear_axle")),
                ("crank_arm_width_mm", Unit::Mm, Point("bb")),
                ("crank_arm_thickness_mm", Unit::Mm, Point("bb")),
                ("spindle_diameter_mm", Unit::Mm, Point("bb")),
            ],
        );
    }
    f
}

fn pedals(c: &Ctx) -> Form {
    let mut f = schematic();
    if installed(c, &mut f) {
        dimensions(
            c,
            &mut f,
            &[
                ("pedal_length_mm", Unit::Mm, Anchor::Point("bb")),
                ("pedal_width_mm", Unit::Mm, Anchor::Between("bb", "rear_axle")),
                ("pedal_thickness_mm", Unit::Mm, Anchor::Between("bb", "seat_top")),
            ],
        );
    }
    f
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

fn teeth_key(s: &str) -> Option<u64> {
    s.parse().ok().filter(|n| (8..=100).contains(n))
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
    let mut f = Form { window: true, schematic: true, ..Form::default() };
    f.push(Field::new(GRID_FIELD, "", Kind::Heading, ""));
    f.heading(&c.t("driveGrid.dimensions"));
    let p = gear_part(c);
    f.push(
        c.choice("part", "p3.part", options(c, &[(RINGS.key, "drive.chainrings"), (COGS.key, "drive.cassette")]), p.key)
            .behaviour(Behaviour::Instant),
    );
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
        let mut ratio = format!("{:.2}", metric.as_f64().unwrap_or_else(|| teeth(ring) as f64 / teeth(cog) as f64));
        if lang != crate::i18n::Lang::En {
            ratio = ratio.replace('.', ",");
        }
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
    let anchor = Anchor::Point(if p.key == RINGS.key { "bb" } else { "rear_axle" });
    f.push(c.num("teeth", &format!("driveWizard.edit.{}", p.grid), Unit::Plain, row["teeth"].as_f64()).at(anchor));
    for (field, label) in
        [("chainline_mm", "drive.chainline_mm"), ("thickness_mm", "drive.thickness_mm"), ("outer_diameter_mm", "drive.outerDiameter")]
    {
        f.push(c.num(field, label, Unit::Mm, row[field].as_f64()).at(anchor));
    }
    if p.key == RINGS.key {
        f.push(c.check("bolts", "drive.boltEnable", row["bolt_heads"].is_object()));
        for &(key, label, unit, default) in BOLTS {
            f.push(c.num(&format!("bolts/{key}"), label, unit, row["bolt_heads"][key].as_f64().or(Some(default))));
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
    let mut f = schematic();
    if !installed(c, &mut f) {
        return f;
    }
    let metrics = &c.scene()["drivetrain"]["metrics"];
    for (p, key, point) in [(RINGS, "front_chainline_selected_mm", "bb"), (COGS, "rear_chainline_selected_mm", "rear_axle")] {
        f.push(c.num(p.key, &format!("mounted.{}", p.key), Unit::Mm, metrics[key].as_f64()).at(Anchor::Point(point)));
    }
    f.info("offset", &c.t("p3.chainline_offset"), c.mm(metrics["chainline_offset_mm"].as_f64()));
    f.info("front_mean", &c.t("p3.front_mean"), c.mm(metrics["front_chainline_mean_mm"].as_f64()));
    f.info("rear_mean", &c.t("p3.rear_mean"), c.mm(metrics["rear_chainline_mean_mm"].as_f64()));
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
    let mut f = schematic();
    if !installed(c, &mut f) {
        return f;
    }
    dimensions(c, &mut f, &[("chain_pitch_mm", Unit::Mm, Anchor::Between("bb", "rear_axle"))]);
    let sizing = &drive(c)["sizing"];
    let mode = sizing["mode"].as_str().unwrap_or("derailleur");
    f.push(c.choice("mode", "sizing.mode", options(c, SIZING), mode));
    f.push(c.num("extra_pairs", "sizing.extra", Unit::Plain, sizing["extra_pairs"].as_f64()));
    f.push(
        c.num("belt_pitch_mm", "sizing.pitch", Unit::Mm, sizing["belt_pitch_mm"].as_f64().or(Some(11.0)))
            .enabled(sizing["gates"].is_null()),
    );
    f.push(
        Field::new(
            "belt_teeth",
            c.t("sizing.counts"),
            Kind::Text,
            array(&sizing["belt_teeth"]).iter().map(value).collect::<Vec<_>>().join(", "),
        )
        .enabled(sizing["gates"].is_null()),
    );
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
            ("current", &decimal(&sizing["center_distance_mm"], 2)),
            ("min", &decimal(&travel["min_mm"], 2)),
            ("max", &decimal(&travel["max_mm"], 2)),
            ("offset", &decimal(&sizing["chainline_offset_mm"], 2)),
        ],
    ));
}

fn apply_chain(d: &Draft) -> Outcome {
    let sizing = &d.scene()["drivetrain"]["parameters"]["sizing"];
    let mut out = json!({});
    if let Some(pitch) = d.get("chain_pitch_mm") {
        out["chain_pitch_mm"] = pitch.clone();
    }
    if d.edits.iter().any(|(f, _)| f.key != "chain_pitch_mm") {
        let mode = d.text("mode").unwrap_or_default();
        let mut next = if sizing.is_object() {
            sizing.clone()
        } else {
            json!({"mode":"derailleur","extra_pairs":null,"belt_pitch_mm":11,"belt_teeth":[]})
        };
        next["mode"] = json!(mode);
        if mode == "belt" && next["gates"].is_null() {
            if let Some(pitch) = d.get("belt_pitch_mm") {
                next["belt_pitch_mm"] = pitch.clone();
            }
            if let Some(text) = d.get("belt_teeth").and_then(Value::as_str) {
                let counts: Vec<_> = text
                    .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
                    .filter(|s| !s.is_empty())
                    .map(str::parse::<u64>)
                    .collect();
                let valid = counts.iter().flatten().copied().collect::<std::collections::BTreeSet<_>>();
                if counts.len() != valid.len() || counts.len() > 30 || valid.iter().any(|n| !(8..=1000).contains(n)) {
                    return Err(d.app.lang().t("sizing.invalidCounts").into());
                }
                next["belt_teeth"] = json!(counts.into_iter().flatten().collect::<Vec<_>>());
            }
        } else if mode != "belt" && d.get("extra_pairs").is_some() {
            next["extra_pairs"] = integer(d.num("extra_pairs", Unit::Plain));
        }
        out["sizing"] = next;
    }
    geometry_changes(d, out)
}

const FRONT: &[(&str, &str, Unit, f64)] = &[
    ("mount_height_mm", "frontShift.height", Unit::Mm, 105.0),
    ("direct_spacing_mm", "frontShift.spacing", Unit::Mm, 22.0),
    ("pitch_gap_mm", "frontShift.pitchGap", Unit::Mm, 4.0),
    ("cage_length_mm", "frontShift.cageLength", Unit::Mm, 65.0),
    ("cage_width_mm", "frontShift.cageWidth", Unit::Mm, 12.0),
    ("cage_angle_deg", "frontShift.cageAngle", Unit::Deg, 20.0),
    ("cage_yaw_deg", "frontShift.cageYaw", Unit::Deg, 0.0),
];
const REAR: &[(&str, &str, Unit, f64)] = &[
    ("pitch_gap_mm", "rearShift.pitchGap", Unit::Mm, 8.0),
    ("cage_length_mm", "rearShift.pulleySpacing", Unit::Mm, 75.0),
    ("cage_angle_deg", "rearShift.cageAngle", Unit::Deg, 35.0),
    ("guide_angle_deg", "rearShift.upperAngle", Unit::Deg, 20.0),
    ("guide_teeth", "rearShift.upperTeeth", Unit::Plain, 11.0),
    ("tension_teeth", "rearShift.lowerTeeth", Unit::Plain, 11.0),
];

fn derailleurs(c: &Ctx) -> Form {
    let mut f = schematic();
    if !installed(c, &mut f) {
        return f;
    }
    let side = c.sel("side", "front_derailleur");
    let front = side == "front_derailleur";
    let drive = drive(c);
    let pose = &drive[&side];
    let resolved = &c.scene()["drivetrain"][&side];
    f.push(
        c.choice(
            "side",
            "p3.part",
            options(c, &[("front_derailleur", "drive.frontDerailleur"), ("rear_derailleur", "drive.rearDerailleur")]),
            &side,
        )
        .behaviour(Behaviour::Selector),
    );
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
            f.notes.push(c.lang.f(key, &[("value", &decimal(&mount["clamp_diameter_mm"], 2))]));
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
                    ("gap", &decimal(&resolved["active_pitch_gap_mm"], 2)),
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
                    ("gap", &decimal(&resolved["pitch_gap_mm"], 1)),
                    ("spacing", &decimal(&resolved["cage_length_mm"], 1)),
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
                f.notes.push(c.lang.f(key, &[("length", &decimal(&route["length_mm"], 1))]));
            }
        }
    }
    for &(key, copy, unit, default) in if front { FRONT } else { REAR } {
        f.push(c.num(key, copy, unit, pose[key].as_f64().or(Some(default))).at(if front {
            Anchor::Between("bb", "seat_top")
        } else {
            Anchor::Point("rear_axle")
        }));
    }
    f
}

fn apply_derailleurs(d: &Draft) -> Outcome {
    // front-derailleur.js / rear-derailleur.js: changes.
    let side = d.sel("side", "front_derailleur");
    let front = side == "front_derailleur";
    let saved = &d.scene()["drivetrain"]["parameters"][&side];
    let family = d.text("family").unwrap_or_default();
    if family == "none" {
        return if saved.is_null() { Ok(None) } else { geometry_changes(d, json!({side: null})) };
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
    geometry_changes(d, json!({side:pose}))
}

fn decimal(v: &Value, digits: usize) -> String {
    v.as_f64().map_or_else(|| value(v), |n| format!("{n:.digits$}"))
}

fn gear_table(c: &Ctx) -> Form {
    let mut f = Form::default();
    if !installed(c, &mut f) {
        return f;
    }
    let drivetrain = drive(c);
    let metrics = &c.scene()["drivetrain"]["metrics"];
    let selected = &metrics["selected"];
    let gear = &selected["internal_gear_index"];
    let mut columns = vec![c.t("drive.cog")];
    let rings = array(&drivetrain["chainrings"]);
    columns.extend(rings.iter().map(|r| c.lang.f("drive.gearTeeth", &[("count", &value(&r["teeth"]))])));
    let result = array(&metrics["combinations"]);
    let rows = array(&drivetrain["cassette"])
        .iter()
        .enumerate()
        .map(|(i, cog)| {
            let mut row = vec![c.lang.f("drive.gearTeeth", &[("count", &value(&cog["teeth"]))])];
            row.extend((0..rings.len()).map(|r| {
                let entry = result.iter().find(|e| &e["internal_gear_index"] == gear && e["cog_index"] == i && e["chainring_index"] == r);
                entry.map_or_else(
                    || "—".into(),
                    |e| {
                        let active = if selected["cog_index"] == i && selected["chainring_index"] == r { "● " } else { "" };
                        let metres = e["rollout_mm"].as_f64().unwrap_or_default() / 1000.0;
                        let evidence = if e["internal_ratio_provenance"] == "third_party" {
                            format!(" · {}", c.t("catalogEvidence.unofficial"))
                        } else {
                            String::new()
                        };
                        format!("{active}{} · {metres:.2} m{evidence}", decimal(&e["ratio"], 2))
                    },
                )
            }));
            row
        })
        .collect();
    f.heading(&c.t("drive.tableCaption"));
    f.push(Field::new("ratios", "", Kind::Table { columns, rows }, ""));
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
        _ => "",
    }
}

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

fn compatibility_rows(c: &Ctx, drivetrain: &Value, issues_only: bool) -> Vec<Vec<String>> {
    // drivetrain-wizard.js: reportRows and checkValues.
    let sizing = &drivetrain["metrics"]["sizing"];
    let reports = drivetrain["catalog"].as_object().into_iter().flat_map(Map::values).chain(std::iter::once(&sizing["gates"]));
    let mut result = Vec::new();
    for report in reports {
        for (key, check) in report["checks"].as_object().into_iter().flatten() {
            let verdict = match check["status"].as_str() {
                Some("compatible" | "verified") => "pass",
                Some("warning") => "warning",
                Some("incompatible") => "error",
                _ => "unknown",
            };
            if issues_only && !matches!(verdict, "warning" | "error") {
                continue;
            }
            let copy = check_label(key);
            let label = if copy.is_empty() { key.replace('_', " ") } else { c.t(copy) };
            result.push(vec![
                label,
                c.t(&format!("driveWizard.verdict.{verdict}")),
                value(&report["id"]),
                fit_value(&check["required"]),
                fit_value(&check["component"]),
                if check["reason"] == "within_derailleur_margin" { c.t("driveWizard.margin") } else { value(&check["reason"]) },
            ]);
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
        result.push(vec![
            c.t(label),
            c.t("driveWizard.verdict.error"),
            "—".into(),
            required,
            actual,
            c.lang.f(message, &[("pair", &pair)]),
        ]);
    }
    result
}

fn checks_table(c: &Ctx, f: &mut Form, result: Vec<Vec<String>>) {
    if result.is_empty() {
        f.notes.push(c.t("driveWizard.fitUnknown"));
    } else {
        f.push(rows(c, &["p3.check", "p3.fit_status", "p3.part", "p3.required", "p3.component", "p3.reason"], result));
    }
}

fn compatibility(c: &Ctx) -> Form {
    let mut f = Form::default();
    if installed(c, &mut f) {
        let drivetrain = &c.scene()["drivetrain"];
        let problems = compatibility_rows(c, drivetrain, true);
        let all = compatibility_rows(c, drivetrain, false);
        if problems.is_empty() && !all.is_empty() && all.iter().all(|row| row[1] == c.lang.t("driveWizard.verdict.pass")) {
            f.notes.push(c.t("driveWizard.compatible"));
        } else {
            checks_table(c, &mut f, problems);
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

const TYPES: &[&str] = &["derailleur", "internal", "single_speed", "belt", "powershift", "schlumpf"];
const BINDINGS: &[&str] = &["crankset", "cassette", "front_derailleur", "rear_derailleur"];

fn catalog() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../../../../../src/bikecraft/data/catalog.json")).expect("bundled catalog"))
}

fn records() -> &'static [Value] {
    array(&catalog()["components"])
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

fn classified(r: &Value) -> bool {
    [
        &r["brand"],
        &r["drivetrain"]["family"],
        &r["interfaces"]["drive_system"],
        &r["interfaces"]["driver_interface"],
        &r["interfaces"]["freehub"],
    ]
    .iter()
    .filter_map(|v| v.as_str())
    .any(|s| {
        let lower = s.to_ascii_lowercase();
        lower.contains("classified") || lower.contains("powershift")
    })
}

fn drive_type(drive: &Value) -> &str {
    let product = record(drive["catalog"]["internal_drive"]["id"].as_str().unwrap_or_default());
    if classified(product) {
        "powershift"
    } else if product["drivetrain"]["system_type"] == "bottom_bracket" {
        "schlumpf"
    } else if drive["catalog"]["internal_drive"]["id"].is_string() {
        "internal"
    } else if drive["sizing"]["mode"] == "single_speed" {
        "single_speed"
    } else if drive["sizing"]["mode"] == "belt" {
        "belt"
    } else {
        "derailleur"
    }
}

fn one_rear(kind: &str, product: &Value) -> bool {
    kind != "derailleur" && (kind != "powershift" || product["drivetrain"]["fit"]["single_sprocket_pair"] == true)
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
        array(&r["source_ids"]).iter().filter_map(|id| array(&catalog()["sources"]).iter().find(|s| &s["id"] == id)).collect();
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

fn catalog_gears() -> &'static [(bool, bool, Value)] {
    static GEARS: OnceLock<Vec<(bool, bool, Value)>> = OnceLock::new();
    GEARS.get_or_init(|| {
        let mut items: Vec<_> = records()
            .iter()
            .filter(|r| matches!(r["kind"].as_str(), Some("crankset" | "cassette")))
            .flat_map(|r| {
                let front = r["kind"] == "crankset";
                let power = classified(r);
                snapshots(r).into_iter().map(move |s| (front, power, s))
            })
            .collect();
        items.sort_by_cached_key(|(_, _, snapshot)| name(snapshot));
        items
    })
}

fn gear_choices(kind: &str, front: bool, single: bool) -> Vec<(String, String)> {
    if kind == "belt" || single && !front {
        return Vec::new();
    }
    catalog_gears()
        .iter()
        .filter(|(is_front, power, _)| *is_front == front && *power == (kind == "powershift" && !front))
        .filter(|(_, _, s)| !single || array(&s["parameters"]["chainring_teeth"]).len() == 1)
        .map(|(_, _, s)| (snapshot_id(s), name(s)))
        .collect()
}

fn wizard_pick(c: &Ctx, key: &str, label: &str, mut list: Vec<(String, String)>, current: &str, empty: &str) -> Field {
    if let Some(problems) = c.sel.get(&format!("picker/{key}")).and_then(|v| serde_json::from_str::<Value>(v).ok()) {
        let show = c.sel("show_issues", "false") == "true";
        list.retain(|(id, _)| id == current || show || problems[id].is_null());
        for (id, label) in &mut list {
            if let Some((check, result)) = problems[id.as_str()].as_object().and_then(|m| m.iter().next()) {
                let copy = check_label(check);
                let check = if copy.is_empty() { check.replace('_', " ") } else { c.t(copy) };
                let status = match result["status"].as_str() {
                    Some("incompatible") => "driveWizard.verdict.error",
                    Some("warning") => "driveWizard.verdict.warning",
                    _ => "driveWizard.verdict.unknown",
                };
                *label = format!("{label} · {check} · {}", c.t(status));
            }
        }
    }
    list.insert(0, ("".into(), c.t(empty)));
    c.choice(key, label, list, current)
}

fn listed(group: &str) -> impl Iterator<Item = &'static Value> + '_ {
    records().iter().filter(move |r| r["kind"] == group)
}

fn record_options<'a>(list: impl Iterator<Item = &'a Value>) -> Vec<(String, String)> {
    let mut out: Vec<_> = list.filter_map(|r| Some((r["id"].as_str()?.into(), name(r)))).collect();
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

fn record_at(c: &Ctx, key: &str, default: &str) -> &'static Value {
    record(&c.sel(key, default))
}

fn selected_counts(drive: &Value, part: GearPart, single: bool) -> String {
    let list = array(&drive[part.key]);
    if single {
        return list
            .get(index(&drive[part.selection]))
            .map_or_else(|| if part.key == RINGS.key { "40".into() } else { "19".into() }, |v| value(&v["teeth"]));
    }
    if list.is_empty() {
        return if part.key == RINGS.key { "40 / 24".into() } else { "11 / 13 / 15 / 17 / 19 / 21 / 24 / 28 / 32 / 36".into() };
    }
    list.iter().map(|r| value(&r["teeth"])).collect::<Vec<_>>().join(" / ")
}

fn wizard_steps(kind: &str) -> &'static [&'static str] {
    if kind == "single_speed" {
        &["type", "front", "rear", "review"]
    } else {
        &["type", "front", "rear", "fit", "review"]
    }
}

fn saved_belt(drive: &Value, group: &str, field: &str) -> &'static str {
    let wanted = &drive["sizing"]["gates"][field];
    if wanted.is_null() {
        return "";
    }
    listed(group).find(|r| part_number(r) == wanted).and_then(|r| r["id"].as_str()).unwrap_or("")
}

fn part_number(r: &Value) -> &Value {
    r.get("sku").or(r.get("model")).unwrap_or(&r["id"])
}

fn wizard(c: &Ctx) -> Form {
    let mut f = Form { window: true, ..Form::default() };
    let doc = &c.app.doc().document;
    let drive = &doc["drivetrain"];
    let original = drive_type(drive);
    let kind = c.sel("type", original);
    let same = kind == original;
    let steps = wizard_steps(&kind);
    let step = c.sel("step", "0").parse::<usize>().unwrap_or(0).min(steps.len() - 1);
    let stage = steps[step];
    let actual_binding = &drive["catalog"];
    let stage_default = if same { actual_binding["internal_drive"]["id"].as_str().unwrap_or("") } else { "" };
    let product = record_at(c, "product", stage_default);
    let saved = |key: &str| if same { actual_binding[key].as_str().unwrap_or("") } else { "" };
    let title = if stage == "review" { c.t("wizard.review") } else { c.t(&format!("driveWizard.{stage}")) };
    f.heading(
        &c.lang.f("driveWizard.step", &[("current", &(step + 1).to_string()), ("total", &steps.len().to_string()), ("title", &title)]),
    );
    match stage {
        "type" => {
            f.push(c.choice(
                "type",
                "driveWizard.type",
                TYPES.iter().map(|s| (s.to_string(), c.t(&format!("driveWizard.type.{s}")))).collect(),
                &kind,
            ));
            if doc["previous_drivetrain"].is_object() {
                f.push(button(c, "restore", "driveWizard.restore"));
            }
        }
        "front" | "rear" => {
            let front = stage == "front";
            let p = if front { RINGS } else { COGS };
            let single = if front { kind != "derailleur" } else { one_rear(&kind, product) };
            if front && kind == "schlumpf" || !front && matches!(kind.as_str(), "internal" | "powershift") {
                let products = listed("internal_drive").filter(|r| match kind.as_str() {
                    "powershift" => classified(r),
                    "schlumpf" => !classified(r) && r["drivetrain"]["system_type"] == "bottom_bracket",
                    _ => !classified(r) && r["drivetrain"]["system_type"] != "bottom_bracket",
                });
                f.push(
                    wizard_pick(
                        c,
                        "product",
                        "catalogPreset.model",
                        record_options(products),
                        &c.sel("product", stage_default),
                        "catalogPreset.choose",
                    )
                    .behaviour(Behaviour::Instant),
                );
                let ratios = array(&product["drivetrain"]["ratios"]);
                if !ratios.is_empty() {
                    let opts = ratios
                        .iter()
                        .enumerate()
                        .map(|(i, v)| {
                            let ratio = v.as_f64().unwrap_or_default();
                            let normal = if product["drivetrain"]["ratio_convention"] == "input_over_output" { 1.0 / ratio } else { ratio };
                            (i.to_string(), format!("{} · {normal:.3}", i + 1))
                        })
                        .collect();
                    let default = if same { index(&actual_binding["internal_drive"]["gear_index"]) } else { 0 };
                    f.push(c.choice("internalGear", "driveWizard.gear", opts, &c.sel("internalGear", &default.to_string())));
                }
            }
            // Re-evaluate the rear count when the selected Powershift hub needs a cassette.
            let slot = if front { "crankset" } else { "cassette" };
            let binding = if same { snapshot_id(&doc["component_presets"][slot]) } else { String::new() };
            let chosen = c.sel(slot, &binding);
            let mut choices = gear_choices(&kind, front, single);
            if !choices.is_empty() || !chosen.is_empty() {
                if !chosen.is_empty() && choices.iter().all(|(id, _)| id != &chosen) {
                    choices.push((chosen.clone(), name(&doc["component_presets"][slot])));
                }
                f.push(wizard_pick(c, slot, "catalogPreset.title", choices, &chosen, "driveWizard.manual").behaviour(Behaviour::Instant));
            }
            let gear_key = if front { "frontTeeth" } else { "rearTeeth" };
            let tooth_key = if front { "chainring_teeth" } else { "cassette_teeth" };
            let chosen_snapshot =
                if chosen == binding && !binding.is_empty() { doc["component_presets"][slot].clone() } else { snapshot(&chosen) };
            let catalog_teeth = &chosen_snapshot["parameters"][tooth_key];
            let belt_key = if front { "beltFront" } else { "beltRear" };
            let belt_part = if front { "front_sprocket_part_number" } else { "rear_sprocket_part_number" };
            let belt_selected = c.sel(belt_key, if same { saved_belt(drive, "belt_sprocket", belt_part) } else { "" });
            let belt_row = record(&belt_selected);
            let label = if kind == "belt" {
                let label = if front { "driveWizard.beltFront" } else { "driveWizard.beltRear" };
                let position = if front { "front" } else { "rear" };
                let choices = listed("belt_sprocket").filter(|r| {
                    r["drivetrain"]["teeth"].is_u64()
                        && (matches!(r["interfaces"]["position"].as_str(), None | Some("both")) || r["interfaces"]["position"] == position)
                });
                f.push(
                    wizard_pick(c, belt_key, "catalogPreset.title", record_options(choices), &belt_selected, "driveWizard.manual")
                        .behaviour(Behaviour::Instant),
                );
                label
            } else if front {
                "drive.chainrings"
            } else if single {
                "driveWizard.rearCog"
            } else {
                "drive.cassette"
            };
            let integrated = front && kind == "schlumpf" && product["drivetrain"]["fit"]["chainring_teeth"].is_number();
            let fixed_teeth = if integrated {
                Some(value(&product["drivetrain"]["fit"]["chainring_teeth"]))
            } else if catalog_teeth.is_array() {
                Some(array(catalog_teeth).iter().map(value).collect::<Vec<_>>().join(" / "))
            } else if belt_row["drivetrain"]["teeth"].is_number() {
                Some(value(&belt_row["drivetrain"]["teeth"]))
            } else {
                None
            };
            f.push(
                Field::new(
                    gear_key,
                    c.t(label),
                    Kind::Text,
                    fixed_teeth.clone().unwrap_or_else(|| c.sel(gear_key, &selected_counts(drive, p, single))),
                )
                .enabled(fixed_teeth.is_none()),
            );
            if front {
                let length = chosen_snapshot["parameters"]["crank_length_mm"].as_f64();
                let mut field = c
                    .num("length", "drive.crank_length_mm", Unit::Mm, length.or(drive["crank_length_mm"].as_f64()).or(Some(170.0)))
                    .enabled(length.is_none());
                if length.is_none() {
                    field.value = c.sel("length", &field.value);
                }
                f.push(field);
            }
        }
        "fit" => {
            if kind == "derailleur" {
                for (key, label) in [
                    ("front_derailleur", "drive.frontDerailleur"),
                    ("rear_derailleur", "drive.rearDerailleur"),
                    ("chain", "driveWizard.chain"),
                ] {
                    let id_key = format!("{key}_id");
                    let selected = c.sel(key, saved(&id_key));
                    f.push(
                        wizard_pick(c, key, label, record_options(listed(key)), &selected, "driveWizard.manual")
                            .behaviour(Behaviour::Instant),
                    );
                    let mounts = array(&record(&selected)["drivetrain"]["mounts"]);
                    if !mounts.is_empty() {
                        let mount_key = format!("{key}_mount");
                        f.push(wizard_pick(
                            c,
                            &mount_key,
                            "driveWizard.mount",
                            mounts.iter().map(|v| (value(v), value(v))).collect(),
                            &c.sel(&mount_key, saved(&mount_key)),
                            "driveWizard.unknown",
                        ));
                    }
                }
            } else if kind == "belt" {
                let mut field = c.num("pitch", "sizing.pitch", Unit::Mm, drive["sizing"]["belt_pitch_mm"].as_f64().or(Some(11.0)));
                field.value = c.sel("pitch", &field.value);
                f.push(field);
                f.notes.push(c.t("driveWizard.beltFit"));
                let front = record_at(c, "beltFront", saved_belt(drive, "belt_sprocket", "front_sprocket_part_number"));
                let rear = record_at(c, "beltRear", saved_belt(drive, "belt_sprocket", "rear_sprocket_part_number"));
                if let Some(line) = front["drivetrain"]["product_line"].as_str().or(rear["drivetrain"]["product_line"].as_str()) {
                    let line = if line.starts_with("CDX:") { "CDX" } else { line };
                    f.push(wizard_pick(
                        c,
                        "beltChoice",
                        "driveWizard.beltProduct",
                        record_options(listed("belt").filter(|r| r["drivetrain"]["product_line"] == line)),
                        &c.sel("beltChoice", saved_belt(drive, "belt", "belt_part_number")),
                        "driveWizard.unknown",
                    ));
                    for (key, label, sprocket) in
                        [("front_mount", "driveWizard.beltFront", front), ("rear_mount", "driveWizard.beltRear", rear)]
                    {
                        if let Some(mount) = sprocket["interfaces"]["mount"].as_str() {
                            f.push(wizard_pick(
                                c,
                                key,
                                label,
                                vec![(mount.into(), mount.into())],
                                &c.sel(key, drive["sizing"]["gates"][key].as_str().unwrap_or("")),
                                "driveWizard.unknown",
                            ));
                        }
                    }
                    for (key, values) in [
                        ("frame_opening", &["none", "frame_split", "splittable_stay", "elevated_chainstay"][..]),
                        ("tensioner_kind", &["none", "sliding_dropout", "horizontal_dropout", "eccentric_bb", "eccentric_hub"][..]),
                    ] {
                        f.push(wizard_pick(
                            c,
                            key,
                            &format!("driveWizard.{key}"),
                            values.iter().map(|v| (v.to_string(), c.t(&format!("driveWizard.{v}")))).collect(),
                            &c.sel(key, drive["sizing"]["gates"][key].as_str().unwrap_or("")),
                            "driveWizard.unknown",
                        ));
                    }
                }
            } else {
                for (key, spec) in [
                    ("gearbox_mount", "gearbox_mount"),
                    ("rear_dropout", "rear_dropout"),
                    ("rear_axle", "rear_axle"),
                    ("rear_torque_reaction", "rear_torque_reaction"),
                    ("bb_shell_standard", "bb_shell_standard"),
                    ("bb_mount_mode", "bb_mount_modes"),
                    ("rear_sprocket_interface", "rear_sprocket_interface"),
                ] {
                    let single_pair = kind == "powershift" && one_rear(&kind, product) && key == "rear_sprocket_interface";
                    let choices = if single_pair { vec![json!("9_spline")] } else { array(&product["drivetrain"]["fit"][spec]).to_vec() };
                    if choices.is_empty() {
                        continue;
                    }
                    let mut opts: Vec<_> = choices.iter().map(|v| (value(v), value(v))).collect();
                    opts.push(("none".into(), c.t("driveWizard.none")));
                    let label = if single_pair { "driveWizard.rearCog".into() } else { format!("driveWizard.{key}") };
                    f.push(wizard_pick(
                        c,
                        key,
                        &label,
                        opts,
                        &c.sel(key, actual_binding["frame_fit"][key].as_str().filter(|_| same).unwrap_or("")),
                        "driveWizard.unknown",
                    ));
                }
                if kind == "internal" {
                    for (p, key) in [(RINGS, "frontLine"), (COGS, "rearLine")] {
                        let mut field = c.num(
                            key,
                            &format!("driveWizard.{key}"),
                            Unit::Mm,
                            drive[p.key][index(&drive[p.selection])]["chainline_mm"].as_f64(),
                        );
                        field.value = c.sel(key, &field.value);
                        f.push(field);
                    }
                }
            }
        }
        _ => {
            if let Some(preview) = c.sel.get("preview").and_then(|v| serde_json::from_str::<Value>(v).ok()) {
                let drive = &preview["document"]["drivetrain"];
                let fit = &preview["drivetrain"];
                f.info("review_type", &c.t("driveWizard.type"), c.t(&format!("driveWizard.type.{kind}")));
                f.info("review_crank", &c.t("drive.crank_length_mm"), c.mm(drive["crank_length_mm"].as_f64()));
                f.info("review_front", &c.t("drive.chainrings"), selected_counts(drive, RINGS, false));
                f.info("review_rear", &c.t("drive.cassette"), selected_counts(drive, COGS, false));
                f.info("review_ratio", &c.t("drive.ratio"), decimal(&fit["metrics"]["selected"]["ratio"], 2));
                checks_table(c, &mut f, compatibility_rows(c, fit, false));
                if !compatibility_rows(c, fit, true).is_empty() {
                    f.notes.push(c.t("driveWizard.incompatible"));
                }
                if matches!(drive["catalog"]["internal_drive"]["id"].as_str(), Some("shimano-sg-s700" | "shimano-sg-s7001-11")) {
                    f.push(button(c, "explore", "drivetrainLab.title"));
                }
                f.push(button(c, "install", "apply"));
            }
        }
    }
    if kind == "derailleur" && matches!(stage, "front" | "rear" | "fit") {
        f.push(
            c.check("show_issues", "driveWizard.showIncompatible", c.sel("show_issues", "false") == "true").behaviour(Behaviour::Instant),
        );
    }
    if step > 0 {
        f.push(button(c, "back", "wizard.back"));
    }
    if step + 1 < steps.len() {
        f.push(button(c, "next", "wizard.next"));
    }
    f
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

fn compact_gears(rows: &[Value]) -> Vec<Value> {
    rows.iter().map(|r| json!({"teeth":r["teeth"],"chainline_mm":r["chainline_mm"]})).collect()
}

fn refresh_picker(app: &BikeCraftApp, answers: &mut BTreeMap<String, String>) -> Result<(), String> {
    // drivetrain-wizard.js: pickerSelection and filteredPicker.
    let doc = &app.doc().document;
    let original = drive_type(&doc["drivetrain"]);
    let get = |key: &str| answers.get(key).map(String::as_str);
    let kind = get("type").unwrap_or(original);
    if kind != "derailleur" {
        return Ok(());
    }
    let step = get("step").and_then(|s| s.parse::<usize>().ok()).unwrap_or_default();
    let slots: &[&str] = match wizard_steps(kind).get(step) {
        Some(&"front") => &["crankset"],
        Some(&"rear") => &["cassette"],
        Some(&"fit") => &["front_derailleur", "rear_derailleur", "chain"],
        _ => return Ok(()),
    };
    let saved = &doc["drivetrain"];
    let mut drive = if saved.is_null() {
        solve(&app.engine, "assembly.drivetrain", json!({"document":doc}))?["document"]["drivetrain"].clone()
    } else {
        saved.clone()
    };
    let mut selection = json!({});
    for (p, key, slot) in [(RINGS, "frontTeeth", "crankset"), (COGS, "rearTeeth", "cassette")] {
        if let Some(numbers) = get(key).and_then(|s| counts(app, s, p.limit).ok()) {
            drive[p.key] = p.preset(app, &drive, &numbers, false)?[p.key].clone();
        }
        let binding =
            get(slot).map(snapshot).unwrap_or_else(|| if kind == original { doc["component_presets"][slot].clone() } else { Value::Null });
        if !binding.is_null() {
            if let Some(rows) = catalog_rows(app, &drive, p, &binding["parameters"])? {
                drive[p.key] = json!(rows);
            }
            selection[format!("{slot}_id")] = binding["id"].clone();
        }
        selection[p.key] = json!(compact_gears(array(&drive[p.key])));
    }
    for key in ["front_derailleur_id", "rear_derailleur_id", "chain_id", "front_derailleur_mount", "rear_derailleur_mount"] {
        let answer = get(key.strip_suffix("_id").unwrap_or(key));
        if let Some(id) = answer {
            if !id.is_empty() {
                selection[key] = json!(id);
            }
        } else if kind == original && saved["catalog"][key].is_string() {
            selection[key] = saved["catalog"][key].clone();
        }
    }
    if saved["catalog"]["front_clamp_diameter_mm"].is_number() {
        selection["front_clamp_diameter_mm"] = saved["catalog"]["front_clamp_diameter_mm"].clone();
    }
    let mut updates = Vec::new();
    for &slot in slots {
        let mut candidates = Vec::new();
        let mut ids = Vec::new();
        if matches!(slot, "crankset" | "cassette") {
            let front = slot == "crankset";
            for (_, _, row) in catalog_gears().iter().filter(|(p, power, _)| *p == front && !power) {
                let p = if front { RINGS } else { COGS };
                let Ok(rows) = catalog_rows(app, &drive, p, &row["parameters"]) else { continue };
                let mut candidate = json!({"id":row["id"]});
                if let Some(rows) = rows {
                    candidate["gears"] = json!(compact_gears(&rows));
                }
                candidates.push(candidate);
                ids.push(snapshot_id(row));
            }
        } else {
            for r in listed(slot) {
                if let Some(id) = r["id"].as_str() {
                    candidates.push(json!({"id":id}));
                    ids.push(id.to_string());
                }
            }
        }
        let report = solve(&app.engine, "drivetrain.picker", json!({"slot":slot,"selection":selection,"candidates":candidates}))?;
        let problems: Map<_, _> = ids
            .into_iter()
            .zip(array(&report["problems"]))
            .filter(|(_, v)| v.as_object().is_some_and(|m| !m.is_empty()))
            .map(|(id, v)| (id, v.clone()))
            .collect();
        updates.push((format!("picker/{slot}"), Value::Object(problems).to_string()));
    }
    answers.extend(updates);
    Ok(())
}

fn wizard_answers(app: &BikeCraftApp) -> BTreeMap<String, String> {
    let Some(panel) = app.panel() else { return BTreeMap::new() };
    let mut answers = panel.sel.clone();
    if let Some(form) = app.form() {
        for (f, text) in form.fields.iter().zip(&panel.draft) {
            if matches!(f.kind, Kind::Choice(_) | Kind::Number { .. } | Kind::Text) {
                answers.insert(f.key.clone(), text.trim().into());
            }
        }
    }
    answers
}

fn wizard_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    let mut answers = wizard_answers(app);
    answers.insert(key.into(), value.into());
    if key == "product" {
        answers.remove("internalGear");
        let product = record(value);
        if answers.get("type").is_some_and(|kind| kind == "powershift") && one_rear("powershift", product) {
            answers.remove("cassette");
            if let Some(count) = answers.get_mut("rearTeeth") {
                *count = count.split(['/', ',']).next().unwrap_or("").trim().into();
            }
        }
    }
    answers.remove(&format!("{key}_mount"));
    if key != "show_issues" {
        refresh_picker(app, &mut answers)?;
    }
    if let Some(panel) = app.panel_mut() {
        panel.sel = answers;
    }
    Ok(None)
}

fn counts(app: &BikeCraftApp, s: &str, limit: usize) -> Result<Vec<u64>, String> {
    let values: Option<Vec<_>> = s.split(['/', ',']).map(|n| teeth_key(n.trim())).collect();
    if let Some(v) =
        values.filter(|v| !v.is_empty() && v.len() <= limit && v.iter().collect::<std::collections::BTreeSet<_>>().len() == v.len())
    {
        return Ok(v);
    }
    Err(app.lang().f("driveWizard.teethError", &[("min", "8"), ("max", "100"), ("limit", &limit.to_string())]))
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

fn wizard_mm(app: &BikeCraftApp, entered: &str, initial: f64) -> Option<f64> {
    let units = app.settings.units;
    if entered == super::format(units, Unit::Mm, initial) {
        Some(initial)
    } else {
        super::parse(units, Unit::Mm, entered)
    }
}

fn wizard_result(app: &BikeCraftApp, answers: &BTreeMap<String, String>) -> Result<Value, String> {
    // drivetrain-wizard.js: buildPreview. All candidate operations are immutable;
    // the review's final Apply commits the candidate in a single history step.
    let get = |key: &str| answers.get(key).map_or("", String::as_str);
    let source = &app.doc().document;
    let installed = !source["drivetrain"].is_null();
    let kind = get("type");
    let same = kind == drive_type(&source["drivetrain"]);
    let product = record(get("product"));
    let single_rear = one_rear(kind, product);
    let front_counts = counts(app, get("frontTeeth"), if kind == "derailleur" { RINGS.limit } else { 1 })?;
    let rear_counts = counts(app, get("rearTeeth"), if single_rear { 1 } else { COGS.limit })?;
    let initial_length = snapshot(get("crankset"))["parameters"]["crank_length_mm"]
        .as_f64()
        .or(source["drivetrain"]["crank_length_mm"].as_f64())
        .unwrap_or(170.0);
    let length = wizard_mm(app, get("length"), initial_length)
        .filter(|v| *v >= 1.0)
        .ok_or_else(|| app.lang().f("field_invalid", &[("field", app.lang().t("drive.crank_length_mm")), ("text", get("length"))]))?;
    let initial_pitch = source["drivetrain"]["sizing"]["belt_pitch_mm"].as_f64().unwrap_or(11.0);
    let pitch = wizard_mm(app, get("pitch"), initial_pitch).unwrap_or(initial_pitch);
    let mut doc =
        if installed { source.clone() } else { solve(&app.engine, "assembly.drivetrain", json!({"document":source}))?["document"].clone() };
    let drive = doc["drivetrain"].clone();
    let mut changes = json!({"crank_length_mm":length});
    for (p, counts) in [(RINGS, front_counts), (COGS, rear_counts)] {
        if array(&drive[p.key]).iter().map(teeth).ne(counts.iter().copied()) {
            changes.as_object_mut().unwrap().extend(p.preset(app, &drive, &counts, false)?.as_object().unwrap().clone());
        }
    }
    if matches!(kind, "belt" | "internal") {
        let front = changes.get(RINGS.key).unwrap_or(&drive[RINGS.key])[0].clone();
        let rear = changes.get(COGS.key).unwrap_or(&drive[COGS.key])[0].clone();
        if kind == "belt" {
            if !same || !installed {
                let mut rear = rear;
                rear["chainline_mm"] = front["chainline_mm"].clone();
                changes[COGS.key] = json!([rear]);
            }
        } else {
            for (p, key, mut row) in [(RINGS, "frontLine", front), (COGS, "rearLine", rear)] {
                if !get(key).is_empty() {
                    let line =
                        super::parse(app.settings.units, Unit::Mm, get(key)).filter(|v| (0.0..150.0).contains(v)).ok_or_else(|| {
                            app.lang().f("field_invalid", &[("field", app.lang().t(&format!("driveWizard.{key}"))), ("text", get(key))])
                        })?;
                    row["chainline_mm"] = json!(line);
                    changes[p.key] = json!([row]);
                }
            }
        }
    }
    let mode = if kind == "belt" {
        "belt"
    } else if single_rear {
        "single_speed"
    } else {
        "derailleur"
    };
    let saved = if same { &drive["sizing"] } else { &Value::Null };
    if saved.is_object() || mode != "derailleur" {
        changes["sizing"] = if saved.is_object() { saved.clone() } else { json!({}) };
        changes["sizing"]["mode"] = json!(mode);
        changes["sizing"]["belt_pitch_mm"] = json!(pitch);
    } else if !same {
        changes["sizing"] = Value::Null;
    }
    if !same && installed {
        for key in ["catalog", "rear_derailleur", "front_derailleur"] {
            if !drive[key].is_null() {
                changes[key] = Value::Null;
            }
        }
    }
    if kind == "belt" {
        let front = record(get("beltFront"));
        let rear = record(get("beltRear"));
        if let Some(line) = front["drivetrain"]["product_line"].as_str().or(rear["drivetrain"]["product_line"].as_str()) {
            let pitch = front["drivetrain"]["belt_pitch_mm"].as_f64().or(rear["drivetrain"]["belt_pitch_mm"].as_f64()).unwrap_or(pitch);
            changes["sizing"]["belt_pitch_mm"] = json!(pitch);
            let mut gates = json!({"product_line":line});
            for (field, part) in [
                ("front_sprocket_part_number", front),
                ("rear_sprocket_part_number", rear),
                ("belt_part_number", record(get("beltChoice"))),
            ] {
                if !part.is_null() {
                    gates[field] = part_number(part).clone();
                }
            }
            for key in ["front_mount", "rear_mount", "frame_opening", "tensioner_kind"] {
                if !get(key).is_empty() {
                    gates[key] = json!(get(key));
                }
            }
            changes["sizing"]["gates"] = gates;
        } else if let Some(sizing) = changes["sizing"].as_object_mut() {
            sizing.remove("gates");
        }
    }
    if matches!(kind, "internal" | "powershift" | "schlumpf") {
        if product.is_null() {
            return Err(app.lang().t("driveWizard.chooseProduct").into());
        }
        let mut catalog = if same && drive["catalog"].is_object() { drive["catalog"].clone() } else { json!({}) };
        catalog["internal_drive"] = json!({"id":get("product")});
        if !array(&product["drivetrain"]["ratios"]).is_empty() {
            catalog["internal_drive"]["gear_index"] = json!(get("internalGear").parse::<u64>().unwrap_or_default());
        }
        let mut fit = if same && drive["catalog"]["frame_fit"].is_object() { drive["catalog"]["frame_fit"].clone() } else { json!({}) };
        if fit["drive_line"].is_null() {
            fit["drive_line"] = json!("chain");
        }
        for key in [
            "gearbox_mount",
            "rear_dropout",
            "rear_axle",
            "rear_torque_reaction",
            "bb_shell_standard",
            "bb_mount_mode",
            "rear_sprocket_interface",
        ] {
            if let Some(v) = answers.get(key) {
                if v.is_empty() {
                    fit.as_object_mut().unwrap().remove(key);
                } else {
                    fit[key] = json!(v);
                }
            }
        }
        catalog["frame_fit"] = fit;
        if kind == "powershift" {
            if single_rear {
                catalog.as_object_mut().unwrap().remove("cassette_id");
            } else {
                let choice = snapshot(get("cassette"));
                if choice.is_null() {
                    return Err(app.lang().t("driveWizard.chooseProduct").into());
                }
                catalog["cassette_id"] = choice["id"].clone();
            }
        }
        changes["catalog"] = catalog;
    }
    if !same {
        replace_bindings(&mut doc, &Value::Null);
    } else if let Some(presets) = doc.get_mut("component_presets").and_then(Value::as_object_mut) {
        for slot in ["crankset", "cassette"] {
            if get(slot).is_empty() {
                presets.remove(slot);
            }
        }
    }
    doc = drive_edit(app, &doc, changes)?;
    for &slot in BINDINGS {
        let desired = get(slot);
        if desired.is_empty() {
            continue;
        }
        let previous = &source["component_presets"][slot];
        let derailleur = slot.ends_with("_derailleur");
        let same_binding = if derailleur { previous["id"] == desired } else { snapshot_id(previous) == desired };
        if same
            && same_binding
            && !(slot == "cassette" && kind == "powershift" && product["id"] != drive["catalog"]["internal_drive"]["id"])
        {
            continue;
        }
        let chosen = if derailleur { json!({"id":desired}) } else { snapshot(desired) };
        let mut payload = json!({"document":doc,"slot":slot,"snapshot":chosen});
        if !derailleur {
            let part = if slot == "crankset" { RINGS } else { COGS };
            if let Some(rows) = catalog_rows(app, &doc["drivetrain"], part, &chosen["parameters"])? {
                payload["gear_rows"] = json!(rows);
            }
        }
        doc = app.engine.operation("component.catalog_apply", payload)?;
    }
    if kind == "derailleur"
        && (["front_derailleur", "rear_derailleur", "chain"].iter().any(|key| !get(key).is_empty()) || drive["catalog"].is_object())
    {
        let mut bindings = doc["drivetrain"]["catalog"].as_object().cloned().unwrap_or_default();
        for key in ["front_derailleur", "rear_derailleur", "chain"] {
            for suffix in if key == "chain" { &["_id"][..] } else { &["_id", "_mount"][..] } {
                let field = format!("{key}{suffix}");
                bindings.remove(&field);
                let answer = get(if *suffix == "_id" { key } else { &field });
                if !answer.is_empty() {
                    bindings.insert(field, json!(answer));
                }
            }
        }
        doc = drive_edit(app, &doc, json!({"catalog":bindings}))?;
    }
    let previous = drive_snapshot(source);
    if installed && drive_snapshot(&doc) != previous {
        doc["previous_drivetrain"] = previous;
    }
    Ok(doc)
}

fn wizard_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let mut answers = wizard_answers(app);
    let doc = &app.doc().document;
    let kind = answers.get("type").map_or_else(|| drive_type(&doc["drivetrain"]), String::as_str);
    let step = answers.get("step").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
    let steps = wizard_steps(kind);
    match key {
        "restore" if doc["previous_drivetrain"].is_object() => {
            // drivetrain-wizard.js: restore click handler.
            let previous = &doc["previous_drivetrain"];
            let mut prepared = doc.clone();
            replace_bindings(&mut prepared, &previous["component_presets"]);
            let mut changes = previous["drivetrain"].as_object().cloned().unwrap_or_default();
            if let Some(active) = doc["drivetrain"].as_object() {
                for key in active.keys() {
                    changes.entry(key.clone()).or_insert(Value::Null);
                }
            }
            let mut next = drive_edit(app, &prepared, Value::Object(changes))?;
            next["previous_drivetrain"] = drive_snapshot(doc);
            return Ok(Some(next));
        }
        "install" => {
            if answers.get("revision").map(String::as_str) != Some(app.doc().history.revision()) {
                return Err(app.lang().t("drivetrainLab.changed").into());
            }
            let preview = answers.get("preview").and_then(|s| serde_json::from_str::<Value>(s).ok());
            if let Some(preview) = preview {
                if let Some(panel) = app.panel_mut() {
                    panel.sel.clear();
                }
                return Ok(Some(preview["document"].clone()));
            }
            return Ok(None);
        }
        "explore" => {
            let candidate = answers.get("preview").and_then(|s| serde_json::from_str::<Value>(s).ok()).map(|p| p["document"].clone());
            if let Some(mut doc) = candidate {
                if let Some(o) = doc.as_object_mut() {
                    o.remove("drivetrain_lab");
                }
                let report = solve(&app.engine, "drivetrain.lab.analyze", json!({"document":doc}))?;
                app.reset_draft();
                app.open_command("drive_lab");
                if let Some(panel) = app.panel_mut() {
                    panel.sel.insert("temporary".into(), "true".into());
                    panel.sel.insert("study".into(), report["study"].to_string());
                    panel.sel.insert("return_to_wizard".into(), json!(answers).to_string());
                }
                app.reset_draft();
            }
            return Ok(None);
        }
        "back" => {
            answers.insert("step".into(), step.saturating_sub(1).to_string());
        }
        "next" if step + 1 < steps.len() => {
            if step == 0 {
                let previous = app.panel().and_then(|p| p.sel.get("type")).map_or_else(|| drive_type(&doc["drivetrain"]), String::as_str);
                if kind != previous {
                    answers.retain(|key, _| key == "type");
                }
            }
            let kind = answers.get("type").map_or_else(|| drive_type(&doc["drivetrain"]), String::as_str);
            let get = |key: &str| answers.get(key).map_or("", String::as_str);
            if steps[step] == "front" {
                counts(app, get("frontTeeth"), if kind == "derailleur" { RINGS.limit } else { 1 })?;
                if kind == "schlumpf" && get("product").is_empty() {
                    return Err(app.lang().t("driveWizard.chooseProduct").into());
                }
            }
            if steps[step] == "rear" {
                if matches!(kind, "internal" | "powershift") && get("product").is_empty() {
                    return Err(app.lang().t("driveWizard.chooseProduct").into());
                }
                counts(app, get("rearTeeth"), if one_rear(kind, record(get("product"))) { 1 } else { COGS.limit })?;
            }
            if steps[step + 1] == "review" {
                let document = wizard_result(app, &answers)?;
                answers.insert("revision".into(), app.doc().history.revision().to_string());
                let drawing = app.engine.side(&document, app.lang().code())?;
                let drivetrain = &drawing.scene["drivetrain"];
                answers.insert(
                    "preview".into(),
                    json!({"document":document,"drivetrain":{"metrics":drivetrain["metrics"],"catalog":drivetrain["catalog"]}}).to_string(),
                );
            }
            answers.insert("step".into(), (step + 1).to_string());
            refresh_picker(app, &mut answers)?;
        }
        _ => return Ok(None),
    }
    if let Some(panel) = app.panel_mut() {
        panel.sel = answers;
    }
    app.reset_draft();
    Ok(None)
}

fn apply_wizard(d: &Draft) -> Outcome {
    Err(d.app.lang().t("p3.wizard_next").into())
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
    solve(&app.engine, "drivetrain.lab.analyze", payload)
}

fn lab(c: &Ctx) -> Form {
    let mut f = Form { window: true, ..Form::default() };
    let doc = &c.app.doc().document;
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
                            format!("{} mm", decimal(&row["diameter_mm"], 2))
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
                    field = field.hint(c.lang.f("drivetrainLab.original", &[("value", &decimal(base, 2))]));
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
                    field = field.hint(c.lang.f("drivetrainLab.original", &[("value", &decimal(baseline, 2))]));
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
                f.info(key, &c.t(&format!("drivetrainLab.{key}")), decimal(&report[key], 2));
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
                    .map(|r| result_keys.iter().map(|(key, _)| if *key == "gear" { value(&r[key]) } else { decimal(&r[key], 2) }).collect())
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
                            decimal(&r["check"]["overshoot_percent"], 2),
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
    if c.sel("temporary", "") == "true" || doc["assembly_version"].is_null() {
        if view != "files" {
            f.push(button(c, "export_study", "drivetrainLab.portable"));
        }
    } else {
        f.push(button(c, "save", "drivetrainLab.save"));
    }
    if c.sel.contains_key("return_to_wizard") {
        f.push(button(c, "return_to_wizard", "wizard.back"));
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
    let export = solve(&app.engine, "drivetrain.lab.export", json!({"study":study, "format":format}))?;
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
            series.push((c.t(label), points));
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
        "return_to_wizard" => {
            let answers = app
                .panel()
                .and_then(|p| p.sel.get("return_to_wizard"))
                .and_then(|s| serde_json::from_str::<BTreeMap<String, String>>(s).ok())
                .unwrap_or_default();
            app.reset_draft();
            app.open_command("drive_wizard");
            if let Some(panel) = app.panel_mut() {
                panel.sel = answers;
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
