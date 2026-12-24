//! Ergonomic checks of the UI plan (§3.7) on the real app frame, headless:
//!
//! - at every window size and UI scale, with the tree and the parameter panel open,
//!   the free drawing area is at least 55 % of the work-area width, no panel covers
//!   the drawing sheet or a standard reading, readings stay clear of the drag handles
//!   and of each other, and every panel stays in the window;
//! - panel preferences survive a save/load of the settings (per workspace and size class);
//! - panels move by their header, snap to their edge, resize by their inner edge and
//!   stay on screen after a window resize; windows move and resize the same way;
//! - with `BIKECRAFT_SHOTS=<dir>`, screenshots of Home and Progetto in light and dark at
//!   the plan's six sizes and at 125 % and 150 % are written there (needs a GPU adapter).

use bikecraft_egui::app::{BikeCraftApp, Screen};
use bikecraft_egui::engine::Engine;
use bikecraft_egui::settings::{Settings, ThemeMode};
use bikecraft_ui_kit::panels::{self, SizeClass};
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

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
    if !app.has_doc() {
        app.open_sample();
    }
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

/// Standard readings that must find room after Fit view at every size and scale
/// (of 16; Studio leaves out what has no room, and so does the app).
const MIN_READINGS: usize = 12;

/// The §3.7 checks on one frame. `fitted`: the view was fitted with the current
/// panels (a new project or Fit view), so no panel may cover the frame either.
fn check_frame(app: &BikeCraftApp, label: &str, fitted: bool) -> f32 {
    let p = &app.probe;
    let layout = p.layout.unwrap_or_else(|| panic!("{label}: no layout"));
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, p.screen_size);
    // Rule 0: the canvas fills the work area edge to edge.
    let canvas = p.canvas.unwrap_or_else(|| panic!("{label}: no canvas"));
    assert!((canvas.width() - screen.width()).abs() < 0.5, "{label}: canvas {canvas:?} is not full width");
    assert!(canvas.contains_rect(layout.work), "{label}: panel area outside the canvas");
    let share = layout.free_share();
    assert!(share >= panels::MIN_FREE_SHARE - 1e-4, "{label}: uncovered share {share:.3}");
    let sheet = p.sheet.unwrap_or_else(|| panic!("{label}: no sheet"));
    assert!(sheet.width() > 100.0 && sheet.height() > 60.0, "{label}: sheet too small {sheet:?}");
    let all = layout.panels();
    for panel in &all {
        assert!(screen.contains_rect(*panel), "{label}: panel {panel:?} outside window {screen:?}");
        assert!(layout.work.contains_rect(*panel), "{label}: panel {panel:?} outside work area");
        if fitted {
            assert!(!panel.intersects(sheet), "{label}: after fitting, panel {panel:?} covers the drawing {sheet:?}");
        }
        // The readings are placed on the uncovered canvas: no panel ever covers one.
        for (id, r) in &p.readings {
            assert!(!panel.intersects(*r), "{label}: panel {panel:?} covers the reading {id} {r:?} (free {:?})", layout.free);
        }
    }
    for (i, (id, r)) in p.readings.iter().enumerate() {
        assert!(canvas.contains_rect(*r), "{label}: reading {id} {r:?} off the canvas {canvas:?}");
        if let Some(bar) = p.view_bar {
            assert!(!r.intersects(bar), "{label}: reading {id} under the view bar");
        }
        // U1 fix kept: no dimension covers a drag handle.
        for h in &p.handles {
            assert!(!r.intersects(*h), "{label}: reading {id} {r:?} covers the handle {h:?}");
        }
        for (other, q) in &p.readings[i + 1..] {
            assert!(!r.intersects(*q), "{label}: readings {id} and {other} overlap");
        }
    }
    share
}

#[test]
fn panels_float_over_a_full_canvas() {
    let mut report = Vec::new();
    let mut readings = Vec::new();
    for &(w, h) in SIZES {
        for scale in [1.0, 1.25, 1.5] {
            for workspace in [0, 1, 2] {
                let settings = Settings { ui_scale: scale, theme: ThemeMode::Light, ..Settings::default() };
                let mut hs = harness(Vec2::new(w, h), settings, false);
                open_project(&mut hs, workspace, workspace == 0);
                let app = hs.state().as_ref().unwrap();
                let label = format!("{w}x{h} @{scale} ws{workspace}");
                let share = check_frame(app, &label, true);
                let l = app.probe.layout.unwrap();
                if workspace == 0 {
                    // After Fit view the frame's readings have room on the uncovered canvas.
                    let placed = app.probe.readings.len();
                    assert!(placed >= MIN_READINGS, "{label}: only {placed} readings placed, {:?} without room", app.probe.unplaced);
                    readings.push(format!("{label}: {placed} placed, without room {:?}", app.probe.unplaced));
                }
                report.push(format!(
                    "{label}: work {:.0} pt, uncovered {:.0}% tree {:?} params {:?}{}{}",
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
        let _ = std::fs::write(format!("{dir}/readings-report.txt"), readings.join("\n") + "\n");
    }
}

/// The Telaio and Tubi panels (U2c) keep the same rules at every size: opening one
/// never covers a reading or leaves the window, whatever its height.
#[test]
fn every_form_panel_keeps_the_rules() {
    for &(w, h) in SIZES {
        for scale in [1.0, 1.5] {
            let settings = Settings { ui_scale: scale, theme: ThemeMode::Light, ..Settings::default() };
            let mut hs = harness(Vec2::new(w, h), settings, false);
            open_project(&mut hs, 0, false);
            for cmd in &bikecraft_egui::forms::commands() {
                hs.state_mut().as_mut().unwrap().open_command(cmd);
                settle(&mut hs);
                let app = hs.state().as_ref().unwrap();
                assert_eq!(app.panel().map(|p| p.cmd), Some(*cmd));
                check_frame(app, &format!("{w}x{h} @{scale} {cmd}"), false);
            }
        }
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
    let legacy: panels::PanelPrefs = serde_json::from_str(r#"{"params_edge":"Left"}"#).unwrap();
    assert_eq!(legacy.tree_edge(), panels::Edge::Right);
    assert!(l.params.unwrap().left() < l.free.left(), "params docked left");
    check_frame(app, "after re-dock", false);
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
    check_frame(app, "after resize", false);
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
    assert_eq!(app.panel().unwrap().cmd, "rear", "replaces, no stacking");
    app.open_command("primary");
    // Type a new reach: switching now asks first.
    app.panel_mut().unwrap().draft[0] = "395".into();
    assert!(app.panel_pending());
    app.open_command("lock");
    assert_eq!(app.pending_cmd, Some("lock"));
    assert_eq!(app.panel().unwrap().cmd, "primary");
    // Apply: the (ground) reach changes and an undo step is added.
    let before = Engine::shown_value(&app.doc().drawing, "reach").unwrap();
    assert!(app.apply_panel());
    assert!((Engine::shown_value(&app.doc().drawing, "reach").unwrap() - 395.0).abs() < 0.01);
    assert_eq!(app.doc().history.steps().len(), 2);
    app.go_to(0);
    assert!((Engine::shown_value(&app.doc().drawing, "reach").unwrap() - before).abs() < 1e-9);
}

/// Opening, closing, widening and collapsing panels or opening the bottom tables never
/// moves the drawing; only Fit view does, into the uncovered area (§3.7 rule 2).
#[test]
fn panels_never_move_the_view() {
    let mut hs = harness(Vec2::new(1650.0, 962.0), Settings::default(), false);
    open_project(&mut hs, 0, true);
    let start = hs.state().as_ref().unwrap().probe.sheet.unwrap();
    let same = |hs: &Harness<'static, State>, what: &str| {
        let now = hs.state().as_ref().unwrap().probe.sheet.unwrap();
        assert_eq!(now, start, "{what} moved the view");
    };
    hs.state_mut().as_mut().unwrap().close_panel();
    settle(&mut hs);
    same(&hs, "closing the panel");
    {
        let app = hs.state_mut().as_mut().unwrap();
        app.open_command("primary");
        let mut p = app.prefs();
        p.params_width = panels::PARAMS.max;
        p.tree_width = panels::TREE.max;
        app.set_prefs(p);
    }
    settle(&mut hs);
    same(&hs, "widening both panels to their maximum");
    let l = hs.state().as_ref().unwrap().probe.layout.unwrap();
    assert_eq!(l.params.unwrap().width(), panels::PARAMS.max);
    assert_eq!(l.tree.unwrap().width(), panels::TREE.max);
    {
        let app = hs.state_mut().as_mut().unwrap();
        let mut p = app.prefs();
        p.tree_collapsed = true;
        p.params_edge = panels::Edge::Left;
        app.set_prefs(p);
        app.settings.bottom_open = true;
    }
    settle(&mut hs);
    same(&hs, "collapsing the tree, re-docking the panel and opening the tables");
    // Fit view: the frame moves into the uncovered area.
    let ctx = hs.ctx.clone();
    hs.state_mut().as_mut().unwrap().run(bikecraft_egui::io::Action::FitView, &ctx);
    settle(&mut hs);
    let app = hs.state().as_ref().unwrap();
    assert_ne!(app.probe.sheet.unwrap(), start, "Fit view refits");
    check_frame(app, "after Fit view", true);
}

/// Every label reference in the accessibility tree points at a real node, in every
/// workspace with its panel open (a dangling `labelled_by` crashed macOS VoiceOver
/// and accessibility clients inside accesskit).
#[test]
fn accessibility_tree_labels_resolve() {
    for ws in 0..3 {
        let mut hs = harness(Vec2::new(1650.0, 962.0), Settings::default(), false);
        open_project(&mut hs, ws, ws == 0);
        // Computing every node's label walks each `labelled_by` reference.
        let labelled = hs.query_all_by(|n| n.label().is_some_and(|l| !l.is_empty())).count();
        assert!(labelled > 10, "workspace {ws}: {labelled} labelled nodes");
    }
    let mut hs = harness(Vec2::new(1650.0, 962.0), Settings::default(), false);
    open_project(&mut hs, 0, true);
    assert!(hs.query_by_label("Reach").is_some(), "the reach field is named by its label");
}

#[test]
fn screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut shots = Vec::new();
    // The plan's six sizes (§3.7): four native, two tablet (Online).
    for &(w, h) in &[(1280.0, 800.0), (1440.0, 900.0), (1650.0, 962.0), (1920.0, 1080.0), (1024.0, 768.0), (1366.0, 1024.0)] {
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
            let mut hs = harness(Vec2::new(1440.0, 900.0), Settings { theme, ui_scale: scale, ..Settings::default() }, true);
            open_project(&mut hs, 0, true);
            let name = if dark { "dark" } else { "light" };
            shots.push((format!("{dir}/progetto-1440x900-scale{}-{name}.png", (scale * 100.0) as u32), hs.render().expect("render")));
        }
    }
    // Disegno, 3D, Settings and the open bottom bar at 1650x962.
    for (ws, label) in [(1, "disegno"), (2, "3d")] {
        for dark in [false, true] {
            let theme = if dark { ThemeMode::Dark } else { ThemeMode::Light };
            let mut hs = harness(Vec2::new(1650.0, 962.0), Settings { theme, ..Settings::default() }, true);
            open_project(&mut hs, ws, false);
            let name = if dark { "dark" } else { "light" };
            shots.push((format!("{dir}/{label}-1650x962-{name}.png"), hs.render().expect("render")));
        }
    }
    // Both panels at their maximum width: the drawing stays where it was.
    for dark in [false, true] {
        let theme = if dark { ThemeMode::Dark } else { ThemeMode::Light };
        let name = if dark { "dark" } else { "light" };
        let mut hs = harness(Vec2::new(1650.0, 962.0), Settings { theme, ..Settings::default() }, true);
        open_project(&mut hs, 0, true);
        shots.push((format!("{dir}/progetto-1650x962-panels-default-{name}.png"), hs.render().expect("render")));
        let before = hs.state().as_ref().unwrap().probe.sheet;
        {
            let app = hs.state_mut().as_mut().unwrap();
            let mut p = app.prefs();
            p.params_width = panels::PARAMS.max;
            p.tree_width = panels::TREE.max;
            app.set_prefs(p);
        }
        settle(&mut hs);
        assert_eq!(hs.state().as_ref().unwrap().probe.sheet, before);
        shots.push((format!("{dir}/progetto-1650x962-panels-max-{name}.png"), hs.render().expect("render")));
        hs.state_mut().as_mut().unwrap().close_panel();
        settle(&mut hs);
        shots.push((format!("{dir}/progetto-1650x962-panels-closed-{name}.png"), hs.render().expect("render")));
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

/// A form that opens as a window (studies, wizard, lab, catalog) takes no side
/// panel: the layout keeps the free drawing area of no panel at all, so Fit view
/// and the dimension labels use the whole work area.
#[test]
fn ordinary_form_windows_use_the_undimmed_card_footprint() {
    let mut h = harness(vec2(1440.0, 900.0), Settings::default(), false);
    open_project(&mut h, 0, false);
    let bare = layout_of(&h);
    let mut windows = 0;
    for cmd in bikecraft_egui::forms::commands() {
        let app = h.state_mut().as_mut().unwrap();
        app.open_command(cmd);
        if matches!(cmd, "size_run" | bikecraft_egui::app::DRIVE_CONFIG) || !app.form().is_some_and(|f| f.window) {
            continue;
        }
        windows += 1;
        settle(&mut h);
        let app = h.state().as_ref().unwrap();
        let layout = app.probe.layout.unwrap();
        assert_eq!(app.probe.window, layout.params, "{cmd}: the card is the only window");
        assert_eq!(layout.tree, bare.tree);
        assert!(layout.free.width() < bare.free.width() - 100.0);
        assert!(h.ctx.memory(|m| m.top_modal_layer().is_none()), "{cmd} dims the workspace");
    }
    assert!(windows > 5);
}

/// §3.7: a results table in the side panel fits its width (it wraps) instead of
/// running past the panel's right edge.
#[test]
fn tables_fit_the_side_panel() {
    let mut checked = 0;
    for size in [Vec2::new(1440.0, 900.0), Vec2::new(1024.0, 768.0)] {
        let mut h = harness(size, Settings::default(), false);
        open_project(&mut h, 0, false);
        for cmd in bikecraft_egui::forms::commands() {
            let app = h.state_mut().as_mut().unwrap();
            app.open_command(cmd);
            let Some(form) = app.form().filter(|f| !f.window) else { continue };
            let texts: Vec<String> = form
                .fields
                .iter()
                .filter_map(|f| match &f.kind {
                    bikecraft_egui::forms::Kind::Table { columns, rows } => Some(columns.iter().chain(rows.iter().flatten()).cloned()),
                    _ => None,
                })
                .flatten()
                .filter(|t| !t.is_empty())
                .collect();
            if texts.is_empty() {
                continue;
            }
            settle(&mut h);
            let app = h.state().as_ref().unwrap();
            let params = app.probe.layout.as_ref().unwrap().params.unwrap_or_else(|| panic!("{cmd}: side panel"));
            for text in &texts {
                for node in h.query_all_by_label(text) {
                    let r = node.rect();
                    if r.left() >= params.left() && r.top() >= params.top() && r.bottom() <= params.bottom() {
                        assert!(
                            r.right() <= params.right() + 0.5,
                            "{cmd} at {size:?}: {text:?} ends at {} past {}",
                            r.right(),
                            params.right()
                        );
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(checked > 0, "some table cell was in view");
}

/// The plan's timed walk-throughs (§3.7) on the real frame: change stack and reach,
/// swap a tube section, set up the drivetrain. Every action is one command, one typed
/// value or one button, and after each one the frame keeps the rules, so no step needs
/// moving a panel by hand. With `BIKECRAFT_SHOTS` the actions and times are written
/// to `walkthroughs.txt`. (Exporting a sheet is U4.)
#[test]
fn timed_walk_throughs() {
    type Step = Box<dyn Fn(&mut BikeCraftApp)>;
    /// A task: its name, its actions and the check that it is done.
    type Task = (&'static str, Vec<Step>, fn(&BikeCraftApp) -> bool);
    fn typed(key: &'static str, text: &'static str) -> Step {
        Box::new(move |a: &mut BikeCraftApp| {
            let i = match a.panel().map(|p| p.cmd) {
                Some("primary") => bikecraft_egui::app::PRIMARY.iter().position(|f| f.key == key),
                _ => a.form().and_then(|f| f.fields.iter().position(|f| f.key == key)),
            }
            .unwrap_or_else(|| panic!("no field {key}"));
            a.panel_mut().unwrap().draft[i] = text.into();
        })
    }
    fn command(cmd: &'static str) -> Step {
        Box::new(move |a: &mut BikeCraftApp| a.open_command(cmd))
    }
    fn select(key: &'static str, value: &'static str) -> Step {
        Box::new(move |a: &mut BikeCraftApp| a.form_select(key, value.into()))
    }
    let apply: fn() -> Step = || Box::new(|a: &mut BikeCraftApp| assert!(a.apply_panel(), "{:?}", a.panel().and_then(|p| p.error.clone())));
    let tasks: Vec<Task> = vec![
        ("change stack and reach", vec![command("primary"), typed("stack", "590"), typed("reach", "380"), apply()], |a| {
            (a.reading_value("stack").unwrap() - 590.0).abs() < 0.05 && (a.reading_value("reach").unwrap() - 380.0).abs() < 0.05
        }),
        (
            "swap a tube section",
            vec![
                command("profile"),
                select("member", "down_tube"),
                typed("s0.shape", "oval"),
                typed("s0.width_mm", "40"),
                typed("s0.height_mm", "30"),
                apply(),
            ],
            |a| {
                bikecraft_egui::engine::geometry(&a.doc().document)["tube_overrides"]["down_tube"]["centreline_stations"][0]["kind"]
                    == "oval"
            },
        ),
        (
            "set up the drivetrain",
            vec![
                command("drive_wizard"),
                Box::new(|a: &mut BikeCraftApp| {
                    let c = a.panel_mut().and_then(|p| p.drive.as_deref_mut()).expect("configurator");
                    assert!(c.set_teeth(true, "46 / 30"));
                    c.state.crank_length = 172.5;
                }),
                apply(),
            ],
            |a| a.doc().document["drivetrain"]["crank_length_mm"] == 172.5,
        ),
    ];
    let mut report = Vec::new();
    for &(w, h) in &[(1440.0, 900.0), (1024.0, 768.0)] {
        for scale in [1.0, 1.5] {
            for (name, steps, done) in &tasks {
                let settings = Settings { ui_scale: scale, ..Settings::default() };
                let mut hs = harness(Vec2::new(w, h), settings, false);
                open_project(&mut hs, 0, false);
                let start = std::time::Instant::now();
                for (n, step) in steps.iter().enumerate() {
                    step(hs.state_mut().as_mut().unwrap());
                    settle(&mut hs);
                    let app = hs.state().as_ref().unwrap();
                    assert!(
                        app.panel().is_none_or(|p| p.error.is_none()),
                        "{name} step {n}: {:?}",
                        app.panel().and_then(|p| p.error.clone())
                    );
                    check_frame(app, &format!("{w}x{h} @{scale} {name} step {n}"), false);
                }
                let ms = start.elapsed().as_secs_f64() * 1000.0;
                assert!(done(hs.state().as_ref().unwrap()), "{name} at {w}x{h} @{scale}: not done");
                report.push(format!("{w}x{h} @{scale}: {name}: {} actions, {ms:.0} ms", steps.len()));
            }
        }
    }
    eprintln!("{}", report.join("\n"));
    if let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(format!("{dir}/walkthroughs.txt"), report.join("\n") + "\n");
    }
}

/// Press at `a`, move to `b` in steps, release: a real pointer drag.
fn drag(h: &mut Harness<'static, State>, a: Pos2, b: Pos2) {
    h.event(Event::PointerMoved(a));
    h.step();
    h.event(Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    for i in 1..=8 {
        h.event(Event::PointerMoved(a + (b - a) * (i as f32 / 8.0)));
        h.step();
    }
    h.event(Event::PointerButton { pos: b, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.event(Event::PointerGone);
    settle(h);
}

fn layout_of(h: &Harness<'static, State>) -> panels::Layout {
    h.state().as_ref().unwrap().probe.layout.unwrap()
}

#[test]
fn card_tracks_the_pointer_over_the_tree_without_moving_the_view() {
    let mut hs = harness(Vec2::new(1650.0, 962.0), Settings::default(), false);
    open_project(&mut hs, 0, false);
    let initial = layout_of(&hs);
    hs.state_mut().as_mut().unwrap().open_command("chainstays");
    settle(&mut hs);
    let opened = layout_of(&hs);
    let view = hs.state().as_ref().unwrap().probe.sheet;
    let history = hs.state().as_ref().unwrap().doc().history.steps().len();
    let start = opened.params.unwrap();
    let grab = start.min + vec2(60.0, 20.0);
    drag(&mut hs, grab, grab + vec2(-380.0, 16.0));
    let moved = layout_of(&hs);
    assert!((moved.params.unwrap().left() - start.left() + 380.0).abs() <= 1.0);
    assert_eq!((moved.tree, moved.free), (initial.tree, opened.free));

    let p = moved.params.unwrap();
    let grab = p.max - vec2(12.0, 8.0);
    drag(&mut hs, grab, grab + vec2(60.0, -40.0));
    let resized = layout_of(&hs).params.unwrap();
    assert!((resized.width() - p.width() - 60.0).abs() <= 1.0);
    assert!((resized.height() - p.height() + 40.0).abs() <= 1.0);
    let tree = initial.tree.unwrap();
    let grab = resized.min + vec2(60.0, 20.0);
    drag(&mut hs, grab, pos2(tree.left() + 70.0, grab.y));
    let overlap = layout_of(&hs).params.unwrap().intersect(tree);
    assert!(overlap.width() > 100.0);
    let before = hs.state().as_ref().unwrap().doc().selected.clone();
    let point = overlap.left_top() + vec2(42.0, 57.0);
    hs.event(Event::PointerButton { pos: point, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    hs.event(Event::PointerButton { pos: point, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    settle(&mut hs);
    hs.event(Event::PointerMoved(point));
    hs.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -180.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    settle(&mut hs);
    let space = |pressed| Event::Key { key: egui::Key::Space, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    hs.event(space(true));
    hs.step();
    drag(&mut hs, point, point + vec2(55.0, 40.0));
    hs.event(space(false));
    settle(&mut hs);
    let app = hs.state().as_ref().unwrap();
    assert_eq!(app.doc().selected, before);
    assert_eq!(app.panel().unwrap().cmd, "chainstays");
    assert_eq!(app.probe.sheet, view);
    assert_eq!(app.doc().history.steps().len(), history);
    assert_eq!(layout_of(&hs).tree, initial.tree);
    hs.state_mut().as_mut().unwrap().close_panel();
    settle(&mut hs);
    assert_eq!(layout_of(&hs).tree, initial.tree);
}

#[test]
fn card_can_be_moved_and_resized_with_the_keyboard() {
    for size in [vec2(1650.0, 962.0), vec2(1280.0, 800.0)] {
        let mut hs = harness(size, Settings { lang: bikecraft_egui::i18n::Lang::En, ..Settings::default() }, false);
        open_project(&mut hs, 0, false);
        hs.state_mut().as_mut().unwrap().open_command("chainstays");
        settle(&mut hs);
        hs.get_by_role_and_label(egui::Role::Button, "Move panel").focus();
        settle(&mut hs);
        let start = layout_of(&hs);
        hs.key_press(egui::Key::ArrowLeft);
        settle(&mut hs);
        let moved = layout_of(&hs);
        assert_eq!(moved.params.unwrap().left(), start.params.unwrap().left() - 16.0);
        hs.key_press_modifiers(Modifiers::ALT, egui::Key::ArrowRight);
        settle(&mut hs);
        assert_eq!(layout_of(&hs).params.unwrap().width(), start.params.unwrap().width() + 16.0);
        hs.key_press_modifiers(Modifiers::ALT, egui::Key::ArrowUp);
        settle(&mut hs);
        assert_eq!(layout_of(&hs).params.unwrap().height(), start.params.unwrap().height() - 16.0);
        hs.key_press(egui::Key::Home);
        settle(&mut hs);
        assert_eq!(layout_of(&hs).params.unwrap().min, start.params.unwrap().min - vec2(16.0, 0.0));
        assert_eq!(layout_of(&hs).tree, start.tree);
        hs.key_press(egui::Key::Escape);
        settle(&mut hs);
        assert!(hs.state().as_ref().unwrap().panel().is_none());
    }
}

#[test]
fn mouse_opening_and_menu_picks_keep_card_keyboard_focus() {
    let settings = Settings { lang: bikecraft_egui::i18n::Lang::It, ..Settings::default() };
    let mut hs = harness(vec2(1650.0, 962.0), settings, false);
    open_project(&mut hs, 0, false);
    hs.get_by_role_and_label(egui::Role::Tab, "Tubi").click();
    settle(&mut hs);
    for command in ["Foderi orizzontali", "Passaggio cavi"] {
        hs.get_by_role_and_label(egui::Role::Button, command).click();
        settle(&mut hs);
        hs.key_press(egui::Key::Escape);
        settle(&mut hs);
        assert!(hs.state().as_ref().unwrap().panel().is_none(), "{command}: Escape after opening");

        hs.get_by_role_and_label(egui::Role::Button, command).click();
        settle(&mut hs);
        hs.get_by_role_and_label(egui::Role::Button, "Sposta pannello").click();
        settle(&mut hs);
        hs.get_by_role_and_label(egui::Role::Button, "Al centro").click();
        settle(&mut hs);
        let before = layout_of(&hs).params.unwrap();
        hs.key_press(egui::Key::ArrowLeft);
        settle(&mut hs);
        assert_eq!(layout_of(&hs).params.unwrap().left(), before.left() - 16.0, "{command}: Arrow after clicking the menu");
        hs.key_press(egui::Key::Escape);
        settle(&mut hs);
        assert!(hs.state().as_ref().unwrap().panel().is_none(), "{command}: Escape after clicking the menu");
    }
}

#[test]
fn escape_replays_panel_audit_on_desktop_and_phone() {
    use bikecraft_egui::{commands, i18n::Lang};
    use egui::{Key, Role};
    use egui_kittest::kittest::NodeT;

    let lang = Lang::It;
    let cases = [
        "references",
        "topology",
        "special",
        "features",
        "vents",
        "lock",
        "solve_modes",
        "import_geometry",
        "tube_catalog",
        "profile",
        "rear_triangle",
        "material",
        "miters",
        "joints",
        "routing",
        "headset",
        "wheels",
        "brakes",
        "bottles",
        "from_catalog",
        "chainline",
        "derailleurs",
        "rider_profile",
        "shoes",
        "show_rider",
        "mass",
        "uci",
        "project_checks",
        "connections",
        "inspection",
        "longtail",
        "beam",
        "kinematics",
    ];
    fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
        h.state_mut().as_mut().unwrap()
    }
    for size in [vec2(1650., 962.), vec2(390., 844.)] {
        let mut h = harness(size, Settings { lang, ..Settings::default() }, false);
        open_project(&mut h, 0, false);
        for id in cases {
            let source = match id {
                "longtail" => include_str!("../../../../examples/longtail-559-406-frame.json"),
                "inspection" => include_str!("../../../../examples/advanced-tubing.json"),
                _ => include_str!("../../../../examples/gravel-drivetrain.json"),
            };
            let a = app(&mut h);
            a.close_doc(a.active);
            assert!(a.load(serde_json::from_str(source).unwrap(), None, "opened", true), "{id}");
            let command = commands::find(id).unwrap();
            a.tabs[0] = commands::tabs(command.env).iter().position(|tab| *tab == command.tab).unwrap();
            let label = command.ribbon_label(lang);
            let group = lang.t(&format!("group.{}", command.group));
            settle(&mut h);
            for interaction in ["field", "button", "letter", "background"] {
                let mut opener = label;
                let mut opener_at = None;
                if h.query_by_role_and_label(Role::Button, label).is_none() {
                    let group_clicked =
                        h.query_all_by_role_and_label(Role::Button, group).find(|node| node.rect().center().y < 132.).is_some_and(|menu| {
                            menu.click();
                            true
                        });
                    if group_clicked {
                        settle(&mut h);
                        opener = group;
                    }
                    if h.query_by_role_and_label(Role::Button, label).is_none()
                        && h.query_by_role_and_label(Role::Button, lang.t("more")).is_some()
                    {
                        if egui::Popup::is_any_open(&h.ctx) {
                            h.key_press(Key::Escape);
                            settle(&mut h);
                        }
                        opener = lang.t("more");
                        h.get_by_role_and_label(Role::Button, opener).click();
                        settle(&mut h);
                    }
                    if h.query_by_role_and_label(Role::Button, label).is_none() {
                        if egui::Popup::is_any_open(&h.ctx) {
                            h.key_press(Key::Escape);
                            settle(&mut h);
                        }
                        let (_, commands) =
                            commands::groups(command.env, command.tab).into_iter().find(|(group, _)| *group == command.group).unwrap();
                        let anchor = commands
                            .iter()
                            .find_map(|command| {
                                h.query_all_by_role_and_label(Role::Button, command.ribbon_label(lang))
                                    .find(|node| node.rect().center().y < 132.)
                                    .map(|node| node.rect().center().x)
                            })
                            .unwrap_or_else(|| panic!("{id} has no visible group button"));
                        let y = bikecraft_ui_kit::theme::size::APP_BAR_HEIGHT + bikecraft_ui_kit::ribbon::height() - 9.;
                        let point = pos2(anchor, y);
                        h.event(Event::PointerMoved(point));
                        for pressed in [true, false] {
                            h.event(Event::PointerButton {
                                pos: point,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            });
                        }
                        settle(&mut h);
                        opener_at = Some(point);
                    }
                }
                h.get_by_role_and_label(Role::Button, label).click();
                settle(&mut h);
                assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some(id), "{id} {size:?} {interaction}");
                let a = app(&mut h);
                let layout = a.probe.layout.unwrap();
                let rect = a.probe.window.or(layout.params).unwrap();
                let body = Rect::from_min_max(rect.min + vec2(0., panels::HEADER_HEIGHT), rect.max - vec2(0., panels::FOOTER_HEIGHT));
                let roles = |role| h.query_all_by_role(role).filter(|n| n.rect().is_positive() && body.contains(n.rect().center()));
                let clicked = match interaction {
                    "field" => {
                        let node = [Role::ComboBox, Role::TextInput, Role::CheckBox, Role::RadioButton]
                            .into_iter()
                            .find_map(|role| roles(role).next());
                        node.is_some_and(|node| {
                            node.click();
                            true
                        })
                    }
                    "button" if id == "miters" => {
                        h.get_by_role_and_label(Role::Button, "Calcola dima").focus();
                        settle(&mut h);
                        h.get_by_role_and_label(Role::Button, "Calcola dima").click();
                        true
                    }
                    "button" => {
                        let button = h
                            .query_by_role_and_label(Role::Button, lang.t("diagram.show"))
                            .or_else(|| h.query_by_role_and_label(Role::Button, lang.t("diagram.hide")))
                            .or_else(|| h.query_by_role_and_label(Role::Button, "Sposta pannello"));
                        button.is_some_and(|button| {
                            button.click();
                            true
                        })
                    }
                    "letter" => {
                        if let Some(show) = h.query_by_role_and_label(Role::Button, lang.t("diagram.show")) {
                            show.click();
                            settle(&mut h);
                        }
                        h.query_all_by_role(Role::Button)
                            .find(|node| {
                                node.accesskit_node().label().is_some_and(|label| {
                                    label
                                        .split_once(" — ")
                                        .is_some_and(|(prefix, _)| prefix.len() == 1 && prefix.as_bytes()[0].is_ascii_uppercase())
                                }) && rect.contains(node.rect().center())
                            })
                            .is_some_and(|node| {
                                node.click();
                                true
                            })
                    }
                    _ => {
                        let point =
                            roles(Role::Image).next().map_or_else(|| layout.free.min + vec2(8., 28.), |image| image.rect().center());
                        h.event(Event::PointerMoved(point));
                        for pressed in [true, false] {
                            h.event(Event::PointerButton {
                                pos: point,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            });
                        }
                        true
                    }
                };
                settle(&mut h);
                assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some(id), "{id} {size:?} {interaction} click");
                let popup = egui::Popup::is_any_open(&h.ctx);
                let text = h.ctx.text_edit_focused();
                h.key_press(Key::Escape);
                settle(&mut h);
                if popup || text {
                    assert!(!egui::Popup::is_any_open(&h.ctx) && !h.ctx.text_edit_focused(), "{id} nested control");
                    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some(id), "{id} nested Escape closed its parent");
                    h.key_press(Key::Escape);
                    settle(&mut h);
                }
                if app(&mut h).pending_cmd.is_some() {
                    app(&mut h).answer_pending(Some(false));
                    settle(&mut h);
                }
                assert!(app(&mut h).panel().is_none(), "{id} {size:?} {interaction}, clicked {clicked}");
                let focused = if let Some(point) = opener_at {
                    h.ctx.memory(|m| m.focused()).and_then(|id| h.ctx.read_response(id)).is_some_and(|r| r.rect.contains(point))
                } else {
                    h.query_all_by_role_and_label(Role::Button, opener).any(|node| node.is_focused())
                };
                assert!(focused, "{id} {size:?} {interaction}, opener {opener}");
                println!("{id}\t{size:?}\t{interaction}\t{clicked}\t{popup}\t{text}");
            }
        }
    }
}

#[test]
fn card_resize_corner_leaves_the_footer_button_clickable() {
    let mut hs = harness(vec2(1650.0, 962.0), Settings::default(), false);
    open_project(&mut hs, 0, true);
    let footer = hs.get_by_role_and_label(egui::Role::Button, "Fatto").rect();
    let point = footer.right_bottom() - vec2(3.0, 6.0);
    // A small pointer slip on the way to releasing the button is still a click.
    hs.event(Event::PointerMoved(point));
    hs.step();
    assert_ne!(hs.ctx.output(|o| o.cursor_icon), egui::CursorIcon::ResizeNwSe);
    hs.event(Event::PointerButton { pos: point, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    hs.step();
    let released = point - vec2(2.0, 2.0);
    hs.event(Event::PointerMoved(released));
    hs.event(Event::PointerButton { pos: released, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    settle(&mut hs);
    assert!(hs.state().as_ref().unwrap().panel().is_none());
}

#[test]
fn moved_card_stays_on_screen_after_a_window_resize() {
    let mut hs = harness(vec2(1790.0, 1000.0), Settings::default(), false);
    open_project(&mut hs, 0, true);
    let app = hs.state_mut().as_mut().unwrap();
    let mut p = app.prefs();
    p.card = panels::CardPrefs { position: Some([1100.0, 300.0]), size: Some([550.0, 500.0]) };
    app.set_prefs(p);
    settle(&mut hs);
    let wide = layout_of(&hs);
    for size in [vec2(1280.0, 720.0), vec2(1300.0, 560.0)] {
        hs.set_size(size);
        settle(&mut hs);
        let l = layout_of(&hs);
        assert!(l.work.contains_rect(l.params.unwrap()));
        assert_eq!(hs.state().as_ref().unwrap().prefs().card, p.card);
    }
    hs.set_size(vec2(1790.0, 1000.0));
    settle(&mut hs);
    assert_eq!(layout_of(&hs).params, wide.params);
}

/// Settings stays a modal window with its own position and width.
#[test]
fn settings_window_keeps_its_modal_layout() {
    let mut hs = harness(vec2(1440.0, 900.0), Settings::default(), false);
    open_project(&mut hs, 0, false);
    hs.state_mut().as_mut().unwrap().settings_open = true;
    settle(&mut hs);
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0));
    let prefs = hs.state().as_ref().unwrap().prefs();
    let initial = panels::window_rect(screen, &prefs, 600.0);
    let grab = initial.min + vec2(100.0, 20.0);
    drag(&mut hs, grab, grab - vec2(120.0, 60.0));
    let moved = panels::window_rect(screen, &hs.state().as_ref().unwrap().prefs(), 600.0);
    assert!(moved.left() < initial.left());
    assert!(screen.contains_rect(moved));
    assert!(hs.ctx.memory(|m| m.top_modal_layer().is_some()));
}

#[test]
fn settings_returns_focus_to_the_invoker_across_layouts() {
    use bikecraft_egui::i18n::Lang;
    use egui::{Id, Key, Role};

    let phone = vec2(390.0, 844.0);
    let desktop = vec2(1440.0, 900.0);
    let invoker = Id::NULL.with("app-settings-invoker");
    for (before, after) in [(phone, phone), (desktop, desktop), (phone, desktop), (desktop, phone)] {
        for by_key in [false, true] {
            let mut hs = harness(before, Settings { lang: Lang::It, ..Settings::default() }, false);
            open_project(&mut hs, 0, false);
            if before == phone {
                hs.get_by_role_and_label(Role::Button, "Altre azioni").click();
                settle(&mut hs);
                hs.get_by_role_and_label(Role::Button, "Impostazioni").click();
            } else {
                hs.ctx.read_response(invoker).unwrap().request_focus();
                hs.key_press(Key::Enter);
            }
            settle(&mut hs);
            assert!(hs.state().as_ref().unwrap().settings_open);
            hs.set_size(after);
            let lang = if before == after { Lang::It } else { Lang::Fr };
            hs.state_mut().as_mut().unwrap().settings.lang = lang;
            settle(&mut hs);
            if by_key {
                hs.key_press(Key::Escape);
            } else {
                hs.get_by_role_and_label(Role::Button, lang.t("ok")).click();
            }
            settle(&mut hs);
            assert!(!hs.state().as_ref().unwrap().settings_open);
            assert_eq!(hs.ctx.memory(|m| m.focused()), Some(invoker), "{before:?} {after:?} {by_key}");
        }
    }
}

#[test]
fn the_wizard_blocks_the_card_and_gets_escape_first() {
    let mut hs = harness(vec2(1650.0, 962.0), Settings::default(), false);
    open_project(&mut hs, 0, true);
    let tree = layout_of(&hs).tree;
    let card = layout_of(&hs).params.unwrap();
    hs.state_mut().as_mut().unwrap().wizard = Some(bikecraft_egui::wizard::Wizard::new());
    settle(&mut hs);
    assert!(hs.ctx.memory(|m| m.top_modal_layer().is_some()));
    let start = card.min + vec2(70.0, 20.0);
    drag(&mut hs, start, start - vec2(160.0, 0.0));
    assert_eq!(layout_of(&hs).params, Some(card));
    assert_eq!(layout_of(&hs).tree, tree);
    hs.key_press(egui::Key::Escape);
    settle(&mut hs);
    let app = hs.state().as_ref().unwrap();
    assert!(app.wizard.is_none());
    assert_eq!(app.panel().map(|p| p.cmd), Some("primary"));
    assert!(hs.ctx.memory(|m| m.top_modal_layer().is_none()));
}
