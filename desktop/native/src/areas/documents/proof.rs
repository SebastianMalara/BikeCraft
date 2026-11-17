//! Opt-in real-window screenshot poses; inactive in ordinary application runs.
use eframe::egui;

pub fn panel() -> Option<String> {
    std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT")
        .or_else(|| std::env::var_os("BIKECRAFT_NATIVE_DOCUMENTS_SCREENSHOT"))?;
    std::env::var("BIKECRAFT_NATIVE_DOCUMENTS_PANEL").ok()
}

pub fn menu(ui: &egui::Ui, response: &egui::Response, name: &str) {
    if panel().is_some_and(|panel| panel.starts_with(name)) {
        egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(response));
    }
}
