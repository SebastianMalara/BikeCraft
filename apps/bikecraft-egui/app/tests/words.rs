//! What people read is a word in their language, never an id.

use bikecraft_egui::app::import_label;
use bikecraft_egui::forms::features::{JOINTS, joint_label};
use bikecraft_egui::forms::modello::body_label;
use bikecraft_egui::i18n::Lang;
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

#[test]
fn a_long_cassette_is_shown_as_its_range() {
    assert_eq!(short_value("11 / 13 / 15 / 17 / 19 / 22 / 25 / 30 / 36"), "11–36 (9)");
    for value in ["15 / 17 / 19", "175 mm", "a / b / c / d", ""] {
        assert_eq!(short_value(value), value);
    }
}
