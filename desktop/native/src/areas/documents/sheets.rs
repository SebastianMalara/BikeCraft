//! Physical sheets, an ordered immutable collection and the shared PDF/ZIP encoders.
use super::ui::{self, BytesJob, SvgPreview};
use crate::{
    area::{Cx, Pending},
    drawing::export,
};
use eframe::egui;
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Clone)]
struct Page {
    label: String,
    result: Value,
}

fn render(document: &Value, view: &str, settings: &Value, language: &str) -> Result<Page, String> {
    let engine = crate::core::Engine::new()?;
    let result = engine.presentation(|resources| {
        bikecraft_presentation::sheet::from_payload(
            &json!({"document":document,"view":view,"settings":settings,"ui_language":language}),
            resources,
        )
    })?;
    let label = settings["title"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            document.get("frame").unwrap_or(document)["geometry"]["name"].as_str().unwrap_or("BikeCraft")
        })
        .trim()
        .to_string();
    Ok(Page { label, result })
}
fn pdf(pages: &[Page]) -> Result<Vec<u8>, String> {
    export::encode(
        &pages
            .iter()
            .map(|p| export::Sheet {
                svg: p.result["svg"].as_str().unwrap_or_default().into(),
                page_mm: [
                    p.result["sheet"]["page_mm"][0].as_f64().unwrap_or(0.) as f32,
                    p.result["sheet"]["page_mm"][1].as_f64().unwrap_or(0.) as f32,
                ],
            })
            .collect::<Vec<_>>(),
    )
}
fn zip(pages: &[Page], format: &str) -> Result<Vec<u8>, String> {
    let entries = pages
        .iter()
        .map(|p| export::batch::Entry {
            label: if p
                .label
                .get(p.label.len().saturating_sub(5)..)
                .is_some_and(|suffix| suffix.eq_ignore_ascii_case(".json"))
            {
                p.label[..p.label.len() - 5].into()
            } else {
                p.label.clone()
            },
            svg: p.result["svg"].as_str().unwrap_or_default().into(),
            sheet: p.result["sheet"].clone(),
        })
        .collect();
    export::batch::encode(
        entries,
        if format == "pdf" { export::batch::Format::Pdf } else { export::batch::Format::Svg },
    )
    .map(|a| a.bytes)
}

#[derive(Clone)]
struct Settings {
    paper: String,
    orientation: String,
    scale: String,
    units: String,
    title: String,
    subtitle: String,
    grid: bool,
    font: String,
    language: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            paper: "a4".into(),
            orientation: "landscape".into(),
            scale: String::new(),
            units: "mm".into(),
            title: String::new(),
            subtitle: String::new(),
            grid: false,
            font: "sans".into(),
            language: "it".into(),
        }
    }
}
impl Settings {
    fn payload(&self) -> Result<Value, &'static str> {
        let scale = if self.scale.trim().is_empty() {
            None
        } else {
            Some(ui::integer(&self.scale, 1, 200).ok_or("sheet.invalidScale")?)
        };
        Ok(
            json!({"paper":self.paper,"orientation":self.orientation,"scale":scale,"units":self.units,"title":self.title,"subtitle":self.subtitle,"grid":self.grid,"font":self.font,"language":self.language}),
        )
    }
}
enum Outcome {
    Prepared(Page),
    Imported(Vec<Page>),
}
pub struct Sheets {
    pub open: bool,
    settings: Settings,
    defaults: Option<Value>,
    dpi: String,
    format: String,
    batch_format: String,
    import_view: String,
    page: Option<Page>,
    pages: Vec<Page>,
    preview: SvgPreview,
    work: Pending<(u64, Result<Outcome, String>)>,
    ticket: u64,
    importing: bool,
    status: String,
    pdf_status: String,
    images: BytesJob,
    documents: BytesJob,
}
impl Default for Sheets {
    fn default() -> Self {
        Self {
            open: false,
            settings: Settings::default(),
            defaults: None,
            dpi: "150".into(),
            format: "png".into(),
            batch_format: "svg".into(),
            import_view: "side".into(),
            page: None,
            pages: Vec::new(),
            preview: SvgPreview::default(),
            work: Pending::default(),
            ticket: 0,
            importing: false,
            status: String::new(),
            pdf_status: String::new(),
            images: BytesJob::default(),
            documents: BytesJob::default(),
        }
    }
}
impl Sheets {
    fn apply_defaults(&mut self, cx: &Cx) {
        let defaults = crate::areas::project::preferences::current(cx.egui);
        let next = json!({"sheet":defaults.sheet_defaults(),"dpi":defaults.dpi});
        if self.defaults.as_ref() != Some(&next) {
            self.settings.paper = defaults.paper;
            self.settings.orientation = defaults.orientation;
            self.settings.units = defaults.units;
            self.settings.font = defaults.font;
            self.settings.language = defaults.language;
            self.settings.grid = defaults.sheet_grid;
            self.dpi = defaults.dpi.to_string();
            self.defaults = Some(next);
        }
    }
    pub fn snapshot(&mut self, cx: &Cx) -> Result<Value, String> {
        self.apply_defaults(cx);
        let data = self.settings.payload().map_err(|key| cx.t(key))?;
        Self::validated(&data).map(|_| data).map_err(|key| cx.t(key))
    }
    fn validated(data: &Value) -> Result<Settings, &'static str> {
        let keys = ["paper", "orientation", "scale", "units", "title", "subtitle", "grid", "font", "language"];
        if !data.as_object().is_some_and(|o| o.len() == keys.len() && keys.iter().all(|k| o.contains_key(*k))) {
            return Err("sheet.invalidTemplate");
        }
        for (key, choices) in [
            ("paper", &["a4", "a3", "letter"][..]),
            ("orientation", &["landscape", "portrait"][..]),
            ("units", &["mm", "in"][..]),
            ("font", &["sans", "mono"][..]),
            ("language", &["it", "en", "de", "es", "fr", "pt"][..]),
        ] {
            if !data[key].as_str().is_some_and(|v| choices.contains(&v)) {
                return Err("sheet.invalidTemplate");
            }
        }
        for key in ["title", "subtitle"] {
            if !data[key].as_str().is_some_and(|v| v.chars().count() <= 72 && !v.chars().any(char::is_control)) {
                return Err("sheet.invalidTemplate");
            }
        }
        if !data["grid"].is_boolean()
            || (!data["scale"].is_null()
                && !data["scale"].as_f64().is_some_and(|v| v.fract() == 0. && (1. ..=200.).contains(&v)))
        {
            return Err("sheet.invalidTemplate");
        }
        Ok(Settings {
            paper: data["paper"].as_str().unwrap().into(),
            orientation: data["orientation"].as_str().unwrap().into(),
            units: data["units"].as_str().unwrap().into(),
            font: data["font"].as_str().unwrap().into(),
            language: data["language"].as_str().unwrap().into(),
            title: data["title"].as_str().unwrap().into(),
            subtitle: data["subtitle"].as_str().unwrap().into(),
            grid: data["grid"].as_bool().unwrap(),
            scale: if data["scale"].is_null() {
                String::new()
            } else {
                format!("{:.0}", data["scale"].as_f64().unwrap())
            },
        })
    }
    pub fn restore(&mut self, cx: &Cx, data: &Value) -> Result<(), String> {
        let settings = Self::validated(data).map_err(|key| cx.t(key))?;
        self.apply_defaults(cx);
        self.settings = settings;
        self.invalidate();
        Ok(())
    }
    pub fn show(&mut self, cx: &Cx) {
        self.apply_defaults(cx);
        self.open = true;
        self.invalidate();
        self.pdf_status.clear();
    }
    fn busy(&self) -> bool {
        self.work.busy() || self.images.busy() || self.documents.busy()
    }
    fn invalidate(&mut self) {
        self.ticket = self.ticket.wrapping_add(1);
        self.page = None;
        self.images.cancel();
        self.status.clear();
    }
    fn close(&mut self) {
        self.open = false;
        self.invalidate();
        self.importing = false;
        self.work = Default::default();
        self.images.cancel();
        self.documents.cancel();
    }
    fn prepare(&mut self, cx: &mut Cx) {
        self.importing = false;
        let options = match self.settings.payload() {
            Ok(v) => v,
            Err(key) => {
                self.status = cx.t(key);
                return;
            }
        };
        self.invalidate();
        let ticket = self.ticket;
        let document = cx.project.document().clone();
        let view = cx.project.view().id().to_string();
        let language = cx.tr.language().to_string();
        self.status = cx.t("sheet.preparing");
        self.work
            .start(cx.egui, move || (ticket, render(&document, &view, &options, &language).map(Outcome::Prepared)));
    }
    fn import(paths: Vec<PathBuf>, view: String, settings: Value, language: String) -> Result<Vec<Page>, String> {
        let tr = crate::i18n::I18n::new(&language);
        let mut result = Vec::new();
        for path in paths {
            let label = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            let document = ui::parse_project(&path, &tr, "sheet.unreadable").map_err(|e| format!("{label} · {e}"))?;
            let mut page = render(&document, &view, &settings, &language).map_err(|e| format!("{label} · {e}"))?;
            page.label = label;
            result.push(page);
        }
        Ok(result)
    }
    fn import_files(&mut self, cx: &mut Cx, files: Vec<PathBuf>) {
        if files.is_empty() {
            self.pdf_status = cx.t("sheet.noProjects");
            return;
        }
        if self.pages.len() + files.len() > 20 {
            self.pdf_status = cx.tr.f("sheet.pageLimit", &[("count", "20")]);
            return;
        }
        let settings = match self.settings.payload() {
            Ok(v) => v,
            Err(key) => {
                self.status = cx.t(key);
                return;
            }
        };
        let (ticket, view, language) = (self.ticket, self.import_view.clone(), cx.tr.language().to_string());
        self.pdf_status = cx.t("sheet.preparing");
        self.importing = true;
        self.work
            .start(cx.egui, move || (ticket, Self::import(files, view, settings, language).map(Outcome::Imported)));
    }
    pub fn poll(&mut self, cx: &mut Cx) {
        self.images.poll(cx);
        self.documents.poll(cx);
        if let Some((ticket, result)) = self.work.take() {
            if !self.open || (!self.importing && ticket != self.ticket) {
                return;
            }
            match result {
                Ok(Outcome::Prepared(page)) => {
                    let omitted = page.result["sheet"]["omitted_annotations"].as_array().map_or(0, Vec::len);
                    self.status = if omitted > 0 {
                        cx.tr.f("sheet.missing", &[("count", &omitted.to_string())])
                    } else {
                        cx.t("sheet.ready")
                    };
                    self.page = Some(page);
                }
                Ok(Outcome::Imported(pages)) => {
                    self.pdf_status = super::construction::plural(cx.tr, "sheet.imported", pages.len());
                    self.pages.extend(pages);
                }
                Err(error) => {
                    self.status = error.clone();
                    cx.fail(error);
                }
            }
        }
    }
    fn export(&mut self, cx: &mut Cx, kind: &str, path: PathBuf) {
        let pages = if kind == "batch-pdf" || kind == "zip" {
            self.pages.clone()
        } else {
            self.page.clone().into_iter().collect::<Vec<_>>()
        };
        if pages.is_empty() {
            return;
        }
        if kind == "svg" {
            cx.report(
                std::fs::write(path, pages[0].result["svg"].as_str().unwrap_or_default()).map_err(|e| e.to_string()),
                None,
            );
            return;
        }
        let format = self.format.clone();
        let batch_format = self.batch_format.clone();
        let dpi = match if kind == "image" { ui::integer(&self.dpi, 72, 300) } else { Some(150) } {
            Some(v) => v,
            _ => {
                self.images.status = cx.t("sheet.dpiLimit");
                return;
            }
        };
        let kind = kind.to_string();
        let pending = cx.t(if kind == "image" {
            "export.imagePending"
        } else if kind == "zip" {
            "sheet.preparingZip"
        } else {
            "sheet.preparingPdf"
        });
        let success = if kind == "image" {
            cx.t("sheet.imageReady")
        } else {
            super::construction::plural(
                cx.tr,
                if kind == "zip" { "sheet.zipReady" } else { "sheet.pdfReady" },
                pages.len(),
            )
        };
        let job = if kind == "image" { &mut self.images } else { &mut self.documents };
        job.start(cx, path, pending, success, move || match kind.as_str() {
            "svg" => Ok(pages[0].result["svg"].as_str().unwrap_or_default().as_bytes().to_vec()),
            "pdf" | "batch-pdf" => pdf(&pages),
            "zip" => zip(&pages, &batch_format),
            "image" => {
                let result = &pages[0].result;
                export::raster::encode(
                    result["svg"].as_str().unwrap_or_default(),
                    match format.as_str() {
                        "jpg" => export::raster::Format::Jpg,
                        "bmp" => export::raster::Format::Bmp,
                        _ => export::raster::Format::Png,
                    },
                    export::raster::Size::Paper {
                        dpi,
                        page_mm: [
                            result["sheet"]["page_mm"][0].as_f64().unwrap(),
                            result["sheet"]["page_mm"][1].as_f64().unwrap(),
                        ],
                    },
                )
                .map(|r| r.bytes)
            }
            _ => Err("Unknown sheet export".into()),
        });
    }
    pub fn window(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        if !super::availability::ordinary(cx.project.document()) {
            self.close();
            return;
        }
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("documents-sheet")).show(cx.egui, |ui| {
            ui.set_width(700.);
            ui.heading(cx.t("drawing.sheet"));
            ui.label(cx.t("sheet.help"));
            let mut scroll = egui::ScrollArea::vertical().max_height(570.);
            if super::proof::panel().as_deref() == Some("sheet-batch") {
                scroll = scroll.vertical_scroll_offset(370.);
            }
            scroll.show(ui, |ui| {
                let before = self.settings.payload().ok();
                ui::select(
                    ui,
                    cx,
                    "sheet-paper",
                    "common.format",
                    &mut self.settings.paper,
                    &[("a4", "A4"), ("a3", "A3"), ("letter", "Letter")],
                );
                ui::select(
                    ui,
                    cx,
                    "sheet-orientation",
                    "preferences.orientation",
                    &mut self.settings.orientation,
                    &[("landscape", "preferences.landscape"), ("portrait", "preferences.portrait")],
                );
                ui::field(ui, cx, "sheet.scale", &mut self.settings.scale);
                ui.label(cx.t("sheet.autoHelp"));
                ui::select(
                    ui,
                    cx,
                    "sheet-units",
                    "preferences.units",
                    &mut self.settings.units,
                    &[("mm", "preferences.millimetres"), ("in", "preferences.inches")],
                );
                egui::CollapsingHeader::new(cx.t("sheet.titleBlock"))
                    .default_open(super::proof::panel().as_deref() == Some("sheet-settings"))
                    .show(ui, |ui| {
                        ui::field(ui, cx, "sheet.title", &mut self.settings.title);
                        ui::field(ui, cx, "sheet.subtitle", &mut self.settings.subtitle);
                        ui::select(
                            ui,
                            cx,
                            "sheet-language",
                            "preferences.sheetLanguage",
                            &mut self.settings.language,
                            &[
                                ("it", "Italiano"),
                                ("en", "English"),
                                ("de", "Deutsch"),
                                ("es", "Español"),
                                ("fr", "Français"),
                                ("pt", "Português"),
                            ],
                        );
                        ui::select(
                            ui,
                            cx,
                            "sheet-font",
                            "preferences.font",
                            &mut self.settings.font,
                            &[("sans", "Sans serif"), ("mono", "preferences.mono")],
                        );
                        ui.checkbox(&mut self.settings.grid, cx.t("sheet.grid"));
                    });
                if before != self.settings.payload().ok() {
                    self.invalidate();
                    if self.busy() {
                        self.status = cx.t("sheet.changed");
                    }
                }
                if ui.add_enabled(!self.busy(), egui::Button::new(cx.t("sheet.prepare"))).clicked() {
                    self.prepare(cx);
                }
                ui.label(&self.status);
                if let Some(page) = self.page.clone() {
                    ui.heading(cx.t("sheet.preview"));
                    let info = &page.result["sheet"];
                    ui.label(cx.tr.f(
                        "sheet.measures",
                        &[
                            ("paper", info["paper"].as_str().unwrap_or_default()),
                            (
                                "orientation",
                                &cx.t(if info["orientation"] == "verticale" {
                                    "preferences.portrait"
                                } else {
                                    "preferences.landscape"
                                }),
                            ),
                            ("width", &ui::display_number(info["page_mm"][0].as_f64().unwrap_or(0.), 2, cx.tr)),
                            ("height", &ui::display_number(info["page_mm"][1].as_f64().unwrap_or(0.), 2, cx.tr)),
                            ("scale", &info["scale"].to_string()),
                            ("units", &if info["units"] == "in" { cx.t("sheet.inches") } else { "mm".into() }),
                        ],
                    ));
                    self.preview.show(ui, page.result["svg"].as_str().unwrap_or_default(), 240.);
                    ui.collapsing(cx.t("sheet.image"), |ui| {
                        let changed = ui
                            .add_enabled_ui(!self.busy(), |ui| {
                                let format_changed = ui::select(
                                    ui,
                                    cx,
                                    "sheet-image-format",
                                    "sheet.imageFormat",
                                    &mut self.format,
                                    &[("png", "PNG"), ("jpg", "JPG"), ("bmp", "BMP")],
                                );
                                let dpi_changed = ui::field(ui, cx, "sheet.dpi", &mut self.dpi);
                                format_changed || dpi_changed
                            })
                            .inner;
                        if changed {
                            self.images.status.clear();
                        }
                        let valid = ui::integer(&self.dpi, 72, 300);
                        ui.label(valid.map_or_else(
                            || cx.t("sheet.dpiLimit"),
                            |dpi| {
                                format!(
                                    "{} × {} px",
                                    (info["page_mm"][0].as_f64().unwrap() * f64::from(dpi) / 25.4).round(),
                                    (info["page_mm"][1].as_f64().unwrap() * f64::from(dpi) / 25.4).round()
                                )
                            },
                        ));
                        if ui
                            .add_enabled(!self.busy() && valid.is_some(), egui::Button::new(cx.t("sheet.imageSave")))
                            .clicked()
                        {
                            if let Some(path) = ui::save_path(
                                &format!("tavola-{}.{}", info["view"].as_str().unwrap_or("side"), self.format),
                                &self.format,
                            ) {
                                self.export(cx, "image", path);
                            }
                        }
                        ui.label(&self.images.status);
                    });
                }
                egui::CollapsingHeader::new(cx.t("sheet.batch"))
                    .default_open(super::proof::panel().as_deref() == Some("sheet-batch"))
                    .show(ui, |ui| {
                        ui.label(cx.t("sheet.batchHelp"));
                        if ui
                            .add_enabled(
                                !self.busy() && self.page.is_some() && self.pages.len() < 20,
                                egui::Button::new(cx.t("sheet.addCurrent")),
                            )
                            .clicked()
                        {
                            self.pages.push(self.page.clone().unwrap());
                            self.pdf_status = cx.t("sheet.currentAdded");
                        }
                        ui::select(
                            ui,
                            cx,
                            "sheet-import-view",
                            "sheet.importView",
                            &mut self.import_view,
                            &[("side", "common.side"), ("top", "common.rearPlan"), ("cockpit", "common.cockpitPlan")],
                        );
                        ui.add_enabled_ui(!self.busy() && self.pages.len() < 20, |ui| {
                            if ui.button(cx.t("sheet.addFiles")).clicked() {
                                if let Some(files) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_files() {
                                    self.import_files(cx, files);
                                }
                            }
                            if ui.button(cx.t("sheet.addFolder")).on_hover_text(cx.t("sheet.folderHelp")).clicked() {
                                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                    match ui::folder_projects(&path) {
                                        Ok(files) => self.import_files(cx, files),
                                        Err(e) => self.pdf_status = e,
                                    }
                                }
                            }
                        });
                        let mut action = None;
                        for (i, page) in self.pages.iter().enumerate() {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(format!(
                                    "{} · {} · {} · 1:{}",
                                    page.label,
                                    cx.t(match page.result["sheet"]["view"].as_str() {
                                        Some("top") => "common.rearPlan",
                                        Some("cockpit") => "common.cockpitPlan",
                                        _ => "common.side",
                                    }),
                                    page.result["sheet"]["paper"].as_str().unwrap_or_default(),
                                    page.result["sheet"]["scale"]
                                ));
                                for (key, offset, enabled) in [
                                    ("sheet.moveUp", -1, i > 0),
                                    ("sheet.moveDown", 1, i + 1 < self.pages.len()),
                                    ("sheet.remove", 0, true),
                                ] {
                                    if ui.add_enabled(!self.busy() && enabled, egui::Button::new(cx.t(key))).clicked() {
                                        action = Some((i, offset));
                                    }
                                }
                            });
                        }
                        if let Some((i, offset)) = action {
                            if offset == 0 {
                                self.pages.remove(i);
                                self.pdf_status = cx.t("sheet.removed");
                            } else {
                                self.pages.swap(i, (i as isize + offset) as usize);
                                self.pdf_status = cx.t("sheet.reordered");
                            }
                        }
                        ui.label(super::construction::plural(cx.tr, "sheet.collection", self.pages.len()));
                        if ui
                            .add_enabled(
                                !self.busy() && !self.pages.is_empty(),
                                egui::Button::new(cx.t("sheet.batchPdf")),
                            )
                            .clicked()
                        {
                            if let Some(path) = ui::save_path("tavole-bikecraft.pdf", "pdf") {
                                self.export(cx, "batch-pdf", path);
                            }
                        }
                        ui.collapsing(cx.t("sheet.batchZip"), |ui| {
                            ui::select(
                                ui,
                                cx,
                                "sheet-zip-format",
                                "sheet.batchFormat",
                                &mut self.batch_format,
                                &[("svg", "SVG"), ("pdf", "PDF")],
                            );
                            if ui
                                .add_enabled(
                                    !self.busy() && !self.pages.is_empty(),
                                    egui::Button::new(cx.t("sheet.downloadZip")),
                                )
                                .clicked()
                            {
                                if let Some(path) = ui::save_path("tavole-bikecraft.zip", "zip") {
                                    self.export(cx, "zip", path);
                                }
                            }
                        });
                    });
                ui.label(&self.pdf_status);
                ui.label(&self.documents.status);
            });
            ui.horizontal(|ui| {
                close = ui.button(cx.t("common.close")).clicked();
                for (kind, key) in [("svg", "sheet.downloadSvg"), ("pdf", "sheet.downloadPdf")] {
                    if ui
                        .add_enabled(
                            self.page.is_some() && (kind == "svg" || !self.busy()),
                            egui::Button::new(cx.t(key)),
                        )
                        .clicked()
                    {
                        if let Some(path) = ui::save_path(&format!("tavola-{}.{}", cx.project.view().id(), kind), kind)
                        {
                            self.export(cx, kind, path);
                        }
                    }
                }
            });
        });
        if close || ui::close(&modal, cx) {
            self.close();
        }
    }
    pub fn proof(&mut self, cx: &Cx, batch: bool) {
        self.show(cx);
        if let Ok(settings) = self.settings.payload() {
            match render(cx.project.document(), cx.project.view().id(), &settings, cx.tr.language()) {
                Ok(page) => {
                    self.page = Some(page.clone());
                    if batch {
                        self.pages.push(page);
                        if let Some(files) = std::env::var_os("BIKECRAFT_NATIVE_DOCUMENTS_FILES")
                            .and_then(|s| serde_json::from_str::<Vec<PathBuf>>(&s.to_string_lossy()).ok())
                        {
                            match Self::import(
                                files,
                                self.import_view.clone(),
                                settings.clone(),
                                cx.tr.language().into(),
                            ) {
                                Ok(pages) => self.pages.extend(pages),
                                Err(e) => self.pdf_status = e,
                            }
                        }
                    }
                    self.status = cx.t("sheet.ready");
                }
                Err(e) => self.status = e,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paper_image_exports_validate_dpi_and_write_png_jpg_and_bmp_at_the_requested_resolution() {
        super::super::testing::with_cx(|cx| {
            let before = cx.project.document().clone();
            let mut sheets = Sheets::default();
            sheets.proof(cx, false);
            let folder = super::super::testing::folder("sheet-images");
            let invalid = folder.join("unchanged.png");
            std::fs::write(&invalid, b"original").unwrap();
            sheets.dpi = "71".into();
            sheets.export(cx, "image", invalid.clone());
            assert!(!sheets.images.busy());
            assert_eq!(std::fs::read(invalid).unwrap(), b"original");
            sheets.dpi = "72.0".into();
            for format in ["png", "jpg", "bmp"] {
                sheets.format = format.into();
                let path = folder.join(format!("sheet.{format}"));
                sheets.export(cx, "image", path.clone());
                super::super::testing::wait(|| {
                    sheets.poll(cx);
                    !sheets.images.busy()
                });
                let bytes = std::fs::read(path).unwrap();
                assert!(bytes.len() > 1000);
                match format {
                    "png" => {
                        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
                        assert_eq!(u32::from_be_bytes(bytes[16..20].try_into().unwrap()), 842);
                        assert_eq!(u32::from_be_bytes(bytes[20..24].try_into().unwrap()), 595);
                    }
                    "jpg" => assert!(bytes.starts_with(b"\xff\xd8\xff")),
                    _ => {
                        assert!(bytes.starts_with(b"BM"));
                        assert_eq!(u32::from_le_bytes(bytes[18..22].try_into().unwrap()), 842);
                    }
                }
                assert_eq!(sheets.images.status, cx.t("sheet.imageReady"));
            }
            assert_eq!(cx.project.document(), &before);
        });
    }
    #[test]
    fn sheet_modal_and_title_block_render_in_all_six_languages_without_project_edits() {
        for language in ["it", "en", "de", "es", "fr", "pt"] {
            super::super::testing::with_language(language, |cx| {
                let before = cx.project.document().clone();
                let mut editor = Sheets::default();
                editor.proof(cx, false);
                let context = cx.egui.clone();
                let output = context.run_ui(egui::RawInput::default(), |_| editor.window(cx));
                assert!(!output.shapes.is_empty());
                assert!(context.memory(|m| m.top_modal_layer().is_some()));
                assert_eq!(editor.settings.language, language);
                assert_eq!(cx.project.document(), &before);
            });
        }
    }
    #[test]
    fn all_papers_orientations_and_languages_render_physical_sheets_and_pdf_zip() {
        let project = crate::project::road();
        let document = project.document().clone();
        let mut pages = Vec::new();
        for language in ["it", "en", "de", "es", "fr", "pt"] {
            for (paper, orientation) in [("a4", "landscape"), ("a3", "portrait"), ("letter", "landscape")] {
                let options = json!({"paper":paper,"orientation":orientation,"scale":null,"units":"mm","title":"A & <title>","subtitle":"One","grid":true,"font":"mono","language":language});
                let page = render(&document, "side", &options, language).unwrap();
                assert!(page.result["svg"].as_str().unwrap().contains("A &amp; &lt;title&gt;"));
                assert!(page.result["sheet"]["scale"].as_u64().unwrap() >= 1);
                if pages.len() < 3 {
                    pages.push(page);
                }
            }
        }
        let bytes = pdf(&pages).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        assert!(zip(&pages, "svg").unwrap().starts_with(b"PK"));
        assert!(zip(&pages, "pdf").unwrap().starts_with(b"PK"));
        let folder = super::super::testing::folder("sheet-exports");
        std::fs::write(folder.join("sheets.pdf"), bytes).unwrap();
        std::fs::write(folder.join("sheets.zip"), zip(&pages, "svg").unwrap()).unwrap();
        assert_eq!(project.document(), &document);
    }
    #[test]
    fn imports_are_atomic_bounded_and_identify_the_bad_file() {
        super::super::testing::with_cx(|cx| {
            let folder = super::super::testing::folder("sheet-imports");
            let good = folder.join("good.json");
            let bad = folder.join("bad.json");
            std::fs::write(&good, cx.project.document().to_string()).unwrap();
            std::fs::write(&bad, "broken").unwrap();
            let mut editor = Sheets::default();
            editor.show(cx);
            let settings = editor.settings.payload().unwrap();
            let imported = Sheets::import(vec![good.clone()], "side".into(), settings.clone(), "en".into()).unwrap();
            editor.pages = imported;
            editor.import_files(cx, vec![good, bad]);
            super::super::testing::wait(|| {
                editor.poll(cx);
                !editor.work.busy()
            });
            assert_eq!(editor.pages.len(), 1);
            assert!(editor.status.contains("bad.json"));
            editor.import_files(cx, vec![folder.join("unused"); 20]);
            assert!(!editor.work.busy());
            assert_eq!(editor.pdf_status, cx.tr.f("sheet.pageLimit", &[("count", "20")]));
        });
    }
    #[test]
    fn preferences_apply_only_when_defaults_change_and_scale_accepts_integral_decimal_text() {
        super::super::testing::with_cx(|cx| {
            let mut sheets = Sheets::default();
            sheets.show(cx);
            sheets.settings.paper = "letter".into();
            sheets.close();
            sheets.show(cx);
            assert_eq!(sheets.settings.paper, "letter");
            let settings = crate::areas::project::preferences::Settings {
                paper: "a3".into(),
                language: "de".into(),
                dpi: 240,
                ..Default::default()
            };
            cx.egui.data_mut(|data| data.insert_temp(egui::Id::new("bikecraft.preferences"), settings));
            sheets.show(cx);
            assert_eq!(sheets.settings.paper, "a3");
            assert_eq!(sheets.settings.language, "de");
            assert_eq!(sheets.dpi, "240");
            sheets.settings.scale = "2.0".into();
            assert_eq!(sheets.settings.payload().unwrap()["scale"], 2);
            sheets.settings.scale = "1.5".into();
            assert!(sheets.settings.payload().is_err());
        });
    }
    #[test]
    fn closing_during_pdf_encoding_does_not_overwrite_and_invalid_dpi_does_not_block_pdf() {
        super::super::testing::with_cx(|cx| {
            let mut sheets = Sheets::default();
            sheets.proof(cx, false);
            sheets.dpi = "bad".into();
            let path = super::super::testing::folder("sheet-cancel").join("page.pdf");
            std::fs::write(&path, b"original").unwrap();
            sheets.export(cx, "pdf", path.clone());
            assert!(sheets.documents.busy());
            sheets.close();
            std::thread::sleep(std::time::Duration::from_millis(50));
            sheets.poll(cx);
            assert_eq!(std::fs::read(path).unwrap(), b"original");
        });
    }
}
