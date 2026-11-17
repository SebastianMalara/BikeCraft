//! Cargo envelopes, editable convex bag outlines and physical-scale templates.
use super::{
    available,
    controls::{self, Field},
};
use crate::{
    area::{Area, Bar, Cx, Panel, Request},
    i18n::I18n,
};
use eframe::egui;
use serde_json::{json, Value};

const BAG: &[Field] = &[
    Field::new("width_mm", "cargo.field.width", 64.0, 20.0, 220.0),
    Field::new("gap_mm", "cargo.bag.gap", 12.0, 0.0, 60.0),
    Field::new("offset_x_mm", "cargo.field.forward", 0.0, -300.0, 300.0),
    Field::new("offset_z_mm", "cargo.bag.up", 0.0, -300.0, 300.0),
];
const LOAD: &[Field] = &[
    Field::new("length_mm", "cargo.field.length", 240.0, 40.0, 550.0),
    Field::new("width_mm", "cargo.field.width", 100.0, 40.0, 380.0),
    Field::new("height_mm", "cargo.field.height", 120.0, 25.0, 400.0),
    Field::new("offset_mm", "cargo.field.forward", 0.0, -350.0, 350.0),
    Field::new("lateral_mm", "cargo.load.left", 0.0, -180.0, 180.0),
];
const PANNIER: &[Field] = &[
    Field::new("length_mm", "cargo.field.length", 260.0, 80.0, 450.0),
    Field::new("width_mm", "cargo.pannier.depth", 110.0, 35.0, 250.0),
    Field::new("height_mm", "cargo.field.height", 300.0, 80.0, 450.0),
    Field::new("offset_mm", "cargo.field.forward", -15.0, -280.0, 240.0),
    Field::new("drop_mm", "cargo.pannier.drop", 25.0, -100.0, 200.0),
    Field::new("rail_gap_mm", "cargo.pannier.edgeGap", 12.0, -30.0, 120.0),
];
const KINDS: [&str; 4] = ["frame_bag", "rack_load", "pannier_left", "pannier_right"];
fn prefix(kind: &str) -> &str {
    match kind {
        "frame_bag" => "cargo.bag",
        "rack_load" => "cargo.load",
        _ => "cargo.pannier",
    }
}
fn title(kind: &str) -> &str {
    match kind {
        "frame_bag" => "cargo.bag.title",
        "rack_load" => "cargo.load.title",
        "pannier_left" => "cargo.pannier.left",
        _ => "cargo.pannier.right",
    }
}
fn fields(kind: &str) -> &'static [Field] {
    match kind {
        "frame_bag" => BAG,
        "rack_load" => LOAD,
        _ => PANNIER,
    }
}
fn opposite(kind: &str) -> &str {
    if kind == "pannier_left" {
        "pannier_right"
    } else {
        "pannier_left"
    }
}
fn enabled(kind: &str, doc: &Value) -> bool {
    available(doc) && (kind == "frame_bag" || doc["rack"].is_object())
}
pub fn error_text(raw: &str, tr: &I18n) -> String {
    for (message, key) in [
        ("The requested inset leaves no frame bag outline.", "cargo.error.inset"),
        ("Frame bag outline must be a strictly convex polygon.", "cargo.error.convex"),
        ("Rack cargo requires a configured rear rack.", "cargo.error.rack"),
        ("An open frame requires a custom frame bag outline.", "cargo.error.openFrame"),
        ("Invalid frame bag dimensions.", "cargo.error.bagDimensions"),
        ("Invalid rack load dimensions.", "cargo.error.loadDimensions"),
        ("Invalid pannier dimensions.", "cargo.error.pannierDimensions"),
    ] {
        if raw == message {
            return tr.t(key);
        }
    }
    raw.into()
}
pub struct Editor {
    pub kind: &'static str,
    pub draft: Value,
    pub custom: bool,
    pub vertices: Vec<[f64; 2]>,
    pub area: String,
    pub details: bool,
    error: Option<String>,
}
impl Editor {
    pub fn new(kind: &'static str, doc: &Value, report: &Value) -> Self {
        let saved = &doc["cargo"][kind];
        let mut vertices = Vec::new();
        if let Some(outline) =
            saved["outline_mm"].as_array().or_else(|| report[kind]["primitives"][0]["outline_mm"].as_array())
        {
            for point in outline {
                vertices.push(std::array::from_fn(|axis| {
                    let n = point[axis].as_f64().unwrap_or_default();
                    if saved["outline_mm"].is_array() {
                        n
                    } else {
                        let offset =
                            saved[if axis == 0 { "offset_x_mm" } else { "offset_z_mm" }].as_f64().unwrap_or_default();
                        ((n - offset) * 1000.0).round() / 1000.0
                    }
                }));
            }
        }
        Self {
            kind,
            draft: controls::draft(saved, fields(kind)),
            custom: saved["outline_mm"].is_array(),
            vertices,
            area: saved["area_percent"].as_f64().map(|v| v.to_string()).unwrap_or_default(),
            details: false,
            error: None,
        }
    }
    pub fn changes(&self, remove: bool) -> Result<Value, &'static str> {
        if remove {
            return Ok(json!({"changes":{self.kind:null}}));
        }
        let mut data = self.draft.clone();
        if self.kind == "frame_bag" {
            let area = if self.custom || self.area.trim().is_empty() {
                None
            } else {
                Some(
                    self.area
                        .trim()
                        .replace(',', ".")
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite() && (1.0..=100.0).contains(v))
                        .ok_or("cargo.error.bagDimensions")?,
                )
            };
            data["area_percent"] = json!(area);
            data["outline_mm"] = if self.custom { json!(self.vertices) } else { Value::Null };
        }
        Ok(json!({"changes":{self.kind:if remove{Value::Null}else{data}}}))
    }
    fn form(&mut self, ui: &mut egui::Ui, cx: &Cx) {
        let bag = self.kind == "frame_bag";
        let split = if bag { 2 } else { 3 };
        let fieldset = fields(self.kind);
        ui.label(cx.t(&format!("{}.help", prefix(self.kind))));
        egui::Grid::new("cargo-basic").num_columns(2).show(ui, |ui| {
            for (index, field) in fieldset[..split].iter().enumerate() {
                field.show_enabled(ui, &mut self.draft, cx.tr, None, !(bag && self.custom && index == 1));
            }
        });
        let response = egui::CollapsingHeader::new(cx.t(&format!("{}.position", prefix(self.kind))))
            .open(Some(self.details))
            .show(ui, |ui| {
                controls::fields(ui, "cargo-position", &mut self.draft, &fieldset[split..], cx.tr, None);
                if bag {
                    ui.add_enabled_ui(!self.custom, |ui| {
                        ui.label(cx.t("cargo.bag.areaPercent"));
                        ui.text_edit_singleline(&mut self.area);
                    });
                    ui.label(cx.t("cargo.bag.areaHelp"));
                    ui.add_enabled(
                        !self.vertices.is_empty(),
                        egui::Checkbox::new(&mut self.custom, cx.t("cargo.bag.custom")),
                    );
                    if self.vertices.is_empty() {
                        ui.label(cx.t("cargo.bag.customHint"));
                    }
                    if self.custom {
                        ui.label(cx.t("cargo.bag.verticesHelp"));
                        let mut remove = None;
                        let count = self.vertices.len();
                        for (index, point) in self.vertices.iter_mut().enumerate() {
                            ui.push_id(index, |ui| {
                                ui.strong(cx.tr.f("cargo.bag.vertex", &[("index", &(index + 1).to_string())]));
                                for (axis, key) in ["cargo.bag.vertexX", "cargo.bag.vertexZ"].iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        ui.label(cx.t(key));
                                        ui.add(
                                            egui::DragValue::new(&mut point[axis])
                                                .range(-1200.0..=1200.0)
                                                .speed(0.1)
                                                .max_decimals(12),
                                        );
                                    });
                                }
                                if ui
                                    .add_enabled(count > 3, egui::Button::new(cx.t("cargo.bag.removeVertex")))
                                    .clicked()
                                {
                                    remove = Some(index);
                                }
                            });
                        }
                        if let Some(index) = remove {
                            self.vertices.remove(index);
                        }
                        if ui.add_enabled(count < 12, egui::Button::new(cx.t("cargo.bag.addVertex"))).clicked() {
                            self.vertices.push([0.0, 0.0]);
                        }
                    }
                } else if self.kind.starts_with("pannier") {
                    ui.label(cx.t("cargo.pannier.gapHelp"));
                }
            });
        if response.header_response.clicked() {
            self.details = !self.details;
        }
    }
    fn window(&mut self, cx: &mut Cx) -> bool {
        if !enabled(self.kind, cx.project.document()) {
            return true;
        }
        let mut action = None;
        let escape = cx.egui.input(|i| i.key_pressed(egui::Key::Escape));
        let response = egui::Modal::new(egui::Id::new("equipment-cargo-editor")).show(cx.egui, |ui| {
            ui.set_width(580.0);
            ui.heading(cx.t(title(self.kind)));
            egui::ScrollArea::vertical()
                .max_height((ui.ctx().content_rect().height() - 180.0).max(200.0))
                .show(ui, |ui| self.form(ui, cx));
            if let Some(error) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            ui.horizontal(|ui| {
                if self.kind.starts_with("pannier")
                    && cx.project.document()["cargo"][opposite(self.kind)].is_object()
                    && ui.button(cx.t("cargo.pannier.copy")).clicked()
                {
                    self.draft = controls::draft(&cx.project.document()["cargo"][opposite(self.kind)], PANNIER);
                }
                if cx.project.document()["cargo"][self.kind].is_object()
                    && ui.button(cx.t(&format!("{}.remove", prefix(self.kind)))).clicked()
                {
                    action = Some(Some(true));
                }
                if ui.button(cx.t("common.cancel")).clicked() {
                    action = Some(None);
                }
                if ui.button(cx.t(&format!("{}.save", prefix(self.kind)))).clicked() {
                    action = Some(Some(false));
                }
            });
        });
        if response.is_top_modal && !response.any_popup_open && escape {
            return true;
        }
        match action {
            Some(None) => true,
            Some(Some(remove)) => {
                let result = self
                    .changes(remove)
                    .map_err(|key| cx.t(key))
                    .and_then(|patch| cx.project.edit("assembly.cargo", patch, None));
                match result {
                    Ok(()) => {
                        cx.notify(cx.t("cargo.updated"));
                        true
                    }
                    Err(error) => {
                        self.details = true;
                        let error = error_text(&error, cx.tr);
                        cx.fail(error.clone());
                        self.error = Some(error);
                        false
                    }
                }
            }
            None => false,
        }
    }
}

pub fn summary(report: &Value, tr: &I18n) -> Vec<String> {
    let n = |v: f64| controls::format_number(v, tr);
    let mut lines = Vec::new();
    for kind in KINDS {
        let row = &report[kind];
        if !row.is_object() {
            continue;
        }
        lines.push(tr.t(title(kind)));
        let key = match kind {
            "frame_bag" => {
                if row["placement"] == "inside_reference" {
                    "cargo.bag.inside"
                } else {
                    "cargo.bag.outside"
                }
            }
            "rack_load" => match row["support"].as_str() {
                Some("contained") => "cargo.load.contained",
                Some("no_contact") => "cargo.load.noContact",
                _ => "cargo.load.overhang",
            },
            _ => match row["shoe_sweep"]["status"].as_str() {
                Some("separated") => "cargo.pannier.shoeSeparated",
                Some("overlap") => "cargo.pannier.shoeOverlap",
                Some("indeterminate") => "cargo.pannier.shoeIndeterminate",
                _ => "cargo.pannier.shoeUnknown",
            },
        };
        lines.push(tr.f(
            key,
            &[
                (
                    "coverage",
                    &format!(
                        "{}%",
                        controls::format_digits(
                            row["deck_coverage_fraction"].as_f64().unwrap_or_default() * 100.0,
                            1,
                            tr
                        )
                    ),
                ),
                ("distance", &n((row["shoe_sweep"]["lower_mm"].as_f64().unwrap_or_default() * 100.0).floor() / 100.0)),
                (
                    "side",
                    &tr.t(if kind == "pannier_left" { "cargo.pannier.sideLeft" } else { "cargo.pannier.sideRight" }),
                ),
                ("angle", &n(row["shoe_sweep"]["witness_angle_deg"].as_f64().unwrap_or_default())),
            ],
        ));
        if kind == "frame_bag" {
            lines.push(tr.f(
                if row["generated_side_area_percent"].is_number() {
                    "cargo.bag.generatedArea"
                } else {
                    "cargo.bag.customArea"
                },
                &[
                    (
                        "area",
                        &controls::format_digits(row["side_area_mm2"].as_f64().unwrap_or_default() / 100.0, 1, tr),
                    ),
                    ("percent", &n(row["generated_side_area_percent"].as_f64().unwrap_or_default())),
                ],
            ));
        }
        for (part, clearance) in row["clearance"].as_object().into_iter().flatten() {
            let part = if ["down_tube", "head_tube", "top_tube", "seat_tube", "rear_tire", "rear_fender", "rack_load"]
                .contains(&part.as_str())
            {
                tr.t(&format!("cargo.target.{part}"))
            } else {
                tr.f("cargo.target.bottle", &[("id", part.trim_end_matches("_bottle"))])
            };
            let result = tr.f(
                &format!("cargo.clearance.{}", clearance["status"].as_str().unwrap_or("indeterminate")),
                &[("distance", &n((clearance["lower_mm"].as_f64().unwrap_or_default() * 100.0).floor() / 100.0))],
            );
            lines.push(tr.f("cargo.clearance.row", &[("part", &part), ("result", &result)]));
        }
    }
    lines
}
pub fn template_bytes(result: &Value, format: &str, a4: bool) -> Result<Vec<u8>, String> {
    let svg = result["svg"].as_str().ok_or("Missing bag SVG")?.to_string();
    if format == "svg" {
        return Ok(svg.into_bytes());
    }
    let dims = [
        result["width_mm"].as_f64().ok_or("Missing template width")?,
        result["height_mm"].as_f64().ok_or("Missing template height")?,
    ];
    if !a4 && dims.iter().any(|v| !(100.0..=2000.0).contains(v)) {
        return Err("cargo.bag.pdfTooLarge".into());
    }
    let sheet = bikecraft_sheet_pdf::Sheet { svg, page_mm: dims.map(|v| ((v * 1e6).round() / 1e6) as f32) };
    if a4 {
        bikecraft_sheet_pdf::encode_bag_a4(&sheet).map(|(bytes, _)| bytes)
    } else {
        bikecraft_sheet_pdf::encode_bag_template(sheet)
    }
}
#[derive(Default)]
pub struct Cargo {
    pub editor: Option<Editor>,
    open: bool,
    a4: bool,
    checked: bool,
}
impl Cargo {
    fn entries(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        for kind in KINDS {
            let key = match kind {
                "pannier_left" => "cargo.pannier.leftEntry".into(),
                "pannier_right" => "cargo.pannier.rightEntry".into(),
                _ => format!(
                    "{}.{}",
                    prefix(kind),
                    if cx.project.document()["cargo"][kind].is_object() { "edit" } else { "configure" }
                ),
            };
            if ui.add_enabled(enabled(kind, cx.project.document()), egui::Button::new(cx.t(&key))).clicked() {
                self.editor = Some(Editor::new(kind, cx.project.document(), &cx.project.preview()["cargo"]));
            }
        }
        if !cx.project.document()["rack"].is_object() {
            ui.label(cx.t("cargo.load.requiresRack"));
        }
        for line in summary(&cx.project.preview()["cargo"], cx.tr) {
            ui.label(line);
        }
        if cx.project.preview()["cargo"]["frame_bag"].is_object() {
            ui.separator();
            ui.label(cx.t("cargo.bag.pdfPaper"));
            egui::ComboBox::from_id_salt("bag-paper")
                .selected_text(cx.t(if self.a4 { "cargo.bag.pdfA4" } else { "cargo.bag.pdfFull" }))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.a4, false, cx.t("cargo.bag.pdfFull"));
                    ui.selectable_value(&mut self.a4, true, cx.t("cargo.bag.pdfA4"));
                });
            for (format, key) in [("pdf", "cargo.bag.pdfExport"), ("svg", "cargo.bag.templateExport")] {
                if ui.add_enabled(available(cx.project.document()), egui::Button::new(cx.t(key))).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(format!(
                            "sagoma-borsa{}.{}",
                            if format == "pdf" && self.a4 { "-a4" } else { "" },
                            format
                        ))
                        .add_filter(format, [format].as_slice())
                        .save_file()
                    {
                        let result = cx
                            .project
                            .query("project.frame_bag_template", json!({"document":cx.project.document()}))
                            .and_then(|result| template_bytes(&result, format, self.a4))
                            .and_then(|bytes| std::fs::write(path, bytes).map_err(|e| e.to_string()));
                        if let Err(error) = result {
                            cx.fail(if error == "cargo.bag.pdfTooLarge" { cx.t(&error) } else { error });
                        }
                    }
                }
                ui.label(cx.t(if format == "pdf" { "cargo.bag.pdfHelp" } else { "cargo.bag.templateHelp" }));
            }
        }
    }
}
impl Area for Cargo {
    fn id(&self) -> &'static str {
        "equipment-cargo"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Tubes]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.collapsing(cx.t("cargo.heading"), |ui| self.entries(ui, cx));
    }
    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Project
            && ui.add_enabled(available(cx.project.document()), egui::Button::new(cx.t("cargo.heading"))).clicked()
        {
            self.open = true;
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if self.open {
            let mut open = true;
            egui::Window::new(cx.t("cargo.heading"))
                .open(&mut open)
                .default_pos([360.0, 90.0])
                .default_width(600.0)
                .fade_in(false)
                .show(cx.egui, |ui| {
                    controls::proof_scroll(egui::ScrollArea::vertical().max_height(650.0))
                        .show(ui, |ui| self.entries(ui, cx));
                });
            self.open = open;
        }
        if self.editor.as_mut().is_some_and(|e| e.window(cx)) {
            self.editor = None;
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        let Request::Open(id) = request else {
            return false;
        };
        if id == "cargo" {
            if available(cx.project.document()) {
                self.open = true;
            }
            return true;
        }
        let Some(kind) = id.strip_prefix("cargo:").and_then(|id| KINDS.into_iter().find(|kind| *kind == id)) else {
            return false;
        };
        if enabled(kind, cx.project.document()) {
            self.editor = Some(Editor::new(kind, cx.project.document(), &cx.project.preview()["cargo"]));
        }
        true
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        self.editor = None;
    }
    fn poll(&mut self, cx: &mut Cx) {
        if !available(cx.project.document()) {
            self.editor = None;
            self.open = false;
        }
        if !self.checked {
            self.checked = true;
            if std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
                if let Ok(id) = std::env::var("BIKECRAFT_NATIVE_EQUIPMENT_PANEL") {
                    self.handle(&Request::Open(id.trim_end_matches("+details").into()), cx);
                    if let Some(editor) = &mut self.editor {
                        editor.details = id.ends_with("+details");
                    }
                }
            }
        }
    }
}
