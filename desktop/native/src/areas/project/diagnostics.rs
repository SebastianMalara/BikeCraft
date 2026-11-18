//! Diagnostics (desktop only): host state, CAD programs, folders, MCP entry.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use eframe::egui::{self, Color32};
use serde_json::{json, Value};

use crate::area::{Area, Bar, Cx, Pending, Request};
use crate::host::HostState;

pub struct Diagnostics {
    open: bool,
    probe: Option<Result<Value, String>>,
    probing: Pending<Result<Value, String>>,
    executable: PathBuf,
}

impl Default for Diagnostics {
    fn default() -> Self {
        Self {
            open: false,
            probe: None,
            probing: Pending::default(),
            executable: std::env::current_exe().unwrap_or_default(),
        }
    }
}

fn open_folder(path: &Path) {
    let _ = std::fs::create_dir_all(path);
    let program = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let _ = Command::new(program).arg(path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

impl Diagnostics {
    fn show(&mut self, cx: &mut Cx) {
        self.open = true;
        if self.probe.is_none() {
            self.start_probe(cx);
        }
    }

    fn start_probe(&mut self, cx: &mut Cx) {
        if !self.probing.busy() {
            let host = cx.host.clone();
            self.probing.start(cx.egui, move || host.probe());
        }
    }

    fn mcp_configuration(&self) -> String {
        let entry = json!({ "mcpServers": { "bikecraft": { "command": self.executable, "args": ["mcp"] } } });
        serde_json::to_string_pretty(&entry).unwrap_or_default()
    }

    fn host_section(&self, ui: &mut egui::Ui, cx: &Cx) -> bool {
        ui.heading(cx.t("desktop.diag.host"));
        match cx.host.state() {
            HostState::Ready(ready) => {
                ui.label(cx.tr.f("desktop.diag.ready", &[("url", &ready.url), ("pid", &ready.pid.to_string())]));
                if let Some(folder) = ready.details.get("output_dir").and_then(Value::as_str) {
                    ui.label(cx.tr.f("desktop.diag.output", &[("path", folder)]));
                }
            }
            HostState::Starting => {
                ui.label(cx.t("desktop.diag.starting"));
            }
            HostState::Failed { code, message } => {
                let text = cx.tr.f("desktop.diag.failed", &[("message", &message), ("code", &code)]);
                ui.colored_label(ui.visuals().error_fg_color, text);
            }
            HostState::Stopped => {
                ui.label(cx.t("desktop.diag.stopped"));
            }
        }
        ui.label(cx.t("desktop.diag.independent"));
        ui.button(cx.t("desktop.diag.restart")).clicked()
    }

    fn probe_section(&self, ui: &mut egui::Ui, cx: &Cx) -> bool {
        ui.heading(cx.t("desktop.diag.cad"));
        ui.label(cx.t("desktop.diag.cadHint"));
        match &self.probe {
            _ if self.probing.busy() => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(cx.t("desktop.diag.checking"));
                });
            }
            Some(Ok(report)) => {
                egui::Grid::new("probe").num_columns(3).spacing([12.0, 6.0]).show(ui, |ui| {
                    for (name, key) in [
                        (cx.t("desktop.diag.nativeCore"), "native_core"),
                        (cx.t("desktop.diag.stepOcp"), "step_ocp"),
                        ("SolidCraft".to_string(), "solidcraft"),
                        ("FreeCAD".to_string(), "freecad"),
                    ] {
                        let entry = &report[key];
                        let (status, colour) = match entry["status"].as_str() {
                            Some("available") => (cx.t("desktop.diag.available"), Color32::from_rgb(31, 122, 77)),
                            Some("missing") => (cx.t("desktop.diag.missing"), Color32::from_rgb(154, 91, 0)),
                            _ => (cx.t("desktop.diag.error"), ui.visuals().error_fg_color),
                        };
                        let detail = if entry["status"] == "available" {
                            ["version", "engine_version", "path", "python"]
                                .iter()
                                .filter_map(|field| entry[*field].as_str())
                                .collect::<Vec<_>>()
                                .join(" · ")
                        } else {
                            entry["detail"].as_str().unwrap_or_default().to_string()
                        };
                        ui.label(name);
                        ui.colored_label(colour, status);
                        ui.add(egui::Label::new(detail).wrap());
                        ui.end_row();
                    }
                });
                if let Some(warning) = report["paths"]["settings_warning"].as_str() {
                    ui.colored_label(ui.visuals().warn_fg_color, warning);
                }
            }
            Some(Err(text)) => {
                ui.colored_label(ui.visuals().error_fg_color, text);
            }
            None => {}
        }
        ui.add_enabled(!self.probing.busy(), egui::Button::new(cx.t("desktop.diag.recheck"))).clicked()
    }

    fn folders_section(&self, ui: &mut egui::Ui, cx: &Cx) {
        ui.heading(cx.t("desktop.diag.folders"));
        if let Ok(paths) = &cx.host.paths {
            for (name, folder, shown) in [
                (cx.t("desktop.diag.data"), &paths.data_dir, paths.data_dir.clone()),
                (cx.t("desktop.diag.settings"), &paths.config_dir, paths.settings_file()),
                (cx.t("desktop.diag.logs"), &paths.log_dir, paths.host_log()),
            ] {
                ui.horizontal(|ui| {
                    if ui.button(cx.t("desktop.diag.open")).clicked() {
                        open_folder(folder);
                    }
                    ui.add(egui::Label::new(format!("{name}: {}", shown.display())).wrap());
                });
            }
        }
        ui.label(cx.t("desktop.diag.settingsHint"));
    }

    fn mcp_section(&self, ui: &mut egui::Ui, cx: &Cx) {
        ui.heading(cx.t("desktop.diag.mcp"));
        ui.label(cx.t("desktop.diag.mcpHint"));
        let mut configuration = self.mcp_configuration();
        ui.add(egui::TextEdit::multiline(&mut configuration).code_editor().desired_width(f32::INFINITY));
        ui.horizontal(|ui| {
            if ui.button(cx.t("desktop.diag.copyMcp")).clicked() {
                ui.ctx().copy_text(self.mcp_configuration());
            }
            ui.monospace(format!("\"{}\" cli project-presets", self.executable.display()));
        });
    }
}

impl Area for Diagnostics {
    fn id(&self) -> &'static str {
        "diagnostics"
    }

    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Project && ui.button(cx.t("desktop.diag.title")).clicked() {
            self.show(cx);
        }
    }

    fn poll(&mut self, _cx: &mut Cx) {
        if let Some(report) = self.probing.take() {
            self.probe = Some(report);
        }
    }

    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        let mut open = true;
        let (mut restart, mut probe) = (false, false);
        let context = cx.egui.clone();
        egui::Window::new(cx.t("desktop.diag.title"))
            .id(egui::Id::new("diagnostics"))
            .open(&mut open)
            .default_width(560.0)
            .collapsible(false)
            .show(&context, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    restart = self.host_section(ui, cx);
                    ui.add_space(10.0);
                    probe = self.probe_section(ui, cx);
                    ui.add_space(10.0);
                    self.folders_section(ui, cx);
                    ui.add_space(10.0);
                    self.mcp_section(ui, cx);
                });
            });
        self.open = open;
        if restart {
            let host = cx.host.clone();
            // Stopping waits for the host: keep the window free.
            std::thread::spawn(move || {
                host.stop();
                host.start();
            });
        }
        if probe {
            self.start_probe(cx);
        }
    }

    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        match request {
            Request::Open(id) if id == self.id() => {
                self.show(cx);
                true
            }
            _ => false,
        }
    }
}
