//! Revision/history and local-photo comparison, calibration templates and morph export.
use super::ui::{self, BytesJob, SvgPreview};
use crate::{area::Cx, drawing::export};
use eframe::egui;
use serde_json::{json, Value};

fn compare(current: &Value, reference: Option<&Value>, anchor: &str, language: &str) -> Result<Value, String> {
    let engine = crate::core::Engine::new()?;
    let mut payload = json!({"current":current,"anchor":anchor,"language":language});
    if let Some(reference) = reference {
        payload["reference"] = reference.clone();
    }
    engine.presentation(|resources| bikecraft_presentation::comparison::from_payload(&payload, resources))
}
pub struct Comparison {
    pub open: bool,
    reference: Option<Value>,
    result: Option<Value>,
    anchor: String,
    opacity: u8,
    preview: SvgPreview,
    status: String,
    frames: String,
    width: String,
    delay: String,
    alignment: String,
    repeat: bool,
    boomerang: bool,
    job: BytesJob,
    photo_mode: bool,
    photos: super::photo::Photos,
    history: Vec<Value>,
    history_index: usize,
    reference_notice: Option<String>,
    just_opened: bool,
    return_to_archive: bool,
}
impl Default for Comparison {
    fn default() -> Self {
        Self {
            open: false,
            reference: None,
            result: None,
            anchor: "bb".into(),
            opacity: 55,
            preview: SvgPreview::default(),
            status: String::new(),
            frames: "12".into(),
            width: "800".into(),
            delay: "120".into(),
            alignment: "bb".into(),
            repeat: true,
            boomerang: false,
            job: BytesJob::default(),
            photo_mode: false,
            photos: super::photo::Photos::default(),
            history: Vec::new(),
            history_index: 0,
            reference_notice: None,
            just_opened: false,
            return_to_archive: false,
        }
    }
}
impl Comparison {
    pub fn show(&mut self, cx: &Cx) {
        self.open = true;
        self.return_to_archive = false;
        self.just_opened = true;
        self.job.status.clear();
        self.history = cx.project.undo_documents();
        self.history_index = 0;
        self.photos.reopen();
        self.refresh(cx);
    }
    pub fn show_archive(
        &mut self,
        cx: &Cx,
        reference: crate::areas::project::handoff::ArchiveReference,
    ) -> Result<(), String> {
        // Validate before replacing the prior reference or presentation mode.
        self.adopt(cx, reference.document)?;
        self.photo_mode = false;
        self.reference_notice = Some(cx.tr.f(
            "comparison.archiveReference",
            &[("revision", &reference.revision.chars().take(12).collect::<String>())],
        ));
        self.show(cx);
        self.return_to_archive = true;
        Ok(())
    }

    fn refresh(&mut self, cx: &Cx) {
        match compare(
            cx.project.document(),
            if self.photo_mode { None } else { self.reference.as_ref() },
            &self.anchor,
            cx.tr.language(),
        ) {
            Ok(result) => {
                self.result = Some(result);
                self.status = if !self.photo_mode && self.reference.is_none() {
                    cx.t("comparison.captureHelp")
                } else {
                    String::new()
                };
            }
            Err(e) => {
                self.result = None;
                self.status = e
            }
        }
    }
    fn adopt(&mut self, cx: &Cx, reference: Value) -> Result<(), String> {
        let result = compare(cx.project.document(), Some(&reference), &self.anchor, cx.tr.language())?;
        self.reference = Some(reference);
        self.result = Some(result);
        self.status.clear();
        Ok(())
    }
    fn rendered(&self) -> String {
        let Some(result) = &self.result else { return String::new() };
        let source = result["svg"].as_str().or_else(|| result["current"]["svg"].as_str()).unwrap_or_default();
        let Ok(xml) = usvg::roxmltree::Document::parse(source) else { return source.into() };
        let Some(layer) = xml.descendants().find(|n| n.attribute("data-comparison-layer") == Some("reference")) else {
            return source.into();
        };
        let mut svg = source.to_string();
        let value = format!("{}", f64::from(self.opacity) / 100.);
        if let Some(attr) = layer.attributes().find(|a| a.name() == "opacity") {
            svg.replace_range(attr.range_value(), &value);
        } else {
            let at = layer.range().start + 2;
            svg.insert_str(at, &format!(" opacity=\"{value}\" "));
        }
        svg
    }
    pub fn poll(&mut self, cx: &mut Cx) {
        self.job.poll(cx);
        self.photos.poll(cx);
    }
    fn busy(&self) -> bool {
        self.job.busy() || self.photos.busy()
    }
    fn use_history(&mut self, cx: &Cx) -> Result<(), String> {
        let Some(document) = self.history.get(self.history_index).cloned() else { return Ok(()) };
        self.adopt(cx, document)?;
        self.reference_notice = Some(cx.t("comparison.historyReference"));
        self.status = cx.t("comparison.historyReference");
        Ok(())
    }
    fn morph(&mut self, cx: &Cx, path: std::path::PathBuf) {
        let (Some(frames), Some(width), Some(delay), Some(from)) = (
            ui::integer(&self.frames, 2, 48),
            ui::integer(&self.width, 160, 1200),
            ui::integer(&self.delay, 20, 5000).filter(|v| v % 10 == 0),
            self.reference.clone(),
        ) else {
            return;
        };
        let (to, alignment, language, repeat, boomerang) = (
            cx.project.document().clone(),
            self.alignment.clone(),
            cx.tr.language().to_string(),
            self.repeat,
            self.boomerang,
        );
        self.job.start(cx, path, cx.t("comparison.calculating"), cx.t("comparison.gifReady"), move || {
            let engine = crate::core::Engine::new()?;
            let scene = engine.presentation(|resources| {
                bikecraft_presentation::morph::from_payload(
                    &json!({"from":from,"to":to,"frame_count":frames,"alignment":alignment,"language":language}),
                    resources,
                )
            })?;
            let settings = serde_json::from_value(
                json!({"width_px":width,"delay_ms":delay,"repeat":repeat,"boomerang":boomerang}),
            )
            .map_err(|e| e.to_string())?;
            export::animation::encode(
                &scene["frames"]
                    .as_array()
                    .ok_or("Missing morph frames")?
                    .iter()
                    .map(|v| v.as_str().unwrap_or_default().into())
                    .collect::<Vec<_>>(),
                settings,
            )
            .map(|a| a.bytes)
        });
    }
    pub fn window(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        if !super::availability::ordinary(cx.project.document()) {
            self.open = false;
            self.job.cancel();
            self.photos.close();
            return;
        }
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("documents-comparison")).show(cx.egui, |ui| {
            ui.set_width(720.);
            ui.heading(cx.t("comparison.title"));
            ui.label(cx.t("comparison.help"));
            let mut scroll = egui::ScrollArea::vertical().max_height(560.);
            if super::proof::panel().as_deref() == Some("comparison-differences") {
                scroll = scroll.vertical_scroll_offset(330.);
            }
            if super::proof::panel().as_deref() == Some("comparison-archive") {
                scroll = scroll.vertical_scroll_offset(100.);
            }
            if super::proof::panel().as_deref() == Some("comparison-photo-fields") {
                scroll = scroll.vertical_scroll_offset(350.);
            }
            scroll.show(ui, |ui| {
                ui.add_enabled_ui(!self.busy(), |ui| {
                    let mut mode = if self.photo_mode { "photo".into() } else { "revision".into() };
                    if ui::select(
                        ui,
                        cx,
                        "comparison-mode",
                        "comparison.reference",
                        &mut mode,
                        &[("revision", "comparison.revision"), ("photo", "comparison.photo")],
                    ) {
                        self.photo_mode = mode == "photo";
                        self.refresh(cx);
                        self.photos.status.clear();
                    }
                });
                if !self.photo_mode {
                    ui.add_enabled_ui(!self.busy(), |ui| self.revision_controls(ui, cx));
                } else {
                    let datums = self.result.as_ref().map_or(Value::Null, |r| r["current"]["datums_mm"].clone());
                    ui.add_enabled_ui(!self.busy(), |ui| self.photos.controls(ui, cx, &datums, &mut self.opacity));
                }
                ui.label(&self.status);
                if self.photo_mode {
                    ui.label(&self.photos.status);
                }
                if let Some(result) = self.result.clone() {
                    let background = ui.painter().add(egui::Shape::Noop);
                    if let Some((response, view)) = self.preview.show(ui, &self.rendered(), 300.) {
                        ui.painter().set(background, egui::Shape::rect_filled(response.rect, 0., egui::Color32::WHITE));
                        if self.photo_mode {
                            if let Some(shape) = self.photos.overlay(ui, response.rect, view, self.opacity) {
                                ui.painter().with_clip_rect(response.rect).set(
                                    background,
                                    egui::Shape::Vec(vec![
                                        egui::Shape::rect_filled(response.rect, 0., egui::Color32::WHITE),
                                        shape,
                                    ]),
                                );
                            }
                        }
                    }
                    for (name, key) in
                        [("current", "comparison.legendCurrent"), ("reference", "comparison.legendReference")]
                    {
                        let layer = &result[name];
                        if self.photo_mode && name == "reference" {
                            continue;
                        }
                        if layer.is_object() {
                            ui.label(
                                cx.tr.f(
                                    key,
                                    &[
                                        ("project", layer["project"].as_str().unwrap_or_default()),
                                        (
                                            "revision",
                                            &layer["revision"]
                                                .as_str()
                                                .unwrap_or_default()
                                                .chars()
                                                .take(12)
                                                .collect::<String>(),
                                        ),
                                    ],
                                ),
                            );
                        }
                    }
                    if !self.photo_mode {
                        if let Some(notice) = &self.reference_notice {
                            ui.label(notice);
                        }
                    } else if let Some(legend) = self.photos.legend(cx) {
                        ui.label(legend);
                    }
                    if result["reference"].is_object()
                        || self.photo_mode && self.photos.photo.as_ref().is_some_and(|p| p.calibration.is_some())
                    {
                        ui.add(egui::Slider::new(&mut self.opacity, 0..=100).text(cx.t("comparison.opacity")));
                    }
                    if !self.photo_mode && result["reference"].is_object() {
                        egui::CollapsingHeader::new(cx.t("comparison.deltas"))
                            .open(
                                self.just_opened
                                    .then(|| super::proof::panel().as_deref() == Some("comparison-differences")),
                            )
                            .show(ui, |ui| {
                                for row in result["deltas"].as_array().into_iter().flatten() {
                                    ui.label(format!(
                                        "{}: {} → {} {} ({})",
                                        row["label"].as_str().unwrap_or_default(),
                                        ui::display_number(row["reference"].as_f64().unwrap_or(0.), 3, cx.tr),
                                        ui::display_number(row["current"].as_f64().unwrap_or(0.), 3, cx.tr),
                                        row["unit"].as_str().unwrap_or_default(),
                                        signed(row["delta"].as_f64().unwrap_or(0.), cx.tr)
                                    ));
                                }
                                if ui.button(cx.t("comparison.downloadDeltas")).clicked() {
                                    if let Some(path) = ui::save_path("differenze-revisioni.csv", "csv") {
                                        cx.report(
                                            std::fs::write(path, result["csv"].as_str().unwrap_or_default())
                                                .map_err(|e| e.to_string()),
                                            None,
                                        );
                                    }
                                }
                            });
                        if result["evidence_changes"].as_array().is_some_and(|rows| !rows.is_empty()) {
                            egui::CollapsingHeader::new(cx.t("comparison.evidence"))
                                .open(self.just_opened.then_some(false))
                                .show(ui, |ui| {
                                    for row in result["evidence_changes"].as_array().into_iter().flatten() {
                                        let field = row["field"].as_str().unwrap_or_default();
                                        let key = format!("geometry.field.{field}");
                                        ui.label(if crate::i18n::I18n::has(&key) { cx.t(&key) } else { field.into() });
                                        for (value, label) in [
                                            (&row["before"], "comparison.evidence.reference"),
                                            (&row["after"], "comparison.evidence.current"),
                                        ] {
                                            ui.label(format!("{}: {}", cx.t(label), evidence(value, cx)));
                                        }
                                    }
                                });
                        }
                        egui::CollapsingHeader::new(cx.t("comparison.morph"))
                            .open(self.just_opened.then_some(false))
                            .show(ui, |ui| {
                                ui.label(cx.t("comparison.morphHelp"));
                                ui.add_enabled_ui(!self.job.busy(), |ui| {
                                    let mut changed = ui::field(ui, cx, "comparison.frames", &mut self.frames);
                                    changed |= ui::field(ui, cx, "comparison.width", &mut self.width);
                                    changed |= ui::field(ui, cx, "comparison.delay", &mut self.delay);
                                    changed |= ui::select(
                                        ui,
                                        cx,
                                        "morph-alignment",
                                        "comparison.gifAlignment",
                                        &mut self.alignment,
                                        &[
                                            ("bb", "comparison.anchor.bb"),
                                            ("rear_wheel", "comparison.rearWheel"),
                                            ("center", "comparison.center"),
                                        ],
                                    );
                                    changed |= ui.checkbox(&mut self.repeat, cx.t("comparison.repeat")).changed();
                                    changed |= ui.checkbox(&mut self.boomerang, cx.t("comparison.boomerang")).changed();
                                    if changed {
                                        self.job.status.clear();
                                    }
                                    let valid = ui::integer(&self.frames, 2, 48).is_some()
                                        && ui::integer(&self.width, 160, 1200).is_some()
                                        && ui::integer(&self.delay, 20, 5000).is_some_and(|v| v % 10 == 0);
                                    if ui
                                        .add_enabled(valid, egui::Button::new(cx.t("comparison.downloadMorph")))
                                        .clicked()
                                    {
                                        if let Some(path) = ui::save_path("morph-bikecraft.gif", "gif") {
                                            self.morph(cx, path);
                                        }
                                    }
                                });
                                ui.label(&self.job.status);
                            });
                    }
                }
            });
            ui.horizontal(|ui| {
                close = ui.button(cx.t("common.close")).clicked();
                if !self.photo_mode
                    && ui
                        .add_enabled(
                            self.result.as_ref().is_some_and(|r| r["reference"].is_object()) && !self.busy(),
                            egui::Button::new(cx.t("comparison.downloadSvg")),
                        )
                        .clicked()
                {
                    if let Some(path) = ui::save_path("confronto-bikecraft.svg", "svg") {
                        cx.report(std::fs::write(path, self.rendered()).map_err(|e| e.to_string()), None);
                    }
                }
            });
        });
        self.just_opened = false;
        if close || ui::close(&modal, cx) {
            self.open = false;
            self.job.cancel();
            self.photos.close();
            self.history.clear();
            if std::mem::take(&mut self.return_to_archive) {
                cx.request(crate::area::Request::Open("archive-return".into()));
            }
        }
    }
    fn revision_controls(&mut self, ui: &mut egui::Ui, cx: &Cx) {
        ui.horizontal(|ui| {
            if ui.button(cx.t("comparison.capture")).clicked() {
                self.reference = Some(cx.project.document().clone());
                self.refresh(cx);
                self.reference_notice = None;
                self.status = cx.t("comparison.captured");
            }
            if self.reference.is_some() && ui.button(cx.t("comparison.clearRevision")).clicked() {
                self.reference = None;
                self.reference_notice = None;
                self.refresh(cx);
                self.status = cx.t("comparison.revisionRemoved");
            }
        });
        if !self.history.is_empty() {
            egui::CollapsingHeader::new(cx.t("comparison.sessionHistory"))
                .open(self.just_opened.then(|| super::proof::panel().as_deref() == Some("comparison-history")))
                .show(ui, |ui| {
                    ui.label(cx.t("comparison.historyEdit"));
                    egui::ComboBox::from_id_salt("comparison-history-index")
                        .selected_text(history_label(self.history_index, cx))
                        .show_ui(ui, |ui| {
                            for i in 0..self.history.len() {
                                ui.selectable_value(&mut self.history_index, i, history_label(i, cx));
                            }
                        });
                    if ui.button(cx.t("comparison.useHistory")).clicked() {
                        if let Err(e) = self.use_history(cx) {
                            self.status = e;
                        }
                    }
                });
        }
        egui::CollapsingHeader::new(cx.t("comparison.revisionOptions")).open(self.just_opened.then_some(false)).show(
            ui,
            |ui| {
                if ui.button(cx.t("comparison.json")).clicked() {
                    if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                        match ui::parse_project(&path, cx.tr, "comparison.unreadableJson")
                            .map_err(
                                |e| if e == cx.t("project.tooLarge") { cx.t("comparison.projectTooBig") } else { e },
                            )
                            .and_then(|doc| self.adopt(cx, doc))
                        {
                            Ok(()) => {
                                self.reference_notice = None;
                                self.status = cx.tr.f(
                                    "comparison.referenceOpened",
                                    &[("file", &path.file_name().unwrap_or_default().to_string_lossy())],
                                );
                            }
                            Err(e) => self.status = e,
                        }
                    }
                }
                if ui::select(
                    ui,
                    cx,
                    "comparison-anchor",
                    "comparison.anchor",
                    &mut self.anchor,
                    &[
                        ("bb", "comparison.anchor.bb"),
                        ("rear_axle", "comparison.anchor.rear_axle"),
                        ("front_axle", "comparison.anchor.front_axle"),
                        ("head_top", "comparison.anchor.head_top"),
                    ],
                ) {
                    self.refresh(cx);
                }
            },
        );
    }
    pub fn proof(&mut self, cx: &mut Cx) {
        let panel = super::proof::panel().unwrap_or_default();
        if panel == "comparison-history" {
            let reach = cx.project.preview()["controls"]["reach"].as_f64().unwrap_or(380.);
            let result = cx.project.edit("project.geometry", json!({"changes":{"reach":reach+25.}}), None);
            cx.report(result, None);
        }
        self.photo_mode = panel.starts_with("comparison-photo");
        self.reference = Some(cx.project.document().clone());
        self.show(cx);
        if self.photo_mode {
            let datums = self.result.as_ref().map_or(Value::Null, |r| r["current"]["datums_mm"].clone());
            self.photos.proof(cx, &datums, &mut self.opacity, &panel);
            return;
        }
        if panel == "comparison-history" {
            if let Err(e) = self.use_history(cx) {
                self.status = e;
            }
        }
        if let Some(path) = std::env::var_os("BIKECRAFT_NATIVE_DOCUMENTS_REFERENCE") {
            match ui::parse_project(std::path::Path::new(&path), cx.tr, "comparison.unreadableJson")
                .and_then(|doc| self.adopt(cx, doc))
            {
                Ok(()) => {}
                Err(e) => self.status = e,
            }
        }
    }
}
fn history_label(index: usize, cx: &Cx) -> String {
    cx.tr.f(
        if index == 0 { "comparison.historyLatest" } else { "comparison.historyEarlier" },
        &[("count", &ui::display_number((index + 1) as f64, 0, cx.tr))],
    )
}
fn signed(value: f64, tr: &crate::i18n::I18n) -> String {
    format!("{}{}", if value.is_sign_negative() { "-" } else { "+" }, ui::display_number(value.abs(), 3, tr))
}
fn evidence(value: &Value, cx: &Cx) -> String {
    if value.is_null() {
        return cx.t("comparison.evidenceNone");
    }
    let basis = value["basis"].as_str().unwrap_or_default();
    let key = format!("comparison.evidenceBasis.{basis}");
    [
        if crate::i18n::I18n::has(&key) { cx.t(&key) } else { basis.into() },
        value["reference"].as_str().unwrap_or_default().into(),
        value["note"].as_str().unwrap_or_default().into(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_reference_is_validated_read_only_and_closing_returns_to_archive() {
        super::super::testing::with_cx(|cx| {
            let reference = cx.project.document().clone();
            cx.project.apply(json!({"reach":410.}), None).unwrap();
            let before = (cx.project.document().clone(), cx.project.revision(), cx.project.is_modified());
            let mut comparison = Comparison { photo_mode: true, ..Default::default() };
            comparison
                .show_archive(
                    cx,
                    crate::areas::project::handoff::ArchiveReference {
                        document: reference.clone(),
                        revision: "0123456789abcdef0123456789".into(),
                    },
                )
                .unwrap();
            assert!(!comparison.photo_mode);
            assert_eq!(comparison.reference.as_ref(), Some(&reference));
            assert_eq!(comparison.reference_notice.as_deref(), Some("Archived revision · 0123456789ab"));
            assert!(comparison
                .show_archive(
                    cx,
                    crate::areas::project::handoff::ArchiveReference {
                        document: json!({"broken":true}),
                        revision: "bad".into(),
                    }
                )
                .is_err());
            assert_eq!(comparison.reference.as_ref(), Some(&reference));
            let context = cx.egui.clone();
            let _ = context.run_ui(egui::RawInput::default(), |_| comparison.window(cx));
            let _ = context.run_ui(
                egui::RawInput {
                    events: vec![egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ..Default::default()
                },
                |_| comparison.window(cx),
            );
            assert!(!comparison.open);
            assert!(cx.requests.contains(&crate::area::Request::Open("archive-return".into())));
            assert_eq!((cx.project.document().clone(), cx.project.revision(), cx.project.is_modified()), before);
        });
    }

    #[test]
    fn session_history_excludes_current_redo_and_failed_edits_and_is_read_only() {
        super::super::testing::with_cx(|cx| {
            let initial = cx.project.document().clone();
            assert!(cx.project.undo_documents().is_empty());
            cx.project.edit("project.geometry", json!({"changes":{"reach":390.}}), Some("drag")).unwrap();
            cx.project.edit("project.geometry", json!({"changes":{"reach":395.}}), Some("drag")).unwrap();
            cx.project.end_gesture();
            let dragged = cx.project.document().clone();
            cx.project.edit("project.geometry", json!({"changes":{"reach":400.}}), None).unwrap();
            assert_eq!(cx.project.undo_documents(), vec![dragged.clone(), initial.clone()]);
            cx.project.undo().unwrap();
            assert_eq!(cx.project.undo_documents(), vec![initial.clone()]);
            assert!(cx.project.edit("project.geometry", json!({"changes":{"reach":-1.}}), None).is_err());
            assert_eq!(cx.project.undo_documents(), vec![initial.clone()]);
            let mut comparison = Comparison::default();
            comparison.show(cx);
            let before = (cx.project.document().clone(), cx.project.revision(), cx.project.is_modified());
            comparison.use_history(cx).unwrap();
            assert_eq!(comparison.reference, Some(initial));
            assert_eq!((cx.project.document().clone(), cx.project.revision(), cx.project.is_modified()), before);
            assert!(cx.project.can_redo());
            cx.project.redo().unwrap();
            cx.project.edit("project.geometry", json!({"changes":{"reach":405.}}), None).unwrap();
            for i in 0..60 {
                cx.project.edit("project.geometry", json!({"changes":{"reach":406.+i as f64}}), None).unwrap();
            }
            assert_eq!(cx.project.undo_documents().len(), crate::project::HISTORY_LIMIT);
        });
    }
    #[test]
    fn invalid_reference_is_atomic_and_morph_exports_a_real_gif_without_edits() {
        super::super::testing::with_cx(|cx| {
            let original = cx.project.document().clone();
            let mut comparison = Comparison::default();
            comparison.adopt(cx, original.clone()).unwrap();
            assert!(comparison.adopt(cx, json!({"broken":true})).is_err());
            assert_eq!(comparison.reference.as_ref(), Some(&original));
            cx.project.edit("project.geometry", json!({"changes":{"reach":400.}}), None).unwrap();
            let current = cx.project.document().clone();
            comparison.show(cx);
            comparison.frames = "2".into();
            comparison.width = "160".into();
            comparison.delay = "40".into();
            let path = super::super::testing::folder("morph").join("morph.gif");
            comparison.morph(cx, path.clone());
            super::super::testing::wait(|| {
                comparison.poll(cx);
                !comparison.job.busy()
            });
            assert!(std::fs::read(path).unwrap().starts_with(b"GIF89a"));
            assert_eq!(cx.project.document(), &current);
        });
    }
    #[test]
    fn aligned_revision_differences_and_calibration_use_core_and_preserve_project() {
        let mut project = crate::project::road();
        let original = project.document().clone();
        project
            .edit("project.geometry", json!({"mode":"reach_stack","values":{"reach":400.,"stack":555.}}), None)
            .unwrap();
        let result = compare(project.document(), Some(&original), "rear_axle", "de").unwrap();
        assert!(result["svg"].as_str().unwrap().contains("data-comparison-layer=\"reference\""));
        assert!(!result["csv"].as_str().unwrap().is_empty());
        assert!(result["deltas"].as_array().unwrap().iter().any(|row| row["delta"].as_f64().unwrap_or(0.).abs() > 0.));
        let before = project.document().clone();
        let engine = crate::core::Engine::new().unwrap();
        let calibration=engine.presentation(|r|bikecraft_presentation::comparison::calibration(&json!({"image_size_px":[1000,800],"source_points_px":[[100,700],[900,700]],"target_points_mm":[[-400,0],[600,0]],"language":"en"}),r)).unwrap();
        assert_eq!(calibration["scale_mm_per_px"], 1.25);
        assert_eq!(project.document(), &before);
    }
}
