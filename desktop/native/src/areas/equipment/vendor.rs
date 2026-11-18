//! Read-only vendor references from the same packaged catalogue as Studio.
use super::{library_model as model, mass_record};
use crate::i18n::I18n;
use eframe::egui;
use serde_json::Value;
use std::{collections::BTreeSet, sync::OnceLock};
pub fn catalog() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../../src/bikecraft/data/catalog.json"))
            .expect("checked packaged catalogue")
    })
}
#[derive(Default)]
pub struct Vendor {
    pub search: String,
    pub interface: String,
    pub dimension: String,
    pub minimum: String,
    pub maximum: String,
    pub open: bool,
}
impl Vendor {
    pub fn matches(&self) -> Result<Vec<&'static Value>, ()> {
        let mut fields = std::collections::BTreeMap::new();
        fields.insert("min".into(), self.minimum.clone());
        fields.insert("max".into(), self.maximum.clone());
        let (lo, hi) = if self.dimension.is_empty() {
            (None, None)
        } else {
            (
                mass_record::number(&fields, "min", false, f64::NEG_INFINITY, f64::INFINITY).map_err(|_| ())?,
                mass_record::number(&fields, "max", false, f64::NEG_INFINITY, f64::INFINITY).map_err(|_| ())?,
            )
        };
        if lo.zip(hi).is_some_and(|(lo, hi)| lo > hi) {
            return Err(());
        }
        let term = self.search.trim().to_lowercase();
        let interface = self.interface.trim().to_lowercase();
        Ok(catalog()["components"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|row| {
                if !format!("{} {}", row["brand"].as_str().unwrap_or(""), row["name"].as_str().unwrap_or(""))
                    .to_lowercase()
                    .contains(&term)
                {
                    return false;
                }
                if !interface.is_empty()
                    && !row["interfaces"]
                        .as_object()
                        .into_iter()
                        .flat_map(|m| m.values())
                        .any(|v| v.as_str().unwrap_or("").trim().to_lowercase().contains(&interface))
                {
                    return false;
                }
                if let Some((group, field)) = self.dimension.split_once('.') {
                    let Some(n) = row[group][field].as_f64() else {
                        return false;
                    };
                    if lo.is_some_and(|lo| n < lo) || hi.is_some_and(|hi| n > hi) {
                        return false;
                    }
                }
                true
            })
            .collect())
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, tr: &I18n) {
        let response = egui::CollapsingHeader::new(tr.t("vendor.title")).open(Some(self.open)).show(ui, |ui| {
            ui.label(tr.t("vendor.scope"));
            ui.label(tr.t("vendor.search"));
            ui.text_edit_singleline(&mut self.search);
            ui.collapsing(
                tr.t(if self.dimension.is_empty() && self.interface.trim().is_empty() {
                    "vendor.filters"
                } else {
                    "vendor.filtersActive"
                }),
                |ui| {
                    ui.label(tr.t("vendor.filterHelp"));
                    ui.label(tr.t("vendor.interfaceFilter"));
                    ui.text_edit_singleline(&mut self.interface);
                    ui.label(tr.t("vendor.dimensionFilter"));
                    let previous = self.dimension.clone();
                    let dims: BTreeSet<_> = catalog()["components"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .flat_map(|row| {
                            ["dimensions_mm", "angles_deg"].into_iter().flat_map(move |group| {
                                row[group]
                                    .as_object()
                                    .into_iter()
                                    .flat_map(move |map| map.keys().map(move |key| format!("{group}.{key}")))
                            })
                        })
                        .collect();
                    egui::ComboBox::from_id_salt("vendor-dimension")
                        .selected_text(if self.dimension.is_empty() {
                            tr.t("vendor.anyDimension")
                        } else {
                            dimension_name(&self.dimension, tr)
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.dimension, String::new(), tr.t("vendor.anyDimension"));
                            for dim in dims {
                                let title = dimension_name(&dim, tr);
                                ui.selectable_value(&mut self.dimension, dim, title);
                            }
                        });
                    if previous != self.dimension {
                        self.minimum.clear();
                        self.maximum.clear();
                    }
                    ui.add_enabled_ui(!self.dimension.is_empty(), |ui| {
                        ui.horizontal(|ui| {
                            ui.label(tr.t("vendor.minFilter"));
                            ui.add(egui::TextEdit::singleline(&mut self.minimum).desired_width(100.0));
                            ui.label(tr.t("vendor.maxFilter"));
                            ui.add(egui::TextEdit::singleline(&mut self.maximum).desired_width(100.0));
                        });
                    });
                },
            );
            let rows = match self.matches() {
                Ok(rows) => rows,
                Err(()) => {
                    ui.colored_label(ui.visuals().error_fg_color, tr.t("vendor.invalidRange"));
                    return;
                }
            };
            ui.label(if rows.is_empty() {
                tr.t("vendor.empty")
            } else {
                tr.f("vendor.count", &[("count", &rows.len().to_string())])
            });
            for row in rows {
                ui.separator();
                ui.strong(format!("{} · {}", row["brand"].as_str().unwrap_or(""), row["name"].as_str().unwrap_or("")));
                ui.label(
                    tr.t(&format!("vendor.quality.{}", row["geometry_quality"].as_str().unwrap_or("unspecified"))),
                );
                for (group, unit) in [("dimensions_mm", "mm"), ("angles_deg", "°")] {
                    for (field, value) in row[group].as_object().into_iter().flatten() {
                        ui.label(format!("{}: {} {unit}", field_name(field, tr), model::show_value(value, "", tr)));
                        let refs = row["field_sources"][format!("{group}.{field}")]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|id| source(id.as_str()?))
                            .filter_map(|s| s["title"].as_str())
                            .collect::<Vec<_>>()
                            .join(", ");
                        if !refs.is_empty() {
                            ui.small(tr.f("vendor.fieldSource", &[("source", &refs)]));
                        }
                    }
                }
                if row["mass_g"].is_number() {
                    ui.label(format!("{}: {} g", tr.t("vendor.mass"), model::show_value(&row["mass_g"], "", tr)));
                }
                if let Some(dims) = row["envelope_mm"].as_array() {
                    ui.label(format!(
                        "{}: {} mm",
                        tr.t("vendor.envelope"),
                        dims.iter().map(|v| model::show_value(v, "", tr)).collect::<Vec<_>>().join(" × ")
                    ));
                }
                for (field, value) in row["interfaces"].as_object().into_iter().flatten() {
                    ui.label(format!(
                        "{}: {}",
                        if field == "rotor_mount" { tr.t("vendor.rotorMount") } else { field_name(field, tr) },
                        value.as_str().unwrap_or("")
                    ));
                }
                ui.label(tr.t("vendor.sources"));
                for id in row["source_ids"].as_array().into_iter().flatten() {
                    if let Some(source) = id.as_str().and_then(source) {
                        let title = source["title"].as_str().unwrap_or("");
                        let url = source["url"].as_str().unwrap_or("");
                        if safe_url(url) {
                            ui.hyperlink_to(title, url);
                        } else {
                            ui.label(title);
                        }
                    }
                }
            }
        });
        if response.header_response.clicked() {
            self.open = !self.open;
        }
    }
}
fn source(id: &str) -> Option<&'static Value> {
    catalog()["sources"].as_array()?.iter().find(|row| row["id"] == id)
}
fn field_name(field: &str, tr: &I18n) -> String {
    let key = format!("vendor.field.{field}");
    if I18n::has(&key) {
        tr.t(&key)
    } else {
        tr.f("vendor.fieldOther", &[("field", field)])
    }
}
fn dimension_name(dim: &str, tr: &I18n) -> String {
    let (group, field) = dim.split_once('.').unwrap_or(("", ""));
    tr.f(
        "vendor.dimensionUnit",
        &[("name", &field_name(field, tr)), ("unit", if group == "angles_deg" { "°" } else { "mm" })],
    )
}
pub fn safe_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    !authority.is_empty()
        && !authority.contains('@')
        && !authority.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\')
        && authority.chars().any(|c| c.is_alphanumeric())
}
