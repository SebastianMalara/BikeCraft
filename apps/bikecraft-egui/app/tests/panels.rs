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
use egui_kittest::Harness;
use egui_kittest::kittest::{By, NodeT, Queryable};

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

    // Leaving Project asks before discarding the active panel's typed values.
    run(&mut h, "primary");
    app(&mut h).panel_mut().unwrap().draft[0] = "401".into();
    assert!(app(&mut h).panel_pending());
    h.get_by_role_and_label(egui::Role::Tab, "Drawing").click();
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.panel().is_some_and(|p| p.cmd == "primary"), "typed values are kept");
    assert_eq!(bikecraft_egui::commands::WORKSPACES[a.workspace].id, "progetto");
    assert!(a.pending_cmd.is_some());
    a.answer_pending(None);
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.probe.layout.is_some_and(|l| l.params.is_some()), "Stay keeps the panel in Project");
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
    let full = "Horizontal front-centre";
    let row = h
        .query_all(By::new().predicate(move |n| n.label().is_some_and(|l| l.starts_with(full))))
        .map(|n| n.rect())
        .find(|r| tree.contains_rect(*r))
        .unwrap_or_else(|| panic!("tree row {full}"));
    assert!(h.query_by_label(full).is_none(), "no tooltip before hovering {full}");
    hover_for_tooltip(&mut h, row.left_center() + Vec2::new(60.0, 0.0));
    assert!(h.query_by_label(full).is_some(), "the shortened row {full} shows its full label on hover");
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
        assert!(app(&mut h).apply_panel());
        run(&mut h, "chainstays");
        app(&mut h).form_instant("per_side", "true");
        assert!(app(&mut h).apply_panel());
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
fn round3_typed_geometry_requires_a_dismissal_decision() {
    for size in [Vec2::new(1440.0, 900.0), Vec2::new(390.0, 844.0)] {
        let mut h = harness_in(size, Lang::It, false);
        app(&mut h).new_from_starter("blank");
        run(&mut h, "primary");
        app(&mut h).panel_mut().unwrap().draft[0] = "390.0".into();
        settle(&mut h);
        h.key_press(egui::Key::Escape);
        settle(&mut h);
        assert!(app(&mut h).panel().is_none(), "{size:?}: retyping the value created a draft");
        run(&mut h, "primary");
        app(&mut h).panel_mut().unwrap().draft[0] = "410".into();
        settle(&mut h);
        h.key_press(egui::Key::Escape);
        settle(&mut h);
        assert!(h.query_by_role_and_label(egui::Role::Button, "Resta nel pannello").is_some(), "{size:?}: typed Reach was lost");
    }
}

#[test]
fn round3_special_refusal_reveals_the_required_field() {
    for size in [Vec2::new(1440.0, 900.0), Vec2::new(390.0, 844.0)] {
        let mut h = harness_in(size, Lang::It, false);
        app(&mut h).new_from_starter("blank");
        run(&mut h, "special");
        let a = app(&mut h);
        a.form_select("family", "long_john".into());
        let field = a.panel().unwrap().draft_keys.iter().position(|key| key == "cfg.deck_length_mm").unwrap();
        let before = a.doc().document.clone();
        a.panel_mut().unwrap().draft[field].clear();
        assert!(!if size.x < 500.0 { a.finish_panel() } else { a.apply_panel() });
        settle(&mut h);
        assert_eq!(app(&mut h).doc().document, before);
        let b = open_panel(&mut h);
        let input = h.get_by_role_and_label(egui::Role::TextInput, "Lunghezza del pianale");
        assert!(input.is_focused() && input.rect().bottom() < b.bottom() - panels::FOOTER_HEIGHT, "{size:?}: special dimension");
    }
}

#[test]
fn round3_registry_draft_dismissal_and_numeric_recovery() {
    use bikecraft_egui::forms::{self, Behaviour, Kind};
    use egui::{Id, Key, Role};

    let fixture: serde_json::Value = serde_json::from_str(include_str!("../../../../examples/gravel-drivetrain.json")).unwrap();
    for size in [Vec2::new(1440.0, 900.0), Vec2::new(390.0, 844.0)] {
        let mut h = harness_in(size, Lang::It, false);
        let mut coverage = (0, 0);
        let has_apply = |h: &mut Harness<'static, State>| {
            let card = open_panel(h);
            h.query_all_by_role_and_label(Role::Button, Lang::It.t("apply")).any(|node| {
                let center = node.rect().center();
                card.contains(center) && center.y >= card.bottom() - panels::FOOTER_HEIGHT && !node.accesskit_node().is_disabled()
            })
        };
        let mut confirmed = Vec::new();
        for cmd in forms::commands() {
            let open = |h: &mut Harness<'static, State>| {
                let a = app(h);
                if a.has_doc() {
                    a.close_doc(a.active);
                }
                assert!(a.load(fixture.clone(), None, "opened", true));
                a.open_command(cmd);
                if cmd == "tube_stock" {
                    a.form_select("inventory.row", "down_tube".into());
                }
                settle(h);
            };
            open(&mut h);
            let a = app(&mut h);
            if a.panel().is_none_or(|p| p.cmd != cmd) {
                continue;
            }
            let Some(form) = a.form() else { continue };
            let mut candidates = form.fields.iter().enumerate().filter(|(_, field)| field.enabled && field.behaviour == Behaviour::Draft);
            let edit = candidates.find_map(|(i, field)| {
                let next = match &field.kind {
                    Kind::Number { .. } if !field.value.is_empty() => String::new(),
                    Kind::Text => format!("{} A", field.value),
                    Kind::Check => (field.value != "true").to_string(),
                    Kind::Choice(options) | Kind::Chips(options) => options.iter().find(|(value, _)| value != &field.value)?.0.clone(),
                    _ => return None,
                };
                Some((i, next))
            });
            if let Some((index, next)) = edit {
                assert!(!has_apply(&mut h), "{size:?} {cmd}: untouched form should not show a pending Apply");
                coverage.0 += 1;
                for mouse in [false, true] {
                    if mouse {
                        open(&mut h);
                    }
                    app(&mut h).panel_mut().unwrap().draft[index].clone_from(&next);
                    settle(&mut h);
                    let applies = has_apply(&mut h);
                    // A check asks before it loses typed values, with nothing to apply.
                    let asks = applies || matches!(cmd, "steering" | "lean" | "fork_travel" | "uci");
                    if applies && !mouse {
                        confirmed.push(cmd);
                    }
                    if mouse {
                        let card = open_panel(&mut h);
                        let close = h
                            .query_all_by_role_and_label(Role::Button, Lang::It.t("close"))
                            .find(|node| card.contains(node.rect().center()) && node.rect().center().y < card.top() + 40.0)
                            .unwrap_or_else(|| panic!("{cmd} has no header close"));
                        close.click();
                    } else {
                        for _ in 0..3 {
                            h.key_press(Key::Escape);
                            settle(&mut h);
                            if app(&mut h).pending_cmd.is_some() || app(&mut h).panel().is_none() {
                                break;
                            }
                        }
                    }
                    settle(&mut h);
                    let a = app(&mut h);
                    assert_eq!(a.pending_cmd.is_some(), asks, "{size:?} {cmd} mouse={mouse}");
                    assert_eq!(a.panel().is_some(), asks, "{size:?} {cmd} mouse={mouse}");
                    if asks && !applies {
                        let count = |key: &str| h.query_all_by_role_and_label(Role::Button, Lang::It.t(key)).count();
                        assert_eq!((count("apply"), count("discard"), count("panel.stay")), (0, 1, 1), "{size:?} {cmd}: the question");
                    }
                }
            }
            for (index, field) in form.fields.iter().enumerate().filter(|(_, f)| {
                f.enabled && f.behaviour == Behaviour::Draft && !f.value.is_empty() && matches!(f.kind, Kind::Number { .. })
            }) {
                open(&mut h);
                let a = app(&mut h);
                let before = a.doc().document.clone();
                a.panel_mut().unwrap().draft[index].clear();
                if a.apply_panel() {
                    continue;
                }
                settle(&mut h);
                assert_eq!(app(&mut h).doc().document, before, "{size:?} {cmd} {}", field.key);
                let card = open_panel(&mut h);
                let id = Id::NULL.with(("form-field", &field.key));
                assert_eq!(h.ctx.memory(|m| m.focused()), Some(id), "{size:?} {cmd} {}", field.key);
                let input = h.ctx.read_response(id).unwrap().rect;
                assert!(input.bottom() < card.bottom() - panels::FOOTER_HEIGHT, "{size:?} {cmd} {}", field.key);
                coverage.1 += 1;
                break;
            }
        }
        for cmd in ["title_block", "paper", "tube_stock", "cut_list"] {
            assert!(confirmed.contains(&cmd), "{size:?}: {cmd} must offer Apply and keep its changed draft");
        }
        // These run from their own button and never change the project.
        for cmd in ["steering", "lean", "fork_travel", "uci"] {
            assert!(!confirmed.contains(&cmd), "{size:?}: {cmd} has nothing to apply");
        }
        assert!(coverage.0 >= 30 && coverage.1 >= 8, "{size:?}: {coverage:?}");
        println!("{size:?}: {} dismissal panels and {} numeric refusals", coverage.0, coverage.1);
    }
}

#[test]
fn registry_form_selectors_guard_the_draft_before_rebuilding() {
    use bikecraft_egui::forms::{self, Behaviour, Kind};

    let fixture = serde_json::from_str(include_str!("../../../../examples/gravel-drivetrain.json")).unwrap();
    let mut a = BikeCraftApp::new(&egui::Context::default(), Settings::default(), false);
    a.store = Box::new(bikecraft_egui::store::Memory::default());
    assert!(a.load(fixture, None, "Gravel", true));
    let mut checked = Vec::new();
    for cmd in forms::commands() {
        a.open_command(cmd);
        let Some(form) = a.form().filter(|_| a.panel().is_some_and(|p| p.cmd == cmd)) else {
            a.close_panel();
            continue;
        };
        let Some(index) = form
            .fields
            .iter()
            .position(|f| f.enabled && f.behaviour == Behaviour::Draft && matches!(f.kind, Kind::Number { .. } | Kind::Text))
        else {
            a.close_panel();
            continue;
        };
        for field in form.fields.iter().filter(|f| f.enabled && f.behaviour == Behaviour::Selector) {
            // These have their own transactional editor, local filters, or deliberately change a seed.
            if matches!(cmd, "from_catalog" | "special" | "routing")
                || matches!(field.key.as_str(), "diagram_view" | "study.source")
                || (field.key == "station" && matches!(cmd, "profile" | "dimension"))
                || (field.key == "side" && matches!(cmd, "wheels" | "chainstays" | "seatstays" | "shoes" | "derailleurs"))
                || (field.key == "vary_pitch" && cmd == "posture")
                || field.key.ends_with(".supplier")
                || field.key.starts_with("slide.")
            {
                continue;
            }
            let next = match &field.kind {
                Kind::Choice(options) | Kind::Chips(options) => options
                    .iter()
                    .find(|(value, _)| value != &field.value && !field.unavailable.contains_key(value))
                    .map(|(value, _)| value.clone()),
                Kind::Switch(options) => options.iter().find(|(value, _)| *value != field.value).map(|(value, _)| (*value).to_owned()),
                Kind::Check => Some((field.value != "true").to_string()),
                _ => None,
            };
            let Some(next) = next else { continue };
            let draft = &mut a.panel_mut().unwrap().draft[index];
            let before = std::mem::replace(draft, "pending proof".into());
            a.choose_form_selector(&field.key, next);
            assert!(a.pending_cmd.is_some(), "{cmd}/{} changed a pending form", field.key);
            a.answer_pending(None);
            assert_eq!(a.form().unwrap().field(&field.key).unwrap().value, field.value, "{cmd}/{}", field.key);
            assert_eq!(a.panel().unwrap().draft[index], "pending proof");
            a.panel_mut().unwrap().draft[index] = before;
            checked.push(format!("{cmd}/{}", field.key));
        }
        a.close_panel();
    }
    assert!(checked.iter().any(|key| key == "tube_stock/view"));
    assert!(checked.iter().any(|key| key == "tube_stock/inventory.row"));
    println!("Guarded {} selectors: {}", checked.len(), checked.join(", "));
}

#[test]
fn pending_repair_footer_fits_in_every_locale() {
    for size in [Vec2::new(1440.0, 900.0), Vec2::new(390.0, 844.0)] {
        for lang in Lang::ALL {
            let mut h = harness_in(size, lang, false);
            let a = app(&mut h);
            a.new_from_starter("blank");
            run(&mut h, "primary");
            let a = app(&mut h);
            a.panel_mut().unwrap().draft[0].clear();
            a.open_command("solve_modes");
            a.answer_pending(Some(true));
            assert_eq!(a.pending_cmd, Some("solve_modes"), "{size:?} {lang:?}");
            settle(&mut h);
            let panel = params(&mut h);
            let height = |key| {
                let button = h.get_by_role_and_label(egui::Role::Button, lang.t(key));
                assert!(panel.contains_rect(button.rect()), "{size:?} {lang:?} {key}: {:?} outside {panel:?}", button.rect());
                button.rect().center().y
            };
            let apply = height("apply");
            for key in ["cancel", "done"] {
                assert_eq!(height(key), apply, "{size:?} {lang:?} {key}");
            }
            assert!(height("panel.stay") <= apply, "{size:?} {lang:?}");

            let a = app(&mut h);
            a.close_panel();
            assert!(a.load(
                serde_json::from_str(include_str!("../../../../examples/gravel-drivetrain.json")).unwrap(),
                None,
                "Gravel",
                true
            ));
            run(&mut h, "size_run");
            let stack = h
                .query_all(
                    By::new().role(egui::Role::TextInput).predicate(|node| node.label().is_some_and(|label| label.contains("A Stack"))),
                )
                .next()
                .unwrap();
            stack.focus();
            settle(&mut h);
            h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
            h.event(Event::Text("abc".into()));
            settle(&mut h);
            let a = app(&mut h);
            a.dismiss_panel();
            assert!(a.pending_cmd.is_some());
            a.answer_pending(Some(true));
            settle(&mut h);
            let card = app(&mut h).probe.window.unwrap();
            for label in [lang.f("run.create", &[("n", "4")]), lang.t("panel.stay").to_owned(), lang.t("cancel").to_owned()] {
                let button = h
                    .query_all_by_role_and_label(egui::Role::Button, &label)
                    .find(|button| button.rect().center().y > card.center().y)
                    .unwrap();
                assert!(card.contains_rect(button.rect()), "{size:?} {lang:?} {label}: {:?} outside {card:?}", button.rect());
            }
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
    let footer = Rect::from_min_max(Pos2::new(panel.left(), body(panel).bottom()), panel.max);
    let close = h.query_all_by_role_and_label(egui::Role::Button, "Close").filter(|button| footer.contains_rect(button.rect()));
    assert_eq!(close.count(), 1, "single Close inside the PDF footer {footer:?}");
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
    h.get_by_role_and_label(egui::Role::TextInput, "A Stack mm").focus();
    settle(&mut h);
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    h.event(Event::Text("abc".into()));
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::Alert, Lang::En.t("run.sizeRun.number"));
    h.get_by_role_and_label(egui::Role::Button, "Reset").click_accesskit();
    settle(&mut h);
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
        h.query_all_by_role_and_label(egui::Role::Button, "S").last().unwrap().focus();
        settle(&mut h);
        h.key_press(egui::Key::Enter);
        settle(&mut h);
        if reset {
            h.get_by_role_and_label(egui::Role::Button, "Reset to rule").click_accesskit();
        } else {
            h.get_by_role_and_label(egui::Role::CheckBox, "A Stack").click_accesskit();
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
    let reason = Lang::En.t("run.sizeRun.complete");
    h.get_by_role_and_label(egui::Role::Label, reason);
    h.get_by_role_and_label(egui::Role::Status, reason);
}

#[test]
fn size_run_steps_stay_in_one_row_on_a_computer() {
    for lang in [Lang::It, Lang::En, Lang::De] {
        let mut h = harness_in(Vec2::new(1440., 900.), lang, false);
        app(&mut h).open_sample();
        settle(&mut h);
        run(&mut h, "size_run");
        settle(&mut h);
        let top = |name: String| h.get_by_role_and_label(egui::Role::Label, &name).rect().top();
        assert_eq!(top("A Stack".into()), top(format!("C {}", lang.t("run.sizeRun.seat"))), "{lang:?}");
    }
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
    h.get_by_role_and_label(egui::Role::Button, "XS").focus();
    settle(&mut h);
    h.key_press(egui::Key::ArrowDown);
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::TextInput, "Size").focus();
    settle(&mut h);
    h.event(Event::Text("M".into()));
    settle(&mut h);
    assert!(h.query_by_role_and_label(egui::Role::Alert, Lang::En.t("run.invalidLabel")).is_some());
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    h.event(Event::Text("53".into()));
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::Button, "Create 4 sizes").click();
    settle(&mut h);
    assert_eq!(app(&mut h).doc().document["size_family"]["rules"]["rows"]["-1"]["label"], "53");
}

#[test]
fn size_run_phone_tab_scrolls_to_the_disclosures_and_footer() {
    let mut h = project(Vec2::new(390., 844.), "road");
    run(&mut h, "size_run");
    h.get_by_role_and_label(egui::Role::TextInput, "Base size").focus();
    settle(&mut h);
    let disclosures = [Lang::En.t("run.angleLimits"), Lang::En.t("run.targets")];
    let mut seen = [false; 2];
    for _ in 0..28 {
        h.key_press(egui::Key::Tab);
        settle(&mut h);
        let clip = body(params(&mut h)).shrink2(Vec2::new(0., 6.));
        for (i, label) in disclosures.iter().enumerate() {
            let item = h.get_by_role_and_label(egui::Role::DisclosureTriangle, label);
            if item.is_focused() {
                assert!(clip.contains_rect(item.rect()), "{label}: {:?}", item.rect());
                seen[i] = true;
            }
        }
        if h.get_by_role_and_label(egui::Role::Button, "Cancel").is_focused() {
            break;
        }
    }
    assert_eq!(seen, [true; 2]);
    assert!(h.get_by_role_and_label(egui::Role::Button, "Cancel").is_focused());
    h.key_press_modifiers(Modifiers::SHIFT, egui::Key::Tab);
    settle(&mut h);
    let rider = h.get_by_role_and_label(egui::Role::DisclosureTriangle, disclosures[1]);
    assert!(rider.is_focused());
    let bounds = rider.rect();
    assert!(body(params(&mut h)).shrink2(Vec2::new(0., 6.)).contains_rect(bounds), "{bounds:?}");
}

#[test]
fn size_run_arrows_reveal_the_selected_size_on_a_short_screen() {
    let mut h = project(Vec2::new(640., 360.), "metal_endurance_road_m");
    run(&mut h, "size_run");
    h.get_by_role_and_label(egui::Role::Button, "XS").focus();
    settle(&mut h);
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
    assert!(a.apply_panel(), "commit the fixture bend before isolated drag tests");
    a.close_panel();
    a.open_command("chainstays");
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
    assert!(app(&mut h).apply_panel(), "Apply commits the drag preview");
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
    assert_eq!(app(&mut h).doc().history.current(), start, "nudges are previews before Apply");
    press(&mut h, egui::Key::ArrowDown, Modifiers::NONE, 0.8);
    let a = app(&mut h);
    assert_eq!(a.doc().history.current(), start, "a pause does not create a history step");
    assert!((bend(a)["offset_y_mm"].as_f64().unwrap() - (original - 1.4)).abs() < 1e-8);
    assert!(a.apply_panel());
    assert_eq!(a.doc().history.current(), start + 1, "all nudges commit as one session step");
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
            let text = plan_text(&h, |s| s == bend || s.starts_with(&format!("{bend} ·"))).unwrap();
            let text_rect = Rect::from_min_size(text.pos, text.galley.size());
            let background = h
                .output()
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect) if rect.rect.contains_rect(text_rect) && rect.rect.width() < 100.0 => Some(rect.fill),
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
    assert_eq!(app(&mut h).form().unwrap().field("bend:0:offset_z_mm").unwrap().value, "0");
    assert!(plan_text(&h, |s| s.contains("3D bend")).is_none());
    edit_plan_bend(&mut h, "bend:0:offset_z_mm", "6");
    assert!(plan_text(&h, |s| s.starts_with("⚠ B1") && s.contains("3D bend") && s.contains("6 mm")).is_some());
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
    assert!(plan_text(&h, |s| s.contains(Lang::En.t("plan.sc2.nominalTyre")) && s.contains(" mm")).is_some());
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
    assert_eq!(a.doc().history.current(), before + 1, "side mode and bend edits are confirmed together");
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
    let (tyre, ring) = (Lang::En.t("plan.sc2.fittedTyre"), Lang::En.t("plan.sc2.ring"));
    let reading = |h: &Harness<'static, State>, label: &str| {
        plan_text(h, |s| s.contains(label) && s.contains(" mm")).expect("visible numeric clearance").galley.text().to_owned()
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
    assert!(reading(&nominal, Lang::En.t("plan.sc2.nominalTyre")).contains(" mm"));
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
    assert!(has_field(&h, "-10"));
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
    for (key, colour) in [("plan.sc2.fittedTyre", tokens.drawing.frame), ("plan.sc2.ring", tokens.warning)] {
        let line = plan_text(&h, |s| s.contains(label(key)) && s.contains(" mm")).unwrap();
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

#[test]
fn phone_toolbar_multi_tab_budget_overflow_and_24px_targets() {
    let mut h = project(PHONE, "road");
    app(&mut h).new_from_starter("gravel");
    settle(&mut h);
    assert_bar_fits(&h, "phone-2-tabs");
    // Active tab keeps >= 80 pt even with 2+ projects open and overflow »1 shown.
    let tabs = app(&mut h).probe.doc_tabs.clone();
    assert_eq!(tabs.len(), 1, "one active tab visible in phone window");
    assert!(tabs[0].width() >= 80.0, "active tab must be >= 80 pt with 2+ projects, got {:?}", tabs[0]);

    // Every interactive app-bar control meets WCAG 2.2 AA >= 24x24 pt (including tab close ×).
    for (label, rect) in bar_controls(&h) {
        assert!(rect.width() >= 23.5 && rect.height() >= 23.5, "bar control '{label}' smaller than 24x24: {rect:?}");
    }

    // Save, Undo, Redo, Search, Theme, More actions are directly reachable on phone top bar.
    let controls = bar_controls(&h);
    let has = |needle: &str| controls.iter().any(|(l, _)| l.contains(needle));
    assert!(has("Save"), "Save missing from phone bar: {controls:?}");
    assert!(has("Undo"), "Undo missing from phone bar: {controls:?}");
    assert!(has("Redo"), "Redo missing from phone bar: {controls:?}");
    assert!(has("Light / dark theme"), "Theme missing from phone bar: {controls:?}");
    assert!(has("More actions"), "Overflow menu missing from phone bar: {controls:?}");

    // Project picker (»1) lists full project names and switches tabs.
    let before_active = app(&mut h).active;
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Open projects").click();
    settle(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Road").click();
    settle(&mut h);
    assert_ne!(app(&mut h).active, before_active, "switching from project picker changed active tab");

    // Overflow menu exposes Open, Save as template, Language, Settings.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "More actions").click();
    settle(&mut h);
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Button, "Open…").is_some());
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Button, "Save as template…").is_some());
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Button, "Settings").is_some());
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Button, "Italiano").is_some());
}

#[test]
fn phone_home_rail_distinct_captions_and_expandable_drawer_in_six_locales() {
    for lang in Lang::ALL {
        assert_ne!(
            lang.t("home.rail.save"),
            lang.t("home.rail.save_as"),
            "{lang:?}: Save and Save As phone rail captions must be distinct"
        );
        let mut h = harness_in(PHONE, lang, false);
        app(&mut h).new_from_starter("road");
        app(&mut h).screen = bikecraft_egui::app::Screen::Home;
        settle(&mut h);
        // Collapsed rail stays <= 60 pt wide while cards stay >= 280 pt.
        let open_label = lang.t("open");
        let open = h
            .query_all(By::new().predicate(|n| n.label().is_some_and(|l| l == open_label)))
            .map(|n| n.rect())
            .find(|r| r.left() < 60.0 && r.top() > 36.0)
            .expect("Open on phone rail");
        assert!(open.right() <= 60.0, "{lang:?}: collapsed rail exceeds 60 pt: {open:?}");
        // Expand drawer toggle opens full-label drawer and Escape closes it.
        h.get_by_role_and_label(egui::accesskit::Role::Button, lang.t("home.rail.expand")).click();
        settle(&mut h);
        let drawer = app(&mut h).probe.overlays.last().copied().expect("expanded phone drawer overlay");
        assert!(drawer.width() >= 180.0, "{lang:?}: drawer should expand wide: {drawer:?}");
        h.key_press(egui::Key::Escape);
        settle(&mut h);
        assert!(app(&mut h).probe.overlays.is_empty(), "{lang:?}: Escape must close phone drawer");
    }
}

#[test]
fn phone_default_six_readings_truthful_controls_and_long_frame_clearance() {
    let check_clearance = |h: &Harness<'static, State>, tag: &str| {
        let a = h.state().as_ref().unwrap();
        let p = &a.probe;
        let vb = p.view_bar.expect("view_bar");
        for (i, (id, r)) in p.readings.iter().enumerate() {
            assert!(!r.intersects(vb), "{tag}: reading {id} intersects view_bar");
            for handle in &p.handles {
                assert!(!r.intersects(*handle), "{tag}: reading {id} intersects handle");
            }
            for (other, q) in &p.readings[i + 1..] {
                assert!(!r.intersects(*q), "{tag}: readings {id} and {other} overlap");
            }
        }
    };

    // Normal road starter at 390x844.
    let mut h = project(PHONE, "road");
    let road_count = app(&mut h).probe.readings.len();
    assert!(road_count > 0 && road_count <= 6, "phone default should show <= 6 readings, got {road_count}");
    for (id, _) in &app(&mut h).probe.readings {
        assert!(bikecraft_presentation::standard_dimensions::PHONE_KEYS.contains(id), "unexpected phone reading {id}");
    }
    check_clearance(&h, "phone-road");
    assert!(app(&mut h).settings.hidden_readings.is_empty(), "phone default must not mutate hidden_readings");

    // Explicit route via the phone Progetto rail 'Dimensions' button -> opens standard_dims sheet
    // with 'Show all dimensions' and per-reading toggles, without mutating hidden_readings.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Dimensions").click();
    settle(&mut h);
    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("standard_dims"), "tapping Dimensions on phone rail must open standard_dims");
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Show all dimensions").click();
    settle(&mut h);
    let all_count = app(&mut h).probe.readings.len();
    assert!(all_count > road_count, "enabling Show all dimensions should reveal more readings ({all_count} vs {road_count})");
    assert!(app(&mut h).settings.hidden_readings.is_empty());
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Show all dimensions").click();
    settle(&mut h);
    assert!(app(&mut h).probe.readings.len() <= 6);

    // Long frame (Longtail 559/406) at 390x844: rail Dimensions button works here too.
    let mut long_h = harness(PHONE);
    let longtail: serde_json::Value =
        serde_json::from_str(include_str!("../../../../examples/longtail-559-406-frame.json")).expect("longtail fixture");
    app(&mut long_h).load(longtail, None, "example", true);
    settle(&mut long_h);
    let long_count = app(&mut long_h).probe.readings.len();
    assert!(long_count > 0 && long_count <= 6, "longtail phone default should show <= 6 readings, got {long_count}");
    check_clearance(&long_h, "phone-longtail");
    long_h.get_by_role_and_label(egui::accesskit::Role::Button, "Dimensions").click();
    settle(&mut long_h);
    assert_eq!(app(&mut long_h).panel().map(|p| p.cmd), Some("standard_dims"));
    long_h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Show all dimensions").click();
    settle(&mut long_h);
    assert!(app(&mut long_h).probe.readings.len() > long_count);
}

#[test]
fn phone_history_chip_visible_before_and_after_undo() {
    let mut h = project(PHONE, "road");
    let a = app(&mut h);
    let next = a.engine.set_geometry(&a.doc().document, &[("reach", 405.0)]).unwrap();
    a.commit(next, "primary", "Reach 405 mm");
    settle(&mut h);
    let bar_top = PHONE.y - bikecraft_ui_kit::history_bar::HEIGHT - 1.0;
    let chips = |h: &Harness<'static, State>| -> Vec<String> {
        h.query_all(By::new().role(egui::accesskit::Role::Button))
            .filter(|n| n.rect().top() >= bar_top && n.rect().left() < PHONE.x * 0.65)
            .map(|n| n.accesskit_node().label().unwrap_or_default())
            .collect()
    };
    let after_edit = chips(&h);
    assert!(after_edit.iter().any(|l| l.contains("Reach 405")), "active chip missing on phone: {after_edit:?}");
    let ctx = h.ctx.clone();
    app(&mut h).run_command("undo", &ctx);
    settle(&mut h);
    let after_undo = chips(&h);
    assert!(!after_undo.is_empty(), "history chip must remain visible after Undo on phone");
}

#[test]
fn toasts_clear_obstacles_and_survive_active_modal_and_fallback() {
    // 1. Phone Progetto: toast clears 2D|3D switcher and left rail.
    let mut ph = project(PHONE, "road");
    app(&mut ph).toast("Created: Road", false);
    settle(&mut ph);
    let a = app(&mut ph);
    assert!(!a.probe.toasts.is_empty(), "toast should render on phone");
    let vb = a.probe.view_bar.expect("view_bar");
    let tree = a.probe.layout.and_then(|l| l.tree).expect("tree");
    for tr in &a.probe.toasts {
        assert!(!tr.intersects(vb), "phone toast {tr:?} covers 2D|3D bar {vb:?}");
        assert!(!tr.intersects(tree), "phone toast {tr:?} covers tree rail {tree:?}");
    }

    // 2. Desktop 1440x900 with open right panel (including moved/resized card):
    // toast clears panel + handles + view_bar.
    let mut dh = project(Vec2::new(1440.0, 900.0), "road");
    run(&mut dh, "primary");
    app(&mut dh).toast("Created: Road", false);
    settle(&mut dh);
    let a = app(&mut dh);
    assert!(!a.probe.toasts.is_empty());
    let params_rect = a.probe.layout.and_then(|l| l.params).expect("params");
    let vb = a.probe.view_bar.expect("view_bar");
    for tr in &a.probe.toasts {
        assert!(!tr.intersects(params_rect.expand(panels::CARD_RESIZE_TARGET / 2.0)), "desktop toast {tr:?} covers panel {params_rect:?}");
        assert!(!tr.intersects(vb), "desktop toast {tr:?} covers view_bar {vb:?}");
    }
    // Move and enlarge the card near the bottom-left / centre-right and confirm toasts still clear its actual rect.
    let class = bikecraft_ui_kit::panels::SizeClass::of(1440.0);
    let mut prefs = app(&mut dh).settings.layout.get("progetto", class);
    prefs.card.position = Some([420.0, 440.0]);
    prefs.card.size = Some([420.0, 340.0]);
    app(&mut dh).settings.layout.set("progetto", class, prefs);
    app(&mut dh).toast("Card moved and resized", false);
    settle(&mut dh);
    let a = app(&mut dh);
    let moved_rect = a.probe.layout.and_then(|l| l.params).expect("moved params");
    assert!(moved_rect.left() < 600.0, "expected moved card rect, got {moved_rect:?}");
    let vb = a.probe.view_bar.expect("view_bar");
    for tr in &a.probe.toasts {
        assert!(!tr.intersects(moved_rect.expand(panels::CARD_RESIZE_TARGET / 2.0)), "toast {tr:?} covers moved card {moved_rect:?}");
        assert!(!tr.intersects(vb), "toast {tr:?} covers view_bar {vb:?}");
    }

    // 3. Active modal blocking/inerting bottom strip (Post-check MUST 4):
    // Queue an Error and an Undo toast together while CSV Import Review modal is open.
    let mut mh = project(PHONE, "road");
    app(&mut mh).toasts.clear();
    let baseline = app(&mut mh).doc().document.clone();
    let edited = app(&mut mh).engine.set_geometry(&baseline, &[("reach", 412.0)]).unwrap();
    let doc_id = app(&mut mh).doc().id;
    app(&mut mh).commit(edited, "primary", "Reach 412 mm");
    app(&mut mh).toast("Applied geometry", false);
    app(&mut mh).toasts.last_mut().unwrap().undo = Some(doc_id);
    app(&mut mh).toast("Import validation warning", true);
    let csv = include_str!("../../../../examples/geometry-table-multi.csv").to_owned();
    app(&mut mh).review_csv(
        "geometry-table-multi.csv".into(),
        bikecraft_egui::app::CsvImport {
            text: csv,
            preset: bikecraft_egui::app::CsvPreset::Builtin("geometry-table-v1"),
            length: None,
            angle: None,
            models: Vec::new(),
            chosen: Default::default(),
            shown: 0,
        },
    );
    settle(&mut mh);
    assert!(app(&mut mh).probe.toasts.is_empty(), "no floating toast may paint over active modal");
    assert!(app(&mut mh).probe.toast_fallback.is_none(), "inert bottom strip must not be used under a modal");
    assert_eq!(
        mh.query_all_by_role_and_label(egui::accesskit::Role::Alert, "Import validation warning").count(),
        2,
        "queued error must appear both in the live Alert region and inline inside CSV Import Review"
    );
    let before_at = app(&mut mh).toasts.iter().map(|t| t.at).collect::<Vec<_>>();
    settle(&mut mh);
    assert_eq!(app(&mut mh).toasts.len(), 2, "queued error and Undo must survive while modal is open");
    assert_eq!(app(&mut mh).toasts.iter().map(|t| t.at).collect::<Vec<_>>(), before_at, "timers stay paused while modal is open");

    // Dismiss modal via Cancel: surviving feedback surfaces immediately and Undo restores baseline.
    mh.get_by_role_and_label(egui::accesskit::Role::Button, "Cancel").click();
    settle(&mut mh);
    assert!(app(&mut mh).import_review.is_none());
    assert!(
        !app(&mut mh).probe.toasts.is_empty() || app(&mut mh).probe.toast_fallback.is_some(),
        "queued toasts must surface immediately after modal dismissal"
    );
    mh.get_by_role_and_label(egui::accesskit::Role::Button, "Undo").click();
    settle(&mut mh);
    assert_eq!(app(&mut mh).doc().document, baseline, "restored Undo action must revert project to baseline");

    // 4. Interactive bottom-bar fallback when canvas zones are completely blocked with no modal.
    let mut fh = project(Vec2::new(390.0, 420.0), "road");
    app(&mut fh).settings.bottom_open = true;
    run(&mut fh, "primary");
    app(&mut fh).settings.flags.insert("diagram_open".into(), true);
    let baseline_f = app(&mut fh).doc().document.clone();
    let edited_f = app(&mut fh).engine.set_geometry(&baseline_f, &[("reach", 418.0)]).unwrap();
    let doc_id_f = app(&mut fh).doc().id;
    app(&mut fh).commit(edited_f, "primary", "Reach 418 mm");
    app(&mut fh).toast("Long status message that cannot fit in tight canvas", false);
    app(&mut fh).toasts.last_mut().unwrap().undo = Some(doc_id_f);
    settle(&mut fh);
    let a = app(&mut fh);
    if a.probe.toasts.is_empty() {
        let fb = a.probe.toast_fallback.expect("bottom status fallback must render when canvas is full");
        assert!(fb.bottom() <= 420.5 && fb.top() >= 420.0 - bikecraft_ui_kit::history_bar::HEIGHT - 1.0);
        // Bottom status fallback must be interactive: clicking Undo reverts the edit.
        fh.query_all_by_role_and_label(egui::accesskit::Role::Button, "Undo").last().expect("fallback Undo").click();
        settle(&mut fh);
        assert_eq!(app(&mut fh).doc().document, baseline_f, "fallback Undo must revert project");
    } else {
        let params_rect = a.probe.layout.and_then(|l| l.params).unwrap_or(Rect::NOTHING);
        for tr in &a.probe.toasts {
            assert!(!tr.intersects(params_rect), "toast must not overlap open sheet");
        }
    }
}

#[test]
fn csv_import_review_fits_phone_and_diagrams_both_wheels_separately() {
    // 1. DCT-10 fixture on 390x844 phone.
    let mut h = harness_in(PHONE, Lang::It, false);
    let csv = include_str!("../../../../examples/geometry-table-multi.csv").to_owned();
    app(&mut h).review_csv(
        "geometry-table-multi.csv".into(),
        bikecraft_egui::app::CsvImport {
            text: csv,
            preset: bikecraft_egui::app::CsvPreset::Builtin("geometry-table-v1"),
            length: None,
            angle: None,
            models: Vec::new(),
            chosen: Default::default(),
            shown: 0,
        },
    );
    settle(&mut h);
    let open_btn = h.get_by_role_and_label(egui::accesskit::Role::Button, "Apri 2 progetti");
    let open_rect = open_btn.rect();
    assert!(
        open_rect.left() >= 0.0 && open_rect.right() <= PHONE.x && open_rect.bottom() <= PHONE.y,
        "DCT-10: 'Apri 2 progetti' clipped off phone viewport: {open_rect:?}"
    );
    let cancel_rect = h.get_by_role_and_label(egui::accesskit::Role::Button, "Annulla").rect();
    assert!(cancel_rect.left() >= 0.0 && cancel_rect.right() <= PHONE.x && cancel_rect.bottom() <= PHONE.y);

    // Pressing Enter while a row preview button has focus must NOT accidentally import.
    let first_row_label = match &app(&mut h).import_review.as_ref().unwrap().source {
        bikecraft_egui::app::ImportSource::Csv(csv) => csv.models[0].label(Lang::It),
        _ => panic!("expected csv import"),
    };
    let row_btn = h
        .query_all(
            By::new().predicate(|n| {
                n.role() != egui::accesskit::Role::CheckBox && n.label().is_some_and(|l| l.contains(first_row_label.as_str()))
            }),
        )
        .next()
        .expect("previewed row button");
    row_btn.focus();
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert!(app(&mut h).import_review.is_some(), "Enter inside selector must not accidentally import");

    // Zero selection disables Open.
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Tutte").click();
    settle(&mut h);
    let disabled_open = h.get_by_role_and_label(egui::accesskit::Role::Button, "Usa progetto importato");
    assert!(disabled_open.accesskit_node().is_disabled(), "zero selection must disable Open");

    // Re-select all, click 'Apri 2 progetti', and verify both distinct projects + Reach 382 & 402 mm.
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Tutte").click();
    settle(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Apri 2 progetti").click();
    settle(&mut h);
    assert!(app(&mut h).import_review.is_none());
    assert_eq!(app(&mut h).docs.len(), 2, "must open 2 distinct projects");
    let reaches: Vec<f64> = app(&mut h).docs.iter().filter_map(|d| d.document["geometry"]["reach"].as_f64()).collect();
    assert_eq!(reaches, vec![382.0, 402.0], "imported Reach values mismatch: {reaches:?}");

    // 2. Post-check MUST 6: Custom CSV preset importing both front and rear wheel BSD + tyre heights
    // plus rear_old, bb_width, bb_bore, seat_bend_height, lower_headset_stack on 390x844.
    let preset_json = serde_json::json!({
        "schema_version": 1,
        "name": "Custom full bike mapping preset with a deliberately long name for phone layout checks",
        "delimiter": ",",
        "decimal_mark": ".",
        "columns": {
            "Reach": { "field": "reach", "unit": "mm" },
            "Stack": { "field": "stack", "unit": "mm" },
            "HA": { "field": "head_angle", "unit": "deg" },
            "HT": { "field": "head_length", "unit": "mm" },
            "SA": { "field": "seat_angle", "unit": "deg" },
            "ST": { "field": "seat_length", "unit": "mm" },
            "CS": { "field": "chainstay", "unit": "mm" },
            "Drop": { "field": "bb_drop", "unit": "mm" },
            "RearOLD": { "field": "rear_old", "unit": "mm" },
            "BBWidth": { "field": "bb_width", "unit": "mm" },
            "BBBore": { "field": "bb_bore", "unit": "mm" },
            "SeatBendH": { "field": "seat_bend_height", "unit": "mm" },
            "LHS": { "field": "lower_headset_stack", "unit": "mm" },
            "FrontBSD": { "field": "front_bsd", "unit": "mm" },
            "FrontTireH": { "field": "front_tire_height", "unit": "mm" },
            "RearBSD": { "field": "rear_bsd", "unit": "mm" },
            "RearTireH": { "field": "rear_tire_height", "unit": "mm" },
            "RearTireW": { "field": "rear_tire_width", "unit": "mm" }
        }
    });
    let custom_csv = "Reach,Stack,HA,HT,SA,ST,CS,Drop,RearOLD,BBWidth,BBBore,SeatBendH,LHS,FrontBSD,FrontTireH,RearBSD,RearTireH,RearTireW\n\
390,590,71,150,73.5,490,430,72,142,68,34,180,12,622,40,584,47,48\n";
    app(&mut h).settings.flags.insert("import_diagram_open".into(), true);
    app(&mut h).review_csv(
        "custom-mullet.csv".into(),
        bikecraft_egui::app::CsvImport {
            text: custom_csv.to_owned(),
            preset: bikecraft_egui::app::CsvPreset::File("custom-mullet-preset.json".into(), preset_json),
            length: None,
            angle: None,
            models: Vec::new(),
            chosen: Default::default(),
            shown: 0,
        },
    );
    settle(&mut h);
    let front_btn = h.get_by_role_and_label(egui::accesskit::Role::Button, "Ruota anteriore");
    let rear_btn = h.get_by_role_and_label(egui::accesskit::Role::Button, "Ruota posteriore");
    assert!(front_btn.rect().right() <= PHONE.x && rear_btn.rect().right() <= PHONE.x);
    front_btn.click();
    settle(&mut h);
    let front_a = h
        .query_all(By::new().predicate(|n| n.label().is_some_and(|l| l.starts_with("A — ") && l.contains("622"))))
        .next()
        .expect("Front wheel A row (622 mm)");
    let front_b = h
        .query_all(By::new().predicate(|n| n.label().is_some_and(|l| l.starts_with("B — ") && l.contains("40"))))
        .next()
        .expect("Front wheel B row (40 mm)");
    assert!(!front_a.rect().intersects(front_b.rect()));
    // Verify disjoint diagram badge targets AND badge->row focus link on Front wheel.
    let front_badge_a = h
        .query_all(By::new().predicate(|n| {
            n.role() == egui::accesskit::Role::Button && n.label().is_some_and(|l| l.starts_with("A") && !l.contains("622"))
        }))
        .next()
        .expect("Front wheel badge A");
    let front_badge_b =
        h.query_all(By::new().predicate(|n| {
            n.role() == egui::accesskit::Role::Button && n.label().is_some_and(|l| l.starts_with("B") && !l.contains("40"))
        }))
        .next()
        .expect("Front wheel badge B");
    assert!(
        !front_badge_a.rect().intersects(front_badge_b.rect()),
        "Front wheel badges A and B must be disjoint: {:?} vs {:?}",
        front_badge_a.rect(),
        front_badge_b.rect()
    );
    front_badge_b.click();
    settle(&mut h);
    let front_b_after = h
        .query_all(By::new().predicate(|n| n.label().is_some_and(|l| l.starts_with("B — ") && l.contains("40"))))
        .next()
        .expect("Front wheel B row after badge click");
    assert!(front_b_after.is_focused(), "Clicking Front wheel badge B must focus its row");

    h.get_by_role_and_label(egui::accesskit::Role::Button, "Ruota posteriore").click();
    settle(&mut h);
    let rear_a = h
        .query_all(By::new().predicate(|n| n.label().is_some_and(|l| l.starts_with("A — ") && l.contains("584"))))
        .next()
        .expect("Rear wheel A row (584 mm)");
    let rear_b = h
        .query_all(By::new().predicate(|n| n.label().is_some_and(|l| l.starts_with("B — ") && l.contains("47"))))
        .next()
        .expect("Rear wheel B row (47 mm)");
    let rear_c = h
        .query_all(By::new().predicate(|n| n.label().is_some_and(|l| l.starts_with("C — ") && l.contains("48"))))
        .next()
        .expect("Rear wheel C row (48 mm)");
    assert!(!rear_a.rect().intersects(rear_b.rect()) && !rear_b.rect().intersects(rear_c.rect()));
    let rear_badge_a = h
        .query_all(By::new().predicate(|n| {
            n.role() == egui::accesskit::Role::Button && n.label().is_some_and(|l| l.starts_with("A") && !l.contains("584"))
        }))
        .next()
        .expect("Rear wheel badge A");
    let rear_badge_b =
        h.query_all(By::new().predicate(|n| {
            n.role() == egui::accesskit::Role::Button && n.label().is_some_and(|l| l.starts_with("B") && !l.contains("47"))
        }))
        .next()
        .expect("Rear wheel badge B");
    assert!(
        !rear_badge_a.rect().intersects(rear_badge_b.rect()),
        "Rear wheel badges A and B must be disjoint: {:?} vs {:?}",
        rear_badge_a.rect(),
        rear_badge_b.rect()
    );
    rear_badge_b.click();
    settle(&mut h);
    let rear_b_after = h
        .query_all(By::new().predicate(|n| n.label().is_some_and(|l| l.starts_with("B — ") && l.contains("47"))))
        .next()
        .expect("Rear wheel B row after badge click");
    assert!(rear_b_after.is_focused(), "Clicking Rear wheel badge B must focus its row");
    let apply_rect = h.get_by_role_and_label(egui::accesskit::Role::Button, "Usa progetto importato").rect();
    assert!(apply_rect.left() >= 0.0 && apply_rect.right() <= PHONE.x && apply_rect.bottom() <= PHONE.y);

    // 3. Full 31-field custom CSV preset at 390x844: every view has localized >=28 px button
    // (zero '?') and EVERY diagram badge across all 7 views has disjoint >=24x24 hit areas.
    let all_31_preset = serde_json::json!({
        "schema_version": 1,
        "name": "All 31 CSV fields",
        "delimiter": ",",
        "decimal_mark": ".",
        "seat_angle_reference": "bb_to_seat_top_chord",
        "columns": {
            "Reach": { "field": "reach", "unit": "mm" },
            "Stack": { "field": "stack", "unit": "mm" },
            "HA": { "field": "head_angle", "unit": "deg" },
            "HT": { "field": "head_length", "unit": "mm" },
            "SA": { "field": "seat_angle", "unit": "deg" },
            "ST": { "field": "seat_length", "unit": "mm" },
            "CS": { "field": "chainstay", "unit": "mm" },
            "Drop": { "field": "bb_drop", "unit": "mm" },
            "SBH": { "field": "seat_bend_height", "unit": "mm" },
            "SBO": { "field": "seat_bend_offset", "unit": "mm" },
            "SJI": { "field": "seat_joint_inset", "unit": "mm" },
            "SSD": { "field": "seat_stay_drop", "unit": "mm" },
            "TJI": { "field": "top_joint_inset", "unit": "mm" },
            "DJI": { "field": "down_joint_inset", "unit": "mm" },
            "OLD": { "field": "rear_old", "unit": "mm" },
            "BBW": { "field": "bb_width", "unit": "mm" },
            "BBOD": { "field": "bb_od", "unit": "mm" },
            "BBB": { "field": "bb_bore", "unit": "mm" },
            "HOD": { "field": "head_od", "unit": "mm" },
            "HUOD": { "field": "head_upper_od", "unit": "mm" },
            "HID": { "field": "head_id", "unit": "mm" },
            "SOD": { "field": "seat_od", "unit": "mm" },
            "SW": { "field": "seat_wall", "unit": "mm" },
            "FL": { "field": "fork_length", "unit": "mm" },
            "FO": { "field": "fork_offset", "unit": "mm" },
            "LHS": { "field": "lower_headset_stack", "unit": "mm" },
            "FBSD": { "field": "front_bsd", "unit": "mm" },
            "FTH": { "field": "front_tire_height", "unit": "mm" },
            "RBSD": { "field": "rear_bsd", "unit": "mm" },
            "RTH": { "field": "rear_tire_height", "unit": "mm" },
            "RTW": { "field": "rear_tire_width", "unit": "mm" }
        }
    });
    let all_31_csv = "Reach,Stack,HA,HT,SA,ST,CS,Drop,SBH,SBO,SJI,SSD,TJI,DJI,OLD,BBW,BBOD,BBB,HOD,HUOD,HID,SOD,SW,FL,FO,LHS,FBSD,FTH,RBSD,RTH,RTW\n\
390,590,71,150,73.5,490,430,72,180,10,30,40,20,25,142,68,40,34,38,38,34,31.8,0.9,405,45,12,622,40,584,47,48\n";
    app(&mut h).review_csv(
        "all-31.csv".into(),
        bikecraft_egui::app::CsvImport {
            text: all_31_csv.to_owned(),
            preset: bikecraft_egui::app::CsvPreset::File("all-31.json".into(), all_31_preset),
            length: None,
            angle: None,
            models: Vec::new(),
            chosen: Default::default(),
            shown: 0,
        },
    );
    settle(&mut h);
    let view_labels = ["Telaio", "Carro posteriore", "Sezioni", "Forcella", "Serie sterzo", "Ruota anteriore", "Ruota posteriore"];
    for vl in view_labels {
        let vbtn = h.get_by_role_and_label(egui::accesskit::Role::Button, vl);
        assert!(vbtn.rect().width() >= 28.0 && vbtn.rect().height() >= 24.0, "view button {vl} too small: {:?}", vbtn.rect());
        vbtn.click();
        settle(&mut h);
        // Check EVERY letter badge ("A — ...", "B — ...", without ": ") in this view is disjoint and >= 24x24.
        let badges: Vec<(String, Rect)> = h
            .query_all(By::new().predicate(|n| {
                n.role() == egui::accesskit::Role::Button
                    && n.label().is_some_and(|l| {
                        let b = l.as_bytes();
                        b.len() >= 5 && b[0].is_ascii_uppercase() && l[1..].starts_with(" — ") && !l.contains(": ")
                    })
            }))
            .map(|n| (n.accesskit_node().label().unwrap_or_default(), n.rect()))
            .collect();
        assert!(!badges.is_empty(), "view {vl} must render linked diagram badges");
        for (i, (la, ra)) in badges.iter().enumerate() {
            assert!(ra.width() >= 23.5 && ra.height() >= 23.5, "view {vl} badge {la} < 24x24: {ra:?}");
            for (lb, rb) in &badges[i + 1..] {
                assert!(!ra.intersects(*rb), "view {vl} badges overlap: {la} ({ra:?}) vs {lb} ({rb:?})");
            }
        }
    }
}

#[test]
fn drive_configurator_fits_phone_390_without_horizontal_clipping() {
    let mut h = project(PHONE, "road");
    run(&mut h, "drive_wizard");
    settle(&mut h);
    let win = app(&mut h).probe.window.expect("drive configurator window");
    assert!(win.left() >= 0.0 && win.right() <= PHONE.x + 0.5, "Configura window overflows phone width: {win:?}");
    assert!(win.top() >= 0.0 && win.bottom() <= PHONE.y + 0.5, "Configura window overflows phone height: {win:?}");
    for node in h.query_all(By::new().predicate(|n| {
        matches!(n.role(), egui::accesskit::Role::Button | egui::accesskit::Role::ComboBox | egui::accesskit::Role::TextInput)
    })) {
        let r = node.rect();
        if r.top() >= win.top() && r.bottom() <= win.bottom() && r.width() > 0.0 {
            assert!(
                r.left() >= win.left() - 1.0 && r.right() <= win.right() + 1.0,
                "Configura control {:?} clips horizontally ({r:?}) vs {win:?}",
                node.accesskit_node().label()
            );
        }
    }
    let cancel = h.get_by_role_and_label(egui::accesskit::Role::Button, "Cancel").rect();
    let add = h.get_by_role_and_label(egui::accesskit::Role::Button, "Add").rect();
    assert!(cancel.right() <= PHONE.x && cancel.bottom() <= PHONE.y && add.right() <= PHONE.x && add.bottom() <= PHONE.y);
}

#[test]
fn wcag_contrast_ratios_hold_in_light_and_dark_themes() {
    let lum = |c: egui::Color32| {
        let ch = |v: u8| {
            let s = f64::from(v) / 255.0;
            if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
    };
    let ratio = |a: egui::Color32, b: egui::Color32| {
        let (la, lb) = (lum(a), lum(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    };
    for dark in [false, true] {
        let t = bikecraft_ui_kit::theme::Tokens::new(dark, bikecraft_ui_kit::theme::Accent::Blue);
        assert!(ratio(t.text, t.panel) >= 4.5, "dark={dark} text/panel");
        assert!(ratio(t.text, t.toolbar) >= 4.5, "dark={dark} text/toolbar");
        assert!(ratio(t.text, t.accent_soft) >= 4.5, "dark={dark} text/accent_soft (selected CSV row)");
        assert!(ratio(t.app_bar_text, t.app_bar) >= 4.5, "dark={dark} app_bar_text/app_bar");
        assert!(ratio(t.app_bar_dim, t.app_bar) >= 4.5, "dark={dark} app_bar_dim/app_bar");
        assert!(ratio(t.file_rail_ink, t.file_rail) >= 4.5, "dark={dark} file_rail_ink/file_rail");
        assert!(ratio(t.icon, t.panel) >= 3.0, "dark={dark} icon/panel");
        assert!(ratio(t.accent, t.panel) >= 3.0, "dark={dark} accent/panel");
        assert!(ratio(t.app_bar_text, t.app_bar) >= 3.0, "dark={dark} focus_ring/app_bar");
        assert!(ratio(t.file_rail_ink, t.file_rail) >= 3.0, "dark={dark} focus_ring/file_rail");
        assert!(ratio(t.text_dim, t.panel) >= 4.5, "dark={dark} corner_resize/panel");
        assert!(ratio(t.accent, t.field) >= 3.0, "dark={dark} focus_ring/field");
    }
}

#[test]
fn close_labels_are_distinct_in_all_six_languages() {
    for lang in Lang::ALL {
        let header_close = lang.t("close");
        let footer_close = lang.t("common.close");
        assert!(!header_close.is_empty() && !footer_close.is_empty(), "{lang:?}");
        assert_ne!(header_close, footer_close, "{lang:?}: header and footer close must be distinct");
        assert!(header_close.contains("Esc"), "{lang:?}: header close keeps shortcut hint ({header_close:?})");
        assert!(!footer_close.contains("Esc"), "{lang:?}: footer close is plain label ({footer_close:?})");
    }
}

/// A panel that only shows, checks or exports has one Close and no Apply, in every state, and
/// opening and closing it changes neither the project nor its history.
#[test]
fn tools_close_and_only_editors_apply() {
    use bikecraft_egui::forms::{confirmation, Behaviour, Confirmation, Kind};
    let (mut failed, mut cases) = (Vec::new(), 0);
    let frame = ("frame only", include_str!("../../../../examples/albarda-custom-m.json"));
    let complete = ("complete", include_str!("../../../../examples/gravel-drivetrain.json"));
    // Both projects on a computer, the whole one on a phone in every language too.
    let runs = [(frame, Vec2::new(1440.0, 900.0), Lang::It), (complete, Vec2::new(1440.0, 900.0), Lang::It)];
    for ((name, project), size, lang) in runs.into_iter().chain(Lang::ALL.map(|lang| (complete, Vec2::new(390.0, 844.0), lang))) {
        let mut h = harness_in(size, lang, false);
        assert!(app(&mut h).load(serde_json::from_str(project).unwrap(), None, name, true));
        app(&mut h).screen = bikecraft_egui::app::Screen::Work;
        settle(&mut h);
        let lang = app(&mut h).lang();
        for cmd in bikecraft_egui::forms::commands() {
            let before = (app(&mut h).doc().document.clone(), app(&mut h).doc().history.steps().len());
            app(&mut h).open_command(cmd);
            settle(&mut h);
            if app(&mut h).panel().is_none() {
                continue;
            }
            let Some(form) = app(&mut h).form() else { continue };
            cases += 1;
            let panel = open_panel(&mut h).expand(2.0);
            let count = |key: &str| {
                let buttons = h.query_all_by_role_and_label(egui::accesskit::Role::Button, lang.t(key));
                buttons.filter(|n| panel.contains_rect(n.rect())).count()
            };
            let (close, cancel, apply) = (count("common.close"), count("cancel"), count("apply"));
            if confirmation(cmd) == Some(Confirmation::Tool) {
                // Compatibility closes from its header.
                if (close, cancel, apply) != (usize::from(cmd != "drive_compat"), 0, 0) {
                    failed.push(format!("{name} {size:?} {lang:?}, {cmd}: {close} Close, {cancel} Cancel, {apply} Apply"));
                }
            } else if apply > 0 {
                let input = |k: &Kind| {
                    matches!(k, Kind::Number { .. } | Kind::Check | Kind::Choice(_) | Kind::Chips(_) | Kind::Switch(_) | Kind::Text)
                };
                if !form.fields.iter().any(|f| f.behaviour != Behaviour::Selector && input(&f.kind)) {
                    let keys: Vec<&str> = form.fields.iter().map(|f| f.key.as_str()).collect();
                    failed.push(format!("{name}, {cmd}: Apply with nothing to edit in {keys:?}"));
                }
            }
            app(&mut h).close_panel();
            settle(&mut h);
            if before != (app(&mut h).doc().document.clone(), app(&mut h).doc().history.steps().len()) {
                failed.push(format!("{name}, {cmd}: opening and closing changed the project"));
            }
        }
    }
    assert!(cases > 150 && failed.is_empty(), "{cases} cases:\n{}", failed.join("\n"));
}

#[test]
fn read_only_floating_reports_and_form_states_show_expected_footers() {
    let mut h = harness_in(Vec2::new(1440.0, 900.0), Lang::It, false);
    app(&mut h).new_from_starter("road");
    settle(&mut h);
    let lang = app(&mut h).lang();
    let header_close = lang.t("close").to_string();
    let footer_close = lang.t("common.close").to_string();
    let cancel = lang.t("cancel").to_string();
    let apply = lang.t("apply").to_string();

    for cmd in ["project_checks", "connections", "from_catalog", "miters", "beam"] {
        run(&mut h, cmd);
        let panel = open_panel(&mut h);
        assert!(app(&mut h).form().unwrap().read_only, "{cmd} should be read-only");
        let in_panel = |label: &str| {
            h.query_all_by_role_and_label(egui::accesskit::Role::Button, label)
                .filter(|n| panel.expand(2.0).contains_rect(n.rect()))
                .count()
        };
        assert_eq!(in_panel(&header_close), 1, "{cmd}: exactly one header Chiudi (Esc)");
        assert_eq!(in_panel(&footer_close), 1, "{cmd}: exactly one footer Chiudi");
        assert_eq!((in_panel(&cancel), in_panel(&apply)), (0, 0), "{cmd}: no Cancel/Apply");
    }

    // Catalog variant-to-mount works via its own button in one undo step.
    run(&mut h, "from_catalog");
    app(&mut h).form_select("slot", "stem".into());
    app(&mut h).form_select("brand", "Ritchey".into());
    settle(&mut h);
    let before_steps = app(&mut h).doc().history.steps().len();
    let variant = app(&mut h)
        .form()
        .unwrap()
        .field("catalog_part")
        .and_then(|f| match &f.kind {
            bikecraft_egui::forms::Kind::Choice(opts) => opts
                .iter()
                .find(|(v, label)| !v.is_empty() && label.contains("WCS C220 84D") && label.contains("90 mm") && label.contains("1-1/8"))
                .map(|(v, _)| v.clone()),
            _ => None,
        })
        .expect("a compatible Ritchey stem variant");
    app(&mut h).form_select("catalog_part", variant);
    settle(&mut h);
    let apply_catalog = lang.t("catalogPreset.apply").to_string();
    h.get_by_role_and_label(egui::accesskit::Role::Button, &apply_catalog).click();
    settle(&mut h);
    assert_eq!(
        app(&mut h).doc().history.steps().len(),
        before_steps + 1,
        "catalog mount is one undo step (err={:?})",
        app(&mut h).panel().and_then(|p| p.error.as_deref())
    );

    // Massa e carichi starts read-only (single Chiudi) on a frame-only project and switches to Cancel + Apply once enabled.
    let frame_only: serde_json::Value = serde_json::from_str(include_str!("../../../../examples/albarda-custom-m.json")).unwrap();
    assert!(app(&mut h).load(frame_only, None, "frame-only", true));
    settle(&mut h);
    run(&mut h, "mass");
    assert!(app(&mut h).form().unwrap().read_only, "mass before enable is read-only");
    let mass_enable = lang.t("mass.enable").to_string();
    h.get_by_role_and_label(egui::accesskit::Role::Button, &mass_enable).click();
    settle(&mut h);
    assert!(!app(&mut h).form().unwrap().read_only, "mass after enable is editable");
    assert_eq!(h.query_all_by_role_and_label(egui::accesskit::Role::Button, &apply).count(), 1);
    assert_eq!(h.query_all_by_role_and_label(egui::accesskit::Role::Button, &cancel).count(), 1);
    h.get_by_role_and_label(egui::accesskit::Role::Button, &apply).click();
    settle(&mut h);

    // Apply commits in one undo step. Cancel discards directly and Escape asks first.
    run(&mut h, "tolerances");
    assert!(!app(&mut h).form().unwrap().read_only, "tolerances is editable");
    let steps_before = app(&mut h).doc().history.steps().len();
    for (key, val) in [
        ("front_x", "1"),
        ("front_z", "2"),
        ("rear_x", "3"),
        ("rear_z", "4"),
        ("front_radius", "5"),
        ("rear_radius", "6"),
        ("source", "Axle jig"),
    ] {
        let idx = app(&mut h).form().unwrap().fields.iter().position(|f| f.key == key).expect(key);
        app(&mut h).panel_mut().unwrap().draft[idx] = val.into();
    }
    let idx = app(&mut h).form().unwrap().fields.iter().position(|f| f.key == "front_x").expect("front_x");
    settle(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::Button, &apply).click();
    settle(&mut h);
    assert_eq!(
        app(&mut h).doc().history.steps().len(),
        steps_before + 1,
        "Apply commits one undo step (err={:?})",
        app(&mut h).panel().and_then(|p| p.error.as_deref())
    );
    app(&mut h).panel_mut().unwrap().draft[idx] = "7".into();
    settle(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::Button, &cancel).click();
    settle(&mut h);
    assert!(app(&mut h).panel().is_none(), "Cancel dismisses window");
    assert_eq!(app(&mut h).doc().history.steps().len(), steps_before + 1, "Cancel adds no history step");
    run(&mut h, "tolerances");
    app(&mut h).panel_mut().unwrap().draft[idx] = "9".into();
    settle(&mut h);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert_eq!(app(&mut h).pending_cmd, Some("dismiss"), "Esc asks before discarding the typed edit");
    app(&mut h).answer_pending(None);
    assert_eq!(app(&mut h).panel().unwrap().draft[idx], "9", "Stay keeps the typed edit");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    app(&mut h).answer_pending(Some(false));
    assert!(app(&mut h).panel().is_none(), "Discard dismisses the window");
    assert_eq!(app(&mut h).doc().history.steps().len(), steps_before + 1, "Discard adds no history step");

    // Collaudo telaio gives each changed measurement confirmation its own revision.
    run(&mut h, "inspection");
    assert!(!app(&mut h).form().unwrap().read_only, "inspection is editable");
    assert!(app(&mut h).doc().document["frame"].get("inspection").is_none());
    let insp_steps_before = app(&mut h).doc().history.steps().len();
    let insp_cur_before = app(&mut h).doc().history.current();
    let head_idx = app(&mut h).form().unwrap().fields.iter().position(|f| f.key == "m:head_angle").expect("m:head_angle");
    app(&mut h).panel_mut().unwrap().draft[head_idx] = "72".into();
    settle(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::Button, &apply).click();
    settle(&mut h);
    assert_eq!(app(&mut h).doc().history.steps().len(), insp_steps_before + 1, "first Apply pushes one step");
    let first_inspection = app(&mut h).doc().document.clone();
    let head_idx = app(&mut h).form().unwrap().fields.iter().position(|f| f.key == "m:head_angle").expect("m:head_angle");
    app(&mut h).panel_mut().unwrap().draft[head_idx] = "73".into();
    settle(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::Button, &apply).click();
    settle(&mut h);
    assert_eq!(app(&mut h).doc().history.steps().len(), insp_steps_before + 2, "second Apply has its own undo step");
    app(&mut h).go_to(insp_cur_before + 1);
    assert_eq!(app(&mut h).doc().document, first_inspection);
    app(&mut h).go_to(insp_cur_before);
    settle(&mut h);
    assert!(app(&mut h).doc().document["frame"].get("inspection").is_none(), "two Undos restore the empty Collaudo reading");

    // A changed My Parts draft has an enabled Apply and asks before closing.
    run(&mut h, "from_catalog");
    app(&mut h).form_select("view", "mine".into());
    settle(&mut h);
    app(&mut h).form_action("mine.start");
    settle(&mut h);
    assert!(app(&mut h).form().unwrap().read_only, "My parts editor stays read_only");
    if let Some(trim_idx) = app(&mut h).form().unwrap().fields.iter().position(|f| f.key == "mine.trim") {
        app(&mut h).panel_mut().unwrap().draft[trim_idx] = "15".into();
    } else if let Some(first_draft) = app(&mut h)
        .form()
        .unwrap()
        .fields
        .iter()
        .position(|f| f.behaviour == bikecraft_egui::forms::Behaviour::Draft && !matches!(f.kind, bikecraft_egui::forms::Kind::Hidden))
    {
        app(&mut h).panel_mut().unwrap().draft[first_draft] = "15".into();
    }
    settle(&mut h);
    let panel = open_panel(&mut h);
    assert_eq!(
        h.query_all_by_role_and_label(egui::accesskit::Role::Button, &apply).filter(|n| panel.expand(2.0).contains_rect(n.rect())).count(),
        1,
        "dirty My Parts offers one Apply"
    );
    assert_eq!(
        h.query_all_by_role_and_label(egui::accesskit::Role::Button, &footer_close)
            .filter(|n| panel.expand(2.0).contains_rect(n.rect()))
            .count(),
        0,
        "dirty My Parts does not show a Close-only footer"
    );
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert_eq!(app(&mut h).pending_cmd, Some("dismiss"));
}

#[test]
fn floating_ctas_open_unclipped_at_desktop_sizes_and_saved_small_card_scrolls() {
    for size in [Vec2::new(1440.0, 900.0), Vec2::new(1280.0, 800.0)] {
        let mut h = harness_in(size, Lang::It, false);
        app(&mut h).new_from_starter("road");
        settle(&mut h);
        let lang = app(&mut h).lang();

        // Catalogo -> Le mie parti: Scheda di misura vuota visible unclipped, single Chiudi (Esc) + single Chiudi.
        run(&mut h, "from_catalog");
        h.get_by_role_and_label(egui::accesskit::Role::Tab, lang.t("parts.view.mine")).click();
        settle(&mut h);
        let panel = open_panel(&mut h);
        let panel_body = body(panel);
        let blank_btn = h.get_by_role_and_label(egui::accesskit::Role::Button, lang.t("mine.blankCard"));
        assert!(
            panel_body.expand(1.0).contains_rect(blank_btn.rect()),
            "{size:?}: Scheda di misura vuota {:?} clipped against body {panel_body:?}",
            blank_btn.rect()
        );
        assert_eq!(
            h.query_all_by_role_and_label(egui::accesskit::Role::Button, lang.t("close"))
                .filter(|n| panel.expand(2.0).contains_rect(n.rect()))
                .count(),
            1,
            "{size:?}: no duplicate Chiudi (Esc) in Le mie parti"
        );
        assert_eq!(
            h.query_all_by_role_and_label(egui::accesskit::Role::Button, lang.t("common.close"))
                .filter(|n| panel.expand(2.0).contains_rect(n.rect()))
                .count(),
            1,
            "{size:?}: single footer Chiudi in Le mie parti"
        );

        // Saved small card size preserves user size and scrolls to reach Scheda di misura vuota.
        let mut prefs = app(&mut h).prefs();
        prefs.wide_card.size = Some([280.0, 320.0]);
        app(&mut h).set_prefs(prefs);
        settle(&mut h);
        let small_panel = open_panel(&mut h);
        assert!((small_panel.height() - 320.0).abs() <= 1.0, "{size:?}: saved small size preserved ({small_panel:?})");
        let mut reached = false;
        for _ in 0..16 {
            let small_body = body(open_panel(&mut h));
            let scrolled_btn = h.get_by_role_and_label(egui::accesskit::Role::Button, lang.t("mine.blankCard"));
            if small_body.intersects(scrolled_btn.rect()) {
                reached = true;
                break;
            }
            wheel(&mut h, small_body.center(), -80.0);
        }
        assert!(reached, "{size:?}: saved small card reaches Scheda di misura vuota via scroll");
        let mut prefs = app(&mut h).prefs();
        prefs.wide_card.size = None;
        app(&mut h).set_prefs(prefs);
        settle(&mut h);

        // Disegno -> Esporta -> SVG & PNG/JPG on Laterale: CTAs unclipped in both scopes; DXF/PDF keep 200 pt preview.
        app(&mut h).set_workspace(1);
        settle(&mut h);
        run(&mut h, "export_svg");
        let svg_panel = open_panel(&mut h);
        let svg_work = app(&mut h).probe.layout.unwrap().work;
        let svg_body = body(svg_panel);
        let svg_sheet_btn = h.get_by_role_and_label(egui::accesskit::Role::Button, lang.t("sheet.downloadSvg"));
        assert!(
            svg_body.expand(1.0).contains_rect(svg_sheet_btn.rect()) && svg_sheet_btn.rect().right() <= svg_work.right() - 24.0 + 0.5,
            "{size:?}: Scarica tavola SVG {:?} clipped or overlaps 24 px resize handle (body={svg_body:?}, work={svg_work:?})",
            svg_sheet_btn.rect()
        );
        app(&mut h).form_instant("scope", "view");
        settle(&mut h);
        let svg_view_body = body(open_panel(&mut h));
        let svg_view_btn = h.get_by_role_and_label(egui::accesskit::Role::Button, lang.t("export.svg"));
        assert!(
            svg_view_body.expand(1.0).contains_rect(svg_view_btn.rect()),
            "{size:?}: Scarica SVG (Vista intera) {:?} clipped against {svg_view_body:?}",
            svg_view_btn.rect()
        );

        run(&mut h, "export_png");
        let png_panel = open_panel(&mut h);
        let png_work = app(&mut h).probe.layout.unwrap().work;
        let png_body = body(png_panel);
        let png_btn = h.get_by_role_and_label(egui::accesskit::Role::Button, lang.t("export.downloadImage"));
        assert!(
            png_body.contains_rect(png_btn.rect())
                && png_btn.rect().bottom() <= png_body.bottom() - 4.0
                && png_btn.rect().right() <= png_work.right() - 24.0 + 0.5,
            "{size:?}: Scarica immagine {:?} clipped or overlaps 24 px resize handle (body={png_body:?}, work={png_work:?})",
            png_btn.rect()
        );

        // DXF and PDF previews stay untouched at 200 pt.
        for untouched in ["export_dxf", "export_pdf"] {
            run(&mut h, untouched);
            let preview_h = app(&mut h).form().and_then(|f| {
                f.fields.iter().find_map(|field| match field.kind {
                    bikecraft_egui::forms::Kind::Svg { height, .. } => Some(height),
                    _ => None,
                })
            });
            assert_eq!(preview_h, Some(200.0), "{size:?}: {untouched} keeps 200 pt preview");
        }
    }
}

#[test]
fn phone_sheet_reaches_ctas_by_scroll_without_overflow_and_keeps_footer_visible() {
    for dark in [false, true] {
        let theme = if dark { bikecraft_egui::settings::ThemeMode::Dark } else { bikecraft_egui::settings::ThemeMode::Light };
        let settings = Settings { lang: Lang::It, theme, ..Settings::default() };
        let mut h = Harness::builder().with_size(PHONE).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
            move |ui, app: &mut State| {
                let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
                app.ui(ui);
            },
            None,
        );
        h.step();
        app(&mut h).new_from_starter("road");
        settle(&mut h);
        let lang = app(&mut h).lang();

        // Le mie parti on phone: forced sheet, footer Chiudi visible, scroll reaches Scheda di misura vuota.
        run(&mut h, "from_catalog");
        app(&mut h).form_select("view", "mine".into());
        settle(&mut h);
        let layout = app(&mut h).probe.layout.unwrap();
        assert!(layout.forced_sheet, "dark={dark}: phone uses forced sheet");
        let panel = open_panel(&mut h);
        assert!(panel.left() >= 0.0 && panel.right() <= PHONE.x + 0.5, "dark={dark}: no horizontal overflow ({panel:?})");
        let close_rect = h
            .query_all_by_role_and_label(egui::accesskit::Role::Button, lang.t("common.close"))
            .map(|n| n.rect())
            .find(|r| panel.expand(2.0).contains_rect(*r))
            .expect("footer Chiudi in sheet");
        assert!(panel.expand(1.0).contains_rect(close_rect), "dark={dark}: footer Chiudi visible");
        let mut reached_blank = false;
        for _ in 0..16 {
            let blank_btn = h.get_by_role_and_label(egui::accesskit::Role::Button, lang.t("mine.blankCard"));
            if body(panel).intersects(blank_btn.rect()) && blank_btn.rect().right() <= PHONE.x + 0.5 {
                reached_blank = true;
                break;
            }
            wheel(&mut h, body(panel).center(), -80.0);
        }
        assert!(reached_blank, "dark={dark}: phone scroll reaches Scheda di misura vuota");

        // Disegno -> Esporta -> SVG and PNG/JPG on phone: scroll reaches both full buttons and
        // 2 CSS px inside left/right edges plus centre all hit the button (not the scrollbar track).
        app(&mut h).set_workspace(1);
        settle(&mut h);
        for (cmd, label_key) in [("export_svg", "sheet.downloadSvg"), ("export_png", "export.downloadImage")] {
            run(&mut h, cmd);
            let export_panel = open_panel(&mut h);
            assert!(export_panel.left() >= 0.0 && export_panel.right() <= PHONE.x + 0.5);
            let mut btn_rect = None;
            for _ in 0..16 {
                let r = h.get_by_role_and_label(egui::accesskit::Role::Button, lang.t(label_key)).rect();
                if body(export_panel).contains_rect(r) && r.right() <= PHONE.x + 0.5 {
                    btn_rect = Some(r);
                    break;
                }
                wheel(&mut h, body(export_panel).center(), -80.0);
            }
            let r = btn_rect.unwrap_or_else(|| panic!("dark={dark} {cmd}: phone scroll reaches {label_key}"));
            assert!(
                r.right() <= body(export_panel).right() - 6.0 + 0.5,
                "dark={dark} {cmd}: button clears 6 pt scrollbar track ({r:?} vs body {:?})",
                body(export_panel)
            );
            h.get_by_role_and_label(egui::accesskit::Role::Button, lang.t(label_key)).focus();
            h.step();
            let btn_id = h.ctx.memory(|m| m.focused()).expect("focused export button");
            for (tag, x) in [("left+2", r.left() + 2.0), ("center", r.center().x), ("right-2", r.right() - 2.0)] {
                h.event(Event::PointerMoved(egui::pos2(x, r.center().y)));
                h.step();
                assert!(
                    h.ctx.read_response(btn_id).is_some_and(|resp| resp.hovered()),
                    "dark={dark} {cmd}: {tag} (x={x:.1}) hits export button ({r:?}) rather than scrollbar"
                );
            }
        }
    }
}

#[test]
fn floating_window_resize_handles_work_without_stealing_footer_clicks() {
    let mut h = harness_in(Vec2::new(1440.0, 900.0), Lang::It, false);
    app(&mut h).new_from_starter("road");
    settle(&mut h);
    let lang = app(&mut h).lang();

    // At default right-docked placement, the full 24 CSS px right-edge and bottom-right corner
    // resize targets stay usable inside the viewport: drag from 22 px inside work.right().
    run(&mut h, "project_checks");
    let before = open_panel(&mut h);
    let work = app(&mut h).probe.layout.unwrap().work;
    let right_inner = egui::pos2(work.right() - 22.0, before.center().y);
    h.event(Event::PointerMoved(right_inner));
    h.step();
    h.event(Event::PointerButton { pos: right_inner, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    let right_dest = right_inner - Vec2::new(36.0, 0.0);
    h.event(Event::PointerMoved(right_dest));
    h.step();
    h.event(Event::PointerButton { pos: right_dest, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    settle(&mut h);
    let after_right = open_panel(&mut h);
    assert!(
        (before.width() - after_right.width() - 36.0).abs() <= 2.0,
        "right resize target usable 22 px inside viewport ({before:?} -> {after_right:?}, work={work:?})"
    );
    // Reset card prefs and test corner drag from 22 px inside work.right().
    let mut prefs = app(&mut h).prefs();
    prefs.wide_card = Default::default();
    app(&mut h).set_prefs(prefs);
    settle(&mut h);
    let before_corner = open_panel(&mut h);
    let corner_inner = egui::pos2(work.right() - 22.0, before_corner.bottom() + 2.0);
    h.event(Event::PointerMoved(corner_inner));
    h.step();
    h.event(Event::PointerButton { pos: corner_inner, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    let corner_dest = corner_inner + Vec2::new(-24.0, 40.0);
    h.event(Event::PointerMoved(corner_dest));
    h.step();
    h.event(Event::PointerButton { pos: corner_dest, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    settle(&mut h);
    let after_corner = open_panel(&mut h);
    assert!(
        (before_corner.width() - after_corner.width() - 24.0).abs() <= 2.0
            && (after_corner.height() - before_corner.height() - 40.0).abs() <= 2.0,
        "corner resize target usable 22 px inside viewport ({before_corner:?} -> {after_corner:?}, work={work:?})"
    );
    let mut prefs = app(&mut h).prefs();
    prefs.wide_card = Default::default();
    app(&mut h).set_prefs(prefs);
    settle(&mut h);

    // Dragging the bottom edge of a Kind::W card resizes it vertically.
    run(&mut h, "project_checks");
    let before = open_panel(&mut h);
    let grab = egui::pos2(before.center().x, before.bottom());
    h.event(Event::PointerMoved(grab));
    h.step();
    h.event(Event::PointerButton { pos: grab, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    let dest = grab + Vec2::new(0.0, 48.0);
    h.event(Event::PointerMoved(dest));
    h.step();
    h.event(Event::PointerButton { pos: dest, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    settle(&mut h);
    let after = open_panel(&mut h);
    assert!((after.height() - before.height() - 48.0).abs() <= 2.0, "bottom edge drag resized card ({before:?} -> {after:?})");

    // Clicking the bottom edge of footer Chiudi closes the panel instead of being stolen by bottom/corner grips.
    let close_rect = h
        .query_all_by_role_and_label(egui::accesskit::Role::Button, lang.t("common.close"))
        .map(|n| n.rect())
        .find(|r| after.expand(2.0).contains_rect(*r))
        .expect("footer Chiudi in card");
    assert!(close_rect.width() >= 24.0 && close_rect.height() >= 24.0);
    let pt = egui::pos2(close_rect.center().x, close_rect.bottom() - 2.0);
    h.event(Event::PointerMoved(pt));
    h.step();
    h.event(Event::PointerButton { pos: pt, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: pt, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    settle(&mut h);
    assert!(app(&mut h).panel().is_none(), "footer Chiudi click was not stolen by resize edge");
}

/// The raw engine wordings that must never reach the screen in any language.
/// These are the core's own message texts, not the UI's localized patterns
/// (the UI's own «must be between» in `geometry.range.closed` is legitimate).
const RAW_ENGINE_WORDINGS: [&str; 10] = [
    "is out of bounds",
    "are out of bounds",
    "Invalid frame specification",
    "invalid type: null",
    "does not match the",
    "differs from the",
    "Extra chain pairs must",
    "Belt pitch is",
    "Drivetrain dimensions or selection",
    "Front-end dimensions are",
];

#[test]
fn numeric_refusal_sweep_localized_marked_draft_kept_nothing_committed() {
    // E1 sweep: an out-of-range, an empty and a malformed value in the numeric
    // fields of the drivetrain chain panel each produce one localized reason,
    // mark the field, keep the draft and commit nothing.
    let project = include_str!("../../../../examples/gravel-drivetrain.json");
    for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
        let settings = Settings { lang, ..Settings::default() };
        let mut app = BikeCraftApp::new(&egui::Context::default(), settings, false);
        assert!(app.load(serde_json::from_str(project).unwrap(), None, "opened", true));
        app.open_command("chain");
        let before = bikecraft_host::project::save(&app.doc().document);
        let steps = app.doc().history.steps().len();

        let form = app.form().unwrap();
        let numeric: Vec<String> = form
            .fields
            .iter()
            .filter(|f| matches!(f.kind, bikecraft_egui::forms::Kind::Number { .. }) && f.enabled)
            .map(|f| f.key.clone())
            .collect();
        assert!(!numeric.is_empty(), "{lang:?}: chain panel has numeric fields");

        for key in &numeric {
            for bad in ["9999999", "", "abc"] {
                // Reset the panel between cases.
                app.close_panel();
                app.open_command("chain");
                let idx = app.form().unwrap().fields.iter().position(|f| &f.key == key).expect("field");
                app.panel_mut().unwrap().draft[idx] = bad.into();
                let accepted = app.apply_panel();
                if accepted {
                    // Empty is a valid "clear" for optional fields; skip those.
                    assert_eq!(bad, "", "{lang:?} {key}: {bad:?} unexpectedly accepted");
                    continue;
                }
                let err = app.panel().unwrap().error.clone().unwrap_or_default();
                assert!(!err.is_empty(), "{lang:?} {key} {bad:?}: a reason is shown");
                for raw in RAW_ENGINE_WORDINGS {
                    assert!(!err.contains(raw), "{lang:?} {key} {bad:?}: raw engine text: {err}");
                }
                // The draft is kept.
                let panel = app.panel().unwrap();
                let draft_idx = panel.draft_keys.iter().position(|k| k == key).expect("draft key");
                assert_eq!(panel.draft[draft_idx].trim(), bad.trim(), "{lang:?} {key}: draft kept");
                // Nothing committed.
                assert_eq!(app.doc().history.steps().len(), steps, "{lang:?} {key} {bad:?}: no commit");
                assert_eq!(bikecraft_host::project::save(&app.doc().document), before, "{lang:?} {key} {bad:?}: document unchanged");
            }
        }
    }
}

#[test]
fn no_raw_engine_text_in_any_language_across_panels() {
    // Point 2: trigger refusals across the drivetrain, frame and component
    // panels in all six languages; no raw engine wording reaches the error.
    let fixtures = [
        ("chain", include_str!("../../../../examples/gravel-drivetrain.json")),
        ("cranks", include_str!("../../../../examples/gravel-drivetrain.json")),
        ("pedals", include_str!("../../../../examples/gravel-drivetrain.json")),
        ("rear", include_str!("../../../../examples/gravel-drivetrain.json")),
        ("stem", include_str!("../../../../examples/gravel-drivetrain.json")),
        ("fork", include_str!("../../../../examples/gravel-drivetrain.json")),
        ("headset", include_str!("../../../../examples/gravel-drivetrain.json")),
    ];
    for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
        for (cmd, fixture) in &fixtures {
            let settings = Settings { lang, ..Settings::default() };
            let mut app = BikeCraftApp::new(&egui::Context::default(), settings, false);
            if !app.load(serde_json::from_str(fixture).unwrap(), None, "opened", true) {
                continue;
            }
            app.open_command(cmd);
            let Some(form) = app.form() else { continue };
            let numeric: Vec<String> = form
                .fields
                .iter()
                .filter(|f| matches!(f.kind, bikecraft_egui::forms::Kind::Number { .. }) && f.enabled)
                .map(|f| f.key.clone())
                .collect();
            for key in numeric.iter().take(3) {
                app.close_panel();
                app.open_command(cmd);
                let Some(form) = app.form() else { continue };
                let Some(idx) = form.fields.iter().position(|f| &f.key == key) else { continue };
                app.panel_mut().unwrap().draft[idx] = "9999999".into();
                if app.apply_panel() {
                    continue;
                }
                if let Some(err) = app.panel().unwrap().error.clone() {
                    for raw in RAW_ENGINE_WORDINGS {
                        assert!(!err.contains(raw), "{lang:?} {cmd} {key}: raw engine text: {err}");
                    }
                }
            }
        }
    }
}
