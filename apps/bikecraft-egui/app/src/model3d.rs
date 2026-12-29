//! The 3D canvas (UI plan §3.3, Q92): the 3D workspace and the 2D/3D switch of
//! Progetto's view bar both draw here (U4 P5).
//!
//! - **Mesh:** `project.cad_mesh` (core package C2) for the tab's current revision,
//!   one entry per body of the plan (C1) with its colour; bodies without a colour
//!   take the theme's materials.
//! - **Renderer:** with eframe's wgpu state ([`BikeCraftApp::wgpu`]) a paint
//!   callback renders the bodies into an offscreen texture with its own depth
//!   buffer and 4× MSAA (`gpu.rs`), shown as an egui image; WebGPU and WebGL2 both
//!   work. Without wgpu (tests, snapshots) CPU-projected triangles sorted back to
//!   front (`cpu.rs`).
//! - **Navigation:** drag orbits (Studio's rate), middle button, Space or Shift +
//!   drag pans, the wheel follows Settings › Navigation (zoom around the pointer, or
//!   pan), pinch zooms; arrows orbit, + and − zoom. The camera is per tab and never
//!   touches the 2D views. The compass (top right of the uncovered area) snaps to
//!   an axis; the view controls under it fit, reset, zoom, and toggle the section
//!   and the measurement (SolidCraft style, inside the canvas).
//! - **Section:** an axis-aligned plane clipped in the shader, the outline from
//!   Studio's `cad-section.js: sectionSegments` on the CPU, a slider in the canvas.
//! - **Measure:** two points, picked vertices or body extremes as in
//!   `cad-preview.js`, with the distance and the deltas; Esc clears them.
//!
//! None of it changes the document or adds an undo step.

mod cpu;
mod gpu;
pub mod mesh;

use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::Arc;

use bikecraft_ui_kit::theme::{self, size, Tokens};
use bikecraft_ui_kit::widgets;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, Id, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub use mesh::{Body, Model};

use crate::app::{BikeCraftApp, ZOOM_STEP};
use crate::settings::WheelMode;
use crate::workspace::paint_gradient;
use bikecraft_core::cad::ScopeCause;

/// Studio's starting orientation (`cad-preview.js: reset`): yaw, pitch.
pub const HOME: (f32, f32) = (-0.45, 0.32);
/// Studio's orbit rate: radians per point dragged.
pub const ORBIT_RATE: f32 = 0.009;
/// Studio's arrow-key step.
const KEY_STEP: f32 = 0.14;
/// Room left around the bike by Fit view, as the 2D views.
const FIT_MARGIN: f32 = 24.0;
const COMPASS: f32 = 76.0;
const BUTTON: f32 = 30.0;

/// An orthographic camera: the view direction (yaw about Z, pitch above the
/// horizon), the scale in points per millimetre and where the pivot sits on
/// screen (offset from the canvas centre).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub ppm: f32,
    pub target: [f32; 3],
    pub offset: Vec2,
}

/// The camera's frame for one canvas: screen right, up and toward the viewer.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub toward: [f32; 3],
    pub ppm: f32,
    /// The pivot (`target`) on screen.
    pub origin: Pos2,
    pub target: [f32; 3],
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Yaw turns the bike about Z as Studio's shader does; at yaw and pitch 0 the
/// viewer looks along +Y at the side, +X to the right and Z up.
pub fn basis(yaw: f32, pitch: f32) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let (s, c) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let right = [c, -s, 0.0];
    let up = [s * sp, c * sp, cp];
    let toward = [-s * cp, -c * cp, sp];
    (right, up, toward)
}

impl View {
    pub fn new(cam: &Camera, work: Rect) -> Self {
        let (right, up, toward) = basis(cam.yaw, cam.pitch);
        Self { right, up, toward, ppm: cam.ppm, origin: work.center() + cam.offset, target: cam.target }
    }

    /// Screen position and depth toward the viewer (larger is nearer).
    pub fn project(&self, p: [f32; 3]) -> (Pos2, f32) {
        let d = sub(p, self.target);
        (self.origin + vec2(dot(self.right, d), -dot(self.up, d)) * self.ppm, dot(self.toward, d))
    }

    /// A world direction on screen (unit length per millimetre).
    pub fn direction(&self, d: [f32; 3]) -> Vec2 {
        vec2(dot(self.right, d), -dot(self.up, d))
    }
}

/// The eight corners of a box.
fn corners(min: [f32; 3], max: [f32; 3]) -> [[f32; 3]; 8] {
    std::array::from_fn(|i| {
        [if i & 1 == 0 { min[0] } else { max[0] }, if i & 2 == 0 { min[1] } else { max[1] }, if i & 4 == 0 { min[2] } else { max[2] }]
    })
}

/// The screen box of a world box.
fn screen_box(view: &View, min: [f32; 3], max: [f32; 3]) -> Rect {
    let mut r = Rect::NOTHING;
    for c in corners(min, max) {
        r.extend_with(view.project(c).0);
    }
    r
}

impl Camera {
    /// Fit the box into `area` (screen) with the current orientation.
    pub fn fit(yaw: f32, pitch: f32, min: [f32; 3], max: [f32; 3], area: Rect, work: Rect) -> Self {
        let target = [0, 1, 2].map(|i| (min[i] + max[i]) / 2.0);
        let mut cam = Self { yaw, pitch, ppm: 1.0, target, offset: Vec2::ZERO };
        // In millimetres around the pivot.
        let unit = screen_box(&View::new(&cam, work), min, max);
        let room = area.shrink(FIT_MARGIN);
        let ppm = (room.width().max(40.0) / unit.width().max(1e-3)).min(room.height().max(40.0) / unit.height().max(1e-3));
        cam.ppm = ppm.clamp(1e-4, 1e4);
        // Centre the projected box in the area.
        let centre = (unit.center() - work.center()) * cam.ppm;
        cam.offset = area.center() - work.center() - centre;
        cam
    }

    /// Zoom by `factor` keeping the point under `at` where it is.
    pub fn zoom_at(&mut self, work: Rect, at: Pos2, factor: f32) {
        let factor = (self.ppm * factor).clamp(1e-4, 1e4) / self.ppm;
        let origin = work.center() + self.offset;
        let origin = at + (origin - at) * factor;
        self.offset = origin - work.center();
        self.ppm *= factor;
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw += dx;
        self.pitch = (self.pitch + dy).clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);
    }
}

/// The section plane (`cad-preview.js: updateSection`): normal axis (0 X, 1 Y,
/// 2 Z), position in millimetres, and which side is kept.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Section {
    pub on: bool,
    pub axis: usize,
    pub position: f32,
    pub reversed: bool,
}

impl Section {
    /// `(normal, w)`: a point is cut away when `normal · p > w` (Studio's
    /// `sectionPlane`, in model millimetres).
    pub fn plane(&self) -> Option<([f32; 3], f32)> {
        if !self.on {
            return None;
        }
        let dir = if self.reversed { -1.0 } else { 1.0 };
        let mut n = [0.0; 3];
        n[self.axis.min(2)] = dir;
        Some((n, dir * self.position))
    }
}

/// A measured point: a body or whole-mesh extreme (Studio's choices) or a
/// vertex picked on the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    /// `which`: 0 minimum X, 1 maximum X, 2 minimum Y, … (Studio's option values).
    Extreme {
        body: Option<usize>,
        which: usize,
    },
    Vertex {
        body: usize,
        at: [f32; 3],
    },
}

impl Pick {
    pub fn point(&self, m: &Model) -> Option<[f32; 3]> {
        match *self {
            Pick::Extreme { body, which } => {
                let ext = match body {
                    Some(b) => &m.bodies.get(b)?.extrema,
                    None => &m.extrema,
                };
                ext.get(which).copied()
            }
            Pick::Vertex { at, .. } => Some(at),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Measure {
    pub a: Option<Pick>,
    pub b: Option<Pick>,
}

/// Distance and deltas as Studio computes them (single-precision points, double
/// arithmetic): `(b − a, |b − a|)`.
pub fn distance(a: [f32; 3], b: [f32; 3]) -> ([f64; 3], f64) {
    let d = [0, 1, 2].map(|i| f64::from(b[i]) - f64::from(a[i]));
    (d, (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt())
}

impl Measure {
    pub fn points(&self, m: &Model) -> (Option<[f32; 3]>, Option<[f32; 3]>) {
        (self.a.and_then(|p| p.point(m)), self.b.and_then(|p| p.point(m)))
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Fit {
    All,
    Body(String),
}

/// What the cached section outline was cut for: axis, position bits, side, style.
type OutlineKey = (usize, u32, bool, u64);

/// The frame-rate run (`BIKECRAFT_ORBIT=<frames>`, or `?orbit=<frames>` on the
/// web): orbit every frame, then report the frame rate.
#[derive(Clone, Debug, Default)]
struct Bench {
    frames: usize,
    dts: Vec<f32>,
    done: bool,
}

/// The frame-rate run's screenshot (native `BIKECRAFT_ORBIT_SHOT=<file.bmp>`):
/// the frame as the GPU drew it, as an uncompressed 32-bit BMP (no encoder needed).
#[cfg(not(target_family = "wasm"))]
fn write_bmp(path: &str, image: &egui::ColorImage) -> std::io::Result<()> {
    let [w, h] = image.resolution();
    let size = 54 + w * h * 4;
    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(b"BM");
    for v in [size as u32, 0, 54, 40, w as u32, (-(h as i32)) as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    for v in [0u32, (w * h * 4) as u32, 2835, 2835, 0, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for p in image.pixels() {
        out.extend_from_slice(&[p.b(), p.g(), p.r(), 255]);
    }
    std::fs::write(path, out)
}

/// Per project tab state of the 3D view (`Doc::model`): camera, mesh for the
/// current revision, visibility, selection, section and measurement. View state
/// only: never saved, never an undo step.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// `None` fits on the next frame.
    pub camera: Option<Camera>,
    pub model: Option<Arc<Model>>,
    /// The core's message when the mesh cannot be built.
    pub error: Option<String>,
    mesh_key: Option<String>,
    /// Hidden bodies, by id.
    pub hidden: BTreeSet<String>,
    pub selected: Option<String>,
    pub section: Section,
    pub measure: Measure,
    /// A position typed in the Section panel: its Apply sees the app read-only,
    /// so it leaves the value here for the canvas.
    pub typed_position: Cell<Option<f32>>,
    /// The vertex the pointer would pick while measuring.
    pub hover: Option<[f32; 3]>,
    /// Bumped when colours, visibility or selection change (GPU buffers follow).
    pub style: u64,
    fit: Option<Fit>,
    seen_sel: Option<String>,
    /// What the P5 panels show, to refresh their fields when the canvas changes it.
    shown: String,
    outline: Option<(OutlineKey, Arc<Vec<[f32; 3]>>)>,
    bench: Bench,
}

impl State {
    /// Fit the visible bodies on the next frame (Fit view).
    pub fn request_fit(&mut self) {
        self.fit = Some(Fit::All);
    }

    /// Forget the measured points and the hovered vertex (Esc, Clear).
    pub fn clear_measure(&mut self) {
        self.measure = Measure::default();
        self.hover = None;
    }

    /// Zoom by `factor` around the pivot (the canvas controls, ⌘+ and ⌘−).
    pub fn zoom(&mut self, factor: f32) {
        if let Some(c) = self.camera.as_mut() {
            c.ppm = (c.ppm * factor).clamp(1e-4, 1e4);
        }
    }

    /// Fit one body on the next frame.
    pub fn frame_body(&mut self, id: &str) {
        self.fit = Some(Fit::Body(id.to_string()));
    }

    pub fn visible(&self, m: &Model, b: usize) -> bool {
        m.bodies.get(b).is_some_and(|body| !self.hidden.contains(&body.id))
    }

    /// Show or hide a body.
    pub fn set_visible(&mut self, id: &str, on: bool) {
        let changed = if on { self.hidden.remove(id) } else { self.hidden.insert(id.to_string()) };
        if changed {
            self.style += 1;
            self.outline = None;
        }
    }

    pub fn show_all(&mut self) {
        if !self.hidden.is_empty() {
            self.hidden.clear();
            self.style += 1;
            self.outline = None;
        }
    }

    pub fn select(&mut self, id: Option<String>) {
        if self.selected != id {
            self.selected = id;
            self.style += 1;
        }
    }

    /// Turn to a standard view (yaw, pitch) and fit.
    pub fn look(&mut self, yaw: f32, pitch: f32) {
        if let Some(c) = self.camera.as_mut() {
            c.yaw = yaw;
            c.pitch = pitch;
        } else {
            self.camera = Some(Camera { yaw, pitch, ppm: 1.0, target: [0.0; 3], offset: Vec2::ZERO });
        }
        self.request_fit();
    }

    /// Turn the section on or off; the first time, Studio's start: Z through the middle.
    pub fn set_section(&mut self, on: bool) {
        if on && !self.section.on && self.section == Section::default() {
            self.section.axis = 2;
            self.centre_section();
        }
        self.section.on = on;
    }

    /// Studio's `setSectionAxis`: the plane through the middle of the model on that axis.
    pub fn set_axis(&mut self, axis: usize) {
        self.section.axis = axis.min(2);
        self.centre_section();
    }

    fn centre_section(&mut self) {
        if let Some(m) = &self.model {
            let a = self.section.axis;
            self.section.position = ((m.first[a] + m.last[a]) / 2.0) as f32;
        }
    }

    /// The section position, kept inside the model's range on its axis.
    pub fn set_position(&mut self, position: f32) {
        let p = match &self.model {
            Some(m) => position.clamp(m.first[self.section.axis] as f32, m.last[self.section.axis] as f32),
            None => position,
        };
        self.section.position = p;
    }

    /// The section outline for the visible bodies, cached per plane.
    pub fn outline(&mut self) -> Option<Arc<Vec<[f32; 3]>>> {
        let m = self.model.clone()?;
        let s = self.section;
        if !s.on {
            return None;
        }
        let key = (s.axis, s.position.to_bits(), s.reversed, self.style);
        if let Some((k, segs)) = &self.outline {
            if *k == key {
                return Some(segs.clone());
            }
        }
        let segs = Arc::new(m.section(s.axis, f64::from(s.position), |b| self.visible(&m, b)));
        self.outline = Some((key, segs.clone()));
        Some(segs)
    }

    /// The named standard view the camera shows, if any.
    pub fn standard_view(&self) -> Option<&'static str> {
        let c = self.camera?;
        let yaw = c.yaw.rem_euclid(std::f32::consts::TAU);
        VIEWS.iter().find(|(_, y, p)| (y.rem_euclid(std::f32::consts::TAU) - yaw).abs() < 1e-4 && (p - c.pitch).abs() < 1e-4).map(|v| v.0)
    }

    /// Visible bodies' box.
    fn visible_bounds(&self, m: &Model) -> Option<([f32; 3], [f32; 3])> {
        let mut out: Option<([f32; 3], [f32; 3])> = None;
        for (_, b) in m.bodies.iter().enumerate().filter(|(i, _)| self.visible(m, *i)) {
            out = Some(match out {
                None => (b.min, b.max),
                Some((lo, hi)) => ([0, 1, 2].map(|k| lo[k].min(b.min[k])), [0, 1, 2].map(|k| hi[k].max(b.max[k]))),
            });
        }
        out
    }
}

/// The standard views: id (label key `m3d_view_<id>`), yaw, pitch. The bike runs
/// along +X with its right (drive) side toward −Y.
pub const VIEWS: &[(&str, f32, f32)] = &[
    ("iso", HOME.0, HOME.1),
    ("right", 0.0, 0.0),
    ("left", std::f32::consts::PI, 0.0),
    ("front", -std::f32::consts::FRAC_PI_2, 0.0),
    ("rear", std::f32::consts::FRAC_PI_2, 0.0),
    ("top", 0.0, std::f32::consts::FRAC_PI_2),
    ("bottom", 0.0, -std::f32::consts::FRAC_PI_2),
];

/// Build the mesh for the tab's current revision (once per revision).
pub fn load(app: &mut BikeCraftApp) {
    if !app.has_doc() {
        return;
    }
    // The cope switch (#265) is part of the key: toggling it rebuilds the mesh.
    let key = crate::forms::genera::revision(app);
    if app.doc().model.mesh_key.as_deref() == Some(key.as_str()) {
        return;
    }
    let Some(result) = crate::forms::genera::preview(app) else {
        let loading = app.lang().t("genera.running").to_string();
        let st = &mut app.doc_mut().model;
        st.model = None;
        st.mesh_key = None;
        st.error = Some(loading);
        return;
    };
    let result = result.and_then(Model::from_preview);
    let pad = crate::app::env("orbit_tris").and_then(|v| v.parse::<usize>().ok());
    let st = &mut app.doc_mut().model;
    st.mesh_key = Some(key);
    st.outline = None;
    st.style += 1;
    match result {
        Ok(mut m) => {
            if let Some(n) = pad {
                m = padded(m, n);
            }
            let m = Arc::new(m);
            let keep = |p: &Option<Pick>| match p {
                Some(Pick::Extreme { body, which }) => {
                    body.is_none_or(|b| b < m.bodies.len()).then_some(Pick::Extreme { body: *body, which: *which })
                }
                _ => None,
            };
            st.measure = Measure { a: keep(&st.measure.a), b: keep(&st.measure.b) };
            st.hidden.retain(|id| m.bodies.iter().any(|b| &b.id == id));
            if st.selected.as_ref().is_some_and(|id| !m.bodies.iter().any(|b| &b.id == id)) {
                st.selected = None;
            }
            st.model = Some(m);
            st.error = None;
        }
        Err(e) => {
            st.model = None;
            st.error = Some(e);
        }
    }
}

/// Each cause of a refused frame: its text and the panel that changes it.
pub(crate) fn cause_panel(message: &str) -> Option<(&'static str, &'static str)> {
    Some(match bikecraft_core::cad::scope_cause(message)? {
        ScopeCause::RearTriangle => ("cad.cause.rear_triangle", "rear_triangle"),
        ScopeCause::DrilledBridge => ("cad.cause.bridge", "rear_triangle"),
        ScopeCause::TubeProfile => ("cad.cause.profile", "profile"),
    })
}

fn open_label(lang: crate::i18n::Lang, cmd: &'static str) -> String {
    let panel = crate::commands::find(cmd).map_or(cmd, |c| c.label(lang));
    lang.f("cad.open", &[("panel", panel)])
}

/// The card in place of the model (#268): what is missing from the 3D model
/// and why, in the interface language, with a button to the panel that changes
/// each cause. Other errors show the core's message under a general line. The
/// text wraps and the card scrolls when it is taller than the area.
fn refusal(app: &mut BikeCraftApp, ui: &mut Ui, area: Rect) -> Rect {
    let t = app.tokens;
    let lang = app.lang();
    let st = &app.doc().model;
    let pad = 20.0;
    let width = area.width().min(420.0);
    let card_ui = |ui: &mut Ui| -> Option<&'static str> {
        let mut open = None;
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            bikecraft_ui_kit::icons::paint(ui, r, "box", t.accent);
        });
        ui.add(
            egui::Label::new(egui::RichText::new(lang.t("cad.unavailable")).font(theme::font_semibold(size::FONT_SUBTITLE)).color(t.text))
                .wrap(),
        );
        if let Some((text, cmd)) = st.error.as_deref().and_then(cause_panel) {
            ui.add(egui::Label::new(egui::RichText::new(lang.t(text)).size(size::FONT_BODY).color(t.text)).wrap());
            if widgets::wide_button(ui, &open_label(lang, cmd), true).clicked() {
                open = Some(cmd);
            }
        } else {
            ui.add(egui::Label::new(egui::RichText::new(lang.t("cad.cause.other")).size(size::FONT_BODY).color(t.text)).wrap());
            if let Some(e) = &st.error {
                ui.add(egui::Label::new(egui::RichText::new(e).size(size::FONT_SMALL).color(t.text_dim)).wrap());
            }
        }
        open
    };
    // The content's height from the last frame sizes the card, centred in the area.
    let key = Id::NULL.with("cad-refusal-height");
    let measured = ui.ctx().memory(|m| m.data.get_temp::<f32>(key)).unwrap_or(150.0);
    let height = (measured + 2.0 * pad).min(area.height() - 16.0).max(80.0);
    let card = Rect::from_center_size(area.center(), vec2(width, height));
    widgets::paint_card(ui, card, &t);
    let inner = card.shrink(pad);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(inner.expand2(vec2(4.0, 4.0)));
    let out = egui::ScrollArea::vertical().id_salt("cad-refusal").auto_shrink([false, true]).show(&mut child, card_ui);
    let content = out.content_size.y;
    if (content - measured).abs() > 0.5 {
        ui.ctx().memory_mut(|m| m.data.insert_temp(key, content));
        ui.ctx().request_discard("CAD refusal card height");
    }
    if let Some(cmd) = out.inner {
        app.open_command(cmd);
    }
    card
}

/// The frame-rate run's mesh: copies of the bikes side by side until it has at
/// least `triangles` triangles.
fn padded(m: Model, triangles: usize) -> Model {
    let mut out = m.clone();
    let width = (m.last[1] - m.first[1]) as f32 + 200.0;
    let mut k = 1;
    while out.triangles() < triangles && m.triangles() > 0 {
        let base = out.vertices.len() as u32;
        let shift = width * k as f32;
        out.vertices.extend(m.vertices.iter().map(|v| [v[0], v[1] + shift, v[2], v[3], v[4], v[5]]));
        for b in &m.bodies {
            let start = out.indices.len();
            out.indices.extend(m.indices[b.start..b.start + b.count].iter().map(|i| i + base));
            let mv = |p: [f32; 3]| [p[0], p[1] + shift, p[2]];
            out.bodies.push(Body {
                id: format!("{}#{k}", b.id),
                min: mv(b.min),
                max: mv(b.max),
                extrema: b.extrema.map(mv),
                start,
                ..b.clone()
            });
        }
        out.last[1] += f64::from(width);
        k += 1;
    }
    out
}

/// The rects the canvas's own controls take: the compass top right of the
/// uncovered area, the view controls in a column under it (or in a row to its
/// left when the area is short), the section slider at the bottom. On a very
/// small area (the parameter panel docked as a sheet) the compass shrinks, then
/// the controls and the compass give way, the slider last.
pub struct Overlay {
    pub compass: Option<Rect>,
    pub controls: Option<Rect>,
    pub vertical: bool,
    pub slider: Option<Rect>,
}

impl Overlay {
    pub fn layout(fit_area: Rect, section: bool) -> Self {
        let h = fit_area.height();
        let slider_h = if section && h >= 56.0 { 56.0 } else { 0.0 };
        let slider = (slider_h > 0.0).then(|| {
            let w = (fit_area.width() - 24.0).clamp(160.0, 460.0).min(fit_area.width() - 8.0);
            Rect::from_min_size(pos2(fit_area.center().x - w / 2.0, fit_area.bottom() - 8.0 - 40.0), vec2(w, 40.0))
        });
        let side = COMPASS.min(h - 24.0 - slider_h);
        if side < 40.0 {
            return Self { compass: None, controls: None, vertical: false, slider };
        }
        let compass = Rect::from_min_size(pos2(fit_area.right() - 12.0 - side, fit_area.top() + 12.0), vec2(side, side));
        let long = CONTROLS.len() as f32 * (BUTTON + 2.0) + 6.0;
        let short = BUTTON + 8.0;
        let vertical = compass.bottom() + 8.0 + long + 8.0 + slider_h <= fit_area.bottom();
        let controls = if vertical {
            Some(Rect::from_min_size(pos2(compass.center().x - short / 2.0, compass.bottom() + 8.0), vec2(short, long)))
        } else {
            let fits =
                compass.left() - 8.0 - long >= fit_area.left() + 8.0 && fit_area.top() + 12.0 + short + 8.0 + slider_h <= fit_area.bottom();
            fits.then(|| Rect::from_min_size(pos2(compass.left() - 8.0 - long, compass.top()), vec2(long, short)))
        };
        Self { compass: Some(compass), controls, vertical, slider }
    }

    pub fn rects(&self) -> Vec<Rect> {
        self.compass.iter().chain(&self.controls).chain(&self.slider).copied().collect()
    }

    /// Where Fit view puts the bike: the uncovered area without the compass's
    /// column (or its band, when the controls lie in a row).
    pub fn fit_room(&self, fit_area: Rect) -> Rect {
        let mut r = fit_area;
        let Some(compass) = self.compass else { return r };
        if self.vertical || self.controls.is_none() {
            r.max.x = (compass.left() - 4.0).max(r.min.x + 80.0);
        } else {
            r.min.y = (compass.bottom() + 4.0).min(r.max.y - 40.0);
        }
        r
    }
}

/// The view controls under the compass: id, icon, tooltip key.
const CONTROLS: &[(&str, &str, &str)] = &[
    ("fit", "scan", "fit_view"),
    ("home", "house", "cadPreview.reset"),
    ("zoom_in", "zoom-in", "zoom_in"),
    ("zoom_out", "zoom-out", "zoom_out"),
    ("section", "bc-section-view", "cadPreview.section.enable"),
    ("measure", "bc-dimension", "cmd.measure3d"),
];

/// Draw the 3D canvas over `work`; `fit_area` is the area the panels leave
/// uncovered (where Fit view frames the bike); `covered` the panels and bars.
pub fn show(app: &mut BikeCraftApp, ui: &mut Ui, work: Rect, fit_area: Rect, covered: &[Rect]) {
    let t: Tokens = app.tokens;
    paint_gradient(ui, work, t.viewport_top, t.viewport_bottom);
    load(app);
    bench_project(app);
    let Some(model) = app.doc().model.model.clone() else {
        if app.doc().model.mesh_key.is_none() {
            ui.painter().text(
                fit_area.center(),
                egui::Align2::CENTER_CENTER,
                app.lang().t("genera.running"),
                theme::font(size::FONT_BODY),
                t.text,
            );
            app.probe.sheet = None;
            return;
        }
        app.probe.sheet = Some(refusal(app, ui, fit_area));
        return;
    };
    follow_panel(app);
    {
        // Esc clears the measurement in the shell's key handling ([`State::clear_measure`]).
        let st = &mut app.doc_mut().model;
        if let Some(p) = st.typed_position.take() {
            st.set_position(p);
        }
    }
    let mut note = crate::forms::modello::omitted_note(app.lang(), &model.omitted);
    if model.omitted.iter().any(|id| id == "sliding_dropouts") {
        if let (Some(note), Some(key)) = (&mut note, crate::forms::componenti::deferred::slider_legend(app)) {
            note.push_str(" · ");
            note.push_str(&key);
        }
    }
    let mut targets = Vec::new();
    for omission in &model.omitted {
        let cmd = match omission.as_str() {
            "sliding_dropouts" | "dropout_plates" | "bridge_brake_holes" => "rear_triangle",
            "seat_sleeve" | "seat_sleeve_lower" => "sleeves",
            _ => continue,
        };
        if !targets.contains(&cmd) {
            targets.push(cmd);
        }
    }
    let mut room = fit_area;
    if note.is_some() {
        let height = if targets.is_empty() {
            76.0
        } else if room.width() < 400.0 {
            160.0
        } else {
            112.0
        };
        room.min.y += (room.height() / 3.0).min(height);
    }
    let overlay = Overlay::layout(room, app.doc().model.section.on);
    let mut blocked = covered.to_vec();
    blocked.extend(overlay.rects());
    let banner = Rect::from_min_max(fit_area.min, room.right_top());
    if note.is_some() {
        blocked.push(banner);
    }

    // Fit: the first time, on Fit view, a standard view or a framed body.
    {
        let st = &mut app.doc_mut().model;
        let fit = st.fit.take().or_else(|| st.camera.is_none().then_some(Fit::All));
        if let Some(fit) = fit {
            let (yaw, pitch) = st.camera.map_or(HOME, |c| (c.yaw, c.pitch));
            let bounds = match &fit {
                Fit::Body(id) => model.bodies.iter().find(|b| &b.id == id).map(|b| (b.min, b.max)),
                Fit::All => None,
            };
            let bounds = bounds.or_else(|| st.visible_bounds(&model)).unwrap_or_else(|| model.bounds());
            st.camera = Some(Camera::fit(yaw, pitch, bounds.0, bounds.1, overlay.fit_room(room), work));
        }
    }

    interact(app, ui, work, &blocked, &model);
    bench(app, ui);

    let st = &mut app.doc_mut().model;
    let cam = st.camera.expect("fitted above");
    let view = View::new(&cam, work);
    let outline = st.outline();
    let st = &app.doc().model;
    let frame = Frame {
        doc: app.doc().id,
        model: model.clone(),
        style: st.style,
        visible: (0..model.bodies.len()).map(|b| st.visible(&model, b)).collect(),
        selected: st.selected.as_ref().and_then(|id| model.bodies.iter().position(|b| &b.id == id)),
        section: st.section,
        outline: outline.clone(),
        view,
        tokens: t,
    };
    let painter = ui.painter().with_clip_rect(work);
    let drawn_on_gpu = app.wgpu.as_ref().is_some_and(|rs| gpu::paint(ui, &painter, rs, work, &frame));
    if !drawn_on_gpu {
        cpu::paint(&painter, work, &frame);
        if let Some(segs) = &outline {
            for pair in segs.as_chunks::<2>().0 {
                painter.line_segment([view.project(pair[0]).0, view.project(pair[1]).0], Stroke::new(1.5, t.accent));
            }
        }
    }
    let shown = app.doc().model.visible_bounds(&model).unwrap_or_else(|| model.bounds());
    app.probe.sheet = Some(screen_box(&view, shown.0, shown.1));

    paint_measure(app, &painter, &view, &model);
    crate::forms::features::paint_outlines(app, &painter, |p| view.project(p).0);
    let markers = crate::forms::features::markers(app);
    crate::forms::features::paint(app, &painter, &markers, |p| view.project(p).0);
    if markers.iter().any(|m| !m.2) {
        let at = room.left_bottom() + vec2(16., -18. - if overlay.slider.is_some() { 56. } else { 0. });
        painter.circle_stroke(at, 4.5, Stroke::new(1.5, t.accent));
        painter.text(at + vec2(10., 0.), Align2::LEFT_CENTER, app.lang().t("section.marker"), theme::font(size::FONT_SMALL), t.text);
    }
    if let Some(note) = note {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(banner.shrink(6.0)));
        egui::Frame::new().fill(t.panel).inner_margin(6).corner_radius(size::RADIUS_MD).show(&mut child, |ui| {
            egui::ScrollArea::vertical().id_salt("cad-omissions").auto_shrink([false, true]).show(ui, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(note).color(t.text)).wrap());
                if !targets.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for cmd in targets {
                            if ui.button(open_label(app.lang(), cmd)).clicked() {
                                app.open_command(cmd);
                            }
                        }
                    });
                }
            });
        });
    }
    if let Some(r) = overlay.compass {
        compass(app, ui, r, &view);
    }
    if let Some(r) = overlay.controls {
        controls(app, ui, r, overlay.vertical);
    }
    if let Some(r) = overlay.slider {
        slider(app, ui, r, &model);
    }
    // The canvas changed what an open P5 panel shows (slider, picks, orbit): its
    // fields follow, so nothing reads as a pending edit.
    let st = &app.doc().model;
    let shown = format!("{:?}{:?}{:?}{:?}{:?}", st.section, st.measure, st.hidden, st.standard_view(), st.error);
    if shown != st.shown {
        app.doc_mut().model.shown = shown;
        if app.panel().is_some_and(|p| matches!(p.cmd, "orbit" | "section" | "measure3d")) {
            app.reset_draft();
        }
    }
}

/// What one frame draws.
pub(crate) struct Frame {
    pub doc: u64,
    pub model: Arc<Model>,
    pub style: u64,
    pub visible: Vec<bool>,
    pub selected: Option<usize>,
    pub section: Section,
    pub outline: Option<Arc<Vec<[f32; 3]>>>,
    pub view: View,
    pub tokens: Tokens,
}

impl Frame {
    /// A body's colour in sRGB fractions: its own, toward the accent when selected.
    pub fn color(&self, b: usize) -> [f32; 3] {
        let body = &self.model.bodies[b];
        let c = body.color.unwrap_or_else(|| theme::srgb(self.tokens.model_materials()[mesh::material(&body.id)]));
        if self.selected == Some(b) {
            let a = theme::srgb(self.tokens.accent);
            [0, 1, 2].map(|i| c[i] * 0.45 + a[i] * 0.55)
        } else {
            c
        }
    }
}

/// A body chosen in the View panel (or by a tree row, which opens it with that
/// body): select it and frame it, once per choice.
fn follow_panel(app: &mut BikeCraftApp) {
    let chosen = app.panel().filter(|p| p.cmd == "orbit").map(|p| p.sel.get("body").cloned().unwrap_or_default());
    let st = &mut app.doc_mut().model;
    if chosen == st.seen_sel {
        return;
    }
    st.seen_sel = chosen.clone();
    if let Some(id) = chosen.filter(|id| !id.is_empty()) {
        st.select(Some(id.clone()));
        st.frame_body(&id);
    }
}

/// Does this wheel event come from a mouse wheel rather than a trackpad? The same
/// rule as the 2D canvases (`workspace.rs`).
fn is_wheel(unit: egui::MouseWheelUnit, delta: Vec2, source: egui::MouseWheelSource) -> bool {
    use egui::{MouseWheelSource as S, MouseWheelUnit as U};
    match source {
        S::Wheel => true,
        S::Trackpad | S::Momentum => false,
        S::Unknown => {
            unit != U::Point || (cfg!(target_family = "wasm") && delta.x == 0.0 && delta.y.abs() >= 50.0 && delta.y.fract() == 0.0)
        }
    }
}

fn interact(app: &mut BikeCraftApp, ui: &Ui, work: Rect, blocked: &[Rect], model: &Model) {
    let resp = ui.interact(work, Id::NULL.with("canvas-3d"), Sense::click_and_drag());
    let typing = ui.ctx().text_edit_focused();
    let space = !typing && ui.input(|i| i.key_down(egui::Key::Space));
    let shift = ui.input(|i| i.modifiers.shift);
    let wheel_zooms = app.settings.wheel == WheelMode::Zoom;
    let hover = ui.input(|i| i.pointer.hover_pos());
    let on_canvas =
        |p: Pos2| work.contains(p) && !blocked.iter().any(|r| r.contains(p)) && ui.ctx().layer_id_at(p).is_none_or(|l| l == ui.layer_id());
    let free = hover.is_some_and(on_canvas);
    let from_canvas = ui.input(|i| i.pointer.press_origin()).is_some_and(on_canvas);
    let pointer = hover.unwrap_or(work.center());
    let (mut zoom, mut pan, mut turn) = (1.0f32, Vec2::ZERO, Vec2::ZERO);
    if free {
        ui.input(|i| {
            zoom *= i.zoom_delta();
            for e in &i.events {
                let egui::Event::MouseWheel { unit, delta, source, modifiers, .. } = e else { continue };
                if modifiers.command || modifiers.ctrl || modifiers.mac_cmd {
                    continue;
                }
                if wheel_zooms && is_wheel(*unit, *delta, *source) {
                    let notches = match unit {
                        egui::MouseWheelUnit::Line => delta.y,
                        egui::MouseWheelUnit::Page => delta.y * 3.0,
                        egui::MouseWheelUnit::Point => delta.y / 100.0,
                    };
                    zoom *= ZOOM_STEP.powf(notches.clamp(-4.0, 4.0));
                } else {
                    pan += match unit {
                        egui::MouseWheelUnit::Point => *delta,
                        egui::MouseWheelUnit::Line => *delta * 40.0,
                        egui::MouseWheelUnit::Page => *delta * work.height(),
                    };
                }
            }
        });
        if !typing {
            ui.input(|i| {
                let k = |key| i.key_pressed(key) && i.modifiers.is_none();
                // Studio's keys: arrows orbit, + and − zoom.
                if k(egui::Key::ArrowLeft) {
                    turn.x -= KEY_STEP;
                }
                if k(egui::Key::ArrowRight) {
                    turn.x += KEY_STEP;
                }
                if k(egui::Key::ArrowUp) {
                    turn.y += KEY_STEP;
                }
                if k(egui::Key::ArrowDown) {
                    turn.y -= KEY_STEP;
                }
                if k(egui::Key::Plus) || k(egui::Key::Equals) {
                    zoom *= ZOOM_STEP;
                }
                if k(egui::Key::Minus) {
                    zoom /= ZOOM_STEP;
                }
            });
        }
    }
    let panning = from_canvas
        && (resp.dragged_by(egui::PointerButton::Middle) || ((space || shift) && resp.dragged_by(egui::PointerButton::Primary)));
    let orbiting = from_canvas && !space && !shift && resp.dragged_by(egui::PointerButton::Primary);
    if panning {
        pan += resp.drag_delta();
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if orbiting {
        turn += resp.drag_delta() * ORBIT_RATE;
        ui.ctx().set_cursor_icon(CursorIcon::AllScroll);
    } else if space && free {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    let measuring = app.panel().is_some_and(|p| p.cmd == "measure3d");
    let markers = crate::forms::features::markers(app);
    let mut feature = None;
    let st = &mut app.doc_mut().model;
    let Some(cam) = st.camera.as_mut() else { return };
    let moved = (zoom - 1.0).abs() >= 1e-4 || pan != Vec2::ZERO || turn != Vec2::ZERO;
    if (zoom - 1.0).abs() >= 1e-4 {
        cam.zoom_at(work, pointer, zoom);
    }
    cam.offset += pan;
    if turn != Vec2::ZERO {
        cam.orbit(turn.x, turn.y);
    }
    if moved {
        ui.ctx().request_repaint();
    }
    let view = View::new(cam, work);
    // Picking: a vertex while measuring, else a body.
    if measuring && free && !resp.dragged() {
        st.hover = pick(model, st, &view, pointer).map(|(_, v)| v);
    } else if !measuring {
        st.hover = None;
    }
    if resp.clicked() && free && !space {
        let hit = pick(model, st, &view, pointer);
        if measuring {
            if let Some((body, at)) = hit {
                let p = Some(Pick::Vertex { body, at });
                st.measure = match st.measure {
                    Measure { a: Some(a), b: None } => Measure { a: Some(a), b: p },
                    _ => Measure { a: p, b: None },
                };
            }
        } else if let Some(key) = crate::forms::features::hit(&markers, pointer, |p| view.project(p).0) {
            // A frame feature marker (#226) wins over the body under it.
            feature = Some(key);
        } else {
            let id = hit.map(|(b, _)| model.bodies[b].id.clone());
            st.select(id.clone());
            st.seen_sel = id.clone();
            if app.panel().is_some_and(|p| p.cmd == "orbit") {
                app.form_select("body", id.unwrap_or_default());
            }
        }
    }
    if let Some(key) = feature {
        crate::forms::features::open(app, &key);
    }
}

/// The front-most visible triangle under `at` (outside the section's cut) and
/// its corner nearest the pointer: (body, vertex).
pub fn pick(model: &Model, st: &State, view: &View, at: Pos2) -> Option<(usize, [f32; 3])> {
    let plane = st.section.plane();
    let mut best: Option<(f32, usize, [f32; 3])> = None;
    for (bi, b) in model.bodies.iter().enumerate() {
        if !st.visible(model, bi) {
            continue;
        }
        for t in b.start / 3..(b.start + b.count) / 3 {
            let tri = model.triangle(t);
            let s = tri.map(|p| view.project(p));
            let (p0, p1, p2) = (s[0].0, s[1].0, s[2].0);
            let area = (p1 - p0).x * (p2 - p0).y - (p1 - p0).y * (p2 - p0).x;
            if area.abs() < 1e-9 {
                continue;
            }
            let w1 = ((at - p0).x * (p2 - p0).y - (at - p0).y * (p2 - p0).x) / area;
            let w2 = ((p1 - p0).x * (at - p0).y - (p1 - p0).y * (at - p0).x) / area;
            let w0 = 1.0 - w1 - w2;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                continue;
            }
            let depth = w0 * s[0].1 + w1 * s[1].1 + w2 * s[2].1;
            if best.is_some_and(|(d, ..)| d >= depth) {
                continue;
            }
            let world = [0, 1, 2].map(|k| w0 * tri[0][k] + w1 * tri[1][k] + w2 * tri[2][k]);
            if plane.is_some_and(|(n, w)| dot(n, world) > w) {
                continue;
            }
            let near = (0..3).min_by(|&i, &j| s[i].0.distance(at).total_cmp(&s[j].0.distance(at))).unwrap_or(0);
            best = Some((depth, bi, tri[near]));
        }
    }
    best.map(|(_, b, v)| (b, v))
}

/// The frame-rate run needs a project the CAD planner accepts: when the open one
/// is refused (the bundled sample has sleeved chainstays), open the bundled
/// Albarda custom M instead.
fn bench_project(app: &mut BikeCraftApp) {
    if crate::app::env("orbit").is_none()
        || app.doc().model.mesh_key.is_none()
        || app.doc().model.model.is_some()
        || app.doc().model.bench.frames > 0
    {
        return;
    }
    app.doc_mut().model.bench.frames = 1;
    let Some(doc) = app.examples.iter().find(|(n, _)| n.contains("custom")).map(|(_, d)| d.clone()) else { return };
    let workspace = app.workspace;
    if app.load(doc, None, "example", true) {
        // Loading opens Progetto; stay in the workspace the run was started in.
        app.workspace = workspace;
        app.doc_mut().model.bench.frames = 1;
        load(app);
    }
}

fn bench(app: &mut BikeCraftApp, ui: &Ui) {
    let Some(frames) = crate::app::env("orbit").and_then(|v| v.parse::<usize>().ok()) else { return };
    let renderer = match &app.wgpu {
        Some(rs) => format!("wgpu {:?}", rs.adapter.get_info().backend),
        None => "cpu".to_string(),
    };
    let triangles = app.doc().model.model.as_ref().map_or(0, |m| m.triangles());
    let dt = ui.input(|i| i.unstable_dt);
    let st = &mut app.doc_mut().model;
    if st.bench.done {
        return;
    }
    if let Some(c) = st.camera.as_mut() {
        c.orbit(0.02, 0.0);
    }
    st.bench.frames += 1;
    #[cfg(not(target_family = "wasm"))]
    if st.bench.frames.is_multiple_of(120) {
        eprintln!("BIKECRAFT_ORBIT frame {} ({triangles} triangles, {renderer})", st.bench.frames);
    }
    // The first 30 frames warm up (pipelines, uploads).
    if st.bench.frames > 30 {
        st.bench.dts.push(dt);
    }
    ui.ctx().request_repaint();
    if st.bench.dts.len() < frames {
        return;
    }
    st.bench.done = true;
    let mut d = st.bench.dts.clone();
    let mean = d.len() as f32 / d.iter().sum::<f32>();
    d.sort_by(f32::total_cmp);
    let p95 = d[(d.len() * 95 / 100).min(d.len() - 1)];
    let report = format!(
        "{{\"frames\":{},\"fps_mean\":{mean:.1},\"fps_p5\":{:.1},\"triangles\":{triangles},\"renderer\":\"{renderer}\",\"size\":[{:.0},{:.0}],\"ppp\":{}}}",
        d.len(),
        1.0 / p95,
        ui.ctx().content_rect().width(),
        ui.ctx().content_rect().height(),
        ui.pixels_per_point()
    );
    #[cfg(not(target_family = "wasm"))]
    {
        println!("BIKECRAFT_ORBIT {report}");
        if let Some(path) = crate::app::env("orbit_shot") {
            let ctx = ui.ctx().clone();
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image| {
                if let Err(e) = write_bmp(&path, &image) {
                    eprintln!("BIKECRAFT_ORBIT screenshot {path}: {e}");
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                ctx.request_repaint();
            })));
        } else {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
    #[cfg(target_family = "wasm")]
    if let Some(w) = web_sys::window() {
        let _ = js_sys::Reflect::set(&w, &"bikecraftOrbit".into(), &report.into());
    }
}

fn paint_measure(app: &BikeCraftApp, painter: &egui::Painter, view: &View, model: &Model) {
    let t = app.tokens;
    let st = &app.doc().model;
    let (a, b) = st.measure.points(model);
    if let Some(h) = st.hover {
        painter.circle_stroke(view.project(h).0, 6.0, Stroke::new(1.5, t.accent));
    }
    let dot_at = |p: [f32; 3], label: &str| {
        let s = view.project(p).0;
        painter.circle(s, 4.5, t.accent, Stroke::new(1.5, t.on_accent));
        painter.text(s + vec2(8.0, -8.0), Align2::LEFT_BOTTOM, label, theme::font_semibold(size::FONT_SMALL), t.accent);
        s
    };
    let sa = a.map(|p| dot_at(p, "1"));
    let sb = b.map(|p| dot_at(p, "2"));
    if let (Some(pa), Some(pb), Some(a), Some(b)) = (sa, sb, a, b) {
        painter.line_segment([pa, pb], Stroke::new(1.5, t.accent));
        let (_, d) = distance(a, b);
        let text = format!("{} mm", app.lang().number(d, 2));
        let g = painter.layout_no_wrap(text, theme::font_semibold(size::FONT_LABEL), t.on_accent);
        let r = Rect::from_center_size(pa.lerp(pb, 0.5), g.size() + vec2(12.0, 6.0));
        painter.rect_filled(r, CornerRadius::same(size::RADIUS_MD), t.accent);
        painter.galley(r.center() - g.size() / 2.0, g, t.on_accent);
    }
}

/// The view compass: the model axes as seen now; a click on an axis looks along it.
fn compass(app: &mut BikeCraftApp, ui: &Ui, rect: Rect, view: &View) {
    let t = app.tokens;
    let lang = app.lang();
    let painter = ui.painter();
    painter.circle(rect.center(), rect.width() / 2.0, t.floating.gamma_multiply(0.9), Stroke::new(1.0, t.border));
    let axes: [([f32; 3], &str, Color32); 3] =
        [([1.0, 0.0, 0.0], "X", t.drawing.frame_muted), ([0.0, 1.0, 0.0], "Y", t.drawing.dimension), ([0.0, 0.0, 1.0], "Z", t.accent)];
    let r = rect.width() / 2.0 - 14.0;
    // Farther tips first, so the nearer ones stay on top.
    let mut tips: Vec<(f32, [f32; 3], String, Color32, bool)> = Vec::new();
    for (d, name, c) in axes {
        for (sign, neg) in [(1.0, false), (-1.0, true)] {
            let dir = d.map(|v| v * sign);
            let label = if neg { format!("−{name}") } else { name.to_string() };
            tips.push((dot(view.toward, dir), dir, label, c, neg));
        }
    }
    tips.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut look = None;
    for (depth, dir, label, c, neg) in &tips {
        let tip = rect.center() + view.direction(*dir) * r;
        if !neg {
            painter.line_segment([rect.center(), tip], Stroke::new(2.0, *c));
        }
        let hit = Rect::from_center_size(tip, vec2(18.0, 18.0));
        let id = Id::NULL.with(("compass", label.as_str()));
        let resp = ui.interact(hit, id, Sense::click());
        let tip_text = lang.f("m3d_look_along", &[("axis", label)]);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip_text));
        let resp = resp.on_hover_text(&tip_text).on_hover_cursor(CursorIcon::PointingHand);
        let fill = if *neg { t.floating } else { *c };
        let alpha = if *depth < -0.2 { 0.55 } else { 1.0 };
        painter.circle(tip, if *neg { 6.0 } else { 8.0 }, fill.gamma_multiply(alpha), Stroke::new(1.0, c.gamma_multiply(alpha)));
        if !neg {
            painter.text(tip, Align2::CENTER_CENTER, label, theme::font_semibold(10.0), t.drawing.bg);
        }
        if resp.hovered() {
            painter.circle_stroke(tip, 10.0, Stroke::new(1.5, t.accent));
        }
        if resp.clicked() {
            look = Some(*dir);
        }
    }
    if let Some(d) = look {
        // Look from that side: the viewer sits on +d.
        let pitch = d[2].clamp(-1.0, 1.0).asin();
        // From above or below the bike runs along the screen, as in the side view.
        let yaw = if d[2].abs() > 0.99 { 0.0 } else { (-d[0]).atan2(-d[1]) };
        app.doc_mut().model.look(yaw, pitch);
    }
}

/// The view controls inside the canvas (SolidCraft style).
fn controls(app: &mut BikeCraftApp, ui: &Ui, rect: Rect, vertical: bool) {
    let t = app.tokens;
    let lang = app.lang();
    widgets::paint_card(ui, rect, &t);
    let section = app.doc().model.section.on;
    let measuring = app.panel().is_some_and(|p| p.cmd == "measure3d");
    for (i, (id, icon, key)) in CONTROLS.iter().enumerate() {
        let step = 4.0 + i as f32 * (BUTTON + 2.0);
        let at = if vertical { pos2(rect.left() + 4.0, rect.top() + step) } else { pos2(rect.left() + step, rect.top() + 4.0) };
        let r = Rect::from_min_size(at, vec2(BUTTON, BUTTON));
        let on = (*id == "section" && section) || (*id == "measure" && measuring);
        if on {
            ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_MD), t.accent_soft);
        }
        let ink = if on { t.accent } else { t.icon };
        let resp = widgets::icon_button_id(ui, Id::NULL.with(("view-3d-control", *id)), r, icon, lang.t(key), ink, t.hover);
        if !resp.clicked() {
            continue;
        }
        let st = &mut app.doc_mut().model;
        match *id {
            "fit" => st.request_fit(),
            "home" => st.look(HOME.0, HOME.1),
            "zoom_in" => st.zoom(ZOOM_STEP),
            "zoom_out" => st.zoom(1.0 / ZOOM_STEP),
            "section" => st.set_section(!section),
            _ => {
                if measuring {
                    app.close_panel();
                } else {
                    app.open_command("measure3d");
                }
            }
        }
    }
}

/// The section slider at the bottom of the uncovered area (Studio's range input).
fn slider(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect, model: &Model) {
    let t = app.tokens;
    let lang = app.lang();
    widgets::paint_card(ui, rect, &t);
    let s = app.doc().model.section;
    let (lo, hi) = (model.first[s.axis] as f32, model.last[s.axis] as f32);
    let mut v = s.position;
    let mut child = ui
        .new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(12.0, 6.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let axis = ["X", "Y", "Z"][s.axis.min(2)];
    child.label(egui::RichText::new(axis).strong().color(t.accent));
    let value_w = 96.0;
    child.spacing_mut().slider_width = (child.available_width() - value_w - 12.0).max(40.0);
    let label = lang.t("cadPreview.section.title");
    let r1 = child.add_enabled(lo < hi, egui::Slider::new(&mut v, lo..=hi).show_value(false));
    r1.widget_info(|| egui::WidgetInfo::slider(true, f64::from(v), label));
    child.add(
        egui::DragValue::new(&mut v)
            .range(lo..=hi)
            .speed(1.0)
            .fixed_decimals(1)
            .custom_formatter(move |v, _| lang.number(v, 1))
            .custom_parser(|text| text.replace(',', ".").parse().ok())
            .suffix(" mm"),
    );
    if (v - s.position).abs() > f32::EPSILON {
        app.doc_mut().model.set_position(v);
    }
}
