//! Area "Disegno e documenti": views, canvas and native document tools.
mod canvas;
mod export;
mod metrics;

use crate::area::{Area, Bar, Cx, Request};
use crate::project::View;
use bikecraft_presentation::PlanChainline;
pub use canvas::Canvas;
use eframe::egui;

#[derive(Default)]
pub struct Documents {
    pub canvas: Canvas,
    export: export::DrawingExport,
    chainline_mean: bool,
    chainline_show: bool,
    capture_opened: bool,
    open_requested: bool,
}

impl Documents {
    fn open_export(&mut self, cx: &mut Cx) {
        self.open_requested = true;
        if let Some(snapshot) = self.canvas.snapshot(cx) {
            self.export.open(snapshot);
            self.open_requested = false;
        }
    }
}

impl Area for Documents {
    fn id(&self) -> &'static str {
        "documents"
    }

    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar != Bar::Drawing {
            return;
        }
        let mut chosen = cx.project.view();
        for view in View::ALL {
            ui.add_enabled_ui(view != View::Cockpit || cx.project.document()["front_end"].is_object(), |ui| {
                ui.selectable_value(&mut chosen, view, cx.t(view.label()));
            });
        }
        if chosen != cx.project.view() {
            let outcome = cx.project.set_view(chosen);
            cx.report(outcome, None);
        }
        self.canvas.tools(ui, cx);
        if ui.button(cx.t("drawing.fit")).clicked() {
            self.canvas.fit();
        }
        if ui.button(cx.t("drawing.export")).clicked() {
            self.open_export(cx);
        }
        ui.menu_button(cx.t("metrics.ground"), |ui| {
            metrics::ground(ui, cx);
        });
        if cx.project.view() == View::Top && cx.project.preview()["drivetrain"]["metrics"].is_object() {
            ui.menu_button(cx.t("planChainline.title"), |ui| {
                metrics::chainline(ui, &mut self.chainline_mean, &mut self.chainline_show, cx);
            });
        }
        self.canvas.chainline = self.chainline_show.then_some(if self.chainline_mean {
            PlanChainline::Mean
        } else {
            PlanChainline::Active
        });
    }

    fn windows(&mut self, cx: &mut Cx) {
        self.export.window(cx);
    }

    fn poll(&mut self, cx: &mut Cx) {
        self.export.poll(cx);
        if self.open_requested {
            self.open_export(cx);
        }
        // Opt-in screenshot hook: opens the real dialog after the first drawing.
        if !self.capture_opened
            && std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some()
            && std::env::var("BIKECRAFT_NATIVE_DOCUMENTS_PANEL").as_deref() == Ok("export")
            && self.canvas.snapshot(cx).is_some()
        {
            self.open_export(cx);
            self.capture_opened = true;
        }
    }

    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if matches!(request,Request::Open(id) if id=="drawing-export") {
            self.open_export(cx);
            true
        } else {
            false
        }
    }

    fn project_replaced(&mut self, _cx: &mut Cx) {
        self.canvas.reset();
        self.chainline_mean = false;
        self.chainline_show = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cockpit_plan_uses_a_mounted_front_end_without_changing_the_document() {
        let mut project = crate::project::road();
        project.edit("assembly.front_end", json!({}), None).unwrap();
        let document = project.document().clone();
        project.set_view(View::Cockpit).unwrap();
        assert!(project.preview()["svg"].as_str().unwrap().starts_with("<svg"));
        assert_eq!(project.document(), &document);
    }

    #[test]
    fn chainline_dimensions_and_exports_use_the_current_project_and_drawing_language() {
        let mut project = crate::project::road();
        project.edit("assembly.drivetrain", json!({}), None).unwrap();
        project.set_view(View::Top).unwrap();
        project.set_drawing_language("en").unwrap();
        assert!(metrics::chainlines(&project.preview()["drivetrain"]["metrics"], false).is_some());
        for (chainline, id, other) in
            [(PlanChainline::Active, "active", "mean"), (PlanChainline::Mean, "mean", "active")]
        {
            let result = project
                .engine()
                .presentation(|resources| {
                    bikecraft_presentation::preview_in_language(
                        project.document(),
                        "top",
                        resources,
                        Some(&json!(project.drawing_language())),
                        Some(chainline),
                    )
                })
                .unwrap();
            let svg = export::export_svg(result["svg"].as_str().unwrap());
            assert!(svg.contains(&format!("data-plan-chainline=\"{id}\"")));
            assert!(!svg.contains(&format!("data-plan-chainline=\"{other}\"")));
            assert!(svg.contains("Chainring") || svg.contains("chainrings"));
        }
    }
}
