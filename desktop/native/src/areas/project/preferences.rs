//! Studio preferences, using its versioned JSON format and validation.

use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::area::{Area, Bar, Cx, Request};
use crate::i18n::{I18n, LANGUAGES};
use crate::project::View;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub preferences_version: u8,
    pub start_view: String,
    pub ui_language: String,
    pub canvas_grid: bool,
    pub large_text: bool,
    pub paper: String,
    pub orientation: String,
    pub units: String,
    pub sheet_grid: bool,
    pub font: String,
    pub language: String,
    pub dpi: u16,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            preferences_version: 1,
            start_view: "side".into(),
            ui_language: "it".into(),
            canvas_grid: true,
            large_text: false,
            paper: "a4".into(),
            orientation: "landscape".into(),
            units: "mm".into(),
            sheet_grid: false,
            font: "sans".into(),
            language: "it".into(),
            dpi: 150,
        }
    }
}

impl Settings {
    /// Initial settings for Studio's scale sheet. DPI belongs to raster export,
    /// not to the sheet payload (which rejects unknown fields).
    #[allow(dead_code)]
    pub fn sheet_defaults(&self) -> Value {
        serde_json::json!({"paper":self.paper,"orientation":self.orientation,"units":self.units,
            "grid":self.sheet_grid,"font":self.font,"language":self.language})
    }

    fn initial() -> Self {
        let detected = I18n::detect().language().to_string();
        Self { ui_language: detected.clone(), language: detected, ..Self::default() }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        let language = |code: &str| LANGUAGES.iter().any(|(known, _)| *known == code);
        if self.preferences_version != 1
            || !["side", "top"].contains(&self.start_view.as_str())
            || !language(&self.ui_language)
            || !language(&self.language)
            || !["a4", "a3", "letter"].contains(&self.paper.as_str())
            || !["landscape", "portrait"].contains(&self.orientation.as_str())
            || !["mm", "in"].contains(&self.units.as_str())
            || !["sans", "mono"].contains(&self.font.as_str())
            || !(72..=300).contains(&self.dpi)
        {
            return Err("preferences.invalidValue");
        }
        Ok(())
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() > 32_000 {
            return Err("preferences.tooLarge");
        }
        let mut raw = super::files::parse_json(bytes).map_err(|_| "project.badJson")?;
        if !raw.is_object() || raw["preferences_version"].as_f64() != Some(1.0) {
            return Err("preferences.invalidFile");
        }
        let allowed = serde_json::to_value(Self::default()).unwrap();
        if raw.as_object().unwrap().keys().any(|key| allowed.get(key).is_none()) {
            return Err("preferences.invalidFile");
        }
        // JS accepts 150.0 as an integer, and rejects strings and booleans.
        for key in ["preferences_version", "dpi"] {
            if let Some(value) = raw.get(key) {
                let number = value.as_f64().ok_or("preferences.invalidValue")?;
                if number.fract() != 0.0 || !(0.0..=u16::MAX as f64).contains(&number) {
                    return Err("preferences.invalidValue");
                }
                raw[key] = Value::from(number as u16);
            }
        }
        let value: Self = serde_json::from_value(raw).map_err(|_| "preferences.invalidValue")?;
        value.validate()?;
        Ok(value)
    }
}

/// Sheet/export areas can read the applied defaults without owning preference UI.
#[allow(dead_code)]
pub fn current(context: &egui::Context) -> Settings {
    context.data(|data| data.get_temp::<Settings>(egui::Id::new("bikecraft.preferences"))).unwrap_or_default()
}

pub struct Preferences {
    open: bool,
    initialized: bool,
    initial: Settings,
    applied: Settings,
    draft: Settings,
    status: String,
    error: String,
    storage_warning: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        let initial = Settings::initial();
        Self {
            open: false,
            initialized: false,
            applied: initial.clone(),
            draft: initial.clone(),
            initial,
            status: String::new(),
            error: String::new(),
            storage_warning: false,
        }
    }
}

pub(super) fn choice(ui: &mut egui::Ui, cx: &Cx, label: &str, value: &mut String, choices: &[(&str, &str)]) -> bool {
    let before = value.clone();
    ui.horizontal(|ui| {
        ui.label(cx.t(label));
        let caption = |key: &str| if I18n::has(key) { cx.t(key) } else { key.to_string() };
        egui::ComboBox::from_id_salt(label)
            .selected_text(
                choices
                    .iter()
                    .find(|(id, _)| *id == value.as_str())
                    .map_or_else(|| value.clone(), |(_, text)| caption(text)),
            )
            .show_ui(ui, |ui| {
                for (id, text) in choices {
                    ui.selectable_value(value, id.to_string(), caption(text));
                }
            });
    });
    *value != before
}

impl Preferences {
    fn apply(&self, cx: &mut Cx, startup: bool) -> Result<(), String> {
        cx.project.set_drawing_language(&self.applied.ui_language)?;
        cx.project.set_canvas_grid(self.applied.canvas_grid);
        cx.request(Request::SetUiLanguage(self.applied.ui_language.clone()));
        cx.egui.data_mut(|data| data.insert_temp(egui::Id::new("bikecraft.preferences"), self.applied.clone()));
        debug_assert_eq!(current(cx.egui), self.applied);
        cx.egui.all_styles_mut(|style| {
            let base = egui::Style::default();
            for (key, font) in &mut style.text_styles {
                if let Some(original) = base.text_styles.get(key) {
                    font.size = original.size * if self.applied.large_text { 1.15 } else { 1.0 };
                }
            }
        });
        if startup && self.applied.start_view == "top" {
            cx.project.set_view(View::Top)?;
        }
        Ok(())
    }

    fn show(&mut self) {
        self.draft = self.applied.clone();
        self.status = if self.storage_warning { "preferences.readFailed".into() } else { String::new() };
        self.error.clear();
        self.open = true;
    }

    fn save(&mut self, cx: &mut Cx) -> Result<(), String> {
        self.draft.validate().map_err(|key| cx.t(key))?;
        let paths = cx.host.paths.as_ref().map_err(Clone::clone)?;
        let path = paths.config_dir.join("preferences.json");
        super::files::write_json(&path, &serde_json::to_value(&self.draft).unwrap())
            .map_err(|_| cx.t("preferences.saveFailed"))?;
        self.applied = self.draft.clone();
        self.apply(cx, false)?;
        self.storage_warning = false;
        self.open = false;
        Ok(())
    }
}

impl Area for Preferences {
    fn id(&self) -> &'static str {
        "preferences"
    }
    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Project && ui.button(cx.t("preferences.title")).clicked() {
            self.show();
        }
    }
    fn poll(&mut self, cx: &mut Cx) {
        if self.initialized {
            return;
        }
        self.initialized = true;
        super::text::install_symbol_fallback(cx.egui);
        if let Ok(paths) = &cx.host.paths {
            match std::fs::read(paths.config_dir.join("preferences.json")) {
                Ok(bytes) => match Settings::parse(&bytes) {
                    Ok(value) => self.applied = value,
                    Err(_) => self.storage_warning = true,
                },
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => self.storage_warning = true,
            }
        }
        if let Err(error) = self.apply(cx, true) {
            cx.fail(error);
        }
    }
    fn handle(&mut self, request: &Request, _cx: &mut Cx) -> bool {
        if matches!(request, Request::Open(id) if id == self.id()) {
            self.show();
            true
        } else {
            false
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        if cx.egui.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.open = false;
            return;
        }
        let context = cx.egui.clone();
        let mut open = true;
        egui::Window::new(cx.t("preferences.title"))
            .id(egui::Id::new(self.id()))
            .open(&mut open)
            .default_width(550.0)
            .collapsible(false)
            .show(&context, |ui| {
                egui::ScrollArea::vertical().max_height(670.0).show(ui, |ui| {
                    let before = self.draft.clone();
                    ui.label(cx.t("desktop.project.preferencesScope"));
                    choice(
                        ui,
                        cx,
                        "preferences.startView",
                        &mut self.draft.start_view,
                        &[("side", "common.side"), ("top", "common.rearPlan")],
                    );
                    choice(ui, cx, "preferences.uiLanguage", &mut self.draft.ui_language, &LANGUAGES);
                    ui.weak(cx.t("preferences.languageHelp"));
                    ui.checkbox(&mut self.draft.canvas_grid, cx.t("preferences.canvasGrid"));
                    ui.checkbox(&mut self.draft.large_text, cx.t("preferences.largeText"));
                    egui::CollapsingHeader::new(cx.t("preferences.sheets")).show(ui, |ui| {
                        choice(
                            ui,
                            cx,
                            "common.format",
                            &mut self.draft.paper,
                            &[("a4", "A4"), ("a3", "A3"), ("letter", "Letter")],
                        );
                        choice(
                            ui,
                            cx,
                            "preferences.orientation",
                            &mut self.draft.orientation,
                            &[("landscape", "preferences.landscape"), ("portrait", "preferences.portrait")],
                        );
                        choice(
                            ui,
                            cx,
                            "preferences.units",
                            &mut self.draft.units,
                            &[("mm", "preferences.millimetres"), ("in", "preferences.inches")],
                        );
                        choice(ui, cx, "preferences.sheetLanguage", &mut self.draft.language, &LANGUAGES);
                        choice(
                            ui,
                            cx,
                            "preferences.font",
                            &mut self.draft.font,
                            &[("sans", "Sans serif"), ("mono", "preferences.mono")],
                        );
                        ui.horizontal(|ui| {
                            ui.label(cx.t("preferences.resolution"));
                            ui.add(egui::DragValue::new(&mut self.draft.dpi).range(72..=300));
                        });
                        ui.checkbox(&mut self.draft.sheet_grid, cx.t("preferences.sheetGrid"));
                    });
                    if self.draft != before {
                        self.status.clear();
                        self.error.clear();
                    }
                    egui::CollapsingHeader::new(cx.t("preferences.transfer")).show(ui, |ui| {
                        if ui.button(cx.t("preferences.openJson")).clicked() {
                            if let Some(path) = super::files::open_json(cx) {
                                match super::files::read_limited(&path, 32_000)
                                    .map_err(|key| cx.t(key))
                                    .and_then(|bytes| Settings::parse(&bytes).map_err(|key| cx.t(key)))
                                {
                                    Ok(value) => {
                                        self.draft = value;
                                        self.status = "preferences.imported".into();
                                        self.error.clear();
                                    }
                                    Err(error) => self.error = error,
                                }
                            }
                        }
                        if ui.button(cx.t("preferences.download")).clicked() {
                            match self.draft.validate() {
                                Ok(()) => {
                                    if let Err(error) = super::files::save_json(
                                        cx,
                                        &serde_json::to_value(&self.draft).unwrap(),
                                        "bikecraft-preferenze.json",
                                    ) {
                                        self.error = error;
                                    }
                                }
                                Err(key) => self.error = cx.t(key),
                            }
                        }
                        if ui.button(cx.t("preferences.reset")).clicked() {
                            self.draft = self.initial.clone();
                            self.status = "preferences.resetDraft".into();
                            self.error.clear();
                        }
                    });
                    if !self.status.is_empty() {
                        ui.label(cx.t(&self.status));
                    }
                    if !self.error.is_empty() {
                        ui.colored_label(ui.visuals().error_fg_color, &self.error);
                    }
                    ui.horizontal(|ui| {
                        if ui.button(cx.t("common.cancel")).clicked() {
                            self.open = false;
                        }
                        if ui.button(cx.t("preferences.save")).clicked() {
                            if let Err(error) = self.save(cx) {
                                self.error = error;
                            }
                        }
                    });
                });
            });
        self.open &= open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sheet_defaults_are_accepted_by_real_presentation_and_leave_project_and_ui_language_alone() {
        let project = crate::project::road();
        let before = project.document().clone();
        let settings = Settings {
            paper: "a3".into(),
            orientation: "portrait".into(),
            units: "in".into(),
            sheet_grid: true,
            font: "mono".into(),
            language: "de".into(),
            ui_language: "fr".into(),
            dpi: 300,
            ..Default::default()
        };
        let payload = serde_json::json!({"document":project.document(),"view":"side","settings":settings.sheet_defaults(),"ui_language":settings.ui_language});
        let sheet = project
            .engine()
            .presentation(|resources| bikecraft_presentation::sheet::from_payload(&payload, resources))
            .unwrap();
        assert!(sheet["svg"].as_str().unwrap().contains("<svg"));
        assert!(settings.sheet_defaults().get("dpi").is_none());
        assert_eq!(settings.dpi, 300);
        assert_eq!(project.document(), &before);
        assert!(!project.is_modified());
    }
    #[test]
    fn preferences_accept_studio_defaults_and_preserve_all_six_languages() {
        for (code, _) in LANGUAGES {
            let settings = Settings { ui_language: code.into(), language: code.into(), ..Settings::default() };
            assert_eq!(Settings::parse(&serde_json::to_vec(&settings).unwrap()).unwrap(), settings);
        }
        let minimal = Settings::parse(br#"{"preferences_version":1.0,"dpi":150.0}"#).unwrap();
        assert_eq!(minimal, Settings::default());
        assert_eq!(Settings::parse(b"\xef\xbb\xbf{\"preferences_version\":1}").unwrap(), Settings::default());
    }

    #[test]
    fn preferences_reject_unknown_keys_types_versions_and_out_of_range_values() {
        for (value, expected) in [
            (json!([]), "preferences.invalidFile"),
            (json!({}), "preferences.invalidFile"),
            (json!({"preferences_version":true}), "preferences.invalidFile"),
            (json!({"preferences_version":2}), "preferences.invalidFile"),
            (json!({"preferences_version":1,"secret":1}), "preferences.invalidFile"),
            (json!({"preferences_version":1,"canvas_grid":"true"}), "preferences.invalidValue"),
            (json!({"preferences_version":1,"dpi":71}), "preferences.invalidValue"),
            (json!({"preferences_version":1,"dpi":301}), "preferences.invalidValue"),
            (json!({"preferences_version":1,"dpi":150.5}), "preferences.invalidValue"),
            (json!({"preferences_version":1,"language":"xx"}), "preferences.invalidValue"),
            (json!({"preferences_version":1,"start_view":"cockpit"}), "preferences.invalidValue"),
        ] {
            assert_eq!(Settings::parse(&serde_json::to_vec(&value).unwrap()).unwrap_err(), expected);
        }
        assert_eq!(Settings::parse(&[b' '; 32_001]).unwrap_err(), "preferences.tooLarge");
        assert_eq!(Settings::parse(b"{").unwrap_err(), "project.badJson");
    }

    #[test]
    #[ignore = "Requires the staged desktop runtime and isolated desktop folders"]
    fn saved_preferences_apply_languages_grid_and_start_view_without_editing_project() {
        let mut h = crate::areas::project::test_support::Harness::start();
        let original = h.project.document().clone();
        let mut area = Preferences::default();
        h.cx(|cx| area.poll(cx));
        area.draft = Settings {
            ui_language: "fr".into(),
            language: "de".into(),
            canvas_grid: false,
            large_text: true,
            start_view: "top".into(),
            paper: "a3".into(),
            dpi: 300,
            ..Settings::default()
        };
        h.cx(|cx| area.save(cx)).unwrap();
        assert_eq!(h.tr.language(), "fr");
        assert_eq!(current(&h.egui).language, "de");
        assert!(!h.project.preview()["svg"].as_str().unwrap().contains("fill=\"url(#bike-grid)\""));
        assert_eq!(h.project.document(), &original);
        assert!(!h.project.is_modified() && !h.project.can_undo());
        let mut reopened = Preferences::default();
        h.cx(|cx| reopened.poll(cx));
        assert_eq!(reopened.applied, area.applied);
        assert_eq!(h.project.view(), View::Top);
        h.project.apply(serde_json::json!({"reach":395.0}), None).unwrap();
        assert!(!h.project.preview()["svg"].as_str().unwrap().contains("fill=\"url(#bike-grid)\""));
    }
}
