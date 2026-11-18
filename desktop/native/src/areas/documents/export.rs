//! Drawing export: an immutable snapshot, the same encoders and limits as Studio.
use eframe::egui;
use serde_json::{json, Value};
use std::path::PathBuf;

use crate::area::{Cx, Pending};
use crate::core::Engine;
use crate::drawing::{export, ViewBox};

#[derive(Clone)]
pub struct Snapshot {
    pub svg: String,
    pub viewport_svg: String,
    pub viewport: [u32; 2],
    pub document: Value,
    pub view: String,
    pub language: String,
}

/// Studio omits inactive chainline layers from saved SVGs, rather than keeping
/// editable but hidden dimensions. The source is canonical renderer markup.
pub fn export_svg(svg: &str) -> String {
    let mut svg = svg.to_string();
    let mut offset = 0;
    while let Some(start) = svg[offset..].find("<g data-plan-chainline=").map(|n| n + offset) {
        let Some(end) = svg[start..].find('>').map(|n| n + start + 1) else { break };
        if !svg[start..end].contains("display=\"none\"") {
            offset = end;
            continue;
        }
        let (mut depth, mut cursor) = (1, end);
        while depth > 0 {
            let Some(next) = svg[cursor..].find('<').map(|n| n + cursor) else { break };
            if svg[next..].starts_with("</g>") {
                depth -= 1;
            } else if svg[next..].starts_with("<g ") || svg[next..].starts_with("<g>") {
                depth += 1;
            }
            let Some(end) = svg[next..].find('>').map(|n| n + next + 1) else { break };
            cursor = end;
        }
        if depth != 0 {
            break;
        }
        svg.replace_range(start..cursor, "");
        offset = start;
    }
    svg
}

/// The camera modifies only the root viewBox; all model geometry stays in mm.
pub fn viewport_svg(svg: &str, view: ViewBox) -> String {
    let mut svg = svg.to_string();
    if let Some(start) = svg.find("viewBox=\"") {
        let start = start + 9;
        if let Some(end) = svg[start..].find('"') {
            svg.replace_range(start..start + end, &format!("{} {} {} {}", view.x, view.y, view.width, view.height));
        }
    }
    svg
}

impl Snapshot {
    pub fn dimensions(&self, width: u32, viewport: bool) -> Option<[u32; 2]> {
        let ratio = if viewport {
            self.viewport[1] as f64 / self.viewport[0].max(1) as f64
        } else {
            // Retain the SVG's double precision, as JavaScript does. Converting
            // to the camera's f32 first can round an image height one pixel low.
            let (_, tail) = self.svg.split_once("viewBox=\"")?;
            let (bounds, _) = tail.split_once('"')?;
            let mut bounds = bounds.split_whitespace();
            let width = bounds.nth(2)?.parse::<f64>().ok()?;
            let height = bounds.next()?.parse::<f64>().ok()?;
            height / width
        };
        let height = (f64::from(width) * ratio).round() as u32;
        ((1..=6000).contains(&width)
            && (1..=6000).contains(&height)
            && u64::from(width) * u64::from(height) <= 20_000_000)
            .then_some([width, height])
    }

    fn raster(&self, format: export::raster::Format, width: u32, viewport: bool) -> Result<Vec<u8>, String> {
        let [width_px, height_px] = self
            .dimensions(width, viewport)
            .ok_or_else(|| crate::i18n::I18n::new(&self.language).t("export.sizeLimit"))?;
        let size = if viewport {
            export::raster::Size::Viewport { width_px, height_px }
        } else {
            export::raster::Size::Width { width_px: width }
        };
        export::raster::encode(if viewport { &self.viewport_svg } else { &self.svg }, format, size)
            .map(|image| image.bytes)
    }

    fn dxf(&self) -> Result<Vec<u8>, String> {
        let engine = Engine::new()?;
        let source = engine.presentation(|resources| {
            bikecraft_presentation::dxf_source(
                &json!({"document":self.document,"view":self.view,"language":self.language}),
                resources,
            )
        })?;
        export::dxf::encode(
            source["svg"].as_str().unwrap_or_default(),
            &self.view,
            source["revision"].as_str().unwrap_or_default(),
        )
        .map(String::into_bytes)
    }
}

#[derive(Default)]
pub struct DrawingExport {
    construction: super::construction::Construction,
    source: Option<Snapshot>,
    open: bool,
    just_opened: bool,
    viewport: bool,
    format: usize,
    width: u32,
    work: Pending<Result<Vec<u8>, String>>,
    destination: Option<(u64, PathBuf)>,
    opening: u64,
    dxf_status: String,
    image_status: String,
    running_dxf: bool,
}

impl DrawingExport {
    pub fn open(&mut self, snapshot: Snapshot) {
        if self.open {
            self.close();
        }
        self.open = true;
        self.source = Some(snapshot);
        self.just_opened = true;
        self.viewport = false;
        self.width = 1600;
        if super::proof::panel().as_deref() == Some("export-limit") {
            self.width = 6000;
            self.viewport = true;
        }
        self.dxf_status.clear();
        self.image_status.clear();
    }

    pub fn poll(&mut self, cx: &mut Cx) {
        self.construction.poll(cx);
        if let Some(result) = self.work.take() {
            let Some((ticket, path)) = self.destination.take() else { return };
            if !self.open || ticket != self.opening {
                return;
            }
            let result = result.and_then(|bytes| std::fs::write(path, bytes).map_err(|error| error.to_string()));
            let status = if self.running_dxf { &mut self.dxf_status } else { &mut self.image_status };
            match result {
                Ok(()) => {
                    let key = if self.running_dxf { "export.dxfReady" } else { "export.imageReady" };
                    *status = cx.t(key);
                    cx.notify(status.clone());
                }
                Err(message) => {
                    *status = message.clone();
                    cx.fail(message);
                }
            }
        }
    }

    fn save(&mut self, kind: &str, cx: &mut Cx) {
        let Some(source) = self.source.clone() else { return };
        let name = format!("bikecraft-{}.{}", source.view, kind);
        let Some(path) =
            rfd::FileDialog::new().add_filter(kind.to_uppercase(), &[kind]).set_file_name(name).save_file()
        else {
            return;
        };
        // Studio keeps SVG available while an encoded image/DXF is pending.
        if kind == "svg" {
            cx.report(std::fs::write(path, source.svg).map_err(|error| error.to_string()), None);
            return;
        }
        self.start(kind, path, source, cx);
    }

    fn start(&mut self, kind: &str, path: PathBuf, source: Snapshot, cx: &mut Cx) {
        if self.work.busy() {
            return;
        }
        let (width, viewport) = (self.width, self.viewport);
        let format = match self.format {
            1 => export::raster::Format::Jpg,
            2 => export::raster::Format::Bmp,
            _ => export::raster::Format::Png,
        };
        let kind = kind.to_string();
        self.running_dxf = kind == "dxf";
        self.destination = Some((self.opening, path));
        if self.running_dxf {
            self.dxf_status = cx.t("export.dxfPending");
        } else {
            self.image_status = cx.t("export.imagePending");
        }
        self.work.start(
            cx.egui,
            move || {
                if kind == "dxf" {
                    source.dxf()
                } else {
                    source.raster(format, width, viewport)
                }
            },
        );
    }

    fn close(&mut self) {
        self.open = false;
        self.opening = self.opening.wrapping_add(1);
        self.construction.close();
    }

    pub fn window(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("drawing-export")).show(cx.egui, |ui| {
            ui.set_width(460.0);
            ui.heading(cx.t("drawing.export"));
            egui::ScrollArea::vertical().max_height(cx.egui.viewport_rect().height() * 0.70).show(ui, |ui| {
                ui.label(cx.t("export.help"));
                if ui.button(cx.t("export.svg")).clicked() {
                    self.save("svg", cx);
                }
                ui.add_enabled_ui(!self.work.busy(), |ui| {
                    egui::CollapsingHeader::new(cx.t("export.dxfSection"))
                        .open(self.just_opened.then_some(false))
                        .show(ui, |ui| {
                            ui.label(cx.t("export.dxfHelp"));
                            if ui.button(cx.t("export.dxf")).clicked() {
                                self.save("dxf", cx);
                            }
                            ui.label(&self.dxf_status);
                        });
                    let capture = super::proof::panel().is_some_and(|p| p.starts_with("export"));
                    egui::CollapsingHeader::new(cx.t("export.raster")).open(self.just_opened.then_some(capture)).show(
                        ui,
                        |ui| {
                            ui.label(cx.t("export.scope"));
                            let before = self.viewport;
                            egui::ComboBox::from_id_salt("drawing-export-scope")
                                .selected_text(cx.t(if self.viewport { "export.asShown" } else { "export.whole" }))
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.viewport, false, cx.t("export.whole"));
                                    ui.selectable_value(&mut self.viewport, true, cx.t("export.asShown"));
                                });
                            if before != self.viewport {
                                self.image_status.clear();
                                self.width = if self.viewport {
                                    self.source.as_ref().map_or(1600, |s| s.viewport[0])
                                } else {
                                    1600
                                };
                            }
                            ui.horizontal(|ui| {
                                ui.label(cx.t("common.format"));
                                let before = self.format;
                                egui::ComboBox::from_id_salt("drawing-export-format")
                                    .selected_text(["PNG", "JPG", "BMP"][self.format])
                                    .show_ui(ui, |ui| {
                                        for (index, label) in ["PNG", "JPG", "BMP"].into_iter().enumerate() {
                                            ui.selectable_value(&mut self.format, index, label);
                                        }
                                    });
                                if before != self.format {
                                    self.image_status.clear();
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(cx.t("export.width"));
                                if ui.add(egui::DragValue::new(&mut self.width).range(1..=6000)).changed() {
                                    self.image_status.clear();
                                }
                            });
                            let size = self.source.as_ref().and_then(|s| s.dimensions(self.width, self.viewport));
                            ui.label(size.map_or_else(|| cx.t("export.sizeLimit"), |[w, h]| format!("{w} × {h} px")));
                            if ui.add_enabled(size.is_some(), egui::Button::new(cx.t("export.downloadImage"))).clicked()
                            {
                                self.save(["png", "jpg", "bmp"][self.format], cx);
                            }
                            ui.label(&self.image_status);
                        },
                    );
                });
                if self.work.busy() {
                    ui.spinner();
                }
                self.construction.ui(ui, cx);
            });
            close = ui.button(cx.t("common.close")).clicked();
        });
        let escape = modal.is_top_modal
            && !modal.any_popup_open
            && cx.egui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if close || escape {
            self.close();
        }
        self.just_opened = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::road;

    #[test]
    fn native_export_is_modal_in_all_six_languages_and_does_not_edit_the_project() {
        for (language, _) in crate::i18n::LANGUAGES {
            super::super::testing::with_language(language, |cx| {
                let document = cx.project.document().clone();
                let mut tool = DrawingExport::default();
                tool.open(snapshot());
                let ctx = cx.egui.clone();
                let output = ctx.run_ui(egui::RawInput::default(), |_| tool.window(cx));
                assert!(!output.shapes.is_empty());
                assert!(
                    ctx.memory(|memory| memory.top_modal_layer().is_some()),
                    "{language}: background shortcuts must be guarded"
                );
                assert_eq!(cx.project.document(), &document);
            });
        }
    }

    #[test]
    fn close_and_reopen_discard_the_old_export_without_overwriting_then_allow_a_new_export() {
        super::super::testing::with_cx(|cx| {
            let path = super::super::testing::folder("cancel-image").join("drawing.png");
            std::fs::write(&path, b"keep").unwrap();
            let mut tool = DrawingExport::default();
            tool.open(snapshot());
            tool.width = 320;
            tool.start("png", path.clone(), snapshot(), cx);
            tool.close();
            tool.open(snapshot());
            super::super::testing::wait(|| {
                tool.poll(cx);
                !tool.work.busy()
            });
            assert_eq!(std::fs::read(&path).unwrap(), b"keep");
            assert!(tool.image_status.is_empty());
            tool.width = 320;
            tool.start("png", path.clone(), snapshot(), cx);
            super::super::testing::wait(|| {
                tool.poll(cx);
                !tool.work.busy()
            });
            assert!(std::fs::read(path).unwrap().starts_with(b"\x89PNG"));
            assert_eq!(tool.image_status, cx.t("export.imageReady"));
        });
    }

    fn snapshot() -> Snapshot {
        let project = road();
        let svg = project.preview()["svg"].as_str().unwrap().to_string();
        Snapshot {
            viewport_svg: viewport_svg(&svg, ViewBox { x: 0., y: 0., width: 100., height: 100. }),
            svg,
            viewport: [800, 800],
            document: project.document().clone(),
            view: "side".into(),
            language: "en".into(),
        }
    }

    #[test]
    fn viewport_export_uses_the_camera_and_the_same_pixel_limits_as_studio() {
        let source = snapshot();
        assert_eq!(ViewBox::parse(&source.viewport_svg).unwrap().width, 100.);
        assert_eq!(source.dimensions(1600, true), Some([1600, 1600]));
        assert_eq!(source.dimensions(6000, true), None);
        assert_eq!(source.dimensions(0, false), None);
        assert_eq!(source.dimensions(6001, false), None);
        assert_ne!(source.dimensions(1600, false), source.dimensions(1600, true));
        assert_eq!(source.dimensions(4472, true), Some([4472, 4472]));
        assert_eq!(source.dimensions(4473, true), None);
        let mut fractional = source;
        fractional.svg = r#"<svg viewBox="0 0 3.2 0.999">"#.into();
        assert_eq!(fractional.dimensions(1600, false), Some([1600, 500]));
    }

    #[test]
    fn saved_svg_omits_only_inactive_chainline_groups_and_preserves_nested_geometry() {
        let svg = r#"<svg><g data-plan-chainline="active" display="none"><title>Active</title><g><text>x</text></g></g><g data-plan-chainline="mean"><title>Mean</title><g><text>y</text></g></g><path d="M 0 0"/></svg>"#;
        let saved = export_svg(svg);
        assert!(!saved.contains("active"));
        assert!(saved.contains(r#"<g data-plan-chainline="mean"><title>Mean</title><g><text>y</text></g></g>"#));
        assert!(saved.ends_with(r#"<path d="M 0 0"/></svg>"#));
    }

    #[test]
    fn exports_all_formats_from_the_immutable_snapshot_without_a_host() {
        let source = snapshot();
        for (format, magic) in [
            (export::raster::Format::Png, &b"\x89PNG"[..]),
            (export::raster::Format::Jpg, &b"\xff\xd8"[..]),
            (export::raster::Format::Bmp, &b"BM"[..]),
        ] {
            assert!(source.raster(format, 320, false).unwrap().starts_with(magic));
            assert!(source.raster(format, 320, true).unwrap().starts_with(magic));
        }
        let dxf = String::from_utf8(source.dxf().unwrap()).unwrap();
        assert!(dxf.contains("$INSUNITS\n70\n4"));
        assert!(dxf.contains("CONTOURS") && dxf.contains("LABELS") && dxf.ends_with("EOF\n"));
        assert!(source.svg.starts_with("<svg"));
        assert_eq!(source.document, road().document().clone());
    }
}
