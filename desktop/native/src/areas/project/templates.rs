//! Typed reusable snapshots; model changes use the core's single undoable operation.
use crate::area::{Area, Cx, Panel, Request};
use eframe::egui;
use serde_json::{json, Value};
const KINDS: &[&str] =
    &["project", "geometry", "components", "dimensions", "notes", "appearance", "rider", "visibility", "sheet"];
#[derive(Default)]
pub struct Templates {
    open: bool,
    kind: String,
    candidate: Option<Value>,
    error: String,
}
fn title(kind: &str) -> String {
    if kind == "appearance" {
        "appearance.title".into()
    } else {
        format!("template.kind.{kind}")
    }
}
fn read(bytes: &[u8]) -> Result<Value, &'static str> {
    if bytes.len() > 1_000_000 {
        return Err("template.tooLarge");
    }
    let mut value = super::files::parse_json(bytes).map_err(|_| "template.invalidJson")?;
    if !value.is_object()
        || value["template_version"].as_f64() != Some(1.)
        || !value["kind"].as_str().is_some_and(|k| KINDS.contains(&k))
        || value.get("data").is_none()
        || (value["kind"] == "sheet" && value.as_object().unwrap().len() != 3)
    {
        return Err("template.invalid");
    }
    value["template_version"] = json!(1);
    Ok(value)
}
impl Templates {
    fn show(&mut self, cx: &Cx) {
        self.open = true;
        self.candidate = None;
        self.error.clear();
        if self.kind.is_empty()
            || (!cx.project.document()["assembly_version"].is_number()
                && matches!(self.kind.as_str(), "components" | "rider"))
        {
            self.kind = "project".into();
        }
    }
    fn allowed(cx: &Cx) -> bool {
        super::capabilities::ordinary_cad(cx.project.document())
    }
    fn extract(&self, cx: &Cx) -> Result<Value, String> {
        if !Self::allowed(cx) {
            return Err(cx.t("special.catalog.active"));
        }
        if matches!(self.kind.as_str(), "sheet" | "visibility") {
            let data = super::handoff::view_settings(cx.egui, &self.kind).ok_or_else(|| cx.t("desktop.notYet"))?;
            Ok(json!({"template_version":1,"kind":self.kind,"data":data}))
        } else {
            cx.project
                .query("project.template.extract", json!({"document":cx.project.document(),"kind":self.kind}))
                .map(|v| v["template"].clone())
        }
    }
    fn apply(&mut self, cx: &mut Cx) {
        if !Self::allowed(cx) {
            self.error = cx.t("special.catalog.active");
            return;
        }
        let Some(template) = self.candidate.clone() else {
            return;
        };
        let kind = template["kind"].as_str().unwrap_or_default();
        if matches!(kind, "sheet" | "visibility") {
            if super::handoff::view_settings(cx.egui, kind).is_none() {
                self.error = cx.t("desktop.notYet");
                return;
            }
            super::handoff::offer_view_template(
                cx.egui,
                super::handoff::ViewTemplate { kind: kind.into(), data: template["data"].clone() },
            );
            cx.request(Request::Open(if kind == "sheet" { "sheet".into() } else { "drawing-parts".into() }));
            self.open = false;
        } else {
            match cx.project.edit("project.template.apply", json!({"template":template}), None) {
                Ok(()) => {
                    self.open = false;
                    cx.notify(cx.t("template.applied"));
                }
                Err(error) => {
                    self.candidate = None;
                    self.error = error;
                }
            }
        }
    }
    fn form(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        if !Self::allowed(cx) {
            ui.label(cx.t("special.catalog.active"));
            return;
        }
        ui.label(cx.t("template.help"));
        if ui.button(cx.t("template.open")).clicked() {
            if let Some(path) = super::files::open_json(cx) {
                self.candidate = None;
                self.error.clear();
                match super::files::read_limited(&path, 1_000_000)
                    .map_err(|_| "template.tooLarge")
                    .and_then(|b| read(&b))
                {
                    Ok(candidate) => self.candidate = Some(candidate),
                    Err(key) => self.error = cx.t(key),
                }
            }
        }
        if let Some(template) = &self.candidate {
            let kind = template["kind"].as_str().unwrap_or_default();
            ui.label(format!(
                "{}. {}",
                cx.t(&title(kind)),
                cx.t(&if kind == "rider" && template["data"].is_null() {
                    "template.removeRider".into()
                } else {
                    format!("template.description.{kind}")
                })
            ));
        }
        egui::CollapsingHeader::new(cx.t("template.create")).default_open(super::remote::proof("templates")).show(
            ui,
            |ui| {
                ui.label(cx.t("template.kind"));
                egui::ComboBox::from_id_salt("template-kind").selected_text(cx.t(&title(&self.kind))).show_ui(
                    ui,
                    |ui| {
                        for kind in KINDS {
                            let available = !(matches!(*kind, "components" | "rider")
                                && cx.project.document()["assembly_version"].is_null())
                                && (!matches!(*kind, "sheet" | "visibility")
                                    || super::handoff::view_settings(cx.egui, kind).is_some());
                            ui.add_enabled_ui(available, |ui| {
                                ui.selectable_value(&mut self.kind, (*kind).into(), cx.t(&title(kind)));
                            });
                        }
                    },
                );
                ui.weak(cx.t(&format!("template.description.{}", self.kind)));
                if ui.button(cx.t("template.download")).clicked() {
                    match self.extract(cx) {
                        Ok(template) => {
                            if let Err(error) = super::files::save_json(
                                cx,
                                &template,
                                &format!("bikecraft-{}.template.json", self.kind),
                            ) {
                                self.error = error;
                            }
                        }
                        Err(error) => self.error = error,
                    }
                }
            },
        );
        if !self.error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.error);
        }
        ui.horizontal(|ui| {
            if ui.button(cx.t("common.close")).clicked() {
                self.open = false;
            }
            if ui.add_enabled(self.candidate.is_some(), egui::Button::new(cx.t("template.apply"))).clicked() {
                self.apply(cx);
            }
        });
    }
}
impl Area for Templates {
    fn id(&self) -> &'static str {
        "project-templates"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Project]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if ui.add_enabled(Self::allowed(cx), egui::Button::new(cx.t("template.title"))).clicked() {
            self.show(cx);
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if let Request::OpenWith { id, payload } = request {
            if id == self.id() {
                self.show(cx);
                if let Some(value) = payload.get("template") {
                    match read(&serde_json::to_vec(value).unwrap_or_default()) {
                        Ok(value) => self.candidate = Some(value),
                        Err(key) => self.error = cx.t(key),
                    }
                }
                if let Some(kind) = payload["kind"].as_str().filter(|k| KINDS.contains(k)) {
                    self.kind = kind.into();
                }
                if let Some(error) = payload["error"].as_str() {
                    self.error = error.into();
                }
                return true;
            }
        }
        if matches!(request,Request::Open(id)if id==self.id()) {
            self.show(cx);
            true
        } else {
            false
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        let context = cx.egui.clone();
        let mut open = true;
        egui::Window::new(cx.t("template.title"))
            .id(egui::Id::new(self.id()))
            .open(&mut open)
            .default_width(620.)
            .collapsible(false)
            .show(&context, |ui| self.form(ui, cx));
        self.open &= open;
    }
}
#[cfg(test)]
mod tests {
    use super::super::test_support::Harness;
    use super::*;
    #[test]
    fn all_core_template_kinds_round_trip_and_apply_as_one_undo_step() {
        let mut h = Harness::without_host();
        h.project.edit("assembly.mass_properties", json!({}), None).unwrap();
        for kind in KINDS.iter().filter(|k| !matches!(**k, "sheet" | "visibility")) {
            let mut area = Templates { kind: (*kind).into(), ..Default::default() };
            let template = h.cx(|cx| area.extract(cx)).unwrap();
            assert_eq!(read(&serde_json::to_vec(&template).unwrap()).unwrap(), template);
            let before = h.project.document().clone();
            h.project.apply(json!({"reach":400.}), None).unwrap();
            let changed = h.project.document().clone();
            area.candidate = Some(template);
            h.cx(|cx| area.apply(cx));
            assert!(area.error.is_empty(), "{kind}: {}", area.error);
            if h.project.document() != &changed {
                h.project.undo().unwrap();
                assert_eq!(h.project.document(), &changed);
            }
            h.project.replace(before, None).unwrap();
        }
    }
    #[test]
    fn validation_scope_and_documents_handoff_do_not_mutate_project_history() {
        for bytes in [
            b"[]".as_slice(),
            br#"{"template_version":2,"kind":"notes","data":[]}"#,
            br#"{"template_version":1,"kind":"sheet","data":{},"extra":1}"#,
        ] {
            assert!(read(bytes).is_err());
        }
        let mut h = Harness::without_host();
        let before = h.project.document().clone();
        super::super::handoff::publish_view_settings(&h.egui, "sheet", json!({"paper":"a3"}));
        let mut area = Templates {
            kind: "sheet".into(),
            candidate: Some(json!({"template_version":1,"kind":"sheet","data":{"paper":"a4"}})),
            ..Default::default()
        };
        h.cx(|cx| area.apply(cx));
        assert_eq!(h.project.document(), &before);
        assert_eq!(super::super::handoff::take_view_template(&h.egui).unwrap().data["paper"], "a4");
        h.project.edit("project.special_frame.apply", json!({"family":"tandem","variant":"diamond"}), None).unwrap();
        assert!(!h.cx(|cx| Templates::allowed(cx)));
        assert!(h.cx(|cx| area.extract(cx)).is_err());
    }
}

#[cfg(test)]
mod workflow_tests {
    use super::*;
    use crate::area::Area;
    #[test]
    fn rejected_view_templates_reopen_the_dialog_clear_candidate_and_keep_live_settings() {
        let mut h = super::super::test_support::Harness::without_host();
        let mut documents = crate::areas::documents::Documents::default();
        h.cx(|cx| documents.poll(cx));
        let before = (h.project.document().clone(), h.project.revision());
        for kind in ["sheet", "visibility"] {
            let settings = super::super::handoff::view_settings(&h.egui, kind).unwrap();
            let mut t = Templates {
                open: true,
                candidate: Some(json!({"template_version":1,"kind":kind,"data":{"unknown":true}})),
                ..Default::default()
            };
            h.cx(|cx| t.apply(cx));
            for request in std::mem::take(&mut h.requests) {
                assert!(h.cx(|cx| documents.handle(&request, cx)));
            }
            for request in std::mem::take(&mut h.requests) {
                assert!(h.cx(|cx| t.handle(&request, cx)));
            }
            assert!(t.open && t.candidate.is_none() && !t.error.is_empty());
            h.cx(|cx| documents.poll(cx));
            assert_eq!(super::super::handoff::view_settings(&h.egui, kind), Some(settings));
            assert_eq!((h.project.document().clone(), h.project.revision()), before);
        }
    }
    #[test]
    fn every_template_kind_round_trips_files_and_reaches_its_real_reducer() {
        let mut h = super::super::test_support::Harness::without_host();
        h.project.edit("assembly.mass_properties", json!({}), None).unwrap();
        let mut documents = crate::areas::documents::Documents::default();
        h.cx(|cx| documents.poll(cx));
        let dir = std::env::temp_dir().join(format!("area5-templates-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for kind in KINDS {
            let mut templates = Templates { kind: (*kind).into(), ..Default::default() };
            let value = h.cx(|cx| templates.extract(cx)).unwrap();
            let path = dir.join(format!("{kind}.json"));
            super::super::files::write_json(&path, &value).unwrap();
            templates.candidate = Some(read(&super::super::files::read_limited(&path, 1_000_000).unwrap()).unwrap());
            let before = h.project.document().clone();
            h.cx(|cx| templates.apply(cx));
            assert!(templates.error.is_empty(), "{kind}: {}", templates.error);
            for request in std::mem::take(&mut h.requests) {
                assert!(h.cx(|cx| documents.handle(&request, cx)));
            }
            if matches!(*kind, "sheet" | "visibility") {
                assert_eq!(h.project.document(), &before);
                h.cx(|cx| documents.poll(cx));
                assert_eq!(super::super::handoff::view_settings(&h.egui, kind), Some(value["data"].clone()));
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
