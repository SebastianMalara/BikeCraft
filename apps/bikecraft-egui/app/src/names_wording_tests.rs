//! Labels round 11: one name per record, words for every withheld reason, and
//! one pair of side words, in all six languages.
use serde_json::{json, Value};

use crate::app::BikeCraftApp;
use crate::i18n::Lang;
use crate::settings::Settings;

const LANGS: [Lang; 6] = [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt];

fn app(lang: Lang) -> BikeCraftApp {
    BikeCraftApp::new(&egui::Context::default(), Settings { lang, ..Settings::default() }, false)
}

fn route(lang: Lang, document: &Value, id: &str) -> String {
    crate::forms::record_names::titled(lang, document, "cables.route.title", crate::forms::record_names::Of::Route, id)
}

/// R13-01: the picker's line starts with the name the tree and the sheets use.
#[test]
fn a_route_has_one_name_and_its_purpose_beside_it() {
    for lang in LANGS {
        let mut app = app(lang);
        app.new_from_starter("metal_endurance_road_m");
        let document = json!({});
        let shown = crate::forms::tubi::item_name(lang, &app.tubes(), &document, "cables.purpose.other", "percorso-1");
        assert_eq!(shown, format!("{} · {}", route(lang, &document, "percorso-1"), lang.t("cables.purpose.other")));
    }
}

/// R13-02: every refusal that names a record opens with the record's own name.
#[test]
fn every_refusal_names_the_record_as_the_picker_does() {
    for lang in LANGS {
        let mut app = app(lang);
        app.new_from_starter("metal_endurance_road_m");
        let document = json!({"cables":{"guides":[{"id":"guida-5","kind":"stop"}]}});
        let stop = crate::forms::record_names::guide(lang, &app.tubes(), &document, "guida-5");
        let route = route(lang, &document, "percorso-1");
        let mount = crate::forms::record_names::record(lang, &document, crate::forms::record_names::Of::Mount, "attacco-2");
        for (message, name) in [
            ("Cable guide guida-5 exceeds the usable tube length.", &stop),
            ("Cable guide guida-5 requires a modeled rear triangle.", &stop),
            ("Cable route percorso-1 references a missing guide or channel.", &route),
            ("Cable route percorso-1 is wider than its guide channel.", &route),
            ("Cable route percorso-1 has coincident consecutive waypoints.", &route),
            ("Cable route percorso-1 requires distinct one-based indices of free waypoints.", &route),
            ("Accessory attacco-2 exceeds the usable tube length.", &mount),
        ] {
            let said = crate::forms::tubi::cable_error(&app, &document, message);
            assert!(said.starts_with(name.as_str()), "{}: {said}", lang.code());
        }
        for kind in ["cage_boss_count", "cage_boss_misalignment"] {
            let finding = json!({"kind": kind, "subject": "attacco-2"});
            let said = crate::bottom::finding_text(lang, crate::settings::Units::Millimetres, &finding);
            assert!(said.starts_with(mount.as_str()), "{}: {said}", lang.code());
        }
        let said = crate::forms::tubi::cable_error(&app, &document, "Joint seat_top is 120 mm from the down_tube centreline.");
        assert!(!said.contains("seat_top") && !said.contains("down_tube"), "{}: {said}", lang.code());
    }
}

/// R13-07: every sentence that can be a withheld reason has words.
#[test]
fn every_withheld_reason_has_words() {
    for lang in LANGS {
        for sentence in crate::export_job::REASONS {
            assert!(lang.find(&format!("diagram.reason.{sentence}")).is_some(), "{}: {sentence}", lang.code());
        }
        for message in [
            "Tube stock is too short for the curved cut",
            "down_tube: overlapping end cuts",
            "Attachment overlaps the fitted end of down_tube",
            "Il font PDF non contiene il carattere U+4E2D. Modifica il testo o esporta la tavola SVG.",
        ] {
            let said = crate::export_job::reason(lang, message);
            assert!(!said.contains("down_tube"), "{}: {said}", lang.code());
            // Italian and English sources may already read in their own language.
            if !matches!(lang, Lang::It | Lang::En) {
                assert_ne!(said, message, "{}", lang.code());
            }
        }
    }
}

/// Point 8: a side is right or left; "drive side" words stay only on drivetrain drawings.
#[test]
fn sides_are_right_and_left() {
    const DRIVETRAIN: [&str; 3] = ["plan.drive", "plan.left", "drive.chainlineHelp"];
    const WORDS: [&str; 6] = ["lato trasmissione", "drive side", "antriebsseite", "lado transmisión", "côté transmission", "lado da transmissão"];
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/i18n");
    let codes = ["it", "en", "de", "es", "fr", "pt"];
    let mut left = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let table: serde_json::Map<String, Value> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        for (key, value) in table {
            if DRIVETRAIN.contains(&key.as_str()) || key.contains("chainline") {
                continue;
            }
            let texts: Vec<(&str, &str)> = match value.as_str() {
                Some(text) => vec![(file.split('.').nth(1).unwrap_or(""), text)],
                None => codes.iter().filter_map(|c| value[*c].as_str().map(|t| (*c, t))).collect(),
            };
            for (code, text) in texts {
                let lower = text.to_lowercase();
                if WORDS.iter().any(|w| lower.contains(w)) {
                    left.push(format!("{file} {key} {code}: {text}"));
                }
            }
        }
    }
    left.sort();
    assert!(left.is_empty(), "{}", left.join("\n"));
}
