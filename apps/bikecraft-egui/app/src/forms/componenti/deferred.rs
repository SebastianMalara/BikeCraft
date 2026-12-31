//! The door to My parts (#311, study §6.2). Online, `build-web.sh` splits every
//! function whose path holds `my_parts` out of the startup module with
//! wasm-split; that second module and My parts' texts (`i18n/parts.<code>.json`)
//! load on first use. Only the functions here call into [`my_parts`], after
//! [`status`] says both have arrived: the build fails when anything else calls
//! it directly, since a call before the load would stop the app. Natively
//! everything is linked in and My parts is always ready.
//!
//! Keep `my_parts` out of the names here and in their arguments' types: such
//! functions move to the second module too.

use serde_json::Value;

use super::my_parts;
use crate::app::{BikeCraftApp, ParamPanel};
use crate::forms::{Ctx, Field, Form, Kind, Outcome};
use crate::i18n::Lang;

/// Where My parts (or the second module alone) stands; natively always ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_family = "wasm"), allow(dead_code))]
pub(crate) enum Status {
    Ready,
    Loading,
    Failed,
}

/// Whether the second module and the texts in `lang` are here (My parts can run, a panel
/// diagram can be drawn); on the web the first ask starts the load.
pub(crate) fn status_for(lang: Lang) -> Status {
    #[cfg(target_family = "wasm")]
    return web::status(lang);
    #[cfg(not(target_family = "wasm"))]
    {
        #[cfg(not(test))]
        let _ = lang;
        // As on the web: ready when both are here, failed when either one is not coming.
        #[cfg(test)]
        return match (MODULE.get(), if KEPT.get() == Some(lang) { Status::Ready } else { TEXTS.get() }) {
            (Status::Ready, Status::Ready) => Status::Ready,
            (Status::Failed, _) | (_, Status::Failed) => Status::Failed,
            _ => Status::Loading,
        };
        #[cfg(not(test))]
        Status::Ready
    }
}

fn status(app: &BikeCraftApp) -> Status {
    status_for(app.lang())
}

fn ready(app: &BikeCraftApp) -> bool {
    status(app) == Status::Ready
}

/// The second module alone, for the other code that loads with it (the
/// chainstay plan view, `workspace/plan_door.rs`); the first ask starts the load.
pub(crate) fn module_status() -> Status {
    #[cfg(target_family = "wasm")]
    return web::module_status();
    #[cfg(not(target_family = "wasm"))]
    {
        #[cfg(test)]
        return MODULE.get();
        #[cfg(not(test))]
        Status::Ready
    }
}

/// The drivetrain data the configurator reads, a ready state of its own: only what reads
/// it waits for it. Natively built in; on the web the first ask starts the fetch.
pub(crate) fn data_status() -> Status {
    #[cfg(target_family = "wasm")]
    return web::data_status();
    #[cfg(not(target_family = "wasm"))]
    {
        #[cfg(test)]
        return DATA.get();
        #[cfg(not(test))]
        Status::Ready
    }
}

/// Whether the data failed because the server no longer has it (a new release).
pub(crate) fn data_gone() -> bool {
    #[cfg(target_family = "wasm")]
    return web::data_gone();
    #[cfg(not(target_family = "wasm"))]
    {
        #[cfg(test)]
        return GONE.get();
        #[cfg(not(test))]
        false
    }
}

/// The second module and the drivetrain data together: what the configurator needs.
pub(crate) fn drive_status() -> Status {
    match (module_status(), data_status()) {
        (Status::Ready, Status::Ready) => Status::Ready,
        (Status::Failed, _) | (_, Status::Failed) => Status::Failed,
        _ => Status::Loading,
    }
}

/// Whether the configurator can run, without starting a load.
pub(crate) fn drive_here() -> bool {
    #[cfg(target_family = "wasm")]
    return web::module_here() && web::data_here();
    #[cfg(not(target_family = "wasm"))]
    {
        #[cfg(test)]
        return MODULE.get() == Status::Ready && DATA.get() == Status::Ready;
        #[cfg(not(test))]
        true
    }
}

#[cfg(test)]
thread_local! {
    /// A test's stand-in for the drivetrain data on its way, or not coming.
    pub(crate) static DATA: std::cell::Cell<Status> = const { std::cell::Cell::new(Status::Ready) };
    pub(crate) static GONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// A test's stand-in for the second module on its way, or not coming.
    pub(crate) static MODULE: std::cell::Cell<Status> = const { std::cell::Cell::new(Status::Ready) };
    /// The same for the module with its texts, which a panel's drawing waits for.
    pub(crate) static TEXTS: std::cell::Cell<Status> = const { std::cell::Cell::new(Status::Ready) };
    /// A language whose texts arrived before: they stay, whatever [`TEXTS`] says of the others.
    pub(crate) static KEPT: std::cell::Cell<Option<Lang>> = const { std::cell::Cell::new(None) };
    /// A language whose base web file is still on its way.
    pub(crate) static BASE_LATE: std::cell::Cell<Option<Lang>> = const { std::cell::Cell::new(None) };
    pub(crate) static RETRIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Whether the second module is here, without starting its load.
pub(crate) fn module_here() -> bool {
    #[cfg(target_family = "wasm")]
    return web::module_here();
    #[cfg(not(target_family = "wasm"))]
    true
}

/// Try the second module again after a failed load.
pub(crate) fn retry_module() {
    #[cfg(target_family = "wasm")]
    web::retry();
    #[cfg(all(test, not(target_family = "wasm")))]
    RETRIES.set(RETRIES.get() + 1);
}

/// The loading note, or the failure with Try again, in place of My parts.
pub fn waiting(c: &Ctx, form: &mut Form) {
    waiting_form(form, status(c.app), c.t("parts.loading"), c.t("parts.failed"), c.t("parts.retry"));
}

/// Record the shared loading or failure message and its retry action.
pub(crate) fn waiting_form(form: &mut Form, status: Status, loading: String, failed: String, retry: String) {
    let is_failed = status == Status::Failed;
    let message = if is_failed { failed } else { loading };
    form.deferred = Some((is_failed, message.clone()));
    if is_failed {
        form.push(Field::new("parts.retry", retry, Kind::Button, ""));
    } else {
        form.notes.push(message);
    }
}

/// The My parts view of Parts.
#[inline(never)]
pub fn build(c: &Ctx, form: &mut Form) {
    if ready(c.app) {
        my_parts::build(c, form);
    } else {
        waiting(c, form);
    }
}

#[inline(never)]
pub(super) fn shapes(c: &Ctx, form: &mut Form) {
    form.read_only = true;
    if ready(c.app) {
        super::lazy_parts_shapes::library(c, form);
    } else {
        waiting(c, form);
    }
}

#[inline(never)]
pub(super) fn shapes_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if ready(app) {
        super::lazy_parts_shapes::library_action(app, key)
    } else {
        Ok(None)
    }
}

#[inline(never)]
pub(super) fn catalog_details(c: &Ctx, form: &mut Form, snapshot: &Value) {
    if ready(c.app) {
        super::lazy_parts_shapes::catalog_details(c, form, snapshot);
    } else {
        waiting(c, form);
    }
}

#[inline(never)]
pub fn instant_choice(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    if ready(app) {
        return my_parts::instant_choice(app, key, value);
    }
    // The view chips: My parts shows that it is loading. Nothing is typed yet.
    if let Some(p) = app.panel_mut() {
        p.sel.insert(key.into(), value.into());
    }
    Ok(None)
}

#[inline(never)]
pub fn action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == "parts.retry" {
        #[cfg(target_family = "wasm")]
        web::retry();
        return Ok(None);
    }
    if ready(app) {
        let outcome = my_parts::action(app, key);
        return park(app, key, outcome);
    }
    Err(app.lang().t("parts.loading").to_string())
}

/// A change whose lock is not granted yet ([`my_parts::WAIT`]) waits in the
/// panel; [`frame`] presses its button again until it is, with the panel's
/// selection and typed values of this click: the app takes no input in the
/// panel meanwhile ([`freeze`]), and the typed values are kept besides.
fn park(app: &mut BikeCraftApp, key: &str, outcome: Outcome) -> Outcome {
    match outcome {
        Err(e) if e == my_parts::WAIT => {
            let revision = app.doc().history.revision().to_owned();
            if let Some(p) = app.panel_mut() {
                p.sel.insert(PENDING_REVISION.into(), revision);
                p.sel.insert(PENDING.into(), key.into());
                let typed = serde_json::to_string(&p.draft).unwrap_or_default();
                p.sel.insert(TYPED.into(), typed);
            }
            Ok(None)
        }
        other => other,
    }
}

/// Whether a change waits for the library's lock (or for My parts to load):
/// the panel stays open, as it was clicked, until it has run.
pub fn parked(app: &BikeCraftApp) -> bool {
    app.panel().is_some_and(|p| p.sel.contains_key(PENDING))
}

/// A waiting change shows as such: every field off but Try again of a failed
/// load, and why.
pub fn freeze(c: &Ctx, form: &mut Form) {
    if !c.sel.contains_key(PENDING) {
        return;
    }
    for f in &mut form.fields {
        f.enabled = f.key == "parts.retry";
    }
    // Until My parts is here, its loading note says why.
    if ready(c.app) {
        form.notes.insert(0, c.t("parts.waitLock"));
    }
}

/// The footer's word on a waiting change: My parts is loading, or another
/// window holds the library.
pub fn wait_text(app: &BikeCraftApp) -> &'static str {
    if ready(app) {
        "parts.waiting"
    } else {
        "parts.loading"
    }
}

/// Stop waiting: the change does not run, the panel takes input again, and
/// where the user was going meanwhile is dropped.
pub fn stop(app: &mut BikeCraftApp) {
    if let Some(p) = app.panel_mut() {
        p.sel.remove(PENDING);
        p.sel.remove(TYPED);
    }
    app.pending_cmd = None;
    app.pending_reading = None;
    app.pending_action = None;
}

/// The My part a slot uses, as the project names it (`reference` is
/// `user:<id>`, `pin` the `parts_used` key), then Update, Keep or Add once
/// My parts is here. `true` while it is not: the caller shows [`waiting`].
#[inline(never)]
pub fn pinned_block(c: &Ctx, form: &mut Form, slot: &str, reference: &str, revision: Option<u64>, pin: &str) -> bool {
    let Some(id) = reference.strip_prefix("user:") else { return false };
    let rev = revision.unwrap_or(1);
    let line = c.lang.f("parts.pinnedRev", &[("part", id), ("revision", &rev.to_string())]);
    form.info(&format!("mine.pinned.{slot}"), &c.t("parts.inProject"), line);
    if !ready(c.app) {
        return true;
    }
    my_parts::pinned_block(c, form, slot, id, rev, pin);
    false
}

#[inline(never)]
pub fn pinned_action(app: &mut BikeCraftApp, key: &str) -> Option<Outcome> {
    // Update, Keep and Add: `mine.<verb>.<slot>|<argument>`.
    if !key.starts_with("mine.") || !key.contains('|') {
        return None;
    }
    if ready(app) {
        let outcome = my_parts::pinned_action(app, key)?;
        return Some(park(app, key, outcome));
    }
    Some(Err(app.lang().t("parts.loading").to_string()))
}

/// Add your own in the tube picker and the Fork card: Parts → My parts on a
/// new part for `slot`. Until My parts is here the view says it is loading,
/// then opens the new part.
#[inline(never)]
pub fn add_own(app: &mut BikeCraftApp, slot: &str) -> Outcome {
    let asking = app.panel().map(|p| p.cmd);
    app.open_command("from_catalog");
    let here = ready(app);
    if app.panel().is_some_and(|p| p.cmd == "from_catalog") {
        app.form_select("view", "mine".into());
    }
    let revision = app.doc().history.revision().to_owned();
    let Some(p) = app.panel_mut().filter(|p| p.cmd == "from_catalog") else {
        // The panel asks about its typed values first: they stay, and Apply
        // or Discard goes on with Add your own.
        if let (Some(cmd), true) = (asking, app.pending_cmd.is_some()) {
            app.pending_action = Some((cmd, format!("mine.own.{slot}")));
        }
        return Ok(None);
    };
    let fork = slot == "fork";
    for (key, value) in [
        ("view", "mine"),
        ("mine.new_kind", if fork { "fork" } else { "tube" }),
        ("mine.route", if fork { "mounted" } else { "measured" }),
        ("mine.slot", slot),
    ] {
        p.sel.insert(key.into(), value.into());
    }
    // Until My parts is here the start waits in the panel; [`frame`] runs it.
    if !here {
        p.sel.insert(PENDING.into(), "mine.start".into());
        p.sel.insert(PENDING_REVISION.into(), revision);
    }
    let result = if here { my_parts::action(app, "mine.start") } else { Ok(None) };
    app.reset_draft();
    result
}

/// The tube picker's My tubes, `(mine:<id>, label)`; `None` until My parts is here.
#[inline(never)]
pub fn my_tubes(c: &Ctx) -> Option<Vec<(String, String)>> {
    ready(c.app).then(|| my_parts::my_tubes(c))
}

/// A ready part of the library by id, for Apply in the tube picker.
#[inline(never)]
pub fn ready_part(app: &BikeCraftApp, id: &str) -> Option<Value> {
    if ready(app) {
        my_parts::ready(app, id)
    } else {
        None
    }
}

/// The My parts editor's working copy, when `p` is My parts with a part
/// open. It is in the panel's selectors, so this needs nothing of the second
/// module.
fn editing(p: &ParamPanel) -> Option<Value> {
    p.sel.get("mine.edit").filter(|_| p.cmd == "from_catalog").and_then(|text| serde_json::from_str(text).ok())
}

/// Whether the open My parts editor holds unsaved work.
pub fn dirty(app: &BikeCraftApp) -> bool {
    app.panel().is_some_and(has_unsaved_edit)
}

/// Whether panel `p`, in any tab, holds My parts work that closing its tab
/// would lose: a change waiting for the lock, or the editor's unsaved values,
/// typed ones included.
pub fn unsaved(p: &ParamPanel) -> bool {
    p.sel.contains_key(PENDING) || has_unsaved_edit(p)
}

fn has_unsaved_edit(p: &ParamPanel) -> bool {
    editing(p).is_some_and(|edit| {
        edit["dirty"] == true
            || p.sel.get("view").is_some_and(|v| v == "mine") && p.draft.iter().zip(&p.draft_base).any(|(d, base)| d.trim() != base.trim())
    })
}

/// The panel selector of an action asked for before My parts was here, or
/// waiting for the library's lock; and the typed values it runs with.
const PENDING: &str = "parts.pending";
const TYPED: &str = "parts.typed";
const PENDING_REVISION: &str = "parts.pendingRevision";

/// Once per frame: keeps the context to redraw with when a load finishes,
/// then presses the button that waited for it or for the library's lock,
/// through its own panel, as a click would.
#[inline(never)]
pub fn frame(app: &mut BikeCraftApp, ctx: &egui::Context) {
    #[cfg(target_family = "wasm")]
    web::keep(ctx);
    let Some((cmd, key)) = app.panel().and_then(|p| Some((p.cmd, p.sel.get(PENDING)?.clone()))) else { return };
    if app.panel().and_then(|p| p.sel.get(PENDING_REVISION)).is_some_and(|revision| revision != app.doc().history.revision()) {
        let panel = app.panel_mut().unwrap();
        for key in [PENDING, TYPED, PENDING_REVISION] {
            panel.sel.remove(key);
        }
        return;
    }
    // A lock is granted between frames: look again soon.
    ctx.request_repaint_after(std::time::Duration::from_millis(50));
    // A drag rebuilds the document from its start on every move: the change
    // waits until it ends, or it would be dropped with the drag.
    if !ready(app) || app.drag.is_some() {
        return;
    }
    if let Some(p) = app.panel_mut() {
        p.sel.remove(PENDING);
        p.sel.remove(PENDING_REVISION);
        if let Some(typed) = p.sel.remove(TYPED).and_then(|t| serde_json::from_str(&t).ok()) {
            p.draft = typed;
        }
        p.error = None;
    }
    app.run_action(cmd, &key);
    if !parked(app) {
        app.after_wait();
    }
}

#[cfg(target_family = "wasm")]
mod web {
    use std::cell::{Cell, RefCell};

    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::JsFuture;

    use super::Status;
    use crate::i18n::{self, Lang};

    // wasm-bindgen writes this as `snippets/<crate>/inline<n>.js` next to the glue,
    // so `../../` is the glue's folder, where `build-web.sh` puts `parts/`, also
    // in the staging's fingerprinted folder; it also writes the module's hash into
    // the file name below. wasm-split exports what the second module needs under
    // `%` names; without them the build was not split.
    #[wasm_bindgen(inline_js = r#"
const base = new URL('../../', import.meta.url);
export function parts_split(exports) {
  return Object.keys(exports).some(k => k.startsWith('%'));
}
export async function parts_load(exports) {
  const url = new URL('parts/bikecraft_parts_bg.wasm', base);
  try {
    const r = await fetch(url);
    if (!r.ok) throw new Error(url + ': HTTP ' + r.status);
    await WebAssembly.instantiate(await r.arrayBuffer(), { primary: exports });
    performance.mark('bikecraft-parts-module');
  } catch (e) {
    console.warn('My parts:', e);
    throw e;
  }
}
// The drivetrain configurator's data; build-web.sh writes its name and digest here.
// After a failure `again` goes past the browser's cache, which may hold the bad answer.
export async function data_load(again) {
  const url = new URL('parts/drive_config_v1.json', base);
  // build-web.sh writes the data's digest here; without a well-formed one the
  // browser would fetch the body unverified, so fail before any request.
  const integrity = 'sha256-DRIVE_DATA_DIGEST';
  if (!/^sha256-[A-Za-z0-9+/]{43}=$/.test(integrity)) throw new Error('drivetrain data: missing or malformed digest');
  try {
    const r = await fetch(url, { integrity, cache: again ? 'reload' : 'default' });
    if (!r.ok) throw new Error(url + ': HTTP ' + r.status);
    return await r.text();
  } catch (e) {
    // The digest is checked on a 404 page too, which hides its status: ask for that alone.
    const now = await fetch(url, { method: 'HEAD', cache: 'no-store' }).catch(() => null);
    throw now?.status === 404 ? 'gone' : e;
  }
}
export function parts_warn(text) {
  console.warn('My parts:', text);
}
"#)]
    extern "C" {
        fn parts_split(exports: &JsValue) -> bool;
        fn parts_load(exports: &JsValue) -> js_sys::Promise;
        fn data_load(again: bool) -> js_sys::Promise;
        fn parts_warn(text: &str);
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Load {
        Idle,
        Loading,
        Ready,
        Failed,
    }

    thread_local! {
        static MODULE: Cell<Load> = const { Cell::new(Load::Idle) };
        static DATA: Cell<Load> = const { Cell::new(Load::Idle) };
        /// The data failed before, and whether the server no longer has it.
        static AGAIN: Cell<bool> = const { Cell::new(false) };
        static GONE: Cell<bool> = const { Cell::new(false) };
        static TEXTS: Cell<[Load; 6]> = const { Cell::new([Load::Idle; 6]) };
        static CTX: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
    }

    pub fn keep(ctx: &egui::Context) {
        CTX.with(|c| {
            if c.borrow().is_none() {
                *c.borrow_mut() = Some(ctx.clone());
            }
        });
    }

    pub(super) fn repaint() {
        CTX.with(|c| {
            if let Some(ctx) = c.borrow().as_ref() {
                ctx.request_repaint();
            }
        });
    }

    fn set_texts(lang: Lang, load: Load) {
        TEXTS.with(|t| {
            let mut all = t.get();
            all[lang.index()] = load;
            t.set(all);
        });
    }

    pub fn status(lang: Lang) -> Status {
        if MODULE.get() == Load::Idle {
            load_module();
        }
        let texts = if i18n::parts_loaded(lang) {
            Load::Ready
        } else {
            if TEXTS.get()[lang.index()] == Load::Idle {
                load_texts(lang);
            }
            TEXTS.get()[lang.index()]
        };
        match (MODULE.get(), texts) {
            (Load::Ready, Load::Ready) => Status::Ready,
            (Load::Failed, _) | (_, Load::Failed) => Status::Failed,
            _ => Status::Loading,
        }
    }

    pub fn module_status() -> Status {
        if MODULE.get() == Load::Idle {
            load_module();
        }
        match MODULE.get() {
            Load::Ready => Status::Ready,
            Load::Failed => Status::Failed,
            _ => Status::Loading,
        }
    }

    pub fn module_here() -> bool {
        MODULE.get() == Load::Ready
    }

    /// Try again after a failure: the next [`status`] starts the loads anew.
    pub fn retry() {
        for load in [&MODULE, &DATA] {
            load.with(|l| {
                if l.get() == Load::Failed {
                    l.set(Load::Idle);
                }
            });
        }
        TEXTS.with(|t| t.set(t.get().map(|l| if l == Load::Failed { Load::Idle } else { l })));
    }

    fn load_module() {
        let exports = wasm_bindgen::exports();
        if !parts_split(&exports) {
            MODULE.set(Load::Ready);
            return;
        }
        MODULE.set(Load::Loading);
        wasm_bindgen_futures::spawn_local(async move {
            let loaded = JsFuture::from(parts_load(&exports)).await;
            MODULE.set(if loaded.is_ok() { Load::Ready } else { Load::Failed });
            repaint();
        });
    }

    pub fn data_status() -> Status {
        if DATA.get() == Load::Idle {
            load_data();
        }
        match DATA.get() {
            Load::Ready => Status::Ready,
            Load::Failed => Status::Failed,
            _ => Status::Loading,
        }
    }

    pub fn data_gone() -> bool {
        DATA.get() == Load::Failed && GONE.get()
    }

    pub fn data_here() -> bool {
        DATA.get() == Load::Ready
    }

    fn load_data() {
        DATA.set(Load::Loading);
        // Each attempt starts with no reason: a stale "gone" must not colour it.
        GONE.set(false);
        wasm_bindgen_futures::spawn_local(async move {
            let loaded = match JsFuture::from(data_load(AGAIN.get())).await {
                Ok(text) => bikecraft_core::drive_config::set_data(&text.as_string().unwrap_or_default()),
                Err(e) => {
                    GONE.set(e.as_string().as_deref() == Some("gone"));
                    Err(format!("{e:?}"))
                }
            };
            if let Err(e) = &loaded {
                parts_warn(e);
            }
            AGAIN.set(loaded.is_err());
            DATA.set(if loaded.is_ok() { Load::Ready } else { Load::Failed });
            repaint();
        });
    }

    fn load_texts(lang: Lang) {
        set_texts(lang, Load::Loading);
        wasm_bindgen_futures::spawn_local(async move {
            let loaded = i18n::fetch_parts(lang).await;
            if let Err(e) = &loaded {
                parts_warn(e);
            }
            set_texts(lang, if loaded.is_ok() { Load::Ready } else { Load::Failed });
            repaint();
        });
    }
}

#[inline(never)]
pub(crate) fn slider(c: &Ctx, form: &mut Form, picker: bool) {
    if ready(c.app) {
        super::my_parts_slider::build(c, form, picker)
    } else {
        waiting(c, form)
    }
}

#[inline(never)]
pub(crate) fn slide_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == "parts.retry" {
        return action(app, key);
    }
    if key == "slide.pick" {
        let asking = app.panel().map(|p| p.cmd);
        app.open_command("from_catalog");
        if app.panel().is_some_and(|p| p.cmd == "from_catalog") {
            app.form_select("view", "catalog".into());
            app.form_select("slot", "rear_dropout".into());
        } else if let Some(cmd) = asking.filter(|_| app.pending_cmd == Some("from_catalog")) {
            app.pending_action = Some((cmd, key.into()));
        }
        return Ok(None);
    }
    if ready(app) {
        super::my_parts_slider::action(app, key)
    } else {
        Err(app.lang().t("parts.loading").into())
    }
}

#[inline(never)]
pub(crate) fn slider_legend(app: &BikeCraftApp) -> Option<String> {
    let pair = &app.doc().document["component_presets"]["rear_dropout"];
    (pair["interfaces"]["motion"] == "horizontal" && ready(app)).then(|| super::my_parts_slider::legend(app.lang(), pair))
}

#[inline(never)]
pub(crate) fn slide_control(ui: &mut egui::Ui, lang: Lang, value: &str) -> Option<f64> {
    if status_for(lang) == Status::Ready {
        super::my_parts_slider::control(ui, lang, value)
    } else {
        None
    }
}

#[cfg(target_family = "wasm")]
pub(super) fn wake_slider() {
    web::repaint()
}
