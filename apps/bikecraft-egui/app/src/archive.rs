//! Studio archive views and browser locking.

pub use bikecraft_host::archive::*;

#[cfg(target_family = "wasm")]
use serde_json::Value;

/// Run the entire read/modify/write under the same exclusive lock in every tab.
#[cfg(target_family = "wasm")]
pub(crate) fn save_web(
    document: Value,
    note: String,
    archived_at: String,
    ctx: egui::Context,
) -> std::sync::mpsc::Receiver<Result<(Row, bool), Error>> {
    use wasm_bindgen::{closure::Closure, prelude::wasm_bindgen};

    #[wasm_bindgen(inline_js = "
        export async function lock_archive(key, save) {
            return navigator.locks.request(key, save);
        }
    ")]
    extern "C" {
        fn lock_archive(key: &str, save: &Closure<dyn FnMut()>) -> js_sys::Promise;
    }

    let (tx, rx) = std::sync::mpsc::channel();
    wasm_bindgen_futures::spawn_local(async move {
        let result = tx.clone();
        let save_revision = Closure::once(move || {
            let _ = result.send(save(&mut crate::store::Local, &document, &note, archived_at));
        });
        if wasm_bindgen_futures::JsFuture::from(lock_archive(KEY, &save_revision)).await.is_err() {
            let _ = tx.send(Err(Error::Unavailable));
        }
        ctx.request_repaint();
    });
    rx
}

/// `YYYY-MM-DD HH:MM` of a stored time: local time in the browser, UTC natively.
pub fn shown_time(iso: &str) -> String {
    #[cfg(target_family = "wasm")]
    {
        let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_str(iso));
        if !d.get_time().is_nan() {
            return format!(
                "{:04}-{:02}-{:02} {:02}:{:02}",
                d.get_full_year(),
                d.get_month() + 1,
                d.get_date(),
                d.get_hours(),
                d.get_minutes()
            );
        }
    }
    let s = iso.replace('T', " ");
    s.get(..16).map_or(s.clone(), |m| format!("{m} UTC"))
}
