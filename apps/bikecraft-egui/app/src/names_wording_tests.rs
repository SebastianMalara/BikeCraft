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

/// R14-02: a typed id keeps its place, and the word beside it says what the record is fitted with.
#[test]
fn a_typed_port_is_called_by_its_fitting() {
    for lang in LANGS {
        let mut app = app(lang);
        app.new_from_starter("metal_endurance_road_m");
        for fitting in ["vent", "drain", "grommet", "electronic"] {
            let document = json!({"cables":{"guides":[{"id":"custom-vent-name","kind":"port","fitting":fitting}]}});
            let shown = crate::forms::tubi::item_name(lang, &app.tubes(), &document, "cables.kind.port", "custom-vent-name");
            assert_eq!(shown, format!("{} · custom-vent-name", lang.t(&format!("features.type.{fitting}"))), "{}", lang.code());
        }
    }
}

/// R14-04: the 2 mm vent the app proposes can be moved to another tube as it is.
#[test]
fn a_two_millimetre_vent_moves_without_a_new_length() {
    for lang in LANGS {
        let mut app = app(lang);
        app.new_from_starter("metal_endurance_road_m");
        let vent = json!({"id":"vent-top-tube","kind":"port","fitting":"vent","tube":"top_tube","reference":"start",
            "distance_mm":90.0,"clock_deg":180.0,"length_mm":2.0,"width_mm":2.0,"channels":1,"stand_off_mm":0.0});
        let changes = json!({"document":app.doc().document,"changes":{"guides":[vent]}});
        let document = app.engine.operation("assembly.cables", changes).unwrap();
        app.commit(document, "vent", "");
        app.open_command("routing");
        app.form_select("item", "g:vent-top-tube".into());
        let at = app.form().unwrap().fields.iter().position(|f| f.key == "g.tube").unwrap();
        app.panel_mut().unwrap().draft[at] = "down_tube".into();
        app.apply_panel();
        assert_eq!(app.panel().and_then(|p| p.error.clone()), None, "{}", lang.code());
        let guide = &app.doc().document["cables"]["guides"][0];
        assert_eq!((guide["tube"].as_str(), guide["length_mm"].as_f64()), (Some("down_tube"), Some(2.0)), "{}", lang.code());
    }
}

/// R14-03: two vents on one tube do not read the same in the vents and Features tables.
#[test]
fn two_vents_on_one_tube_are_told_apart() {
    for lang in LANGS {
        let vent = |id: &str, end: &str| json!({"id":id,"kind":"port","fitting":"vent","tube":"top_tube","placement":{"reference":end}});
        let document = json!({"cables":{"guides":[vent("vent-top-tube","start"), vent("vent-down-tube","end")]}});
        let [a, b] = ["vent-top-tube", "vent-down-tube"].map(|id| crate::forms::record_names::part(lang, &document, id));
        assert!(a != b && !b.contains("vent-"), "{}: {a} / {b}", lang.code());
    }
}

/// R14-10: the Portuguese guide is feminine wherever it takes an article.
#[test]
fn the_portuguese_guide_is_feminine() {
    for text in [include_str!("../assets/i18n/shell-diagrams-tubes.json"), include_str!("../assets/i18n/shell-diagram-tubes-sc2.json")] {
        for wrong in ["um novo guia", "um guia", "do guia", "o guia escolhido"] {
            let line = text.lines().find(|l| l.trim_start().starts_with("\"pt\"") && l.contains(&format!("{wrong} ")));
            assert_eq!(line, None, "{wrong}");
        }
    }
}

/// F-R15-02: a size the engine cannot build says so in the reader's words,
/// by its name and with what to change.
#[test]
fn a_size_no_frame_fits_is_named_in_the_readers_words() {
    for lang in LANGS {
        let mut app = app(lang);
        app.new_from_starter("metal_endurance_road_m");
        let run = |p: Value| bikecraft_core::size_run::run(&p, app.engine.resources()).unwrap();
        // A seat tube 350 mm shorter for each size down, as typed in box C.
        let mut request = json!({"action":"preview","document":app.doc().document});
        let rules = run(request.clone())["rules"].take();
        request["rules"] = rules;
        request["rules"]["down"] = json!([0., 0., 350.]);
        let rows = run(request)["rows"].take();
        let failed = rows.as_array().unwrap().iter().find(|r| r["error"]["message"] == "Invalid frame specification");
        let failed = failed.unwrap_or_else(|| panic!("a size no frame fits: {rows}"));
        let said = crate::size_run::panel_diagram::row_sentence(lang, failed).unwrap();
        let label = failed["label"].as_str().unwrap();
        assert!(said.contains(label) && !said.contains("Invalid") && said != "?", "{}: {said}", lang.code());
        assert_eq!(said, lang.f("run.sizeRun.rowFrame", &[("size", label)]));
        // The same reason under a printed table is in the reader's words too.
        let reason = crate::export_job::reason(lang, "Invalid frame specification");
        assert!(!reason.contains("Invalid"), "{}: {reason}", lang.code());
    }
}

/// F-R15-03: a body's export file spells out the letters it cannot keep. The
/// drawing exports take their words from `officina::file_word`, tested there.
#[test]
fn a_body_file_keeps_every_letter() {
    assert_eq!(crate::forms::genera::body_file_name("Łódź Ærø ½", "step"), "Lodz-AEro-1-2.step");
}

/// F-R15-06: "Vented by" says what a typed id is, as the pickers do.
#[test]
fn a_typed_vent_has_its_kind_beside_it() {
    for lang in LANGS {
        let mut app = app(lang);
        app.new_from_starter("metal_endurance_road_m");
        let document = json!({"cables":{"guides":[{"id":"sfiato-mio","kind":"port","fitting":"vent","tube":"top_tube"}]}});
        let named = |id| crate::forms::record_names::vent(lang, &app.tubes(), &document, id);
        let pickers = crate::forms::tubi::item_name(lang, &app.tubes(), &document, "cables.kind.port", "sfiato-mio");
        assert_eq!(named("sfiato-mio"), pickers);
        assert_eq!(pickers, lang.f("cables.item", &[("kind", lang.t("features.type.vent")), ("id", "sfiato-mio")]));
        assert_eq!(named("bollo"), lang.f("cables.item", &[("kind", lang.t("features.type.mount")), ("id", "bollo")]));
    }
}

/// R13: what is built on a guide is told apart as the guide is.
#[test]
fn the_parts_of_two_vents_are_told_apart() {
    for lang in LANGS {
        let vent = |id: &str, end: &str| json!({"id":id,"kind":"port","fitting":"vent","tube":"top_tube","placement":{"reference":end}});
        let document = json!({"cables":{"guides":[vent("vent-top-tube","start"), vent("vent-down-tube","end")]}});
        for suffix in ["_base", "_1_clip", "_1_stop"] {
            let [a, b] = ["vent-top-tube", "vent-down-tube"].map(|id| crate::forms::record_names::part(lang, &document, &format!("{id}{suffix}")));
            assert!(a != b && !b.contains("vent-"), "{}{suffix}: {a} / {b}", lang.code());
        }
    }
}
