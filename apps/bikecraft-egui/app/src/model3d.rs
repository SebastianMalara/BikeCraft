//! The 3D canvas (UI plan §3.3, Q92): the 3D workspace and the 2D/3D switch of
//! Progetto's view bar both draw here. U4 package P5 owns this file (preview mesh,
//! orbit, section, measure, the view compass and the 3D view controls, drawn inside
//! this canvas, not in `workspace.rs`'s view bar). Package 0 moved the U3
//! placeholder out of `workspace.rs` unchanged.

use bikecraft_ui_kit::theme::Tokens;
use egui::{Rect, Ui};

use crate::app::BikeCraftApp;
use crate::workspace::{paint_gradient, placeholder};

/// Per project tab state of the 3D view (`Doc::model`): camera, section plane,
/// measurement, the mesh cached per revision. P5 fills it; it is never saved.
#[derive(Clone, Debug, Default)]
pub struct State {}

/// Draw the 3D canvas over `work`; `fit_area` is the area the panels leave
/// uncovered (where Fit view frames the bike).
pub fn show(app: &mut BikeCraftApp, ui: &mut Ui, work: Rect, fit_area: Rect, _covered: &[Rect]) {
    let t: Tokens = app.tokens;
    let lang = app.lang();
    paint_gradient(ui, work, t.viewport_top, t.viewport_bottom);
    app.probe.sheet = Some(placeholder(ui, &t, fit_area, "box", lang.t("preview_3d"), lang.t("preview_3d_body")));
}
