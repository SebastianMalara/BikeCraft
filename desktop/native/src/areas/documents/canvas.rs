//! The drawing canvas: the core's drawing of the current view, rendered
//! natively, with zoom and pan. Other areas draw on it through
//! [`Area::canvas`](crate::area::Area::canvas).

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Vec2};

use crate::area::{Area, CanvasView, Cx};
use crate::drawing::{Camera, Renderer, ViewBox};

pub struct Canvas {
    renderer: Renderer,
    texture: Option<(egui::TextureHandle, u64, u32)>,
    /// How the drawing is placed; fitted again only on request.
    camera: Option<Camera>,
}

impl Default for Canvas {
    fn default() -> Self {
        Self { renderer: Renderer::new(), texture: None, camera: None }
    }
}

impl Canvas {
    /// Fit the drawing to the canvas again at the next frame.
    pub fn fit(&mut self) {
        self.camera = None;
    }

    fn texture(&mut self, cx: &mut Cx, svg: &str, width: u32) -> Option<egui::TextureId> {
        let revision = cx.project.revision();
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
        let svg = cx.project.preview()["svg"].as_str().unwrap_or_default().to_string();
        let Some(view) = ViewBox::parse(&svg) else { return };

        // Fitted once and then kept: an edit redraws the frame in place, so a
        // point being dragged stays under the pointer.
        let mut camera = self.camera.unwrap_or_else(|| Camera::fit(view));
        let (centre, extent) = (area.center().to_vec2().into(), area.size().into());
        // Zoom around the pointer with the wheel or a pinch; drag the background to move.
        if let Some(pointer) = response.hover_pos() {
            let (scroll, pinch) = ui.input(|input| (input.smooth_scroll_delta().y, input.zoom_delta()));
            let factor = pinch * (scroll * 0.002).exp();
            if factor != 1.0 {
                camera.zoom_about(centre, pointer.to_vec2().into(), factor);
            }
        }
        if response.dragged() {
            let delta = response.drag_delta();
            camera.pan = [camera.pan[0] + delta.x, camera.pan[1] + delta.y];
        }
        self.camera = Some(camera);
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
        let canvas = CanvasView { rect: area, view: cx.project.view(), camera };
        for overlay in overlays {
            overlay.canvas(&canvas, ui, cx);
        }
    }
}
