//! Studio CAD generation and verified artifact downloads, without blocking the editor.
use super::capabilities::{self, Capabilities};
use super::jobs::{self, Format, Job, Saved};
use crate::area::{Area, Bar, Cx, Event, Panel, Pending, Request};
use crate::i18n::I18n;
use crate::service::{Client, ExportKind, Exported};
use eframe::egui;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

enum Reply {
    Current(Value),
    Restored { current: Option<Value>, completed: Option<Value> },
}
type Download = Result<(Vec<PathBuf>, Option<Exported>), String>;

pub struct Export3d {
    preview: super::cad_preview::Preview,
    family: super::family::Family,
    open: bool,
    initialized: bool,
    bootstrap: Pending<Result<Value, String>>,
    bootstrapped: bool,
    declared: Capabilities,
    saved: Saved,
    control: Pending<Result<Reply, String>>,
    downloading: Pending<Download>,
    exporting: Pending<Result<(Exported, Value), String>>,
    next_poll: Instant,
    joints: Vec<String>,
    error: String,
    notice: String,
    cad_record: Option<(Format, Value, Value)>,
    cad_results: Vec<(Format, Value, Value)>,
    auto_save: Option<PathBuf>,
    lineage: Value,
    generation: u64,
}
impl Default for Export3d {
    fn default() -> Self {
        Self {
            preview: super::cad_preview::Preview::default(),
            family: super::family::Family::default(),
            open: false,
            initialized: false,
            bootstrap: Pending::default(),
            bootstrapped: false,
            declared: Capabilities::default(),
            saved: Saved::default(),
            control: Pending::default(),
            downloading: Pending::default(),
            exporting: Pending::default(),
            next_poll: Instant::now(),
            joints: Vec::new(),
            error: String::new(),
            notice: String::new(),
            cad_record: None,
            cad_results: Vec::new(),
            auto_save: None,
            lineage: Value::Null,
            generation: 0,
        }
    }
}
impl Export3d {
    fn busy(&self) -> bool {
        self.control.busy() || self.exporting.busy() || self.saved.current.as_ref().is_some_and(Job::active)
    }
    fn allowed(&self, cx: &Cx) -> bool {
        self.declared.cad && capabilities::ordinary_cad(cx.project.document())
    }
    fn path(cx: &Cx) -> Option<PathBuf> {
        cx.host.paths.as_ref().ok().map(|paths| paths.config_dir.join("builds.json"))
    }
    fn persist(&mut self, cx: &Cx) {
        if let Some(path) = Self::path(cx) {
            if super::files::write_json(&path, &serde_json::to_value(&self.saved).unwrap()).is_err() {
                self.notice = cx.t("desktop.project.buildPersistence");
            }
        }
    }
    fn client(&mut self, cx: &mut Cx) -> Option<Client> {
        match cx.host.client(cx.tr) {
            Ok(client) => Some(client),
            Err(error) => {
                self.error = error;
                None
            }
        }
    }
    fn choose(&mut self, format: Format, cx: &mut Cx) {
        if !self.allowed(cx) || self.busy() {
            return;
        }
        if format == Format::SolidCraft {
            self.start(false, cx);
            return;
        }
        if let Some(path) = super::files::dialog(cx)
            .add_filter(cx.t(format.label()), &[format.extension()])
            .set_file_name(format!("{}.{}", cx.project.name(), format.extension()))
            .save_file()
        {
            self.export(format, path, cx);
        }
    }
    fn export(&mut self, format: Format, path: PathBuf, cx: &mut Cx) {
        if !self.allowed(cx) || self.busy() {
            cx.emit(Event::Exported(Err(cx.t("desktop.project.cadScope"))));
            return;
        }
        if format == Format::SolidCraft {
            self.auto_save = Some(path);
            self.start(false, cx);
            return;
        }
        let Some(client) = self.client(cx) else {
            cx.emit(Event::Exported(Err(self.error.clone())));
            return;
        };
        let document = cx.project.document().clone();
        let snapshot = document.clone();
        self.error.clear();
        self.open = true;
        cx.notify(cx.tr.f("desktop.export.running", &[("format", &cx.t(format.label()))]));
        self.cad_record = Some((format, Value::Null, snapshot));
        self.exporting.start(cx.egui, move || jobs::export_cad(&client, format, &document, &path));
    }
    fn start(&mut self, update: bool, cx: &mut Cx) {
        if !self.allowed(cx) || self.busy() {
            return;
        }
        let source = if update {
            let Some(job) = self
                .saved
                .completed
                .as_ref()
                .filter(|job| job.can_update(cx.project.document(), cx.project.generation()))
            else {
                return;
            };
            Some(job.clone())
        } else {
            None
        };
        let document = cx.project.document().clone();
        let joints = if let Some(source) = &source {
            source.record["miter_joints"].as_array().cloned().unwrap_or_default()
        } else {
            self.joints
                .iter()
                .filter(|joint| jobs::joint_available(cx.project.preview(), joint))
                .map(|joint| json!(joint))
                .collect()
        };
        self.start_job(document, joints, source, cx);
    }
    fn start_job(&mut self, document: Value, joints: Vec<Value>, source: Option<Job>, cx: &mut Cx) {
        let Some(client) = self.client(cx) else {
            if self.auto_save.take().is_some() {
                cx.emit(Event::Exported(Err(self.error.clone())));
            }
            return;
        };
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let mut payload =
            json!({"document":document,"idempotency_key":format!("native-{}-{nonce}",std::process::id())});
        if !joints.is_empty() {
            payload["miter_joints"] = json!(joints);
        }
        if let Some(source) = source {
            payload["source_job_id"] = json!(source.id);
        }
        self.saved.current = Some(Job {
            id: None,
            document: document.clone(),
            origin: self.lineage.clone(),
            name: document.get("frame").unwrap_or(&document)["geometry"]["name"].as_str().unwrap_or("BikeCraft").into(),
            payload: payload.clone(),
            record: Value::Null,
            generation: Some(cx.project.generation()),
        });
        self.error.clear();
        self.open = true;
        self.persist(cx);
        self.control.start(cx.egui, move || jobs::command(&client, "start", &payload).map(Reply::Current));
    }
    fn family_action(&mut self, action: super::family::Action, cx: &mut Cx) {
        if self.busy() || !self.declared.cad || !self.declared.study_documents {
            return;
        }
        let Some(client) = self.client(cx) else {
            return;
        };
        self.error.clear();
        self.open = true;
        match action {
            super::family::Action::SolidCraft { document, options } => {
                let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
                let payload = json!({"document":document,"study":options,"idempotency_key":format!("native-family-{}-{nonce}",std::process::id())});
                self.saved.current = Some(Job {
                    id: None,
                    document,
                    origin: self.lineage.clone(),
                    name: cx.project.name().into(),
                    payload: payload.clone(),
                    record: Value::Null,
                    generation: Some(cx.project.generation()),
                });
                self.persist(cx);
                self.control.start(cx.egui, move || jobs::command(&client, "start", &payload).map(Reply::Current));
            }
            super::family::Action::Cad { document, format, destination } => {
                self.cad_record = Some((format, Value::Null, cx.project.document().clone()));
                self.exporting.start(cx.egui, move || jobs::export_cad(&client, format, &document, &destination));
            }
        }
    }
    fn command(&mut self, action: &'static str, cx: &mut Cx) {
        if self.control.busy() {
            return;
        }
        let Some(job) = &self.saved.current else {
            return;
        };
        let id = job.id.clone();
        let payload = job.payload.clone();
        let Some(client) = self.client(cx) else {
            return;
        };
        self.error.clear();
        self.control.start(cx.egui, move || {
            let result = match (action, id) {
                ("status", Some(id)) => jobs::status(&client, &id),
                (_, Some(id)) => jobs::command(&client, action, &json!({"job_id":id})),
                _ => jobs::command(&client, "start", &payload),
            }?;
            Ok(Reply::Current(result))
        });
    }
    fn restore(&mut self, cx: &mut Cx) {
        if !self.declared.cad {
            return;
        }
        let Some(path) = Self::path(cx).filter(|path| path.is_file()) else {
            return;
        };
        match Saved::read(&path, cx.project.document(), cx.project.generation()) {
            Ok(saved) => self.saved = saved,
            Err(_) => {
                self.notice = cx.t("desktop.project.buildRestore");
                return;
            }
        }
        let Some(client) = self.client(cx) else {
            return;
        };
        let current = self.saved.current.as_ref().and_then(|job| job.id.clone());
        let completed = self.saved.completed.as_ref().and_then(|job| job.id.clone());
        self.control.start(cx.egui, move || {
            let previous = completed.as_ref().and_then(|id| jobs::status(&client, id).ok());
            let active = match current {
                Some(id) => Some(jobs::status(&client, &id)?),
                None => None,
            };
            Ok(Reply::Restored { current: active, completed: previous })
        });
    }
    fn accept(&mut self, record: Value, cx: &mut Cx) {
        let Some(job) = &mut self.saved.current else {
            return;
        };
        if let Err(error) = job.accept(record) {
            self.error = error;
            return;
        }
        if job.record["status"] == "complete" {
            self.saved.completed = Some(job.clone());
            if let Some(path) = self.auto_save.take() {
                self.save_native_pair(path, cx);
            }
        } else if !job.active() && self.auto_save.take().is_some() {
            cx.emit(Event::Exported(Err(self.error_text(cx.tr))));
        }
        self.persist(cx);
        self.next_poll = Instant::now() + Duration::from_millis(500);
    }
    fn error_text(&self, tr: &I18n) -> String {
        let record = self.saved.current.as_ref().map(|j| &j.record);
        let code = record.and_then(|r| r["error"]["code"].as_str()).unwrap_or("build_failed");
        let key = format!("build.error.{code}");
        let text = record.and_then(|r| r["error"]["message"].as_str()).unwrap_or_default();
        if I18n::has(&key) {
            if matches!(code, "build_failed" | "validation_failed" | "worker_start_failed") && !text.is_empty() {
                format!("{} {text}", tr.t(&key))
            } else {
                tr.t(&key)
            }
        } else {
            text.into()
        }
    }
    fn save_native_pair(&mut self, path: PathBuf, cx: &mut Cx) {
        let Some(job) = self.saved.completed.clone() else {
            return;
        };
        let Some(client) = self.client(cx) else {
            cx.emit(Event::Exported(Err(self.error.clone())));
            return;
        };
        self.downloading.start(cx.egui, move || {
            let native = jobs::save_artifact(&client, &job.record, "native", &path)?;
            let step = jobs::save_artifact(&client, &job.record, "step", &path.with_extension("step"))?;
            let files = vec![native, step];
            let exported = Exported {
                kind: ExportKind::SolidCraft,
                files: files.clone(),
                count: job.record["body_count"].as_u64(),
                version: None,
            };
            Ok((files, Some(exported)))
        });
    }
    fn save_link(&mut self, artifact: jobs::Artifact, record: Value, cx: &mut Cx) {
        if self.downloading.busy() {
            return;
        }
        let Some(path) = super::files::dialog(cx).set_file_name(artifact.filename).save_file() else {
            return;
        };
        let Some(client) = self.client(cx) else {
            return;
        };
        self.error.clear();
        self.downloading.start(cx.egui, move || {
            jobs::save_artifact(&client, &record, artifact.kind, &path).map(|path| (vec![path], None))
        });
    }
    fn results(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let Some(job) = self.saved.completed.clone() else {
            return;
        };
        if job.record["status"] != "complete" {
            return;
        }
        ui.separator();
        ui.heading(cx.t("build.results"));
        let digest = job.record["input_sha256"].as_str().unwrap_or_default();
        ui.label(format!("{} · {}", job.name, digest.chars().take(12).collect::<String>()));
        ui.label(cx.t(if job.stale(cx.project.document()) { "build.staleResults" } else { "build.currentResults" }));
        if let Some(count) = job.record["body_count"].as_u64() {
            ui.label(cx.tr.f(
                if count == 1 { "build.verifiedBody" } else { "build.verifiedBodies" },
                &[("count", &count.to_string())],
            ));
        }
        if let Some(source) = job.record["source"]["input_sha256"].as_str() {
            ui.label(cx.tr.f("build.source.revision", &[("revision", &source.chars().take(12).collect::<String>())]));
        }
        if let Some(summary) = job.record["update_summary"].as_object() {
            let counts = ["preserved", "added", "removed", "replaced"]
                .map(|key| (key, summary.get(key).and_then(Value::as_array).map_or(0, Vec::len).to_string()));
            ui.label(cx.tr.f(
                "build.updateSummary",
                &counts.iter().map(|(key, value)| (*key, value.as_str())).collect::<Vec<_>>(),
            ));
        }
        let mut chosen = None;
        ui.add_enabled_ui(!self.downloading.busy(), |ui| {
            ui.horizontal_wrapped(|ui| {
                for artifact in jobs::artifacts(&job.record, false) {
                    if ui.button(cx.t(artifact.key)).clicked() {
                        chosen = Some(artifact);
                    }
                }
            });
            if jobs::artifacts(&job.record, true).next().is_some() {
                egui::CollapsingHeader::new(cx.t("build.source.files")).show(ui, |ui| {
                    for artifact in jobs::artifacts(&job.record, true) {
                        if ui.button(cx.t(artifact.key)).clicked() {
                            chosen = Some(artifact);
                        }
                    }
                });
            }
        });
        if let Some(artifact) = chosen {
            self.save_link(artifact, job.record.clone(), cx);
        }
        if job.record["download"]["mesh"].is_string() && ui.button(cx.t("cadPreview.open")).clicked() {
            self.preview.show(cx, &job);
        }
        ui.weak(cx.t("build.modelScope"));
    }
    fn content(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        if !self.declared.cad {
            ui.label(cx.t("desktop.project.cadUnavailable"));
            return;
        }
        if !capabilities::ordinary_cad(cx.project.document()) {
            ui.label(cx.t("desktop.project.cadScope"));
        }
        ui.label(cx.t("build.dialog.help"));
        let allowed = self.allowed(cx) && !self.busy();
        ui.add_enabled_ui(allowed, |ui| {
            ui.label(cx.t("build.dialog.solidcraft"));
            ui.horizontal_wrapped(|ui| {
                if ui.button(cx.t("build.dialog.solidcraftAction")).clicked() {
                    self.start(false, cx);
                }
                let can_update = self
                    .saved
                    .completed
                    .as_ref()
                    .is_some_and(|job| job.can_update(cx.project.document(), cx.project.generation()));
                if ui.add_enabled(can_update, egui::Button::new(cx.t("build.update"))).clicked() {
                    self.start(true, cx);
                }
            });
            if let Some(job) = self
                .saved
                .completed
                .as_ref()
                .filter(|job| job.can_update(cx.project.document(), cx.project.generation()))
            {
                ui.weak(cx.t("build.options.help"));
                ui.label(cx.tr.f(
                    "build.source.revision",
                    &[(
                        "revision",
                        &job.record["input_sha256"].as_str().unwrap_or_default().chars().take(12).collect::<String>(),
                    )],
                ));
            }
            egui::CollapsingHeader::new(
                cx.t("build.selectedMiters").replace("{count}", &self.joints.len().to_string()),
            )
            .show(ui, |ui| {
                ui.weak(cx.t("desktop.project.miterHelp"));
                for joint in jobs::JOINTS {
                    let mut selected = self.joints.iter().any(|value| value == joint);
                    if ui
                        .add_enabled(
                            jobs::joint_available(cx.project.preview(), joint),
                            egui::Checkbox::new(&mut selected, cx.t(&format!("miter.joint.{joint}"))),
                        )
                        .changed()
                    {
                        jobs::select_joint(&mut self.joints, joint, selected);
                    }
                }
            });
            ui.separator();
            ui.weak(cx.t("build.dialog.fcstd"));
            ui.horizontal(|ui| {
                for format in [Format::Fcstd, Format::FreecadStep] {
                    if ui.button(cx.t(format.label())).clicked() {
                        self.choose(format, cx);
                    }
                }
            });
            ui.weak(cx.t("build.dialog.step"));
            if ui.button(cx.t(Format::Step.label())).clicked() {
                self.choose(Format::Step, cx);
            }
        });
        if let Some(job) = self.saved.current.clone() {
            ui.separator();
            let state = job.record["status"].as_str().unwrap_or("queued");
            let key =
                format!("build.{}.{state}", if job.record["source"].is_object() { "updateState" } else { "state" });
            ui.strong(cx.t(&key));
            if job.stale(cx.project.document()) {
                ui.label(cx.t("build.staleJob"));
            }
            if job.record["error"].is_object() {
                ui.colored_label(ui.visuals().error_fg_color, self.error_text(cx.tr));
            }
            ui.add_enabled_ui(!self.control.busy(), |ui| {
                if job.active() && state != "cancelling" && ui.button(cx.t("build.cancel")).clicked() {
                    self.command("cancel", cx);
                }
                if !self.error.is_empty() || matches!(state, "failed" | "cancelled" | "interrupted") {
                    if ui.button(cx.t("build.retry")).clicked() {
                        self.command(if job.active() { "status" } else { "retry" }, cx);
                    }
                    if ui.add_enabled(allowed, egui::Button::new(cx.t("build.fresh"))).clicked() {
                        self.start(false, cx);
                    }
                }
            });
        }
        for (format, record, document) in self.cad_results.clone() {
            ui.separator();
            ui.strong(cx.t(format.label()));
            ui.label(cx.t(if document == *cx.project.document() {
                "build.currentResults"
            } else {
                "build.staleResults"
            }));
            let revision = record["document_sha256"].as_str().unwrap_or_default().chars().take(12).collect::<String>();
            let version = record[if format == Format::Step { "ocp_version" } else { "freecad_version" }]
                .as_str()
                .unwrap_or_default();
            ui.label(format!("{version} · {revision}"));
            let filename = format!(
                "{}.{}",
                document
                    .pointer("/frame/geometry/name")
                    .or_else(|| document.pointer("/geometry/name"))
                    .and_then(Value::as_str)
                    .unwrap_or("BikeCraft"),
                format.extension()
            );
            if ui
                .add_enabled(
                    !self.downloading.busy(),
                    egui::Button::new(cx.t(if format == Format::Fcstd {
                        "freecad.download"
                    } else {
                        "freecad.downloadStep"
                    })),
                )
                .clicked()
            {
                if let Some(path) = super::files::dialog(cx).set_file_name(filename).save_file() {
                    if let Some(client) = self.client(cx) {
                        self.downloading.start(cx.egui, move || {
                            client.download(&record["download"], &path).map(|()| (vec![path], None))
                        });
                    }
                }
            }
        }
        self.results(ui, cx);
        if self.busy() || self.downloading.busy() {
            ui.spinner();
        }
        if !self.notice.is_empty() {
            ui.label(&self.notice);
        }
        if !self.error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.error);
        }
    }
}
impl Area for Export3d {
    fn id(&self) -> &'static str {
        "export3d"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Project]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        egui::CollapsingHeader::new(cx.t("topologyStudies.title")).show(ui, |ui| {
            ui.weak(cx.t("topologyStudies.help"));
            let flags = capabilities::current(cx.egui);
            for (family, label) in [("tandem", "topologyStudies.tandem"), ("long_john", "topologyStudies.longJohn")] {
                let marker = &cx.project.document()["special_frame"]["family"];
                if ui
                    .add_enabled(
                        flags.study_documents && (marker.is_null() || marker == family),
                        egui::Button::new(cx.t(label)),
                    )
                    .clicked()
                {
                    self.family.show_kind(cx, family);
                }
            }
            if !flags.study_documents {
                ui.weak(cx.t("topologyStudies.localOnly"));
            }
        });
    }
    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Project
            && cx.project.document()["special_frame"].is_object()
            && ui.button(cx.t("special.catalog.edit")).clicked()
        {
            self.family.show(cx);
        }
        if bar != Bar::Project || !self.declared.cad {
            return;
        }
        let mut chosen = None;
        ui.add_enabled_ui(self.allowed(cx), |ui| {
            ui.menu_button(cx.t("build.generate"), |ui| {
                for format in Format::ALL {
                    if ui.add_enabled(!self.busy(), egui::Button::new(cx.t(format.label()))).clicked() {
                        chosen = Some(format);
                        ui.close();
                    }
                }
                if ui.button(cx.t("build.feedback")).clicked() {
                    self.open = true;
                    ui.close();
                }
            });
        });
        if self.busy() {
            ui.spinner();
        }
        if self.saved.current.is_some() && ui.button(cx.t("build.review")).clicked() {
            self.open = true;
        }
        if let Some(job) = &self.saved.completed {
            if job.record["status"] == "complete"
                && job.record["download"]["mesh"].is_string()
                && ui.button(cx.t("cadPreview.open")).clicked()
            {
                self.preview.show(cx, job);
            }
        }
        if let Some(format) = chosen {
            self.choose(format, cx);
        }
    }
    fn poll(&mut self, cx: &mut Cx) {
        self.preview.poll(cx);
        for action in self.family.poll(cx) {
            self.family_action(action, cx);
        }
        if !self.initialized {
            self.initialized = true;
            self.lineage = cx.project.document().clone();
            self.generation = cx.project.generation();
        }
        if !self.bootstrapped && !self.bootstrap.busy() {
            if let Ok(client) = cx.host.client(cx.tr) {
                self.bootstrap.start(cx.egui, move || client.json("GET", "/api/project", None, None, jobs::QUICK));
            }
        }
        if let Some(result) = self.bootstrap.take() {
            self.bootstrapped = true;
            match result {
                Ok(bootstrap) => {
                    self.declared = Capabilities::declared(&bootstrap["capabilities"]);
                    self.declared.store(cx.egui);
                    debug_assert_eq!(capabilities::current(cx.egui), self.declared);
                    if self.saved.current.is_none() {
                        self.restore(cx);
                    }
                }
                Err(error) => self.error = error,
            }
        }
        if let Some(result) = self.exporting.take() {
            match result {
                Ok((exported, record)) => {
                    if let Some((format, current, document)) = &mut self.cad_record {
                        *current = record;
                        self.cad_results.retain(|(known, _, _)| known != format);
                        self.cad_results.push((*format, current.clone(), document.clone()));
                    }
                    cx.notify(exported.summary(cx.tr));
                    cx.emit(Event::Exported(Ok(exported)));
                }
                Err(error) => {
                    self.error = error.clone();
                    cx.fail(error.clone());
                    cx.emit(Event::Exported(Err(error)));
                }
            }
        }
        if let Some(result) = self.control.take() {
            match result {
                Ok(Reply::Current(record)) => self.accept(record, cx),
                Ok(Reply::Restored { current, completed }) => {
                    if let (Some(job), Some(record)) = (&mut self.saved.completed, completed) {
                        if record["status"] == "complete" {
                            if let Err(error) = job.accept(record) {
                                self.error = error;
                            }
                        } else {
                            self.saved.completed = None;
                        }
                    } else {
                        self.saved.completed = None;
                    }
                    if let Some(record) = current {
                        self.accept(record, cx);
                    }
                }
                Err(error) => {
                    self.error = error.clone();
                    if self.auto_save.take().is_some() {
                        cx.emit(Event::Exported(Err(error)));
                    }
                }
            }
        }
        if let Some(result) = self.downloading.take() {
            match result {
                Ok((paths, exported)) => {
                    self.notice = paths.iter().map(|path| path.display().to_string()).collect::<Vec<_>>().join("\n");
                    if let Some(exported) = exported {
                        cx.notify(exported.summary(cx.tr));
                        cx.emit(Event::Exported(Ok(exported)));
                    }
                }
                Err(error) => {
                    self.error = error.clone();
                    cx.fail(error.clone());
                    cx.emit(Event::Exported(Err(error)));
                }
            }
        }
        if !self.control.busy()
            && self.error.is_empty()
            && Instant::now() >= self.next_poll
            && self.saved.current.as_ref().is_some_and(Job::active)
        {
            self.command("status", cx);
        }
        if self.busy() || self.downloading.busy() || !self.bootstrapped {
            cx.egui.request_repaint_after(Duration::from_millis(100));
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if let Request::OpenWith { id, payload } = request {
            if id == "cad-preview" && self.declared.cad {
                self.preview.show_fixture(payload.clone());
                return true;
            }
        }
        if matches!(request, Request::Open(id) if id == "cad-preview") {
            if self.declared.cad {
                if let Some(job) = &self.saved.completed {
                    self.preview.show(cx, job);
                }
            }
            return true;
        }

        match request {
            Request::BuildFrameWithMiters { document, miter_joints } => {
                let preview = cx.project.engine().preview(document, "side", cx.project.drawing_language());
                let valid = self.declared.cad
                    && capabilities::ordinary_cad(document)
                    && !self.busy()
                    && !miter_joints.is_empty()
                    && miter_joints.iter().collect::<std::collections::BTreeSet<_>>().len() == miter_joints.len()
                    && !(miter_joints.iter().any(|j| j == "down_bb")
                        && miter_joints.iter().any(|j| j == "down_bb_seat"))
                    && preview.as_ref().is_ok_and(|p| {
                        miter_joints.iter().all(|j| jobs::JOINTS.contains(&j.as_str()) && jobs::joint_available(p, j))
                    });
                self.open = true;
                if valid {
                    self.joints = miter_joints.clone();
                    self.start_job(document.clone(), miter_joints.iter().map(|j| json!(j)).collect(), None, cx);
                } else {
                    self.error = cx.t("desktop.project.cadScope");
                    cx.fail(&self.error);
                }
                true
            }
            Request::Export { kind, path } => {
                self.export((*kind).into(), path.clone(), cx);
                true
            }
            Request::Open(id) if id == self.id() || id == "build-results" => {
                self.open = true;
                if let Some(request) = super::handoff::take_build(cx.egui) {
                    if request.document != *cx.project.document()
                        || request.generation != cx.project.generation()
                        || !self.allowed(cx)
                        || self.busy()
                        || (request.miter_joints.iter().any(|j| j == "down_bb")
                            && request.miter_joints.iter().any(|j| j == "down_bb_seat"))
                        || request.miter_joints.iter().any(|joint| {
                            !jobs::JOINTS.contains(&joint.as_str())
                                || !jobs::joint_available(cx.project.preview(), joint)
                        })
                    {
                        self.error = cx.t("desktop.project.cadScope");
                    } else {
                        self.joints.clear();
                        for joint in request.miter_joints {
                            jobs::select_joint(&mut self.joints, &joint, true);
                        }
                        self.start(false, cx);
                    }
                }
                true
            }
            Request::Open(id) if matches!(id.as_str(), "tandem" | "bakfiets" | "long_john" | "family-controls") => {
                if id == "family-controls" {
                    self.family.show(cx);
                } else {
                    self.family.show_kind(cx, if id == "tandem" { "tandem" } else { "long_john" });
                }
                true
            }
            _ => false,
        }
    }
    fn project_replaced(&mut self, cx: &mut Cx) {
        self.lineage = cx.project.document().clone();
        self.generation = cx.project.generation();
        self.joints.clear();
        for job in [&mut self.saved.current, &mut self.saved.completed].into_iter().flatten() {
            job.generation =
                if job.document == self.lineage || job.origin == self.lineage { Some(self.generation) } else { None };
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        self.family.windows(cx, self.busy());
        self.preview.windows(cx);
        if !self.open {
            return;
        }
        let mut open = true;
        let context = cx.egui.clone();
        egui::Window::new(cx.t("build.dialog.title"))
            .id(egui::Id::new(self.id()))
            .open(&mut open)
            .collapsible(false)
            .default_width(690.0)
            .show(&context, |ui| {
                egui::ScrollArea::vertical().max_height(650.0).show(ui, |ui| self.content(ui, cx));
            });
        self.open = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::project::test_support::Harness;

    fn frame(h: &mut Harness, area: &mut Export3d) -> Vec<String> {
        let context = h.egui.clone();
        let output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 1000.0))),
                ..Default::default()
            },
            |ui| {
                h.cx(|cx| {
                    area.toolbar(Bar::Project, ui, cx);
                    area.windows(cx);
                });
            },
        );
        output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().into()),
                _ => None,
            })
            .collect()
    }
    #[test]
    fn capability_declarations_remove_cad_toolbar_and_show_explanation_on_direct_open() {
        let mut h = Harness::without_host();
        let mut area = Export3d { declared: Capabilities { cad: false, study_documents: true }, ..Default::default() };
        let labels = frame(&mut h, &mut area);
        assert!(!labels.contains(&h.tr.t("build.generate")));
        area.open = true;
        frame(&mut h, &mut area);
        assert!(frame(&mut h, &mut area).contains(&h.tr.t("desktop.project.cadUnavailable")));
        assert!(!h.cx(|cx| area.allowed(cx)));
    }

    #[test]
    fn build_records_keep_previous_verified_results_when_a_new_attempt_fails() {
        let mut h = Harness::without_host();
        let mut area = Export3d::default();
        let document = h.project.document().clone();
        area.saved.current = Some(Job {
            id: None,
            document: document.clone(),
            origin: document,
            name: "Road".into(),
            payload: json!({}),
            record: Value::Null,
            generation: Some(0),
        });
        h.cx(|cx| area.accept(json!({"job_id":"0123456789abcdef0123456789abcdef","status":"complete","update_eligible":true,"download":{"native":"/n"}}),cx));
        let previous = area.saved.completed.clone().unwrap().id;
        area.saved.current.as_mut().unwrap().id = None;
        h.cx(|cx| area.accept(json!({"job_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","status":"failed","error":{"code":"source_unavailable"}}),cx));
        assert_eq!(area.saved.completed.as_ref().unwrap().id, previous);
        assert!(!area.busy());
        assert_eq!(area.error_text(&h.tr), h.tr.t("build.error.source_unavailable"));
    }

    fn wait(h: &mut Harness, area: &mut Export3d, timeout: u64) {
        let deadline = Instant::now() + Duration::from_secs(timeout);
        while area.control.busy()
            || area.bootstrap.busy()
            || area.exporting.busy()
            || area.downloading.busy()
            || area.saved.current.as_ref().is_some_and(Job::active)
        {
            h.cx(|cx| area.poll(cx));
            assert!(area.error.is_empty(), "{}", area.error);
            assert!(Instant::now() < deadline, "CAD test timed out");
            std::thread::sleep(Duration::from_millis(30));
        }
    }
    #[test]
    #[ignore = "Requires the current local host runtime, SolidCraft and isolated desktop folders"]
    fn real_solidcraft_cancel_retry_update_artifacts_and_restore() {
        let mut h = Harness::start();
        let mut area = Export3d::default();
        h.cx(|cx| area.poll(cx));
        wait(&mut h, &mut area, 30);
        h.project.edit("assembly.mass_properties", json!({}), None).unwrap();
        area.saved = Saved::default();
        let captured = h.project.document().clone();
        h.project.apply(json!({"reach":386.}), None).unwrap();
        h.cx(|cx| {
            assert!(area.handle(
                &Request::BuildFrameWithMiters { document: captured.clone(), miter_joints: vec!["top_head".into()] },
                cx
            ));
        });
        assert_eq!(area.saved.current.as_ref().unwrap().document, captured);
        assert_ne!(area.saved.current.as_ref().unwrap().document, *h.project.document());
        assert_eq!(area.saved.current.as_ref().unwrap().payload["miter_joints"], json!(["top_head"]));
        // Receive the queued record, then cancel through the exact native action.
        let deadline = Instant::now() + Duration::from_secs(30);
        while area.control.busy() {
            h.cx(|cx| area.poll(cx));
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(area.error.is_empty(), "{}", area.error);
        h.cx(|cx| area.command("cancel", cx));
        wait(&mut h, &mut area, 180);
        assert!(matches!(
            area.saved.current.as_ref().unwrap().record["status"].as_str(),
            Some("cancelled" | "complete")
        ));
        if area.saved.current.as_ref().unwrap().record["status"] == "cancelled" {
            h.cx(|cx| area.command("retry", cx));
            wait(&mut h, &mut area, 240);
        }
        assert_eq!(area.saved.current.as_ref().unwrap().record["status"], "complete", "{}", area.error_text(&h.tr));
        let original = area.saved.completed.clone().unwrap();
        h.project.apply(json!({"reach":395.0}), None).unwrap();
        assert!(original.can_update(h.project.document(), h.project.generation()));
        h.cx(|cx| area.start(true, cx));
        wait(&mut h, &mut area, 240);
        let updated = area.saved.completed.clone().unwrap();
        assert_eq!(updated.record["source"]["job_id"], json!(original.id));
        assert_eq!(updated.record["miter_joints"], json!(["top_head"]));
        assert_eq!(updated.record["status"], "complete");
        let folder = h.host.paths.as_ref().unwrap().data_dir.join("verified-artifacts");
        std::fs::create_dir_all(&folder).unwrap();
        let client = h.host.client(&h.tr).unwrap();
        for artifact in jobs::artifacts(&updated.record, false).chain(jobs::artifacts(&updated.record, true)) {
            let path = folder.join(artifact.filename);
            jobs::save_artifact(&client, &updated.record, artifact.kind, &path).unwrap();
            assert!(std::fs::metadata(path).unwrap().len() > 0);
        }
        assert_eq!(jobs::artifacts(&updated.record, true).count(), 3);
        assert!(updated.record["download"]["mass_report"].is_string());
        assert!(updated.record["download"]["bom"].is_string());
        let mut reopened = Export3d::default();
        h.cx(|cx| reopened.poll(cx));
        wait(&mut h, &mut reopened, 40);
        assert_eq!(reopened.saved.completed.as_ref().unwrap().id, updated.id);
        assert!(reopened.saved.completed.as_ref().unwrap().record["download"]["manifest"].is_string());
    }
    #[test]
    #[ignore = "Requires isolated folders and the current host with SolidCraft"]
    fn real_family_solidcraft_uses_family_payload_without_generic_miters_or_update_source() {
        let mut h = Harness::start();
        for family in ["tandem", "long_john"] {
            h.project = crate::project::road();
            h.project.edit("project.special_frame.apply", json!({"family":family,"variant":"diamond"}), None).unwrap();
            let document = h.project.document().clone();
            let mut area = Export3d::default();
            let mut options = json!({"kind":if family=="tandem" {"tandem"} else {"bakfiets"},"configuration":document["special_frame"]["configuration"]});
            if family == "long_john" {
                options["handlebar_deg"] = json!(0.0);
            }
            assert!(!h.cx(|cx| area.allowed(cx)));
            h.cx(|cx| {
                area.family_action(super::super::family::Action::SolidCraft { document: document.clone(), options }, cx)
            });
            wait(&mut h, &mut area, 240);
            let job = area.saved.completed.as_ref().unwrap();
            assert_eq!(job.record["status"], "complete");
            assert!(job.payload["study"].is_object());
            assert!(job.payload["miter_joints"].is_null());
            assert!(job.payload["source_job_id"].is_null());
            assert_eq!(h.project.document(), &document);
        }
    }
    #[test]
    #[ignore = "Requires the current local host runtime, FreeCAD and isolated desktop folders"]
    fn real_freecad_fcstd_and_step_use_native_actions_and_keep_snapshot() {
        let mut h = Harness::start();
        let mut area = Export3d::default();
        let folder = h.host.paths.as_ref().unwrap().data_dir.join("freecad-proof");
        std::fs::create_dir_all(&folder).unwrap();
        let before = h.project.document().clone();
        for format in [Format::Fcstd, Format::FreecadStep] {
            let path = folder.join(format!("frame.{}", format.extension()));
            h.cx(|cx| area.export(format, path.clone(), cx));
            wait(&mut h, &mut area, 315);
            let bytes = std::fs::read(path).unwrap();
            if format == Format::Fcstd {
                assert!(bytes.starts_with(b"PK"));
            } else {
                assert!(bytes.starts_with(b"ISO-10303-21;"));
            }
            assert!(area.cad_record.as_ref().unwrap().1["freecad_version"].is_string());
            assert_eq!(h.project.document(), &before);
        }
        assert_eq!(area.cad_results.len(), 2, "Both FreeCAD formats retain their own download");
    }
}

#[cfg(test)]
mod preview_entry_tests {
    use super::*;
    #[test]
    fn completed_results_keep_the_native_preview_launcher_available_without_a_current_job() {
        let mut h = super::super::test_support::Harness::without_host();
        let document = h.project.document().clone();
        let mut area = Export3d::default();
        area.saved.completed = Some(Job {
            id: Some("a".repeat(32)),
            document: document.clone(),
            origin: document,
            name: "Pinned frame".into(),
            payload: json!({}),
            record: json!({"status":"complete","download":{"mesh":"/download/pinned/mesh"},"input_sha256":"b".repeat(64)}),
            generation: Some(h.project.generation()),
        });
        let context = h.egui.clone();
        let mut output = None;
        for _ in 0..2 {
            output = Some(context.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600., 900.))),
                    ..Default::default()
                },
                |ui| h.cx(|cx| area.toolbar(Bar::Project, ui, cx)),
            ));
        }
        let text = output
            .unwrap()
            .shapes
            .into_iter()
            .filter_map(|s| {
                if let egui::epaint::Shape::Text(t) = s.shape {
                    Some(t.galley.text().to_string())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains(&h.tr.t("cadPreview.open")));
        assert!(area.saved.current.is_none());
        assert!(h.cx(|cx| area.handle(&Request::Open("cad-preview".into()), cx)));
        assert!(!h.project.can_undo());
    }
}
