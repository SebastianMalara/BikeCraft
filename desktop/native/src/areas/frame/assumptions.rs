//! Review the persisted demonstration defaults after a CSV/BCAD import.
//! The pre-adoption report remains in area 5's Imports dialog.
use super::{construction as c, model::format_number};
use crate::{
    area::{Area, Cx, Panel, Request},
    i18n::I18n,
};
use eframe::egui;
use serde_json::Value;

fn imported(document: &Value) -> bool {
    matches!(c::frame(document)["origin_format"].as_str(), Some("bikecad_bcad" | "tabular_csv"))
}
fn fields(document: &Value) -> Vec<String> {
    let mut fields: Vec<_> = c::frame(document)["evidence"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, value)| value["basis"] == "assumed")
        .map(|(key, _)| key.clone())
        .collect();
    // Both host import adapters sort the report's assumed_fields array.
    fields.sort();
    fields
}

fn label(field: &str, tr: &I18n) -> String {
    for key in [format!("geometry.field.{field}"), format!("import.field.{field}")] {
        if I18n::has(&key) {
            return tr.t(&key);
        }
    }
    field.into()
}
// Studio's import report uses eight fractional digits and the UI locale,
// including string and catalogue-code fallbacks for non-numeric defaults.
pub(crate) fn format_quantity(value: &Value, language: &str) -> String {
    if let Some(n) = value.as_f64() {
        format_number(language, n, 0, 8, false)
    } else {
        value.as_str().or_else(|| value["code"].as_str()).unwrap_or("—").into()
    }
}
fn quantity(field: &str, value: &Value, tr: &I18n) -> String {
    let value_text = format_quantity(value, tr.language());
    if value.is_number() {
        format!(
            "{} {}",
            value_text,
            if ["head_angle", "seat_angle", "top_tube_angle", "bb_to_hands_angle"].contains(&field) {
                "°"
            } else {
                "mm"
            }
        )
    } else {
        value_text
    }
}

#[derive(Default)]
pub struct Assumptions {
    open: bool,
    screenshot_checked: bool,
}
impl Area for Assumptions {
    fn id(&self) -> &'static str {
        "bcad-assumptions"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Project]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        let count = fields(cx.project.document()).len();
        if imported(cx.project.document())
            && count > 0
            && ui.button(cx.tr.f("import.assumptions", &[("count", &count.to_string())])).clicked()
        {
            self.open = true;
        }
    }
    fn handle(&mut self, request: &Request, _: &mut Cx) -> bool {
        if matches!(request,Request::Open(id) if id=="bcad-assumptions") {
            self.open = true;
            true
        } else {
            false
        }
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        self.open = false;
    }
    fn poll(&mut self, _: &mut Cx) {
        if !self.screenshot_checked && std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
            self.screenshot_checked = true;
            self.open = std::env::var("BIKECRAFT_NATIVE_FRAME_PANEL").as_deref() == Ok("assumptions");
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        let keys = fields(cx.project.document());
        let tr = cx.tr;
        let (mut close, mut evidence) = (false, false);
        let response = egui::Modal::new(egui::Id::new("frame-import-assumptions")).show(cx.egui, |ui| {
            ui.set_width(620.0);
            ui.heading(tr.f("import.assumptions", &[("count", &keys.len().to_string())]));
            ui.label(tr.t("import.warning.assumed"));
            egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| {
                for field in keys {
                    ui.label(tr.f(
                        "import.pair",
                        &[
                            ("label", &label(&field, tr)),
                            ("value", &quantity(&field, &cx.project.preview()["effective_geometry"][&field], tr)),
                        ],
                    ));
                }
            });
            ui.horizontal(|ui| {
                close = ui.button(tr.t("common.close")).clicked();
                evidence = ui.button(tr.t("frameEvidence.title")).clicked();
            });
        });
        if evidence {
            self.open = false;
            cx.request(Request::Open("frame-evidence".into()));
        } else if close || c::cancelled(&response) {
            self.open = false;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn report_quantities_preserve_eight_digits_units_and_non_numeric_defaults_in_six_languages() {
        for (language, _) in crate::i18n::LANGUAGES {
            let tr = I18n::new(language);
            for field in ["head_angle", "seat_angle", "top_tube_angle", "bb_to_hands_angle"] {
                assert!(quantity(field, &json!(73.123456789), &tr).ends_with(" °"));
            }
            assert!(quantity("reach", &json!(1234.123456789), &tr).ends_with(" mm"));
            assert_eq!(quantity("top_tube", &json!({"code":"ZONL12670"}), &tr), "ZONL12670");
            assert_eq!(quantity("chainstay_layout", &json!("tubular"), &tr), "tubular");
            assert_eq!(quantity("unknown", &Value::Null, &tr), "—");
            assert_ne!(label("reach", &tr), "reach");
            assert_ne!(label("front_outer_diameter", &tr), "front_outer_diameter");
            assert_eq!(label("future_field", &tr), "future_field");
        }
        assert_eq!(quantity("reach", &json!(385.123456789), &I18n::new("it")), "385,12345679 mm");
        assert_eq!(quantity("reach", &json!(385.123456789), &I18n::new("en")), "385.12345679 mm");
    }
    #[test]
    fn reviewing_defaults_is_read_only_and_confirming_a_source_removes_only_that_assumption() {
        let mut p = crate::project::road();
        let before = p.document().clone();
        let original = fields(&before);
        assert!(original.contains(&"reach".into()));
        assert!(!imported(&before));
        p.edit(
            "project.evidence",
            json!({"changes":{"reach":{"basis":"measured","reference":"drawing-1","note":""}}}),
            None,
        )
        .unwrap();
        let updated = fields(p.document());
        assert_eq!(updated.len() + 1, original.len());
        assert!(!updated.contains(&"reach".into()));
        p.undo().unwrap();
        assert_eq!(p.document(), &before);
        assert_eq!(fields(p.document()), original);
    }
    #[test]
    #[ignore = "Requires an isolated desktop runtime; exercises the real import host"]
    fn real_csv_and_bcad_reports_match_persisted_assumptions_before_and_after_save() {
        use std::{
            sync::Arc,
            time::{Duration, Instant},
        };
        for name in ["BIKECRAFT_DESKTOP_DATA_DIR", "BIKECRAFT_DESKTOP_CONFIG_DIR", "BIKECRAFT_DESKTOP_LOG_DIR"] {
            assert!(std::env::var_os(name).is_some(), "Set {name}");
        }
        let host = Arc::new(crate::service::HostService::new(|| {}));
        host.start();
        struct Stop(Arc<crate::service::HostService>);
        impl Drop for Stop {
            fn drop(&mut self) {
                self.0.stop();
            }
        }
        let _stop = Stop(host.clone());
        let deadline = Instant::now() + Duration::from_secs(40);
        loop {
            match host.state() {
                crate::host::HostState::Ready(_) => break,
                crate::host::HostState::Failed { message, .. } => panic!("{message}"),
                _ => {}
            }
            assert!(Instant::now() < deadline, "Host start timed out");
            std::thread::sleep(Duration::from_millis(25));
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let fixtures = root.join("tests/fixtures/core_contract/v1");
        let out = std::path::PathBuf::from(
            std::env::var_os("BIKECRAFT_FRAME_FIXTURES").expect("Set BIKECRAFT_FRAME_FIXTURES"),
        );
        std::fs::create_dir_all(&out).unwrap();
        let tr = I18n::new("en");
        let client = host.client(&tr).unwrap();
        for (name, route, body) in [
            (
                "bcad",
                "/api/import-bcad",
                json!({"bcad_text":std::fs::read_to_string(fixtures.join("bcad_geometry.bcad")).unwrap(),"preset":"road","view":"side"}),
            ),
            (
                "csv",
                "/api/import-csv",
                json!({"csv_text":std::fs::read_to_string(fixtures.join("bikecad_numeric.csv")).unwrap(),"preset":serde_json::from_str::<Value>(&std::fs::read_to_string(fixtures.join("bikecad_preset.json")).unwrap()).unwrap(),"row":0,"view":"side"}),
            ),
        ] {
            let result = client.post(route, &body).unwrap();
            let keys = fields(&result["document"]);
            assert_eq!(json!(keys), result["import_report"]["assumed_fields"]);
            assert!(imported(&result["document"]));
            for field in &keys {
                let row = quantity(field, &result["effective_geometry"][field], &tr);
                assert!(!row.is_empty());
            }
            let mut p = crate::project::road();
            p.replace(result["document"].clone(), None).unwrap();
            let before = p.document().clone();
            let path = out.join(format!("import-{name}.json"));
            p.save(&path).unwrap();
            p.open(&path).unwrap();
            assert_eq!(fields(p.document()), keys);
            assert_eq!(p.document(), &before);
            std::fs::write(out.join(format!("import-{name}-report.json")), serde_json::to_vec_pretty(&result).unwrap())
                .unwrap();
        }
    }
}
