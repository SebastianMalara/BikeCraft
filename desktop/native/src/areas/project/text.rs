//! Studio's ungrouped numeric readouts (number, rather than fixed decimal).
pub fn number(value: f64, digits: usize, language: &str) -> String {
    if !value.is_finite() {
        return "—".into();
    }
    let text = format!("{value:.digits$}");
    let text = if digits > 0 { text.trim_end_matches('0').trim_end_matches('.').to_string() } else { text };
    if language == "en" {
        text
    } else {
        text.replace('.', ",")
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn studio_readouts_round_without_grouping_or_trailing_zeros_in_all_six_languages() {
        for language in ["it", "en", "de", "es", "fr", "pt"] {
            assert_eq!(super::number(1234., 1, language), "1234");
            assert_eq!(super::number(12.346, 2, language), if language == "en" { "12.35" } else { "12,35" });
        }
    }
}

/// Keep Studio's inch primes and symbols readable using the font already shipped for sheets.
pub fn install_symbol_fallback(context: &eframe::egui::Context) {
    use eframe::egui::{FontData, FontDefinitions};
    let mut fonts = FontDefinitions::default();
    let name = "studio-symbols".to_string();
    fonts.font_data.insert(
        name.clone(),
        std::sync::Arc::new(FontData::from_static(include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/bikecraft-sheet-pdf/assets/DejaVuSans.ttf"
        )))),
    );
    for family in fonts.families.values_mut() {
        family.push(name.clone());
    }
    context.set_fonts(fonts);
}
#[cfg(test)]
mod font_tests {
    #[test]
    fn studio_wheel_inch_primes_have_real_glyphs() {
        use eframe::egui;
        let context = egui::Context::default();
        super::install_symbol_fallback(&context);
        let _ = context.run_ui(Default::default(), |ui| {
            ui.fonts_mut(|fonts| {
                for glyph in ['″', '×', '°', '→'] {
                    assert!(fonts.has_glyph(&egui::FontId::default(), glyph), "Missing {glyph}");
                }
            })
        });
    }
}
