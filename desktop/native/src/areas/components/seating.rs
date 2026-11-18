use super::controls::{decimal, message, Edits};
use crate::area::{Area, Cx, Panel};
use crate::i18n::I18n;
use eframe::egui;
use serde_json::{json, Value};

const POST: &[&str] = &["exposed_length_mm", "post_setback_mm", "dropper_compression_mm"];
const POST_ADVANCED: &[&str] = &["post_diameter_mm", "dropper_travel_mm", "insertion_mm", "minimum_insertion_mm"];
const SADDLE: &[&str] = &["saddle_fore_aft_mm", "saddle_tilt_deg"];
const SADDLE_ADVANCED: &[&str] = &["saddle_length_mm", "saddle_width_mm", "saddle_thickness_mm", "rail_to_top_mm"];
const REFERENCES: &[&str] = &["saddle_reference_offset_x_mm", "saddle_reference_offset_z_mm"];

pub(super) struct Seating {
    selected: &'static str,
    dropper: Option<(f64, f64)>,
    independent: Option<[f64; 5]>,
    draft_revision: u64,
    last_revision: u64,
    error: Option<String>,
}
impl Default for Seating {
    fn default() -> Self {
        Self { selected: "post", dropper: None, independent: None, draft_revision: 0, last_revision: 0, error: None }
    }
}
fn control(mode: &str, datums: &Value) -> Value {
    let p = &datums[if mode == "clamp_xy" { "extended_clamp" } else { "extended_saddle_reference" }];
    match mode {
        "manual" => Value::Null,
        "height" => {
            json!({"mode":mode,"height_mm":datums["extended_saddle_reference"].as_array().unwrap().iter().map(|v|v.as_f64().unwrap().powi(2)).sum::<f64>().sqrt()})
        }
        _ => json!({"mode":mode,"x_mm":p[0],"z_mm":p[2]}),
    }
}
fn error_message(tr: &I18n, error: &str, frame_locked: bool) -> String {
    let key = match error {
        "Independent seat fit datum requires bounded coordinates and an upward XZ axis" => "seat.independentInvalid",
        "Saddle position control is unavailable with an independent fit datum" => "seat.independentControl",
        "Saddle position has no unique valid solution" => "seat.noSolution",
        "Saddle position control does not match resolved geometry" => "seat.incompatible",
        "Cannot edit exposed length while saddle position control is active" => "seat.exposureLocked",
        "Cannot edit seat angle while saddle XY control is active" => "seat.angleCalculated",
        _ if error.starts_with("Locked geometry fields cannot change:") && error.contains("seat_angle") => {
            if frame_locked {
                "seat.frameLocked"
            } else {
                "seat.angleLocked"
            }
        }
        _ => return error.to_string(),
    };
    tr.t(key)
}
impl Seating {
    pub(super) fn selection(&self) -> &'static str {
        self.selected
    }
    fn apply(&mut self, cx: &mut Cx, edits: Edits) {
        if !edits.changes.is_empty() {
            let result = cx.project.edit(
                "project.geometry",
                json!({"seating_changes":edits.changes}),
                edits.group.as_deref().map(|_| "components.seating"),
            );
            self.error = result.as_ref().err().map(|e| {
                error_message(
                    cx.tr,
                    e,
                    cx.project.document().get("frame").unwrap_or(cx.project.document())["constraints"]["frame_locked"]
                        == true,
                )
            });
            if let Some(error) = &self.error {
                cx.fail(error);
            }
        }
        if edits.ended {
            cx.project.end_gesture();
        }
    }
    fn position(&mut self, ui: &mut egui::Ui, cx: &Cx, seat: &Value, resolved: &Value, edits: &mut Edits) {
        ui.strong(cx.t("equipment.fullExtension"));
        let position = &seat["position_control"];
        if position.is_object() {
            let mode = position["mode"].as_str().unwrap_or_default();
            ui.weak(cx.t(match mode {
                "height" => "seat.heightHelp",
                "saddle_xy" => "seat.saddleXyHelp",
                _ => "seat.clampXyHelp",
            }));
            let mut targets = Edits::default();
            if mode == "height" {
                targets.number(ui, cx.tr, position, "height_mm", "equipment.saddleHeight");
            } else {
                targets.number(ui, cx.tr, position, "x_mm", "X (mm)");
                targets.number(ui, cx.tr, position, "z_mm", "Z (mm)");
            }
            if !targets.changes.is_empty() {
                let mut next = position.clone();
                next.as_object_mut().unwrap().extend(targets.changes);
                edits.changes.insert("position_control".into(), next);
                edits.group = targets.group;
            }
            edits.ended |= targets.ended;
        }
        ui.collapsing(cx.t("equipment.saddleControls"), |ui| {
            ui.add_enabled_ui(!seat["independent_fit_datum"].is_object(), |ui| {
                let mut selection = Edits::default();
                selection.select(
                    ui,
                    cx.tr,
                    &json!({"mode":position["mode"].as_str().unwrap_or("manual")}),
                    "mode",
                    "equipment.saddleControl",
                    &[
                        ("manual", "equipment.manualExposure"),
                        ("height", "equipment.radialSaddle"),
                        ("saddle_xy", "equipment.saddleXY"),
                        ("clamp_xy", "equipment.clampXY"),
                    ],
                );
                if let Some(mode) = selection.changes.get("mode") {
                    edits
                        .changes
                        .insert("position_control".into(), control(mode.as_str().unwrap(), &resolved["datums"]));
                    edits.ended = true;
                }
            });
            ui.weak(cx.t("equipment.extendedHelp"));
            ui.collapsing(cx.t("equipment.saddleReference"), |ui| {
                for key in REFERENCES {
                    edits.number(ui, cx.tr, seat, key, &format!("seat.{key}"));
                }
                ui.weak(cx.t("equipment.saddleReferenceHelp"));
            });
        });
    }
    fn fields(&self, ui: &mut egui::Ui, cx: &Cx, seat: &Value, fields: &[&str], edits: &mut Edits) {
        for key in fields {
            if key.starts_with("dropper_") && seat["post_kind"] != "dropper" {
                continue;
            }
            let detached = seat["independent_fit_datum"].is_object();
            let controlled = *key == "exposed_length_mm" && seat["position_control"].is_object();
            ui.add_enabled_ui(
                !(controlled || detached && ["insertion_mm", "minimum_insertion_mm"].contains(key)),
                |ui| {
                    edits.number(
                        ui,
                        cx.tr,
                        seat,
                        key,
                        &if controlled { "seat.exposureDerived".to_string() } else { format!("seat.{key}") },
                    );
                },
            );
        }
    }
}
impl Seating {
    pub(super) fn select(&mut self, part: &'static str) {
        self.selected = part;
    }
}
impl Area for Seating {
    fn id(&self) -> &'static str {
        "seating"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Seating]
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        *self = Self::default();
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if self.last_revision != cx.project.revision() {
            self.error = None;
            self.last_revision = cx.project.revision();
        }
        let seat = cx.project.document()["seating"].clone();
        let resolved = cx.project.preview()["seating"].clone();
        if !seat.is_object() {
            if ui.button(cx.t("equipment.attachSeating")).clicked() {
                let result = cx.project.edit("assembly.seating", json!({}), None);
                cx.report(result, Some(cx.t("equipment.addedSaddle")));
            }
            return;
        }
        if seat["post_kind"] == "dropper" {
            self.dropper =
                Some((seat["dropper_travel_mm"].as_f64().unwrap(), seat["dropper_compression_mm"].as_f64().unwrap()));
        }
        ui.weak(cx.t("equipment.seatingIntro"));
        let detached = seat["independent_fit_datum"].is_object();
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.selected,
                "post",
                cx.t(if detached { "seat.independentParameters" } else { "equipment.post" }),
            );
            ui.selectable_value(&mut self.selected, "saddle", cx.t("panel.seating"));
        });
        ui.label(cx.t("equipment.currentSaddle"));
        for (label, metric) in [
            ("equipment.saddleRadial", "saddle_height_mm"),
            ("equipment.saddleVertical", "saddle_vertical_mm"),
            ("equipment.saddleSetback", "saddle_setback_mm"),
        ] {
            ui.horizontal(|ui| {
                ui.label(cx.t(label));
                message(ui, cx, "equipment.measurement", &[("value", decimal(&resolved["metrics"][metric], cx.tr))]);
            });
        }
        if let Some(status) = resolved["metrics"]["available_insertion"].as_str() {
            ui.label(cx.t(&format!("seat.{status}")));
        }
        let mut edits = Edits::default();
        if seat["position_control"].is_object() {
            self.position(ui, cx, &seat, &resolved, &mut edits);
        }
        if self.selected == "post" {
            edits.select(
                ui,
                cx.tr,
                &seat,
                "post_kind",
                "seat.post_kind",
                &[("rigid", "seat.rigid"), ("dropper", "seat.dropper")],
            );
            if let Some(kind) = edits.changes.get("post_kind") {
                let (travel, compression) = if kind == "rigid" {
                    (0.0, 0.0)
                } else {
                    self.dropper
                        .unwrap_or(((seat["exposed_length_mm"].as_f64().unwrap() - 10.0).clamp(0.0, 100.0), 0.0))
                };
                edits.changes.insert("dropper_travel_mm".into(), json!(travel));
                edits.changes.insert("dropper_compression_mm".into(), json!(compression));
            }
            self.fields(ui, cx, &seat, POST, &mut edits);
            ui.weak(cx.t(if detached { "seat.independentPostHelp" } else { "seat.postHelp" }));
            ui.weak(cx.t("seat.kindHelp"));
            ui.collapsing(cx.t(if detached { "seat.independentAdvanced" } else { "seat.postAdvanced" }), |ui| {
                self.fields(ui, cx, &seat, POST_ADVANCED, &mut edits);
                ui.add_enabled_ui(!detached, |ui| {
                    edits.optional(ui, cx.tr, &seat, "free_insertion_depth_mm", "seat.free_insertion_depth_mm");
                });
                ui.weak(cx.t("seat.depthHelp"));
                if !detached {
                    message(
                        ui,
                        cx,
                        "seat.totalLength",
                        &[("length", decimal(&resolved["metrics"]["total_length_mm"], cx.tr))],
                    );
                }
            });
        } else {
            self.fields(ui, cx, &seat, SADDLE, &mut edits);
            ui.weak(cx.t("seat.saddleHelp"));
            ui.collapsing(cx.t("seat.saddleAdvanced"), |ui| {
                self.fields(ui, cx, &seat, SADDLE_ADVANCED, &mut edits);
            });
        }
        if !seat["position_control"].is_object() {
            self.position(ui, cx, &seat, &resolved, &mut edits);
        }
        ui.collapsing(cx.t("seat.independentTitle"), |ui| {
            ui.weak(cx.t("seat.independentHelp"));
            if self.independent.is_none() || self.draft_revision != cx.project.revision() {
                let origin =
                    seat["independent_fit_datum"].get("origin_mm").unwrap_or(&resolved["datums"]["seat_axis_origin"]);
                let axis = seat["independent_fit_datum"].get("axis").unwrap_or(&resolved["datums"]["seat_axis"]);
                self.independent = Some([
                    origin[0].as_f64().unwrap_or(0.0),
                    origin[1].as_f64().unwrap_or(0.0),
                    origin[2].as_f64().unwrap_or(0.0),
                    axis[0].as_f64().unwrap_or(0.0),
                    axis[2].as_f64().unwrap_or(1.0),
                ]);
                self.draft_revision = cx.project.revision();
            }
            let draft = self.independent.as_mut().unwrap();
            for (i, key) in [
                "seat.independentX",
                "seat.independentY",
                "seat.independentZ",
                "seat.independentAxisX",
                "seat.independentAxisZ",
            ]
            .iter()
            .enumerate()
            {
                ui.horizontal(|ui| {
                    ui.label(cx.t(key));
                    ui.add(egui::DragValue::new(&mut draft[i]).speed(0.1));
                });
            }
            if ui.button(cx.t("seat.independentApply")).clicked() {
                let [x, y, z, ax, az] = *draft;
                edits.changes.insert("independent_fit_datum".into(), json!({"origin_mm":[x,y,z],"axis":[ax,0,az]}));
                edits.changes.insert("position_control".into(), Value::Null);
                edits.ended = true;
            }
            if detached && ui.button(cx.t("seat.independentRestore")).clicked() {
                edits.changes.insert("independent_fit_datum".into(), Value::Null);
                edits.ended = true;
            }
        });
        self.apply(cx, edits);
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::road;
    #[test]
    fn seating_fields_use_studio_keys() {
        for key in POST.iter().chain(POST_ADVANCED).chain(SADDLE).chain(SADDLE_ADVANCED).chain(REFERENCES) {
            assert!(I18n::has(&format!("seat.{key}")), "{key}");
        }
    }
    #[test]
    fn position_modes_start_at_full_extension_and_survive_compression() {
        let mut p = road();
        p.edit(
            "assembly.seating",
            json!({"changes":{"post_kind":"dropper","dropper_travel_mm":100,"dropper_compression_mm":20}}),
            None,
        )
        .unwrap();
        for mode in ["height", "saddle_xy", "clamp_xy", "manual"] {
            let target = control(mode, &p.preview()["seating"]["datums"]);
            p.edit("project.geometry", json!({"seating_changes":{"position_control":target}}), None).unwrap();
            assert_eq!(p.document()["seating"]["position_control"], target);
        }
        p.edit("project.geometry", json!({"seating_changes":{"independent_fit_datum":{"origin_mm":[0,0,500],"axis":[-0.3,0,1]},"position_control":null}}), None).unwrap();
        assert!(p.document()["seating"]["independent_fit_datum"].is_object());
        let before = p.document().clone();
        assert!(p
            .edit(
                "project.geometry",
                json!({"seating_changes":{"position_control":{"mode":"height","height_mm":700}}}),
                None
            )
            .is_err());
        assert_eq!(*p.document(), before);
        assert_ne!(
            error_message(&I18n::new("it"), "Saddle position has no unique valid solution", false),
            "Saddle position has no unique valid solution"
        );
    }
}
