//! Guard the finished-frame inspection panel (Verifiche › Collaudo) until the
//! shared deferred web module is ready. The panel's build, save and action
//! functions live in [`super::lazy_ispezione`]; this door waits for
//! [`deferred::module_status`], shows the loading text and recovers with Try
//! again after a failed download, as the workshop panels do. Natively
//! everything is linked and the door is always ready.

use super::{
    componenti::deferred::{self, Status},
    lazy_ispezione, Ctx, Draft, Form, Outcome,
};

fn waiting(c: &Ctx, status: Status) -> Form {
    let mut form = Form::default();
    deferred::waiting_form(&mut form, status, c.t("officina.loading"), c.t("officina.loadFailed"), c.t("parts.retry"));
    form
}

#[inline(never)]
pub(crate) fn build(c: &Ctx) -> Form {
    let status = deferred::module_status();
    if status == Status::Ready {
        lazy_ispezione::build(c)
    } else {
        waiting(c, status)
    }
}

#[inline(never)]
pub(crate) fn save(d: &Draft) -> Outcome {
    if deferred::module_here() {
        lazy_ispezione::save(d)
    } else {
        Ok(None)
    }
}

#[inline(never)]
pub(crate) fn action(app: &mut crate::app::BikeCraftApp, key: &str) -> Outcome {
    if key == "parts.retry" {
        deferred::retry_module();
        return Ok(None);
    }
    if deferred::module_here() {
        lazy_ispezione::action(app, key)
    } else {
        Ok(None)
    }
}
