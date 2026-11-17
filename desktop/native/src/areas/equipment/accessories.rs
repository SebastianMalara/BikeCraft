//! Studio's tube patterns: independent drafts, stable IDs and atomic list edits.
use eframe::egui;
use serde_json::{json, Value};

use super::controls::{self, Field};
use super::{available, pump};
use crate::area::Cx;
use crate::i18n::I18n;

pub const FIELDS: &[Field] = &[
    Field::new("distance_mm", "attachment.distance", 130.0, 0.0, 2000.0),
    Field::new("clock_deg", "attachment.clock", 90.0, -180.0, 180.0),
    Field::new("spacing_mm", "attachment.spacing", 64.0, 20.0, 160.0),
    Field::new("boss_diameter_mm", "attachment.bossDiameter", 10.0, 7.0, 20.0),
    Field::new("boss_height_mm", "attachment.bossHeight", 6.0, 1.0, 30.0),
    Field::new("bottle_diameter_mm", "attachment.bottleDiameter", 74.0, 35.0, 150.0),
    Field::new("bottle_height_mm", "attachment.bottleHeight", 190.0, 60.0, 400.0),
    Field::new("bottle_offset_mm", "attachment.bottleBase", -20.0, -120.0, 120.0),
];
pub const TUBES: [&str; 6] = ["down_tube", "seat_tube", "top_tube", "head_tube", "fork_left", "fork_right"];

pub fn mounts(document: &Value) -> Vec<Value> {
    document["accessories"].as_array().cloned().unwrap_or_default()
}

pub fn tube_available(document: &Value, tube: &str) -> bool {
    !pump::omitted(document, tube) && (!tube.starts_with("fork_") || document["front_end"].is_object())
}

fn orientation(tube: &str) -> f64 {
    match tube {
        "down_tube" => 90.0,
        "seat_tube" | "top_tube" => -90.0,
        "fork_right" => 180.0,
        _ => 0.0,
    }
}

pub fn summary(mount: &Value, report: &Value, tr: &I18n) -> String {
    let key = match report["equipment_status"].as_str() {
        Some("incompatible") if mount["count"].as_u64().unwrap_or(2) < 2 => "attachment.needsBosses",
        Some("incompatible") => "attachment.misaligned",
        Some("aligned") => "attachment.aligned",
        _ => "attachment.m5",
    };
    tr.f(
        key,
        &[
            ("mm", &controls::format_number(report["max_center_error_mm"].as_f64().unwrap_or_default(), tr)),
            ("degrees", &controls::format_number(report["max_axis_error_deg"].as_f64().unwrap_or_default(), tr)),
        ],
    )
}

pub struct Editor {
    pub editing: Option<String>,
    pub draft: Value,
    pub details: bool,
    pub error: Option<String>,
}

impl Editor {
    pub fn new(document: &Value, id: Option<&str>) -> Self {
        let saved = document["accessories"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["id"] == id.unwrap_or("")))
            .unwrap_or(&Value::Null);
        let mut draft = controls::draft(saved, FIELDS);
        draft["tube"] = json!(saved["tube"].as_str().unwrap_or("down_tube"));
        draft["equipment"] = json!(saved["equipment"].as_str().unwrap_or("bottle"));
        draft["reference"] = json!(saved["reference"].as_str().unwrap_or("start"));
        draft["count"] = json!(saved["count"].as_u64().unwrap_or(2));
        if !saved.is_object() && !tube_available(document, "down_tube") {
            draft["tube"] = json!("seat_tube");
            draft["clock_deg"] = json!(orientation("seat_tube"));
        }
        Self { editing: saved["id"].as_str().map(str::to_string), draft, details: false, error: None }
    }

    pub fn change_tube(&mut self, tube: &str) {
        let previous = self.draft["tube"].as_str().unwrap_or("down_tube");
        if self.draft["clock_deg"].as_f64() == Some(orientation(previous)) {
            self.draft["clock_deg"] = json!(orientation(tube));
        }
        self.draft["tube"] = json!(tube);
    }

    pub fn next_mounts(&self, document: &Value, remove: bool) -> Vec<Value> {
        let mut rows = mounts(document);
        let id = self.editing.clone().unwrap_or_else(|| {
            let mut next = 1;
            while rows.iter().any(|row| row["id"] == format!("attacco-{next}")) {
                next += 1;
            }
            format!("attacco-{next}")
        });
        if remove {
            rows.retain(|row| row["id"] != id);
        } else {
            let mut draft = self.draft.clone();
            draft["id"] = json!(id);
            if let Some(previous) = rows.iter_mut().find(|row| row["id"] == id) {
                *previous = draft;
            } else {
                rows.push(draft);
            }
        }
        rows
    }

    pub fn show(&mut self, cx: &mut Cx) -> bool {
        if !available(cx.project.document()) {
            return true;
        }
        let mut action = None;
        let enter = cx.egui.input(|input| input.key_pressed(egui::Key::Enter));
        let escape = cx.egui.input(|input| input.key_pressed(egui::Key::Escape));
        let response = egui::Modal::new(egui::Id::new("equipment-accessory-editor")).show(cx.egui, |ui| {
            ui.set_width(570.0);
            ui.heading(match &self.editing {
                Some(id) => cx.tr.f("attachment.edit", &[("id", id)]),
                None => cx.t("attachment.new"),
            });
            ui.label(cx.t("attachment.help"));
            egui::ScrollArea::vertical().max_height((cx.egui.content_rect().height() - 200.0).max(180.0)).show(
                ui,
                |ui| {
                    egui::Grid::new("accessory-choices").num_columns(2).spacing([16.0, 7.0]).show(ui, |ui| {
                        ui.label(cx.t("attachment.tube"));
                        let previous = self.draft["tube"].as_str().unwrap_or("down_tube").to_string();
                        let mut tube = previous.clone();
                        egui::ComboBox::from_id_salt("accessory-tube")
                            .selected_text(cx.t(&format!("attachment.tube.{tube}")))
                            .show_ui(ui, |ui| {
                                for id in TUBES {
                                    ui.add_enabled_ui(tube_available(cx.project.document(), id), |ui| {
                                        ui.selectable_value(
                                            &mut tube,
                                            id.to_string(),
                                            cx.t(&format!("attachment.tube.{id}")),
                                        );
                                    });
                                }
                            });
                        if tube != previous {
                            self.change_tube(&tube);
                        }
                        ui.end_row();
                        controls::choice(
                            ui,
                            &mut self.draft,
                            "equipment",
                            "attachment.equipment",
                            &[
                                ("bosses", "attachment.bosses"),
                                ("cage", "attachment.cage"),
                                ("bottle", "attachment.bottle"),
                            ],
                            cx.tr,
                        );
                        ui.label(cx.t("attachment.bossCount"));
                        let mut count = self.draft["count"].as_u64().unwrap_or(2);
                        egui::ComboBox::from_id_salt("accessory-count")
                            .selected_text(cx.t(match count {
                                1 => "attachment.one",
                                3 => "attachment.three",
                                _ => "attachment.two",
                            }))
                            .show_ui(ui, |ui| {
                                for (number, key) in
                                    [(1, "attachment.one"), (2, "attachment.two"), (3, "attachment.three")]
                                {
                                    ui.selectable_value(&mut count, number, cx.t(key));
                                }
                            });
                        self.draft["count"] = json!(count);
                        ui.end_row();
                        controls::choice(
                            ui,
                            &mut self.draft,
                            "reference",
                            "attachment.reference",
                            &[("start", "attachment.start"), ("end", "attachment.end")],
                            cx.tr,
                        );
                        for field in &FIELDS[..2] {
                            field.show(ui, &mut self.draft, cx.tr, None);
                        }
                    });
                    let tube = self.draft["tube"].as_str().unwrap_or("down_tube");
                    let fork = tube.starts_with("fork_");
                    let extra = if fork && !tube_available(cx.project.document(), tube) {
                        format!(" {}", cx.t("attachment.needsFork"))
                    } else {
                        String::new()
                    };
                    ui.label(cx.tr.f(
                        "attachment.datumSummary",
                        &[
                            ("datum", &cx.t(&format!("attachment.datum.{}", if fork { "fork" } else { tube }))),
                            ("orientation", &cx.t("attachment.orientation")),
                            ("extra", &extra),
                        ],
                    ));
                    let response = egui::CollapsingHeader::new(cx.t("attachment.details"))
                        .open(Some(self.details))
                        .show(ui, |ui| {
                            egui::Grid::new("accessory-details").num_columns(2).spacing([16.0, 7.0]).show(ui, |ui| {
                                let spacing = self.draft["count"] != 1;
                                FIELDS[2].show_enabled(ui, &mut self.draft, cx.tr, None, spacing);
                                for field in &FIELDS[3..] {
                                    let enabled =
                                        !field.name.starts_with("bottle_") || self.draft["equipment"] != "bosses";
                                    field.show_enabled(ui, &mut self.draft, cx.tr, None, enabled);
                                }
                            });
                        });
                    if response.header_response.clicked() {
                        self.details = !self.details;
                    }
                },
            );
            if let Some(error) = &self.error {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    if error.contains("exceeds the usable tube length") {
                        cx.t("attachment.lengthError")
                    } else {
                        error.clone()
                    },
                );
            }
            ui.separator();
            ui.horizontal(|ui| {
                if self.editing.is_some() && ui.button(cx.t("attachment.remove")).clicked() {
                    action = Some(Some(true));
                }
                if ui.button(cx.t("common.cancel")).clicked() {
                    action = Some(None);
                }
                let ready = tube_available(cx.project.document(), self.draft["tube"].as_str().unwrap_or(""));
                if ui.add_enabled(ready, egui::Button::new(cx.t("attachment.save"))).clicked() {
                    action = Some(Some(false));
                }
            });
        });
        if response.is_top_modal && !response.any_popup_open && escape {
            return true;
        }
        if response.is_top_modal
            && !response.any_popup_open
            && enter
            && action.is_none()
            && tube_available(cx.project.document(), self.draft["tube"].as_str().unwrap_or(""))
        {
            action = Some(Some(false));
        }
        match action {
            Some(Some(remove)) => {
                let mounts = self.next_mounts(cx.project.document(), remove);
                match cx.project.edit("assembly.accessories", json!({"mounts": mounts}), None) {
                    Ok(()) => {
                        cx.notify(cx.t("attachment.updated"));
                        true
                    }
                    Err(error) => {
                        self.error = Some(error);
                        false
                    }
                }
            }
            Some(None) => true,
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::road;

    fn save(project: &mut crate::project::Project, editor: &Editor, remove: bool) {
        project
            .edit("assembly.accessories", json!({"mounts":editor.next_mounts(project.document(), remove)}), None)
            .unwrap();
    }

    #[test]
    fn new_edit_remove_and_undo_keep_other_patterns_and_reuse_first_available_id() {
        let mut project = road();
        for _ in 0..3 {
            let editor = Editor::new(project.document(), None);
            save(&mut project, &editor, false);
        }
        let other = project.document()["accessories"][2].clone();
        let mut editor = Editor::new(project.document(), Some("attacco-2"));
        editor.draft["distance_mm"] = json!(160.12345);
        editor.draft["reference"] = json!("end");
        editor.draft["equipment"] = json!("cage");
        save(&mut project, &editor, false);
        assert_eq!(project.document()["accessories"][1]["distance_mm"], 160.12345);
        assert_eq!(project.document()["accessories"][2], other);
        save(&mut project, &editor, true);
        assert_eq!(mounts(project.document()).len(), 2);
        project.undo().unwrap();
        assert_eq!(mounts(project.document()).len(), 3);
        project.redo().unwrap();
        let editor = Editor::new(project.document(), None);
        assert_eq!(editor.next_mounts(project.document(), false).last().unwrap()["id"], "attacco-2");
    }

    #[test]
    fn tube_changes_preserve_custom_clock_and_unavailable_tubes_and_forks_are_not_offered() {
        let mut project = road();
        let mut editor = Editor::new(project.document(), None);
        editor.change_tube("seat_tube");
        assert_eq!(editor.draft["clock_deg"], -90.0);
        editor.draft["clock_deg"] = json!(31.23456789);
        editor.change_tube("head_tube");
        assert_eq!(editor.draft["clock_deg"], 31.23456789);
        assert!(!tube_available(project.document(), "fork_left"));
        project.edit("assembly.front_end", json!({}), None).unwrap();
        assert!(tube_available(project.document(), "fork_left"));
        project.apply(json!({"topology":{"omit_down_tube":true,"omit_top_tube":true}}), None).unwrap();
        let editor = Editor::new(project.document(), None);
        assert_eq!(editor.draft["tube"], "seat_tube");
        assert_eq!(editor.draft["clock_deg"], -90.0);
        assert!(!tube_available(project.document(), "down_tube"));
    }

    #[test]
    fn defaults_and_limits_match_core_and_a_rejected_mount_does_not_change_history() {
        controls::check_fields(FIELDS);
        let mut project = road();
        let mut editor = Editor::new(project.document(), None);
        let expected = project
            .query("assembly.accessories", json!({"document":project.document(),"mounts":[{"id":"attacco-1"}]}))
            .unwrap();
        save(&mut project, &editor, false);
        assert_eq!(project.document(), &expected["document"]);
        let before = (project.document().clone(), project.revision());
        editor.editing = Some("attacco-1".into());
        editor.draft["distance_mm"] = json!(2000.0);
        let error = project
            .edit("assembly.accessories", json!({"mounts":editor.next_mounts(project.document(),false)}), None)
            .unwrap_err();
        assert!(error.contains("exceeds the usable tube length"));
        assert_eq!((project.document().clone(), project.revision()), before);
        let rows: Vec<Value> = (1..=25).map(|id| json!({"id":format!("attacco-{id}")})).collect();
        assert!(project.edit("assembly.accessories", json!({"mounts":rows}), None).is_err());
    }

    #[test]
    fn alignment_boss_count_and_boss_only_summaries_follow_core_and_studio_keys() {
        let mut project = road();
        project.edit("assembly.accessories", json!({"mounts":[
            {"id":"single","count":1}, {"id":"misaligned","spacing_mm":80.0}, {"id":"aligned"}, {"id":"boss","equipment":"bosses"}
        ]}), None).unwrap();
        for (language, _) in crate::i18n::LANGUAGES {
            let tr = I18n::new(language);
            for (id, key) in
                [("single", "attachment.needsBosses"), ("aligned", "attachment.aligned"), ("boss", "attachment.m5")]
            {
                let saved = mounts(project.document()).into_iter().find(|row| row["id"] == id).unwrap();
                let report = project.preview()["accessories"]["mounts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|row| row["id"] == id)
                    .unwrap();
                assert_eq!(summary(&saved, report, &tr), tr.t(key));
            }
            let mount = json!({"count":2});
            let text = summary(
                &mount,
                &json!({"equipment_status":"incompatible","max_center_error_mm":1.234,"max_axis_error_deg":2.345}),
                &tr,
            );
            assert!(!text.contains("attachment."));
        }
    }
}
