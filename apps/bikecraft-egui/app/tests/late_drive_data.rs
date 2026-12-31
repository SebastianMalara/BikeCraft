//! The web app fetches `drive_config_v1.json` only with its late module
//! (`bikecraft_core::drive_config::data`): nothing before a panel may ask for it, and a
//! configured project is loaded, drawn, saved, exported and undone without it.
//! One test in a binary of its own, so the count of asks is all its own.

use bikecraft_core::drive_config::{reads, Front, Line, Rear};
use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::forms::esporta;
use bikecraft_egui::settings::Settings;
use egui::Vec2;
use egui_kittest::Harness;

const GRAVEL: &str = include_str!("../../../../examples/gravel-drivetrain.json");
type State = Option<BikeCraftApp>;

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn export(app: &mut BikeCraftApp) {
    for (cmd, key) in [("export_svg", "download_svg"), ("export_dxf", "download_dxf")] {
        app.open_command(cmd);
        esporta::encode(app, key).unwrap();
    }
    app.close_panel();
}

/// Loads `text`, draws it, saves it, reads the saved file back and exports it.
fn round(h: &mut Harness<'static, State>, text: &str, from: usize, what: &str) -> String {
    let asked = |step: &str| assert_eq!(reads(), from, "{what}: {step} asked for the drivetrain data");
    assert!(app(h).load(serde_json::from_str(text).unwrap(), None, "opened", true));
    asked("load and solve");
    h.run_steps(4);
    asked("the first drawing and the sidebar");
    let saved = bikecraft_host::project::save(&app(h).doc().document);
    let saved = String::from_utf8(saved).unwrap();
    asked("save");
    assert!(app(h).load(serde_json::from_str(&saved).unwrap(), None, "opened", true));
    h.run_steps(4);
    asked("the check of a saved file");
    export(app(h));
    asked("export");
    for cmd in ["project_checks", "drive_compat"] {
        app(h).open_command(cmd);
        h.run_steps(4);
        asked(cmd);
    }
    // A frame bag's own outline, applied.
    app(h).open_command("bags");
    h.run_steps(2);
    if app(h).form().unwrap().field("add").is_some() {
        app(h).form_action("add");
    }
    app(h).form_select("outline_editor", "custom".into());
    h.run_steps(2);
    // Move one point, so there is a change to apply.
    let at = app(h).form().unwrap().fields.iter().position(|f| f.key == "vertex_0_0").unwrap_or_else(|| panic!("{what}: no outline"));
    let point: f64 = app(h).panel().unwrap().draft[at].replace(',', ".").parse().unwrap();
    app(h).panel_mut().unwrap().draft[at] = format!("{}", point + 1.0);
    let steps = app(h).doc().history.steps().len();
    assert!(app(h).apply_panel(), "{what}: {:?}", app(h).panel().unwrap().error);
    assert_eq!(app(h).doc().history.steps().len(), steps + 1, "{what}: the outline was not applied");
    asked("the frame bag's outline");
    app(h).close_panel();
    saved
}

#[test]
fn nothing_before_a_panel_reads_the_drivetrain_data() {
    let mut h = Harness::builder().with_size(Vec2::new(1440.0, 900.0)).with_pixels_per_point(1.0).build_ui_state(
        |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings::default(), false)).ui(ui),
        None,
    );
    h.run_steps(4);
    assert_eq!(reads(), 0, "home asked for the drivetrain data");
    let new = app(&mut h).engine.new_project("road", "it").unwrap();
    assert_eq!(reads(), 0, "new project asked for the drivetrain data");
    round(&mut h, &new.to_string(), 0, "a new project");
    round(&mut h, GRAVEL, 0, "a saved project with a drivetrain");

    // The configurator does ask: the count sees it.
    app(&mut h).open_command("drive_wizard");
    let config = app(&mut h).panel_mut().and_then(|p| p.drive.as_deref_mut()).expect("configurator open");
    config.set_line(Line::Chain);
    config.set_front(Front::Rings);
    config.set_rear(Rear::Cassette);
    config.set_speeds(12);
    h.run_steps(4);
    let steps = app(&mut h).doc().history.steps().len();
    assert!(app(&mut h).apply_drive(), "{:?}", app(&mut h).panel().and_then(|p| p.drive.as_ref()).and_then(|d| d.error.clone()));
    assert_eq!(app(&mut h).doc().history.steps().len(), steps + 1);
    assert!(reads() > 0);
    h.run_steps(4);

    // What it saved is opened, drawn, checked and exported without it.
    let configured = String::from_utf8(bikecraft_host::project::save(&app(&mut h).doc().document)).unwrap();
    let asked = reads();
    app(&mut h).go_to(steps - 1);
    h.run_steps(4);
    app(&mut h).go_to(steps);
    h.run_steps(4);
    assert_eq!(reads(), asked, "undo after a configuration asked for the drivetrain data");
    round(&mut h, &configured, asked, "a saved configuration");
}
