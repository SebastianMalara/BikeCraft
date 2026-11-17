//! Add the existing PDF font as a fallback; retain every installed UI font.
use eframe::egui;

pub fn install(context: &egui::Context) {
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    let id = egui::Id::new("documents-symbol-font-installed");
    if context.data(|data| data.get_temp::<bool>(id).unwrap_or(false)) {
        return;
    }
    context.add_font(FontInsert::new(
        "bikecraft-document-symbols",
        egui::FontData::from_static(include_bytes!("../../../../../crates/bikecraft-sheet-pdf/assets/DejaVuSans.ttf")),
        vec![
            InsertFontFamily { family: egui::FontFamily::Proportional, priority: FontPriority::Lowest },
            InsertFontFamily { family: egui::FontFamily::Monospace, priority: FontPriority::Lowest },
        ],
    ));
    context.data_mut(|data| data.insert_temp(id, true));
    context.request_repaint();
}

#[cfg(test)]
mod tests {
    #[test]
    fn arrows_and_comparison_symbols_have_real_glyphs_in_both_ui_families() {
        let context = eframe::egui::Context::default();
        super::install(&context);
        super::install(&context);
        let _ = context.run_ui(Default::default(), |ui| {
            for family in [eframe::egui::FontFamily::Proportional, eframe::egui::FontFamily::Monospace] {
                let font = eframe::egui::FontId::new(14., family);
                ui.fonts_mut(|fonts| {
                    // Check the actual atlas glyph: epaint's has_glyph reports false
                    // for valid characters supplied by the replacement glyph's face.
                    let missing = fonts.layout_no_wrap("\u{10ffff}".into(), font.clone(), eframe::egui::Color32::WHITE);
                    for ch in "→←↔×±°".chars() {
                        let actual = fonts.layout_no_wrap(ch.to_string(), font.clone(), eframe::egui::Color32::WHITE);
                        assert_ne!(actual.rows[0].glyphs[0].uv_rect, missing.rows[0].glyphs[0].uv_rect, "{ch}");
                    }
                });
            }
        });
    }
}
