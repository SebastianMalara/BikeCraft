//! Shared-shell dialogs and navigation; editing remains in the owning native areas.
use super::*;
use serde_json::json;
#[derive(Default)]
pub(super) struct Workbench {
    pub creation: super::creation::Creation,
    pub palettes: super::palettes::Palettes,
    pub tasks: bool,
    pub review: bool,
    pub review_raise: bool,
    pub last_control: Option<egui::Id>,
    pub last_panel: Option<Panel>,
    pub resume_target: Option<egui::Id>,
}
impl Shell {
    pub(super) fn open_new(&mut self) {
        let preset = self.presets.first().map_or("road", |(id, _)| id);
        self.workbench.creation.show(&self.tr, preset);
    }
    pub(super) fn shell_request(&mut self, request: &Request, context: &egui::Context) -> bool {
        let (id, payload) = match request {
            Request::Open(id) => (id.as_str(), None),
            Request::OpenWith { id, payload } => (id.as_str(), Some(payload)),
            _ => return false,
        };
        match id {
            "new-project" => {
                self.open_new();
                if let Some(v) = payload {
                    if let Some(name) = v["name"].as_str() {
                        self.workbench.creation.name = name.into();
                    }
                    if let Some(preset) = v["preset"].as_str() {
                        self.workbench.creation.preset = preset.into();
                    }
                    if v["validate"] == true {
                        self.workbench.creation.error =
                            self.workbench.creation.candidate(&self.project, &self.tr).err().unwrap_or_default();
                    }
                }
            }
            "studio-tasks" => self.workbench.tasks = true,
            "project-checks" => {
                self.workbench.review = true;
                self.workbench.review_raise = true;
            }
            "palette" => {
                if let Some(p) = payload
                    .and_then(|v| v["panel"].as_str())
                    .and_then(|id| Panel::ALL.into_iter().find(|p| p.key() == id || p.key().replace('.', "-") == id))
                {
                    self.workbench.palettes.show(p);
                }
            }
            "palette-layout" => {
                if let Some(v) = payload {
                    self.workbench.palettes.apply(v);
                    if std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
                        if let (Some(w), Some(h)) = (v["viewport"][0].as_f64(), v["viewport"][1].as_f64()) {
                            if w.is_finite() && h.is_finite() {
                                context.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                                    w.clamp(560., 2000.) as f32,
                                    h.clamp(620., 1800.) as f32,
                                )));
                            }
                        }
                    }
                }
            }
            "task" => {
                if let Some(task) = payload.and_then(|v| v["task"].as_str()) {
                    self.task(task, context);
                }
            }
            "resume-editor" => {
                if let Some(p) = self.workbench.last_panel {
                    self.workbench.palettes.show(p);
                } else {
                    self.workbench.palettes.show(Panel::Geometry);
                }
                if let Some(id) = self.workbench.last_control {
                    self.workbench.palettes.focus = None;
                    self.workbench.resume_target = Some(id);
                }
            }
            "focus-drawing" => {
                self.dispatch(Request::Open("focus-drawing-canvas".into()), context);
            }
            _ => return false,
        }
        crate::smoke::proof_result(&json!({"ok":true,"route":id}));
        true
    }
    fn task(&mut self, task: &str, context: &egui::Context) {
        self.workbench.tasks = false;
        match task {
            "geometry" => {
                self.workbench.palettes.show(Panel::Geometry);
                self.dispatch(Request::Open("geometry-task".into()), context);
            }
            "wheels" => {
                self.workbench.palettes.show(Panel::Wheels);
                self.dispatch(
                    if self.project.document()["wheels"].is_object() {
                        Request::Open("wheels".into())
                    } else {
                        Request::OpenWith { id: "geometry-focus".into(), payload: json!({"field":"rear_tire_height"}) }
                    },
                    context,
                );
            }
            "steering" => {
                if crate::area::editor_recovery(context).is_none() {
                    self.workbench.palettes.show(Panel::Cockpit);
                    self.dispatch(Request::Open("steering".into()), context);
                }
            }
            "export" => {
                if crate::area::editor_recovery(context).is_none() {
                    self.dispatch(Request::Open("drawing-export".into()), context);
                }
            }
            _ => {}
        }
    }
    pub(super) fn panel_contents(&mut self, panel: Panel, ui: &mut egui::Ui) {
        let context = ui.ctx().clone();
        self.with_cx(&context, |areas, cx| {
            for area in areas.iter() {
                if area.panels().contains(&panel) {
                    area.panel(panel, ui, cx);
                }
            }
        });
        if let Some(response) = context.memory(|m| m.focused()).and_then(|id| context.read_response(id)) {
            if response.layer_id == ui.layer_id() {
                self.workbench.last_control = Some(response.id);
                self.workbench.last_panel = Some(panel);
            }
        }
    }
    pub(super) fn palette_windows(&mut self, context: &egui::Context) {
        let mut palettes = std::mem::take(&mut self.workbench.palettes);
        let tr = self.tr;
        palettes.windows(context, &tr, |panel, ui| self.panel_contents(panel, ui));
        if let Some(id) = self.workbench.resume_target.take() {
            if context.read_response(id).is_some_and(|r| r.enabled()) {
                context.memory_mut(|m| m.request_focus(id));
            } else {
                palettes.focus = self.workbench.last_panel;
                context.request_repaint();
            }
        }
        self.workbench.palettes = palettes;
    }
    pub(super) fn shell_windows(&mut self, context: &egui::Context) {
        self.new_dialog(context);
        if self.workbench.tasks {
            let mut open = true;
            let mut task = None;
            egui::Window::new(self.tr.t("tasks.entry"))
                .id(egui::Id::new("studio-tasks"))
                .collapsible(false)
                .default_width(420.)
                .open(&mut open)
                .show(context, |ui| {
                    ui.label(self.tr.t("tasks.help"));
                    for (id, label) in [
                        ("geometry", "tasks.geometry"),
                        ("wheels", "tasks.wheels"),
                        ("steering", "tasks.steering"),
                        ("export", "drawing.export"),
                    ] {
                        if ui
                            .add_enabled(
                                !["steering", "export"].contains(&id)
                                    || crate::area::editor_recovery(context).is_none(),
                                egui::Button::new(self.tr.t(label)),
                            )
                            .clicked()
                        {
                            task = Some(id);
                        }
                    }
                    if ui.button(self.tr.t("common.close")).clicked() {
                        self.workbench.tasks = false;
                    }
                });
            self.workbench.tasks &= open && !context.input(|i| i.key_pressed(Key::Escape));
            if let Some(task) = task {
                self.task(task, context);
            }
        }
        let checks = super::checks::findings(self.project.preview(), &self.tr);
        if checks.is_empty() {
            self.workbench.review = false;
        }
        if self.workbench.review {
            let mut open = true;
            let mut chosen = None;
            let response = egui::Window::new(self.tr.f("projectChecks.title", &[("count", &checks.len().to_string())]))
                .id(egui::Id::new("project-checks"))
                .default_width(560.)
                .open(&mut open)
                .show(context, |ui| {
                    ui.label(self.tr.t("projectChecks.scope"));
                    for check in checks {
                        if ui.button(&check.label).clicked() {
                            chosen = Some(check);
                        }
                    }
                    if ui.button(self.tr.t("common.close")).clicked() {
                        self.workbench.review = false;
                    }
                });
            if self.workbench.review_raise {
                if let Some(response) = response {
                    context.move_to_top(response.response.layer_id);
                }
                self.workbench.review_raise = false;
            }
            self.workbench.review &= open && !context.input(|i| i.key_pressed(Key::Escape));
            if let Some(check) = chosen {
                self.workbench.palettes.show(check.panel);
                self.dispatch(check.request, context);
            }
        }
    }
    pub(super) fn shell_status(&mut self, ui: &mut egui::Ui) {
        let recovery = crate::area::editor_recovery(ui.ctx());
        let mut action = None;
        let mut retry = false;
        ui.horizontal_wrapped(|ui| {
            let text =
                recovery.as_ref().map(|r| r.message.as_str()).or_else(|| self.notice.as_ref().map(|n| n.text.as_str()));
            let error = recovery.is_some() || self.notice.as_ref().is_some_and(|n| n.error);
            if let Some(text) = text {
                if error {
                    ui.colored_label(ui.visuals().error_fg_color, text);
                } else {
                    ui.label(text);
                }
            } else {
                ui.label(self.tr.t("desktop.hint"));
            }
            if let Some(recovery) = &recovery {
                if recovery.field.is_some() && ui.button(self.tr.t("tasks.correct")).clicked() {
                    action = Some("geometry-correct");
                }
                if ui.button(self.tr.t("inspector.restore")).clicked() {
                    action = Some("geometry-restore");
                }
                if ui.button(self.tr.t("common.retry")).clicked() {
                    action = Some("geometry-retry");
                }
            } else if error && ui.button(self.tr.t("common.retry")).clicked() {
                retry = true;
            }
            let checks = super::checks::findings(self.project.preview(), &self.tr);
            if !checks.is_empty()
                && ui.button(self.tr.f("projectChecks.title", &[("count", &checks.len().to_string())])).clicked()
            {
                self.workbench.review = true;
                self.workbench.review_raise = true;
            }
            let host = match self.host.state() {
                HostState::Ready(_) => "desktop.cad.ready",
                HostState::Starting => "desktop.cad.starting",
                HostState::Failed { .. } => "desktop.cad.unavailable",
                HostState::Stopped => "desktop.cad.stopped",
            };
            ui.weak(format!("{} · {}", self.tr.t("desktop.engine.inProcess"), self.tr.t(host)));
        });
        if let Some(action) = action {
            self.workbench.palettes.show(Panel::Geometry);
            self.dispatch(Request::Open(action.into()), ui.ctx());
        }
        if retry {
            let result = self.project.retry_core();
            if result.is_ok() {
                self.notice = None;
            }
            self.notify(result, None);
        }
    }
}
