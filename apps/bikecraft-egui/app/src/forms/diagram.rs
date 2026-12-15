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
//! A diagram is named by an id and its texts live in a `shell-diagram*.json` table:
//! - `diagram.<id>.svg`: the drawing, with `data-d="<field key>"` on the lines of a field
//!   (a field may have several), `fill="none"` and the dimension ink `#657568` and
//!   `stroke-width="1.3"` on the root, and no text;
//! - `diagram.<id>.marks`: where each letter sits, as fractions of the picture:
//!   `"<field key> <x> <y>;<field key> <x> <y>"`;
//! - `diagram.<id>.<field key>`: the field's datum, where it is measured from and to, per
//!   language. The svg and marks are the same in every language: key them under `"*"`.
//!
//! The drawing needs no colour code: the lit key's elements get `data-drawing-annotations`,
//! which `preview::themed_svg` paints in the accent in both themes. The lit field is the
//! letter under the pointer, else the focused field. Values stay in the fields. A panel too
//! narrow for six separate 24 pt letters keeps them in a row of chips under the drawing.
//!
//! A form field kind that shows a diagram is not here, because a variant nobody builds still
//! costs startup bytes: the first panel after Primary adds it, to `Kind` in `forms/mod.rs`
//! (`Drawing { id: &'static str, height: f32 }`) and, in `form_ui.rs`'s field match:
//! `Kind::Drawing { id, height } => { build a Slot per lettered field (letter, label, key, and
//! field: Id::NULL.with(("form-field", &f.key))); if let Some(k) = diagram::show(ui,
//! app.engine.svg_options(), lang, id, *height, room, &slots).and_then(|s| s.clicked) {
//! focus_next_frame(app, ui, lettered[k]) } }`, plus `height + 22.0 + 10.0 + 64.0` in
//! `form_height`. Primary (`form_ui::primary_form`) is the worked example.

use bikecraft_ui_kit::theme::{self, size};
use bikecraft_ui_kit::widgets;
use egui::{vec2, CornerRadius, Id, Sense, Stroke, StrokeKind, Ui};

use super::componenti::deferred::{self, Status};
use super::panel_diagram;
use crate::i18n::Lang;

/// With less room than this the note that the drawing is loading is not drawn: the fields win.
pub(crate) const MIN_ROOM: f32 = 104.0;

/// One field of a diagram.
pub(crate) struct Slot<'a> {
    pub letter: char,
    /// The field's label, for the letter's accessible name.
    pub name: &'a str,
    /// The field's key: the `data-d` tag of its lines and its datum's key.
    pub key: &'a str,
    /// The field's input, which a letter focuses and whose focus lights the lines.
    pub field: Id,
}

/// What a drawing that is there tells the form. `Some` from [`show`] means the form has a
/// drawing, a folded strip or a loading note (its letters point at something); a strip or a
/// note has nothing lit or clicked.
pub(crate) struct Shown {
    /// The slot whose lines are lit.
    pub lit: Option<usize>,
    /// The slot whose letter was clicked.
    pub clicked: Option<usize>,
    /// The caption, to describe the lit field's input by.
    pub caption: Id,
}

impl Shown {
    pub(crate) fn bare() -> Shown {
        Shown { lit: None, clicked: None, caption: Id::NULL }
    }
}

/// A framed note where the drawing will be: that it is loading, or that it failed, with a
/// way to try again.
fn waiting(ui: &mut Ui, lang: Lang, status: Status, height: f32) {
    let t = theme::tokens(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(size::RADIUS_MD), t.drawing.bg, Stroke::new(1.0, t.border), StrokeKind::Inside);
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(8.0)).layout(egui::Layout::top_down(egui::Align::Center)));
    let failed = status == Status::Failed;
    inner.label(
        egui::RichText::new(lang.t(if failed { "diagram.failed" } else { "diagram.loading" })).size(size::FONT_SMALL).color(t.text_dim),
    );
    if failed && widgets::button(&mut inner, lang.t("diagram.retry"), widgets::Kind::Quiet, true).clicked() {
        deferred::retry_module();
        ui.ctx().request_repaint();
    }
    ui.add_space(6.0);
}

/// The diagram `id` with a letter per slot and the lit field's datum under it (the letter
/// hint while none is lit), at most `height` high, and as high as `room` leaves after its
/// caption (and chip row); `None` only when nothing is there at all (too little room for even the strip or the loading
/// note); a strip or a note comes back as [`Shown::bare`]. `room` is what
/// the form has left for the whole of it.
#[inline(never)]
pub(crate) fn show(
    ui: &mut Ui,
    options: &usvg::Options<'_>,
    lang: Lang,
    id: &str,
    height: f32,
    room: f32,
    slots: &[Slot],
) -> Option<Shown> {
    let status = deferred::status_for(lang);
    if status == Status::Ready {
        return panel_diagram::show(ui, options, lang, id, height, room, slots);
    }
    if room >= MIN_ROOM {
        waiting(ui, lang, status, room.min(height).min(ui.available_width() * 0.55));
        return Some(Shown::bare());
    }
    None
}
