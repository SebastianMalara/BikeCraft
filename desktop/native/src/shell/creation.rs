//! Studio's named New dialog; candidates are prepared before the unsaved-project guard.
use super::*;
use serde_json::{json, Value};
#[derive(Default)]
pub(super) struct Creation {
    pub open: bool,
    pub name: String,
    pub preset: String,
    pub error: String,
    focus: bool,
}
impl Creation {
    pub fn show(&mut self, tr: &I18n, preset: &str) {
        *self = Self {
            open: true,
            name: tr.t("project.newDefault"),
            preset: preset.into(),
            focus: true,
            ..Default::default()
        };
    }
    pub fn candidate(&self, project: &Project, tr: &I18n) -> Result<Value, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(tr.t("project.nameRequired"));
        }
        let mut doc = project
            .query("project.new", json!({"preset":if self.preset=="longtail"{"road"}else{&self.preset},"name":name}))?
            ["document"]
            .take();
        if self.preset == "longtail" {
            doc = project.query(
                "project.special_frame.apply",
                json!({"document":doc,"family":"longtail","variant":"diamond"}),
            )?["document"]
                .take();
            doc =
                project.query("project.geometry", json!({"document":doc,"changes":{"name":name}}))?["document"].take();
        }
        Ok(doc)
    }
}
impl Shell {
    pub(super) fn new_dialog(&mut self, context: &egui::Context) {
        if !self.workbench.creation.open {
            return;
        }
        let mut open = true;
        let mut create = false;
        let mut wizard = false;
        egui::Window::new(self.tr.t("project.newTitle"))
            .id(egui::Id::new("new-project"))
            .collapsible(false)
            .default_width(460.)
            .open(&mut open)
            .show(context, |ui| {
                let c = &mut self.workbench.creation;
                ui.label(self.tr.t("project.name"));
                let response = ui.text_edit_singleline(&mut c.name);
                if c.focus {
                    response.request_focus();
                    c.focus = false;
                }
                ui.label(self.tr.t("project.initialGeometry"));
                egui::ComboBox::from_id_salt("new-preset")
                    .selected_text(self.tr.t(&format!("preset.{}", c.preset)))
                    .show_ui(ui, |ui| {
                        for (id, _) in &self.presets {
                            ui.selectable_value(&mut c.preset, id.clone(), self.tr.t(&format!("preset.{id}")));
                        }
                        if !self.presets.iter().any(|(id, _)| id == "longtail") {
                            ui.selectable_value(&mut c.preset, "longtail".into(), self.tr.t("preset.longtail"));
                        }
                    });
                ui.weak(self.tr.t(&if c.preset == "longtail" {
                    "bikeWizard.use.longtailHint".into()
                } else {
                    format!("preset.{}Help", c.preset)
                }));
                if self.project.is_modified() {
                    ui.label(self.tr.t("project.discardNotice"));
                }
                if !c.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &c.error);
                }
                ui.horizontal(|ui| {
                    if ui.button(self.tr.t("common.cancel")).clicked() {
                        c.open = false;
                    }
                    wizard = ui.button(self.tr.t("wizard.start")).clicked();
                    create = ui
                        .button(self.tr.t(if self.project.is_modified() {
                            "project.discardCreate"
                        } else {
                            "project.create"
                        }))
                        .clicked();
                });
                create |= response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            });
        self.workbench.creation.open &= open && !context.input(|i| i.key_pressed(Key::Escape));
        if wizard {
            self.workbench.creation.open = false;
            self.dispatch(Request::Open("project-wizard".into()), context);
        }
        if create {
            match self.workbench.creation.candidate(&self.project, &self.tr) {
                Ok(document) => {
                    self.workbench.creation.open = false;
                    self.request(Pending::New { document }, context);
                }
                Err(error) => {
                    self.workbench.creation.error = error;
                    self.workbench.creation.focus = true;
                }
            }
        }
    }
}
