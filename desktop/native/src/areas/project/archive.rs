//! Local project revision archive. Uses the same per-user host store as CLI/MCP.
use crate::area::{Area, Cx, Panel, Pending, Request};
use eframe::egui;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Clone, Debug, Deserialize)]
struct Entry {
    revision: String,
    name: String,
    kind: String,
    archived_at: String,
}
#[derive(Default, Deserialize)]
struct Page {
    entries: Vec<Entry>,
    next_before: Option<u64>,
}

enum Outcome {
    Page(Result<Page, String>, bool),
    Saved { document: Value, created: bool, page: Result<Page, String> },
    Document(Value, Purpose),
}
#[derive(Clone)]
enum Purpose {
    Open,
    Compare(String),
    Share(String),
    Download(String),
}

#[derive(Default)]
pub struct Archive {
    open: bool,
    public: super::remote::PublicArchive,
    fixture_wait: bool,
    query: String,
    applied_query: String,
    entries: Vec<Entry>,
    before: Option<u64>,
    pending: Pending<Result<Outcome, String>>,
    status: String,
    error: String,
}

impl Archive {
    fn show(&mut self, cx: &mut Cx) {
        if self.pending.busy() {
            return;
        }
        self.public.clear();
        self.open = true;
        self.query.clear();
        self.applied_query.clear();
        self.entries.clear();
        self.before = None;
        self.status = cx.t("archive.loading");
        self.load(cx, false);
    }
    fn load(&mut self, cx: &mut Cx, append: bool) {
        let query = if append { self.applied_query.clone() } else { self.query.trim().to_string() };
        let before = if append { self.before } else { None };
        self.error.clear();
        match cx.host.client(cx.tr) {
            Ok(client) => {
                self.applied_query = query.clone();
                self.pending.start(cx.egui, move || {
                    let result = client.post("/api/archive/list", &json!({"query":query,"before":before}))?;
                    let page = serde_json::from_value(result).map_err(|error| error.to_string());
                    Ok(Outcome::Page(page, append))
                });
            }
            Err(error) => self.error = error,
        }
    }
    fn save(&mut self, cx: &mut Cx) {
        self.error.clear();
        let document = cx.project.document().clone();
        match cx.host.client(cx.tr) {
            Ok(client) => self.pending.start(cx.egui, move || {
                let saved = client.post("/api/archive/save", &json!({"document":document}))?;
                let page = client
                    .post("/api/archive/list", &json!({"query":"","before":null}))
                    .and_then(|value| serde_json::from_value(value).map_err(|error| error.to_string()));
                Ok(Outcome::Saved { document, created: saved["created"] == true, page })
            }),
            Err(error) => self.error = error,
        }
    }
    fn get(&mut self, cx: &mut Cx, revision: String, purpose: Purpose) {
        self.error.clear();
        match cx.host.client(cx.tr) {
            Ok(client) => self.pending.start(cx.egui, move || {
                let result = client.post("/api/archive/get", &json!({"revision":revision}))?;
                Ok(Outcome::Document(result["document"].clone(), purpose))
            }),
            Err(error) => self.error = error,
        }
    }
    fn page(&mut self, result: Result<Page, String>, append: bool, cx: &Cx) {
        match result {
            Ok(page) => {
                self.before = page.next_before;
                if !append {
                    self.entries.clear();
                }
                self.entries.extend(page.entries);
                crate::smoke::proof_result(&json!({"ok":true,"archive_count":self.entries.len()}));
                self.status = if self.entries.is_empty() {
                    cx.t(if self.applied_query.is_empty() { "archive.empty" } else { "archive.noMatch" })
                } else {
                    cx.tr.f(
                        if self.entries.len() == 1 { "archive.count.one" } else { "archive.count.other" },
                        &[("count", &self.entries.len().to_string())],
                    )
                };
            }
            Err(error) => self.error = error,
        }
    }
}

impl Area for Archive {
    fn id(&self) -> &'static str {
        "archive"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Project]
    }
    fn panel(&mut self, _panel: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if ui.button(cx.t("inspector.archive")).clicked() {
            self.show(cx);
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if let Request::OpenWith { id, payload } = request {
            if id == "public-archive" {
                self.open = true;
                self.public.clear();
                self.public.fixture = Some(payload.clone());
                return true;
            }
            if id == self.id() {
                self.open = true;
                self.query = payload["query"].as_str().unwrap_or_default().into();
                self.fixture_wait = true;
                return true;
            }
        }
        if matches!(request,Request::Open(id)if id=="archive-return") {
            self.open = true;
            true
        } else if matches!(request, Request::Open(id) if id == self.id()) {
            self.show(cx);
            true
        } else {
            false
        }
    }
    fn project_replaced(&mut self, _cx: &mut Cx) {
        self.open = false;
        self.public.clear();
    }
    fn poll(&mut self, cx: &mut Cx) {
        self.public.poll(cx);
        if self.fixture_wait && cx.host.client(cx.tr).is_ok() {
            self.fixture_wait = false;
            self.load(cx, false);
        }
        if let Some(result) = self.pending.take() {
            match result {
                Ok(Outcome::Page(page, append)) => self.page(page, append, cx),
                Ok(Outcome::Saved { document, created, page }) => {
                    cx.project.mark_archived(&document);
                    let status = cx.t(if created { "archive.saved" } else { "archive.alreadySaved" });
                    cx.notify(status.clone());
                    self.query.clear();
                    self.applied_query.clear();
                    self.page(page, false, cx);
                    self.status = status;
                }
                Ok(Outcome::Document(document, Purpose::Open)) => cx.request(Request::ReplaceProject {
                    unsaved: false,
                    document,
                    message: Some(cx.t("archive.opened")),
                }),
                Ok(Outcome::Document(document, Purpose::Share(revision))) => {
                    super::handoff::offer_share(cx.egui, super::handoff::ArchiveReference { document, revision });
                    self.open = false;
                    self.public.clear();
                    cx.request(Request::Open("encrypted-share".into()));
                }
                Ok(Outcome::Document(document, Purpose::Compare(revision))) => {
                    if super::handoff::can_compare(cx.egui) {
                        super::handoff::offer_comparison(
                            cx.egui,
                            super::handoff::ArchiveReference { document, revision },
                        );
                        self.open = false;
                        self.public.clear();
                        cx.request(Request::Open("comparison".into()));
                    }
                }
                Ok(Outcome::Document(document, Purpose::Download(revision))) => {
                    match super::files::save_json(
                        cx,
                        &document,
                        &format!("bikecraft-{}.json", revision.chars().take(12).collect::<String>()),
                    ) {
                        Ok(()) => self.status = cx.t("archive.downloadReady"),
                        Err(error) => self.error = error,
                    }
                }
                Err(error) => {
                    self.status.clear();
                    self.error = error;
                }
            }
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        if cx.egui.input(|input| input.key_pressed(egui::Key::Escape)) && (!self.pending.busy() && !self.public.busy())
        {
            self.open = false;
            self.public.clear();
            return;
        }
        let context = cx.egui.clone();
        let mut open = true;
        egui::Window::new(cx.t("inspector.archive"))
            .id(egui::Id::new(self.id()))
            .open(&mut open)
            .collapsible(false)
            .default_width(620.0)
            .default_height(650.0)
            .show(&context, |ui| {
                let mut scroll = egui::ScrollArea::vertical().max_height(650.0).auto_shrink([false, false]);
                if super::remote::proof("public-manage") {
                    scroll = scroll.stick_to_bottom(true);
                }
                scroll.show(ui, |ui| {
                    ui.label(cx.t("archive.help"));
                    ui.add_enabled_ui(!self.pending.busy() && !self.public.busy(), |ui| {
                        if ui.button(cx.t("archive.save")).clicked() {
                            self.save(cx);
                        }
                        ui.horizontal(|ui| {
                            ui.label(cx.t("archive.searchLabel"));
                            let response = ui.add(egui::TextEdit::singleline(&mut self.query).char_limit(120));
                            if ui.button(cx.t("archive.search")).clicked()
                                || (response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)))
                            {
                                self.load(cx, false);
                            }
                        });
                        let mut action = None;
                        for entry in &self.entries {
                            ui.group(|ui| {
                                ui.strong(&entry.name);
                                let short = entry.revision.chars().take(12).collect::<String>();
                                ui.weak(format!(
                                    "{} · {} · {short}",
                                    cx.t(&format!("archive.{}", entry.kind)),
                                    super::text::archive_date(&entry.archived_at, cx.tr.language())
                                ));
                                ui.horizontal(|ui| {
                                    if ui.button(cx.t("archive.open")).clicked() {
                                        action = Some((entry.revision.clone(), Purpose::Open));
                                    }
                                    if ui
                                        .add_enabled(
                                            super::handoff::can_compare(cx.egui),
                                            egui::Button::new(cx.t("archive.compare")),
                                        )
                                        .on_disabled_hover_text(cx.t("desktop.notYet"))
                                        .clicked()
                                    {
                                        action =
                                            Some((entry.revision.clone(), Purpose::Compare(entry.revision.clone())));
                                    }
                                    if ui.button(cx.t("archive.share")).clicked() {
                                        action = Some((entry.revision.clone(), Purpose::Share(entry.revision.clone())));
                                    }
                                    if ui.button(cx.t("archive.download")).clicked() {
                                        action =
                                            Some((entry.revision.clone(), Purpose::Download(entry.revision.clone())));
                                    }
                                });
                            });
                        }
                        if let Some((revision, purpose)) = action {
                            self.get(cx, revision, purpose);
                        }
                        if self.before.is_some() && ui.button(cx.t("archive.more")).clicked() {
                            self.load(cx, true);
                        }
                    });
                    if self.pending.busy() {
                        ui.spinner();
                        cx.egui.request_repaint_after(std::time::Duration::from_millis(100));
                    }
                    ui.add_enabled_ui(!self.pending.busy(), |ui| self.public.ui(ui, cx));
                    if !self.status.is_empty() {
                        ui.label(&self.status);
                    }
                    if !self.error.is_empty() {
                        ui.colored_label(ui.visuals().error_fg_color, &self.error);
                    }
                    if ui
                        .add_enabled(
                            !self.pending.busy() && !self.public.busy(),
                            egui::Button::new(cx.t("common.close")),
                        )
                        .clicked()
                    {
                        self.open = false;
                    }
                });
            });
        if !self.pending.busy() && !self.public.busy() {
            self.public.modal(cx);
            self.open &= open || self.public.busy();
            if !self.open {
                self.public.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages_keep_the_host_cursor_and_revisions_without_truncating_identifiers() {
        let page: Page = serde_json::from_value(json!({"entries":[{"revision":"0123456789abcdef", "name":"Road", "kind":"frame", "archived_at":"2026-11-16T12:00:00Z"}],"next_before":27})).unwrap();
        assert_eq!(page.next_before, Some(27));
        assert_eq!(page.entries[0].revision, "0123456789abcdef");
        assert!(serde_json::from_value::<Page>(json!({"entries":[],"next_before":-1})).is_err());
    }
    #[test]
    fn only_archiving_the_current_document_clears_the_modified_marker() {
        let mut project = crate::project::road();
        let old = project.document().clone();
        project.apply(json!({"reach":395.0}), None).unwrap();
        project.mark_archived(&old);
        assert!(project.is_modified());
        project.mark_archived(&project.document().clone());
        assert!(!project.is_modified());
        assert!(project.can_undo());
        project.undo().unwrap();
        assert!(project.is_modified());
    }

    #[test]
    #[ignore = "Requires the staged desktop runtime and isolated desktop folders"]
    fn real_archive_saves_searches_and_opens_the_exact_native_revision() {
        use std::time::{Duration, Instant};
        let mut h = crate::areas::project::test_support::Harness::start();
        h.project.apply(json!({"name":"Native archive integration","reach":402.0}), None).unwrap();
        let document = h.project.document().clone();
        let mut archive = Archive::default();
        let wait = |h: &mut crate::areas::project::test_support::Harness, archive: &mut Archive| {
            let deadline = Instant::now() + Duration::from_secs(30);
            while archive.pending.busy() {
                h.cx(|cx| archive.poll(cx));
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(archive.error.is_empty(), "{}", archive.error);
        };
        h.cx(|cx| archive.save(cx));
        wait(&mut h, &mut archive);
        assert!(!h.project.is_modified());
        archive.query = "Native archive integration".into();
        h.cx(|cx| archive.load(cx, false));
        wait(&mut h, &mut archive);
        assert!(!archive.entries.is_empty());
        let revision = archive.entries[0].revision.clone();
        h.cx(|cx| archive.get(cx, revision, Purpose::Open));
        wait(&mut h, &mut archive);
        assert!(
            matches!(h.requests.pop(), Some(Request::ReplaceProject { document: opened, .. }) if opened == document)
        );
    }
}

#[cfg(test)]
mod return_tests {
    use super::*;
    #[test]
    fn comparison_and_share_return_preserve_the_archives_search_and_page() {
        let mut h = super::super::test_support::Harness::without_host();
        let mut a = Archive {
            query: "mixte".into(),
            applied_query: "mixte".into(),
            before: Some(21),
            entries: vec![Entry {
                revision: "a".repeat(64),
                name: "Mixte".into(),
                kind: "frame".into(),
                archived_at: "2026-11-17".into(),
            }],
            ..Default::default()
        };
        h.cx(|cx| assert!(a.handle(&Request::Open("archive-return".into()), cx)));
        assert!(a.open);
        assert_eq!(a.query, "mixte");
        assert_eq!(a.applied_query, "mixte");
        assert_eq!(a.before, Some(21));
        assert_eq!(a.entries[0].name, "Mixte");
        assert!(!a.pending.busy());
    }
}
