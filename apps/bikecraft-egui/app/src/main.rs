//! BikeCraft (egui): native macOS/Linux/Windows window, or the same UI in the browser.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_family = "wasm"))]
fn main() -> eframe::Result {
    let size = bikecraft_egui::app::env("size")
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some([w.parse::<f32>().ok()?, h.parse::<f32>().ok()?])))
        .unwrap_or([1650.0, 962.0]);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(size).with_min_inner_size([960.0, 640.0]).with_title("BikeCraft"),
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        "BikeCraft",
        options,
        Box::new(|cc| {
            // A running 3D build repaints the window as it moves on (U4 P6).
            bikecraft_egui::forms::genera::set_waker(cc.egui_ctx.clone());
            Ok(Box::new(bikecraft_egui::EframeApp::new(cc, cfg!(target_os = "macos"))))
        }),
    )
}

#[cfg(target_family = "wasm")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;
    // A panic aborts the module and freezes the canvas: say so on the page
    // (`bikecraftFailed` in index.html). eframe's own hook, installed by
    // `WebRunner::new`, logs it and then calls this one.
    std::panic::set_hook(Box::new(|info| fail(&format!("BikeCraft stopped on an error ({info}). Reload the page to continue."))));
    wasm_bindgen_futures::spawn_local(async {
        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("bikecraft_canvas"))
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("canvas #bikecraft_canvas");
        let result = eframe::WebRunner::new()
            .start(canvas, eframe::WebOptions::default(), Box::new(|cc| Ok(Box::new(bikecraft_egui::EframeApp::new(cc, false)))))
            .await;
        if let Err(e) = result {
            web_sys::console::error_1(&e);
            fail(&format!(
                "BikeCraft could not start: {}. Reload the page to try again.",
                e.as_string().unwrap_or_else(|| format!("{e:?}"))
            ));
        }
    });
}

/// Show `message` in place of the app (index.html's `bikecraftFailed`).
#[cfg(target_family = "wasm")]
fn fail(message: &str) {
    use eframe::wasm_bindgen::JsCast as _;
    let Some(window) = web_sys::window() else { return };
    if let Some(show) = js_sys::Reflect::get(&window, &"bikecraftFailed".into()).ok().and_then(|f| f.dyn_into::<js_sys::Function>().ok()) {
        let _ = show.call1(&window, &message.into());
    }
}
