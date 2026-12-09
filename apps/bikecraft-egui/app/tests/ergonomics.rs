//! Ergonomic checks of the UI plan (§3.7) on the real app frame, headless:
//!
//! - at every window size and UI scale, with the tree and the parameter panel open,
//!   the free drawing area is at least 55 % of the work-area width, no panel covers
//!   the drawing sheet or the dragged dimension, and every panel stays in the window;
//! - panel preferences survive a save/load of the settings (per workspace and size class);
//! - with `BIKECRAFT_SHOTS=<dir>`, screenshots of Home and Progetto in light and dark at
//!   the U0 sizes and scales are written there (needs a GPU adapter).

use bikecraft_egui::app::{BikeCraftApp, Screen};
use bikecraft_egui::settings::{Settings, ThemeMode};
use bikecraft_ui_kit::panels::{self, SizeClass};
use egui::Vec2;
use egui_kittest::Harness;

type State = Option<BikeCraftApp>;

fn harness(size: Vec2, settings: Settings, render: bool) -> Harness<'static, State> {
    let builder = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12);
    let builder = if render { builder.wgpu() } else { builder };
    builder.build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
            app.ui(ui);
        },
        None,
    )
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..4 {
        h.step();
    }
}

fn open_project(h: &mut Harness<'static, State>, workspace: usize, panel: bool) {
    h.step();
    let app = h.state_mut().as_mut().expect("app");
    app.screen = Screen::Work;
    app.workspace = workspace;
    if panel {
        app.open_command("primary");
    } else {
        app.close_panel();
    }
    settle(h);
}

const SIZES: &[(f32, f32)] = &[
    (1024.0, 768.0),
    (1280.0, 800.0),
    (1366.0, 768.0),
    (1366.0, 1024.0),
    (1440.0, 900.0),
    (1650.0, 962.0),
    (1920.0, 1080.0),
    (2560.0, 1440.0),
];

fn check_frame(app: &BikeCraftApp, label: &str) -> f32 {
    let p = &app.probe;
    let layout = p.layout.unwrap_or_else(|| panic!("{label}: no layout"));
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, p.screen_size);
    let share = layout.free_share();
    assert!(share >= panels::MIN_FREE_SHARE - 1e-4, "{label}: free share {share:.3}");
    let sheet = p.sheet.unwrap_or_else(|| panic!("{label}: no sheet"));
    assert!(sheet.width() > 100.0 && sheet.height() > 60.0, "{label}: sheet too small {sheet:?}");
    for panel in layout.panels() {
        assert!(screen.contains_rect(panel), "{label}: panel {panel:?} outside window {screen:?}");
        assert!(layout.work.contains_rect(panel), "{label}: panel {panel:?} outside work area");
        assert!(!panel.intersects(sheet), "{label}: panel {panel:?} covers the drawing {sheet:?}");
        if let Some(pill) = p.pill {
            assert!(!panel.intersects(pill), "{label}: panel covers the edited dimension");
        }
        if let Some(bar) = p.view_bar {
            assert!(!panel.intersects(bar), "{label}: panel covers the view bar");
        }
    }
    if let Some(pill) = p.pill {
        assert!(sheet.expand(1.0).contains_rect(pill), "{label}: dimension pill {pill:?} off the sheet {sheet:?}");
    }
    share
}

#[test]
fn panels_never_cover_the_drawing() {
    let mut report = Vec::new();
    for &(w, h) in SIZES {
        for scale in [1.0, 1.25, 1.5] {
            for workspace in [0, 1, 2] {
                let settings = Settings { ui_scale: scale, theme: ThemeMode::Light, ..Settings::default() };
                let mut hs = harness(Vec2::new(w, h), settings, false);
                open_project(&mut hs, workspace, workspace == 0);
                let app = hs.state().as_ref().unwrap();
                let label = format!("{w}x{h} @{scale} ws{workspace}");
                let share = check_frame(app, &label);
                let l = app.probe.layout.unwrap();
                report.push(format!(
                    "{label}: work {:.0} pt, free {:.0}% tree {:?} params {:?}{}{}",
                    l.work.width(),
                    share * 100.0,
                    l.tree_mode,
                    l.params_mode,
                    if l.narrowed { " narrowed" } else { "" },
                    if l.forced_rail { " forced-rail" } else { "" },
                ));
            }
        }
    }
    if let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(format!("{dir}/overlap-report.txt"), report.join("\n") + "\n");
    }
}

#[test]
fn panel_preferences_are_remembered_per_workspace_and_size() {
    let mut hs = harness(Vec2::new(1920.0, 1080.0), Settings::default(), false);
    open_project(&mut hs, 0, true);
    {
        let app = hs.state_mut().as_mut().unwrap();
        assert_eq!(app.class, SizeClass::Wide);
        let mut p = app.prefs();
        p.params_width = 340.0;
        p.params_edge = panels::Edge::Left;
        app.set_prefs(p);
    }
    settle(&mut hs);
    let app = hs.state().as_ref().unwrap();
    let l = app.probe.layout.unwrap();
    assert_eq!(l.params.unwrap().width(), 340.0);
    assert!(l.params.unwrap().left() < l.free.left(), "params docked left");
    check_frame(app, "after re-dock");
    // Saved and loaded like eframe does.
    let json = serde_json::to_string(&app.settings).unwrap();
    let back: Settings = serde_json::from_str(&json).unwrap();
    assert_eq!(back.layout.get("progetto", SizeClass::Wide).params_width, 340.0);
    assert_eq!(back.layout.get("progetto", SizeClass::Regular).params_width, panels::PARAMS.default);
    assert_eq!(back.layout.get("disegno", SizeClass::Wide).params_width, panels::PARAMS.default);

    // A smaller window uses its own (default) layout; growing back restores the remembered one.
    hs.set_size(Vec2::new(1366.0, 768.0));
    settle(&mut hs);
    let app = hs.state().as_ref().unwrap();
    assert_eq!(app.class, SizeClass::Regular);
    assert_eq!(app.probe.layout.unwrap().params.unwrap().width(), panels::PARAMS.default);
    check_frame(app, "after resize");
    hs.set_size(Vec2::new(1920.0, 1080.0));
    settle(&mut hs);
    assert_eq!(hs.state().as_ref().unwrap().probe.layout.unwrap().params.unwrap().width(), 340.0);
}

#[test]
fn one_parameter_panel_at_a_time_and_pending_changes_ask() {
    let mut hs = harness(Vec2::new(1650.0, 962.0), Settings::default(), false);
    open_project(&mut hs, 0, true);
    let app = hs.state_mut().as_mut().unwrap();
    app.open_command("rear");
    assert_eq!(app.panel.as_ref().unwrap().cmd, "rear", "replaces, no stacking");
    app.open_command("primary");
    // Type a new reach: switching now asks first.
    app.panel.as_mut().unwrap().draft[0] = "395".into();
    assert!(app.panel_pending());
    app.open_command("lock");
    assert_eq!(app.pending_cmd, Some("lock"));
    assert_eq!(app.panel.as_ref().unwrap().cmd, "primary");
    // Apply: the reach changes and an undo step is added.
    assert!(app.apply_panel());
    assert!((app.drawing.reach - 395.0).abs() < 0.01);
    assert_eq!(app.history.len(), 2);
    app.go_to(0);
    assert!((app.drawing.reach - 382.0).abs() < 0.01);
}

#[test]
fn screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut shots = Vec::new();
    for &(w, h) in &[(1366.0, 768.0), (1920.0, 1080.0), (2560.0, 1440.0), (1024.0, 768.0)] {
        for dark in [false, true] {
            let theme = if dark { ThemeMode::Dark } else { ThemeMode::Light };
            let name = if dark { "dark" } else { "light" };
            // Home
            let mut hs = harness(Vec2::new(w, h), Settings { theme, ..Settings::default() }, true);
            settle(&mut hs);
            shots.push((format!("{dir}/home-{w}x{h}-{name}.png"), hs.render().expect("render")));
            // Progetto with the tree and the parameter panel
            open_project(&mut hs, 0, true);
            shots.push((format!("{dir}/progetto-{w}x{h}-{name}.png"), hs.render().expect("render")));
        }
    }
    for scale in [1.25, 1.5] {
        for dark in [false, true] {
            let theme = if dark { ThemeMode::Dark } else { ThemeMode::Light };
            let mut hs = harness(Vec2::new(1366.0, 768.0), Settings { theme, ui_scale: scale, ..Settings::default() }, true);
            open_project(&mut hs, 0, true);
            let name = if dark { "dark" } else { "light" };
            shots.push((format!("{dir}/progetto-1366x768-scale{}-{name}.png", (scale * 100.0) as u32), hs.render().expect("render")));
        }
    }
    // Disegno, 3D, Settings and the open bottom bar at 1650x962.
    for (ws, label) in [(1, "disegno"), (2, "3d")] {
        let mut hs = harness(Vec2::new(1650.0, 962.0), Settings::default(), true);
        open_project(&mut hs, ws, false);
        shots.push((format!("{dir}/{label}-1650x962-light.png"), hs.render().expect("render")));
    }
    let mut hs = harness(Vec2::new(1650.0, 962.0), Settings { theme: ThemeMode::Dark, bottom_open: true, ..Settings::default() }, true);
    open_project(&mut hs, 0, true);
    shots.push((format!("{dir}/progetto-1650x962-bottom-open-dark.png"), hs.render().expect("render")));
    let mut hs = harness(Vec2::new(1650.0, 962.0), Settings::default(), true);
    open_project(&mut hs, 0, false);
    hs.state_mut().as_mut().unwrap().settings_open = true;
    hs.state_mut().as_mut().unwrap().settings_page = bikecraft_egui::settings::Page::Appearance;
    settle(&mut hs);
    shots.push((format!("{dir}/settings-1650x962-light.png"), hs.render().expect("render")));
    for (path, img) in shots {
        img.save(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    }
}
