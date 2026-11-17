//! CSV and BikeCAD import, through the bundled host; adoption stays in the Rust core.
use std::path::{Path, PathBuf};

use eframe::egui;
use serde_json::{json, Value};

use crate::area::{Area, Bar, Cx, Pending, Request};
use crate::areas::frame::assumptions::format_quantity as quantity;
use crate::drawing::Renderer;
use crate::i18n::I18n;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Format {
    #[default]
    Csv,
    Bcad,
}

#[derive(Clone)]
struct Input {
    format: Format,
    file: PathBuf,
    mapping: Option<PathBuf>,
    row: u32,
    preset: String,
    view: String,
}

fn read(path: &Path, limit: u64, size_key: &str, strict_utf8: bool, tr: &I18n) -> Result<String, String> {
    let bytes = super::files::read_limited(path, limit).map_err(|key| {
        if key == "preferences.tooLarge" {
            tr.t(size_key)
        } else {
            tr.f("import.unknownError", &[("detail", &path.display().to_string())])
        }
    })?;
    if strict_utf8 {
        String::from_utf8(bytes).map_err(|_| tr.t("import.error.encoding"))
    } else {
        Ok(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').to_string())
    }
}

impl Input {
    fn request(&self, tr: &I18n) -> Result<(&'static str, Value, Value), String> {
        if self.format == Format::Bcad {
            let text = read(&self.file, 500_000, "import.error.bcadSize", true, tr)?;
            return Ok(("/api/import-bcad", json!({"bcad_text":text,"preset":self.preset,"view":"side"}), Value::Null));
        }
        let csv = read(&self.file, 512_000, "import.error.totalSize", false, tr)?;
        let mapping = self.mapping.as_ref().ok_or_else(|| tr.t("import.mapping"))?;
        let map_bytes = super::files::read_limited(mapping, 512_000).map_err(|_| tr.t("import.error.totalSize"))?;
        let csv_size = std::fs::metadata(&self.file).map_err(|error| error.to_string())?.len();
        if csv_size + map_bytes.len() as u64 > 512_000 {
            return Err(tr.t("import.error.totalSize"));
        }
        let map = super::files::parse_json(&map_bytes).map_err(|_| tr.t("import.error.json"))?;
        let row = self.row.checked_sub(1).ok_or_else(|| tr.t("wizard.invalid"))?;
        Ok(("/api/import-csv", json!({"csv_text":csv,"preset":map,"row":row,"view":self.view}), map))
    }
}

struct Candidate {
    result: Value,
    mapping: Value,
    format: Format,
}

pub struct Imports {
    open: bool,
    format: Format,
    file: Option<PathBuf>,
    mapping: Option<PathBuf>,
    row: u32,
    preset: String,
    candidate: Option<Candidate>,
    pending: Pending<Result<Candidate, String>>,
    error: String,
    texture: Option<egui::TextureHandle>,
    renderer: Renderer,
    fixture_wait: bool,
    fixture_review: bool,
}

impl Default for Imports {
    fn default() -> Self {
        Self {
            open: false,
            format: Format::Csv,
            file: None,
            mapping: None,
            row: 1,
            preset: "blank".into(),
            candidate: None,
            pending: Pending::default(),
            error: String::new(),
            texture: None,
            renderer: Renderer::new(),
            fixture_wait: false,
            fixture_review: false,
        }
    }
}

fn field_label(cx: &Cx, field: &str) -> String {
    for key in [format!("geometry.field.{field}"), format!("import.field.{field}")] {
        if I18n::has(&key) {
            return cx.t(&key);
        }
    }
    field.to_string()
}

fn translated_error(tr: &I18n, message: &str) -> String {
    if let Some((_, key)) = ERRORS.iter().find(|(source, _)| *source == message) {
        return tr.t(key);
    }
    if let Some(key) = message.strip_prefix("Valore numerico BCAD non valido per «").and_then(|m| m.strip_suffix("»."))
    {
        return tr.f("import.error.number", &[("key", key)]);
    }
    tr.f("import.unknownError", &[("detail", message)])
}

impl Imports {
    fn show(&mut self) {
        if self.pending.busy() {
            return;
        }
        self.open = true;
        self.format = Format::Csv;
        self.fixture_wait = false;
        self.fixture_review = false;
        self.file = None;
        self.mapping = None;
        self.row = 1;
        self.preset = "blank".into();
        self.invalidate();
    }
    fn invalidate(&mut self) {
        self.candidate = None;
        self.texture = None;
        self.error.clear();
    }
    fn start(&mut self, cx: &mut Cx) {
        self.invalidate();
        let Some(file) = self.file.clone() else {
            self.error = cx.t(if self.format == Format::Bcad { "import.error.select" } else { "import.csv" });
            return;
        };
        let input = Input {
            format: self.format,
            file,
            mapping: self.mapping.clone(),
            row: self.row,
            preset: self.preset.clone(),
            view: if cx.project.view().id() == "top" { "top" } else { "side" }.into(),
        };
        match cx.host.client(cx.tr) {
            Ok(client) => {
                let tr = *cx.tr;
                self.pending.start(cx.egui, move || {
                    let (route, body, mapping) = input.request(&tr)?;
                    let result = client.post(route, &body).map_err(|error| translated_error(&tr, &error))?;
                    Ok(Candidate { result, mapping, format: input.format })
                });
            }
            Err(error) => self.error = error,
        }
    }
    fn review(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let Some(candidate) = &self.candidate else {
            return;
        };
        let result = &candidate.result;
        let report = &result["import_report"];
        let geometry = &result["effective_geometry"];
        let name = geometry["name"].as_str().unwrap_or_default();
        ui.heading(cx.t("import.preview"));
        if candidate.format == Format::Bcad {
            let version =
                report["source_version"].as_str().map(str::to_string).unwrap_or_else(|| cx.t("import.unknownVersion"));
            ui.label(cx.tr.f("import.projectBCAD", &[("version", &version), ("name", name)]));
            if self.texture.is_none() {
                if let Some(svg) = result["svg"].as_str() {
                    match self.renderer.render(svg, 1000) {
                        Ok(raster) => {
                            self.texture = Some(cx.egui.load_texture(
                                "import-bcad",
                                egui::ColorImage::from_rgba_premultiplied(raster.size, &raster.pixels),
                                egui::TextureOptions::LINEAR,
                            ))
                        }
                        Err(error) => {
                            ui.colored_label(ui.visuals().error_fg_color, error);
                        }
                    }
                }
            }
            if let Some(texture) = &self.texture {
                ui.image((texture.id(), texture.size_vec2() * (ui.available_width() / texture.size_vec2().x).min(1.0)));
            }
        } else {
            ui.label(cx.tr.f(
                "import.projectCSV",
                &[
                    (
                        "source",
                        &cx.t(if candidate.mapping["layout"] == "vertical" {
                            "import.modelLabel"
                        } else {
                            "import.rowLabel"
                        }),
                    ),
                    ("row", &(report["row"].as_u64().unwrap_or(0) + 1).to_string()),
                    ("name", name),
                ],
            ));
        }
        let mapped: Vec<Value> = if candidate.format == Format::Bcad {
            report["mapped_fields"].as_array().cloned().unwrap_or_default()
        } else {
            candidate.mapping["columns"].as_object().into_iter().flatten().map(|(key, binding)| {
                let field = binding["field"].as_str().unwrap_or_default();
                json!({"key":key,"field":field,"value":geometry[field],"unit": if is_angle(field) { "deg" } else { "mm" }})
            }).collect()
        };
        egui::Grid::new("import-mapped").striped(true).show(ui, |ui| {
            for entry in mapped {
                ui.label(cx.tr.f(
                    "import.pair",
                    &[
                        ("label", &field_label(cx, entry["field"].as_str().unwrap_or_default())),
                        ("value", entry["key"].as_str().unwrap_or_default()),
                    ],
                ));
                ui.label(cx.tr.f(
                    "import.quantity",
                    &[
                        ("value", &quantity(&entry["value"], cx.tr.language())),
                        ("unit", if entry["unit"] == "deg" { "°" } else { entry["unit"].as_str().unwrap_or_default() }),
                    ],
                ));
                ui.end_row();
            }
        });
        if candidate.format == Format::Bcad {
            ui.label(cx.tr.f(
                "import.presetNotes",
                &[
                    ("preset", &cx.t(&format!("preset.{}", self.preset))),
                    ("count", &report["ignored_count"].to_string()),
                ],
            ));
        }
        if let Some(warnings) = report["warnings"].as_array() {
            for warning in warnings.iter().filter_map(Value::as_str) {
                ui.label(
                    WARNINGS
                        .iter()
                        .find(|(source, _)| *source == warning)
                        .map_or_else(|| warning.to_string(), |(_, key)| cx.t(key)),
                );
            }
        }
        if candidate.format == Format::Csv {
            let ignored = report["ignored_columns"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            if !ignored.is_empty() {
                ui.label(cx.tr.f("import.ignored", &[("columns", &ignored)]));
            }
        }
        let assumed = report["assumed_fields"].as_array().cloned().unwrap_or_default();
        if !assumed.is_empty() {
            if candidate.format == Format::Bcad {
                egui::CollapsingHeader::new(cx.tr.f("import.assumptions", &[("count", &assumed.len().to_string())]))
                    .default_open(self.fixture_review)
                    .show(ui, |ui| {
                        for field in assumed.iter().filter_map(Value::as_str) {
                            ui.label(cx.tr.f(
                                "import.pair",
                                &[
                                    ("label", &field_label(cx, field)),
                                    (
                                        "value",
                                        &format!(
                                            "{} {}",
                                            quantity(&geometry[field], cx.tr.language()),
                                            if is_angle(field) {
                                                "°"
                                            } else if geometry[field].is_number() {
                                                "mm"
                                            } else {
                                                ""
                                            }
                                        ),
                                    ),
                                ],
                            ));
                        }
                    });
            } else {
                ui.label(
                    cx.tr.f(
                        "import.examples",
                        &[(
                            "fields",
                            &assumed
                                .iter()
                                .filter_map(Value::as_str)
                                .map(|field| field_label(cx, field))
                                .collect::<Vec<_>>()
                                .join(", "),
                        )],
                    ),
                );
            }
        }
        if cx.project.is_modified() {
            ui.label(cx.t("project.discardNotice"));
        }
        if ui.button(cx.t(if cx.project.is_modified() { "import.discardApply" } else { "import.apply" })).clicked() {
            cx.request(Request::ReplaceProject {
                unsaved: true,
                document: result["document"].clone(),
                message: Some(cx.t(if candidate.format == Format::Bcad {
                    "project.bcadImported"
                } else {
                    "project.csvImported"
                })),
            });
        }
    }
}

fn is_angle(field: &str) -> bool {
    matches!(field, "head_angle" | "seat_angle" | "top_tube_angle" | "bb_to_hands_angle")
}

impl Area for Imports {
    fn id(&self) -> &'static str {
        "import"
    }
    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Project && ui.button(cx.t("import.title")).clicked() {
            self.show();
        }
    }
    fn handle(&mut self, request: &Request, _cx: &mut Cx) -> bool {
        if let Request::OpenWith { id, payload } = request {
            if id == self.id() {
                if self.pending.busy() {
                    return true;
                }
                self.show();
                self.format = if payload["format"] == "csv" { Format::Csv } else { Format::Bcad };
                self.file = payload["file"].as_str().map(PathBuf::from);
                self.mapping = payload["mapping"].as_str().map(PathBuf::from);
                self.preset = payload["preset"].as_str().unwrap_or("road").into();
                self.fixture_wait = true;
                self.fixture_review = std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some();
                return true;
            }
        }
        if matches!(request, Request::Open(id) if id == self.id()) {
            self.show();
            true
        } else {
            false
        }
    }
    fn poll(&mut self, cx: &mut Cx) {
        if self.fixture_wait && cx.host.client(cx.tr).is_ok() {
            self.fixture_wait = false;
            self.start(cx);
        }
        if let Some(result) = self.pending.take() {
            match result {
                Ok(candidate) => {
                    if self.fixture_review {
                        crate::smoke::proof_result(&json!({"ok":true,"report":candidate.result}));
                    }
                    self.candidate = Some(candidate);
                }
                Err(error) => {
                    crate::smoke::proof_result(&json!({"ok":false,"error":error}));
                    self.error = error;
                }
            }
        }
    }
    fn project_replaced(&mut self, _cx: &mut Cx) {
        self.open = false;
        self.invalidate();
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        if cx.egui.input(|input| input.key_pressed(egui::Key::Escape)) && (!self.pending.busy()) {
            self.open = false;
            return;
        }
        let context = cx.egui.clone();
        let mut open = true;
        egui::Window::new(cx.t("import.title"))
            .id(egui::Id::new(self.id()))
            .open(&mut open)
            .collapsible(false)
            .default_width(640.0)
            .show(&context, |ui| {
                let mut scroll = egui::ScrollArea::vertical().max_height(650.0);
                if self.fixture_review && self.candidate.is_some() {
                    let default = if self.format == Format::Csv { 0. } else { 380. };
                    let offset = std::env::var("BIKECRAFT_NATIVE_IMPORT_SCROLL")
                        .ok()
                        .and_then(|s| s.parse::<f32>().ok())
                        .filter(|v| v.is_finite() && *v >= 0.)
                        .unwrap_or(default);
                    scroll = scroll.vertical_scroll_offset(offset);
                }
                scroll.show(ui, |ui| {
                    ui.add_enabled_ui(!self.pending.busy(), |ui| {
                        let before = self.format;
                        ui.horizontal(|ui| {
                            ui.label(cx.t("common.format"));
                            ui.selectable_value(&mut self.format, Format::Csv, "CSV");
                            ui.selectable_value(&mut self.format, Format::Bcad, "BikeCAD (.bcad)");
                        });
                        if before != self.format {
                            self.file = None;
                            self.invalidate();
                        }
                        ui.horizontal(|ui| {
                            if ui
                                .button(cx.t(if self.format == Format::Csv { "import.csv" } else { "import.bcad" }))
                                .clicked()
                            {
                                let extensions: &[&str] =
                                    if self.format == Format::Csv { &["csv"] } else { &["bcad", "xml"] };
                                if let Some(path) =
                                    super::files::dialog(cx).add_filter(cx.t("common.format"), extensions).pick_file()
                                {
                                    self.file = Some(path);
                                    self.invalidate();
                                }
                            }
                            if let Some(file) = &self.file {
                                ui.label(file.file_name().unwrap_or_default().to_string_lossy());
                            }
                        });
                        if self.format == Format::Csv {
                            ui.weak(cx.t("import.mappingHelp"));
                            ui.horizontal(|ui| {
                                if ui.button(cx.t("import.mapping")).clicked() {
                                    if let Some(path) = super::files::open_json(cx) {
                                        self.mapping = Some(path);
                                        self.invalidate();
                                    }
                                }
                                if let Some(file) = &self.mapping {
                                    ui.label(file.file_name().unwrap_or_default().to_string_lossy());
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(cx.t("import.row"));
                                if ui.add(egui::DragValue::new(&mut self.row).range(1..=u32::MAX)).changed() {
                                    self.invalidate();
                                }
                            });
                            ui.weak(cx.t("import.rowHelp"));
                        } else {
                            let presets = cx.project.presets();
                            let choices =
                                presets.iter().map(|(id, _)| (id.as_str(), format!("preset.{id}"))).collect::<Vec<_>>();
                            let choices = choices.iter().map(|(id, label)| (*id, label.as_str())).collect::<Vec<_>>();
                            if super::preferences::choice(ui, cx, "import.bcadPreset", &mut self.preset, &choices) {
                                self.invalidate();
                            }
                            ui.weak(cx.t("import.bcadHelp"));
                        }
                        if ui.button(cx.t("import.check")).clicked() {
                            self.start(cx);
                        }
                        self.review(ui, cx);
                    });
                    if self.pending.busy() {
                        ui.spinner();
                        cx.egui.request_repaint_after(std::time::Duration::from_millis(100));
                    }
                    if !self.error.is_empty() {
                        ui.colored_label(ui.visuals().error_fg_color, &self.error);
                    }
                    if ui.add_enabled(!self.pending.busy(), egui::Button::new(cx.t("common.cancel"))).clicked() {
                        self.open = false;
                    }
                });
            });
        if !self.pending.busy() {
            self.open &= open;
        }
    }
}

const ERRORS: &[(&str, &str)] = &[
    ("Il file BCAD supera 500 kB.", "import.error.bcadSize"),
    ("Il file BCAD deve essere codificato in UTF-8.", "import.error.encoding"),
    ("I file di importazione superano 512 kB.", "import.error.totalSize"),
    ("Il preset di mappatura deve essere un file JSON valido.", "import.error.json"),
    ("File BCAD XML non valido.", "import.error.xml"),
    ("Seleziona un file BCAD di testo.", "import.error.select"),
    ("Il file BCAD deve avere una dimensione fra 1 byte e 500 kB.", "import.error.bounds"),
    ("Dichiarazione XML BCAD non supportata.", "import.error.declaration"),
    ("Il file BCAD deve contenere proprietà Java XML.", "import.error.properties"),
    ("Proprietà XML BCAD non valida.", "import.error.property"),
    ("Il file BCAD contiene proprietà vuote o duplicate.", "import.error.duplicates"),
    ("Il file BCAD non contiene quote telaio riconosciute.", "import.error.noGeometry"),
];

const WARNINGS: &[(&str, &str)] = &[
    ("Tabular import only; this is not a BCAD parser.", "import.warning.table"),
    ("Vertical CSV import only; this is not a BCAD parser.", "import.warning.vertical"),
    ("Seat angle mapping must represent the BB-to-seat-top chord, not the upper tangent.", "import.warning.seat"),
    ("Assumed fields remain demonstration defaults and require review.", "import.warning.assumed"),
    ("La modalità del carro nel file non è convertita. Si usa la lunghezza del preset.", "import.warning.rear"),
    ("Il modello BikeCraft usa la sommità del piantone anche come giunzione dell’orizzontale.", "import.warning.joint"),
    ("La quota del piantone nel file non è centro–sommità. Si usa la lunghezza del preset.", "import.warning.seatLength"),
    ("L’angolo del piantone resta quello del preset. Il file BikeCAD può riferirlo al reggisella anziché alla corda.", "import.warning.seatAngle"),
    ("Il diametro esterno delle ruote viene dal file. Il diametro del cerchio viene dal preset.", "import.warning.wheels"),
    ("La coppia di quote anteriori è incompleta o non supportata. Si usano reach e stack del preset.", "import.warning.front"),
    ("La modalità del movimento centrale nel file non è convertita. Si usa il BB drop del preset.", "import.warning.bb"),
    ("Tubi sagomati, componenti e dettagli grafici del file restano fuori da questa importazione.", "import.warning.outside"),
    ("Alcune quote vengono ricalcolate dalle modalità importate usando il preset.", "import.warning.derived"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_request_uses_one_based_ui_rows_and_the_exact_mapping() {
        let root = std::env::temp_dir().join(format!("bikecraft-import-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("bikes.csv");
        let map = root.join("mapping.json");
        std::fs::write(&file, "name,reach\nRoad,385\nGravel,390\n").unwrap();
        let preset = json!({"columns":{"reach":{"field":"reach","unit":"mm"}}});
        std::fs::write(&map, serde_json::to_vec(&preset).unwrap()).unwrap();
        let mut input = Input {
            format: Format::Csv,
            file,
            mapping: Some(map.clone()),
            row: 2,
            preset: "road".into(),
            view: "top".into(),
        };
        let (route, body, mapping) = input.request(&I18n::new("en")).unwrap();
        assert_eq!(route, "/api/import-csv");
        assert_eq!(body["row"], 1);
        assert_eq!(body["view"], "top");
        assert_eq!(mapping, preset);
        input.row = 0;
        assert!(input.request(&I18n::new("en")).is_err());
        std::fs::write(map, "{").unwrap();
        assert_eq!(input.request(&I18n::new("en")).unwrap_err(), I18n::new("en").t("import.error.json"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn bcad_rejects_invalid_utf8_and_oversized_files_before_contacting_host() {
        let path = std::env::temp_dir().join(format!("bikecraft-bcad-{}", std::process::id()));
        let input = Input {
            format: Format::Bcad,
            file: path.clone(),
            mapping: None,
            row: 1,
            preset: "road".into(),
            view: "top".into(),
        };
        let tr = I18n::new("en");
        std::fs::write(&path, [0xff]).unwrap();
        assert_eq!(input.request(&tr).unwrap_err(), tr.t("import.error.encoding"));
        std::fs::write(&path, vec![b'a'; 500_001]).unwrap();
        assert_eq!(input.request(&tr).unwrap_err(), tr.t("import.error.bcadSize"));
        std::fs::write(&path, "<properties/>").unwrap();
        let (route, body, _) = input.request(&tr).unwrap();
        assert_eq!(route, "/api/import-bcad");
        assert_eq!(body["view"], "side");
        assert_eq!(body["preset"], "road");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn all_import_errors_and_warnings_have_the_same_studio_catalogue_keys() {
        for (source, key) in ERRORS.iter().chain(WARNINGS) {
            assert!(I18n::has(key), "{source} {key}");
        }
        assert_eq!(
            translated_error(&I18n::new("en"), "Valore numerico BCAD non valido per «reach»."),
            "Invalid BCAD number for “reach”."
        );
    }

    #[test]
    #[ignore = "Requires the staged desktop runtime and isolated desktop folders"]
    fn real_host_imports_csv_and_bcad_then_native_core_accepts_both() {
        let h = crate::areas::project::test_support::Harness::start();
        let client = h.host.client(&h.tr).unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let bcad = Input {
            format: Format::Bcad,
            file: root.join("tests/fixtures/core_contract/v1/bcad_geometry.bcad"),
            mapping: None,
            row: 1,
            preset: "road".into(),
            view: "side".into(),
        };
        let (route, body, _) = bcad.request(&h.tr).unwrap();
        let imported = client.post(route, &body).unwrap();
        let mut project = crate::project::road();
        project.replace(imported["document"].clone(), None).unwrap();
        assert!(imported["import_report"]["mapped_fields"].as_array().unwrap().len() > 5);
        assert!(project.preview()["svg"].as_str().unwrap().contains("<svg"));
        let preset: Value =
            serde_json::from_str(include_str!("../../../../../tests/fixtures/core_contract/v1/bikecad_preset.json"))
                .unwrap();
        let csv = std::fs::read_to_string(root.join("tests/fixtures/core_contract/v1/bikecad_numeric.csv")).unwrap();
        let imported =
            client.post("/api/import-csv", &json!({"csv_text":csv,"preset":preset,"row":0,"view":"side"})).unwrap();
        project.replace(imported["document"].clone(), None).unwrap();
        assert_eq!(imported["import_report"]["row"], 0);
    }
}

#[cfg(test)]
mod locale_tests {
    use super::*;
    #[test]
    fn quantities_match_studio_decimal_conventions_without_changing_codes() {
        for (language, decimal) in [
            ("it", "73,12345679"),
            ("en", "73.12345679"),
            ("de", "73,12345679"),
            ("es", "73,12345679"),
            ("fr", "73,12345679"),
            ("pt", "73,12345679"),
        ] {
            assert_eq!(quantity(&json!(73.123456789), language), decimal);
        }
        assert_eq!(quantity(&json!(400), "it"), "400");
        assert_eq!(quantity(&json!({"code":"ZONA.01"}), "it"), "ZONA.01");
        assert_eq!(quantity(&Value::Null, "en"), "—");
    }
}
