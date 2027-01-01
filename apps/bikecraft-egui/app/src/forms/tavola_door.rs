//! Guard the Disegno sheet panels (paper, title block, multi-sheet) until the
//! shared deferred web module is ready. The panels' build, apply and action
//! functions live in [`super::lazy_tavola`]; this door waits for
//! [`deferred::module_status`], shows the loading text and recovers with Try
//! again after a failed download. The navigator's Sheets group, the view
//! commands' tiny canvas form and their no-op Apply stay in startup, as on
//! main. Natively everything is linked and the door is always ready.

use super::{
    componenti::deferred::{self, Status},
    lazy_tavola, no_action, no_instant, Ctx, Draft, Form, Outcome, Panel, TreeGroup, TreeRow,
};
use crate::app::BikeCraftApp;
use crate::sheet::{Options, VIEWS};

pub(crate) const PANELS: &[Panel] = &[
    Panel { cmd: "paper", frame_lock: false, build: paper, apply: apply_settings, instant: no_instant, action: retry_action },
    Panel { cmd: "title_block", frame_lock: false, build: title, apply: apply_settings, instant: no_instant, action: retry_action },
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

/// The view commands' tiny canvas form, in startup as on main: the canvas
/// consumes the command as soon as it is active, and the window flag keeps the
/// transient command from reserving space during the first Fit. No module
/// fetch starts here.
#[inline(never)]
fn canvas_command(c: &Ctx) -> Form {
    Form { window: true, notes: vec![c.t("sheet.help")], ..Form::default() }
}

/// One shared no-op Apply for the view commands and Multi-sheet, in startup as
/// on main.
#[inline(never)]
fn no_apply(_: &Draft) -> Outcome {
    Ok(None)
}

/// Try again after a failed module load, for the panels whose own action table
/// has no other buttons (Paper, Title Block).
#[inline(never)]
fn retry_action(_app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == "parts.retry" {
        deferred::retry_module();
        return Ok(None);
    }
    Ok(None)
}

#[inline(never)]
fn apply_settings(d: &Draft) -> Outcome {
    if deferred::module_here() {
        lazy_tavola::apply_settings(d)
    } else {
        Ok(None)
    }
}

/// The waiting form keeps the panel's own type: Paper and Title Block are
/// cards, Multi-sheet a window, as their real forms are.
fn waiting(c: &Ctx, status: Status, window: bool) -> Form {
    let mut form = Form { window, ..Form::default() };
    deferred::waiting_form(&mut form, status, c.t("tavola.loading"), c.t("tavola.loadFailed"), c.t("parts.retry"));
    form
}

#[inline(never)]
fn paper(c: &Ctx) -> Form {
    let status = deferred::module_status();
    if status == Status::Ready {
        lazy_tavola::paper(c)
    } else {
        waiting(c, status, false)
    }
}

#[inline(never)]
fn title(c: &Ctx) -> Form {
    let status = deferred::module_status();
    if status == Status::Ready {
        lazy_tavola::title(c)
    } else {
        waiting(c, status, false)
    }
}

#[inline(never)]
fn collection(c: &Ctx) -> Form {
    let status = deferred::module_status();
    if status == Status::Ready {
        lazy_tavola::collection(c)
    } else {
        waiting(c, status, true)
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

/// The navigator's Sheets group stays in startup, as on main: the rows open
/// the panels, which wait for the module behind their own door.
#[inline(never)]
pub(crate) fn tree(app: &BikeCraftApp) -> Vec<TreeGroup> {
    let lang = app.lang();
    let state = &app.doc().sheet;
    let options = Options::for_app(app);
    let row = |label: String, value: String, cmd| TreeRow { label, value, cmd, sel: Vec::new(), eye: None };
    let mut rows = vec![row(lang.t("cmd.paper").into(), options.paper_label().into(), "paper")];
    rows.extend(VIEWS.into_iter().map(|view| {
        let value = if view == state.view { lang.t("tavola.active").into() } else { String::new() };
        row(view.label(lang).into(), value, view.command())
    }));
    let mut shop = row(lang.t("shop.tubeSheets").into(), String::new(), "cut_list");
    shop.sel.push(("view".into(), "tube_sheets".into()));
    rows.push(shop);
    rows.push(row(lang.t("cmd.title_block").into(), String::new(), "title_block"));
    rows.push(row(lang.t("cmd.multi_sheet").into(), (state.imported().len() + 1).to_string(), "multi_sheet"));
    vec![TreeGroup { icon: "bc-drawing-sheet", label: lang.t("sheets").into(), rows }]
}
