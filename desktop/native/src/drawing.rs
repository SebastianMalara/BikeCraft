//! Turns the drawing produced by the core into pixels for the canvas.
//!
//! The core describes every view as SVG, the same description its PDF, DXF
//! and image exports start from. Here it is rendered by `resvg`, a Rust
//! vector renderer: there is no browser engine, HTML or script involved.

use resvg::tiny_skia::{Pixmap, Transform};

/// Shared native export path for all areas: PDF (including bag templates),
/// raster images, DXF, animation GIFs and batch ZIPs use Studio's encoders.
pub use bikecraft_sheet_pdf as export;

/// The drawing area in millimetres: x to the right, y downwards.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl ViewBox {
    /// Read the `viewBox` of the root element.
    pub fn parse(svg: &str) -> Option<Self> {
        let start = svg.find("viewBox=\"")? + "viewBox=\"".len();
        let end = start + svg[start..].find('"')?;
        let mut numbers = svg[start..end].split_whitespace().map(str::parse::<f32>);
        let view = Self {
            x: numbers.next()?.ok()?,
            y: numbers.next()?.ok()?,
            width: numbers.next()?.ok()?,
            height: numbers.next()?.ok()?,
        };
        (numbers.next().is_none() && view.width > 0.0 && view.height > 0.0).then_some(view)
    }
}

/// Maps drawing millimetres to screen points.
///
/// It is fitted to one drawing and then kept while the project changes: an
/// edit redraws the frame in place instead of re-centring it, so a point
/// being dragged stays under the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    fitted: ViewBox,
    pub zoom: f32,
    /// Offset of the centre in millimetres; retained when resizing the window.
    pan: [f32; 2],
    locked_scale: Option<f32>,
}

impl Camera {
    pub fn fit(view: ViewBox) -> Self {
        Self { fitted: view, zoom: 1.0, pan: [0.0, 0.0], locked_scale: None }
    }

    /// Screen points per millimetre in an area of this size.
    pub fn scale(self, area: [f32; 2]) -> f32 {
        self.locked_scale.unwrap_or_else(|| self.fit_scale(area) * self.zoom)
    }

    pub fn fit_scale(self, area: [f32; 2]) -> f32 {
        (area[0] / self.fitted.width).min(area[1] / self.fitted.height)
    }

    pub fn lock_scale(&mut self, area: [f32; 2], scale: Option<f32>) {
        self.zoom = self.scale(area) / self.fit_scale(area);
        self.locked_scale = scale;
    }

    pub fn pan_by(&mut self, area: [f32; 2], delta: [f32; 2]) {
        for (axis, delta) in delta.into_iter().enumerate() {
            self.pan[axis] -= delta / self.scale(area);
        }
    }

    fn centre(self) -> [f32; 2] {
        [self.fitted.x + self.fitted.width / 2.0 + self.pan[0], self.fitted.y + self.fitted.height / 2.0 + self.pan[1]]
    }

    /// Screen position of a drawing point, for an area with this centre and size.
    pub fn to_screen(self, centre: [f32; 2], area: [f32; 2], point: [f32; 2]) -> [f32; 2] {
        let (scale, origin) = (self.scale(area), self.centre());
        [0, 1].map(|axis| centre[axis] + (point[axis] - origin[axis]) * scale)
    }

    pub fn to_drawing(self, centre: [f32; 2], area: [f32; 2], screen: [f32; 2]) -> [f32; 2] {
        let (scale, origin) = (self.scale(area), self.centre());
        [0, 1].map(|axis| (screen[axis] - centre[axis]) / scale + origin[axis])
    }

    /// Change the zoom keeping the drawing point under `screen` where it is.
    pub fn zoom_about(&mut self, centre: [f32; 2], area: [f32; 2], screen: [f32; 2], factor: f32) {
        let before = self.to_drawing(centre, area, screen);
        let fit = self.fit_scale(area);
        let current = self.scale(area);
        let scale = (current * factor).clamp(current.min(fit / 4.0), current.max(fit * 16.0));
        self.zoom = scale / fit;
        if self.locked_scale.is_some() {
            self.locked_scale = Some(scale);
        }
        let after = self.to_drawing(centre, area, screen);
        for axis in [0, 1] {
            self.pan[axis] += before[axis] - after[axis];
        }
    }

    /// Visible rectangle in millimetres, for "Come in Studio" raster exports.
    pub fn viewport(self, area: [f32; 2]) -> ViewBox {
        let [width, height] = area.map(|v| v / self.scale(area));
        let centre = self.centre();
        ViewBox { x: centre[0] - width / 2.0, y: centre[1] - height / 2.0, width, height }
    }
}

pub struct Renderer {
    options: usvg::Options<'static>,
}

pub struct Raster {
    pub size: [usize; 2],
    /// Premultiplied RGBA, row by row.
    pub pixels: Vec<u8>,
}

impl Renderer {
    pub fn new() -> Self {
        let mut options = usvg::Options::default();
        // Dimension text uses the fonts installed on this computer.
        options.fontdb_mut().load_system_fonts();
        Self { options }
    }

    /// Render the drawing `width` pixels wide, keeping its proportions.
    pub fn render(&self, svg: &str, width: u32) -> Result<Raster, String> {
        let tree = usvg::Tree::from_str(svg, &self.options).map_err(|error| error.to_string())?;
        let size = tree.size();
        let scale = width as f32 / size.width();
        let height = (size.height() * scale).ceil().max(1.0) as u32;
        let mut pixmap = Pixmap::new(width.max(1), height).ok_or("Disegno troppo grande")?;
        resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());
        Ok(Raster { size: [pixmap.width() as usize, pixmap.height() as usize], pixels: pixmap.take() })
    }
}

/// Save RGBA pixels as a PNG file.
pub fn save_png(path: &std::path::Path, size: [usize; 2], rgba: &[u8]) -> Result<(), String> {
    let mut pixmap = Pixmap::new(size[0] as u32, size[1] as u32).ok_or("Immagine vuota")?;
    pixmap.data_mut().copy_from_slice(rgba);
    pixmap.save_png(path).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::road;

    #[test]
    fn reads_the_drawing_area() {
        let view = ViewBox::parse(r#"<svg xmlns="x" viewBox="-807.98 -620 1791.829 944" role="img">"#).unwrap();
        assert_eq!(view, ViewBox { x: -807.98, y: -620.0, width: 1791.829, height: 944.0 });
        assert_eq!(ViewBox::parse("<svg>"), None);
        assert_eq!(ViewBox::parse(r#"<svg viewBox="0 0 0 10">"#), None);
    }

    #[test]
    fn the_camera_keeps_its_mapping_when_the_drawing_changes() {
        let first = ViewBox { x: -800.0, y: -620.0, width: 1800.0, height: 940.0 };
        let (centre, area) = ([700.0, 450.0], [1100.0, 800.0]);
        let mut camera = Camera::fit(first);
        // The fitted drawing is centred and inside the area.
        assert_eq!(camera.to_screen(centre, area, [100.0, -150.0]), centre);
        let corner = camera.to_screen(centre, area, [first.x, first.y]);
        assert!(corner[0] >= 150.0 && corner[1] >= 50.0, "{corner:?}");
        // Screen and drawing positions convert both ways.
        let point = [385.0, -555.0];
        let screen = camera.to_screen(centre, area, point);
        let back = camera.to_drawing(centre, area, screen);
        assert!((back[0] - point[0]).abs() < 1e-3 && (back[1] - point[1]).abs() < 1e-3);
        // The mapping does not depend on any later drawing: nothing here
        // refers to the current view box, only to the fitted one.
        assert_eq!(camera.to_screen(centre, area, point), screen);
        // Zooming keeps the point under the pointer and moves the others.
        camera.zoom_about(centre, area, screen, 2.0);
        let zoomed = camera.to_screen(centre, area, point);
        assert!((zoomed[0] - screen[0]).abs() < 1e-3 && (zoomed[1] - screen[1]).abs() < 1e-3);
        assert_eq!(camera.scale(area), Camera::fit(first).scale(area) * 2.0);
        camera.zoom_about(centre, area, screen, 1000.0);
        assert_eq!(camera.zoom, 16.0);
    }

    #[test]
    fn renders_the_core_drawing_with_visible_geometry() {
        let model = road();
        let svg = model.preview()["svg"].as_str().unwrap();
        let view = ViewBox::parse(svg).unwrap();
        let raster = Renderer::new().render(svg, 800).unwrap();
        assert_eq!(raster.size[0], 800);
        let expected = (800.0 * view.height / view.width).ceil() as usize;
        assert!(raster.size[1].abs_diff(expected) <= 1, "{:?}", raster.size);
        assert_eq!(raster.pixels.len(), raster.size[0] * raster.size[1] * 4);
        let mut colours = std::collections::HashSet::new();
        for pixel in raster.pixels.chunks_exact(4) {
            colours.insert([pixel[0], pixel[1], pixel[2], pixel[3]]);
        }
        assert!(colours.len() > 8, "the drawing is not a flat surface");
    }

    #[test]
    fn scale_lock_and_pan_keep_the_same_model_centre_on_resize() {
        let view = ViewBox { x: -800.0, y: -620.0, width: 1800.0, height: 940.0 };
        let mut camera = Camera::fit(view);
        let area = [1100., 800.];
        camera.pan_by(area, [80., -40.]);
        let centre = camera.to_drawing([0., 0.], area, [0., 0.]);
        let scale = camera.scale(area);
        camera.lock_scale(area, Some(scale));
        assert_eq!(camera.scale([600., 500.]), scale);
        assert_eq!(camera.to_drawing([0., 0.], [600., 500.], [0., 0.]), centre);
        camera.zoom_about([0., 0.], [600., 500.], [0., 0.], 1.25);
        assert!((camera.scale([600., 500.]) - scale * 1.25).abs() < 1e-6);
        let locked = camera.scale([600., 500.]);
        camera.lock_scale([600., 500.], None);
        assert!((camera.scale([600., 500.]) - locked).abs() < 1e-6);
        let viewport = camera.viewport([600., 500.]);
        assert!((viewport.width * locked - 600.).abs() < 1e-3);
        camera.zoom_about([0., 0.], [600., 500.], [0., 0.], 0.0001);
        assert!((camera.zoom - 0.25).abs() < 1e-6);
    }
}
