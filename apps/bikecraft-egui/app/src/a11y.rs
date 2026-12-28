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
    previous_error: String,
    previous_button_error: String,
    previous_status: String,
    /// The refusal last put in the alert region, so that answering it empties it.
    refusal: String,
    /// The non-error reason last put in the status region, so that clearing it empties only itself.
    reason_status: String,
    milestone: Option<usize>,
    /// Since when a general refusal has been waiting for its rule's own sentence.
    held: Option<f64>,
    deferred: Vec<(Id, bool)>,
    deferred_seen: Vec<Id>,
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
        self.deferred_seen.push(id);
        if self.deferred.contains(&(id, failed)) {
            return false;
        }
        self.deferred.retain(|entry| entry.0 != id);
        self.deferred.push((id, failed));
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
        self.previous_error.clear();
    }

    /// A sentence already spoken was written again, in another language: it is
    /// the same refusal and is not spoken twice.
    pub fn reworded(&mut self, old: &str, new: &str) {
        if self.previous_error == old {
            new.clone_into(&mut self.previous_error);
        }
    }
}

pub fn update(app: &mut BikeCraftApp, ctx: &Context) {
    let lang = app.lang();
    let mut live = std::mem::take(&mut app.announcements);
    let panel = app.panel();
    live.deferred.retain(|entry| live.deferred_seen.contains(&entry.0));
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
    let btn_error = app.import_review.as_ref().and_then(|r| r.button_error.as_deref()).unwrap_or("");
    let err_changed = error != live.previous_error;
    let btn_changed = btn_error != live.previous_button_error;
    if err_changed {
        error.clone_into(&mut live.previous_error);
    }
    if btn_changed {
        btn_error.clone_into(&mut live.previous_button_error);
    }
    match (err_changed && !error.is_empty(), btn_changed && !btn_error.is_empty()) {
        (true, false) => {
            live.alert(error);
            error.clone_into(&mut live.refusal);
        }
        (false, true) => {
            live.alert(btn_error);
            btn_error.clone_into(&mut live.refusal);
        }
        (true, true) => {
            let both = format!("{error} — {btn_error}");
            live.alert(&both);
            live.refusal = both;
        }
        (false, false) => {}
    }
    // Do not leave an answered refusal for a screen reader to find, however it
    // was answered: a new attempt forgets what was said before clearing it.
    if error.is_empty() && btn_error.is_empty() && !live.refusal.is_empty() {
        if live.alert.trim_end_matches('\u{200b}') == live.refusal {
            live.alert.clear();
        }
        live.refusal.clear();
    }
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
}
