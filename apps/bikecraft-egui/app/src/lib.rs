//! BikeCraft's egui app (UI plan U1: shell). One UI for the native app and Online
//! (WebAssembly); see `docs/planning/ui-solidcraft-style.md`.

mod a11y;
pub mod app;
pub mod archive;
pub mod bottom;
pub mod chrome;
pub mod commands;
pub mod engine;
pub mod export_job;
#[cfg(any(test, target_family = "wasm"))]
mod export_smoke;
mod family_files;
pub mod form_ui;
pub mod forms;
pub mod home;
pub mod i18n;
pub mod io;
#[cfg(target_family = "wasm")]
mod web_a11y;
// P1's test-only `StudyWindow::selection` serves `tests/kinematics.rs`, which includes the module itself.
#[cfg_attr(test, allow(dead_code))]
pub mod kinematics;
#[cfg(target_os = "macos")]
pub mod menu;
pub mod model3d;
pub mod preview;
pub mod project_windows;
pub mod raster;
pub mod rider_file;
#[cfg(target_family = "wasm")]
mod selfhost;
pub mod settings;
pub mod share;
pub mod sheet;
mod size_run;
pub mod sizing;
pub mod store;
pub mod templates;
pub mod tree;
pub mod wizard;
pub mod workspace;

pub use app::BikeCraftApp;
/// The export encoders (PDF, PNG/JPG, DXF, zip, GIF) the U4 packages use.
pub use bikecraft_sheet_pdf as sheet_pdf;

/// The eframe wrapper: loads [`settings::Settings`] from eframe's storage (a `ron`
/// file on native, `localStorage` in the browser) and writes them back as soon as
/// they change, so a crash or a closed tab keeps them.
pub struct EframeApp {
    pub app: BikeCraftApp,
    stored: settings::Settings,
    #[cfg(target_family = "wasm")]
    host_wake: Option<wasm_bindgen::closure::Closure<dyn FnMut()>>,
}

impl EframeApp {
    pub fn new(cc: &eframe::CreationContext<'_>, native_menu: bool) -> Self {
        let settings: settings::Settings = cc.storage.and_then(|s| eframe::get_value(s, settings::STORAGE_KEY)).unwrap_or_default();
        let stored = settings.clone();
        // Environment overrides (theme, lang, scale) differ from `stored` and get written.
        let mut app = BikeCraftApp::new(&cc.egui_ctx, settings, native_menu);
        #[cfg(target_family = "wasm")]
        web_a11y::install(&cc.egui_ctx);
        // The 3D view (U4 P5) may render with wgpu; tests run without it.
        app.wgpu = cc.wgpu_render_state.clone();
        Self {
            app,
            stored,
            #[cfg(target_family = "wasm")]
            host_wake: selfhost::connect(&cc.egui_ctx),
        }
    }
}

impl eframe::App for EframeApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.app.ui(ui);
        #[cfg(target_family = "wasm")]
        {
            ui.ctx().plugin::<web_a11y::Bridge>().lock().lang = self.app.lang().code();
        }
        #[cfg(target_family = "wasm")]
        if self.host_wake.is_some() {
            selfhost::frame(&mut self.app);
        }
        // Write changed settings once no pointer button is held (not on every frame of a
        // panel resize).
        let idle = !ui.input(|i| i.pointer.any_down());
        if idle && self.app.settings != self.stored {
            if let Some(storage) = frame.storage_mut() {
                eframe::set_value(storage, settings::STORAGE_KEY, &self.app.settings);
                storage.flush();
                self.stored = self.app.settings.clone();
            }
        }
        #[cfg(target_family = "wasm")]
        if self.app.frames == 1 {
            first_frame_mark();
            // Smokes: `?crash_test=1` checks that a panic shows the page's message.
            if app::env("crash_test").is_some() {
                panic!("crash test");
            }
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, settings::STORAGE_KEY, &self.app.settings);
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }
}

/// Tell the page the first frame is drawn: `window.bikecraftFirstFrame` (ms since
/// navigation start) for the load measurements, and the loader goes away.
#[cfg(target_family = "wasm")]
fn first_frame_mark() {
    let Some(w) = web_sys::window() else { return };
    let now = w.performance().map_or(0.0, |p| p.now());
    let _ = js_sys::Reflect::set(&w, &"bikecraftFirstFrame".into(), &now.into());
    if let Some(el) = w.document().and_then(|d| d.get_element_by_id("loading")) {
        el.remove();
    }
}

#[cfg(test)]
mod late_wording_tests;
#[cfg(test)]
mod names_cold_tests;
#[cfg(test)]
mod names_review_tests;
#[cfg(test)]
mod names_wording_tests;
#[cfg(test)]
mod weights_late_tests;
#[cfg(test)]
mod workshop_late_tests;
