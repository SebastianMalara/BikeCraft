//! Studio's selectable construction CSV, backed by the shared presentation core.
use crate::area::{Cx, Pending};
use crate::core::Engine;
use crate::i18n::I18n;
use eframe::egui;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const FILE_LIMIT: u64 = 512_000;
const TOTAL_LIMIT: u64 = 32_000_000;

#[derive(Clone, Deserialize)]
struct Field {
    id: String,
    group: String,
    #[serde(rename = "default")]
    selected: bool,
}

#[derive(Clone)]
struct ProjectFile {
    path: PathBuf,
    name: String,
    size: u64,
}

#[derive(Debug)]
struct Problem {
    message: String,
    label: Option<String>,
    path: Option<String>,
    key: Option<&'static str>,
}

impl Problem {
    fn file(key: &'static str, name: &str) -> Self {
        Self { message: String::new(), label: Some(name.into()), path: None, key: Some(key) }
    }
    fn core(error: bikecraft_core::CoreError, labels: &[String]) -> Self {
        let row = error.path.strip_prefix("/payload/documents/");
        let (index, path) = row
            .and_then(|row| {
                let (index, path) =
                    row.split_once('/').map_or((row, None), |(index, path)| (index, Some(format!("/{path}"))));
                Some((index.parse::<usize>().ok()?, path))
            })
            .map_or((None, None), |(index, path)| (Some(index), path));
        Self { message: error.message, label: index.and_then(|i| labels.get(i).cloned()), path, key: None }
    }
    fn text(&self, tr: &I18n) -> String {
        let Some(label) = &self.label else { return self.message.clone() };
        if let Some(key) = self.key {
            return tr.f(key, &[("file", label)]);
        }
        if tr.language() == "it" {
            return format!("{label} · {}", self.message);
        }
        tr.f(
            if self.path.is_some() { "construction.invalidProjectField" } else { "construction.invalidProject" },
            &[("file", label), ("path", self.path.as_deref().unwrap_or_default())],
        )
    }
}

pub(super) fn plural(tr: &I18n, key: &str, count: usize) -> String {
    let one = count == 1 || (tr.language() == "fr" && count == 0);
    tr.f(&format!("{key}.{}", if one { "one" } else { "other" }), &[("count", &count.to_string())])
}

fn csv(current: Option<Value>, files: &[ProjectFile], fields: &[String], tr: &I18n) -> Result<Value, Problem> {
    let mut documents = Vec::new();
    let mut labels = Vec::new();
    if let Some(current) = current {
        documents.push(current);
        labels.push(tr.t("construction.openProject"));
    }
    for file in files {
        if file.size > FILE_LIMIT {
            return Err(Problem::file("construction.tooLarge", &file.name));
        }
        let bytes = std::fs::read(&file.path).map_err(|_| Problem::file("construction.invalidJson", &file.name))?;
        if bytes.len() as u64 > FILE_LIMIT {
            return Err(Problem::file("construction.tooLarge", &file.name));
        }
        // File.text() replaces malformed UTF-8 and consumes one leading BOM.
        let text = String::from_utf8_lossy(&bytes);
        let document = serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(&text))
            .map_err(|_| Problem::file("construction.invalidJson", &file.name))?;
        documents.push(document);
        labels.push(file.name.clone());
    }
    let engine = Engine::new().map_err(|message| Problem { message, label: None, path: None, key: None })?;
    bikecraft_presentation::construction::from_payload(
        &json!({"documents":documents,"fields":fields}),
        engine.resources(),
    )
    .map_err(|error| Problem::core(error, &labels))
}

pub struct Construction {
    fields: Vec<Field>,
    selected: BTreeSet<String>,
    files: Vec<ProjectFile>,
    include_current: bool,
    max_documents: usize,
    initialized: bool,
    work: Pending<Result<Value, Problem>>,
    destination: Option<(u64, PathBuf)>,
    opening: u64,
    status: String,
    reset_disclosures: bool,
    proof_configured: bool,
}

impl Default for Construction {
    fn default() -> Self {
        let catalog = bikecraft_presentation::construction::catalog();
        let fields: Vec<Field> = serde_json::from_value(catalog["fields"].clone()).expect("core construction catalog");
        let selected = fields.iter().filter(|f| f.selected).map(|f| f.id.clone()).collect();
        Self {
            fields,
            selected,
            files: Vec::new(),
            include_current: true,
            max_documents: catalog["max_documents"].as_u64().unwrap() as usize,
            initialized: false,
            work: Pending::default(),
            destination: None,
            opening: 0,
            status: String::new(),
            reset_disclosures: true,
            proof_configured: false,
        }
    }
}

impl Construction {
    fn columns(&self) -> Vec<String> {
        self.fields.iter().filter(|f| self.selected.contains(&f.id)).map(|f| f.id.clone()).collect()
    }
    fn defaults(&mut self) {
        self.selected = self.fields.iter().filter(|f| f.selected).map(|f| f.id.clone()).collect();
    }
    fn restore(&mut self, bytes: &[u8]) {
        if let Ok(ids) = serde_json::from_slice::<Vec<String>>(bytes) {
            self.selected = ids.into_iter().collect();
            if self.columns().is_empty() {
                self.defaults();
            }
        }
    }
    fn preference_path(cx: &Cx) -> Option<PathBuf> {
        Some(cx.host.paths.as_ref().ok()?.config_dir.join("construction-columns.json"))
    }
    fn persist(&self, cx: &Cx) {
        let columns = self.columns();
        if columns.is_empty() {
            return;
        }
        if let Some(path) = Self::preference_path(cx) {
            if let Some(parent) = path.parent() {
                if std::fs::create_dir_all(parent).is_ok() {
                    let _ = std::fs::write(path, serde_json::to_vec(&columns).unwrap());
                }
            }
        }
    }
    pub fn close(&mut self) {
        self.opening = self.opening.wrapping_add(1);
        self.include_current = true;
        self.files.clear();
        self.status.clear();
        self.reset_disclosures = true;
    }
    fn accept(&mut self, paths: Vec<PathBuf>, cx: &Cx) {
        let files: Result<Vec<_>, _> = paths
            .into_iter()
            .map(|path| {
                let size = std::fs::metadata(&path)?.len();
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                Ok::<_, std::io::Error>(ProjectFile { path, name, size })
            })
            .collect();
        let files = match files {
            Ok(files) => files,
            Err(error) => {
                self.status = error.to_string();
                return;
            }
        };
        let count = files.len() + usize::from(self.include_current);
        if files.is_empty() {
            self.status = cx.t("construction.empty");
        } else if count > self.max_documents || files.iter().map(|f| f.size).sum::<u64>() > TOTAL_LIMIT {
            self.status = cx.tr.f("construction.fileLimits", &[("count", &self.max_documents.to_string())]);
        } else {
            self.files = files;
            self.status.clear();
        }
    }
    fn folder(path: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
        let mut files = std::fs::read_dir(path)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("json")))
            .collect::<Vec<_>>();
        files.sort_by(|a, b| {
            let a = a.file_name().unwrap_or_default().to_string_lossy();
            let b = b.file_name().unwrap_or_default().to_string_lossy();
            super::collation::project_names(&a, &b)
        });
        Ok(files)
    }
    pub fn poll(&mut self, cx: &mut Cx) {
        if let Some(result) = self.work.take() {
            let Some((ticket, path)) = self.destination.take() else { return };
            if ticket != self.opening {
                return;
            }
            match result {
                Ok(result) => match std::fs::write(path, result["csv"].as_str().unwrap_or_default()) {
                    Ok(()) => {
                        self.status = cx.tr.f(
                            "construction.ready",
                            &[(
                                "projects",
                                &plural(cx.tr, "construction.projects", result["rows"].as_array().map_or(0, Vec::len)),
                            )],
                        )
                    }
                    Err(error) => self.status = error.to_string(),
                },
                Err(error) => {
                    self.status = error.text(cx.tr);
                    cx.fail(self.status.clone());
                }
            }
        }
    }

    fn start(&mut self, path: PathBuf, cx: &Cx) {
        let fields = self.columns();
        let count = self.files.len() + usize::from(self.include_current);
        if self.work.busy() || fields.is_empty() || count == 0 || count > self.max_documents {
            return;
        }
        let current = self.include_current.then(|| cx.project.document().clone());
        let files = self.files.clone();
        let tr = *cx.tr;
        self.destination = Some((self.opening, path));
        self.status = cx.t("construction.preparing");
        self.work.start(cx.egui, move || csv(current, &files, &fields, &tr));
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        if !self.initialized {
            self.initialized = true;
            if let Some(bytes) = Self::preference_path(cx).and_then(|path| std::fs::read(path).ok()) {
                self.restore(&bytes);
            }
        }
        let reset = self.reset_disclosures;
        let pose = super::proof::panel();
        let capture = pose.as_deref().is_some_and(|p| p.starts_with("construction"));
        if capture && !self.proof_configured {
            self.proof_configured = true;
            if let Some(paths) = std::env::var("BIKECRAFT_NATIVE_DOCUMENTS_FILES")
                .ok()
                .and_then(|text| serde_json::from_str::<Vec<PathBuf>>(&text).ok())
            {
                self.accept(paths, cx);
            }
            if let Some(path) = std::env::var_os("BIKECRAFT_NATIVE_DOCUMENTS_OUTPUT") {
                self.start(PathBuf::from(path), cx);
            }
        }
        egui::CollapsingHeader::new(cx.t("export.construction"))
            .id_salt("construction-export")
            .open(if capture { Some(true) } else { reset.then_some(false) })
            .show(ui, |ui| {
                ui.label(cx.t("export.constructionHelp"));
                ui.add_enabled_ui(!self.work.busy(), |ui| {
                    let title = cx.tr.f("construction.columnCount", &[("count", &self.columns().len().to_string())]);
                    egui::CollapsingHeader::new(title)
                        .id_salt("construction-fields")
                        .open(if pose.as_deref() == Some("construction-fields") {
                            Some(true)
                        } else {
                            reset.then_some(false)
                        })
                        .show(ui, |ui| {
                            for (group, key) in [
                                ("Telaio", "construction.group.frame"),
                                ("Quote a terra", "construction.group.ground"),
                                ("Forcella e ruote", "construction.group.wheels"),
                            ] {
                                egui::CollapsingHeader::new(cx.t(key))
                                    .id_salt(group)
                                    .default_open(group == "Telaio")
                                    .show(ui, |ui| {
                                        let mut changed = false;
                                        for field in self.fields.iter().filter(|f| f.group == group) {
                                            let mut selected = self.selected.contains(&field.id);
                                            if ui
                                                .checkbox(
                                                    &mut selected,
                                                    cx.t(&format!("construction.field.{}", field.id)),
                                                )
                                                .changed()
                                            {
                                                if selected {
                                                    self.selected.insert(field.id.clone());
                                                } else {
                                                    self.selected.remove(&field.id);
                                                }
                                                changed = true;
                                            }
                                        }
                                        if changed {
                                            self.persist(cx);
                                            self.status.clear();
                                        }
                                    });
                            }
                            if ui.button(cx.t("export.resetColumns")).clicked() {
                                self.defaults();
                                self.persist(cx);
                                self.status.clear();
                            }
                        });
                    egui::CollapsingHeader::new(cx.t("export.otherProjects"))
                        .id_salt("construction-projects")
                        .open(if pose.as_deref() == Some("construction-files") {
                            Some(true)
                        } else {
                            reset.then_some(false)
                        })
                        .show(ui, |ui| {
                            if ui.checkbox(&mut self.include_current, cx.t("export.includeCurrent")).changed() {
                                self.status = if self.files.len() + usize::from(self.include_current)
                                    > self.max_documents
                                {
                                    cx.tr.f("construction.countLimit", &[("count", &self.max_documents.to_string())])
                                } else {
                                    String::new()
                                };
                            }
                            if ui.button(cx.t("export.selectProjects")).clicked() {
                                if let Some(paths) = rfd::FileDialog::new()
                                    .add_filter(cx.t("desktop.fileFilter"), &["json"])
                                    .pick_files()
                                {
                                    self.accept(paths, cx);
                                }
                            }
                            if ui.button(cx.t("export.selectFolder")).clicked() {
                                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                    match Self::folder(&path) {
                                        Ok(paths) => self.accept(paths, cx),
                                        Err(error) => self.status = error.to_string(),
                                    }
                                }
                            }
                            ui.label(match self.files.as_slice() {
                                [] => cx.t("export.noOtherProjects"),
                                [file] => file.name.clone(),
                                files => plural(cx.tr, "construction.selected", files.len()),
                            });
                            if ui
                                .add_enabled(!self.files.is_empty(), egui::Button::new(cx.t("export.clearSelection")))
                                .clicked()
                            {
                                self.files.clear();
                                self.status.clear();
                            }
                        });
                    let count = self.files.len() + usize::from(self.include_current);
                    let fields = self.columns();
                    ui.label(cx.tr.f(
                        "construction.plan",
                        &[
                            ("projects", &plural(cx.tr, "construction.projects", count)),
                            ("columns", &plural(cx.tr, "construction.columns", fields.len())),
                        ],
                    ));
                    if ui
                        .add_enabled(
                            count > 0 && count <= self.max_documents && !fields.is_empty(),
                            egui::Button::new(cx.t("export.downloadConstruction")),
                        )
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("CSV", &["csv"])
                            .set_file_name("quote-costruzione.csv")
                            .save_file()
                        {
                            self.start(path, cx);
                        }
                    }
                });
                if self.work.busy() {
                    ui.spinner();
                }
                ui.label(&self.status);
            });
        self.reset_disclosures = false;
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing;
    use super::*;

    #[test]
    fn column_preferences_restore_defaults_and_export_in_catalog_order() {
        let mut model = Construction::default();
        let defaults = model.columns();
        assert!(defaults.contains(&"reach_mm".into()));
        model.restore(br#"["head_length_mm","reach_mm","unknown"]"#);
        assert_eq!(model.columns(), ["reach_mm", "head_length_mm"]);
        model.restore(br#"["unknown"]"#);
        assert_eq!(model.columns(), defaults);
        model.restore(br#"[]"#);
        assert_eq!(model.columns(), defaults);
        model.restore(br#"[3]"#);
        assert_eq!(model.columns(), defaults);
        for field in &model.fields {
            assert!(I18n::has(&format!("construction.field.{}", field.id)));
        }
        assert_eq!(plural(&I18n::new("fr"), "construction.projects", 0), "0 projet");
        assert_eq!(plural(&I18n::new("en"), "construction.projects", 0), "0 projects");
    }

    #[test]
    fn csv_uses_core_revisions_order_quoting_and_selected_dimensions() {
        let mut project = crate::project::road();
        project.apply(json!({"name":"Road, \"A\""}), None).unwrap();
        let folder = testing::folder("construction");
        let path = folder.join("second.json");
        std::fs::write(&path, serde_json::to_vec(project.document()).unwrap()).unwrap();
        let file = ProjectFile { size: std::fs::metadata(&path).unwrap().len(), path, name: "second.json".into() };
        let fields = vec!["reach_mm".into(), "stack_mm".into()];
        let result = csv(Some(project.document().clone()), &[file], &fields, &I18n::new("en")).unwrap();
        assert_eq!(result["filename"], "quote-costruzione.csv");
        assert_eq!(result["rows"].as_array().unwrap().len(), 2);
        assert_eq!(result["rows"][0]["revision"], result["rows"][1]["revision"]);
        let text = result["csv"].as_str().unwrap();
        assert!(text.starts_with("project,revision,reach_mm,stack_mm\r\n"));
        assert!(text.contains("\"Road, \"\"A\"\"\""));
        assert_eq!(result["rows"][0]["values"], json!([385., 555.]));
    }

    #[test]
    fn folder_selection_is_shallow_json_only_sorted_and_limits_preserve_the_previous_selection() {
        testing::with_cx(|cx| {
            let folder = testing::folder("selection");
            for name in ["Zeta.JSON", "alfa.json", "note.txt"] {
                std::fs::write(folder.join(name), b"{}").unwrap();
            }
            std::fs::create_dir(folder.join("nested")).unwrap();
            std::fs::write(folder.join("nested/ignored.json"), b"{}").unwrap();
            let paths = Construction::folder(&folder).unwrap();
            assert_eq!(
                paths.iter().map(|p| p.file_name().unwrap().to_string_lossy()).collect::<Vec<_>>(),
                ["alfa.json", "Zeta.JSON"]
            );
            let mut model = Construction::default();
            model.accept(paths, cx);
            assert_eq!(model.files.len(), 2);
            model.accept(Vec::new(), cx);
            assert_eq!(model.files.len(), 2);
            assert_eq!(model.status, cx.t("construction.empty"));
            let huge = folder.join("huge.json");
            std::fs::File::create(&huge).unwrap().set_len(TOTAL_LIMIT + 1).unwrap();
            model.accept(vec![huge], cx);
            assert_eq!(model.files.len(), 2);
            assert!(model.status.contains("32 MB"));
            model.max_documents = 1;
            model.accept(vec![folder.join("alfa.json")], cx);
            assert_eq!(model.files.len(), 2);
        });
    }

    #[test]
    fn unreadable_and_invalid_projects_identify_the_file_and_field_in_the_ui_language() {
        let folder = testing::folder("errors");
        let path = folder.join("broken.json");
        std::fs::write(&path, b"not json").unwrap();
        let mut file = ProjectFile { path: path.clone(), name: "broken.json".into(), size: 8 };
        let fields = vec!["reach_mm".into()];
        let tr = I18n::new("en");
        assert_eq!(csv(None, &[file.clone()], &fields, &tr).unwrap_err().key, Some("construction.invalidJson"));
        file.size = FILE_LIMIT + 1;
        assert_eq!(csv(None, &[file.clone()], &fields, &tr).unwrap_err().key, Some("construction.tooLarge"));
        file.size = 8;
        let mut document = crate::project::road().document().clone();
        document["geometry"]["reach"] = json!(-5);
        std::fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
        let error = csv(None, &[file], &fields, &tr).unwrap_err();
        assert!(error.text(&tr).contains("broken.json"));
        assert!(error.text(&I18n::new("it")).starts_with("broken.json · Progetto 1."));
    }

    #[test]
    fn closing_during_csv_preparation_never_overwrites_the_destination() {
        testing::with_cx(|cx| {
            let path = testing::folder("cancel-csv").join("table.csv");
            std::fs::write(&path, b"keep").unwrap();
            let mut model = Construction::default();
            let document = cx.project.document().clone();
            let fields = model.columns();
            let tr = *cx.tr;
            model.destination = Some((model.opening, path.clone()));
            model.work.start(cx.egui, move || csv(Some(document), &[], &fields, &tr));
            model.close();
            testing::wait(|| {
                model.poll(cx);
                !model.work.busy()
            });
            assert_eq!(std::fs::read(path).unwrap(), b"keep");
        });
    }
}
