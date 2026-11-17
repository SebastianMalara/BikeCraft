//! Read-only preview of a pinned, verified SolidCraft job. No CAD edits or new HTTP routes.
use super::{
    cad_mesh::{self, Mesh, Point},
    cad_raster::{self, Camera, Key, Section},
    jobs,
};
use crate::area::{Cx, Pending};
use eframe::egui;
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

#[derive(Clone, Debug)]
struct Source {
    link: String,
    name: String,
    revision: String,
    stale: bool,
}
fn mesh_link(link: &str) -> bool {
    let Some(token) = link.strip_prefix("/download/").and_then(|s| s.strip_suffix("/mesh")) else {
        return false;
    };
    !token.is_empty()
        && token.len() <= 128
        && token.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}
fn fetch(client: &crate::service::Client, source: Source) -> Result<(Source, Arc<Mesh>), String> {
    if !mesh_link(&source.link) {
        return Err("mesh link".into());
    }
    let bytes = client.call("GET", &source.link, None, None, Duration::from_secs(45))?;
    let source_text = std::str::from_utf8(&bytes).map_err(|_| "mesh text")?;
    let mesh = cad_mesh::parse(source_text)?;
    Ok((source, Arc::new(mesh)))
}
#[derive(Default)]
struct Cancellation(Arc<AtomicBool>);
impl Drop for Cancellation {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}
#[derive(Default)]
pub struct Preview {
    open: bool,
    source: Option<Source>,
    mesh: Option<Arc<Mesh>>,
    loading: Pending<Result<(Source, Arc<Mesh>), String>>,
    rendering: Pending<(Key, Option<egui::ColorImage>)>,
    cancel: Cancellation,
    camera: Camera,
    section: Section,
    points: [usize; 2],
    bodies: [Option<usize>; 2],
    texture: Option<egui::TextureHandle>,
    requested: Option<Key>,
    rendered: Option<Key>,
    failed: bool,
    fixture: Option<Value>,
    options: Value,
    proof_sent: bool,
    epoch: u64,
}
impl Preview {
    pub fn show(&mut self, cx: &mut Cx, job: &jobs::Job) {
        let Some(link) = job.record["download"]["mesh"].as_str().filter(|s| mesh_link(s)) else {
            return;
        };
        self.close();
        self.open = true;
        self.source = Some(Source {
            link: link.into(),
            name: job.name.clone(),
            revision: job.record["input_sha256"].as_str().unwrap_or_default().chars().take(12).collect(),
            stale: job.stale(cx.project.document()),
        });
        self.retry(cx);
    }
    pub fn show_fixture(&mut self, payload: Value) {
        self.close();
        self.open = true;
        self.fixture = Some(payload);
    }
    fn close(&mut self) {
        self.cancel.0.store(true, Ordering::Relaxed);
        *self = Self::default();
    }
    fn retry(&mut self, cx: &mut Cx) {
        self.cancel.0.store(true, Ordering::Relaxed);
        self.cancel = Cancellation(Arc::new(AtomicBool::new(false)));
        self.loading = Pending::default();
        self.rendering = Pending::default();
        self.mesh = None;
        self.texture = None;
        self.requested = None;
        self.rendered = None;
        self.failed = false;
        self.proof_sent = false;
        let Some(source) = self.source.clone() else {
            if self.options["job_id"].is_string() {
                self.fixture = Some(self.options.clone());
            } else {
                self.failed = true;
            }
            return;
        };
        match cx.host.client(cx.tr) {
            Ok(client) => self.loading.start(cx.egui, move || fetch(&client, source)),
            Err(_) => self.failed = true,
        }
    }
    fn loaded(&mut self, source: Source, mesh: Arc<Mesh>) {
        static EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        self.epoch = EPOCH.fetch_add(1, Ordering::Relaxed);
        self.source = Some(source);
        self.section = Section { position: (mesh.first[2] + mesh.last[2]) / 2., ..Default::default() };
        self.camera = Camera::default();
        self.points = [0, 1];
        self.bodies = [None, None];
        self.mesh = Some(mesh);
        if let Some(mesh) = &self.mesh {
            if let Some(axis) = self.options["section"]["axis"].as_u64().filter(|a| *a < 3) {
                self.section.enabled = true;
                self.section.axis = axis as usize;
                self.section.position = self.options["section"]["position"]
                    .as_f64()
                    .filter(|p| p.is_finite())
                    .unwrap_or((mesh.first[axis as usize] + mesh.last[axis as usize]) / 2.)
                    .clamp(mesh.first[axis as usize], mesh.last[axis as usize]);
                self.section.reversed = self.options["section"]["reversed"] == true;
            }
            for i in 0..2 {
                self.points[i] =
                    self.options["points"][i].as_u64().filter(|v| *v < 6).map_or(self.points[i], |v| v as usize);
                self.bodies[i] = self.options["bodies"][i]
                    .as_u64()
                    .filter(|v| (*v as usize) < mesh.bodies.len())
                    .map(|v| v as usize);
            }
        }
    }
    pub fn poll(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        if !super::capabilities::current(cx.egui).cad {
            self.close();
            return;
        }
        if !self.loading.busy() && cx.host.client(cx.tr).is_ok() {
            if let Some(payload) = self.fixture.take() {
                self.options = payload.clone();
                let id = payload["job_id"].as_str().unwrap_or_default().to_string();
                if !jobs::valid_job_id(&id) {
                    self.failed = true;
                } else {
                    let client = cx.host.client(cx.tr).unwrap();
                    let name = payload["name"].as_str().unwrap_or(cx.project.name()).to_string();
                    let stale = payload.get("document").is_some_and(|d| d != cx.project.document());
                    self.loading.start(cx.egui, move || {
                        let record = jobs::status(&client, &id)?;
                        if record["status"] != "complete" {
                            return Err("mesh job incomplete".into());
                        }
                        let source = Source {
                            link: record["download"]["mesh"].as_str().unwrap_or_default().into(),
                            name,
                            revision: record["input_sha256"].as_str().unwrap_or_default().chars().take(12).collect(),
                            stale,
                        };
                        fetch(&client, source)
                    });
                }
            }
        }
        if let Some(reply) = self.loading.take() {
            match reply {
                Ok((source, mesh)) => self.loaded(source, mesh),
                Err(_) => {
                    self.failed = true;
                    crate::smoke::proof_result(&json!({"ok":false,"error":"cadPreview.failed"}));
                }
            }
        }
        if let Some((key, image)) = self.rendering.take() {
            if self.requested == Some(key) {
                if let Some(image) = image {
                    self.texture = Some(cx.egui.load_texture("cad-preview", image, egui::TextureOptions::LINEAR));
                    self.rendered = Some(key);
                    if !self.proof_sent {
                        if let Some(mesh) = &self.mesh {
                            let (a, b) = self.vertices(mesh);
                            crate::smoke::proof_result(
                                &json!({"ok":true,"triangles":mesh.triangles.len(),"bodies":mesh.bodies.len(),"a":a,"b":b,"distance":cad_mesh::distance(a,b),"section":self.section.enabled}),
                            );
                            self.proof_sent = true;
                        }
                    }
                }
            }
        }
    }
    fn vertices(&self, mesh: &Mesh) -> (Point, Point) {
        let p = |i: usize| {
            self.bodies[i].and_then(|b| mesh.bodies.get(b)).map_or(&mesh.extrema, |b| &b.extrema)[self.points[i]]
        };
        (p(0), p(1))
    }
    fn viewport(&mut self, ui: &mut egui::Ui, cx: &Cx, mesh: Arc<Mesh>) {
        let height = if self.section.enabled {
            (ui.ctx().viewport_rect().height() * 0.42).clamp(170., 470.)
        } else {
            (ui.ctx().viewport_rect().height() * 0.52).clamp(220., 560.)
        };
        let size = egui::vec2(ui.available_width(), height);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Image, ui.is_enabled(), cx.t("cadPreview.canvas"))
        });
        if response.clicked() || response.drag_started() {
            response.request_focus();
        }
        if response.dragged_by(egui::PointerButton::Primary) {
            let d = ui.input(|i| i.pointer.delta());
            self.camera.rotate(d.x as f64 * 0.009, d.y as f64 * 0.009);
        }
        if response.has_focus() {
            ui.input_mut(|input| {
                for (key, x, y) in [
                    (egui::Key::ArrowLeft, -0.14, 0.),
                    (egui::Key::ArrowRight, 0.14, 0.),
                    (egui::Key::ArrowUp, 0., 0.14),
                    (egui::Key::ArrowDown, 0., -0.14),
                ] {
                    if input.consume_key(egui::Modifiers::NONE, key) {
                        self.camera.rotate(x, y);
                    }
                }
                if input.consume_key(egui::Modifiers::NONE, egui::Key::Plus)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::Equals)
                {
                    self.camera.scale(1.2);
                }
                if input.consume_key(egui::Modifiers::NONE, egui::Key::Minus) {
                    self.camera.scale(1. / 1.2);
                }
                if input.consume_key(egui::Modifiers::NONE, egui::Key::Num0) {
                    self.camera = Camera::default();
                }
            });
        }
        let cursor = if response.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab };
        response.on_hover_text(cx.t("cadPreview.help")).on_hover_cursor(cursor);
        let ratio = ui.ctx().pixels_per_point().min(2.) as f64;
        let key = Key {
            camera: self.camera,
            section: self.section,
            size: [
                (rect.width() as f64 * ratio).round().clamp(1., 4096.) as usize,
                (rect.height() as f64 * ratio).round().clamp(1., 4096.) as usize,
            ],
        };
        self.requested = Some(key);
        if self.rendered != Some(key) && !self.rendering.busy() {
            let cancel = self.cancel.0.clone();
            self.rendering.start(cx.egui, move || (key, cad_raster::render(&mesh, key, &cancel)));
        }
        ui.painter().rect_filled(rect, 0., egui::Color32::from_rgb(240, 246, 242));
        if let Some(texture) = &self.texture {
            ui.painter().image(
                texture.id(),
                rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                egui::Color32::WHITE,
            );
        }
    }
    fn form(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        if let Some(source) = &self.source {
            ui.label(
                [source.name.as_str(), source.revision.as_str()]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · "),
            );
            if source.stale {
                ui.weak(cx.t("build.staleResults"));
            }
        }
        ui.label(cx.t("cadPreview.help"));
        if self.failed {
            ui.label(cx.t("cadPreview.failed"));
            if ui.button(cx.t("common.retry")).clicked() {
                self.retry(cx);
            }
        } else if let Some(mesh) = self.mesh.clone() {
            self.viewport(ui, cx, mesh.clone());
            ui.label(cx.t("cadPreview.ready"));
            egui::CollapsingHeader::new(cx.t("cadPreview.section.title"))
                .id_salt(("cad-section", self.epoch))
                .default_open(self.section.enabled)
                .show(ui, |ui| {
                    ui.checkbox(&mut self.section.enabled, cx.t("cadPreview.section.enable"));
                    if self.section.enabled {
                        ui.label(cx.t("cadPreview.section.axis"));
                        let old = self.section.axis;
                        egui::ComboBox::from_id_salt("cad-section-axis")
                            .selected_text(cx.t([
                                "cadPreview.section.x",
                                "cadPreview.section.y",
                                "cadPreview.section.z",
                            ][old]))
                            .show_ui(ui, |ui| {
                                for (axis, key) in
                                    ["cadPreview.section.x", "cadPreview.section.y", "cadPreview.section.z"]
                                        .iter()
                                        .enumerate()
                                {
                                    ui.selectable_value(&mut self.section.axis, axis, cx.t(key));
                                }
                            });
                        let a = self.section.axis;
                        if a != old {
                            self.section.position = (mesh.first[a] + mesh.last[a]) / 2.;
                        }
                        ui.label(cx.t("cadPreview.section.position"));
                        let response = ui.add_enabled(
                            mesh.first[a] != mesh.last[a],
                            egui::Slider::new(&mut self.section.position, mesh.first[a]..=mesh.last[a])
                                .show_value(false)
                                .clamping(egui::SliderClamping::Always),
                        );
                        // Studio omits the outline while dragging and recomputes it on commit.
                        self.section.outline = !response.dragged();
                        ui.label(cx.tr.f(
                            "cadPreview.section.value",
                            &[("position", &super::text::number(self.section.position, 2, cx.tr.language()))],
                        ));
                        ui.checkbox(&mut self.section.reversed, cx.t("cadPreview.section.reverse"));
                    }
                });
            egui::CollapsingHeader::new(cx.t("cadPreview.measure.title"))
                .id_salt(("cad-measure", self.epoch))
                .default_open(!self.options.is_null())
                .show(ui, |ui| {
                    ui.label(cx.t("cadPreview.measure.help"));
                    for i in 0..2 {
                        ui.label(cx.t(if i == 0 { "cadPreview.measure.a" } else { "cadPreview.measure.b" }));
                        const KEYS: [&str; 6] = [
                            "cadPreview.measure.xmin",
                            "cadPreview.measure.xmax",
                            "cadPreview.measure.ymin",
                            "cadPreview.measure.ymax",
                            "cadPreview.measure.zmin",
                            "cadPreview.measure.zmax",
                        ];
                        egui::ComboBox::from_id_salt(("cad-vertex", i))
                            .selected_text(cx.t(KEYS[self.points[i]]))
                            .show_ui(ui, |ui| {
                                for (n, key) in KEYS.iter().enumerate() {
                                    ui.selectable_value(&mut self.points[i], n, cx.t(key));
                                }
                            });
                    }
                    if mesh.bodies.len() > 1 {
                        egui::CollapsingHeader::new(cx.t("cadPreview.measure.bodies"))
                            .id_salt(("cad-bodies", self.epoch))
                            .default_open(self.bodies.iter().any(Option::is_some))
                            .show(ui, |ui| {
                                let label = |index: Option<usize>| {
                                    index.map_or_else(
                                        || cx.t("cadPreview.measure.whole"),
                                        |n| {
                                            let name = &mesh.bodies[n].name;
                                            if name.is_empty() {
                                                cx.tr
                                                    .f("cadPreview.measure.unnamed", &[("index", &(n + 1).to_string())])
                                            } else if mesh.bodies.iter().filter(|b| b.name == *name).count() > 1 {
                                                format!("{name} · {}", n + 1)
                                            } else {
                                                name.clone()
                                            }
                                        },
                                    )
                                };
                                for i in 0..2 {
                                    ui.label(cx.t(if i == 0 {
                                        "cadPreview.measure.bodyA"
                                    } else {
                                        "cadPreview.measure.bodyB"
                                    }));
                                    egui::ComboBox::from_id_salt(("cad-body", i))
                                        .selected_text(label(self.bodies[i]))
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(&mut self.bodies[i], None, label(None));
                                            for n in 0..mesh.bodies.len() {
                                                ui.selectable_value(&mut self.bodies[i], Some(n), label(Some(n)));
                                            }
                                        });
                                }
                            });
                    }
                    let (a, b) = self.vertices(&mesh);
                    let coordinates = |point: Point, key| {
                        let [x, y, z] = point.map(|v| super::text::number(v, 2, cx.tr.language()));
                        cx.tr.f(key, &[("x", &x), ("y", &y), ("z", &z)])
                    };
                    ui.label(coordinates(a, "cadPreview.measure.coordsA"));
                    ui.label(coordinates(b, "cadPreview.measure.coordsB"));
                    ui.label(coordinates(std::array::from_fn(|i| b[i] - a[i]), "cadPreview.measure.delta"));
                    ui.label(cx.tr.f(
                        "cadPreview.measure.distance",
                        &[("distance", &super::text::number(cad_mesh::distance(a, b), 2, cx.tr.language()))],
                    ));
                });
            ui.horizontal(|ui| {
                if ui.button("−").on_hover_text(cx.t("drawing.zoomOut")).clicked() {
                    self.camera.scale(1. / 1.2);
                }
                if ui.button("+").on_hover_text(cx.t("drawing.zoomIn")).clicked() {
                    self.camera.scale(1.2);
                }
                if ui.button(cx.t("cadPreview.reset")).clicked() {
                    self.camera = Camera::default();
                }
            });
        } else {
            ui.spinner();
            ui.label(cx.t("cadPreview.loading"));
        }
        if ui.button(cx.t("common.close")).clicked() {
            self.open = false;
        }
    }
    pub fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        let mut open = true;
        egui::Window::new(cx.t("cadPreview.title"))
            .id(egui::Id::new("cad-preview"))
            .default_width(900.)
            .default_height(740.)
            .collapsible(false)
            .open(&mut open)
            .show(cx.egui, |ui| {
                let mut scroll = egui::ScrollArea::vertical().max_height(740.).auto_shrink([false, false]);
                if super::remote::proof("preview-measure") {
                    scroll = scroll.stick_to_bottom(true);
                }
                scroll.show(ui, |ui| self.form(ui, cx));
            });
        self.open &= open && !cx.egui.input(|i| i.key_pressed(egui::Key::Escape));
        if !self.open {
            self.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::Harness;
    use super::*;
    use crate::area::Area;
    fn source() -> Source {
        Source {
            link: "/download/verified_mesh/mesh".into(),
            name: "Fixture".into(),
            revision: "0123456789ab".into(),
            stale: true,
        }
    }
    #[test]
    fn mesh_urls_stay_on_the_pinned_local_download_capability() {
        for link in [
            "https://remote.invalid/model.obj",
            "//remote/mesh",
            "/download/../mesh",
            "/download/a/b/mesh",
            "/download/token/step",
            "/download//mesh",
            "/download/token/mesh?x=1",
        ] {
            assert!(!mesh_link(link));
        }
        assert!(mesh_link("/download/token_123-ABC/mesh"));
    }
    #[test]
    fn body_extrema_measurement_and_close_reset_every_transient_state() {
        let mut p = Preview {
            open: true,
            options: json!({"section":{"axis":0,"position":0.25,"reversed":true},"points":[4,5],"bodies":[0,0]}),
            ..Default::default()
        };
        p.loaded(source(), Arc::new(cad_mesh::tests::cube()));
        let mesh = p.mesh.as_ref().unwrap();
        let (a, b) = p.vertices(mesh);
        assert_eq!((a, b), (mesh.bodies[0].extrema[4], mesh.bodies[0].extrema[5]));
        assert_eq!(p.section.position, 0.25);
        assert!(p.section.reversed && p.section.enabled);
        let token = p.cancel.0.clone();
        p.close();
        assert!(token.load(Ordering::Relaxed));
        assert!(!p.open && p.source.is_none() && p.mesh.is_none() && p.texture.is_none());
        assert_eq!(p.camera, Camera::default());
        assert!(!p.section.enabled);
    }
    #[test]
    fn preview_forms_show_all_measurement_text_in_six_languages_without_editing_history() {
        let mut h = Harness::without_host();
        let before = (h.project.document().clone(), h.project.revision());
        for language in ["it", "en", "de", "es", "fr", "pt"] {
            h.tr = crate::i18n::I18n::new(language);
            let mut p = Preview {
                open: true,
                options: json!({"section":{"axis":0,"position":0.25},"points":[0,1]}),
                ..Default::default()
            };
            p.loaded(source(), Arc::new(cad_mesh::tests::cube()));
            let context = h.egui.clone();
            let mut output = None;
            for _ in 0..4 {
                output = Some(context.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000., 1800.))),
                        ..Default::default()
                    },
                    |ui| h.cx(|cx| p.form(ui, cx)),
                ));
            }
            let text = output
                .unwrap()
                .shapes
                .into_iter()
                .filter_map(|s| {
                    if let egui::epaint::Shape::Text(t) = s.shape {
                        Some(t.galley.text().to_string())
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            for key in
                ["build.staleResults", "cadPreview.section.reverse", "cadPreview.measure.help", "cadPreview.reset"]
            {
                assert!(text.contains(&h.tr.t(key)), "{language}: {key}");
            }
            let value = super::super::text::number(0.25, 2, language);
            assert!(text.contains(&h.tr.f("cadPreview.section.value", &[("position", &value)])));
            assert_eq!((h.project.document().clone(), h.project.revision()), before);
            p.close();
        }
    }
    #[test]
    fn canvas_drag_keyboard_zoom_reset_and_section_controls_use_real_egui_responses() {
        let mut h = Harness::without_host();
        let mut p = Preview::default();
        let mesh = Arc::new(cad_mesh::tests::cube());
        p.loaded(source(), mesh.clone());
        p.open = true;
        let context = h.egui.clone();
        let mut time = 0.;
        let mut frame = |p: &mut Preview, events: Vec<egui::Event>| {
            time += 0.1;
            let _ = context.run_ui(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 900.))),
                    events,
                    ..Default::default()
                },
                |ui| h.cx(|cx| p.viewport(ui, cx, mesh.clone())),
            );
        };
        frame(&mut p, vec![]);
        let at = egui::pos2(100., 100.);
        frame(
            &mut p,
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame(&mut p, vec![egui::Event::PointerMoved(egui::pos2(140., 120.))]);
        frame(
            &mut p,
            vec![egui::Event::PointerButton {
                pos: egui::pos2(140., 120.),
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert_ne!(p.camera, Camera::default());
        let key = |k| egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let yaw = p.camera.yaw;
        frame(&mut p, vec![key(egui::Key::ArrowRight)]);
        assert!((p.camera.yaw - yaw - 0.14).abs() < 1e-8);
        frame(&mut p, vec![key(egui::Key::Equals)]);
        assert_eq!(p.camera.zoom, 1.2);
        frame(&mut p, vec![key(egui::Key::Num0)]);
        assert_eq!(p.camera, Camera::default());
        p.close();
    }
    #[test]
    fn retry_hides_old_mesh_and_capability_revocation_closes_the_preview() {
        let mut h = Harness::without_host();
        let mut p = Preview { open: true, ..Default::default() };
        p.loaded(source(), Arc::new(cad_mesh::tests::cube()));
        h.cx(|cx| p.retry(cx));
        assert!(p.mesh.is_none() && p.failed && p.texture.is_none());
        let flags = super::super::capabilities::Capabilities { cad: false, study_documents: true };
        flags.store(&h.egui);
        h.cx(|cx| p.poll(cx));
        assert!(!p.open && p.source.is_none());
    }
    #[test]
    #[ignore = "Requires isolated current host and real SolidCraft mesh export"]
    fn real_verified_job_mesh_loads_measures_sections_and_retains_pinned_revision() {
        let mut h = Harness::start();
        let original = h.project.document().clone();
        let client = h.host.client(&h.tr).unwrap();
        let mut record = jobs::command(&client, "start", &json!({"document":original})).unwrap();
        let id = record["job_id"].as_str().unwrap().to_string();
        let limit = std::time::Instant::now() + Duration::from_secs(240);
        while matches!(record["status"].as_str(), Some("queued" | "running" | "cancelling")) {
            assert!(std::time::Instant::now() < limit);
            std::thread::sleep(Duration::from_millis(50));
            record = jobs::status(&client, &id).unwrap();
        }
        assert_eq!(record["status"], "complete", "{record}");
        let mut job = jobs::Job {
            id: Some(id.clone()),
            document: original.clone(),
            origin: original.clone(),
            name: h.project.name().into(),
            payload: json!({}),
            record: record.clone(),
            generation: Some(h.project.generation()),
        };
        let mut p = Preview::default();
        h.cx(|cx| p.show(cx, &job));
        let wait = |h: &mut Harness, p: &mut Preview| {
            let end = std::time::Instant::now() + Duration::from_secs(90);
            while p.loading.busy() {
                h.cx(|cx| p.poll(cx));
                assert!(std::time::Instant::now() < end);
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(!p.failed);
        };
        wait(&mut h, &mut p);
        let mesh = p.mesh.as_ref().unwrap().clone();
        assert!(mesh.triangles.len() > 100 && mesh.triangles.len() <= 450000);
        assert!(mesh.bodies.len() > 1);
        for axis in 0..3 {
            let mid = (mesh.first[axis] + mesh.last[axis]) / 2.;
            let cuts = cad_mesh::section(&mesh, axis, mid, &AtomicBool::new(false));
            assert!(!cuts.is_empty());
        }
        let key = Key {
            camera: Camera::default(),
            section: Section { enabled: true, axis: 1, position: 0., ..Default::default() },
            size: [900, 400],
        };
        let start = std::time::Instant::now();
        let image = cad_raster::render(&mesh, key, &AtomicBool::new(false)).unwrap();
        let elapsed = start.elapsed();
        assert!(elapsed < Duration::from_secs(10), "{elapsed:?}");
        let folder = std::path::PathBuf::from(
            std::env::var_os("BIKECRAFT_FRAME_FIXTURES").expect("Set BIKECRAFT_FRAME_FIXTURES"),
        );
        std::fs::create_dir_all(&folder).unwrap();
        let bytes = client
            .call("GET", record["download"]["mesh"].as_str().unwrap(), None, None, Duration::from_secs(45))
            .unwrap();
        std::fs::write(folder.join("verified-preview.obj"), bytes).unwrap();
        std::fs::write(folder.join("preview-request.json"),json!({"id":"cad-preview","payload":{"job_id":id,"name":h.project.name(),"document":original,"section":{"axis":1,"position":0.},"points":[0,1],"bodies":[0,1]}}).to_string()).unwrap();
        std::fs::write(folder.join("preview-metrics.json"),json!({"triangles":mesh.triangles.len(),"bodies":mesh.bodies.iter().map(|b|json!({"name":b.name,"extrema":b.extrema})).collect::<Vec<_>>(),"first":mesh.first,"last":mesh.last,"extrema":mesh.extrema,"sections":(0..3).map(|axis| {let position=(mesh.first[axis]+mesh.last[axis])/2.;json!({"axis":axis,"position":position,"segments":cad_mesh::section(&mesh,axis,position,&AtomicBool::new(false))})}).collect::<Vec<_>>(),"render_ms":elapsed.as_millis()}).to_string()).unwrap();
        let rgba = image.pixels.iter().flat_map(|p| p.to_array()).collect::<Vec<_>>();
        crate::drawing::save_png(&folder.join("section-render.png"), image.size, &rgba).unwrap();
        h.project.apply(json!({"reach":400.}), None).unwrap();
        job.name = "Original revision".into();
        assert_eq!(p.source.as_ref().unwrap().revision, record["input_sha256"].as_str().unwrap()[..12]);
        p.close();
        h.cx(|cx| p.show(cx, &job));
        wait(&mut h, &mut p);
        assert!(p.source.as_ref().unwrap().stale);
        assert_eq!(p.mesh.as_ref().unwrap().triangles.len(), mesh.triangles.len());
        assert!(fetch(&client, Source { link: "/download/no_such_mesh/mesh".into(), ..source() }).is_err());
        p.close();
        // Exercise the shell request route without a file picker or a new build.
        let mut export = super::super::export3d::Export3d::default();
        assert!(h.cx(|cx| export
            .handle(&crate::area::Request::OpenWith { id: "cad-preview".into(), payload: json!({"job_id":id}) }, cx)));
    }
}
