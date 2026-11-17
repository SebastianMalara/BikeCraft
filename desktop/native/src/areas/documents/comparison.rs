//! Revision comparison and morph export. Photo/history integration remains explicit.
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
        }
    }
}
impl Comparison {
    pub fn show(&mut self, cx: &Cx) {
        self.open = true;
        self.refresh(cx);
    }
    fn refresh(&mut self, cx: &Cx) {
        match compare(cx.project.document(), self.reference.as_ref(), &self.anchor, cx.tr.language()) {
            Ok(result) => {
                self.result = Some(result);
                self.status = if self.reference.is_none() { cx.t("comparison.captureHelp") } else { String::new() };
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
            scroll.show(ui, |ui| {
                ui.add_enabled_ui(!self.job.busy(), |ui| {
                    ui.horizontal(|ui| {
                        if ui.button(cx.t("comparison.capture")).clicked() {
                            self.reference = Some(cx.project.document().clone());
                            self.refresh(cx);
                            self.status = cx.t("comparison.captured");
                        }
                        if ui
                            .add_enabled(self.reference.is_some(), egui::Button::new(cx.t("comparison.clearRevision")))
                            .clicked()
                        {
                            self.reference = None;
                            self.refresh(cx);
                        }
                        if ui.button(cx.t("comparison.json")).clicked() {
                            if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                                match ui::parse_project(&path, cx.tr, "comparison.unreadableJson") {
                                    Ok(document) => {
                                        if let Err(error) = self.adopt(cx, document) {
                                            self.status = error;
                                        }
                                    }
                                    Err(e) => self.status = e,
                                }
                            }
                        }
                    });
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
                });
                ui.label(&self.status);
                if let Some(result) = self.result.clone() {
                    self.preview.show(ui, &self.rendered(), 300.);
                    for (name, key) in
                        [("current", "comparison.legendCurrent"), ("reference", "comparison.legendReference")]
                    {
                        let layer = &result[name];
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
                    if result["reference"].is_object() {
                        ui.add(egui::Slider::new(&mut self.opacity, 0..=100).text(cx.t("comparison.opacity")));
                        egui::CollapsingHeader::new(cx.t("comparison.deltas"))
                            .default_open(super::proof::panel().as_deref() == Some("comparison-differences"))
                            .show(ui, |ui| {
                                for row in result["deltas"].as_array().into_iter().flatten() {
                                    ui.label(format!(
                                        "{}: {} → {} {} ({:+.3})",
                                        row["label"].as_str().unwrap_or_default(),
                                        super::metrics::decimal(row["reference"].as_f64().unwrap_or(0.), 3, cx.tr),
                                        super::metrics::decimal(row["current"].as_f64().unwrap_or(0.), 3, cx.tr),
                                        row["unit"].as_str().unwrap_or_default(),
                                        row["delta"].as_f64().unwrap_or(0.)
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
                        ui.collapsing(cx.t("comparison.evidence"), |ui| {
                            for row in result["evidence_changes"].as_array().into_iter().flatten() {
                                ui.label(row["field"].as_str().unwrap_or_default());
                                for (value, label) in [
                                    (&row["before"], "comparison.evidence.reference"),
                                    (&row["after"], "comparison.evidence.current"),
                                ] {
                                    ui.label(format!("{}: {}", cx.t(label), evidence(value, cx)));
                                }
                            }
                        });
                        ui.collapsing(cx.t("comparison.morph"), |ui| {
                            ui.label(cx.t("comparison.morphHelp"));
                            ui.add_enabled_ui(!self.job.busy(), |ui| {
                                ui::field(ui, cx, "comparison.frames", &mut self.frames);
                                ui::field(ui, cx, "comparison.width", &mut self.width);
                                ui::field(ui, cx, "comparison.delay", &mut self.delay);
                                ui::select(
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
                                ui.checkbox(&mut self.repeat, cx.t("comparison.repeat"));
                                ui.checkbox(&mut self.boomerang, cx.t("comparison.boomerang"));
                                if ui.button(cx.t("comparison.downloadMorph")).clicked() {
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
                if ui
                    .add_enabled(
                        self.reference.is_some() && !self.job.busy(),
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
        if close || ui::close(&modal, cx) {
            self.open = false;
            self.job.cancel();
        }
    }
    pub fn proof(&mut self, cx: &Cx) {
        self.reference = Some(cx.project.document().clone());
        self.show(cx);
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
