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
use egui::{pos2, vec2, Event, Modifiers, PointerButton, Pos2, Rect, Vec2};
use egui_kittest::kittest::Queryable;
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
    for (i, panel) in all.iter().enumerate() {
        assert!(screen.contains_rect(*panel), "{label}: panel {panel:?} outside window {screen:?}");
        assert!(layout.work.contains_rect(*panel), "{label}: panel {panel:?} outside work area");
        for other in &all[i + 1..] {
            assert!(!panel.intersects(*other), "{label}: panels overlap");
        }
        if let Some(bar) = p.view_bar {
            assert!(!panel.intersects(bar), "{label}: panel covers the view bar");
        }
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
fn a_window_takes_no_side_panel_room() {
    let mut h = harness(Vec2::new(1440.0, 900.0), Settings::default(), false);
    open_project(&mut h, 0, false);
    let free = |h: &Harness<'static, State>| h.state().as_ref().unwrap().probe.layout.as_ref().unwrap().free;
    let bare = free(&h);
    // A side panel narrows the free area: the check below means something.
    h.state_mut().as_mut().unwrap().open_command("rear");
    settle(&mut h);
    assert!(free(&h).width() < bare.width() - 100.0, "a side panel narrows the free area");
    let mut windows = 0;
    for cmd in bikecraft_egui::forms::commands() {
        let app = h.state_mut().as_mut().unwrap();
        app.open_command(cmd);
        if !app.form().is_some_and(|f| f.window) {
            continue;
        }
        windows += 1;
        settle(&mut h);
        let app = h.state().as_ref().unwrap();
        assert_eq!(app.panel().map(|p| p.cmd), Some(cmd));
        assert!(app.probe.layout.as_ref().unwrap().params.is_none(), "{cmd}: no side panel under the window");
        assert_eq!(free(&h), bare, "{cmd}: the window leaves the free area as with no panel");
    }
    assert!(windows > 0, "some registered form opens as a window");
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

/// §3.7 rules 4–6 with the pointer: the parameter panel and the tree move by their
/// header (and snap flush within 24 pt), widen by their inner edge, swap sides when
/// dropped past the middle, never move the view, and come back after a restart.
#[test]
fn panels_move_by_their_header_and_resize_by_their_edge() {
    // Tall enough that Primary, which has a drawing and takes the free height, can still be dropped lower.
    let shots = std::env::var("BIKECRAFT_SHOTS").ok();
    let mut hs = harness(Vec2::new(1920.0, 1300.0), Settings::default(), shots.is_some());
    open_project(&mut hs, 0, true);
    let view = hs.state().as_ref().unwrap().probe.sheet.unwrap();
    let same_view = |hs: &Harness<'static, State>, what: &str| {
        assert_eq!(hs.state().as_ref().unwrap().probe.sheet.unwrap(), view, "{what} moved the view");
    };
    let l0 = layout_of(&hs);
    let inner = l0.work.shrink(panels::EDGE_GAP);
    let (p0, t0) = (l0.params.unwrap(), l0.tree.unwrap());
    assert_eq!(p0.right(), inner.right());

    // The parameter panel follows its header.
    let grab = pos2(p0.left() + 60.0, p0.top() + 20.0);
    drag(&mut hs, grab, grab + vec2(-150.0, 80.0));
    let p = layout_of(&hs).params.unwrap();
    assert_eq!((p.right(), p.top(), p.width()), (inner.right() - 150.0, inner.top() + 80.0, p0.width()), "moved panel {p:?}");
    same_view(&hs, "moving the parameter panel");
    check_frame(hs.state().as_ref().unwrap(), "params moved", false);
    if let Some(dir) = &shots {
        std::fs::create_dir_all(dir).unwrap();
        hs.render().expect("render").save(format!("{dir}/panel-moved.png")).unwrap();
    }

    // Dropped within 24 pt of its edge (and of the top), it snaps flush.
    let grab = pos2(p.left() + 60.0, p.top() + 20.0);
    drag(&mut hs, grab, grab + vec2(140.0, -70.0));
    let p = layout_of(&hs).params.unwrap();
    assert_eq!((p.right(), p.top()), (inner.right(), inner.top()), "snapped panel {p:?}");

    // The tree moves too, along its edge.
    let grab = pos2(t0.left() + 60.0, t0.top() + 20.0);
    drag(&mut hs, grab, grab + vec2(100.0, 40.0));
    let l = layout_of(&hs);
    let t = l.tree.unwrap();
    assert_eq!((t.left(), t.top(), t.height()), (inner.left() + 100.0, t0.top(), t0.height()), "moved tree {t:?}");
    assert_eq!(l.free.left(), t.right() + panels::EDGE_GAP);

    // Widen both by their inner edge; the outer edge stays.
    drag(&mut hs, pos2(p.left(), p.center().y), pos2(p.left() - 60.0, p.center().y));
    let p = layout_of(&hs).params.unwrap();
    assert_eq!((p.width(), p.right()), (340.0, inner.right()), "widened panel {p:?}");
    drag(&mut hs, pos2(t.right(), t.center().y + 40.0), pos2(t.right() + 40.0, t.center().y + 40.0));
    let t = layout_of(&hs).tree.unwrap();
    assert_eq!((t.width(), t.left()), (280.0, inner.left() + 100.0), "widened tree {t:?}");
    // Never past the limits.
    drag(&mut hs, pos2(p.left(), p.center().y), pos2(p.left() - 400.0, p.center().y));
    assert_eq!(layout_of(&hs).params.unwrap().width(), panels::PARAMS.max);
    same_view(&hs, "widening the panels");
    check_frame(hs.state().as_ref().unwrap(), "panels widened", false);
    if let Some(dir) = &shots {
        hs.render().expect("render").save(format!("{dir}/panel-widened.png")).unwrap();
    }

    // Dropped past the middle, the parameter panel takes the left edge, the tree the right,
    // and the moves share the room rule 3 leaves.
    let p = layout_of(&hs).params.unwrap();
    let grab = pos2(p.left() + 60.0, p.top() + 20.0);
    drag(&mut hs, grab, pos2(400.0, grab.y));
    let l = layout_of(&hs);
    assert_eq!(l.params_edge, panels::Edge::Left);
    assert!(l.tree.unwrap().left() > l.free.right() && l.params.unwrap().right() < l.free.left(), "{l:?}");
    assert!(l.tree_inset + l.params_inset <= l.slack + 0.01);
    same_view(&hs, "re-docking the parameter panel");
    let app = hs.state().as_ref().unwrap();
    check_frame(app, "params re-docked", false);

    // Remembered after a restart (settings saved and loaded like eframe does).
    let json = serde_json::to_string(&app.settings).unwrap();
    let back: Settings = serde_json::from_str(&json).unwrap();
    let mut again = harness(Vec2::new(1920.0, 1300.0), back, false);
    open_project(&mut again, 0, true);
    let l2 = layout_of(&again);
    assert_eq!((l2.params, l2.tree, l2.params_edge), (l.params, l.tree, l.params_edge), "layout after restart");

    // Reset layout (Settings → Layout) puts everything back.
    again.state_mut().as_mut().unwrap().settings.layout.reset();
    settle(&mut again);
    let l3 = layout_of(&again);
    assert_eq!((l3.params, l3.tree), (l0.params, l0.tree), "layout after reset");
}

/// Rule 6 after a window resize: moved panels are clamped back on screen and
/// keep rule 3; growing the window back restores the remembered place.
#[test]
fn moved_panels_stay_on_screen_after_a_window_resize() {
    let mut hs = harness(Vec2::new(1790.0, 1000.0), Settings::default(), false);
    open_project(&mut hs, 0, true);
    {
        let app = hs.state_mut().as_mut().unwrap();
        assert_eq!(app.class, SizeClass::Regular);
        let mut p = app.prefs();
        p.tree_inset = 100.0;
        p.params_inset = 150.0;
        p.params_drop = 300.0;
        app.set_prefs(p);
    }
    settle(&mut hs);
    let wide = layout_of(&hs);
    assert_eq!((wide.tree_inset, wide.params_inset), (100.0, 150.0));
    check_frame(hs.state().as_ref().unwrap(), "moved at 1790x1000", false);
    // Same size class, much less room: still on screen, rule 3 kept.
    for size in [Vec2::new(1280.0, 720.0), Vec2::new(1300.0, 560.0)] {
        hs.set_size(size);
        settle(&mut hs);
        let app = hs.state().as_ref().unwrap();
        assert_eq!(app.class, SizeClass::Regular);
        let l = app.probe.layout.unwrap();
        assert!(l.tree_inset + l.params_inset <= l.slack + 0.01, "{l:?}");
        assert!(l.tree_inset < 100.0 && l.params_inset < 150.0);
        assert!(l.params.unwrap().bottom() <= l.work.bottom() - panels::EDGE_GAP + 0.01);
        check_frame(app, &format!("moved, then {size:?}"), false);
        // The remembered place is kept for when there is room again.
        assert_eq!(app.prefs().params_inset, 150.0);
    }
    hs.set_size(Vec2::new(1790.0, 1000.0));
    settle(&mut hs);
    assert_eq!(layout_of(&hs).params, wide.params);
}

/// Windows (here a study window and Settings) move by their header and resize by
/// their side edges within 560–960, always on screen, remembered with the panels.
#[test]
fn windows_move_and_resize_on_screen() {
    let mut hs = harness(Vec2::new(1440.0, 900.0), Settings::default(), false);
    open_project(&mut hs, 0, false);
    hs.state_mut().as_mut().unwrap().open_command("beam");
    settle(&mut hs);
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0));
    let window = |hs: &Harness<'static, State>| hs.state().as_ref().unwrap().probe.window.expect("window open");
    let w0 = window(&hs);
    // Area positions are rounded to whole pixels.
    let near = |a: Pos2, b: Pos2| (a - b).length() <= 1.0;
    assert_eq!(w0.width(), panels::WINDOW.default);
    assert!(near(w0.center(), screen.center()), "{w0:?}");
    let grab = pos2(w0.left() + 100.0, w0.top() + 20.0);
    drag(&mut hs, grab, grab + vec2(200.0, 60.0));
    let w = window(&hs);
    assert!(near(w.center(), w0.center() + vec2(200.0, 60.0)), "moved window {w:?}");
    // Its right edge widens it; the left edge stays.
    drag(&mut hs, pos2(w.right() - 2.0, w.center().y), pos2(w.right() + 98.0, w.center().y));
    let w2 = window(&hs);
    assert!(w2.width() == 820.0 && (w2.left() - w.left()).abs() <= 1.0, "widened window {w2:?}");
    // Thrown far away, it stays whole on screen.
    let grab = pos2(w2.left() + 100.0, w2.top() + 20.0);
    drag(&mut hs, grab, grab + vec2(3000.0, 3000.0));
    let w3 = window(&hs);
    assert!(screen.shrink(panels::EDGE_GAP - 0.01).contains_rect(w3), "{w3:?}");
    assert!(hs.state().as_ref().unwrap().panel().is_some(), "dragging never closes the window");

    // Settings uses the same remembered place and moves the same way.
    {
        let app = hs.state_mut().as_mut().unwrap();
        app.close_panel();
        app.settings_open = true;
    }
    settle(&mut hs);
    let prefs = hs.state().as_ref().unwrap().prefs();
    let s0 = panels::window_rect(screen, &prefs, 600.0);
    assert_eq!(s0.width(), 820.0);
    let grab = pos2(s0.left() + 100.0, s0.top() + 20.0);
    drag(&mut hs, grab, grab - vec2(500.0, 300.0));
    let prefs = hs.state().as_ref().unwrap().prefs();
    let s1 = panels::window_rect(screen, &prefs, 600.0);
    assert!(s1.center().x < s0.center().x - 400.0 && s1.top() < s0.top(), "settings window {s0:?} -> {s1:?}");
    assert!(screen.contains_rect(s1));
    assert!(hs.state().as_ref().unwrap().settings_open);
}
