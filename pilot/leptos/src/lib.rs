mod host_component;
mod sleeve;
use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[wasm_bindgen(raw_module = "/pilot-bridge.js")]
extern "C" {
    #[wasm_bindgen(catch, js_name = boot)]
    async fn boot() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = update)]
    async fn update(document: String, reach: f64) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = redraw)]
    async fn redraw(document: String) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = isSleevePage)]
    fn is_sleeve_page() -> bool;
    #[wasm_bindgen(js_name = isHostPage)]
    fn is_host_page() -> bool;
}

fn apply_result(
    value: JsValue,
    document: RwSignal<String>,
    svg: RwSignal<String>,
    reach: RwSignal<String>,
) -> Result<(), ()> {
    let json = value.as_string().ok_or(())?;
    let value: Value = serde_json::from_str(&json).map_err(|_| ())?;
    let next_document = value.get("document").ok_or(())?;
    let next_svg = value.get("svg").and_then(Value::as_str).ok_or(())?;
    let next_reach = value
        .pointer("/controls/reach")
        .and_then(Value::as_f64)
        .ok_or(())?;
    document.set(serde_json::to_string(next_document).map_err(|_| ())?);
    svg.set(next_svg.to_owned());
    reach.set(format!("{next_reach}"));
    Ok(())
}

#[component]
fn App() -> impl IntoView {
    let document = RwSignal::new(String::new());
    let svg = RwSignal::new(String::new());
    let reach = RwSignal::new(String::new());
    let history = RwSignal::new(Vec::<String>::new());
    let pending = RwSignal::new(true);
    let status = RwSignal::new("Avvio del motore locale…".to_string());
    spawn_local(async move {
        match boot()
            .await
            .and_then(|v| apply_result(v, document, svg, reach).map_err(|_| JsValue::NULL))
        {
            Ok(()) => status.set("Disegno pronto.".into()),
            Err(_) => status.set("Motore non disponibile. Ricarica la pagina e riprova.".into()),
        }
        pending.set(false);
    });
    let submit = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let Ok(value) = reach.get_untracked().parse::<f64>() else {
            return;
        };
        if !value.is_finite() || value <= 100. || value >= 700. {
            status.set("Inserisci un reach tra 100 e 700 mm, estremi esclusi.".into());
            return;
        }
        let previous = document.get_untracked();
        if previous.is_empty() || pending.get_untracked() {
            return;
        }
        pending.set(true);
        status.set("Aggiornamento del disegno…".into());
        spawn_local(async move {
            match update(previous.clone(), value)
                .await
                .and_then(|v| apply_result(v, document, svg, reach).map_err(|_| JsValue::NULL))
            {
                Ok(()) => {
                    history.update(|items| {
                        if items.len() == 50 {
                            items.remove(0);
                        }
                        items.push(previous);
                    });
                    status.set("Disegno aggiornato.".into());
                }
                Err(_) => {
                    status.set("Quota non applicabile. Controlla il valore e riprova.".into())
                }
            }
            pending.set(false);
        });
    };
    let undo = move |_| {
        let Some(previous) = history.get_untracked().last().cloned() else {
            return;
        };
        if pending.get_untracked() {
            return;
        }
        pending.set(true);
        status.set("Ripristino del disegno…".into());
        spawn_local(async move {
            match redraw(previous)
                .await
                .and_then(|v| apply_result(v, document, svg, reach).map_err(|_| JsValue::NULL))
            {
                Ok(()) => {
                    history.update(|items| {
                        items.pop();
                    });
                    status.set("Ultima modifica annullata.".into());
                }
                Err(_) => status.set("Ripristino non riuscito. Riprova.".into()),
            }
            pending.set(false);
        });
    };
    view! {
        <main>
            <h1>"Studio sperimentale"</h1>
            <p>"Prova locale indipendente: il progetto dello Studio principale non viene modificato."</p>
            <form on:submit=submit aria-busy=move || pending.get().to_string()>
                <label for="reach">"Reach (mm)"</label>
                <input id="reach" type="number" step="any" required=true aria-describedby="reach-help status" prop:value=move || reach.get()
                    on:input:target=move |event| reach.set(event.target().value()) disabled=move || pending.get() || document.get().is_empty()/>
                <button id="apply" type="submit" disabled=move || pending.get() || document.get().is_empty()>"Aggiorna disegno"</button>
                <button id="undo" type="button" on:click=undo disabled=move || pending.get() || history.get().is_empty()>"Annulla"</button>
            </form>
            <p id="reach-help">"Inserisci un valore maggiore di 100 e minore di 700 mm."</p>
            <p id="status" role="status" aria-live="polite">{move || status.get()}</p>
            <section aria-label="Disegno laterale" id="drawing" inner_html=move || svg.get()></section>
        </main>
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    if is_host_page() {
        return;
    }
    if is_sleeve_page() {
        leptos::mount::mount_to_body(|| view! { <sleeve::SleeveApp/> });
        sleeve::install_validity();
    } else {
        leptos::mount::mount_to_body(|| view! { <App/> });
    }
}
