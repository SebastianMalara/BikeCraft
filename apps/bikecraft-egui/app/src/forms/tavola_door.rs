//! Guard the Disegno sheet panels (paper, title block, multi-sheet, view
//! commands) until the shared deferred web module is ready. The panels' build,
//! apply, action and tree functions live in [`super::lazy_tavola`]; this door
//! waits for [`deferred::module_status`], shows the loading text and recovers
//! with Try again after a failed download, as the workshop panels do. Natively
//! everything is linked and the door is always ready.

use super::{
    componenti::deferred::{self, Status},
    lazy_tavola, no_action, no_instant, Ctx, Draft, Form, Outcome, Panel, TreeGroup,
};
use crate::app::BikeCraftApp;

pub(crate) const PANELS: &[Panel] = &[
    Panel { cmd: "paper", frame_lock: false, build: paper, apply: apply_settings, instant: no_instant, action: no_action },
    Panel { cmd: "title_block", frame_lock: false, build: title, apply: apply_settings, instant: no_instant, action: no_action },
    Panel { cmd: "multi_sheet", frame_lock: false, build: collection, apply: no_apply, instant: no_instant, action: collection_action },
    command("view_side"),
    command("view_chainstay"),
    command("view_seatstay"),
    command("view_cockpit"),
    command("separate_window"),
];

const fn command(cmd: &'static str) -> Panel {
    Panel { cmd, frame_lock: false, build: canvas_command, apply: no_apply, instant: no_instant, action: no_action }
}

#[inline(never)]
fn no_apply(d: &Draft) -> Outcome {
    if deferred::module_here() {
        lazy_tavola::no_apply(d)
    } else {
        Ok(None)
    }
}

#[inline(never)]
fn apply_settings(d: &Draft) -> Outcome {
    if deferred::module_here() {
        lazy_tavola::apply_settings(d)
    } else {
        Ok(None)
    }
}

fn waiting(c: &Ctx, status: Status) -> Form {
    let mut form = Form::default();
    deferred::waiting_form(&mut form, status, c.t("officina.loading"), c.t("officina.loadFailed"), c.t("parts.retry"));
    form
}

#[inline(never)]
fn paper(c: &Ctx) -> Form {
    let status = deferred::module_status();
    if status == Status::Ready {
        lazy_tavola::paper(c)
    } else {
        waiting(c, status)
    }
}

#[inline(never)]
fn title(c: &Ctx) -> Form {
    let status = deferred::module_status();
    if status == Status::Ready {
        lazy_tavola::title(c)
    } else {
        waiting(c, status)
    }
}

#[inline(never)]
fn collection(c: &Ctx) -> Form {
    let status = deferred::module_status();
    if status == Status::Ready {
        lazy_tavola::collection(c)
    } else {
        waiting(c, status)
    }
}

#[inline(never)]
fn canvas_command(c: &Ctx) -> Form {
    let status = deferred::module_status();
    if status == Status::Ready {
        lazy_tavola::canvas_command(c)
    } else {
        waiting(c, status)
    }
}

#[inline(never)]
fn collection_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == "parts.retry" {
        deferred::retry_module();
        return Ok(None);
    }
    if deferred::module_here() {
        lazy_tavola::collection_action(app, key)
    } else {
        Ok(None)
    }
}

#[inline(never)]
pub(crate) fn tree(app: &BikeCraftApp) -> Vec<TreeGroup> {
    if deferred::module_here() {
        lazy_tavola::tree(app)
    } else {
        Vec::new()
    }
}
