use super::controls::{decimal, message, Edits};
use crate::area::{Area, Cx, Panel};
use eframe::egui;
use serde_json::{json, Value};

pub(super) const FIELDS: &[&str] = &[
    "tire_bsd_mm",
    "rim_bsd_mm",
    "tire_height_mm",
    "tire_width_mm",
    "rim_internal_width_mm",
    "rim_width_mm",
    "rim_depth_mm",
    "hub_old_mm",
    "hub_diameter_mm",
    "axle_diameter_mm",
];
pub(super) struct Wheels {
    selected: &'static str,
}
impl Default for Wheels {
    fn default() -> Self {
        Self { selected: "rear" }
    }
}
impl Wheels {
    pub(super) fn select(&mut self, part: &'static str) {
        self.selected = part;
    }
}
impl Area for Wheels {
    fn id(&self) -> &'static str {
        "wheels"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Wheels]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        let wheels = cx.project.document()["wheels"].clone();
        if !wheels.is_object() {
            let mut changes = Edits::default();
            for key in ["front_bsd", "rear_bsd", "front_tire_height", "rear_tire_height", "rear_tire_width"] {
                changes.number(
                    ui,
                    cx.tr,
                    &cx.project.preview()["effective_geometry"],
                    key,
                    &format!("geometry.field.{key}"),
                );
            }
            if !changes.changes.is_empty() {
                let result = cx.project.apply(Value::Object(changes.changes), Some("components.frame-wheels"));
                cx.report(result, None);
            }
            if changes.ended {
                cx.project.end_gesture();
            }
            return;
        }
        ui.weak(cx.t("geometry.review.mountedWheelHint"));
        ui.horizontal(|ui| {
            for side in ["front", "rear"] {
                let w = &wheels[side];
                let hint = cx.tr.f(
                    if w["tire_basis"] == "measured" { "wheel.measuredTitle" } else { "wheel.studyTitle" },
                    &[("label", w["tire_label"].as_str().unwrap_or_default())],
                );
                ui.selectable_value(&mut self.selected, side, cx.t(&format!("wheel.{side}"))).on_hover_text(hint);
            }
        });
        let mut visible = cx.project.wheel_visible(self.selected);
        if ui.checkbox(&mut visible, cx.t("wheel.visibility")).changed() {
            let result = cx.project.set_wheel_visible(self.selected, visible);
            cx.report(result, None);
        }
        let mut edits = Edits::default();
        for key in FIELDS {
            edits.number(ui, cx.tr, &wheels[self.selected], key, &format!("wheel.{key}"));
        }
        if !edits.changes.is_empty() {
            let result = cx.project.edit(
                "project.geometry",
                json!({"wheel_changes":{self.selected:edits.changes}}),
                Some(&format!("components.wheel.{}.{}", self.selected, edits.group.unwrap_or_default())),
            );
            cx.report(result, None);
        }
        if edits.ended {
            cx.project.end_gesture();
        }
        let ground = &cx.project.preview()["ground"];
        if ground.is_object() {
            let compression = &cx.project.preview()["front_end"]["suspension"]["compression_mm"];
            let pose = if compression.is_number() {
                format!(" · {}", cx.tr.f("wheel.forkCompression", &[("value", &compression.to_string())]))
            } else {
                String::new()
            };
            message(
                ui,
                cx,
                "wheel.groundHeight",
                &[("height", decimal(&ground["bb_height_mm"], cx.tr)), ("pose", pose)],
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{i18n::I18n, project::road};
    #[test]
    fn wheel_fields_use_studio_keys() {
        for key in FIELDS {
            assert!(I18n::has(&format!("wheel.{key}")));
        }
    }
    #[test]
    fn visibility_is_a_view_preference_and_survives_edits_and_view_changes() {
        let mut p = road();
        p.edit("assembly.front_end", json!({}), None).unwrap();
        let path = std::env::temp_dir().join(format!("bikecraft-component-visibility-{}.json", std::process::id()));
        p.save(&path).unwrap();
        p.set_wheel_visible("front", false).unwrap();
        assert!(!p.is_modified());
        assert!(p.preview()["svg"].as_str().unwrap().contains("data-wheel=\"wheel.front\" visibility=\"hidden\""));
        p.edit("project.geometry", json!({"front_end_changes":{"stem_length_mm":110}}), None).unwrap();
        assert!(!p.wheel_visible("front"));
        p.undo().unwrap();
        assert!(!p.is_modified());
        p.set_view(crate::project::View::Cockpit).unwrap();
        p.set_view(crate::project::View::Side).unwrap();
        assert!(p.preview()["svg"].as_str().unwrap().contains("visibility=\"hidden\""));
        p.set_wheel_visible("front", true).unwrap();
        assert!(!p.preview()["svg"].as_str().unwrap().contains("visibility=\"hidden\""));
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn wheels_edit_independently_and_reject_incompatible_diameters() {
        let mut p = road();
        p.edit("assembly.front_end", json!({}), None).unwrap();
        let rear = p.document()["wheels"]["rear"].clone();
        p.edit(
            "project.geometry",
            json!({"wheel_changes":{"front":{"tire_height_mm":35.0,"tire_width_mm":35.0}}}),
            None,
        )
        .unwrap();
        assert_eq!(p.document()["wheels"]["front"]["tire_height_mm"], 35.0);
        assert_eq!(p.document()["wheels"]["rear"], rear);
        let before = p.document().clone();
        assert!(p.edit("project.geometry", json!({"wheel_changes":{"front":{"rim_bsd_mm":500}}}), None).is_err());
        assert_eq!(*p.document(), before);
        p.undo().unwrap();
        assert_ne!(p.document()["wheels"]["front"]["tire_height_mm"], 35.0);
    }
}
