//! Native steering and pedal GIF controls; use the same sampled scenes/encoder.
use super::ui::{self, BytesJob};
use crate::{area::Cx, drawing::export};
use eframe::egui;
use serde_json::{json, Value};

#[allow(clippy::too_many_arguments)] // Mirrors the two Studio payloads, scene + encoder.
pub fn encode(
    kind: &str,
    document: Value,
    configuration: Option<Value>,
    phase: f64,
    from: f64,
    to: f64,
    analysis: &str,
    frames: u16,
    width: u16,
    delay: u16,
    repeat: bool,
    boomerang: bool,
    language: &str,
) -> Result<Vec<u8>, String> {
    let engine = crate::core::Engine::new()?;
    let scene=engine.presentation(|resources|if kind=="rider"{bikecraft_presentation::rider_animation::from_payload(&json!({"document":document,"configuration":configuration,"phase_deg":phase,"frame_count":frames,"language":language}),resources)}else{bikecraft_presentation::steering_animation::from_payload(&json!({"document":document,"from_deg":from,"to_deg":to,"analysis":analysis,"frame_count":frames,"language":language}),resources)})?;
    let options =
        serde_json::from_value(json!({"width_px":width,"delay_ms":delay,"repeat":repeat,"boomerang":boomerang}))
            .map_err(|e| e.to_string())?;
    let frames = scene["frames"]
        .as_array()
        .ok_or("Missing animation frames")?
        .iter()
        .map(|v| v.as_str().unwrap_or_default().into())
        .collect::<Vec<_>>();
    export::animation::encode(&frames, options).map(|a| a.bytes)
}

pub struct Animations {
    pub open: bool,
    kind: String,
    analysis: String,
    from: String,
    to: String,
    frames: String,
    width: String,
    delay: String,
    repeat: bool,
    boomerang: bool,
    phase: f64,
    configuration: Option<Value>,
    document: Value,
    source: Value,
    generation: u64,
    job: BytesJob,
    status: String,
    ready: bool,
}
impl Default for Animations {
    fn default() -> Self {
        Self {
            open: false,
            kind: "steering".into(),
            analysis: "front".into(),
            from: "-30".into(),
            to: "30".into(),
            frames: "12".into(),
            width: "800".into(),
            delay: "120".into(),
            repeat: true,
            boomerang: false,
            phase: 0.,
            configuration: None,
            document: Value::Null,
            source: Value::Null,
            generation: 0,
            job: BytesJob::default(),
            status: String::new(),
            ready: true,
        }
    }
}
impl Animations {
    pub fn show(&mut self, cx: &Cx, kind: &str) {
        self.open = true;
        self.kind = kind.into();
        self.status.clear();
        self.ready = true;
        self.document = cx.project.document().clone();
        self.source = self.document.clone();
        self.generation = cx.project.generation();
        self.configuration = None;
        self.job.cancel();
        if kind == "rider" {
            self.frames = "36".into();
            self.width = "640".into();
            self.delay = "140".into();
            self.boomerang = false;
            match cx.project.query("project.rider", json!({"document":cx.project.document()})) {
                Ok(report) => {
                    self.ready = report["status"] == "ready";
                    if !self.ready {
                        self.status = cx.tr.f(
                            "rider.missing",
                            &[(
                                "parts",
                                &report["missing"]
                                    .as_array()
                                    .into_iter()
                                    .flatten()
                                    .filter_map(Value::as_str)
                                    .map(|id| cx.t(&format!("rider.part.{id}")))
                                    .collect::<Vec<_>>()
                                    .join(", "),
                            )],
                        );
                    }
                    self.configuration = Some(report["configuration"].clone());
                    self.phase = report["phase_deg"].as_f64().unwrap_or(0.);
                }
                Err(e) => self.status = e,
            }
        } else {
            self.frames = "12".into();
            self.width = "800".into();
            self.delay = "120".into();
        }
    }
    pub fn show_with(&mut self, cx: &Cx, kind: &str, payload: &Value) -> Result<(), String> {
        let document = payload.get("document").ok_or_else(|| cx.t("project.badJson"))?;
        if !super::availability::ordinary(document) {
            return Err(cx.t("special.catalog.active"));
        }
        // Validate the immutable incoming study before replacing a previous dialog.
        let report = if kind == "rider" {
            cx.project.query(
                "project.rider",
                json!({"document":document,"configuration":payload["configuration"],"phase_deg":payload["phase_deg"]}),
            )?
        } else {
            cx.project.query(
                "project.steering",
                json!({"document":document,"analysis":payload["analysis"],"angle_deg":payload["from_deg"]}),
            )?
        };
        self.show(cx, kind);
        self.document = document.clone();
        if kind == "rider" {
            self.configuration = Some(report["configuration"].clone());
            self.phase = report["phase_deg"].as_f64().unwrap_or_default();
            self.ready = report["status"] == "ready";
            self.status = if self.ready {
                String::new()
            } else {
                cx.tr.f(
                    "rider.missing",
                    &[(
                        "parts",
                        &report["missing"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .map(|id| cx.t(&format!("rider.part.{id}")))
                            .collect::<Vec<_>>()
                            .join(", "),
                    )],
                )
            };
        } else {
            self.analysis = payload["analysis"].as_str().unwrap_or("front").into();
            self.from = payload["from_deg"].as_f64().unwrap_or(-30.).to_string();
            self.to = payload["to_deg"].as_f64().unwrap_or(30.).to_string();
        }
        if let Some(encoder) = payload.get("encoder") {
            for (key, target) in
                [("frames", &mut self.frames), ("width_px", &mut self.width), ("delay_ms", &mut self.delay)]
            {
                if let Some(v) = encoder[key].as_u64() {
                    *target = v.to_string();
                }
            }
            if let Some(v) = encoder["repeat"].as_bool() {
                self.repeat = v;
            }
            if let Some(v) = encoder["boomerang"].as_bool() {
                self.boomerang = v;
            }
        }
        Ok(())
    }
    pub fn poll(&mut self, cx: &mut Cx) {
        if self.open && (self.generation != cx.project.generation() || self.source != *cx.project.document()) {
            self.ready = false;
            self.job.cancel();
            self.status = cx.t("special.stale");
        }
        self.job.poll(cx);
    }
    fn valid(&self) -> bool {
        self.ready
            && ui::integer(&self.frames, 2, 48).is_some()
            && ui::integer(&self.width, 160, 1200).is_some()
            && ui::integer(&self.delay, 20, 5000).is_some_and(|v| v % 10 == 0)
            && (self.kind == "rider"
                || (ui::number(&self.from).is_some_and(|v| (-70. ..=70.).contains(&v))
                    && ui::number(&self.to).is_some_and(|v| (-70. ..=70.).contains(&v))))
    }
    fn start(&mut self, cx: &Cx, path: std::path::PathBuf) {
        if !self.valid() || self.generation != cx.project.generation() || self.source != *cx.project.document() {
            return;
        }
        let (
            kind,
            document,
            configuration,
            phase,
            from,
            to,
            analysis,
            frames,
            width,
            delay,
            repeat,
            boomerang,
            language,
        ) = (
            self.kind.clone(),
            self.document.clone(),
            self.configuration.clone(),
            self.phase,
            ui::number(&self.from).unwrap_or(0.),
            ui::number(&self.to).unwrap_or(0.),
            self.analysis.clone(),
            ui::integer(&self.frames, 2, 48).unwrap(),
            ui::integer(&self.width, 160, 1200).unwrap(),
            ui::integer(&self.delay, 20, 5000).unwrap(),
            self.repeat,
            self.boomerang,
            cx.tr.language().to_string(),
        );
        self.job.start(
            cx,
            path,
            cx.t(if kind == "rider" { "rider.gifFrames" } else { "steering.gifPoses" }),
            cx.t(if kind == "rider" { "rider.gifReady" } else { "steering.gifReady" }),
            move || {
                encode(
                    &kind,
                    document,
                    configuration,
                    phase,
                    from,
                    to,
                    &analysis,
                    frames,
                    width,
                    delay,
                    repeat,
                    boomerang,
                    &language,
                )
            },
        );
    }
    pub fn window(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        if !super::availability::ordinary(cx.project.document()) {
            self.open = false;
            self.job.cancel();
            return;
        }
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("documents-animation")).show(cx.egui, |ui| {
            ui.set_width(480.);
            ui.heading(cx.t(if self.kind == "rider" { "rider.gif" } else { "steering.gif" }));
            ui.label(cx.t(if self.kind == "rider" { "rider.gifHelp" } else { "steering.gifHelp" }));
            ui.add_enabled_ui(!self.job.busy(), |ui| {
                if self.kind != "rider" {
                    ui::select(
                        ui,
                        cx,
                        "gif-analysis",
                        "steering.analysis",
                        &mut self.analysis,
                        &[("front", "steering.front"), ("toe", "steering.toe")],
                    );
                    ui::field(ui, cx, "steering.gifFrom", &mut self.from);
                    ui::field(ui, cx, "steering.gifTo", &mut self.to);
                }
                ui::field(ui, cx, "steering.frames", &mut self.frames);
                ui::field(ui, cx, "steering.width", &mut self.width);
                ui::field(ui, cx, "steering.delay", &mut self.delay);
                ui.checkbox(
                    &mut self.repeat,
                    cx.t(if self.kind == "rider" { "rider.repeat" } else { "steering.repeat" }),
                );
                if self.kind != "rider" {
                    ui.checkbox(&mut self.boomerang, cx.t("steering.boomerang"));
                }
            });
            ui.label(&self.status);
            ui.label(&self.job.status);
            ui.horizontal(|ui| {
                close = ui.button(cx.t("common.close")).clicked();
                if ui
                    .add_enabled(
                        !self.job.busy() && self.valid(),
                        egui::Button::new(cx.t(if self.kind == "rider" {
                            "rider.gifDownload"
                        } else {
                            "steering.download"
                        })),
                    )
                    .clicked()
                {
                    if let Some(path) = ui::save_path(
                        if self.kind == "rider" { "pedalata-bikecraft.gif" } else { "sterzo-bikecraft.gif" },
                        "gif",
                    ) {
                        self.start(cx, path);
                    }
                }
            });
        });
        if close || ui::close(&modal, cx) {
            self.open = false;
            self.job.cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mounted_steering_and_rider_scenes_produce_real_gifs_without_host_or_edits() {
        let mut p = crate::project::road();
        for op in ["assembly.front_end", "assembly.drivetrain", "assembly.seating"] {
            p.edit(op, json!({}), None).unwrap();
        }
        let document = p.document().clone();
        super::super::testing::fixture("animated", &document);
        for kind in ["steering", "rider"] {
            let bytes = encode(
                kind,
                document.clone(),
                None,
                0.,
                -10.,
                10.,
                "front",
                2,
                160,
                40,
                true,
                kind == "steering",
                "en",
            )
            .unwrap();
            assert!(bytes.starts_with(b"GIF89a"));
            assert!(bytes.ends_with(&[0x3b]));
            assert_eq!(u16::from_le_bytes([bytes[6], bytes[7]]), 160);
            let folder = super::super::testing::folder("gifs");
            std::fs::write(folder.join(format!("{kind}.gif")), bytes).unwrap();
        }
        assert_eq!(p.document(), &document);
    }
    #[test]
    fn invalid_options_and_missing_mounted_inputs_are_refused() {
        let p = crate::project::road();
        assert!(
            encode("rider", p.document().clone(), None, 0., -30., 30., "front", 2, 160, 40, true, false, "en").is_err()
        );
        let mut ui = Animations { frames: "1".into(), ..Default::default() };
        assert!(!ui.valid());
        ui.frames = "12".into();
        ui.delay = "25".into();
        assert!(!ui.valid());
        ui.delay = "120.0".into();
        assert!(ui.valid());
    }
}

#[cfg(test)]
mod contract_tests {
    use super::*;
    #[test]
    fn routed_gifs_keep_unsaved_rider_configuration_phase_and_steering_range_without_edits() {
        super::super::testing::with_cx(|cx| {
            for op in ["assembly.front_end", "assembly.drivetrain", "assembly.seating"] {
                cx.project.edit(op, json!({}), None).unwrap();
            }
            let document = cx.project.document().clone();
            let report = cx.project.query("project.rider", json!({"document":document})).unwrap();
            let mut configuration = report["configuration"].clone();
            configuration["torso_deg"] = json!(31.25);
            let payload = json!({"document":document,"configuration":configuration,"phase_deg":73.25,"encoder":{"frames":3,"width_px":160,"delay_ms":40,"repeat":false}});
            let mut a = Animations::default();
            a.show_with(cx, "rider", &payload).unwrap();
            assert_eq!(a.configuration.as_ref().unwrap()["torso_deg"], 31.25);
            assert_eq!(a.phase, 73.25);
            assert!(a.status.is_empty());
            assert_eq!(a.frames, "3");
            assert!(a.valid());
            let gif = encode(
                "rider",
                a.document.clone(),
                a.configuration.clone(),
                a.phase,
                0.,
                0.,
                "front",
                3,
                160,
                40,
                false,
                false,
                "en",
            )
            .unwrap();
            assert!(gif.starts_with(b"GIF89a"));
            let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../build/area5-contracts/fixtures");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("rider-request.json"), json!({"id":"rider-gif","payload":payload}).to_string())
                .unwrap();
            std::fs::write(dir.join("rider-draft.gif"), gif).unwrap();
            let steering = json!({"document":document,"analysis":"toe","from_deg":-17.5,"to_deg":22.25,"encoder":{"frames":3,"width_px":160,"delay_ms":40}});
            a.show_with(cx, "steering", &steering).unwrap();
            assert_eq!(a.analysis, "toe");
            assert_eq!(a.from, "-17.5");
            assert_eq!(a.to, "22.25");
            std::fs::write(
                dir.join("steering-request.json"),
                json!({"id":"steering-gif","payload":steering}).to_string(),
            )
            .unwrap();
            assert_eq!(cx.project.document(), &document);
            cx.project.apply(json!({"reach":400.}), None).unwrap();
            a.poll(cx);
            assert!(!a.ready);
            assert!(!a.valid());
        });
    }
}
