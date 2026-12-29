//! The collapsed project tree (the left rail), headless on the real app frame: every icon
//! it shows does what its name says, by mouse, finger and keyboard, stays whole inside the
//! rail on low windows, and leaves the panel being edited alone.

use bikecraft_egui::app::{BikeCraftApp, ImportReview, ImportSource, Screen};
use bikecraft_egui::commands::{COMMANDS, Env, Run};
use bikecraft_egui::forms::Kind;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::io::Action;
use bikecraft_egui::settings::{Settings, ThemeMode, Units};
use bikecraft_egui::store::Memory;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Role, TouchPhase, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type State = Option<BikeCraftApp>;

const SIZES: [(Vec2, f32); 7] = [
    (vec2(1440.0, 900.0), 1.0),
    (vec2(1024.0, 768.0), 1.0),
    (vec2(390.0, 844.0), 1.0),
    (vec2(360.0, 740.0), 1.0),
    (vec2(844.0, 390.0), 1.0),
    (vec2(320.0, 568.0), 1.0),
    (vec2(667.0, 340.0), 1.5),
];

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
    [format!("{} (⌘B)", t("expand")), t("geometry"), t("tubes"), t("components"), t("dimensions.ground")]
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
        // Progetto's tree, the drawing's sheets or the model's bodies.
        let title = ["tree", "sheets", "bodies"][app(h).workspace];
        tree_open(h) && h.query_all_by_label(Lang::En.t(title)).next().is_some()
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
    for (size, scale) in SIZES {
        for workspace in 0..3 {
            let forced = app(&mut project(size, scale, workspace)).probe.layout.expect("layout").forced_rail;
            let shown: Vec<String> = {
                let mut h = project(size, scale, workspace);
                names().into_iter().filter(|n| icon(&mut h, n).is_some()).collect()
            };
            let wanted = if workspace == 0 { names().to_vec() } else { names()[..1].to_vec() };
            if shown != wanted {
                failed.push(format!("{size:?} ws{workspace}: shows {shown:?}"));
            }
            for name in &shown {
                for how in [Press::Click, Press::Touch, Press::Enter, Press::Space] {
                    let mut h = project(size, scale, workspace);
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
                    // Away from Geometry, the group asked for takes the keyboard.
                    let header = [&labels[2], &labels[3], &labels[4]].into_iter().any(|l| l == name) && app(&mut h).panel().is_none();
                    if header && !h.query_all_by_label(name).any(|n| n.accesskit_node().is_focused()) {
                        failed.push(format!("{size:?} ws{workspace} {name} by {how:?}: group header without focus"));
                    }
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
                // Whole before any keyboard help, clear of each other and of the 2D/3D switch.
                let bounds = rail(&mut h).intersect(screen(&h)).expand(0.5);
                let all: Vec<Rect> = names().iter().filter_map(|n| icon(&mut h, n).map(|i| i.1)).collect();
                let switch: Vec<Rect> = ["2D", "3D"].iter().flat_map(|l| nodes(&h, Role::RadioButton, l)).map(|n| n.1).collect();
                for (i, r) in all.iter().enumerate() {
                    if !bounds.contains_rect(*r) || all[..i].iter().any(|o| o.shrink(0.5).intersects(*r)) {
                        failed.push(format!("{size:?} {scale} ws{workspace}: icon {r:?} cut or over another"));
                    }
                }
                if switch.iter().any(|r| r.intersects(rail(&mut h))) {
                    failed.push(format!("{size:?} {scale} ws{workspace}: 2D/3D under the rail"));
                }
                // Further columns of icons take no room from the drawing.
                let layout = app(&mut h).probe.layout.expect("layout");
                if layout.free.left() - layout.work.left() > 64.5 {
                    failed.push(format!("{size:?} {scale} ws{workspace}: drawing starts at {}", layout.free.left()));
                }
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
                // One beside the rail stays a target, its hit box cut back to the rail's edge.
                let cut = h.query_all_by(|n| n.role() == Role::Slider).any(|n| (n.rect().left() - card.right() - 0.5).abs() < 0.1);
                if (size, scale, workspace) == (vec2(667.0, 340.0), 1.5, 0) && !cut {
                    let near: Vec<Rect> = h.query_all_by(|n| n.role() == Role::Slider).map(|n| n.rect()).collect();
                    failed.push(format!("no handle left beside the rail {card:?}: {near:?}"));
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
    command_key(h, Key::B);
}

fn command_key(h: &mut Harness<'static, State>, key: Key) {
    shortcut(h, Modifiers::COMMAND, key);
}

fn shortcut(h: &mut Harness<'static, State>, modifiers: Modifiers, key: Key) {
    h.key_press_modifiers(modifiers, key);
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

/// Change the open panel without applying it: a number, another choice, a colour or a new row.
fn type_something(app: &mut BikeCraftApp) {
    let cmd = app.panel().expect("panel").cmd;
    let draft = app.panel().expect("panel").draft.clone();
    if let Some((i, v)) = draft.iter().enumerate().find_map(|(i, v)| v.parse::<f64>().ok().map(|v| (i, v))) {
        app.panel_mut().expect("panel").draft[i] = (v + 1.0).to_string();
    } else if cmd == "routing" {
        app.form_action("add_guide");
    } else if cmd == "colours" {
        app.panel_mut().expect("panel").draft[0] = "#123456".into();
    } else if let Some(form) = app.form() {
        let other = form.fields.iter().filter(|f| f.enabled).find_map(|f| {
            let options: Vec<&str> = match &f.kind {
                Kind::Choice(o) | Kind::Chips(o) => o.iter().map(|o| o.0.as_str()).collect(),
                Kind::Switch(o) => o.iter().map(|o| o.0).collect(),
                _ => return None,
            };
            options.into_iter().find(|o| *o != f.value).map(|o| (f.key.clone(), o.to_string()))
        });
        if let Some((key, value)) = other {
            app.form_select(&key, value);
            return;
        }
        // Else the button that adds what the panel edits, an empty number, a box to tick or a text.
        const ADDS: [&str; 6] = ["add", "mount", "enable", "seed", "capture", "appearance.add"];
        if let Some(add) = form.fields.iter().find(|f| f.enabled && f.kind == Kind::Button && ADDS.iter().any(|a| f.key.starts_with(a))) {
            app.form_action(&add.key);
            return;
        }
        let typed = form.fields.iter().enumerate().filter(|(_, f)| f.enabled).find_map(|(i, f)| match f.kind {
            Kind::Number { .. } => Some((i, "12".into())),
            Kind::Check => Some((i, (f.value != "true").to_string())),
            Kind::Text => Some((i, format!("{}x", f.value))),
            _ => None,
        });
        if let Some((i, value)) = typed {
            if let Some(slot) = app.panel_mut().expect("panel").draft.get_mut(i) {
                *slot = value;
            }
        }
    }
}

/// Commands with no panel beside the rail at phone widths (full-window dialogs, file pickers).
const SKIPPED: &[&str] = &["drive_wizard", "separate_window", "view_chainstay", "view_cockpit", "view_seatstay", "view_side"];
/// Panels this walk cannot type into, even with a drive train: they are walked as they open.
const UNTYPED: &[&str] = &[
    "beam",            // With this project, only read-only values and buttons.
    "connections",     // Tables only.
    "drive_compat",    // One button, to the configurator.
    "export_reports",  // A status row and download buttons.
    "frame_bag",       // One button: Configure.
    "import_geometry", // Buttons that take a file or a link.
    "kinematics",      // Its own view, with no form draft.
    "open_freecad",    // Two read-only rows and a button.
    "open_solidcraft", // Two read-only rows and a button.
    "project_checks",  // Two tables.
    "reset_dims",      // A read-only list and a disabled button.
    "size_run",        // Its own editor, which this walk does not reach: it types into form drafts.
    "vs_photo",        // One button, which picks a photo.
];

#[test]
fn a_list_from_the_rail_takes_every_panels_place_and_gives_it_back() {
    let mut failed = Vec::new();
    let mut walked = 0;
    let (mut skipped, mut untyped) = (Vec::new(), Vec::new());
    let collapse = format!("{} (⌘B)", Lang::En.t("collapse"));
    let gravel: serde_json::Value = serde_json::from_str(include_str!("../../../../examples/gravel-drivetrain.json")).expect("example");
    let phones = [vec2(390.0, 844.0), vec2(360.0, 740.0)];
    // The project's own workspace takes every panel; Disegno and 3D take theirs.
    for (workspace, size) in (0..3).flat_map(|w| phones.map(|s| (w, s))) {
        let env = [None, Some(Env::Disegno), Some(Env::Model)][workspace];
        for command in COMMANDS.iter().filter(|c| matches!(c.run, Run::Panel { .. }) && env.is_none_or(|e| c.env == e)) {
            let mut h = project(size, 1.0, 0);
            assert!(app(&mut h).load(gravel.clone(), None, "test", false));
            settle(&mut h);
            edit_twice(&mut h);
            app(&mut h).set_workspace(workspace);
            let mut p = app(&mut h).prefs();
            p.tree_collapsed = true;
            app(&mut h).set_prefs(p);
            settle(&mut h);
            let ctx = h.ctx.clone();
            app(&mut h).run_command(command.id, &ctx);
            settle(&mut h);
            let label = |way: &str| format!("ws{workspace} {size:?} {} back by {way}", command.id);
            // Full-window dialogs cover the rail, and some commands need a file first.
            if app(&mut h).panel().is_none() || !panel_drawn(&mut h) {
                skipped.push(command.id);
                continue;
            }
            let unedited = kept(app(&mut h));
            type_something(app(&mut h));
            settle(&mut h);
            let before = kept(app(&mut h));
            if before == unedited {
                untyped.push(command.id);
            }
            walked += 1;
            for (turn, way) in ["click", "touch", "Enter", "Esc", "⌘B"].into_iter().enumerate() {
                let label = label(way);
                // Each icon opens the list in turn; Disegno and 3D have `>>` only.
                let [expand, _, tubes, components, _] = names();
                let mut opener = [&expand, &tubes, &components][turn % 3];
                if icon(&mut h, opener).is_none() {
                    opener = &expand;
                }
                let Some(at) = icon(&mut h, opener) else {
                    failed.push(format!("{label}: no rail"));
                    break;
                };
                // Adding a decal leaves its field focused: the field gets the focus back then, not the icon.
                let field = h
                    .ctx
                    .memory(|m| m.focused())
                    .filter(|_| h.query_all_by(|n| n.role() == Role::TextInput && n.is_focused()).count() == 1);
                press(&mut h, at, if turn % 2 == 0 { Press::Click } else { Press::Touch });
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
                let back = match field {
                    Some(field) => h.ctx.memory(|m| m.focused()) == Some(field),
                    None => h.query_all_by_label(opener).any(|n| n.accesskit_node().is_focused()),
                };
                if !back {
                    failed.push(format!("{label}: focus not back on {}", if field.is_some() { "the field" } else { opener }));
                }
            }
        }
    }
    skipped.sort_unstable();
    skipped.dedup();
    untyped.sort_unstable();
    untyped.dedup();
    println!("walked {walked}\nskipped {skipped:?}\nuntyped {untyped:?}");
    assert_eq!(skipped, SKIPPED, "panels not walked changed");
    assert_eq!(untyped, UNTYPED, "panels walked without a typed value changed");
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
    // A tap or click on an icon with the field focused, then `<<` or ⌘B.
    for how in [Press::Click, Press::Touch] {
        for back_by_key in [false, true] {
            focus(&mut h, field);
            let at = icon(&mut h, &names()[2]).expect("tubes");
            press(&mut h, at, how);
            assert!(tree_open(&h));
            if back_by_key {
                command_b(&mut h);
            } else {
                let close = nodes(&h, Role::Button, &format!("{} (⌘B)", Lang::En.t("collapse")))[0];
                press(&mut h, close, how);
            }
            assert!(!tree_open(&h));
            let focused = h.query_all_by(|n| n.role() == Role::TextInput).any(|n| n.accesskit_node().is_focused());
            let icon_focused = h.query_all_by_label(&names()[2]).any(|n| n.accesskit_node().is_focused());
            assert!(focused || icon_focused, "{how:?} {back_by_key}: focus lost");
        }
    }
}

#[test]
fn folding_a_panel_never_opens_the_tree() {
    let fold = format!("{} (⌘E)", Lang::En.t("collapse"));
    let mut failed = Vec::new();
    for width in (700..=1100).step_by(50).chain([1066]) {
        for command in ["primary", "standard_dims", "wheels"] {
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
                None => command_key(&mut h, Key::E),
            }
            assert!(app(&mut h).prefs().params_collapsed, "{width} {command}: the panel did not fold");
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
    // Only the marker and the parts are read. The core builds a marked frame only from a full
    // material study, so the two are set on the project in memory.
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
    assert!(tree_open(&h));
}

/// Everything a shortcut can change, behind a modal or not.
fn behind(app: &mut BikeCraftApp) -> String {
    let panel = app.panel().map(|p| (p.cmd, p.draft.clone()));
    let doc = app.has_doc().then(|| (app.doc().history.current(), app.doc().document.to_string(), format!("{:?}", app.doc().views)));
    format!(
        "{} {:?} {} {} {:?} {panel:?} {doc:?} {:?} {} {} {} {:?}",
        app.workspace,
        app.screen,
        app.active,
        app.docs.len(),
        app.prefs(),
        app.pending_cmd,
        app.settings_open,
        app.about_open,
        app.prompt.is_some(),
        app.settings.theme
    )
}

/// A project with an applied edit and a typed one, then the modal named.
fn modal(size: Vec2, name: &str) -> Harness<'static, State> {
    let mut h = project(size, 1.0, 0);
    edit_twice(&mut h);
    app(&mut h).open_command("primary");
    settle(&mut h);
    app(&mut h).panel_mut().expect("panel").draft[0] = "577".into();
    settle(&mut h);
    let ctx = h.ctx.clone();
    match name {
        "pending changes" => app(&mut h).dismiss_panel(),
        "quit" => app(&mut h).run(Action::Quit, &ctx),
        "close tab" => app(&mut h).request_close(0),
        "about" => app(&mut h).run(Action::About, &ctx),
        "settings" => app(&mut h).run(Action::Settings, &ctx),
        "templates" => app(&mut h).run(Action::Templates, &ctx),
        "share" => app(&mut h).run(Action::Share, &ctx),
        "archive" => app(&mut h).run(Action::Archive, &ctx),
        "link" => app(&mut h).link_dialog = Some("https://example.com".into()),
        "import review" => {
            app(&mut h).import_review = Some(ImportReview {
                source: ImportSource::Bikegeocalc,
                file: "x".into(),
                result: Err("x".into()),
                solve_error: None,
                button_error: None,
                reason_status: None,
                ref_cache: Default::default(),
            })
        }
        // A BicycleCAD file under review asks for its starting preset.
        "starting project" => {
            let bcad = include_str!("../../../../tests/fixtures/core_contract/v1/bcad_geometry.bcad");
            let preset = app(&mut h).default_bcad_preset();
            app(&mut h).review_bcad("a.bcad".into(), bcad.into(), preset);
        }
        "wizard" => app(&mut h).wizard = Some(bikecraft_egui::wizard::Wizard::new()),
        other => panic!("{other}"),
    }
    settle(&mut h);
    h
}

#[test]
fn no_shortcut_reaches_behind_a_modal() {
    let mut failed = Vec::new();
    for size in [vec2(390.0, 844.0), vec2(1440.0, 900.0)] {
        for name in [
            "pending changes",
            "quit",
            "close tab",
            "about",
            "settings",
            "templates",
            "share",
            "archive",
            "link",
            "import review",
            "starting project",
            "wizard",
        ] {
            let mut h = modal(size, name);
            if h.ctx.memory(|m| m.top_modal_layer()).is_none() {
                failed.push(format!("{size:?} {name}: no modal open"));
                continue;
            }
            for command in COMMANDS {
                let Some(s) = command.shortcut else { continue };
                // ⌘, closes Settings: its own.
                // The zoom shortcuts are checked below.
                if command.id == "settings" && name == "settings" || ["fit_view", "zoom_in", "zoom_out"].contains(&command.id) {
                    continue;
                }
                let before = behind(app(&mut h));
                let keys = s.egui();
                shortcut(&mut h, keys.modifiers, keys.logical_key);
                if behind(app(&mut h)) != before || h.ctx.memory(|m| m.top_modal_layer()).is_none() {
                    failed.push(format!("{size:?} {name}: {} reached behind", command.id));
                    h = modal(size, name);
                }
            }
            // The zoom shortcuts still work, and touch the view alone.
            for (what, zoom) in [("⌘=", Key::Equals), ("⌘−", Key::Minus), ("⌘+", Key::Plus), ("⌘0", Key::Num0)] {
                if what == "⌘0" {
                    // Fit view needs a view that was moved.
                    command_key(&mut h, Key::Equals);
                }
                let (before, views) = (behind(app(&mut h)), app(&mut h).doc().views);
                command_key(&mut h, zoom);
                let zoomed = app(&mut h).doc().views;
                app(&mut h).doc_mut().views = views;
                if zoomed == views || behind(app(&mut h)) != before || h.ctx.memory(|m| m.top_modal_layer()).is_none() {
                    failed.push(format!("{size:?} {name}: {what} did not zoom alone"));
                }
                app(&mut h).doc_mut().views = zoomed;
            }
            if name == "settings" {
                command_key(&mut h, Key::Comma);
                if app(&mut h).settings_open {
                    failed.push(format!("{size:?}: ⌘, does not close Settings"));
                }
            }
        }
    }
    assert!(failed.is_empty(), "{} failures:\n{}", failed.len(), failed.join("\n"));
}

/// The texture names painted inside `rect`.
fn painted(h: &Harness<'static, State>, rect: Rect) -> Vec<String> {
    let manager = h.ctx.tex_manager();
    let manager = manager.read();
    h.output()
        .shapes
        .iter()
        .filter(|s| rect.contains_rect(s.shape.visual_bounding_rect()))
        .filter_map(|s| manager.meta(s.shape.texture_id()).map(|m| m.name.clone()))
        .filter(|n| n.starts_with("icon-chevrons"))
        .collect()
}

#[test]
fn the_chevrons_point_along_the_side_the_tree_is_on() {
    use bikecraft_ui_kit::panels::Edge;
    for (edge, open, close) in
        [(Edge::Left, "icon-chevrons-right", "icon-chevrons-left"), (Edge::Right, "icon-chevrons-left", "icon-chevrons-right")]
    {
        let mut h = project(vec2(1440.0, 900.0), 1.0, 0);
        let mut p = app(&mut h).prefs();
        p.tree_edge = Some(edge);
        app(&mut h).set_prefs(p);
        settle(&mut h);
        let at = icon(&mut h, &names()[0]).expect("expand");
        let shown = painted(&h, at.1.expand(1.0));
        assert!(shown.len() == 1 && shown[0].starts_with(open), "{edge:?} rail: {shown:?}");
        press(&mut h, at, Press::Click);
        let back = nodes(&h, Role::Button, &format!("{} (⌘B)", Lang::En.t("collapse")))[0];
        h.event(Event::PointerGone);
        settle(&mut h);
        let shown = painted(&h, back.1.expand(1.0));
        assert!(shown.len() == 1 && shown[0].starts_with(close), "{edge:?} tree: {shown:?}");
    }
}

/// A phone with `primary` open, a value typed, and the list opened from the rail.
fn with_list() -> (Harness<'static, State>, String) {
    let mut h = project(vec2(390.0, 844.0), 1.0, 0);
    edit_twice(&mut h);
    app(&mut h).open_command("primary");
    settle(&mut h);
    app(&mut h).panel_mut().expect("panel").draft[0] = "577".into();
    settle(&mut h);
    let before = kept(app(&mut h));
    let at = icon(&mut h, &names()[2]).expect("tubes");
    press(&mut h, at, Press::Touch);
    assert!(tree_open(&h) && !panel_drawn(&mut h));
    (h, before)
}

#[test]
fn turning_the_phone_keeps_the_list_and_the_panel() {
    let (mut h, before) = with_list();
    for size in [vec2(844.0, 390.0), vec2(390.0, 844.0)] {
        h.set_size(size);
        settle(&mut h);
        assert!(tree_open(&h) && !panel_drawn(&mut h), "{size:?}");
        assert_eq!(kept(app(&mut h)), before);
    }
    key(&mut h, Key::Escape);
    assert!(!tree_open(&h) && panel_drawn(&mut h));
    assert_eq!(kept(app(&mut h)), before);
    // The next Esc is the panel's: it asks about the typed value.
    key(&mut h, Key::Escape);
    assert!(app(&mut h).pending_cmd.is_some());
}

#[test]
fn a_wider_window_ends_the_list_and_gives_the_panel_back() {
    for folded in [false, true] {
        let (mut h, _) = with_list();
        h.set_size(vec2(1440.0, 900.0));
        settle(&mut h);
        let mut p = app(&mut h).prefs();
        p.tree_collapsed = folded;
        app(&mut h).set_prefs(p);
        settle(&mut h);
        assert!(panel_drawn(&mut h));
        assert_eq!(tree_open(&h), !folded);
        h.set_size(vec2(390.0, 844.0));
        settle(&mut h);
        assert!(!tree_open(&h) && panel_drawn(&mut h), "the list came back");
        assert_eq!(app(&mut h).panel().expect("panel").draft[0], "577");
    }
}

#[test]
fn command_e_with_the_list_open_brings_the_panel_back_as_it_was() {
    let (mut h, before) = with_list();
    command_key(&mut h, Key::E);
    assert!(!tree_open(&h) && panel_drawn(&mut h));
    assert_eq!(kept(app(&mut h)), before);
}

#[test]
fn an_open_drop_down_closes_when_the_list_opens() {
    for by_key in [false, true] {
        let mut h = project(vec2(390.0, 844.0), 1.0, 0);
        app(&mut h).open_command("wheels");
        settle(&mut h);
        let combo = h
            .query_all_by(|n| n.role() == Role::ComboBox)
            .map(|n| (n.accesskit_node().locate().0, n.rect()))
            .next_back()
            .expect("a drop-down");
        press(&mut h, combo, Press::Click);
        assert!(egui::Popup::is_any_open(&h.ctx), "drop-down open");
        if by_key {
            command_b(&mut h);
        } else {
            let at = icon(&mut h, &names()[2]).expect("tubes");
            press(&mut h, at, Press::Touch);
        }
        assert!(tree_open(&h) && !egui::Popup::is_any_open(&h.ctx), "by key {by_key}");
    }
}

#[test]
fn every_rail_icon_is_named_in_every_language() {
    for lang in Lang::ALL {
        let mut h = project(vec2(390.0, 844.0), 1.0, 0);
        app(&mut h).settings.lang = lang;
        settle(&mut h);
        let t = |k| lang.t(k).to_string();
        for name in [format!("{} (⌘B)", t("expand")), t("geometry"), t("tubes"), t("components"), t("dimensions.ground")] {
            assert!(icon(&mut h, &name).is_some(), "{}: no {name}", lang.code());
        }
    }
}

#[test]
fn piece_h_ground_heading_keeps_its_full_name_and_clears_the_eye_and_reset() {
    for (lang, name) in Lang::ALL.into_iter().zip([
        "Quote riferite al suolo", "Ground-referenced dimensions", "Bodenbezogene Maße",
        "Cotas referidas al suelo", "Cotes rapportées au sol", "Cotas referidas ao solo",
    ]) {
        let mut h = project(vec2(1440.0, 900.0), 1.0, 0);
        let a = app(&mut h);
        a.settings.lang = lang;
        let mut prefs = a.prefs();
        prefs.tree_collapsed = false;
        a.set_prefs(prefs);
        for moved in [false, true] {
            if moved {
                let doc = app(&mut h).doc_mut();
                doc.document = bikecraft_presentation::standard_dimensions::with_step(&doc.document, "reach", 2);
            }
            settle(&mut h);
            let [(_, heading)] = nodes(&h, Role::DisclosureTriangle, name).try_into().expect("full name on the disclosure");
            let controls = if moved { "readings_reset" } else { "readings_hide" };
            let [(_, button)] = nodes(&h, Role::Button, lang.t(controls)).try_into().expect("header control");
            let drawn = h.output().shapes.iter().find_map(|s| {
                let egui::Shape::Text(text) = &s.shape else { return None };
                let drawn = text.galley.text().trim_end_matches('…');
                let rect = text.galley.rect.translate(text.pos.to_vec2());
                (!drawn.is_empty() && name.starts_with(drawn) && heading.contains(rect.center())).then_some(rect)
            }).expect("one-row heading is painted");
            assert!(drawn.right() < button.left(), "{name}: {drawn:?} covers {button:?}");
        }
    }
}

// ----- the rail beside the touch targets and the layout ------------------------------

/// A finger's tap on a point of the screen.
fn tap(h: &mut Harness<'static, State>, pos: Pos2) {
    touch(h, pos, TouchPhase::Start);
    h.event(Event::PointerMoved(pos));
    button(h, pos, true);
    h.step();
    // The harness gives each event a frame: the finger lifts after the pointer, or it reads as a mouse.
    button(h, pos, false);
    touch(h, pos, TouchPhase::End);
    h.event(Event::PointerGone);
    settle(h);
}

fn handle_at(h: &Harness<'static, State>, id: &str) -> Pos2 {
    let all = h.ctx.data(|d| d.get_temp::<Vec<(String, Pos2)>>(egui::Id::NULL.with("canvas-handle-ids"))).expect("handles");
    all.into_iter().find(|(i, _)| i == id).map(|(_, at)| at).unwrap_or_else(|| panic!("no handle {id}"))
}

/// Pan the drawing until the handle `id` stands at `to`.
fn put(h: &mut Harness<'static, State>, id: &str, to: Pos2) {
    let delta = to - handle_at(h, id);
    app(h).doc_mut().views[0].as_mut().expect("view").pan(delta);
    settle(h);
    assert!(handle_at(h, id).distance(to) < 0.5, "{id} did not move to {to:?}");
}

type Opened = (&'static str, egui::Id);

fn opened(h: &mut Harness<'static, State>) -> Option<Opened> {
    let cmd = app(h).panel().map(|p| p.cmd)?;
    Some((cmd, h.ctx.memory(|m| m.focused())?))
}

/// A handle that a finger's tap on a desktop window opens in the panel `cmd`, or in another one.
fn handle_opening(cmd: &str, same: bool) -> (String, Opened) {
    let ids = {
        let h = project(vec2(1440.0, 900.0), 1.0, 0);
        h.ctx.data(|d| d.get_temp::<Vec<(String, Pos2)>>(egui::Id::NULL.with("canvas-handle-ids"))).expect("handles")
    };
    for (id, _) in ids.into_iter().filter(|(id, _)| !id.starts_with("component/")) {
        let mut h = project(vec2(1440.0, 900.0), 1.0, 0);
        let at = handle_at(&h, &id);
        tap(&mut h, at);
        if let Some(want) = opened(&mut h).filter(|w| (w.0 == cmd) == same) {
            return (id, want);
        }
    }
    panic!("no handle opens {cmd} (same {same})");
}

#[test]
fn a_finger_beside_the_rail_gets_the_handle_and_on_the_rail_does_not() {
    let (id, want) = handle_opening("primary", true);
    for (size, scale) in [(vec2(844.0, 390.0), 1.0), (vec2(844.0, 390.0), 1.5), (vec2(667.0, 340.0), 1.0), (vec2(667.0, 340.0), 1.5)] {
        // Beside the rail, on its card next to a handle beside it, and on a handle under it.
        for (what, handle, finger) in [("beside", 4.0, 4.0), ("on the card", 4.0, -3.0), ("under", -4.0, -3.0)] {
            let mut h = project(size, scale, 0);
            let card = rail(&mut h);
            put(&mut h, &id, egui::pos2(card.right() + handle, card.center().y));
            tap(&mut h, egui::pos2(card.right() + finger, card.center().y));
            assert!(!tree_open(&h), "{size:?} {scale} {what}: the rail acted");
            let got = opened(&mut h);
            assert_eq!(got, (what == "beside").then_some(want), "{size:?} {scale} {what}");
        }
    }
}

#[test]
fn a_tap_on_a_handle_beside_the_rail_list_brings_the_panel_back_on_its_field() {
    let same = handle_opening("primary", true);
    let other = handle_opening("primary", false);
    for size in [vec2(390.0, 844.0), vec2(360.0, 740.0)] {
        for ((id, want), apply) in [(&same, false), (&other, false), (&other, true)] {
            let mut h = project(size, 1.0, 0);
            app(&mut h).open_command("primary");
            settle(&mut h);
            // Apply needs a value the frame takes; the others never apply it.
            let typed = if apply { "401" } else { "577" };
            app(&mut h).panel_mut().expect("panel").draft[0] = typed.into();
            let at = icon(&mut h, &names()[2]).expect("tubes");
            press(&mut h, at, Press::Touch);
            assert!(tree_open(&h) && !panel_drawn(&mut h));
            let list = app(&mut h).probe.layout.and_then(|l| l.tree).expect("list");
            let canvas = app(&mut h).probe.canvas.expect("canvas");
            put(&mut h, id, egui::pos2(list.right() + 30.0, canvas.center().y));
            let spot = handle_at(&h, id);
            tap(&mut h, spot);
            // Another panel first asks about the typed value, as with the list shut.
            if want.0 != "primary" {
                assert!(app(&mut h).pending_cmd.is_some(), "{size:?}: {} opened over a typed value", want.0);
                // Cancel keeps the typed value and the panel; the same tap asks again.
                app(&mut h).answer_pending(None);
                settle(&mut h);
                let kept = app(&mut h).panel().map(|p| (p.cmd, p.draft[0].clone()));
                assert_eq!(kept, Some(("primary", typed.to_owned())), "{size:?}: after Cancel");
                if !tree_open(&h) {
                    let at = icon(&mut h, &names()[2]).expect("tubes");
                    press(&mut h, at, Press::Touch);
                }
                let spot = handle_at(&h, id);
                tap(&mut h, spot);
                assert!(app(&mut h).pending_cmd.is_some(), "{size:?}: not asked again");
                app(&mut h).answer_pending(Some(apply));
                settle(&mut h);
            }
            assert!(!tree_open(&h) && panel_drawn(&mut h), "{size:?} {}: the list stayed", want.0);
            assert_eq!(opened(&mut h), Some(*want), "{size:?}");
            if apply {
                let stack = app(&mut h).doc().document.to_string().contains("401");
                assert!(stack, "{size:?}: Apply did not write the typed value");
            }
            let panel = app(&mut h).probe.layout.and_then(|l| l.params).expect("panel");
            let field = h.ctx.read_response(want.1).expect("the field is drawn").rect;
            assert!(panel.expand(1.0).contains_rect(field), "{size:?} {}: {field:?} outside {panel:?}", want.0);
            if want.0 == "primary" {
                assert_eq!(app(&mut h).panel().expect("panel").draft[0], typed, "{size:?}");
            }
        }
    }
}

/// The chainstay plan on a phone, moved or not, resized to `to` and back, with the list open or
/// not: (the view before, the view after).
fn plan_resized(to: Vec2, moved: bool, list: bool) -> [bikecraft_egui::app::ViewXf; 2] {
    let mut h = project(vec2(390.0, 844.0), 1.0, 0);
    let doc = serde_json::from_str(include_str!("../../../../tests/fixtures/rear_clearance_assumed_29.json")).expect("fixture");
    assert!(app(&mut h).load(doc, None, "test", false));
    settle(&mut h);
    app(&mut h).open_command("chainstays");
    settle(&mut h);
    app(&mut h).form_action("add_bend");
    assert!(app(&mut h).apply_panel());
    app(&mut h).close_panel();
    app(&mut h).open_command("chainstays");
    app(&mut h).form_select("diagram_view", "plan".into());
    settle(&mut h);
    if moved {
        app(&mut h).doc_mut().plan_view.as_mut().expect("plan view").pan(vec2(20.0, 12.0));
        settle(&mut h);
    }
    let before = app(&mut h).doc().plan_view.expect("plan view");
    if list {
        let at = icon(&mut h, &names()[2]).expect("tubes");
        press(&mut h, at, Press::Touch);
        assert!(tree_open(&h));
    }
    for size in [to, vec2(390.0, 844.0)] {
        h.set_size(size);
        settle(&mut h);
        assert_eq!(tree_open(&h), list, "{size:?}: the list");
    }
    if list {
        key(&mut h, Key::Escape);
        assert!(!tree_open(&h) && panel_drawn(&mut h));
    }
    [before, app(&mut h).doc().plan_view.expect("plan view")]
}

#[test]
fn the_plan_view_is_kept_through_a_turn_with_the_list_open() {
    let (turned, smaller) = (vec2(844.0, 390.0), vec2(360.0, 740.0));
    for moved in [false, true] {
        for to in [turned, smaller] {
            let [before, open] = plan_resized(to, moved, true);
            assert!(open == plan_resized(to, moved, false)[1], "{to:?} moved {moved}: the list changes the plan view");
            // A turn can push a moved plan off the canvas, and then it is fitted again.
            if !moved || to == smaller {
                assert!(open == before, "{to:?} moved {moved}: not kept");
            }
        }
    }
}

/// The focused row of an open drop-down.
fn row(h: &Harness<'static, State>) -> Option<String> {
    let focused = h.query_all_by(|n| n.is_focused()).next()?;
    egui::Popup::is_any_open(&h.ctx).then(|| focused.accesskit_node().label().unwrap_or_default())
}

#[test]
fn a_drop_down_keeps_its_row_when_a_resize_shows_or_hides_the_rail() {
    for narrow in [vec2(900.0, 768.0), vec2(390.0, 844.0)] {
        let mut h = project(vec2(1440.0, 900.0), 1.0, 0);
        let mut p = app(&mut h).prefs();
        p.tree_collapsed = false;
        app(&mut h).set_prefs(p);
        app(&mut h).open_command("wheels");
        settle(&mut h);
        // The panel's own, not the app bar's.
        let combo = h.query_all_by(|n| n.role() == Role::ComboBox).map(|n| n.accesskit_node().locate().0).next_back().expect("a drop-down");
        focus(&mut h, combo);
        key(&mut h, Key::Enter);
        key(&mut h, Key::ArrowDown);
        let before = row(&h).expect("a row has the focus");
        let mode = |h: &mut Harness<'static, State>| app(h).probe.layout.expect("layout").tree_mode;
        let wide = mode(&mut h);
        for (size, rail) in [(narrow, true), (vec2(1440.0, 900.0), false)] {
            h.set_size(size);
            settle(&mut h);
            settle(&mut h);
            assert_eq!(mode(&mut h) != wide, rail, "{size:?}: the rail did not change");
            // The list keeps its row, or closes and leaves the focus on its control.
            if egui::Popup::is_any_open(&h.ctx) {
                assert_eq!(row(&h).as_ref(), Some(&before), "{narrow:?} to {size:?}");
            } else {
                let focused = h.query_all_by(|n| n.is_focused()).next().map(|n| n.accesskit_node().role());
                assert_eq!(focused, Some(Role::ComboBox), "{narrow:?} to {size:?}: the list closed");
                break;
            }
        }
    }
}

/// Every text of the chainstay plan, in the phone, short and desktop windows, with the list
/// and the panel open and closed: whole words, clear of each other and of the Fit card, inside
/// the visible drawing.
#[test]
fn the_plan_captions_keep_clear_of_the_fit_button() {
    // Width, text scale, list, panel: the panel or the list leaves no canvas to write on.
    // Each width is one window's, so it names the height too.
    const NOWHERE: [(f32, f32, bool, bool); 11] = [
        // The open card leaves no height, or the list a strip 40 wide.
        (320.0, 1.25, false, true),
        (320.0, 1.25, true, false),
        (667.0, 1.25, false, true),
        (844.0, 1.25, false, true),
        (320.0, 1.5, false, true),
        (320.0, 1.5, true, false),
        (390.0, 1.5, true, false),
        (667.0, 1.0, false, true),
        (667.0, 1.5, false, false),
        (667.0, 1.5, false, true),
        (844.0, 1.5, false, true),
    ];
    // The title and the side names that find no room once every clearance is written.
    const TITLE: usize = 0;
    const DRIVE: usize = 1;
    const LEFT: usize = 2;
    const EVERY: &[Lang] = &[Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt];
    type Case = (f32, f32, bool, bool, usize, &'static [Lang]);
    const LEFT_OUT: &[Case] = &[
        // 192 by 222: the two clearances and the side names fill it.
        (320.0, 1.25, false, false, TITLE, &[Lang::De, Lang::En, Lang::It, Lang::Pt]),
        // 149 by 147: the values' short line and the side names fill it.
        (320.0, 1.5, false, false, TITLE, EVERY),
        // 260 by 71 above the open card: room for the values and little else.
        (390.0, 1.5, false, true, TITLE, EVERY),
        (390.0, 1.5, false, true, LEFT, &[Lang::Es, Lang::It, Lang::Pt]),
        // 44 wide beside the list: only short words fit.
        (390.0, 1.5, true, false, TITLE, &[Lang::En, Lang::Fr]),
        (390.0, 1.5, true, false, DRIVE, &[Lang::En]),
        (390.0, 1.5, true, false, LEFT, &[Lang::Fr]),
        // 470 by 40 under the ribbon: two rows, both for the clearances.
        (667.0, 1.25, false, false, TITLE, EVERY),
        // 229 by 159 beside the list: the clearances take it.
        (667.0, 1.5, true, false, TITLE, &[Lang::De, Lang::Es, Lang::Fr, Lang::It, Lang::Pt]),
        // 499 by 28 under the ribbon: one row, for the values.
        (844.0, 1.5, false, false, TITLE, EVERY),
        (844.0, 1.5, false, false, LEFT, &[Lang::Es, Lang::It, Lang::Pt]),
    ];
    let doc: serde_json::Value =
        serde_json::from_str(include_str!("../../../../tests/fixtures/rear_clearance_assumed_29.json")).expect("fixture");
    let mut failed = Vec::new();
    let mut opened = 0;
    let sizes = [vec2(390.0, 844.0), vec2(844.0, 390.0), vec2(320.0, 568.0), vec2(667.0, 340.0), vec2(1440.0, 900.0)];
    for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
        for size in sizes {
            for (scale, list, panel) in
                [1.0, 1.25, 1.5].into_iter().flat_map(|s| [(s, false, true), (s, false, false), (s, true, true), (s, true, false)])
            {
                let mut h = project(size, scale, 0);
                app(&mut h).settings.lang = lang;
                assert!(app(&mut h).load(doc.clone(), None, "test", false));
                settle(&mut h);
                app(&mut h).open_command("chainstays");
                settle(&mut h);
                app(&mut h).form_select("diagram_view", "plan".into());
                settle(&mut h);
                let mut p = app(&mut h).prefs();
                p.params_collapsed = !panel;
                app(&mut h).set_prefs(p);
                settle(&mut h);
                if list {
                    let layout = app(&mut h).probe.layout.expect("layout");
                    // Only a rail has a list.
                    if layout.tree_mode != bikecraft_ui_kit::panels::TreeMode::Rail {
                        continue;
                    }
                    let Some(at) = icon(&mut h, lang.t("tubes")) else { continue };
                    press(&mut h, at, Press::Touch);
                    opened += 1;
                }
                let what = format!("{lang:?} {}x{} {scale} list {list} panel {panel}", size.x, size.y);
                let layout = app(&mut h).probe.layout.expect("layout");
                // The button sits in a card 48 wide.
                let fit =
                    h.query_by_label_contains(lang.t("fit_view")).map(|n| Rect::from_center_size(n.rect().center(), vec2(48.0, 34.0)));
                let texts: Vec<_> = h
                    .output()
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::Text(t) => Some((s.clip_rect, t.galley.clone(), t.galley.rect.translate(t.pos.to_vec2()))),
                        _ => None,
                    })
                    .collect();
                let sides = [lang.t("plan.driveR"), lang.t("plan.leftL")];
                let title = lang.t("plan.overhead");
                // The plan's texts are those painted with the title, a side's name or a clearance.
                let plan =
                    |s: &str| s == title || sides.contains(&s) || s.trim_start_matches("⚠ ").replace('\u{a0}', " ").starts_with("H ");
                let Some(clip) = texts.iter().find(|t| plan(t.1.text())).map(|t| t.0) else {
                    if !NOWHERE.contains(&(size.x, scale, list, panel)) {
                        failed.push(format!("{what}: no text at all, free {:?}", layout.free));
                    }
                    continue;
                };
                // Badges (H, I, B1) are marks on the drawing, off the texts.
                let badges: Vec<Rect> =
                    texts.iter().filter(|t| t.0 == clip && t.1.text().chars().count() <= 3).map(|t| t.2.expand(4.0)).collect();
                // So are a gap marker's circle (radius 4) and the line from it to its box.
                let circles: Vec<Pos2> = h
                    .output()
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::Circle(c) if s.clip_rect == clip && c.radius == 4.0 => Some(c.center),
                        _ => None,
                    })
                    .collect();
                let marks: Vec<Pos2> = h
                    .output()
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::LineSegment { points, .. } if s.clip_rect == clip && circles.contains(&points[0]) => Some(points),
                        _ => None,
                    })
                    .flat_map(|[a, b]| (0..=40).map(move |i| *a + (*b - *a) * (i as f32 / 40.0)))
                    .collect();
                let ends: Vec<(Pos2, Pos2)> = h
                    .output()
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::LineSegment { points, .. } if s.clip_rect == clip && circles.contains(&points[0]) => {
                            Some((points[0], points[1]))
                        }
                        _ => None,
                    })
                    .collect();
                for (circle, own) in &ends {
                    // A box is 24 square around its letter; its own line ends at its centre.
                    for letter in badges.iter().map(|b| b.center()).filter(|c| c.distance(*own) > 2.0) {
                        if Rect::from_center_size(letter, vec2(24.0, 24.0)).expand(4.0).contains(*circle) {
                            failed.push(format!("{what}: the circle at {circle:?} on the box at {letter:?}"));
                        }
                    }
                }
                let texts: Vec<_> = texts.iter().filter(|t| t.0 == clip && t.1.text().chars().count() > 3).collect();
                // Both clearances are on screen: each on its full line, or their values on one short
                // line that reads as the full ones to a screen reader.
                // The short line holds each badge to its value with a non-breaking space.
                let spaced: Vec<String> = texts.iter().map(|t| t.1.text().replace('\u{a0}', " ")).collect();
                let shown: Vec<&str> = spaced.iter().map(|t| t.trim_start_matches("⚠ ")).collect();
                let short: Vec<&&str> =
                    shown.iter().filter(|s| (s.starts_with("H ") || s.starts_with("I ")) && !s[2..].starts_with('·')).collect();
                for ring in ["H", "I"] {
                    let full = shown.iter().any(|s| s.starts_with(&format!("{ring} · ")));
                    let brief = short.iter().any(|s| s.starts_with(&format!("{ring} ")) || s.contains(&format!("· {ring} ")));
                    if !full && !brief {
                        // The 44-point strip beside the list has no room even for the short line.
                        if (size.x, scale, list, panel) != (390.0, 1.5, true, false) {
                            failed.push(format!("{what}: no {ring} clearance, free {:?}", layout.free));
                        }
                    }
                    // In the drawing's own words: the panel's note has others.
                    let words = lang.t(if ring == "H" { "plan.sc2.fittedTyre" } else { "plan.sc2.ring" });
                    if brief && h.query_all_by_label_contains(&format!("{ring} · {words}")).next().is_none() {
                        failed.push(format!("{what}: the short line does not read {ring} in full"));
                    }
                }
                for (which, name) in [(TITLE, title), (DRIVE, sides[0]), (LEFT, sides[1])] {
                    let spared = LEFT_OUT.iter().any(|&(width, at, listed, open, text, langs)| {
                        (width, at, listed, open, text) == (size.x, scale, list, panel, which) && langs.contains(&lang)
                    });
                    // The list is exact: a text that found room is taken off it.
                    if texts.iter().any(|t| t.1.text() == name) == spared {
                        let how = if spared { "listed as left out but shown" } else { "left out" };
                        failed.push(format!("{what}: {name} {how}, free {:?}", layout.free));
                    }
                }
                for (i, (_, galley, rect)) in texts.iter().enumerate().map(|(i, t)| (i, *t)) {
                    let text = galley.text();
                    let rows: Vec<String> = galley.rows.iter().map(|r| r.row.glyphs.iter().map(|g| g.chr).collect()).collect();
                    let words = text.split_inclusive([' ', '-']).map(str::trim);
                    failed.extend(
                        words.filter(|w| !rows.iter().any(|row| row.contains(w))).map(|w| format!("{what}: {w} broken in {rows:?}")),
                    );
                    if !clip.expand(0.5).contains_rect(*rect) {
                        failed.push(format!("{what}: {text:?} {rect:?} outside {clip:?}"));
                    }
                    for (card, area) in [("panel", layout.params), ("list", layout.tree), ("Fit", fit)] {
                        if let Some(area) = area.filter(|a| a.shrink(0.5).intersects(*rect)) {
                            failed.push(format!("{what}: {text:?} {rect:?} under {card} {area:?}"));
                        }
                    }
                    failed.extend(badges.iter().filter(|b| b.intersects(*rect)).map(|b| format!("{what}: badge {b:?} over {text:?}")));
                    // The box of a text is 7 wider each side; a circle reaches 5.
                    let held = rect.expand2(vec2(7.0, 3.0));
                    if circles.iter().any(|c| held.expand(4.0).contains(*c)) {
                        failed.push(format!("{what}: a marker's circle over {text:?}"));
                    }
                    if marks.iter().any(|p| held.contains(*p)) {
                        failed.push(format!("{what}: a marker's line over {text:?}"));
                    }
                    // The margin on the right is the one on the left: 12, or 2 across a strip.
                    let margin = if clip.width() < 110.0 { 8.5 } else { 18.5 };
                    if rect.right() > clip.right() - margin {
                        failed.push(format!("{what}: {text:?} {rect:?} flush with the right of {clip:?}"));
                    }
                    for other in &texts[i + 1..] {
                        if other.2.shrink(0.5).intersects(*rect) {
                            failed.push(format!("{what}: {text:?} {rect:?} over {:?} {:?}", other.1.text(), other.2));
                        }
                    }
                }
            }
        }
    }
    assert!(opened >= 6, "the list's strip was seen only {opened} times");
    assert!(failed.is_empty(), "{} failures:\n{}", failed.len(), failed.join("\n"));
}

/// On Home a dialog keeps the screen: Fit view does not go to the project behind it.
#[test]
fn fit_view_behind_a_dialog_on_home_changes_nothing() {
    let mut failed = Vec::new();
    for size in [vec2(390.0, 844.0), vec2(1440.0, 900.0)] {
        for name in ["about", "settings", "templates", "share", "archive", "link", "import review", "starting project", "wizard"] {
            let mut h = modal(size, name);
            app(&mut h).screen = Screen::Home;
            settle(&mut h);
            assert!(h.ctx.memory(|m| m.top_modal_layer()).is_some(), "{size:?} {name}: no modal open");
            command_key(&mut h, Key::Num0);
            if app(&mut h).screen != Screen::Home || h.ctx.memory(|m| m.top_modal_layer()).is_none() {
                failed.push(format!("{size:?} {name}"));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

/// In a dialog's field copy, paste and Esc work on the text, and nothing behind moves.
#[test]
fn a_dialogs_field_keeps_copy_paste_and_escape() {
    for size in [vec2(390.0, 844.0), vec2(1440.0, 900.0)] {
        let mut h = modal(size, "settings");
        let before = behind(app(&mut h));
        let search = h.query_all_by_label_contains(Lang::En.t("settings.search")).find(|n| n.accesskit_node().role() == Role::TextInput);
        let node = search.expect("search field").accesskit_node().locate().0;
        focus(&mut h, node);
        h.event(Event::Text("grid".into()));
        settle(&mut h);
        assert_eq!(app(&mut h).settings_query, "grid", "{size:?}");
        command_key(&mut h, Key::A);
        h.event(Event::Copy);
        h.step();
        let copied = h.output().platform_output.commands.clone();
        assert!(copied.contains(&egui::OutputCommand::CopyText("grid".into())), "{size:?}: {copied:?}");
        let others = |app: &mut BikeCraftApp| (behind(app), serde_json::to_string(&app.settings).expect("settings"));
        let held = others(app(&mut h));
        h.event(Event::Paste("units".into()));
        settle(&mut h);
        assert_eq!(app(&mut h).settings_query, "units", "{size:?}");
        // The paste went to that field alone.
        assert_eq!(others(app(&mut h)), held, "{size:?}");
        // Esc clears the search, then closes the window.
        key(&mut h, Key::Escape);
        assert!(app(&mut h).settings_query.is_empty() && app(&mut h).settings_open, "{size:?}");
        key(&mut h, Key::Escape);
        assert!(!app(&mut h).settings_open, "{size:?}");
        // All else is as it was: the window alone is closed.
        app(&mut h).settings_open = true;
        assert_eq!(behind(app(&mut h)), before, "{size:?}: something behind moved");
    }
}

/// A list the window, project or workspace ended does not come back to focus its old field.
#[test]
fn a_dropped_list_forgets_the_field_it_was_opened_from() {
    for case in ["wider", "workspace", "document"] {
        let mut h = project(vec2(390.0, 844.0), 1.0, 0);
        let mut p = app(&mut h).prefs();
        p.tree_collapsed = false;
        app(&mut h).set_prefs(p);
        app(&mut h).open_command("primary");
        settle(&mut h);
        let field = egui::Id::NULL.with(("primary-field", "stack"));
        h.ctx.memory_mut(|m| m.request_focus(field));
        settle(&mut h);
        let at = icon(&mut h, &names()[2]).expect("tubes");
        press(&mut h, at, Press::Touch);
        assert!(tree_open(&h), "{case}: no list");
        match case {
            "wider" => {
                h.set_size(vec2(1440.0, 900.0));
            }
            "workspace" => {
                app(&mut h).set_workspace(1);
            }
            _ => {
                app(&mut h).new_from_starter("road");
            }
        }
        settle(&mut h);
        // Back where the whole tree fits, then fold it.
        h.set_size(vec2(1440.0, 900.0));
        app(&mut h).set_workspace(0);
        settle(&mut h);
        app(&mut h).open_command("primary");
        settle(&mut h);
        let collapse = format!("{} (⌘B)", Lang::En.t("collapse"));
        let at = nodes(&h, Role::Button, &collapse)[0];
        press(&mut h, at, Press::Click);
        assert_ne!(h.ctx.memory(|m| m.focused()), Some(field), "{case}: the old field took the focus");
    }
}

/// Where the whole tree fits, unfolding it remembers the field too: a project or workspace
/// change forgets it.
#[test]
fn an_unfolded_tree_forgets_its_field_with_the_project_or_workspace() {
    for case in ["workspace", "document"] {
        let mut h = project(vec2(1440.0, 900.0), 1.0, 0);
        app(&mut h).open_command("primary");
        settle(&mut h);
        let field = egui::Id::NULL.with(("primary-field", "stack"));
        h.ctx.memory_mut(|m| m.request_focus(field));
        settle(&mut h);
        assert_eq!(h.ctx.memory(|m| m.focused()), Some(field), "{case}: no field to remember");
        let at = icon(&mut h, &names()[0]).expect("expand");
        press(&mut h, at, Press::Touch);
        assert!(tree_open(&h), "{case}: no tree");
        if case == "workspace" {
            app(&mut h).set_workspace(1);
            settle(&mut h);
            app(&mut h).set_workspace(0);
        } else {
            app(&mut h).new_from_starter("road");
        }
        settle(&mut h);
        app(&mut h).open_command("primary");
        settle(&mut h);
        let collapse = format!("{} (⌘B)", Lang::En.t("collapse"));
        let at = nodes(&h, Role::Button, &collapse)[0];
        press(&mut h, at, Press::Click);
        assert_ne!(h.ctx.memory(|m| m.focused()), Some(field), "{case}: the old field took the focus");
    }
}

/// The short clearance line never parts a badge from its value, or the last value from its
/// unit, in any language or unit.
#[test]
fn the_short_clearance_line_keeps_each_badge_with_its_value() {
    let doc: serde_json::Value =
        serde_json::from_str(include_str!("../../../../tests/fixtures/rear_clearance_assumed_29.json")).expect("fixture");
    let mut failed = Vec::new();
    let mut seen = 0;
    for lang in Lang::ALL {
        for units in [Units::Millimetres, Units::Inches] {
            let mut h = project(vec2(320.0, 568.0), 1.5, 0);
            app(&mut h).settings.lang = lang;
            app(&mut h).settings.units = units;
            assert!(app(&mut h).load(doc.clone(), None, "test", false));
            settle(&mut h);
            app(&mut h).open_command("chainstays");
            settle(&mut h);
            app(&mut h).form_select("diagram_view", "plan".into());
            settle(&mut h);
            let panel = app(&mut h).probe.layout.unwrap().params.expect("expanded stay panel");
            // Read both live rows before collapsing the panel to make the canvas use short badges.
            let tyre = format!("H · {}", lang.t("rear.target.tyre"));
            let ring = format!("I · {}", lang.t("plan.ring"));
            let mut seen_reading = false;
            let y = h.query_all_by(|n| n.role() == Role::ScrollBar)
                .map(|n| n.rect())
                .find(|r| r.height() > r.width() && panel.contains(r.center()))
                .map_or(panel.bottom() - 62.0, |r| r.center().y);
            h.event(egui::Event::PointerMoved(egui::pos2(panel.center().x, y)));
            // A sheet can have blank space below its last row to keep keyboard focus reachable.
            for _ in 0..30 {
                seen_reading = [&tyre, &ring].into_iter().all(|reading| {
                    h.output().shapes.iter().any(|s| {
                        let egui::Shape::Text(t) = &s.shape else { return false };
                        let rect = t.galley.rect.translate(t.pos.to_vec2());
                        panel.intersect(s.clip_rect).intersect(rect).is_positive() && t.galley.text().contains(reading)
                    })
                });
                if seen_reading {
                    break;
                }
                h.event(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0.0, -32.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                });
                h.run_steps(3);
            }
            assert!(seen_reading, "{lang:?} {units:?}: the painted stay panel names H and I");
            let mut p = app(&mut h).prefs();
            p.params_collapsed = true;
            app(&mut h).set_prefs(p);
            settle(&mut h);
            for shape in &h.output().shapes {
                let egui::Shape::Text(t) = &shape.shape else { continue };
                let text = t.galley.text();
                // The short line: a badge, then a space and no "·".
                let mut chars = text.chars();
                if !matches!(chars.next(), Some('H' | 'I')) || !matches!(chars.next(), Some(' ' | '\u{a0}')) || chars.next() == Some('·') {
                    continue;
                }
                seen += 1;
                let rows: Vec<String> = t.galley.rows.iter().map(|r| r.row.glyphs.iter().map(|g| g.chr).collect()).collect();
                let unit = if units == Units::Inches { "in" } else { "mm" };
                let values: Vec<&str> = text.split(" · ").collect();
                for (i, value) in values.iter().enumerate() {
                    // As it must stay: badge, value and, on the last, the unit.
                    let mut whole = value.replace('\u{a0}', " ");
                    if i + 1 == values.len() && !whole.ends_with(unit) {
                        whole = format!("{whole} {unit}");
                    }
                    if !rows.iter().any(|row| row.replace('\u{a0}', " ").contains(&whole)) {
                        failed.push(format!("{lang:?} {units:?}: {whole:?} parted in {rows:?}"));
                    }
                }
            }
        }
    }
    assert!(seen > 0, "no short line was seen");
    assert!(failed.is_empty(), "{} failures:\n{}", failed.len(), failed.join("\n"));
}
