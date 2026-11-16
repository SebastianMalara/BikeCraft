//! Native canvas, per-view cameras, scale locking and export snapshots.
use super::export::{export_svg, viewport_svg, Snapshot};
use crate::area::{Area, CanvasView, Cx};
use crate::drawing::{Camera, Renderer, ViewBox};
use crate::project::View;
use bikecraft_presentation::PlanChainline;
use eframe::egui::{self, Color32, Key, Pos2, Rect, Sense, Vec2};

pub struct Canvas {
    renderer: Renderer,
    texture: Option<(egui::TextureHandle, u64, u32)>,
    cameras: [Option<Camera>; 3],
    active: usize,
    locked_scale: Option<f32>,
    pan_mode: bool,
    rect: Option<Rect>,
    source: Option<(u64, Option<PlanChainline>, String)>,
    pub chainline: Option<PlanChainline>,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            renderer: Renderer::new(),
            texture: None,
            cameras: [None; 3],
            active: 0,
            locked_scale: None,
            pan_mode: false,
            rect: None,
            source: None,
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

impl Canvas {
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
        self.active = index(cx.project.view());
        ui.menu_button(cx.t("drawing.viewTools"), |ui| {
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
        let (revision, _, svg) = self.source.as_ref()?;
        if *revision != cx.project.revision() {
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
        if !matches!(&self.source, Some((r,c,_)) if *r == revision && *c == chainline) {
            let result = if chainline.is_some() {
                cx.project.engine().presentation(|resources| {
                    bikecraft_presentation::preview_in_language(
                        cx.project.document(),
                        "top",
                        resources,
                        Some(&serde_json::json!(cx.project.drawing_language())),
                        chainline,
                    )
                })
            } else {
                Ok(cx.project.preview().clone())
            };
            match result {
                Ok(result) => {
                    self.source = Some((revision, chainline, result["svg"].as_str().unwrap_or_default().into()))
                }
                Err(message) => {
                    cx.fail(message);
                    return;
                }
            }
        }
        let svg = self.source.as_ref().unwrap().2.clone();
        let Some(view) = ViewBox::parse(&svg) else { return };
        let mut camera = self.cameras[self.active].unwrap_or_else(|| Camera::fit(view));
        let (centre, extent) = (area.center().to_vec2().into(), area.size().into());
        if self.locked_scale == Some(0.0) {
            self.locked_scale = Some(camera.fit_scale(extent));
        }
        camera.lock_scale(extent, self.locked_scale);
        if response.clicked() {
            response.request_focus();
        }
        if let Some(pointer) = response.hover_pos() {
            let (scroll, pinch) = ui.input(|input| {
                (
                    if input.modifiers.alt && !input.modifiers.ctrl { input.smooth_scroll_delta().y } else { 0. },
                    input.zoom_delta(),
                )
            });
            let factor = pinch
                * if scroll > 0. {
                    1.25
                } else if scroll < 0. {
                    1.0 / 1.25
                } else {
                    1.0
                };
            if factor != 1.0 {
                camera.zoom_about(centre, extent, pointer.to_vec2().into(), factor);
            }
        }
        if response.dragged() {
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
        } else {
            let canvas = CanvasView { rect: area, view: cx.project.view(), camera };
            for overlay in overlays {
                overlay.canvas(&canvas, ui, cx);
            }
        }
    }
}
