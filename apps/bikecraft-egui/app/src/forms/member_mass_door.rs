//! Guard the canonical eight-member mass report until the shared deferred web
//! module is ready. Ordinary preview, the Disegno tree, and shared WASM core
//! dispatch never reach `lazy_member_mass::report` (§10 text 5).
use std::{cell::RefCell, rc::Rc};

use serde_json::Value;

use super::{
    componenti::deferred::{self, Status},
    lazy_member_mass,
};
use crate::app::BikeCraftApp;

type CachedReport = (String, Result<Rc<Value>, String>);

thread_local! {
    static CACHE: RefCell<Option<CachedReport>> = const { RefCell::new(None) };
}

pub(crate) fn status() -> Status {
    deferred::module_status()
}

pub(crate) fn retry() {
    deferred::retry_module();
}

/// Gate `compute` behind `state`: returns `None` until [`Status::Ready`],
/// guaranteeing cold loads and failed loads never invoke the report body.
fn gate<T>(state: Status, compute: impl FnOnce() -> T) -> Option<T> {
    (state == Status::Ready).then(compute)
}

#[inline(never)]
pub(crate) fn report(app: &BikeCraftApp) -> Option<Result<Rc<Value>, String>> {
    gate(status(), || cached(app))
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

/// Find a single member row in the report (mapping workshop cut-list IDs).
pub(crate) fn find_row<'a>(report: &'a Value, id: &str) -> Option<&'a Value> {
    let role = bikecraft_core::member_mass::member_role_id(id);
    report["members"].as_array()?.iter().find(|row| row["member"] == role)
}

/// Format a stock-vs-choice conflict showing both alloys and the unchanged SKU.
pub(crate) fn conflict_summary(conflict: &Value) -> Option<String> {
    let chosen = conflict["chosen"].as_str()?;
    let stock = conflict["stock_alloy"].as_str()?;
    let sku = conflict["stock_code"].as_str().unwrap_or("—");
    Some(format!("choice {chosen} vs stock {stock} (SKU {sku})"))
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
        assert_eq!(status(), Status::Ready);
        assert_eq!(
            gate(status(), || {
                called += 1;
                42
            }),
            Some(42)
        );
        assert_eq!(called, 1);
    }

    #[test]
    fn conflict_summary_includes_both_alloys_and_unchanged_sku() {
        let conflict = serde_json::json!({
            "chosen": "carbon",
            "stock_alloy": "steel",
            "stock_code": "ZON114V10425",
            "stock_source": "columbus-2023-bent-stays p. 28"
        });
        let text = conflict_summary(&conflict).unwrap();
        assert!(text.contains("carbon"), "{text}");
        assert!(text.contains("steel"), "{text}");
        assert!(text.contains("ZON114V10425"), "{text}");
    }
}
