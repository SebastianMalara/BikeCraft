//! The door to Project's stay plan view (#269). Online, `build-web.sh` moves
//! every function whose path holds `chainstay_plan` into the second module, with
//! My parts ([`crate::forms::componenti::deferred`]), which loads on first use:
//! the build fails when an unguarded caller enters it, since a call before the
//! load would stop the app. `forms/diagram.rs` is the other guarded door. Natively it is always here.
//!
//! Keep `chainstay_plan` out of the names here and in their arguments' types.

use bikecraft_ui_kit::theme;
use egui::{pos2, vec2, Align2, CursorIcon, Rect, Sense, Stroke, StrokeKind, Ui};
use serde_json::Value;

use super::chainstay_plan;
use crate::app::BikeCraftApp;
use crate::forms::componenti::deferred::{self, Status};

/// The plan view, or a note while its code loads; after a failed download the
/// note has Try again, as My parts does.
#[inline(never)]
pub(super) fn show(app: &mut BikeCraftApp, ui: &Ui, work: Rect, fit_area: Rect, free: Rect, covered: &[Rect]) {
    let status = deferred::status_for(app.lang());
    if status == Status::Ready {
        return chainstay_plan::show(app, ui, work, fit_area, free, covered);
    }
    let failed = status == Status::Failed;
    let lang = app.lang();
    let text = lang.t(if failed { "plan.loadFailed" } else { "plan.loading" });
    let focus_retry = app.announcements.deferred(egui::Id::unique(("deferred-plan", app.doc().id)), failed, text) && failed;
    let t = &app.tokens;
    let (ink, bg) = (if failed { t.warning } else { t.drawing.frame }, t.drawing.bg);
    let painter = ui.painter().with_clip_rect(free);
    let galley = painter.layout(text.to_owned(), theme::font_semibold(13.0), ink, (free.width() - 60.0).clamp(1.0, 420.0));
    let retry = failed.then(|| painter.layout_no_wrap(lang.t("parts.retry").to_owned(), theme::font_semibold(13.0), t.text));
    let button = retry.as_ref().map_or(vec2(0.0, 0.0), |g| g.size() + vec2(28.0, 12.0));
    let size = vec2(galley.size().x.max(button.x), galley.size().y + if failed { button.y + 10.0 } else { 0.0 });
    let rect = Align2::CENTER_CENTER.anchor_size(free.center(), size + vec2(24.0, 16.0));
    painter.rect_filled(rect, 5.0, bg);
    let message = Rect::from_min_size(rect.min + vec2(12.0, 8.0), galley.size());
    painter.galley(message.min, galley, ink);
    let note = ui.interact(message, ui.unique_id().with("plan-loading"), Sense::hover());
    note.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    let Some(retry) = retry else { return };
    let pill = Align2::CENTER_TOP.anchor_size(pos2(rect.center().x, message.bottom() + 10.0), button);
    let response = ui.interact(pill, ui.unique_id().with("plan-retry"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, lang.t("parts.retry")));
    if focus_retry {
        response.request_focus();
    }
    let fill = if response.hovered() { t.accent_soft } else { bg };
    painter.rect(pill, 5.0, fill, Stroke::new(1.0, t.border), StrokeKind::Inside);
    if response.has_focus() {
        painter.rect_stroke(pill.expand(2.0), 6.0, Stroke::new(2.0, t.accent), StrokeKind::Outside);
    }
    painter.galley(pill.center() - retry.size() / 2.0, retry, t.text);
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if response.clicked() {
        deferred::retry_module();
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

pub(crate) fn stay_pending(app: &BikeCraftApp) -> bool {
    crate::forms::tubi::plan::session_pending(app)
}

pub(crate) fn end_stay(app: &mut BikeCraftApp) {
    crate::forms::tubi::plan::end_session(app);
}

pub(crate) fn stay_saved(app: &mut BikeCraftApp, doc: u64, revision: String) {
    if app.has_doc() && app.doc().id == doc {
        crate::forms::tubi::plan::saved(app, revision);
    }
}

pub(crate) fn discard_stay(app: &mut BikeCraftApp) -> bool {
    crate::forms::tubi::plan::discard(app)
}

pub(crate) fn discard_stay_and_close(app: &mut BikeCraftApp) {
    discard_stay(app);
    app.close_panel();
}

fn stay_wait(app: &mut BikeCraftApp) -> bool {
    deferred::status_for(app.lang());
    let message = app.lang().t("plan.loading").to_string();
    if let Some(panel) = app.panel_mut() {
        panel.error = Some(message);
    }
    false
}

#[inline(never)]
pub(crate) fn stay_action(app: &mut BikeCraftApp, key: &str) -> bool {
    if deferred::module_here() {
        chainstay_plan::action(app, key)
    } else {
        stay_wait(app)
    }
}

#[inline(never)]
pub(crate) fn apply_stay(app: &mut BikeCraftApp) -> bool {
    if !stay_pending(app) && app.panel().is_some_and(|p| p.stay_session.is_none()) {
        return true;
    }
    if deferred::module_here() {
        chainstay_plan::apply(app)
    } else {
        stay_wait(app)
    }
}

#[inline(never)]
pub(crate) fn preview_stay_numeric(app: &mut BikeCraftApp) -> bool {
    if deferred::module_here() {
        chainstay_plan::preview_numeric(app)
    } else {
        stay_wait(app)
    }
}
