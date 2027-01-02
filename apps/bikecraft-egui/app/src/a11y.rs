//! Accessibility shared by native adapters and the Online DOM mirror.
use egui::accesskit::{Live, Role};
use egui::{Context, Id, Ui};

use crate::app::{mac, BikeCraftApp, ToastKind};

pub fn bounds(r: egui::Rect) -> egui::accesskit::Rect {
    egui::accesskit::Rect::new(r.left().into(), r.top().into(), r.right().into(), r.bottom().into())
}

pub fn heading(ui: &Ui, response: &egui::Response, title: &str) {
    let id = response.id;
    let ctx = ui.ctx();
    if ctx
        .accesskit_node_builder(id, |n| {
            // Painted headers use hover-only responses, which have no default bounds.
            n.set_bounds(bounds(response.rect));
            n.set_role(Role::Heading);
            n.set_level(2);
            n.set_label(title);
        })
        .is_none()
    {
        return;
    }
    // Modal wraps its content in a frame and an extra click scope. Name
    // the existing dialog rather than nesting a second one inside it.
    if let Some(dialog) = ui.stack().iter().find(|s| s.kind() == Some(egui::UiKind::Modal)) {
        ctx.accesskit_node_builder(dialog.unique_id, |n| {
            n.set_modal();
            n.push_labelled_by(id.accesskit_id());
        });
    }
}

pub fn choice(combo: egui::InnerResponse<Option<()>>, label: Id) {
    let response = combo.response.labelled_by(label);
    response.ctx.accesskit_node_builder(response.id, |n| n.set_expanded(combo.inner.is_some()));
}

pub use bikecraft_ui_kit::widgets::list_row as option;

#[derive(Default)]
pub(crate) struct Announcements {
    status: String,
    alert: String,
    previous_errors: Vec<String>,
    previous_status: String,
    /// The refusal sentences last put in the alert region, so losing any empties it.
    refusal: Vec<String>,
    /// The non-error reason last put in the status region, so that clearing it empties only itself.
    reason_status: String,
    milestone: Option<usize>,
    /// Since when a general refusal has been waiting for its rule's own sentence.
    held: Option<f64>,
    /// Each waiting panel's state and the line it last said, so the line can
    /// leave the region when the panel does.
    deferred: Vec<(Id, bool, String)>,
    deferred_seen: Vec<(Id, bool)>,
    pub toast: bool,
}

fn announce(region: &mut String, message: &str) {
    // Change the accessible name even on consecutive identical failures.
    if region == message {
        region.push('\u{200b}');
    } else {
        message.clone_into(region);
    }
}

impl Announcements {
    pub fn status(&mut self, message: &str) {
        announce(&mut self.status, message);
    }

    pub fn alert(&mut self, message: &str) {
        announce(&mut self.alert, message);
    }

    /// Announce only when a visible deferred view changes state.
    pub fn deferred(&mut self, id: Id, failed: bool, message: &str) -> bool {
        self.deferred_seen.push((id, failed));
        if self.deferred.iter().rev().find(|e| e.0 == id).is_some_and(|e| e.1 == failed) {
            return false;
        }
        self.deferred.push((id, failed, message.to_owned()));
        if failed {
            self.alert(message);
        } else {
            self.status(message);
        }
        true
    }

    #[cfg(test)]
    pub(crate) fn heard(&self) -> &str {
        &self.alert
    }

    pub fn retry(&mut self) {
        self.previous_errors.clear();
    }

    /// A sentence already spoken was written again, in another language: it is
    /// the same refusal and is not spoken twice.
    pub fn reworded(&mut self, old: &str, new: &str) {
        for e in &mut self.previous_errors {
            if e == old {
                new.clone_into(e);
            }
        }
    }
}

pub fn update(app: &mut BikeCraftApp, ctx: &Context) {
    let lang = app.lang();
    let mut live = std::mem::take(&mut app.announcements);
    let panel = app.panel();
    // A wait line belongs to the panel that said it: drop the panels that
    // rendered no wait line this frame and take their lines back out of the
    // regions, unless another message has since replaced them. Clearing writes
    // nothing, so it is not announced.
    let mut i = 0;
    while i < live.deferred.len() {
        if live.deferred_seen.contains(&(live.deferred[i].0, live.deferred[i].1)) {
            i += 1;
            continue;
        }
        let e = live.deferred.remove(i);
        let region = if e.1 { &mut live.alert } else { &mut live.status };
        if region.trim_end_matches('\u{200b}') == e.2.as_str() {
            region.clear();
        }
    }
    live.deferred_seen.clear();
    let (error, status) = if let Some(w) = &app.templates {
        (w.error.as_ref().or(w.save_error.as_ref()), Some(&w.status))
    } else if let Some(w) = &app.share {
        (w.error.as_ref(), Some(&w.status))
    } else if let Some(w) = &app.archive {
        (w.error.as_ref(), Some(&w.status))
    } else if let Some(review) = &app.import_review {
        (review.result.as_ref().err().or(review.solve_error.as_ref()), review.reason_status.as_ref())
    } else {
        (panel.and_then(|p| p.error.as_ref().or_else(|| p.drive.as_ref()?.error.as_ref())), panel.and_then(|p| p.sel.get("pack_status")))
    };
    let mut error = error.map_or("", String::as_str);
    // While the module loads, the general sentence is shown but not yet spoken: its
    // rule's own is on the way, and two alerts in a row help nobody.
    let file = app.import_review.as_ref().is_some_and(|r| r.wording_due());
    if file || panel.is_some_and(|p| p.wording_due()) && error == lang.t("refusal.fallback") {
        let now = ctx.input(|i| i.time);
        let left = 3.0 - (now - *live.held.get_or_insert(now));
        if left > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
            error = "";
        }
    } else {
        live.held = None;
    }
    let status = status.map_or("", String::as_str);
    let mut now = Vec::new();
    for s in [error, app.import_review.as_ref().and_then(|r| r.button_error.as_deref()).unwrap_or("")] {
        if !s.is_empty() && !now.contains(&s) {
            now.push(s);
        }
    }
    let fresh: Vec<&str> = now.iter().copied().filter(|s| !live.previous_errors.iter().any(|p| p == s)).collect();
    if !fresh.is_empty() {
        live.alert(&fresh.join(" — "));
        live.refusal = fresh.into_iter().map(str::to_owned).collect();
    } else if !live.refusal.is_empty() && live.refusal.iter().any(|r| !now.contains(&r.as_str())) {
        // Do not leave an answered refusal for a screen reader to find, however it
        // was answered: a new attempt forgets what was said before clearing it.
        if live.alert.trim_end_matches('\u{200b}') == live.refusal.join(" — ") {
            live.alert.clear();
        }
        live.refusal.clear();
    }
    live.previous_errors = now.into_iter().map(str::to_owned).collect();
    let reason_active = app.import_review.as_ref().and_then(|r| r.reason_status.as_deref());
    if status != live.previous_status {
        status.clone_into(&mut live.previous_status);
        if !status.is_empty() {
            live.status(status);
            if reason_active == Some(status) {
                status.clone_into(&mut live.reason_status);
            } else {
                live.reason_status.clear();
            }
        }
    }
    if reason_active.is_none() && !live.reason_status.is_empty() {
        if live.status.trim_end_matches('\u{200b}') == live.reason_status {
            live.status.clear();
        }
        live.reason_status.clear();
    }
    if let Some((done, total)) = crate::forms::officina::pack_progress(app) {
        let milestone = done * 4 / total.max(1);
        if live.milestone != Some(milestone) {
            live.milestone = Some(milestone);
            live.status(&lang.f("miter.pack.preparing", &[("done", &done.to_string()), ("total", &total.to_string())]));
        }
    } else {
        live.milestone = None;
    }
    if std::mem::take(&mut live.toast) {
        if let Some(t) = app.toasts.last() {
            if t.kind == ToastKind::Error {
                live.alert(&t.text);
            } else if t.undo.is_some() {
                let shortcut = if mac(ctx) { "Command+Z" } else { "Ctrl+Z" };
                live.status(&format!("{} {}: {shortcut}", t.text, lang.t(t.undo_label.unwrap_or("undo"))));
            } else {
                live.status(&t.text);
            }
        }
    }

    for (role, level, text) in [(Role::Status, Live::Polite, &live.status), (Role::Alert, Live::Assertive, &live.alert)] {
        ctx.accesskit_node_builder(Id::NULL.with(("announcement", role)), |n| {
            n.set_role(role);
            n.set_live(level);
            n.set_live_atomic();
            n.set_label(text.as_str());
        });
    }
    app.announcements = live;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn deferred_status_announces_transitions_once_and_retries() {
        let mut live = Announcements::default();
        let id = Id::unique("deferred-test");
        assert!(live.deferred(id, false, "Loading"));
        assert_eq!(live.status, "Loading");
        assert!(!live.deferred(id, false, "Loading"));
        assert!(live.deferred(id, true, "Failed"));
        assert_eq!(live.alert, "Failed");
        assert!(!live.deferred(id, true, "Failed"));
        assert!(live.deferred(id, false, "Loading"));
        assert!(live.deferred(id, true, "Failed"));
        assert_ne!(live.alert, "Failed");
    }

    /// A frame: what the panel rendered, then the frame's own update.
    fn frame(app: &mut BikeCraftApp, id: Id, failed: bool, message: &str) {
        app.announcements.deferred(id, failed, message);
        update(app, &egui::Context::default());
    }

    fn app() -> BikeCraftApp {
        BikeCraftApp::new(&egui::Context::default(), Settings::default(), false)
    }

    #[test]
    fn a_ready_panel_takes_its_wait_line_out_of_the_region() {
        let mut app = app();
        let id = Id::unique("deferred-test");
        frame(&mut app, id, false, "Loading");
        assert_eq!(app.announcements.status, "Loading");
        // The panel is ready: it renders no wait line, and the frame ends.
        update(&mut app, &egui::Context::default());
        assert_eq!(app.announcements.status, "", "the region keeps a status that is no longer true");
    }

    #[test]
    fn a_closed_panel_takes_its_wait_line_out_of_the_region() {
        let mut app = app();
        let id = Id::unique("deferred-test");
        frame(&mut app, id, false, "Loading");
        // The panel closes while still loading: no wait line is rendered.
        update(&mut app, &egui::Context::default());
        assert_eq!(app.announcements.status, "", "the region keeps a status that is no longer true");
    }

    #[test]
    fn a_failed_panel_replaces_its_loading_line_and_keeps_the_failure_while_shown() {
        let mut app = app();
        let id = Id::unique("deferred-test");
        frame(&mut app, id, false, "Loading");
        frame(&mut app, id, true, "Failed");
        assert_eq!(app.announcements.status, "", "the loading line stays after the failure");
        assert_eq!(app.announcements.alert, "Failed");
        // Still failed: the alert stays while the panel shows it.
        frame(&mut app, id, true, "Failed");
        assert_eq!(app.announcements.alert, "Failed");
        // The panel closes: the failure leaves too.
        update(&mut app, &egui::Context::default());
        assert_eq!(app.announcements.alert, "", "the region keeps a failure that is no longer on screen");
    }

    #[test]
    fn a_retried_panel_says_loading_again_and_drops_the_failure() {
        let mut app = app();
        let id = Id::unique("deferred-test");
        frame(&mut app, id, true, "Failed");
        frame(&mut app, id, false, "Loading");
        assert_eq!(app.announcements.alert, "", "the failure stays after the retry");
        assert_eq!(app.announcements.status, "Loading");
    }

    #[test]
    fn a_reworded_wait_line_still_leaves_when_the_panel_does() {
        let mut app = app();
        let id = Id::unique("deferred-test");
        frame(&mut app, id, false, "Loading");
        // A language change: the same state in new words.
        app.announcements.deferred(id, false, "Caricamento");
        update(&mut app, &egui::Context::default());
        // The panel still owns its line: closing clears the region.
        update(&mut app, &egui::Context::default());
        assert_eq!(app.announcements.status, "");
    }

    #[test]
    fn an_unrelated_message_is_not_discarded_when_the_panel_leaves() {
        let mut app = app();
        let id = Id::unique("deferred-test");
        frame(&mut app, id, false, "Loading");
        // A toast says its own word while the panel still waits.
        app.announcements.status("Saved");
        frame(&mut app, id, false, "Loading");
        assert_eq!(app.announcements.status, "Saved", "the panel overwrote the toast's word");
        // The panel closes: the toast's word stays, it belongs to no panel.
        update(&mut app, &egui::Context::default());
        assert_eq!(app.announcements.status, "Saved");
    }

    #[test]
    fn two_panels_one_after_the_other_each_take_their_own_line() {
        let mut app = app();
        let a = Id::unique("deferred-a");
        let b = Id::unique("deferred-b");
        frame(&mut app, a, false, "Loading A");
        update(&mut app, &egui::Context::default());
        assert_eq!(app.announcements.status, "", "the first panel's line stays");
        frame(&mut app, b, false, "Loading B");
        assert_eq!(app.announcements.status, "Loading B");
        update(&mut app, &egui::Context::default());
        assert_eq!(app.announcements.status, "", "the second panel's line stays");
    }
}
