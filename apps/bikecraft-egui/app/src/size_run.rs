//! Local draft for the shared preview/apply operation. The browser runs both
//! phases in the on-demand worker. Only the matching reply can be committed.
use crate::{app::BikeCraftApp, engine::frame, export_job, i18n::Lang};
use bikecraft_core::{projects, size_run};
use bikecraft_sheet_pdf::job::Job;
use bikecraft_ui_kit::{theme, widgets};
use egui::{pos2, vec2, Align2, Rect, Ui};
use serde_json::{json, Value};

mod inspectors;
pub use bikecraft_core::size_run::active;
use inspectors::Link;

pub fn tree(app: &mut BikeCraftApp, ui: &mut Ui) {
    let lang = app.lang();
    if app.doc().paused_run.is_some() && ui.button(lang.t("run.resume")).clicked() {
        app.run_command("size_run", ui.ctx());
        return;
    }
    let doc = &app.doc().document;
    let f = &frame(doc)["size_family"];
    let Some(members) = f["members"].as_array() else { return };
    let mut switch = None;
    ui.horizontal_wrapped(|ui| {
        ui.strong(lang.t("run.size"));
        for m in members {
            let label = m["label"].as_str().unwrap_or_default();
            if ui.selectable_label(m["id"] == f["active"], label).clicked() && m["id"] != f["active"] {
                switch = m["id"].as_i64();
            }
        }
    });
    if let Some(id) = switch {
        if app.panel_pending() {
            app.toast(lang.t("run.pending"), true);
            return;
        }
        let next = size_run::activate(doc, id).map_err(|e| e.message).and_then(|d| app.engine.validate(&d).map(|_| d));
        match next {
            Ok(d) => {
                app.close_panel();
                app.commit(d, "size_run", lang.t("run.size"));
            }
            Err(e) => app.toast(e, true),
        }
    }
    super::family_files::menu(app, ui);
}

#[derive(Default)]
pub struct Editor {
    rules: Value,
    sources: Vec<(String, String)>,
    excluded: Vec<i64>,
    inspect: i64,
    all: bool,
    ground: bool,
    reply: Value,
    key: String,
    apply: bool,
    destination: Option<Link>,
    error: String,
    oversized: Option<Value>,
    // A duplicate may be detected on the other row. Keep feedback by the
    // field that was edited, even if the user moved before the reply.
    edited_label: i64,
    invalid_label: bool,
}

fn text(ui: &mut Ui, label: &str, member: i64, v: &mut Value) -> bool {
    let mut s = v.as_str().unwrap_or_default().to_owned();
    let l = ui.label(label);
    let input = egui::TextEdit::singleline(&mut s).id(egui::Id::unique(("size-label", member))).desired_width(68.);
    let changed = ui.add(input).labelled_by(l.id).changed();
    if changed {
        *v = json!(s);
    }
    changed
}

fn measure(l: Lang, n: &mut f64) -> egui::DragValue<'_> {
    egui::DragValue::new(n)
        .speed(0.5)
        .custom_formatter(move |v, digits| l.number(v, *digits.end()))
        .custom_parser(|s| crate::forms::parse(crate::settings::Units::Millimetres, crate::forms::Unit::Plain, &s.replace('−', "-")))
}

fn input(ui: &mut Ui, l: Lang, label: &str, v: &mut Value, default: f64) {
    let mut on = v.is_number();
    let id = ui.checkbox(&mut on, label).id;
    if on {
        let mut n = v.as_f64().unwrap_or(default);
        if ui.add(measure(l, &mut n)).labelled_by(id).changed() || v.is_null() {
            *v = json!(n);
        }
    } else {
        *v = Value::Null
    }
}

impl Editor {
    fn open(app: &BikeCraftApp) -> Self {
        let doc = &app.doc().document;
        let f = frame(doc);
        let mut rules = f["size_family"]["rules"].clone();
        if rules.is_null() {
            let starter = f["geometry"]["source_id"].as_str().and_then(projects::size_steps);
            rules = json!({"base":starter.map(|s|s.1).unwrap_or_default(),"source":starter.map(|s|s.0),
                "height":doc["rider"]["body_measurements"]["height_mm"],"smaller":2,"larger":2,"rows":{}});
        }
        let sources = app
            .engine
            .starters()
            .into_iter()
            .filter(|s| s.size.as_deref() == Some("M"))
            .filter_map(|s| Some((s.archetype?, s.label.trim_end_matches(" M").to_owned())))
            .collect();
        Self { inspect: -rules["smaller"].as_i64().unwrap_or(0), sources, rules, ..Default::default() }
    }

    fn setup(&mut self, ui: &mut Ui, l: Lang) {
        let r = &mut self.rules;
        ui.horizontal_wrapped(|ui| {
            if text(ui, l.t("run.base"), 0, &mut r["base"]) {
                self.edited_label = 0;
            }
            if self.invalid_label && self.edited_label == 0 {
                ui.colored_label(theme::tokens(ui.ctx()).error, l.t("run.invalidLabel"));
            }
            for (key, name) in [("smaller", "run.below"), ("larger", "run.above")] {
                let mut n = r[key].as_i64().unwrap_or(2);
                let label = ui.label(l.t(name));
                if ui.add(egui::DragValue::new(&mut n).range(0..=12)).labelled_by(label.id).changed() {
                    r[key] = json!(n)
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(l.t("run.steps"));
            let current = self.sources.iter().find(|s| r["source"] == s.0).map_or("—", |s| s.1.as_str());
            egui::ComboBox::from_id_salt("size-source").selected_text(current).show_ui(ui, |ui| {
                for (id, name) in &self.sources {
                    if ui.selectable_label(r["source"] == *id, name).clicked() {
                        r["source"] = json!(id);
                        r["down"] = Value::Null;
                        r["up"] = Value::Null;
                    }
                }
            });
        });
        let mut steps = r["source"].as_str().and_then(projects::size_steps).map(|s| s.2).unwrap_or_default();
        // L→M uses the upper catalogue step. S→M uses the lower one.
        let base = r["base"].as_str().unwrap_or_default().trim_start_matches('X');
        if base == "L" {
            steps[0] = steps[1]
        } else if base == "S" {
            steps[1] = steps[0]
        }
        ui.horizontal_wrapped(|ui| {
            for (key, sign, i) in [("down", "−", 0), ("up", "+", 1)] {
                ui.label(sign);
                let mut vals = serde_json::from_value::<[f64; 3]>(r[key].clone()).unwrap_or(steps[i]);
                let mut changed = false;
                for (n, title) in vals.iter_mut().zip(["Stack", "Reach", l.t("run.seat")]) {
                    let id = ui.label(title).id;
                    if ui.add(measure(l, n)).labelled_by(id).changed() {
                        changed = true;
                    }
                }
                if changed {
                    r[key] = json!(vals);
                }
            }
        });
        ui.collapsing(l.t("run.angleLimits"), |ui| {
            ui.horizontal_wrapped(|ui| {
                input(ui, l, l.t("run.ha"), &mut r["head_angle_limit"], 0.);
                input(ui, l, l.t("run.sa"), &mut r["seat_angle_limit"], 0.);
            });
        });
        ui.collapsing(l.t("run.targets"), |ui| {
            ui.horizontal_wrapped(|ui| {
                for (k, name, initial) in
                    [("height", "run.height", 1756.), ("height_step", "run.interval", 50.), ("clearance", "run.room", 50.)]
                {
                    input(ui, l, l.t(name), &mut r[k], initial);
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (group, name) in [
                    (Value::Null, "—"),
                    (json!("male"), l.t("riderProfile.prefill.groupMale")),
                    (json!("female"), l.t("riderProfile.prefill.groupFemale")),
                ] {
                    ui.selectable_value(&mut r["group"], group, name);
                }
            });
        });
    }

    fn selected(&self) -> Vec<i64> {
        let r = &self.rules;
        (-r["smaller"].as_i64().unwrap_or(0)..=r["larger"].as_i64().unwrap_or(0))
            .filter(|n| *n != 0 && !self.excluded.contains(n))
            .collect()
    }

    fn request_key(&self, app: &BikeCraftApp) -> String {
        format!("size:{}:{}:{:?}:{}", app.doc().history.revision(), self.rules, self.selected(), self.apply)
    }

    fn update(&mut self, app: &BikeCraftApp, ui: &Ui) -> Option<Value> {
        let selected = self.selected();
        let key = self.request_key(app);
        if self.key == key {
            return None;
        }
        // A custom frame has no catalogue label or increments to preview.
        if self.rules["base"].as_str().is_none_or(|s| s.trim().is_empty())
            || (self.rules["source"].is_null()
                && [("smaller", "down"), ("larger", "up")]
                    .iter()
                    .any(|&(count, step)| self.rules[count].as_i64().is_some_and(|n| n > 0) && self.rules[step].is_null()))
        {
            self.reply = Value::Null;
            self.oversized = None;
            self.invalid_label = false;
            self.error.clear();
            self.key = key;
            return None;
        }
        let result = export_job::computed(&key, || {
            let mut request = json!({"document":app.doc().document,"rules":self.rules,"action":"preview","selected":selected});
            if self.apply {
                request["action"] = json!("apply");
                request["expected"] = self.reply["expected"].clone();
            }
            Job::SizeRun { request }
        });
        let Some(result) = result else {
            ui.ctx().request_repaint();
            return None;
        };
        self.key = key;
        self.oversized = None;
        self.invalid_label = false;
        self.error.clear();
        match result.and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string())) {
            Ok(reply) if reply["invalid_label"] == true => self.invalid_label = true,
            Ok(mut reply) if self.apply => {
                let d = reply["document"].take();
                let bytes = bikecraft_host::project::save(&d);
                if bytes.len() > bikecraft_host::project::MAX_PROJECT_BYTES {
                    self.oversized = Some(d);
                    self.error = app.lang().t("run.capacity").into();
                } else {
                    return Some(d);
                }
            }
            Ok(reply) => self.reply = reply,
            Err(e) => self.error = e,
        }
        if self.apply {
            self.destination = None;
            self.apply = false;
            self.key = self.request_key(app);
        }
        None
    }

    fn comparison(&mut self, ui: &mut Ui, l: Lang, first_preview: bool) {
        let Some(rows) = self.reply["rows"].as_array() else { return };
        let index = rows.iter().position(|v| v["id"] == self.inspect).unwrap_or(0);
        let mut focus = index;
        let mut inspect = !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if !ui.ctx().egui_wants_keyboard_input() {
            if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                focus = (index + 1).min(rows.len() - 1)
            }
            if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                focus = index.saturating_sub(1)
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.all, l.t("run.all"));
            ui.checkbox(&mut self.ground, l.t("run.ground"));
            ui.weak(l.t("run.compare"));
        });
        overlay(ui, l, rows, focus, self.ground, self.all);
        let wide = ui.available_width() > 595.;
        egui::Grid::new("sizes").spacing(vec2(9., 3.)).show(ui, |ui| {
            ui.label("mm");
            for col in [l.t("run.size"), "Stack", "Reach", l.t("run.room")] {
                ui.strong(col);
            }
            if wide {
                for col in ["run.seat", "run.head", "run.stand"] {
                    ui.strong(l.t(col));
                }
            }
            ui.strong(l.t("run.checks"));
            ui.end_row();
            for (i, row) in rows.iter().enumerate() {
                let id = row["id"].as_i64().unwrap();
                let mut on = !self.excluded.contains(&id);
                let label = row["label"].as_str().unwrap();
                if id == 0 {
                    ui.label(l.t("run.base"));
                } else if ui.checkbox(&mut on, "").on_hover_text(label).changed() {
                    self.excluded.retain(|n| *n != id);
                    if !on {
                        self.excluded.push(id)
                    }
                }
                let size = ui.selectable_label(i == focus, label);
                // Open on the selected size so Enter inspects it instead of closing the dialog.
                if first_preview && i == index {
                    size.request_focus();
                }
                if size.clicked() || size.has_focus() {
                    focus = i;
                    inspect |= size.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                }
                if i == focus && i != index {
                    size.scroll_to_me(None);
                }
                for key in ["stack", "reach"] {
                    ui.label(mm(l, &row["solved"][key]));
                }
                ui.label(mm(l, &row["rider"]["room"]));
                if wide {
                    for k in ["seat_length", "head_length", "standover"] {
                        ui.label(mm(l, &row["solved"][k]));
                    }
                }
                let status = if self.invalid_label && id == self.edited_label {
                    "run.failed"
                } else if !on {
                    "run.skip"
                } else if row["error"].is_object() {
                    "run.failed"
                } else if row["warnings"]
                    .as_array()
                    .is_some_and(|ws| ws.iter().any(|w| !w["code"].as_str().unwrap_or_default().ends_with("_unchecked")))
                {
                    "run.review"
                } else if row["toe"]["status"] == "unchecked" || row["rider"]["status"] == "unchecked" {
                    "run.unchecked"
                } else {
                    "run.review"
                };
                let count = row["warnings"].as_array().map_or(0, Vec::len);
                if ui.selectable_label(false, format!("{} · {count}", l.t(status))).clicked() {
                    focus = i
                }
                ui.end_row();
            }
        });
        ui.horizontal_wrapped(|ui| {
            let unchecked = rows
                .iter()
                .filter(|r| r["selected"] == true && (r["toe"]["status"] == "unchecked" || r["rider"]["status"] == "unchecked"))
                .count();
            let excluded = rows.iter().filter(|r| r["selected"] == false).count();
            ui.weak(format!(
                "{} {}   ·   {} {unchecked}   ·   {} {excluded}",
                l.t("run.failed"),
                self.reply["failed"],
                l.t("run.unchecked"),
                l.t("run.skip")
            ));
        });
        let row = &rows[focus];
        if row["id"] != self.inspect {
            self.destination = None;
        }
        self.inspect = row["id"].as_i64().unwrap();
        ui.separator();
        let label = row["label"].as_str().unwrap();
        ui.horizontal_wrapped(|ui| {
            ui.strong(label);
            if row["repeated"] == true {
                ui.label(l.t("run.repeat"));
            }
            if row["rider"]["height"].is_number() {
                ui.label(format!("{} {} mm", l.t("run.height"), mm(l, &row["rider"]["height"])));
            }
        });
        if row["stale"] == true {
            ui.label(l.t("run.stale"));
        }
        if let Some(e) = row["error"]["message"].as_str() {
            ui.label(e);
            ui.horizontal_wrapped(|ui| {
                for cmd in ["lock", "solve_modes", "primary", "tube_catalog"] {
                    let link = Link::new(cmd, "");
                    if ui.link(link.label(l)).clicked() {
                        self.destination = Some(link);
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            for (k, name) in [("stack", "Stack"), ("reach", "Reach"), ("seat_length", l.t("run.seat"))] {
                let delta = if focus == 0 { rows[1]["delta"][k].as_f64().map(|n| -n) } else { row["delta"][k].as_f64() };
                let delta = delta.map_or_else(String::new, |n| format!(" (Δ {})", l.signed_number(n, 1)));
                ui.label(format!("{name} {} → {}{delta}", mm(l, &row["targets"][k]), mm(l, &row["solved"][k])));
            }
        });
        let toe = &row["toe"];
        let status = match toe["status"].as_str() {
            Some("overlap") => "run.hit",
            Some("indeterminate") => "run.unknown",
            Some("no_contact_in_samples") => "run.sample",
            _ if toe["missing"] == "shoes" => "run.addShoes",
            _ => "run.shoes",
        };
        if row["solved"].is_object() {
            ui.label(format!(
                "{} {} {}",
                l.t(status),
                toe["side"].as_str().unwrap_or_default(),
                toe["angle_deg"].as_f64().map(|n| format!("{n}°")).unwrap_or_default()
            ));
        }
        if row["rider"]["status"] == "not_applicable" {
            ui.label(format!("{} · {}", l.t("run.stand"), l.t("run.na")));
        }
        if row["warnings"].as_array().is_some_and(|ws| ws.iter().any(|w| w["code"] == "height_out_of_range")) {
            ui.label(l.t("run.range"));
        }
        if row["rider"]["status"] == "shortfall" {
            ui.label(format!("{} {} mm", l.t("run.short"), mm(l, &row["rider"]["shortfall"])));
        }
        ui.push_id(self.inspect, |ui| {
            if inspect {
                ui.scroll_to_cursor(Some(egui::Align::Min));
            }
            egui::CollapsingHeader::new(l.t("run.details")).open(inspect.then_some(true)).show(ui, |ui| {
                let half_step = self.rules["height_step"].as_f64().unwrap_or(50.) / 2.;
                let cell = &mut self.rules["rows"][self.inspect.to_string()];
                if cell.is_null() {
                    *cell = json!({})
                }
                ui.horizontal_wrapped(|ui| {
                    for (field, title) in [
                        ("head_angle", "run.ha"),
                        ("seat_angle", "run.sa"),
                        ("effective_top_tube", "geometry.field.effective_top_tube"),
                        ("top_tube_angle", "geometry.field.top_tube_angle"),
                        ("front_center", "import.field.front_center"),
                        ("trail", "trail"),
                        ("wheelbase", "wheelbase"),
                        ("bb_height", "bb_height"),
                        ("pedal_axle_height", "run.pedal"),
                        ("front_bsd", "BSD"),
                    ] {
                        let name = if field == "front_bsd" { "BSD" } else { l.t(title) };
                        let unit = if field == "top_tube_angle" { "°" } else { "" };
                        let change = match row["angle_change"][field].as_f64() {
                            Some(n) if n.abs() < 0.05 => " (Δ 0.0°)".into(),
                            Some(n) => format!(" (Δ {}°)", l.signed_number(n, 1)),
                            None => String::new(),
                        };
                        ui.label(format!("{name} {}{unit}{change}", mm(l, &row["solved"][field])));
                    }
                });
                if toe["step_deg"].is_number() {
                    ui.label(l.t("run.tireOnly"));
                    ui.label(format!("{} · ±60° / 15° · {}°", l.t("cmd.steering"), mm(l, &toe["crank_phase_deg"])));
                }
                if self.inspect != 0 {
                    ui.horizontal_wrapped(|ui| {
                        if text(ui, l.t("run.size"), self.inspect, &mut cell["label"]) {
                            self.edited_label = self.inspect;
                        }
                        if self.invalid_label && self.edited_label == self.inspect {
                            ui.colored_label(theme::tokens(ui.ctx()).error, l.t("run.invalidLabel"));
                        }
                        if cell["label"] == "" {
                            cell["label"] = Value::Null;
                        }
                    });
                    egui::Grid::new("member-overrides").show(ui, |ui| {
                        for (key, name) in [
                            ("stack", "Stack"),
                            ("reach", "Reach"),
                            ("seat_length", l.t("run.seat")),
                            ("head_angle", l.t("run.ha")),
                            ("seat_angle", l.t("run.sa")),
                            ("wheel_bsd", "BSD"),
                            ("front_tire_height", l.t("geometry.field.front_tire_height")),
                            ("rear_tire_height", l.t("geometry.field.rear_tire_height")),
                        ] {
                            let initial = match key {
                                "wheel_bsd" => 584.,
                                "front_tire_height" | "rear_tire_height" => row["solved"][key].as_f64().unwrap_or(32.),
                                _ => row["solved"][key].as_f64().unwrap_or(0.),
                            };
                            let manual = if key == "wheel_bsd" {
                                row["origins"]["front_bsd"] == "manual" || row["origins"]["rear_bsd"] == "manual"
                            } else {
                                row["origins"][key] == "manual"
                            };
                            let was = cell[key].is_number();
                            ui.horizontal(|ui| input(ui, l, name, &mut cell[key], initial));
                            if cell[key].is_number() {
                                if let Some(keys) = cell.get_mut("reset").and_then(Value::as_array_mut) {
                                    keys.retain(|k| k != key);
                                }
                            }
                            if (was && cell[key].is_null())
                                || ((manual || cell[key].is_number())
                                    && ui.button(l.t("run.reset")).on_hover_text(format!("{name} · {}", l.t("run.reset"))).clicked())
                            {
                                reset_field(cell, key);
                            }
                            ui.end_row();
                        }
                    });
                    for key in ["previous", "current", "targets"] {
                        ui.label(format!(
                            "{} · {} / {} / {}",
                            l.t(if key == "targets" {
                                "run.proposed"
                            } else if key == "previous" {
                                "run.previous"
                            } else {
                                "run.current"
                            }),
                            mm(l, &row[key]["stack"]),
                            mm(l, &row[key]["reach"]),
                            mm(l, &row[key]["seat_length"])
                        ));
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    for (k, n) in [("inseam", 800.), ("arm", 620.), ("torso", 560.), ("foot", 260.)] {
                        let label = l.t(&format!("riderProfile.field.{k}_mm"));
                        let shown = if row["rider"]["origins"][k] == "ansur2" {
                            format!("{label} · ANSUR II {}", mm(l, &row["rider"][k]))
                        } else {
                            label.to_owned()
                        };
                        input(ui, l, &shown, &mut cell[k], row["rider"][k].as_f64().unwrap_or(n));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for (k, key, sign) in [("lower", "run.lower", -1.), ("upper", "run.upper", 1.)] {
                        let halfway = row["rider"]["height"].as_f64().unwrap_or(1700.) + sign * half_step;
                        input(ui, l, l.t(key), &mut cell[k], halfway);
                        if row["rider"][k].is_object() {
                            ui.label(format!("{} {} mm", l.t("run.room"), mm(l, &row["rider"][k]["room"])));
                        }
                    }
                });
                inspectors::fit(ui, l, row, cell, &mut self.destination);
                inspectors::diagnostics(ui, l, row, &mut self.destination);
            });
        });
    }
}
fn reset_field(cell: &mut Value, key: &str) {
    cell[key] = Value::Null;
    if let Some(keys) = cell.get_mut("reset").and_then(Value::as_array_mut) {
        if !keys.iter().any(|k| k == key) {
            keys.push(json!(key));
        }
    } else {
        cell["reset"] = json!([key]);
    }
}

fn mm(l: Lang, value: &Value) -> String {
    value.as_f64().map_or_else(|| "—".into(), |v| l.number(v, 1))
}

fn overlay(ui: &mut Ui, l: Lang, rows: &[Value], focus: usize, ground: bool, all: bool) {
    let t = theme::tokens(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 145.), egui::Sense::hover());
    let scale = (rect.width() / 1360.).min(rect.height() / 930.);
    let base = rows.iter().position(|row| row["id"] == 0).unwrap_or(focus);
    for (i, row) in rows.iter().enumerate() {
        if row["solved"].is_null() || (!all && i != focus && row["id"] != 0) {
            continue;
        }
        let y = if ground { row["solved"]["bb_height"].as_f64().unwrap_or(0.) as f32 - 260. } else { 0. };
        let point = |key: &str| -> Option<egui::Pos2> {
            let p = &row["outline"][key];
            pos2(rect.center().x + (p[0].as_f64()? as f32 - 85.) * scale, rect.bottom() - 15. - (p[2].as_f64()? as f32 + y) * scale).into()
        };
        let ink = if i == focus {
            t.accent
        } else if row["id"] == 0 {
            t.text
        } else {
            t.text_dim
        };
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        for (a, b) in [
            ("bb", "seat_top"),
            ("bb", "rear_axle"),
            ("rear_axle", "top_seat_joint"),
            ("top_seat_joint", "top_head_joint"),
            ("head_top", "head_bottom"),
            ("head_bottom", "front_axle"),
            ("bb", "down_head_joint"),
        ] {
            if let (Some(a), Some(b)) = (point(a), point(b)) {
                painter.line_segment([a, b], (if i == focus { 2. } else { 1. }, ink));
            }
        }
        if i == focus {
            if let Some(p) = point("standover") {
                painter.circle_filled(p, 3., ink);
                painter.text(
                    p - vec2(4., 6.),
                    Align2::RIGHT_BOTTOM,
                    format!("{} mm", mm(l, &row["solved"]["standover"])),
                    theme::font_semibold(12.),
                    ink,
                );
            }
        }
        if let Some(p) = point("head_top") {
            // Reserve a label column beyond the fork. Place the largest size
            // first so provisional sizes cannot run above the sketch.
            let order = if all { rows.len() - 1 - i } else { usize::from(i < focus.max(base)) };
            let label = pos2(p.x + 52. + 55. * (order / 8) as f32, rect.top() + 14. + 16. * (order % 8) as f32);
            painter.line_segment([p, label - vec2(4., 0.)], (0.7, ink));
            painter.text(label, Align2::LEFT_CENTER, row["label"].as_str().unwrap_or_default(), theme::font_semibold(12.), ink);
        }
    }
}

pub fn show(app: &mut BikeCraftApp, body: &mut Ui, ui: &mut Ui, foot: Rect) {
    let lang = app.lang();
    let mut state =
        app.panel_mut().unwrap().sizes.take().or_else(|| app.doc_mut().paused_run.take()).unwrap_or_else(|| Box::new(Editor::open(app)));
    let mut footer = ui
        .new_child(egui::UiBuilder::new().max_rect(foot.shrink2(vec2(12., 10.))).layout(egui::Layout::right_to_left(egui::Align::Center)));
    if widgets::button(&mut footer, lang.t("cancel"), widgets::Kind::Quiet, true).clicked() {
        app.close_panel();
        return;
    }
    let first_preview = state.key.is_empty();
    let applying = state.apply;
    if let Some(next) = state.update(app, body) {
        if let Some(link) = state.destination.take() {
            match size_run::activate(&next, state.inspect) {
                Ok(doc) => {
                    app.close_panel();
                    app.commit(doc, "size_run", "");
                    link.open(app, ui.ctx(), &state.rules["rows"][state.inspect.to_string()]["fit"]);
                }
                Err(e) => app.toast(e.message, true),
            }
        } else {
            app.close_panel();
            app.commit(next, "size_run", "");
        }
        return;
    }

    let selected = state.selected();
    let count = selected.len();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(body, |ui| {
        ui.spacing_mut().interact_size.y = 24.;
        if state.apply {
            ui.disable();
        }
        state.setup(ui, lang);
        if !state.error.is_empty() {
            ui.colored_label(app.tokens.error, &state.error);
        } else if state.reply.is_null() && state.key == state.request_key(app) {
            ui.label(lang.t("run.setup"));
        }
        if let Some(document) = state.oversized.as_ref().filter(|_| state.key == state.request_key(app)) {
            let download = ui.button(lang.t("run.download"));
            if applying {
                download.scroll_to_me(Some(egui::Align::Center));
            }
            if download.clicked() {
                let job = Job::FamilyRecovery { document: document.clone(), limit: bikecraft_host::project::MAX_PROJECT_BYTES };
                if let Err(e) = export_job::save(app, export_job::Export::encode("family.zip", job), None) {
                    app.toast(e, true)
                }
            }
        }
        state.comparison(ui, lang, first_preview);
    });
    let fresh = state.key == state.request_key(app);
    if !fresh {
        footer.label(lang.t("run.loading"));
        ui.ctx().request_repaint();
    }
    let enabled = fresh && !state.apply && !state.invalid_label && state.error.is_empty() && state.reply["can_apply"] == true;
    let create = if count == 1 { lang.t("run.one").to_owned() } else { lang.f("run.create", &[("n", &count.to_string())]) };
    let mut create = create;
    if let Some(link) = &state.destination {
        let saved = state.reply["expected"]["members"][state.inspect.to_string()].is_string();
        let name = state.reply["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| r["id"] == state.inspect)
            .and_then(|r| r["label"].as_str())
            .unwrap_or_default();
        let title = link.label(lang);
        if !saved && selected.contains(&state.inspect) && state.reply["can_apply"] == true {
            create = format!("{create} → {name} · {title}");
        } else {
            let id = if saved { state.inspect } else { 0 };
            let doc = &app.doc().document;
            let mark = frame(doc)["size_family"]["members"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|m| m["id"] == id)
                .and_then(|m| m["label"].as_str())
                .unwrap_or(lang.t("run.base"));
            let label = format!("{} · {mark} → {title}", lang.t("run.pause"));
            if widgets::button(&mut footer, &label, widgets::Kind::Primary, fresh).clicked() {
                if active(doc).is_some_and(|m| m["id"] != id) {
                    match size_run::activate(doc, id).map_err(|e| e.message).and_then(|d| app.engine.validate(&d).map(|_| d)) {
                        Ok(next) => app.commit(next, "size_run", lang.t("run.size")),
                        Err(e) => {
                            app.toast(e, true);
                            app.panel_mut().unwrap().sizes = Some(state);
                            return;
                        }
                    }
                }
                let link = state.destination.take().unwrap();
                state.key.clear();
                app.close_panel();
                link.open(app, ui.ctx(), &state.rules["rows"][state.inspect.to_string()]["fit"]);
                app.doc_mut().paused_run = Some(state);
                return;
            }
        }
        if footer.button("×").on_hover_text(lang.t("run.resume")).clicked() {
            state.destination = None;
        }
        if saved || !selected.contains(&state.inspect) || state.reply["can_apply"] != true {
            app.panel_mut().unwrap().sizes = Some(state);
            return;
        }
    }
    if widgets::button(&mut footer, &create, widgets::Kind::Primary, enabled).clicked() {
        state.apply = true;
        ui.ctx().request_repaint();
    }
    app.panel_mut().unwrap().sizes = Some(state);
}
