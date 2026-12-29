//! The door to Project's stay plan view (#269). Online, `build-web.sh` moves
//! every function whose path holds `chainstay_plan` into the second module, with
//! My parts ([`crate::forms::componenti::deferred`]), which loads on first use:
//! the build fails when an unguarded caller enters it, since a call before the
//! load would stop the app. `forms/diagram.rs` is the other guarded door. Natively it is always here.
//!
//! Keep `chainstay_plan` out of the names here and in their arguments' types.

use bikecraft_ui_kit::theme;
use egui::{Align2, CursorIcon, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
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

/// Draw the plan's readings in the stay panel even when the canvas uses badges.
#[inline(never)]
pub(crate) fn panel_clearances(app: &BikeCraftApp, ui: &mut Ui, family: &str) {
    let lang = app.lang();
    let status = deferred::status_for(lang);
    let (text, ink): (std::borrow::Cow<'_, str>, _) = match status {
        Status::Ready => {
            if chainstay_plan::panel_clearances(app, ui, family) {
                return;
            }
            (format!("⚠ {}", lang.t("plan.na")).into(), app.tokens.warning)
        }
        Status::Loading => (lang.t("plan.loading").into(), app.tokens.text_dim),
        Status::Failed => (lang.t("plan.loadFailed").into(), app.tokens.warning),
    };
    let tyre = lang.t("rear.target.tyre");
    let small = |text: &str, ink| egui::Label::new(egui::RichText::new(text).size(theme::size::FONT_SMALL).color(ink)).wrap();
    let note = ui.add(small(&text, ink));
    ui.add(small(&format!("H · {tyre}"), app.tokens.text_dim));
    if family == "chain" {
        ui.add(small(&format!("I · {}", lang.t("plan.ring")), app.tokens.text_dim));
    }
    if status == Status::Failed {
        let retry = bikecraft_ui_kit::widgets::wide_button(ui, lang.t("parts.retry"), true);
        ui.ctx().accesskit_node_builder(retry.id, |node| node.push_described_by(note.id.accesskit_id()));
        if retry.clicked() {
            deferred::retry_module();
            ui.ctx().request_repaint();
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

pub(crate) fn stay_pending(app: &BikeCraftApp) -> bool {
    crate::forms::tubi::plan::session_pending(app)
}

pub(crate) fn end_stay(app: &mut BikeCraftApp) {
    crate::forms::tubi::plan::end_session(app);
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
    if deferred::module_here() { chainstay_plan::action(app, key) } else { stay_wait(app) }
}

#[inline(never)]
pub(crate) fn apply_stay(app: &mut BikeCraftApp) -> bool {
    if !stay_pending(app) && app.panel().is_some_and(|p| p.stay_session.is_none()) {
        return true;
    }
    if deferred::module_here() { chainstay_plan::apply(app) } else { stay_wait(app) }
}

#[inline(never)]
pub(crate) fn preview_stay_numeric(app: &mut BikeCraftApp) -> bool {
    if deferred::module_here() { chainstay_plan::preview_numeric(app) } else { stay_wait(app) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{i18n::Lang, settings::Settings};
    use egui_kittest::{Harness, kittest::Queryable};

    #[test]
    fn stay_panel_clearances_colour_each_reading() {
        let mut h = Harness::builder().with_size(vec2(255.0, 130.0)).build_ui_state(
            |ui, app: &mut Option<BikeCraftApp>| {
                let app = app.get_or_insert_with(|| {
                    let mut app = BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false);
                    let doc = serde_json::from_str(include_str!("../../../../../tests/fixtures/rear_clearance_assumed_29.json")).unwrap();
                    assert!(app.load(doc, None, "test", false));
                    app.open_command("chainstays");
                    app.form_action("add_bend");
                    let form = app.form().unwrap();
                    let i = form.fields.iter().position(|f| f.key == "bend:0:offset_y_mm").unwrap();
                    app.panel_mut().unwrap().draft[i] = "19,5".into();
                    assert!(app.apply_panel());
                    app
                });
                panel_clearances(app, ui, "chain");
            },
            None,
        );
        h.run_steps(3);
        let tokens = h.state().as_ref().unwrap().tokens;
        for (prefix, ink) in [("⚠ H · ", tokens.warning), ("I · ", tokens.text_dim)] {
            let painted = h.output().shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().starts_with(prefix) => Some(t),
                _ => None,
            }).unwrap_or_else(|| panic!("missing clearance row {prefix}"));
            assert!(!painted.galley.text().contains(if prefix.starts_with('I') { "H · " } else { "I · " }));
            let color = painted.override_text_color.unwrap_or(painted.galley.job.sections[0].format.color);
            let color = if color == egui::Color32::PLACEHOLDER { painted.fallback_color } else { color };
            assert_eq!(color, ink);
        }
    }

    #[test]
    fn stay_panel_clearances_retry_the_module_or_texts_and_keep_the_badge_names() {
        let lang = Lang::En;
        let mut h = Harness::builder().with_size(vec2(220.0, 250.0)).build_ui_state(
            move |ui, app: &mut Option<BikeCraftApp>| {
                let app = app.get_or_insert_with(|| {
                    let mut app = BikeCraftApp::new(ui.ctx(), Settings { lang, ..Settings::default() }, false);
                    app.new_from_starter("road");
                    app
                });
                panel_clearances(app, ui, "chain");
            },
            None,
        );
        let painted = |h: &Harness<'_, Option<BikeCraftApp>>, key: &str| {
            h.output().shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().contains(lang.t(key))))
        };
        for (module, texts, next_module, next_texts) in [
            (Status::Failed, Status::Ready, Status::Loading, Status::Ready),
            (Status::Ready, Status::Failed, Status::Ready, Status::Loading),
        ] {
            deferred::MODULE.set(module);
            deferred::TEXTS.set(texts);
            h.run_steps(3);
            assert!(painted(&h, "plan.loadFailed") && painted(&h, "rear.target.tyre") && painted(&h, "plan.ring"));
            let retries = deferred::RETRIES.get();
            h.get_by_role_and_label(egui::Role::Button, lang.t("parts.retry")).click();
            h.run_steps(3);
            assert_eq!(deferred::RETRIES.get(), retries + 1);
            deferred::MODULE.set(next_module);
            deferred::TEXTS.set(next_texts);
            h.run_steps(3);
            assert!(painted(&h, "plan.loading") && painted(&h, "rear.target.tyre") && painted(&h, "plan.ring"));
            assert!(h.query_by_role_and_label(egui::Role::Button, lang.t("parts.retry")).is_none());
            deferred::MODULE.set(Status::Ready);
            deferred::TEXTS.set(Status::Ready);
        }
        let app = h.state_mut().as_mut().unwrap();
        app.doc_mut().document = Value::Null;
        app.generation += 1;
        h.run_steps(3);
        assert!(painted(&h, "plan.na") && painted(&h, "rear.target.tyre") && painted(&h, "plan.ring"));
    }
}
