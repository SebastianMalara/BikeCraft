//! Imported explicit beam documents and verified nominal CAD artifacts.
use crate::area::{Area, Cx, Panel, Pending, Request};
use eframe::egui;
use serde_json::{json, Value};
use std::path::PathBuf;
enum Reply {
    Study(Value),
    Built(Value),
    Saved,
}
#[derive(Default)]
pub struct Beam {
    open: bool,
    fixture: Option<Value>,
    source: Value,
    generation: u64,
    stale: bool,
    study: Value,
    result: Value,
    downloads: Value,
    pending: Pending<Result<Reply, String>>,
    status: String,
    error: String,
}
fn download_link(value: &Value, kind: &str) -> bool {
    value
        .as_str()
        .and_then(|s| s.strip_prefix("/download/"))
        .and_then(|s| s.strip_suffix(&format!("/{kind}")))
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'))
}
impl Beam {
    fn show(&mut self, cx: &Cx) {
        self.open = true;
        self.source = cx.project.document().clone();
        self.generation = cx.project.generation();
        self.stale = false;
        self.study = Value::Null;
        self.result = Value::Null;
        self.downloads = Value::Null;
        self.error.clear();
        self.status.clear();
        self.pending = Pending::default();
    }
    fn changed(&self, cx: &Cx) -> bool {
        self.stale || self.source != *cx.project.document() || self.generation != cx.project.generation()
    }
    fn load(&mut self, cx: &mut Cx, value: Value) {
        self.study = Value::Null;
        self.result = Value::Null;
        self.downloads = Value::Null;
        self.error.clear();
        self.status = cx.t("beam.loading");
        self.source = cx.project.document().clone();
        self.generation = cx.project.generation();
        self.stale = false;
        match cx.host.client(cx.tr) {
            Ok(client) => self
                .pending
                .start(cx.egui, move || client.post("/api/beam-document", &json!({"study":value})).map(Reply::Study)),
            Err(_) => self.error = cx.t("beam.unavailable"),
        }
    }
    fn build(&mut self, cx: &mut Cx) {
        if self.study.is_null() || self.changed(cx) || self.pending.busy() || !super::capabilities::current(cx.egui).cad
        {
            return;
        }
        let study = self.study.clone();
        self.downloads = Value::Null;
        self.error.clear();
        self.status = cx.t("beam.building");
        match cx.host.client(cx.tr) {
            Ok(client) => self.pending.start(cx.egui, move || {
                let (_, core) = client.session()?;
                client.post("/api/beam-build", &json!({"study":study,"core":core})).map(Reply::Built)
            }),
            Err(_) => self.error = cx.t("beam.buildFailed"),
        }
    }
    fn download(&mut self, cx: &mut Cx, kind: &str, path: PathBuf) {
        if self.changed(cx) || self.pending.busy() {
            return;
        }
        let link = self.downloads["download"][kind].clone();
        if let Ok(client) = cx.host.client(cx.tr) {
            self.pending.start(cx.egui, move || client.download(&link, &path).map(|()| Reply::Saved));
        }
    }
    fn form(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.label(cx.t("beam.help"));
        ui.label(cx.t(if self.result["rear_support"].is_object() { "beam.rearScope" } else { "beam.scope" }));
        if ui.add_enabled(!self.pending.busy(), egui::Button::new(cx.t("beam.file"))).clicked() {
            if let Some(path) = super::files::open_json(cx) {
                match super::files::read_limited(&path, 512_000).ok().and_then(|b| super::files::parse_json(&b).ok()) {
                    Some(value) => self.load(cx, value),
                    None => self.error = cx.t("beam.invalid"),
                }
            }
        }
        if self.result.is_object() {
            ui.heading(cx.t("beam.inventory"));
            for id in self.result["modeled_bodies"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                let label = match id {
                    "Head_tube_PROXY" => cx.t("beam.head"),
                    "BB_shell_PROXY" => cx.t("beam.bb"),
                    "rear_dropout_left" => cx.t("beam.rearPlateLeft"),
                    "rear_dropout_drive" => cx.t("beam.rearPlateDrive"),
                    "beam_rear_axle" => cx.tr.f(
                        "beam.rearAxleBody",
                        &[
                            (
                                "diameter",
                                &super::text::number(
                                    self.result["rear_support"]["axle"]["diameter_mm"].as_f64().unwrap_or_default(),
                                    2,
                                    cx.tr.language(),
                                ),
                            ),
                            (
                                "length",
                                &super::text::number(
                                    self.result["rear_support"]["axle"]["length_mm"].as_f64().unwrap_or_default(),
                                    2,
                                    cx.tr.language(),
                                ),
                            ),
                        ],
                    ),
                    _ => self.result["members"]
                        .as_array()
                        .and_then(|ms| {
                            ms.iter().find(|m| {
                                format!("extra_tube_{}", m["id"].as_str().unwrap_or_default().replace('-', "_")) == id
                            })
                        })
                        .map_or(id.to_string(), |m| {
                            cx.tr.f(
                                "beam.member",
                                &[
                                    ("id", m["id"].as_str().unwrap_or_default()),
                                    (
                                        "diameter",
                                        &super::text::number(
                                            m["diameter_mm"].as_f64().unwrap_or_default(),
                                            2,
                                            cx.tr.language(),
                                        ),
                                    ),
                                    (
                                        "wall",
                                        &super::text::number(
                                            m["wall_mm"].as_f64().unwrap_or_default(),
                                            2,
                                            cx.tr.language(),
                                        ),
                                    ),
                                ],
                            )
                        }),
                };
                ui.label(label);
            }
            let rear = self.result["rear_support"].is_object();
            ui.heading(cx.t(if rear { "beam.rearAxle" } else { "beam.axle" }));
            ui.weak(cx.t(if rear { "beam.rearAxleHelp" } else { "beam.axleHelp" }));
            let p = &self.result["rear_axle_datum_mm"];
            ui.label(cx.tr.f(
                "beam.coordinates",
                &[
                    ("x", &super::text::number(p[0].as_f64().unwrap_or_default(), 2, cx.tr.language())),
                    ("y", &super::text::number(p[1].as_f64().unwrap_or_default(), 2, cx.tr.language())),
                    ("z", &super::text::number(p[2].as_f64().unwrap_or_default(), 2, cx.tr.language())),
                ],
            ));
            for link in self.result["rear_support"]["connections"].as_array().into_iter().flatten() {
                ui.label(cx.tr.f(
                    "beam.rearConnection",
                    &[
                        ("id", link["member"].as_str().unwrap_or_default()),
                        (
                            "endpoint",
                            &cx.t(&format!("beam.endpoint.{}", link["endpoint"].as_str().unwrap_or_default())),
                        ),
                        ("side", &cx.t(&format!("beam.side.{}", link["side"].as_str().unwrap_or_default()))),
                    ],
                ));
            }
        }
        let flags = super::capabilities::current(cx.egui);
        if flags.cad {
            if ui
                .add_enabled(
                    self.study.is_object() && !self.pending.busy() && !self.changed(cx),
                    egui::Button::new(cx.t("beam.build")),
                )
                .clicked()
            {
                self.build(cx);
            }
            if !self.changed(cx) {
                ui.horizontal(|ui| {
                    for (kind, label, filename) in
                        [("native", "beam.native", "beam.solidcraft"), ("step", "beam.step", "beam.step")]
                    {
                        if self.downloads["download"][kind].is_string()
                            && ui.add_enabled(!self.pending.busy(), egui::Button::new(cx.t(label))).clicked()
                        {
                            if let Some(path) = super::files::dialog(cx).set_file_name(filename).save_file() {
                                self.download(cx, kind, path);
                            }
                        }
                    }
                });
            }
        }
        if self.pending.busy() {
            ui.spinner();
            cx.egui.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if !self.status.is_empty() {
            ui.label(&self.status);
        }
        if !self.error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.error);
        }
        if ui.button(cx.t("common.close")).clicked() {
            self.open = false;
        }
    }
}
impl Area for Beam {
    fn id(&self) -> &'static str {
        "beam-study"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Project]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if ui.button(cx.t("beam.open")).clicked() {
            self.show(cx);
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if let Request::OpenWith { id, payload } = request {
            if id == self.id() {
                self.show(cx);
                self.fixture = Some(payload["study"].clone());
                return true;
            }
        }
        if matches!(request,Request::Open(id)if id==self.id()) {
            self.show(cx);
            true
        } else {
            false
        }
    }
    fn poll(&mut self, cx: &mut Cx) {
        if cx.host.client(cx.tr).is_ok() {
            if let Some(value) = self.fixture.take() {
                self.load(cx, value);
            }
        }
        if self.open && self.changed(cx) {
            self.stale = true;
            self.error = cx.t("beam.changed");
            self.downloads = Value::Null;
            super::handoff::clear_study(cx.egui, "beam");
        }
        if let Some(outcome) = self.pending.take() {
            if self.changed(cx) {
                return;
            }
            match outcome {
                Ok(Reply::Study(value)) => {
                    self.study = value["study"].clone();
                    self.result = value["beam"].clone();
                    crate::smoke::proof_result(&json!({"ok":true,"bodies":self.result["modeled_bodies"]}));
                    self.status = cx.tr.f(
                        "beam.loaded",
                        &[(
                            "name",
                            self.study
                                .pointer("/reference_assembly/frame/geometry/name")
                                .and_then(Value::as_str)
                                .unwrap_or_default(),
                        )],
                    );
                    super::handoff::publish_study(
                        cx.egui,
                        super::handoff::StudyDraft {
                            kind: "beam".into(),
                            document: self.study.clone(),
                            result: self.result.clone(),
                            source: self.source.clone(),
                            generation: self.generation,
                            ..Default::default()
                        },
                    );
                }
                Ok(Reply::Built(value)) => {
                    let valid = value["body_count"].as_u64()
                        == Some(self.result["modeled_bodies"].as_array().map_or(0, Vec::len) as u64)
                        && ["native", "step"].iter().all(|kind| download_link(&value["download"][*kind], kind));
                    if valid {
                        self.status = cx.tr.f("beam.complete", &[("count", &value["body_count"].to_string())]);
                        self.downloads = value;
                    } else {
                        self.error = cx.t("beam.buildFailed");
                    }
                }
                Ok(Reply::Saved) => {}
                Err(detail) => {
                    self.status.clear();
                    self.error = cx.t(if detail.contains("Versione incompatibile") {
                        "beam.version"
                    } else if detail.contains("già in corso") {
                        "beam.busy"
                    } else if detail.contains("non risponde") {
                        "beam.unavailable"
                    } else if self.study.is_object() {
                        "beam.buildFailed"
                    } else {
                        "beam.invalid"
                    });
                }
            }
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        let context = cx.egui.clone();
        let mut open = true;
        egui::Window::new(cx.t("beam.title"))
            .id(egui::Id::new(self.id()))
            .default_width(740.)
            .default_height(650.)
            .open(&mut open)
            .show(&context, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(650.)
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.form(ui, cx));
            });
        self.open &= open;
        if !self.open {
            self.pending = Pending::default();
            super::handoff::clear_study(cx.egui, "beam");
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn download_links_accept_only_the_expected_artifact_route() {
        assert!(download_link(&json!("/download/job_123-abc/step"), "step"));
        for link in
            ["https://other/step", "/download/../step", "/download/a/b/step", "/download/a/native", "/download//step"]
        {
            assert!(!download_link(&json!(link), "step"), "{link}");
        }
    }
    #[test]
    #[ignore = "Requires isolated folders, current host and SolidCraft"]
    fn real_explicit_beam_load_build_download_and_source_guard() {
        let mut h = super::super::test_support::Harness::start();
        let original = h.project.document().clone();
        let mut area = Beam::default();
        h.cx(|cx| area.show(cx));
        let study = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/explicit-beam-study.json"
        )))
        .unwrap();
        h.cx(|cx| area.load(cx, study));
        fn wait(h: &mut super::super::test_support::Harness, a: &mut Beam) {
            let limit = std::time::Instant::now() + std::time::Duration::from_secs(180);
            while a.pending.busy() {
                h.cx(|cx| a.poll(cx));
                assert!(std::time::Instant::now() < limit);
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(a.error.is_empty(), "{}", a.error);
        }
        wait(&mut h, &mut area);
        assert!(area.result["modeled_bodies"].as_array().unwrap().len() > 3);
        h.cx(|cx| area.build(cx));
        wait(&mut h, &mut area);
        let path = h.host.paths.as_ref().unwrap().data_dir.join("beam-proof.step");
        h.cx(|cx| area.download(cx, "step", path.clone()));
        wait(&mut h, &mut area);
        assert!(std::fs::read(path).unwrap().starts_with(b"ISO-10303-21;"));
        assert_eq!(h.project.document(), &original);
        h.project.apply(json!({"name":"Changed"}), None).unwrap();
        h.cx(|cx| area.poll(cx));
        assert!(area.downloads.is_null());
        assert_eq!(area.error, h.tr.t("beam.changed"));
    }
}
