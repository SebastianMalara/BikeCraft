//! Native presentation helpers shared only by the documents area.
use crate::{
    area::Cx,
    drawing::{Renderer, ViewBox},
};
use eframe::egui;
use serde_json::Value;

#[derive(Default)]
pub struct SvgPreview {
    renderer: Option<Renderer>,
    image: Option<(String, u32, egui::TextureHandle)>,
}
impl SvgPreview {
    pub fn show(&mut self, ui: &mut egui::Ui, svg: &str, height: f32) -> Option<(egui::Response, ViewBox)> {
        let view = ViewBox::parse(svg)?;
        let size = egui::vec2(ui.available_width().max(1.), height.max(1.));
        let scale = (size.x / view.width).min(size.y / view.height);
        let size = egui::vec2(view.width, view.height) * scale;
        let width = (size.x * ui.pixels_per_point()).round().clamp(1., 2400.) as u32;
        if self.image.as_ref().is_none_or(|(s, w, _)| s != svg || *w != width) {
            let rendered = self.renderer.get_or_insert_with(Renderer::new).render(svg, width);
            match rendered {
                Ok(r) => {
                    self.image = Some((
                        svg.into(),
                        width,
                        ui.ctx().load_texture(
                            "documents-preview",
                            egui::ColorImage::from_rgba_premultiplied(r.size, &r.pixels),
                            egui::TextureOptions::LINEAR,
                        ),
                    ))
                }
                Err(e) => {
                    ui.label(e);
                    return None;
                }
            }
        }
        let texture = &self.image.as_ref()?.2;
        let response = ui.add(egui::Image::new((texture.id(), size)).sense(egui::Sense::click()));
        Some((response, view))
    }
}

pub fn select(ui: &mut egui::Ui, cx: &Cx, id: &str, label: &str, value: &mut String, choices: &[(&str, &str)]) -> bool {
    let before = value.clone();
    ui.horizontal(|ui| {
        ui.label(cx.t(label));
        egui::ComboBox::from_id_salt(id)
            .selected_text(
                choices.iter().find(|(v, _)| *v == value).map_or_else(|| value.clone(), |(_, key)| cx.t(key)),
            )
            .show_ui(ui, |ui| {
                for (v, key) in choices {
                    ui.selectable_value(value, (*v).into(), cx.t(key));
                }
            });
    });
    before != *value
}

pub fn field(ui: &mut egui::Ui, cx: &Cx, label: &str, value: &mut String) -> bool {
    ui.horizontal(|ui| {
        ui.label(cx.t(label));
        ui.text_edit_singleline(value).changed()
    })
    .inner
}

pub fn save_path(name: &str, extension: &str) -> Option<std::path::PathBuf> {
    rfd::FileDialog::new().set_file_name(name).add_filter(extension.to_uppercase(), &[extension]).save_file()
}

pub fn parse_project(path: &std::path::Path, tr: &crate::i18n::I18n, unreadable: &str) -> Result<Value, String> {
    if std::fs::metadata(path).map_err(|_| tr.t(unreadable))?.len() > 512_000 {
        return Err(tr.t("project.tooLarge"));
    }
    let bytes = std::fs::read(path).map_err(|_| tr.t(unreadable))?;
    if bytes.len() > 512_000 {
        return Err(tr.t("project.tooLarge"));
    }
    let text = String::from_utf8_lossy(&bytes);
    serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(&text)).map_err(|_| tr.t(unreadable))
}

pub fn folder_projects(path: &std::path::Path) -> Result<Vec<std::path::PathBuf>, String> {
    let mut files = std::fs::read_dir(path)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")))
        .collect::<Vec<_>>();
    files.sort_by(|a, b| {
        super::collation::project_names(
            &a.file_name().unwrap().to_string_lossy(),
            &b.file_name().unwrap().to_string_lossy(),
        )
    });
    Ok(files)
}

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

pub fn number(value: &str) -> Option<f64> {
    value.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}
pub fn integer(value: &str, min: u16, max: u16) -> Option<u16> {
    number(value).filter(|v| v.fract() == 0. && *v >= f64::from(min) && *v <= f64::from(max)).map(|v| v as u16)
}
pub fn display_number(value: f64, digits: usize, tr: &crate::i18n::I18n) -> String {
    let value = super::metrics::decimal(value, digits, tr);
    if digits > 0 {
        value.trim_end_matches('0').trim_end_matches(['.', ',']).into()
    } else {
        value
    }
}

pub fn close(modal: &egui::ModalResponse<()>, cx: &Cx) -> bool {
    modal.is_top_modal
        && !modal.any_popup_open
        && cx.egui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

#[derive(Default)]
pub struct BytesJob {
    work: crate::area::Pending<Result<Vec<u8>, String>>,
    path: Option<std::path::PathBuf>,
    pub status: String,
    success: String,
}
impl BytesJob {
    pub fn busy(&self) -> bool {
        self.work.busy()
    }
    pub fn cancel(&mut self) {
        self.path = None;
        self.status.clear();
    }
    pub fn start(
        &mut self,
        cx: &Cx,
        path: std::path::PathBuf,
        pending: String,
        success: String,
        work: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static,
    ) {
        if self.busy() {
            return;
        }
        self.path = Some(path);
        self.status = pending;
        self.success = success;
        self.work.start(cx.egui, work);
    }
    pub fn poll(&mut self, cx: &mut Cx) {
        if let Some(result) = self.work.take() {
            let Some(path) = self.path.take() else { return };
            match result.and_then(|bytes| std::fs::write(path, bytes).map_err(|e| e.to_string())) {
                Ok(()) => {
                    self.status = self.success.clone();
                    cx.notify(self.status.clone());
                }
                Err(e) => {
                    self.status = e.clone();
                    cx.fail(e);
                }
            }
        }
    }
}
