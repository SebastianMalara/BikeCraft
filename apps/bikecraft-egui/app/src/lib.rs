//! BikeCraft's egui app (UI plan U0: skeleton). One UI for the native app and
//! Online (WebAssembly); see `docs/planning/ui-solidcraft-style.md`.

pub mod app;
pub mod chrome;
pub mod commands;
pub mod engine;
pub mod home;
pub mod i18n;
pub mod io;
#[cfg(target_os = "macos")]
pub mod menu;
pub mod raster;
pub mod settings;
pub mod workspace;

pub use app::BikeCraftApp;

/// The eframe wrapper: loads and saves [`settings::Settings`] through eframe's storage.
pub struct EframeApp(pub BikeCraftApp);

impl EframeApp {
    pub fn new(cc: &eframe::CreationContext<'_>, native_menu: bool) -> Self {
        let settings = cc.storage.and_then(|s| eframe::get_value(s, settings::STORAGE_KEY)).unwrap_or_default();
        Self(BikeCraftApp::new(&cc.egui_ctx, settings, native_menu))
    }
}

impl eframe::App for EframeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.ui(ui);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, settings::STORAGE_KEY, &self.0.settings);
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }
}
