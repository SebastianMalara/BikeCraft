//! What people read is a word in their language, never an id.

use bikecraft_egui::app::{BikeCraftApp, family_label, import_label};
use bikecraft_egui::engine::{Engine, catalog_records};
use bikecraft_egui::forms::features::{JOINTS, joint_label};
use bikecraft_egui::forms::modello::body_label;
use bikecraft_egui::forms::trasmissione::configurator::mount_label;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::Settings;
use bikecraft_egui::tree::short_value;

/// An id shown as it is, or with its underscores turned into spaces.
fn is_raw(label: &str, id: &str) -> bool {
    label == id || label == id.replace(['_', '-'], " ")
}

#[test]
fn every_fitting_joint_has_a_name() {
    for lang in Lang::ALL {
        for id in JOINTS {
            let label = joint_label(lang, id);
            assert!(!is_raw(&label, id) && !label.contains('_'), "{} {id}: {label}", lang.code());
        }
    }
}

#[test]
fn the_bridges_have_a_name() {
    for lang in Lang::ALL {
        for id in ["rear_chain_bridge", "rear_seat_bridge"] {
            let label = body_label(lang, id);
            // English is the id in words; the others must not be.
            assert!(lang == Lang::En || !label.eq_ignore_ascii_case(&id.replace('_', " ")), "{} {id}: {label}", lang.code());
        }
    }
    assert_eq!(body_label(Lang::It, "rear_chain_bridge"), "Ponticello foderi bassi");
    assert_eq!(body_label(Lang::En, "rear_seat_bridge"), "Seatstay bridge");
}

#[test]
fn import_preview_rows_name_the_seat_and_front_fields() {
    for lang in Lang::ALL {
        for field in [
            "stem_bar_clamp_diameter_mm",
            "upper_headset_stack_mm",
            "stem_angle_deg",
            "stem_length_mm",
            "spacer_stack_mm",
            "crank_length_mm",
            "exposed_length_mm",
            "saddle_fore_aft_mm",
            "saddle_tilt_deg",
            "hand_offset_x_mm",
            "hand_offset_z_mm",
        ] {
            let label = import_label(lang, field);
            assert!(!label.contains('_') && !label.contains("(mm)") && !label.contains("(°)"), "{} {field}: {label}", lang.code());
        }
    }
}

/// Every body of every starter's 3D plan, and the generated ids a starter has none of.
fn body_ids() -> Vec<String> {
    let engine = Engine::new().unwrap();
    let presets = bikecraft_core::projects::presets(engine.resources()).unwrap();
    let mut ids: Vec<String> = [
        "envelope_attacco-1",
        "envelope_attacco-1_bottle",
        "feature_attacco-2_boss_3",
        "feature_attacco-1_adapter",
        "fillet_top_head",
        "fillet_down_bb_seat",
        "extra_longherone-left",
        "extra_longherone-drive",
        "extra_tube_aggiuntivo_1",
        "Drive_yoke_ENVELOPE_ONLY",
        "rear_kickstand_plate",
    ]
    .map(str::to_owned)
    .to_vec();
    for preset in presets.as_array().unwrap() {
        let document = engine.new_project(preset["id"].as_str().unwrap(), "en").unwrap();
        let plan = bikecraft_core::cad::plan(&document, bikecraft_core::cad::Space::Frame, engine.resources()).unwrap();
        let plan = serde_json::to_value(plan).unwrap();
        let bodies = plan["bodies"].as_array().unwrap();
        ids.extend(bodies.iter().map(|b| b["name"].as_str().or_else(|| b["id"].as_str()).unwrap().to_owned()));
    }
    ids.sort();
    ids.dedup();
    ids
}

#[test]
fn no_3d_body_is_named_by_its_id() {
    let mut raw = Vec::new();
    for id in body_ids() {
        for lang in Lang::ALL {
            let label = body_label(lang, &id);
            let english = lang == Lang::En && !id.starts_with("envelope_") && !id.starts_with("feature_") && !id.starts_with("extra_");
            if label.contains('_')
                || label.contains("ENVELOPE")
                || (lang != Lang::It && label.to_lowercase().contains("attacco"))
                || (!english && label.eq_ignore_ascii_case(&id.replace(['_', '-'], " ")))
            {
                raw.push(format!("{} {id}: {label}", lang.code()));
            }
        }
    }
    assert!(raw.is_empty(), "{}:\n{}", raw.len(), raw.join("\n"));
}

#[test]
fn the_size_run_names_its_families_in_the_readers_language() {
    let engine = Engine::new().unwrap();
    let presets = bikecraft_core::projects::presets(engine.resources()).unwrap();
    let mut families = 0;
    for preset in presets.as_array().unwrap().iter().filter(|p| p["size"] == "M") {
        let Some(family) = preset["archetype"].as_str() else { continue };
        let library = preset["label"].as_str().unwrap().trim_end_matches(" M");
        let german = family_label(Lang::De, family, library);
        assert!(german != library && !german.ends_with(' ') && !german.contains('{'), "{family}: {german}");
        families += 1;
    }
    assert_eq!(families, 6);
}

#[test]
fn no_belt_mount_is_named_by_its_id() {
    // The engine reads the catalogue.
    let _engine = Engine::new().unwrap();
    let mounts: std::collections::BTreeSet<&str> = catalog_records()
        .components
        .iter()
        .filter(|r| r["kind"] == "belt_sprocket")
        .filter_map(|r| r["interfaces"]["mount"].as_str())
        .collect();
    assert!(!mounts.is_empty());
    for lang in Lang::ALL {
        for mount in &mounts {
            let label = mount_label(lang, mount);
            // "enviolo" is the maker's own spelling.
            assert!((!is_raw(&label, mount) || *mount == "enviolo") && !label.contains('_'), "{} {mount}: {label}", lang.code());
        }
    }
}

#[test]
fn a_long_cassette_is_shown_as_its_range() {
    assert_eq!(short_value("11 / 13 / 15 / 17 / 19 / 22 / 25 / 30 / 36"), "11–36 (9)");
    for value in ["15 / 17 / 19", "175 mm", "a / b / c / d", ""] {
        assert_eq!(short_value(value), value);
    }
}

fn gravel(lang: Lang) -> BikeCraftApp {
    let settings = Settings { lang, ..Settings::default() };
    let mut app = BikeCraftApp::new(&egui::Context::default(), settings, false);
    let document = include_str!("../../../../examples/gravel-mass.json");
    assert!(app.load(serde_json::from_str(document).unwrap(), None, "opened", true));
    app
}

fn set(app: &mut BikeCraftApp, field: &str, text: &str) {
    let i = app.form().unwrap().fields.iter().position(|f| f.key == field).unwrap_or_else(|| panic!("missing {field}"));
    app.panel_mut().unwrap().draft[i] = text.into();
}

#[test]
fn a_check_that_cannot_run_says_why_in_the_readers_language() {
    for lang in Lang::ALL {
        let mut app = gravel(lang);
        app.open_command("fork_travel");
        app.form_action("run");
        let error = app.panel().unwrap().error.clone().unwrap();
        assert!(lang.has("verifiche.needTelescopicFork") && error == lang.t("verifiche.needTelescopicFork"), "{}: {error}", lang.code());

        app.close_panel();
        app.open_command("steering");
        app.form_select("analysis", "mounted".into());
        set(&mut app, "left:lever", "true");
        app.form_action("pose");
        let error = app.panel().unwrap().error.clone().unwrap();
        let asked = lang.f("refusal.empty", &[("field", "")]);
        assert!(error.ends_with(&asked), "{}: {error}", lang.code());
    }
}

#[test]
fn a_project_file_the_app_cannot_read_is_refused_in_words() {
    for lang in Lang::ALL {
        let app = gravel(lang);
        let error = bikecraft_host::HostError::new("validation_error", "unknown field `wheelbaze`, expected one of `reach`, `stack`");
        let said = app.host_error(&error);
        assert!(said.contains("wheelbaze") && !said.contains("expected one of"), "{}: {said}", lang.code());
    }
}
