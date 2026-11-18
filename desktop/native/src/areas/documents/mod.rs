//! Area "Disegno e documenti": views, canvas and native document tools.
mod animations;
mod annotations;
mod availability;
mod canvas;
mod collation;
mod comparison;
mod construction;
mod detached;
mod export;
mod family;
mod fonts;
mod metrics;
mod parts;
mod photo;
mod proof;
mod sheets;
#[cfg(test)]
mod testing;
mod ui;

use crate::area::{Area, Bar, Cx, Request};
use crate::project::View;
use bikecraft_presentation::PlanChainline;
pub use canvas::Canvas;
use eframe::egui;

#[derive(Default)]
pub struct Documents {
    pub canvas: Canvas,
    export: export::DrawingExport,
    detached: detached::Detached,
    sheets: sheets::Sheets,
    animations: animations::Animations,
    comparison: comparison::Comparison,
    family: family::FamilyDrawing,
    chainline_mean: bool,
    chainline_show: bool,
    capture_opened: bool,
    proof_frames: u8,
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
            ui.add_enabled_ui(availability::view_enabled(cx.project.document(), view), |ui| {
                ui.selectable_value(&mut chosen, view, cx.t(view.label()));
            });
        }
        if chosen != cx.project.view() {
            let outcome = cx.project.set_view(chosen);
            cx.report(outcome, None);
        }
        if ui
            .add_enabled(availability::ordinary(cx.project.document()), egui::Button::new(cx.t("rider.view")))
            .clicked()
        {
            cx.request(Request::Open("rider".into()));
        }
        self.canvas.tools(ui, cx);
        if ui
            .add_enabled(
                availability::ordinary(cx.project.document()) && cx.project.view() == View::Side,
                egui::Button::new(cx.t("comparison.title")),
            )
            .clicked()
        {
            self.comparison.show(cx);
        }
        if ui
            .add_enabled(
                availability::ordinary(cx.project.document()) && cx.project.view() == View::Side,
                egui::Button::new(cx.t("drawing.annotations")),
            )
            .clicked()
        {
            self.canvas.annotations.show(cx, "");
        }
        if ui.button(cx.t("drawing.fit")).clicked() {
            self.canvas.fit();
        }
        if ui.button(cx.t("drawing.export")).clicked() {
            self.open_export(cx);
        }
        self.detached.entry(ui, cx);
        // Group 4 — keep the enabled menu group together when the shared bar wraps.
        let menu_width = ui
            .painter()
            .layout_no_wrap(
                cx.t("steering.gif"),
                egui::TextStyle::Button.resolve(ui.style()),
                ui.visuals().text_color(),
            )
            .size()
            .x
            + ui.spacing().button_padding.x * 2.
            + ui.spacing().icon_width;
        if ui.available_size_before_wrap().x < menu_width {
            ui.end_row();
        }
        ui.add_enabled_ui(availability::ordinary(cx.project.document()), |ui| {
            ui.menu_button(cx.t("steering.gif"), |ui| {
                if ui.button(cx.t("steering.gif")).clicked() {
                    self.animations.show(cx, "steering");
                    ui.close();
                }
                if ui.button(cx.t("rider.gif")).clicked() {
                    self.animations.show(cx, "rider");
                    ui.close();
                }
            });
        });
        if ui
            .add_enabled(availability::ordinary(cx.project.document()), egui::Button::new(cx.t("drawing.sheet")))
            .clicked()
        {
            self.sheets.show(cx);
        }
        if !availability::ordinary(cx.project.document()) {
            ui.label(cx.t("special.catalog.active"));
            if ui.button(cx.t("drawing.label")).clicked() {
                self.family.show(cx);
            }
        }
        let ground = ui.menu_button(cx.t("metrics.ground"), |ui| {
            metrics::ground(ui, cx);
        });
        proof::menu(ui, &ground.response, "ground");
        if cx.project.view() == View::Top && cx.project.preview()["drivetrain"]["metrics"].is_object() {
            let chainline = ui.menu_button(cx.t("planChainline.title"), |ui| {
                metrics::chainline(ui, &mut self.chainline_mean, &mut self.chainline_show, cx);
            });
            proof::menu(ui, &chainline.response, "chainline");
        }
        self.canvas.chainline = self.chainline_show.then_some(if self.chainline_mean {
            PlanChainline::Mean
        } else {
            PlanChainline::Active
        });
    }

    fn windows(&mut self, cx: &mut Cx) {
        self.export.window(cx);
        self.sheets.window(cx);
        self.animations.window(cx);
        self.comparison.window(cx);
        self.family.window(cx);
        self.canvas.annotations.window(cx);
        self.detached.window(cx, self.canvas.snapshot(cx));
    }

    fn poll(&mut self, cx: &mut Cx) {
        fonts::install(cx.egui);
        crate::areas::project::handoff::comparison_ready(cx.egui, availability::ordinary(cx.project.document()));
        self.canvas.parts.prepare(cx);
        crate::areas::project::handoff::publish_view_settings(cx.egui, "visibility", self.canvas.parts.snapshot());
        let sheet = self.sheets.snapshot(cx).unwrap_or(serde_json::Value::Null);
        crate::areas::project::handoff::publish_view_settings(cx.egui, "sheet", sheet);
        let panel = proof::panel();
        if panel.is_some() {
            self.proof_frames = self.proof_frames.saturating_add(1);
        }
        let proof_ready = self.proof_frames > 1;
        if panel.as_deref().is_some_and(|p| p.starts_with("family-")) && !self.capture_opened && proof_ready {
            self.family.proof(cx, panel.as_deref() == Some("family-plan"));
            self.capture_opened = true;
        }
        if panel.as_deref().is_some_and(|p| p.starts_with("comparison")) && !self.capture_opened && proof_ready {
            if panel.as_deref() == Some("comparison-archive") {
                // Exercise the exact one-shot archive boundary in a shell-launched proof.
                if let Ok(path) = std::env::var("BIKECRAFT_NATIVE_COMPARISON_REFERENCE") {
                    if let Ok(bytes) = std::fs::read(path) {
                        if let Ok(document) = serde_json::from_slice(&bytes) {
                            crate::areas::project::handoff::offer_comparison(
                                cx.egui,
                                crate::areas::project::handoff::ArchiveReference {
                                    document,
                                    revision: "0123456789abcdef0123456789abcdef".into(),
                                },
                            );
                            self.handle(&Request::Open("comparison".into()), cx);
                        }
                    }
                }
            } else {
                self.comparison.proof(cx);
            }
            self.capture_opened = true;
        }
        if panel.as_deref().is_some_and(|p| p.starts_with("gif-")) && !self.capture_opened && proof_ready {
            self.animations.show(cx, if panel.as_deref() == Some("gif-rider") { "rider" } else { "steering" });
            self.capture_opened = true;
        }
        if panel.as_deref().is_some_and(|p| p.starts_with("sheet")) && !self.capture_opened && proof_ready {
            self.sheets.proof(cx, panel.as_deref() == Some("sheet-batch"));
            self.capture_opened = true;
        }
        if panel.as_deref().is_some_and(|p| p.starts_with("annotations")) && !self.capture_opened && proof_ready {
            self.canvas.annotations.show(cx, "");
            self.capture_opened = true;
        }
        if panel.as_deref() == Some("detached") {
            self.detached.open = true;
        }
        if panel.as_deref().is_some_and(|p| p.starts_with("chainline")) {
            if cx.project.view() != View::Top {
                let outcome = cx.project.set_view(View::Top);
                cx.report(outcome, None);
            }
            self.chainline_show = true;
            self.chainline_mean = panel.as_deref() == Some("chainline-mean");
        }
        self.export.poll(cx);
        self.sheets.poll(cx);
        self.animations.poll(cx);
        self.comparison.poll(cx);
        if self.open_requested {
            self.open_export(cx);
        }
        // Opt-in screenshot hook: opens the real dialog after the first drawing.
        if !self.capture_opened
            && panel.as_deref().is_some_and(|p| p.starts_with("export") || p.starts_with("construction"))
            && self.canvas.snapshot(cx).is_some()
        {
            self.open_export(cx);
            self.capture_opened = true;
        }
    }

    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        // Group 4 — shell's accessible drawing navigation.
        if matches!(request,Request::Open(id)if id=="focus-drawing-canvas") {
            self.canvas.focus_requested = true;
            return true;
        }

        if let Request::OpenWith { id, payload } = request {
            if ["sheet", "drawing-parts"].contains(&id.as_str()) && availability::ordinary(cx.project.document()) {
                crate::areas::project::handoff::offer_view_template(
                    cx.egui,
                    crate::areas::project::handoff::ViewTemplate {
                        kind: if id == "sheet" { "sheet" } else { "visibility" }.into(),
                        data: payload.clone(),
                    },
                );
                return self.handle(&Request::Open(id.clone()), cx);
            }
            if ["steering-gif", "rider-gif"].contains(&id.as_str()) {
                let outcome =
                    self.animations.show_with(cx, if id == "rider-gif" { "rider" } else { "steering" }, payload);
                cx.report(outcome, None);
                return true;
            }
            if id == "family-drawing" {
                let outcome = self.family.show_study(cx, payload);
                cx.report(outcome, None);
                return true;
            }
        }
        if matches!(request,Request::Open(id) if id=="sheet" || id=="drawing-parts")
            && availability::ordinary(cx.project.document())
        {
            let template = crate::areas::project::handoff::take_view_template(cx.egui);
            if let Some(template) = template {
                let result = if template.kind == "sheet" {
                    self.sheets.restore(cx, &template.data)
                } else if template.kind == "visibility" {
                    self.canvas.parts.prepare(cx);
                    let invalid_view = template
                        .data
                        .as_object()
                        .is_some_and(|o| o.keys().any(|k| !["shared", "top", "cockpit"].contains(&k.as_str())));
                    self.canvas.parts.restore(template.data.clone()).map_err(|_| {
                        cx.t(if invalid_view { "drawingLayers.invalidView" } else { "drawingLayers.invalidProfile" })
                    })
                } else {
                    Err(cx.t("template.invalid"))
                };
                if let Err(error) = result {
                    cx.request(Request::OpenWith {
                        id: "project-templates".into(),
                        payload: serde_json::json!({"error":error}),
                    });
                    return true;
                }
            }
            if matches!(request,Request::Open(id) if id=="sheet") {
                self.sheets.show(cx);
            } else {
                self.canvas.parts.open_requested = true;
            }
            return true;
        }
        if matches!(request, Request::Open(id) if id == "comparison") {
            if availability::ordinary(cx.project.document()) {
                if let Some(reference) = crate::areas::project::handoff::take_comparison(cx.egui) {
                    let outcome = self.comparison.show_archive(cx, reference);
                    cx.report(outcome, None);
                } else {
                    self.comparison.show(cx);
                }
            }
            return true;
        }
        if let Request::Open(id) = request {
            if ["steering-gif", "rider-gif"].contains(&id.as_str()) && availability::ordinary(cx.project.document()) {
                self.animations.show(cx, if id == "rider-gif" { "rider" } else { "steering" });
                return true;
            }
        }
        if matches!(request,Request::Open(id) if id=="drawing-export") {
            self.open_export(cx);
            true
        } else if matches!(request,Request::Open(id) if id=="detached-drawing") {
            self.detached.show(cx.egui);
            true
        } else if matches!(request,Request::Open(id) if id=="annotations")
            && availability::ordinary(cx.project.document())
        {
            self.canvas.annotations.show(cx, "");
            true
        } else if matches!(request,Request::Open(id) if id=="sheet") && availability::ordinary(cx.project.document()) {
            self.sheets.show(cx);
            true
        } else {
            false
        }
    }

    fn project_replaced(&mut self, _cx: &mut Cx) {
        self.canvas.reset();
        self.canvas.annotations = annotations::Annotations::default();
        self.chainline_mean = false;
        self.chainline_show = false;
    }

    fn exit(&mut self) {
        self.detached.open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn archive_handoff_is_advertised_and_consumed_once_by_the_comparison_handler() {
        testing::with_cx(|cx| {
            let mut documents = Documents::default();
            documents.poll(cx);
            assert!(crate::areas::project::handoff::can_compare(cx.egui));
            crate::areas::project::handoff::offer_comparison(
                cx.egui,
                crate::areas::project::handoff::ArchiveReference {
                    document: cx.project.document().clone(),
                    revision: "a".repeat(64),
                },
            );
            assert!(documents.handle(&Request::Open("comparison".into()), cx));
            assert!(documents.comparison.open);
            assert!(crate::areas::project::handoff::take_comparison(cx.egui).is_none());
            assert!(!cx.project.is_modified());
        });
    }

    #[test]
    fn drawing_rider_and_ground_buttons_route_to_the_real_component_windows_without_edits() {
        for (key, request, title) in [
            ("rider.view", "rider", "rider.panelTitle"),
            ("metrics.uci", "uci", "uci.title"),
            ("metrics.lean", "lean", "lean.title"),
        ] {
            testing::with_cx(|cx| {
                let before = (cx.project.document().clone(), cx.project.revision());
                let context = cx.egui.clone();
                let mut documents = Documents::default();
                let mut areas = crate::areas::components::areas();
                let label = cx.tr.t(key);
                let mut render = |events| {
                    context.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1800., 1000.))),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            if request == "rider" {
                                documents.toolbar(Bar::Drawing, ui, cx);
                            } else {
                                metrics::ground(ui, cx);
                            }
                        },
                    )
                };
                render(vec![]);
                let output = render(vec![]);
                let position = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::epaint::Shape::Text(text) if text.galley.text() == label => {
                            Some(text.pos + text.galley.size() / 2.)
                        }
                        _ => None,
                    })
                    .unwrap();
                for pressed in [true, false] {
                    render(vec![
                        egui::Event::PointerMoved(position),
                        egui::Event::PointerButton {
                            pos: position,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ]);
                }
                assert!(cx.requests.contains(&Request::Open(request.into())), "{request}");
                for request in std::mem::take(cx.requests) {
                    assert!(areas.iter_mut().any(|area| area.handle(&request, cx)));
                }
                let _ = context.run_ui(egui::RawInput::default(), |_| {
                    for area in &mut areas {
                        area.windows(cx);
                    }
                });
                let output = context.run_ui(egui::RawInput::default(), |_| {
                    for area in &mut areas {
                        area.windows(cx);
                    }
                });
                assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,egui::epaint::Shape::Text(text) if text.galley.text()==cx.tr.t(title))), "{title}");
                assert_eq!((cx.project.document().clone(), cx.project.revision()), before);
            });
        }
    }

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
        project.edit("assembly.front_end", json!({}), None).unwrap();
        testing::fixture("mounted", project.document());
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

#[cfg(test)]
mod contract_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn sheet_and_visibility_templates_use_live_settings_validate_atomically_and_leave_history_alone() {
        for language in ["it", "en", "de", "es", "fr", "pt"] {
            testing::with_language(language, |cx| {
                let before = (cx.project.document().clone(), cx.project.revision());
                let mut d = Documents::default();
                d.poll(cx);
                let mut sheet = crate::areas::project::handoff::view_settings(cx.egui, "sheet").unwrap();
                sheet["paper"] = json!("a3");
                sheet["scale"] = json!(4);
                sheet["title"] = json!("Study 73.25");
                crate::areas::project::handoff::offer_view_template(
                    cx.egui,
                    crate::areas::project::handoff::ViewTemplate { kind: "sheet".into(), data: sheet.clone() },
                );
                assert!(d.handle(&Request::Open("sheet".into()), cx));
                assert_eq!(d.sheets.snapshot(cx).unwrap(), sheet);
                let mut bad = sheet.clone();
                bad["extra"] = json!(true);
                assert!(d.sheets.restore(cx, &bad).is_err());
                assert_eq!(d.sheets.snapshot(cx).unwrap(), sheet);
                bad = sheet.clone();
                bad["title"] = json!("bad\nline");
                assert!(d.sheets.restore(cx, &bad).is_err());
                let mut visibility = d.canvas.parts.snapshot();
                visibility["shared"]["hidden"] = json!(["handles"]);
                crate::areas::project::handoff::offer_view_template(
                    cx.egui,
                    crate::areas::project::handoff::ViewTemplate {
                        kind: "visibility".into(),
                        data: visibility.clone(),
                    },
                );
                assert!(d.handle(&Request::Open("drawing-parts".into()), cx));
                assert_eq!(d.canvas.parts.snapshot(), visibility);
                assert!(d.canvas.parts.open_requested);
                d.poll(cx);
                assert_eq!(crate::areas::project::handoff::view_settings(cx.egui, "visibility"), Some(visibility));
                assert_eq!((cx.project.document().clone(), cx.project.revision()), before);
            });
        }
    }
}
