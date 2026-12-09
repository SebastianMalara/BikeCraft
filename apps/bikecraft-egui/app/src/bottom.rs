//! The bottom bar (Q86): history chips, key measurements and warnings; it opens
//! upward into the tables.

use bikecraft_ui_kit::history_bar::{self, Chip};
use bikecraft_ui_kit::theme::{self, size};
use bikecraft_ui_kit::widgets;
use egui::{pos2, vec2, CornerRadius, Rect, Stroke, Ui};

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
            measures.push((lang.t(label).to_string(), format!("{} {}", units.format(v), units.suffix())));
        }
    }
    let (current, warnings) = (doc.history.current(), doc.drawing.warnings.len());
    let bar_rect = Rect::from_min_max(pos2(rect.left(), rect.bottom() - history_bar::HEIGHT), rect.max);
    let bar = history_bar::Bar {
        history_label: lang.t("history"),
        chips: &chips,
        current,
        measures: &measures,
        warnings,
        warnings_label: lang.t("warnings"),
        open: app.settings.bottom_open,
        open_label: lang.t("measures_open"),
    };
    for a in history_bar::show(ui, &bar, bar_rect) {
        match a {
            history_bar::Action::GoTo(i) => app.go_to(i),
            history_bar::Action::ToggleOpen => app.settings.bottom_open = !app.settings.bottom_open,
        }
    }
    if open_h > 0.0 {
        // The measurement tables, over the canvas above the bar (the view does not move).
        let table = Rect::from_min_max(rect.min, pos2(rect.right(), bar_rect.top()));
        ui.painter().add(theme::card_shadow(&t).as_shape(table, CornerRadius::ZERO));
        ui.painter().rect_filled(table, 0.0, t.floating);
        ui.painter().hline(table.x_range(), table.top() + 0.5, Stroke::new(1.0, t.border));
        let mut child = ui.new_child(
            egui::UiBuilder::new().max_rect(table.shrink2(vec2(16.0, 10.0))).layout(egui::Layout::left_to_right(egui::Align::Min)),
        );
        let col_w = (child.available_width() / 2.0 - 12.0).min(420.0);
        child.vertical(|ui| {
            ui.set_width(col_w);
            widgets::section(ui, lang.t("results"));
            for (k, v) in &app.doc().drawing.metrics {
                let angle = k.ends_with("_deg");
                let value = if angle { format!("{v:.1}°") } else { format!("{} {}", units.format(*v), units.suffix()) };
                widgets::value_row(ui, &metric_label(k, lang), &value, col_w * 0.6);
            }
        });
        child.add_space(24.0);
        child.vertical(|ui| {
            ui.set_width(col_w);
            widgets::section(ui, lang.t("warnings"));
            if app.doc().drawing.warnings.is_empty() {
                ui.label(egui::RichText::new(lang.t("no_warnings")).size(size::FONT_BODY).color(t.text_dim));
            }
            for w in &app.doc().drawing.warnings {
                ui.label(egui::RichText::new(format!("• {w}")).size(size::FONT_BODY));
            }
        });
    }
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
