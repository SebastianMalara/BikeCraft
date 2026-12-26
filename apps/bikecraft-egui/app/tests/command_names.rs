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

/// The five names before the rename, in `Lang::ALL` order.
const OLD_NAMES: [(&str, [&str; 6]); 5] = [
    ("topology", ["Topologie", "Topologies", "Topologien", "Topologías", "Topologies", "Topologias"]),
    ("special", ["Telai speciali", "Special frames", "Spezialrahmen", "Cuadros especiales", "Cadres spéciaux", "Quadros especiais"]),
    ("miters", ["Intestature", "Miters", "Ausklinkungen", "Entallados", "Grugeages", "Entalhes"]),
    (
        "miter_templates",
        ["Dime intestature", "Miter templates", "Ausklinkschablonen", "Plantillas de entallado", "Gabarits de grugeage", "Moldes de entalhe"],
    ),
    (
        "export_miter_pack",
        [
            "Dime intestature (PDF 1:1)",
            "Miter templates (PDF 1:1)",
            "Ausklinkschablonen (PDF 1:1)",
            "Plantillas de entallado (PDF 1:1)",
            "Gabarits de grugeage (PDF 1:1)",
            "Moldes de entalhe (PDF 1:1)",
        ],
    ),
];

#[test]
fn a_renamed_command_is_still_found_by_its_old_name() {
    let english = Lang::ALL.iter().position(|l| *l == Lang::En).unwrap();
    let mut lost = Vec::new();
    for (i, lang) in Lang::ALL.into_iter().enumerate() {
        for (id, old) in OLD_NAMES {
            for query in [old[i], old[english]] {
                let found = commands::search(query, lang, 20).iter().any(|h| matches!(h, commands::Hit::Command(c) if c.id == id));
                if !found {
                    lost.push(format!("{} {id}: {query}", lang.code()));
                }
            }
        }
    }
    assert!(lost.is_empty(), "{}:\n{}", lost.len(), lost.join("\n"));
}

#[test]
fn new_mount_and_route_words_find_their_panels() {
    for (lang, query, id) in [
        (Lang::De, "Halterung", "bottles"),
        (Lang::De, "Zugverlauf", "routing"),
        (Lang::Fr, "Parcours de câble", "routing"),
    ] {
        let found = commands::search(query, lang, 20).iter().any(|h| matches!(h, commands::Hit::Command(c) if c.id == id));
        assert!(found, "{} query {query:?} did not find {id}", lang.code());
    }
}
