use super::controls::{decimal, message, xyz, Edits};
use crate::area::{Area, Cx, Panel};
use eframe::egui;
use serde_json::{json, Value};

pub(super) const GROUPS: &[(&str, &[&str])] = &[
    ("fork", &["steerer_diameter_mm", "fork_blade_diameter_mm", "fork_hub_old_mm"]),
    ("headset", &["upper_headset_stack_mm", "spacer_stack_mm"]),
    (
        "stem",
        &[
            "stem_length_mm",
            "stem_angle_deg",
            "stem_clamp_height_mm",
            "stem_steerer_clamp_diameter_mm",
            "stem_bar_clamp_diameter_mm",
        ],
    ),
    (
        "handlebar",
        &[
            "handlebar_width_mm",
            "handlebar_sweep_deg",
            "handlebar_rise_mm",
            "drop_width_mm",
            "drop_reach_mm",
            "drop_depth_mm",
            "drop_flare_deg",
            "drop_tail_mm",
            "handlebar_clamp_diameter_mm",
        ],
    ),
];
pub(super) struct Cockpit {
    selected: &'static str,
    hand_contact: bool,
    review_axle: bool,
}
impl Default for Cockpit {
    fn default() -> Self {
        Self { selected: "stem", hand_contact: false, review_axle: false }
    }
}
impl Cockpit {
    pub(super) fn reveal_axle(&mut self) {
        self.selected = "fork";
        self.review_axle = true;
    }
    pub(super) fn selection(&self) -> &'static str {
        self.selected
    }
    pub(super) fn reveal_hand_contact(&mut self) {
        self.selected = "handlebar";
        self.hand_contact = true;
    }
    pub(super) fn select(&mut self, part: &'static str) {
        self.selected = part;
    }
}
fn with_defaults(front: &Value) -> Value {
    let mut front = front.clone();
    if let Some(fields) = front.as_object_mut() {
        fields.entry("drop_hand_position").or_insert(json!("hoods"));
        fields.entry("hand_offset_x_mm").or_insert(json!(0));
        fields.entry("hand_offset_z_mm").or_insert(json!(0));
    }
    front
}
impl Area for Cockpit {
    fn id(&self) -> &'static str {
        "cockpit"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Cockpit]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        let front = with_defaults(&cx.project.document()["front_end"]);
        if !front.is_object() {
            if ui.button(cx.t("equipment.attachFront")).clicked() {
                let result = cx.project.edit("assembly.front_end", json!({}), None);
                cx.report(result, Some(cx.t("equipment.addedFront")));
            }
            return;
        }
        ui.weak(cx.t("equipment.frontIntro"));
        ui.horizontal_wrapped(|ui| {
            for (name, _) in GROUPS {
                ui.selectable_value(&mut self.selected, *name, cx.t(&format!("front.{name}")));
            }
        });
        let mut edits = Edits::default();
        let kind = front["handlebar_kind"].as_str().unwrap_or("flat");
        if self.selected == "handlebar" {
            edits.select(
                ui,
                cx.tr,
                &front,
                "handlebar_kind",
                "front.barType",
                &[("flat", "front.flat"), ("drop", "front.drop")],
            );
        }
        for key in GROUPS.iter().find(|(name, _)| *name == self.selected).unwrap().1 {
            if self.selected == "handlebar"
                && ((*key).starts_with("drop_") && kind != "drop"
                    || ["handlebar_width_mm", "handlebar_sweep_deg", "handlebar_rise_mm"].contains(key)
                        && kind != "flat")
            {
                continue;
            }
            edits.number(ui, cx.tr, &front, key, &format!("front.{key}"));
        }
        ui.weak(cx.t(&format!("front.{}Help", if self.selected == "handlebar" { kind } else { self.selected })));
        let resolved = cx.project.preview()["front_end"].clone();
        match self.selected {
            "fork" => {
                xyz(ui, cx, "front.forkDatum", &resolved["datums"]["fork_crown"]);
                let fit = cx.project.preview()["front_hub_fit"].as_str().unwrap_or_default();
                match fit {
                    "matched_old_only" => {
                        ui.label(cx.t("front.hubSpacing"));
                    }
                    "matched_old_and_axle" => {
                        ui.label(cx.t("front.hubAndAxle"));
                    }
                    _ => {}
                }
                egui::CollapsingHeader::new(cx.t("front.axleFit"))
                    .open(if self.review_axle { Some(true) } else { None })
                    .show(ui, |ui| {
                        if self.review_axle {
                            edits.focus = Some("fork_axle_diameter_mm");
                        }
                        let diameter =
                            cx.project.document()["wheels"]["front"]["axle_diameter_mm"].as_f64().unwrap_or(1.);
                        edits.optional_with_default(
                            ui,
                            cx.tr,
                            &front,
                            "fork_axle_diameter_mm",
                            "front.axleDiameter",
                            diameter,
                        );
                        self.review_axle = false;
                        ui.weak(cx.t("front.axleHelp"));
                    });
                ui.collapsing(cx.t("front.suspensionSummary"), |ui| {
                    let previous = if front["suspension"].is_object() { "suspension" } else { "rigid" };
                    let mut fork = Edits::default();
                    fork.select(
                        ui,
                        cx.tr,
                        &json!({"kind":previous}),
                        "kind",
                        "front.forkType",
                        &[("rigid", "front.rigid"), ("suspension", "front.suspension")],
                    );
                    if let Some(kind) = fork.changes.get("kind") {
                        edits.changes.insert(
                            "suspension".into(),
                            if kind == "rigid" { Value::Null } else { json!({"travel_mm":40,"compression_mm":0}) },
                        );
                        edits.ended = true;
                    }
                    if previous == "suspension" {
                        let mut suspension = Edits::default();
                        for key in ["travel_mm", "compression_mm"] {
                            suspension.number(ui, cx.tr, &front["suspension"], key, &format!("front.{key}"));
                        }
                        if !suspension.changes.is_empty() {
                            let mut next = front["suspension"].clone();
                            next.as_object_mut().unwrap().extend(suspension.changes);
                            edits.changes.insert("suspension".into(), next);
                            edits.group = suspension.group;
                        }
                        edits.ended |= suspension.ended;
                        let s = &resolved["suspension"];
                        message(
                            ui,
                            cx,
                            "front.compressionResult",
                            &[
                                ("compression", decimal(&s["compression_percent"], cx.tr)),
                                ("length", decimal(&s["crown_to_axle_mm"], cx.tr)),
                                ("extended", decimal(&s["extended_crown_to_axle_mm"], cx.tr)),
                                ("bottomed", decimal(&s["bottomed_crown_to_axle_mm"], cx.tr)),
                            ],
                        );
                    }
                    ui.weak(cx.t("front.suspensionHelp"));
                });
            }
            "stem" => xyz(ui, cx, "front.stemDatum", &resolved["datums"]["handlebar_center"]),
            "handlebar" => {
                let position = front["drop_hand_position"].as_str().unwrap_or("hoods");
                xyz(
                    ui,
                    cx,
                    &format!("front.{}", if kind == "drop" { position } else { "gripDatum" }),
                    &resolved["datums"]["hand_left"],
                );
                let reveal = self.hand_contact;
                egui::CollapsingHeader::new(cx.t("front.handContact"))
                    .id_salt("hand-contact")
                    .open(if reveal { Some(true) } else { None })
                    .show(ui, |ui| {
                        if reveal {
                            edits.focus = Some(if kind == "drop" { "drop_hand_position" } else { "hand_offset_x_mm" });
                        }
                        if kind == "drop" {
                            edits.select(
                                ui,
                                cx.tr,
                                &front,
                                "drop_hand_position",
                                "front.handPosition",
                                &[("tops", "front.tops"), ("hoods", "front.hoods"), ("drops", "front.drops")],
                            );
                        }
                        for key in ["hand_offset_x_mm", "hand_offset_z_mm"] {
                            edits.bounded(ui, cx.tr, &front, key, &format!("front.{key}"), -150.0..=150.0);
                        }
                        ui.weak(cx.t("front.handHelp"));
                        self.hand_contact = false;
                    });
            }
            _ => {}
        }
        edits.apply(cx, "front_end_changes");
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{i18n::I18n, project::road};
    #[test]
    fn omitted_hand_fields_keep_studios_hoods_default() {
        let mut p = road();
        p.edit("assembly.front_end", json!({}), None).unwrap();
        let front = with_defaults(&p.document()["front_end"]);
        assert_eq!(front["drop_hand_position"], "hoods");
        assert_eq!(front["hand_offset_x_mm"], 0);
        assert_eq!(front["hand_offset_z_mm"], 0);
    }
    #[test]
    fn cockpit_fields_use_studio_keys() {
        for (_, fields) in GROUPS {
            for key in *fields {
                assert!(I18n::has(&format!("front.{key}")), "{key}");
            }
        }
    }
    #[test]
    fn suspension_and_each_drop_hand_position_are_resolved_by_the_core() {
        let mut p = road();
        p.edit(
            "assembly.front_end",
            json!({"changes":{"handlebar_kind":"drop","suspension":{"travel_mm":40,"compression_mm":10}}}),
            None,
        )
        .unwrap();
        let mut points = Vec::new();
        for position in ["tops", "hoods", "drops"] {
            p.edit("project.geometry", json!({"front_end_changes":{"drop_hand_position":position,"hand_offset_x_mm":15,"hand_offset_z_mm":-5}}), None).unwrap();
            points.push(p.preview()["front_end"]["datums"]["hand_left"].clone());
        }
        assert!(points.iter().all(Value::is_array));
        assert_ne!(points[0], points[1]);
        assert_ne!(points[1], points[2]);
        assert_eq!(p.preview()["front_end"]["suspension"]["compression_percent"], 25.0);
        let before = p.document().clone();
        assert!(p
            .edit(
                "project.geometry",
                json!({"front_end_changes":{"suspension":{"travel_mm":40,"compression_mm":45}}}),
                None
            )
            .is_err());
        assert_eq!(*p.document(), before);
    }
}
