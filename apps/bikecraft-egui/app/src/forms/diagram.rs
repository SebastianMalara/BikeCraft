//! The panel diagram every dimension panel shares (owner rule zero): an SVG whose lines
//! carry the key of the field they measure (`data-d="<key>"`), one letter per field, the
//! lit field's lines in the accent and its datum in a caption under the drawing.
//!
//! This is the door, which stays in the startup module and is all a panel calls ([`show`]).
//! Online, `build-web.sh` splits every function whose path holds `panel_diagram` (the
//! widget, `panel_diagram.rs`) out of the startup module, with My parts and the plan view:
//! the second module and the texts (`i18n/parts.<code>.json`, where `build.rs` puts every
//! `shell-diagram*.json` too) load on the first [`show`], a framed note stands in until
//! then, and a drawing added later costs the startup module nothing. Natively everything is
//! linked in. Only [`show`] may call the widget, and `panel_diagram` stays out of the names
//! here and of their argument types.
//!
//! The panel makes room for the drawing (`Request::params_drawing` lets it use the free
//! height), so the drawing and all its fields are in view together. Only a really short
//! window folds the drawing into a strip (a button with a chevron, and the letters as chips
//! under it); a failed download shows its note with Try again at any height, and opening the
//! panel again tries again.
//!
//! A diagram is named by an id and its texts live in a `shell-diagram*.json` table:
//! - `diagram.<id>.svg`: the drawing, with `data-d="<field key>"` on the lines of a field
//!   (a field may have several), `fill="none"` and the dimension ink `#657568` and
//!   the resting measurement `stroke-width` on the root, and no text;
//! - `diagram.<id>.marks`: where each letter sits, as fractions of the picture:
//!   `"<field key> <x> <y>;<field key> <x> <y>"`;
//! - `diagram.<id>.<field key>`: the field's datum, where it is measured from and to, per
//!   language. The svg and marks are the same in every language: key them under `"*"`.
//!   Primary's datum texts are startup ones (`shell-telaio.json`), see [`primary_caption`].
//!
//! The drawing needs no colour code: the lit key's elements get `data-drawing-annotations`,
//! which `preview::themed_svg` paints in the accent in both themes. The lit field is the
//! letter under the pointer, else the focused field. Values stay in the fields. A panel too
//! narrow for six separate 24 pt letters keeps them in a row of chips under the drawing.
//!
//! The door serves panel diagrams (Primary builds its own from `form_ui::primary_form`, the
//! worked example); a lettered form with `Form::diagram` calls the same [`show`] above its
//! scrolling fields and forwards each click to the corresponding row.

use bikecraft_ui_kit::theme::{self, size};
use bikecraft_ui_kit::{icons, widgets};
use egui::{CursorIcon, Id, Rect, Sense, Ui, pos2, vec2};

use super::componenti::deferred::{self, Status};
use super::{Ctx, Draft, Form, HeadsetMode, Outcome, panel_diagram};
use crate::app::BikeCraftApp;
use crate::i18n::Lang;
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) const CHIP_ROW: f32 = 28.0;
/// Below this panel width the letters leave the drawing for the chip row.
pub(super) const CHIPS_BELOW: f32 = 240.0;
/// The drawing is at least this high with its letters on it, and at least `MIN_NARROW` high
/// with them in the chip row; with less room than that and its caption it folds into a strip.
pub(super) const MIN_LETTERS: f32 = 134.0;
pub(super) const MIN_NARROW: f32 = 100.0;
/// A picture is never drawn lower than this.
pub(crate) const PICTURE_MIN: f32 = 24.0;
/// A chip's step along its row, and the strip button's height.
pub(super) const CHIP_STEP: f32 = 30.0;
const TOGGLE_HEIGHT: f32 = 32.0;
/// The space `form_svg` leaves under a picture.
pub(crate) const PICTURE_GAP: f32 = 6.0;

/// How a drawing among the fields is laid out: the one calculation of its chips, fold and
/// picture height. The place held while it loads and the renderer that paints it read it.
pub(super) struct Layout {
    pub chips: bool,
    pub columns: usize,
    /// A chip row's height: under the picture with `chips`, and always under a closed strip.
    rows: f32,
    /// The tallest caption's height.
    pub caption: f32,
    /// What the caption and the chip row take under the picture, spacing included.
    pub below: f32,
    /// Too little room beside the fields: a strip that opens.
    pub strip: bool,
    pub picture: f32,
}

impl Layout {
    pub(super) fn new(ui: &Ui, spec: &Spec, letters: usize, caption: f32, chips: bool, columns: usize) -> Self {
        let sp = ui.spacing().item_spacing.y;
        let floor = spec.min_height.unwrap_or(if chips { MIN_NARROW } else { MIN_LETTERS });
        let rows = CHIP_ROW * letters.div_ceil(columns) as f32;
        let below = caption + sp + 4.0 + if chips { rows + sp } else { 0.0 };
        let picture = (spec.room - below).max(floor).min(spec.height).min(ui.available_width() * spec.aspect).max(PICTURE_MIN);
        Layout { chips, columns, rows, caption, below, strip: spec.room < below + floor, picture }
    }

    /// What the whole of it moves the cursor by, outside a drawing column.
    fn taken(&self, ui: &Ui, open: bool) -> f32 {
        let sp = ui.spacing().item_spacing.y;
        let toggle = if self.strip { TOGGLE_HEIGHT + sp } else { 0.0 };
        if self.strip && !open {
            toggle + self.rows + sp
        } else {
            toggle + self.picture + sp + PICTURE_GAP + self.below
        }
    }
}

fn small_height(ui: &Ui, text: &str) -> f32 {
    ui.painter().layout(text.to_owned(), theme::font(size::FONT_SMALL), egui::Color32::WHITE, ui.available_width()).size().y
}

// Primary's drawing arrives late (the module, then its texts; either may fail and be
// retried). The rule: with the base language table there, none of that moves a field. Its
// captions are therefore start-up texts, so its `Layout` is known from the first frame. A
// change of language, or a base table arriving late at the first start, rewords the whole app
// and may reflow it once.
pub(super) fn primary_caption(lang: Lang, spec: &Spec, slot: Option<&Slot>) -> String {
    let Some(slot) = slot else { return lang.t("letter_hint").to_owned() };
    let datum = lang.t(&["diagram.primary.", slot.key].concat());
    if spec.frame && slot.framed { format!("{datum}\n{}", lang.t("diagram.primary.frame")) } else { datum.to_owned() }
}

pub(super) fn primary_layout(ui: &Ui, lang: Lang, spec: &Spec, slots: &[Slot]) -> Layout {
    let height = |slot| small_height(ui, &primary_caption(lang, spec, slot));
    let caption = slots.iter().map(|s| height(Some(s))).fold(height(None), f32::max);
    let width = ui.available_width();
    let columns = ((width / CHIP_STEP) as usize).max(1);
    Layout::new(ui, spec, slots.len(), caption, spec.chips || width < CHIPS_BELOW, columns)
}

/// Primary's Hide and Show: one id while the drawing is loading, failed or there, so a press
/// across the arrival counts and the keyboard stays on it.
pub(super) fn toggle_id() -> Id {
    Id::NULL.with("primary-diagram-toggle")
}

/// A note's box `margin` inside `rect`, painting nothing outside it whatever its length.
/// Returns what it took.
fn note_box(ui: &mut Ui, rect: Rect, margin: egui::Margin, add: impl FnOnce(&mut Ui)) -> Rect {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    child.shrink_clip_rect(rect);
    framed(&mut child, margin, add);
    child.min_rect()
}

/// Primary's drawing among its fields: [`show`], except that until it has loaded, a box of
/// exactly the room it will take holds the note. Retry comes first there, where a short
/// card needs the least scrolling to it. An open strip can be closed meanwhile; a closed
/// one's box is its Show.
pub(crate) fn show_primary(ui: &mut Ui, options: &usvg::Options<'_>, lang: Lang, spec: &Spec, slots: &[Slot]) -> Shown {
    let (status, offer) = arrival(ui, lang);
    if status == Status::Ready {
        return panel_diagram::show(ui, options, lang, spec, slots);
    }
    let layout = primary_layout(ui, lang, spec, slots);
    let t = theme::tokens(ui.ctx());
    let sp = ui.spacing().item_spacing.y;
    let closed = layout.strip && !spec.open;
    let failed = status == Status::Failed;
    let offer = failed && offer;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), layout.taken(ui, spec.open) - sp), Sense::hover());
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    let mut toggled = None;
    // Registered before the note, so that its Retry is on top.
    let show = closed.then(|| {
        let control = inside.interact(rect, toggle_id(), Sense::click());
        control.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, lang.t("diagram.show")));
        inside.ctx().accesskit_node_builder(control.id, |n| n.set_expanded(false));
        if control.clicked() {
            toggled = Some(true);
        }
        control
    });
    if layout.strip && !closed {
        if offer {
            inside.vertical_centered(|ui| retry(ui, lang));
        }
        if toggle_as(&mut inside, toggle_id(), lang.t("diagram.hide"), true).clicked() {
            toggled = Some(false);
        }
    }
    // The box is the whole of what is left, so it does not read as a hole. A closed strip's is
    // low: no margin above and below, for Retry and a note of two lines.
    let margin = egui::Margin::symmetric(NOTE_MARGIN, if closed { 0 } else { NOTE_MARGIN });
    let left = Rect::from_min_max(inside.cursor().min, rect.max);
    let height = left.height() - margin.sum().y - 2.0;
    let boxed = offer && (closed || !layout.strip);
    let took = note_box(&mut inside, left, margin, |ui| {
        ui.set_min_height(height);
        // The low box centres its note, clear of the border; a tall one keeps it at the top.
        if closed {
            let text = lang.t(if failed { "diagram.failed" } else { "diagram.loading" });
            let button = if boxed { sp + size::CONTROL_HEIGHT } else { 0.0 };
            ui.add_space(((height - small_height(ui, text) - button) / 2.0).max(0.0));
        }
        if boxed {
            retry(ui, lang);
        }
        note(ui, lang, status, false);
    });
    if let Some(control) = show {
        let at = Rect::from_center_size(pos2(rect.left() + 18.0, rect.top() + 14.0), vec2(16.0, 16.0));
        icons::paint(ui, at, "chevron-right", t.text);
        if control.has_focus() {
            focus_ring(ui, rect);
        }
        if control.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
    }
    debug_assert!(
        (took.bottom() - rect.bottom()).abs() <= 0.5,
        "the note's box {took:?} is not the drawing's place {rect:?}, strip {} open {}",
        layout.strip,
        spec.open
    );
    Shown { lit: None, clicked: None, caption: Id::NULL, focused_caption: None, toggled, stand_in: closed }
}

pub(super) fn special_ready(lang: Lang) -> bool {
    deferred::status_for(lang) == Status::Ready
}

#[inline(never)]
pub(super) fn special_result(draft: &Draft) -> Option<Result<Option<super::telaio::SpecialCandidate>, String>> {
    special_ready(draft.app.lang()).then(|| super::telaio::panel_diagram_special::result(draft))
}

#[inline(never)]
pub(super) fn special_delta(app: &BikeCraftApp, form: &Form, next: &Value) -> Option<super::telaio::SpecialDelta> {
    special_ready(app.lang()).then(|| super::telaio::panel_diagram_special::delta(app, form, next))
}

#[inline(never)]
pub(super) fn draw_special(app: &BikeCraftApp, ui: &mut Ui, delta: &super::telaio::SpecialDelta) -> bool {
    if !special_ready(app.lang()) {
        return false;
    }
    super::telaio::panel_diagram_special::draw(app, ui, delta);
    true
}

/// Localized `Nuova` heading for the row identified by the lazy stay editor.
/// Until its module and active-language text are ready, the ordinary B label stays.
#[inline(never)]
pub(crate) fn stay_heading(app: &BikeCraftApp, label: &str) -> Option<String> {
    if deferred::module_here() { crate::workspace::chainstay_plan::new_heading(app, label) } else { None }
}

/// An engine refusal in words (`panel_diagram/refusal.rs`); `None` while the module and
/// its texts are still on their way (the first ask starts the load).
#[inline(never)]
pub(crate) fn refusal(app: &BikeCraftApp, refusal: &bikecraft_core::Refusal, field: Option<&str>, form: Option<&super::Form>) -> Option<String> {
    match deferred::status_for(app.lang()) {
        Status::Ready => panel_diagram::refusal::localize(app, refusal, field, form),
        _ => None,
    }
}

/// Result of a deferred check diagram (`forms/panel_diagram/checks.rs`).
pub(crate) struct CheckShown {
    pub datum: Option<(usize, Id)>,
    pub focused_datum: Option<(usize, Id)>,
    pub clicked: Option<usize>,
}

/// One field of a diagram.
pub(crate) struct Slot<'a> {
    pub letter: char,
    /// The field's label, for the letter's accessible name.
    pub name: &'a str,
    /// The field's key: the `data-d` tag of its lines and its datum's key.
    pub key: &'a str,
    /// The field's input, which a letter focuses and whose focus lights the lines.
    pub field: Id,
    /// The field reads on the frame axes, not the ground, while the panel's reference is
    /// the frame: its caption then says so (`diagram.<id>.frame`).
    pub framed: bool,
    pub enabled: bool,
    /// True when any form row mapped to this slot holds focus (supports reused letters).
    pub focused: bool,
    /// True when the pointer is over any form row mapped to this slot.
    pub hovered: bool,
}

/// How a diagram is drawn.
pub(crate) struct Spec<'a> {
    pub id: &'a str,
    /// At most this high.
    pub height: f32,
    /// The height per point of available width.
    pub aspect: f32,
    /// Override the default minimum for a taller drawing.
    pub min_height: Option<f32>,
    /// Use a row of letters below the drawing, for example in a mobile sheet.
    pub chips: bool,
    /// Put every badge below the drawing, even on views that normally overlay them.
    pub badges_below: bool,
    /// What the form has left for the whole of it, caption and chip row included.
    pub room: f32,
    /// The panel reads its fields on the frame axes (see [`Slot::framed`]).
    pub frame: bool,
    /// A qualifier for all captions, such as the stay side being edited.
    pub context: Option<&'a str>,
    /// Current host and fraction for the Add Tube sketch.
    pub tube_ends: Option<[(&'a str, f32); 2]>,
    /// The hosts' names as the panel reads them, in the same order.
    pub tube_hosts: [&'a str; 2],
    /// The strip is open: only asked when `room` is too small for the drawing next to the
    /// fields. The form keeps it (across a reload too) and takes [`Shown::toggled`].
    pub open: bool,
    /// Optional live draft state (e.g., `"down_tube:end"` for cable guide diagrams).
    pub state: &'a str,
}

/// The library form uses record paths. Its fork measures use the same SVG keys as the mounted fork.
/// Beam study rows reuse letters across members, plates and connections.
pub(crate) fn field_key<'a>(id: &str, key: &'a str) -> &'a str {
    if id == "boss_access" && matches!(key, "b.x" | "b.y" | "b.z") {
        return "boss_dir";
    }
    if id == "acc_vertex" {
        return if key.ends_with("_0") { "vertex_x" } else { "vertex_z" };
    }
    if id == "wheels" {
        return match key {
            "front_bsd" | "rear_bsd" => "tire_bsd_mm",
            "front_tire_height" | "rear_tire_height" => "tire_height_mm",
            "rear_tire_width" => "tire_width_mm",
            _ => key,
        };
    }
    if id.starts_with("tube_profile") {
        if let Some((_, field)) = key.split_once('.') {
            return match field {
                "width_mm" => "width_mm",
                "height_mm" => "height_mm",
                "wall_mm" => "wall_mm",
                "corner_radius_mm" => "corner_radius_mm",
                "pos" => "station_pos",
                "fraction" => "bend_fraction",
                "offset_mm" => "bend_offset_mm",
                "radius_mm" => "bend_radius_mm",
                _ => key,
            };
        }
        return key;
    }
    if id == "cable_route" {
        if key.ends_with(".x") {
            return "route_x";
        }
        if key.ends_with(".y") {
            return "route_y";
        }
        if key.ends_with(".z") {
            return "route_z";
        }
        if key.ends_with(".channel") {
            return "route_channel";
        }
        return key;
    }
    if id.starts_with("beam") {
        return match key {
            "beam.head" => "beam_head",
            "beam.bb" => "beam_bb",
            "beam.od" => "beam_tube_od",
            "beam.wall" => "beam_tube_wall",
            "beam.seat" => "beam_seat",
            "beam.axle" => "beam_rear_datum",
            "beam.axle_od" => "beam_axle_od",
            "beam.axle_len" => "beam_axle_len",
            _ if key.starts_with("beam.member.") && key.ends_with(".od") => "beam_tube_od",
            _ if key.starts_with("beam.member.") && key.ends_with(".wall") => "beam_tube_wall",
            "beam.plate.left" => "beam_plates_left",
            "beam.plate.drive" => "beam_plates_drive",
            _ if key.starts_with("beam.conn.left.") => "beam_connections_left",
            _ if key.starts_with("beam.conn.drive.") => "beam_connections_drive",
            _ => key,
        };
    }
    match key.strip_prefix("rec.").unwrap_or(key) {
        "dimensions_mm.axle_to_crown" if id == "own_fork_axial" => "axial_span",
        "dimensions_mm.axle_to_crown" | "mine.direct" => "fork_length",
        "mine.axial" => "axial_span",
        "dimensions_mm.offset" => "fork_offset",
        "dimensions_mm.steerer_upper" => "steerer_diameter_mm",
        "dimensions_mm.hub_spacing" => "fork_hub_old_mm",
        "dimensions_mm.axle_diameter" => "fork_axle_diameter_mm",
        "dimensions_mm.crown_race_seat" => "crown_race_seat",
        "dimensions_mm.uncut_steerer" => "uncut_steerer",
        _ => key,
    }
}

/// What a diagram tells the form.
pub(crate) struct Shown {
    /// The slot whose lines are lit.
    pub lit: Option<usize>,
    /// The slot whose letter was clicked.
    pub clicked: Option<usize>,
    /// The caption, to describe the lit field's input by.
    pub caption: Id,
    /// When hover and focus diverge (or the diagram is folded), the focused slot and an
    /// off-screen caption node so the focused input keeps its own `aria-describedby`.
    pub focused_caption: Option<(usize, Id)>,
    /// The strip was toggled: the new state.
    pub toggled: Option<bool>,
    /// What stands there is a closed strip or a note, not the drawing: the panel is to stay
    /// as tall as it would be with the drawing, so it can open when there is room.
    pub stand_in: bool,
}

/// SC2-16 forms and edits stay behind the same lazy door as their strings and artwork.
#[inline(never)]
pub(crate) fn cockpit_headset(c: &Ctx, form: &mut Form) {
    if deferred::status_for(c.lang) == Status::Ready {
        panel_diagram::cockpit::headset_form(c, form);
    }
}

#[inline(never)]
pub(crate) fn cockpit_handlebar(c: &Ctx, form: &mut Form) {
    if deferred::status_for(c.lang) == Status::Ready {
        panel_diagram::cockpit::handlebar_form(c, form);
    }
}

#[inline(never)]
pub(crate) fn cockpit_wheels(c: &Ctx, form: &mut Form, side: &'static str) {
    if deferred::status_for(c.lang) == Status::Ready {
        panel_diagram::cockpit::wheels_form(c, form, side);
    }
}

#[inline(never)]
pub(crate) fn cockpit_apply_mounted(d: &Draft<'_>) -> Option<Outcome> {
    (deferred::status_for(d.app.lang()) == Status::Ready).then(|| panel_diagram::cockpit::apply_mounted(d))
}

#[inline(never)]
pub(crate) fn cockpit_apply_wheels(d: &Draft<'_>) -> Option<Outcome> {
    (deferred::status_for(d.app.lang()) == Status::Ready).then(|| panel_diagram::cockpit::apply_wheels(d))
}

/// The selector a refused headset Apply belongs to, so the error focuses and
/// announces it (MUST 7). None while the deferred module is not linked.
#[inline(never)]
pub(crate) fn cockpit_headset_error_field(d: &Draft<'_>, message: &str) -> Option<usize> {
    if deferred::module_here() { panel_diagram::cockpit::headset_error_field(d, message) } else { None }
}

#[inline(never)]
pub(crate) fn remember_cockpit_draft(app: &mut BikeCraftApp) {
    if deferred::module_here() {
        panel_diagram::cockpit::remember_cockpit_draft(app);
    }
}

/// The headset pickers' seen texts (D6); the body lives in the deferred module.
#[inline(never)]
pub(crate) fn seen_headset_draft(app: &mut BikeCraftApp) {
    if deferred::module_here() {
        panel_diagram::cockpit::seen_headset_draft(app);
    }
}

/// D6 touch tracking of the headset draft; the body lives in the deferred module.
#[inline(never)]
pub(crate) fn watch_headset_mode(app: &mut BikeCraftApp) {
    if deferred::module_here() {
        panel_diagram::cockpit::watch_headset_mode(app);
    }
}

/// The winning headset declaration mode (D6/D11); `None` while the deferred
/// module is not linked, when no picker exists to win.
#[inline(never)]
pub(crate) fn cockpit_headset_mode(app: &BikeCraftApp, form: &Form, draft: &[String], sel: &BTreeMap<String, String>) -> HeadsetMode {
    if deferred::module_here() { panel_diagram::cockpit::headset_mode(app, form, draft, sel) } else { HeadsetMode::None }
}

#[inline(never)]
pub(crate) fn restore_cockpit_draft(app: &mut BikeCraftApp) {
    if deferred::module_here() {
        panel_diagram::cockpit::restore_cockpit_draft(app);
    }
}

#[inline(never)]
pub(crate) fn clear_cockpit_draft(app: &mut BikeCraftApp) {
    if deferred::module_here() {
        panel_diagram::cockpit::clear_cockpit_draft(app);
    }
}

#[inline(never)]
pub(crate) fn clear_all_cockpit_drafts(app: &mut BikeCraftApp) {
    if deferred::module_here() {
        panel_diagram::cockpit::clear_all_cockpit_drafts(app);
    }
}

#[inline(never)]
pub(crate) fn return_to_pending_wheel_side(app: &mut BikeCraftApp) -> bool {
    deferred::module_here() && panel_diagram::cockpit::return_to_pending_wheel_side(app)
}

const NOTE_MARGIN: i8 = 8;

fn framed(ui: &mut Ui, margin: egui::Margin, add: impl FnOnce(&mut Ui)) {
    let t = theme::tokens(ui.ctx());
    egui::Frame::new()
        .fill(t.drawing.bg)
        .stroke(egui::Stroke::new(1.0, t.border))
        .corner_radius(egui::CornerRadius::same(size::RADIUS_MD))
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(add);
        });
}

/// The loading note, or the failure with Try again. A screen reader hears it (a polite status
/// while loading, an alert when it failed).
fn note(ui: &mut Ui, lang: Lang, status: Status, offer: bool) -> Option<egui::Response> {
    let t = theme::tokens(ui.ctx());
    let failed = status == Status::Failed;
    let text = lang.t(if failed { "diagram.failed" } else { "diagram.loading" });
    let label = ui.label(egui::RichText::new(text).size(size::FONT_SMALL).color(t.text_dim));
    ui.ctx().accesskit_node_builder(label.id, |n| {
        n.set_role(if failed { egui::Role::Alert } else { egui::Role::Status });
        n.set_label(text);
        n.set_live(if failed { egui::accesskit::Live::Assertive } else { egui::accesskit::Live::Polite });
        n.set_live_atomic();
    });
    if !(failed && offer) {
        return None;
    }
    Some(retry(ui, lang))
}

fn retry(ui: &mut Ui, lang: Lang) -> egui::Response {
    let response = widgets::button(ui, lang.t("diagram.retry"), widgets::Kind::Quiet, true);
    if response.clicked() {
        deferred::retry_module();
        ui.ctx().request_repaint();
    }
    response
}

/// [`note`], framed where the drawing will be.
pub(crate) fn waiting(ui: &mut Ui, lang: Lang, status: Status, offer: bool) -> Option<egui::Response> {
    let mut retry = None;
    framed(ui, egui::Margin::same(NOTE_MARGIN), |ui| retry = note(ui, lang, status, offer));
    retry
}

/// The strip's button: full width, bordered, with a chevron that points down while it is
/// open, and its state for a screen reader.
pub(crate) fn toggle(ui: &mut Ui, label: &str, open: bool) -> egui::Response {
    toggle_as(ui, ui.next_auto_id(), label, open)
}

pub(super) fn toggle_as(ui: &mut Ui, id: Id, label: &str, open: bool) -> egui::Response {
    let t = theme::tokens(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), TOGGLE_HEIGHT), Sense::hover());
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    ui.ctx().accesskit_node_builder(resp.id, |n| n.set_expanded(open));
    let fill = if resp.hovered() { t.hover } else { t.field };
    ui.painter().rect(
        rect,
        egui::CornerRadius::same(size::RADIUS_MD),
        fill,
        egui::Stroke::new(1.0, t.control_border),
        egui::StrokeKind::Inside,
    );
    icons::paint(
        ui,
        Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(16.0, 16.0)),
        if open { "chevron-down" } else { "chevron-right" },
        t.text,
    );
    let galley = ui.painter().layout_no_wrap(label.to_owned(), theme::font_medium(size::FONT_BUTTON), t.text);
    ui.painter().galley(pos2(rect.left() + 34.0, rect.center().y - galley.size().y / 2.0), galley, t.text);
    if resp.has_focus() {
        focus_ring(ui, rect);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

fn focus_ring(ui: &Ui, rect: Rect) {
    let t = theme::tokens(ui.ctx());
    ui.painter().rect_stroke(
        rect.expand(2.0),
        egui::CornerRadius::same(size::RADIUS_MD + 2),
        egui::Stroke::new(2.0, t.accent),
        egui::StrokeKind::Inside,
    );
}

/// Keep the draft-to-drawing formatting with the rest of the deferred artwork.
#[inline(never)]
pub(crate) fn drawing_state(app: &BikeCraftApp, id: &str, form: &Form, draft: &[String]) -> String {
    if deferred::status_for(app.lang()) == Status::Ready { panel_diagram::draft_state(app, id, form, draft) } else { String::new() }
}

/// Show the view picker only after the accessory diagrams and their labels are ready.
#[inline(never)]
pub(crate) fn select_accessory_view(ui: &mut Ui, lang: Lang, opened: u64, fields: &[super::Field], group: usize) -> usize {
    if deferred::status_for(lang) == Status::Ready {
        panel_diagram::accessories::select_view(ui, lang, opened, fields, group)
    } else {
        group
    }
}

/// The drawing's state this frame, and whether its note should offer Retry.
fn arrival(ui: &mut Ui, lang: Lang) -> (Status, bool) {
    let mut status = deferred::status_for(lang);
    // A panel opened again after a failed download tries again: the frames were not drawing it.
    let (seen, frame) = (Id::NULL.with("diagram-seen"), ui.ctx().cumulative_frame_nr());
    let last = ui.data(|d| d.get_temp::<u64>(seen)).unwrap_or_default();
    ui.data_mut(|d| d.insert_temp(seen, frame));
    if status == Status::Failed && frame > last + 1 {
        deferred::retry_module();
        status = deferred::status_for(lang);
        ui.ctx().request_repaint();
    }
    let part_retry = ui.data(|d| d.get_temp::<u64>(part_retry_id())).is_some_and(|at| at + 1 >= frame);
    (status, !part_retry)
}

fn ready(ui: &mut Ui, lang: Lang) -> Option<Status> {
    let (status, offer) = arrival(ui, lang);
    if status == Status::Ready {
        return None;
    }
    waiting(ui, lang, status, offer);
    Some(status)
}

/// The frame a panel last offered Retry for a part of itself.
pub(crate) fn part_retry_id() -> Id {
    Id::NULL.with("part-retry")
}

pub(crate) fn colour_well_id(key: &str) -> Id {
    Id::NULL.with(("color-sc2-well", key))
}

pub(crate) fn colour_active_id(opened: u64) -> Id {
    Id::NULL.with(("color-sc2-active", opened))
}

/// Announce the picker's loading or failure state through the persistent screen-reader
/// regions, and clear them when the picker leaves that state, so no stale message stays
/// exposed (post-check MUST 04). `region` is 1 for the polite status region, 2 for the
/// assertive alert region, 0 to clear whichever of the two this popup last used.
fn set_wait_announcement(app: &mut BikeCraftApp, ui: &Ui, opened: u64, region: u8, message: &str) {
    let id = Id::NULL.with(("color-sc2-wait-region", opened));
    let last = ui.data(|d| d.get_temp::<u8>(id)).unwrap_or(0);
    if region == last {
        return;
    }
    if last == 1 {
        app.announcements.status("");
    } else if last == 2 {
        app.announcements.alert("");
    }
    match region {
        1 => app.announcements.status(message),
        2 => app.announcements.alert(message),
        _ => {}
    }
    ui.data_mut(|d| d.insert_temp(id, region));
}

/// The only entry to the deferred colour controls. Merely opening Colori does not fetch.
#[inline(never)]
pub(crate) fn colour_popup(app: &mut BikeCraftApp, ui: &mut Ui, form: &Form, draft: &mut [String], opened: u64) {
    let active_id = colour_active_id(opened);
    let status_id = Id::NULL.with(("color-sc2-wait-status", opened));
    let Some(key) = ui.data(|d| d.get_temp::<String>(active_id)) else {
        set_wait_announcement(app, ui, opened, 0, "");
        ui.data_mut(|d| d.remove_temp::<u8>(status_id));
        return;
    };
    let well_id = colour_well_id(&key);
    let focus_id = well_id.with("focus");
    let status = deferred::status_for(app.lang());
    let mut close = false;
    if status == Status::Ready {
        set_wait_announcement(app, ui, opened, 0, "");
        ui.data_mut(|d| d.remove_temp::<u8>(status_id));
        close = panel_diagram::color_sc2::popup(app, ui, form, draft, opened, &key, focus_id);
    } else {
        // Loading and failure stay modal: the backdrop blocks the panel footer and the
        // canvas until the picker is ready, Escape or an outside tap closes only this
        // popup and returns focus to the well, and the centred note keeps Retry inside
        // the viewport (post-check MUSTs 03-04).
        let failed = status == Status::Failed;
        let message = app.lang().t(if failed { "diagram.failed" } else { "diagram.loading" }).to_owned();
        set_wait_announcement(app, ui, opened, if failed { 2 } else { 1 }, &message);
        // A renewed failure must refocus Retry even after the first one consumed the
        // one-shot flag, including when a retry fails again within a frame or two:
        // track the wait state across frames (post-check MUST 04).
        let last_status = ui.data(|d| d.get_temp::<u8>(status_id)).unwrap_or(0);
        let wait_id = Id::NULL.with(("color-sc2-wait", opened));
        let response = egui::Modal::new(wait_id).backdrop_color(app.tokens.modal_scrim()).show(ui.ctx(), |ui| {
            let retry = waiting(ui, app.lang(), status, true);
            // Expose the wait state as a named modal to assistive technology: the DOM
            // mirror then hides the background actions while it is up (MUST 03).
            if let Some(dialog) = ui.stack().iter().find(|s| s.kind() == Some(egui::UiKind::Modal)) {
                ui.ctx().accesskit_node_builder(dialog.unique_id, |n| {
                    n.set_modal();
                    n.set_label(message.as_str());
                });
            }
            let focus = ui.data(|d| d.get_temp::<bool>(focus_id)).unwrap_or(false);
            if failed && (focus || last_status != 2) {
                if let Some(retry) = retry {
                    retry.request_focus();
                    ui.data_mut(|d| d.insert_temp(focus_id, false));
                }
            }
        });
        ui.data_mut(|d| d.insert_temp(status_id, if failed { 2u8 } else { 1u8 }));
        if response.should_close() {
            close = true;
        }
    }
    if close {
        set_wait_announcement(app, ui, opened, 0, "");
        ui.data_mut(|d| {
            d.remove_temp::<String>(active_id);
            d.remove_temp::<bool>(focus_id);
            d.remove_temp::<u8>(status_id);
        });
        ui.memory_mut(|memory| memory.request_focus(well_id));
    }
}

/// True while the colour picker is open in a loading or failure state: the panel
/// footer and the form events must not commit or discard behind the wait modal
/// (post-check MUST 03).
pub(crate) fn colour_wait_active(app: &BikeCraftApp, ctx: &egui::Context, opened: u64) -> bool {
    app.panel().is_some_and(|p| p.cmd == "colours")
        && ctx.data(|d| d.get_temp::<String>(colour_active_id(opened))).is_some()
        && deferred::status_for(app.lang()) != Status::Ready
}

/// The diagram `spec.id` with a letter per slot and the lit field's datum under it (the
/// letter hint while none is lit). A closed strip or a note comes back with
/// [`Shown::stand_in`]; letters always point at something.
#[inline(never)]
pub(crate) fn show(ui: &mut Ui, options: &usvg::Options<'_>, lang: Lang, spec: &Spec, slots: &[Slot]) -> Shown {
    if ready(ui, lang).is_none() {
        return panel_diagram::show(ui, options, lang, spec, slots);
    }
    Shown { lit: None, clicked: None, caption: Id::NULL, focused_caption: None, toggled: None, stand_in: true }
}

#[inline(never)]
pub(crate) fn read_only_tandem(app: &BikeCraftApp, ui: &mut Ui, height: f32) -> Shown {
    let stand_in = ready(ui, app.lang()).is_some();
    if !stand_in {
        super::telaio::panel_diagram_special::tandem_schematic(app, ui, height);
    }
    Shown { lit: None, clicked: None, caption: Id::NULL, focused_caption: None, toggled: None, stand_in }
}

/// Keep Size Run’s editor out of startup along with its diagram assets.
#[inline(never)]
pub(crate) fn size_run_window(app: &mut BikeCraftApp, body: &mut Ui, ui: &mut Ui, foot: (Rect, Rect, Option<Rect>), inset: f32) {
    if ready(body, app.lang()).is_none() {
        panel_diagram::size_run::window(app, body, ui, foot, inset);
    }
}

#[inline(never)]
pub(crate) fn size_run_guide(ui: &mut Ui, options: &usvg::Options<'_>, lang: Lang, id: &str, fields: &[(&str, &str, Id)]) {
    if ready(ui, lang).is_none() {
        panel_diagram::size_run::guide(ui, options, lang, id, fields);
    }
}

/// Deferred door for all `check_*` Verifiche diagrams (tabs, deterministic slot routing,
/// and rendering live inside `panel_diagram::checks`, costing startup WASM zero bytes).
#[inline(never)]
pub(crate) fn show_check(
    app: &mut BikeCraftApp,
    ui: &mut Ui,
    form: &Form,
    draft: &[String],
    opened: u64,
    body_h: f32,
    chips: bool,
) -> CheckShown {
    let at = ui.cursor().top();
    let Some(status) = ready(ui, app.lang()) else {
        if form.diagram == Some("drive_compat") {
            return panel_diagram::show_drive_compat(app, ui, form, draft, opened, body_h, chips);
        }
        return panel_diagram::show_check(app, ui, form, draft, opened, body_h, chips);
    };
    let failed = status == Status::Failed;
    let msg = app.lang().t(if failed { "diagram.failed" } else { "diagram.loading" });
    app.announcements.deferred(Id::NULL.with("diagram-wait"), failed, msg);
    if !chips {
        let missing = ((body_h - 138.0).clamp(72.0, 180.0) + 44.0 - (ui.cursor().top() - at)).max(0.0);
        ui.data_mut(|d| d.insert_temp(Id::NULL.with("panel-extra"), missing));
    }
    CheckShown { datum: None, focused_datum: None, clicked: None }
}

/// Deferred stacked check-table renderer (`panel_diagram::checks::stacked_table`).
/// Checks `module_here()` without triggering a fetch so collapsed phone sheets never download WASM early.
#[inline(never)]
pub(crate) fn stacked_table(ui: &mut Ui, cmd: &str, key: &str, form: &Form, columns: &[String], rows: &[Vec<String>]) -> bool {
    if deferred::module_here() {
        panel_diagram::stacked_table(ui, cmd, key, form, columns, rows);
        return true;
    }
    false
}

fn show_modal(ctx: &egui::Context, id: Id, body: &mut dyn FnMut(&mut Ui)) -> (bool, Rect) {
    let modal = egui::Modal::new(id).show(ctx, |ui| body(ui));
    (modal.should_close(), modal.response.rect)
}

/// Study tabs use the same deferred text and module as the drawing.
#[inline(never)]
pub(crate) fn study_tabs(ui: &mut Ui, lang: Lang, active: &str, fields: &[super::Field]) -> Option<(&'static str, usize)> {
    if deferred::status_for(lang) == Status::Ready { panel_diagram::studies::tabs(ui, lang, active, fields) } else { None }
}

#[inline(never)]
pub(crate) fn study_error(lang: Lang, form: &super::Form, error: &str) -> String {
    if error == lang.t("tandem.study.help") {
        error.to_owned()
    } else if deferred::status_for(lang) == Status::Ready {
        panel_diagram::studies::error(lang, form, error)
    } else {
        lang.t("special.failure").to_owned()
    }
}

/// Keep the results row in the form while the drawing module loads. Its formatting uses the regular language table.
#[inline(never)]
pub(super) fn study_readings(ctx: &Ctx, study: super::studi::Study, result: &Value) -> Vec<Vec<String>> {
    if deferred::module_here() { panel_diagram::studies::readings(ctx, study, result) } else { Vec::new() }
}

#[inline(never)]
pub(super) fn study_numbers_line(ctx: &Ctx, study: super::studi::Study, fields: &[super::Field]) -> Option<super::Field> {
    if deferred::module_here() { panel_diagram::studies::numbers_line(ctx, study, fields) } else { None }
}

#[inline(never)]
pub(super) fn study_other_numbers(ctx: &Ctx, study: super::studi::Study, fields: &[super::Field]) -> Vec<(usize, String)> {
    if deferred::module_here() { panel_diagram::studies::other_numbers(ctx, study, fields) } else { Vec::new() }
}

#[inline(never)]
pub(crate) fn study_focused_row(ui: &Ui, fields: &[super::Field], opened: u64) -> Option<usize> {
    if deferred::module_here() { panel_diagram::studies::focused_row(ui, fields, opened) } else { None }
}

/// Lazy door for the import-review modal (`.bcad`, BikeGeoCalc, CSV controls, row list,
/// and Rule Zero multi-view diagrams). Stays completely unloaded during cold start and
/// fetches the deferred module on demand when an import review opens.
#[inline(never)]
pub(crate) fn import_review(app: &mut BikeCraftApp, ui: &mut Ui) {
    if app.import_review.is_none() {
        return;
    }
    let lang = app.lang();
    let status = deferred::status_for(lang);
    if status == Status::Ready {
        panel_diagram::import_review(app, ui);
        return;
    }
    let ctx = ui.ctx().clone();
    let actions = [(lang.t("cancel"), widgets::Kind::Quiet, true)];
    let (clicked, rect) = crate::chrome::show_dialog(&ctx, "import-review", 480.0, &actions, None, &mut |ui| {
        crate::chrome::modal_title(ui, lang.t("import").trim_end_matches('…'));
        ui.add_space(6.0);
        waiting(ui, lang, status, true);
    });
    app.probe.overlays.push(rect);
    if clicked.is_some() {
        app.import_review = None;
    }
}

#[inline(never)]
pub(crate) fn power_range(lang: Lang, units: crate::settings::Units, state: &str, lower: f64, upper: f64) -> String {
    let status = deferred::status_for(lang);
    if status == Status::Ready && lang.has("diagram.pu.range") {
        panel_diagram::power_unit::range(lang, units, state, lower, upper)
    } else {
        lang.t(if status == Status::Loading { "diagram.loading" } else { "diagram.failed" }).to_owned()
    }
}

/// Saved motor envelopes load only for a project that contains their row.
#[inline(never)]
pub(crate) fn power_unit_canvas(
    app: &mut BikeCraftApp,
    ui: &Ui,
    painter: &egui::Painter,
    uncovered: Rect,
    project: &dyn Fn([f32; 2]) -> egui::Pos2,
) -> Vec<Rect> {
    app.probe.power_unit.clear();
    app.probe.power_unit_legend = None;
    if super::studi::saved_power(&app.doc().document).is_none() {
        return Vec::new();
    }
    let lang = app.lang();
    let status = deferred::status_for(lang);
    if status == Status::Ready && lang.has("diagram.pu.motorLegend") {
        return panel_diagram::power_unit::canvas(app, ui, painter, uncovered, project);
    }
    let status = if status == Status::Ready { Status::Failed } else { status };
    // The open motor panel carries the shared retry for this load state; the canvas
    // keeps its own only while no panel covers it, so one actionable Riprova shows.
    if app.panel_shown() && app.panel().is_some_and(|p| p.cmd == "power_unit") {
        return Vec::new();
    }
    let width = (uncovered.width() - 16.0).clamp(80.0, 320.0);
    let area = egui::Area::new(Id::NULL.with(("power-unit-status", app.doc().id)))
        .order(egui::Order::Middle)
        .fixed_pos(uncovered.min + vec2(8.0, 8.0))
        .show(ui.ctx(), |ui| {
            ui.set_width(width);
            waiting(ui, lang, status, true);
        });
    vec![area.response.rect]
}

// The form and its preview can use the same second module as the sketch.
#[inline(never)]
pub(super) fn add_tube(c: &Ctx) -> Form {
    if deferred::status_for(c.lang) == Status::Ready {
        panel_diagram::add_tube::form(c)
    } else {
        let read_only = super::telaio::fixed_tube_marker(&c.app.doc().document).is_some();
        Form { diagram: (!read_only).then_some("add_tube"), read_only, ..Form::default() }
    }
}

#[inline(never)]
pub(super) fn apply_add_tube(d: &Draft) -> Outcome {
    if deferred::status_for(d.app.lang()) == Status::Ready {
        panel_diagram::add_tube::apply(d)
    } else {
        Err(d.app.lang().t("extraTube.refused").into())
    }
}

#[inline(never)]
pub(super) fn tube_history(d: &Draft, next: &Value) -> String {
    // The form's successful Apply has already checked that the module is here.
    panel_diagram::add_tube::history(d, next)
}

#[inline(never)]
pub(crate) fn tube_preview(app: &BikeCraftApp, ctx: &egui::Context) -> Option<([[f32; 2]; 2], f32)> {
    if app.panel_shown() && app.panel().is_some_and(|p| p.cmd == "add_tube") && deferred::module_here() {
        panel_diagram::add_tube::preview(app, ctx)
    } else {
        None
    }
}

/// Defer the feature editors and vent report along with their illustrations.
#[inline(never)]
pub(super) fn frame_report(c: &Ctx, vents: bool) -> Form {
    let status = deferred::module_status();
    if status == Status::Ready {
        return if vents { super::features::panel_diagram_vents(c) } else { super::features::panel_diagram_features(c) };
    }
    let mut form = Form { window: !vents, read_only: true, ..Form::default() };
    deferred::waiting_form(&mut form, status, c.t("diagram.loading"), c.t("diagram.failed"), c.t("parts.retry"));
    form
}

#[inline(never)]
pub(crate) fn frame_group(app: &BikeCraftApp, ui: &mut Ui, form: &Form, opened: u64) -> Option<(usize, &'static str)> {
    if deferred::status_for(app.lang()) == Status::Ready {
        Some(panel_diagram::frame::group(app, ui, form, opened))
    } else {
        let root = form.diagram?;
        Some(if root == "frame_sleeves" { (1, "frame_sleeve_upper") } else { (0, root) })
    }
}

/// Deferred miter wrap zoom lightbox (`panel_diagram::tubes::show_miter_zoom_body`).
/// Shares `show_modal` with `import_review` so it adds zero duplicate `Modal::show` code or exports.
#[inline(never)]
pub(crate) fn show_miter_zoom(app: &mut BikeCraftApp, ui: &mut Ui) {
    if deferred::status_for(app.lang()) != Status::Ready {
        return;
    }
    let Some(svg) = super::officina::miter_preview_svg(app) else {
        if let Some(p) = app.panel_mut() {
            p.sel.remove("preview_zoom");
        }
        return;
    };
    let ctx = ui.ctx().clone();
    let screen = ctx.content_rect();
    let mut act = 1u8;
    let (closed, _) = show_modal(&ctx, Id::NULL.with("mzz"), &mut |ui| {
        act = panel_diagram::tubes::show_miter_zoom_body(app, ui, &svg, screen);
    });
    if closed {
        act = 3;
    }
    if act == 2 {
        app.form_action("download");
    } else if act == 3 {
        if let Some(p) = app.panel_mut() {
            p.sel.remove("preview_zoom");
            p.sel.insert("z_ret".into(), String::new());
        }
        ctx.request_repaint();
    }
}

/// Deferred steering clearance/bend-radius plot (`panel_diagram::tubes::show_steering_plot`).
#[inline(never)]
pub(crate) fn show_steering_plot(app: &BikeCraftApp, ui: &mut Ui) -> bool {
    if deferred::status_for(app.lang()) == Status::Ready {
        panel_diagram::tubes::show_steering_plot(app, ui);
        true
    } else {
        false
    }
}

/// Deferred SC2-6/SC2-7 form decoration (miter zoom/pack-first & routing segmented tabs/buttons/plot).
#[inline(never)]
pub(crate) fn tubes_decorate(app: &BikeCraftApp, mode: &str, f: &mut Form) {
    if deferred::status_for(app.lang()) == Status::Ready {
        let base = app.staged_panel().then(|| app.doc().history.document());
        panel_diagram::tubes::decorate(app, mode, base, f);
    }
}

/// Deferred SC2-7 routing actions (`add_steering_route`, `go_to_route`, `add_bottle_mount`, `edit_bottles`).
#[inline(never)]
pub(crate) fn tubes_routing_action(app: &mut BikeCraftApp, key: &str) -> Option<Outcome> {
    if deferred::status_for(app.lang()) != Status::Ready {
        return None;
    }
    let default_mount = (key == "add_bottle_mount").then(|| super::componenti::default_accessory("bottles", "", &app.doc().document));
    let (out, open_bottle) = panel_diagram::tubes::routing_action(app, key, default_mount);
    if let Some(mount_id) = open_bottle {
        app.open_bottles_from_routing(mount_id);
        return Some(Ok(None));
    }
    out
}

#[cfg(not(target_family = "wasm"))]
pub fn miter_angle_deg(scene: &Value, joint: &str) -> Option<f64> {
    panel_diagram::tubes::joint_angle_deg(scene, joint)
}

#[cfg(not(target_family = "wasm"))]
pub fn miter_quarter_words(lang: Lang) -> [String; 5] {
    panel_diagram::tubes::quarter_words(lang)
}

#[cfg(not(target_family = "wasm"))]
pub fn miter_quarter_words_for_joint(lang: Lang, scene: &Value, joint: &str) -> [String; 5] {
    panel_diagram::tubes::quarter_words_for_joint(lang, scene, joint)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// [`Layout`] is what Primary's loading note, its failure and the loaded renderer take.
    #[test]
    fn the_room_held_is_the_room_the_renderer_takes() {
        let mut app = None;
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let out = seen.clone();
        let mut h = egui_kittest::Harness::new_ui(move |ui| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Default::default(), false));
            ui.ctx().options_mut(|o| o.warn_on_id_clash = false);
            out.borrow_mut().clear();
            for lang in Lang::ALL {
                for (width, room) in [(180.0, 0.0), (180.0, 900.0), (249.0, 0.0), (249.0, 190.0), (249.0, 900.0), (571.0, 900.0)] {
                    for (frame, open) in [(false, false), (false, true), (true, false), (true, true)] {
                        let slots: Vec<Slot> = crate::app::PRIMARY
                            .iter()
                            .map(|f| Slot {
                                letter: f.letter.chars().next().unwrap(),
                                name: f.label(lang),
                                key: f.key,
                                field: Id::NULL.with(f.key),
                                framed: crate::engine::REFERENCE_FIELDS.contains(&f.key),
                                enabled: true,
                                focused: false,
                                hovered: false,
                            })
                            .collect();
                        let spec = Spec {
                            id: "primary",
                            height: 150.0,
                            aspect: 0.55,
                            min_height: None,
                            chips: false,
                            badges_below: false,
                            room,
                            frame,
                            context: None,
                            tube_ends: None,
                            tube_hosts: [""; 2],
                            open,
                            state: "",
                        };
                        let at = format!("{} {width} wide, room {room}, frame {frame}, open {open}", lang.code());
                        ui.push_id(at.clone(), |ui| {
                            ui.set_width(width);
                            let held = primary_layout(ui, lang, &spec, &slots).taken(ui, open);
                            for status in [Status::Loading, Status::Failed, Status::Ready] {
                                deferred::TEXTS.set(status);
                                ui.push_id(format!("{status:?}"), |ui| {
                                    let top = ui.cursor().top();
                                    show_primary(ui, app.engine.svg_options(), lang, &spec, &slots);
                                    let took = ui.cursor().top() - top;
                                    if (took - held).abs() > 0.5 {
                                        out.borrow_mut().push(format!("{at}, {status:?}: held {held}, takes {took}"));
                                    }
                                });
                            }
                        });
                    }
                }
            }
        });
        h.run_steps(3);
        assert!(seen.borrow().is_empty(), "{} cases:\n{}", seen.borrow().len(), seen.borrow().join("\n"));
    }

    /// A note longer than its box is cut off there, in the narrowest panel.
    #[test]
    fn an_overlong_note_is_painted_inside_its_box() {
        let placed = std::rc::Rc::new(std::cell::Cell::new(Rect::NOTHING));
        let out = placed.clone();
        // The app installs the fonts.
        let mut app = None;
        let mut h = egui_kittest::Harness::new_ui(move |ui| {
            app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Default::default(), false));
            ui.set_width(180.0);
            let (rect, _) = ui.allocate_exact_size(vec2(180.0, 64.0), Sense::hover());
            out.set(rect);
            note_box(ui, rect, egui::Margin::symmetric(NOTE_MARGIN, 0), |ui| {
                ui.label("overlong ".repeat(200));
            });
        });
        h.run_steps(2);
        let rect = placed.get();
        let clips: Vec<Rect> = h
            .output()
            .shapes
            .iter()
            .filter(|s| matches!(&s.shape, egui::Shape::Text(text) if text.galley.text().contains("overlong")))
            .map(|s| s.clip_rect)
            .collect();
        assert!(!clips.is_empty(), "the note was not painted");
        assert!(clips.iter().all(|c| rect.expand(0.5).contains_rect(*c)), "{clips:?} outside {rect:?}");
    }

    #[test]
    fn fixed_tubes_have_no_diagram_to_load() {
        let mut app = BikeCraftApp::new(&egui::Context::default(), Default::default(), false);
        let configuration: Value = serde_json::from_str(include_str!("../../../../../examples/tandem-two-station-study.json")).unwrap();
        let marker = app.engine.operation("project.special_frame.apply", json!({
            "family": "tandem", "variant": "diamond", "configuration": configuration,
        })).unwrap();
        let road = app.engine.new_project("road", "en").unwrap();
        assert!(app.load(road, None, "opened", true));
        app.open_command("add_tube");
        deferred::MODULE.set(Status::Loading);
        let ordinary = app.form().unwrap();
        deferred::MODULE.set(Status::Ready);
        assert_eq!(ordinary.diagram, Some("add_tube"));

        app.close_panel();
        assert!(app.load(marker, None, "opened", true));
        app.open_command("add_tube");
        deferred::MODULE.set(Status::Loading);
        let cold = app.form().unwrap();
        deferred::MODULE.set(Status::Ready);
        assert!(cold.read_only);
        assert!(cold.diagram.is_none());
        assert!(!app.form().unwrap().notes.is_empty());
    }
}
