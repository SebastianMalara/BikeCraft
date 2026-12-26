//! The bottom bar (Q86): history chips, key measurements and warnings; it opens
//! upward into the tables.

use bikecraft_ui_kit::history_bar::{self, Chip};
use bikecraft_ui_kit::theme::{self, size};
use bikecraft_ui_kit::widgets;
use egui::{pos2, vec2, CornerRadius, Rect, RichText, ScrollArea, Stroke, Ui};

use crate::app::BikeCraftApp;

pub fn bottom_bar(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect, open_h: f32) {
    let t = app.tokens;
    let lang = app.lang();
    let units = app.settings.units;
    let doc = app.doc();
    let chips: Vec<Chip> = doc
        .history
        .steps()
        .iter()
        .map(|h| {
            let (label, icon) = crate::app::step_label(lang, h);
            Chip { label, icon }
        })
        .collect();
    let m = |k: &str| doc.drawing.metrics.iter().find(|(key, _)| *key == k).map(|(_, v)| *v);
    let mut measures = Vec::new();
    for (k, label) in [("wheelbase_mm", "wheelbase_short"), ("trail_mm", "trail"), ("bb_height_mm", "bb_height_short")] {
        if let Some(v) = m(k) {
            measures.push((lang.t(label).to_string(), format!("{} {}", units.format(v, lang), units.suffix())));
        }
    }
    let findings = doc.drawing.scene["project_review"]["findings"].as_array();
    let warnings = findings.map_or(0, Vec::len);
    let bar_rect = Rect::from_min_max(pos2(rect.left(), rect.bottom() - history_bar::HEIGHT), rect.max);
    let bar = history_bar::Bar {
        history_label: lang.t("history"),
        chips: &chips,
        current: doc.history.current(),
        measures: &measures,
        warnings,
        warnings_label: lang.t(if warnings == 1 { "warning_one" } else { "warnings" }),
        open: app.settings.bottom_open,
        open_label: lang.t(if app.settings.bottom_open { "vista_bottom_close" } else { "measures_open" }),
    };
    for a in history_bar::show(ui, &bar, bar_rect) {
        match a {
            history_bar::Action::GoTo(i) => app.go_to(i),
            history_bar::Action::ToggleOpen => app.settings.bottom_open = !app.settings.bottom_open,
            history_bar::Action::ProjectChecks => app.open_command("project_checks"),
        }
    }
    if open_h > 0.0 {
        let table = Rect::from_min_max(rect.min, pos2(rect.right(), bar_rect.top()));
        let radius = CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 };
        ui.painter().add(theme::card_shadow(&t).as_shape(table, radius));
        ui.painter().rect_filled(table, radius, t.floating);
        ui.painter().hline(table.x_range().shrink(8.0), table.top() + 0.5, Stroke::new(1.0, t.border));
        let content = table.shrink2(vec2(16.0, 10.0));
        let divide = content.left() + content.width() * 0.42;
        ui.painter().vline(divide, content.y_range(), Stroke::new(1.0, t.border));
        let history = Rect::from_min_max(content.min, pos2(divide - 12.0, content.bottom()));
        let results = Rect::from_min_max(pos2(divide + 12.0, content.top()), content.max);
        let mut go_to = None;

        table_column(ui, history, "bottom-history", lang.t("history"), |ui| {
            let current = app.doc().history.current();
            // The newest step is visible when the bar opens. Earlier steps stay
            // reachable even when their chips no longer fit in the collapsed strip.
            for (i, chip) in chips.iter().enumerate().rev() {
                let ink = if i > current { t.text_dim } else { t.text };
                let button = egui::Button::selectable(i == current, RichText::new(&chip.label).color(ink))
                    .min_size(vec2(ui.available_width(), 28.0))
                    .truncate();
                if ui.add(button).on_hover_text(&chip.label).clicked() {
                    go_to = Some(i);
                }
            }
        });
        table_column(ui, results, "bottom-results", lang.t("results"), |ui| {
            egui::Grid::new("measurements").num_columns(2).min_row_height(28.0).striped(true).show(ui, |ui| {
                for (key, v) in &app.doc().drawing.metrics {
                    let value = if key.ends_with("_deg") {
                        format!("{}°", lang.number(*v, 2))
                    } else {
                        format!("{} {}", units.format(*v, lang), units.suffix())
                    };
                    ui.label(RichText::new(metric_label(key, lang)).color(t.text_dim));
                    ui.label(RichText::new(value).font(theme::font_medium(size::FONT_LABEL)));
                    ui.end_row();
                }
            });
            ui.add_space(8.0);
            widgets::section(ui, lang.t("warnings"));
            let findings = app.doc().drawing.scene["project_review"]["findings"].as_array();
            if findings.is_none_or(Vec::is_empty) {
                ui.label(RichText::new(lang.t("no_warnings")).size(size::FONT_BODY).color(t.text_dim));
            }
            for finding in findings.into_iter().flatten() {
                ui.label(RichText::new(finding_text(lang, units, finding)).size(size::FONT_BODY));
            }
        });
        if let Some(i) = go_to {
            app.go_to(i);
        }
    }
}

fn table_column(ui: &mut Ui, rect: Rect, id: &str, title: &str, content: impl FnOnce(&mut Ui)) {
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    widgets::section(&mut child, title);
    ScrollArea::vertical().auto_shrink([false, false]).show(&mut child, content);
}

/// A cage notice already names the mount: the number alone for the app's ids.
fn cage(mount: &str) -> String {
    bikecraft_core::generated_number(mount, "attacco-").unwrap_or(mount).to_owned()
}

fn metric_label(key: &str, lang: crate::i18n::Lang) -> String {
    let k = match key {
        "wheelbase_mm" => "wheelbase",
        "trail_mm" => "trail",
        "bb_height_mm" => "bb_height",
        "stack_mm" => "eff_stack",
        "reach_mm" => "eff_reach",
        "standover_mm" => "standover",
        "effective_head_angle_deg" => "eff_head_angle",
        "effective_seat_angle_deg" => "eff_seat_angle",
        other => return other.to_string(),
    };
    lang.t(k).to_string()
}

// Studio's syncProjectChecks translates structured findings from the preview.
pub(crate) fn finding_text(lang: crate::i18n::Lang, units: crate::settings::Units, finding: &serde_json::Value) -> String {
    let subject = finding["subject"].as_str().unwrap_or_default();
    let with_part = |key, part| lang.f(key, &[("part", part)]);
    let length = |field: &str| finding[field].as_f64().map_or_else(String::new, |mm| units.format(mm, lang));
    match finding["kind"].as_str().unwrap_or_default() {
        "negative_bb_drop" => lang.f("p4.negativeBbDrop", &[("value", &length("value_mm")), ("unit", units.suffix())]),
        "unusual_trail" => lang.f(
            "p4.unusualTrail",
            &[("value", &length("value_mm")), ("lower", &length("lower_mm")), ("upper", &length("upper_mm")), ("unit", units.suffix())],
        ),
        "toe_overlap" => {
            let angle = finding["angle_deg"].as_f64().unwrap_or_default();
            lang.f("p4.toeOverlap", &[("angle", &format!("{angle:.0}"))])
        }
        "fork_axle_diameter_missing" => lang.t("projectChecks.axle").to_owned(),
        "fender_tire_overlap" => {
            let part = lang.t(&format!("fender.{subject}"));
            if finding["cause"] == "profile" {
                with_part("projectChecks.fenderSides", part)
            } else {
                let mm = finding["crown_clearance_mm"]
                    .as_f64()
                    .map_or_else(String::new, |mm| format!("{}{}", if mm > 0. { "+" } else { "" }, lang.number(mm, 1)));
                lang.f("projectChecks.fender", &[("part", part), ("mm", &mm)])
            }
        }
        "rack_overlap" => lang.t("projectChecks.rack").to_owned(),
        "cargo_overlap" => {
            let part = match subject {
                "frame_bag" => lang.t("cargo.bag.title"),
                "rack_load" => lang.t("cargo.load.title"),
                "pannier_left" => lang.t("cargo.pannier.left"),
                "pannier_right" => lang.t("cargo.pannier.right"),
                _ => subject,
            };
            with_part("projectChecks.cargo", part)
        }
        "cage_boss_count" => lang.f("projectChecks.cageNeedsBosses", &[("id", &cage(subject))]),
        "cage_boss_misalignment" => lang.f("projectChecks.cageMisaligned", &[("id", &cage(subject))]),
        "rear_member_tire_overlap" => with_part("projectChecks.rearTyre", lang.t(&format!("rear.part.{subject}"))),
        "stay_drivetrain_overlap" => with_part("projectChecks.rearDrivetrain", lang.t(&format!("rear.part.{subject}"))),
        "rear_wheel_side_overlap" => {
            let label = if subject == "bb_shell" { "drawingLayers.part.bb-shell" } else { "drawingLayers.part.seat-tube" };
            with_part("projectChecks.rearGap", lang.t(label))
        }
        kind => finding["message"].as_str().unwrap_or(kind).to_owned(),
    }
}
