//! Guard the canonical eight-member mass report until the shared deferred web
//! module and its localized texts are ready. Ordinary preview, the Disegno tree,
//! and shared WASM core dispatch never reach `lazy_member_mass::report` (§10 text 5).
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use bikecraft_core::{joining::Cause, FamilyTubes};
use serde_json::Value;

use super::{
    componenti::deferred::{self, Status},
    lazy_member_mass, Ctx, Draft, Field, Form, Kind,
};
use crate::a11y::Announcements;
use crate::app::BikeCraftApp;
use bikecraft_ui_kit::widgets;
use crate::i18n::Lang;

/// Joint id to what the core says about it.
pub(crate) type JointCauses = BTreeMap<String, Cause>;

type CachedReport = (String, Result<Rc<Value>, String>);

thread_local! {
    static CACHE: RefCell<Option<CachedReport>> = const { RefCell::new(None) };
}

pub(crate) fn status(lang: Lang) -> Status {
    deferred::status_for(lang)
}

pub(crate) fn retry() {
    deferred::retry_module();
}

/// Whether `document` (frame or assembly) has any explicit entry in `member_materials`.
pub(crate) fn has_member_materials(document: &Value) -> bool {
    let geometry = if document.get("assembly_version").is_some() { &document["frame"]["geometry"] } else { &document["geometry"] };
    geometry["member_materials"].as_object().is_some_and(|map| !map.is_empty())
}

/// Localized loading or failure copy about tube weights (never "My parts").
pub(crate) fn waiting_text(lang: Lang, state: Status) -> String {
    let key = if state == Status::Failed { "mass.failed" } else { "mass.loading" };
    lang.t(key).to_owned()
}

/// Gate `compute` behind `state`: returns `None` until [`Status::Ready`],
/// guaranteeing cold loads and failed loads never invoke the report body.
fn gate<T>(state: Status, compute: impl FnOnce() -> T) -> Option<T> {
    (state == Status::Ready).then(compute)
}

#[inline(never)]
pub(crate) fn report(app: &BikeCraftApp) -> Option<Result<Rc<Value>, String>> {
    gate(status(app.lang()), || cached(app))
}

#[inline(never)]
fn cached(app: &BikeCraftApp) -> Result<Rc<Value>, String> {
    let revision = app.doc().history.revision();
    CACHE.with_borrow_mut(|slot| {
        if let Some((rev, out)) = slot.as_ref() {
            if rev == revision {
                return out.clone();
            }
        }
        let out = lazy_member_mass::report(app, &app.doc().document).map(Rc::new);
        *slot = Some((revision.to_owned(), out.clone()));
        out
    })
}

/// Wait for the weight words only: the panel keeps its rows, with one Retry, and
/// shows the returned line once, where the words would be.
fn waiting(c: &Ctx, form: &mut Form) -> String {
    match form.field("parts.retry") {
        Some(_) => hold(c.lang).map(|(_, line)| line),
        None => hold_part(c.lang, form),
    }
    .unwrap_or_default()
}

/// Populate the workshop cut-list detail mass row and conflict warning once ready.
#[inline(never)]
pub(crate) fn workshop_mass(ctx: &Ctx, role: &str, form: &mut Form) {
    match report(ctx.app) {
        Some(Ok(rep)) => lazy_member_mass::fill_workshop_mass(ctx, role, &rep, form),
        Some(Err(err)) => form.notes.push(err),
        None => {
            let line = waiting(ctx, form);
            form.notes.push(line);
        }
    }
}

/// The material drawing's width and height, and the top and height of each of its
/// views: side, seat stays, chain stays. The phone shows one view at a time.
pub(crate) const DRAWING: [f64; 2] = [270.0, 340.0];
pub(crate) const VIEWS: [[f64; 2]; 3] = [[0.0, 144.0], [144.0, 100.0], [244.0, 96.0]];

/// Populate the section inspector mass row and conflict warning once ready.
#[inline(never)]
pub(crate) fn inspector_mass(c: &Ctx, role: &str, estimate: &mut String, conflict_note: &mut Option<String>, form: &mut Form) {
    match report(c.app) {
        Some(Ok(rep)) => lazy_member_mass::fill_inspector_mass(c, role, &rep, estimate, conflict_note),
        Some(Err(err)) => *estimate = err,
        None => *estimate = waiting(c, form),
    }
}

/// The language the Materiale rows of the open panel are written in: the app's,
/// or, while either of its two files is away or did not come, the one they were
/// last shown in. The module and a loaded language stay loaded, so rows once
/// shown never leave.
fn rows_lang(app: &BikeCraftApp) -> Option<Lang> {
    let id = egui::Id::NULL.with(("material-rows", app.panel()?.opened));
    // The parts file does not bring the base texts; a key of the base table says
    // whether that one is in.
    if status(app.lang()) == Status::Ready && app.lang().has("tube.authored.materialNone") {
        app.ctx.data_mut(|d| d.insert_temp(id, app.lang()));
    }
    app.ctx.data(|d| d.get_temp(id))
}

/// The Materiale panel's rows for the tubes of `member_materials`, and the wait
/// for the texts under them, or in their place before they were ever shown.
#[inline(never)]
pub(crate) fn panel_rows(c: &Ctx, form: &mut Form) {
    let shown = rows_lang(c.app);
    if let Some(lang) = shown {
        match cached(c.app) {
            // One language for a whole row: its label, choices and words.
            Ok(rep) => lazy_member_mass::rows::panel(&Ctx { lang, ..*c }, &rep, form),
            Err(err) => form.notes.push(err),
        }
    }
    let mut line = hold_part(c.lang, form);
    if line.is_none() && shown != Some(c.lang) {
        // The parts file is in and the base one is not: still waiting.
        let base = waiting_text(c.lang, Status::Loading);
        form.deferred = Some((false, base.clone()));
        form.partial = true;
        line = Some(base);
    }
    form.notes.extend(line);
}

/// A button of those rows, or the panel's Retry.
#[inline(never)]
pub(crate) fn panel_action(app: &mut BikeCraftApp, key: &str) {
    if key == "parts.retry" {
        retry();
    } else if rows_lang(app).is_some() {
        lazy_member_mass::rows::action(app, key);
    }
}

/// The `member_materials` an Apply of those rows adds to the project edit: the
/// whole map, or nothing when no row changed.
#[inline(never)]
pub(crate) fn panel_edit(d: &Draft) -> Option<Value> {
    rows_lang(d.app).and_then(|_| lazy_member_mass::rows::edit(d))
}

/// Say what a weight counts, for a tube outside the report: raw catalogue
/// stock, or a fitted tube with its end cuts off. The words join the number
/// once the deferred texts are here; until then the view says it is waiting.
#[inline(never)]
pub(crate) fn scope(c: &Ctx, cuts_off: bool, estimate: &mut String, form: &mut Form) {
    if status(c.lang) == Status::Ready {
        lazy_member_mass::with_scope(c.lang, cuts_off, estimate);
    } else {
        let line = waiting(c, form);
        estimate.push_str(&format!(" · {line}"));
    }
}

/// The mass report of another document than the open one (a size of a family).
#[inline(never)]
pub(crate) fn report_of(app: &BikeCraftApp, document: &Value) -> Option<Result<Value, String>> {
    gate(status(app.lang()), || lazy_member_mass::report(app, document))
}

/// What the core says each joint's diagnostics are about. `None` until the
/// module and its texts are here: the joint sheet's notes and fillers are then
/// neither worded nor exported.
#[inline(never)]
pub(crate) fn joint_causes(app: &BikeCraftApp, document: &Value) -> Option<JointCauses> {
    gate(status(app.lang()), || lazy_member_mass::joint_causes(app, document))
}

/// Put a view that stays usable into the shared wait state while the weights
/// are not here (announced, with Retry and the keyboard after a failure), and
/// return the line the view writes beside what waits.
#[inline(never)]
pub(crate) fn hold_part(lang: Lang, form: &mut Form) -> Option<String> {
    let (state, line) = hold(lang)?;
    form.deferred = Some((state == Status::Failed, line.clone()));
    form.partial = true;
    if state == Status::Failed {
        form.push(Field::new("parts.retry", lang.t("parts.retry"), Kind::Button, ""));
    }
    Some(line)
}

/// The loading or failure line about tube weights, while they are not here.
pub(crate) fn hold(lang: Lang) -> Option<(Status, String)> {
    let state = status(lang);
    (state != Status::Ready).then(|| (state, waiting_text(lang, state)))
}

/// One joint's material warnings in the person's words, with its stock
/// conflicts when `conflicts`. Empty until the module and its texts are here:
/// never the core's sentence.
#[inline(never)]
pub(crate) fn joint_warnings(lang: Lang, tubes: &FamilyTubes, joint: &Value, causes: Option<&JointCauses>, conflicts: bool) -> Vec<String> {
    causes.and_then(|causes| gate(status(lang), || lazy_member_mass::joint_warnings(lang, tubes, joint, causes, conflicts))).unwrap_or_default()
}

/// What a chosen material puts in a procurement line.
#[derive(Default)]
pub(crate) struct Chosen {
    pub material: Option<String>,
    pub stock_code: Option<String>,
    pub stock_source: Option<String>,
    pub conflict: Option<String>,
}

#[inline(never)]
pub(crate) fn chosen(lang: Lang, workshop: &Value, document: &Value, id: &str) -> Chosen {
    gate(status(lang), || lazy_member_mass::chosen(lang, workshop, document, id)).unwrap_or_default()
}

/// The Sizes menu's wait under its `zip` button, module here or not. Retry takes
/// the keyboard only when a waiting line on screen turns into a failure; `zip`
/// takes it back.
#[inline(never)]
pub(crate) fn sizes_wait(announcements: &mut Announcements, ui: &mut egui::Ui, lang: Lang, zip: &egui::Response) {
    let id = egui::Id::unique("sizes-held");
    // The frame the line was last drawn, and whether it offered Retry then.
    let last = ui.data(|d| d.get_temp::<(u64, bool)>(id));
    let Some((state, line)) = hold(lang) else {
        ui.data_mut(|d| d.remove_temp::<(u64, bool)>(id));
        if last.is_some_and(|(_, offered)| offered) {
            zip.request_focus();
        }
        return;
    };
    let failed = state == Status::Failed;
    let frame = ui.ctx().cumulative_frame_nr();
    let changed = announcements.deferred(id, failed, &line);
    let waited = last.is_some_and(|(at, _)| at + 1 >= frame);
    ui.data_mut(|d| d.insert_temp(id, (frame, failed || last.is_some_and(|(_, offered)| offered))));
    ui.label(line);
    if failed {
        let button = widgets::button(ui, lang.t("parts.retry"), widgets::Kind::Quiet, true);
        if changed && waited {
            button.request_focus();
        }
        if button.clicked() {
            retry();
        }
    }
}

/// Why a joint's automatic filler was withheld (screen and PDF).
#[inline(never)]
pub(crate) fn filler_reason(lang: Lang, withheld: &str) -> Option<String> {
    gate(status(lang), || lazy_member_mass::filler_reason(lang, withheld))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn door_cold_load_failure_retry_and_ready() {
        let mut called = 0usize;
        // Cold load: Loading never calls the deferred report body.
        assert!(gate(Status::Loading, || {
            called += 1;
            42
        })
        .is_none());
        assert_eq!(called, 0);

        // Failed load: never calls the deferred report body.
        assert!(gate(Status::Failed, || {
            called += 1;
            42
        })
        .is_none());
        assert_eq!(called, 0);

        // Retry stays safe natively and transitions to Ready when the module arrives.
        retry();
        assert_eq!(status(Lang::En), Status::Ready);
        assert_eq!(
            gate(status(Lang::En), || {
                called += 1;
                42
            }),
            Some(42)
        );
        assert_eq!(called, 1);
    }

    #[test]
    fn waiting_text_speaks_about_weights_not_my_parts_in_all_languages() {
        let forbidden = ["My parts", "mie parti", "Meine Teile", "Mis piezas", "Mes pièces", "minhas peças"];
        for lang in Lang::ALL {
            for state in [Status::Loading, Status::Failed] {
                let text = waiting_text(lang, state);
                assert!(!text.is_empty(), "{lang:?} {state:?}");
                for bad in forbidden {
                    assert!(!text.contains(bad), "{lang:?} {state:?} must not mention {bad:?}: {text:?}");
                }
            }
        }
    }

    #[test]
    fn a_held_part_offers_retry_only_after_a_failure() {
        use crate::forms::componenti::deferred::{MODULE, TEXTS};
        MODULE.set(Status::Ready);
        for state in [Status::Loading, Status::Failed] {
            TEXTS.set(state);
            let failed = state == Status::Failed;
            let mut form = Form::default();
            assert_eq!(hold_part(Lang::It, &mut form), Some(waiting_text(Lang::It, state)));
            assert_eq!(form.deferred, Some((failed, waiting_text(Lang::It, state))));
            assert!(form.partial && form.notes.is_empty());
            assert_eq!(form.field("parts.retry").is_some(), failed);
        }
        TEXTS.set(Status::Ready);
    }

    #[test]
    fn conflict_summary_includes_both_alloys_and_unchanged_sku() {
        use super::lazy_member_mass::conflict_summary;
        let conflict = serde_json::json!({
            "chosen": "carbon",
            "stock_alloy": "steel",
            "stock_code": "ZON114V10425",
            "stock_source": "columbus-2023-bent-stays p. 28"
        });
        let en = conflict_summary(Lang::En, &conflict).unwrap();
        assert!(en.contains("Carbon"), "{en}");
        assert!(en.contains("Steel"), "{en}");
        assert!(en.contains("ZON114V10425"), "{en}");

        let it = conflict_summary(Lang::It, &conflict).unwrap();
        assert!(it.contains("Carbonio") && it.contains("Acciaio") && it.contains("ZON114V10425"), "{it}");
        assert!(!it.contains("choice ") && !it.contains(" vs stock "), "{it}");

        let de = conflict_summary(Lang::De, &conflict).unwrap();
        assert!(de.contains("Carbon") && de.contains("Stahl") && de.contains("ZON114V10425"), "{de}");
        assert!(!de.contains("choice ") && !de.contains(" vs stock "), "{de}");
    }
}
