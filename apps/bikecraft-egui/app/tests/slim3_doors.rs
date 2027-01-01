//! Regression tests for the dt3-slim3 deferred doors (Round 2 fixes).
//! On native the deferred module is always ready, so the retry wiring itself
//! cannot be exercised here; these tests pin the structure that makes it
//! possible: the panel-specific i18n keys exist (they did not on 7d8f76d93),
//! the startup tree hook returns the Sheets group, and the view commands
//! build their window form from startup.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::forms;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::Settings;

fn app() -> BikeCraftApp {
    BikeCraftApp::new(&egui::Context::default(), Settings::default(), false)
}

/// The panel-specific loading/failure words exist in all six languages.
/// Red on 7d8f76d93 (keys did not exist; i18n panics); green after Round 2.
#[test]
fn panel_specific_loading_words_exist() {
    for lang in Lang::ALL {
        for key in [
            "tavola.loading", "tavola.loadFailed",
            "ispezione.loading", "ispezione.loadFailed",
        ] {
            let text = lang.t(key);
            assert_ne!(text, key, "{key} missing for {:?}", lang);
            assert!(!text.is_empty(), "{key} empty for {:?}", lang);
        }
    }
}

/// The sheet/inspection doors use their own words, not the workshop's.
/// Red on 7d8f76d93 (keys did not exist); green after Round 2.
#[test]
fn panel_words_differ_from_workshop() {
    for lang in Lang::ALL {
        assert_ne!(lang.t("tavola.loading"), lang.t("officina.loading"), "{:?}", lang);
        assert_ne!(lang.t("ispezione.loading"), lang.t("officina.loading"), "{:?}", lang);
    }
}

/// The startup tree hook returns the Sheets group with its rows.
#[test]
fn sheets_group_tree_has_rows() {
    let mut app = app();
    app.open_sample();
    let groups = forms::output_tree_groups(&app, bikecraft_egui::commands::Env::Disegno);
    let sheets = groups.iter().find(|g| g.icon == "bc-drawing-sheet");
    assert!(sheets.is_some(), "no Sheets group in Disegno tree");
    let sheets = sheets.unwrap();
    assert!(sheets.rows.len() >= 5, "Sheets group has {} rows, expected at least 5", sheets.rows.len());
    let cmds: Vec<&str> = sheets.rows.iter().map(|r| r.cmd).collect();
    assert!(cmds.contains(&"paper"), "Paper row missing: {cmds:?}");
    assert!(cmds.contains(&"multi_sheet"), "Multi-sheet row missing: {cmds:?}");
    assert!(cmds.contains(&"title_block"), "Title Block row missing: {cmds:?}");
}

/// The view command build returns the tiny canvas window form.
#[test]
fn view_command_builds_window_form() {
    let mut app = app();
    app.open_sample();
    for cmd in ["view_side", "view_chainstay", "view_seatstay", "view_cockpit", "separate_window"] {
        let panel = forms::panel(cmd).unwrap_or_else(|| panic!("{cmd} has no panel"));
        let ctx = forms::Ctx {
            lang: Lang::En,
            units: app.settings.units,
            app: &app,
            sel: &Default::default(),
        };
        let form = (panel.build)(&ctx);
        assert!(form.window, "{cmd} build did not return a window form");
    }
}
