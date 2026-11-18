//! Test hooks, active only when their environment variables are set.
//!
//! - `BIKECRAFT_NATIVE_SCREENSHOT=<file.png>`: save a picture of the window
//!   once it has drawn, then quit.
//! - `BIKECRAFT_DESKTOP_SMOKE_DIR=<folder>`: write the host state to
//!   `state.json`; carry out `export.json` (`{"kind", "path", "changes"?}`)
//!   through the same code as the menu and write `export-result.json`; open
//!   diagnostics when `diagnostics` appears; quit normally when `quit` appears.

use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui;
use serde_json::{json, Value};

use crate::area::{Event, Request};
use crate::host::HostState;
use crate::project::Project;
use crate::service::{ExportKind, HostService};

const SCREENSHOT_ENV: &str = "BIKECRAFT_NATIVE_SCREENSHOT";
const SMOKE_DIR_ENV: &str = "BIKECRAFT_DESKTOP_SMOKE_DIR";

#[derive(Default)]
pub struct TestHooks {
    screenshot: Option<PathBuf>,
    folder: Option<PathBuf>,
    last_state: String,
    frames: u32,
    exporting: bool,
}

fn write_atomically(path: &Path, value: &Value) {
    let temporary = path.with_extension("tmp");
    if std::fs::write(&temporary, value.to_string()).is_ok() {
        let _ = std::fs::rename(&temporary, path);
    }
}

impl TestHooks {
    pub fn from_environment() -> Self {
        let folder = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
        Self { screenshot: folder(SCREENSHOT_ENV), folder: folder(SMOKE_DIR_ENV), ..Self::default() }
    }

    /// While a test drives the application, nothing waits for a person.
    pub fn active(&self) -> bool {
        self.folder.is_some()
    }

    pub fn event(&mut self, event: &Event) {
        let Some(folder) = &self.folder else { return };
        match event {
            Event::Exported(outcome) => {
                self.exporting = false;
                let report = match outcome {
                    Ok(exported) => json!({ "ok": true, "files": exported.files, "count": exported.count,
                                            "version": exported.version }),
                    Err(text) => json!({ "ok": false, "error": text }),
                };
                write_atomically(&folder.join("export-result.json"), &report);
            }
        }
    }

    /// Called once per frame; returns requests for the areas.
    pub fn frame(
        &mut self,
        ui: &egui::Ui,
        project: &mut Project,
        host: &HostService,
        close_confirmed: &mut bool,
    ) -> Vec<Request> {
        self.capture(ui, close_confirmed);
        let Some(folder) = self.folder.clone() else { return Vec::new() };
        let mut requests = Vec::new();
        let state = host.state();
        let mut report = json!({ "state": state.name(), "application_pid": std::process::id() });
        match &state {
            HostState::Ready(ready) => {
                report["host_pid"] = json!(ready.pid);
                report["port"] = json!(ready.port);
                report["details"] = Value::Object(ready.details.clone());
            }
            HostState::Failed { code, message } => {
                report["code"] = json!(code);
                report["message"] = json!(message);
            }
            _ => {}
        }
        let text = report.to_string();
        if text != self.last_state {
            let _ = std::fs::create_dir_all(&folder);
            write_atomically(&folder.join("state.json"), &report);
            self.last_state = text;
        }
        let order = folder.join("export.json");
        if !self.exporting {
            if let Ok(text) = std::fs::read_to_string(&order) {
                let _ = std::fs::remove_file(&order);
                let order: Value = serde_json::from_str(&text).unwrap_or_default();
                let kind = order["kind"].as_str().and_then(ExportKind::from_id);
                match (kind, order["path"].as_str()) {
                    (Some(kind), Some(path)) => {
                        let applied = match order.get("changes").filter(|changes| changes.is_object()) {
                            Some(changes) => project.apply(changes.clone(), None),
                            None => Ok(()),
                        };
                        match applied {
                            Ok(()) => {
                                self.exporting = true;
                                requests.push(Request::Export { kind, path: PathBuf::from(path) });
                            }
                            Err(error) => write_atomically(
                                &folder.join("export-result.json"),
                                &json!({ "ok": false, "error": error }),
                            ),
                        }
                    }
                    _ => write_atomically(
                        &folder.join("export-result.json"),
                        &json!({ "ok": false, "error": "bad request" }),
                    ),
                }
            }
        }
        let open = folder.join("open.json");
        if let Ok(text) = std::fs::read_to_string(&open) {
            let _ = std::fs::remove_file(&open);
            match serde_json::from_str::<Value>(&text) {
                Ok(Value::String(id)) => requests.push(Request::Open(id)),
                Ok(value) => {
                    if let Some(id) = value["id"].as_str() {
                        requests.push(Request::OpenWith { id: id.into(), payload: value["payload"].clone() });
                    }
                }
                Err(_) => {}
            }
        }
        if folder.join("diagnostics").exists() {
            let _ = std::fs::remove_file(folder.join("diagnostics"));
            requests.push(Request::Open("diagnostics".into()));
        }
        if folder.join("quit").exists() {
            *close_confirmed = true;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ui.ctx().request_repaint_after(Duration::from_millis(100));
        requests
    }

    fn capture(&mut self, ui: &egui::Ui, close_confirmed: &mut bool) {
        let Some(path) = self.screenshot.clone() else { return };
        if self.folder.as_ref().is_some_and(|folder| folder.join("capture-hold").exists()) {
            return;
        }
        self.frames += 1;
        // A layout discard can drop a one-shot viewport command. Retry while
        // waiting for the framebuffer event; ordinary launches never enter here.
        if self.frames >= 5 && (self.frames - 5).is_multiple_of(30) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let image = ui.input(|input| {
            input.raw.events.iter().find_map(|event| match event {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = image {
            let rgba: Vec<u8> = image.pixels.iter().flat_map(|pixel| pixel.to_array()).collect();
            if let Err(error) = crate::drawing::save_png(&path, image.size, &rgba) {
                eprintln!("bikecraft-desktop: {error}");
            }
            self.screenshot = None;
            *close_confirmed = true;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ui.ctx().request_repaint();
    }
}

/// A fixture-driven asynchronous area reports readiness before the screenshot is released.
pub fn proof_result(value: &Value) {
    if std::env::var_os(SCREENSHOT_ENV).is_some() {
        if let Some(folder) = std::env::var_os(SMOKE_DIR_ENV) {
            write_atomically(&PathBuf::from(folder).join("proof-result.json"), value);
        }
    }
}
