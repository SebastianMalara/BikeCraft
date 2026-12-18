//! U1 shell checks on the real app frame, headless: document tabs and the
//! unsaved-changes question, canvas navigation (zoom at the pointer, pan, Fit view),
//! command search, shortcuts from the command table, settings persistence and the
//! English interface. With `BIKECRAFT_SHOTS=<dir>`, `u1_screenshots` writes the U1
//! proof shots there (needs a GPU adapter).

use bikecraft_egui::app::{BikeCraftApp, Prompt, Screen};
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::{Page, Settings, ThemeMode, WheelMode};
use egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, TouchPhase, Vec2};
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

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn with_project(size: Vec2, settings: Settings) -> Harness<'static, State> {
    let mut h = harness(size, settings, false);
    h.step();
    app(&mut h).open_sample();
    settle(&mut h);
    h
}

#[test]
fn starts_on_the_start_page_without_a_project() {
    let mut h = harness(Vec2::new(1650.0, 962.0), Settings::default(), false);
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.screen, Screen::Home);
    assert!(a.docs.is_empty());
    // Work-only commands do nothing without a project.
    let ctx = h.ctx.clone();
    app(&mut h).run(bikecraft_egui::io::Action::Workspace(1), &ctx);
    assert_eq!(app(&mut h).screen, Screen::Home);
}

#[test]
fn start_rail_new_creates_a_blank_project() {
    let mut h = harness(Vec2::new(1650.0, 962.0), Settings::default(), false);
    settle(&mut h);
    let pos = Pos2::new(60.0, 106.0);
    h.event(Event::PointerMoved(pos));
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.step();
    }
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.screen, Screen::Work);
    assert_eq!(a.docs.len(), 1);
    let blank = a.engine.new_project("blank", a.lang().code()).unwrap();
    assert_eq!(bikecraft_host::project::name(&a.doc().document), bikecraft_host::project::name(&blank));
}

#[test]
fn document_tabs_open_switch_and_close_with_a_question() {
    // English: Italian uses "Annulla" for both Undo and Cancel.
    let mut h = with_project(Vec2::new(1650.0, 962.0), Settings { lang: Lang::En, ..Settings::default() });
    app(&mut h).new_from_starter("road");
    app(&mut h).new_from_starter("gravel");
    settle(&mut h);
    {
        let a = app(&mut h);
        assert_eq!(a.docs.len(), 3);
        assert_eq!(a.active, 2, "a new project opens in its own tab, in front");
        assert_eq!(a.probe.doc_tabs.len(), 3, "three tabs in the app bar");
        let names: Vec<String> = a.docs.iter().map(|d| d.name(Lang::En)).collect();
        assert_eq!(names[1], "Road");
    }
    // Click the first tab.
    let first = app(&mut h).probe.doc_tabs[0];
    let name = app(&mut h).docs[0].name(Lang::En);
    h.get_by_label(&name).click();
    settle(&mut h);
    assert_eq!(app(&mut h).active, 0, "clicking a tab switches to it ({first:?})");
    // An edit makes the tab dirty; closing it asks.
    {
        let a = app(&mut h);
        a.open_command("primary");
        a.panel_mut().unwrap().draft[0] = "390".into();
        assert!(a.apply_panel());
        a.close_panel();
        assert!(a.doc().dirty());
        let i = a.active;
        a.request_close(i);
        assert!(matches!(a.prompt, Some(Prompt::Close(_))));
        assert_eq!(a.docs.len(), 3, "nothing closes before the answer");
    }
    settle(&mut h);
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert_eq!(app(&mut h).docs.len(), 3, "Cancel keeps the project");
    assert!(app(&mut h).prompt.is_none());
    let i = app(&mut h).active;
    app(&mut h).request_close(i);
    settle(&mut h);
    h.get_by_label("Don't save").click();
    settle(&mut h);
    {
        let a = app(&mut h);
        assert_eq!(a.docs.len(), 2, "Don't save closes it");
        assert!(a.docs.iter().all(|d| d.name(Lang::En) != name));
        assert_eq!(a.screen, Screen::Work);
    }
    // ⌘W closes clean tabs straight away; the last one leaves the Start page.
    for _ in 0..2 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::W);
        settle(&mut h);
    }
    let a = app(&mut h);
    assert!(a.docs.is_empty());
    assert_eq!(a.screen, Screen::Home);
}

#[test]
fn quitting_with_unsaved_projects_asks() {
    let mut h = with_project(Vec2::new(1650.0, 962.0), Settings::default());
    {
        let a = app(&mut h);
        // A real change: committing the same document is not an undo step.
        let reach = a.doc().drawing.reach;
        let doc = a.engine.set_geometry(&a.doc().document, &[("reach", reach + 5.0)]).unwrap();
        a.commit(doc, "params", "A");
        assert!(a.doc().dirty());
    }
    let ctx = h.ctx.clone();
    app(&mut h).run(bikecraft_egui::io::Action::Quit, &ctx);
    assert_eq!(app(&mut h).prompt, Some(Prompt::Quit));
}

fn wheel(h: &mut Harness<'static, State>, at: Pos2, delta: Vec2, unit: MouseWheelUnit, source: MouseWheelSource) {
    h.event(Event::PointerMoved(at));
    h.step();
    h.event(Event::MouseWheel { unit, delta, phase: TouchPhase::Move, source, modifiers: Modifiers::NONE });
    h.step();
}

/// The drawing point under a screen point.
fn under(a: &BikeCraftApp, at: Pos2) -> [f32; 2] {
    let work = a.probe.canvas.unwrap();
    let v = a.doc().views[0].unwrap();
    [v.center[0] + (at.x - work.center().x) / v.scale, v.center[1] + (at.y - work.center().y) / v.scale]
}

#[test]
fn wheel_zooms_at_the_pointer_and_trackpad_pans() {
    let mut h = with_project(Vec2::new(1650.0, 962.0), Settings::default());
    app(&mut h).close_panel();
    settle(&mut h);
    let at = Pos2::new(700.0, 450.0);
    let (s0, p0) = {
        let a = app(&mut h);
        (a.doc().views[0].unwrap().scale, under(a, at))
    };
    // Mouse wheel, two notches up: zoom in around the pointer.
    wheel(&mut h, at, Vec2::new(0.0, 2.0), MouseWheelUnit::Line, MouseWheelSource::Wheel);
    settle(&mut h);
    let a = app(&mut h);
    let s1 = a.doc().views[0].unwrap().scale;
    assert!((s1 / s0 - 1.25f32.powi(2)).abs() < 1e-3, "zoomed {s0} -> {s1}");
    let p1 = under(a, at);
    assert!((p0[0] - p1[0]).abs() < 0.01 && (p0[1] - p1[1]).abs() < 0.01, "the point under the pointer stays: {p0:?} {p1:?}");
    // Trackpad two-finger scroll pans by the same points.
    let c1 = a.doc().views[0].unwrap().center;
    wheel(&mut h, at, Vec2::new(-30.0, 12.0), MouseWheelUnit::Point, MouseWheelSource::Trackpad);
    settle(&mut h);
    let v = app(&mut h).doc().views[0].unwrap();
    assert!((v.scale - s1).abs() < 1e-6, "panning does not zoom");
    assert!((c1[0] - v.center[0] - (-30.0 / s1)).abs() < 1e-3 && (c1[1] - v.center[1] - 12.0 / s1).abs() < 1e-3);
    // Wheel set to pan in Settings: a notch pans instead.
    app(&mut h).settings.wheel = WheelMode::Pan;
    wheel(&mut h, at, Vec2::new(0.0, 1.0), MouseWheelUnit::Line, MouseWheelSource::Wheel);
    settle(&mut h);
    assert!((app(&mut h).doc().views[0].unwrap().scale - s1).abs() < 1e-6);
    // Over a panel the wheel belongs to the panel.
    app(&mut h).settings.wheel = WheelMode::Zoom;
    app(&mut h).open_command("primary");
    settle(&mut h);
    let panel = app(&mut h).probe.layout.unwrap().params.unwrap();
    let before = app(&mut h).doc().views[0].unwrap();
    wheel(&mut h, panel.center(), Vec2::new(0.0, 2.0), MouseWheelUnit::Line, MouseWheelSource::Wheel);
    settle(&mut h);
    assert_eq!(app(&mut h).doc().views[0].unwrap(), before, "the wheel over a panel leaves the view alone");
    // Fit view (⌘0) refits, now beside the open panel.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num0);
    settle(&mut h);
    let fitted = app(&mut h).doc().views[0].unwrap();
    assert!(fitted.scale < s1 && fitted.scale <= s0 + 1e-4, "Fit view zooms back out: {s0} {s1} -> {}", fitted.scale);
    let a = app(&mut h);
    let (sheet, panel) = (a.probe.sheet.unwrap(), a.probe.layout.unwrap().params.unwrap());
    assert!(!sheet.intersects(panel), "after Fit view the panel does not cover the drawing");
}

#[test]
fn middle_and_space_drag_pan_and_keyboard_zooms() {
    let mut h = with_project(Vec2::new(1650.0, 962.0), Settings::default());
    settle(&mut h);
    let start = app(&mut h).doc().views[0].unwrap();
    let a = Pos2::new(600.0, 500.0);
    let b = Pos2::new(680.0, 460.0);
    let drag = |h: &mut Harness<'static, State>, button: PointerButton| {
        h.event(Event::PointerMoved(a));
        h.step();
        h.event(Event::PointerButton { pos: a, button, pressed: true, modifiers: Modifiers::NONE });
        h.step();
        for i in 1..=4 {
            h.event(Event::PointerMoved(a + (b - a) * (i as f32 / 4.0)));
            h.step();
        }
        h.event(Event::PointerButton { pos: b, button, pressed: false, modifiers: Modifiers::NONE });
        h.step();
    };
    drag(&mut h, PointerButton::Middle);
    let v = app(&mut h).doc().views[0].unwrap();
    let moved = [(start.center[0] - v.center[0]) * v.scale, (start.center[1] - v.center[1]) * v.scale];
    assert!((moved[0] - 80.0).abs() < 1.0 && (moved[1] + 40.0).abs() < 1.0, "middle drag pans by the drag: {moved:?}");
    // A plain left drag on the canvas does not pan.
    drag(&mut h, PointerButton::Primary);
    assert_eq!(app(&mut h).doc().views[0].unwrap(), v);
    // Space + left drag pans with the newly opened panel focused.
    app(&mut h).open_command("primary");
    settle(&mut h);
    assert!(h.ctx.egui_wants_keyboard_input());
    assert!(!h.ctx.text_edit_focused());
    h.event(Event::Key { key: Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    drag(&mut h, PointerButton::Primary);
    h.event(Event::Key { key: Key::Space, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
    h.step();
    let w = app(&mut h).doc().views[0].unwrap();
    assert!((w.center[0] - v.center[0]).abs() > 1.0, "space + drag pans");
    // ⌘+ / ⌘− zoom by one step.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Equals);
    settle(&mut h);
    let z = app(&mut h).doc().views[0].unwrap().scale;
    assert!((z / w.scale - 1.25).abs() < 1e-3);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Minus);
    settle(&mut h);
    assert!((app(&mut h).doc().views[0].unwrap().scale - w.scale).abs() < 1e-4);
}

/// A zoomed view stays put when panels open, close or widen (§3.7 rule 2 still holds).
#[test]
fn a_zoomed_view_does_not_follow_the_panels() {
    let mut h = with_project(Vec2::new(1650.0, 962.0), Settings::default());
    wheel(&mut h, Pos2::new(900.0, 400.0), Vec2::new(0.0, 3.0), MouseWheelUnit::Line, MouseWheelSource::Wheel);
    settle(&mut h);
    let v = app(&mut h).doc().views[0].unwrap();
    app(&mut h).open_command("primary");
    settle(&mut h);
    app(&mut h).close_panel();
    settle(&mut h);
    assert_eq!(app(&mut h).doc().views[0].unwrap(), v);
}

#[test]
fn each_project_keeps_its_own_view() {
    let mut h = with_project(Vec2::new(1650.0, 962.0), Settings::default());
    app(&mut h).new_from_starter("road");
    settle(&mut h);
    wheel(&mut h, Pos2::new(900.0, 400.0), Vec2::new(0.0, 2.0), MouseWheelUnit::Line, MouseWheelSource::Wheel);
    settle(&mut h);
    let zoomed = app(&mut h).doc().views[0].unwrap();
    app(&mut h).switch_to(0);
    settle(&mut h);
    app(&mut h).switch_to(1);
    settle(&mut h);
    assert_eq!(app(&mut h).doc().views[0].unwrap(), zoomed);
}

#[test]
fn command_search_finds_and_runs_commands_tabs_and_settings() {
    let mut h = with_project(Vec2::new(1650.0, 962.0), Settings::default());
    // S focuses the search field.
    h.key_press(Key::S);
    settle(&mut h);
    let focused = h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with("command-search")));
    assert!(focused, "S focuses the command search");
    app(&mut h).search = "dimensioni princ".into();
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("primary"));
    // A tab of another workspace.
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with("command-search")));
    app(&mut h).search = "esporta".into();
    settle(&mut h);
    assert_eq!(h.query_all_by_label("Esporta").count(), 2, "both Esporta tabs (Disegno, 3D) are listed");
    // A Settings page.
    app(&mut h).search = "navigazione".into();
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.settings_open);
    assert_eq!(a.settings_page, Page::Navigation);
}

#[test]
fn settings_survive_a_restart() {
    // eframe stores settings with `ron` (native file) or as a `ron` string in
    // localStorage (web): the same round trip as a restart.
    let s = Settings {
        lang: Lang::De,
        theme: ThemeMode::Dark,
        ui_scale: 1.25,
        wheel: WheelMode::Pan,
        bottom_open: true,
        ..Settings::default()
    };
    let text = ron::to_string(&s).unwrap();
    let back: Settings = ron::from_str(&text).unwrap();
    assert_eq!(back, s);
    // Settings written by U0 (no wheel field) still load.
    let old = text.replace(",wheel:Pan", "");
    assert_ne!(old, text);
    let back: Settings = ron::from_str(&old).unwrap();
    assert_eq!(back.wheel, WheelMode::Zoom);
    assert_eq!(back.lang, Lang::De);
}

#[test]
fn the_english_interface_is_english() {
    let settings = Settings { lang: Lang::En, ..Settings::default() };
    let mut h = with_project(Vec2::new(1650.0, 962.0), settings);
    app(&mut h).open_command("primary");
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::Heading, "Primary dimensions");
    for label in ["Start", "Frame", "Head angle", "Fit view"] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    assert!(h.query_by_label("Dimensioni principali").is_none());
    // Starter projects follow the language too.
    let a = app(&mut h);
    assert!(a.starters.iter().any(|s| s.1 == "Road"), "{:?}", a.starters);
    a.settings.lang = Lang::Fr;
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.starters.iter().any(|s| s.1 == "Route"), "{:?}", a.starters);
    h.get_by_role_and_label(egui::Role::Heading, "Dimensions principales");
}

#[test]
fn metal_starter_cards_follow_all_six_languages() {
    let mut h = with_project(Vec2::new(1650.0, 962.0), Settings::default());
    for (lang, expected) in [
        (Lang::It, "Gravel in alluminio M"),
        (Lang::En, "Aluminium gravel M"),
        (Lang::De, "Aluminium-Gravelbike M"),
        (Lang::Es, "Gravel de aluminio M"),
        (Lang::Fr, "Gravel en aluminium M"),
        (Lang::Pt, "Gravel em alumínio M"),
    ] {
        app(&mut h).settings.lang = lang;
        settle(&mut h);
        let cards = &app(&mut h).starters;
        let (_, label, help) = cards.iter().find(|card| card.0 == "metal_aluminium_gravel_m").unwrap();
        assert_eq!(label, expected);
        assert_eq!(help, lang.t("metalStarter.aluminium_gravelHelp"));
        assert_eq!(cards.iter().filter(|card| card.0.starts_with("metal_")).count(), 18);
        app(&mut h).new_from_starter("metal_aluminium_gravel_m");
        assert_eq!(app(&mut h).doc_name(), expected);
        assert!(app(&mut h).toasts.last().unwrap().text.ends_with(expected));
    }
}

#[test]
fn u1_screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let size = Vec2::new(1650.0, 962.0);
    let mut shots = Vec::new();
    for dark in [false, true] {
        let theme = if dark { ThemeMode::Dark } else { ThemeMode::Light };
        let name = if dark { "dark" } else { "light" };
        // Start page.
        let mut h = harness(size, Settings { theme, ..Settings::default() }, true);
        settle(&mut h);
        shots.push((format!("{dir}/u1-start-{name}.png"), h.render().expect("render")));
        // Document tabs: three projects, one with unsaved changes.
        app(&mut h).open_sample();
        app(&mut h).new_from_starter("road");
        app(&mut h).new_from_starter("gravel");
        {
            let a = app(&mut h);
            a.open_command("primary");
            a.panel_mut().unwrap().draft[0] = "402".into();
            a.apply_panel();
        }
        settle(&mut h);
        shots.push((format!("{dir}/u1-tabs-{name}.png"), h.render().expect("render")));
        // Command search.
        h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with("command-search")));
        app(&mut h).search = "sterzo".into();
        settle(&mut h);
        shots.push((format!("{dir}/u1-search-{name}.png"), h.render().expect("render")));
        app(&mut h).search.clear();
        h.ctx.memory_mut(|m| m.surrender_focus(egui::Id::NULL.with("command-search")));
        // Zoomed canvas.
        app(&mut h).close_panel();
        settle(&mut h);
        wheel(&mut h, Pos2::new(1000.0, 330.0), Vec2::new(0.0, 4.0), MouseWheelUnit::Line, MouseWheelSource::Wheel);
        settle(&mut h);
        shots.push((format!("{dir}/u1-zoomed-{name}.png"), h.render().expect("render")));
        // Settings: General (six languages) and Navigation.
        app(&mut h).settings_open = true;
        app(&mut h).settings_page = Page::Navigation;
        settle(&mut h);
        shots.push((format!("{dir}/u1-settings-navigation-{name}.png"), h.render().expect("render")));
        app(&mut h).settings_page = Page::Shortcuts;
        settle(&mut h);
        shots.push((format!("{dir}/u1-settings-shortcuts-{name}.png"), h.render().expect("render")));
        app(&mut h).settings_open = false;
        // The unsaved-changes question.
        let i = app(&mut h).active;
        app(&mut h).request_close(i);
        settle(&mut h);
        shots.push((format!("{dir}/u1-close-question-{name}.png"), h.render().expect("render")));
    }
    // English and German interfaces.
    for (lang, code) in [(Lang::En, "en"), (Lang::De, "de")] {
        let mut h = harness(size, Settings { lang, theme: ThemeMode::Light, ..Settings::default() }, true);
        settle(&mut h);
        shots.push((format!("{dir}/u1-start-{code}.png"), h.render().expect("render")));
        app(&mut h).open_sample();
        app(&mut h).open_command("primary");
        settle(&mut h);
        shots.push((format!("{dir}/u1-progetto-{code}.png"), h.render().expect("render")));
        app(&mut h).settings_open = true;
        app(&mut h).settings_page = Page::General;
        settle(&mut h);
        shots.push((format!("{dir}/u1-settings-general-{code}.png"), h.render().expect("render")));
    }
    // The 150 % fix: the dimension pill beside the head-tube handle.
    for (w, hgt) in [(1366.0, 768.0), (1650.0, 962.0)] {
        let mut h = harness(Vec2::new(w, hgt), Settings { ui_scale: 1.5, theme: ThemeMode::Light, ..Settings::default() }, true);
        h.step();
        app(&mut h).open_sample();
        app(&mut h).open_command("primary");
        settle(&mut h);
        shots.push((format!("{dir}/u1-scale150-{w}x{hgt}.png"), h.render().expect("render")));
    }
    for (path, img) in shots {
        img.save(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    }
}

/// #202: the Settings window lists its pages in the design's groups and finds a
/// setting by any word of its label, in the interface language or in English.
#[test]
fn settings_search_finds_a_setting_in_two_languages() {
    for (lang, query, page, label) in [
        (Lang::It, "accento", Page::Appearance, "Colore di accento"),
        (Lang::En, "recent projects", Page::Privacy, "Clear recent projects"),
        (Lang::De, "rohr", Page::Catalogs, "Rohrkatalog"),
    ] {
        let mut h = with_project(Vec2::new(1650.0, 962.0), Settings { lang, ..Settings::default() });
        app(&mut h).settings_open = true;
        settle(&mut h);
        // ⌘F puts the cursor in the search box.
        h.key_press_modifiers(Modifiers::COMMAND, Key::F);
        settle(&mut h);
        assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with("settings-search"))), "{lang:?}: ⌘F focuses the search");
        app(&mut h).settings_query = query.into();
        settle(&mut h);
        assert_eq!(app(&mut h).settings_page, page, "{lang:?} {query}");
        assert!(h.query_all_by_label(label).count() >= 1, "{lang:?}: {label} shown");
        // Esc clears the search first, then closes.
        app(&mut h).settings_query.clear();
        settle(&mut h);
        assert!(app(&mut h).settings_open);
    }
    // The group headings and the new pages without a search.
    let mut h = with_project(Vec2::new(1650.0, 962.0), Settings { lang: Lang::En, ..Settings::default() });
    app(&mut h).settings_open = true;
    settle(&mut h);
    for page in ["Drawing and dimensions", "Catalogs", "Privacy", "Shortcuts"] {
        assert!(h.query_by_label(page).is_some(), "{page} listed");
    }
    // The command search also finds a page by one of its rows.
    let hits = bikecraft_egui::commands::search("accent colour", Lang::En, 8);
    assert!(hits.iter().any(|hit| matches!(hit, bikecraft_egui::commands::Hit::Setting(Page::Appearance))));
}
