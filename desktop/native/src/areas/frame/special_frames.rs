//! Native consumer of the shared, core-owned special-frame catalogue.
use crate::{
    area::{Area, Cx, Panel, Request},
    i18n::I18n,
    project::{Project, View},
};
use eframe::egui;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct SpecialFrames {
    catalog: Option<Value>,
    variants: BTreeMap<String, String>,
    failed: bool,
    message: String,
    error: bool,
    open: bool,
    screenshot_checked: bool,
}

fn reason<'a>(family: &'a Value, document: &Value) -> Option<&'a str> {
    if family["apply"] != true {
        return family["description_key"].as_str();
    }
    if document.get("assembly_version").is_some() {
        return Some("special.catalog.assembly");
    }
    if document["constraints"]["frame_locked"] == true
        || document["constraints"]["locked_fields"].as_array().is_some_and(|fields| !fields.is_empty())
    {
        return Some("special.catalog.locked");
    }
    None
}

fn controls_id(family: &str, document: &Value) -> Option<&'static str> {
    if document["special_frame"]["family"].as_str().is_some_and(|active| active != family) {
        return None;
    }
    match family {
        "tandem" => Some("tandem"),
        "long_john" => Some("bakfiets"),
        _ => None,
    }
}

fn message(error: &str, tr: &I18n) -> String {
    tr.t(match error {
        "Special frame replacement requires a frame document, not an assembly" => "special.catalog.assembly",
        "Unlock the frame and its dimensions before applying a special frame" => "special.catalog.locked",
        _ => return error.into(),
    })
}

fn apply(project: &mut Project, family: &str, variant: &str) -> Result<(), String> {
    // Validate through the core before changing the active view or history.
    // Special families only have a side view; material longtail keeps its view.
    let mut result = project.query(
        "project.special_frame.apply",
        json!({"document":project.document(),"family":family,"variant":variant}),
    )?;
    let previous = project.view();
    if result["document"]["special_frame"].is_object() {
        project.set_view(View::Side)?;
    }
    if let Err(error) = project.set_document(result["document"].take(), None) {
        let _ = project.set_view(previous);
        return Err(error);
    }
    Ok(())
}

impl SpecialFrames {
    fn cards(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.label(cx.t("special.catalog.replace"));
        if self.failed {
            ui.colored_label(ui.visuals().error_fg_color, cx.t("wizard.unavailable"));
        }
        if !self.message.is_empty() {
            if self.error {
                ui.colored_label(ui.visuals().error_fg_color, &self.message);
            } else {
                ui.label(&self.message);
            }
        }
        let Some(catalog) = &self.catalog else { return };
        for family in catalog["families"].as_array().into_iter().flatten() {
            let id = family["id"].as_str().unwrap_or_default();
            ui.push_id(id, |ui| {
                ui.group(|ui| {
                    ui.strong(cx.t(family["label_key"].as_str().unwrap_or_default()));
                    let variant = self
                        .variants
                        .entry(id.into())
                        .or_insert_with(|| family["default_variant"].as_str().unwrap_or_default().into());
                    let label = |id: &str| {
                        cx.t(catalog["variants"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .find(|v| v["id"] == id)
                            .and_then(|v| v["label_key"].as_str())
                            .unwrap_or("special.catalog.studyOnly"))
                    };
                    ui.add_enabled_ui(family["apply"] == true, |ui| {
                        egui::ComboBox::from_id_salt("variant")
                            .selected_text(label(variant))
                            .show_ui(ui, |ui| {
                                for value in
                                    family["variants"].as_array().into_iter().flatten().filter_map(Value::as_str)
                                {
                                    ui.selectable_value(variant, value.into(), label(value));
                                }
                            })
                            .response
                            .on_hover_text(cx.t("special.catalog.variantHelp"));
                    });
                    let blocked = reason(family, cx.project.document());
                    if ui.add_enabled(blocked.is_none(), egui::Button::new(cx.t("special.catalog.apply"))).clicked() {
                        match apply(cx.project, id, variant) {
                            Ok(()) => {
                                self.message = cx.t("special.catalog.applied");
                                self.error = false;
                                cx.notify(&self.message);
                            }
                            Err(error) => {
                                self.message = message(&error, cx.tr);
                                self.error = true;
                                cx.fail(&self.message);
                            }
                        }
                    }
                    if family["apply"] == true && id != "longtail" {
                        let target = controls_id(id, cx.project.document());
                        if ui.add_enabled(target.is_some(), egui::Button::new(cx.t("special.catalog.edit"))).clicked() {
                            cx.request(Request::Open(target.unwrap().into()));
                            self.open = false;
                        }
                    }
                    if let Some(key) = blocked {
                        ui.weak(cx.t(key));
                    }
                });
            });
        }
    }
}
impl Area for SpecialFrames {
    fn id(&self) -> &'static str {
        "special-frames"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Topology]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        egui::CollapsingHeader::new(cx.t("special.catalog.title"))
            .id_salt("special-frame-catalogue")
            .show(ui, |ui| self.cards(ui, cx));
    }
    fn poll(&mut self, cx: &mut Cx) {
        if self.catalog.is_none() && !self.failed {
            match cx.project.query("project.special_frame.catalog", json!({})) {
                Ok(catalog) => self.catalog = Some(catalog),
                Err(_) => self.failed = true,
            }
        }
        if !self.screenshot_checked && std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
            self.screenshot_checked = true;
            // Stable framebuffer evidence for all area-1 screenshot hooks.
            cx.egui.all_styles_mut(|style| style.animation_time = 0.0);
            self.open = std::env::var("BIKECRAFT_NATIVE_FRAME_PANEL").as_deref() == Ok("special-frames");
        }
    }
    fn handle(&mut self, request: &Request, _: &mut Cx) -> bool {
        if matches!(request,Request::Open(id) if id=="special-frames") {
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
        let context = cx.egui.clone();
        egui::Window::new(cx.t("special.catalog.title"))
            .id(egui::Id::new("frame-special-frames"))
            .open(&mut open)
            .default_size([520.0, 700.0])
            .show(&context, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.cards(ui, cx));
            });
        self.open = open;
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        self.message.clear();
        self.error = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::road;
    #[test]
    fn all_twelve_core_catalogue_choices_are_atomic_and_save_identically() {
        let base = std::path::PathBuf::from(
            std::env::var_os("BIKECRAFT_FRAME_FIXTURES")
                .unwrap_or_else(|| std::env::temp_dir().join("frame-catalogue").into_os_string()),
        );
        std::fs::create_dir_all(&base).unwrap();
        let engine = crate::core::Engine::new().unwrap();
        let catalog = engine.run("project.special_frame.catalog", json!({})).unwrap();
        let mut count = 0;
        for family in catalog["families"].as_array().unwrap() {
            let id = family["id"].as_str().unwrap();
            if family["apply"] != true {
                assert!(reason(family, road().document()).is_some());
                continue;
            }
            for variant in family["variants"].as_array().unwrap().iter().filter_map(Value::as_str) {
                count += 1;
                let mut p = road();
                p.apply(json!({"name":"Previous bike","reach":400.0}), None).unwrap();
                p.set_view(View::Top).unwrap();
                let before = p.document().clone();
                assert_eq!(reason(family, &before), None);
                apply(&mut p, id, variant).unwrap();
                assert_eq!(p.view(), if id == "longtail" { View::Top } else { View::Side });
                assert_ne!(p.name(), "Previous bike");
                assert_eq!(p.document()["special_frame"].is_object(), id != "longtail");
                let after = p.document().clone();
                let path = base.join(format!("catalog-{id}-{variant}.json"));
                p.save(&path).unwrap();
                p.open(&path).unwrap();
                assert_eq!(p.document(), &after);
                let mut history = road();
                history.set_document(before.clone(), None).unwrap();
                apply(&mut history, id, variant).unwrap();
                history.undo().unwrap();
                assert_eq!(history.document(), &before);
            }
        }
        assert_eq!(count, 12);
    }
    #[test]
    fn catalogue_blockers_and_core_refusals_do_not_change_view_history_or_project() {
        let mut p = road();
        let catalog = p.query("project.special_frame.catalog", json!({})).unwrap();
        for operation in ["lock", "assembly"] {
            if operation == "lock" {
                p.edit("project.geometry", json!({"constraints":{"locked_fields":["reach"]}}), None).unwrap();
            } else {
                p = road();
                p.edit("assembly.front_end", json!({}), None).unwrap();
            }
            p.set_view(View::Top).unwrap();
            let before = p.document().clone();
            let revision = p.revision();
            let family = &catalog["families"][0];
            let key = if operation == "lock" { "special.catalog.locked" } else { "special.catalog.assembly" };
            assert_eq!(reason(family, &before), Some(key));
            let error = apply(&mut p, "tandem", "mixte").unwrap_err();
            assert_eq!(message(&error, &I18n::new("en")), I18n::new("en").t(key));
            assert_eq!(p.document(), &before);
            assert_eq!(p.revision(), revision);
            assert_eq!(p.view(), View::Top);
        }
        for family in catalog["families"].as_array().unwrap() {
            for key in ["label_key", "description_key"] {
                assert!(I18n::has(family[key].as_str().unwrap()));
            }
        }
    }
}

#[cfg(test)]
mod contract_tests {
    use super::*;
    #[test]
    fn catalogue_launchers_reach_standalone_and_persisted_family_handlers_without_applying_an_edit() {
        let mut h = crate::areas::project::test_support::Harness::without_host();
        for (family, kind) in [("tandem", "tandem"), ("long_john", "bakfiets")] {
            let mut areas = crate::areas::project::areas();
            let before = h.project.document().clone();
            let id = controls_id(family, &before).unwrap();
            assert!(h.cx(|cx| areas.iter_mut().any(|a| a.handle(&Request::Open(id.into()), cx))));
            let draft = crate::areas::project::handoff::study(&h.egui, kind).unwrap();
            assert_eq!(draft.document, before);
            assert_eq!(h.project.document(), &before);
            h.project.edit("project.special_frame.apply", json!({"family":family,"variant":"mixte"}), None).unwrap();
            let active = h.project.document().clone();
            assert!(h.cx(|cx| areas.iter_mut().any(|a| a.handle(&Request::Open(id.into()), cx))));
            assert_eq!(
                crate::areas::project::handoff::study(&h.egui, kind).unwrap().configuration,
                active["special_frame"]["configuration"]
            );
            assert_eq!(controls_id(if family == "tandem" { "long_john" } else { "tandem" }, &active), None);
            h.project.replace(before, None).unwrap();
        }
        assert!(controls_id("longtail", h.project.document()).is_none());
        assert!(controls_id("beam", h.project.document()).is_none());
    }
}
