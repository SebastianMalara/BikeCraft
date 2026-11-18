//! Component catalogue and personal library: review before one core-backed edit.
use super::{available, controls, library_model as model, library_text as texts, vendor::Vendor};
use crate::{
    area::{Area, Bar, Cx, Panel, Request},
    core::Engine,
    i18n::I18n,
};
use eframe::egui;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub struct Review {
    pub base: Value,
    pub result: Value,
    pub preset: Value,
    pub slot: String,
}
pub fn visible_changes(review: &Review) -> Vec<Value> {
    let mut rows = Vec::new();
    let after = &review.result["document"];
    if !review.base["frame"].is_object() && after["frame"].is_object() {
        for (key, before) in review.base["geometry"].as_object().into_iter().flatten() {
            let after = &after["frame"]["geometry"][key];
            if before.is_number() && after.is_number() && before != after {
                rows.push(json!({"path":format!("/frame/geometry/{key}"),"before":before,"after":after}));
            }
        }
    }
    let guide = review.slot.starts_with("cable_").then(|| review.slot.split_once(':').map(|(_, id)| id)).flatten();
    if let Some(id) = guide {
        let find = |document: &Value| {
            document["cables"]["guides"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|row| row["id"] == id)
                .cloned()
                .unwrap_or(Value::Null)
        };
        let before = find(&review.base);
        let after = find(after);
        for field in ["length_mm", "width_mm"] {
            if before.is_object() && after.is_object() && before[field] != after[field] {
                rows.push(json!({"path":format!("/parameters/{field}"),"before":before[field],"after":after[field]}));
            }
        }
    }
    let changes = review.result["changes"].as_array().cloned().unwrap_or_default();
    rows.extend(
        changes
            .iter()
            .filter(|change| {
                let path = change["path"].as_str().unwrap_or("");
                !((guide.is_some() && path == "/cables/guides")
                    || [
                        "/assembly_version",
                        "/constraints",
                        "/conventions",
                        "/evidence",
                        "/frame",
                        "/geometry",
                        "/origin_format",
                        "/schema_version",
                        "/units",
                    ]
                    .contains(&path)
                    || path.starts_with("/component_presets")
                    || path.starts_with("/frame/evidence/"))
            })
            .cloned(),
    );
    if changes.iter().any(|r| r["path"].as_str().unwrap_or("").starts_with("/component_presets")) {
        rows.push(json!({"path":"/component_presets","before":review.base["component_presets"][&review.slot],"after":review.preset}));
    }
    rows
}
pub struct Library {
    open: bool,
    catalog: Value,
    personal: Vec<Value>,
    storage: Option<model::Storage>,
    bindings: Value,
    snapshot: Value,
    family: String,
    slot: String,
    remembered: BTreeMap<String, String>,
    search: String,
    selected: String,
    pub review: Option<Review>,
    pub vendor: Vendor,
    name: String,
    code: String,
    automatic: String,
    revision: u64,
    status: Option<String>,
    error: Option<String>,
    notice: Option<&'static str>,
    checked: bool,
    parameters_open: bool,
    save_open: bool,
    transfer_open: bool,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            open: false,
            catalog: Value::Null,
            personal: vec![],
            storage: None,
            bindings: Value::Null,
            snapshot: Value::Null,
            family: String::new(),
            slot: String::new(),
            remembered: BTreeMap::new(),
            search: String::new(),
            selected: String::new(),
            review: None,
            vendor: Vendor::default(),
            name: String::new(),
            code: String::new(),
            automatic: String::new(),
            revision: 1,
            status: None,
            error: None,
            notice: None,
            checked: false,
            parameters_open: false,
            save_open: false,
            transfer_open: false,
        }
    }
}
impl Library {
    fn builtins(&self) -> &[Value] {
        self.catalog["presets"].as_array().map(Vec::as_slice).unwrap_or(&[])
    }
    fn load(&mut self, cx: &mut Cx) -> Result<(), String> {
        let engine = Engine::new()?;
        if !self.catalog.is_object() {
            self.catalog = engine.run("component.library", json!({}))?;
            self.family = self.catalog["families"][0]["family"].as_str().unwrap_or("").into();
        }
        if self.storage.is_none() {
            let mut storage = model::Storage::new(
                cx.host.paths.as_ref().ok().map(|p| p.config_dir.join("component-library-v1.json")),
            );
            match storage.read(&engine, self.builtins(), cx.tr) {
                Ok(personal) => self.personal = personal,
                Err(_) => self.notice = Some("desktop.equipment.library.storageRead"),
            };
            self.storage = Some(storage);
        }
        self.bindings =
            cx.project.query("component.inspect", json!({"document":cx.project.document()}))?["bindings"].clone();
        self.snapshot = cx.project.document().clone();
        self.update_family(cx);
        Ok(())
    }
    fn update_family(&mut self, cx: &Cx) {
        let slots = model::slots(&self.catalog, &self.family, cx.project.document(), cx.tr);
        self.slot = self
            .remembered
            .get(&self.family)
            .filter(|id| slots.iter().any(|(slot, _)| slot == *id))
            .cloned()
            .unwrap_or_else(|| slots.first().map(|(id, _)| id.clone()).unwrap_or_default());
        self.selected.clear();
        self.review = None;
    }
    fn choices(&self, tr: &I18n) -> Vec<(Value, bool)> {
        let term = self.search.trim().to_lowercase();
        let mut result = Vec::new();
        for (rows, personal) in [(self.builtins(), false), (self.personal.as_slice(), true)] {
            let mut rows: Vec<_> = rows
                .iter()
                .filter(|p| p["family"] == self.family && texts::name(p, personal, tr).to_lowercase().contains(&term))
                .cloned()
                .collect();
            rows.sort_by(|a, b| {
                super::collation::compare(
                    a["name"].as_str().unwrap_or(""),
                    b["name"].as_str().unwrap_or(""),
                    tr.language(),
                )
                .then_with(|| b["revision"].as_u64().cmp(&a["revision"].as_u64()))
            });
            result.extend(rows.into_iter().map(|p| (p, personal)));
        }
        result
    }
    fn save_collection(&mut self, next: Vec<Value>) -> Result<bool, String> {
        let engine = Engine::new()?;
        model::validate(&engine, &[self.builtins(), next.as_slice()].concat())?;
        self.personal = next;
        let persisted = self.storage.as_mut().is_some_and(|s| s.write(&self.personal));
        self.notice = (!persisted).then_some("desktop.equipment.library.storageWrite");
        self.review = None;
        Ok(persisted)
    }
    pub fn preview(&mut self, cx: &mut Cx, preset: Value) -> Result<(), String> {
        self.review = None;
        self.parameters_open = false;
        let result = cx
            .project
            .query("component.apply", json!({"document":cx.project.document(),"slot":self.slot,"preset":preset}))?;
        if result["changes"].as_array().is_none_or(Vec::is_empty) {
            self.status = Some(cx.t("library.alreadyMatches"));
        } else {
            self.status = None;
        }
        self.review = Some(Review { base: cx.project.document().clone(), result, preset, slot: self.slot.clone() });
        Ok(())
    }
    pub fn confirm(&mut self, cx: &mut Cx) -> Result<(), String> {
        let review = self.review.as_ref().ok_or_else(|| cx.t("library.projectChanged"))?;
        if review.base != *cx.project.document() {
            self.review = None;
            return Err(cx.t("library.projectChanged"));
        }
        cx.project.edit(
            "component.apply",
            json!({"document":cx.project.document(),"slot":review.slot,"preset":review.preset}),
            None,
        )?;
        self.review = None;
        self.open = false;
        Ok(())
    }
    fn action(&mut self, cx: &mut Cx, result: Result<(), String>) {
        if let Err(error) = result {
            self.status = None;
            let message = if error.starts_with("Locked geometry fields cannot change:") {
                cx.t("fit.locked")
            } else if error.starts_with("Accessory ") && error.ends_with(" exceeds the usable tube length.") {
                cx.t("library.accessoryBoss.lengthError")
            } else {
                texts::message(&error, cx.tr)
            };
            self.error = Some(message.clone());
            cx.fail(message);
        } else {
            self.error = None;
        }
    }
    fn content(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.label(cx.t("desktop.equipment.library.intro"));
        self.vendor.ui(ui, cx.tr);
        if let Some(key) = self.notice {
            ui.label(cx.t(key));
        }
        if self.storage.as_ref().is_some_and(|s| !s.readable && s.original.is_some())
            && ui.button(cx.t("library.exportOriginal")).clicked()
        {
            if let Some(path) = rfd::FileDialog::new().set_file_name("bikecraft-libreria-originale.json").save_file() {
                let result = std::fs::write(path, self.storage.as_ref().unwrap().original.as_ref().unwrap())
                    .map_err(|e| e.to_string());
                self.action(cx, result);
                self.status = Some(cx.t("library.exportedOriginal"));
            }
        }
        if !self.catalog.is_object() {
            if ui.button(cx.t("library.retry")).clicked() {
                let result = self.load(cx);
                self.action(cx, result);
            }
            return;
        }
        let previous = (self.family.clone(), self.slot.clone(), self.search.clone(), self.selected.clone());
        egui::Grid::new("component-library-family").num_columns(2).show(ui, |ui| {
            ui.label(cx.t("library.family"));
            egui::ComboBox::from_id_salt("library-family")
                .selected_text(model::slot_name(&self.family, cx.tr))
                .show_ui(ui, |ui| {
                    for row in self.catalog["families"].as_array().into_iter().flatten() {
                        let family = row["family"].as_str().unwrap_or("");
                        ui.selectable_value(&mut self.family, family.into(), model::slot_name(family, cx.tr));
                    }
                });
            ui.end_row();
        });
        if previous.0 != self.family {
            self.update_family(cx);
        }
        let slots = model::slots(&self.catalog, &self.family, cx.project.document(), cx.tr);
        if slots.len() != 1 || slots.first().is_some_and(|(id, _)| id.is_empty()) {
            ui.label(cx.t("library.destination"));
            egui::ComboBox::from_id_salt("library-slot")
                .selected_text(
                    slots.iter().find(|(id, _)| id == &self.slot).map(|(_, label)| label.as_str()).unwrap_or(""),
                )
                .show_ui(ui, |ui| {
                    for (id, label) in &slots {
                        ui.selectable_value(&mut self.slot, id.clone(), label);
                    }
                });
        }
        if previous.1 != self.slot {
            self.remembered.insert(self.family.clone(), self.slot.clone());
        }
        ui.label(cx.t("library.search"));
        ui.text_edit_singleline(&mut self.search);
        let choices = self.choices(cx.tr);
        if !choices.iter().any(|(p, _)| model::key(p) == self.selected) {
            self.selected = choices.first().map(|(p, _)| model::key(p)).unwrap_or_default();
        }
        let display = |p: &Value, personal: bool| {
            cx.tr.f(
                "library.itemRevision",
                &[("name", &texts::name(p, personal, cx.tr)), ("revision", &p["revision"].to_string())],
            )
        };
        ui.label(cx.t("library.part"));
        egui::ComboBox::from_id_salt("library-preset")
            .width(560.0)
            .selected_text(
                choices
                    .iter()
                    .find(|(p, _)| model::key(p) == self.selected)
                    .map(|(p, personal)| display(p, *personal))
                    .unwrap_or_else(|| cx.t("library.noMatches")),
            )
            .show_ui(ui, |ui| {
                for personal in [false, true] {
                    ui.strong(cx.t(if personal { "library.groupPersonal" } else { "library.groupIncluded" }));
                    for (p, _) in choices.iter().filter(|(_, is_personal)| *is_personal == personal) {
                        ui.selectable_value(&mut self.selected, model::key(p), display(p, personal));
                    }
                }
            });
        if previous != (self.family.clone(), self.slot.clone(), self.search.clone(), self.selected.clone()) {
            self.review = None;
        }
        let choice = choices.iter().find(|(p, _)| model::key(p) == self.selected);
        if let Some((preset, personal)) = choice {
            ui.label(format!(
                "{} · {} · {}",
                display(preset, *personal),
                cx.t(if *personal { "library.personal" } else { "library.builtIn" }),
                cx.t("library.envelope")
            ));
        }
        if let Some(binding) = self.bindings.as_array().into_iter().flatten().find(|b| b["slot"] == self.slot) {
            ui.label(format!(
                "{} · {} · {}",
                cx.t("library.bound"),
                display(&binding["preset"], true),
                cx.t(&format!("library.state.{}", binding["status"].as_str().unwrap_or("current")))
            ));
        }
        if ui
            .add_enabled(choice.is_some() && !self.slot.is_empty(), egui::Button::new(cx.t("library.review")))
            .clicked()
        {
            let result = self.preview(cx, choice.unwrap().0.clone());
            self.action(cx, result);
        }
        if let Some(review) = &self.review {
            ui.heading(cx.t("library.preview"));
            ui.label(format!(
                "{} · {}",
                model::slot_name(&review.slot, cx.tr),
                display(&review.preset, choice.map(|(_, p)| *p).unwrap_or(true))
            ));
            for warning in review.result["warnings"].as_array().into_iter().flatten() {
                let raw = warning.as_str().or_else(|| warning["message"].as_str()).unwrap_or("");
                ui.label(texts::message(raw, cx.tr));
            }
            for row in visible_changes(review) {
                let path = row["path"].as_str().unwrap_or("");
                let description = if row["before"].is_null() && row["after"].is_object() {
                    cx.t("library.addedAssembly")
                } else {
                    cx.tr.f(
                        "library.fromTo",
                        &[
                            ("before", &model::show_value(&row["before"], path, cx.tr)),
                            ("after", &model::show_value(&row["after"], path, cx.tr)),
                        ],
                    )
                };
                ui.label(format!("{}: {description}", model::describe(path, cx.tr)));
            }
            let response = egui::CollapsingHeader::new(cx.t("library.parameters"))
                .open(Some(self.parameters_open))
                .show(ui, |ui| {
                    for (path, value) in model::parameters(&review.preset["parameters"], "/parameters") {
                        ui.label(format!(
                            "{}: {}",
                            model::describe(&path, cx.tr),
                            model::show_value(&value, &path, cx.tr)
                        ));
                        let evidence = &review.preset["evidence"][&path];
                        if evidence.is_object() {
                            let basis =
                                cx.t(&format!("library.basis.{}", evidence["basis"].as_str().unwrap_or("assumed")));
                            let reference = evidence["reference"].as_str().unwrap_or("");
                            let note = evidence["note"].as_str().unwrap_or("");
                            ui.small(
                                [basis, reference.into(), texts::message(note, cx.tr)]
                                    .into_iter()
                                    .filter(|s| !s.is_empty())
                                    .collect::<Vec<_>>()
                                    .join(" · "),
                            );
                        }
                    }
                });
            if response.header_response.clicked() {
                self.parameters_open = !self.parameters_open;
            }
            if ui
                .add_enabled(
                    review.result["changes"].as_array().is_some_and(|r| !r.is_empty()),
                    egui::Button::new(cx.t("library.apply")),
                )
                .clicked()
            {
                let result = self.confirm(cx);
                self.action(cx, result);
            }
        }
        let response=egui::CollapsingHeader::new(cx.t("library.saveCurrent")).open(Some(self.save_open)).show(ui,|ui|{
            ui.label(if ["battery","power_housing"].contains(&self.family.as_str()){cx.t("library.battery.studyTarget")}else{cx.tr.f("library.saveTarget",&[("destination",&model::slot_name(&self.slot,cx.tr))])});
            ui.label(cx.t("library.name"));let response=ui.add(egui::TextEdit::singleline(&mut self.name).char_limit(120));if response.changed()&&(self.code.is_empty()||self.code==self.automatic){self.automatic=model::short_code(&self.name);self.code=if self.name.trim().is_empty(){String::new()}else{self.automatic.clone()};}
            ui.label(cx.t("library.code"));ui.add(egui::TextEdit::singleline(&mut self.code).char_limit(64));ui.label(cx.t("library.revision"));ui.add(egui::DragValue::new(&mut self.revision).range(1..=u32::MAX as u64));
            if ui.add_enabled(!self.slot.is_empty(),egui::Button::new(cx.t("library.save"))).clicked(){
                let outcome=(||{let result=cx.project.query("component.extract",json!({"document":cx.project.document(),"slot":self.slot,"id":self.code.trim(),"name":self.name.trim(),"revision":self.revision}))?;let preset=&result["preset"];let next=model::merge(self.builtins(),&self.personal,std::slice::from_ref(preset),cx.tr)?;let persisted=self.save_collection(next)?;self.search.clear();self.selected=model::key(preset);self.status=Some(cx.t(if persisted{"library.saved"}else{"desktop.equipment.library.inApp"}));Ok(())})();self.action(cx,outcome);
            }
        });
        if response.header_response.clicked() {
            self.save_open = !self.save_open;
        }
        let response =
            egui::CollapsingHeader::new(cx.t("library.transfer")).open(Some(self.transfer_open)).show(ui, |ui| {
                ui.label(cx.t("library.transferHelp"));
                if ui.button(cx.t("library.import")).clicked() {
                    if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                        let outcome = (|| {
                            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
                            let library: Value =
                                serde_json::from_slice(&bytes).map_err(|_| cx.t("library.invalidJson"))?;
                            let result =
                                Engine::new()?.run("component.validate_library", json!({"library":library}))?;
                            let next = model::merge(
                                self.builtins(),
                                &self.personal,
                                result["library"]["presets"].as_array().ok_or("Missing presets")?,
                                cx.tr,
                            )?;
                            let count = next.len() - self.personal.len();
                            let persisted = self.save_collection(next)?;
                            self.status = Some(if count == 0 {
                                cx.t("library.alreadyInLibrary")
                            } else {
                                cx.tr.f(
                                    "library.importedResult",
                                    &[
                                        ("added", &model::plural("library.imported", count, cx.tr)),
                                        (
                                            "local",
                                            &if persisted {
                                                String::new()
                                            } else {
                                                cx.t("desktop.equipment.library.addedInApp")
                                            },
                                        ),
                                    ],
                                )
                            });
                            Ok(())
                        })();
                        self.action(cx, outcome);
                    }
                }
                if ui.add_enabled(!self.personal.is_empty(), egui::Button::new(cx.t("library.export"))).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name("bikecraft-libreria.json")
                        .add_filter("JSON", &["json"])
                        .save_file()
                    {
                        let bytes = serde_json::to_string_pretty(&model::collection(&self.personal)).unwrap() + "\n";
                        let result = std::fs::write(path, bytes).map_err(|e| e.to_string());
                        self.action(cx, result);
                        self.status = Some(cx.t("library.exported"));
                    }
                }
            });
        if response.header_response.clicked() {
            self.transfer_open = !self.transfer_open;
        }
        if let Some(status) = &self.status {
            ui.label(status);
        }
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
    }
}
impl Area for Library {
    fn id(&self) -> &'static str {
        "equipment-library"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Project]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if ui.add_enabled(available(cx.project.document()), egui::Button::new(cx.t("inspector.library"))).clicked() {
            self.handle(&Request::Open("component-library".into()), cx);
        }
    }
    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Project {
            self.panel(Panel::Project, ui, cx);
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        let mut close = false;
        let escape = cx.egui.input(|i| i.key_pressed(egui::Key::Escape));
        let response = egui::Modal::new(egui::Id::new("equipment-library")).show(cx.egui, |ui| {
            ui.set_width(730.0);
            ui.heading(cx.t("inspector.library"));
            controls::proof_scroll(
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height((ui.ctx().content_rect().height() - 140.0).max(200.0)),
            )
            .show(ui, |ui| self.content(ui, cx));
            close = ui.button(cx.t("common.close")).clicked();
        });
        if close || (response.is_top_modal && !response.any_popup_open && escape) {
            self.open = false;
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        let Request::Open(id) = request else {
            return false;
        };
        if !["component-library", "library", "library-review", "vendor-references"].contains(&id.as_str()) {
            return false;
        }
        if available(cx.project.document()) {
            self.open = true;
            self.review = None;
            let result = self.load(cx);
            self.action(cx, result);
            if id == "vendor-references" {
                self.vendor.open = true;
                self.vendor.search = "shimano".into();
            }
            if id == "library-review" {
                if let Some((preset, _)) = self.choices(cx.tr).first() {
                    self.selected = model::key(preset);
                    let result = self.preview(cx, preset.clone());
                    self.action(cx, result);
                    self.parameters_open = true;
                }
            }
        }
        true
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        self.review = None;
        self.snapshot = Value::Null;
    }
    fn poll(&mut self, cx: &mut Cx) {
        // Publish validated personal revisions even when the library modal is closed.
        if self.storage.is_none() && available(cx.project.document()) {
            let result = self.load(cx);
            self.action(cx, result);
        }
        crate::areas::project::handoff::publish_component_presets(
            cx.egui,
            self.personal
                .iter()
                .filter(|p| matches!(p["family"].as_str(), Some("battery" | "power_housing")))
                .cloned()
                .collect(),
        );
        if !available(cx.project.document()) {
            self.open = false;
            self.review = None;
        }
        if self.open && self.snapshot != *cx.project.document() {
            self.review = None;
            self.error = Some(cx.t("library.projectChanged"));
            let result = self.load(cx);
            self.action(cx, result);
        }
        if !self.checked {
            self.checked = true;
            if std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
                if let Ok(id) = std::env::var("BIKECRAFT_NATIVE_EQUIPMENT_PANEL") {
                    self.handle(&Request::Open(id.trim_end_matches("+details").into()), cx);
                    if id.ends_with("+details") {
                        self.save_open = true;
                        self.transfer_open = true;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod contract_tests {
    use super::*;
    #[test]
    fn personal_power_presets_are_published_without_opening_library_and_follow_saved_revisions() {
        let mut h = crate::areas::project::test_support::Harness::without_host();
        let dir = std::env::temp_dir().join(format!("area5-power-library-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::sync::Arc::get_mut(&mut h.host).unwrap().paths = Ok(crate::paths::AppPaths {
            config_dir: dir.clone(),
            data_dir: dir.join("data"),
            log_dir: dir.join("logs"),
        });
        let catalog = h.project.query("component.library", json!({})).unwrap();
        let mut personal: Vec<Value> = catalog["presets"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| matches!(p["family"].as_str(), Some("battery" | "power_housing")))
            .cloned()
            .collect();
        for p in &mut personal {
            p["id"] = json!(format!("personal-{}", p["id"].as_str().unwrap()));
            p["name"] = json!("Personal study part");
        }
        let file = dir.join("component-library-v1.json");
        std::fs::write(&file, model::collection(&personal).to_string()).unwrap();
        let mut library = Library::default();
        h.cx(|cx| library.poll(cx));
        assert!(!library.open);
        assert_eq!(crate::areas::project::handoff::component_presets(&h.egui), personal);
        library.save_collection(vec![]).unwrap();
        h.cx(|cx| library.poll(cx));
        assert!(crate::areas::project::handoff::component_presets(&h.egui).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
