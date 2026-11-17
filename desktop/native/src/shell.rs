//! The window: toolbars, inspector panels, canvas and status line.
//!
//! The shell draws what is shared (project file actions, undo, the panel
//! layout, the unsaved-changes prompt) and hands everything else to the areas
//! in `src/areas/`. Feature code does not belong here.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};

use crate::area::{Area, Bar, Cx, Notice, Panel, Request};
use crate::areas::{self, documents::Documents};
use crate::core::Engine;
use crate::host::HostState;
use crate::i18n::I18n;
use crate::project::Project;
use crate::service::HostService;
use crate::smoke::TestHooks;

/// Something that replaces or closes the project and may lose changes.
#[derive(Clone, PartialEq)]
enum Pending {
    New,
    Open,
    Replace { document: serde_json::Value, message: Option<String> },
    Close,
}

pub struct Shell {
    project: Project,
    tr: I18n,
    host: Arc<HostService>,
    documents: Documents,
    areas: Vec<Box<dyn Area>>,
    presets: Vec<(String, String)>,
    preset: String,
    notice: Option<Notice>,
    pending: Option<Pending>,
    close_confirmed: bool,
    generation: u64,
    hooks: TestHooks,
}

impl Shell {
    pub fn new(context: &egui::Context, project: Option<PathBuf>) -> Result<Self, String> {
        let tr = I18n::detect();
        let mut model = Project::new(Engine::new()?, "road", tr.language())?;
        let mut notice = None;
        if let Some(path) = &project {
            if let Err(text) = model.open(path) {
                notice = Some(Notice { text, error: true });
            }
        }
        let wake = context.clone();
        let host = Arc::new(HostService::new(move || wake.request_repaint()));
        let starter = host.clone();
        // Start-up takes seconds: the editor is usable meanwhile.
        std::thread::spawn(move || starter.start());
        Ok(Self {
            presets: model.presets(),
            generation: model.generation(),
            project: model,
            tr,
            host,
            documents: Documents::default(),
            areas: areas::all(),
            preset: "road".into(),
            notice,
            pending: None,
            close_confirmed: false,
            hooks: TestHooks::from_environment(),
        })
    }

    /// Run `action` with a context for the areas, then apply what they asked for.
    fn with_cx<R>(&mut self, context: &egui::Context, action: impl FnOnce(&mut AreasMut, &mut Cx) -> R) -> R {
        let mut requests = Vec::new();
        let mut events = Vec::new();
        let result = {
            let mut cx = Cx {
                project: &mut self.project,
                tr: &self.tr,
                host: &self.host,
                egui: context,
                notice: &mut self.notice,
                requests: &mut requests,
                events: &mut events,
            };
            let mut areas = AreasMut { documents: &mut self.documents, others: &mut self.areas };
            action(&mut areas, &mut cx)
        };
        for event in events {
            self.hooks.event(&event);
        }
        for request in requests {
            self.dispatch(request, context);
        }
        result
    }

    fn dispatch(&mut self, request: Request, context: &egui::Context) {
        match request {
            Request::SetUiLanguage(language) => {
                if self.tr.set_language(&language) {
                    for (id, name) in &mut self.presets {
                        *name = self.tr.t(&format!("preset.{id}"));
                    }
                }
            }
            Request::ReplaceProject { document, message } => {
                self.request(Pending::Replace { document, message }, context)
            }
            other => {
                self.with_cx(context, |areas, cx| {
                    for area in areas.iter() {
                        if area.handle(&other, cx) {
                            break;
                        }
                    }
                });
            }
        }
    }

    fn notify(&mut self, outcome: Result<(), String>, done: Option<String>) {
        match outcome {
            Ok(()) => {
                if let Some(text) = done {
                    self.notice = Some(Notice { text, error: false });
                }
            }
            Err(text) => self.notice = Some(Notice { text, error: true }),
        }
    }

    // ------------------------------------------------------------ project files

    /// Run an action that discards the project, asking first if it has changes.
    fn request(&mut self, action: Pending, context: &egui::Context) {
        if self.project.is_modified() && !self.hooks.active() {
            self.pending = Some(action);
        } else {
            self.perform(action, context);
        }
    }

    fn perform(&mut self, action: Pending, context: &egui::Context) {
        match action {
            Pending::New => {
                let outcome = self.project.new_project(&self.preset.clone());
                self.notify(outcome, Some(self.tr.t("project.created")));
            }
            Pending::Open => {
                let dialog = rfd::FileDialog::new().add_filter(self.tr.t("desktop.fileFilter"), &["json"]);
                if let Some(path) = dialog.pick_file() {
                    let outcome = self.project.open(&path);
                    self.notify(outcome, Some(self.tr.t("project.opened")));
                }
            }
            Pending::Replace { document, message } => {
                let outcome = self.project.replace(document, None);
                self.notify(outcome, message);
            }
            Pending::Close => {
                self.close_confirmed = true;
                context.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Save to the known file, or ask where. Returns whether the project is saved.
    fn save(&mut self, choose: bool) -> bool {
        let path = match (&self.project.path, choose) {
            (Some(path), false) => Some(path.clone()),
            _ => rfd::FileDialog::new()
                .add_filter(self.tr.t("desktop.fileFilter"), &["json"])
                .set_file_name(format!("{}.json", self.project.name()))
                .save_file(),
        };
        let Some(path) = path else { return false };
        let outcome = self.project.save(&path);
        let saved = outcome.is_ok();
        self.notify(outcome, Some(self.tr.t("desktop.saved")));
        saved
    }

    fn confirm_pending(&mut self, context: &egui::Context) {
        let Some(action) = self.pending.clone() else { return };
        let mut choice = None;
        egui::Modal::new(egui::Id::new("unsaved")).show(context, |ui| {
            ui.set_width(380.0);
            ui.heading(self.tr.t("desktop.unsaved.title"));
            ui.label(self.tr.f("desktop.unsaved.body", &[("name", self.project.name())]));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(self.tr.t("desktop.unsaved.save")).clicked() {
                    choice = Some(Some(true));
                }
                if ui.button(self.tr.t("desktop.unsaved.discard")).clicked() {
                    choice = Some(Some(false));
                }
                if ui.button(self.tr.t("common.cancel")).clicked() || ui.input(|input| input.key_pressed(Key::Escape)) {
                    choice = Some(None);
                }
            });
        });
        match choice {
            Some(Some(true)) => {
                self.pending = None;
                if self.save(false) {
                    self.perform(action, context);
                }
            }
            Some(Some(false)) => {
                self.pending = None;
                self.perform(action, context);
            }
            Some(None) => self.pending = None,
            None => {}
        }
    }

    // ----------------------------------------------------------------- interface

    fn shortcuts(&mut self, ui: &egui::Ui) {
        let pressed =
            |modifiers, key| ui.input_mut(|input| input.consume_shortcut(&KeyboardShortcut::new(modifiers, key)));
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) {
            let outcome = self.project.redo();
            self.notify(outcome, None);
        } else if pressed(Modifiers::COMMAND, Key::Z) {
            let outcome = self.project.undo();
            self.notify(outcome, None);
        }
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
            self.save(true);
        } else if pressed(Modifiers::COMMAND, Key::S) {
            self.save(false);
        }
        if pressed(Modifiers::COMMAND, Key::O) {
            self.request(Pending::Open, ui.ctx());
        }
        if pressed(Modifiers::COMMAND, Key::N) {
            self.request(Pending::New, ui.ctx());
        }
    }

    fn project_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("preset")
                .selected_text(self.presets.iter().find(|(id, _)| *id == self.preset).map_or("—", |(_, name)| name))
                .show_ui(ui, |ui| {
                    for (id, name) in &self.presets {
                        ui.selectable_value(&mut self.preset, id.clone(), name);
                    }
                });
            if ui.button(self.tr.t("project.new")).clicked() {
                self.request(Pending::New, ui.ctx());
            }
            if ui.button(self.tr.t("project.open")).clicked() {
                self.request(Pending::Open, ui.ctx());
            }
            if ui.button(self.tr.t("project.save")).clicked() {
                self.save(false);
            }
            if ui.button(self.tr.t("desktop.saveAs")).clicked() {
                self.save(true);
            }
            ui.separator();
            if ui.add_enabled(self.project.can_undo(), egui::Button::new(self.tr.t("common.undo"))).clicked() {
                let outcome = self.project.undo();
                self.notify(outcome, None);
            }
            if ui.add_enabled(self.project.can_redo(), egui::Button::new(self.tr.t("common.redo"))).clicked() {
                let outcome = self.project.redo();
                self.notify(outcome, None);
            }
            ui.separator();
            let context = ui.ctx().clone();
            self.with_cx(&context, |areas, cx| {
                for area in areas.iter() {
                    area.toolbar(Bar::Project, ui, cx);
                }
            });
        });
    }

    fn drawing_bar(&mut self, ui: &mut egui::Ui) {
        let context = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            self.with_cx(&context, |areas, cx| {
                for area in areas.iter() {
                    area.toolbar(Bar::Drawing, ui, cx);
                }
            });
        });
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        ui.heading(self.tr.t("inspector.title"));
        ui.add_space(4.0);
        let context = ui.ctx().clone();
        for panel in Panel::ALL {
            let title = self.tr.t(panel.key());
            let hint = self.tr.t(&format!("{}Hint", panel.key()));
            egui::CollapsingHeader::new(egui::RichText::new(title).strong())
                .id_salt(panel.key())
                .default_open(panel.open_by_default())
                .show(ui, |ui| {
                    ui.weak(hint);
                    ui.add_space(4.0);
                    let claimed = self.with_cx(&context, |areas, cx| {
                        let mut claimed = false;
                        for area in areas.iter() {
                            if area.panels().contains(&panel) {
                                claimed = true;
                                area.panel(panel, ui, cx);
                            }
                        }
                        claimed
                    });
                    if !claimed {
                        ui.weak(self.tr.t("desktop.notYet"));
                    }
                });
        }
    }

    fn status(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            match &self.notice {
                Some(notice) if notice.error => ui.colored_label(ui.visuals().error_fg_color, &notice.text),
                Some(notice) => ui.label(&notice.text),
                None => ui.label(self.tr.t("desktop.hint")),
            };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let host = match self.host.state() {
                    HostState::Ready(_) => "desktop.cad.ready",
                    HostState::Starting => "desktop.cad.starting",
                    HostState::Failed { .. } => "desktop.cad.unavailable",
                    HostState::Stopped => "desktop.cad.stopped",
                };
                ui.weak(format!("{} · {}", self.tr.t("desktop.engine.inProcess"), self.tr.t(host)));
            });
        });
    }
}

/// The areas as one list, with the drawing area first.
pub struct AreasMut<'a> {
    pub documents: &'a mut Documents,
    pub others: &'a mut Vec<Box<dyn Area>>,
}

impl AreasMut<'_> {
    pub fn iter(&mut self) -> impl Iterator<Item = &mut dyn Area> {
        std::iter::once(self.documents as &mut dyn Area)
            .chain(self.others.iter_mut().map(|area| area.as_mut() as &mut dyn Area))
    }
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        if self.project.generation() != self.generation {
            self.generation = self.project.generation();
            self.with_cx(&context, |areas, cx| areas.iter().for_each(|area| area.project_replaced(cx)));
        }
        self.with_cx(&context, |areas, cx| areas.iter().for_each(|area| area.poll(cx)));
        // Closing the window is the way to quit: ask first if work would be lost.
        if ui.input(|input| input.viewport().close_requested()) && !self.close_confirmed && self.project.is_modified() {
            context.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending = Some(Pending::Close);
        }
        if self.pending.is_none() && context.memory(|memory| memory.top_modal_layer().is_none()) {
            self.shortcuts(ui);
        }
        let modified = if self.project.is_modified() { " •" } else { "" };
        context
            .send_viewport_cmd(egui::ViewportCommand::Title(format!("BikeCraft — {}{modified}", self.project.name())));
        egui::Panel::top("project-bar").show(ui, |ui| {
            ui.add_space(4.0);
            self.project_bar(ui);
            ui.add_space(4.0);
        });
        egui::Panel::bottom("status").show(ui, |ui| self.status(ui));
        egui::Panel::left("inspector").default_size(320.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.inspector(ui));
        });
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            egui::Panel::top("drawing-bar").show(ui, |ui| {
                ui.add_space(2.0);
                self.drawing_bar(ui);
                ui.add_space(2.0);
            });
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
                self.with_cx(&context, |areas, cx| {
                    let mut overlays: Vec<&mut dyn Area> =
                        areas.others.iter_mut().map(|area| area.as_mut() as &mut dyn Area).collect();
                    areas.documents.canvas.show(ui, cx, &mut overlays);
                });
            });
        });
        self.with_cx(&context, |areas, cx| areas.iter().for_each(|area| area.windows(cx)));
        self.confirm_pending(&context);
        let requests = self.hooks.frame(ui, &mut self.project, &self.host, &mut self.close_confirmed);
        for request in requests {
            self.dispatch(request, &context);
        }
    }

    fn on_exit(&mut self) {
        for area in self.areas.iter_mut() {
            area.exit();
        }
        // The last step of every normal exit: nothing of the host remains.
        self.host.stop();
    }
}

pub fn run(project: Option<PathBuf>) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("BikeCraft")
            .with_app_id(crate::paths::IDENTIFIER)
            .with_inner_size([1400.0, 880.0])
            .with_min_inner_size([960.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native(
        "BikeCraft",
        options,
        Box::new(move |creation| {
            creation.egui_ctx.set_theme(egui::Theme::Light);
            Ok(Box::new(Shell::new(&creation.egui_ctx, project.clone())?))
        }),
    )
}
