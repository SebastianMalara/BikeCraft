//! Destination of the geometry hand-mode link. The three Studio grip-point
//! controls edit the mounted front end through the same core transaction.
use super::{
    construction as c,
    geometry::HAND_CONTACT,
    model::{self, Snapshot},
};
use crate::{
    area::{Area, Cx, Request},
    i18n::I18n,
};
use eframe::egui;
use serde_json::{json, Map, Value};

#[derive(Default)]
pub struct HandContact {
    open: bool,
    focus: bool,
    draft: Value,
    error: String,
    seen: Option<(u64, u64)>,
}

fn editable(document: &Value) -> bool {
    document["front_end"].is_object() && !document["special_frame"].is_object()
}

fn current(document: &Value) -> Value {
    let front = &document["front_end"];
    json!({
        "drop_hand_position":front["drop_hand_position"].as_str().unwrap_or("hoods"),
        "hand_offset_x_mm":c::num(front,"hand_offset_x_mm",0.0),
        "hand_offset_z_mm":c::num(front,"hand_offset_z_mm",0.0),
    })
}

fn payload(draft: &Value, drop: bool, tr: &I18n) -> Result<Value, String> {
    let mut changes = Map::new();
    for key in ["hand_offset_x_mm", "hand_offset_z_mm"] {
        let value = draft[key]
            .as_f64()
            .filter(|value| c::bounded(*value, -150.0, 150.0))
            .ok_or_else(|| tr.t("geometry.invalid"))?;
        changes.insert(key.into(), json!(value));
    }
    if drop {
        let position = draft["drop_hand_position"]
            .as_str()
            .filter(|position| ["tops", "hoods", "drops"].contains(position))
            .ok_or_else(|| tr.t("geometry.invalid"))?;
        changes.insert("drop_hand_position".into(), json!(position));
    }
    Ok(json!({"front_end_changes":changes}))
}

impl Area for HandContact {
    fn id(&self) -> &'static str {
        "frame-hand-contact"
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if !matches!(request,Request::Open(id) if id==HAND_CONTACT) {
            return false;
        }
        if editable(cx.project.document()) {
            self.draft = current(cx.project.document());
            self.error.clear();
            self.open = true;
            self.focus = true;
            self.seen = Some((cx.project.generation(), cx.project.revision()));
        }
        true
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        *self = Self::default();
    }
    fn poll(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        if !editable(cx.project.document()) {
            self.open = false;
            return;
        }
        let now = (cx.project.generation(), cx.project.revision());
        if self.seen != Some(now) {
            self.draft = current(cx.project.document());
            self.error.clear();
            self.seen = Some(now);
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        let drop = cx.project.document()["front_end"]["handlebar_kind"] == "drop";
        let mut changed = false;
        let mut ended = false;
        let response = egui::Modal::new(egui::Id::new("frame-hand-contact")).show(cx.egui, |ui| {
            ui.set_width(440.0);
            ui.heading(cx.t("front.handContact"));
            if drop {
                ui.label(cx.t("front.handPosition"));
                let mut position = self.draft["drop_hand_position"].as_str().unwrap_or("hoods").to_string();
                let response = egui::ComboBox::from_id_salt("frame-drop-hand-position")
                    .selected_text(cx.t(&format!("front.{position}")))
                    .show_ui(ui, |ui| {
                        for value in ["tops", "hoods", "drops"] {
                            changed |= ui
                                .selectable_value(&mut position, value.into(), cx.t(&format!("front.{value}")))
                                .changed();
                        }
                    });
                if self.focus {
                    response.response.request_focus();
                    self.focus = false;
                }
                self.draft["drop_hand_position"] = json!(position);
            }
            for key in ["hand_offset_x_mm", "hand_offset_z_mm"] {
                ui.horizontal(|ui| {
                    let label = ui.label(cx.t(&format!("front.{key}")));
                    let mut value = c::num(&self.draft, key, 0.0);
                    let response = ui
                        .add(egui::DragValue::new(&mut value).speed(0.1).range(-150.0..=150.0).max_decimals(10))
                        .labelled_by(label.id);
                    if self.focus {
                        response.request_focus();
                        self.focus = false;
                    }
                    changed |= response.changed();
                    ended |= response.drag_stopped() || response.lost_focus();
                    self.draft[key] = json!(value);
                });
            }
            ui.weak(cx.t("front.handHelp"));
            c::message(ui, &self.error);
            if ui.button(cx.t("common.close")).clicked() {
                self.open = false;
            }
        });
        if c::cancelled(&response) {
            self.open = false;
        }
        if changed {
            let result = payload(&self.draft, drop, cx.tr).and_then(|payload| {
                cx.project.edit("project.geometry", payload, Some("hand-contact")).map_err(|error| {
                    model::error_message(&error, &Snapshot::new(cx.project.preview(), cx.project.document()), cx.tr)
                })
            });
            match result {
                Ok(()) => {
                    self.error.clear();
                    cx.notify(cx.t("geometry.edited"));
                    self.seen = Some((cx.project.generation(), cx.project.revision()));
                }
                Err(error) => {
                    self.error = error.clone();
                    cx.fail(error);
                }
            }
        }
        if ended || !self.open {
            cx.project.end_gesture();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::road;
    #[test]
    fn flat_and_drop_grip_edits_keep_hand_polar_controls_and_undo() {
        for kind in ["flat", "drop"] {
            let mut p = road();
            p.edit("assembly.front_end", json!({}), None).unwrap();
            p.edit("project.geometry", json!({"front_end_changes":{"handlebar_kind":kind}}), None).unwrap();
            p.edit("project.geometry", json!({"constraints":{"mode":"hand_polar"}}), None).unwrap();
            if let Some(folder) = std::env::var_os("BIKECRAFT_FRAME_FIXTURES") {
                p.save(&std::path::PathBuf::from(folder).join(format!("hand-{kind}.json"))).unwrap();
            }
            let before = p.document().clone();
            let controls = p.preview()["controls"].clone();
            assert!(editable(&before));
            let mut draft = current(&before);
            draft["hand_offset_x_mm"] = json!(12.5);
            draft["hand_offset_z_mm"] = json!(-4.0);
            draft["drop_hand_position"] = json!("drops");
            let changes = payload(&draft, kind == "drop", &I18n::new("en")).unwrap();
            assert_eq!(changes["front_end_changes"].get("drop_hand_position").is_some(), kind == "drop");
            p.edit("project.geometry", changes, None).unwrap();
            for key in ["bb_to_hands", "bb_to_hands_angle"] {
                assert!(
                    (p.preview()["controls"][key].as_f64().unwrap() - controls[key].as_f64().unwrap()).abs() < 0.001
                );
            }
            assert_eq!(p.document()["front_end"]["hand_offset_x_mm"], 12.5);
            p.undo().unwrap();
            assert_eq!(p.document(), &before);
        }
    }
    #[test]
    fn grip_defaults_ranges_and_labels_match_studio() {
        let tr = I18n::new("en");
        let mut draft = current(&json!({"front_end":{}}));
        assert_eq!(draft["drop_hand_position"], "hoods");
        for value in [f64::NEG_INFINITY, -150.1, 150.1] {
            draft["hand_offset_x_mm"] = json!(value);
            assert!(payload(&draft, false, &tr).is_err());
        }
        assert!(!editable(&json!({"front_end":{},"special_frame":{"family":"tandem"}})));
        for key in [
            "front.handContact",
            "front.handPosition",
            "front.handHelp",
            "front.hand_offset_x_mm",
            "front.hand_offset_z_mm",
            "common.close",
        ] {
            assert!(I18n::has(key), "{key}");
        }
    }
}
