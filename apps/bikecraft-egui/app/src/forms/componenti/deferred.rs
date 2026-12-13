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
use crate::app::BikeCraftApp;
use crate::forms::{Ctx, Field, Form, Kind, Outcome};

/// Where My parts stands; natively always ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_family = "wasm"), allow(dead_code))]
enum Status {
    Ready,
    Loading,
    Failed,
}

/// Whether My parts can run now; on the web the first ask starts the load.
fn status(app: &BikeCraftApp) -> Status {
    #[cfg(target_family = "wasm")]
    return web::status(app.lang());
    #[cfg(not(target_family = "wasm"))]
    {
        let _ = app;
        Status::Ready
    }
}

fn ready(app: &BikeCraftApp) -> bool {
    status(app) == Status::Ready
}

/// The loading note, or the failure with Try again, in place of My parts.
pub fn waiting(c: &Ctx, form: &mut Form) {
    if status(c.app) == Status::Failed {
        form.notes.push(c.t("parts.failed"));
        form.push(Field::new("parts.retry", c.t("parts.retry"), Kind::Button, ""));
    } else {
        form.notes.push(c.t("parts.loading"));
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
/// panel; [`frame`] presses its button again until it is.
fn park(app: &mut BikeCraftApp, key: &str, outcome: Outcome) -> Outcome {
    match outcome {
        Err(e) if e == my_parts::WAIT => {
            if let Some(p) = app.panel_mut() {
                p.sel.insert(PENDING.into(), key.into());
            }
            Ok(None)
        }
        other => other,
    }
}

/// Whether a change waits for the library's lock (or for My parts to load):
/// the panel stays open until it has run.
pub fn parked(app: &BikeCraftApp) -> bool {
    app.panel().is_some_and(|p| p.sel.contains_key(PENDING))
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

/// Whether the open My parts editor holds unsaved work. Its working copy is
/// in the panel's selectors, so this needs nothing of the second module.
pub fn dirty(app: &BikeCraftApp) -> bool {
    let Some(p) = app.panel().filter(|p| p.cmd == "from_catalog") else { return false };
    let Some(edit) = p.sel.get("mine.edit").and_then(|text| serde_json::from_str::<Value>(text).ok()) else { return false };
    edit["dirty"] == true || app.panel_pending()
}

/// The panel selector of an action asked for before My parts was here.
const PENDING: &str = "parts.pending";

/// Once per frame: keeps the context to redraw with when a load finishes,
/// then presses the button that waited for it or for the library's lock,
/// through its own panel, as a click would.
#[inline(never)]
pub fn frame(app: &mut BikeCraftApp, ctx: &egui::Context) {
    #[cfg(target_family = "wasm")]
    web::keep(ctx);
    let Some((cmd, key)) = app.panel().and_then(|p| Some((p.cmd, p.sel.get(PENDING)?.clone()))) else { return };
    // A lock is granted between frames: look again soon.
    ctx.request_repaint_after(std::time::Duration::from_millis(50));
    if !ready(app) {
        return;
    }
    if let Some(p) = app.panel_mut() {
        p.sel.remove(PENDING);
    }
    app.run_action(cmd, &key);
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
export function parts_warn(text) {
  console.warn('My parts:', text);
}
"#)]
    extern "C" {
        fn parts_split(exports: &JsValue) -> bool;
        fn parts_load(exports: &JsValue) -> js_sys::Promise;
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

    fn repaint() {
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

    /// Try again after a failure: the next [`status`] starts the loads anew.
    pub fn retry() {
        if MODULE.get() == Load::Failed {
            MODULE.set(Load::Idle);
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
