//! Guard the drivetrain configurator and the gear table until the shared web module is ready.
use super::configurator::{self, DriveConfig};
use crate::app::BikeCraftApp;
use crate::forms::componenti::deferred::{self, Status};
use crate::forms::{Ctx, Form};

#[inline(never)]
pub(crate) fn open(app: &BikeCraftApp) -> DriveConfig {
    debug_assert!(deferred::module_here());
    DriveConfig::open(app)
}

#[inline(never)]
pub(crate) fn apply(app: &mut BikeCraftApp, ctx: &egui::Context) -> bool {
    deferred::module_here() && configurator::apply(app, ctx)
}

#[inline(never)]
pub(crate) fn pending(config: &DriveConfig) -> bool {
    deferred::module_here() && config.has_edits()
}

#[inline(never)]
pub(crate) fn window(app: &mut BikeCraftApp, ui: &mut egui::Ui, title: &str, icon: &str) {
    let status = deferred::module_status();
    if status == Status::Ready {
        let focus = app.panel_mut().is_some_and(|p| std::mem::take(&mut p.drive_waited));
        if app.panel().is_some_and(|p| p.drive.is_none()) {
            app.reset_draft();
        }
        configurator::window(app, ui, title, icon, focus);
        return;
    }
    if let Some(panel) = app.panel_mut() {
        panel.drive_waited = true;
    }
    let form = app.form();
    crate::form_ui::window(app, ui, title, icon, form.as_ref());
}

/// The gear table comes with its drawing, from the same module.
#[inline(never)]
pub(super) fn gear_table(c: &Ctx, form: &mut Form) {
    let status = deferred::module_status();
    if status == Status::Ready {
        super::lazy_drive_table::build(c, form);
    } else {
        deferred::waiting_form(form, status, c.t("diagram.loading"), c.t("diagram.failed"), c.t("parts.retry"));
    }
}
