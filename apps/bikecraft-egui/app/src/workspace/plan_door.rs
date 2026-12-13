//! The door to Project's chainstay plan view (#269). Online, `build-web.sh` moves
//! every function whose path holds `chainstay_plan` into the second module, with
//! My parts ([`crate::forms::componenti::deferred`]), which loads on first use:
//! the build fails when anything but the functions here calls into it, since a
//! call before the load would stop the app. Natively it is always here.
//!
//! Keep `chainstay_plan` out of the names here and in their arguments' types.

use bikecraft_ui_kit::theme;
use egui::{vec2, Align2, CursorIcon, Rect, Sense, Ui};
use serde_json::Value;

use super::chainstay_plan;
use crate::app::BikeCraftApp;
use crate::forms::componenti::deferred::{self, Status};

/// The plan view, or a note while its code loads (click it to try again after a failure).
#[inline(never)]
pub(super) fn show(app: &mut BikeCraftApp, ui: &Ui, work: Rect, fit_area: Rect, free: Rect, covered: &[Rect]) {
    let status = deferred::module_status();
    if status == Status::Ready {
        return chainstay_plan::show(app, ui, work, fit_area, free, covered);
    }
    let failed = status == Status::Failed;
    let text = app.lang().t(if failed { "plan.loadFailed" } else { "plan.loading" });
    let (ink, bg) = (if failed { app.tokens.warning } else { app.tokens.drawing.frame }, app.tokens.drawing.bg);
    let painter = ui.painter().with_clip_rect(free);
    let galley = painter.layout(text.to_owned(), theme::font_semibold(13.0), ink, (free.width() - 60.0).clamp(1.0, 420.0));
    let rect = Align2::CENTER_CENTER.anchor_size(free.center(), galley.size() + vec2(24.0, 16.0));
    painter.rect_filled(rect, 5.0, bg);
    painter.galley(rect.min + vec2(12.0, 8.0), galley, ink);
    let sense = if failed { Sense::click() } else { Sense::hover() };
    let note = ui.interact(rect, ui.unique_id().with("plan-loading"), sense);
    let role = if failed { egui::Role::Button } else { egui::Role::Label };
    note.widget_info(|| egui::WidgetInfo::labeled(role, true, text));
    if failed {
        if note.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if note.clicked() {
            deferred::retry_module();
        }
    }
}

/// Record a finished bend drag. A plan drag starts only in the loaded view.
#[inline(never)]
pub(super) fn commit(app: &mut BikeCraftApp, document: Value, id: &str, from: f64) {
    if deferred::module_here() {
        chainstay_plan::commit(app, document, id, from);
    }
}

/// Forget the arrow-key nudges of a bend (on save). There are none before the view has loaded.
#[inline(never)]
pub(crate) fn clear_nudges(ctx: &egui::Context) {
    if deferred::module_here() {
        chainstay_plan::clear_nudges(ctx);
    }
}
