//! Project-level windows of the Start page and the File commands (UI plan §3.1,
//! §3.5): the revision archive, encrypted sharing and reusable templates. They
//! are modal, like Studio's dialogs, and keep their state in the app so tests can
//! drive them without pixels.

use bikecraft_ui_kit::theme::{self, size};
use bikecraft_ui_kit::widgets;
use egui::{Id, RichText, Ui};
use serde_json::Value;

use crate::app::{BikeCraftApp, Doc};
use crate::archive;
use crate::i18n::Lang;
use crate::share;
use crate::templates;

/// The open archive window.
#[derive(Default)]
pub struct ArchiveWindow {
    /// Revision note typed before **Archive current revision**.
    pub note: String,
    pub query: String,
    /// The rows matching `query`, newest first.
    pub rows: Vec<archive::Row>,
    pub status: String,
    pub error: Option<String>,
    #[cfg(target_family = "wasm")]
    pending: Option<std::sync::mpsc::Receiver<Result<(archive::Row, bool), archive::Error>>>,
}

/// The open encrypted sharing window. Its keys live only here and go when it closes.
#[derive(Default)]
pub struct ShareWindow {
    /// An archived revision to share instead of the open project: document, name
    /// and revision id (Studio's **Share encrypted** on an archive row).
    pub source: Option<(Value, String, String)>,
    /// The key of the copy just created, to send separately.
    pub key_out: String,
    #[cfg(target_family = "wasm")]
    copy_pending: Option<std::sync::mpsc::Receiver<bool>>,
    /// The encrypted file chosen to open: name and bytes.
    pub file: Option<(String, Vec<u8>)>,
    /// The key received separately.
    pub key_in: String,
    pub status: String,
    pub error: Option<String>,
}

/// The open templates window.
pub struct TemplatesWindow {
    /// The kind **Download template** extracts.
    pub kind: &'static str,
    /// A template file read for **Apply template**: name and contents.
    pub candidate: Option<(String, Value)>,
    pub(crate) save_error: Option<String>,
    pub status: String,
    pub error: Option<String>,
}

impl Default for TemplatesWindow {
    fn default() -> Self {
        Self { kind: "project", candidate: None, save_error: None, status: String::new(), error: None }
    }
}

/// A template kind's label in Studio's words.
pub fn template_kind_label(lang: Lang, kind: &str) -> String {
    // Studio's menu labels the appearance kind with the Appearance panel's title.
    let key = if kind == "appearance" { "appearance.title".to_string() } else { format!("template.kind.{kind}") };
    lang.t(&key).to_string()
}

/// A geometry field's label as Studio names it in the archive summary.
fn field_label(lang: Lang, field: &str) -> String {
    for key in [format!("geometry.field.{field}"), format!("import.field.{field}")] {
        if lang.has(&key) {
            return lang.t(&key).replace(" (mm)", "").replace(" (°)", "");
        }
    }
    field.to_string()
}

/// Project-tab name, localized only at the display boundary. `Doc::name` keeps
/// supplying the unchanged project name to Save As, STEP and other file names.
pub fn tab_name(doc: &Doc, lang: Lang) -> String {
    tab_name_for(&doc.document, &doc.drawing.name, &doc.name(lang), lang)
}

fn tab_name_for(document: &Value, base: &str, display: &str, lang: Lang) -> String {
    let csv = document["origin_format"].as_str() == Some("tabular_csv") && document["geometry"]["source_id"].as_str() == Some("user-csv");
    let custom = document["evidence"]["name"]["basis"].as_str() == Some("imported")
        || document["evidence"]["name"]["reference"].as_str().is_some_and(|reference| reference.starts_with("csv-sha256:"));
    let row = base.strip_prefix("Imported CSV geometry — row ").and_then(|row| row.parse::<usize>().ok());
    let Some(row) = row.filter(|_| csv && !custom) else { return display.to_string() };
    let suffix = display.strip_prefix(base).unwrap_or("");
    format!("{}{suffix}", lang.f("import.csvDefaultName", &[("row", &row.to_string())]))
}

/// Studio's `changeSummary`: "Since 0b75c30a2f2c: Reach 385 → 392 mm." for the
/// dimensions changed since the previous revision with the same name.
pub fn change_summary(lang: Lang, changes: Option<&Value>) -> String {
    let Some(changes) = changes.filter(|c| c.is_object()) else { return lang.t("archive.firstRevision").to_string() };
    let code = lang.code();
    let value = |v: &Value| v.as_f64().map_or_else(|| "—".to_string(), |n| bikecraft_presentation::standard_dimensions::number(n, 1, code));
    let fields = changes["fields"].as_array().cloned().unwrap_or_default();
    let mut parts: Vec<String> = fields
        .iter()
        .map(|f| {
            let field = f["field"].as_str().unwrap_or("");
            lang.f(
                "archive.change",
                &[
                    ("field", &field_label(lang, field)),
                    ("before", &value(&f["before"])),
                    ("after", &value(&f["after"])),
                    ("unit", if field.ends_with("_angle") { "°" } else { "mm" }),
                ],
            )
        })
        .collect();
    let hidden = changes["count"].as_u64().map_or(0, |c| c.saturating_sub(fields.len() as u64));
    if hidden > 0 {
        parts.push(lang.f("archive.changesMore", &[("count", &hidden.to_string())]));
    }
    if changes["other"].as_bool() == Some(true) {
        parts.push(lang.t(if parts.is_empty() { "archive.onlyOtherChanges" } else { "archive.otherChanges" }).to_string());
    }
    if parts.is_empty() {
        return lang.t("archive.noChanges").to_string();
    }
    let against: String = changes["against"].as_str().unwrap_or("").chars().take(12).collect();
    lang.f("archive.changes", &[("revision", &against), ("changes", &parts.join(", "))])
}

impl BikeCraftApp {
    /// Open the archive window (Start rail **Revisions**, command `archive`).
    pub fn open_archive(&mut self) {
        #[cfg(target_family = "wasm")]
        if crate::selfhost::open_tools(false) {
            return;
        }
        self.archive = Some(ArchiveWindow::default());
        self.archive_refresh(None);
    }

    /// Reload the rows for the window's search; `message` replaces the count.
    pub fn archive_refresh(&mut self, message: Option<String>) {
        let lang = self.lang();
        let query = self.archive.as_ref().map(|w| w.query.clone()).unwrap_or_default();
        let result = archive::list(self.store.as_ref(), &query);
        let Some(w) = self.archive.as_mut() else { return };
        match result {
            Ok(rows) => {
                w.status = message.unwrap_or_else(|| match rows.len() {
                    0 if query.trim().is_empty() => lang.t("archive.empty").to_string(),
                    0 => lang.t("archive.noMatch").to_string(),
                    1 => lang.f("archive.count.one", &[("count", "1")]),
                    n => lang.f("archive.count.other", &[("count", &n.to_string())]),
                });
                w.rows = rows;
            }
            Err(e) => {
                w.rows.clear();
                w.status.clear();
                w.error = Some(lang.t(e.key()).to_string());
            }
        }
    }

    fn archive_input(&self) -> Result<(Value, String), String> {
        if !self.has_doc() {
            return Err(self.lang().t("archive_no_project").to_string());
        }
        let note = self.archive.as_ref().map(|w| w.note.clone()).unwrap_or_default();
        // As Studio did, the archive keeps the document the core normalises.
        let document = self.engine.normalize(self.doc().history.document()).map_err(|e| self.host_error(&e))?;
        Ok((document, note))
    }

    /// Archive the active project and return the stored row and whether it is new.
    #[cfg(not(target_family = "wasm"))]
    pub fn archive_current(&mut self) -> Result<(archive::Row, bool), String> {
        let (document, note) = self.archive_input()?;
        let result = archive::save(self.store.as_mut(), &document, &note, archive::iso_time(crate::app::unix_now_ms()));
        self.finish_archive_save(result, note.trim().is_empty())
    }

    #[cfg(target_family = "wasm")]
    fn archive_current(&mut self, ctx: &egui::Context) {
        let input = self.archive_input();
        let Some(w) = self.archive.as_mut() else { return };
        match input {
            Ok((document, note)) => {
                w.error = None;
                w.status.clear();
                w.pending = Some(archive::save_web(document, note, archive::iso_time(crate::app::unix_now_ms()), ctx.clone()));
            }
            Err(error) => w.error = Some(error),
        }
    }

    fn finish_archive_save(
        &mut self,
        result: Result<(archive::Row, bool), archive::Error>,
        note_empty: bool,
    ) -> Result<(archive::Row, bool), String> {
        let lang = self.lang();
        match result {
            Ok((row, created)) => {
                let key = if created {
                    "archive.saved"
                } else if note_empty {
                    "archive.alreadySaved"
                } else {
                    "archive.noteKept"
                };
                if let Some(w) = self.archive.as_mut() {
                    w.error = None;
                    w.query.clear();
                    if created {
                        w.note.clear();
                    }
                }
                self.archive_refresh(Some(lang.t(key).to_string()));
                Ok((row, created))
            }
            Err(e) => {
                let msg = lang.t(e.key()).to_string();
                if let Some(w) = self.archive.as_mut() {
                    w.error = Some(msg.clone());
                }
                Err(msg)
            }
        }
    }

    /// **Open**: the archived revision in a new tab, as a saved project.
    pub fn open_archived(&mut self, revision: &str) -> bool {
        self.load_archived(revision, false)
    }

    fn load_archived(&mut self, revision: &str, as_template: bool) -> bool {
        let lang = self.lang();
        match archive::get(self.store.as_ref(), revision) {
            Ok((_, document)) => self.open_revision(document, as_template),
            Err(e) => {
                if let Some(w) = self.archive.as_mut() {
                    w.error = Some(lang.t(e.key()).to_string());
                }
                false
            }
        }
    }

    pub(crate) fn open_revision(&mut self, document: Value, as_template: bool) -> bool {
        let kind = if as_template { "template_new" } else { "archived" };
        if !self.load(document, None, kind, !as_template) {
            return false;
        }
        self.archive = None;
        self.toast(self.lang().t(if as_template { "created" } else { "archive.opened" }), false);
        true
    }

    /// **Share encrypted** on an archive row: the sharing window for that revision.
    pub fn share_archived(&mut self, revision: &str) {
        let lang = self.lang();
        match archive::get(self.store.as_ref(), revision) {
            Ok((row, document)) => {
                self.archive = None;
                self.open_share(Some((document, row.name, row.revision)));
            }
            Err(e) => {
                if let Some(w) = self.archive.as_mut() {
                    w.error = Some(lang.t(e.key()).to_string());
                }
            }
        }
    }

    /// Open the sharing window for the open project, or for an archived revision.
    pub fn open_share(&mut self, source: Option<(Value, String, String)>) {
        self.share = Some(ShareWindow { source, ..Default::default() });
    }

    /// Close the sharing window, forgetting both keys; back to the archive when
    /// it was opened from an archive row.
    pub fn close_share(&mut self) {
        if let Some(w) = self.share.take() {
            if w.source.is_some() {
                self.open_archive();
            }
        }
    }

    /// **Download encrypted copy**: a new key and nonce on this device, the file
    /// downloaded, the key shown to copy. Returns the file, `None` when the save
    /// dialog was cancelled (no key is shown then).
    pub fn share_export(&mut self) -> Result<Option<Vec<u8>>, String> {
        let lang = self.lang();
        let document = match self.share.as_ref().and_then(|w| w.source.as_ref()) {
            Some((document, ..)) => document.clone(),
            None if self.has_doc() => self.doc().history.document().clone(),
            None => return Err(lang.t("share_no_project").to_string()),
        };
        let result = share::seal(&document).map_err(|e| lang.t(e.key()).to_string()).and_then(|sealed| {
            crate::io::export_bytes(share::FILE_NAME, &sealed.file, "application/octet-stream").map(|saved| saved.then_some(sealed))
        });
        let w = self.share.get_or_insert_with(ShareWindow::default);
        #[cfg(target_family = "wasm")]
        {
            w.copy_pending = None;
        }
        match result {
            Ok(Some(sealed)) => {
                w.error = None;
                w.key_out = sealed.key;
                w.status = lang.t("share.exported").to_string();
                Ok(Some(sealed.file))
            }
            Ok(None) => {
                w.key_out.clear();
                w.status.clear();
                Ok(None)
            }
            Err(e) => {
                w.key_out.clear();
                w.status.clear();
                w.error = Some(e.clone());
                Err(e)
            }
        }
    }

    /// The encrypted file chosen in the sharing window.
    pub fn share_file(&mut self, label: String, bytes: Vec<u8>) {
        let w = self.share.get_or_insert_with(ShareWindow::default);
        w.error = None;
        w.status.clear();
        w.file = Some((label, bytes));
    }

    /// **Open encrypted copy**: authenticate and decrypt with the key typed, then
    /// open the project in a new tab, unsaved. A wrong key or file changes nothing.
    pub fn share_import(&mut self) -> bool {
        let lang = self.lang();
        let Some(w) = self.share.as_ref() else { return false };
        let Some((label, bytes)) = w.file.as_ref() else { return false };
        let label = label.clone();
        let opened = share::open(bytes, &w.key_in);
        match opened {
            Ok(document) => {
                if !self.load(document, None, "share", false) {
                    return false;
                }
                self.share = None;
                self.toast(format!("{}: {label}", lang.t("opened")), false);
                true
            }
            Err(e) => {
                if let Some(w) = self.share.as_mut() {
                    w.error = Some(lang.t(e.key()).to_string());
                }
                false
            }
        }
    }

    /// Open the templates window (Start rail **Reusable templates**, command `templates`).
    pub fn open_templates(&mut self) {
        self.templates = Some(TemplatesWindow::default());
    }

    fn template_error(&mut self, message: String) {
        self.announcements.retry();
        let w = self.templates.get_or_insert_with(TemplatesWindow::default);
        w.error = Some(message);
    }

    /// **Download template**: the window's kind extracted from the open project
    /// and saved as Studio names it. Returns the file, `None` when the save dialog
    /// was cancelled.
    pub fn save_template(&mut self) -> Result<Option<Vec<u8>>, String> {
        let lang = self.lang();
        let kind = self.templates.as_ref().map_or("project", |w| w.kind);
        if !self.has_doc() {
            return Err(lang.t("template_no_project").to_string());
        }
        let result = templates::extract(&self.engine, self.doc().history.document(), kind).map_err(|e| e.message(lang)).and_then(|t| {
            let bytes = templates::file_bytes(&t);
            crate::io::save_file(&templates::file_name(kind), &bytes).map(|saved| saved.then_some(bytes))
        });
        match result {
            Ok(Some(bytes)) => {
                let w = self.templates.get_or_insert_with(TemplatesWindow::default);
                w.save_error = None;
                w.status = lang.f("template_saved", &[("kind", &template_kind_label(lang, kind))]);
                Ok(Some(bytes))
            }
            Ok(None) => Ok(None),
            Err(e) => {
                let w = self.templates.get_or_insert_with(TemplatesWindow::default);
                w.status.clear();
                w.save_error = Some(e.clone());
                Err(e)
            }
        }
    }

    /// A template file chosen for **Apply template**: checked, then summarised.
    pub fn template_file(&mut self, label: String, bytes: Vec<u8>) {
        let lang = self.lang();
        match templates::parse(&bytes) {
            Ok(template) => {
                let w = self.templates.get_or_insert_with(TemplatesWindow::default);
                w.error = None;
                self.announcements.status(&lang.f("template_loaded", &[("file", &label)]));
                w.candidate = Some((label, template));
            }
            Err(e) => {
                if let Some(w) = self.templates.as_mut() {
                    w.candidate = None;
                }
                self.template_error(format!("{label}: {}", e.message(lang)));
            }
        }
    }

    /// Open an entire-project template in a new tab or apply a part as one undo step.
    pub fn apply_template(&mut self) -> bool {
        let lang = self.lang();
        let Some((_, template)) = self.templates.as_mut().and_then(|w| w.candidate.take()) else { return false };
        if !self.has_doc() {
            return false;
        }
        let kind = template["kind"].as_str().unwrap_or("");
        match templates::apply(&self.engine, self.doc().history.document(), &template) {
            Ok(document) => {
                if kind == "project" {
                    if !self.load(document, None, "template_new", false) {
                        return false;
                    }
                    self.toast(lang.t("created"), false);
                } else {
                    let changed = self.commit_step(document, "template", &template_kind_label(lang, kind));
                    let undo = changed.then(|| self.doc().id);
                    self.toast(lang.t("template.applied"), false);
                    self.toasts.last_mut().expect("template toast").undo = undo;
                }
                self.templates = None;
                true
            }
            Err(e) => {
                self.template_error(e.message(lang));
                false
            }
        }
    }

    /// **Start from a template**: a new project from a template file. A project
    /// template opens as it was saved; another kind is applied to a blank frame.
    pub fn start_from_template(&mut self, label: &str, bytes: &[u8]) -> bool {
        let lang = self.lang();
        let started = templates::parse(bytes).and_then(|template| {
            let blank = self.engine.new_project("blank", lang.code()).map_err(templates::Error::Core)?;
            templates::apply(&self.engine, &blank, &template)
        });
        match started {
            Ok(document) => {
                if self.load(document, None, "template_new", true) {
                    self.templates = None;
                    let name = self.doc_name();
                    self.toast(format!("{}: {name}", lang.t("created")), false);
                    return true;
                }
                false
            }
            Err(e) => {
                self.template_error(format!("{label}: {}", e.message(lang)));
                false
            }
        }
    }

    /// **Download JSON** of an archived revision (Studio's Save format), without
    /// touching the open projects.
    pub fn download_archived(&mut self, revision: &str) {
        let lang = self.lang();
        let result = archive::get(self.store.as_ref(), revision).map_err(|e| lang.t(e.key()).to_string()).and_then(|(row, document)| {
            let name = format!("bikecraft-{}.json", archive::short(&row.revision));
            crate::io::save_file(&name, &bikecraft_host::project::save(&document))
        });
        if let Some(w) = self.archive.as_mut() {
            match result {
                Ok(false) => {}
                Ok(true) => {
                    w.error = None;
                    w.status = lang.t("archive.downloadReady").to_string();
                }
                Err(e) => w.error = Some(e),
            }
        }
    }
}

/// Draw the open project windows.
pub fn show(app: &mut BikeCraftApp, ui: &mut Ui) {
    archive_window(app, ui);
    share_window(app, ui);
    templates_window(app, ui);
}

fn templates_window(app: &mut BikeCraftApp, ui: &mut Ui) {
    let Some(mut w) = app.templates.take() else { return };
    let lang = app.lang();
    let t = app.tokens;
    let ctx = ui.ctx().clone();
    let has_doc = app.has_doc();
    let assembly = has_doc && app.doc().history.document().get("assembly_version").is_some();
    let doc_name = if has_doc { app.doc_name() } else { String::new() };
    let mut start = false;
    let mut pick = false;
    let mut apply = false;
    let mut save = false;
    let mut archive = false;
    let mut browse = false;
    let mut close = false;
    let viewport = ctx.content_rect();
    let width = (viewport.width() - 40.0).clamp(160.0, 560.0);
    let modal = egui::Modal::new(Id::NULL.with("project-templates")).show(&ctx, |ui| {
        ui.set_width(width);
        crate::chrome::modal_title(ui, lang.t("template.title"));
        egui::ScrollArea::vertical().max_height((viewport.height() - 120.0).max(80.0)).auto_shrink([false, true]).show(ui, |ui| {
            ui.label(RichText::new(lang.t("template_help")).size(size::FONT_SMALL).color(t.text_dim));
            ui.add_space(8.0);
            ui.label(RichText::new(lang.t("template_start_heading")).font(theme::font_semibold(size::FONT_BODY)));
            ui.label(RichText::new(lang.t("template_start_help")).size(size::FONT_SMALL).color(t.text_dim));
            ui.horizontal_wrapped(|ui| {
                if widgets::button(ui, lang.t("template_browse_archive"), widgets::Kind::Primary, true).clicked() {
                    browse = true;
                }
                if widgets::button(ui, lang.t("template_start"), widgets::Kind::Secondary, true).clicked() {
                    start = true;
                }
            });
            if has_doc {
                ui.add_space(10.0);
                ui.separator();
                ui.label(
                    RichText::new(lang.f("template_apply_heading", &[("name", &doc_name)])).font(theme::font_semibold(size::FONT_BODY)),
                );
                ui.horizontal_wrapped(|ui| {
                    if widgets::button(ui, lang.t("template.open"), widgets::Kind::Secondary, true).clicked() {
                        pick = true;
                    }
                    if let Some((name, _)) = &w.candidate {
                        ui.label(RichText::new(name).size(size::FONT_SMALL).color(t.text_dim));
                    }
                });
                if let Some(e) = &w.error {
                    ui.label(RichText::new(e).color(t.error));
                }
                if let Some((_, template)) = &w.candidate {
                    let kind = template["kind"].as_str().unwrap_or("");
                    let description = if kind == "project" {
                        lang.t("template_opens_new")
                    } else if kind == "rider" && template["data"].is_null() {
                        lang.t("template.removeRider")
                    } else {
                        lang.t(&format!("template.description.{kind}"))
                    };
                    let summary = format!("{}. {description}", template_kind_label(lang, kind));
                    ui.label(RichText::new(summary).size(size::FONT_SMALL).color(t.text));
                }
                if widgets::button(ui, lang.t("template.apply"), widgets::Kind::Secondary, w.candidate.is_some()).clicked() {
                    apply = true;
                }
                ui.add_space(10.0);
                ui.separator();
                ui.label(RichText::new(lang.t("template.create")).font(theme::font_semibold(size::FONT_BODY)));
                let label = ui.label(RichText::new(lang.t("template.kind")).size(size::FONT_SMALL));
                let mut selected = false;
                let combo = egui::ComboBox::from_id_salt("template-kind")
                    .width((width - 20.0).min(260.0))
                    .selected_text(template_kind_label(lang, w.kind))
                    .show_ui(ui, |ui| {
                        for kind in templates::KINDS {
                            let enabled = assembly || !templates::needs_assembly(kind);
                            ui.add_enabled_ui(enabled, |ui| {
                                let option = ui.selectable_label(w.kind == *kind, template_kind_label(lang, kind));
                                crate::a11y::option(&option, w.kind == *kind);
                                if option.clicked() {
                                    w.kind = *kind;
                                    selected = true;
                                    ui.close();
                                }
                            });
                        }
                    });
                if selected {
                    combo.response.request_focus();
                }
                crate::a11y::choice(combo, label.id);
                let key = if w.kind == "project" { "template_opens_new".to_owned() } else { format!("template.description.{}", w.kind) };
                ui.label(RichText::new(lang.t(&key)).size(size::FONT_SMALL).color(t.text_dim));
                ui.horizontal_wrapped(|ui| {
                    if w.kind == "project" && widgets::button(ui, lang.t("template_save_archive"), widgets::Kind::Primary, true).clicked() {
                        archive = true;
                    }
                    if widgets::button(ui, lang.t("template.download"), widgets::Kind::Secondary, true).clicked() {
                        save = true;
                    }
                });
                if let Some(e) = &w.save_error {
                    ui.label(RichText::new(e).color(t.error));
                }
            } else if let Some(e) = &w.error {
                ui.label(RichText::new(e).color(t.error));
            }
            if !w.status.is_empty() {
                ui.label(RichText::new(&w.status).size(size::FONT_SMALL).color(t.text_dim));
            }
        });
        ui.add_space(8.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::button(ui, lang.t("close"), widgets::Kind::Quiet, true).clicked() {
                close = true;
            }
        });
    });
    app.probe.overlays.push(modal.response.rect);
    if close {
        return;
    }
    if archive {
        #[cfg(target_family = "wasm")]
        if crate::selfhost::open_tools(true) {
            return;
        }
        app.open_archive();
        #[cfg(target_family = "wasm")]
        app.archive_current(&ctx);
        #[cfg(not(target_family = "wasm"))]
        let _ = app.archive_current();
        return;
    }
    if browse {
        app.open_archive();
        return;
    }
    app.templates = Some(w);
    if start {
        app.send_pick_template(&ctx, true);
    } else if pick {
        app.send_pick_template(&ctx, false);
    } else if apply {
        app.apply_template();
    } else if save {
        let _ = app.save_template();
    }
}

fn share_window(app: &mut BikeCraftApp, ui: &mut Ui) {
    let Some(mut w) = app.share.take() else { return };
    let lang = app.lang();
    #[cfg(target_family = "wasm")]
    if let Some(ok) = w.copy_pending.as_ref().and_then(|pending| pending.try_recv().ok()) {
        w.copy_pending = None;
        w.status = lang.t(if ok { "share_key_copied" } else { "share_key_copy_failed" }).to_owned();
    }
    #[cfg(target_family = "wasm")]
    let copying = w.copy_pending.is_some();
    #[cfg(not(target_family = "wasm"))]
    let copying = false;
    let t = app.tokens;
    let ctx = ui.ctx().clone();
    let can_export = w.source.is_some() || app.has_doc();
    let mut export = false;
    let mut pick = false;
    let mut import = false;
    let mut close = false;
    let width = (ctx.content_rect().width() - 48.0).clamp(320.0, 560.0);
    let modal = egui::Modal::new(Id::NULL.with("encrypted-share")).show(&ctx, |ui| {
        ui.set_width(width);
        crate::chrome::modal_title(ui, lang.t("share.entry"));
        ui.label(RichText::new(lang.t("share.help")).size(size::FONT_SMALL).color(t.text_dim));
        ui.add_space(8.0);
        ui.label(RichText::new(lang.t("share.exportHeading")).font(theme::font_semibold(size::FONT_BODY)));
        if let Some((_, name, revision)) = &w.source {
            ui.label(RichText::new(lang.f("share.archiveSource", &[("name", name), ("revision", revision)])).size(size::FONT_SMALL));
        } else if app.has_doc() {
            ui.label(RichText::new(app.doc_name()).size(size::FONT_SMALL));
        } else {
            ui.label(RichText::new(lang.t("share_no_project")).size(size::FONT_SMALL).color(t.text_dim));
        }
        ui.label(RichText::new(lang.t("share.exportHelp")).size(size::FONT_SMALL).color(t.text_dim));
        if widgets::button(ui, lang.t("share.export"), widgets::Kind::Primary, can_export).clicked() {
            export = true;
        }
        if !w.key_out.is_empty() {
            let label = ui.label(RichText::new(lang.t("share.exportKey")).size(size::FONT_SMALL));
            ui.horizontal(|ui| {
                let mut shown = w.key_out.as_str();
                ui.add(
                    egui::TextEdit::singleline(&mut shown)
                        .id(Id::NULL.with("share-key-out"))
                        .font(egui::TextStyle::Monospace)
                        .desired_width((width - 120.0).max(160.0)),
                )
                .labelled_by(label.id);
                if widgets::button(ui, lang.t("share_copy_key"), widgets::Kind::Secondary, !copying).clicked() {
                    #[cfg(target_family = "wasm")]
                    {
                        w.copy_pending = copy_share_key(&ctx, &w.key_out);
                        w.status = if w.copy_pending.is_some() { String::new() } else { lang.t("share_key_copy_failed").to_owned() };
                    }
                    #[cfg(not(target_family = "wasm"))]
                    {
                        ui.ctx().copy_text(w.key_out.clone());
                        w.status = lang.t("share_key_copied").to_owned();
                    }
                }
            });
        }
        if w.source.is_none() {
            ui.add_space(10.0);
            ui.separator();
            ui.label(RichText::new(lang.t("share.importHeading")).font(theme::font_semibold(size::FONT_BODY)));
            ui.horizontal(|ui| {
                if widgets::button(ui, lang.t("share_choose_file"), widgets::Kind::Secondary, true).clicked() {
                    pick = true;
                }
                let name = w.file.as_ref().map_or_else(|| lang.t("share_no_file").to_string(), |(n, _)| n.clone());
                ui.label(RichText::new(name).size(size::FONT_SMALL).color(t.text_dim));
            });
            let label = ui.label(RichText::new(lang.t("share.importKey")).size(size::FONT_SMALL));
            let key = ui
                .add(
                    egui::TextEdit::singleline(&mut w.key_in)
                        .id(Id::NULL.with("share-key-in"))
                        .font(egui::TextStyle::Monospace)
                        .char_limit(64)
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(label.id);
            let ready = w.file.is_some() && !w.key_in.trim().is_empty();
            if ready && key.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                import = true;
            }
            if widgets::button(ui, lang.t("share.import"), widgets::Kind::Primary, ready).clicked() {
                import = true;
            }
        }
        if let Some(e) = &w.error {
            ui.label(RichText::new(e).color(t.error));
        }
        if !w.status.is_empty() {
            ui.label(RichText::new(&w.status).size(size::FONT_SMALL).color(t.text_dim));
        }
        ui.add_space(8.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::button(ui, lang.t("close"), widgets::Kind::Quiet, true).clicked() {
                close = true;
            }
        });
    });
    app.probe.overlays.push(modal.response.rect);
    app.share = Some(w);
    if close {
        app.close_share();
    } else if export {
        let _ = app.share_export();
    } else if import {
        app.share_import();
    } else if pick {
        app.send_pick_share(&ctx);
    }
}

#[cfg(target_family = "wasm")]
fn copy_share_key(ctx: &egui::Context, key: &str) -> Option<std::sync::mpsc::Receiver<bool>> {
    let window = web_sys::window().filter(|w| w.is_secure_context())?;
    let clipboard = window.navigator().clipboard();
    if clipboard.is_undefined() {
        return None;
    }
    // Start the write in the browser's input callback. Only the result can wait.
    let write = clipboard.write_text(key);
    let ctx = ctx.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    wasm_bindgen_futures::spawn_local(async move {
        let _ = tx.send(wasm_bindgen_futures::JsFuture::from(write).await.is_ok());
        ctx.request_repaint();
    });
    Some(rx)
}

fn archive_window(app: &mut BikeCraftApp, ui: &mut Ui) {
    #[cfg(target_family = "wasm")]
    if let Some(w) = app.archive.as_mut() {
        if let Some(result) = w.pending.as_ref().and_then(|pending| pending.try_recv().ok()) {
            w.pending = None;
            let note_empty = w.note.trim().is_empty();
            let _ = app.finish_archive_save(result, note_empty);
        }
    }
    let Some(mut w) = app.archive.take() else { return };
    let lang = app.lang();
    let t = app.tokens;
    let ctx = ui.ctx().clone();
    let has_doc = app.has_doc();
    let doc_name = if has_doc { app.doc_name() } else { String::new() };
    let mut save = false;
    let mut search = false;
    let mut close = false;
    let mut open: Option<String> = None;
    let mut start: Option<String> = None;
    let mut download: Option<String> = None;
    let mut share_row: Option<String> = None;
    #[cfg(target_family = "wasm")]
    let saving = w.pending.is_some();
    #[cfg(not(target_family = "wasm"))]
    let saving = false;
    let width = (ctx.content_rect().width() - 48.0).clamp(320.0, 640.0);
    let modal = egui::Modal::new(Id::NULL.with("project-archive")).show(&ctx, |ui| {
        ui.set_width(width);
        crate::chrome::modal_title(ui, lang.t("inspector.archive"));
        let retention = if crate::commands::WEB { "archive_retention" } else { "archive_retention_native" };
        ui.label(RichText::new(lang.t(retention)).size(size::FONT_SMALL).color(t.text_dim));
        ui.add_space(8.0);
        if has_doc {
            let label = ui.label(RichText::new(lang.t("archive.note")).size(size::FONT_SMALL));
            let note = ui
                .add_enabled(
                    !saving,
                    egui::TextEdit::singleline(&mut w.note)
                        .id(Id::NULL.with("archive-note"))
                        .char_limit(archive::NOTE_MAX)
                        .desired_width(f32::INFINITY)
                        .hint_text(&doc_name),
                )
                .labelled_by(label.id);
            let enter = note.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.label(RichText::new(lang.t("archive.noteHelp")).size(size::FONT_SMALL).color(t.text_dim));
            ui.add_space(4.0);
            let clicked = widgets::button(ui, lang.t("archive.save"), widgets::Kind::Primary, !saving).clicked();
            save = !saving && (enter || clicked);
        } else {
            ui.label(RichText::new(lang.t("archive_no_project")).size(size::FONT_SMALL).color(t.text_dim));
        }
        ui.add_space(10.0);
        ui.separator();
        ui.label(RichText::new(lang.t("archive.list")).font(theme::font_semibold(size::FONT_BODY)));
        ui.horizontal(|ui| {
            let field = ui
                .add(
                    egui::TextEdit::singleline(&mut w.query)
                        .id(Id::NULL.with("archive-query"))
                        .char_limit(archive::QUERY_MAX)
                        .desired_width((width - 120.0).max(120.0))
                        .hint_text(lang.t("archive.searchLabel")),
                )
                .accessible_name(lang.t("archive.searchLabel"));
            if field.changed() || (field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                search = true;
            }
            if widgets::button(ui, lang.t("archive.search"), widgets::Kind::Secondary, true).clicked() {
                search = true;
            }
        });
        if let Some(e) = &w.error {
            ui.label(RichText::new(e).color(t.error));
        }
        if !w.status.is_empty() {
            ui.label(RichText::new(&w.status).size(size::FONT_SMALL).color(t.text_dim));
        }
        ui.add_space(4.0);
        egui::ScrollArea::vertical().id_salt("archive-rows").max_height(340.0).auto_shrink([false, true]).show(ui, |ui| {
            for row in &w.rows {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 6)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(&row.name).font(theme::font_semibold(size::FONT_BODY)));
                    if let Some(note) = &row.note {
                        ui.label(lang.f("archive.noteQuote", &[("note", note)]));
                    }
                    let kind = lang.t(if row.kind == "assembly" { "archive.assembly" } else { "archive.frame" });
                    ui.label(
                        RichText::new(format!("{kind} · {} · {}", archive::shown_time(&row.archived_at), archive::short(&row.revision)))
                            .size(size::FONT_SMALL)
                            .color(t.text_dim),
                    );
                    ui.label(RichText::new(change_summary(lang, row.changes.as_ref())).size(size::FONT_SMALL));
                    ui.horizontal_wrapped(|ui| {
                        if widgets::button(ui, lang.t("archive.open"), widgets::Kind::Secondary, true).clicked() {
                            open = Some(row.revision.clone());
                        }
                        if widgets::button(ui, lang.t("template_use_archive"), widgets::Kind::Secondary, true).clicked() {
                            start = Some(row.revision.clone());
                        }
                        if widgets::button(ui, lang.t("archive.download"), widgets::Kind::Quiet, true).clicked() {
                            download = Some(row.revision.clone());
                        }
                        if widgets::button(ui, lang.t("archive.share"), widgets::Kind::Quiet, true).clicked() {
                            share_row = Some(row.revision.clone());
                        }
                    });
                });
                ui.separator();
            }
        });
        ui.add_space(8.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::button(ui, lang.t("close"), widgets::Kind::Quiet, true).clicked() {
                close = true;
            }
        });
    });
    app.probe.overlays.push(modal.response.rect);
    if close {
        return;
    }
    app.archive = Some(w);
    if save {
        #[cfg(target_family = "wasm")]
        app.archive_current(&ctx);
        #[cfg(not(target_family = "wasm"))]
        let _ = app.archive_current();
    } else if search {
        if let Some(w) = app.archive.as_mut() {
            w.error = None;
        }
        app.archive_refresh(None);
    }
    if let Some(rev) = open {
        app.open_archived(&rev);
    } else if let Some(rev) = start {
        app.load_archived(&rev, true);
    } else if let Some(rev) = download {
        app.download_archived(&rev);
    } else if let Some(rev) = share_row {
        app.share_archived(&rev);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn change_summaries_follow_studio() {
        let l = Lang::En;
        assert_eq!(change_summary(l, None), "First revision with this name.");
        let c = json!({"against": "0b75c30a2f2cffff", "fields": [{"field": "reach", "before": 385.0, "after": 392.0}], "count": 1, "other": false});
        let s = change_summary(l, Some(&c));
        assert!(s.starts_with("Since 0b75c30a2f2c: ") && s.contains("385 → 392 mm"), "{s}");
        let none = json!({"against": "a", "fields": [], "count": 0, "other": false});
        assert_eq!(change_summary(l, Some(&none)), "Same dimensions as the previous revision with this name.");
        let other = json!({"against": "a", "fields": [], "count": 0, "other": true});
        assert!(change_summary(l, Some(&other)).contains("same frame dimensions, other settings changed"));
    }

    #[test]
    fn csv_tab_names_use_provenance_and_keep_suffixes() {
        let document = |evidence: Value| json!({"origin_format":"tabular_csv", "geometry":{"source_id":"user-csv"}, "evidence":evidence});
        for (lang, title) in [
            (Lang::It, "Geometria CSV importata — riga {row}"),
            (Lang::En, "Imported CSV geometry — row {row}"),
            (Lang::De, "Importierte CSV-Geometrie — Zeile {row}"),
            (Lang::Es, "Geometría CSV importada — fila {row}"),
            (Lang::Fr, "Géométrie CSV importée — ligne {row}"),
            (Lang::Pt, "Geometria CSV importada — linha {row}"),
        ] {
            for row in [0, 1] {
                let base = format!("Imported CSV geometry — row {row}");
                let display = format!("{base} · M");
                let expected = title.replace("{row}", &row.to_string());
                assert_eq!(tab_name_for(&document(json!({})), &base, &display, lang), format!("{expected} · M"));
                assert_eq!(tab_name_for(&document(json!({"name":{"basis":"assumed"}})), &base, &display, lang), format!("{expected} · M"));
            }
        }
        assert_eq!(
            tab_name_for(&document(json!({})), "Imported CSV geometry — row 1", "Imported CSV geometry — row 1", Lang::It),
            "Geometria CSV importata — riga 1"
        );
        for row in [0, 1] {
            let base = format!("Imported CSV geometry — row {row}");
            let custom = document(json!({"name":{"basis":"imported", "reference":format!("csv-sha256:abc;row={row};column=Name")}}));
            assert_eq!(tab_name_for(&custom, &base, &base, Lang::It), base, "a mapped custom name collides with the default");
            let reference_only = document(json!({"name":{"basis":"assumed", "reference":"csv-sha256:abc;column=Name"}}));
            assert_eq!(tab_name_for(&reference_only, &base, &base, Lang::It), base);
        }
        let other = json!({"origin_format":"bcad", "geometry":{"source_id":"user-csv"}, "evidence":{}});
        assert_eq!(
            tab_name_for(&other, "Imported CSV geometry — row 1", "Imported CSV geometry — row 1", Lang::It),
            "Imported CSV geometry — row 1"
        );
        assert_eq!(tab_name_for(&document(json!({})), "My bike", "My bike · M", Lang::It), "My bike · M");
    }
}
