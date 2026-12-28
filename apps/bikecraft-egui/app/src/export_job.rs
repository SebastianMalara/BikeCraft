//! Files the panels export (U5). An [`Export`] is either ready bytes (SVG, CSV,
//! text the panel already has) or a [`Job`] for the file encoders (PDF, PNG/JPG/BMP,
//! DXF, zip, GIF). Native runs the job at once, as before. The web build does not
//! link the encoders: the first job starts `export-worker.js`, a browser worker
//! that loads the export module (`export/bikecraft_export_bg.wasm`) and the DejaVu
//! faces, and every job goes there as JSON. The bytes come back by transfer and
//! download from the page. While a job runs a small card shows its progress; a
//! second click waits for it, and Cancel stops the worker (the next export starts
//! a fresh one).
//!
//! The sheet display also draws with the full DejaVu faces: [`fonts_ready`] fetches
//! them on the web the first time Disegno draws (the worker reuses the cached files);
//! the page shows a loading line until then.

use bikecraft_sheet_pdf::job::Job;

use crate::app::BikeCraftApp;

/// What the panel runs after its file is saved (a status line).
pub type Then = fn(&mut BikeCraftApp);

pub enum Export {
    /// Bytes the panel already has.
    Ready { name: String, bytes: Vec<u8> },
    /// A file the encoders write.
    Encode { name: String, job: Job },
}

impl Export {
    pub fn ready(name: impl Into<String>, bytes: impl Into<Vec<u8>>) -> Self {
        Self::Ready { name: name.into(), bytes: bytes.into() }
    }

    pub fn encode(name: impl Into<String>, job: Job) -> Self {
        Self::Encode { name: name.into(), job }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Ready { name, .. } | Self::Encode { name, .. } => name,
        }
    }

    /// The file now, on this thread (native, tests).
    pub fn into_bytes(self) -> Result<(String, Vec<u8>), String> {
        match self {
            Self::Ready { name, bytes } => Ok((name, bytes)),
            Self::Encode { name, job } => Ok((name, job.run()?)),
        }
    }
}

/// The words of one key, for [`bikecraft_sheet_pdf::reasons::say`].
pub(crate) fn words(lang: crate::i18n::Lang) -> impl Fn(&str) -> Option<String> {
    move |key| lang.find(key).map(str::to_owned)
}

/// `run.<member>` names a tube as the cut list does.
fn said(lang: crate::i18n::Lang, message: &str) -> Option<String> {
    let member = |id: &str| lang.find(&format!("shop.memberLabels.{id}")).map_or_else(|| id.to_owned(), str::to_owned);
    bikecraft_sheet_pdf::reasons::say(message, &words(lang), &member)
}

/// `message` in the person's words; a sentence not listed stays as it is.
pub(crate) fn reason(lang: crate::i18n::Lang, message: &str) -> String {
    // The model's one sentence for every limit it has: never shown in English,
    // and nothing here to say which limit.
    if message == "Invalid frame specification" {
        return lang.t("core.exportFailed").into();
    }
    // The writers' words come with the other late texts.
    if !lang.has("diagram.reason.glyph") {
        return lang.t("core.exportFailed").into();
    }
    said(lang, message).unwrap_or_else(|| message.to_owned())
}

/// Whether a failure is one whose words [`why`] gives.
#[cfg(any(target_family = "wasm", test))]
fn has_words(error: &str) -> bool {
    bikecraft_sheet_pdf::reasons::say(error, &|_| Some(String::new()), &str::to_owned).is_some()
}

/// What the person can do about an encoder's reason; `None` for any other
/// failure, and until the sentences have arrived.
fn why(lang: crate::i18n::Lang, error: &str) -> Option<String> {
    said(lang, error)
}

/// A failed export of the web worker. Its reason stays as it came until it is written: the
/// sentences for it arrive late, and follow the window's language.
#[cfg(any(target_family = "wasm", test))]
struct Failure {
    name: String,
    error: String,
    said: Option<(crate::i18n::Lang, String)>,
}

#[cfg(any(target_family = "wasm", test))]
impl Failure {
    /// The sentence to put up now, as (the one it replaces, the new one). `None` while
    /// the words for a reason code are on their way, and once it is said in `lang`.
    fn word(&mut self, lang: crate::i18n::Lang) -> Option<(Option<String>, String)> {
        use crate::forms::componenti::deferred;
        let coded = has_words(&self.error);
        let said_in = self.said.as_ref().map(|(said_in, _)| *said_in);
        if said_in == Some(lang) || coded && deferred::status_for(lang) == deferred::Status::Loading {
            return None;
        }
        // The worker's and the browser's own words are not for the person.
        let why = why(lang, &self.error).unwrap_or_else(|| lang.t("core.exportFailed").to_owned());
        let text = format!("{}: {why}", self.name);
        Some((self.said.replace((lang, text.clone())).map(|(_, old)| old), text))
    }
}

/// Whether a late reason has lost its attempt: its panel is closed, or has said
/// something else before the reason could be given.
#[cfg(any(target_family = "wasm", test))]
fn superseded(asked: Option<u64>, open: Option<u64>, said_since: bool, given: bool) -> bool {
    asked.is_some() && (asked != open || !given && said_since)
}

/// Save `export` (the native dialog or a browser download), then run `then`. On
/// the web an encoder job finishes later: errors then go to the panel that asked.
pub fn save(app: &mut BikeCraftApp, export: Export, then: Option<Then>) -> Result<(), String> {
    // Each save is a new attempt: what an earlier one had yet to say is dropped.
    #[cfg(target_family = "wasm")]
    web::new_attempt(app);
    #[cfg(target_family = "wasm")]
    if let Export::Encode { name, job } = export {
        return web::submit(app, name, job, then);
    }
    let file = export.name().to_owned();
    let (name, bytes) = export.into_bytes().map_err(|e| why(app.lang(), &e).map_or_else(|| reason(app.lang(), &e), |why| format!("{file}: {why}")))?;
    crate::io::export_file(&name, &bytes)?;
    app.announcements.status(&app.lang().f("export.worker.done", &[("file", &name)]));
    if let Some(then) = then {
        then(app);
    }
    Ok(())
}

type Results = Vec<(String, Option<Result<Vec<u8>, String>>)>;
thread_local! {
    static RESULTS: std::cell::RefCell<Results> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The jobs started for panels, for a test that proves a look starts none.
#[cfg(test)]
pub(crate) fn keys() -> Vec<String> {
    RESULTS.with_borrow(|r| r.iter().map(|(key, _)| key.clone()).collect())
}

#[cfg(test)]
thread_local! {
    static SUBMITTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many jobs [`computed`] has started on this thread.
#[cfg(test)]
pub(crate) fn submitted() -> usize {
    SUBMITTED.get()
}

/// The bytes of a job a panel shows rather than saves (the #240 cut plan),
/// for the request `key`; `None` while the web worker runs it. Native runs the
/// job at once; the web build sends it to the export worker once per key and
/// repaints when the bytes arrive. The last few keys stay cached.
pub fn computed(key: &str, job: impl FnOnce() -> Job) -> Option<Result<Vec<u8>, String>> {
    if let Some(hit) = RESULTS.with_borrow(|r| r.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())) {
        return hit;
    }
    // A question about a refusal starts no job.
    if crate::forms::ciclista::asking() {
        return None;
    }
    let store = |key: &str, value: Option<Result<Vec<u8>, String>>| {
        RESULTS.with_borrow_mut(|r| {
            r.retain(|(k, _)| k != key);
            r.insert(0, (key.to_owned(), value));
            r.truncate(4);
        });
    };
    #[cfg(test)]
    SUBMITTED.set(SUBMITTED.get() + 1);
    #[cfg(not(target_family = "wasm"))]
    {
        let result = job().run();
        store(key, Some(result.clone()));
        Some(result)
    }
    #[cfg(target_family = "wasm")]
    {
        store(key, None);
        let key = key.to_owned();
        web::compute(job(), move |result| {
            RESULTS.with_borrow_mut(|r| {
                match result {
                    // A cancelled export stopped the worker: ask again next time.
                    Err(e) if e == "cancelled" => r.retain(|(k, _)| *k != key),
                    result => {
                        if let Some(slot) = r.iter_mut().find(|(k, _)| *k == key) {
                            slot.1 = Some(result);
                        }
                    }
                }
            })
        });
        None
    }
}

/// Whether an export job is still running (always false on native).
pub fn busy() -> bool {
    #[cfg(target_family = "wasm")]
    return web::busy();
    #[cfg(not(target_family = "wasm"))]
    false
}

/// Once per frame (app.rs): finished jobs report to their panel, and the progress
/// card draws while one runs. Nothing on native.
pub fn show(app: &mut BikeCraftApp, ui: &mut egui::Ui) {
    #[cfg(target_family = "wasm")]
    {
        web::show(app, ui);
        crate::export_smoke::step(app, ui.ctx());
    }
    #[cfg(not(target_family = "wasm"))]
    let _ = (app, ui);
}

/// Whether the sheet display can draw text: always on native; on the web the
/// first call fetches the faces and repaints `ctx` when they arrive.
pub fn fonts_ready(ctx: &egui::Context) -> bool {
    if bikecraft_sheet_pdf::fonts_ready() {
        return true;
    }
    #[cfg(target_family = "wasm")]
    web::load_fonts(ctx);
    #[cfg(not(target_family = "wasm"))]
    let _ = ctx;
    false
}

#[cfg(target_family = "wasm")]
pub(crate) use web::compute;

#[cfg(target_family = "wasm")]
mod web {
    use std::cell::RefCell;

    use bikecraft_sheet_pdf::job::Job;
    use bikecraft_ui_kit::theme;
    use egui::{Align2, CornerRadius, Stroke};
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::JsFuture;

    use super::Then;
    use crate::app::BikeCraftApp;

    // wasm-bindgen writes this as `snippets/<crate>/inline0.js` next to the glue, so
    // `../../` is the glue's folder: the worker and the faces resolve from there,
    // also when the staging puts the assets in a fingerprinted folder.
    #[wasm_bindgen(inline_js = r#"
const base = new URL('../../', import.meta.url);
let worker = null, stage = '';
const pending = new Map();
let next = 0;
function fail(error) {
  for (const p of pending.values()) p.reject(error);
  pending.clear();
  if (worker) worker.terminate();
  worker = null;
  stage = '';
}
function start() {
  if (worker) return worker;
  const w = new Worker(new URL('export-worker.js', base), { type: 'module' });
  worker = w;
  stage = 'loading';
  w.onmessage = (event) => {
    if (worker !== w) return;
    const m = event.data, p = pending.get(m.id);
    if (m.fatal) { fail(new Error(m.error || 'export worker crashed')); return; }
    if (!p) return;
    if (m.stage) { stage = m.stage; return; }
    pending.delete(m.id);
    if (!pending.size) stage = 'ready';
    if (m.ok) p.resolve(new Uint8Array(m.bytes)); else p.reject(new Error(m.error));
  };
  w.onerror = (event) => {
    if (worker !== w) return;
    event.preventDefault();
    fail(new Error(event.message || 'export worker failed to load'));
  };
  w.onmessageerror = () => {
    if (worker !== w) return;
    fail(new Error('export worker message failed'));
  };
  return w;
}
export async function export_run(job) {
  const w = start(), id = ++next;
  return new Promise((resolve, reject) => {
    pending.set(id, { resolve, reject });
    w.postMessage({ id, job });
  });
}
export function export_stage() { return stage; }
export function export_cancel() { fail(new Error('cancelled')); }
async function bytes(url) {
  const r = await fetch(new URL(url, base));
  if (!r.ok) throw new Error(url + ': HTTP ' + r.status);
  return new Uint8Array(await r.arrayBuffer());
}
export function fetch_fonts() {
  return Promise.all([bytes('fonts/DejaVuSans.ttf'), bytes('fonts/DejaVuSansMono.ttf')]);
}
"#)]
    extern "C" {
        fn export_run(job: &str) -> js_sys::Promise;
        fn export_stage() -> String;
        fn export_cancel();
        fn fetch_fonts() -> js_sys::Promise;
    }

    struct Pending {
        name: String,
        panel: Option<u64>,
        then: Option<Then>,
    }

    #[derive(Default)]
    struct State {
        ctx: Option<egui::Context>,
        pending: Option<Pending>,
        /// The finished job: its panel and outcome (`Err("")` after Cancel).
        finished: Option<(Pending, Result<(), String>)>,
        /// A failure shown on the card when its panel is no longer open.
        error: Option<String>,
        /// The last failure and the panel that asked, for as long as its sentence is up.
        failure: Option<(Option<u64>, super::Failure)>,
        fonts: Fonts,
        finished_at: Option<f64>,
    }

    #[derive(Default, PartialEq)]
    enum Fonts {
        #[default]
        Idle,
        Loading,
        Failed(f64),
    }

    thread_local! {
        static STATE: RefCell<State> = RefCell::default();
    }

    pub fn now() -> f64 {
        web_sys::window().and_then(|w| w.performance()).map_or(0.0, |p| p.now())
    }

    fn message(error: JsValue) -> String {
        error
            .dyn_ref::<js_sys::Error>()
            .map(|e| String::from(e.message()))
            .or_else(|| error.as_string())
            .unwrap_or_else(|| "export failed".into())
    }

    pub fn busy() -> bool {
        STATE.with_borrow(|s| s.pending.is_some())
    }

    /// When the last job finished (`performance.now()`), for the export smoke.
    pub fn finished_at() -> Option<f64> {
        STATE.with_borrow(|s| s.finished_at)
    }

    pub fn new_attempt(app: &mut BikeCraftApp) {
        if busy() {
            return;
        }
        STATE.with_borrow_mut(|s| {
            s.error = None;
            s.failure = None;
        });
        if let Some(p) = app.panel_mut() {
            p.error = None;
        }
        // The same sentence about a new attempt is spoken again.
        app.announcements.retry();
    }

    pub fn submit(app: &mut BikeCraftApp, name: String, job: Job, then: Option<Then>) -> Result<(), String> {
        if busy() {
            return Ok(());
        }
        let panel = app.panel().map(|p| p.opened);
        let json = job.to_json();
        drop(job);
        let ctx = STATE.with_borrow_mut(|s| {
            s.error = None;
            s.failure = None;
            s.pending = Some(Pending { name: name.clone(), panel, then });
            s.ctx.clone()
        });
        app.announcements.status(&app.lang().f("export.worker.encoding", &[("file", &name)]));
        let promise = export_run(&json);
        drop(json);
        wasm_bindgen_futures::spawn_local(async move {
            let outcome = match JsFuture::from(promise).await {
                Ok(bytes) => crate::io::export_file(&name, &js_sys::Uint8Array::new(&bytes).to_vec()),
                Err(error) => {
                    let error = message(error);
                    Err(if error == "cancelled" { String::new() } else { error })
                }
            };
            STATE.with_borrow_mut(|s| {
                s.finished_at = Some(now());
                if let Some(pending) = s.pending.take() {
                    s.finished = Some((pending, outcome));
                }
            });
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
        Ok(())
    }

    /// Run `job` in the worker without the progress card; `done` gets its bytes.
    pub fn compute(job: Job, done: impl FnOnce(Result<Vec<u8>, String>) + 'static) {
        let promise = export_run(&job.to_json());
        drop(job);
        wasm_bindgen_futures::spawn_local(async move {
            done(JsFuture::from(promise).await.map(|b| js_sys::Uint8Array::new(&b).to_vec()).map_err(message));
            if let Some(ctx) = STATE.with_borrow(|s| s.ctx.clone()) {
                ctx.request_repaint();
            }
        });
    }

    pub fn load_fonts(ctx: &egui::Context) {
        let start = STATE.with_borrow_mut(|s| match s.fonts {
            Fonts::Idle => true,
            Fonts::Failed(at) => now() - at > 5000.0,
            Fonts::Loading => false,
        });
        if !start {
            return;
        }
        STATE.with_borrow_mut(|s| s.fonts = Fonts::Loading);
        let ctx = ctx.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let loaded = JsFuture::from(fetch_fonts()).await.map(|faces| {
                let faces = js_sys::Array::from(&faces);
                let face = |i| js_sys::Uint8Array::new(&faces.get(i)).to_vec();
                bikecraft_sheet_pdf::set_fonts(face(0), face(1));
            });
            STATE.with_borrow_mut(|s| s.fonts = if loaded.is_ok() { Fonts::Idle } else { Fonts::Failed(now()) });
            ctx.request_repaint();
        });
    }

    /// Writes the last failure's sentence on its panel, or on the card once the panel
    /// is gone, and rewrites it there when the language changes.
    fn word_failure(app: &mut BikeCraftApp) {
        let Some((asked, mut failure)) = STATE.with_borrow_mut(|s| s.failure.take()) else { return };
        let open = app.panel().map(|p| p.opened);
        let said_since = app.panel().is_some_and(|p| p.error.is_some());
        if super::superseded(asked, open, said_since, failure.said.is_some()) {
            return;
        }
        if let Some((old, text)) = failure.word(app.lang()) {
            let shown = STATE.with_borrow(|s| s.error.clone());
            let on_card = old.is_some() && shown == old;
            if let Some(panel) = app.panel_mut().filter(|p| !on_card && asked == Some(p.opened)) {
                // The panel may say something else by now.
                if old.is_some() && panel.error != old {
                    return;
                }
                panel.error = Some(text.clone());
            } else if old.is_some() && !on_card {
                return;
            } else {
                if !on_card {
                    app.announcements.alert(&text);
                }
                STATE.with_borrow_mut(|s| s.error = Some(text.clone()));
            }
            if let Some(old) = old {
                app.announcements.reworded(&old, &text);
            }
        }
        STATE.with_borrow_mut(|s| s.failure = Some((asked, failure)));
    }

    pub fn show(app: &mut BikeCraftApp, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let finished = STATE.with_borrow_mut(|s| {
            s.ctx.get_or_insert_with(|| ctx.clone());
            s.finished.take()
        });
        if let Some((pending, outcome)) = finished {
            // The form already painted this frame. Refresh its button and any
            // error even when the pointer has not moved since Download.
            ctx.request_repaint();
            match outcome {
                Ok(()) => {
                    app.announcements.status(&app.lang().f("export.worker.done", &[("file", &pending.name)]));
                    if pending.panel == app.panel().map(|p| p.opened) {
                        if let Some(then) = pending.then {
                            then(app);
                        }
                    }
                }
                Err(error) if error.is_empty() => {}
                Err(error) => {
                    let failure = super::Failure { name: pending.name, error, said: None };
                    STATE.with_borrow_mut(|s| s.failure = Some((pending.panel, failure)));
                }
            }
        }
        word_failure(app);
        let (name, error) = STATE.with_borrow(|s| (s.pending.as_ref().map(|p| p.name.clone()), s.error.clone()));
        if name.is_none() && error.is_none() {
            return;
        }
        let lang = app.lang();
        let t = app.tokens;
        let text = match (&name, &error) {
            (Some(name), _) if export_stage() == "loading" => lang.f("export.worker.loading", &[("file", name)]),
            (Some(name), _) => lang.f("export.worker.encoding", &[("file", name)]),
            (None, Some(error)) => error.clone(),
            (None, None) => unreachable!(),
        };
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::NULL.with("export-job"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, egui::vec2(0.0, -96.0))
            .show(&ctx, |ui| {
                egui::Frame::new()
                    .fill(t.panel)
                    .stroke(Stroke::new(1.0, t.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_max_width((screen.width() - 60.0).min(560.0));
                        ui.horizontal_wrapped(|ui| {
                            if name.is_some() {
                                ui.add(egui::Spinner::new().size(16.0).color(t.accent));
                            }
                            let color = if name.is_some() { t.text } else { t.error };
                            ui.label(egui::RichText::new(text).font(theme::font(13.0)).color(color));
                            let close = if name.is_some() { lang.t("export.worker.cancel") } else { lang.t("export.worker.dismiss") };
                            let button = ui.button(close);
                            let button =
                                if let Some(file) = &name { button.accessible_name(format!("{close} — {file}")) } else { button };
                            if button.clicked() {
                                if name.is_some() {
                                    export_cancel();
                                } else {
                                    STATE.with_borrow_mut(|s| s.error = None);
                                }
                            }
                        });
                    });
            });
        if name.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

#[cfg(target_family = "wasm")]
pub use web::{finished_at, now};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;

    /// R19-02: a reason code is not lost while its words are on their way, and its
    /// sentence follows the language.
    /// A worker's late reason belongs to its attempt.
    #[test]
    fn a_late_reason_overtaken_by_a_newer_attempt_is_dropped() {
        assert!(!superseded(Some(1), Some(1), false, false), "still waiting for its words");
        assert!(superseded(Some(1), Some(1), true, false), "a newer refusal is on the panel");
        assert!(superseded(Some(1), Some(2), false, false) && superseded(Some(1), None, false, true), "the panel is closed");
        assert!(!superseded(Some(1), Some(1), true, true), "its own sentence, in another language");
        assert!(!superseded(None, None, false, false), "asked from no panel");
    }

    #[test]
    fn a_coded_failure_waits_for_its_words() {
        use crate::forms::componenti::deferred::{Status, TEXTS};
        let mut failure = Failure { name: "morph.gif".into(), error: "Error: gif_too_large".into(), said: None };
        TEXTS.set(Status::Loading);
        assert_eq!(failure.word(Lang::It), None);
        TEXTS.set(Status::Ready);
        let (old, said) = failure.word(Lang::It).unwrap();
        assert_eq!((old, &said), (None, &format!("morph.gif: {}", Lang::It.t("diagram.export.gifTooLarge"))));
        assert_eq!(failure.word(Lang::It), None);
        TEXTS.set(Status::Loading);
        assert_eq!(failure.word(Lang::De), None);
        TEXTS.set(Status::Ready);
        let german = format!("morph.gif: {}", Lang::De.t("diagram.export.gifTooLarge"));
        assert_eq!(failure.word(Lang::De), Some((Some(said), german)));
        // Words that will not come, and a failure with no code, say the general sentence.
        for (error, words) in [("gif_too_large", Status::Ready), ("boom", Status::Loading)] {
            let mut failure = Failure { name: "a".into(), error: error.into(), said: None };
            TEXTS.set(words);
            assert!(failure.word(Lang::En).is_some(), "{error}");
        }
        TEXTS.set(Status::Ready);
    }

    /// The worker's failure for a letter the PDF face lacks, and a writer's own
    /// sentence, reach the person in their words, not the general one.
    #[test]
    fn a_writers_reason_reaches_a_failed_web_export_in_every_language() {
        use crate::forms::componenti::deferred::{Status, TEXTS};
        let glyph = "Pagina 1. Il font PDF non contiene il carattere U+4E2D. Modifica il testo o esporta la tavola SVG.";
        for lang in Lang::ALL {
            for error in [glyph, "Error: Le tavole superano il limite complessivo del PDF."] {
                let mut failure = Failure { name: "a.pdf".into(), error: error.into(), said: None };
                TEXTS.set(Status::Loading);
                assert_eq!(failure.word(lang), None);
                TEXTS.set(Status::Ready);
                let said = failure.word(lang).unwrap().1;
                let own = reason(lang, error.trim_start_matches("Error: "));
                assert_eq!(said, format!("a.pdf: {own}"), "{}", lang.code());
                assert!(!said.contains(lang.t("core.exportFailed")), "{said}");
                assert_eq!(said.contains("U+4E2D"), error == glyph, "{said}");
                // The page is said too.
                assert_eq!(said.contains(" 1. "), error == glyph, "{said}");
                // Words that never come leave the general sentence.
                let mut failure = Failure { name: "a.pdf".into(), error: error.into(), said: None };
                TEXTS.set(Status::Failed);
                assert_eq!(failure.word(lang).unwrap().1, format!("a.pdf: {}", lang.t("core.exportFailed")));
                TEXTS.set(Status::Ready);
            }
        }
    }

    /// R4-11: the size limits are named, in every language; anything else is not guessed.
    #[test]
    fn an_encoder_limit_is_named_and_other_failures_are_not() {
        let frames = vec!["<svg/>".to_owned(); 49];
        let gif = Export::encode("morph.gif", Job::Gif { frames, options: serde_json::json!({}), background: None });
        let code = gif.into_bytes().unwrap_err();
        for lang in Lang::ALL {
            // Three limits share the code: the sentence names none, so none can be wrong.
            assert!(why(lang, &code).is_some_and(|said| !said.contains(|c: char| c.is_ascii_digit())), "{lang:?} {code}");
            assert_eq!(why(lang, &format!("Error: {code}")), why(lang, &code));
            assert_eq!(why(lang, "SecurityError: blocked"), None);
        }
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="100"/>"#.to_owned();
        let size = bikecraft_sheet_pdf::raster::Size::Width { width_px: 6000 };
        let tall = Export::encode("x.png", Job::Raster { svg, format: bikecraft_sheet_pdf::raster::Format::Png, size, background: None });
        let code = tall.into_bytes().unwrap_err();
        assert!(why(Lang::En, &code).is_some_and(|said| said.contains("20 megapixels")), "{code}");
    }
}
