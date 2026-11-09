//! Standalone host-owned sleeve view. Project, revisions and writes belong to the host.
use leptos::{prelude::*, web_sys::HtmlElement};
use serde_json::{json, Value};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(raw_module = "/pilot-bridge.js")]
extern "C" {
    #[wasm_bindgen(js_name = hostSubmit)]
    fn host_submit(value: &str);
}

#[derive(Clone, Copy)]
struct Panel {
    revision: RwSignal<String>,
    ready: RwSignal<bool>,
    busy: RwSignal<bool>,
    length: RwSignal<String>,
    wall: RwSignal<String>,
    setback: RwSignal<String>,
    gap: RwSignal<String>,
    present: RwSignal<bool>,
    error: RwSignal<String>,
    status: RwSignal<String>,
}
thread_local! {
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
    static UNMOUNT: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
}

#[component]
fn HostSleeve() -> impl IntoView {
    let p = Panel {
        revision: RwSignal::new(String::new()),
        ready: RwSignal::new(false),
        busy: RwSignal::new(false),
        length: RwSignal::new("60".into()),
        wall: RwSignal::new("1.5".into()),
        setback: RwSignal::new("0".into()),
        gap: RwSignal::new("0".into()),
        present: RwSignal::new(false),
        error: RwSignal::new(String::new()),
        status: RwSignal::new(String::new()),
    };
    PANEL.with(|v| *v.borrow_mut() = Some(p));
    let apply = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        if !p.ready.get_untracked() || p.busy.get_untracked() {
            return;
        }
        let parsed = [
            p.length.get_untracked(),
            p.wall.get_untracked(),
            p.setback.get_untracked(),
            p.gap.get_untracked(),
        ]
        .into_iter()
        .map(|v| v.parse::<f64>())
        .collect::<Result<Vec<_>, _>>();
        if let Ok(v) = parsed {
            host_submit(
                &json!({"length_mm":v[0],"wall_mm":v[1],"setback_mm":v[2],"radial_gap_mm":v[3]})
                    .to_string(),
            );
        }
    };
    view! { <section aria-labelledby="host-sleeve-title">
      <h2 id="host-sleeve-title">"Manicotto superiore del piantone"</h2>
      <p>"Le modifiche vengono applicate al progetto aperto."</p>
      <p id="host-sleeve-error" role="alert" tabindex="-1" hidden=move || p.error.get().is_empty()>{move || p.error.get()}</p>
      <p id="host-sleeve-status" role="status">{move || p.status.get()}</p>
      <form id="host-sleeve-form" on:submit=apply>
        <fieldset disabled=move || !p.ready.get() || p.busy.get()>
          <div class="sleeve-grid">
            <label>"Lunghezza del manicotto (mm)"<input name="length_mm" type="number" min="5" max="300" step="any" required=true prop:value=move || p.length.get() on:input:target=move |e|p.length.set(e.target().value())/></label>
            <label>"Parete radiale (mm)"<input name="wall_mm" type="number" min="0.2" max="10" step="any" required=true prop:value=move || p.wall.get() on:input:target=move |e|p.wall.set(e.target().value())/></label>
          </div>
          <details><summary>"Posizione e gioco"</summary><div class="sleeve-grid">
            <label>"Distanza dalla sommità (mm)"<input name="setback_mm" type="number" min="0" max="300" step="any" required=true prop:value=move || p.setback.get() on:input:target=move |e|p.setback.set(e.target().value())/></label>
            <label>"Gioco radiale (mm)"<input name="radial_gap_mm" type="number" min="0" max="5" step="any" required=true prop:value=move || p.gap.get() on:input:target=move |e|p.gap.set(e.target().value())/></label>
          </div></details>
        </fieldset>
        <div class="actions">
          <button id="host-sleeve-remove" type="button" hidden=move || !p.present.get() disabled=move || !p.ready.get() || p.busy.get() on:click=move |_|host_submit("null")>"Rimuovi manicotto"</button>
          <button class="primary" type="submit" disabled=move || !p.ready.get() || p.busy.get()>"Applica manicotto"</button>
        </div>
      </form>
    </section> }
}

#[wasm_bindgen]
pub fn host_mount(element: HtmlElement) -> Result<(), JsValue> {
    if UNMOUNT.with(|v| v.borrow().is_some()) {
        return Err(JsValue::from_str("already mounted"));
    }
    let handle = leptos::mount::mount_to(element, || view! {<HostSleeve/>});
    UNMOUNT.with(|v| *v.borrow_mut() = Some(Box::new(move || drop(handle))));
    Ok(())
}

#[wasm_bindgen]
pub fn host_sync(raw: &str, busy: bool) -> Result<(), JsValue> {
    let snapshot: Value =
        serde_json::from_str(raw).map_err(|_| JsValue::from_str("invalid snapshot"))?;
    let revision = snapshot["revision"]
        .as_str()
        .ok_or(JsValue::from_str("missing revision"))?;
    let ready = snapshot["ready"]
        .as_bool()
        .ok_or(JsValue::from_str("missing readiness"))?;
    PANEL.with(|v| {
        if let Some(p) = *v.borrow() {
            if p.revision.get_untracked() != revision {
                let settings = &snapshot["value"];
                for (key, signal, default) in [
                    ("length_mm", p.length, 60.),
                    ("wall_mm", p.wall, 1.5),
                    ("setback_mm", p.setback, 0.),
                    ("radial_gap_mm", p.gap, 0.),
                ] {
                    signal.set(settings[key].as_f64().unwrap_or(default).to_string());
                }
                p.present.set(!settings.is_null());
                p.error.set(String::new());
                p.status.set(String::new());
                p.revision.set(revision.to_string());
            }
            p.ready.set(ready);
            p.busy.set(busy);
        }
    });
    Ok(())
}
#[wasm_bindgen]
pub fn host_error(message: &str) {
    PANEL.with(|v| {
        if let Some(p) = *v.borrow() {
            p.error.set(message.to_string());
            p.status.set(String::new());
        }
    });
}
#[wasm_bindgen]
pub fn host_accepted() {
    PANEL.with(|v| {
        if let Some(p) = *v.borrow() {
            p.error.set(String::new());
            p.status.set("Manicotto aggiornato.".into());
        }
    });
}
#[wasm_bindgen]
pub fn host_unmount() {
    PANEL.with(|v| *v.borrow_mut() = None);
    UNMOUNT.with(|v| {
        v.borrow_mut().take();
    });
}
