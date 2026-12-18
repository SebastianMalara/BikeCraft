//! Panels and layout on the real app frame, headless: each opening of the
//! parameter panel starts at its first field, a workspace's panel does not
//! follow the user into another workspace, the panels fit their content above
//! the footer, Project tree labels and form labels can always be read in full,
//! and the phone layout keeps Start and the project view usable.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::Settings;
use bikecraft_ui_kit::panels;
use egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, Pos2, Rect, TouchPhase, Vec2};
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::Harness;

type State = Option<BikeCraftApp>;

fn harness(size: Vec2) -> Harness<'static, State> {
    harness_with(size, false)
}

fn harness_with(size: Vec2, render: bool) -> Harness<'static, State> {
    harness_in(size, Lang::En, render)
}

fn harness_in(size: Vec2, lang: Lang, render: bool) -> Harness<'static, State> {
    let settings = Settings { lang, theme: bikecraft_egui::settings::ThemeMode::Light, ..Settings::default() };
    let builder = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12);
    let builder = if render { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
            app.ui(ui);
        },
        None,
    );
    h.step();
    h
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..4 {
        h.step();
    }
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn project(size: Vec2, starter: &str) -> Harness<'static, State> {
    let mut h = harness(size);
    app(&mut h).new_from_starter(starter);
    settle(&mut h);
    h
}

fn run(h: &mut Harness<'static, State>, id: &str) {
    let ctx = h.ctx.clone();
    app(h).run_command(id, &ctx);
    settle(h);
}

fn wheel(h: &mut Harness<'static, State>, at: Pos2, dy: f32) {
    h.event(Event::PointerMoved(at));
    h.step();
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: Vec2::new(0.0, dy),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    settle(h);
}

/// The side panel on screen.
fn params(h: &mut Harness<'static, State>) -> Rect {
    app(h).probe.layout.and_then(|l| l.params).expect("parameter panel")
}

/// The panel's scrolling body: below the header, above the footer.
fn body(panel: Rect) -> Rect {
    Rect::from_min_max(
        Pos2::new(panel.left(), panel.top() + panels::HEADER_HEIGHT),
        Pos2::new(panel.right(), panel.bottom() - panels::FOOTER_HEIGHT),
    )
}

/// Screen boxes of the accessible nodes labelled `label` inside `area` horizontally.
fn boxes(h: &Harness<'static, State>, label: &str, area: Rect) -> Vec<Rect> {
    h.query_all_by_label(label)
        .filter(|n| n.accesskit_node().role() != egui::Role::Region)
        .map(|n| n.rect())
        .filter(|r| r.center().x > area.left() && r.center().x < area.right())
        .collect()
}

/// The label of the open form's first row that draws a labelled control.
fn first_row(h: &mut Harness<'static, State>) -> String {
    let form = app(h).form().expect("form panel");
    form.fields
        .iter()
        .find(|f| !f.label.is_empty() && !matches!(f.kind, bikecraft_egui::forms::Kind::Heading))
        .map(|f| f.label.clone())
        .expect("a labelled row")
}

#[test]
fn every_opening_starts_with_its_first_field_in_view() {
    let mut h = project(Vec2::new(1440.0, 900.0), "road");
    run(&mut h, "standard_dims");
    let panel = params(&mut h);
    let first = first_row(&mut h);
    assert!(boxes(&h, &first, panel).iter().any(|r| body(panel).contains_rect(*r)), "{first} visible on opening");
    // Scroll the inspector to its end: its first row leaves the body.
    for _ in 0..6 {
        wheel(&mut h, body(panel).center(), -600.0);
    }
    let panel = params(&mut h);
    assert!(!boxes(&h, &first, panel).iter().any(|r| body(panel).contains_rect(*r)), "{first} scrolled away");
    // Another inspector, without closing the first one: back at the top.
    run(&mut h, "drawing_settings");
    let panel = params(&mut h);
    let first = first_row(&mut h);
    assert!(boxes(&h, &first, panel).iter().any(|r| body(panel).contains_rect(*r)), "{first} visible after a command change");
    // Closing and reopening the same command starts at the top too.
    for _ in 0..6 {
        wheel(&mut h, body(panel).center(), -600.0);
    }
    app(&mut h).close_panel();
    settle(&mut h);
    run(&mut h, "drawing_settings");
    let panel = params(&mut h);
    assert!(boxes(&h, &first, panel).iter().any(|r| body(panel).contains_rect(*r)), "{first} visible on reopening");
}

#[test]
fn a_workspace_panel_closes_when_its_workspace_is_left() {
    let mut h = project(Vec2::new(1440.0, 900.0), "road");
    run(&mut h, "export_reports");
    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("export_reports"));
    // Click the Drawing workspace on the ribbon.
    h.get_by_role_and_label(egui::Role::Tab, "Drawing").click();
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(bikecraft_egui::commands::WORKSPACES[a.workspace].id, "disegno");
    assert!(a.panel().is_none(), "the 3D report panel closed with its workspace");
    assert!(a.probe.layout.is_some_and(|l| l.params.is_none()) && a.probe.window.is_none(), "nothing drawn over the sheet");

    // A Progetto panel with typed values waits hidden and comes back with Progetto.
    run(&mut h, "primary");
    app(&mut h).panel_mut().unwrap().draft[0] = "401".into();
    assert!(app(&mut h).panel_pending());
    h.get_by_role_and_label(egui::Role::Tab, "Drawing").click();
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.panel().is_some_and(|p| p.cmd == "primary"), "typed values are kept");
    assert!(a.probe.layout.is_some_and(|l| l.params.is_none()), "but the panel is hidden in Drawing");
    h.get_by_role_and_label(egui::Role::Tab, "Project").click();
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.probe.layout.is_some_and(|l| l.params.is_some()), "back in Project, the panel shows again");
    assert_eq!(a.panel().unwrap().draft[0], "401");

    // Progetto's 3D view keeps a 3D panel open from its own view bar.
    let a = app(&mut h);
    a.close_panel();
    a.view3d = true;
    a.open_command("measure3d");
    settle(&mut h);
    assert!(app(&mut h).probe.layout.is_some_and(|l| l.params.is_some()), "measure in Progetto's 3D view");
}

/// The open panel on screen: the side panel or the form window.
fn open_panel(h: &mut Harness<'static, State>) -> Rect {
    let a = app(h);
    a.probe.window.or(a.probe.layout.and_then(|l| l.params)).expect("an open panel")
}

/// Every labelled node on screen with its box.
fn labelled(h: &Harness<'static, State>) -> Vec<(String, Rect)> {
    // Structural groups and live regions have no painted rectangle of their own.
    h.query_all(By::new().predicate(|n| n.bounding_box().is_some() && n.label().is_some_and(|l| !l.is_empty())))
        .map(|n| (n.accesskit_node().label().unwrap_or_default(), n.rect()))
        .collect()
}

/// Labelled nodes whose box starts in `body` and runs past its bottom: text or
/// controls the footer cuts through. Labels already on screen before the panel
/// opened, and the drawing's readings and handles (the canvas behind a window),
/// are not the panel's.
fn cut_by_footer(h: &mut Harness<'static, State>, panel: Rect, body: Rect, before: &[(String, Rect)]) -> Vec<(String, Rect)> {
    let a = app(h);
    let canvas: Vec<Rect> = a.probe.readings.iter().map(|(_, r)| *r).chain(a.probe.handles.iter().copied()).collect();
    labelled(h)
        .into_iter()
        .filter(|(label, _)| !before.iter().any(|(b, _)| b == label))
        .filter(|(_, r)| !canvas.iter().any(|c| c.expand(2.0).contains(r.center())))
        .filter(|(_, r)| r.left() >= panel.left() - 1.0 && r.right() <= panel.right() + 1.0)
        .filter(|(_, r)| r.top() >= body.top() && r.top() < body.bottom() - 1.0 && r.bottom() > body.bottom() + 1.0)
        .collect()
}

#[test]
fn panels_open_with_their_last_row_above_the_footer() {
    for size in [Vec2::new(1440.0, 900.0), Vec2::new(1280.0, 800.0), Vec2::new(1024.0, 768.0)] {
        for starter in ["blank", "road"] {
            let mut h = project(size, starter);
            // Every panel on Road; the ones the issue names on Blank too.
            let cmds: Vec<&str> = if starter == "road" {
                std::iter::once("primary").chain(bikecraft_egui::forms::commands()).collect()
            } else {
                vec!["primary", "assisted_fit", "steering", "drive_wizard"]
            };
            for cmd in cmds {
                app(&mut h).close_panel();
                settle(&mut h);
                let before = labelled(&h);
                run(&mut h, cmd);
                if app(&mut h).panel().is_none() {
                    continue;
                }
                let panel = open_panel(&mut h);
                let body = body(panel);
                let at = format!("{cmd} on {starter} at {}x{}", size.x, size.y);
                let content = app(&mut h).panel().and_then(|p| p.measured);
                if content.is_none_or(|height| height <= panel.height() + 1.0) {
                    // When the content fits, nothing is cut by
                    // the footer, so the last row reads in full.
                    let cut = cut_by_footer(&mut h, panel, body, &before);
                    assert!(cut.is_empty(), "{at}: the footer cuts {cut:?} ({panel:?})");
                } else {
                    // At its cap the body scrolls; the panel still uses the room it has.
                    assert!(panel.height() >= 300.0, "{at}: capped panel too short ({panel:?})");
                }
                if cmd == "primary" {
                    // Every input of Primary dimensions, F (BB drop) included, is in view.
                    for label in ["Reach", "Stack", "BB drop"] {
                        let r = boxes(&h, label, panel);
                        assert!(r.iter().any(|r| body.contains_rect(*r)), "{at}: {label} in view ({r:?}, body {body:?})");
                    }
                }
            }
        }
    }
}

#[test]
fn expanded_drawings_leave_a_full_field_at_minimum_card_size() {
    for (command, key, label) in [("primary", "diagram_open", "Reach"), ("chainstays", "tube_diagram_open", "Diameter")] {
        let mut h = project(Vec2::new(1650.0, 962.0), "road");
        let a = app(&mut h);
        let mut prefs = a.prefs();
        prefs.card.size = Some([248.0, 410.0]); // A saved minimum from the previous build.
        a.set_prefs(prefs);
        a.settings.flags.insert(key.to_owned(), true);
        run(&mut h, command);
        let card = params(&mut h);
        assert!(card.height() > 410.0);
        let input = h
            .query_all_by_role_and_label(egui::Role::TextInput, label)
            .map(|n| n.rect())
            .find(|rect| rect.left() >= card.left() && rect.right() <= card.right())
            .expect("field in the card");
        assert!(input.top() >= card.top() + panels::HEADER_HEIGHT);
        assert!(input.bottom() <= card.bottom() - panels::FOOTER_HEIGHT - 6.0, "{command}: {input:?} clipped by {card:?}");
    }
}

/// Hover a node long enough for its tooltip.
fn hover_for_tooltip(h: &mut Harness<'static, State>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    for _ in 0..50 {
        h.step();
    }
}

#[test]
fn shortened_tree_labels_show_in_full_on_hover() {
    let mut h = project(Vec2::new(1440.0, 900.0), "road");
    let tree = app(&mut h).probe.layout.and_then(|l| l.tree).expect("project tree");
    for full in ["Horizontal front-centre", "Direct chainstay length"] {
        let row = h
            .query_all(By::new().predicate(move |n| n.label().is_some_and(|l| l.starts_with(full))))
            .map(|n| n.rect())
            .find(|r| tree.contains_rect(*r))
            .unwrap_or_else(|| panic!("tree row {full}"));
        assert!(h.query_by_label(full).is_none(), "no tooltip before hovering {full}");
        hover_for_tooltip(&mut h, row.left_center() + Vec2::new(60.0, 0.0));
        assert!(h.query_by_label(full).is_some(), "the shortened row {full} shows its full label on hover");
        hover_for_tooltip(&mut h, Pos2::new(800.0, 500.0));
    }
}

#[test]
fn drawing_form_labels_use_the_row_width() {
    let mut h = project(Vec2::new(1440.0, 900.0), "road");
    let mut checked = 0;
    for cmd in ["export_csv", "standard_dims", "visible_parts", "drawing_settings", "multi_sheet", "export_svg", "export_pdf"] {
        app(&mut h).close_panel();
        settle(&mut h);
        run(&mut h, cmd);
        let Some(form) = app(&mut h).form() else { continue };
        let panel = open_panel(&mut h);
        for f in form.fields.iter().filter(|f| matches!(f.kind, bikecraft_egui::forms::Kind::Check) && !f.label.is_empty()) {
            let Some(label) = h
                .query_all(By::new().role(egui::accesskit::Role::Label).label(&f.label))
                .map(|n| n.rect())
                .find(|r| panel.contains_rect(*r) && body(panel).contains_rect(*r))
            else {
                continue;
            };
            // The label runs up to the checkbox at the end of the row.
            let room = panel.right() - 12.0 - label.right();
            assert!(room <= 48.0, "{cmd}: '{}' stops {room} pt before the row's end ({label:?} in {panel:?})", f.label);
            checked += 1;
        }
    }
    assert!(checked >= 5, "checked {checked} checkbox rows");
}

/// #267: every inspector at its minimum width, in Italian and English: nothing
/// runs past the panel's edge, every row label shows in full (wrapped, never
/// cut) and every choice shows its whole chosen value.
#[test]
fn inspectors_wrap_at_their_minimum_width() {
    use bikecraft_egui::forms::Kind;
    use bikecraft_ui_kit::theme::{self, size};
    use egui::accesskit::Role;
    for lang in [Lang::It, Lang::En] {
        let mut h = harness_in(Vec2::new(1440.0, 2000.0), lang, false);
        app(&mut h).new_from_starter("road");
        settle(&mut h);
        // Dropout plates (Fit plate, Export DXF and its note) and per-side chainstays.
        run(&mut h, "rear_triangle");
        app(&mut h).form_action("seed");
        run(&mut h, "chainstays");
        app(&mut h).form_instant("per_side", "true");
        settle(&mut h);
        let (mut rows, mut choices) = (0, 0);
        for cmd in std::iter::once("primary").chain(bikecraft_egui::forms::commands()) {
            app(&mut h).close_panel();
            settle(&mut h);
            run(&mut h, cmd);
            // Each workspace remembers its own panel width.
            let mut prefs = app(&mut h).prefs();
            prefs.params_width = panels::PARAMS.min;
            app(&mut h).set_prefs(prefs);
            settle(&mut h);
            let form = app(&mut h).form().unwrap_or_default();
            if form.window || app(&mut h).panel().is_none() {
                continue;
            }
            let panel = params(&mut h);
            let at = format!("{cmd} ({lang:?})");
            assert!(panel.width() <= panels::PARAMS.min + 0.5, "{at}: panel at its minimum width ({panel:?})");
            if cmd == "rear_triangle" {
                for key in ["fit_plate", "export_dxf"] {
                    let label = &form.field(key).expect("plate action").label;
                    let r = h.get_by_role_and_label(egui::Role::Button, label).rect();
                    assert!(r.left() >= panel.left() && r.right() <= panel.right(), "{at}: {label} outside {panel:?}");
                }
                let note = app(&mut h).lang().t("rear.plate.generic");
                assert!(h.get_by_label(note).rect().right() <= panel.right(), "{at}: note clipped");
            }
            let canvas: Vec<Rect> = {
                let a = app(&mut h);
                a.probe.readings.iter().map(|(_, r)| *r).chain(a.probe.handles.iter().copied()).collect()
            };
            for (label, r) in labelled(&h) {
                let inside = r.left() >= panel.left() && r.left() < panel.right() && r.top() >= panel.top() && r.top() < panel.bottom();
                if inside && !canvas.iter().any(|c| c.expand(2.0).contains(r.center())) {
                    assert!(r.right() <= panel.right() + 0.5, "{at}: '{label}' runs past the panel edge ({r:?} in {panel:?})");
                }
            }
            for f in form.fields.iter().filter(|f| !f.label.is_empty()) {
                if !matches!(f.kind, Kind::Number { .. } | Kind::Choice(_) | Kind::Text | Kind::Check) {
                    continue;
                }
                let found = h
                    .query_all(By::new().role(Role::Label).label(&f.label))
                    .map(|n| n.rect())
                    .find(|r| r.left() >= panel.left() && r.right() <= panel.right());
                let Some(r) = found else { continue };
                let need = h.ctx.fonts_mut(|fonts| {
                    fonts.layout(f.label.clone(), theme::font(size::FONT_LABEL), egui::Color32::WHITE, r.width()).size().y
                });
                assert!(r.height() + 0.5 >= need, "{at}: '{}' is cut ({r:?}, needs {need} pt)", f.label);
                rows += 1;
            }
            for n in h.query_all(By::new().role(Role::ComboBox)) {
                let r = n.rect();
                if r.left() >= panel.left() && r.left() < panel.right() {
                    let value = n.accesskit_node().value().unwrap_or_default();
                    assert!(!value.ends_with('…'), "{at}: chosen value cut to '{value}'");
                    choices += 1;
                }
            }
        }
        assert!(rows > 150 && choices > 20, "{lang:?}: checked {rows} rows, {choices} choices");
    }
}

const PHONE: Vec2 = Vec2::new(390.0, 844.0);

/// The clickable things of the app bar (buttons, tabs, menus, the search field).
fn bar_controls(h: &Harness<'static, State>) -> Vec<(String, Rect)> {
    use egui::accesskit::Role;
    h.query_all(By::new().predicate(|n| matches!(n.role(), Role::Button | Role::Tab | Role::ComboBox | Role::TextInput)))
        .map(|n| (n.accesskit_node().label().unwrap_or_default(), n.rect()))
        .filter(|(_, r)| r.bottom() <= bikecraft_ui_kit::theme::size::APP_BAR_HEIGHT + 1.0 && r.width() > 0.0)
        .collect()
}

/// The app bar's controls stay on screen and never sit on one another.
fn assert_bar_fits(h: &Harness<'static, State>, at: &str) {
    let controls = bar_controls(h);
    assert!(controls.len() >= 4, "{at}: app bar controls {controls:?}");
    for (i, (a, ra)) in controls.iter().enumerate() {
        assert!(ra.left() >= -0.5 && ra.right() <= PHONE.x + 0.5, "{at}: '{a}' off screen {ra:?}");
        for (b, rb) in &controls[i + 1..] {
            let overlap = ra.intersect(*rb);
            // The close × lies inside its own tab: that nesting is by design.
            let nested = ra.contains_rect(*rb) || rb.contains_rect(*ra);
            assert!(nested || overlap.width() <= 1.0 || overlap.height() <= 1.0, "{at}: '{a}' {ra:?} overlaps '{b}' {rb:?}");
        }
    }
}

#[test]
fn the_phone_layout_keeps_start_and_the_project_usable() {
    // Start at phone width: the rail keeps its icons and the cards one readable column.
    let mut h = harness(PHONE);
    settle(&mut h);
    assert_bar_fits(&h, "Start");
    let blank = h.get_by_label("Blank project").rect();
    assert!(blank.width() >= 280.0 && blank.right() <= PHONE.x, "Blank project card {blank:?}");
    let road = h.query_all_by_label("Road").map(|n| n.rect()).find(|r| r.top() > 36.0).expect("Road starter card");
    assert!(road.width() >= 280.0 && road.right() <= PHONE.x, "Road starter card {road:?}");
    let open = h
        .query_all(By::new().predicate(|n| n.label().is_some_and(|l| l.starts_with("Open"))))
        .map(|n| n.rect())
        .find(|r| r.left() < 60.0 && r.top() > 36.0)
        .expect("Open on the rail");
    assert!(open.right() <= 60.0, "the rail keeps to its icons ({open:?})");

    // Road opened at 1280 × 800, then the same page at phone width.
    h.set_size(Vec2::new(1280.0, 800.0));
    app(&mut h).new_from_starter("road");
    settle(&mut h);
    h.set_size(PHONE);
    settle(&mut h);
    assert_bar_fits(&h, "project");
    let tab = app(&mut h).probe.doc_tabs.first().copied().expect("the project tab");
    assert!(tab.width() >= 80.0, "the project tab keeps room for its name ({tab:?})");
    // The ribbon: every workspace and tab control is on screen; the tabs open from a menu.
    for n in h.query_all(By::new().role(egui::accesskit::Role::Tab)) {
        let r = n.rect();
        assert!(r.right() <= PHONE.x + 0.5, "'{}' cut off at {r:?}", n.accesskit_node().label().unwrap_or_default());
    }
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Frame").click();
    settle(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::Tab, "Rider").click();
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(bikecraft_egui::commands::tabs(bikecraft_egui::commands::WORKSPACES[a.workspace].env)[a.tabs[a.workspace]], "ciclista");

    // Exporting: the PDF panel docks across the phone with its buttons on screen.
    run(&mut h, "export_pdf");
    let panel = params(&mut h);
    assert!(Rect::from_min_size(Pos2::ZERO, PHONE).contains_rect(panel), "export panel {panel:?}");
    let done = h.get_by_label("Done").rect();
    assert!(panel.contains_rect(done), "Done {done:?} in {panel:?}");
    assert_bar_fits(&h, "export");
}

/// With `BIKECRAFT_SHOTS=<dir>`, the proof shots of the panels and layout fixes
/// (needs a GPU adapter).
#[test]
fn panels_screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut shots = Vec::new();
    let desk = Vec2::new(1440.0, 900.0);
    let open = |size: Vec2, starter: &str| {
        let mut h = harness_with(size, true);
        app(&mut h).new_from_starter(starter);
        settle(&mut h);
        h
    };
    // #185: panels on opening.
    for (cmd, starter, size) in [
        ("primary", "road", desk),
        ("primary", "road", Vec2::new(1024.0, 768.0)),
        ("assisted_fit", "road", desk),
        ("steering", "blank", desk),
        ("drive_wizard", "blank", desk),
    ] {
        let mut h = open(size, starter);
        run(&mut h, cmd);
        shots.push((format!("{dir}/185-{cmd}-{}x{}.png", size.x, size.y), h.render().expect("render")));
    }
    // #213: Drawing settings after scrolling Standard dimensions; the 3D report, then Drawing.
    let mut h = open(desk, "road");
    run(&mut h, "standard_dims");
    let panel = params(&mut h);
    for _ in 0..6 {
        wheel(&mut h, body(panel).center(), -600.0);
    }
    run(&mut h, "drawing_settings");
    shots.push((format!("{dir}/213-settings-after-scroll.png"), h.render().expect("render")));
    run(&mut h, "export_reports");
    h.get_by_role_and_label(egui::Role::Tab, "Drawing").click();
    settle(&mut h);
    shots.push((format!("{dir}/213-report-then-drawing.png"), h.render().expect("render")));
    // #197: hovering a shortened tree label.
    let mut h = open(desk, "road");
    let tree = app(&mut h).probe.layout.and_then(|l| l.tree).expect("tree");
    let row = h
        .query_all(By::new().predicate(|n| n.label().is_some_and(|l| l.starts_with("Horizontal front-centre"))))
        .map(|n| n.rect())
        .find(|r| tree.contains_rect(*r))
        .expect("row");
    hover_for_tooltip(&mut h, row.left_center() + Vec2::new(60.0, 0.0));
    shots.push((format!("{dir}/197-tree-hover.png"), h.render().expect("render")));
    // #215: the construction table and Visible parts.
    for cmd in ["export_csv", "visible_parts"] {
        let mut h = open(desk, "road");
        run(&mut h, cmd);
        shots.push((format!("{dir}/215-{cmd}.png"), h.render().expect("render")));
    }
    // #187: phone Start, the project resized to phone, its tab menu and the PDF export.
    let mut h = harness_with(PHONE, true);
    settle(&mut h);
    shots.push((format!("{dir}/187-phone-start.png"), h.render().expect("render")));
    h.set_size(Vec2::new(1280.0, 800.0));
    app(&mut h).new_from_starter("road");
    settle(&mut h);
    h.set_size(PHONE);
    settle(&mut h);
    shots.push((format!("{dir}/187-phone-project.png"), h.render().expect("render")));
    if h.query_by_role_and_label(egui::accesskit::Role::ComboBox, "Frame").is_some() {
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Frame").click();
        settle(&mut h);
        shots.push((format!("{dir}/187-phone-tab-menu.png"), h.render().expect("render")));
        h.key_press(egui::Key::Escape);
        settle(&mut h);
    }
    run(&mut h, "export_pdf");
    shots.push((format!("{dir}/187-phone-export.png"), h.render().expect("render")));
    for (path, img) in shots {
        img.save(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    }
}

/// #267 and #268 screenshots (`BIKECRAFT_SHOTS=<dir>`): Italian inspectors at
/// their minimum width, and the 3D card of a frame the model cannot build yet.
#[test]
fn wrap_screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = harness_in(Vec2::new(1650.0, 962.0), Lang::It, true);
    app(&mut h).new_from_starter("road");
    settle(&mut h);
    let narrow = |h: &mut Harness<'static, State>| {
        let mut prefs = app(h).prefs();
        prefs.params_width = panels::PARAMS.min;
        app(h).set_prefs(prefs);
        settle(h);
    };
    let mut shots = Vec::new();
    run(&mut h, "chainstays");
    narrow(&mut h);
    shots.push((format!("{dir}/267-chainstays-it.png"), h.render().expect("render")));
    app(&mut h).form_instant("per_side", "true");
    app(&mut h).form_select("side", "left".into());
    settle(&mut h);
    shots.push((format!("{dir}/267-chainstays-per-side-it.png"), h.render().expect("render")));
    run(&mut h, "rear_triangle");
    app(&mut h).form_action("seed");
    narrow(&mut h);
    let panel = params(&mut h);
    wheel(&mut h, body(panel).center(), -2000.0);
    shots.push((format!("{dir}/267-rear-triangle-end-it.png"), h.render().expect("render")));
    // Sliding dropouts and a seat sleeve, in the 3D workspace.
    let a = app(&mut h);
    let i = a.form().unwrap().fields.iter().position(|f| f.key == "mode").unwrap();
    a.panel_mut().unwrap().draft[i] = "slider".to_owned();
    assert!(a.apply_panel());
    a.open_command("sleeves");
    let form = a.form().unwrap();
    for (key, text) in [("seat_sleeve.on", "true"), ("seat_sleeve.length_mm", "80")] {
        let i = form.fields.iter().position(|f| f.key == key).unwrap();
        a.panel_mut().unwrap().draft[i] = text.to_owned();
    }
    assert!(a.apply_panel());
    a.close_panel();
    a.workspace = 2;
    settle(&mut h);
    shots.push((format!("{dir}/268-cad-card-it.png"), h.render().expect("render")));
    for (path, img) in shots {
        img.save(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    }
}

#[test]
fn size_run_cancel_and_one_step_creation_preserve_the_base() {
    let mut h = project(Vec2::new(1280., 720.), "metal_endurance_road_m");
    let base = app(&mut h).doc().document.clone();
    let start = app(&mut h).doc().history.current();
    run(&mut h, "size_run");
    assert!(app(&mut h).probe.window.is_some());
    h.get_by_role_and_label(egui::Role::Button, "Cancel").click();
    settle(&mut h);
    assert_eq!(app(&mut h).doc().history.current(), start);
    assert_eq!(app(&mut h).doc().document, base);
    run(&mut h, "size_run");
    h.get_by_role_and_label(egui::Role::Button, "Create 4 sizes").click();
    settle(&mut h);
    let a = app(&mut h);
    let saved = a.doc().document.clone();
    assert_eq!(a.doc().history.current(), start + 1);
    assert_eq!(bikecraft_core::size_run::active(&saved).unwrap()["label"], "M");
    a.go_to(start);
    assert_eq!(a.doc().document, base);
    a.go_to(start + 1);
    assert_eq!(a.doc().document, saved);
    let bytes = bikecraft_host::project::save(&saved);
    let reopened = bikecraft_host::project::open(&bytes, a.engine.resources()).unwrap();
    assert!(bikecraft_host::json::same(&saved, &reopened));
}

#[test]
fn size_run_accepts_the_first_override_and_resets_it_on_reopen() {
    let mut h = project(Vec2::new(1650., 962.), "metal_endurance_road_l");
    for reset in [false, true] {
        run(&mut h, "size_run");
        h.key_press(egui::Key::Enter);
        settle(&mut h);
        if reset {
            h.get_by_role_and_label(egui::Role::Button, "Reset to rule").click();
        } else {
            h.get_by_role_and_label(egui::Role::CheckBox, "Stack").click();
        }
        settle(&mut h);
        let start = app(&mut h).doc().history.current();
        h.get_by_role_and_label(egui::Role::Button, "Create 4 sizes").click();
        settle(&mut h);
        let a = app(&mut h);
        assert_eq!(a.doc().history.current(), start + 1);
        let row = &a.doc().document["size_family"]["rules"]["rows"]["-2"];
        assert_eq!(row["stack"].is_null(), reset);
        assert_eq!(row["reset"], serde_json::json!([]));
    }
}

#[test]
fn size_run_asks_for_missing_custom_frame_inputs() {
    let mut h = harness(Vec2::new(1650., 962.));
    app(&mut h).open_sample();
    settle(&mut h);
    run(&mut h, "size_run");
    h.get_by_label("Enter the base size and choose a family or enter the steps in mm.");
}

#[test]
fn configure_keeps_cadence_clear_of_the_scale_at_laptop_widths() {
    for lang in [Lang::It, Lang::En] {
        for width in [900., 1280.] {
            let mut h = harness_in(Vec2::new(width, 800.), lang, false);
            app(&mut h).open_sample();
            run(&mut h, "drive_wizard");
            let cadence = h.get_by_label(lang.t("driveConfig.cadence")).rect();
            let gain = h.get_by_label(lang.t("driveConfig.scale.gain")).rect();
            assert!(cadence.left() >= gain.right() || cadence.top() >= gain.bottom(), "{lang:?} {width} {cadence:?} {gain:?}");
            assert!(cadence.right() <= app(&mut h).probe.window.unwrap().right());
        }
    }
}

#[test]
fn size_run_duplicate_can_be_corrected_without_refocusing() {
    let mut h = project(Vec2::new(1650., 962.), "metal_endurance_road_m");
    run(&mut h, "size_run");
    h.key_press(egui::Key::ArrowDown);
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::TextInput, "Size").click();
    settle(&mut h);
    h.event(Event::Text("M".into()));
    settle(&mut h);
    h.get_by_label("Duplicate or invalid size. Choose a unique name.");
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    h.event(Event::Text("53".into()));
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::Button, "Create 4 sizes").click();
    settle(&mut h);
    assert_eq!(app(&mut h).doc().document["size_family"]["rules"]["rows"]["-1"]["label"], "53");
}

#[test]
fn size_run_arrows_reveal_the_selected_size_on_a_short_screen() {
    let mut h = project(Vec2::new(640., 360.), "metal_endurance_road_m");
    run(&mut h, "size_run");
    h.key_press(egui::Key::ArrowDown);
    for _ in 0..24 {
        h.step();
    }
    let size = h.get_by_role_and_label(egui::Role::Button, "S");
    assert!(size.is_focused(), "{:?}", size.rect());
    assert!((68.0..285.0).contains(&size.rect().center().y), "{:?}", size.rect());
}

fn plan_fixture(h: &mut Harness<'static, State>) {
    let a = app(h);
    let doc = serde_json::from_str(include_str!("../../../../tests/fixtures/rear_clearance_assumed_29.json")).unwrap();
    assert!(a.load(doc, None, "test", false));
    settle(h);
    run(h, "chainstays");
    let a = app(h);
    a.form_action("add_bend");
    a.form_select("diagram_view", "plan".into());
    settle(h);
    assert_eq!(app(h).probe.handles.len(), 1);
}

fn plan_press(h: &mut Harness<'static, State>, at: Pos2, pressed: bool) {
    h.event(Event::PointerMoved(at));
    h.step();
    h.event(Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.step();
}

fn plan_motion(h: &mut Harness<'static, State>, at: Pos2, shift: bool) {
    h.input_mut().events.extend([Event::ModifiersChanged(if shift { Modifiers::SHIFT } else { Modifiers::NONE }), Event::PointerMoved(at)]);
    settle(h);
}

fn bend(a: &BikeCraftApp) -> &serde_json::Value {
    &bikecraft_egui::engine::geometry(&a.doc().document)["rear_triangle"]["stays"]["chain_drive"]["bends"][0]
}

#[test]
fn chainstay_plan_drag_snaps_rejects_and_cancels_then_commits_one_step() {
    let mut h = harness(Vec2::new(1650.0, 962.0));
    plan_fixture(&mut h);
    let a = app(&mut h);
    let original = a.doc().document.clone();
    let history = a.doc().history.steps().len();
    let side_view = a.doc().views[0];
    let hit = a.probe.handles[0];
    assert!(hit.width() >= 24.0 && hit.height() >= 24.0);
    let origin = hit.center();
    let scale = a.doc().plan_view.unwrap().scale;
    let start = bend(a)["offset_y_mm"].as_f64().unwrap();
    let candidate = origin + Vec2::new(50.0, 2.26 * scale);

    plan_press(&mut h, origin, true);
    plan_motion(&mut h, origin + Vec2::new(50.0, 0.0), false);
    assert_eq!(app(&mut h).doc().document, original, "horizontal pointer travel changes nothing");
    plan_motion(&mut h, candidate, false);
    let a = app(&mut h);
    assert_eq!(bend(a)["offset_y_mm"], start - 2.5);
    assert_eq!(a.doc().history.steps().len(), history);
    plan_motion(&mut h, candidate, true);
    assert_eq!(bend(app(&mut h))["offset_y_mm"], start - 2.3);

    let valid = app(&mut h).doc().document.clone();
    plan_motion(&mut h, origin + Vec2::new(50.0, 300.0 * scale), false);
    let a = app(&mut h);
    assert!(a.drag.as_ref().and_then(|d| d.rejection.as_ref()).is_some(), "limit appears while the pointer is down");
    assert_eq!(a.doc().document, valid);

    h.key_press(egui::Key::Escape);
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.drag.is_none());
    assert_eq!(a.doc().document, original);
    assert_eq!(a.panel().unwrap().cmd, "chainstays");
    assert_eq!(a.panel().unwrap().sel["diagram_view"], "plan");
    plan_press(&mut h, candidate, false);
    assert_eq!(app(&mut h).doc().history.steps().len(), history);

    plan_press(&mut h, origin, true);
    plan_motion(&mut h, candidate, false);
    plan_press(&mut h, candidate, false);
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(bend(a)["offset_y_mm"], start - 2.5);
    assert_eq!(a.doc().history.steps().len(), history + 1);
    assert_eq!(a.doc().views[0], side_view);
    assert_eq!(a.form().unwrap().field("bend:0:offset_y_mm").unwrap().value, "-12.5");
    let page = bikecraft_egui::sheet::render_project(
        &a.engine,
        &a.doc().document,
        &Default::default(),
        bikecraft_egui::sheet::View::Chainstay,
        Lang::En,
        true,
        "Chainstays".into(),
    )
    .unwrap();
    let old_page = bikecraft_egui::sheet::render_project(
        &a.engine,
        &original,
        &Default::default(),
        bikecraft_egui::sheet::View::Chainstay,
        Lang::En,
        true,
        "Chainstays".into(),
    )
    .unwrap();
    assert_ne!(page.svg, old_page.svg, "the plan sheet reflects the new geometry");
    a.go_to(history - 1);
    assert_eq!(a.doc().document, original);
}

#[test]
fn chainstay_plan_camera_stays_fixed_through_a_bend_drag() {
    let mut h = harness(Vec2::new(1650.0, 962.0));
    plan_fixture(&mut h);
    let a = app(&mut h);
    let camera = a.doc().plan_view.unwrap();
    let origin = a.probe.handles[0].center();
    let start = bend(a)["offset_y_mm"].as_f64().unwrap();
    let point = origin + Vec2::new(0.0, 5.0 * camera.scale);

    plan_press(&mut h, origin, true);
    plan_motion(&mut h, point, false);
    assert!(app(&mut h).drag.is_some());
    wheel(&mut h, point, 100.0);
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: Vec2::new(45.0, 20.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Trackpad,
        modifiers: Modifiers::NONE,
    });
    h.step();
    let ctx = h.ctx.clone();
    app(&mut h).run(bikecraft_egui::io::Action::ZoomIn, &ctx);
    app(&mut h).run(bikecraft_egui::io::Action::FitView, &ctx);
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.doc().plan_view, Some(camera));
    assert_eq!(bend(a)["offset_y_mm"], start - 5.0);
    assert!(a.probe.handles[0].center().distance(point) < 0.1);

    plan_press(&mut h, point, false);
    wheel(&mut h, point, 100.0);
    assert!(app(&mut h).doc().plan_view.unwrap().scale > camera.scale);
}

#[test]
fn chainstay_plan_keeps_pending_fields_and_the_separate_camera() {
    let mut h = harness(Vec2::new(1650.0, 962.0));
    plan_fixture(&mut h);
    let a = app(&mut h);
    let side_camera = a.doc().views[0];
    let original = a.doc().document.clone();
    let origin = a.probe.handles[0].center();
    let form = a.form().unwrap();
    let wall = form.fields.iter().position(|f| f.key == "wall_mm").unwrap();
    a.panel_mut().unwrap().draft[wall] = "1.25".into();
    settle(&mut h);
    assert!(app(&mut h).probe.handles.is_empty());
    plan_press(&mut h, origin, true);
    plan_motion(&mut h, origin + Vec2::new(4.0, 25.0), false);
    plan_press(&mut h, origin + Vec2::new(4.0, 25.0), false);
    wheel(&mut h, origin, 100.0);
    let a = app(&mut h);
    let plan_camera = a.doc().plan_view;
    assert_eq!(a.doc().document, original);
    assert_eq!(a.panel().unwrap().draft[wall], "1.25");
    a.form_select("diagram_view", "side".into());
    settle(&mut h);
    assert_eq!(app(&mut h).doc().views[0], side_camera);
    app(&mut h).form_select("diagram_view", "plan".into());
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.doc().plan_view, plan_camera);
    assert_eq!(a.panel().unwrap().draft[wall], "1.25");
}

#[test]
fn chainstay_plan_handle_nudges_with_the_keyboard() {
    let mut h = harness(Vec2::new(1650.0, 962.0));
    plan_fixture(&mut h);
    let at = app(&mut h).probe.handles[0].center();
    plan_press(&mut h, at, true);
    plan_press(&mut h, at, false);
    let original = bend(app(&mut h))["offset_y_mm"].as_f64().unwrap();
    let start = app(&mut h).doc().history.current();
    let press = |h: &mut Harness<'static, State>, key, modifiers, after| {
        let now = h.ctx.input(|i| i.time);
        let input = h.input_mut();
        input.time = Some(now + after);
        input.events.push(Event::ModifiersChanged(modifiers));
        for pressed in [true, false] {
            input.events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
        }
        h.step();
    };
    press(&mut h, egui::Key::ArrowDown, Modifiers::NONE, 0.05);
    assert_eq!(bend(app(&mut h))["offset_y_mm"], original - 0.5);
    let id = egui::Id::NULL.with(("plan-bend", app(&mut h).doc().id, "bend:chainstay_drive:0"));
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(id), "focus stays on the bend after an edit");
    press(&mut h, egui::Key::ArrowUp, Modifiers::SHIFT, 0.05);
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(id), "focus stays on the bend during a fine nudge");
    assert_eq!(bend(app(&mut h))["offset_y_mm"], original - 0.4);
    press(&mut h, egui::Key::ArrowDown, Modifiers::NONE, 0.05);
    assert_eq!(app(&mut h).doc().history.current(), start + 1);
    press(&mut h, egui::Key::ArrowDown, Modifiers::NONE, 0.8);
    let a = app(&mut h);
    assert_eq!(a.doc().history.current(), start + 2, "a pause starts a new undo step");
    a.go_to(start + 1);
    assert!((bend(a)["offset_y_mm"].as_f64().unwrap() - (original - 0.9)).abs() < 1e-8);
    a.go_to(start);
    assert_eq!(bend(a)["offset_y_mm"], original);
}

#[test]
fn chainstay_plan_screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_PLAN_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = harness_with(Vec2::new(1650.0, 962.0), true);
    plan_fixture(&mut h);
    let save = |h: &mut Harness<'static, State>, name: &str| {
        h.render().expect("headless render").save(format!("{dir}/{name}.png")).unwrap();
    };
    save(&mut h, "269-plan-before");
    let a = app(&mut h);
    let origin = a.probe.handles[0].center();
    let scale = a.doc().plan_view.unwrap().scale;
    let destination = origin + Vec2::new(0.0, 12.5 * scale);
    plan_press(&mut h, origin, true);
    plan_motion(&mut h, destination, false);
    assert!(app(&mut h).drag.is_some());
    save(&mut h, "269-plan-during");
    plan_press(&mut h, destination, false);
    settle(&mut h);
    save(&mut h, "269-plan-after");
    app(&mut h).settings.theme = bikecraft_egui::settings::ThemeMode::Dark;
    settle(&mut h);
    save(&mut h, "269-plan-dark");
}

fn plan_text<'a>(h: &'a Harness<'static, State>, matches: impl Fn(&str) -> bool) -> Option<&'a egui::epaint::TextShape> {
    h.output().shapes.iter().find_map(|clipped| match &clipped.shape {
        egui::Shape::Text(text) if matches(text.galley.text()) => Some(text),
        _ => None,
    })
}

fn edit_plan_bend(h: &mut Harness<'static, State>, key: &str, value: &str) {
    let a = app(h);
    let form = a.form().unwrap();
    let i = form.fields.iter().position(|f| f.key == key).unwrap();
    a.panel_mut().unwrap().draft[i] = value.into();
    assert!(a.apply_panel());
    settle(h);
}

#[test]
fn plan_bend_pills_have_readable_contrast_in_both_themes() {
    use bikecraft_egui::settings::ThemeMode;
    let mut h = harness(Vec2::new(1650.0, 962.0));
    plan_fixture(&mut h);
    app(&mut h).form_action("add_bend");
    for theme in [ThemeMode::Light, ThemeMode::Dark] {
        app(&mut h).settings.theme = theme;
        settle(&mut h);
        let tokens = app(&mut h).tokens;
        for bend in ["B1", "B2"] {
            let text = plan_text(&h, |s| s == bend).unwrap();
            let text_rect = Rect::from_min_size(text.pos, text.galley.size());
            let background = h
                .output()
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect) if rect.rect.contains_rect(text_rect) && rect.rect.width() < 50.0 => Some(rect.fill),
                    _ => None,
                })
                .expect("bend label background pill");
            let luminance = |c: egui::Color32| {
                let rgb = egui::Rgba::from(c);
                0.2126 * rgb.r() + 0.7152 * rgb.g() + 0.0722 * rgb.b()
            };
            assert_eq!(background.a(), 255);
            assert_eq!(background, tokens.drawing.bg);
            let ink = text.override_text_color.unwrap_or(text.galley.job.sections[0].format.color);
            let ink = if ink == egui::Color32::PLACEHOLDER { text.fallback_color } else { ink };
            let (a, b) = (luminance(ink), luminance(background));
            assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5);
        }
    }
}

#[test]
fn plan_vertical_offset_ignores_catalogue_residue_and_warns_for_real_3d_bends() {
    let mut h = harness(Vec2::new(1650.0, 962.0));
    plan_fixture(&mut h);
    let a = app(&mut h);
    let mut doc = a.doc().document.clone();
    doc["frame"]["geometry"]["rear_triangle"]["stays"]["chain_drive"]["bends"][0]["offset_z_mm"] = (-7.1e-15).into();
    a.commit(doc, "test", "");
    settle(&mut h);
    assert_eq!(app(&mut h).form().unwrap().field("bend:0:offset_z_mm").unwrap().value, "0.0");
    assert!(plan_text(&h, |s| s.contains("3D bend")).is_none());
    edit_plan_bend(&mut h, "bend:0:offset_z_mm", "6");
    assert!(plan_text(&h, |s| s.starts_with("⚠ B1") && s.contains("3D bend") && s.contains("6.0 mm")).is_some());
}

#[test]
fn seatstay_plan_edits_share_one_undo_step() {
    let mut h = harness(Vec2::new(1440.0, 900.0));
    let doc = serde_json::from_str(include_str!("../../../../examples/longtail-559-406-frame.json")).unwrap();
    let a = app(&mut h);
    assert!(a.load(doc, None, "test", false));
    let initial = a.doc().document.clone();
    let before = a.doc().history.current();
    run(&mut h, "seatstays");
    app(&mut h).form_select("diagram_view", "plan".into());
    settle(&mut h);
    assert!(plan_text(&h, |s| s.trim_start_matches("⚠ ").starts_with(Lang::En.t("plan.nominalTyre")) && s.contains(" mm")).is_some());
    assert!(plan_text(&h, |s| s.contains(Lang::En.t("plan.noRing"))).is_none());
    let a = app(&mut h);
    a.form_instant("per_side", "true");
    a.form_select("side", "left".into());
    a.form_action("add_bend");
    settle(&mut h);
    let a = app(&mut h);
    let hit = a.probe.handles[0];
    assert!(hit.width() >= 24.0 && hit.height() >= 24.0);
    let origin = hit.center();
    let destination = origin + Vec2::new(0.0, 2.0 * a.doc().plan_view.unwrap().scale);
    let offset = |a: &BikeCraftApp| a.form().unwrap().field("bend:0:offset_y_mm").unwrap().value.clone();
    let start = offset(a);
    plan_press(&mut h, origin, true);
    plan_motion(&mut h, destination, false);
    plan_press(&mut h, destination, false);
    settle(&mut h);
    assert_ne!(offset(app(&mut h)), start);
    edit_plan_bend(&mut h, "bend:0:radius_mm", "90");
    let a = app(&mut h);
    let rear = &bikecraft_egui::engine::geometry(&a.doc().document)["rear_triangle"];
    assert_eq!(rear["stays"]["seat_left"]["bends"][0]["radius_mm"], 90.0);
    assert!(rear["stays"]["seat_drive"]["bends"].as_array().unwrap().is_empty());
    assert_eq!(a.doc().history.current(), before + 1);
    a.go_to(before);
    assert_eq!(a.doc().document, initial);
    h.get_by_role_and_label(egui::Role::Button, "Move panel").focus();
    settle(&mut h);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(app(&mut h).panel().is_none());
    assert!(plan_text(&h, |s| s == Lang::En.t("plan.seatOverhead")).is_none());
}

#[test]
fn plan_clearances_stay_visible_at_rest_and_update_on_keyboard_edits() {
    let mut h = harness(Vec2::new(1650.0, 962.0));
    plan_fixture(&mut h);
    let (tyre, ring) = (Lang::En.t("rear.target.tyre"), Lang::En.t("plan.ring"));
    let reading = |h: &Harness<'static, State>, label: &str| {
        plan_text(h, |s| s.trim_start_matches("⚠ ").starts_with(label) && s.contains(" mm"))
            .expect("visible numeric clearance")
            .galley
            .text()
            .to_owned()
    };
    let initial = [reading(&h, tyre), reading(&h, ring)];
    let at = app(&mut h).probe.handles[0].center();
    plan_press(&mut h, at, true);
    plan_press(&mut h, at, false);
    h.key_press(egui::Key::PageDown);
    settle(&mut h);
    assert_ne!([reading(&h, tyre), reading(&h, ring)], initial);

    let mut nominal = project(Vec2::new(1650.0, 962.0), "metal_aluminium_gravel_m");
    run(&mut nominal, "chainstays");
    app(&mut nominal).form_select("diagram_view", "plan".into());
    settle(&mut nominal);
    assert!(reading(&nominal, Lang::En.t("plan.nominalTyre")).contains(" mm"));
    assert!(plan_text(&nominal, |s| s.contains(Lang::En.t("plan.noRing"))).is_some());
}

#[test]
fn plan_lateral_field_follows_the_live_drag_without_changing_the_draft() {
    let mut h = harness(Vec2::new(1650.0, 962.0));
    plan_fixture(&mut h);
    let a = app(&mut h);
    let origin = a.probe.handles[0].center();
    let destination = origin + Vec2::new(0.0, 12.5 * a.doc().plan_view.unwrap().scale);
    let draft = a.panel().unwrap().draft.clone();
    plan_press(&mut h, origin, true);
    plan_motion(&mut h, destination, false);
    assert_eq!(app(&mut h).panel().unwrap().draft, draft);
    assert!(!app(&mut h).panel_pending());
    let panel = params(&mut h);
    let has_field =
        |h: &Harness<'static, State>, value: &str| h.query_all_by_value(value).any(|field| panel.contains(field.rect().center()));
    assert!(has_field(&h, "-22.5"));
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(has_field(&h, "-10.0"));
}

#[test]
fn plan_side_labels_stay_at_the_canvas_edges_when_zooming_and_panning() {
    let mut h = harness(Vec2::new(1650.0, 962.0));
    plan_fixture(&mut h);
    let positions = |h: &Harness<'static, State>| {
        [Lang::En.t("plan.leftL"), Lang::En.t("plan.driveR")].map(|label| plan_text(h, |s| s == label).unwrap().pos)
    };
    let initial = positions(&h);
    let a = app(&mut h);
    let free = a.probe.layout.unwrap().free;
    assert!(initial[0].y - free.top() < 20.0);
    assert!(free.bottom() - initial[1].y < 40.0);
    let old = a.doc().plan_view;
    let at = a.probe.handles[0].center();
    wheel(&mut h, at, 250.0);
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: Vec2::new(80.0, 100.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Trackpad,
        modifiers: Modifiers::NONE,
    });
    settle(&mut h);
    assert_ne!(app(&mut h).doc().plan_view, old);
    assert_eq!(positions(&h), initial);
}

#[test]
fn plan_warns_about_zero_and_colours_only_warning_rows() {
    let mut h = harness(Vec2::new(1650.0, 962.0));
    plan_fixture(&mut h);
    let a = app(&mut h);
    let at = a.probe.handles[0].center();
    let target = at + Vec2::new(0.0, 12.5 * a.doc().plan_view.unwrap().scale);
    plan_press(&mut h, at, true);
    plan_motion(&mut h, target, false);
    let tokens = app(&mut h).tokens;
    let label = |key| Lang::En.t(key);
    for (key, colour) in [("rear.target.tyre", tokens.drawing.frame), ("plan.ring", tokens.warning)] {
        let line = plan_text(&h, |s| s.trim_start_matches("⚠ ").starts_with(label(key)) && s.contains(" mm")).unwrap();
        assert_eq!(line.galley.job.sections[0].format.color, colour);
        assert_eq!(line.galley.text().starts_with("⚠ "), colour == tokens.warning);
    }
    let scale = app(&mut h).doc().plan_view.unwrap().scale;
    plan_motion(&mut h, at + Vec2::new(0.0, 300.0 * scale), false);
    let hud = plan_text(&h, |s| s.contains(Lang::En.t("plan.lateral")) && s.contains(Lang::En.t("plan.limit"))).unwrap();
    assert_eq!(hud.galley.job.sections[0].format.color, tokens.drawing.frame);
    assert_eq!(hud.galley.job.sections[1].format.color, tokens.warning);
    plan_press(&mut h, target, false);
    edit_plan_bend(&mut h, "bend:0:offset_y_mm", "-0.5");
    let at = app(&mut h).probe.handles[0].center();
    plan_press(&mut h, at, true);
    plan_press(&mut h, at, false);
    h.key_press(egui::Key::ArrowUp);
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(bend(a)["offset_y_mm"], -0.5);
    assert!(a.toasts.iter().any(|toast| toast.text.contains(label("plan.zero"))));

    let mut locked = a.doc().document.clone();
    locked["frame"]["constraints"]["frame_locked"] = true.into();
    a.commit(locked, "test", "");
    settle(&mut h);
    assert!(plan_text(&h, |s| s.starts_with("⚠ ") && s.contains(label("plan.locked"))).is_some());
}

#[test]
fn slider_picker_and_editor_keep_both_letter_sets_on_phone_and_narrow_panels() {
    for size in [Vec2::new(390., 844.), Vec2::new(1650., 962.)] {
        for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
            let mut h = harness_in(size, lang, false);
            app(&mut h).open_sample();
            settle(&mut h);
            run(&mut h, "from_catalog");
            let a = app(&mut h);
            a.form_select("slot", "rear_dropout".into());
            a.form_select("slide.pair", "seido-bt-dh-022".into());
            assert!(a.form().unwrap().field("slide.apply").is_none());
            a.form_select("slide.pair", "pmw-ds1004-dr4009-dr4006".into());
            if a.form().unwrap().field("slide.seed").is_some() {
                a.form_action("slide.seed")
            }
            a.form_select("slide.wheel.10", "true".into());
            for picker in [true, false] {
                if !picker {
                    let a = app(&mut h);
                    a.form_action("slide.apply");
                    assert_eq!(
                        a.doc().document["component_presets"]["rear_dropout"]["parameters"]["slider_max_mm"],
                        10.16,
                        "{:?}",
                        a.panel().unwrap().error
                    );
                    a.form_action("slide.edit");
                    let mut prefs = a.prefs();
                    prefs.params_width = panels::PARAMS.min;
                    a.set_prefs(prefs);
                }
                for (id, letters) in [("fit", "ABCDEF"), ("shell", "GHIJKLM")] {
                    app(&mut h).form_select("slide.view", id.into());
                    settle(&mut h);
                    let form = app(&mut h).form().unwrap();
                    let mut badges = form.fields.iter().filter_map(|f| f.letter).collect::<Vec<_>>();
                    badges.sort();
                    assert_eq!(badges.into_iter().collect::<String>(), letters);
                    assert!(form.fields.iter().all(|f| !f.label.starts_with("slide.")));
                    if !picker {
                        let panel = params(&mut h);
                        assert!(panel.left() >= 0. && panel.right() <= size.x && panel.bottom() <= size.y);
                        if size.x > 400. {
                            assert!(panel.width() <= panels::PARAMS.min + 0.5);
                        }
                    }
                }
            }
        }
    }
}
