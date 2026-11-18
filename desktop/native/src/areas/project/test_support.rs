//! Integration harness: only used by explicitly requested staged-runtime tests.
use crate::area::{Cx, Event, Notice, Request};
use crate::i18n::I18n;
use crate::project::Project;
use crate::service::HostService;
use eframe::egui;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Harness {
    pub egui: egui::Context,
    pub host: Arc<HostService>,
    pub project: Project,
    pub tr: I18n,
    pub requests: Vec<Request>,
    notice: Option<Notice>,
    events: Vec<Event>,
}
impl Harness {
    pub fn without_host() -> Self {
        let mut host = HostService::new(|| {});
        // A hostless unit test must never persist into the user's application folders.
        host.paths = Err("Hostless tests have no application storage".into());
        Self {
            egui: egui::Context::default(),
            host: Arc::new(host),
            project: crate::project::road(),
            tr: I18n::new("en"),
            requests: Vec::new(),
            notice: None,
            events: Vec::new(),
        }
    }
    pub fn start() -> Self {
        for name in ["BIKECRAFT_DESKTOP_DATA_DIR", "BIKECRAFT_DESKTOP_CONFIG_DIR", "BIKECRAFT_DESKTOP_LOG_DIR"] {
            assert!(std::env::var_os(name).is_some(), "Set {name} to isolate the host integration test");
        }
        let host = Arc::new(HostService::new(|| {}));
        host.start();
        let deadline = Instant::now() + Duration::from_secs(40);
        loop {
            match host.state() {
                crate::host::HostState::Ready(_) => break,
                crate::host::HostState::Failed { message, .. } => panic!("{message}"),
                _ => {}
            }
            assert!(Instant::now() < deadline, "Host start timed out");
            std::thread::sleep(Duration::from_millis(25));
        }
        Self {
            egui: egui::Context::default(),
            host,
            project: crate::project::road(),
            tr: I18n::new("en"),
            requests: Vec::new(),
            notice: None,
            events: Vec::new(),
        }
    }
    pub fn cx<R>(&mut self, action: impl FnOnce(&mut Cx) -> R) -> R {
        let result = action(&mut Cx {
            project: &mut self.project,
            tr: &self.tr,
            host: &self.host,
            egui: &self.egui,
            notice: &mut self.notice,
            requests: &mut self.requests,
            events: &mut self.events,
        });
        self.requests.retain(|request| {
            if let Request::SetUiLanguage(language) = request {
                self.tr.set_language(language);
                false
            } else {
                true
            }
        });
        result
    }
}
impl Drop for Harness {
    fn drop(&mut self) {
        self.host.stop();
    }
}
