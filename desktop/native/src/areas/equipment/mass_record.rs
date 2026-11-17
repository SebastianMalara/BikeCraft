//! Editable mass evidence: unknown values stay blank, never become zero.
use super::controls;
use crate::i18n::I18n;
use eframe::egui;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub fn text_input(
    ui: &mut egui::Ui,
    data: &mut BTreeMap<String, String>,
    id: &str,
    key: &str,
    tr: &I18n,
    focus: Option<&str>,
) {
    ui.label(tr.t(key));
    let response = ui.add(egui::TextEdit::singleline(data.entry(id.into()).or_default()).id_salt(id));
    if focus == Some(id) {
        response.request_focus();
    }
    ui.end_row();
}
pub fn number(
    data: &BTreeMap<String, String>,
    id: &str,
    required: bool,
    min: f64,
    max: f64,
) -> Result<Option<f64>, String> {
    let raw = data.get(id).map(String::as_str).unwrap_or("").trim();
    if raw.is_empty() {
        return if required { Err(id.into()) } else { Ok(None) };
    }
    raw.replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= min && *v <= max)
        .map(Some)
        .ok_or_else(|| id.into())
}
pub fn text(data: &BTreeMap<String, String>, id: &str, required: bool) -> Result<Option<String>, String> {
    let raw = data.get(id).map(String::as_str).unwrap_or("").trim();
    if raw.is_empty() {
        if required {
            Err(id.into())
        } else {
            Ok(None)
        }
    } else {
        Ok(Some(raw.into()))
    }
}
const INPUTS: [(&str, &str); 20] = [
    ("mass_g", "mass.mass"),
    ("source", "mass.source"),
    ("quantity", "mass.quantity"),
    ("variant", "mass.variant"),
    ("mass_uncertainty_g", "mass.massUncertainty"),
    ("center_x", "mass.centerX"),
    ("center_y", "mass.centerY"),
    ("center_z", "mass.centerZ"),
    ("uncertainty_x", "mass.uncertaintyX"),
    ("uncertainty_y", "mass.uncertaintyY"),
    ("uncertainty_z", "mass.uncertaintyZ"),
    ("center_source", "mass.centerSource"),
    ("material_name", "mass.material"),
    ("density_g_cm3", "mass.density"),
    ("density_uncertainty_g_cm3", "mass.densityUncertainty"),
    ("material_source", "mass.densitySource"),
    ("volume_mm3", "mass.volume"),
    ("volume_uncertainty_mm3", "mass.volumeUncertainty"),
    ("volume_source", "mass.volumeSource"),
    ("label", "mass.itemName"),
];
pub struct Record {
    pub data: BTreeMap<String, String>,
    pub choices: Value,
    pub physical: bool,
    pub details: [bool; 3],
    pub focus: Option<String>,
}
impl Record {
    pub fn new(record: &Value) -> Self {
        let mut data = BTreeMap::new();
        for (id, _) in INPUTS {
            let value = match id {
                "material_name" => &record["material"]["name"],
                "material_source" => &record["material"]["source"],
                "density_g_cm3" | "density_uncertainty_g_cm3" => &record["material"][id],
                "center_x" => &record["center_mm"][0],
                "center_y" => &record["center_mm"][1],
                "center_z" => &record["center_mm"][2],
                "uncertainty_x" => &record["center_uncertainty_mm"][0],
                "uncertainty_y" => &record["center_uncertainty_mm"][1],
                "uncertainty_z" => &record["center_uncertainty_mm"][2],
                _ => &record[id],
            };
            data.insert(
                id.into(),
                if let Some(s) = value.as_str() {
                    s.into()
                } else if value.is_number() {
                    value.to_string()
                } else {
                    String::new()
                },
            );
        }
        if data["quantity"].is_empty() {
            data.insert("quantity".into(), "1".into());
        }
        Self {
            data,
            choices: json!({"basis":record["basis"].as_str().unwrap_or("declared"),"center_basis":record["center_basis"].as_str().unwrap_or(""),"category":"extra_component"}),
            physical: record["volume_basis"] == "qualified_physical",
            details: [false; 3],
            focus: None,
        }
    }
    pub fn value(&self) -> Result<Value, String> {
        let calculated = self.choices["basis"] == "calculated";
        let num = |id, required, min| number(&self.data, id, required, min, f64::INFINITY);
        let mass = if calculated { None } else { num("mass_g", false, 0.0)? };
        let quantity = num("quantity", true, 1.0)?.unwrap();
        if quantity.fract() != 0.0 {
            return Err("quantity".into());
        }
        let mut result = json!({"basis":self.choices["basis"],"source":text(&self.data,"source",calculated||mass.is_some())?.unwrap_or("Da rilevare".into()),"quantity":quantity as u64,"variant":text(&self.data,"variant",false)?,"mass_g":mass,"mass_uncertainty_g":if calculated{None}else{num("mass_uncertainty_g",false,0.0)?},"center_basis":if self.choices["center_basis"]==""{Value::Null}else{self.choices["center_basis"].clone()}});
        if result["center_basis"].is_string() {
            let xyz = ["center_x", "center_y", "center_z"].map(|id| num(id, true, f64::NEG_INFINITY));
            result["center_mm"] = json!(xyz.into_iter().collect::<Result<Vec<_>, _>>()?);
            result["center_source"] = json!(text(&self.data, "center_source", true)?);
            let keys = ["uncertainty_x", "uncertainty_y", "uncertainty_z"];
            if keys.iter().any(|id| !self.data[*id].trim().is_empty()) {
                result["center_uncertainty_mm"] =
                    json!(keys.map(|id| num(id, true, 0.0)).into_iter().collect::<Result<Vec<_>, _>>()?);
            }
        }
        if calculated {
            if !self.physical {
                return Err("physical".into());
            }
            result["volume_basis"] = json!("qualified_physical");
            result["volume_mm3"] = json!(num("volume_mm3", true, 0.0)?);
            result["volume_uncertainty_mm3"] = json!(num("volume_uncertainty_mm3", false, 0.0)?);
            result["volume_source"] = json!(text(&self.data, "volume_source", true)?);
            result["material"] = json!({"name":text(&self.data,"material_name",true)?,"density_g_cm3":num("density_g_cm3",true,0.0)?,"density_uncertainty_g_cm3":num("density_uncertainty_g_cm3",false,0.0)?,"source":text(&self.data,"material_source",true)?});
        }
        Ok(result)
    }
    pub fn invalid(&mut self, id: String) {
        if ["quantity", "variant", "mass_uncertainty_g"].contains(&id.as_str()) {
            self.details[0] = true;
        }
        if id.starts_with("center_") || id.starts_with("uncertainty_") {
            self.details[1] = true;
        }
        if id.starts_with("volume") || id.starts_with("material") || id.starts_with("density") || id == "physical" {
            self.details[2] = true;
        }
        self.focus = Some(id);
    }
    pub fn form(&mut self, ui: &mut egui::Ui, load: bool, rider: bool, tr: &I18n) {
        let focus = self.focus.take();
        let before = self.choices["basis"].clone();
        egui::Grid::new("mass-primary").num_columns(2).show(ui, |ui| {
            if load {
                text_input(ui, &mut self.data, "label", "mass.itemName", tr, focus.as_deref());
                if !rider {
                    controls::choice(
                        ui,
                        &mut self.choices,
                        "category",
                        "mass.category",
                        &[("extra_component", "mass.extraComponent"), ("cargo", "mass.group.cargo")],
                        tr,
                    );
                }
            }
            controls::choice(
                ui,
                &mut self.choices,
                "basis",
                "mass.basis",
                &[
                    ("measured", "mass.basis.measured"),
                    ("declared", "mass.basis.declared"),
                    ("calculated", "mass.basis.calculated"),
                ],
                tr,
            );
            if self.choices["basis"] != "calculated" {
                text_input(ui, &mut self.data, "mass_g", "mass.mass", tr, focus.as_deref());
            }
            text_input(ui, &mut self.data, "source", "mass.source", tr, focus.as_deref());
        });
        ui.label(tr.t("mass.sourceHelp"));
        let calculated = self.choices["basis"] == "calculated";
        if calculated && before != self.choices["basis"] {
            self.details[2] = true;
        }
        for (index, key) in ["mass.details", "mass.center", "mass.materialDetails"].iter().enumerate() {
            if index == 2 && !calculated {
                continue;
            }
            let response = egui::CollapsingHeader::new(tr.t(key)).open(Some(self.details[index])).show(ui, |ui| {
                if index == 2 {
                    ui.label(tr.t("mass.materialHelp"));
                }
                egui::Grid::new(("mass-details", index)).num_columns(2).show(ui, |ui| {
                    if index == 1 {
                        controls::choice(
                            ui,
                            &mut self.choices,
                            "center_basis",
                            "mass.centerBasis",
                            &[
                                ("", "mass.state.missing"),
                                ("measured", "mass.basis.measured"),
                                ("declared", "mass.basis.declared"),
                                ("assumed", "mass.basis.assumed"),
                            ],
                            tr,
                        );
                    }
                    let range = match index {
                        0 => 2..5,
                        1 => 5..12,
                        _ => 12..19,
                    };
                    for (id, label) in &INPUTS[range] {
                        if (*id == "quantity" && !load)
                            || (*id == "mass_uncertainty_g" && calculated)
                            || (index == 1 && self.choices["center_basis"] == "")
                        {
                            continue;
                        }
                        text_input(ui, &mut self.data, id, label, tr, focus.as_deref());
                    }
                });
                if index == 1 {
                    ui.label(tr.t("mass.centerHelp"));
                }
                if index == 2 {
                    let response = ui.checkbox(&mut self.physical, tr.t("mass.qualify"));
                    if focus.as_deref() == Some("physical") {
                        response.request_focus();
                    }
                }
            });
            if response.header_response.clicked() {
                self.details[index] = !self.details[index];
            }
        }
    }
}

pub fn csv(report: &Value) -> String {
    fn quote(value: &Value) -> String {
        let mut raw = if value.is_null() {
            String::new()
        } else {
            value.as_str().map(str::to_string).unwrap_or_else(|| javascript_json(value))
        };
        if value.is_string()
            && (raw.chars().take_while(|c| c.is_whitespace()).any(|c| ['\t', '\r', '\n'].contains(&c))
                || raw.trim_start().starts_with(['=', '+', '-', '@', '−']))
        {
            raw.insert(0, '\'');
        }
        format!("\"{}\"", raw.replace('"', "\"\""))
    }
    let cols = [
        "row_type",
        "id",
        "label",
        "category",
        "variant",
        "quantity",
        "status",
        "unit_mass_g",
        "known_mass_g",
        "mass_min_g",
        "mass_max_g",
        "center_x_mm",
        "center_y_mm",
        "center_z_mm",
        "record_json",
    ];
    let mut lines = vec![cols.map(|s| quote(&json!(s))).join(",")];
    for (kind, field) in [("inventory", "inventory"), ("orphan", "orphan_components"), ("load", "loads")] {
        for row in report[field].as_array().into_iter().flatten() {
            let mut cells = vec![json!(kind)];
            cells.extend(
                ["id", "label", "category", "variant", "quantity", "status", "unit_mass_g", "known_mass_g"]
                    .map(|id| row[id].clone()),
            );
            cells.extend((0..2).map(|i| row["mass_interval_g"][i].clone()));
            cells.extend((0..3).map(|i| row["center_mm"][i].clone()));
            cells.push(if row["record"].is_object() { json!(javascript_json(&row["record"])) } else { Value::Null });
            lines.push(cells.iter().map(quote).collect::<Vec<_>>().join(","));
        }
    }
    lines.join("\r\n") + "\r\n"
}

/// CSV follows JS String/JSON.stringify: no `.0`, scientific notation below
/// 1e-6 and from 1e21 onward, with a positive exponent's explicit plus sign.
fn javascript_json(value: &Value) -> String {
    match value {
        Value::Number(number) => {
            let value = number.as_f64().unwrap_or_default();
            if value == 0.0 {
                return "0".into();
            }
            if value.abs() < 1e-6 || value.abs() >= 1e21 {
                let text = format!("{value:e}");
                let (coefficient, exponent) = text.split_once('e').unwrap();
                let exponent = exponent.parse::<i32>().unwrap();
                format!("{coefficient}e{}{exponent}", if exponent >= 0 { "+" } else { "" })
            } else {
                value.to_string()
            }
        }
        Value::Array(rows) => format!("[{}]", rows.iter().map(javascript_json).collect::<Vec<_>>().join(",")),
        Value::Object(map) => format!(
            "{{{}}}",
            map.iter()
                .map(|(k, v)| format!("{}:{}", serde_json::to_string(k).unwrap(), javascript_json(v)))
                .collect::<Vec<_>>()
                .join(",")
        ),
        _ => value.to_string(),
    }
}
