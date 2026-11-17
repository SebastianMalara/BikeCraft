//! Native canvas, per-view cameras, scale locking and export snapshots.
use super::export::{export_svg, viewport_svg, Snapshot};
use crate::area::{Area, CanvasView, Cx};
use crate::drawing::{Camera, Renderer, ViewBox};
use crate::project::{Project, View};
use bikecraft_presentation::PlanChainline;
use eframe::egui::{self, Color32, Key, Pos2, Rect, Sense, Vec2};

pub struct Canvas {
    pub(crate) focus_requested: bool,
    renderer: Renderer,
    texture: Option<(egui::TextureHandle, u64, u32)>,
    cameras: [Option<Camera>; 3],
    active: usize,
    locked_scale: Option<f32>,
    pan_mode: bool,
    rect: Option<Rect>,
    source: Option<(u64, Option<PlanChainline>, u64, String)>,
    source_svg: std::sync::Arc<str>,
    source_revision: u64,
    pub parts: super::parts::Parts,
    pub annotations: super::annotations::Annotations,
    pub chainline: Option<PlanChainline>,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            focus_requested: false,
            renderer: Renderer::new(),
            texture: None,
            cameras: [None; 3],
            active: 0,
            locked_scale: None,
            pan_mode: false,
            rect: None,
            source: None,
            source_svg: "".into(),
            source_revision: 0,
            parts: super::parts::Parts::default(),
            annotations: super::annotations::Annotations::default(),
            chainline: None,
        }
    }
}

fn index(view: View) -> usize {
    match view {
        View::Side => 0,
        View::Top => 1,
        View::Cockpit => 2,
    }
}

fn overlay_enabled(id: &str, handles: bool) -> bool {
    // The shared geometry area draws the two drag handles; component picking
    // remains available when a user hides those reference handles.
    handles || id != "geometry"
}

fn gesture_zoom(events: &[egui::Event]) -> f32 {
    events.iter().fold(1.0, |factor, event| {
        factor
            * match event {
                egui::Event::MouseWheel { delta, modifiers, .. } if modifiers.alt && !modifiers.ctrl => {
                    if delta.y > 0.0 {
                        1.25
                    } else if delta.y < 0.0 {
                        1.0 / 1.25
                    } else {
                        1.0
                    }
                }
                egui::Event::Zoom(zoom) => *zoom,
                _ => 1.0,
            }
    })
}

fn drawing_svg(project: &Project, chainline: Option<PlanChainline>) -> Result<String, String> {
    let current = project.preview()["svg"].as_str().unwrap_or_default();
    let Some(chainline) = chainline else { return Ok(current.into()) };
    let result = project.engine().presentation(|resources| {
        bikecraft_presentation::preview_in_language(
            project.document(),
            "top",
            resources,
            Some(&serde_json::json!(project.drawing_language())),
            Some(chainline),
        )
    })?;
    let mut svg = result["svg"].as_str().unwrap_or_default().to_string();
    // Compose the shared display preferences; adding dimensions must never reset them.
    for side in ["front", "rear"] {
        if !project.wheel_visible(side) {
            svg = svg.replace(
                &format!("data-wheel=\"wheel.{side}\""),
                &format!("data-wheel=\"wheel.{side}\" visibility=\"hidden\""),
            );
        }
    }
    if !current.contains("fill=\"url(#bike-grid)\"") {
        svg = svg.replace("fill=\"url(#bike-grid)\"", "fill=\"none\"");
    }
    Ok(svg)
}

impl Canvas {
    fn publish_source(&mut self, svg: &str) {
        if self.source_svg.as_ref() != svg {
            self.source_svg = svg.into();
            self.source_revision += 1;
        }
    }

    /// Fit only this view. Other tabs keep their own framing, as in Studio.
    pub fn fit(&mut self) {
        self.cameras[self.active] = None;
        // Fitting while locked establishes the new fit as the shared scale.
        if self.locked_scale.is_some() {
            self.locked_scale = Some(0.0);
        }
    }

    pub fn reset(&mut self) {
        self.cameras = [None; 3];
        self.pan_mode = false;
        self.source = None;
        self.chainline = None;
    }

    fn zoom(&mut self, factor: f32) {
        if let (Some(camera), Some(rect)) = (&mut self.cameras[self.active], self.rect) {
            let centre = rect.center().to_vec2().into();
            camera.zoom_about(centre, rect.size().into(), centre, factor);
            if self.locked_scale.is_some() {
                self.locked_scale = Some(camera.scale(rect.size().into()));
            }
        }
    }

    pub fn tools(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        self.parts.prepare(cx);
        self.active = index(cx.project.view());
        let tools = ui.menu_button(cx.t("drawing.viewTools"), |ui| {
            ui.horizontal(|ui| {
                if ui.button("−").on_hover_text(cx.t("drawing.zoomOut")).clicked() {
                    self.zoom(1.0 / 1.25);
                }
                if ui.button("+").on_hover_text(cx.t("drawing.zoomIn")).clicked() {
                    self.zoom(1.25);
                }
                if ui.button(cx.t("drawing.fit")).clicked() {
                    self.fit();
                }
            });
            ui.checkbox(&mut self.pan_mode, cx.t("drawing.pan"));
            let mut locked = self.locked_scale.is_some();
            if ui.checkbox(&mut locked, cx.t("drawing.lockScale")).changed() {
                if let (Some(camera), Some(rect)) = (&mut self.cameras[self.active], self.rect) {
                    self.locked_scale = locked.then(|| camera.scale(rect.size().into()));
                    camera.lock_scale(rect.size().into(), self.locked_scale);
                }
            }
            if locked {
                ui.label(cx.t("drawing.scaleLocked"));
            }
            if self.pan_mode {
                ui.label(cx.t("drawing.panning"));
            }
            ui.label(cx.t("drawing.zoomHelp"));
        });
        super::proof::menu(ui, &tools.response, "tools");
        self.parts.ui(ui, cx);
        if let (Some(camera), Some(rect)) = (self.cameras[self.active], self.rect) {
            let scale = camera.scale(rect.size().into());
            let display = super::metrics::decimal(f64::from(scale), 3, &crate::i18n::I18n::new("it"));
            let display = display.trim_end_matches('0').trim_end_matches(',');
            ui.label(format!(
                "{:.0}% · {display} px/mm",
                (scale / camera.fit_scale(rect.size().into()) * 100.).round()
            ))
            .on_hover_text(cx.t("drawing.scale"));
        }
    }

    pub fn snapshot(&self, cx: &Cx) -> Option<Snapshot> {
        let (revision, _, parts, svg) = self.source.as_ref()?;
        if *revision != cx.project.revision() || *parts != self.parts.revision {
            return None;
        }
        let rect = self.rect?;
        let camera = self.cameras[index(cx.project.view())]?;
        let svg = export_svg(svg);
        Some(Snapshot {
            svg: svg.clone(),
            viewport_svg: viewport_svg(&svg, camera.viewport(rect.size().into())),
            viewport: [rect.width().round() as u32, rect.height().round() as u32],
            document: cx.project.document().clone(),
            view: cx.project.view().id().into(),
            language: cx.tr.language().into(),
        })
    }

    fn texture(&mut self, cx: &mut Cx, svg: &str, width: u32) -> Option<egui::TextureId> {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        svg.hash(&mut hash);
        let revision = hash.finish();
        if !matches!(&self.texture, Some((_, drawn, size)) if *drawn == revision && *size == width) {
            match self.renderer.render(svg, width) {
                Ok(raster) => {
                    let image = egui::ColorImage::from_rgba_premultiplied(raster.size, &raster.pixels);
                    let handle = cx.egui.load_texture("drawing", image, egui::TextureOptions::LINEAR);
                    self.texture = Some((handle, revision, width));
                }
                Err(text) => cx.fail(text),
            }
        }
        self.texture.as_ref().map(|(handle, _, _)| handle.id())
    }

    pub fn show(&mut self, ui: &mut egui::Ui, cx: &mut Cx, overlays: &mut [&mut dyn Area]) {
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let area = response.rect;
        painter.rect_filled(area, 0.0, Color32::WHITE);
        if area.width() <= 0.0 || area.height() <= 0.0 {
            return;
        }
        self.active = index(cx.project.view());
        self.rect = Some(area);
        let chainline = if cx.project.view() == View::Top { self.chainline } else { None };
        let revision = cx.project.revision();
        if !matches!(&self.source, Some((r,c,p,_)) if *r == revision && *c == chainline && *p == self.parts.revision) {
            let result = drawing_svg(cx.project, chainline).and_then(|svg| {
                if super::availability::ordinary(cx.project.document()) {
                    self.parts.filter(&svg)
                } else {
                    Ok(svg)
                }
            });
            match result {
                Ok(svg) => self.source = Some((revision, chainline, self.parts.revision, svg)),
                Err(message) => {
                    cx.fail(message);
                    return;
                }
            }
        }
        let svg = self.source.as_ref().unwrap().3.clone();
        self.publish_source(&svg);
        let Some(view) = ViewBox::parse(&svg) else { return };
        let mut camera = self.cameras[self.active].unwrap_or_else(|| Camera::fit(view));
        let (centre, extent) = (area.center().to_vec2().into(), area.size().into());
        if self.locked_scale == Some(0.0) {
            self.locked_scale = Some(camera.fit_scale(extent));
        }
        camera.lock_scale(extent, self.locked_scale);
        if response.clicked() || self.focus_requested {
            response.request_focus();
            self.focus_requested = false;
        }
        if let Some(pointer) = response.hover_pos() {
            // One Studio step per actual wheel event, never per smoothing frame.
            let factor = if self.pan_mode && response.is_pointer_button_down_on() {
                1.0
            } else {
                ui.input(|input| gesture_zoom(&input.raw.events))
            };
            if factor != 1.0 {
                camera.zoom_about(centre, extent, pointer.to_vec2().into(), factor);
            }
        }
        if self.pan_mode && response.dragged() {
            camera.pan_by(extent, response.drag_delta().into());
        }
        if response.has_focus() && ui.input(|i| !i.modifiers.alt && !i.modifiers.ctrl && !i.modifiers.command) {
            ui.input_mut(|input| {
                for (key, delta) in [
                    (Key::ArrowLeft, [40., 0.]),
                    (Key::ArrowRight, [-40., 0.]),
                    (Key::ArrowUp, [0., 40.]),
                    (Key::ArrowDown, [0., -40.]),
                ] {
                    if input.consume_key(egui::Modifiers::NONE, key) {
                        camera.pan_by(extent, delta);
                    }
                }
                if input.consume_key(egui::Modifiers::NONE, Key::Plus)
                    || input.consume_key(egui::Modifiers::NONE, Key::Equals)
                {
                    camera.zoom_about(centre, extent, centre, 1.25);
                }
                if input.consume_key(egui::Modifiers::NONE, Key::Minus) {
                    camera.zoom_about(centre, extent, centre, 1.0 / 1.25);
                }
                if input.consume_key(egui::Modifiers::NONE, Key::Num0) {
                    self.fit();
                    camera = Camera::fit(view);
                }
                if input.consume_key(egui::Modifiers::NONE, Key::Escape) {
                    self.pan_mode = false;
                }
            });
        }
        if self.locked_scale.is_some() {
            self.locked_scale = Some(camera.scale(extent));
        }
        self.cameras[self.active] = Some(camera);
        if response.double_clicked() {
            self.fit();
        }
        let scale = camera.scale(extent);
        let size = Vec2::new(view.width, view.height) * scale;
        let pixels = (size.x * ui.pixels_per_point() / 32.0).round().clamp(4.0, 190.0) as u32 * 32;
        if let Some(texture) = self.texture(cx, &svg, pixels) {
            let corner = camera.to_screen(centre, extent, [view.x, view.y]);
            let frame = Rect::from_min_size(Pos2::new(corner[0], corner[1]), size);
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            painter.with_clip_rect(area).image(texture, frame, uv, Color32::WHITE);
        }
        if self.pan_mode {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        } else if super::availability::ordinary(cx.project.document()) {
            if self.annotations.canvas(cx, &svg, area, camera, ui) {
                return;
            }
            let canvas = CanvasView {
                rect: area,
                view: cx.project.view(),
                camera,
                source_svg: self.source_svg.clone(),
                source_revision: self.source_revision,
            };
            for overlay in overlays {
                if overlay_enabled(overlay.id(), self.parts.handles()) {
                    overlay.canvas(&canvas, ui, cx);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn published_projection_changes_only_with_final_svg_and_survives_camera_reset() {
        let project = crate::project::road();
        let document = project.document().clone();
        let revision = project.revision();
        let mut canvas = Canvas::default();
        let svg = drawing_svg(&project, None).unwrap();
        canvas.publish_source(&svg);
        let first = canvas.source_revision;
        let shared = canvas.source_svg.clone();
        canvas.fit();
        canvas.publish_source(&svg);
        assert_eq!(canvas.source_revision, first);
        assert!(std::sync::Arc::ptr_eq(&shared, &canvas.source_svg));
        canvas
            .publish_source(&svg.replace("data-wheel=\"wheel.front\"", "data-wheel=\"wheel.front\" display=\"none\""));
        assert!(canvas.source_revision > first);
        let hidden = canvas.source_revision;
        canvas.reset();
        canvas.publish_source(&svg);
        assert!(canvas.source_revision > hidden);
        assert_eq!(project.document(), &document);
        assert_eq!(project.revision(), revision);
        assert!(!project.can_undo());
    }

    #[test]
    fn hiding_drag_handles_does_not_disable_component_picking() {
        assert!(!overlay_enabled("geometry", false));
        assert!(overlay_enabled("components", false));
        assert!(overlay_enabled("geometry", true));
    }

    #[test]
    fn wheel_steps_do_not_repeat_on_smoothing_frames_and_ctrl_wheel_is_ignored() {
        let wheel = |y, modifiers| egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0., y),
            phase: egui::TouchPhase::Move,
            modifiers,
        };
        let alt = egui::Modifiers { alt: true, ..Default::default() };
        assert_eq!(gesture_zoom(&[wheel(80., alt)]), 1.25);
        assert_eq!(gesture_zoom(&[]), 1.0);
        assert_eq!(gesture_zoom(&[wheel(1., alt), wheel(-50., alt)]), 1.0);
        assert_eq!(gesture_zoom(&[wheel(80., egui::Modifiers::CTRL)]), 1.0);
        assert_eq!(gesture_zoom(&[wheel(80., egui::Modifiers::NONE)]), 1.0);
        assert_eq!(gesture_zoom(&[egui::Event::Zoom(1.1)]), 1.1);
    }

    #[test]
    fn chainline_changes_keep_wheel_grid_and_language_preferences_without_history_edits() {
        let mut project = crate::project::road();
        project.edit("assembly.drivetrain", json!({}), None).unwrap();
        project.set_view(View::Top).unwrap();
        project.set_drawing_language("de").unwrap();
        project.set_wheel_visible("rear", false).unwrap();
        project.set_canvas_grid(false);
        let document = project.document().clone();
        let revision = project.revision();
        for mode in [PlanChainline::Active, PlanChainline::Mean] {
            let svg = drawing_svg(&project, Some(mode)).unwrap();
            assert!(svg.contains("data-wheel=\"wheel.rear\" visibility=\"hidden\""));
            assert!(!svg.contains("fill=\"url(#bike-grid)\""));
            assert!(svg.contains("Kettenblatt") || svg.contains("Kettenblätter"));
        }
        assert_eq!(project.document(), &document);
        assert_eq!(project.revision(), revision);
    }
}
