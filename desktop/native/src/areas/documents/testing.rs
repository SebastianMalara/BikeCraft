//! Local documents harness: no host process or runtime is started.
use crate::area::Cx;
use crate::i18n::I18n;
use crate::service::HostService;
use eframe::egui;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

pub fn folder(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../build/documents-parity/tests").join(format!(
        "{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&path).unwrap();
    path
}

pub fn fixture(name: &str, document: &serde_json::Value) {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../build/documents-parity/fixtures");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(format!("{name}.json")), serde_json::to_vec_pretty(document).unwrap()).unwrap();
}

pub fn with_cx(action: impl FnOnce(&mut Cx)) {
    with_language("en", action);
}

pub fn with_language(language: &str, action: impl FnOnce(&mut Cx)) {
    let mut project = crate::project::road();
    let mut host = HostService::new(|| {});
    let root = folder("cx");
    host.paths = Ok(crate::paths::AppPaths {
        data_dir: root.join("data"),
        config_dir: root.join("config"),
        log_dir: root.join("logs"),
    });
    let host = Arc::new(host);
    let egui = egui::Context::default();
    let tr = I18n::new(language);
    // Match the applied preference handoff that area 5 supplies in the app.
    egui.data_mut(|data| {
        data.insert_temp(
            egui::Id::new("bikecraft.preferences"),
            crate::areas::project::preferences::Settings {
                ui_language: language.into(),
                language: language.into(),
                ..Default::default()
            },
        )
    });
    let mut notice = None;
    let mut requests = Vec::new();
    let mut events = Vec::new();
    action(&mut Cx {
        project: &mut project,
        tr: &tr,
        host: &host,
        egui: &egui,
        notice: &mut notice,
        requests: &mut requests,
        events: &mut events,
    });
}

pub fn wait(mut complete: impl FnMut() -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !complete() {
        assert!(std::time::Instant::now() < deadline, "document export did not finish");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
