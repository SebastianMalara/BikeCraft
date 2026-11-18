//! Frame geometry: Studio's geometry fields in their inspector homes, the
//! control modes and locks, the calculated dimensions with their changes,
//! the catalogue tubes, and the draggable points of the side view.
//!
//! The rules live in [`super::model`]; this file only draws and dispatches.
//! Status against Studio: see `desktop/PARITY.md` (area "Telaio e costruzione").

use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Rect, Sense, Stroke, Vec2};
use serde_json::{json, Value};
use std::collections::BTreeMap;

use super::model::{
    self, choice_field, delta_rows, derived_deltas, format_number, input_text, parse_input, section_of, Drag,
    FieldState, Selector, Snapshot, GROUPS, TUBE_FIELDS, WHEEL_DRIVEN,
};
use crate::area::{Area, CanvasView, Cx, Panel, Request};
use crate::i18n::I18n;
use crate::project::View;

const ACCENT: Color32 = Color32::from_rgb(40, 85, 217);
const FIELD_WIDTH: f32 = 120.0;
/// The [`Request::Open`] id of the cockpit grip point (Studio's `hand_offset_x_mm`
/// or drop hand position control), owned by the components area.
pub const HAND_CONTACT: &str = "hand-contact";

impl Drag {
    pub const ALL: [Self; 2] = [Self::Head, Self::Rear];

    /// The drawing datum the handle sits on.
    pub fn datum(self) -> &'static str {
        match self {
            Self::Head => "head_top",
            Self::Rear => "rear_axle",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Head => "desktop.drag.headTop",
            Self::Rear => "desktop.drag.rearAxle",
        }
    }
}

/// What the user asked for while a panel was drawn.
#[derive(Debug, Clone, PartialEq)]
enum Action {
    Number(&'static str, Option<f64>),
    Choice(&'static str, String),
    Mode(Selector, String),
    Lock(&'static str),
    FrameLock,
    /// Studio's link to the cockpit grip point; the cockpit area opens it.
    HandContact,
    Invalid(&'static str),
    Correct,
    Restore,
    EndGesture,
}

/// A mode selector as drawn: options (value, label, enabled), current value, help.
type ModeChoices = (Selector, Vec<(&'static str, String, bool)>, String, String);

/// Everything the panels show, read from the project once per panel.
struct Sheet {
    fields: Vec<FieldState>,
    choices: Vec<ModeChoices>,
    choice_values: Vec<(&'static str, Option<String>)>,
    gap_hint: String,
    deltas: [(&'static str, Vec<String>); 2],
    frame_locked: bool,
    wheels_mounted: bool,
    hand_contact: bool,
    applied_special: bool,
}

impl Sheet {
    fn read(cx: &Cx, deltas: &[(&'static str, f64)]) -> Self {
        let tr = cx.tr;
        let s = Snapshot::new(cx.project.preview(), cx.project.document());
        let fields = GROUPS.iter().flat_map(|(_, keys)| keys.iter()).map(|key| s.field(key, tr)).collect();
        let choices = Selector::ALL
            .iter()
            .map(|selector| {
                let options =
                    s.choices(*selector).into_iter().map(|(value, label, on)| (value, tr.t(&label), on)).collect();
                (*selector, options, s.selected(*selector).to_string(), s.mode_help(*selector, tr))
            })
            .collect();
        let choice_values =
            ["top_tube", "down_tube", "chainstay_layout"].map(|key| (key, s.choice_value(key))).to_vec();
        Self {
            fields,
            choices,
            choice_values,
            gap_hint: s.rear_gap_hint(tr),
            deltas: ["position", "rear"].map(|group| (group, delta_rows(deltas, group, &s, tr))),
            frame_locked: s.constraints.frame_locked,
            hand_contact: s.hand_contact_visible(),
            applied_special: s.applied_special(),
            wheels_mounted: cx.project.document().get("wheels").is_some_and(|wheels| !wheels.is_null()),
        }
    }

    fn field(&self, key: &str) -> &FieldState {
        self.fields.iter().find(|state| state.key == key).expect("every Studio field has a state")
    }

    fn choice(&self, key: &str) -> Option<String> {
        self.choice_values.iter().find(|(name, _)| *name == key).and_then(|(_, value)| value.clone())
    }
}

#[derive(Default)]
pub struct Geometry {
    /// The field being typed in and its text.
    editing: Option<(&'static str, String)>,
    /// The field whose value was refused before reaching the core.
    invalid: Option<&'static str>,
    /// The last changes of calculated dimensions, kept until the next ones, as in Studio.
    deltas: Vec<(&'static str, f64)>,
    /// Project generation and revision whose controls are in `controls`.
    seen: Option<(u64, u64)>,
    controls: Value,
    drafts: BTreeMap<&'static str, String>,
    error: String,
    correcting: Option<&'static str>,
    focus_invalid: bool,
    task_focus: bool,
    in_correction: bool,
}

impl Area for Geometry {
    fn id(&self) -> &'static str {
        "geometry"
    }

    // Group 4 — shell recovery and direct task/review navigation.
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if let Request::OpenWith { id, payload } = request {
            if id == "geometry-focus" {
                if let Some(field) = payload["field"]
                    .as_str()
                    .and_then(|field| GROUPS.iter().flat_map(|(_, keys)| *keys).copied().find(|key| *key == field))
                {
                    self.correcting = Some(field);
                    self.focus_invalid = true;
                }
                return true;
            }
            if id == "geometry-draft" {
                if let Some(field) = payload["field"]
                    .as_str()
                    .and_then(|field| GROUPS.iter().flat_map(|(_, keys)| *keys).copied().find(|key| *key == field))
                {
                    let text = payload["text"].as_str().unwrap_or_default().to_string();
                    self.drafts.insert(field, text.clone());
                    match parse_input(&text) {
                        Ok(value) => self.run(Action::Number(field, value), cx),
                        Err(()) => self.run(Action::Invalid(field), cx),
                    }
                    if payload["correct"] == true {
                        self.run(Action::Correct, cx);
                    }
                    if payload["restore"] == true {
                        self.run(Action::Restore, cx);
                    }
                    crate::smoke::proof_result(&json!({"ok":true,"invalid":!self.error.is_empty(),"field":field}));
                }
                return true;
            }
        }
        if let Request::Open(id) = request {
            match id.as_str() {
                "geometry-task" => self.task_focus = true,
                "geometry-correct" => self.run(Action::Correct, cx),
                "geometry-restore" => self.run(Action::Restore, cx),
                "geometry-retry" => {
                    if let Some(field) = self.invalid {
                        let text = self.drafts.get(field).cloned().unwrap_or_default();
                        match parse_input(&text) {
                            Ok(value) => self.run(Action::Number(field, value), cx),
                            Err(()) => self.run(Action::Invalid(field), cx),
                        }
                    } else {
                        let result = cx.project.retry_core();
                        cx.report(result, None);
                    }
                }
                _ => return false,
            }
            return true;
        }
        false
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Geometry, Panel::Tubes, Panel::Wheels, Panel::Cockpit]
    }

    fn poll(&mut self, cx: &mut Cx) {
        self.observe(cx.project.generation(), cx.project.revision(), &cx.project.preview()["controls"]);
        self.publish_recovery(cx);
    }

    fn project_replaced(&mut self, _cx: &mut Cx) {
        self.seen = None;
        self.restore();
        crate::area::publish_editor_recovery(_cx.egui, None);
    }

    fn panel(&mut self, panel: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        let sheet = Sheet::read(cx, &self.deltas);
        let mut actions = Vec::new();
        match panel {
            Panel::Geometry => self.geometry_panel(ui, cx, &sheet, &mut actions),
            Panel::Tubes => self.tubes_panel(ui, cx, &sheet, &mut actions),
            Panel::Wheels => self.wheels_panel(ui, cx.tr, &sheet, &mut actions),
            Panel::Cockpit => {
                ui.add_space(4.0);
                ui.strong(cx.t("geometry.group.fork"));
                for key in ["fork_length", "fork_offset", "lower_headset_stack"] {
                    self.field_ui(ui, cx.tr, &sheet, key, &mut actions);
                }
            }
            _ => {}
        }
        for action in actions {
            self.run(action, cx);
        }
    }

    fn windows(&mut self, cx: &mut Cx) {
        let Some(key) = self.correcting else { return };
        let mut open = true;
        let sheet = Sheet::read(cx, &self.deltas);
        let mut actions = Vec::new();
        egui::Window::new(cx.t("tasks.correct"))
            .id(egui::Id::new("frame-correct-invalid"))
            .open(&mut open)
            .default_width(420.0)
            .show(cx.egui, |ui| {
                ui.colored_label(ui.visuals().error_fg_color, &self.error);
                self.in_correction = true;
                self.field_ui(ui, cx.tr, &sheet, key, &mut actions);
                self.in_correction = false;
                if ui.button(cx.t("inspector.restore")).clicked() {
                    actions.push(Action::Restore);
                }
            });
        if !open {
            self.correcting = None;
        }
        for action in actions {
            self.run(action, cx);
        }
    }

    fn canvas(&mut self, canvas: &CanvasView, ui: &mut egui::Ui, cx: &mut Cx) {
        if canvas.view != View::Side {
            return;
        }
        let painter = ui.painter_at(canvas.rect);
        for handle in Drag::ALL {
            let Some(centre) = cx.project.datum(handle.datum()).map(|point| canvas.to_screen(point)) else { continue };
            let enabled = Snapshot::new(cx.project.preview(), cx.project.document()).can_drag(handle);
            let sense = if enabled { Sense::drag() } else { Sense::hover() };
            let grip =
                ui.interact(Rect::from_center_size(centre, Vec2::splat(22.0)), ui.id().with(handle.datum()), sense);
            if grip.dragged() {
                if let Some(pointer) = grip.interact_pointer_pos() {
                    let (x, y) = canvas.to_frame(pointer);
                    self.drag_to(handle, x, y, cx);
                }
            }
            if grip.drag_stopped() {
                cx.project.end_gesture();
            }
            let active = enabled && (grip.hovered() || grip.dragged());
            if active {
                ui.ctx().set_cursor_icon(if grip.dragged() { CursorIcon::Grabbing } else { CursorIcon::Grab });
            }
            let dragged = grip.dragged();
            grip.on_hover_text(cx.t(handle.label()));
            let colour = if enabled { ACCENT } else { Color32::GRAY };
            painter.circle(centre, if active { 8.0 } else { 6.0 }, Color32::WHITE, Stroke::new(2.5, colour));
            if dragged {
                if let Some((x, y)) = cx.project.datum(handle.datum()) {
                    let text = format!("{x:.1} · {y:.1} mm");
                    painter.text(
                        centre + Vec2::new(12.0, -12.0),
                        Align2::LEFT_BOTTOM,
                        text,
                        FontId::monospace(12.0),
                        ACCENT,
                    );
                }
            }
        }
    }
}

impl Geometry {
    fn publish_recovery(&self, cx: &Cx) {
        crate::area::publish_editor_recovery(
            cx.egui,
            if self.error.is_empty() {
                None
            } else {
                Some(crate::area::EditorRecovery {
                    field: self.invalid.map(str::to_string),
                    message: self.error.clone(),
                })
            },
        );
    }
    fn restore(&mut self) {
        self.drafts.clear();
        self.editing = None;
        self.invalid = None;
        self.error.clear();
        self.correcting = None;
        self.focus_invalid = false;
    }

    fn draft_payload(&self, cx: &Cx, key: &'static str, value: Option<f64>) -> Result<Value, model::EditError> {
        let mut edits = Vec::new();
        for (&field, text) in &self.drafts {
            let value =
                parse_input(text).map_err(|()| model::EditError { field, message: cx.t("geometry.invalid") })?;
            edits.push((field, value));
        }
        edits.retain(|(field, _)| *field != key);
        edits.push((key, value));
        Snapshot::new(cx.project.preview(), cx.project.document()).edit_payload(&edits, cx.tr)
    }

    /// Follow the project: a new revision of the same project updates the
    /// derived changes (only when some changed); a new project clears them.
    fn observe(&mut self, generation: u64, revision: u64, controls: &Value) {
        let now = (generation, revision);
        if self.seen == Some(now) {
            return;
        }
        match self.seen {
            Some((seen, _)) if seen == generation => {
                if !self.error.is_empty() && self.controls != *controls {
                    self.restore();
                }
                if let Some(deltas) = derived_deltas(&self.controls, controls) {
                    self.deltas = deltas;
                }
            }
            _ => {
                self.deltas.clear();
                self.restore();
            }
        }
        self.controls = controls.clone();
        self.seen = Some(now);
    }

    /// Move a handle: the driving fields of the current modes change, as on release in Studio.
    fn drag_to(&mut self, handle: Drag, x: f64, y: f64, cx: &mut Cx) {
        let outcome = {
            let s = Snapshot::new(cx.project.preview(), cx.project.document());
            s.drag_edits(handle, x, y, cx.tr).map(|edits| s.edit_payload(&edits, cx.tr))
        };
        match outcome {
            None => {}
            Some(Err(error)) => cx.fail(error.message),
            Some(Ok(payload)) => self.commit(payload, Some(handle.datum()), None, cx),
        }
    }

    fn commit(&mut self, payload: Value, group: Option<&str>, done: Option<String>, cx: &mut Cx) {
        match cx.project.edit("project.geometry", payload, group) {
            Ok(()) => {
                self.invalid = None;
                self.error.clear();
                self.drafts.clear();
                let text = done.unwrap_or_else(|| cx.t("geometry.edited"));
                cx.notify(text);
            }
            Err(message) => {
                let text = {
                    let s = Snapshot::new(cx.project.preview(), cx.project.document());
                    model::error_message(&message, &s, cx.tr)
                };
                self.invalid = group
                    .and_then(|group| GROUPS.iter().flat_map(|(_, keys)| *keys).copied().find(|key| *key == group));
                self.error = text.clone();
                cx.fail(text);
            }
        }
    }

    fn run(&mut self, action: Action, cx: &mut Cx) {
        let constraints = || Snapshot::new(cx.project.preview(), cx.project.document()).constraints;
        match action {
            Action::Number(key, value) => {
                let payload = self.draft_payload(cx, key, value);
                match payload {
                    Ok(payload) => self.commit(payload, Some(key), None, cx),
                    Err(error) => {
                        self.invalid = Some(error.field);
                        self.error = error.message.clone();
                        cx.fail(error.message);
                    }
                }
            }
            Action::Choice(key, value) => {
                let payload =
                    Snapshot::new(cx.project.preview(), cx.project.document()).choice_payload(key, &value, cx.tr);
                match payload {
                    Ok(payload) => self.commit(payload, None, None, cx),
                    Err(error) => cx.fail(error.message),
                }
            }
            Action::Mode(selector, value) => {
                let payload = json!({ "constraints": { selector.key().0: value } });
                self.commit(payload, None, Some(model::CONSTRAINTS_UPDATED.into()), cx);
            }
            Action::Lock(key) => {
                let payload = constraints().toggle_lock(key);
                self.commit(payload, None, Some(model::CONSTRAINTS_UPDATED.into()), cx);
            }
            Action::FrameLock => {
                let payload = json!({ "constraints": { "frame_locked": !constraints().frame_locked } });
                self.commit(payload, None, Some(model::CONSTRAINTS_UPDATED.into()), cx);
            }
            Action::Invalid(key) => {
                self.invalid = Some(key);
                self.error = cx.t("geometry.invalid");
                cx.fail(&self.error);
            }
            Action::Correct => {
                self.correcting = self.invalid;
                self.focus_invalid = true;
            }
            Action::Restore => {
                let key = self.invalid;
                self.restore();
                self.correcting = key;
                self.focus_invalid = true;
                cx.project.end_gesture();
                // Studio's own restore handler uses this literal.
                cx.notify("Ultime quote valide ripristinate.");
            }
            Action::HandContact => cx.request(Request::Open(HAND_CONTACT.into())),
            Action::EndGesture => cx.project.end_gesture(),
        }
        self.publish_recovery(cx);
    }

    fn geometry_panel(&mut self, ui: &mut egui::Ui, cx: &Cx, sheet: &Sheet, actions: &mut Vec<Action>) {
        let tr = cx.tr;
        if !self.error.is_empty() {
            ui.group(|ui| {
                ui.colored_label(ui.visuals().error_fg_color, &self.error);
                if self.invalid.is_some() && ui.button(tr.t("tasks.correct")).clicked() {
                    actions.push(Action::Correct);
                }
                if ui.button(tr.t("inspector.restore")).clicked() {
                    actions.push(Action::Restore);
                }
            });
        }
        if sheet.applied_special {
            ui.label(tr.t("special.catalog.active"));
        }
        let lock = if sheet.frame_locked { "inspector.unlock" } else { "inspector.lock" };
        let text = format!("{} {}", if sheet.frame_locked { "🔒" } else { "🔓" }, tr.t(lock));
        if ui
            .add_enabled(
                !sheet.applied_special && self.error.is_empty(),
                egui::Button::selectable(sheet.frame_locked, text),
            )
            .on_hover_text(tr.t(lock))
            .clicked()
        {
            actions.push(Action::FrameLock);
        }
        for (group, keys) in &GROUPS[..2] {
            ui.add_space(8.0);
            ui.strong(tr.t(&format!("geometry.group.{group}")));
            // The other rear fields have their homes in the tubes and wheels panels.
            let homed = |key: &&&str| *group == "position" || model::paired_field(key);
            for key in keys.iter().filter(homed) {
                if !sheet.field(key).calculated {
                    self.field_ui(ui, tr, sheet, key, actions);
                }
            }
            if *group == "position" && sheet.hand_contact && ui.link(tr.t("geometry.review.handContact")).clicked() {
                actions.push(Action::HandContact);
            }
            egui::CollapsingHeader::new(tr.t("geometry.advanced"))
                .id_salt(("geometry-advanced", *group))
                .open(if self.task_focus && *group == "position" { Some(true) } else { None })
                .show(ui, |ui| {
                    for (selector, options, selected, help) in
                        sheet.choices.iter().filter(|(selector, ..)| selector.group() == *group)
                    {
                        ui.add_enabled_ui(!sheet.applied_special && self.error.is_empty(), |ui| {
                            let response = mode_selector(ui, tr, *selector, options, selected, help, actions);
                            if self.task_focus && *selector == Selector::Front {
                                response.request_focus();
                                response.scroll_to_me_animation(
                                    Some(egui::Align::Center),
                                    egui::style::ScrollAnimation::none(),
                                );
                                self.task_focus = false;
                            }
                        });
                    }
                    for key in keys.iter().filter(|key| model::paired_field(key) && section_of(key) == *group) {
                        if sheet.field(key).calculated {
                            self.field_ui(ui, tr, sheet, key, actions);
                        }
                    }
                    let rows = &sheet.deltas.iter().find(|(name, _)| name == group).expect("two sections").1;
                    if !rows.is_empty() {
                        ui.add_space(4.0);
                        ui.weak(tr.t("geometry.changes"));
                        for row in rows {
                            ui.label(format!("• {row}"));
                        }
                    }
                });
        }
        ui.add_space(10.0);
        results(ui, cx);
    }

    fn tubes_panel(&mut self, ui: &mut egui::Ui, cx: &Cx, sheet: &Sheet, actions: &mut Vec<Action>) {
        let tr = cx.tr;
        // Studio puts the rear spacing and the stay layout in "Carro e forcellini".
        ui.strong(tr.t("rear.panel"));
        for key in ["rear_old", "chainstay_layout"] {
            self.field_ui(ui, tr, sheet, key, actions);
        }
        for (group, keys) in GROUPS.iter().filter(|(group, _)| ["seat", "head", "tubes"].contains(group)) {
            // A section whose tubes are all customized is hidden, as in Studio.
            if keys.iter().all(|key| sheet.field(key).hidden) {
                continue;
            }
            ui.add_space(8.0);
            ui.strong(tr.t(&format!("geometry.group.{group}")));
            for key in keys.iter().filter(|key| **key != "head_upper_od") {
                if TUBE_FIELDS.contains(key) {
                    ui.add_enabled_ui(self.error.is_empty(), |ui| tube_ui(ui, cx, sheet, key, actions));
                } else {
                    self.field_ui(ui, tr, sheet, key, actions);
                }
                if *key == "seat_joint_inset" && !sheet.field(key).hidden {
                    ui.weak(tr.t("geometry.review.seatInsetHelp"));
                }
            }
            if *group == "head" {
                egui::CollapsingHeader::new(tr.t("geometry.review.headTaper")).id_salt("head-taper").show(ui, |ui| {
                    self.field_ui(ui, tr, sheet, "head_upper_od", actions);
                    ui.weak(tr.t("geometry.review.headTaperHelp"));
                });
            }
        }
        ui.add_space(8.0);
        ui.strong(tr.t("geometry.review.bbShell"));
        for key in ["bb_width", "bb_bore", "bb_od"] {
            self.field_ui(ui, tr, sheet, key, actions);
        }
    }

    fn wheels_panel(&mut self, ui: &mut egui::Ui, tr: &I18n, sheet: &Sheet, actions: &mut Vec<Action>) {
        if sheet.wheels_mounted {
            // Mounted wheels own their tyres; Studio hides these fields and shows the hint.
            ui.label(tr.t("geometry.review.mountedWheelHint"));
            return;
        }
        for key in WHEEL_DRIVEN {
            self.field_ui(ui, tr, sheet, key, actions);
        }
    }

    /// One Studio geometry field: label with unit and indicator, input, lock.
    fn field_ui(&mut self, ui: &mut egui::Ui, tr: &I18n, sheet: &Sheet, key: &'static str, actions: &mut Vec<Action>) {
        let state = sheet.field(key);
        if state.hidden {
            return;
        }
        if choice_field(key) {
            ui.add_enabled_ui(self.error.is_empty(), |ui| layout_ui(ui, tr, sheet, state, actions));
            return;
        }
        let name = ui.label(Snapshot::field_label(state, tr));
        if key == model::REAR_GAP {
            ui.weak(&sheet.gap_hint);
        }
        if state.disabled {
            // Unavailable: Studio hides the input and keeps the label.
            return;
        }
        ui.horizontal(|ui| {
            let editing = self
                .drafts
                .get(key)
                .cloned()
                .or_else(|| self.editing.as_ref().filter(|(field, _)| *field == key).map(|(_, text)| text.clone()));
            let mut text = editing.unwrap_or_else(|| input_text(state.displayed));
            let mut edit = egui::TextEdit::singleline(&mut text)
                .id_salt(("geometry-field", key))
                .desired_width(FIELD_WIDTH)
                .interactive(!state.read_only);
            if !self.error.is_empty() && self.invalid == Some(key) {
                edit = edit.text_color(ui.visuals().error_fg_color);
            }
            let mut response = ui.add(edit).labelled_by(name.id);
            if self.focus_invalid && self.correcting == Some(key) && self.in_correction {
                response.request_focus();
                self.focus_invalid = false;
            }
            if let Some(value) = state.value.filter(|_| state.displayed != state.value) {
                response = response.on_hover_text(format!("{}{value}", model::FULL_VALUE));
            }
            if response.has_focus() && !state.read_only {
                // Arrow keys step by one, as Studio's number inputs do.
                let step = ui.input(|input| {
                    if input.key_pressed(egui::Key::ArrowUp) {
                        1.0
                    } else if input.key_pressed(egui::Key::ArrowDown) {
                        -1.0
                    } else {
                        0.0
                    }
                });
                if step != 0.0 {
                    if let Ok(Some(value)) = parse_input(&text) {
                        text = input_text(Some(value + step));
                        response.mark_changed();
                    }
                }
                self.editing = Some((key, text.clone()));
            }
            if response.changed() && !state.read_only {
                self.drafts.insert(key, text.clone());
                actions.push(match parse_input(&text) {
                    Ok(value) => Action::Number(key, value),
                    Err(()) => Action::Invalid(key),
                });
            }
            if response.lost_focus() {
                if self.editing.as_ref().is_some_and(|(field, _)| *field == key) {
                    self.editing = None;
                }
                actions.push(Action::EndGesture);
            }
            if state.lockable {
                let message = if state.lock_pressed { "geometry.unlock" } else { "geometry.lock" };
                let title = tr.f(message, &[("field", &state.label)]);
                let icon = if state.lock_pressed { "🔒" } else { "🔓" };
                let button = ui
                    .add_enabled(
                        !state.lock_disabled && self.error.is_empty(),
                        egui::Button::selectable(state.lock_pressed, icon),
                    )
                    .on_hover_text(&title)
                    .on_disabled_hover_text(&title);
                if button.clicked() {
                    actions.push(Action::Lock(key));
                }
            }
        });
    }
}

/// A catalogue tube select: `code · family · Ø<od>`, as Studio lists them.
fn tube_ui(ui: &mut egui::Ui, cx: &Cx, sheet: &Sheet, key: &'static str, actions: &mut Vec<Action>) {
    let state = sheet.field(key);
    if state.hidden {
        return;
    }
    let current = sheet.choice(key);
    let tubes = &cx.project.engine().resources().tubes;
    let label = |code: &str| {
        tubes
            .iter()
            .find(|tube| tube.code == code)
            .map_or_else(|| code.to_string(), |tube| format!("{} · {} · Ø{}", tube.code, tube.family, tube.od))
    };
    ui.label(&state.label);
    ui.add_enabled_ui(!state.disabled, |ui| {
        egui::ComboBox::from_id_salt(("tube", key))
            .width(ui.available_width().min(300.0))
            .selected_text(current.as_deref().map(label).unwrap_or_default())
            .show_ui(ui, |ui| {
                for tube in tubes {
                    let selected = current.as_deref() == Some(tube.code.as_str());
                    if ui.selectable_label(selected, label(&tube.code)).clicked() && !selected {
                        actions.push(Action::Choice(key, tube.code.clone()));
                    }
                }
            });
    });
}

/// The chainstay layout select.
fn layout_ui(ui: &mut egui::Ui, tr: &I18n, sheet: &Sheet, state: &FieldState, actions: &mut Vec<Action>) {
    let current = sheet.choice(state.key);
    let options = [("tubular", "geometry.tubular"), ("legacy_yoke", "geometry.yoke")];
    let shown = options.iter().find(|(value, _)| Some(*value) == current.as_deref()).map(|(_, label)| tr.t(label));
    ui.label(&state.label);
    ui.add_enabled_ui(!state.disabled, |ui| {
        egui::ComboBox::from_id_salt(("choice", state.key)).selected_text(shown.unwrap_or_default()).show_ui(
            ui,
            |ui| {
                for (value, label) in options {
                    let selected = current.as_deref() == Some(value);
                    if ui.selectable_label(selected, tr.t(label)).clicked() && !selected {
                        actions.push(Action::Choice(state.key, value.into()));
                    }
                }
            },
        );
    });
}

fn mode_selector(
    ui: &mut egui::Ui,
    tr: &I18n,
    selector: Selector,
    options: &[(&'static str, String, bool)],
    selected: &str,
    help: &str,
    actions: &mut Vec<Action>,
) -> egui::Response {
    ui.label(tr.t(selector.key().1));
    let shown = options.iter().find(|(value, ..)| *value == selected).map(|(_, label, _)| label.clone());
    let response = egui::ComboBox::from_id_salt(("mode", selector.key().0))
        .width(ui.available_width().min(300.0))
        .selected_text(shown.unwrap_or_else(|| selected.to_string()))
        .show_ui(ui, |ui| {
            for (value, label, enabled) in options {
                let chosen = *value == selected;
                if ui.add_enabled(*enabled, egui::Button::selectable(chosen, label.as_str())).clicked() && !chosen {
                    actions.push(Action::Mode(selector, value.to_string()));
                }
            }
        });
    ui.weak(help);
    ui.add_space(4.0);
    response.response
}

/// Studio's board metrics and ground dimensions (`syncBoardMetrics`), then project checks.
fn results(ui: &mut egui::Ui, cx: &Cx) {
    let tr = cx.tr;
    let language = tr.language();
    let preview = cx.project.preview();
    let (metrics, controls, spec) = (&preview["metrics"], &preview["controls"], &preview["effective_geometry"]);
    let value = |value: &Value| value.as_f64().filter(|value| value.is_finite());
    let text = |number: Option<f64>, unit: &str| {
        number.map_or("—".into(), |n| format!("{}{unit}", format_number(language, n, 1, 1, false)))
    };
    ui.strong(tr.t("desktop.results"));
    let board = [
        ("metrics.wheelbase", value(&metrics["wheelbase"])),
        ("geometry.field.bb_drop", value(&spec["bb_drop"])),
        ("metrics.chainstay", value(&spec["chainstay"])),
        ("metrics.frontCenter", value(&metrics["front_center_frame_mm"]).or(value(&controls["front_center"]))),
        ("metrics.rearHorizontal", value(&controls["rear_horizontal"])),
        ("metrics.bbHeight", value(&metrics["bb_height_mm"]).or(value(&controls["bb_height"]))),
    ];
    egui::Grid::new("board-metrics").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
        for (label, number) in board {
            ui.label(tr.t(label));
            ui.monospace(text(number, " mm"));
            ui.end_row();
        }
    });
    egui::CollapsingHeader::new(tr.t("metrics.ground")).id_salt("ground-metrics").show(ui, |ui| {
        let ground = [
            ("metrics.trail", "trail_mm", " mm"),
            ("metrics.standover", "standover_mm", " mm"),
            ("metrics.headAngle", "effective_head_angle_deg", "°"),
            ("metrics.groundFront", "front_center_ground_mm", " mm"),
            ("metrics.groundRear", "rear_center_ground_mm", " mm"),
        ];
        egui::Grid::new("ground-metrics").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
            for (label, key, unit) in ground {
                ui.label(tr.t(label));
                ui.monospace(text(value(&metrics[key]), unit));
                ui.end_row();
            }
        });
        ui.weak(tr.t("metrics.groundHelp"));
        ui.weak(tr.t("metrics.groundDefinitions"));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::road;

    fn with_cx(project: &mut crate::project::Project, run: impl FnOnce(&mut Cx)) {
        let tr = I18n::new("en");
        let host = std::sync::Arc::new(crate::service::HostService::new(|| {}));
        let context = egui::Context::default();
        let (mut notice, mut requests, mut events) = (None, Vec::new(), Vec::new());
        run(&mut Cx {
            project,
            tr: &tr,
            host: &host,
            egui: &context,
            notice: &mut notice,
            requests: &mut requests,
            events: &mut events,
        });
    }

    #[test]
    fn longtail_rejected_draft_can_be_corrected_or_restored_without_history_loss() {
        for recover_by_typing in [false, true] {
            let mut project = road();
            project.edit("project.special_frame.apply", json!({"family":"longtail"}), None).unwrap();
            let before = project.document().clone();
            let mut area = Geometry::default();
            area.observe(project.generation(), project.revision(), &project.preview()["controls"]);
            with_cx(&mut project, |cx| {
                area.drafts.insert("chainstay", "500".into());
                area.run(Action::Number("chainstay", Some(500.0)), cx);
                assert_eq!(area.invalid, Some("chainstay"));
                assert_eq!(area.error, cx.t("longtail.edit.position"));
                assert_eq!(area.drafts["chainstay"], "500");
                assert_eq!(cx.project.document(), &before);
                let revision = cx.project.revision();
                area.observe(cx.project.generation(), revision, &cx.project.preview()["controls"]);
                assert!(!area.error.is_empty());
                area.run(Action::Correct, cx);
                assert_eq!(area.correcting, Some("chainstay"));
                if recover_by_typing {
                    area.drafts.insert("chainstay", "650".into());
                    area.run(Action::Number("chainstay", Some(650.0)), cx);
                } else {
                    area.run(Action::Restore, cx);
                }
                assert!(area.error.is_empty() && area.invalid.is_none() && area.drafts.is_empty());
                assert_eq!(cx.project.document(), &before);
                assert_eq!(cx.project.revision(), revision);
                cx.project.undo().unwrap();
                assert!(!cx.project.document()["geometry"]["longtail"].is_object());
            });
        }
    }

    #[test]
    fn longtail_tyre_clearance_recovery_keeps_last_valid_document() {
        for (key, value) in [("rear_bsd", 700.0), ("rear_tire_height", 80.0)] {
            let mut p = road();
            p.edit("project.special_frame.apply", json!({"family":"longtail"}), None).unwrap();
            let before = p.document().clone();
            let mut area = Geometry::default();
            area.observe(p.generation(), p.revision(), &p.preview()["controls"]);
            with_cx(&mut p, |cx| {
                area.drafts.insert(key, value.to_string());
                area.run(Action::Number(key, Some(value)), cx);
                assert_eq!(area.error, cx.t("longtail.edit.clearance"));
                assert_eq!(cx.project.document(), &before);
                assert_eq!(area.invalid, Some(key));
                area.run(Action::Correct, cx);
                assert_eq!(area.correcting, Some(key));
                area.run(Action::Restore, cx);
                assert!(area.error.is_empty());
                assert_eq!(cx.project.document(), &before);
            });
        }
    }

    #[test]
    fn rejected_drafts_participate_in_following_edits_and_reset_on_undo() {
        let mut project = road();
        let mut area = Geometry::default();
        area.observe(project.generation(), project.revision(), &project.preview()["controls"]);
        with_cx(&mut project, |cx| {
            let before = cx.project.document().clone();
            area.drafts.insert("reach", "bad".into());
            area.run(Action::Invalid("reach"), cx);
            area.drafts.insert("stack", "580".into());
            area.run(Action::Number("stack", Some(580.0)), cx);
            assert_eq!(cx.project.document(), &before);
            assert_eq!(area.invalid, Some("reach"));
            area.drafts.insert("reach", "390".into());
            area.run(Action::Number("reach", Some(390.0)), cx);
            assert_eq!(cx.project.value("reach"), Some(390.0));
            assert_eq!(cx.project.value("stack"), Some(580.0));
            assert!(area.drafts.is_empty() && area.error.is_empty());
            area.observe(cx.project.generation(), cx.project.revision(), &cx.project.preview()["controls"]);
            area.drafts.insert("reach", "bad".into());
            area.run(Action::Invalid("reach"), cx);
            cx.project.undo().unwrap();
            area.observe(cx.project.generation(), cx.project.revision(), &cx.project.preview()["controls"]);
            assert!(area.drafts.is_empty() && area.error.is_empty());
            assert_eq!(cx.project.document(), &before);
        });
    }

    #[test]
    fn every_label_exists_in_the_catalogue() {
        for key in [
            "inspector.lock",
            "inspector.unlock",
            "geometry.advanced",
            "geometry.changes",
            "geometry.group.fork",
            "geometry.review.bbShell",
            "geometry.review.headTaper",
            "geometry.review.headTaperHelp",
            "geometry.review.seatInsetHelp",
            "geometry.review.mountedWheelHint",
            "geometry.review.handContact",
            "geometry.tubular",
            "geometry.yoke",
            "geometry.edited",
            "geometry.invalid",
            "geometry.lock",
            "geometry.unlock",
            "rear.panel",
            "metrics.wheelbase",
            "metrics.chainstay",
            "metrics.frontCenter",
            "metrics.rearHorizontal",
            "metrics.bbHeight",
            "metrics.trail",
            "metrics.standover",
            "metrics.ground",
            "metrics.groundHelp",
            "metrics.groundDefinitions",
            "metrics.headAngle",
            "metrics.groundFront",
            "metrics.groundRear",
            "desktop.results",
            "desktop.checks",
        ] {
            assert!(I18n::has(key), "{key}");
        }
        for handle in Drag::ALL {
            assert!(I18n::has(handle.label()));
        }
    }

    #[test]
    fn every_field_has_exactly_one_home() {
        // Geometry panel: position and the rear controls; tubes panel: rear
        // stock, seat, head, catalogue tubes, BB shell; cockpit: fork; wheels: tyres.
        let mut homes: Vec<&str> = GROUPS[0].1.to_vec();
        homes.extend(GROUPS[1].1.iter().filter(|key| model::paired_field(key)));
        homes.extend(["rear_old", "chainstay_layout"]);
        homes.extend(GROUPS[2].1.iter().chain(GROUPS[4].1).chain(GROUPS[5].1));
        homes.extend(["bb_width", "bb_bore", "bb_od"]);
        homes.extend(["fork_length", "fork_offset", "lower_headset_stack"]);
        homes.extend(WHEEL_DRIVEN);
        let mut all: Vec<&str> = GROUPS.iter().flat_map(|(_, keys)| keys.iter().copied()).collect();
        homes.sort_unstable();
        all.sort_unstable();
        assert_eq!(homes, all);
    }

    #[test]
    fn derived_changes_follow_revisions_and_reset_with_a_new_project() {
        let mut area = Geometry::default();
        area.observe(0, 0, &json!({ "reach": 385.0, "effective_top_tube": 550.0 }));
        assert!(area.deltas.is_empty());
        area.observe(0, 1, &json!({ "reach": 395.0, "effective_top_tube": 560.0 }));
        assert_eq!(area.deltas, [("reach", 10.0), ("effective_top_tube", 10.0)]);
        // A redraw without changes (another view) keeps the last changes.
        area.observe(0, 2, &json!({ "reach": 395.0, "effective_top_tube": 560.0 }));
        assert_eq!(area.deltas.len(), 2);
        area.editing = Some(("reach", "39".into()));
        area.observe(1, 3, &json!({ "reach": 380.0, "effective_top_tube": 540.0 }));
        assert!(area.deltas.is_empty() && area.editing.is_none());
    }

    #[test]
    fn dragging_a_point_changes_the_driving_fields_and_is_one_step() {
        let mut project = road();
        let tr = I18n::new("it");
        let drag = |project: &mut crate::project::Project, handle: Drag, x: f64, y: f64| {
            let payload = {
                let s = Snapshot::new(project.preview(), project.document());
                s.edit_payload(&s.drag_edits(handle, x, y, &tr).unwrap(), &tr).unwrap()
            };
            project.edit("project.geometry", payload, Some(handle.datum())).unwrap();
        };
        drag(&mut project, Drag::Head, 390.26, 560.04);
        drag(&mut project, Drag::Head, 400.0, 570.0);
        assert_eq!(project.datum("head_top"), Some((400.0, 570.0)));
        project.end_gesture();
        drag(&mut project, Drag::Rear, -420.0, 65.0);
        let (x, y) = project.datum("rear_axle").unwrap();
        assert!((x + 420.0).abs() < 0.1 && (y - 65.0).abs() < 0.1, "{x} {y}");
        assert_eq!(project.value("bb_drop"), Some(65.0));
        project.end_gesture();
        project.undo().unwrap();
        assert_eq!(project.datum("head_top"), Some((400.0, 570.0)));
        project.undo().unwrap();
        assert_eq!(project.datum("head_top"), Some((385.0, 555.0)));
        assert!(!project.can_undo());
    }
}
