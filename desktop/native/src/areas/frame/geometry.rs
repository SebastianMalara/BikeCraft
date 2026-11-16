//! Frame geometry: Studio's "Geometria telaio" panel and the draggable points.
//!
//! Status against Studio: see `desktop/PARITY.md` (area "Telaio e costruzione").

use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Rect, Sense, Stroke, Vec2};
use serde_json::json;

use crate::area::{Area, CanvasView, Cx, Panel};
use crate::project::View;

const ACCENT: Color32 = Color32::from_rgb(40, 85, 217);

/// Quantities edited in the panel: Studio's field key, unit, drag step.
const FIELDS: [(&str, &str, f64); 10] = [
    ("reach", " mm", 0.5),
    ("stack", " mm", 0.5),
    ("head_angle", "°", 0.05),
    ("head_length", " mm", 0.5),
    ("seat_angle", "°", 0.05),
    ("seat_length", " mm", 0.5),
    ("chainstay", " mm", 0.5),
    ("bb_drop", " mm", 0.5),
    ("fork_length", " mm", 0.5),
    ("fork_offset", " mm", 0.5),
];

/// Derived quantities shown read-only: label key, section of the solution, key, unit.
const RESULTS: [(&str, &str, &str, &str); 9] = [
    ("metrics.wheelbase", "metrics", "wheelbase", "mm"),
    ("metrics.frontCenter", "controls", "front_center", "mm"),
    ("geometry.field.effective_top_tube", "controls", "effective_top_tube", "mm"),
    ("geometry.field.top_tube_angle", "controls", "top_tube_angle", "°"),
    ("metrics.bbHeight", "metrics", "bb_height_mm", "mm"),
    ("metrics.standover", "metrics", "standover_mm", "mm"),
    ("metrics.trail", "metrics", "trail_mm", "mm"),
    ("geometry.field.rear_wheel_gap", "controls", "rear_wheel_gap", "mm"),
    ("desktop.pitch", "metrics", "pitch", "°"),
];

/// A point of the frame the user can drag in the side view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    HeadTop,
    RearAxle,
}

impl Handle {
    pub const ALL: [Self; 2] = [Self::HeadTop, Self::RearAxle];

    pub fn datum(self) -> &'static str {
        match self {
            Self::HeadTop => "head_top",
            Self::RearAxle => "rear_axle",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::HeadTop => "desktop.drag.headTop",
            Self::RearAxle => "desktop.drag.rearAxle",
        }
    }

    /// The project quantities that place this point at (x, y) millimetres
    /// from the bottom bracket, x forward and y up.
    pub fn changes(self, x: f64, y: f64) -> serde_json::Value {
        let round = |value: f64| (value * 10.0).round() / 10.0;
        match self {
            Self::HeadTop => json!({ "reach": round(x), "stack": round(y) }),
            Self::RearAxle => json!({ "chainstay": round(x.hypot(y)), "bb_drop": round(y) }),
        }
    }
}

#[derive(Default)]
pub struct Geometry {
    dragging: Option<Handle>,
}

impl Area for Geometry {
    fn id(&self) -> &'static str {
        "geometry"
    }

    fn panels(&self) -> &[Panel] {
        &[Panel::Geometry]
    }

    fn panel(&mut self, _panel: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        let mut edit = None;
        let mut released = false;
        egui::Grid::new("geometry").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            for (key, unit, step) in FIELDS {
                let Some(current) = cx.project.value(key) else { continue };
                let mut value = current;
                let name = ui.label(cx.t(&format!("geometry.field.{key}")));
                let field = egui::DragValue::new(&mut value).speed(step).suffix(unit).max_decimals(1);
                let response = ui.add(field).labelled_by(name.id);
                if value != current {
                    edit = Some((key, value));
                }
                released |= response.drag_stopped() || response.lost_focus();
                ui.end_row();
            }
        });
        if let Some((key, value)) = edit {
            let outcome = cx.project.apply(json!({ key: value }), Some(key));
            cx.report(outcome, None);
        }
        if released {
            cx.project.end_gesture();
        }
        ui.add_space(10.0);
        ui.strong(cx.t("desktop.results"));
        egui::Grid::new("results").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            for (label, section, key, unit) in RESULTS {
                if let Some(value) = cx.project.preview()[section][key].as_f64() {
                    ui.label(cx.t(label));
                    ui.monospace(format!("{value:.1} {unit}"));
                    ui.end_row();
                }
            }
        });
        let findings = cx.project.preview()["project_review"]["findings"].as_array().cloned().unwrap_or_default();
        if !findings.is_empty() {
            ui.add_space(10.0);
            ui.strong(cx.t("desktop.checks"));
            for finding in findings {
                if let Some(text) = finding["message"].as_str() {
                    ui.label(text);
                }
            }
        }
    }

    fn canvas(&mut self, canvas: &CanvasView, ui: &mut egui::Ui, cx: &mut Cx) {
        if canvas.view != View::Side {
            return;
        }
        let painter = ui.painter_at(canvas.rect);
        for handle in Handle::ALL {
            let Some(centre) = cx.project.datum(handle.datum()).map(|point| canvas.to_screen(point)) else { continue };
            let grip = ui.interact(
                Rect::from_center_size(centre, Vec2::splat(22.0)),
                ui.id().with(handle.datum()),
                Sense::drag(),
            );
            if grip.drag_started() {
                self.dragging = Some(handle);
            }
            if grip.dragged() {
                if let Some(pointer) = grip.interact_pointer_pos() {
                    let (x, y) = canvas.to_frame(pointer);
                    let outcome = cx.project.apply(handle.changes(x, y), Some(handle.datum()));
                    cx.report(outcome, None);
                }
            }
            if grip.drag_stopped() {
                self.dragging = None;
                cx.project.end_gesture();
            }
            let active = grip.hovered() || grip.dragged();
            if active {
                ui.ctx().set_cursor_icon(if grip.dragged() { CursorIcon::Grabbing } else { CursorIcon::Grab });
            }
            let dragged = grip.dragged();
            grip.on_hover_text(cx.t(handle.label()));
            painter.circle(centre, if active { 8.0 } else { 6.0 }, Color32::WHITE, Stroke::new(2.5, ACCENT));
            if dragged {
                if let Some((x, y)) = cx.project.datum(handle.datum()) {
                    let text = format!("{x:.1} · {y:.1} mm");
                    painter.text(
                        centre + Vec2::new(12.0, -12.0),
                        Align2::LEFT_BOTTOM,
                        text,
                        FontId::monospace(12.0),
                        ACCENT,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::I18n;
    use crate::project::road;

    #[test]
    fn every_label_exists_in_the_catalogue() {
        for (key, _, _) in FIELDS {
            assert!(I18n::has(&format!("geometry.field.{key}")), "{key}");
        }
        for (label, ..) in RESULTS {
            assert!(I18n::has(label), "{label}");
        }
        for handle in Handle::ALL {
            assert!(I18n::has(handle.label()));
        }
    }

    #[test]
    fn dragging_a_point_changes_the_quantities_that_place_it() {
        let mut project = road();
        project.apply(Handle::HeadTop.changes(390.26, 560.04), Some("head_top")).unwrap();
        project.apply(Handle::HeadTop.changes(400.0, 570.0), Some("head_top")).unwrap();
        assert_eq!(project.datum("head_top"), Some((400.0, 570.0)));
        project.end_gesture();
        project.apply(Handle::RearAxle.changes(-420.0, 65.0), Some("rear_axle")).unwrap();
        let (x, y) = project.datum("rear_axle").unwrap();
        assert!((x + 420.0).abs() < 0.1 && (y - 65.0).abs() < 0.1, "{x} {y}");
        assert_eq!(project.value("bb_drop"), Some(65.0));
        project.end_gesture();
        project.undo().unwrap();
        assert_eq!(project.datum("head_top"), Some((400.0, 570.0)));
        project.undo().unwrap();
        assert_eq!(project.datum("head_top"), Some((385.0, 555.0)));
        assert!(!project.can_undo());
    }
}
