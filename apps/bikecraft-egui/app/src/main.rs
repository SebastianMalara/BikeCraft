//! BikeCraft (egui): native macOS/Linux/Windows window, or the same UI in the browser.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_family = "wasm"))]
fn main() -> eframe::Result {
    let size = bikecraft_egui::app::env("size")
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some([w.parse::<f32>().ok()?, h.parse::<f32>().ok()?])))
        .unwrap_or([1650.0, 962.0]);
    let options = eframe::NativeOptions {
        viewport: viewport(size), // size, title and icon: viewport() below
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
        // index.html started these downloads alongside the module's.
        match page_text("bikecraftCatalog").await {
            Ok(text) => bikecraft_egui::engine::set_catalog(text),
            Err(e) => {
                fail(&format!("BikeCraft could not start: the component catalogue did not load ({e}). Reload the page to try again."));
                return;
            }
        }
        let font = page_resource("bikecraftDrawingFont").await.map(|b| js_sys::Uint8Array::new(&b).to_vec());
        match font {
            Ok(data) if data.starts_with(&[0, 1, 0, 0]) => {
                let _ = bikecraft_egui::engine::DRAWING_FONT.set(data);
            }
            _ => {
                fail("BikeCraft could not load the drawing font. Reload the page to try again.");
                return;
            }
        }
        // Italian is embedded; without another active language's texts the app falls back
        // and fetches them again.
        let code = web_sys::window().and_then(|w| js_sys::Reflect::get(&w, &"bikecraftLangCode".into()).ok()).and_then(|c| c.as_string());
        let lang = code.as_deref().and_then(bikecraft_egui::i18n::Lang::from_code);
        if let Some(lang) = lang.filter(|l| *l != bikecraft_egui::i18n::Lang::It) {
            if let Err(e) = page_text("bikecraftLang").await.and_then(|text| bikecraft_egui::i18n::install(lang, &text)) {
                web_sys::console::warn_1(&format!("language texts: {e}").into());
            }
        }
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

/// The text that index.html's download `window[name]` (a promise) resolves to.
#[cfg(target_family = "wasm")]
async fn page_text(name: &str) -> Result<String, String> {
    page_resource(name).await?.as_string().ok_or_else(|| format!("{name}: not text"))
}

#[cfg(target_family = "wasm")]
async fn page_resource(name: &str) -> Result<wasm_bindgen::JsValue, String> {
    use eframe::wasm_bindgen::JsCast as _;
    let window = web_sys::window().ok_or("no window")?;
    let promise = js_sys::Reflect::get(&window, &name.into())
        .ok()
        .and_then(|value| value.dyn_into::<js_sys::Promise>().ok())
        .ok_or_else(|| format!("{name} was not started"))?;
    wasm_bindgen_futures::JsFuture::from(promise).await.map_err(|e| match e.dyn_ref::<js_sys::Error>() {
        Some(error) => String::from(error.message()),
        None => e.as_string().unwrap_or_else(|| format!("{e:?}")),
    })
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

/// The window. Without an icon eframe puts its own logo in the Dock and the taskbar: on
/// macOS an empty one keeps the bundle's BikeCraft.icns, elsewhere the window takes the
/// small icon. Kept below the web entry point so its panic locations stay put.
#[cfg(not(target_family = "wasm"))]
fn viewport(size: [f32; 2]) -> egui::ViewportBuilder {
    let icon = if cfg!(target_os = "macos") {
        egui::IconData::default()
    } else {
        eframe::icon_data::from_png_bytes(include_bytes!("../../packaging/icon/bikecraft-window.png")).expect("window icon")
    };
    egui::ViewportBuilder::default().with_inner_size(size).with_min_inner_size([960.0, 640.0]).with_title("BikeCraft").with_icon(icon)
}
