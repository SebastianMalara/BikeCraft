//! Studio's per-dimension provenance drafts; geometry is never edited here.
use super::{construction as c, model::GROUPS};
use crate::{
    area::{Area, Cx, Panel, Request},
    project::Project,
};
use eframe::egui;
use serde_json::{json, Value};

const BASES: [&str; 5] = ["assumed", "declared", "measured", "imported", "catalog"];
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    basis: String,
    reference: String,
    note: String,
}
impl Entry {
    fn read(value: &Value) -> Self {
        Self {
            basis: value["basis"].as_str().unwrap_or("assumed").into(),
            reference: value["reference"].as_str().unwrap_or_default().into(),
            note: value["note"].as_str().unwrap_or_default().into(),
        }
    }
    fn value(&self) -> Value {
        json!({"basis":self.basis,"reference":if self.reference.trim().is_empty() { Value::Null } else { json!(self.reference) },"note":self.note})
    }
    fn needs_reference(&self) -> bool {
        ["measured", "imported", "catalog"].contains(&self.basis.as_str())
    }
}
struct Draft {
    base: Value,
    generation: u64,
    stale: bool,
    fields: Vec<String>,
    selected: String,
    entry: Entry,
    edits: Vec<(String, Entry)>,
}
impl Draft {
    fn load(p: &Project) -> Option<Self> {
        let frame = c::frame(p.document());
        let fields: Vec<_> = frame["geometry"]
            .as_object()?
            .iter()
            .filter(|(key, value)| {
                value.is_number()
                    && frame["evidence"].get(*key).is_some()
                    && GROUPS.iter().any(|(_, keys)| keys.contains(&key.as_str()))
            })
            .map(|(key, _)| key.clone())
            .collect();
        let selected = fields.first()?.clone();
        let entry = Entry::read(&frame["evidence"][&selected]);
        Some(Self {
            base: p.document().clone(),
            generation: p.generation(),
            stale: false,
            fields,
            selected,
            entry,
            edits: Vec::new(),
        })
    }
    fn select(&mut self, field: &str) {
        self.selected = field.into();
        self.entry = self
            .edits
            .iter()
            .find(|(key, _)| key == field)
            .map(|(_, value)| value.clone())
            .unwrap_or_else(|| Entry::read(&c::frame(&self.base)["evidence"][field]));
    }
    fn changed(&mut self) {
        if self.entry.value() == c::frame(&self.base)["evidence"][&self.selected] {
            self.edits.retain(|(key, _)| key != &self.selected);
        } else if let Some((_, value)) = self.edits.iter_mut().find(|(key, _)| key == &self.selected) {
            *value = self.entry.clone();
        } else {
            self.edits.push((self.selected.clone(), self.entry.clone()));
        }
    }
    fn observe(&mut self, p: &Project) {
        self.stale |= p.generation() != self.generation || p.document() != &self.base;
    }
    fn validate(&mut self, p: &Project) -> Result<(), &'static str> {
        if let Some(field) = self
            .edits
            .iter()
            .find(|(_, entry)| entry.needs_reference() && entry.reference.trim().is_empty())
            .map(|(field, _)| field.clone())
        {
            self.select(&field);
            return Err("frameEvidence.referenceRequired");
        }
        self.observe(p);
        if self.stale {
            return Err("frameEvidence.projectChanged");
        }
        Ok(())
    }
    fn changes(&self) -> Value {
        Value::Object(self.edits.iter().map(|(key, value)| (key.clone(), value.value())).collect())
    }
}
#[derive(Default)]
pub struct Evidence {
    draft: Option<Draft>,
    error: String,
    focus_reference: bool,
    screenshot_checked: bool,
}
impl Evidence {
    fn open(&mut self, cx: &Cx, field: Option<&str>) {
        self.draft = Draft::load(cx.project);
        if let (Some(draft), Some(field)) = (&mut self.draft, field) {
            if draft.fields.iter().any(|key| key == field) {
                draft.select(field);
            }
        }
        self.error.clear();
        self.focus_reference = false;
    }
    fn save(&mut self, cx: &mut Cx) {
        let Some(draft) = &mut self.draft else { return };
        match draft
            .validate(cx.project)
            .map_err(|key| cx.t(key))
            .and_then(|()| cx.project.edit("project.evidence", json!({"changes":draft.changes()}), None))
        {
            Ok(()) => {
                self.draft = None;
                self.error.clear();
                cx.notify(cx.t("frameEvidence.saved"));
            }
            Err(error) => {
                self.focus_reference = error == cx.t("frameEvidence.referenceRequired");
                self.error = error;
            }
        }
    }
}
impl Area for Evidence {
    fn id(&self) -> &'static str {
        "frame-evidence"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Project]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if ui.button(cx.t("frameEvidence.title")).clicked() {
            self.open(cx, None);
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if let Request::Open(id) = request {
            if id == "frame-evidence" {
                self.open(cx, None);
                return true;
            }
            if let Some(field) = id.strip_prefix("frame-evidence:") {
                self.open(cx, Some(field));
                return true;
            }
        }
        false
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        self.draft = None;
        self.error.clear();
    }
    fn poll(&mut self, cx: &mut Cx) {
        if let Some(draft) = &mut self.draft {
            draft.observe(cx.project);
        }
        if !self.screenshot_checked && std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
            self.screenshot_checked = true;
            match std::env::var("BIKECRAFT_NATIVE_FRAME_PANEL").as_deref() {
                Ok("evidence") => self.open(cx, Some("reach")),
                Ok("evidence-invalid") => {
                    self.open(cx, Some("reach"));
                    if let Some(draft) = &mut self.draft {
                        draft.entry.basis = "measured".into();
                        draft.entry.reference.clear();
                        draft.changed();
                    }
                    self.save(cx);
                }
                _ => {}
            }
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        let Some(draft) = &mut self.draft else { return };
        let (mut save, mut cancel) = (false, false);
        let response = egui::Modal::new(egui::Id::new("frame-evidence")).show(cx.egui, |ui| {
            ui.set_width(590.0);
            ui.heading(cx.t("frameEvidence.title"));
            ui.label(cx.t("frameEvidence.help"));
            ui.label(cx.t("frameEvidence.field"));
            let before = draft.selected.clone();
            egui::ComboBox::from_id_salt("evidence-field")
                .selected_text(cx.t(&format!("geometry.field.{}", draft.selected)))
                .show_ui(ui, |ui| {
                    for field in &draft.fields {
                        ui.selectable_value(
                            &mut draft.selected,
                            field.clone(),
                            cx.t(&format!("geometry.field.{field}")),
                        );
                    }
                });
            if before != draft.selected {
                let field = draft.selected.clone();
                draft.select(&field);
                self.error.clear();
                self.focus_reference = false;
            }
            let before = draft.entry.clone();
            ui.label(cx.t("frameEvidence.basis"));
            egui::ComboBox::from_id_salt("evidence-basis")
                .selected_text(cx.t(&format!("comparison.evidenceBasis.{}", draft.entry.basis)))
                .show_ui(ui, |ui| {
                    for basis in BASES {
                        ui.selectable_value(
                            &mut draft.entry.basis,
                            basis.into(),
                            cx.t(&format!("comparison.evidenceBasis.{basis}")),
                        );
                    }
                });
            ui.label(cx.t("frameEvidence.reference"));
            let reference = ui.add(egui::TextEdit::singleline(&mut draft.entry.reference).desired_width(f32::INFINITY));
            if self.focus_reference {
                reference.request_focus();
                self.focus_reference = false;
            }
            ui.label(cx.t("frameEvidence.note"));
            ui.add(egui::TextEdit::multiline(&mut draft.entry.note).desired_rows(3).desired_width(f32::INFINITY));
            if before != draft.entry {
                draft.changed();
                self.error.clear();
            }
            c::message(ui, &self.error);
            ui.horizontal(|ui| {
                cancel = ui.button(cx.t("common.cancel")).clicked();
                save = ui.add_enabled(!draft.edits.is_empty(), egui::Button::new(cx.t("frameEvidence.save"))).clicked();
            });
        });
        if save {
            self.save(cx);
        } else if cancel || c::cancelled(&response) {
            self.draft = None;
            self.error.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{i18n::I18n, project::road};
    #[test]
    fn only_existing_numeric_studio_fields_are_offered_and_switching_retains_drafts() {
        let p = road();
        let mut draft = Draft::load(&p).unwrap();
        assert!(draft.fields.contains(&"reach".into()));
        for excluded in ["name", "top_tube", "down_tube", "head_upper_od", "source_id"] {
            assert!(!draft.fields.contains(&excluded.into()), "{excluded}");
        }
        draft.select("reach");
        draft.entry.basis = "measured".into();
        draft.entry.reference = "  drawing A  ".into();
        draft.entry.note = "BB to steering top".into();
        draft.changed();
        draft.select("stack");
        draft.entry.basis = "declared".into();
        draft.changed();
        draft.select("reach");
        assert_eq!(draft.entry.reference, "  drawing A  ");
        draft.entry = Entry::read(&c::frame(p.document())["evidence"]["reach"]);
        draft.changed();
        assert_eq!(draft.edits.iter().map(|(field, _)| field.as_str()).collect::<Vec<_>>(), ["stack"]);
        assert_eq!(p.document(), &draft.base);
    }
    #[test]
    fn required_references_reveal_the_first_incomplete_draft_and_do_not_touch_history() {
        for basis in BASES {
            let p = road();
            let mut d = Draft::load(&p).unwrap();
            for field in ["stack", "reach"] {
                d.select(field);
                d.entry.basis = basis.into();
                d.entry.reference = "  \t ".into();
                d.changed();
            }
            let expected = ["measured", "imported", "catalog"].contains(&basis);
            assert_eq!(d.validate(&p).is_err(), expected);
            if expected {
                assert_eq!(d.selected, "stack");
                assert_eq!(d.validate(&p), Err("frameEvidence.referenceRequired"));
            }
            assert_eq!(p.document(), &d.base);
            assert!(!p.can_undo());
        }
    }
    #[test]
    fn evidence_is_one_undoable_edit_preserving_assembly_locks_geometry_and_reopen() {
        let mut p = road();
        p.edit("assembly.front_end", json!({}), None).unwrap();
        p.edit("project.geometry", json!({"constraints":{"frame_locked":true}}), None).unwrap();
        let before = p.document().clone();
        let mut d = Draft::load(&p).unwrap();
        for (field, basis) in [("reach", "measured"), ("stack", "catalog")] {
            d.select(field);
            d.entry.basis = basis.into();
            d.entry.reference = "drawing-17 / vendor sheet".into();
            d.entry.note = "verified 2026".into();
            d.changed();
        }
        d.validate(&p).unwrap();
        p.edit("project.evidence", json!({"changes":d.changes()}), None).unwrap();
        assert_eq!(c::frame(p.document())["geometry"], c::frame(&before)["geometry"]);
        assert_eq!(c::frame(p.document())["constraints"], c::frame(&before)["constraints"]);
        assert_eq!(p.document()["front_end"], before["front_end"]);
        let folder = std::path::PathBuf::from(
            std::env::var_os("BIKECRAFT_FRAME_FIXTURES").unwrap_or_else(|| std::env::temp_dir().into_os_string()),
        );
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("evidence.json");
        p.save(&path).unwrap();
        let mut reopened = road();
        reopened.open(&path).unwrap();
        assert_eq!(reopened.document(), p.document());
        p.undo().unwrap();
        assert_eq!(p.document(), &before);
    }
    #[test]
    fn stale_changes_are_refused_but_presentation_changes_do_not_discard_the_form() {
        let mut p = road();
        let mut d = Draft::load(&p).unwrap();
        d.entry.basis = "declared".into();
        d.changed();
        p.set_view(crate::project::View::Top).unwrap();
        assert!(d.validate(&p).is_ok());
        p.apply(json!({"reach":390}), None).unwrap();
        assert_eq!(d.validate(&p), Err("frameEvidence.projectChanged"));
        let revision = p.revision();
        assert_eq!(d.validate(&p), Err("frameEvidence.projectChanged"));
        assert_eq!(p.revision(), revision);
        p.undo().unwrap();
        assert_eq!(p.document(), &d.base);
        assert_eq!(d.validate(&p), Err("frameEvidence.projectChanged"));
        let mut d = Draft::load(&p).unwrap();
        p.replace(d.base.clone(), None).unwrap();
        assert_eq!(d.validate(&p), Err("frameEvidence.projectChanged"));
        for (language, _) in crate::i18n::LANGUAGES {
            for basis in BASES {
                let key = format!("comparison.evidenceBasis.{basis}");
                assert_ne!(I18n::new(language).t(&key), key);
            }
            for key in [
                "frameEvidence.title",
                "frameEvidence.referenceRequired",
                "frameEvidence.projectChanged",
                "frameEvidence.save",
                "frameEvidence.saved",
            ] {
                assert_ne!(I18n::new(language).t(key), key);
            }
        }
    }
}
