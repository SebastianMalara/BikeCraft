//! A command's name says what it does; its ribbon caption stays short.

use std::collections::BTreeSet;

use bikecraft_egui::commands;
use bikecraft_egui::i18n::Lang;
use bikecraft_ui_kit::theme::{self, size};
use egui_kittest::Harness;

#[test]
fn the_look_alike_commands_have_five_different_names() {
    for lang in Lang::ALL {
        let names: BTreeSet<&str> = ["topology", "special", "miters", "miter_templates", "export_miter_pack"]
            .iter()
            .map(|id| commands::find(id).unwrap().label(lang))
            .collect();
        assert_eq!(names.len(), 5, "{}: {names:?}", lang.code());
        // A purpose, not a bare noun.
        assert!(names.iter().all(|n| n.contains(' ')), "{}: {names:?}", lang.code());
    }
}

/// The ribbon draws at most two lines, broken at a space, in a 76 px button.
#[test]
fn every_short_caption_fits_its_button() {
    let mut harness = Harness::builder().build_ui(|ui| theme::install_fonts(ui.ctx(), None));
    harness.run();
    let mut cut = Vec::new();
    harness.ctx.fonts_mut(|fonts| {
        for lang in Lang::ALL {
            for id in ["topology", "special", "miters", "miter_templates", "material"] {
                let label = commands::find(id).unwrap().ribbon_label(lang);
                let mut width = |s: &str| fonts.layout_no_wrap(s.to_owned(), theme::font(size::FONT_SMALL), egui::Color32::BLACK).size().x;
                let words: Vec<&str> = label.split(' ').collect();
                let fits = width(label) <= 70.0
                    || (1..words.len()).any(|k| width(&words[..k].join(" ")) <= 70.0 && width(&words[k..].join(" ")) <= 70.0);
                if !fits {
                    cut.push(format!("{} {id}: {label}", lang.code()));
                }
            }
        }
    });
    assert!(cut.is_empty(), "{cut:?}");
}
