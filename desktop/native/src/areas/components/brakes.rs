use super::controls::{edit_error, message, number, Edits};
use crate::area::{Area, Cx, Panel};
use eframe::egui;
use serde_json::{json, Map, Value};

type Field = (&'static str, &'static str, f64, f64);
const DISC: &[Field] = &[
    ("rotor_diameter_mm", "brake.rotorDiameter", 120., 240.),
    ("caliper_angle_deg", "brake.caliperAngle", -180., 180.),
];
const DISC_ADVANCED: &[Field] = &[
    ("rotor_thickness_mm", "brake.rotorThickness", 1., 4.),
    ("track_width_mm", "brake.trackWidth", 5., 30.),
    ("rotor_inset_mm", "brake.rotorInset", 2., 40.),
    ("mount_inset_mm", "brake.mountInset", 0., 40.),
    ("mount_radius_mm", "brake.mountRadius", 25., 180.),
];
const CALIPER: &[Field] = &[
    ("radial_length_mm", "brake.caliperRadial", 10., 50.),
    ("cheek_thickness_mm", "brake.caliperCheek", 2., 20.),
    ("tangential_width_mm", "brake.caliperWidth", 10., 100.),
];
const RIM: &[Field] = &[("mount_radius_mm", "brake.rimRadius", 120., 450.), ("pad_drop_mm", "brake.padDrop", 0., 35.)];
const RIM_ADVANCED: &[Field] = &[
    ("angle_deg", "brake.rimAngle", -180., 180.),
    ("mount_setback_mm", "brake.rimSetback", -60., 60.),
    ("pad_gap_mm", "brake.padGap", 0., 12.),
    ("pad_height_mm", "brake.padHeight", 3., 16.),
    ("pad_length_mm", "brake.padLength", 20., 70.),
];
const HARDWARE: &[Field] = &[
    ("stud_diameter_mm", "brake.studDiameter", 0.01, 30.),
    ("stud_length_mm", "brake.studLength", 0.01, 100.),
    ("stud_threaded_length_mm", "brake.studThread", 0.01, 100.),
    ("nut_head_diameter_mm", "brake.nutHead", 0.01, 60.),
    ("nut_barrel_diameter_mm", "brake.nutBarrel", 0.01, 60.),
    ("nut_barrel_length_mm", "brake.nutLength", 0.01, 100.),
    ("nut_thread_depth_mm", "brake.nutThread", 0.01, 100.),
    ("min_engagement_mm", "brake.minEngagement", 0.01, 100.),
];
const FIT_LABELS: &[(&str, &str)] = &[
    ("missing_nut_seat", "brake.noNutSeat"),
    ("nut_seat_on_brake_face", "brake.sameFace"),
    ("hardware_unknown", "brake.hardwareUnknown"),
    ("interference", "brake.interference"),
    ("no_bearing_overlap", "brake.noOverlap"),
    ("no_radial_thread_overlap", "brake.noThreadOverlap"),
    ("insufficient_engagement", "brake.insufficient"),
    ("within_declared_dimensions", "brake.fit"),
];

#[derive(Default)]
struct HardwareDraft {
    source: Value,
    values: [String; 11],
    shape: String,
    error: Option<String>,
}
impl HardwareDraft {
    fn sync(&mut self, source: &Value) {
        if self.source == *source {
            return;
        }
        self.source = source.clone();
        for (i, (key, ..)) in HARDWARE.iter().enumerate() {
            self.values[i] = source[key].as_f64().map(|v| v.to_string()).unwrap_or_default();
        }
        self.values[8] = source["nut_bore_depth_mm"].as_f64().map(|v| v.to_string()).unwrap_or_default();
        for (i, key) in ["head_height_mm", "bore_diameter_mm"].iter().enumerate() {
            self.values[9 + i] = source["nut_shape"][key].as_f64().map(|v| v.to_string()).unwrap_or_default();
        }
        self.shape = source["nut_shape"]["bore_kind"].as_str().unwrap_or_default().into();
        self.error = None;
    }
    fn measured(&self) -> Result<Value, &'static str> {
        let mut result = Map::new();
        let mut n = [0.; 11];
        for (i, (key, _, min, max)) in HARDWARE.iter().enumerate() {
            n[i] = self.values[i].parse::<f64>().map_err(|_| "brake.positiveValues")?;
            if !n[i].is_finite() || !(*min..=*max).contains(&n[i]) {
                return Err("brake.positiveValues");
            }
            result.insert((*key).into(), json!(n[i]));
        }
        let bore = self.shape != "through" && (!self.values[8].is_empty() || self.shape == "blind");
        if bore {
            n[8] = self.values[8].parse::<f64>().map_err(|_| "brake.positiveValues")?;
            if !n[8].is_finite() || !(0.01..=100.).contains(&n[8]) {
                return Err("brake.positiveValues");
            }
            result.insert("nut_bore_depth_mm".into(), json!(n[8]));
        }
        if n[2] > n[1] || n[4] > n[3] || bore && n[8] < n[6] {
            return Err("brake.invalidThreads");
        }
        if !self.shape.is_empty() {
            for (i, value) in n.iter_mut().enumerate().skip(9) {
                *value = self.values[i].parse::<f64>().map_err(|_| "brake.positiveValues")?;
                if !value.is_finite() || !(0.01..=60.).contains(value) {
                    return Err("brake.positiveValues");
                }
            }
            let length = n[9] + n[5];
            if n[10] >= n[4] - 0.02
                || n[3] <= n[4] + 0.02
                || if self.shape == "blind" { n[8] >= length - 0.01 } else { n[6] > length }
            {
                return Err("brake.invalidBore");
            }
            result.insert(
                "nut_shape".into(),
                json!({"bore_kind":self.shape,"head_height_mm":n[9],"bore_diameter_mm":n[10]}),
            );
        }
        Ok(Value::Object(result))
    }
}
#[derive(Default)]
pub(super) struct Brakes {
    kinds: [String; 2],
    hardware: HardwareDraft,
}
fn fields(ui: &mut egui::Ui, cx: &Cx, current: &Value, definitions: &[Field], edits: &mut Edits, bridge: bool) {
    for (key, title, min, max) in definitions {
        if bridge && ["mount_radius_mm", "mount_setback_mm", "angle_deg"].contains(key) {
            continue;
        }
        edits.bounded(ui, cx.tr, current, key, title, *min..=*max);
    }
}
/// Switching to manual retains the actual automatic pose, as Studio does.
fn placement_change(automatic: bool, resolved: &Value) -> Value {
    if automatic {
        Value::Null
    } else {
        resolved["caliper_angle_deg"].clone()
    }
}
impl Brakes {
    fn bridge(&mut self, ui: &mut egui::Ui, cx: &Cx, current: &Value, report: &Value, edits: &mut Edits) {
        ui.collapsing(cx.t("brake.bridge"), |ui| {
            let mut selection = Edits::default();
            let config = json!({"bridge":current["bridge"].as_str().unwrap_or_default(),"body_side":current["body_side"].as_str().unwrap_or("positive")});
            selection.select(ui, cx.tr, &config, "bridge", "brake.rearReference", &[("","brake.free"),("seat_bridge","brake.seatBridge"),("chain_bridge","brake.chainBridge")]);
            if current.is_object() {
                selection.select(ui, cx.tr, &config, "body_side", "brake.face", &[("positive","brake.positive"),("negative","brake.negative")]);
                ui.weak(cx.t("brake.faceHelp"));
            }
            if !selection.changes.is_empty() {
                let mut next = if current.is_object() {current.clone()} else {config};
                next.as_object_mut().unwrap().extend(selection.changes);
                if next["bridge"] == "" { next = Value::Null; }
                edits.changes.insert("bridge_mount".into(), next); edits.ended = true;
            }
            let status = report["status"].as_str().unwrap_or_default();
            if status == "attached" {
                let fit = FIT_LABELS.iter().find(|(key,_)| Some(*key) == report["hardware_fit"]["status"].as_str()).map(|(_, label)|cx.t(label));
                message(ui, cx, if fit.is_some() {"brake.axleToFaceFit"} else {"brake.axleToFace"}, &[("distance",number(&report["axle_to_body_face_xz_mm"], cx.tr)),("fit",fit.unwrap_or_default())]);
            } else if let Some(key) = match status { "missing_bridge"=>Some("brake.noBridge"),"missing_hole"=>Some("brake.noHole"),"undefined_orientation"=>Some("brake.noOrientation"),_=>None } { ui.label(cx.t(key)); }
            if !current.is_object() { return; }
            self.hardware.sync(&current["hardware"]);
            ui.collapsing(cx.t("brake.hardware"), |ui| {
                ui.weak(cx.t("brake.hardwareHelp"));
                for (i, (_, title, ..)) in HARDWARE.iter().enumerate() {
                    ui.label(cx.t(title)); ui.text_edit_singleline(&mut self.hardware.values[i]);
                }
                if self.hardware.shape != "through" { ui.label(cx.t("brake.blindDepth")); ui.text_edit_singleline(&mut self.hardware.values[8]); }
                ui.collapsing(cx.t("brake.nutShape"), |ui| {
                    let mut shape = Edits::default();
                    shape.select(ui, cx.tr, &json!({"shape":self.hardware.shape}), "shape", "brake.boreType", &[("","brake.noShape"),("through","brake.through"),("blind","brake.blind")]);
                    if let Some(kind) = shape.changes.get("shape") { self.hardware.shape = kind.as_str().unwrap().into(); }
                    if !self.hardware.shape.is_empty() {
                        for (i, label) in ["brake.headHeight","brake.boreDiameter"].iter().enumerate() {
                            ui.label(cx.t(label)); ui.text_edit_singleline(&mut self.hardware.values[i+9]);
                        }
                    }
                    ui.weak(cx.t("brake.shapeHelp"));
                });
                let fit = &report["hardware_fit"];
                if fit["engagement_mm"].is_number() {
                    let bottom = if fit["blind_bottom_clearance_mm"].is_number() { cx.tr.f("brake.bottom", &[("value", &number(&fit["blind_bottom_clearance_mm"], cx.tr))]) } else { String::new() };
                    message(ui, cx, "brake.fitValues", &[("engagement",number(&fit["engagement_mm"], cx.tr)),("minimum",number(&fit["min_engagement_mm"], cx.tr)),("stud",number(&fit["stud_radial_clearance_mm"], cx.tr)),("barrel",number(&fit["nut_barrel_radial_clearance_mm"], cx.tr)),("head",number(&fit["nut_head_radial_clearance_mm"], cx.tr)),("bottom",bottom)]);
                }
                if ui.button(cx.t("brake.applyHardware")).clicked() {
                    match self.hardware.measured() {
                        Ok(measured) => {
                            let mut next = current.clone(); next["hardware"] = measured;
                            edits.changes.insert("bridge_mount".into(), next); edits.ended = true; self.hardware.error = None;
                        }
                        Err(key) => self.hardware.error = Some(cx.t(key)),
                    }
                }
                if ui.add_enabled(current["hardware"].is_object(), egui::Button::new(cx.t("brake.clearHardware"))).clicked() {
                    let mut next = current.clone(); next.as_object_mut().unwrap().remove("hardware");
                    edits.changes.insert("bridge_mount".into(), next); edits.ended = true;
                }
                if let Some(error) = &self.hardware.error { ui.colored_label(ui.visuals().error_fg_color, error); }
            });
        });
    }
}
impl Area for Brakes {
    fn id(&self) -> &'static str {
        "brakes"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Wheels]
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        *self = Self::default();
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        egui::CollapsingHeader::new(cx.t("brake.panel")).default_open(true).show(ui, |ui| {
            ui.weak(cx.t("brake.intro"));
            for (i, side) in ["front", "rear"].iter().enumerate() {
                ui.push_id(side, |ui| {
                    egui::CollapsingHeader::new(cx.t(&format!("brake.{side}"))).default_open(true).show(ui, |ui| {
                        let current = cx.project.document()["brakes"][side].clone();
                        let mounted = current.is_object();
                        if mounted { self.kinds[i] = current["kind"].as_str().unwrap_or("disc").into(); }
                        else if self.kinds[i].is_empty() { self.kinds[i] = "disc".into(); }
                        let mut kind = Edits::default();
                        kind.select(ui, cx.tr, &json!({"kind":self.kinds[i]}), "kind", "brake.type", &[("disc","brake.disc"),("rim","brake.rim")]);
                        let mut edits = Edits::default();
                        if let Some(next) = kind.changes.get("kind") {
                            self.kinds[i] = next.as_str().unwrap().into();
                            if mounted { edits.changes.insert("kind".into(), next.clone()); edits.ended = true; }
                        }
                        let rim = self.kinds[i] == "rim";
                        if mounted && kind.changes.is_empty() {
                            let solved = cx.project.preview()["brakes"]["sides"][side].clone();
                            let bridge = current["bridge_mount"].is_object();
                            if rim {
                                edits.select(ui, cx.tr, &current, "mount_family", "brake.rimMount", &[("central","brake.central"),("cantilever","brake.cantilever")]);
                                fields(ui,cx,&current,RIM,&mut edits,bridge);
                                if current["mount_family"] == "cantilever" { edits.bounded(ui,cx.tr,&current,"boss_spacing_mm","brake.bossSpacing",40.0..=130.0); }
                                message(ui,cx,"brake.radialReach",&[("value",number(&solved["signed_radial_reach_mm"], cx.tr)),("alignment",cx.t(if solved["pad_rim_alignment"] == "overhang" {"brake.overhang"} else {"brake.aligned"}))]);
                                ui.weak(cx.t("brake.rimHelp"));
                                ui.collapsing(cx.t("brake.padDimensions"),|ui|fields(ui,cx,&current,RIM_ADVANCED,&mut edits,bridge));
                                if *side == "rear" && current["mount_family"] == "central" { self.bridge(ui,cx,&current["bridge_mount"],&solved["bridge_mount"],&mut edits); }
                            } else {
                                fields(ui,cx,&current,&DISC[..1],&mut edits,false);
                                let mut automatic = current["caliper_angle_deg"].is_null();
                                if ui.checkbox(&mut automatic, cx.t("brake.automaticPlacement")).changed() {
                                    edits.changes.insert("caliper_angle_deg".into(), placement_change(automatic, &solved));
                                    edits.ended = true;
                                }
                                let mut displayed = current.clone();
                                displayed["caliper_angle_deg"] = current.get("caliper_angle_deg").filter(|v| v.is_number())
                                    .unwrap_or(&solved["caliper_angle_deg"]).clone();
                                ui.add_enabled_ui(!automatic, |ui| {
                                    fields(ui,cx,&displayed,&DISC[1..],&mut edits,false);
                                });
                                ui.weak(cx.t("brake.automaticHelp"));
                                let mounts: Vec<_> = [("flat_mount","Flat mount"),("flat_thru","Flat thru-bolt"),("post_mount","Post mount"),("is_mount","International Standard")].into_iter().filter(|(id,_)|*id != "flat_thru" || *side == "front").collect();
                                edits.select(ui,cx.tr,&current,"mount_family","brake.mountFamily",&mounts);
                                let mut adapter = Edits::default();
                                adapter.select(ui,cx.tr,&json!({"adapter":if current["adapter"] == true {"true"} else {"false"}}),"adapter","brake.adapter",&[("false","common.absent"),("true","brake.generic")]);
                                if let Some(value) = adapter.changes.get("adapter") { edits.changes.insert("adapter".into(),json!(value == "true")); edits.ended = true; }
                                if solved["bolt_spacing_mm"].is_number() { message(ui,cx,"brake.pitch",&[("value",number(&solved["bolt_spacing_mm"], cx.tr))]); }
                                ui.collapsing(cx.t("brake.discDimensions"),|ui| {
                                    fields(ui,cx,&current,DISC_ADVANCED,&mut edits,false);
                                    ui.collapsing(cx.t("brake.caliperEnvelope"),|ui| {
                                        let envelope = current.get("caliper_envelope").filter(|v|v.is_object()).cloned().unwrap_or(json!({"radial_length_mm":16,"cheek_thickness_mm":6,"tangential_width_mm":34}));
                                        let mut dimensions = Edits::default(); fields(ui,cx,&envelope,CALIPER,&mut dimensions,false);
                                        if !dimensions.changes.is_empty() {
                                            let mut next = envelope; next.as_object_mut().unwrap().extend(dimensions.changes);
                                            edits.changes.insert("caliper_envelope".into(),next); edits.group = dimensions.group;
                                        }
                                        edits.ended |= dimensions.ended; ui.weak(cx.t("brake.caliperEnvelopeHelp"));
                                    });
                                    ui.weak(cx.t("brake.discHelp"));
                                });
                            }
                        }
                        let toggle = ui.button(cx.t(if mounted {"brake.remove"} else {"brake.add"})).clicked();
                        if toggle || !edits.changes.is_empty() {
                            let changes = if toggle { if mounted {Value::Null} else if rim {json!({"kind":"rim"})} else {json!({})} } else {Value::Object(edits.changes)};
                            let group = edits.group.map(|key|format!("components.brake.{side}.{key}"));
                            let result = cx.project.edit("assembly.brakes",json!({"changes":{*side:changes}}),group.as_deref());
                            let frame=cx.project.document().get("frame").unwrap_or(cx.project.document());
                            let result=result.map_err(|error|edit_error(cx.tr,&error,frame["constraints"]["frame_locked"]==true));
                            cx.report(result,None);
                        }
                        if toggle || edits.ended { cx.project.end_gesture(); }
                    });
                });
            }
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{i18n::I18n, project::road};
    #[test]
    fn automatic_and_manual_caliper_placement_follow_studio_for_every_mount() {
        for family in ["flat_mount", "flat_thru", "post_mount", "is_mount"] {
            let mut p = road();
            p.edit("assembly.front_end", json!({}), None).unwrap();
            let rear = if family == "flat_thru" { "flat_mount" } else { family };
            p.edit(
                "assembly.brakes",
                json!({"changes":{"front":{"mount_family":family},"rear":{"mount_family":rear}}}),
                None,
            )
            .unwrap();
            for side in ["front", "rear"] {
                let report = p.preview()["brakes"]["sides"][side].clone();
                assert_eq!(report["placement"], "automatic");
                let angle = placement_change(false, &report);
                assert!(angle.is_number());
                p.edit("assembly.brakes", json!({"changes":{side:{"caliper_angle_deg":angle}}}), None).unwrap();
                assert_eq!(p.preview()["brakes"]["sides"][side]["placement"], "manual");
                assert_eq!(p.preview()["brakes"]["sides"][side]["caliper_angle_deg"], angle);
                p.edit(
                    "assembly.brakes",
                    json!({"changes":{side:{"caliper_angle_deg":placement_change(true,&report)}}}),
                    None,
                )
                .unwrap();
                assert_eq!(p.preview()["brakes"]["sides"][side]["placement"], "automatic");
                p.undo().unwrap();
                assert_eq!(p.document()["brakes"][side]["caliper_angle_deg"], angle);
                p.redo().unwrap();
                assert!(p.document()["brakes"][side]["caliper_angle_deg"].is_null());
            }
        }
    }
    #[test]
    fn brake_fields_use_studio_keys() {
        for (_, key, ..) in
            DISC.iter().chain(DISC_ADVANCED).chain(CALIPER).chain(RIM).chain(RIM_ADVANCED).chain(HARDWARE)
        {
            assert!(I18n::has(key), "{key}");
        }
    }
    fn measured() -> HardwareDraft {
        HardwareDraft {
            values: ["6", "35", "30", "12", "8", "12", "10", "6", "", "4", "5"].map(String::from),
            shape: "through".into(),
            ..Default::default()
        }
    }
    #[test]
    fn hardware_validation_matches_studio_including_blind_and_through_bores() {
        let mut h = measured();
        assert!(h.measured().is_ok());
        h.values[2] = "40".into();
        assert_eq!(h.measured(), Err("brake.invalidThreads"));
        h.values[2] = "30".into();
        h.values[10] = "8".into();
        assert_eq!(h.measured(), Err("brake.invalidBore"));
        h.values[10] = "5".into();
        h.shape = "blind".into();
        assert_eq!(h.measured(), Err("brake.positiveValues"));
        h.values[8] = "14".into();
        assert!(h.measured().is_ok());
        h.values[8] = "16".into();
        assert_eq!(h.measured(), Err("brake.invalidBore"));
        h.values[0] = "NaN".into();
        assert_eq!(h.measured(), Err("brake.positiveValues"));
    }
    #[test]
    fn rear_bridge_hardware_is_applied_and_reports_real_attachment_fit() {
        let mut p = road();
        p.edit("project.rear_triangle", json!({}), None).unwrap();
        let mut rear = p.document()["geometry"]["rear_triangle"].clone();
        rear["bridges"] = json!({"seat_bridge":{
            "axle_to_hole_face_xz_mm":330,"diameter_mm":16,"normal_diameter_mm":10,
            "wall_mm":1.5,"rise_mm":8,"brake_hole_diameter_mm":6,
            "brake_nut_recess":{"side":"negative","diameter_mm":8.2,"depth_mm":1.15}
        }});
        p.edit("project.rear_triangle", json!({"configuration":rear}), None).unwrap();
        let hardware = json!({"stud_diameter_mm":5.5,"stud_length_mm":12,"stud_threaded_length_mm":10,
            "nut_head_diameter_mm":7.9,"nut_barrel_diameter_mm":5.7,"nut_barrel_length_mm":4,
            "nut_thread_depth_mm":9,"min_engagement_mm":6,"nut_bore_depth_mm":10});
        p.edit(
            "assembly.brakes",
            json!({"changes":{"rear":{"kind":"rim","bridge_mount":{
                "bridge":"seat_bridge","body_side":"positive","hardware":hardware
            }}}}),
            None,
        )
        .unwrap();
        let report = &p.preview()["brakes"]["sides"]["rear"]["bridge_mount"];
        assert_eq!(report["status"], "attached");
        assert!(report["hardware_fit"]["engagement_mm"].is_number());
        let mount = p.document()["brakes"]["rear"]["bridge_mount"].clone();
        p.edit(
            "assembly.brakes",
            json!({"changes":{"rear":{"bridge_mount":{
                "bridge":"seat_bridge","body_side":"positive"
            }}}}),
            None,
        )
        .unwrap();
        assert!(p.document()["brakes"]["rear"]["bridge_mount"]["hardware"].is_null());
        p.undo().unwrap();
        assert_eq!(p.document()["brakes"]["rear"]["bridge_mount"], mount);
        if let Some(folder) = std::env::var_os("BIKECRAFT_COMPONENTS_EVIDENCE_DIR").map(std::path::PathBuf::from) {
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("rear-bridge.json"), serde_json::to_string_pretty(p.document()).unwrap())
                .unwrap();
        }
    }
    #[test]
    fn both_brake_kinds_change_remove_and_undo_through_the_core() {
        let mut p = road();
        p.edit("assembly.brakes", json!({"changes":{"front":{},"rear":{"kind":"rim"}}}), None).unwrap();
        assert_eq!(p.document()["brakes"]["rear"]["kind"], "rim");
        p.edit("assembly.brakes",json!({"changes":{"front":{"mount_family":"flat_thru","rotor_diameter_mm":180,"caliper_envelope":{"radial_length_mm":20,"cheek_thickness_mm":8,"tangential_width_mm":40}}}}),None).unwrap();
        assert_eq!(p.document()["brakes"]["front"]["rotor_diameter_mm"], 180.);
        p.edit("assembly.brakes", json!({"changes":{"rear":null}}), None).unwrap();
        assert!(p.document()["brakes"]["rear"].is_null());
        p.undo().unwrap();
        assert_eq!(p.document()["brakes"]["rear"]["kind"], "rim");
        let before = p.document().clone();
        assert!(p
            .edit("assembly.brakes", json!({"changes":{"rear":{"kind":"disc","mount_family":"flat_thru"}}}), None)
            .is_err());
        assert_eq!(*p.document(), before);
    }
}
