//! Guard the drivetrain configurator until the shared web module is ready.
use super::configurator::{self, DriveConfig};
use crate::app::BikeCraftApp;
use crate::forms::componenti::deferred::{self, Status};
use serde_json::Value;

#[inline(never)]
pub(crate) fn open(app: &BikeCraftApp) -> DriveConfig {
    debug_assert!(deferred::module_here());
    DriveConfig::open(app)
}

#[inline(never)]
pub(crate) fn result(app: &BikeCraftApp, config: &DriveConfig) -> Result<Value, String> {
    debug_assert!(deferred::module_here());
    configurator::result(app, config)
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
