//! Bill of materials, rider/extra loads, support tolerances and reports.
use super::{
    available, controls,
    mass_record::{self, Record},
};
use crate::{
    area::{Area, Bar, Cx, Panel, Request},
    i18n::I18n,
};
use eframe::egui;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Studio reports contain the host contract metadata, rather than the full capability response.
pub fn core_metadata() -> Value {
    let capabilities = bikecraft_core::capabilities();
    let mut generators = capabilities["generator_versions"].clone();
    generators.as_object_mut().unwrap().remove("miters");
    json!({"contract_version":capabilities["contract_version"],"engine_version":capabilities["engine"]["version"],"generator_versions":generators})
}
pub fn commit(cx: &mut Cx, changes: Value) -> Result<(), String> {
    if cx.project.document()["mass_properties"].is_object() {
        cx.project.edit("project.geometry", json!({"mass_properties_changes":changes}), None)
    } else {
        cx.project.edit("assembly.mass_properties", json!({"changes":changes}), None)
    }
}
pub fn rows(report: &Value) -> Vec<Value> {
    [("inventory", "inventory"), ("orphan", "orphan_components"), ("load", "loads")]
        .into_iter()
        .flat_map(|(kind, field)| {
            report[field].as_array().into_iter().flatten().map(move |row| {
                let mut row = row.clone();
                row["type"] = json!(kind);
                row
            })
        })
        .collect()
}
fn key(row: &Value) -> String {
    format!("{}:{}", row["type"].as_str().unwrap_or(""), row["id"].as_str().unwrap_or(""))
}
fn rider(row: &Value) -> bool {
    row["type"] == "load" && row["category"] == "rider"
}
fn label(row: &Value, tr: &I18n) -> String {
    let key = format!("mass.part.{}", row["id"].as_str().unwrap_or(""));
    if row["type"] != "load" && I18n::has(&key) {
        tr.t(&key)
    } else {
        row["label"].as_str().unwrap_or("").into()
    }
}
fn status(row: &Value) -> &str {
    if row["status"] == "current" && row["unit_mass_g"].is_null() {
        "missing"
    } else {
        row["status"].as_str().unwrap_or("missing")
    }
}
fn decimal(v: f64, digits: usize, tr: &I18n) -> String {
    let s = format!("{v:.digits$}");
    if tr.language() == "en" {
        s
    } else {
        s.replace('.', ",")
    }
}
pub fn group_summary(report: &Value, kind: &str, tr: &I18n) -> String {
    if kind != "bike"
        && kind != "combined"
        && !report["loads"].as_array().into_iter().flatten().any(|r| r["category"] == kind)
    {
        return tr.t("mass.noEntries");
    }
    let group = &report["groups"][kind];
    let kg = |v: f64| format!("{} kg", decimal(v / 1000.0, 3, tr));
    if let Some(mass) = group["mass_g"].as_f64() {
        return kg(mass);
    }
    let mut parts = vec![
        tr.f("mass.known", &[("mass", &kg(group["known_mass_g"].as_f64().unwrap_or_default()))]),
        tr.t("mass.unknownTotal"),
    ];
    let stale = group["stale_count"].as_u64().unwrap_or_default();
    let missing = group["missing_count"].as_u64().unwrap_or_default().saturating_sub(stale);
    for (count, key) in [(missing, "mass.missingCount"), (stale, "mass.staleCount")] {
        if count > 0 {
            parts.push(tr.f(key, &[("count", &count.to_string())]));
        }
    }
    parts.join(" · ")
}
pub fn ground_lines(report: &Value, tr: &I18n) -> Vec<String> {
    let mut lines = Vec::new();
    for kind in ["bike", "rider", "cargo", "combined"] {
        let has = kind == "bike"
            || kind == "combined"
            || report["loads"].as_array().into_iter().flatten().any(|r| r["category"] == kind);
        let value = if !has {
            tr.t("mass.noEntries")
        } else if let Some(xyz) = report["groups"][kind]["center_of_mass_mm"].as_array() {
            xyz.iter()
                .zip(["X", "Y", "Z"])
                .map(|(v, axis)| format!("{axis} {}", decimal(v.as_f64().unwrap_or_default(), 1, tr)))
                .collect::<Vec<_>>()
                .join(" · ")
                + " mm"
        } else {
            tr.t("mass.insufficient")
        };
        lines.push(format!("{}: {value}", tr.t(&format!("mass.group.{kind}"))));
    }
    let loads = &report["ground_loads"];
    for (side, key) in [("front", "mass.frontReaction"), ("rear", "mass.rearReaction")] {
        let value = if loads.is_object() {
            let nominal = format!("{} N", decimal(loads[format!("{side}_load_N")].as_f64().unwrap_or_default(), 1, tr));
            let interval = &loads[format!("{side}_load_interval_N")];
            tr.f(
                if interval.is_array() { "mass.interval" } else { "mass.noInterval" },
                &[
                    ("nominal", &nominal),
                    ("min", &decimal(interval[0].as_f64().unwrap_or_default(), 1, tr)),
                    ("max", &decimal(interval[1].as_f64().unwrap_or_default(), 1, tr)),
                ],
            )
        } else {
            tr.t("mass.insufficient")
        };
        lines.push(format!("{}: {value}", tr.t(key)));
    }
    if loads["outside_support"] == true {
        lines.push(tr.t("mass.outside"));
    }
    let support = &report["ground_support"];
    lines.push(match support["status"].as_str() {
        Some("bounded") => tr.f(
            "massSupport.bounded",
            &[
                ("lo", &decimal(support["wheelbase_interval_mm"][0].as_f64().unwrap_or_default(), 1, tr)),
                ("hi", &decimal(support["wheelbase_interval_mm"][1].as_f64().unwrap_or_default(), 1, tr)),
                ("source", support["uncertainty"]["source"].as_str().unwrap_or("")),
            ],
        ),
        Some("indeterminate") => {
            let key = format!("massSupport.{}", support["reason"].as_str().unwrap_or("indeterminate"));
            tr.t(if I18n::has(&key) { &key } else { "massSupport.indeterminate" })
        }
        _ => tr.t("massSupport.default"),
    });
    lines
}
pub struct Editor {
    pub row: Option<Value>,
    pub record: Record,
    pub rider: bool,
    error: Option<String>,
}
impl Editor {
    pub fn new(row: Option<Value>, rider: bool) -> Self {
        let mut record = Record::new(row.as_ref().map(|r| &r["record"]).unwrap_or(&Value::Null));
        if let Some(row) = &row {
            record.data.insert("label".into(), row["label"].as_str().unwrap_or("").into());
            record.choices["category"] = json!(row["category"].as_str().unwrap_or("extra_component"));
        }
        Self { row, record, rider, error: None }
    }
    pub fn changes(&self, document: &Value) -> Result<Value, String> {
        let record = self.record.value()?;
        if let Some(row) = self.row.as_ref().filter(|r| r["type"] == "inventory") {
            return Ok(json!({"components":{row["id"].as_str().unwrap_or(""):record}}));
        }
        let id = self.row.as_ref().and_then(|r| r["id"].as_str()).map(str::to_string).unwrap_or_else(|| {
            use std::hash::{BuildHasher, Hasher};
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u128(
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(),
            );
            format!("load_{:016x}", h.finish())
        });
        let load = json!({"id":id,"label":mass_record::text(&self.record.data,"label",true)?,"category":if self.rider{"rider"}else{self.record.choices["category"].as_str().unwrap_or("extra_component")},"record":record});
        let mut loads = document["mass_properties"]["loads"].as_array().cloned().unwrap_or_default();
        if let Some(row) = loads.iter_mut().find(|r| r["id"] == id) {
            *row = load;
        } else {
            loads.push(load);
        }
        Ok(json!({"loads":loads}))
    }
    fn window(&mut self, cx: &mut Cx) -> bool {
        let mut save = false;
        let mut close = false;
        let escape = cx.egui.input(|i| i.key_pressed(egui::Key::Escape));
        let response = egui::Modal::new(egui::Id::new("equipment-mass-editor")).show(cx.egui, |ui| {
            ui.set_width(620.0);
            ui.heading(if let Some(row) = &self.row {
                cx.tr.f("mass.editTitle", &[("item", &label(row, cx.tr))])
            } else {
                cx.t(if self.rider { "rider.mass.add" } else { "mass.add" })
            });
            controls::proof_scroll(
                egui::ScrollArea::vertical().max_height((ui.ctx().content_rect().height() - 180.0).max(200.0)),
            )
            .show(ui, |ui| {
                self.record.form(ui, self.row.as_ref().is_none_or(|r| r["type"] == "load"), self.rider, cx.tr)
            });
            if let Some(error) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            ui.horizontal(|ui| {
                close = ui.button(cx.t("common.cancel")).clicked();
                save = ui.button(cx.t("mass.apply")).clicked();
            });
        });
        if response.is_top_modal && !response.any_popup_open && escape {
            close = true;
        }
        if save {
            match self.changes(cx.project.document()) {
                Err(id) => {
                    self.error = Some(cx.t(if id == "physical" { "mass.volumeRequired" } else { "mass.invalid" }));
                    self.record.invalid(id);
                }
                Ok(changes) => match commit(cx, changes) {
                    Ok(()) => {
                        cx.notify(cx.t(if self.row.is_some() { "mass.applied" } else { "mass.added" }));
                        return true;
                    }
                    Err(error) => {
                        self.error = Some(error.clone());
                        cx.fail(error);
                    }
                },
            }
        }
        close
    }
}
const SUPPORT: [(&str, &str); 6] = [
    ("front_x", "massSupport.frontX"),
    ("front_z", "massSupport.frontZ"),
    ("rear_x", "massSupport.rearX"),
    ("rear_z", "massSupport.rearZ"),
    ("front_radius", "massSupport.frontRadius"),
    ("rear_radius", "massSupport.rearRadius"),
];
pub struct Support {
    pub data: BTreeMap<String, String>,
    existing: bool,
    error: Option<&'static str>,
    focus: Option<String>,
}
impl Support {
    pub fn new(doc: &Value) -> Self {
        let value = &doc["mass_properties"]["ground_uncertainty"];
        let mut data = BTreeMap::new();
        for (id, _) in SUPPORT {
            let v = match id {
                "front_x" => &value["front_axle_xz_mm"][0],
                "front_z" => &value["front_axle_xz_mm"][1],
                "rear_x" => &value["rear_axle_xz_mm"][0],
                "rear_z" => &value["rear_axle_xz_mm"][1],
                "front_radius" => &value["front_radius_mm"],
                _ => &value["rear_radius_mm"],
            };
            data.insert(id.into(), if v.is_number() { v.to_string() } else { String::new() });
        }
        data.insert("source".into(), value["source"].as_str().unwrap_or("").into());
        Self { data, existing: value.is_object(), error: None, focus: None }
    }
    pub fn changes(&self) -> Result<Value, String> {
        let n = |id| mass_record::number(&self.data, id, true, 0.0, 500.0);
        Ok(
            json!({"ground_uncertainty":{"front_axle_xz_mm":[n("front_x")?,n("front_z")?],"rear_axle_xz_mm":[n("rear_x")?,n("rear_z")?],"front_radius_mm":n("front_radius")?,"rear_radius_mm":n("rear_radius")?,"source":mass_record::text(&self.data,"source",true)?}}),
        )
    }
    fn window(&mut self, cx: &mut Cx) -> bool {
        let mut action = None;
        let focus = self.focus.take();
        let escape = cx.egui.input(|i| i.key_pressed(egui::Key::Escape));
        let response = egui::Modal::new(egui::Id::new("equipment-mass-support")).show(cx.egui, |ui| {
            ui.set_width(600.0);
            ui.heading(cx.t("massSupport.title"));
            ui.label(cx.t("massSupport.help"));
            ui.strong(cx.t("massSupport.legend"));
            egui::Grid::new("mass-support-inputs").num_columns(2).show(ui, |ui| {
                for (id, key) in SUPPORT {
                    mass_record::text_input(ui, &mut self.data, id, key, cx.tr, focus.as_deref());
                }
                mass_record::text_input(ui, &mut self.data, "source", "massSupport.source", cx.tr, focus.as_deref());
            });
            if let Some(key) = self.error {
                ui.colored_label(ui.visuals().error_fg_color, cx.t(key));
            }
            ui.horizontal(|ui| {
                if ui.button(cx.t("common.cancel")).clicked() {
                    action = Some(None);
                }
                if self.existing && ui.button(cx.t("massSupport.remove")).clicked() {
                    action = Some(Some(true));
                }
                if ui.button(cx.t("massSupport.apply")).clicked() {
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
                let changes = if remove { Ok(json!({"ground_uncertainty":null})) } else { self.changes() };
                match changes {
                    Err(id) => {
                        self.focus = Some(id);
                        self.error = Some("massSupport.invalid");
                        false
                    }
                    Ok(changes) => match commit(cx, changes) {
                        Ok(()) => true,
                        Err(error) => {
                            cx.fail(error);
                            self.error = Some("massSupport.failure");
                            false
                        }
                    },
                }
            }
            None => false,
        }
    }
}
#[derive(Default)]
pub struct Masses {
    pub editor: Option<Editor>,
    pub support: Option<Support>,
    open: bool,
    rider_open: bool,
    selection: String,
    rider_selection: String,
    checked: bool,
    expanded: bool,
}
impl Masses {
    fn content(&mut self, rider_panel: bool, ui: &mut egui::Ui, cx: &mut Cx) {
        if !available(cx.project.document()) {
            ui.label(cx.t("special.catalog.active"));
            return;
        }
        if rider_panel {
            ui.heading(cx.t("rider.mass.title"));
            ui.label(cx.t("rider.mass.help"));
        }
        let report = cx.project.preview()["mass_properties"].clone();
        if !report.is_object() {
            if rider_panel {
                ui.label(cx.t("rider.mass.setup"));
            }
            if ui.button(cx.t("mass.enable")).clicked() {
                let result = commit(cx, json!({}));
                cx.report(result, Some(cx.t("mass.enabled")));
            }
            return;
        }
        if !rider_panel {
            ui.label(cx.t("mass.intro"));
            ui.label(cx.t("mass.riderNote"));
        }
        for kind in if rider_panel { vec!["rider"] } else { vec!["bike", "rider", "cargo", "combined"] } {
            ui.label(format!("{}: {}", cx.t(&format!("mass.group.{kind}")), group_summary(&report, kind, cx.tr)));
        }
        let selectable: Vec<_> = rows(&report).into_iter().filter(|r| rider(r) == rider_panel).collect();
        let selected = if rider_panel { &mut self.rider_selection } else { &mut self.selection };
        if !selectable.iter().any(|r| key(r) == *selected) {
            *selected = selectable.first().map(key).unwrap_or_default();
        }
        let item_label =
            |row: &Value| format!("{} · {}", label(row, cx.tr), cx.t(&format!("mass.state.{}", status(row))));
        ui.label(cx.t(if rider_panel { "rider.mass.item" } else { "mass.item" }));
        egui::ComboBox::from_id_salt(("mass-item", rider_panel))
            .width(390.0)
            .selected_text(
                selectable
                    .iter()
                    .find(|r| key(r) == *selected)
                    .map(&item_label)
                    .unwrap_or_else(|| cx.t(if rider_panel { "rider.mass.empty" } else { "mass.empty" })),
            )
            .show_ui(ui, |ui| {
                let mut previous = "";
                for row in &selectable {
                    let kind = row["type"].as_str().unwrap_or("");
                    if !rider_panel && previous != kind {
                        ui.strong(cx.t(match kind {
                            "inventory" => "mass.inventory",
                            "orphan" => "mass.orphans",
                            _ => "mass.loads",
                        }));
                        previous = kind;
                    }
                    ui.selectable_value(selected, key(row), item_label(row));
                }
            });
        let row = selectable.iter().find(|r| key(r) == *selected);
        if let Some(row) = row {
            let record = &row["record"];
            let mut parts = vec![cx.t(&format!("mass.state.{}", status(row)))];
            if let Some(basis) = record["basis"].as_str() {
                parts.push(cx.t(&format!("mass.basis.{basis}")));
            }
            if let Some(grams) = row["unit_mass_g"].as_f64().or(record["mass_g"].as_f64()) {
                parts.push(cx.tr.f("mass.perUnit", &[("grams", &decimal(grams, 1, cx.tr))]));
            }
            if row["quantity"].as_u64().unwrap_or(1) > 1 {
                parts.push(cx.tr.f("mass.quantitySummary", &[("quantity", &row["quantity"].to_string())]));
            }
            if let Some(variant) = row["variant"].as_str() {
                parts.push(variant.into());
            }
            if let Some(source) = record["source"].as_str() {
                parts.push(cx.tr.f("mass.sourceSummary", &[("source", source)]));
            }
            ui.label(parts.join(" · "));
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(row.is_some_and(|r| r["type"] != "orphan"), egui::Button::new(cx.t("mass.edit")))
                .clicked()
            {
                self.editor = Some(Editor::new(row.cloned(), rider_panel));
            }
            if let Some(row) = row {
                if row["type"] == "inventory" && row["status"] == "stale" && ui.button(cx.t("mass.reconfirm")).clicked()
                {
                    let result = commit(cx, json!({"reconfirm_components":[row["id"]]}));
                    cx.report(result, Some(cx.t("mass.reconfirmed")));
                }
                if row["type"] == "load" && ui.button(cx.t("mass.remove")).clicked() {
                    let loads: Vec<_> = cx.project.document()["mass_properties"]["loads"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|r| r["id"] != row["id"])
                        .cloned()
                        .collect();
                    let result = commit(cx, json!({"loads":loads}));
                    cx.report(result, Some(cx.t("mass.removed")));
                }
            }
            if rider_panel && ui.button(cx.t("rider.mass.add")).clicked() {
                self.editor = Some(Editor::new(None, true));
            }
        });
        if rider_panel {
            return;
        }
        egui::CollapsingHeader::new(cx.t("mass.ground")).open(self.expanded.then_some(true)).show(ui, |ui| {
            ui.label(cx.t("mass.groundHelp"));
            for line in ground_lines(&report, cx.tr) {
                ui.label(line);
            }
            if ui.button(cx.t("massSupport.title")).clicked() {
                self.support = Some(Support::new(cx.project.document()));
            }
        });
        egui::CollapsingHeader::new(cx.t("mass.extra")).open(self.expanded.then_some(true)).show(ui, |ui| {
            ui.label(cx.t("mass.extraHelp"));
            if ui.button(cx.t("mass.add")).clicked() {
                self.editor = Some(Editor::new(None, false));
            }
        });
        egui::CollapsingHeader::new(cx.t("mass.reports")).open(self.expanded.then_some(true)).show(ui,|ui|{
            ui.label(cx.t("mass.reportHelp"));for (format,key,name) in [("csv","mass.downloadCsv","bikecraft-distinta.csv"),("json","mass.downloadJson","bikecraft-masse.json")]{if ui.button(cx.t(key)).clicked(){let bytes=if format=="csv"{mass_record::csv(&report)}else{serde_json::to_string_pretty(&json!({"schema_version":1,"document":cx.project.document(),"core":core_metadata(),"mass_properties":report})).unwrap()+"\n"};if let Some(path)=rfd::FileDialog::new().set_file_name(name).add_filter(format,&[format]).save_file(){if let Err(e)=std::fs::write(path,bytes){cx.fail(e.to_string());}}}}
        });
    }
}
impl Area for Masses {
    fn id(&self) -> &'static str {
        "equipment-masses"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Mass, Panel::Rider]
    }
    fn panel(&mut self, panel: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        self.content(panel == Panel::Rider, ui, cx);
    }
    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Project
            && ui.add_enabled(available(cx.project.document()), egui::Button::new(cx.t("mass.panel"))).clicked()
        {
            self.open = true;
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if self.open || self.rider_open {
            let mut open = true;
            let rider = self.rider_open;
            egui::Window::new(cx.t(if rider { "rider.mass.title" } else { "mass.panel" }))
                .open(&mut open)
                .default_pos([350.0, 80.0])
                .default_width(640.0)
                .fade_in(false)
                .show(cx.egui, |ui| {
                    controls::proof_scroll(egui::ScrollArea::vertical().max_height(640.0))
                        .show(ui, |ui| self.content(rider, ui, cx));
                });
            if !open {
                self.open = false;
                self.rider_open = false;
            }
        }
        if self.editor.as_mut().is_some_and(|e| e.window(cx)) {
            self.editor = None;
        }
        if self.support.as_mut().is_some_and(|e| e.window(cx)) {
            self.support = None;
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        let Request::Open(id) = request else {
            return false;
        };
        if !["mass", "masses", "mass-editor", "mass-support", "rider-mass", "rider-mass-editor"].contains(&id.as_str())
        {
            return false;
        }
        if !available(cx.project.document()) {
            return true;
        }
        match id.as_str() {
            "mass-editor" => {
                self.editor = Some(Editor::new(
                    rows(&cx.project.preview()["mass_properties"]).into_iter().find(|r| r["type"] == "inventory"),
                    false,
                ))
            }
            "rider-mass-editor" => {
                self.editor =
                    Some(Editor::new(rows(&cx.project.preview()["mass_properties"]).into_iter().find(rider), true))
            }
            "mass-support" => self.support = Some(Support::new(cx.project.document())),
            "rider-mass" => self.rider_open = true,
            _ => self.open = true,
        }
        true
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        self.editor = None;
        self.support = None;
    }
    fn poll(&mut self, cx: &mut Cx) {
        if !available(cx.project.document()) {
            self.open = false;
            self.rider_open = false;
            self.editor = None;
            self.support = None;
        }
        if !self.checked {
            self.checked = true;
            if std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
                if let Ok(id) = std::env::var("BIKECRAFT_NATIVE_EQUIPMENT_PANEL") {
                    self.handle(&Request::Open(id.trim_end_matches("+details").into()), cx);
                    self.expanded = id.ends_with("+details");
                    if let Some(editor) = &mut self.editor {
                        editor.record.details = [id.ends_with("+details"); 3];
                    }
                }
            }
        }
    }
}
