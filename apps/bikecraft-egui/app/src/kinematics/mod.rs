//! Draft and travel state for one study window. The shell owns placement,
//! document selection, persistence and history. Mount the body in its scroll
//! area and the actions in its fixed footer.

mod drawing;
mod editor;
mod plots;
mod presets;

pub use presets::Preset;

use bikecraft_core::kinematics::{Diagnostic, InstantCentre, Pose, Study, Sweep};
use bikecraft_ui_kit::{theme, widgets};
use egui::{Response, Slider, Ui};
use serde_json::Value;

use crate::i18n::Lang;

pub const TITLE: &str = "cmd.kinematics";
type Text<'a> = dyn Fn(&str) -> &'static str + 'a;
const SAMPLES: usize = 101;

/// What the footer asked for this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footer {
    None,
    Apply,
    Detach,
}

/// Per-window controller. Construct from the active document whenever a
/// study opens. After undo/redo or a document switch, reopen against the
/// current saved study.
pub struct StudyWindow {
    baseline: Value,
    attached: bool,
    edited: bool,
    draft: Study,
    preset: Option<Preset>,
    solution: Result<Sweep, String>,
    index: usize,
    apply_error: Option<String>,
}

impl StudyWindow {
    pub fn new(attached: Option<Study>) -> Self {
        let was_attached = attached.is_some();
        let draft = attached.unwrap_or_else(|| Preset::Direct.study());
        let baseline = as_value(&draft);
        let preset = Preset::ALL.into_iter().find(|preset| as_value(&preset.study()) == baseline);
        let solution = solve(&draft);
        Self { baseline, attached: was_attached, edited: false, draft, preset, solution, index: 0, apply_error: None }
    }

    #[cfg(test)]
    pub(crate) fn selection(&self) -> (usize, &Pose) {
        (self.index, &self.solution.as_ref().unwrap().poses[self.index])
    }

    /// The selected travel sample (0 is top-out).
    pub fn sample(&self) -> usize {
        self.index
    }

    /// Whether the window already shows `saved`, the project's study (`null`
    /// when it has none) with nothing left to apply: then the shell keeps the
    /// window, its draft and its travel sample instead of reopening it.
    pub fn shows_saved(&self, saved: &Value) -> bool {
        if self.edited {
            return false;
        }
        if saved.is_null() {
            return !self.attached;
        }
        self.attached && serde_json::from_value::<Study>(saved.clone()).is_ok_and(|study| as_value(&study) == self.baseline)
    }

    /// [`shows_saved`](Self::shows_saved), and also when the window shows the
    /// same study detached (Undo after Detach): it is attached again and keeps
    /// its travel sample. Returns whether the window can stay.
    pub fn follow_saved(&mut self, saved: &Value) -> bool {
        let reattached = !self.edited
            && !self.attached
            && !saved.is_null()
            && serde_json::from_value::<Study>(saved.clone()).is_ok_and(|study| as_value(&study) == self.baseline);
        if reattached {
            self.attached = true;
        }
        reattached || self.shows_saved(saved)
    }

    /// Whether the editor differs from its opening or last applied state.
    /// Use this to guard dismissal, including when a draft fails validation.
    pub fn has_edits(&self) -> bool {
        self.edited
    }

    pub(crate) fn apply_label(&self) -> &'static str {
        if self.has_edits() { "kinematics.apply" } else { "save" }
    }

    pub(crate) fn attached(&self) -> bool {
        self.attached
    }

    /// The draft the shell may submit with `project.kinematics.apply` in
    /// response to a footer click. Unchanged attached studies are already saved.
    pub fn pending_study(&self) -> Option<&Study> {
        (self.solution.is_ok() && (!self.attached || self.has_edits())).then_some(&self.draft)
    }

    /// Call after the shell successfully applied the draft to its document.
    pub fn applied(&mut self) {
        self.baseline = as_value(&self.draft);
        self.attached = true;
        self.edited = false;
        self.apply_error = None;
    }

    /// Call after the shell removed the saved study from its document: the draft
    /// stays on screen as an unattached study that Apply can attach again.
    pub fn detached(&mut self) {
        self.baseline = as_value(&self.draft);
        self.attached = false;
        self.edited = false;
        self.apply_error = None;
    }

    /// Retain the draft and display the shell's transaction error.
    pub fn apply_failed(&mut self, error: String) {
        self.apply_error = Some(error);
    }

    pub fn body(&mut self, ui: &mut Ui, lang: Lang, tr: &Text, tyre_radius_mm: Option<f64>) {
        ui.horizontal_wrapped(|ui| {
            let label = ui.label(tr("kinematics.preset"));
            let selected = self.preset;
            let combo =
                egui::ComboBox::from_id_salt("study-preset").selected_text(tr(selected.map_or("kinematics.custom", Preset::label))).wrap();
            widgets::drop_down(ui, combo, None, &mut |ui, _| {
                for preset in Preset::ALL {
                    let row = ui.selectable_label(Some(preset) == selected, tr(preset.label()));
                    widgets::list_row(&row, Some(preset) == selected);
                    if row.clicked() && Some(preset) != selected {
                        self.draft = preset.study();
                        self.preset = Some(preset);
                        self.index = 0;
                        self.resolve();
                    }
                }
            })
            .response
            .labelled_by(label.id);
        });
        ui.small(tr("kinematics.preset_note"));
        if let Some(error) = &self.apply_error {
            ui.colored_label(theme::tokens(ui.ctx()).error, error);
        }
        ui.add_space(6.0);
        let width = ui.available_width();
        let wide = width >= 660.0;
        if let Ok(sweep) = &self.solution {
            let index = self.slider(ui, sweep, lang, tr);
            if index != self.index {
                self.index = index;
                ui.ctx().request_repaint();
            }
        }
        ui.add_space(6.0);

        let mut drawing_rect = None;
        let column = widgets::drawing_column(ui);
        let mut changed = false;
        if wide {
            ui.horizontal_top(|ui| {
                let left = width - 280.0 - 12.0;
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.allocate_ui_with_layout(egui::vec2(left, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(left);
                    drawing_rect = self.drawing_space(ui, lang, tr, 286.0);
                });
                ui.allocate_ui_with_layout(egui::vec2(280.0, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(280.0);
                    changed = editor::show(ui, &mut self.draft, lang, tr);
                });
            });
        } else {
            let height = column.map_or(230.0, |c| (c.height() - 30.0).clamp(150.0, 230.0));
            widgets::beside_fields(ui, &mut |ui| drawing_rect = self.drawing_space(ui, lang, tr, height));
        }

        // Resolve editor changes before painting, so selection, data and cursors
        // always come from the same sweep.
        if changed {
            self.preset = None;
            self.resolve();
            ui.ctx().request_repaint();
        }
        if let (Ok(sweep), Some(rect)) = (&self.solution, drawing_rect) {
            let panels = plots::allocate(ui, tr, sweep, self.draft.drive.is_some());
            for panel in &panels {
                if let Some(index) = panel.scrub(sweep) {
                    self.index = index;
                    ui.ctx().request_repaint();
                }
            }
            let pose = &sweep.poses[self.index];
            let mut canvas = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            canvas.set_clip_rect(column.unwrap_or(ui.clip_rect()));
            drawing::paint(&canvas, rect, &self.draft, sweep, pose, tyre_radius_mm, tr);
            for panel in &panels {
                panel.paint(ui, sweep, self.index, lang, tr);
            }
            readings(ui, pose, sweep, self.draft.drive.is_some(), lang, tr);
        }
        if !wide && editor::show(ui, &mut self.draft, lang, tr) {
            self.preset = None;
            self.resolve();
            ui.ctx().request_repaint();
        }
    }

    /// Show the fixed footer (laid out right to left). Apply is an explicit,
    /// validated request: use `pending_study` to build the operation payload.
    /// Detach, offered while the project carries a study, asks the shell to
    /// remove it (`project.kinematics.apply` with `null`).
    /// Why Apply has nothing to commit: no edit, and no study still to attach.
    pub fn idle_reason(&self) -> Option<&'static str> {
        // A study with no solution says why in the window's own body.
        let idle = !self.has_edits() && self.pending_study().is_none();
        (idle && self.attached()).then_some("kinematics.already_attached")
    }

    pub fn footer(&self, ui: &mut Ui, tr: &Text, has_project: bool) -> Footer {
        let idle = self.idle_reason();
        let enabled = has_project && (self.has_edits() || self.pending_study().is_some());
        let button = widgets::button(ui, tr(self.apply_label()), widgets::Kind::Primary, enabled);
        if let Some(reason) = idle {
            ui.ctx().accesskit_node_builder(button.id, |node| node.set_description(tr(reason)));
        }
        if !has_project {
            button.on_disabled_hover_text(tr("kinematics.needs_project"));
            return Footer::None;
        }
        if button.clicked() {
            return Footer::Apply;
        }
        if self.attached() {
            let detach = widgets::button(ui, tr("kinematics.detach"), widgets::Kind::Secondary, true);
            if detach.on_hover_text(tr("kinematics.detach_hint")).clicked() {
                return Footer::Detach;
            }
        }
        Footer::None
    }

    fn resolve(&mut self) {
        self.solution = solve(&self.draft);
        self.edited = as_value(&self.draft) != self.baseline;
        self.apply_error = None;
    }

    fn drawing_space(&self, ui: &mut Ui, lang: Lang, tr: &Text, height: f32) -> Option<egui::Rect> {
        ui.strong(tr("kinematics.schematic"));
        match &self.solution {
            Ok(_) => Some(ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover()).0),
            Err(error) => {
                ui.colored_label(theme::tokens(ui.ctx()).error, tr("kinematics.invalid"));
                if let Some(why) = why(&self.draft, error, lang) {
                    ui.label(why);
                }
                None
            }
        }
    }

    fn slider(&self, ui: &mut Ui, sweep: &Sweep, lang: Lang, tr: &Text) -> usize {
        let wheel = sweep.sampled_wheel_travel_increasing;
        let label = ui.strong(tr(if wheel { "kinematics.wheel_travel" } else { "kinematics.sweep_position" }));
        let values = |pose: &Pose| if wheel { pose.axle_shift_mm.z } else { 100.0 * pose.fraction };
        let mut position = values(&sweep.poses[self.index]);
        let last = sweep.poses.len() - 1;
        let range = values(&sweep.poses[0])..=values(&sweep.poses[last]);
        let mut index = self.index;
        ui.horizontal(|ui| {
            let measurement_width = 88.0;
            ui.spacing_mut().slider_width = (ui.available_width() - measurement_width).max(0.0);
            let slider = ui.add(Slider::new(&mut position, range).show_value(false).smart_aim(false)).labelled_by(label.id);
            index = slider_index(ui, &slider, sweep, index, position, values);
            ui.label(format!("{} {}", lang.number(values(&sweep.poses[index]), 1), if wheel { "mm" } else { "%" }));
        });
        if !wheel {
            ui.small(tr("kinematics.ambiguous"));
        }
        index
    }
}

// Use the native slider for pointer and assistive actions. Keyboard arrows
// walk the discrete solved poses, regardless of spacing on the wheel-mm axis.
fn slider_index(ui: &Ui, slider: &Response, sweep: &Sweep, index: usize, position: f64, axis: impl Fn(&Pose) -> f64) -> usize {
    if slider.has_focus() {
        let (home, end, back, forward) = ui.input(|input| {
            use egui::Key::*;
            (
                input.key_pressed(Home),
                input.key_pressed(End),
                input.key_pressed(ArrowLeft) || input.key_pressed(ArrowDown),
                input.key_pressed(ArrowRight) || input.key_pressed(ArrowUp),
            )
        });
        let last = sweep.poses.len() - 1;
        match (home, end, back, forward) {
            (true, _, _, _) => return 0,
            (_, true, _, _) => return last,
            (_, _, true, false) => return index.saturating_sub(1),
            (_, _, false, true) => return (index + 1).min(last),
            _ => {}
        }
    }
    if slider.changed() {
        sweep
            .poses
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (axis(a) - position).abs().total_cmp(&(axis(b) - position).abs()))
            .map_or(index, |(i, _)| i)
    } else {
        index
    }
}

/// What the window says under «the draft could not be solved»: the field and its
/// limits where one of the core's number checks refused it, the core's own
/// sentence in English, nothing more elsewhere. The boxes take any number.
fn why(study: &Study, error: &str, lang: Lang) -> Option<String> {
    let said =
        |field: &str, min: String, max: String| Some(lang.f("geometry.range.closed", &[("field", field), ("min", &min), ("max", &max)]));
    let angle = study.end_angle_deg;
    if !(1e-6..=360.0).contains(&angle.abs()) {
        let (small, large) = (lang.number(0.000001, 6), "360°".to_owned());
        let (min, max) = if angle < 0.0 { (format!("-{large}"), format!("-{small}°")) } else { (format!("{small}°"), large) };
        return said(lang.t("kinematics.end_angle"), min, max);
    }
    let millimetres = |v: f64, decimals| format!("{} mm", lang.number(v, decimals));
    if study.stroke_limit_mm.is_some_and(|stroke| !(1e-6..=1e6).contains(&stroke)) {
        return said(lang.t("kinematics.stroke"), millimetres(0.000001, 6), millimetres(1e6, 0));
    }
    if beyond(&as_value(study)) {
        return said("X / Z", millimetres(-1e6, 0), millimetres(1e6, 0));
    }
    (lang == Lang::En).then(|| error.to_owned())
}

/// Whether a point of the study lies outside what the core accepts.
fn beyond(value: &Value) -> bool {
    match value {
        Value::Object(map) => {
            map.iter().any(|(key, v)| matches!(key.as_str(), "x" | "z") && v.as_f64().is_some_and(|v| v.abs() > 1e6) || beyond(v))
        }
        Value::Array(rows) => rows.iter().any(beyond),
        _ => false,
    }
}

fn solve(study: &Study) -> Result<Sweep, String> {
    study.solve(SAMPLES).map_err(|error| error.message)
}

fn as_value(study: &Study) -> Value {
    serde_json::to_value(study).expect("serializable K1 study")
}

fn readings(ui: &mut Ui, pose: &Pose, sweep: &Sweep, has_drive: bool, lang: Lang, tr: &Text) {
    // Each metric keeps its label and value on one line each: the group takes the
    // width of its longer line and moves whole to the next row when it does not fit.
    let metric = |ui: &mut Ui, key: &str, value: Option<f64>, unit: &str| {
        let label = egui::RichText::new(tr(key)).small();
        let value = egui::RichText::new(value.map_or_else(|| "—".to_owned(), |v: f64| format!("{}{unit}", lang.number(v, 1)))).strong();
        let galley = |ui: &Ui, text: &egui::RichText| {
            egui::WidgetText::from(text.clone())
                .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body)
                .size()
                .x
        };
        let width = galley(ui, &label).max(galley(ui, &value)).min(ui.max_rect().width());
        ui.allocate_ui_with_layout(egui::vec2(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.add(egui::Label::new(label).wrap());
            ui.add(egui::Label::new(value).wrap());
        });
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 20.0;
        metric(ui, "kinematics.wheel_travel", Some(pose.axle_shift_mm.z), " mm");
        metric(ui, "kinematics.shift", Some(pose.axle_shift_mm.x), " mm");
        metric(ui, "kinematics.compression", Some(pose.compression_mm), " mm");
        metric(ui, "kinematics.leverage", pose.leverage_ratio, "×");
        metric(ui, "kinematics.progression", sweep.progression_percent, "%");
        if has_drive {
            metric(ui, "kinematics.bb_to_axle", Some(pose.bb_to_axle_mm), " mm");
            metric(ui, "kinematics.route_length", pose.drive.as_ref().map(|route| route.length_mm), " mm");
            metric(ui, "kinematics.route_growth", pose.drive.as_ref().and_then(|route| route.growth_mm), " mm");
        }
    });
    let centre = match pose.instant_centre {
        InstantCentre::AtInfinity { .. } => Some("kinematics.ic_infinity"),
        InstantCentre::Stationary => Some("kinematics.ic_stationary"),
        InstantCentre::Finite { .. } => None,
    };
    if let Some(key) = centre {
        ui.small(tr(key));
    }
    for diagnostic in &pose.diagnostics {
        ui.colored_label(theme::tokens(ui.ctx()).warning, tr(diagnostic_key(*diagnostic)));
    }
}

fn diagnostic_key(diagnostic: Diagnostic) -> &'static str {
    match diagnostic {
        Diagnostic::WheelReversal => "kinematics.diagnostic.wheel_reversal",
        Diagnostic::StationaryWheel => "kinematics.diagnostic.stationary_wheel",
        Diagnostic::ShockReversal => "kinematics.diagnostic.shock_reversal",
        Diagnostic::StationaryShock => "kinematics.diagnostic.stationary_shock",
        Diagnostic::CoincidentShockEyes => "kinematics.diagnostic.coincident_shock",
        Diagnostic::Overstroke => "kinematics.diagnostic.overstroke",
        Diagnostic::OverlappingPitchCircles => "kinematics.diagnostic.overlap",
        Diagnostic::ObstructedDriveSpan => "kinematics.diagnostic.obstruction",
        Diagnostic::UnsupportedIdlerWrap => "kinematics.diagnostic.wrap",
        Diagnostic::MissingDriveReference => "kinematics.diagnostic.drive_reference",
    }
}

#[cfg(test)]
mod why_tests {
    use super::*;

    /// A refused number names its field and limits; no other language reads the core's English.
    #[test]
    fn a_study_that_cannot_be_solved_is_said_in_the_reader_s_language() {
        for lang in Lang::ALL {
            let said = |change: fn(&mut Study)| {
                let mut study = Preset::ALL[0].study();
                change(&mut study);
                let error = solve(&study).expect_err("refused");
                (why(&study, &error, lang), error)
            };
            for (change, field, limit) in [
                ((|s| s.end_angle_deg = 9999999.0) as fn(&mut Study), "kinematics.end_angle", "360°"),
                (|s| s.stroke_limit_mm = Some(-1.0), "kinematics.stroke", " mm"),
            ] {
                let (why, error) = said(change);
                let why = why.unwrap_or_default();
                assert!(why.starts_with(lang.t(field)) && why.contains(limit) && why != error, "{lang:?}: {why:?}");
            }
            let (why, error) = said(|s| s.axle.body = bikecraft_core::kinematics::Body::Frame);
            assert_eq!(why, (lang == Lang::En).then_some(error), "{lang:?}");
        }
    }
}
