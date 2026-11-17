//! LinuxCNC X/A miter backplots, paired ends, drill programs and JSON reports.
use super::{
    construction as c, miter_model as m,
    study::{self, Query},
};
use crate::{
    area::{Area, Cx, Panel, Request},
    i18n::I18n,
};
use eframe::egui;
use serde_json::{json, Value};

const EXAMPLE: &str = include_str!("../../../../../src/bikecraft/studio_assets/miter-cnc-example.json");
const DRILL_EXAMPLE: &str = include_str!("../../../../../src/bikecraft/studio_assets/miter-cnc-drill-example.json");
#[derive(Default)]
pub struct Cnc {
    open: bool,
    joint: String,
    end: String,
    machine: Option<Value>,
    program: usize,
    query: Query,
    status: String,
    seen: Option<(u64, u64)>,
    screenshot_checked: bool,
}
fn profile(bytes: &[u8]) -> Result<Value, &'static str> {
    if bytes.len() > 32_000 {
        return Err("cnc.profileLarge");
    }
    let parsed: Value = serde_json::from_slice(bytes).map_err(|_| "cnc.profileInvalid")?;
    if !parsed.is_object() {
        return Err("cnc.profileObject");
    }
    Ok(parsed)
}
fn failure_id(message: &str) -> &'static str {
    if message.contains("prima parete") {
        return "cnc.drillWall";
    }
    if message.contains("corsa dichiarata") {
        return "cnc.range";
    }
    let tr = I18n::new("it");
    for key in [
        "cnc.machineInvalid",
        "cnc.machineSettings",
        "cnc.axisStraight",
        "cnc.sectionRound",
        "cnc.completeMiter",
        "cnc.toolRadius",
        "cnc.contourIncomplete",
        "cnc.feedInvalid",
        "cnc.pairOpposite",
        "cnc.curvedStay",
        "cnc.pairAxis",
        "cnc.pairDiameter",
        "cnc.pairOverlap",
        "cnc.drillInvalid",
        "cnc.drillSettings",
        "cnc.drillMount",
        "cnc.drillRadial",
        "cnc.drillTool",
        "cnc.drillMiter",
        "cnc.drillOverlap",
    ] {
        if message.contains(&tr.t(key)) {
            return key;
        }
    }
    if ["cnc.profileLarge", "cnc.profileInvalid", "cnc.profileObject"].contains(&message) {
        return match message {
            "cnc.profileLarge" => "cnc.profileLarge",
            "cnc.profileObject" => "cnc.profileObject",
            _ => "cnc.profileInvalid",
        };
    }
    "cnc.failure"
}
fn payload(document: &Value, joint: &str, end: &str, machine: &Value) -> Value {
    let mut payload = json!({"document":document,"joint":joint,"machine":machine});
    if !end.is_empty() {
        payload["end_joint"] = json!(end);
    }
    payload
}
impl Cnc {
    fn invalidate(&mut self) {
        self.query.clear();
        self.status.clear();
        self.program = 0;
    }
    fn open(&mut self, cx: &Cx) {
        if !m::ordinary(cx.project) {
            return;
        }
        self.open = true;
        self.end.clear();
        self.machine = None;
        self.invalidate();
        if !m::joints(cx.project.preview(), true).iter().any(|joint| joint.enabled && joint.id == self.joint) {
            self.joint = "top_head".into();
        }
        self.seen = Some((cx.project.generation(), cx.project.revision()));
    }
    fn load_profile(&mut self, cx: &mut Cx) {
        let Some(path) = rfd::FileDialog::new().add_filter(cx.t("cnc.profile"), &["json"]).pick_file() else { return };
        self.machine = None;
        self.invalidate();
        let result = std::fs::metadata(&path)
            .map_err(|_| "cnc.failure")
            .and_then(|m| if m.len() > 32_000 { Err("cnc.profileLarge") } else { Ok(()) })
            .and_then(|()| std::fs::read(path).map_err(|_| "cnc.failure"))
            .and_then(|bytes| profile(&bytes));
        match result {
            Ok(machine) => {
                self.machine = Some(machine);
                self.status = "cnc.loaded".into();
            }
            Err(error) => self.query.error = error.into(),
        }
    }
    fn calculate(&mut self, cx: &Cx) {
        let Some(machine) = self.machine.clone() else { return };
        self.invalidate();
        self.query.start(cx, "frame.miter_cnc", payload(cx.project.document(), &self.joint, &self.end, &machine));
    }
    fn selected(&self) -> Option<&Value> {
        let report = self.query.report.as_ref()?;
        Some(report["programs"].as_array().and_then(|programs| programs.get(self.program)).unwrap_or(report))
    }
}
impl Area for Cnc {
    fn id(&self) -> &'static str {
        "miter-cnc"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Tubes]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if ui.add_enabled(m::ordinary(cx.project), egui::Button::new(cx.t("cnc.entry"))).clicked() {
            self.open(cx);
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if matches!(request,Request::Open(id) if id=="miter-cnc") {
            self.open(cx);
            true
        } else {
            false
        }
    }
    fn poll(&mut self, cx: &mut Cx) {
        if self.open && self.seen != Some((cx.project.generation(), cx.project.revision())) {
            self.invalidate();
            self.seen = Some((cx.project.generation(), cx.project.revision()));
            if !m::ordinary(cx.project) {
                self.open = false;
            }
        }
        if self.query.poll() && self.query.report.is_some() {
            self.status = "cnc.ready".into();
            self.program = 0;
        }
        if !self.screenshot_checked && std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
            self.screenshot_checked = true;
            match std::env::var("BIKECRAFT_NATIVE_FRAME_PANEL").as_deref() {
                Ok("cnc") => {
                    self.open(cx);
                    self.machine = profile(EXAMPLE.as_bytes()).ok();
                }
                Ok("cnc-drill") => {
                    self.open(cx);
                    self.joint = "top_seat".into();
                    self.end = "top_head".into();
                    self.machine = profile(DRILL_EXAMPLE.as_bytes()).ok();
                }
                _ => {}
            }
        }

        // Screenshot launches can redraw their initial view/preferences after
        // opening. Populate the real result synchronously for the capture,
        // including after that presentation-only revision invalidates it.
        if self.screenshot_checked
            && std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some()
            && matches!(std::env::var("BIKECRAFT_NATIVE_FRAME_PANEL").as_deref(), Ok("cnc" | "cnc-drill"))
            && self.query.report.is_none()
            && self.query.error.is_empty()
        {
            if let Some(machine) = &self.machine {
                match cx
                    .project
                    .query("frame.miter_cnc", payload(cx.project.document(), &self.joint, &self.end, machine))
                {
                    Ok(report) => {
                        self.query.report = Some(report);
                        self.status = "cnc.ready".into();
                    }
                    Err(error) => self.query.error = error,
                }
            }
        }
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        *self = Self::default();
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        let (mut changed, mut calculate, mut load, mut close) = (false, false, false, false);
        let mut save: Option<(String, Vec<u8>)> = None;
        let tr = cx.tr;
        let busy = self.query.busy();
        let options = m::joints(cx.project.preview(), true);
        let paired = m::paired(&self.joint, cx.project.preview());
        let response = egui::Modal::new(egui::Id::new("frame-cnc")).show(cx.egui, |ui| {
            ui.set_width(700.0);
            ui.heading(tr.t("cnc.title"));
            ui.label(tr.t("cnc.help"));
            egui::ScrollArea::vertical().max_height(620.0).show(ui, |ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    ui.label(tr.t("cnc.joint"));
                    egui::ComboBox::from_id_salt("cnc-joint")
                        .selected_text(
                            egui::RichText::new(tr.t(&format!("shop.jointLabels.{}", self.joint))).monospace(),
                        )
                        .show_ui(ui, |ui| {
                            for joint in &options {
                                if joint.visible {
                                    changed |= ui
                                        .selectable_value(
                                            &mut self.joint,
                                            joint.id.into(),
                                            egui::RichText::new(tr.t(&format!("shop.jointLabels.{}", joint.id)))
                                                .monospace(),
                                        )
                                        .changed();
                                }
                            }
                        });
                    if !paired.is_empty() {
                        egui::CollapsingHeader::new(tr.t("cnc.pair")).show(ui, |ui| {
                            ui.label(tr.t("cnc.end"));
                            let label = if self.end.is_empty() {
                                tr.t("cnc.single")
                            } else {
                                tr.t(&format!("shop.jointLabels.{}", self.end))
                            };
                            egui::ComboBox::from_id_salt("cnc-pair")
                                .selected_text(egui::RichText::new(label).monospace())
                                .show_ui(ui, |ui| {
                                    changed |=
                                        ui.selectable_value(&mut self.end, String::new(), tr.t("cnc.single")).changed();
                                    for joint in &paired {
                                        changed |= ui
                                            .selectable_value(
                                                &mut self.end,
                                                (*joint).into(),
                                                egui::RichText::new(tr.t(&format!("shop.jointLabels.{joint}")))
                                                    .monospace(),
                                            )
                                            .changed();
                                    }
                                });
                            ui.weak(tr.t("cnc.pairHelp"));
                            if ui.link(tr.t("cnc.drillExample")).clicked() {
                                save = Some(("miter-cnc-drill-example.json".into(), DRILL_EXAMPLE.as_bytes().to_vec()));
                            }
                        });
                    }
                    load = ui.button(tr.t("cnc.profile")).clicked();
                    if ui.link(tr.t("cnc.example")).clicked() {
                        save = Some(("miter-cnc-example.json".into(), EXAMPLE.as_bytes().to_vec()));
                    }
                    calculate =
                        ui.add_enabled(self.machine.is_some(), egui::Button::new(tr.t("cnc.calculate"))).clicked();
                });
                if busy {
                    ui.spinner();
                    ui.label(tr.t("cnc.checking"));
                } else if !self.status.is_empty() {
                    ui.label(tr.t(&self.status));
                }
                if !self.query.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, tr.t(failure_id(&self.query.error)));
                }
                if !changed {
                    if let Some(report) = &self.query.report {
                        ui.strong(tr.t("cnc.result"));
                        if let Some(programs) = report["programs"].as_array() {
                            ui.label(tr.t("cnc.program"));
                            egui::ComboBox::from_id_salt("cnc-program")
                                .selected_text(
                                    egui::RichText::new(tr.t(&format!(
                                        "shop.jointLabels.{}",
                                        programs[self.program]["joint"].as_str().unwrap_or_default()
                                    )))
                                    .monospace(),
                                )
                                .show_ui(ui, |ui| {
                                    for (i, program) in programs.iter().enumerate() {
                                        ui.selectable_value(
                                            &mut self.program,
                                            i,
                                            egui::RichText::new(tr.t(&format!(
                                                "shop.jointLabels.{}",
                                                program["joint"].as_str().unwrap_or_default()
                                            )))
                                            .monospace(),
                                        );
                                    }
                                });
                        }
                        if let Some(program) = self.selected() {
                            plot(ui, program);
                            ui.label(format!("{} · {}", tr.t("cnc.contour"), tr.t("cnc.tool")));
                            ui.label(egui::RichText::new(summary(program, tr)).monospace());
                            let pair = report["programs"].is_array();
                            let scope = program["source"]["study_scope"].as_str().unwrap_or_default();
                            if pair || !scope.is_empty() {
                                ui.label(tr.f(
                                    if pair {
                                        "cnc.pairSetup"
                                    } else if scope == "end_segment" {
                                        "cnc.dropoutSetup"
                                    } else {
                                        "cnc.frameSetup"
                                    },
                                    &[(
                                        "span",
                                        &study::number(
                                            tr,
                                            if pair {
                                                &report["datum_span_mm"]
                                            } else {
                                                &program["source"]["straight_span_mm"]
                                            },
                                        ),
                                    )],
                                ));
                            }
                            if ui.button(tr.t("cnc.gcode")).clicked() {
                                if let Some(code) = program["gcode"].as_str() {
                                    save = Some((
                                        program["filename"].as_str().unwrap_or("simulation.ngc").into(),
                                        code.as_bytes().to_vec(),
                                    ));
                                }
                            }
                        }
                        let drill = &report["drill"];
                        if drill.is_object() {
                            egui::CollapsingHeader::new(tr.t("cnc.drill")).show(ui, |ui| {
                                let settings = &drill["settings"];
                                let bottom = c::num(settings, "surface_z_mm", 0.0) - c::num(settings, "depth_mm", 0.0);
                                ui.label(tr.f(
                                    "cnc.drillDepth",
                                    &[
                                        ("surface", &study::number(tr, &settings["surface_z_mm"])),
                                        ("bottom", &study::number(tr, &json!(bottom))),
                                        ("retract", &study::number(tr, &settings["retract_z_mm"])),
                                    ],
                                ));
                                for hole in drill["holes"].as_array().into_iter().flatten() {
                                    ui.label(
                                        tr.f(
                                            "cnc.drillPoint",
                                            &[
                                                ("mount", hole["mount_id"].as_str().unwrap_or_default()),
                                                (
                                                    "boss",
                                                    &hole["boss"]
                                                        .as_str()
                                                        .map_or_else(|| hole["boss"].to_string(), str::to_string),
                                                ),
                                                ("x", &study::number(tr, &hole["x_mm"])),
                                                ("a", &study::number(tr, &hole["a_deg"])),
                                            ],
                                        ),
                                    );
                                }
                            });
                            if ui.button(tr.t("cnc.drillGcode")).clicked() {
                                if let Some(code) = drill["gcode"].as_str() {
                                    save = Some((
                                        drill["filename"].as_str().unwrap_or("drilling.ngc").into(),
                                        code.as_bytes().to_vec(),
                                    ));
                                }
                            }
                        }
                        if ui.button(tr.t("cnc.report")).clicked() {
                            if let Ok(text) = serde_json::to_string_pretty(report) {
                                save = Some(("bikecraft-cnc-simulation.json".into(), format!("{text}\n").into_bytes()));
                            }
                        }
                    }
                }
            });
            close = ui.add_enabled(!busy, egui::Button::new(tr.t("common.close"))).clicked();
        });
        if changed {
            if !m::paired(&self.joint, cx.project.preview()).contains(&self.end.as_str()) {
                self.end.clear();
            }
            self.invalidate();
        }
        if load {
            self.load_profile(cx);
        }
        if calculate {
            self.calculate(cx);
        }
        if let Some((name, bytes)) = save {
            if let Err(error) = study::save(&name, &bytes) {
                cx.fail(error);
            }
        }
        if close || !busy && c::cancelled(&response) {
            self.open = false;
            self.invalidate();
        }
    }
}
fn summary(program: &Value, tr: &I18n) -> String {
    let points = program["points"].as_array().map(Vec::as_slice).unwrap_or_default();
    let xs: Vec<_> = points.iter().filter_map(|p| p["x_mm"].as_f64()).collect();
    let min = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // Shared I18n::fill currently accepts alphabetic placeholder names only;
    // this Studio message also has the two indexed angle names.
    let pattern = tr
        .t("cnc.summary")
        .replace("{a0}", &study::number(tr, &points.first().unwrap_or(&Value::Null)["a_deg"]))
        .replace("{a1}", &study::number(tr, &points.last().unwrap_or(&Value::Null)["a_deg"]));
    crate::i18n::fill(
        &pattern,
        &[
            ("min", &study::number(tr, &json!(min))),
            ("max", &study::number(tr, &json!(max))),
            ("minutes", &study::number(tr, &program["contour_feed_minutes"])),
        ],
    )
}
fn plot(ui: &mut egui::Ui, program: &Value) {
    let points = program["points"].as_array().map(Vec::as_slice).unwrap_or_default();
    if points.is_empty() {
        return;
    }
    let ys: Vec<_> =
        points.iter().flat_map(|p| [p["cut_axial_mm"].as_f64(), p["center_axial_mm"].as_f64()]).flatten().collect();
    let min = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let max = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (max - min).max(1.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(640.0), 210.0), egui::Sense::hover());
    let wrap = c::num(program, "wrap_mm", 1.0);
    for (key, colour) in [
        ("cut_axial_mm", egui::Color32::from_rgb(57, 94, 77)),
        ("center_axial_mm", egui::Color32::from_rgb(40, 85, 217)),
    ] {
        let points: Vec<_> = points
            .iter()
            .map(|p| {
                egui::pos2(
                    rect.left() + 12.0 + (rect.width() - 24.0) * (c::num(p, "wrap_mm", 0.0) / wrap) as f32,
                    rect.bottom() - 15.0 - (rect.height() - 30.0) * ((c::num(p, key, min) - min) / span) as f32,
                )
            })
            .collect();
        ui.painter().add(egui::Shape::line(points, egui::Stroke::new(2.0, colour)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::road;
    #[test]
    fn machine_profile_bounds_and_localized_failures_match_studio() {
        for (bytes, key) in [
            (b"[".as_slice(), "cnc.profileInvalid"),
            (b"[]".as_slice(), "cnc.profileObject"),
            (vec![b' '; 32_001].as_slice(), "cnc.profileLarge"),
        ] {
            assert_eq!(profile(bytes).unwrap_err(), key);
        }
        let tr = I18n::new("it");
        for key in [
            "cnc.machineInvalid",
            "cnc.machineSettings",
            "cnc.axisStraight",
            "cnc.sectionRound",
            "cnc.completeMiter",
            "cnc.toolRadius",
            "cnc.feedInvalid",
            "cnc.pairOpposite",
            "cnc.curvedStay",
            "cnc.drillInvalid",
            "cnc.drillTool",
        ] {
            assert_eq!(failure_id(&tr.t(key)), key);
        }
        assert_eq!(failure_id("la corsa dichiarata"), "cnc.range");
        assert_eq!(failure_id("prima parete"), "cnc.drillWall");
    }
    #[test]
    fn single_and_paired_backplots_keep_machine_fields_and_generate_complete_programs() {
        let p = road();
        let before = p.document().clone();
        let mut machine = profile(EXAMPLE.as_bytes()).unwrap();
        let one = p.query("frame.miter_cnc", payload(&before, "top_head", "", &machine)).unwrap();
        assert!(one["points"].as_array().unwrap().len() > 100);
        assert!(one["gcode"].as_str().unwrap().ends_with("G94\nM2\n"));
        for (language, _) in crate::i18n::LANGUAGES {
            let line = summary(&one, &I18n::new(language));
            assert!(line.contains("X") && line.contains("360") && !line.contains(['{', '}']), "{line}");
        }
        machine["x_range_mm"] = json!([-100, 800]);
        let mut paired = road();
        paired
            .open(
                &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../tests/fixtures/core_contract/v1/cnc_boss_drill.json"),
            )
            .unwrap();
        let pair =
            paired.query("frame.miter_cnc", payload(paired.document(), "top_seat", "top_head", &machine)).unwrap();
        assert_eq!(pair["programs"].as_array().unwrap().len(), 2);
        assert!(pair["datum_span_mm"].as_f64().unwrap() > 100.0);
        for program in pair["programs"].as_array().unwrap() {
            assert!(program["gcode"].as_str().unwrap().ends_with("G94\nM2\n"));
            assert_eq!(program["machine"]["tool_diameter_mm"], 3.0);
        }
        assert_eq!(p.document(), &before);
        let mut narrow = machine;
        narrow["x_range_mm"] = json!([100, 130]);
        let error = p.query("frame.miter_cnc", payload(&before, "top_head", "", &narrow)).unwrap_err();
        assert_eq!(failure_id(&error), "cnc.range");
    }
    #[test]
    fn drill_profile_produces_separate_gcode_and_exact_hole_report() {
        let mut p = road();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/core_contract/v1/cnc_boss_drill.json");
        p.open(&path).unwrap();
        let mut machine = profile(DRILL_EXAMPLE.as_bytes()).unwrap();
        machine["tool_diameter_mm"] = json!(0);
        machine["leave_stock_mm"] = json!(0);
        let report = p.query("frame.miter_cnc", payload(p.document(), "top_seat", "top_head", &machine)).unwrap();
        assert_eq!(report["drill"]["holes"].as_array().unwrap().len(), 2);
        let moves: Vec<_> =
            report["drill"]["gcode"].as_str().unwrap().lines().filter(|line| !line.starts_with('(')).collect();
        assert_eq!(
            moves,
            [
                "G21 G90 G54 G40 G49 G80 G61 G94",
                "M0",
                "G0 Z5.000000",
                "G0 X180.000000 A90.000000",
                "G1 Z-2.000000 F60.000000",
                "G0 Z5.000000",
                "G0 X244.000000 A90.000000",
                "G1 Z-2.000000 F60.000000",
                "G0 Z5.000000",
                "M2"
            ]
        );
        assert_eq!(report["drill"]["datum_joint"], "top_seat");
        assert_eq!(report["drill"]["holes"][0]["x_mm"].as_f64(), Some(180.0));
        let folder = std::path::PathBuf::from(
            std::env::var_os("BIKECRAFT_FRAME_FIXTURES").unwrap_or_else(|| std::env::temp_dir().into_os_string()),
        );
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("cnc-pair-drill-report.json"), serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    }
}
