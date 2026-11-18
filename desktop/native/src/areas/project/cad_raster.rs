//! Depth-tested, orthographic native rasterization of Studio's CAD shader.
//! Runs off the UI thread. No renderer dependency or model edits are needed.
use super::cad_mesh::{self, Mesh, Point};
use eframe::egui::{Color32, ColorImage};
use std::sync::atomic::{AtomicBool, Ordering};
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub yaw: f64,
    pub pitch: f64,
    pub zoom: f64,
}
impl Default for Camera {
    fn default() -> Self {
        Self { yaw: -0.45, pitch: 0.32, zoom: 1. }
    }
}
impl Camera {
    pub fn rotate(&mut self, x: f64, y: f64) {
        self.yaw += x;
        self.pitch = (self.pitch + y).clamp(-1.5, 1.5);
    }
    pub fn scale(&mut self, factor: f64) {
        self.zoom = (self.zoom * factor).clamp(0.5, 3.);
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    pub enabled: bool,
    pub axis: usize,
    pub position: f64,
    pub reversed: bool,
    pub outline: bool,
}
impl Default for Section {
    fn default() -> Self {
        Self { enabled: false, axis: 2, position: 0., reversed: false, outline: true }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub camera: Camera,
    pub section: Section,
    pub size: [usize; 2],
}
struct Projection {
    center: Point,
    radius: f64,
    sin_y: f64,
    cos_y: f64,
    sin_p: f64,
    cos_p: f64,
    fit: Point,
    size: [usize; 2],
}
impl Projection {
    fn new(mesh: &Mesh, key: Key) -> Self {
        let (w, h) = (key.size[0] as f64, key.size[1] as f64);
        let scale = 0.94 * key.camera.zoom / mesh.radius;
        let (sin_y, cos_y) = key.camera.yaw.sin_cos();
        let (sin_p, cos_p) = key.camera.pitch.sin_cos();
        Self {
            center: mesh.center,
            radius: mesh.radius,
            sin_y,
            cos_y,
            sin_p,
            cos_p,
            fit: [scale * (h / w).min(1.), scale * (w / h).min(1.), 0.94 / mesh.radius],
            size: key.size,
        }
    }
    fn camera(&self, p: Point) -> Point {
        let x = self.cos_y * p[0] - self.sin_y * p[1];
        let y = self.sin_y * p[0] + self.cos_y * p[1];
        [x, self.cos_p * p[2] - self.sin_p * y, self.sin_p * p[2] + self.cos_p * y]
    }
    fn point(&self, p: Point) -> Point {
        let c = self.camera(std::array::from_fn(|i| p[i] - self.center[i]));
        [
            (c[0] * self.fit[0] + 1.) * self.size[0] as f64 / 2.,
            (1. - c[1] * self.fit[1]) * self.size[1] as f64 / 2.,
            c[2] * self.fit[2],
        ]
    }
    fn shade(&self, n: Point, color: Point) -> Point {
        let n = self.camera(n);
        let norm = cad_mesh::distance(n, [0.; 3]);
        let light =
            if norm > 0. { ((-0.45 * n[0] + 0.7 * n[1] - n[2]) / (norm * 1.6925_f64.sqrt())).max(0.) } else { 0. };
        color.map(|c| c * (0.52 + 0.55 * light))
    }
}
fn rgb(c: Point) -> Color32 {
    Color32::from_rgb(
        (c[0] * 255.).round().clamp(0., 255.) as u8,
        (c[1] * 255.).round().clamp(0., 255.) as u8,
        (c[2] * 255.).round().clamp(0., 255.) as u8,
    )
}
fn edge(a: Point, b: Point, x: f64, y: f64) -> f64 {
    (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])
}
pub fn render(mesh: &Mesh, key: Key, cancel: &AtomicBool) -> Option<ColorImage> {
    let [w, h] = key.size;
    if w == 0 || h == 0 || w > 4096 || h > 4096 || key.section.axis > 2 {
        return None;
    }
    let mut pixels = vec![Color32::from_rgb(240, 246, 242); w * h];
    let mut depth = vec![f64::INFINITY; w * h];
    let projection = Projection::new(mesh, key);
    let section = key.section;
    for (index, triangle) in mesh.triangles.iter().enumerate() {
        if index % 256 == 0 && cancel.load(Ordering::Relaxed) {
            return None;
        }
        let p = triangle.map(|v| projection.point(v.p));
        let color = triangle.map(|v| projection.shade(v.n, v.color));
        let area = edge(p[0], p[1], p[2][0], p[2][1]);
        if area == 0. || !area.is_finite() {
            continue;
        }
        let minx = p.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min).floor().max(0.) as usize;
        let miny = p.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min).floor().max(0.) as usize;
        let maxx = p.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max).ceil().clamp(0., w as f64) as usize;
        let maxy = p.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max).ceil().clamp(0., h as f64) as usize;
        let plane = section.position;
        for y in miny..maxy {
            if y % 16 == 0 && cancel.load(Ordering::Relaxed) {
                return None;
            }
            for x in minx..maxx {
                let a = edge(p[1], p[2], x as f64 + 0.5, y as f64 + 0.5) / area;
                let b = edge(p[2], p[0], x as f64 + 0.5, y as f64 + 0.5) / area;
                let c = 1. - a - b;
                if a < 0. || b < 0. || c < 0. {
                    continue;
                }
                let z = a * p[0][2] + b * p[1][2] + c * p[2][2];
                let offset = y * w + x;
                if !(-1. ..=1.).contains(&z) || z >= depth[offset] {
                    continue;
                }
                if section.enabled {
                    let v = a * triangle[0].p[section.axis]
                        + b * triangle[1].p[section.axis]
                        + c * triangle[2].p[section.axis];
                    // The browser plane is normalized by model radius before comparison.
                    let signed = (v - plane) / projection.radius;
                    if if section.reversed { signed < 0. } else { signed > 0. } {
                        continue;
                    }
                }
                depth[offset] = z;
                pixels[offset] = rgb(std::array::from_fn(|i| a * color[0][i] + b * color[1][i] + c * color[2][i]));
            }
        }
    }
    if section.enabled && section.outline {
        let ink = rgb(projection.shade([0., -1., 0.], [0.08, 0.21, 0.16]));
        for [a, b] in cad_mesh::section(mesh, section.axis, section.position, cancel) {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let (a, b) = (projection.point(a), projection.point(b));
            let steps = (a[0] - b[0]).abs().max((a[1] - b[1]).abs()).ceil() as usize;
            for i in 0..=steps {
                let t = if steps > 0 { i as f64 / steps as f64 } else { 0. };
                let p: Point = std::array::from_fn(|k| a[k] + t * (b[k] - a[k]));
                if p[0] < 0. || p[1] < 0. || p[0] >= w as f64 || p[1] >= h as f64 || !(-1. ..=1.).contains(&p[2]) {
                    continue;
                }
                let offset = p[1] as usize * w + p[0] as usize;
                if p[2] - 0.0005 < depth[offset] {
                    depth[offset] = p[2] - 0.0005;
                    pixels[offset] = ink;
                }
            }
        }
    }
    Some(ColorImage::new([w, h], pixels))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn software_depth_buffer_is_independent_of_triangle_order_and_section_reversal_changes_visible_surface() {
        let mut mesh = cad_mesh::tests::cube();
        let cancel = AtomicBool::new(false);
        // Make opposite faces distinguishable, irrespective of draw order.
        for t in &mut mesh.triangles {
            for v in t {
                v.color = if v.p[1] < 0. { [0.8, 0.1, 0.1] } else { [0.1, 0.1, 0.8] };
            }
        }
        let mut key =
            Key { camera: Camera { yaw: 0., pitch: 0., zoom: 1. }, section: Section::default(), size: [160, 120] };
        let front = render(&mesh, key, &cancel).unwrap();
        mesh.triangles.reverse();
        let reversed_order = render(&mesh, key, &cancel).unwrap();
        assert_eq!(front.pixels, reversed_order.pixels);
        key.section = Section { enabled: true, axis: 1, position: 0., reversed: false, outline: true };
        let cut = render(&mesh, key, &cancel).unwrap();
        key.section.reversed = true;
        assert_ne!(cut.pixels, render(&mesh, key, &cancel).unwrap().pixels);
        key.camera.rotate(0.4, 0.3);
        assert_ne!(front.pixels, render(&mesh, key, &cancel).unwrap().pixels);
        key.size = [320, 120];
        assert_eq!(render(&mesh, key, &cancel).unwrap().size, [320, 120]);
        assert!(render(&mesh, key, &AtomicBool::new(true)).is_none());
    }
    #[test]
    fn camera_matches_studio_defaults_clamps_and_reset() {
        let mut c = Camera::default();
        assert_eq!((c.yaw, c.pitch, c.zoom), (-0.45, 0.32, 1.));
        c.rotate(0.14, 5.);
        assert_eq!(c.pitch, 1.5);
        c.rotate(0., -5.);
        assert_eq!(c.pitch, -1.5);
        c.scale(100.);
        assert_eq!(c.zoom, 3.);
        c.scale(0.001);
        assert_eq!(c.zoom, 0.5);
        c = Camera::default();
        assert_eq!(c.zoom, 1.);
    }
}
