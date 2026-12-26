//! Guard the canonical eight-member mass report until the shared deferred web
//! module and its localized texts are ready. Ordinary preview, the Disegno tree,
//! and shared WASM core dispatch never reach `lazy_member_mass::report` (§10 text 5).
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use bikecraft_core::joining::Cause;
use serde_json::Value;

use super::{
    componenti::deferred::{self, Status},
    lazy_member_mass, Ctx, Field, Form, Kind,
};
use crate::a11y::Announcements;
use crate::app::BikeCraftApp;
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

fn waiting(c: &Ctx, form: &mut Form) {
    let state = status(c.lang);
    waiting_state(c.lang, state, form, c.t("parts.retry"));
}

fn waiting_state(lang: Lang, state: Status, form: &mut Form, retry: String) {
    let msg = waiting_text(lang, state);
    if state == Status::Failed {
        if form.fields.iter().any(|f| f.key == "parts.retry") {
            form.notes.push(msg);
        } else {
            deferred::waiting_form(form, state, waiting_text(lang, Status::Loading), msg, retry);
        }
    } else if form.deferred.is_none() {
        form.deferred = Some((false, msg));
    }
}

/// Populate the workshop cut-list detail mass row and conflict warning once ready.
#[inline(never)]
pub(crate) fn workshop_mass(ctx: &Ctx, role: &str, form: &mut Form) {
    match report(ctx.app) {
        Some(Ok(rep)) => lazy_member_mass::fill_workshop_mass(ctx, role, &rep, form),
        Some(Err(err)) => form.notes.push(err),
        None => {
            let state = status(ctx.lang);
            if state == Status::Loading && form.deferred.is_none() {
                form.notes.push(waiting_text(ctx.lang, state));
            }
            waiting(ctx, form);
        }
    }
}

/// Populate the section inspector mass row and conflict warning once ready.
#[inline(never)]
pub(crate) fn inspector_mass(c: &Ctx, role: &str, estimate: &mut String, conflict_note: &mut Option<String>, form: &mut Form) {
    match report(c.app) {
        Some(Ok(rep)) => lazy_member_mass::fill_inspector_mass(c, role, &rep, estimate, conflict_note),
        Some(Err(err)) => *estimate = err,
        None => {
            let state = status(c.lang);
            *estimate = waiting_text(c.lang, state);
            waiting(c, form);
        }
    }
}

/// Say what a weight counts, for a tube outside the report: raw catalogue
/// stock, or a fitted tube with its end cuts off. The words join the number
/// once the deferred texts are here; until then the view says it is waiting.
#[inline(never)]
pub(crate) fn scope(c: &Ctx, cuts_off: bool, estimate: &mut String, form: &mut Form) {
    if status(c.lang) == Status::Ready {
        lazy_member_mass::with_scope(c.lang, cuts_off, estimate);
    } else {
        waiting(c, form);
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
pub(crate) fn joint_warnings(lang: Lang, joint: &Value, causes: Option<&JointCauses>, conflicts: bool) -> Vec<String> {
    causes.and_then(|causes| gate(status(lang), || lazy_member_mass::joint_warnings(lang, joint, causes, conflicts))).unwrap_or_default()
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

/// The Sizes menu's wait on the weight texts under its `zip` button. `false`
/// while the module is not here: the menu then shows its own line and Retry.
#[inline(never)]
pub(crate) fn sizes_wait(announcements: &mut Announcements, ui: &mut egui::Ui, lang: Lang, zip: &egui::Response) -> bool {
    gate(deferred::module_status(), || lazy_member_mass::sizes_wait(announcements, ui, lang, hold(lang), zip)).is_some()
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
    fn waiting_state_shows_error_once_on_503_and_clean_loading_without_prefix() {
        let mut f_load = Form::default();
        waiting_state(Lang::It, Status::Loading, &mut f_load, "Riprova".into());
        assert_eq!(f_load.deferred, Some((false, waiting_text(Lang::It, Status::Loading))));
        assert!(f_load.notes.is_empty(), "loading state must not duplicate note: {:?}", f_load.notes);

        let mut f_fail = Form::default();
        waiting_state(Lang::It, Status::Failed, &mut f_fail, "Riprova".into());
        assert_eq!(f_fail.deferred, Some((true, waiting_text(Lang::It, Status::Failed))));
        assert!(f_fail.field("parts.retry").is_some(), "503 must offer Retry");

        // When the diagram already placed `parts.retry`, the tube weights error
        // sentence is still shown in notes without duplicating the Retry button.
        let mut f_shared = Form::default();
        f_shared.push(super::super::Field::new("parts.retry", "Riprova", super::super::Kind::Button, ""));
        waiting_state(Lang::It, Status::Failed, &mut f_shared, "Riprova".into());
        assert_eq!(f_shared.fields.iter().filter(|f| f.key == "parts.retry").count(), 1);
        assert!(f_shared.notes.contains(&waiting_text(Lang::It, Status::Failed)));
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
