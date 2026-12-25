//! Guard the canonical eight-member mass report until the shared deferred web
//! module and its localized texts are ready. Ordinary preview, the Disegno tree,
//! and shared WASM core dispatch never reach `lazy_member_mass::report` (§10 text 5).
use std::{cell::RefCell, rc::Rc};

use serde_json::Value;

use super::{
    componenti::deferred::{self, Status},
    lazy_member_mass, Ctx, Form,
};
use crate::app::BikeCraftApp;
use crate::i18n::Lang;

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
        let out = lazy_member_mass::report(app).map(Rc::new);
        *slot = Some((revision.to_owned(), out.clone()));
        out
    })
}

fn waiting(c: &Ctx, form: &mut Form) {
    let state = status(c.lang);
    deferred::waiting_form(form, state, waiting_text(c.lang, Status::Loading), waiting_text(c.lang, Status::Failed), c.t("parts.retry"));
}

/// Populate the workshop cut-list detail mass row and conflict warning once ready.
#[inline(never)]
pub(crate) fn workshop_mass(ctx: &Ctx, role: &str, form: &mut Form) {
    match report(ctx.app) {
        Some(Ok(rep)) => lazy_member_mass::fill_workshop_mass(ctx, role, &rep, form),
        Some(Err(err)) => form.notes.push(err),
        None => waiting(ctx, form),
    }
}

/// Populate the section inspector mass row and conflict warning once ready.
#[inline(never)]
pub(crate) fn inspector_mass(
    c: &Ctx,
    role: &str,
    missing: &str,
    estimate: &mut String,
    conflict_note: &mut Option<String>,
    form: &mut Form,
) {
    match report(c.app) {
        Some(Ok(rep)) => lazy_member_mass::fill_inspector_mass(c, role, missing, &rep, estimate, conflict_note),
        Some(Err(err)) => *estimate = err,
        None => waiting(c, form),
    }
}

/// Find a single member row in the report (mapping workshop cut-list IDs for `document`).
#[inline(never)]
pub(crate) fn find_row<'a>(lang: Lang, report: &'a Value, document: &Value, id: &str) -> Option<&'a Value> {
    gate(status(lang), || lazy_member_mass::find_row(report, document, id)).flatten()
}

/// Format a stock-vs-choice conflict showing both localized alloys and the unchanged SKU.
#[inline(never)]
pub(crate) fn conflict_summary(lang: Lang, conflict: &Value) -> Option<String> {
    gate(status(lang), || lazy_member_mass::conflict_summary(lang, conflict)).flatten()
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
    fn conflict_summary_includes_both_alloys_and_unchanged_sku() {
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
