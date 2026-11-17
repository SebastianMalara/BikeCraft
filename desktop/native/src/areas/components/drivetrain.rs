//! Native fixed-scale drivetrain grids and mounted study dimensions.
use super::{
    controls::{self, Edits},
    drive_model::{self as model, Action, Part, Refusal},
    drive_parts as parts, ordinary_tools,
    sizing::Sizing,
    study_ui as s,
};
use crate::area::{Area, Bar, CanvasView, Cx, Panel, Request};
use eframe::egui;
use serde_json::{json, Value};
#[derive(Clone)]
struct Gesture {
    part: Part,
    index: Option<usize>,
}
pub(super) struct Drivetrain {
    open: bool,
    reveal: bool,
    focus_teeth: [Option<i64>; 2],
    capture: bool,
    document: Value,
    cleared: [bool; 2],
    placing: Option<Part>,
    counts: [i64; 2],
    scroll: [f32; 2],
    gesture: Option<Gesture>,
    status: String,
    error: Option<String>,
    selected: String,
    sizing: Sizing,
    selected_shoe: Option<&'static str>,
    hits: Vec<super::picking::Hit>,
    revision: Option<u64>,
}
impl Default for Drivetrain {
    fn default() -> Self {
        Self {
            open: false,
            reveal: false,
            focus_teeth: [None; 2],
            capture: false,
            document: Value::Null,
            cleared: [false; 2],
            placing: None,
            counts: [50, 11],
            scroll: [(38. - 9.) * 24., 0.],
            gesture: None,
            status: String::new(),
            error: None,
            selected: String::new(),
            sizing: Sizing::default(),
            selected_shoe: None,
            hits: Vec::new(),
            revision: None,
        }
    }
}
impl Drivetrain {
    fn reveal_at(&mut self, response: &egui::Response, id: &str, full: bool) {
        if full && self.reveal && self.selected == id {
            response.scroll_to_me(Some(egui::Align::TOP));
            self.reveal = false;
        }
    }
    fn sync(&mut self, cx: &Cx) {
        if self.document != *cx.project.document() {
            self.document = cx.project.document().clone();
            self.cleared = [false; 2];
            self.placing = None;
            self.status.clear();
            self.error = None;
        }
    }
    fn commit(&mut self, cx: &mut Cx, changes: Value, group: Option<&str>) -> bool {
        match cx.project.edit("assembly.drivetrain", json!({"changes":changes}), group) {
            Ok(()) => {
                self.document = cx.project.document().clone();
                self.cleared = [false; 2];
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(e);
                false
            }
        }
    }
    fn action(&mut self, cx: &mut Cx, part: Part, action: Action) -> bool {
        let drive = &cx.project.document()["drivetrain"];
        let (key, values) = match &action {
            Action::Add(n, _) => (format!("driveGrid.{}.added", part.name()), vec![("count", n.to_string())]),
            Action::Move(i, n) => (
                format!("driveGrid.{}.moved", part.name()),
                vec![("from", drive[part.key()][*i]["teeth"].to_string()), ("count", n.to_string())],
            ),
            Action::Remove(i) => (
                format!("driveGrid.{}.removed", part.name()),
                vec![("count", drive[part.key()][*i]["teeth"].to_string())],
            ),
            Action::Select(i) => (
                format!("driveGrid.{}.selected", part.name()),
                vec![("count", drive[part.key()][*i]["teeth"].to_string())],
            ),
            Action::Preset(teeth, _) => (
                "driveGrid.presetApplied".into(),
                vec![(
                    "preset",
                    part.presets()
                        .iter()
                        .find(|(_, t)| *t == teeth.as_slice())
                        .map(|(id, _)| cx.t(&format!("driveGrid.{}.preset.{id}", part.name())))
                        .unwrap_or_default(),
                )],
            ),
        };
        let explicit_focus = match &action {
            Action::Move(_, n) | Action::Add(n, _) => Some(*n),
            _ => None,
        };
        match model::change(drive, part, action) {
            Ok(Some(changes)) => {
                let done = self.commit(cx, changes, None);
                if done {
                    self.status = s::text(cx, &key, &values);
                    let saved = &cx.project.document()["drivetrain"];
                    let index = saved[part.selection()].as_u64().unwrap_or(0) as usize;
                    self.focus_teeth[usize::from(part == Part::Cogs)] =
                        explicit_focus.or_else(|| saved[part.key()][index]["teeth"].as_i64());
                }
                done
            }
            Ok(None) => false,
            Err(e) => {
                let (key, values) = match e {
                    Refusal::Occupied(n) => ("driveGrid.occupied".into(), vec![("count", n.to_string())]),
                    Refusal::Limit(n) => (format!("driveGrid.{}.limit", part.name()), vec![("max", n.to_string())]),
                    Refusal::Minimum => (format!("driveGrid.{}.minimum", part.name()), vec![]),
                    Refusal::NoSpace => ("quickDrive.noSpace".into(), vec![]),
                    _ => ("driveGrid.range".into(), vec![("min", "8".into()), ("max", "100".into())]),
                };
                self.error = Some(s::text(cx, &key, &values));
                false
            }
        }
    }
    fn edits(&mut self, cx: &mut Cx, section: &str, value: Value, edits: Edits) {
        let group = edits.group.as_ref().map(|key| format!("components.drivetrain.{section}.{key}"));
        self.commit(cx, json!({section:value}), group.as_deref());
        if edits.ended {
            cx.project.end_gesture();
        }
    }
    fn grid(&mut self, ui: &mut egui::Ui, cx: &mut Cx, part: Part) {
        let p = usize::from(part == Part::Cogs);
        let drive = cx.project.document()["drivetrain"].clone();
        let rows = drive[part.key()].as_array().cloned().unwrap_or_default();
        let visible = if self.cleared[p] { Vec::new() } else { rows.clone() };
        let selected = drive[part.selection()].as_u64().unwrap_or(0) as usize;
        let heading = ui.heading(cx.t(&format!("driveGrid.{}.title", part.name())));
        self.reveal_at(&heading, if part == Part::Rings { "crankset" } else { "cassette" }, true);
        let countkey = if visible.is_empty() {
            format!("driveGrid.{}.empty", part.name())
        } else {
            format!("driveGrid.{}.count", part.name())
        };
        ui.label(s::text(
            cx,
            &countkey,
            &[
                ("count", visible.len().to_string()),
                ("teeth", visible.iter().map(|r| r["teeth"].to_string()).collect::<Vec<_>>().join("/")),
                ("first", visible.first().map(|r| r["teeth"].to_string()).unwrap_or_default()),
                ("last", visible.last().map(|r| r["teeth"].to_string()).unwrap_or_default()),
            ],
        ));
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            let source = ui
                .add_enabled(
                    visible.len() < part.limit(),
                    egui::Button::new(cx.t(&format!("driveGrid.{}.source", part.name())))
                        .sense(egui::Sense::click_and_drag()),
                )
                .on_hover_text(cx.t(&format!("driveGrid.{}.sourceHelp", part.name())));
            if source.clicked() {
                self.placing = Some(part);
                self.counts[p] = model::nearest(&visible, if p == 0 { 50 } else { 11 });
            }
            if source.drag_started() {
                self.gesture = Some(Gesture { part, index: None });
            }
            ui.add_enabled_ui(!self.cleared[p] && !rows.is_empty(), |ui| {
                if ui
                    .button("−")
                    .on_hover_text(s::text(
                        cx,
                        &format!("driveGrid.{}.less", part.name()),
                        &[("count", rows[selected]["teeth"].to_string())],
                    ))
                    .clicked()
                {
                    action = Some(Action::Move(selected, (rows[selected]["teeth"].as_i64().unwrap() - 1).max(8)));
                }
                if ui
                    .button("+")
                    .on_hover_text(s::text(
                        cx,
                        &format!("driveGrid.{}.more", part.name()),
                        &[("count", rows[selected]["teeth"].to_string())],
                    ))
                    .clicked()
                {
                    action = Some(Action::Move(selected, (rows[selected]["teeth"].as_i64().unwrap() + 1).min(100)));
                }
                if ui.add_enabled(rows.len() > 1, egui::Button::new(cx.t("driveGrid.remove"))).clicked() {
                    action = Some(Action::Remove(selected));
                }
            });
            if self.cleared[p] {
                if ui.button(cx.t("driveGrid.undoReset")).clicked() {
                    self.cleared[p] = false;
                    self.status = cx.t("driveGrid.clearedUndone");
                }
            } else if ui.button(cx.t(&format!("driveGrid.{}.reset", part.name()))).clicked() {
                self.cleared[p] = true;
                self.placing = None;
                self.status = cx.t(&format!("driveGrid.{}.cleared", part.name()));
            }
        });
        let viewport_width = ui.available_width();
        let mut track_rect = egui::Rect::NOTHING;
        let mut origin = egui::Pos2::ZERO;
        let output = egui::ScrollArea::horizontal()
            .id_salt(("components.drive.grid", p))
            .horizontal_scroll_offset(self.scroll[p])
            .show_viewport(ui, |ui, viewport| {
                let (rect, track) = ui.allocate_exact_size(egui::vec2(24. * 93. + 24., 106.), egui::Sense::click());
                origin = rect.min;
                track_rect =
                    egui::Rect::from_min_size(rect.min + viewport.min.to_vec2(), egui::vec2(viewport_width, 106.));
                for n in 8..=100 {
                    let x = rect.left() + 12. + (n - 8) as f32 * 24.;
                    let color = ui.visuals().widgets.noninteractive.bg_stroke.color;
                    ui.painter().line_segment(
                        [egui::pos2(x, rect.top() + 28.), egui::pos2(x, rect.bottom())],
                        egui::Stroke::new(1., color),
                    );
                    if n == 8 || n % 5 == 0 {
                        ui.painter().text(
                            egui::pos2(x + 12., rect.top() + 14.),
                            egui::Align2::CENTER_CENTER,
                            n.to_string(),
                            egui::FontId::proportional(11.),
                            ui.visuals().text_color(),
                        );
                    }
                }
                for (index, row) in visible.iter().enumerate() {
                    let n = row["teeth"].as_i64().unwrap_or(8);
                    let lane = visible[..index].iter().filter(|r| r["teeth"] == row["teeth"]).count();
                    let chip = egui::Rect::from_min_size(
                        egui::pos2(rect.left() + 12. + (n - 8) as f32 * 24., rect.top() + 35. + lane as f32 * 25.),
                        egui::vec2(24., 28.),
                    );
                    let response = ui
                        .put(
                            chip,
                            egui::Button::new(n.to_string())
                                .selected(index == selected)
                                .sense(egui::Sense::click_and_drag()),
                        )
                        .on_hover_text(s::text(
                            cx,
                            &format!("driveGrid.{}.chip", part.name()),
                            &[("count", n.to_string())],
                        ));
                    if self.focus_teeth[p] == Some(n) {
                        response.request_focus();
                        response.scroll_to_me(Some(egui::Align::Center));
                        self.focus_teeth[p] = None;
                    }
                    if response.clicked() {
                        action = Some(Action::Select(index));
                        response.request_focus();
                    }
                    if response.drag_started() {
                        self.gesture = Some(Gesture { part, index: Some(index) });
                    }
                    if response.has_focus() {
                        let delta = if ui.input(|i| i.modifiers.shift) { 5 } else { 1 };
                        if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown)) {
                            action = Some(Action::Move(index, (n - delta).max(8)));
                        } else if ui
                            .input(|i| i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp))
                        {
                            action = Some(Action::Move(index, (n + delta).min(100)));
                        } else if ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
                        {
                            action = Some(Action::Remove(index));
                        }
                    }
                }
                if track.clicked() && self.placing == Some(part) {
                    if let Some(pos) = track.interact_pointer_pos() {
                        action = Some(Action::Add(teeth_at(origin, pos.x), self.cleared[p]));
                    }
                }
            });
        self.scroll[p] = output.state.offset.x;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.scroll[p] > 0., egui::Button::new("‹"))
                .on_hover_text(cx.t("driveGrid.scrollLeft"))
                .clicked()
            {
                self.scroll[p] = (self.scroll[p] - viewport_width * 0.7).max(0.);
            }
            let left = visible
                .iter()
                .filter_map(|r| r["teeth"].as_i64())
                .filter(|n| 12. + (*n - 8) as f32 * 24. + 24. <= self.scroll[p] + 1.)
                .max();
            if let Some(n) = left {
                if ui
                    .button(format!("◀ {n}"))
                    .on_hover_text(s::text(cx, "driveGrid.offLeft", &[("count", n.to_string())]))
                    .clicked()
                {
                    self.scroll[p] = (12. + (n - 8) as f32 * 24. - viewport_width / 2.).max(0.);
                }
            }
            let right = visible
                .iter()
                .filter_map(|r| r["teeth"].as_i64())
                .filter(|n| 12. + (*n - 8) as f32 * 24. >= self.scroll[p] + viewport_width - 1.)
                .min();
            if let Some(n) = right {
                if ui
                    .button(format!("{n} ▶"))
                    .on_hover_text(s::text(cx, "driveGrid.offRight", &[("count", n.to_string())]))
                    .clicked()
                {
                    self.scroll[p] = (12. + (n - 8) as f32 * 24. - viewport_width / 2.).max(0.);
                }
            }
            if ui
                .add_enabled(self.scroll[p] + viewport_width < 2256., egui::Button::new("›"))
                .on_hover_text(cx.t("driveGrid.scrollRight"))
                .clicked()
            {
                self.scroll[p] = (self.scroll[p] + viewport_width * 0.7).min((2256. - viewport_width).max(0.));
            }
        });
        if let Some(g) = self.gesture.clone().filter(|g| g.part == part) {
            if let Some(pos) = ui.input(|i| i.pointer.latest_pos()) {
                let remove = g.index.is_some() && (pos.y < track_rect.top() - 56. || pos.y > track_rect.bottom() + 56.);
                let near = pos.y >= track_rect.top() - 56.
                    && pos.y <= track_rect.bottom() + 56.
                    && pos.x >= track_rect.left() - 24.
                    && pos.x <= track_rect.right() + 24.;
                let n = teeth_at(origin, pos.x.clamp(track_rect.left() + 1., track_rect.right() - 1.));
                let occupied = visible.iter().enumerate().any(|(i, r)| Some(i) != g.index && r["teeth"] == n);
                ui.ctx()
                    .layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("components.drive.drag")))
                    .text(
                        pos + egui::vec2(0., -30.),
                        egui::Align2::CENTER_CENTER,
                        if remove { cx.t("driveGrid.dropRemove") } else { n.to_string() },
                        egui::FontId::proportional(20.),
                        if occupied { egui::Color32::RED } else { ui.visuals().text_color() },
                    );
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.gesture = None;
                } else if ui.input(|i| i.pointer.any_released()) {
                    self.gesture = None;
                    if remove {
                        action = g.index.map(Action::Remove);
                    } else if near {
                        action = Some(g.index.map_or(Action::Add(n, self.cleared[p]), |i| Action::Move(i, n)));
                    } else {
                        self.status = cx.t("driveGrid.cancelled");
                    }
                } else {
                    if pos.x < track_rect.left() + 40. {
                        self.scroll[p] = (self.scroll[p] - (track_rect.left() + 40. - pos.x) / 4.).max(0.);
                    } else if pos.x > track_rect.right() - 40. {
                        self.scroll[p] = (self.scroll[p] + (pos.x - track_rect.right() + 40.) / 4.)
                            .min((2256. - viewport_width).max(0.));
                    }
                    ui.ctx().request_repaint();
                }
            }
        }
        if self.cleared[p] {
            ui.weak(cx.t(&format!("driveGrid.{}.clearedNote", part.name())));
        }
        if self.placing == Some(part) {
            ui.horizontal(|ui| {
                ui.label(cx.t(&format!("driveGrid.{}.placeLabel", part.name())));
                ui.add(egui::DragValue::new(&mut self.counts[p]));
                if ui.button(cx.t("driveGrid.place")).clicked() {
                    action = Some(Action::Add(self.counts[p], self.cleared[p]));
                }
                if ui.button(cx.t("driveGrid.cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.placing = None;
                }
            });
            let n = self.counts[p];
            let key = if !(8..=100).contains(&n) {
                "driveGrid.range"
            } else if visible.iter().any(|r| r["teeth"] == n) {
                "driveGrid.occupied"
            } else {
                "driveGrid.free"
            };
            ui.label(s::text(cx, key, &[("count", n.to_string()), ("min", "8".into()), ("max", "100".into())]));
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(cx.t(&format!("driveGrid.{}.presetsTitle", part.name())));
            for (id, teeth) in part.presets() {
                if ui.button(cx.t(&format!("driveGrid.{}.preset.{id}", part.name()))).clicked() {
                    action = Some(Action::Preset(teeth.to_vec(), self.cleared[p]));
                }
            }
        });
        ui.weak(cx.t(&format!("driveGrid.{}.hint", part.name())));
        ui.weak(cx.t("driveGrid.scrollHelp"));
        if let Some(action) = action {
            let focus = match &action {
                Action::Add(n, _) | Action::Move(_, n) => Some(*n),
                _ => None,
            };
            if self.action(cx, part, action) {
                self.placing = None;
                if let Some(n) = focus {
                    self.scroll[p] = (12. + (n - 8) as f32 * 24. - viewport_width / 2.).max(0.);
                }
            }
        }
    }
    fn content(&mut self, ui: &mut egui::Ui, cx: &mut Cx, full: bool) {
        self.sync(cx);
        if !cx.project.document()["drivetrain"].is_object() {
            ui.weak(cx.t("driveGrid.missing"));
            if ui.button(cx.t("drive.attach")).clicked() {
                let result = cx.project.edit("assembly.drivetrain", json!({}), None);
                cx.report(result, None);
            }
            return;
        }
        if full {
            for part in Part::ALL {
                ui.push_id(part.key(), |ui| self.grid(ui, cx, part));
                ui.separator();
            }
        } else if ui.button(cx.t("quickDrive.title")).clicked() {
            self.open = true;
        }
        if full && !self.cleared.iter().any(|v| *v) {
            let d = &cx.project.document()["drivetrain"];
            let ring = &d["chainrings"][d["selected_chainring"].as_u64().unwrap_or(0) as usize];
            let cog = &d["cassette"][d["selected_cog"].as_u64().unwrap_or(0) as usize];
            if let (Some(front), Some(rear)) = (ring["teeth"].as_f64(), cog["teeth"].as_f64()) {
                ui.label(s::text(
                    cx,
                    "quickDrive.ratio",
                    &[
                        ("front", ring["teeth"].to_string()),
                        ("rear", cog["teeth"].to_string()),
                        ("ratio", controls::fixed(&json!(front / rear), cx.tr, 2)),
                    ],
                ));
            }
        }
        ui.label(&self.status);
        s::error(ui, &self.error);
        let drive = cx.project.document()["drivetrain"].clone();
        let resolved = cx.project.preview()["drivetrain"].clone();
        let metrics = &resolved["metrics"];
        let mut edits = Edits::default();
        ui.weak(cx.t("drive.intro"));
        for key in ["crank_length_mm", "q_factor_mm", "cadence_rpm"] {
            edits.number(ui, cx.tr, &drive, key, &format!("drive.{key}"));
        }
        if !edits.changes.is_empty() {
            let group = edits.group.as_ref().map(|key| format!("components.drivetrain.{key}"));
            self.commit(cx, Value::Object(edits.changes.clone()), group.as_deref());
        }
        if edits.ended {
            cx.project.end_gesture();
        }
        let gear = &metrics["selected"];
        for (key, val, digits, unit) in [
            ("drive.ratio", gear["ratio"].clone(), 2, ""),
            ("drive.rollout", gear["rollout_mm"].as_f64().map(|v| json!(v / 1000.)).unwrap_or(Value::Null), 2, " m"),
            ("Gear inches", gear["gear_inches"].clone(), 1, "\""),
            ("Gain ratio", gear["gain_ratio"].clone(), 2, ""),
            ("drive.speed", gear["speed_kph"].clone(), 1, " km/h"),
        ] {
            ui.label(format!(
                "{}: {}{unit}",
                if key == "drive.speed" {
                    s::text(cx, "drive.speedAt", &[("cadence", controls::number(&drive["cadence_rpm"], cx.tr))])
                } else if key.contains('.') {
                    cx.t(key)
                } else {
                    key.into()
                },
                controls::fixed(&val, cx.tr, digits)
            ));
        }
        controls::message(
            ui,
            cx,
            "drive.selectedChainline",
            &[
                ("front", controls::decimal(&metrics["front_chainline_selected_mm"], cx.tr)),
                ("rear", controls::decimal(&metrics["rear_chainline_selected_mm"], cx.tr)),
                ("offset", controls::decimal(&metrics["chainline_offset_mm"], cx.tr)),
            ],
        );
        for (id, title) in [
            ("pedals", "drive.pedals"),
            ("rear-derailleur", "drive.rearDerailleurTitle"),
            ("front-derailleur", "drive.frontDerailleurTitle"),
        ] {
            let response = egui::CollapsingHeader::new(cx.t(title))
                .id_salt(id)
                .open((full && self.reveal && self.selected == id).then_some(true))
                .show(ui, |ui| match id {
                    "pedals" => {
                        let mut e = Edits::default();
                        for key in ["pedal_length_mm", "pedal_width_mm", "pedal_thickness_mm"] {
                            e.number(ui, cx.tr, &drive, key, &format!("drive.{key}"));
                        }
                        if !e.changes.is_empty() {
                            let group = e.group.as_ref().map(|key| format!("components.drivetrain.{key}"));
                            self.commit(cx, Value::Object(e.changes.clone()), group.as_deref());
                        }
                        if e.ended {
                            cx.project.end_gesture();
                        }
                    }
                    "rear-derailleur" => {
                        if let Some((v, e)) = parts::rear(ui, cx, &drive, &resolved["rear_derailleur"]) {
                            self.edits(cx, "rear_derailleur", v, e);
                        }
                    }
                    _ => {
                        if let Some((v, e)) = parts::front(ui, cx, &drive, &resolved["front_derailleur"]) {
                            self.edits(cx, "front_derailleur", v, e);
                        }
                    }
                });
            self.reveal_at(&response.header_response, id, full);
            if response.header_response.clicked() {
                self.selected = id.into();
            }
        }
        let response = egui::CollapsingHeader::new(cx.t("sizing.title"))
            .open((full && self.reveal && self.selected == "sizing").then_some(true))
            .show(ui, |ui| {
                if let Some((v, e)) = self.sizing.panel(ui, cx, &drive, &metrics["sizing"]) {
                    self.edits(cx, "sizing", v, e);
                }
            });
        self.reveal_at(&response.header_response, "sizing", full);
        let response = egui::CollapsingHeader::new(cx.t("drive.advanced"))
            .open((full && self.reveal && self.selected == "drive-dimensions").then_some(true))
            .show(ui, |ui| {
                let mut e = Edits::default();
                for key in [
                    "crank_phase_deg",
                    "crank_arm_width_mm",
                    "crank_arm_thickness_mm",
                    "spindle_diameter_mm",
                    "chain_pitch_mm",
                ] {
                    e.number(ui, cx.tr, &drive, key, &format!("drive.{key}"));
                }
                if !e.changes.is_empty() {
                    let group = e.group.as_ref().map(|key| format!("components.drivetrain.{key}"));
                    self.commit(cx, Value::Object(e.changes.clone()), group.as_deref());
                }
                if e.ended {
                    cx.project.end_gesture();
                }
                ui.weak(cx.t("drive.chainlineHelp"));
                controls::message(
                    ui,
                    cx,
                    "drive.meanChainline",
                    &[
                        ("front", controls::decimal(&metrics["front_chainline_mean_mm"], cx.tr)),
                        ("rear", controls::decimal(&metrics["rear_chainline_mean_mm"], cx.tr)),
                    ],
                );
                controls::message(
                    ui,
                    cx,
                    if metrics["ideal_loop_length_mm"].is_number() { "drive.loop" } else { "drive.loopUnavailable" },
                    &[("length", controls::decimal(&metrics["ideal_loop_length_mm"], cx.tr))],
                );
                ui.weak(cx.t("drive.loopHelp"));
                for part in Part::ALL {
                    ui.push_id(part.key(), |ui| self.row_dimensions(ui, cx, part, &drive));
                }
            });
        self.reveal_at(&response.header_response, "drive-dimensions", full);
        let response = egui::CollapsingHeader::new(cx.t("drive.table"))
            .open((full && self.reveal && self.selected == "gears").then_some(true))
            .show(ui, |ui| {
                ui.weak(cx.t("drive.tableCaption"));
                egui::Grid::new("components.drive.gears").striped(true).show(ui, |ui| {
                    ui.label(cx.t("drive.cog"));
                    for ring in drive["chainrings"].as_array().into_iter().flatten() {
                        ui.label(s::text(cx, "drive.gearTeeth", &[("count", ring["teeth"].to_string())]));
                    }
                    ui.end_row();
                    for (cog, c) in drive["cassette"].as_array().into_iter().flatten().enumerate() {
                        ui.label(s::text(cx, "drive.gearTeeth", &[("count", c["teeth"].to_string())]));
                        for ring in 0..drive["chainrings"].as_array().map_or(0, Vec::len) {
                            if let Some(g) = metrics["combinations"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .find(|g| g["chainring_index"] == ring && g["cog_index"] == cog)
                            {
                                let val = format!(
                                    "{}\n{} m",
                                    controls::fixed(&g["ratio"], cx.tr, 2),
                                    controls::fixed(&json!(g["rollout_mm"].as_f64().unwrap_or(0.) / 1000.), cx.tr, 2)
                                );
                                ui.add(egui::Label::new(
                                    if drive["selected_chainring"] == ring && drive["selected_cog"] == cog {
                                        egui::RichText::new(val).strong().color(egui::Color32::from_rgb(40, 85, 217))
                                    } else {
                                        egui::RichText::new(val)
                                    },
                                ));
                            }
                        }
                        ui.end_row();
                    }
                });
            });
        self.reveal_at(&response.header_response, "gears", full);
        if full {
            self.shoes(ui, cx, true);
        }
        if ui.input(|i| i.pointer.any_released() || i.key_pressed(egui::Key::Enter)) {
            cx.project.end_gesture();
        }
    }
    fn row_dimensions(&mut self, ui: &mut egui::Ui, cx: &mut Cx, part: Part, drive: &Value) {
        let i = drive[part.selection()].as_u64().unwrap_or(0) as usize;
        let row = &drive[part.key()][i];
        if !row.is_object() {
            return;
        }
        ui.strong(s::text(
            cx,
            "driveGrid.rowLegend",
            &[
                ("part", cx.t(if part == Part::Rings { "drive.ring" } else { "drive.cog" })),
                ("count", row["teeth"].to_string()),
            ],
        ));
        let mut e = Edits::default();
        for key in ["chainline_mm", "thickness_mm"] {
            e.number(ui, cx.tr, row, key, &format!("drive.{key}"));
        }
        ui.collapsing(cx.t("drive.envelope"), |ui| {
            ui.weak(cx.t("drive.envelopeHelp"));
            let mut known = row["outer_diameter_mm"].is_number();
            if ui.checkbox(&mut known, cx.t("drive.outerDiameter")).changed() {
                let pitch = drive["chain_pitch_mm"].as_f64().unwrap_or(12.7)
                    / (std::f64::consts::PI / row["teeth"].as_f64().unwrap()).sin();
                e.changes.insert("outer_diameter_mm".into(), if known { json!(pitch) } else { Value::Null });
                e.ended = true;
            }
            if known {
                e.bounded(ui, cx.tr, row, "outer_diameter_mm", "drive.outerDiameter", 0. ..=1200.);
            }
        });
        let mut next = parts::merge(row, &e);
        if next["outer_diameter_mm"].is_null() {
            next.as_object_mut().unwrap().remove("outer_diameter_mm");
        }
        if part == Part::Rings {
            ui.collapsing(cx.t("drive.boltHeads"), |ui| {
                let mut enabled = row["bolt_heads"].is_object();
                if ui.checkbox(&mut enabled, cx.t("drive.boltEnable")).changed() {
                    if enabled {
                        next["bolt_heads"] = json!({"count":4,"bolt_circle_mm":64,"head_diameter_mm":10,"inward_projection_mm":3,"phase_offset_deg":0});
                    } else {
                        next.as_object_mut().unwrap().remove("bolt_heads");
                    }
                    e.ended = true;
                }
                if enabled {
                    ui.weak(cx.t("drive.boltHelp"));
                    let bolt = &row["bolt_heads"];
                    if bolt.is_object() {
                        let mut b = Edits::default();
                        parts::integer(ui, cx, &mut b, bolt, "count", "drive.count", 2..=8);
                        for (key, min, max) in [("bolt_circle_mm",0.1,200.),("head_diameter_mm",0.1,30.),("inward_projection_mm",0.1,30.),("phase_offset_deg",-360.,360.)] {
                            b.bounded(ui,cx.tr,bolt,key,&format!("drive.{key}"),min..=max);
                        }
                        if !b.changes.is_empty() {
                            next["bolt_heads"] = parts::merge(bolt,&b);
                            e.group = b.group;
                        }
                        e.ended |= b.ended;
                    }
                }
            });
        }
        if next != *row {
            let mut rows = drive[part.key()].clone();
            rows[i] = next;
            self.edits(cx, part.key(), rows, e);
        } else if e.ended {
            cx.project.end_gesture();
        }
    }
    fn shoes(&mut self, ui: &mut egui::Ui, cx: &mut Cx, full: bool) {
        let drive = cx.project.document()["drivetrain"].clone();
        if !drive.is_object() {
            ui.weak(cx.t("lean.missing"));
            if ui.button(cx.t("drive.attach")).clicked() {
                self.open = true;
            }
            return;
        }
        ui.weak(cx.t("drive.shoeHelp"));
        let resolved = cx.project.preview()["drivetrain"]["pedal_fit"].clone();
        for side in ["left", "right"] {
            let response =
                egui::CollapsingHeader::new(cx.t(if side == "left" { "drive.leftFoot" } else { "drive.rightFoot" }))
                    .id_salt(("shoe", side))
                    .open((full && self.reveal && self.selected_shoe == Some(side)).then_some(true))
                    .show(ui, |ui| {
                        if let Some((v, e)) =
                            parts::shoe(ui, cx, side, &drive["pedal_fit"][side], &resolved["feet"][side])
                        {
                            let mut fit = if drive["pedal_fit"].is_object() {
                                drive["pedal_fit"].clone()
                            } else {
                                json!({"left":null,"right":null})
                            };
                            fit[side] = v;
                            if fit["left"].is_null() && fit["right"].is_null() {
                                fit = Value::Null;
                            }
                            self.edits(cx, "pedal_fit", fit, e);
                        }
                    });
            self.reveal_at(&response.header_response, if side == "left" { "shoe-left" } else { "shoe-right" }, full);
        }
    }
}
fn teeth_at(origin: egui::Pos2, x: f32) -> i64 {
    (8 + ((x - origin.x - 12.) / 24.).floor() as i64).clamp(8, 100)
}
impl Area for Drivetrain {
    fn id(&self) -> &'static str {
        "drivetrain"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Drivetrain, Panel::Rider]
    }
    fn panel(&mut self, p: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.add_enabled_ui(ordinary_tools(cx.project.document()), |ui| {
            if p == Panel::Rider {
                self.shoes(ui, cx, false);
            } else {
                self.content(ui, cx, false);
            }
        });
    }
    fn toolbar(&mut self, b: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if b == Bar::Drawing
            && ui
                .add_enabled(ordinary_tools(cx.project.document()), egui::Button::new(cx.t("quickDrive.title")))
                .clicked()
        {
            self.open = true;
        }
    }
    fn handle(&mut self, r: &Request, cx: &mut Cx) -> bool {
        if let Request::Open(id) = r {
            if [
                "drivetrain",
                "crankset",
                "cassette",
                "pedals",
                "rear-derailleur",
                "front-derailleur",
                "shoes",
                "shoe-left",
                "shoe-right",
                "sizing",
                "gears",
                "drive-dimensions",
            ]
            .contains(&id.as_str())
            {
                if ordinary_tools(cx.project.document()) {
                    self.open = true;
                    self.selected = id.clone();
                    self.reveal = true;
                    self.selected_shoe = if id == "shoe-left" {
                        Some("left")
                    } else if id == "shoe-right" {
                        Some("right")
                    } else {
                        None
                    };
                } else {
                    cx.fail(cx.t("special.catalog.active"));
                }
                return true;
            }
        }
        false
    }
    fn windows(&mut self, cx: &mut Cx) {
        let mut open = self.open;
        egui::Window::new(cx.t("quickDrive.title"))
            .id(egui::Id::new("components.drivetrain"))
            .open(&mut open)
            .default_pos([35., 70.])
            .default_size([980., 710.])
            .show(cx.egui, |ui| {
                egui::ScrollArea::vertical().max_height(720.).show(ui, |ui| {
                    ui.add_enabled_ui(ordinary_tools(cx.project.document()), |ui| self.content(ui, cx, true));
                });
            });
        self.open &= open;
    }
    fn poll(&mut self, cx: &mut Cx) {
        if !self.capture {
            self.capture = true;
            if let Ok(id) = std::env::var("BIKECRAFT_COMPONENTS_STUDY") {
                self.handle(&Request::Open(id), cx);
            }
        }
    }
    fn canvas(&mut self, canvas: &CanvasView, ui: &mut egui::Ui, cx: &mut Cx) {
        if !ordinary_tools(cx.project.document()) {
            return;
        }
        if self.revision != Some(cx.project.revision()) {
            self.revision = Some(cx.project.revision());
            self.hits = super::picking::hits(cx.project.preview()["svg"].as_str().unwrap_or(""));
        }
        let pointer = ui.input(|i| i.pointer.hover_pos()).filter(|p| canvas.rect.contains(*p));
        if let Some(hit) = pointer.and_then(|pos| {
            self.hits
                .iter()
                .filter(|h| matches!(h.target, super::picking::Target::Drivetrain(_)) && h.contains(canvas, pos))
                .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
        }) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if ui.input(|i| i.pointer.primary_clicked()) {
                if let super::picking::Target::Drivetrain(id) = hit.target {
                    self.selected = match id {
                        "shoe_left" => "shoe-left",
                        "shoe_right" => "shoe-right",
                        _ => id,
                    }
                    .into();
                    self.reveal = true;
                    self.open = true;
                    self.selected_shoe = id.strip_prefix("shoe_");
                }
            }
        }
        for hit in &self.hits {
            if matches!(hit.target,super::picking::Target::Drivetrain(id)if id==self.selected) {
                ui.painter().rect_stroke(
                    hit.screen(canvas),
                    0.,
                    egui::Stroke::new(1.5, egui::Color32::from_rgb(40, 85, 217)),
                    egui::StrokeKind::Outside,
                );
            }
        }
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        self.document = Value::Null;
        self.selected.clear();
        self.selected_shoe = None;
        self.reveal = false;
        self.gesture = None;
        self.sizing = Sizing::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::components::test_support::Harness;
    #[test]
    fn a_real_pointer_drag_is_one_core_edit_and_clear_is_only_a_view_draft() {
        let mut h = Harness::new();
        h.project.edit("assembly.drivetrain", json!({}), None).unwrap();
        let mut drive = Drivetrain::default();
        let render = |ui: &mut egui::Ui, cx: &mut Cx, drive: &mut Drivetrain| drive.grid(ui, cx, Part::Rings);
        h.frame(Vec::new(), |ui, cx| render(ui, cx, &mut drive));
        let out = h.frame(Vec::new(), |ui, cx| render(ui, cx, &mut drive));
        let from = Harness::texts(&out)
            .into_iter()
            .filter(|(t, _)| t == "40")
            .max_by(|a, b| a.1.y.total_cmp(&b.1.y))
            .unwrap()
            .1;
        let before = h.project.document().clone();
        h.pointer(from, true, |ui, cx| render(ui, cx, &mut drive));
        let to = from + egui::vec2(4. * 24., 0.);
        h.frame(vec![egui::Event::PointerMoved(to)], |ui, cx| render(ui, cx, &mut drive));
        h.pointer(to, false, |ui, cx| render(ui, cx, &mut drive));
        assert_eq!(h.project.document()["drivetrain"]["chainrings"][0]["teeth"], 44);
        h.project.undo().unwrap();
        assert_eq!(&before, h.project.document());
        h.project.redo().unwrap();
        let before = h.project.document().clone();
        let label = h.tr.t("driveGrid.ring.reset");
        h.click(&label, |ui, cx| render(ui, cx, &mut drive));
        assert!(drive.cleared[0]);
        assert_eq!(&before, h.project.document());
        let label = h.tr.t("driveGrid.ring.preset.mtb1x");
        h.click(&label, |ui, cx| render(ui, cx, &mut drive));
        assert_eq!(h.project.document()["drivetrain"]["chainrings"].as_array().unwrap().len(), 1);
        assert_eq!(h.project.document()["drivetrain"]["chainrings"][0]["teeth"], 32);
        assert!(!drive.cleared[0]);
        h.project.undo().unwrap();
        assert_eq!(&before, h.project.document());
    }
    #[test]
    fn native_derailleur_mounting_and_shoe_forms_render_exact_fields_in_six_languages() {
        let mut h = Harness::new();
        h.project.edit("assembly.drivetrain",json!({"changes":{"rear_derailleur":{},"front_derailleur":{"mount_family":"direct"},"pedal_fit":{"left":parts::shoe_defaults(),"right":{"mounting":"clipless"}}}}),None).unwrap();
        let before = h.project.document().clone();
        let mut drive = Drivetrain::default();
        for (lang, _) in crate::i18n::LANGUAGES {
            h.tr = crate::i18n::I18n::new(lang);
            let d = h.project.document()["drivetrain"].clone();
            let r = h.project.preview()["drivetrain"].clone();
            let out = h.frame(Vec::new(), |ui, cx| {
                ui.push_id("rear", |ui| {
                    assert!(parts::rear(ui, cx, &d, &r["rear_derailleur"]).is_none());
                });
                ui.push_id("front", |ui| {
                    assert!(parts::front(ui, cx, &d, &r["front_derailleur"]).is_none());
                });
            });
            let texts = Harness::texts(&out);
            for key in ["rearShift.pitchGap", "frontShift.height", "frontShift.spacing", "drive.showCage"] {
                assert!(texts.iter().any(|(t, _)| t == &h.tr.t(key)), "{lang}: {key}");
            }
            drive.selected_shoe = Some("right");
            h.frame(Vec::new(), |ui, cx| drive.shoes(ui, cx, true));
            assert_eq!(&before, h.project.document());
        }
        h.evidence("drivetrain-components", &before);
        let svg = h.project.preview()["svg"].as_str().unwrap();
        let hits = super::super::picking::hits(svg);
        for id in ["crankset", "cassette", "pedals", "rear-derailleur", "front-derailleur", "shoe_left", "shoe_right"] {
            assert!(hits.iter().any(|h| h.target == super::super::picking::Target::Drivetrain(id)), "{id}");
        }
    }
    #[test]
    fn keyboard_focus_follows_a_reordered_ring_and_shift_moves_five_teeth() {
        let mut h = Harness::new();
        h.project.edit("assembly.drivetrain", json!({}), None).unwrap();
        let mut area = Drivetrain::default();
        h.with(|cx| assert!(area.action(cx, Part::Rings, Action::Move(0, 20))));
        let before = h.project.document().clone();
        assert_eq!(before["drivetrain"]["selected_chainring"], 1);
        h.frame(Vec::new(), |ui, cx| area.grid(ui, cx, Part::Rings));
        h.frame(
            vec![egui::Event::Key {
                key: egui::Key::ArrowRight,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers { shift: true, ..Default::default() },
            }],
            |ui, cx| area.grid(ui, cx, Part::Rings),
        );
        let rings = &h.project.document()["drivetrain"]["chainrings"];
        assert!(rings.as_array().unwrap().iter().any(|r| r["teeth"] == 25));
        assert!(!rings.as_array().unwrap().iter().any(|r| r["teeth"] == 20));
        h.project.undo().unwrap();
        assert_eq!(h.project.document(), &before);
    }
    #[test]
    fn integer_pulleys_and_optional_envelopes_round_trip_and_bad_dimensions_are_atomic() {
        let mut h = Harness::new();
        h.project.edit("assembly.drivetrain",json!({"changes":{"rear_derailleur":{"guide_teeth":13,"tension_teeth":15},"front_derailleur":{"mount_family":"clamp","show_cage":false}}}),None).unwrap();
        let before = h.project.document().clone();
        assert_eq!(before["drivetrain"]["rear_derailleur"]["guide_teeth"], 13);
        assert!(h
            .project
            .edit(
                "assembly.drivetrain",
                json!({"changes":{"pedal_fit":{"left":{"length_mm":270,"fore_aft_mm":270}}}}),
                None
            )
            .is_err());
        assert_eq!(h.project.document(), &before);
        let mut area = Drivetrain::default();
        let selected = h.project.document()["drivetrain"]["selected_chainring"].clone();
        h.with(|cx| {
            assert!(area.action(cx, Part::Cogs, Action::Select(5)));
        });
        assert_eq!(h.project.document()["drivetrain"]["selected_chainring"], selected);
        assert_eq!(h.project.document()["drivetrain"]["selected_cog"], 5);
    }
}
