//! Hand the packaged host's tools the active document, or open a server revision.
//! The static edition has no host tools and makes no service requests.

use std::sync::OnceLock;

use js_sys::{Function, Reflect};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};

use crate::store::{Memory, Store, StoreError};
use crate::BikeCraftApp;

/// Keep browser-only records out of shared local storage on a named host.
#[derive(Default)]
pub struct AccountStore(Memory);

impl Store for AccountStore {
    fn get(&self, key: &str) -> Result<Option<String>, StoreError> {
        if key != "bikecraft.stock.v1" {
            return self.0.get(key);
        }
        tools().and_then(|host| call(&host, "getStock", &JsValue::UNDEFINED)?.as_string()).map(Some).ok_or(StoreError::Unavailable)
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
        if key != "bikecraft.stock.v1" {
            return self.0.set(key, value);
        }
        tools()
            .and_then(|host| call(&host, "setStock", &value.into())?.as_bool())
            .filter(|ok| *ok)
            .map(|_| ())
            .ok_or(StoreError::Unavailable)
    }

    /// Only the stock lives on the server; the rest goes with the page.
    fn persistent(&self, key: &str) -> bool {
        key == "bikecraft.stock.v1"
    }
}

pub fn stock_failed() -> bool {
    tools().and_then(|host| call(&host, "stockFailed", &JsValue::UNDEFINED)?.as_bool()).unwrap_or(false)
}

fn tools() -> Option<JsValue> {
    let window = web_sys::window()?;
    let value = Reflect::get(&window, &"bikecraftServerTools".into()).ok()?;
    (!value.is_undefined()).then_some(value)
}

/// Whether this browser session runs inside packaged Self-hosted Studio
/// (`selfhost-tools.js`), as distinct from static Online Studio. Cached on first
/// check so the edition stays stable from the very first frame.
pub fn active() -> bool {
    static ACTIVE: OnceLock<bool> = OnceLock::new();
    *ACTIVE.get_or_init(|| {
        tools().is_some()
            || web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.query_selector(r#"script[src*="selfhost-tools.js"]"#).ok().flatten())
                .is_some()
    })
}

fn call(tools: &JsValue, name: &str, value: &JsValue) -> Option<JsValue> {
    Reflect::get(tools, &name.into()).ok()?.dyn_into::<Function>().ok()?.call1(tools, value).ok()
}

pub fn named_account() -> bool {
    tools().and_then(|tools| Reflect::get(&tools, &"named".into()).ok()).and_then(|named| named.as_bool()).unwrap_or(false)
}

/// CSS pixels reserved below notifications for the host's fixed controls.
pub fn toast_inset() -> f32 {
    tools().and_then(|host| call(&host, "toastInset", &JsValue::UNDEFINED)?.as_f64()).unwrap_or_default() as f32
}

pub fn open_tools(save_template: bool) -> bool {
    tools().is_some_and(|tools| call(&tools, "open", &JsValue::from_bool(save_template)).is_some())
}

pub fn connect(ctx: &egui::Context) -> Option<Closure<dyn FnMut()>> {
    let tools = tools()?;
    let ctx = ctx.clone();
    let wake = Closure::<dyn FnMut()>::new(move || ctx.request_repaint());
    call(&tools, "connect", wake.as_ref())?;
    Some(wake)
}

pub fn frame(app: &mut BikeCraftApp) {
    let Some(tools) = tools() else { return };
    let Some(request) = call(&tools, "take", &JsValue::UNDEFINED).and_then(|value| value.as_string()) else { return };
    let result = if request.is_empty() || request == "step" {
        if app.has_doc() && !app.panel_pending() {
            let document = &app.doc().document;
            if request == "step" {
                let cope = crate::forms::genera::cope(app);
                JsValue::from_str(&format!(r#"{{"document":{document},"cope_tube_ends":{cope}}}"#))
            } else {
                JsValue::from_str(&document.to_string())
            }
        } else {
            JsValue::NULL
        }
    } else {
        let template = request.strip_prefix("template:");
        let opened = serde_json::from_str(template.unwrap_or(&request)).is_ok_and(|doc| app.open_revision(doc, template.is_some()));
        JsValue::from_bool(opened)
    };
    call(&tools, "finish", &result);
}
