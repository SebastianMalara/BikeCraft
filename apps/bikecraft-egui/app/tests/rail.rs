//! The collapsed project tree (the left rail), headless on the real app frame: every icon
//! it shows does what its name says, by mouse, finger and keyboard, stays whole inside the
//! rail on low windows, and leaves the panel being edited alone.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::commands::{COMMANDS, Run};
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::{Settings, ThemeMode};
use bikecraft_egui::store::Memory;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Role, TouchPhase, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type State = Option<BikeCraftApp>;

const SIZES: [Vec2; 4] = [vec2(1440.0, 900.0), vec2(390.0, 844.0), vec2(844.0, 390.0), vec2(320.0, 568.0)];

#[derive(Clone, Copy, Debug)]
enum Press {
    Click,
    Touch,
    Enter,
    Space,
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..8 {
        h.step();
    }
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

/// A road project in `workspace`, no panel open, the tree collapsed, in a window of `size`
/// screen points at the interface scale `scale`.
fn project(size: Vec2, scale: f32, workspace: usize) -> Harness<'static, State> {
    let settings = Settings { lang: Lang::En, theme: ThemeMode::Light, ui_scale: scale, ..Settings::default() };
    let mut h = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| {
                let mut app = BikeCraftApp::new(ui.ctx(), settings.clone(), false);
                app.store = Box::new(Memory::default());
                app
            });
            app.ui(ui);
        },
        None,
    );
    h.step();
    app(&mut h).new_from_starter("road");
    app(&mut h).set_workspace(workspace);
    settle(&mut h);
    h.set_size(size / scale);
    settle(&mut h);
    app(&mut h).close_panel();
    let mut p = app(&mut h).prefs();
    p.tree_collapsed = true;
    app(&mut h).set_prefs(p);
    settle(&mut h);
    h
}

fn screen(h: &Harness<'static, State>) -> Rect {
    h.ctx.content_rect()
}

/// The accessible nodes of `role` named `label`: (egui's accesskit id, box).
fn nodes(h: &Harness<'static, State>, role: Role, label: &str) -> Vec<(egui::accesskit::NodeId, Rect)> {
    h.query_all_by_label(label).filter(|n| n.accesskit_node().role() == role).map(|n| (n.accesskit_node().locate().0, n.rect())).collect()
}

fn rail(h: &mut Harness<'static, State>) -> Rect {
    let layout = app(h).probe.layout.expect("layout");
    assert_eq!(layout.tree_mode, bikecraft_ui_kit::panels::TreeMode::Rail);
    layout.tree.expect("rail")
}

/// The rail's icon named `label`.
fn icon(h: &mut Harness<'static, State>, label: &str) -> Option<(egui::accesskit::NodeId, Rect)> {
    let rail = rail(h);
    nodes(h, Role::Button, label)
        .into_iter() // A ribbon button may bear the same name, and is larger.
        .find(|(_, r)| r.width() < 33.0 && r.center().x > rail.left() && r.center().x < rail.right())
}

fn names() -> [String; 5] {
    let t = |k| Lang::En.t(k).to_string();
    [format!("{} (⌘B)", t("expand")), t("geometry"), t("tubes"), t("components"), t("dimensions")]
}

fn focus(h: &mut Harness<'static, State>, node: egui::accesskit::NodeId) {
    h.event(Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Focus,
        target_tree: egui::accesskit::TreeId::ROOT,
        target_node: node,
        data: None,
    }));
    settle(h);
}

fn key(h: &mut Harness<'static, State>, key: Key) {
    for pressed in [true, false] {
        h.event(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
        h.step();
    }
    settle(h);
}

fn button(h: &mut Harness<'static, State>, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
}

fn touch(h: &mut Harness<'static, State>, pos: Pos2, phase: TouchPhase) {
    h.event(Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(1), phase, pos, force: None });
}

fn press(h: &mut Harness<'static, State>, (node, rect): (egui::accesskit::NodeId, Rect), how: Press) {
    let pos = rect.center();
    match how {
        Press::Click => {
            h.event(Event::PointerMoved(pos));
            h.step();
            button(h, pos, true);
            h.step();
            button(h, pos, false);
        }
        Press::Touch => {
            touch(h, pos, TouchPhase::Start);
            h.event(Event::PointerMoved(pos));
            button(h, pos, true);
            h.step();
            touch(h, pos, TouchPhase::End);
            button(h, pos, false);
            h.event(Event::PointerGone);
        }
        Press::Enter | Press::Space => {
            focus(h, node);
            key(h, if matches!(how, Press::Enter) { Key::Enter } else { Key::Space });
        }
    }
    settle(h);
}

fn tree_open(h: &Harness<'static, State>) -> bool {
    !nodes(h, Role::Button, &format!("{} (⌘B)", Lang::En.t("collapse"))).is_empty()
}

/// The tree's group `label` is open and its header is on screen.
fn group_shown(h: &Harness<'static, State>, label: &str) -> bool {
    let screen = screen(h).expand(0.5);
    tree_open(h)
        && h.query_all_by_label(label).any(|n| {
            n.accesskit_node().role() == Role::DisclosureTriangle
                && n.accesskit_node().data().is_expanded() == Some(true)
                && screen.contains_rect(n.rect())
        })
}

/// What the icon named `name` must have done.
fn done(h: &mut Harness<'static, State>, name: &str, forced: bool) -> Result<(), String> {
    let [expand, geometry, tubes, components, dimensions] = names();
    let cmd = app(h).panel().map(|p| p.cmd);
    let ok = if name == expand {
        tree_open(h)
    } else if name == geometry {
        cmd == Some("primary") && (forced || group_shown(h, &geometry))
    } else if name == dimensions && forced {
        cmd == Some("standard_dims")
    } else {
        assert!(name == tubes || name == components || name == dimensions);
        group_shown(h, name) && cmd.is_none()
    };
    if ok { Ok(()) } else { Err(format!("panel {cmd:?}, tree open {}, header shown {}", tree_open(h), group_shown(h, name))) }
}

#[test]
fn every_icon_in_the_rail_does_what_its_name_says() {
    let mut failed = Vec::new();
    for size in SIZES {
        for workspace in 0..3 {
            let forced = size.x < 1000.0;
            let shown: Vec<String> = {
                let mut h = project(size, 1.0, workspace);
                names().into_iter().filter(|n| icon(&mut h, n).is_some()).collect()
            };
            let wanted = if workspace == 0 { names().to_vec() } else { names()[..1].to_vec() };
            if shown != wanted {
                failed.push(format!("{size:?} ws{workspace}: shows {shown:?}"));
            }
            for name in &shown {
                for how in [Press::Click, Press::Touch, Press::Enter, Press::Space] {
                    let mut h = project(size, 1.0, workspace);
                    // Everything folded: the icon has to open its group itself.
                    let labels = names();
                    app(&mut h).doc_mut().tree_closed.extend(["geometry", "dimensions", "tubes", "components"].map(String::from));
                    app(&mut h).doc_mut().tree_closed.insert(format!("module:{}", labels[3]));
                    if name == &labels[0] {
                        app(&mut h).doc_mut().tree_closed.clear();
                    }
                    settle(&mut h);
                    let at = icon(&mut h, name).expect("icon");
                    press(&mut h, at, how);
                    if let Err(e) = done(&mut h, name, forced) {
                        failed.push(format!("{size:?} ws{workspace} {name} by {how:?}: {e}"));
                    }
                }
            }
        }
    }
    assert!(failed.is_empty(), "{} failures:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn every_rail_icon_is_whole_inside_the_rail_on_low_windows() {
    let mut failed = Vec::new();
    let sizes = [
        vec2(320.0, 568.0),
        vec2(568.0, 320.0),
        vec2(844.0, 390.0),
        vec2(667.0, 340.0),
        vec2(390.0, 844.0),
        vec2(1440.0, 900.0),
        vec2(1024.0, 768.0),
        vec2(360.0, 740.0),
    ];
    for size in sizes {
        for scale in [1.0, 1.3, 1.5] {
            for workspace in 0..3 {
                let mut h = project(size, scale, workspace);
                // The card ends with the last column of icons.
                let shown: Vec<Rect> = names().iter().filter_map(|n| icon(&mut h, n).map(|i| i.1)).collect();
                let card = rail(&mut h);
                let last = shown.iter().map(|r| r.right()).fold(0.0, f32::max);
                if card.right() - last > 9.0 {
                    failed.push(format!("{size:?} {scale} ws{workspace}: card {card:?} past its icons ({last})"));
                }
                for name in names().into_iter().take(if workspace == 0 { 5 } else { 1 }) {
                    let Some((node, _)) = icon(&mut h, &name) else {
                        failed.push(format!("{size:?} {scale}: no {name}"));
                        continue;
                    };
                    // The keyboard brings a scrolled-out icon into view.
                    focus(&mut h, node);
                    let inside = rail(&mut h).intersect(screen(&h)).expand(0.5);
                    let (_, rect) = icon(&mut h, &name).expect("still there");
                    if !inside.contains_rect(rect) || rect.width() < 31.5 || rect.height() < 31.5 {
                        failed.push(format!("{size:?} {scale} {name}: {rect:?} outside {inside:?}"));
                    }
                }
                // No drawing handle is a target or a keyboard stop under the rail.
                for n in h.query_all_by(|n| n.role() == Role::Slider) {
                    if n.rect().intersects(card) {
                        failed.push(format!("{size:?} {scale} ws{workspace}: handle {:?} under the rail", n.accesskit_node().label()));
                    }
                }
            }
        }
    }
    assert!(failed.is_empty(), "{} failures:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn the_tree_from_the_rail_leaves_the_edited_panel_alone_and_closes_in_one_step() {
    let [expand, _, tubes, components, _] = names();
    let back = format!("{} (⌘B)", Lang::En.t("collapse"));
    for size in [vec2(390.0, 844.0), vec2(360.0, 740.0)] {
        for name in [&expand, &tubes, &components] {
            for how in [Press::Click, Press::Touch, Press::Enter] {
                let mut h = project(size, 1.0, 0);
                app(&mut h).open_command("primary");
                settle(&mut h);
                app(&mut h).panel_mut().expect("panel").draft[0] = "577".into();
                settle(&mut h);
                let state = |app: &mut BikeCraftApp| {
                    let p = app.panel().expect("panel");
                    (p.cmd, p.opened, p.draft.clone(), app.doc().document.clone(), app.prefs(), app.pending_cmd)
                };
                let before = state(app(&mut h));
                let label = format!("{size:?} {name} by {how:?}");
                let at = icon(&mut h, name).expect("icon");
                press(&mut h, at, how);
                assert!(tree_open(&h), "{label}: list not open");
                let folded = state(app(&mut h));
                assert!((folded.0, folded.1, &folded.2, &folded.3) == (before.0, before.1, &before.2, &before.3), "{label}: panel changed");
                let close = nodes(&h, Role::Button, &back)[0];
                press(&mut h, close, how);
                assert!(!tree_open(&h), "{label}: list still open");
                assert!(state(app(&mut h)) == before, "{label}: panel changed on the way back");
            }
        }
    }
}

#[test]
fn a_row_picked_in_the_rail_list_opens_its_panel_and_closes_the_list() {
    let [_, _, tubes, _, _] = names();
    let mut h = project(vec2(390.0, 844.0), 1.0, 0);
    let at = icon(&mut h, &tubes).expect("icon");
    press(&mut h, at, Press::Touch);
    let (_, header) = nodes(&h, Role::DisclosureTriangle, &tubes)[0];
    let row = h
        .query_all_by(|n| n.role() == Role::Button)
        .map(|n| (n.accesskit_node().locate().0, n.rect()))
        .filter(|(_, r)| r.top() > header.bottom() && r.left() >= header.left() - 1.0 && r.right() <= header.right() + 1.0)
        .min_by(|a, b| a.1.top().total_cmp(&b.1.top()))
        .expect("a tube row");
    press(&mut h, row, Press::Touch);
    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("dimension"));
    assert!(!tree_open(&h));
}

/// Everything a list opened from the rail must not touch.
fn kept(app: &mut BikeCraftApp) -> String {
    let p = app.panel().expect("panel");
    format!(
        "{} {} {:?} {:?} {} {} {:?} {:?}",
        p.cmd,
        p.opened,
        p.draft,
        p.sel,
        app.doc().history.current(),
        app.doc().document,
        app.prefs(),
        app.pending_cmd
    ) + &app.doc().drawing.scene.to_string()
}

fn panel_drawn(h: &mut Harness<'static, State>) -> bool {
    app(h).probe.layout.expect("layout").params.is_some()
}

fn command_b(h: &mut Harness<'static, State>) {
    for pressed in [true, false] {
        h.event(Event::Key { key: Key::B, physical_key: None, pressed, repeat: false, modifiers: Modifiers::COMMAND });
        h.step();
    }
    settle(h);
}

/// Two applied edits, so there is an Undo history to lose.
fn edit_twice(h: &mut Harness<'static, State>) {
    for field in 0..2 {
        app(h).open_command("primary");
        settle(h);
        let value: f64 = app(h).panel().expect("panel").draft[field].parse().expect("number");
        app(h).panel_mut().expect("panel").draft[field] = (value + 5.0).to_string();
        assert!(app(h).apply_panel());
        app(h).close_panel();
        settle(h);
    }
}

#[test]
fn a_list_from_the_rail_takes_every_panels_place_and_gives_it_back() {
    let mut failed = Vec::new();
    let mut walked = 0;
    let collapse = format!("{} (⌘B)", Lang::En.t("collapse"));
    for size in [vec2(390.0, 844.0), vec2(360.0, 740.0)] {
        for command in COMMANDS.iter().filter(|c| matches!(c.run, Run::Panel { .. })) {
            let mut h = project(size, 1.0, 0);
            edit_twice(&mut h);
            let ctx = h.ctx.clone();
            app(&mut h).run_command(command.id, &ctx);
            settle(&mut h);
            // Full-window dialogs cover the rail, and some commands need a file first.
            if app(&mut h).panel().is_none() || !panel_drawn(&mut h) {
                continue;
            }
            if let Some(p) = app(&mut h).panel_mut() {
                if let Some((i, v)) = p.draft.iter().enumerate().find_map(|(i, v)| v.parse::<f64>().ok().map(|v| (i, v))) {
                    p.draft[i] = (v + 1.0).to_string();
                }
            }
            settle(&mut h);
            let before = kept(app(&mut h));
            walked += 1;
            for way in ["click", "touch", "Enter", "Esc", "⌘B"] {
                let label = format!("{size:?} {} back by {way}", command.id);
                let Some(expand) = icon(&mut h, &names()[0]) else {
                    failed.push(format!("{label}: no rail"));
                    break;
                };
                press(&mut h, expand, Press::Touch);
                if !tree_open(&h) || panel_drawn(&mut h) {
                    failed.push(format!("{label}: list {} panel drawn {}", tree_open(&h), panel_drawn(&mut h)));
                    break;
                }
                if app(&mut h).panel().is_none() || kept(app(&mut h)) != before {
                    failed.push(format!("{label}: opening changed the panel"));
                    break;
                }
                match way {
                    "Esc" => key(&mut h, Key::Escape),
                    "⌘B" => command_b(&mut h),
                    _ => {
                        let close = nodes(&h, Role::Button, &collapse)[0];
                        let how = match way {
                            "click" => Press::Click,
                            "touch" => Press::Touch,
                            _ => Press::Enter,
                        };
                        press(&mut h, close, how);
                    }
                }
                if tree_open(&h) || app(&mut h).panel().is_none() || !panel_drawn(&mut h) {
                    failed.push(format!("{label}: list open {}, panel open {}", tree_open(&h), app(&mut h).panel().is_some()));
                    break;
                }
                if kept(app(&mut h)) != before {
                    failed.push(format!("{label}: changed the panel"));
                }
                if !h.query_all_by_label(&names()[0]).any(|n| n.accesskit_node().is_focused()) {
                    failed.push(format!("{label}: focus not back on >>"));
                }
            }
        }
    }
    assert!(walked >= 40, "only {walked} panels walked");
    assert!(failed.is_empty(), "{} failures over {walked} panels:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn a_field_gets_its_focus_back_from_the_list() {
    let mut h = project(vec2(390.0, 844.0), 1.0, 0);
    app(&mut h).open_command("primary");
    settle(&mut h);
    let field = h.query_all_by(|n| n.role() == Role::TextInput).map(|n| n.accesskit_node().locate().0).next().expect("a field");
    focus(&mut h, field);
    command_b(&mut h);
    assert!(tree_open(&h), "⌘B opens the list where there is no room");
    key(&mut h, Key::Escape);
    assert!(!tree_open(&h));
    let focused = h.query_all_by(|n| n.role() == Role::TextInput).find(|n| n.accesskit_node().is_focused());
    assert_eq!(focused.map(|n| n.accesskit_node().locate().0), Some(field));
}

#[test]
fn folding_a_panel_never_opens_the_tree() {
    let fold = format!("{} (⌘E)", Lang::En.t("collapse"));
    let mut failed = Vec::new();
    for width in (700..=1100).step_by(50).chain([1066]) {
        for command in ["primary", "standard_dims", "routing"] {
            let mut h = project(vec2(width as f32, 768.0), 1.0, 0);
            let mut p = app(&mut h).prefs();
            p.tree_collapsed = false;
            app(&mut h).set_prefs(p);
            app(&mut h).open_command(command);
            settle(&mut h);
            let before = app(&mut h).probe.layout.expect("layout").tree_mode;
            // A phone-width sheet has no fold button: ⌘E does it.
            match nodes(&h, Role::Button, &fold).first() {
                Some(&button) => press(&mut h, button, Press::Click),
                None => {
                    let mut p = app(&mut h).prefs();
                    p.params_collapsed = true;
                    app(&mut h).set_prefs(p);
                    settle(&mut h);
                }
            }
            let after = app(&mut h).probe.layout.expect("layout").tree_mode;
            if after != before {
                failed.push(format!("{width} {command}: tree {before:?} -> {after:?}"));
            }
        }
    }
    assert!(failed.is_empty(), "{} failures:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn a_frame_without_components_or_tubes_shows_no_icon_for_them() {
    let [expand, geometry, tubes, components, dimensions] = names();
    let mut h = project(vec2(390.0, 844.0), 1.0, 0);
    // What the components group and the tubes icon read: the special-frame marker and the parts.
    app(&mut h).doc_mut().document["special_frame"] = serde_json::json!({"family": "long_john"});
    app(&mut h).close_panel();
    settle(&mut h);
    app(&mut h).doc_mut().drawing.parts.clear();
    settle(&mut h);
    let shown: Vec<String> = names().into_iter().filter(|n| icon(&mut h, n).is_some()).collect();
    assert!(!shown.contains(&tubes) && !shown.contains(&components), "{shown:?}");
    assert_eq!(shown.first(), Some(&expand));
    for name in [&geometry, &dimensions] {
        assert!(shown.contains(name), "{shown:?}");
    }
    let card = rail(&mut h);
    assert!(shown.iter().all(|n| card.contains_rect(icon(&mut h, n).unwrap().1)));
    let at = icon(&mut h, &expand).unwrap();
    press(&mut h, at, Press::Touch);
    assert!(tree_open(&h) && nodes(&h, Role::DisclosureTriangle, &tubes).len() == 1);
}
