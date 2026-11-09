//! Opt-in upper seat-tube sleeve panel. It shares Studio's Worker operation,
//! but does not edit the project open in the main Studio tab.
use leptos::prelude::*;
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[wasm_bindgen(raw_module = "/pilot-bridge.js")]
extern "C" {
    #[wasm_bindgen(catch, js_name = boot)]
    async fn boot() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = updateSleeve)]
    async fn update_sleeve(document: String, sleeve: String) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = showSleeveDialog)]
    fn show_dialog();
    #[wasm_bindgen(js_name = closeSleeveDialog)]
    fn close_dialog();
    #[wasm_bindgen(js_name = focusSleeveEntry)]
    fn focus_entry();
    #[wasm_bindgen(js_name = revealSleeveError)]
    fn reveal_error();
    #[wasm_bindgen(js_name = installSleeveValidity)]
    pub fn install_validity();
    #[wasm_bindgen(js_name = sleeveError)]
    fn sleeve_error(error: JsValue) -> String;
    #[wasm_bindgen(js_name = sleeveSummary)]
    fn sleeve_summary(raw: &str) -> String;
}

fn apply_result(
    raw: JsValue,
    document: RwSignal<String>,
    svg: RwSignal<String>,
    active: RwSignal<Option<Value>>,
    summary: RwSignal<String>,
) -> Result<(), JsValue> {
    let raw = raw.as_string().ok_or(JsValue::NULL)?;
    let value: Value = serde_json::from_str(&raw).map_err(|_| JsValue::NULL)?;
    let next = value.get("document").ok_or(JsValue::NULL)?;
    let drawing = value
        .get("svg")
        .and_then(Value::as_str)
        .ok_or(JsValue::NULL)?;
    active.set(
        next.pointer("/geometry/seat_sleeve")
            .filter(|v| !v.is_null())
            .cloned(),
    );
    summary.set(sleeve_summary(&raw));
    document.set(serde_json::to_string(next).map_err(|_| JsValue::NULL)?);
    svg.set(drawing.into());
    Ok(())
}

#[derive(Clone, Copy)]
struct PanelState {
    document: RwSignal<String>,
    svg: RwSignal<String>,
    active: RwSignal<Option<Value>>,
    summary: RwSignal<String>,
    busy: RwSignal<bool>,
    error: RwSignal<String>,
    status: RwSignal<String>,
}

fn commit(value: String, state: PanelState) {
    if state.busy.get_untracked() || state.document.get_untracked().is_empty() {
        return;
    }
    let previous = state.document.get_untracked();
    state.busy.set(true);
    state.error.set(String::new());
    spawn_local(async move {
        match update_sleeve(previous, value)
            .await
            .and_then(|v| apply_result(v, state.document, state.svg, state.active, state.summary))
        {
            Ok(()) => {
                close_dialog();
                state
                    .status
                    .set("Manicotto del piantone aggiornato.".into());
            }
            Err(e) => {
                state.error.set(sleeve_error(e));
                reveal_error();
            }
        }
        state.busy.set(false);
    });
}

#[component]
pub fn SleeveApp() -> impl IntoView {
    let document = RwSignal::new(String::new());
    let svg = RwSignal::new(String::new());
    let active = RwSignal::new(None::<Value>);
    let summary = RwSignal::new(String::new());
    let busy = RwSignal::new(true);
    let error = RwSignal::new(String::new());
    let status = RwSignal::new("Avvio del motore locale…".to_string());
    let length = RwSignal::new("60".to_string());
    let wall = RwSignal::new("1.5".to_string());
    let setback = RwSignal::new("0".to_string());
    let gap = RwSignal::new("0".to_string());
    let state = PanelState {
        document,
        svg,
        active,
        summary,
        busy,
        error,
        status,
    };
    spawn_local(async move {
        match boot()
            .await
            .and_then(|v| apply_result(v, document, svg, active, summary))
        {
            Ok(()) => status.set("Disegno pronto.".into()),
            Err(_) => status.set("Motore non disponibile. Ricarica la pagina e riprova.".into()),
        }
        busy.set(false);
    });
    let open = move |_| {
        let value = active.get_untracked();
        for (key, signal, default) in [
            ("length_mm", length, 60.),
            ("wall_mm", wall, 1.5),
            ("setback_mm", setback, 0.),
            ("radial_gap_mm", gap, 0.),
        ] {
            signal.set(
                value
                    .as_ref()
                    .and_then(|v| v[key].as_f64())
                    .unwrap_or(default)
                    .to_string(),
            );
        }
        error.set(String::new());
        show_dialog();
    };
    let submit = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let parsed = [
            length.get_untracked(),
            wall.get_untracked(),
            setback.get_untracked(),
            gap.get_untracked(),
        ]
        .into_iter()
        .map(|v| v.parse::<f64>())
        .collect::<Result<Vec<_>, _>>();
        if let Ok(values) = parsed {
            let value = json!({"length_mm":values[0],"wall_mm":values[1],"setback_mm":values[2],"radial_gap_mm":values[3]});
            commit(value.to_string(), state);
        }
    };
    let remove = move |_| commit("null".into(), state);
    view! {
      <main>
        <h1>"Studio sperimentale · manicotto superiore"</h1>
        <p>"Prova locale indipendente: il progetto dello Studio principale non viene modificato."</p>
        <details id="seat-sleeve-entry"><summary>"Manicotto del piantone"</summary>
          <p id="seat-sleeve-summary" hidden=move || active.get().is_none()>{move || summary.get()}</p>
          <button id="seat-sleeve-edit" type="button" on:click=open disabled=move || busy.get() || document.get().is_empty()>
            {move || if active.get().is_some() {"Modifica manicotto superiore"} else {"Aggiungi manicotto superiore"}}
          </button>
        </details>
        <p id="status" role="status" aria-live="polite">{move || status.get()}</p>
        <section aria-label="Disegno laterale" id="drawing" inner_html=move || svg.get()></section>
        <dialog id="seat-sleeve-dialog" aria-labelledby="seat-sleeve-title" aria-describedby="seat-sleeve-help"
          on:close=move |_| focus_entry() on:cancel=move |event:leptos::ev::Event| {if busy.get_untracked(){event.prevent_default();}}>
          <form id="seat-sleeve-form" on:submit=submit>
            <h2 id="seat-sleeve-title">"Manicotto superiore del piantone"</h2>
            <p id="seat-sleeve-help">"Rinforzo esterno sul tratto diritto superiore. Il foro segue il diametro del piantone tondo."</p>
            <p id="seat-sleeve-error" role="alert" tabindex="-1" hidden=move || error.get().is_empty()>{move || error.get()}</p>
            <fieldset disabled=move || busy.get()>
              <div class="sleeve-grid">
                <label>"Lunghezza del manicotto (mm)"<input name="length_mm" type="number" min="5" max="300" step="any" required=true autofocus=true prop:value=move || length.get() on:input:target=move |e| length.set(e.target().value())/></label>
                <label>"Parete radiale (mm)"<input name="wall_mm" type="number" min="0.2" max="10" step="any" required=true prop:value=move || wall.get() on:input:target=move |e| wall.set(e.target().value())/></label>
              </div>
              <details id="seat-sleeve-advanced"><summary>"Posizione e gioco"</summary><div class="sleeve-grid">
                <label>"Distanza dalla sommità (mm)"<input name="setback_mm" type="number" min="0" max="300" step="any" required=true prop:value=move || setback.get() on:input:target=move |e| setback.set(e.target().value())/></label>
                <label>"Gioco radiale (mm)"<input name="radial_gap_mm" type="number" min="0" max="5" step="any" required=true prop:value=move || gap.get() on:input:target=move |e| gap.set(e.target().value())/></label>
              </div></details>
            </fieldset>
            <div class="sleeve-actions">
              <button id="seat-sleeve-remove" type="button" on:click=remove hidden=move || active.get().is_none() disabled=move || busy.get()>"Rimuovi manicotto"</button>
              <button id="seat-sleeve-cancel" type="button" on:click=move |_|close_dialog() disabled=move || busy.get()>"Annulla"</button>
              <button id="seat-sleeve-apply" type="submit" disabled=move || busy.get()>"Applica manicotto"</button>
            </div>
          </form>
        </dialog>
      </main>
    }
}
