//! Local photo decoding, two-point calibration and Studio-compatible templates.
use super::ui;
use crate::{
    area::{Cx, Pending},
    i18n::I18n,
};
use eframe::egui;
use image::{ImageDecoder, ImageFormat, ImageReader};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{Cursor, Read},
    path::Path,
};

const ANCHORS: &[&str] = &["bb", "rear_axle", "front_axle", "head_top"];
pub struct Photo {
    pub name: String,
    pub size: [u32; 2],
    digest: String,
    pixels: Option<Vec<u8>>,
    texture: Option<egui::TextureHandle>,
    pub calibration: Option<Value>,
    recipe: Option<Value>,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn encoded(format: ImageFormat, w: u32, h: u32) -> Vec<u8> {
        let image = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(w, h, image::Rgb([220, 35, 70])));
        let mut output = Cursor::new(Vec::new());
        image.write_to(&mut output, format).unwrap();
        output.into_inner()
    }
    fn recipe() -> Value {
        json!([{"pixel":[0.,0.],"xz_mm":[0.,0.]},{"pixel":[4.,0.],"xz_mm":[400.,0.]}])
    }
    #[test]
    fn reads_three_formats_by_content_and_refuses_bad_or_oversized_photos() {
        let tr = I18n::new("en");
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
            let bytes = encoded(format, 8, 6);
            let photo = Photo::from_bytes("wrong.extension".into(), &bytes, &tr).unwrap();
            assert_eq!(photo.size, [8, 6]);
            assert_eq!(photo.pixels.as_ref().unwrap().len(), 8 * 6 * 4);
            assert_eq!(photo.digest.len(), 64);
        }
        assert_eq!(Photo::from_bytes("x".into(), b"GIF89a", &tr).err().unwrap(), tr.t("comparison.photoFormat"));
        assert_eq!(
            Photo::from_bytes("x".into(), b"\x89PNG\r\n\x1a\nbroken", &tr).err().unwrap(),
            tr.t("comparison.photoUnreadable")
        );
        assert_eq!(
            Photo::from_bytes("x".into(), &vec![0; 12_000_001], &tr).err().unwrap(),
            tr.t("comparison.photoTooBig")
        );
        assert_eq!(
            Photo::from_bytes("x".into(), &encoded(ImageFormat::Png, 16001, 1), &tr).err().unwrap(),
            tr.t("comparison.photoSize")
        );
    }
    #[test]
    fn jpeg_exif_orientation_is_applied_before_calibration_dimensions() {
        let source = encoded(ImageFormat::Jpeg, 8, 6);
        let exif = b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        let mut bytes = source[..2].to_vec();
        bytes.extend_from_slice(b"\xff\xe1");
        bytes.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        bytes.extend_from_slice(exif);
        bytes.extend_from_slice(&source[2..]);
        let photo = Photo::from_bytes("portrait.jpg".into(), &bytes, &I18n::new("en")).unwrap();
        assert_eq!(photo.size, [6, 8]);
    }
    #[test]
    fn calibration_templates_round_trip_match_original_bytes_and_fail_atomically() {
        let tr = I18n::new("en");
        let bytes = encoded(ImageFormat::Png, 8, 6);
        let mut photo = Photo::from_bytes("test.png".into(), &bytes, &tr).unwrap();
        photo.calibrate(&recipe(), &Value::Null, "en").unwrap();
        assert_eq!(photo.calibration.as_ref().unwrap()["scale_mm_per_px"], 100.);
        let template = photo.template(37).unwrap();
        let mut loaded = Photo::from_bytes("renamed.png".into(), &bytes, &tr).unwrap();
        assert_eq!(loaded.apply_template(&template, &Value::Null, "en").unwrap(), 37);
        assert_eq!(loaded.recipe, photo.recipe);
        let before = loaded.calibration.clone();
        let mut other = template.clone();
        other["data"]["sha256"] = json!("a".repeat(64));
        assert_eq!(
            loaded.apply_template(&other, &Value::Null, "en").unwrap_err(),
            tr.t("comparison.templateOtherPhoto")
        );
        assert_eq!(loaded.calibration, before);
        let mut bad = template.clone();
        bad["data"]["points"][1]["pixel"] = json!([0., 0.]);
        assert!(loaded.apply_template(&bad, &Value::Null, "en").is_err());
        assert_eq!(loaded.calibration, before);
        for (path, value) in [
            ("/template_version", json!(2)),
            ("/data/opacity", json!(101)),
            ("/data/opacity", json!(37.5)),
            ("/data/sha256", json!("A".repeat(64))),
            ("/data/image_size_px", json!([8, 0])),
            ("/data/points/0/pixel", json!([null, 0])),
        ] {
            let mut bad = template.clone();
            *bad.pointer_mut(path).unwrap_or_else(|| panic!("{path}")) = value;
            assert!(template_data(&bad).is_none(), "{path}");
        }
        let mut mixed = template.clone();
        mixed["data"]["points"][0]["datum"] = json!("bb");
        assert!(template_data(&mixed).is_none());
        let mut extended = template.clone();
        extended["extra"] = json!(true);
        extended["data"]["extra"] = json!(true);
        assert!(template_data(&extended).is_some());
    }
    #[test]
    fn invalid_calibration_coordinates_never_replace_the_applied_recipe() {
        let mut photo =
            Photo::from_bytes("test.png".into(), &encoded(ImageFormat::Png, 8, 6), &I18n::new("en")).unwrap();
        photo.calibrate(&recipe(), &Value::Null, "en").unwrap();
        let before = photo.template(55);
        for invalid in [
            json!([{"pixel":[0,0],"xz_mm":[0,0]},{"pixel":[8.1,0],"xz_mm":[400,0]}]),
            json!([{"pixel":[0,0],"xz_mm":[0,0]},{"pixel":[0.5,0],"xz_mm":[400,0]}]),
            json!([{"pixel":[0,0],"xz_mm":[0,0]},{"pixel":[4,0],"xz_mm":[100001,0]}]),
            json!([{"pixel":[0,0],"xz_mm":[0,0]},{"pixel":[4,0],"xz_mm":[0.0001,0]}]),
            json!([{"pixel":[0,0],"datum":"missing"},{"pixel":[4,0],"xz_mm":[400,0]}]),
        ] {
            assert!(photo.calibrate(&invalid, &Value::Null, "en").is_err());
            assert_eq!(photo.template(55), before);
        }
    }
    #[test]
    fn datum_anchors_and_applied_recipe_are_independent_of_unsaved_point_fields() {
        super::super::testing::with_cx(|cx| {
            let mut panel = Photos::default();
            panel.loaded(Photo::from_bytes("test.png".into(), &encoded(ImageFormat::Png, 8, 6), cx.tr).unwrap(), cx);
            panel.points[0].x = "0".into();
            panel.points[0].y = "0".into();
            panel.points[1].x = "4".into();
            panel.points[1].y = "0".into();
            let datums = json!({"rear_axle":[0.,0.],"front_axle":[400.,0.]});
            panel.apply(&datums, cx);
            let template = panel.photo.as_ref().unwrap().template(55).unwrap();
            panel.points[1].x = "bad".into();
            panel.apply(&datums, cx);
            assert_eq!(panel.status, cx.t("comparison.fillPoints"));
            assert_eq!(panel.photo.as_ref().unwrap().template(55).unwrap(), template);
            assert!(!cx.project.is_modified());
        });
    }
    #[test]
    fn photo_quad_matches_calibrated_svg_coordinates_and_opacity() {
        super::super::testing::with_cx(|cx| {
            let mut photos = Photos::default();
            let mut photo = Photo::from_bytes("image.png".into(), &encoded(ImageFormat::Png, 8, 6), cx.tr).unwrap();
            photo.calibrate(&recipe(), &Value::Null, "en").unwrap();
            photos.photo = Some(photo);
            let rect = egui::Rect::from_min_size(egui::pos2(10., 20.), egui::vec2(1000., 800.));
            let view = crate::drawing::ViewBox { x: -100., y: -100., width: 1000., height: 800. };
            let _ = cx.egui.run_ui(Default::default(), |ui| {
                let egui::Shape::Mesh(mesh) = photos.overlay(ui, rect, view, 55).unwrap() else { panic!("photo quad") };
                assert_eq!(mesh.indices, [0, 1, 2, 0, 2, 3]);
                for (vertex, expected) in
                    mesh.vertices.iter().zip([[110., 120.], [910., 120.], [910., 720.], [110., 720.]])
                {
                    assert!(vertex.pos.distance(egui::pos2(expected[0], expected[1])) < 0.001);
                    assert_eq!(vertex.color.a(), 140);
                }
            });
            assert!(!cx.project.is_modified());
        });
    }
    #[test]
    fn calibrated_photo_forms_render_in_six_languages_and_produce_a_reusable_fixture() {
        let mut project = crate::project::road();
        let current = project.document().clone();
        project.edit("project.geometry", json!({"changes":{"reach":430.}}), None).unwrap();
        let engine = crate::core::Engine::new().unwrap();
        let rendered = engine
            .presentation(|r| {
                bikecraft_presentation::comparison::from_payload(
                    &json!({"current":project.document(),"language":"en"}),
                    r,
                )
            })
            .unwrap();
        let svg = rendered["current"]["svg"].as_str().unwrap();
        let view = crate::drawing::ViewBox::parse(svg).unwrap();
        let raster = crate::drawing::Renderer::new().render(svg, 1000).unwrap();
        let mut pixels = raster.pixels;
        for pixel in pixels.chunks_exact_mut(4) {
            let alpha = u16::from(pixel[3]);
            for (channel, ink) in pixel[..3].iter_mut().zip([55u16, 92, 130]) {
                *channel = ((ink * alpha + 238 * (255 - alpha)) / 255) as u8;
            }
            pixel[3] = 255;
        }
        let image = image::DynamicImage::ImageRgba8(
            image::RgbaImage::from_raw(raster.size[0] as u32, raster.size[1] as u32, pixels).unwrap(),
        );
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, ImageFormat::Png).unwrap();
        let bytes = bytes.into_inner();
        let datums = &rendered["current"]["datums_mm"];
        let recipe = json!(["rear_axle", "front_axle"].map(|datum| {
            let d = &datums[datum];
            json!({"datum":datum,"pixel":[
                (d[0].as_f64().unwrap()-f64::from(view.x))/f64::from(view.width)*raster.size[0] as f64,
                (-d[1].as_f64().unwrap()-f64::from(view.y))/f64::from(view.height)*raster.size[1] as f64]})
        }));
        let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../build/documents-parity/fixtures");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("comparison-photo.png"), &bytes).unwrap();
        let mut photo = Photo::from_bytes("comparison-photo.png".into(), &bytes, &I18n::new("en")).unwrap();
        photo.calibrate(&recipe, datums, "en").unwrap();
        let template = photo.template(55).unwrap();
        std::fs::write(folder.join("comparison-photo.template.json"), serde_json::to_vec_pretty(&template).unwrap())
            .unwrap();
        let mut manual = template.clone();
        manual["data"]["points"][1] = json!({"pixel":recipe[1]["pixel"],"xz_mm":datums["front_axle"]});
        std::fs::write(
            folder.join("comparison-photo.manual.template.json"),
            serde_json::to_vec_pretty(&manual).unwrap(),
        )
        .unwrap();
        super::super::testing::fixture("photo-current", &current);
        for language in ["it", "en", "de", "es", "fr", "pt"] {
            super::super::testing::with_language(language, |cx| {
                let mut photos = Photos::default();
                photos.loaded(Photo::from_bytes("comparison-photo.png".into(), &bytes, cx.tr).unwrap(), cx);
                let mut opacity = 10;
                photos.import_template(&folder.join("comparison-photo.template.json"), datums, &mut opacity, cx);
                assert_eq!(opacity, 55);
                assert!(photos.status.starts_with(&cx.tr.f("comparison.templateApplied", &[("status", "")])));
                photos.points[1].target = "manual".into();
                photos.points[1].mx = "600".into();
                photos.points[1].mz = "70".into();
                photos.templates_open = true;
                for anchor in ANCHORS.iter().copied().chain(std::iter::once("manual")) {
                    assert!(I18n::has(&format!("comparison.anchor.{anchor}")));
                }
                let _ = cx.egui.run_ui(Default::default(), |ui| {
                    photos.controls(ui, cx, datums, &mut opacity);
                });
                assert!(!cx.project.is_modified());
            });
        }
    }
    #[test]
    fn closing_during_decode_ignores_the_late_photo_and_template_file_limits_match_studio() {
        super::super::testing::with_cx(|cx| {
            let folder = super::super::testing::folder("photo-load");
            let path = folder.join("image.png");
            std::fs::write(&path, encoded(ImageFormat::Png, 8, 6)).unwrap();
            let mut panel = Photos::default();
            panel.load(path, cx);
            panel.close();
            super::super::testing::wait(|| {
                panel.poll(cx);
                !panel.busy()
            });
            assert!(panel.photo.is_none());
            let mut applied =
                Photo::from_bytes("retained.png".into(), &encoded(ImageFormat::Png, 8, 6), cx.tr).unwrap();
            applied.calibrate(&recipe(), &Value::Null, "en").unwrap();
            let before = applied.template(37);
            panel.photo = Some(applied);
            let broken = folder.join("broken.png");
            std::fs::write(&broken, b"not an image").unwrap();
            panel.reopen();
            panel.load(broken, cx);
            super::super::testing::wait(|| {
                panel.poll(cx);
                !panel.busy()
            });
            assert_eq!(panel.status, cx.t("comparison.photoFormat"));
            assert_eq!(panel.photo.as_ref().unwrap().template(37), before);
            let path = folder.join("template.json");
            std::fs::write(&path, vec![b' '; 16385]).unwrap();
            assert_eq!(read_template(&path, cx.tr).unwrap_err(), cx.t("comparison.templateTooBig"));
            std::fs::write(&path, b"{broken}").unwrap();
            assert_eq!(read_template(&path, cx.tr).unwrap_err(), cx.t("comparison.templateJson"));
            let mut opacity = 37;
            panel.import_template(&path, &Value::Null, &mut opacity, cx);
            assert_eq!(opacity, 37);
            assert_eq!(panel.photo.as_ref().unwrap().template(37), before);
        });
    }
}
impl Photo {
    pub fn from_bytes(name: String, bytes: &[u8], tr: &I18n) -> Result<Self, String> {
        if bytes.len() > 12_000_000 {
            return Err(tr.t("comparison.photoTooBig"));
        }
        let format = if bytes.starts_with(b"\xff\xd8\xff") {
            ImageFormat::Jpeg
        } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            ImageFormat::Png
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            ImageFormat::WebP
        } else {
            return Err(tr.t("comparison.photoFormat"));
        };
        let (w, h) = ImageReader::with_format(Cursor::new(bytes), format)
            .into_dimensions()
            .map_err(|_| tr.t("comparison.photoUnreadable"))?;
        if w == 0 || h == 0 || w > 16000 || h > 16000 || u64::from(w) * u64::from(h) > 40_000_000 {
            return Err(tr.t("comparison.photoSize"));
        }
        let mut decoder = ImageReader::with_format(Cursor::new(bytes), format)
            .into_decoder()
            .map_err(|_| tr.t("comparison.photoUnreadable"))?;
        let orientation = decoder.orientation().map_err(|_| tr.t("comparison.photoUnreadable"))?;
        let mut image = image::DynamicImage::from_decoder(decoder).map_err(|_| tr.t("comparison.photoUnreadable"))?;
        image.apply_orientation(orientation);
        let image = image.into_rgba8();
        let size = [image.width(), image.height()];
        let digest = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
        Ok(Self { name, size, digest, pixels: Some(image.into_raw()), texture: None, calibration: None, recipe: None })
    }
    fn load(path: &Path, tr: &I18n) -> Result<Self, String> {
        if std::fs::metadata(path).map_err(|_| tr.t("comparison.photoUnreadable"))?.len() > 12_000_000 {
            return Err(tr.t("comparison.photoTooBig"));
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|_| tr.t("comparison.photoUnreadable"))?
            .take(12_000_001)
            .read_to_end(&mut bytes)
            .map_err(|_| tr.t("comparison.photoUnreadable"))?;
        Self::from_bytes(path.file_name().unwrap_or_default().to_string_lossy().into(), &bytes, tr)
    }
    fn texture(&mut self, ctx: &egui::Context) -> &egui::TextureHandle {
        if self.texture.is_none() {
            let pixels = self.pixels.take().unwrap();
            self.texture = Some(ctx.load_texture(
                "comparison-photo",
                egui::ColorImage::from_rgba_unmultiplied([self.size[0] as usize, self.size[1] as usize], &pixels),
                egui::TextureOptions::LINEAR,
            ));
        }
        self.texture.as_ref().unwrap()
    }
    fn calibrate(&mut self, points: &Value, datums: &Value, language: &str) -> Result<(), String> {
        let tr = I18n::new(language);
        let points = points.as_array().filter(|p| p.len() == 2).ok_or_else(|| tr.t("comparison.fillPoints"))?;
        let source = points.iter().map(|p| p["pixel"].clone()).collect::<Vec<_>>();
        let target = points
            .iter()
            .map(|p| p.get("xz_mm").cloned().unwrap_or_else(|| datums[p["datum"].as_str().unwrap_or_default()].clone()))
            .collect::<Vec<_>>();
        if !source.iter().chain(&target).all(pair) {
            return Err(tr.t("comparison.fillPoints"));
        }
        let engine = crate::core::Engine::new()?;
        let calibration=engine.presentation(|resources|bikecraft_presentation::comparison::calibration(&json!({"image_size_px":self.size,"source_points_px":source,"target_points_mm":target,"language":language}),resources))?;
        self.calibration = Some(calibration);
        self.recipe = Some(json!(points));
        Ok(())
    }
    fn template(&self, opacity: u8) -> Option<Value> {
        Some(
            json!({"template_version":1,"kind":"photo_calibration","data":{"sha256":self.digest,"image_size_px":self.size,"points":self.recipe.as_ref()?,"opacity":opacity}}),
        )
    }
    fn apply_template(&mut self, value: &Value, datums: &Value, language: &str) -> Result<u8, String> {
        let tr = I18n::new(language);
        let data = template_data(value).ok_or_else(|| tr.t("comparison.invalidTemplate"))?;
        if data["sha256"] != self.digest
            || data["image_size_px"][0].as_f64() != Some(f64::from(self.size[0]))
            || data["image_size_px"][1].as_f64() != Some(f64::from(self.size[1]))
        {
            return Err(tr.t("comparison.templateOtherPhoto"));
        }
        self.calibrate(&data["points"], datums, language)?;
        Ok(data["opacity"].as_f64().unwrap() as u8)
    }
}
fn pair(value: &Value) -> bool {
    value.as_array().is_some_and(|p| p.len() == 2 && p.iter().all(|v| v.as_f64().is_some_and(f64::is_finite)))
}
fn template_data(value: &Value) -> Option<&Value> {
    let data = &value["data"];
    if value["template_version"].as_f64() != Some(1.)
        || value["kind"] != "photo_calibration"
        || !data["sha256"]
            .as_str()
            .is_some_and(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)))
        || !pair(&data["image_size_px"])
        || !data["image_size_px"].as_array()?.iter().all(|v| v.as_f64().is_some_and(|v| v > 0. && v.fract() == 0.))
        || !data["opacity"].as_f64().is_some_and(|v| (0. ..=100.).contains(&v) && v.fract() == 0.)
        || !data["points"].as_array().is_some_and(|p| {
            p.len() == 2
                && p.iter().all(|p| {
                    pair(&p["pixel"])
                        && if let Some(datum) = p.get("datum") {
                            datum.as_str().is_some_and(|s| ANCHORS.contains(&s)) && p.get("xz_mm").is_none()
                        } else {
                            pair(&p["xz_mm"])
                        }
                })
        })
    {
        return None;
    }
    Some(data)
}
fn read_template(path: &Path, tr: &I18n) -> Result<Value, String> {
    if std::fs::metadata(path).map_err(|_| tr.t("comparison.templateJson"))?.len() > 16_384 {
        return Err(tr.t("comparison.templateTooBig"));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| tr.t("comparison.templateJson"))?
        .take(16_385)
        .read_to_end(&mut bytes)
        .map_err(|_| tr.t("comparison.templateJson"))?;
    if bytes.len() > 16_384 {
        return Err(tr.t("comparison.templateTooBig"));
    }
    let text = String::from_utf8_lossy(&bytes);
    serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(&text)).map_err(|_| tr.t("comparison.templateJson"))
}

#[derive(Clone)]
struct PointDraft {
    x: String,
    y: String,
    target: String,
    mx: String,
    mz: String,
}
impl PointDraft {
    fn new(target: &str) -> Self {
        Self { x: String::new(), y: String::new(), target: target.into(), mx: String::new(), mz: String::new() }
    }
    fn recipe(&self) -> Value {
        if self.target == "manual" {
            json!({"pixel":[ui::number(&self.x),ui::number(&self.y)],"xz_mm":[ui::number(&self.mx),ui::number(&self.mz)]})
        } else {
            json!({"pixel":[ui::number(&self.x),ui::number(&self.y)],"datum":self.target})
        }
    }
    fn restore(&mut self, p: &Value) {
        self.x = p["pixel"][0].as_f64().unwrap().to_string();
        self.y = p["pixel"][1].as_f64().unwrap().to_string();
        self.target = p["datum"].as_str().unwrap_or("manual").into();
        self.mx = p["xz_mm"][0].as_f64().map_or_else(String::new, |v| v.to_string());
        self.mz = p["xz_mm"][1].as_f64().map_or_else(String::new, |v| v.to_string());
    }
}

pub struct Photos {
    pub photo: Option<Photo>,
    points: [PointDraft; 2],
    pick: usize,
    points_open: bool,
    templates_open: bool,
    pending: Pending<(u64, Result<Photo, String>)>,
    opening: u64,
    pub status: String,
}
impl Default for Photos {
    fn default() -> Self {
        Self {
            photo: None,
            points: [PointDraft::new("rear_axle"), PointDraft::new("front_axle")],
            pick: 0,
            points_open: false,
            templates_open: false,
            pending: Pending::default(),
            opening: 0,
            status: String::new(),
        }
    }
}
impl Photos {
    pub fn busy(&self) -> bool {
        self.pending.busy()
    }
    pub fn reopen(&mut self) {
        self.opening = self.opening.wrapping_add(1);
        self.templates_open = false;
        self.status.clear();
    }
    pub fn close(&mut self) {
        self.opening = self.opening.wrapping_add(1);
    }
    fn loaded(&mut self, photo: Photo, cx: &Cx) {
        self.photo = Some(photo);
        for p in &mut self.points {
            p.x.clear();
            p.y.clear();
        }
        self.pick = 0;
        self.points_open = true;
        self.status = cx.t("comparison.photoOpened");
    }
    fn load(&mut self, path: std::path::PathBuf, cx: &Cx) {
        let (ticket, tr) = (self.opening, *cx.tr);
        self.status = cx.t("comparison.preparing");
        self.pending.start(cx.egui, move || (ticket, Photo::load(&path, &tr)));
    }
    pub fn poll(&mut self, cx: &mut Cx) {
        if let Some((ticket, result)) = self.pending.take() {
            if ticket != self.opening {
                return;
            }
            match result {
                Ok(photo) => self.loaded(photo, cx),
                Err(e) => {
                    self.status = e.clone();
                    cx.fail(e);
                }
            }
        }
    }
    fn aligned(&self, cx: &Cx) -> String {
        cx.tr.f(
            "comparison.aligned",
            &[(
                "angle",
                &ui::display_number(
                    self.photo.as_ref().unwrap().calibration.as_ref().unwrap()["rotation_svg_deg"].as_f64().unwrap(),
                    3,
                    cx.tr,
                ),
            )],
        )
    }
    fn apply(&mut self, datums: &Value, cx: &Cx) {
        let recipe = json!([self.points[0].recipe(), self.points[1].recipe()]);
        if let Some(photo) = &mut self.photo {
            match photo.calibrate(&recipe, datums, cx.tr.language()) {
                Ok(()) => {
                    self.status = self.aligned(cx);
                    self.points_open = false;
                }
                Err(e) => self.status = e,
            }
        }
    }
    fn import_template(&mut self, path: &Path, datums: &Value, opacity: &mut u8, cx: &Cx) {
        let result = read_template(path, cx.tr).and_then(|value| {
            self.photo.as_mut().ok_or_else(|| cx.t("comparison.fillPoints"))?.apply_template(
                &value,
                datums,
                cx.tr.language(),
            )
        });
        match result {
            Ok(value) => {
                *opacity = value;
                let recipe = self.photo.as_ref().unwrap().recipe.as_ref().unwrap();
                for (i, point) in self.points.iter_mut().enumerate() {
                    point.restore(&recipe[i]);
                }
                self.status = cx.tr.f("comparison.templateApplied", &[("status", &self.aligned(cx))]);
            }
            Err(e) => self.status = e,
        }
    }
    pub fn controls(&mut self, ui: &mut egui::Ui, cx: &Cx, datums: &Value, opacity: &mut u8) {
        let mut load = None;
        let mut apply = false;
        let mut clear = false;
        let mut import = None;
        let mut save = None;
        if ui.button(cx.t("comparison.photoFile")).clicked() {
            load = rfd::FileDialog::new().add_filter("JPG / PNG / WebP", &["jpg", "jpeg", "png", "webp"]).pick_file();
        }
        if let Some(photo) = &mut self.photo {
            ui.label(&photo.name);
            let body = egui::CollapsingHeader::new(cx.t("comparison.calibrateWith")).open(Some(self.points_open)).show(
                ui,
                |ui| {
                    ui.label(cx.t("comparison.pointHelp"));
                    ui.horizontal(|ui| {
                        ui.label(cx.t("comparison.pointToPlace"));
                        ui.selectable_value(&mut self.pick, 0, "A");
                        ui.selectable_value(&mut self.pick, 1, "B");
                    });
                    let size = egui::vec2(photo.size[0] as f32, photo.size[1] as f32);
                    let scale = (ui.available_width() / size.x).min(250. / size.y);
                    let response = ui.add(
                        egui::Image::new((photo.texture(ui.ctx()).id(), size * scale)).sense(egui::Sense::click()),
                    );
                    if response.clicked() {
                        if let Some(p) = response.interact_pointer_pos() {
                            let local = (p - response.rect.min) / scale;
                            self.points[self.pick].x = super::metrics::decimal(f64::from(local.x), 2, &I18n::new("en"));
                            self.points[self.pick].y = super::metrics::decimal(f64::from(local.y), 2, &I18n::new("en"));
                            self.pick = 1 - self.pick;
                            if photo.calibration.is_some() {
                                self.status = cx.t("comparison.staleCalibration");
                            }
                        }
                    }
                    let painter = ui.painter().with_clip_rect(response.rect);
                    let radius = size.min_elem() / 33. * scale;
                    for (i, point) in self.points.iter().enumerate() {
                        if let (Some(x), Some(y)) = (ui::number(&point.x), ui::number(&point.y)) {
                            if x >= 0. && x <= f64::from(photo.size[0]) && y >= 0. && y <= f64::from(photo.size[1]) {
                                let p = response.rect.min + egui::vec2(x as f32, y as f32) * scale;
                                painter.circle(
                                    p,
                                    radius,
                                    egui::Color32::from_rgb(36, 83, 61),
                                    egui::Stroke::new(radius / 8., egui::Color32::WHITE),
                                );
                                painter.text(
                                    p,
                                    egui::Align2::CENTER_CENTER,
                                    if i == 0 { "A" } else { "B" },
                                    egui::FontId::proportional(radius),
                                    egui::Color32::WHITE,
                                );
                            }
                        }
                    }
                    let mut changed = false;
                    for (i, p) in self.points.iter_mut().enumerate() {
                        ui.push_id(i, |ui| {
                            ui.group(|ui| {
                                let name = if i == 0 { "A" } else { "B" };
                                ui.label(cx.tr.f("comparison.point", &[("point", name)]));
                                ui.horizontal(|ui| {
                                    ui.label(format!("{name} · X (px)"));
                                    changed |=
                                        ui.add(egui::TextEdit::singleline(&mut p.x).desired_width(90.)).changed();
                                    ui.label(format!("{name} · Y (px)"));
                                    changed |=
                                        ui.add(egui::TextEdit::singleline(&mut p.y).desired_width(90.)).changed();
                                });
                                let before = p.target.clone();
                                ui.horizontal(|ui| {
                                    ui.label(cx.tr.f("comparison.pointMatch", &[("point", name)]));
                                    egui::ComboBox::from_id_salt("photo-target")
                                        .selected_text(cx.t(&format!("comparison.anchor.{}", p.target)))
                                        .show_ui(ui, |ui| {
                                            for target in ANCHORS.iter().copied().chain(std::iter::once("manual")) {
                                                ui.selectable_value(
                                                    &mut p.target,
                                                    target.into(),
                                                    cx.t(&format!("comparison.anchor.{target}")),
                                                );
                                            }
                                        });
                                });
                                changed |= before != p.target;
                                if p.target == "manual" {
                                    ui.horizontal(|ui| {
                                        ui.label(format!("{name} · X (mm)"));
                                        changed |=
                                            ui.add(egui::TextEdit::singleline(&mut p.mx).desired_width(90.)).changed();
                                        ui.label(format!("{name} · Z (mm)"));
                                        changed |=
                                            ui.add(egui::TextEdit::singleline(&mut p.mz).desired_width(90.)).changed();
                                    });
                                }
                            });
                        });
                    }
                    if changed && photo.calibration.is_some() {
                        self.status = cx.t("comparison.staleCalibration");
                    }
                    ui.label(cx.t("comparison.photoHelp"));
                    apply = ui.button(cx.t("comparison.applyCalibration")).clicked();
                },
            );
            if body.header_response.clicked() {
                self.points_open = !self.points_open;
            }
            let body = egui::CollapsingHeader::new(cx.t("comparison.templates")).open(Some(self.templates_open)).show(
                ui,
                |ui| {
                    ui.label(cx.t("comparison.templateHelp"));
                    if ui.button(cx.t("comparison.openTemplate")).clicked() {
                        import = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file();
                    }
                    if ui
                        .add_enabled(photo.recipe.is_some(), egui::Button::new(cx.t("comparison.saveTemplate")))
                        .clicked()
                    {
                        save = ui::save_path("bikecraft-foto.template.json", "json");
                    }
                },
            );
            if body.header_response.clicked() {
                self.templates_open = !self.templates_open;
            }
            clear = ui.button(cx.t("comparison.clearPhoto")).clicked();
        }
        if let Some(path) = load {
            self.load(path, cx);
        }
        if apply {
            self.apply(datums, cx);
        }
        if let Some(path) = import {
            self.import_template(&path, datums, opacity, cx);
        }
        if let Some(path) = save {
            if let Some(value) = self.photo.as_ref().and_then(|p| p.template(*opacity)) {
                self.status = match std::fs::write(path, format!("{}\n", serde_json::to_string_pretty(&value).unwrap()))
                {
                    Ok(()) => cx.t("comparison.templateReady"),
                    Err(e) => e.to_string(),
                };
            }
        }
        if clear {
            self.photo = None;
            self.status = cx.t("comparison.photoRemoved");
        }
    }
    pub fn proof(&mut self, cx: &Cx, datums: &Value, opacity: &mut u8, panel: &str) {
        let Some(path) = std::env::var_os("BIKECRAFT_NATIVE_DOCUMENTS_PHOTO") else { return };
        match Photo::load(Path::new(&path), cx.tr) {
            Ok(photo) => self.loaded(photo, cx),
            Err(e) => {
                self.status = e;
                return;
            }
        }
        if let Some(template) = std::env::var_os("BIKECRAFT_NATIVE_DOCUMENTS_TEMPLATE") {
            self.import_template(Path::new(&template), datums, opacity, cx);
        }
        self.points_open = matches!(panel, "comparison-photo-picker" | "comparison-photo-fields");
        self.templates_open = panel == "comparison-photo-template";
    }
    pub fn overlay(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        view: crate::drawing::ViewBox,
        opacity: u8,
    ) -> Option<egui::Shape> {
        let photo = self.photo.as_mut()?;
        let matrix = photo.calibration.as_ref()?["matrix_svg"].as_array()?;
        let values = matrix.iter().map(Value::as_f64).collect::<Option<Vec<_>>>()?;
        let [w, h] = photo.size.map(|v| v as f64);
        let id = photo.texture(ui.ctx()).id();
        let mut mesh = egui::Mesh::with_texture(id);
        for ([x, y], uv) in [
            ([0., 0.], egui::pos2(0., 0.)),
            ([w, 0.], egui::pos2(1., 0.)),
            ([w, h], egui::pos2(1., 1.)),
            ([0., h], egui::pos2(0., 1.)),
        ] {
            let x_mm = values[0] * x + values[2] * y + values[4];
            let y_mm = values[1] * x + values[3] * y + values[5];
            let pos = egui::pos2(
                rect.left() + (x_mm as f32 - view.x) / view.width * rect.width(),
                rect.top() + (y_mm as f32 - view.y) / view.height * rect.height(),
            );
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv,
                color: egui::Color32::from_white_alpha((u16::from(opacity) * 255 / 100) as u8),
            });
        }
        mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
        Some(egui::Shape::mesh(mesh))
    }
    pub fn legend(&self, cx: &Cx) -> Option<String> {
        let photo = self.photo.as_ref()?;
        Some(cx.tr.f(
            "comparison.legendPhoto",
            &[
                ("file", &photo.name),
                ("scale", &ui::display_number(photo.calibration.as_ref()?["scale_mm_per_px"].as_f64()?, 3, cx.tr)),
            ],
        ))
    }
}
