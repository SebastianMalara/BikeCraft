//! Offline sharing through the bundled interoperable AES-GCM CLI; no new crypto implementation.
use crate::area::{Area, Cx, Panel, Pending, Request};
use crate::{paths::AppPaths, runtime::Runtime};
use eframe::egui;
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
const MAX: usize = 512_000;
const HEADER: &[u8] = b"BikeCraft share v1\n";
const OVERHEAD: usize = HEADER.len() + 12 + 16;
struct Staging(PathBuf);
impl Staging {
    fn new(paths: &AppPaths) -> Result<Self, String> {
        std::fs::create_dir_all(&paths.config_dir).map_err(|e| e.to_string())?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        let path = paths.config_dir.join(format!(".share-{}-{stamp}", std::process::id()));
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&path).map_err(|e| e.to_string())?;
        Ok(Self(path))
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
        let path = self.0.join(name);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(&path).and_then(|mut f| f.write_all(bytes)).map_err(|e| e.to_string())?;
        Ok(path)
    }
}
impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn cli(runtime: &Runtime, paths: &AppPaths, args: &[&std::ffi::OsStr]) -> Result<(), String> {
    let output = Command::new(&runtime.python)
        .args(runtime.launcher_arguments("cli", paths))
        .arg("--")
        .args(args)
        .current_dir(&paths.config_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| "share.importError".to_string())?;
    if output.success() {
        Ok(())
    } else {
        Err("share.importError".into())
    }
}
fn envelope(bytes: &[u8]) -> bool {
    bytes.starts_with(HEADER) && (OVERHEAD..=OVERHEAD + MAX).contains(&bytes.len())
}
fn export(runtime: &Runtime, paths: &AppPaths, document: &Value, path: &Path) -> Result<String, String> {
    let raw = serde_json::to_vec(document).map_err(|_| "share.exportError")?;
    if raw.len() > MAX {
        return Err("share.exportError".into());
    }
    let staging = Staging::new(paths)?;
    let source = staging.write("document.json", &raw)?;
    let sealed = staging.0.join("sealed.bikecraft-share");
    let key = staging.0.join("key");
    cli(
        runtime,
        paths,
        &["share-export".as_ref(), source.as_os_str(), sealed.as_os_str(), "--key-file".as_ref(), key.as_os_str()],
    )
    .map_err(|_| "share.exportError")?;
    let bytes = std::fs::read(sealed).map_err(|_| "share.exportError")?;
    if !envelope(&bytes) {
        return Err("share.exportError".into());
    }
    super::files::write_bytes(path, &bytes)?;
    let key = std::fs::read_to_string(key).map_err(|_| "share.exportError")?;
    Ok(key.trim().into())
}
pub(super) fn decrypt(runtime: &Runtime, paths: &AppPaths, bytes: &[u8], key: &str) -> Result<Value, String> {
    if !envelope(bytes) || key.len() > 1000 {
        return Err("share.importError".into());
    }
    let staging = Staging::new(paths)?;
    let source = staging.write("sealed.bikecraft-share", bytes)?;
    let key = staging.write("key", key.as_bytes())?;
    let opened = staging.0.join("opened.json");
    cli(
        runtime,
        paths,
        &[
            "share-open".as_ref(),
            source.as_os_str(),
            "--key-file".as_ref(),
            key.as_os_str(),
            "--output".as_ref(),
            opened.as_os_str(),
        ],
    )?;
    let bytes = super::files::read_limited(&opened, (MAX + 1) as u64).map_err(|_| "share.importError")?;
    super::files::parse_json(&bytes).map_err(|_| "share.importError".into())
}
enum Reply {
    Key(String),
    Document(Value),
}
#[derive(Default)]
pub struct Share {
    open: bool,
    shared: super::remote::SharedArchive,
    shared_import: bool,
    archive: Option<super::handoff::ArchiveReference>,
    file: Option<PathBuf>,
    import_key: String,
    export_key: String,
    pending: Pending<Result<Reply, String>>,
    candidate: Option<Value>,
    replacement: Option<Value>,
    status: String,
    error: String,
}
impl Share {
    fn show(&mut self, cx: &mut Cx) {
        if self.pending.busy() {
            let _ = super::handoff::take_share(cx.egui);
            return;
        }
        self.clear();
        self.open = true;
        self.archive = super::handoff::take_share(cx.egui);
    }
    fn clear(&mut self) {
        self.shared.clear();
        self.shared_import = false;
        for key in [&mut self.import_key, &mut self.export_key] {
            let zeros = "\0".repeat(key.len());
            key.replace_range(.., &zeros);
            key.clear();
        }
        self.archive = None;
        self.file = None;
        self.candidate = None;
        self.replacement = None;
        self.status.clear();
        self.error.clear();
    }
    fn start_export(&mut self, cx: &mut Cx, path: PathBuf) {
        if self.pending.busy() {
            return;
        }
        self.error.clear();
        self.export_key.clear();
        self.status.clear();
        let document = self.archive.as_ref().map_or_else(|| cx.project.document().clone(), |r| r.document.clone());
        match (Runtime::locate(), cx.host.paths.clone()) {
            (Ok(runtime), Ok(paths)) => {
                self.pending.start(cx.egui, move || export(&runtime, &paths, &document, &path).map(Reply::Key))
            }
            _ => self.error = cx.t("share.exportError"),
        }
    }
    fn start_import(&mut self, cx: &mut Cx, bytes: Vec<u8>) {
        if self.pending.busy() {
            return;
        }
        self.error.clear();
        self.status.clear();
        let key = if self.shared_import { self.shared.key.clone() } else { self.import_key.clone() };
        match (Runtime::locate(), cx.host.paths.clone()) {
            (Ok(runtime), Ok(paths)) => {
                self.pending.start(cx.egui, move || decrypt(&runtime, &paths, &bytes, &key).map(Reply::Document))
            }
            _ => self.error = cx.t("share.importError"),
        }
    }
    fn form(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.label(cx.t("share.help"));
        if let Some(reference) = &self.archive {
            ui.label(
                cx.tr.f(
                    "share.archiveSource",
                    &[
                        (
                            "name",
                            reference
                                .document
                                .pointer("/geometry/name")
                                .or_else(|| reference.document.pointer("/frame/geometry/name"))
                                .and_then(Value::as_str)
                                .unwrap_or_default(),
                        ),
                        ("revision", &reference.revision),
                    ],
                ),
            );
        }
        ui.heading(cx.t("share.exportHeading"));
        ui.label(cx.t("share.exportHelp"));
        if ui.button(cx.t("share.export")).clicked() {
            if let Some(path) = super::files::dialog(cx).set_file_name("bikecraft.bikecraft-share").save_file() {
                self.start_export(cx, path);
            }
        }
        ui.label(cx.t("share.exportKey"));
        let mut key = self.export_key.as_str();
        ui.add(egui::TextEdit::singleline(&mut key).desired_width(ui.available_width()));
        if self.archive.is_none() {
            ui.separator();
            ui.heading(cx.t("share.importHeading"));
            if ui.button(cx.t("share.file")).clicked() {
                self.file = super::files::dialog(cx).add_filter(cx.t("share.file"), &["bikecraft-share"]).pick_file();
            }
            if let Some(file) = &self.file {
                ui.label(file.file_name().unwrap_or_default().to_string_lossy());
            }
            ui.label(cx.t("share.importKey"));
            ui.add(
                egui::TextEdit::singleline(&mut self.import_key)
                    .password(true)
                    .char_limit(1000)
                    .desired_width(ui.available_width()),
            );
            if ui.add_enabled(self.file.is_some(), egui::Button::new(cx.t("share.import"))).clicked() {
                self.shared_import = false;
                if let Some(file) = &self.file {
                    match super::files::read_limited(file, (HEADER.len() + 12 + 16 + MAX) as u64) {
                        Ok(bytes) => self.start_import(cx, bytes),
                        Err(_) => self.error = cx.t("share.importError"),
                    }
                }
            }
            self.shared.ui(ui, cx);
        }
    }
}
impl Area for Share {
    fn id(&self) -> &'static str {
        "encrypted-share"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Project]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if ui.button(cx.t("share.entry")).clicked() {
            self.show(cx);
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if let Request::OpenWith { id, payload } = request {
            if id == "shared-archive" {
                self.show(cx);
                self.shared.fixture = Some(payload.clone());
                return true;
            }
            if id == self.id() {
                if let Some(document) = payload.get("document") {
                    super::handoff::offer_share(
                        cx.egui,
                        super::handoff::ArchiveReference {
                            document: document.clone(),
                            revision: payload["revision"].as_str().unwrap_or_default().into(),
                        },
                    );
                }
                self.show(cx);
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
    fn project_replaced(&mut self, cx: &mut Cx) {
        if self.replacement.as_ref() == Some(cx.project.document()) {
            self.open = false;
            self.clear();
        }
    }
    fn poll(&mut self, cx: &mut Cx) {
        if let Some(bytes) = self.shared.poll(cx) {
            self.shared_import = true;
            self.start_import(cx, bytes);
        }
        if let Some(outcome) = self.pending.take() {
            match outcome {
                Ok(Reply::Key(key)) => {
                    self.export_key = key;
                    self.status = cx.t("share.exported");
                }
                Ok(Reply::Document(document)) => self.candidate = Some(document),
                Err(key) => {
                    self.error = cx.t(if key == "share.exportError" {
                        "share.exportError"
                    } else if self.shared_import {
                        "sharedArchive.openError"
                    } else {
                        "share.importError"
                    })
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
        egui::Window::new(cx.t("share.entry"))
            .id(egui::Id::new(self.id()))
            .open(&mut open)
            .default_width(640.)
            .collapsible(false)
            .show(&context, |ui| {
                ui.add_enabled_ui(!self.pending.busy() && !self.shared.busy() && self.candidate.is_none(), |ui| {
                    egui::ScrollArea::vertical().max_height(650.).show(ui, |ui| self.form(ui, cx));
                });
                if self.pending.busy() {
                    ui.spinner();
                    context.request_repaint_after(std::time::Duration::from_millis(100));
                }
                if !self.status.is_empty() {
                    ui.label(&self.status);
                }
                if !self.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &self.error);
                }
                if ui
                    .add_enabled(!self.pending.busy() && !self.shared.busy(), egui::Button::new(cx.t("common.close")))
                    .clicked()
                {
                    self.open = false;
                }
            });
        if let Some(document) = self.candidate.clone() {
            egui::Modal::new(egui::Id::new("share-confirm")).show(&context, |ui| {
                ui.label(cx.t("share.confirm"));
                ui.horizontal(|ui| {
                    if ui.button(cx.t("common.cancel")).clicked() {
                        self.candidate = None;
                    }
                    if ui.button(cx.t("share.import")).clicked() {
                        self.replacement = Some(document.clone());
                        self.candidate = None;
                        cx.request(Request::ReplaceProject {
                            unsaved: false,
                            document,
                            message: Some(cx.t("project.opened")),
                        });
                    }
                });
            });
        }
        if !self.pending.busy() && !self.shared.busy() {
            self.open &= open;
        }
        if !self.open {
            let restore = self.archive.is_some();
            self.clear();
            if restore {
                cx.request(Request::Open("archive-return".into()));
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_envelopes_and_limits_are_rejected_before_opening_a_process() {
        assert!(!envelope(b"bad"));
        assert!(!envelope(&[0; 64]));
        let mut bytes = HEADER.to_vec();
        bytes.resize(OVERHEAD + MAX + 1, 0);
        assert!(!envelope(&bytes));
    }
    #[test]
    #[ignore = "Requires isolated folders and the bundled current-source Python CLI"]
    fn real_encrypted_shares_round_trip_authenticate_and_clean_private_staging() {
        let mut h = super::super::test_support::Harness::start();
        let runtime = Runtime::locate().unwrap();
        let paths = h.host.paths.as_ref().unwrap();
        let path = paths.data_dir.join("native-share.bikecraft-share");
        let doc = h.project.document().clone();
        let key = export(&runtime, paths, &doc, &path).unwrap();
        assert_eq!(key.len(), 43);
        let mut bytes = std::fs::read(&path).unwrap();
        assert_eq!(decrypt(&runtime, paths, &bytes, &key).unwrap(), doc);
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        assert!(decrypt(&runtime, paths, &bytes, &key).is_err());
        assert!(decrypt(&runtime, paths, &std::fs::read(&path).unwrap(), &"A".repeat(43)).is_err());
        assert!(!std::fs::read_dir(&paths.config_dir)
            .unwrap()
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().starts_with(".share-")));
        let mut area = Share { import_key: key, ..Default::default() };
        h.cx(|cx| area.start_import(cx, std::fs::read(&path).unwrap()));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while area.pending.busy() {
            h.cx(|cx| area.poll(cx));
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(area.candidate.is_some());
        assert!(h.requests.is_empty());
        assert_eq!(h.project.document(), &doc);
        // An archived revision must stay the encrypted source after the active project changes.
        h.project.apply(serde_json::json!({"name":"Active project changed"}), None).unwrap();
        super::super::handoff::offer_share(
            &h.egui,
            super::super::handoff::ArchiveReference { document: doc.clone(), revision: "saved-revision".into() },
        );
        h.cx(|cx| area.show(cx));
        h.cx(|cx| area.start_export(cx, path.clone()));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while area.pending.busy() {
            h.cx(|cx| area.poll(cx));
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(area.error.is_empty(), "{}", area.error);
        assert_eq!(
            decrypt(&runtime, h.host.paths.as_ref().unwrap(), &std::fs::read(&path).unwrap(), &area.export_key)
                .unwrap(),
            doc
        );
        assert_ne!(h.project.document(), &doc);
    }
}
