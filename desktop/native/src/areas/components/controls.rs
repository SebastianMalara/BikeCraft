//! Native field widgets shared only by the components area.
use crate::area::Cx;
use crate::i18n::I18n;
use eframe::egui;
use serde_json::{json, Map, Value};

#[derive(Default)]
pub(super) struct Edits {
    pub changes: Map<String, Value>,
    pub ended: bool,
    pub group: Option<String>,
    pub focus: Option<&'static str>,
}
impl Edits {
    pub fn number(&mut self, ui: &mut egui::Ui, tr: &I18n, current: &Value, key: &str, label: &str) {
        self.bounded(ui, tr, current, key, label, f64::NEG_INFINITY..=f64::INFINITY);
    }
    pub fn bounded(
        &mut self,
        ui: &mut egui::Ui,
        tr: &I18n,
        current: &Value,
        key: &str,
        label: &str,
        range: std::ops::RangeInclusive<f64>,
    ) {
        ui.horizontal(|ui| {
            let label = ui.add_sized(
                [(ui.available_width() - 70.0).clamp(60.0, 175.0), 0.0],
                egui::Label::new(tr.t(label)).wrap(),
            );
            let mut value = current[key].as_f64().unwrap_or(0.0);
            let response =
                ui.add(egui::DragValue::new(&mut value).speed(0.1).range(range).max_decimals(10)).labelled_by(label.id);
            response.clone().on_hover_text(value.to_string());
            if self.focus == Some(key) {
                response.request_focus();
            }
            if response.changed() {
                self.changes.insert(key.into(), json!(value));
                self.group = Some(key.into());
            }
            self.ended |= response.drag_stopped() || response.lost_focus();
        });
    }
    pub fn optional(&mut self, ui: &mut egui::Ui, tr: &I18n, current: &Value, key: &str, label: &str) {
        self.optional_with_default(ui, tr, current, key, label, 1.);
    }
    // Group 4 — a newly declared fork axle starts at the mounted wheel's nominal diameter.
    pub fn optional_with_default(
        &mut self,
        ui: &mut egui::Ui,
        tr: &I18n,
        current: &Value,
        key: &str,
        label: &str,
        default: f64,
    ) {
        let mut known = current[key].is_number();
        let response = ui.checkbox(&mut known, tr.t(label));
        if self.focus == Some(key) {
            response.request_focus();
            response.scroll_to_me_animation(Some(egui::Align::Center), egui::style::ScrollAnimation::none());
        }
        if response.changed() {
            self.changes.insert(key.into(), if known { json!(default) } else { Value::Null });
            self.ended = true;
        }
        if known {
            let mut candidate = current.clone();
            if !candidate[key].is_number() {
                candidate[key] = json!(default);
            }
            self.number(ui, tr, &candidate, key, label);
        } else {
            ui.weak(tr.t("common.absent"));
        }
    }
    pub fn select(
        &mut self,
        ui: &mut egui::Ui,
        tr: &I18n,
        current: &Value,
        key: &str,
        label: &str,
        options: &[(&str, &str)],
    ) {
        let before = current[key].as_str().unwrap_or(options[0].0);
        let mut value = before.to_string();
        ui.label(tr.t(label));
        let response = egui::ComboBox::from_id_salt(key)
            .width(ui.available_width().min(240.0))
            .selected_text(tr.t(options.iter().find(|(id, _)| *id == before).map_or(before, |(_, label)| *label)))
            .show_ui(ui, |ui| {
                for (id, label) in options {
                    if ui.selectable_value(&mut value, id.to_string(), tr.t(label)).clicked() {
                        ui.close();
                    }
                }
            });
        if self.focus == Some(key) {
            response.response.request_focus();
        }
        if before != value {
            self.changes.insert(key.into(), json!(value));
            self.ended = true;
        }
    }
    pub fn apply(self, cx: &mut Cx, section: &str) {
        if !self.changes.is_empty() {
            let group = self.group.map(|key| format!("components.{section}.{key}"));
            let result = cx.project.edit("project.geometry", json!({section:self.changes}), group.as_deref());
            let frame = cx.project.document().get("frame").unwrap_or(cx.project.document());
            let result =
                result.map_err(|error| edit_error(cx.tr, &error, frame["constraints"]["frame_locked"] == true));
            cx.report(result, None);
        }
        if self.ended {
            cx.project.end_gesture();
        }
    }
}
/// Studio's geometry error keys shared by mounted-wheel, fork and brake edits.
pub(super) fn edit_error(tr: &I18n, error: &str, frame_locked: bool) -> String {
    let key = if error.starts_with("Fork travel must be positive") {
        "geometry.error.forkCompression"
    } else if error.starts_with("Fork travel exceeds") {
        "geometry.error.forkTravel"
    } else if error == "Longtail deck does not provide the requested rear tyre clearance" {
        "longtail.edit.clearance"
    } else if [
        "A deck ahead of the bottom bracket is a long-john layout; use project.bakfiets",
        "The deck underside must stay above the frame origin",
    ]
    .contains(&error)
    {
        "longtail.edit.position"
    } else if error.contains("Bridge axle distance is unreachable on these stays") {
        if frame_locked {
            "geometry.error.lockedBridge"
        } else {
            "geometry.error.bridgeDistance"
        }
    } else if error == "Handlebar distances have no stable solution on the current side of the saddle line" {
        "geometry.error.barDistances"
    } else if error.starts_with("Hand distance must be positive") || error.starts_with("Hand position must be away") {
        "geometry.error.handDistance"
    } else {
        return error.to_owned();
    };
    tr.t(key)
}
pub(super) fn message(ui: &mut egui::Ui, cx: &Cx, key: &str, values: &[(&str, String)]) {
    let values: Vec<_> = values.iter().map(|(key, value)| (*key, value.as_str())).collect();
    ui.label(cx.tr.f(key, &values));
}
pub(super) fn xyz(ui: &mut egui::Ui, cx: &Cx, label: &str, point: &Value) {
    if let Some(point) = point.as_array().filter(|p| p.len() == 3) {
        message(
            ui,
            cx,
            "front.xyz",
            &[
                ("label", cx.t(label)),
                ("x", decimal(&point[0], cx.tr)),
                ("y", decimal(&point[1], cx.tr)),
                ("z", decimal(&point[2], cx.tr)),
            ],
        );
    }
}
pub(super) fn decimal(value: &Value, tr: &I18n) -> String {
    format_number(value, tr, 1, true)
}
pub(super) fn number(value: &Value, tr: &I18n) -> String {
    format_number(value, tr, 2, false)
}
pub(super) fn fixed(value: &Value, tr: &I18n, digits: usize) -> String {
    format_number(value, tr, digits, true)
}
pub(super) fn compact(value: &Value, tr: &I18n, digits: usize) -> String {
    format_number(value, tr, digits, false)
}
pub(super) fn raw(value: &Value, tr: &I18n) -> String {
    value.as_f64().map_or_else(
        || "—".into(),
        |v| {
            let text = v.to_string();
            if tr.language() == "en" {
                text
            } else {
                text.replace('.', ",")
            }
        },
    )
}
pub(super) fn signed(value: &Value, tr: &I18n, digits: usize) -> String {
    let text = compact(value, tr, digits);
    if value.as_f64().is_some_and(|v| v > 0.) {
        format!("+{text}")
    } else {
        text
    }
}
fn format_number(value: &Value, tr: &I18n, digits: usize, fixed: bool) -> String {
    value.as_f64().map_or_else(
        || "—".into(),
        |v| {
            let mut text = format!("{v:.digits$}");
            if !fixed {
                text = text.trim_end_matches('0').trim_end_matches('.').to_string();
            }
            if tr.language() != "en" {
                text = text.replace('.', ",");
            }
            text
        },
    )
}

#[cfg(test)]
mod tests {
    use crate::i18n::{I18n, LANGUAGES};
    #[test]
    fn quantities_follow_studio_decimal_and_number_formats() {
        let value = serde_json::json!(12.30);
        assert_eq!(super::decimal(&value, &I18n::new("it")), "12,3");
        assert_eq!(super::decimal(&serde_json::json!(12), &I18n::new("en")), "12.0");
        assert_eq!(super::number(&value, &I18n::new("de")), "12,3");
        assert_eq!(super::number(&serde_json::json!(12), &I18n::new("en")), "12");
        assert_eq!(super::fixed(&serde_json::json!(1.6), &I18n::new("it"), 2), "1,60");
        assert_eq!(super::signed(&serde_json::json!(-5), &I18n::new("it"), 2), "-5");
        assert_eq!(super::signed(&serde_json::json!(1.234), &I18n::new("en"), 2), "+1.23");
        assert_eq!(super::raw(&serde_json::json!(0.885123456789), &I18n::new("it")), "0,885123456789");
    }
    // Scan complete ordinary/raw literals. Splitting on every quote exposes
    // SVG attribute values inside an escaped string as if they were UI keys.
    fn string_literals(source: &str) -> Vec<String> {
        let bytes = source.as_bytes();
        let mut literals = Vec::new();
        let mut cursor = 0;
        while cursor < bytes.len() {
            if bytes[cursor] == b'r' {
                let mut quote = cursor + 1;
                while bytes.get(quote) == Some(&b'#') {
                    quote += 1;
                }
                if bytes.get(quote) == Some(&b'"') {
                    let hashes = quote - cursor - 1;
                    let start = quote + 1;
                    cursor = start;
                    while cursor < bytes.len() {
                        if bytes[cursor] == b'"'
                            && bytes.get(cursor + 1..cursor + 1 + hashes).is_some_and(|s| s.iter().all(|b| *b == b'#'))
                        {
                            literals.push(source[start..cursor].to_string());
                            cursor += 1 + hashes;
                            break;
                        }
                        cursor += 1;
                    }
                    continue;
                }
            }
            if bytes[cursor] != b'"' {
                cursor += 1;
                continue;
            }
            let quote = cursor;
            cursor += 1;
            while cursor < bytes.len() {
                if bytes[cursor] == b'\\' {
                    cursor = (cursor + 2).min(bytes.len());
                } else if bytes[cursor] == b'"' {
                    literals.push(
                        serde_json::from_str(&source[quote..=cursor])
                            .unwrap_or_else(|_| source[quote + 1..cursor].to_string()),
                    );
                    cursor += 1;
                    break;
                } else {
                    cursor += 1;
                }
            }
        }
        literals
    }

    fn message_keys(source: &str) -> Vec<String> {
        string_literals(source)
            .into_iter()
            .filter(|s| {
                [
                    "geometry.",
                    "longtail.",
                    "equipment.",
                    "panel.",
                    "front.",
                    "wheel.",
                    "seat.",
                    "brake.",
                    "common.",
                    "special.",
                    "lean.",
                    "analysis.",
                    "uci.",
                    "fit.",
                    "drive.",
                    "driveGrid.",
                    "quickDrive.",
                    "rearShift.",
                    "frontShift.",
                    "shoe.",
                    "sizing.",
                    "steering.",
                    "fork-travel.",
                    "forkDomain.",
                    "rider.",
                    "riderProfile.",
                    "mass.",
                ]
                .iter()
                .any(|prefix| s.starts_with(prefix))
                    && !s.contains(['{', ' ', '\n'])
            })
            .collect()
    }

    #[test]
    fn message_scanner_keeps_real_keys_and_skips_embedded_svg_attributes() {
        let source = r####"
            cx.t("wheel.front");
            let svg = "<g data-wheel=\"wheel.front\" visibility=\"hidden\">";
            let raw_svg = r##"<g data-wheel="wheel.rear">"##;
            cx.t(r#"brake.panel"#);
            cx.t("common.\u006fpen");
            cx.t("wheel.missingTranslation");
            cx.tr.f("seat.{field}", values);
        "####;
        let keys = message_keys(source);
        assert_eq!(keys, ["wheel.front", "brake.panel", "common.open", "wheel.missingTranslation"]);
        assert!(!I18n::has(keys.last().unwrap()), "unknown real keys must still reach the catalogue assertion");
    }

    #[test]
    fn all_literal_studio_messages_exist_in_six_languages() {
        for source in [
            include_str!("mod.rs"),
            include_str!("wheels.rs"),
            include_str!("cockpit.rs"),
            include_str!("seating.rs"),
            include_str!("brakes.rs"),
            include_str!("drivetrain.rs"),
            include_str!("drive_parts.rs"),
            include_str!("sizing.rs"),
            include_str!("fit.rs"),
            include_str!("uci.rs"),
            include_str!("lean.rs"),
            include_str!("study_ui.rs"),
            include_str!("steering.rs"),
            include_str!("fork_travel.rs"),
            include_str!("rider.rs"),
            include_str!("rider_profile.rs"),
            include_str!("rider_mass.rs"),
            include_str!("animation.rs"),
        ] {
            for key in message_keys(source) {
                assert!(I18n::has(&key), "Missing Studio key: {key}");
                for (language, _) in LANGUAGES {
                    assert_ne!(I18n::new(language).t(&key), key, "{language}: {key}");
                }
            }
        }
    }
}
