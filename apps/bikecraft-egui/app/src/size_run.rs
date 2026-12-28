//! Local draft for the shared preview/apply operation. The browser runs both
//! phases in the on-demand worker. Only the matching reply can be committed.
use crate::{app::BikeCraftApp, engine::frame, export_job, i18n::Lang};
use bikecraft_core::{projects, size_run};
use bikecraft_sheet_pdf::job::Job;
use bikecraft_ui_kit::theme;
use egui::{pos2, vec2, Align2, Rect, Ui};
use serde_json::{json, Value};

mod inspectors;
#[path = "forms/panel_diagram/size_run.rs"]
pub(crate) mod panel_diagram;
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
            if ui.add(egui::Button::selectable(m["id"] == f["active"], label).min_size(vec2(24., 24.))).clicked() && m["id"] != f["active"]
            {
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
    baseline: Value,
    manual: [Option<[String; 3]>; 2],
    pending: bool,
    pub(crate) create_label: String,
    suggested_base: bool,
    apply_revision: Option<String>,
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
    // The typed number refused, as (its box, its sentence); this frame's boxes by
    // rule name; the box focus was already given to.
    refused: Option<(String, String)>,
    // The language its sentence is in.
    worded: Lang,
    boxes: Vec<(String, egui::Id)>,
    focused: Option<String>,
    // The sentence that stands under its box, as (box, sentence), and where it was drawn.
    under: Option<(String, String)>,
    // The refusal's sentence is out of sight: it is said by the create button too.
    unseen: bool,
    said_at: Option<egui::Id>,
    // The box being typed in: where it stood in the scrolled content, and how tall that was.
    held: Option<(egui::Id, f32, f32)>,
    recover: bool,
    confirm_requested: bool,
}

/// A row of boxes whose ids, and with them the focus and the text being typed, do not
/// depend on what stands above it: a preview may put a message or a block there.
fn fixed_row<R>(ui: &mut Ui, id: egui::Id, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(egui::UiBuilder::new().scope_id(id), |ui| ui.horizontal_wrapped(add).inner).inner
}

/// A sentence's place without the sentence: laid out as `ui.label` lays it out, so that
/// nothing moves when it is said elsewhere, and neither painted nor read.
fn unsaid(ui: &mut Ui, said: &str) -> egui::Response {
    egui::Label::new(said).layout_in_ui(ui).2
}

/// Says a refusal directly under the row of boxes `drawn` holds, if it is about one of
/// them. The ids below, and so the focus, are the same with and without it.
fn say(ui: &mut Ui, under: &Option<(String, String)>, at: &mut Option<egui::Id>, drawn: &[(String, egui::Id)]) {
    let Some((_, said)) = under.as_ref().filter(|(key, _)| drawn.iter().any(|(k, _)| k == key)) else {
        ui.skip_ahead_auto_ids(1);
        return;
    };
    let hidden = ui.data(|d| d.get_temp::<bool>(egui::Id::NULL.with("size-run-unseen"))).unwrap_or(false);
    // While the strip above Create says it, its place here is kept.
    let caption = if hidden {
        unsaid(ui, said)
    } else {
        ui.colored_label(theme::tokens(ui.ctx()).error, said)
    };
    let seen = egui::Id::NULL.with("size-run-said");
    let typing = ui.memory(|m| m.focused()).is_some_and(|focused| drawn.iter().any(|(_, id)| *id == focused));
    if !typing && ui.data(|d| d.get_temp::<String>(seen)).as_ref() != Some(said) {
        // Below the fold it would not be read; scrolling leaves the focus where it is. A box
        // being typed in does not move: the sentence comes into view when it is left.
        caption.scroll_to_me(None);
        ui.data_mut(|d| d.insert_temp(seen, said.clone()));
    }
    *at = Some(caption.id);
}

fn text(ui: &mut Ui, label: &str, member: i64, v: &mut Value, invalid: bool) -> bool {
    let mut s = v.as_str().unwrap_or_default().to_owned();
    let label = ui.label(label);
    let mut input = egui::TextEdit::singleline(&mut s).id(egui::Id::unique(("size-label", member))).desired_width(68.);
    if invalid {
        input = input.text_color(theme::tokens(ui.ctx()).error);
    }
    let field = ui.add_sized(vec2(72., 24.), input).labelled_by(label.id);
    if invalid {
        ui.ctx().accesskit_node_builder(field.id, |node| node.set_invalid(egui::accesskit::Invalid::True));
    }
    if field.changed() {
        *v = json!(s);
    }
    field.changed()
}

fn measure(l: Lang, n: &mut f64) -> egui::DragValue<'_> {
    egui::DragValue::new(n)
        .speed(0.5)
        .custom_formatter(move |v, digits| l.number(v, *digits.end()))
        .custom_parser(|s| crate::forms::parse(crate::settings::Units::Millimetres, crate::forms::Unit::Plain, &s.replace('−', "-")))
}

fn numeric_field(response: egui::Response) -> egui::Response {
    // The Studio web accessibility bridge exposes sliders and their bounds.
    #[cfg(target_family = "wasm")]
    response.ctx.accesskit_node_builder(response.id, |node| node.set_role(egui::Role::Slider));
    response
}

fn input(ui: &mut Ui, l: Lang, label: &str, v: &mut Value, default: f64) -> egui::Response {
    let mut on = v.is_number();
    let toggle = ui.checkbox(&mut on, label);
    if on {
        let mut n = v.as_f64().unwrap_or(default);
        let field = numeric_field(ui.add(measure(l, &mut n)).labelled_by(toggle.id));
        if field.changed() || v.is_null() {
            *v = json!(n);
        }
        field
    } else {
        *v = Value::Null;
        toggle
    }
}

impl Editor {
    fn open(app: &BikeCraftApp) -> Self {
        let doc = &app.doc().document;
        let f = frame(doc);
        let mut rules = f["size_family"]["rules"].clone();
        let mut suggested_base = false;
        if rules.is_null() {
            let source = f["geometry"]["source_id"].as_str();
            let starter = source.and_then(projects::size_steps);
            let stored =
                f["size_family"]["members"].as_array().into_iter().flatten().find(|m| m["id"] == 0).and_then(|m| m["label"].as_str());
            let base = stored.or(starter.filter(|s| Some(s.0) != source).map(|s| s.1));
            suggested_base = base.is_none();
            rules = json!({"base":base.unwrap_or("M"),"source":starter.map(|s|s.0),
                "height":doc["rider"]["body_measurements"]["height_mm"],"smaller":2,"larger":2,"rows":{}});
        }
        let sources = app
            .engine
            .starters()
            .into_iter()
            .filter(|s| s.size.as_deref() == Some("M"))
            .filter_map(|s| Some((s.archetype?, s.label.trim_end_matches(" M").to_owned())))
            .collect();
        Self {
            inspect: -rules["smaller"].as_i64().unwrap_or(0),
            sources,
            baseline: rules.clone(),
            rules,
            suggested_base,
            ..Default::default()
        }
    }

    pub(crate) fn has_edits(&self) -> bool {
        self.pending
    }

    pub(crate) fn request_confirmation(&mut self) {
        self.confirm_requested = true;
    }

    fn selected(&self) -> Vec<i64> {
        let r = &self.rules;
        // A refused count is kept as typed; the sizes stay within what there can be.
        let count = |key: &str| r[key].as_i64().unwrap_or(0).clamp(0, 12);
        (-count("smaller")..=count("larger"))
            .filter(|n| *n != 0 && !self.excluded.contains(n))
            .collect()
    }

    fn request_key(&self, app: &BikeCraftApp) -> String {
        format!(
            "size:{}:{}:{}:{}:{:?}:{}:{}",
            app.doc().id,
            app.panel().unwrap().opened,
            app.doc().history.revision(),
            self.rules,
            self.selected(),
            self.missing_steps(),
            self.apply
        )
    }

    fn missing_steps(&self) -> bool {
        [("smaller", "down"), ("larger", "up")].iter().enumerate().any(|(i, &(count, step))| {
            self.rules[count].as_i64().is_some_and(|n| n > 0)
                && self.rules[step].is_null()
                && (self.rules["source"].is_null() || self.manual[i].is_some())
        })
    }

    fn update(&mut self, app: &BikeCraftApp, ui: &Ui) -> Option<Value> {
        if self.apply_revision.as_deref().is_some_and(|rev| rev != app.doc().history.revision()) {
            self.apply = false;
            self.apply_revision = None;
            self.reply = Value::Null;
        }
        let selected = self.selected();
        let key = self.request_key(app);
        if self.key == key {
            // The refusal stays; its words follow the window's language.
            if self.refused.is_some() && self.worded != app.lang() {
                self.refused = self.refusal(app, false).or_else(|| self.refusal(app, true));
                self.worded = app.lang();
            }
            return None;
        }
        (self.refused, self.worded) = (self.refusal(app, false), app.lang());
        if self.refused.is_some() {
            self.error = "refusal.fallback".into();
            self.oversized = None;
            self.invalid_label = false;
            self.apply = false;
            self.apply_revision = None;
            self.key = self.request_key(app);
            return None;
        }
        if self.rules["base"].as_str().is_none_or(|s| s.trim().is_empty()) || self.missing_steps() {
            self.reply = Value::Null;
            self.oversized = None;
            self.invalid_label = false;
            self.error.clear();
            self.key = key;
            return None;
        }
        // Keep the last rows available so an excluded size can be included again.
        if selected.is_empty() {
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
            Ok(mut reply) if self.apply && reply["document"].is_object() => {
                let d = reply["document"].take();
                let bytes = bikecraft_host::project::save(&d);
                if bytes.len() > bikecraft_host::project::MAX_PROJECT_BYTES {
                    self.oversized = Some(d);
                    self.error = "run.capacity".into();
                } else {
                    return Some(d);
                }
            }
            Ok(reply) => {
                self.reply = reply;
                // A size it could not make may have a number outside the frame's range.
                self.refused = self.refusal(app, true);
                if self.refused.is_some() {
                    self.error = "refusal.fallback".into();
                }
            }
            Err(_) => {
                let special = frame(&app.doc().document)["special_frame"].is_object();
                // The first sentence comes with the panel drawings' texts, as this window does.
                let l = app.lang();
                let own = "run.sizeRun.standardOnly";
                self.error = if special && l.has(own) { own } else { "refusal.fallback" }.into();
            }
        }
        if self.apply {
            self.destination = None;
            self.apply = false;
            self.apply_revision = None;
            self.key = self.request_key(app);
        }
        None
    }

    /// The window's refusal; `judged` when the reply in hand is of these rules.
    // Inlined: the late module is only to be reached from this window's own code.
    #[inline(always)]
    fn refusal(&self, app: &BikeCraftApp, judged: bool) -> Option<(String, String)> {
        let judged = if judged { &self.reply["rows"] } else { &Value::Null };
        panel_diagram::refusal(app.lang(), &self.rules, judged)
    }

    /// Every size within the counts, in order: the preview's row, or a bare one while it
    /// has none for it, so that each size always has its boxes.
    fn listed(&self) -> Vec<Value> {
        // With steps still to fill in there is nothing to compare yet, unless a size is
        // refused: its rows are where it is corrected.
        if self.reply["rows"].is_null() && self.refused.is_none() && self.missing_steps() {
            return Vec::new();
        }
        let count = |key: &str| self.rules[key].as_i64().unwrap_or(0).clamp(0, 12);
        let base = self.rules["base"].as_str().unwrap_or_default();
        (-count("smaller")..=count("larger"))
            .map(|id| {
                let had = self.reply["rows"].as_array().into_iter().flatten().find(|row| row["id"] == id);
                had.cloned().unwrap_or_else(|| {
                    let typed = self.rules["rows"][id.to_string()]["label"].as_str().filter(|_| id != 0);
                    let label = typed.map_or_else(|| bikecraft_core::size_run::label(base, id as i32), str::to_owned);
                    json!({"id":id,"label":label,"selected":!self.excluded.contains(&id),"toe":{"status":"unchecked"}})
                })
            })
            .collect()
    }

    fn comparison(&mut self, ui: &mut Ui, l: Lang, tubes: &bikecraft_core::FamilyTubes, options: &usvg::Options<'_>) {
        use egui::{Key, Modifiers};
        let rows = &self.listed();
        if rows.is_empty() {
            return;
        }
        let row_focus = ui.make_persistent_id("size-run-row");
        let index = rows.iter().position(|v| v["id"] == self.inspect).unwrap_or(0);
        let mut focus = index;
        let mut inspect = false;
        if ui.data(|d| d.get_temp::<egui::Id>(row_focus)).is_some_and(|id| ui.memory(|m| m.has_focus(id))) {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
                focus = (index + 1).min(rows.len() - 1);
            }
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
                focus = index.saturating_sub(1);
            }
        }
        let arrow_focus = (focus != index).then_some(focus);
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.all, l.t("run.all"));
            ui.checkbox(&mut self.ground, l.t("run.ground"));
            ui.weak(l.t("run.compare"));
        });
        overlay(ui, l, rows, focus, self.ground, self.all);
        let wide = ui.available_width() > 595.;
        let room_column = ui.available_width() >= 420.;
        // Narrow: what the 30 pt tick column and the three gaps leave, in thirds, so the
        // row is no wider than the panel and does not widen what stands under it.
        let column_limit = if room_column { f32::INFINITY } else { (ui.available_width() - 30. - 3. * 9.) / 3. };
        egui::Grid::new("sizes").max_col_width(column_limit).spacing(vec2(9., 3.)).show(ui, |ui| {
            ui.label("mm");
            ui.strong(l.t("run.size"));
            if room_column {
                ui.strong("Stack");
                ui.strong("Reach");
                ui.strong(l.t("run.room"));
            } else {
                ui.strong("Stack / Reach");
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
                let include = if id == 0 {
                    ui.label(l.t("run.base"));
                    None
                } else {
                    let check = ui.add_sized(vec2(24., 24.), egui::Checkbox::without_text(&mut on));
                    if check.changed() {
                        self.excluded.retain(|n| *n != id);
                        if !on {
                            self.excluded.push(id);
                        }
                    }
                    Some(check)
                };
                let size = ui.add(egui::Button::selectable(i == focus, label).min_size(vec2(24., 24.)));
                if let Some(include) = include {
                    include.labelled_by(size.id);
                }
                if arrow_focus == Some(i) {
                    size.request_focus();
                }
                if size.has_focus() {
                    ui.data_mut(|d| d.insert_temp(row_focus, size.id));
                    ui.memory_mut(|m| {
                        m.set_focus_lock_filter(size.id, egui::EventFilter { vertical_arrows: true, ..Default::default() });
                    });
                    inspect |= ui.input(|i| i.key_pressed(Key::Enter));
                }
                if arrow_focus.is_none() && (size.clicked() || size.has_focus()) {
                    focus = i;
                }
                if i == focus && i != index || size.gained_focus() {
                    size.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
                }
                let [stack, reach] = ["stack", "reach"].map(|key| mm(l, &row["solved"][key]));
                if room_column {
                    ui.label(stack);
                    ui.label(reach);
                    ui.label(mm(l, &row["rider"]["room"]));
                } else {
                    ui.label(format!("{stack} / {reach}"));
                }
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
                let status = egui::Button::selectable(false, format!("{} · {count}", l.t(status))).min_size(vec2(24., 24.));
                if ui.add(status).clicked() {
                    focus = i;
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
                self.reply["failed"].as_u64().map_or_else(|| "—".into(), |n| n.to_string()),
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
            if !room_column && row["rider"]["room"].is_number() {
                ui.label(format!("{} {} mm", l.t("run.room"), mm(l, &row["rider"]["room"])));
            }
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
        if let Some(said) = panel_diagram::row_sentence(l, row) {
            ui.label(said);
            ui.horizontal_wrapped(|ui| {
                for cmd in ["lock", "solve_modes", "primary", "tube_catalog"] {
                    let link = Link::new(cmd, "");
                    if inspectors::inspection_link(ui, link.label(l)).clicked() {
                        self.destination = Some(link);
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            for (k, name) in [("stack", "Stack"), ("reach", "Reach"), ("seat_length", l.t("run.seat"))] {
                let delta = row["delta"][k].as_f64();
                let delta = delta.map_or_else(String::new, |n| format!(" (Δ {})", l.signed_number(n, 1)));
                ui.label(format!("{name} {} → {}{delta}", mm(l, &row["targets"][k]), mm(l, &row["solved"][k])));
            }
        });
        if row["delta"].is_object() {
            if let Some(previous) = focus.checked_sub(1).and_then(|i| rows[i]["label"].as_str()) {
                ui.label(l.f("run.sizeRun.deltaFrom", &[("size", previous)]));
            }
        }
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
            let details = egui::CollapsingHeader::new(l.t("run.details")).wrap_mode(egui::TextWrapMode::Wrap);
            details.open(inspect.then_some(true)).show(ui, |ui| {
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
                    let from = self.boxes.len();
                    fixed_row(ui, egui::Id::unique(("size-name", self.inspect)), |ui| {
                        let invalid = self.invalid_label && self.edited_label == self.inspect;
                        if text(ui, l.t("run.size"), self.inspect, &mut cell["label"], invalid) {
                            self.edited_label = self.inspect;
                        }
                        if cell["label"] == "" {
                            cell["label"] = Value::Null;
                        }
                        self.boxes.push((format!("label/{}", self.inspect), egui::Id::unique(("size-label", self.inspect))));
                    });
                    say(ui, &self.under, &mut self.said_at, &self.boxes[from..]);
                    let mut fields = Vec::new();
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
                        let from = self.boxes.len();
                        fixed_row(ui, egui::Id::unique(("size-override", self.inspect, key)), |ui| {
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
                            let letter = char::from(b'A' + fields.len() as u8);
                            let field = input(ui, l, &format!("{letter} {name}"), &mut cell[key], initial);
                            fields.push((key, name, field.id));
                            self.boxes.push((format!("rows/{}/{key}", self.inspect), field.id));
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
                        });
                        say(ui, &self.under, &mut self.said_at, &self.boxes[from..]);
                    }
                    crate::forms::diagram::size_run_guide(ui, options, l, "size_run_overrides", &fields);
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
                let mut fields = Vec::new();
                let from = self.boxes.len();
                fixed_row(ui, egui::Id::unique(("size-rider", self.inspect)), |ui| {
                    for (k, n) in [("inseam", 800.), ("arm", 620.), ("torso", 560.), ("foot", 260.)] {
                        let name = l.t(&format!("riderProfile.field.{k}_mm"));
                        let letter = char::from(b'A' + fields.len() as u8);
                        let label = format!("{letter} {name}");
                        let shown = if row["rider"]["origins"][k] == "ansur2" {
                            format!("{label} · ANSUR II {}", mm(l, &row["rider"][k]))
                        } else {
                            label
                        };
                        let field = input(ui, l, &shown, &mut cell[k], row["rider"][k].as_f64().unwrap_or(n));
                        self.boxes.push((format!("rows/{}/{k}", self.inspect), field.id));
                        fields.push((k, name, field.id));
                    }
                });
                say(ui, &self.under, &mut self.said_at, &self.boxes[from..]);
                let from = self.boxes.len();
                fixed_row(ui, egui::Id::unique(("size-band", self.inspect)), |ui| {
                    for (k, key, sign) in [("lower", "run.lower", -1.), ("upper", "run.upper", 1.)] {
                        let halfway = row["rider"]["height"].as_f64().unwrap_or(1700.) + sign * half_step;
                        let name = l.t(key);
                        let letter = char::from(b'A' + fields.len() as u8);
                        let field = input(ui, l, &format!("{letter} {name}"), &mut cell[k], halfway);
                        self.boxes.push((format!("rows/{}/{k}", self.inspect), field.id));
                        fields.push((k, name, field.id));
                        // The preview's room comes and goes before the next box.
                        if row["rider"][k].is_object() {
                            ui.label(format!("{} {} mm", l.t("run.room"), mm(l, &row["rider"][k]["room"])));
                        } else {
                            ui.skip_ahead_auto_ids(1);
                        }
                    }
                });
                say(ui, &self.under, &mut self.said_at, &self.boxes[from..]);
                crate::forms::diagram::size_run_guide(ui, options, l, "size_run_rider", &fields);
                let at = format!("rows/{}/fit/", self.inspect);
                inspectors::fit(ui, l, options, row, cell, &mut self.destination, (&at, &mut self.boxes, &self.under, &mut self.said_at));
                inspectors::diagnostics(ui, l, tubes, row, &mut self.destination);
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

impl Editor {
    fn saved_member<'a>(&self, doc: &'a Value) -> Option<&'a Value> {
        frame(doc)["size_family"]["members"].as_array()?.iter().find(|m| m["id"] == self.inspect)
    }

    fn current_base(&self, doc: &Value) -> bool {
        self.inspect == 0 && active(doc).is_none()
    }

    // True closes the draft into a saved-member inspection. False creates the selected member first.
    fn use_saved_member(&mut self, app: &mut BikeCraftApp, ctx: &egui::Context) -> Option<bool> {
        let doc = &app.doc().document;
        if self.saved_member(doc).is_none() && !self.current_base(doc) {
            return Some(false);
        }
        if active(doc).is_some_and(|m| m["id"] != self.inspect) {
            match size_run::activate(doc, self.inspect).map_err(|e| e.message).and_then(|d| app.engine.validate(&d).map(|_| d)) {
                Ok(next) => app.commit(next, "size_run", app.lang().t("run.size")),
                Err(_) => {
                    app.toast(app.lang().t("refusal.fallback"), true);
                    return None;
                }
            }
        }
        let link = self.destination.take().unwrap();
        app.close_panel();
        link.open(app, ctx, &self.rules["rows"][self.inspect.to_string()]["fit"]);
        self.key.clear();
        app.doc_mut().paused_run = Some(Box::new(std::mem::take(self)));
        Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::NodeT;
    use egui_kittest::Harness;

    /// F-R15-07: with the longest size names the table is no wider than its panel,
    /// so neither a status nor a link under it is cut at the right.
    #[test]
    fn the_table_of_sizes_is_no_wider_than_its_panel() {
        for lang in Lang::ALL {
            // Tall, so the whole table is on screen.
            let mut h = Harness::builder().with_size(vec2(1700., 3000.)).with_max_steps(12).build_ui_state(
                move |ui, app: &mut Option<BikeCraftApp>| {
                    let settings = crate::settings::Settings { lang, ..Default::default() };
                    app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings, false)).ui(ui)
                },
                None,
            );
            h.step();
            let app = h.state_mut().as_mut().unwrap();
            app.new_from_starter("metal_endurance_road_m");
            app.open_command("size_run");
            h.run_steps(4);
            let editor = h.state_mut().as_mut().unwrap().panel_mut().unwrap().sizes.as_mut().unwrap();
            editor.rules["smaller"] = json!(12);
            editor.rules["larger"] = json!(12);
            h.run_steps(8);
            let app = h.state().as_ref().unwrap();
            let place = app.probe.window.or(app.probe.layout.and_then(|l| l.params)).expect("the size window");
            let cells: Vec<_> = h
                .root()
                .children_recursive()
                .filter(|n| n.accesskit_node().role() == egui::accesskit::Role::Button && place.contains(n.rect().left_center()))
                .map(|n| (n.accesskit_node().label().unwrap_or_default(), n.rect()))
                .collect();
            assert!(cells.iter().any(|c| c.0.starts_with("XXXXXXXXXX")), "{lang:?}: {cells:?}");
            for (label, rect) in cells {
                assert!(rect.right() <= place.right() - 6., "{lang:?} “{label}” at {rect:?} in {place:?}");
            }
        }
    }
}
