//! Guard the workshop, miter, CNC and frame-bag panels until the shared deferred
//! web module is ready (dt3 headroom). The panels' build, instant and action
//! functions and the files their buttons write live in [`super::lazy_officina`];
//! this door waits for [`deferred::module_status`], shows the loading text and
//! recovers with Try again after a failed download, as the comparison panels do.
//! The Disegno tree group and the pack run stay in [`super::officina`], so the
//! startup download never calls into the deferred module before it is loaded.

use super::member_mass_door::JointCauses;
use super::{
    componenti::deferred::{self, Status},
    lazy_officina, no_instant, Ctx, Form, Outcome, Panel,
};
use crate::app::BikeCraftApp;
use crate::i18n::Lang;
use crate::sheet_pdf::table::Table;
use serde_json::Value;

pub(crate) const PANELS: &[Panel] = &[
    Panel { cmd: "tube_stock", frame_lock: false, build: workshop, apply: |_| Ok(None), instant: no_instant, action: workshop_action },
    Panel { cmd: "cut_list", frame_lock: false, build: workshop, apply: |_| Ok(None), instant: no_instant, action: workshop_action },
    Panel { cmd: "miter_templates", frame_lock: false, build: miter, apply: |_| Ok(None), instant: miter_instant, action: miter_action },
    // Tubi › Officina › Miters (Progetto) opens the same window (the U3 leftover).
    Panel { cmd: "miters", frame_lock: false, build: miter, apply: |_| Ok(None), instant: miter_instant, action: miter_action },
    // Disegno › Esporta › Disegno lists the all-templates pack too (#294): its
    // command opens the same window, where the paper choice and the pack are.
    Panel { cmd: "export_miter_pack", frame_lock: false, build: miter, apply: |_| Ok(None), instant: miter_instant, action: miter_action },
    Panel { cmd: "cnc", frame_lock: false, build: cnc, apply: |_| Ok(None), instant: no_instant, action: cnc_action },
    Panel { cmd: "frame_bag", frame_lock: false, build: bag, apply: |_| Ok(None), instant: no_instant, action: bag_action },
];

/// Gate `compute` behind `state`: returns `None` until [`Status::Ready`],
/// guaranteeing cold loads and failed loads never invoke the deferred body.
fn gate<T>(state: Status, compute: impl FnOnce() -> T) -> Option<T> {
    (state == Status::Ready).then(compute)
}

fn waiting(c: &Ctx, status: Status) -> Form {
    let mut form = Form::default();
    deferred::waiting_form(&mut form, status, c.t("officina.loading"), c.t("officina.loadFailed"), c.t("parts.retry"));
    form
}

macro_rules! panel {
    ($name:ident) => {
        #[inline(never)]
        fn $name(c: &Ctx) -> Form {
            let status = deferred::module_status();
            gate(status, || lazy_officina::$name(c)).unwrap_or_else(|| waiting(c, status))
        }
    };
}
panel!(workshop);
panel!(miter);
panel!(cnc);
panel!(bag);

macro_rules! action {
    ($name:ident) => {
        #[inline(never)]
        fn $name(app: &mut BikeCraftApp, key: &str) -> Outcome {
            if key == "parts.retry" {
                deferred::retry_module();
                return Ok(None);
            }
            if deferred::module_here() {
                lazy_officina::$name(app, key)
            } else {
                Ok(None)
            }
        }
    };
}
action!(workshop_action);
action!(miter_action);
action!(cnc_action);
action!(bag_action);

/// The joint sheet as a PDF table, for the size family's archive. `None` until
/// the module is here.
#[inline(never)]
pub(crate) fn joint_table(lang: Lang, report: &Value, causes: &JointCauses, revision: &str) -> Option<Table> {
    gate(deferred::module_status(), || lazy_officina::joint_table(lang, report, causes, revision))
}

#[inline(never)]
pub(crate) fn check_apply(
    app: &BikeCraftApp,
    form: &Form,
    draft: &[String],
    sel: &std::collections::BTreeMap<String, String>,
) -> Option<Result<(), String>> {
    deferred::module_here().then(|| lazy_officina::check_apply(app, form, draft, sel)).flatten()
}

#[inline(never)]
fn miter_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    if deferred::module_here() {
        lazy_officina::miter_instant(app, key, value)
    } else {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn door_cold_load_failure_retry_and_ready() {
        let mut called = 0usize;
        // Cold load: Loading never calls the deferred panel body.
        assert!(gate(Status::Loading, || {
            called += 1;
            42
        })
        .is_none());
        assert_eq!(called, 0);

        // Failed load: never calls the deferred panel body.
        assert!(gate(Status::Failed, || {
            called += 1;
            42
        })
        .is_none());
        assert_eq!(called, 0);

        // Retry stays safe natively and transitions to Ready when the module arrives.
        deferred::retry_module();
        assert_eq!(deferred::module_status(), Status::Ready);
        assert_eq!(
            gate(deferred::module_status(), || {
                called += 1;
                42
            }),
            Some(42)
        );
        assert_eq!(called, 1);
    }
}
