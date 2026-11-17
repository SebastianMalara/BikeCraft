//! Project metadata uses the same core geometry edit and history as Studio.
use crate::area::{Area, Cx, Panel, Request};
use eframe::egui;
use serde_json::json;

#[derive(Default)]
pub struct Metadata {
    draft: String,
    observed: String,
    error: String,
    open: bool,
}

impl Metadata {
    fn rename(&mut self, cx: &mut Cx) {
        let name = self.draft.trim();
        if name.is_empty() {
            self.error = cx.t("project.nameRequired");
            return;
        }
        match cx.project.apply(json!({"name":name}), Some("project.name")) {
            Ok(()) => {
                self.observed = cx.project.name().into();
                self.error.clear();
            }
            Err(error) => self.error = error,
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let name = cx.project.name();
        if self.observed != name {
            self.draft = name.into();
            self.observed = name.into();
            self.error.clear();
        }
        let label = ui.label(cx.t("project.name"));
        let response = ui.text_edit_singleline(&mut self.draft).labelled_by(label.id);
        if response.changed() {
            self.rename(cx);
        }
        if response.lost_focus() {
            cx.project.end_gesture();
        }
        if !self.error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.error);
        }
    }
}
impl Area for Metadata {
    fn id(&self) -> &'static str {
        "project-name"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Project]
    }
    fn panel(&mut self, _panel: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        self.editor(ui, cx);
    }
    fn handle(&mut self, request: &Request, _cx: &mut Cx) -> bool {
        if matches!(request, Request::Open(id) if id == self.id()) {
            self.open = true;
            true
        } else {
            false
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        let mut open = true;
        egui::Window::new(cx.t("project.name"))
            .id(egui::Id::new(self.id()))
            .open(&mut open)
            .show(cx.egui, |ui| self.editor(ui, cx));
        self.open = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_validate_trim_group_undo_and_round_trip_through_core() {
        let mut h = super::super::test_support::Harness::without_host();
        let mut area = Metadata { draft: " Native ".into(), ..Default::default() };
        h.cx(|cx| area.rename(cx));
        assert_eq!(h.project.name(), "Native");
        area.draft = "Native bicycle".into();
        h.cx(|cx| area.rename(cx));
        h.project.end_gesture();
        h.project.undo().unwrap();
        assert_ne!(h.project.name(), "Native");
        h.project.redo().unwrap();
        assert_eq!(h.project.name(), "Native bicycle");
        let document = h.project.document().clone();
        area.draft = "   ".into();
        h.cx(|cx| area.rename(cx));
        assert_eq!(h.project.document(), &document);
        assert!(!area.error.is_empty());
        let mut reopened = crate::project::road();
        reopened.replace(document, None).unwrap();
        assert_eq!(reopened.name(), "Native bicycle");
    }
}
