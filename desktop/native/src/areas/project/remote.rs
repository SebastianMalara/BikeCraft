//! Studio's configured shared/public archive routes. Credentials live only in these dialogs.
use crate::area::{Area, Cx, Pending, Request};
use eframe::egui;
use serde_json::{json, Value};
use std::time::Duration;

pub fn enabled(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(egui::Id::new("bikecraft.relay.enabled"))).unwrap_or(false)
}
fn availability(ctx: &egui::Context, value: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("bikecraft.relay.enabled"), value));
}
#[derive(Default)]
pub struct RelayStatus {
    pid: Option<u32>,
    pending: Pending<Result<Value, String>>,
}
impl Area for RelayStatus {
    fn id(&self) -> &'static str {
        "relay-availability"
    }
    fn poll(&mut self, cx: &mut Cx) {
        let pid = if let crate::host::HostState::Ready(ready) = cx.host.state() { Some(ready.pid) } else { None };
        if pid != self.pid {
            self.pid = pid;
            self.pending = Pending::default();
            availability(cx.egui, false);
            if let Ok(client) = cx.host.client(cx.tr) {
                self.pending
                    .start(cx.egui, move || client.json("GET", "/api/project", None, None, Duration::from_secs(15)));
            }
        }
        if let Some(result) = self.pending.take() {
            availability(cx.egui, result.is_ok_and(|v| v["shared_archive_enabled"] == true));
        }
    }
}
pub fn erase(s: &mut String) {
    let zeros = "\0".repeat(s.len());
    s.replace_range(.., &zeros);
    s.clear();
}
fn field(ui: &mut egui::Ui, cx: &Cx, key: &str, value: &mut String, limit: usize, secret: bool) -> bool {
    ui.label(cx.t(key));
    ui.add(egui::TextEdit::singleline(value).char_limit(limit).password(secret).desired_width(ui.available_width()))
        .changed()
}
fn rows(value: &Value, key: &str) -> Result<Vec<Value>, &'static str> {
    let rows = value[key].as_array().filter(|r| r.len() <= 1000).ok_or("archive.unavailable")?;
    if rows.iter().any(|r| {
        !r["id"]
            .as_str()
            .is_some_and(|s| s.len() == 32 && s.bytes().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()))
            || !r["title"].as_str().is_some_and(|s| !s.trim().is_empty() && s.chars().count() <= 120)
    }) {
        return Err("archive.unavailable");
    }
    Ok(rows.clone())
}
fn choose(ui: &mut egui::Ui, cx: &Cx, prefix: &str, rows: &[Value], selected: &mut String, time_key: &str) {
    ui.label(cx.t(&format!("{prefix}.results")));
    let label = |row: &Value| {
        format!(
            "{} · {}",
            row["title"].as_str().unwrap_or_default(),
            super::text::date(row[time_key].as_i64().unwrap_or_default(), cx.tr.language())
        )
    };
    ui.add_enabled_ui(!rows.is_empty(), |ui| {
        egui::ComboBox::from_id_salt(prefix)
            .selected_text(
                rows.iter().find(|r| r["id"] == *selected).map_or_else(|| cx.t(&format!("{prefix}.choose")), label),
            )
            .show_ui(ui, |ui| {
                for row in rows {
                    ui.selectable_value(selected, row["id"].as_str().unwrap().into(), label(row));
                }
            });
    });
}
enum PublicReply {
    Rows(Vec<Value>),
    Document(Value),
    Published(String),
    Removed(String),
}
#[derive(Default)]
pub struct PublicArchive {
    query: String,
    rows: Vec<Value>,
    selected: String,
    owner: String,
    title: String,
    prepared: Option<Value>,
    review_text: String,
    reviewed: bool,
    confirmation: String,
    url: String,
    pending: Pending<Result<PublicReply, &'static str>>,
    status: String,
    manage_status: String,
    error: String,
    removing: Option<String>,
    pub fixture: Option<Value>,
    fixture_selection: Option<String>,
}
impl PublicArchive {
    pub fn busy(&self) -> bool {
        self.pending.busy()
    }
    pub fn clear(&mut self) {
        erase(&mut self.owner);
        self.title.clear();
        self.prepared = None;
        self.review_text.clear();
        self.reviewed = false;
        self.confirmation.clear();
        self.url.clear();
        self.manage_status.clear();
        self.error.clear();
        self.removing = None;
        self.fixture = None;
        self.pending = Pending::default();
    }
    fn clear_rows(&mut self) {
        self.rows.clear();
        self.selected.clear();
        self.status.clear();
    }
    fn request(&mut self, cx: &mut Cx, action: &'static str, body: Value, error: &'static str) {
        if self.busy() || !enabled(cx.egui) {
            return;
        }
        self.error.clear();
        match cx.host.client(cx.tr) {
            Ok(client) => self.pending.start(cx.egui, move || {
                let value = client.post(&format!("/api/public-archive/{action}"), &body).map_err(|_| error)?;
                match action {
                    "search" => rows(&value, "snapshots").map(PublicReply::Rows).map_err(|_| error),
                    "fetch" => {
                        let raw = value["documentJson"].as_str().filter(|s| s.len() <= 512000).ok_or(error)?;
                        let document = serde_json::from_str(raw).map_err(|_| error)?;
                        Ok(PublicReply::Document(document))
                    }
                    "publish" => value["url"].as_str().map(|s| PublicReply::Published(s.into())).ok_or(error),
                    "unpublish" => Ok(PublicReply::Removed(body["id"].as_str().unwrap_or_default().into())),
                    _ => Err(error),
                }
            }),
            Err(_) => self.error = cx.t(error),
        }
    }
    fn search(&mut self, cx: &mut Cx) {
        self.clear_rows();
        self.request(cx, "search", json!({"query":self.query}), "publicArchive.error");
    }
    fn review(&mut self, cx: &Cx) {
        self.prepared = Some(cx.project.document().clone());
        self.review_text = serde_json::to_string_pretty(cx.project.document()).unwrap_or_default();
        self.reviewed = false;
        self.confirmation.clear();
        self.url.clear();
        self.manage_status = cx.t("publicManage.reviewReady");
    }
    fn can_publish(&self) -> bool {
        self.prepared.is_some()
            && !self.owner.is_empty()
            && !self.title.trim().is_empty()
            && self.reviewed
            && self.confirmation == "PUBLIC"
    }
    fn publish(&mut self, cx: &mut Cx) {
        if !self.can_publish() {
            return;
        }
        if self.prepared.as_ref() != Some(cx.project.document()) {
            self.prepared = None;
            self.reviewed = false;
            self.confirmation.clear();
            self.error = cx.t("publicManage.changed");
            return;
        }
        self.request(
            cx,
            "publish",
            json!({"document":self.prepared,"token":self.owner,"title":self.title,"confirmation":self.confirmation}),
            "publicManage.publishError",
        );
    }
    pub fn poll(&mut self, cx: &mut Cx) {
        if enabled(cx.egui) && !self.busy() {
            if let Some(fixture) = self.fixture.take() {
                self.query = fixture["query"].as_str().unwrap_or_default().into();
                self.fixture_selection = fixture["selected"].as_str().map(str::to_string);
                if fixture["review"] == true {
                    self.review(cx);
                }
                self.search(cx);
            }
        }
        if let Some(reply) = self.pending.take() {
            match reply {
                Ok(PublicReply::Rows(rows)) => {
                    self.rows = rows;
                    if let Some(id) =
                        self.fixture_selection.take().filter(|id| self.rows.iter().any(|r| r["id"] == *id))
                    {
                        self.selected = id;
                    }
                    self.status = if self.rows.is_empty() {
                        cx.t("publicArchive.empty")
                    } else {
                        cx.tr.f("publicArchive.found", &[("count", &self.rows.len().to_string())])
                    };
                    crate::smoke::proof_result(&json!({"ok":true,"public_count":self.rows.len()}));
                }
                Ok(PublicReply::Document(document)) => {
                    match cx.project.engine().preview(&document, "side", cx.project.drawing_language()) {
                        Ok(_) => cx.request(Request::ReplaceProject {
                            unsaved: false,
                            document,
                            message: Some(cx.t("project.opened")),
                        }),
                        Err(_) => self.error = cx.t("publicArchive.openError"),
                    }
                }
                Ok(PublicReply::Published(url)) => {
                    self.prepared = None;
                    self.review_text.clear();
                    self.reviewed = false;
                    self.confirmation.clear();
                    self.url = url;
                    self.manage_status = cx.t("publicManage.published");
                }
                Ok(PublicReply::Removed(id)) => {
                    if self.url.ends_with(&format!("/{id}")) {
                        self.url.clear();
                    }
                    self.clear_rows();
                    self.manage_status = cx.t("publicManage.removed");
                }
                Err(key) => {
                    self.error = cx.t(key);
                    crate::smoke::proof_result(&json!({"ok":false,"error":key}));
                }
            }
        }
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        if !enabled(cx.egui) {
            return;
        }
        egui::CollapsingHeader::new(cx.t("publicArchive.title"))
            .default_open(self.prepared.is_some() || proof("public"))
            .show(ui, |ui| {
                ui.label(cx.t("publicArchive.help"));
                ui.add_enabled_ui(!self.busy(), |ui| {
                    if field(ui, cx, "publicArchive.query", &mut self.query, 120, false) {
                        self.clear_rows();
                    }
                    if ui.button(cx.t("publicArchive.search")).clicked() {
                        self.search(cx);
                    }
                    choose(ui, cx, "publicArchive", &self.rows, &mut self.selected, "created_at");
                    ui.label(&self.status);
                    if ui
                        .add_enabled(!self.selected.is_empty(), egui::Button::new(cx.t("publicArchive.open")))
                        .clicked()
                    {
                        self.request(cx, "fetch", json!({"id":self.selected}), "publicArchive.openError");
                    }
                    egui::CollapsingHeader::new(cx.t("publicManage.title"))
                        .default_open(self.prepared.is_some() || proof("public"))
                        .show(ui, |ui| {
                            ui.label(cx.t("publicManage.warning"));
                            field(ui, cx, "publicManage.owner", &mut self.owner, 43, true);
                            field(ui, cx, "publicManage.snapshotTitle", &mut self.title, 120, false);
                            if ui.button(cx.t("publicManage.review")).clicked() {
                                self.review(cx);
                            }
                            ui.label(cx.t("publicManage.document"));
                            let mut readonly = self.review_text.as_str();
                            egui::ScrollArea::vertical().id_salt("public-document-review").max_height(160.).show(
                                ui,
                                |ui| {
                                    ui.add(
                                        egui::TextEdit::multiline(&mut readonly)
                                            .desired_rows(8)
                                            .desired_width(ui.available_width()),
                                    );
                                },
                            );
                            ui.checkbox(&mut self.reviewed, cx.t("publicManage.reviewed"));
                            field(ui, cx, "publicManage.confirm", &mut self.confirmation, 6, false);
                            if ui
                                .add_enabled(self.can_publish(), egui::Button::new(cx.t("publicManage.publish")))
                                .clicked()
                            {
                                self.publish(cx);
                            }
                            ui.label(cx.t("publicManage.url"));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.url.as_str()).desired_width(ui.available_width()),
                            );
                            if ui
                                .add_enabled(
                                    !self.owner.is_empty() && !self.selected.is_empty(),
                                    egui::Button::new(cx.t("publicManage.unpublish")),
                                )
                                .clicked()
                            {
                                self.removing = Some(self.selected.clone());
                            }
                            ui.label(&self.manage_status);
                        });
                });
                if self.busy() {
                    ui.spinner();
                }
                if !self.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &self.error);
                }
            });
    }
    pub fn modal(&mut self, cx: &mut Cx) {
        if let Some(id) = self.removing.clone() {
            egui::Modal::new(egui::Id::new("public-remove-confirm")).show(cx.egui, |ui| {
                ui.label(cx.t("publicManage.removeConfirm"));
                ui.horizontal(|ui| {
                    if ui.button(cx.t("common.cancel")).clicked() {
                        self.removing = None;
                    }
                    if ui.button(cx.t("publicManage.unpublish")).clicked() {
                        self.removing = None;
                        self.request(cx, "unpublish", json!({"id":id,"token":self.owner}), "publicManage.removeError");
                    }
                });
            });
        }
    }
}
pub fn proof(panel: &str) -> bool {
    std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some()
        && std::env::var("BIKECRAFT_NATIVE_PROJECT_DETAILS").is_ok_and(|value| value.starts_with(panel))
}
enum SharedReply {
    Rows(Vec<Value>),
    Bytes(Vec<u8>),
}
#[derive(Default)]
pub struct SharedArchive {
    token: String,
    query: String,
    pub key: String,
    rows: Vec<Value>,
    selected: String,
    pending: Pending<Result<SharedReply, &'static str>>,
    status: String,
    error: String,
    pub fixture: Option<Value>,
    fixture_selection: Option<String>,
}
impl SharedArchive {
    pub fn clear(&mut self) {
        erase(&mut self.token);
        erase(&mut self.key);
        *self = Self::default();
    }
    pub fn busy(&self) -> bool {
        self.pending.busy()
    }
    fn clear_rows(&mut self) {
        self.rows.clear();
        self.selected.clear();
        self.status.clear();
    }
    fn request(&mut self, cx: &mut Cx, fetch: bool) {
        if self.busy() || !enabled(cx.egui) {
            return;
        }
        self.error.clear();
        let body = if fetch {
            json!({"token":self.token,"id":self.selected})
        } else {
            self.clear_rows();
            json!({"token":self.token,"query":self.query})
        };
        let key = if fetch { "sharedArchive.openError" } else { "sharedArchive.error" };
        match cx.host.client(cx.tr) {
            Ok(client) => self.pending.start(cx.egui, move || {
                let result = client
                    .post(if fetch { "/api/shared-archive/fetch" } else { "/api/shared-archive/search" }, &body)
                    .map_err(|_| key)?;
                if fetch {
                    let encoded = result["envelope"].as_str().filter(|s| s.len() <= 683000).ok_or(key)?;
                    crate::areas::frame::study::decode_file(encoded).map(SharedReply::Bytes).map_err(|_| key)
                } else {
                    rows(&result, "shares").map(SharedReply::Rows).map_err(|_| key)
                }
            }),
            Err(_) => self.error = cx.t(key),
        }
    }
    pub fn poll(&mut self, cx: &mut Cx) -> Option<Vec<u8>> {
        if enabled(cx.egui) && !self.busy() {
            if let Some(value) = self.fixture.take() {
                self.token = value["token"].as_str().unwrap_or_default().into();
                self.fixture_selection = value["selected"].as_str().map(str::to_string);
                self.query = value["query"].as_str().unwrap_or_default().into();
                self.request(cx, false);
            }
        }
        if let Some(reply) = self.pending.take() {
            match reply {
                Ok(SharedReply::Bytes(bytes)) => return Some(bytes),
                Ok(SharedReply::Rows(rows)) => {
                    self.rows = rows;
                    if let Some(id) =
                        self.fixture_selection.take().filter(|id| self.rows.iter().any(|r| r["id"] == *id))
                    {
                        self.selected = id;
                    }
                    self.status = if self.rows.is_empty() {
                        cx.t("sharedArchive.empty")
                    } else {
                        cx.tr.f("sharedArchive.found", &[("count", &self.rows.len().to_string())])
                    };
                    crate::smoke::proof_result(&json!({"ok":true,"shared_count":self.rows.len()}));
                }
                Err(key) => {
                    self.error = cx.t(key);
                    crate::smoke::proof_result(&json!({"ok":false,"error":key}));
                }
            }
        }
        None
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        if !enabled(cx.egui) {
            return;
        }
        egui::CollapsingHeader::new(cx.t("sharedArchive.title"))
            .default_open(!self.rows.is_empty() || proof("shared"))
            .show(ui, |ui| {
                ui.label(cx.t("sharedArchive.help"));
                if field(ui, cx, "sharedArchive.token", &mut self.token, 43, true)
                    | field(ui, cx, "sharedArchive.query", &mut self.query, 120, false)
                {
                    self.clear_rows();
                }
                if ui.button(cx.t("sharedArchive.search")).clicked() {
                    self.request(cx, false);
                }
                choose(ui, cx, "sharedArchive", &self.rows, &mut self.selected, "expires_at");
                ui.label(&self.status);
                field(ui, cx, "share.importKey", &mut self.key, 43, true);
                if ui.add_enabled(!self.selected.is_empty(), egui::Button::new(cx.t("sharedArchive.open"))).clicked() {
                    self.request(cx, true);
                }
                if !self.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &self.error);
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_review_is_explicit_stale_sources_are_refused_and_credentials_clear() {
        let mut h = super::super::test_support::Harness::without_host();
        let mut p = PublicArchive { owner: "test owner".into(), title: "Frame".into(), ..Default::default() };
        h.cx(|cx| p.review(cx));
        assert!(!p.can_publish());
        p.reviewed = true;
        p.confirmation = "PUBLIC".into();
        assert!(p.can_publish());
        h.project.apply(json!({"reach":400.}), None).unwrap();
        h.cx(|cx| p.publish(cx));
        assert_eq!(p.error, h.tr.t("publicManage.changed"));
        assert!(!p.can_publish());
        p.clear();
        assert!(p.owner.is_empty() && p.review_text.is_empty() && p.prepared.is_none());
        assert!(rows(&json!({"snapshots":[{"id":"../../bad","title":"Frame"}]}), "snapshots").is_err());
        assert!(!enabled(&h.egui));
    }
    #[test]
    #[ignore = "Requires the explicitly isolated local relay fixture and desktop host"]
    fn real_shared_and_public_archives_search_fetch_publish_and_revoke_without_project_edits() {
        let path = std::env::var_os("BIKECRAFT_RELAY_FIXTURE").expect("Set BIKECRAFT_RELAY_FIXTURE");
        let fixture: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let mut h = super::super::test_support::Harness::start();
        let original = h.project.document().clone();
        let mut status = RelayStatus::default();
        let limit = std::time::Instant::now() + Duration::from_secs(30);
        while !enabled(&h.egui) {
            h.cx(|cx| status.poll(cx));
            assert!(std::time::Instant::now() < limit);
            std::thread::sleep(Duration::from_millis(5));
        }
        let wait_public = |h: &mut super::super::test_support::Harness, p: &mut PublicArchive| {
            let limit = std::time::Instant::now() + Duration::from_secs(30);
            while p.busy() {
                h.cx(|cx| p.poll(cx));
                assert!(std::time::Instant::now() < limit);
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let mut p = PublicArchive { query: "Fixture public".into(), ..Default::default() };
        h.cx(|cx| p.search(cx));
        wait_public(&mut h, &mut p);
        assert!(p.error.is_empty());
        assert!(!p.rows.is_empty());
        p.selected = p.rows[0]["id"].as_str().unwrap().into();
        h.cx(|cx| p.request(cx, "fetch", json!({"id":p.selected}), "publicArchive.openError"));
        wait_public(&mut h, &mut p);
        assert!(matches!(h.requests.pop(),Some(Request::ReplaceProject{document,..})if document==fixture["document"]));
        assert_eq!(h.project.document(), &original);
        p.owner = fixture["owner"].as_str().unwrap().into();
        p.title = "Native explicit publication".into();
        h.cx(|cx| p.review(cx));
        p.reviewed = true;
        p.confirmation = "PUBLIC".into();
        h.cx(|cx| p.publish(cx));
        wait_public(&mut h, &mut p);
        assert!(p.error.is_empty());
        assert!(!p.url.is_empty());
        let id = p.url.rsplit('/').next().unwrap().to_string();
        h.cx(|cx| p.request(cx, "unpublish", json!({"id":id,"token":p.owner}), "publicManage.removeError"));
        wait_public(&mut h, &mut p);
        assert!(p.error.is_empty());
        assert!(p.url.is_empty());
        let mut shared = SharedArchive {
            token: fixture["archive"].as_str().unwrap().into(),
            query: "Fixture encrypted".into(),
            ..Default::default()
        };
        h.cx(|cx| shared.request(cx, false));
        let limit = std::time::Instant::now() + Duration::from_secs(30);
        while shared.busy() {
            h.cx(|cx| shared.poll(cx));
            assert!(std::time::Instant::now() < limit);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(shared.error.is_empty());
        assert_eq!(shared.rows.len(), 1);
        shared.selected = shared.rows[0]["id"].as_str().unwrap().into();
        h.cx(|cx| shared.request(cx, true));
        let mut bytes = None;
        while shared.busy() {
            if let Some(value) = h.cx(|cx| shared.poll(cx)) {
                bytes = Some(value);
            }
            assert!(std::time::Instant::now() < limit);
            std::thread::sleep(Duration::from_millis(5));
        }
        let runtime = crate::runtime::Runtime::locate().unwrap();
        let decrypted = super::super::share::decrypt(
            &runtime,
            h.host.paths.as_ref().unwrap(),
            &bytes.unwrap(),
            fixture["key"].as_str().unwrap(),
        )
        .unwrap();
        assert_eq!(decrypted, fixture["document"]);
        shared.token = "A".repeat(43);
        h.cx(|cx| shared.request(cx, false));
        while shared.busy() {
            h.cx(|cx| shared.poll(cx));
            assert!(std::time::Instant::now() < limit);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(shared.error, h.tr.t("sharedArchive.error"));
        assert_eq!(h.project.document(), &original);
        shared.clear();
        assert!(shared.token.is_empty());
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    #[test]
    fn archive_forms_render_in_six_languages_mask_credentials_and_leave_the_project_untouched() {
        let mut h = super::super::test_support::Harness::without_host();
        let original = h.project.document().clone();
        for language in ["it", "en", "de", "es", "fr", "pt"] {
            h.tr = crate::i18n::I18n::new(language);
            availability(&h.egui, true);
            let mut public = PublicArchive { owner: "A".repeat(43), ..Default::default() };
            h.cx(|cx| public.review(cx));
            let mut shared = SharedArchive {
                token: "B".repeat(43),
                key: "C".repeat(43),
                rows: vec![json!({"id":"a".repeat(32),"title":"Fixture encrypted frame","expires_at":1700000000})],
                ..Default::default()
            };
            let context = h.egui.clone();
            let mut out = None;
            for _ in 0..3 {
                out = Some(context.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200., 1800.))),
                        ..Default::default()
                    },
                    |ui| {
                        h.cx(|cx| {
                            public.ui(ui, cx);
                            shared.ui(ui, cx);
                        });
                    },
                ));
            }
            let text = out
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
            assert!(text.contains(&h.tr.t("publicManage.warning")));
            assert!(text.contains(&h.tr.t("publicManage.confirm")));
            assert!(!text.contains(&"A".repeat(43)));
            assert!(!text.contains(&"B".repeat(43)));
            assert!(!text.contains(&"C".repeat(43)));
            assert!(!public.can_publish());
            assert_eq!(h.project.document(), &original);
        }
    }
}
