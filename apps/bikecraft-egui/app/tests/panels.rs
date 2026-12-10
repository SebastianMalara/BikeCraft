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
    let settings = Settings { lang: Lang::En, theme: bikecraft_egui::settings::ThemeMode::Light, ..Settings::default() };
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
    h.query_all_by_label(label).map(|n| n.rect()).filter(|r| r.center().x > area.left() && r.center().x < area.right()).collect()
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

/// The tallest the open panel may grow (§3.7): a side panel up to its share of
/// the work area (all of a short one), a window up to its share of the screen.
fn height_cap(h: &mut Harness<'static, State>) -> f32 {
    let a = app(h);
    if a.probe.window.is_some() {
        return panels::WINDOW_MAX_SHARE * a.probe.screen_size.y;
    }
    let work = a.probe.layout.expect("layout").work;
    let inner = work.height() - 2.0 * panels::EDGE_GAP;
    if work.height() < panels::SHORT_WORK_HEIGHT {
        inner
    } else {
        (panels::PARAMS_MAX_HEIGHT_SHARE * work.height()).min(inner)
    }
}

/// Every labelled node on screen with its box.
fn labelled(h: &Harness<'static, State>) -> Vec<(String, Rect)> {
    h.query_all(By::new().predicate(|n| n.label().is_some_and(|l| !l.is_empty())))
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
                if panel.height() < height_cap(&mut h) - 1.0 {
                    // Below its cap the panel fits its content: nothing is cut by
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
