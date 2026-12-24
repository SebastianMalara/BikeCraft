//! Dialogs, sheets and scrolling menus on small windows, headless on the real app frame.
//!
//! - Every dialog keeps its text and its buttons inside the window, and a button's centre
//!   belongs to that button, at 320x568, 390x844 and 844x390, at 100, 125, 130 and 150 %,
//!   in the six languages and with long project names.
//! - In every scrolling menu the row that holds the keyboard focus is whole inside the list
//!   on every frame, whichever key moved the focus.

use std::collections::HashSet;

use bikecraft_egui::app::{BikeCraftApp, Prompt, Screen};
use bikecraft_egui::engine::Engine;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::{Page, Settings};
use bikecraft_egui::store::Memory;
use egui::{vec2, Event, Id, Key, LayerId, Modifiers, MouseWheelUnit, Rect, Role, Vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;

type State = Option<BikeCraftApp>;

const SIZES: [Vec2; 3] = [vec2(320.0, 568.0), vec2(390.0, 844.0), vec2(844.0, 390.0)];
const SCALES: [f32; 4] = [1.0, 1.25, 1.3, 1.5];

fn harness() -> Harness<'static, State> {
    let mut hs = Harness::builder().with_size(SIZES[0]).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| {
                let mut app = BikeCraftApp::new(ui.ctx(), Settings::default(), false);
                app.store = Box::new(Memory::default());
                app
            });
            // egui keeps the label and the role of each control only with this flag.
            ui.ctx().all_styles_mut(|s| s.debug.show_interactive_widgets = true);
            app.ui(ui);
        },
        None,
    );
    hs.step();
    hs
}

fn app<'a>(hs: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    hs.state_mut().as_mut().expect("app")
}

fn settle(hs: &mut Harness<'static, State>) {
    for _ in 0..5 {
        hs.step();
    }
}

/// Give the app a window of `size` screen points at the interface scale `scale`.
fn window(hs: &mut Harness<'static, State>, size: Vec2, scale: f32) {
    app(hs).settings.ui_scale = scale;
    settle(hs);
    // The harness measures in interface points.
    hs.set_size(size / scale);
    settle(hs);
    let shown = hs.ctx.content_rect().size() * scale;
    assert!((shown - size).length() < 2.0, "{size:?} at {scale}: {shown:?}");
}

/// Open `count` projects with names that need several lines on a phone.
fn projects(hs: &mut Harness<'static, State>, count: usize) {
    for i in 0..count {
        let mut document = Engine::sample_document();
        document["name"] = format!("Langstreckenrahmen {} mit integriertem Gepäckträger und Nabendynamo", i + 1).into();
        app(hs).load(document, None, "example", true);
    }
    app(hs).screen = Screen::Work;
    settle(hs);
}

struct Shown {
    id: Id,
    label: String,
    role: Option<Role>,
    focusable: bool,
    rect: Rect,
    visible: Rect,
}

/// What the last pass drew in `layer`, in drawing order.
fn widgets(ctx: &egui::Context, layer: LayerId) -> Vec<Shown> {
    ctx.viewport(|v| {
        let all = &v.prev_pass.widgets;
        all.get_layer(layer)
            .filter(|w| w.visible)
            .map(|w| {
                let info = all.info(w.id);
                Shown {
                    id: w.id,
                    label: info.and_then(|i| i.label.clone()).unwrap_or_default(),
                    role: info.map(|i| i.role),
                    focusable: w.enabled && w.sense.is_focusable(),
                    rect: w.rect,
                    visible: w.interact_rect,
                }
            })
            .collect()
    })
}

fn wheel(hs: &mut Harness<'static, State>, layer: LayerId, by: f32) {
    let place = hs.ctx.memory(|m| m.area_rect(layer.id)).filter(|r| r.is_finite()).unwrap_or(hs.ctx.content_rect());
    // One of these is over each column.
    for x in [0.25, 0.75] {
        hs.event(Event::PointerMoved(place.lerp_inside(vec2(x, 0.45))));
        hs.event(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, by),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        for _ in 0..if by > 0.0 { 12 } else { 2 } {
            hs.step();
        }
    }
}

/// The checks of the module comment on the dialog in front. `buttons` is how many buttons its
/// last rows hold; those must be in view without scrolling.
fn check_dialog(hs: &mut Harness<'static, State>, name: &str, buttons: usize) -> Result<(), String> {
    let ctx = hs.ctx.clone();
    let window = ctx.content_rect();
    let layer = ctx.memory(|m| m.top_modal_layer()).ok_or(format!("{name}: no dialog"))?;
    // Lists remember how far the last case scrolled them.
    wheel(hs, layer, 20_000.0);
    let shown = widgets(&ctx, layer);
    // No text of the dialog is cut short with an ellipsis. The hint in a one-line field may be.
    let fields: Vec<Rect> = shown.iter().filter(|w| w.role == Some(Role::TextInput)).map(|w| w.rect).collect();
    let shapes = &hs.output().shapes;
    let dims = |r: &egui::epaint::RectShape| r.rect.contains_rect(window) && r.fill == egui::Color32::from_black_alpha(100);
    let backdrop = shapes.iter().rposition(|s| matches!(&s.shape, egui::Shape::Rect(r) if dims(r)));
    for shape in &shapes[backdrop.ok_or(format!("{name}: no backdrop"))?..] {
        let egui::Shape::Text(text) = &shape.shape else { continue };
        let drawn = text.galley.text();
        let cut = |label: &str| match drawn.strip_suffix('…') {
            Some(start) => label != drawn && !start.is_empty() && label.starts_with(start),
            None => text.galley.elided && label == drawn,
        };
        let whole = shown.iter().any(|w| w.label == drawn) && !text.galley.elided;
        if !whole && shown.iter().any(|w| cut(&w.label)) && !fields.iter().any(|f| f.contains(text.pos)) {
            return Err(format!("{name}: “{drawn}” is cut short at {:?}", text.pos));
        }
    }
    let mut left: HashSet<Id> = HashSet::new();
    // A label that wraps from its first letter leaves an empty first row.
    // The zoomed drawing scrolls both ways.
    for w in shown.iter().filter(|w| w.role.is_some_and(|r| r != Role::Image) && w.rect.is_positive()) {
        if w.rect.left() < window.left() - 0.1 || w.rect.right() > window.right() + 0.1 {
            return Err(format!("{name}: “{}” spans {:?} in {window:?}", w.label, w.rect.x_range()));
        }
        left.insert(w.id);
    }
    let actions: Vec<&Shown> = shown.iter().filter(|w| w.role == Some(Role::Button)).collect();
    if actions.len() < buttons || left.len() <= buttons {
        return Err(format!("{name}: {} buttons, {} controls", actions.len(), left.len()));
    }
    for w in &actions[actions.len() - buttons..] {
        let centre = w.rect.center();
        let owners = shown.iter().filter(|o| o.focusable && o.visible.contains(centre)).count();
        let disabled = !w.focusable;
        if !window.contains_rect(w.rect) || w.visible != w.rect || !(owners == 1 || disabled && owners == 0) {
            return Err(format!("{name}: button “{}” at {:?}, {owners} targets, window {window:?}", w.label, w.rect));
        }
        if ctx.layer_id_at(centre) != Some(layer) || w.rect.height() < 24.0 {
            return Err(format!("{name}: button “{}” is covered or too low: {:?}", w.label, w.rect));
        }
    }
    // The dialog ends with its buttons.
    let below = ctx.memory(|m| m.area_rect(layer.id)).unwrap().bottom() - actions.last().unwrap().rect.bottom();
    if !(0.0..=30.0).contains(&below) {
        return Err(format!("{name}: {below} points under the buttons"));
    }
    // Text that scrolls: each line comes whole into view on the way down.
    for _ in 0..80 {
        for w in widgets(&ctx, layer) {
            // A paragraph taller than the list passes through it.
            let whole = w.visible.height() + 1.0 >= w.rect.height() || w.visible.height() > 60.0;
            if window.expand(0.1).contains_rect(w.visible) && w.visible.is_positive() && whole {
                left.remove(&w.id);
            }
        }
        if left.is_empty() {
            return Ok(());
        }
        wheel(hs, layer, -30.0);
    }
    let rest: Vec<String> = shown.into_iter().filter(|w| left.contains(&w.id)).map(|w| format!("{} {:?}", w.label, w.rect)).collect();
    Err(format!("{name}: never whole in {window:?}: {rest:?}"))
}

/// Run `check` for every size, scale and language, and report every failure at once.
fn sweep(hs: &mut Harness<'static, State>, mut check: impl FnMut(&mut Harness<'static, State>) -> Vec<Result<(), String>>) {
    let (mut cases, mut failed) = (0, Vec::new());
    for size in SIZES {
        for scale in SCALES {
            window(hs, size, scale);
            for lang in Lang::ALL {
                app(hs).settings.lang = lang;
                settle(hs);
                for result in check(hs) {
                    cases += 1;
                    if let Err(e) = result {
                        failed.push(format!("{}x{} {scale} {lang:?}: {e}", size.x, size.y));
                    }
                }
            }
        }
    }
    println!("{cases} cases");
    assert!(failed.is_empty(), "{} of {cases} failed:\n{}", failed.len(), failed.join("\n"));
}

/// Open a dialog, check it, close it again.
fn dialog(
    hs: &mut Harness<'static, State>,
    (name, buttons): (&str, usize),
    open: impl FnOnce(&mut BikeCraftApp),
    close: impl FnOnce(&mut BikeCraftApp),
) -> Result<(), String> {
    open(app(hs));
    settle(hs);
    let result = check_dialog(hs, name, buttons);
    close(app(hs));
    settle(hs);
    result
}

#[test]
fn shell_dialogs_fit_small_windows() {
    let mut hs = harness();
    projects(&mut hs, 2);
    sweep(&mut hs, |hs| {
        for doc in &mut app(hs).docs {
            doc.history.mark_saved();
        }
        vec![
            dialog(hs, ("pending change", 3), |a| a.pending_cmd = Some("tubes"), |a| a.pending_cmd = None),
            dialog(hs, ("unsaved close", 3), |a| a.prompt = Some(Prompt::Close(a.docs[0].id)), |a| a.prompt = None),
            dialog(
                hs,
                ("quit, one project", 2),
                |a| {
                    a.docs[0].history.set_saved(String::new());
                    a.prompt = Some(Prompt::Quit);
                },
                |a| a.prompt = None,
            ),
            dialog(
                hs,
                ("quit, two projects", 2),
                |a| {
                    a.docs[1].history.set_saved(String::new());
                    a.prompt = Some(Prompt::Quit);
                },
                |a| a.prompt = None,
            ),
            dialog(hs, ("link import", 2), |a| a.link_dialog = Some(String::new()), |a| a.link_dialog = None),
            dialog(hs, ("About", 1), |a| a.about_open = true, |a| a.about_open = false),
        ]
    });
}

#[test]
fn a_dialog_follows_the_window_while_open() {
    let mut hs = harness();
    projects(&mut hs, 1);
    app(&mut hs).pending_cmd = Some("tubes");
    for scale in SCALES {
        for size in [SIZES[1], SIZES[0], SIZES[2], SIZES[0], vec2(1650.0, 962.0), SIZES[0]] {
            window(&mut hs, size, scale);
            check_dialog(&mut hs, "pending change", 3).unwrap_or_else(|e| panic!("{size:?} {scale}: {e}"));
        }
    }
}

/// A narrow bar folds its search field while the dialog opened from it is up.
#[test]
fn about_returns_the_focus_to_the_search_field() {
    let mut hs = harness();
    projects(&mut hs, 1);
    let search = Id::NULL.with("command-search");
    for size in SIZES {
        window(&mut hs, size, 1.0);
        for close in [Key::Escape, Key::Enter] {
            hs.ctx.memory_mut(|m| m.request_focus(search));
            settle(&mut hs);
            app(&mut hs).search = "informazioni su bikecraft".into();
            settle(&mut hs);
            press(&hs, Key::Enter, Modifiers::NONE);
            settle(&mut hs);
            assert!(app(&mut hs).about_open, "{size:?}: Enter opens About");
            press(&hs, close, Modifiers::NONE);
            settle(&mut hs);
            assert!(!app(&mut hs).about_open, "{size:?}: {close:?} closes About");
            assert_eq!(hs.ctx.memory(|m| m.focused()), Some(search), "{size:?}: {close:?}");
        }
    }
}

#[test]
fn project_windows_fit_small_windows() {
    let mut hs = harness();
    projects(&mut hs, 1);
    app(&mut hs).open_archive();
    app(&mut hs).archive.as_mut().unwrap().note = "Erste Fassung mit geänderter Geometrie und neuem Hinterbau".into();
    app(&mut hs).archive_current().unwrap();
    app(&mut hs).archive = None;
    sweep(&mut hs, |hs| {
        vec![
            dialog(hs, ("templates", 1), |a| a.open_templates(), |a| a.templates = None),
            dialog(
                hs,
                ("encrypted sharing", 1),
                |a| {
                    a.open_share(None);
                    a.share.as_mut().unwrap().key_out = "W".repeat(43);
                },
                |a| a.share = None,
            ),
            dialog(hs, ("archive", 1), |a| a.open_archive(), |a| a.archive = None),
        ]
    });
}

#[test]
fn import_review_and_wizard_fit_small_windows() {
    let mut hs = harness();
    let bcad = include_str!("../../../../tests/fixtures/core_contract/v1/bcad_geometry.bcad");
    sweep(&mut hs, |hs| {
        vec![
            dialog(
                hs,
                ("import review", 2),
                |a| {
                    let preset = a.default_bcad_preset();
                    a.review_bcad("Langstreckenrahmen mit integriertem Gepäckträger.bcad".into(), bcad.into(), preset);
                },
                |a| a.import_review = None,
            ),
            dialog(hs, ("wizard", 2), |a| a.wizard = Some(bikecraft_egui::wizard::Wizard::new()), |a| a.wizard = None),
        ]
    });
}

fn press(hs: &Harness<'static, State>, key: Key, modifiers: Modifiers) {
    // The release is in the next frame. A key still down would repeat.
    for pressed in [true, false] {
        hs.event(Event::Key { key, pressed, modifiers, repeat: false, physical_key: None });
    }
}

/// The rows of the open menu, and which of them holds the focus.
fn focused_row(hs: &Harness<'static, State>, menu: Option<LayerId>) -> Option<(LayerId, Vec<Shown>, usize)> {
    let focused = hs.ctx.memory(|m| m.focused())?;
    let layer = hs.ctx.read_response(focused)?.layer_id;
    if layer.order != egui::Order::Foreground || menu.is_some_and(|m| m != layer) {
        return None;
    }
    let mut rows = widgets(&hs.ctx, layer);
    rows.retain(|r| r.focusable);
    let at = rows.iter().position(|r| r.id == focused)?;
    Some((layer, rows, at))
}

/// Every frame after a key either leaves the menu's focus alone or shows the focused row whole.
fn row_is_whole(hs: &Harness<'static, State>, step: &str) -> Result<(), String> {
    if let Some((_, rows, at)) = focused_row(hs, None) {
        let (row, window) = (&rows[at], hs.ctx.content_rect());
        if (row.visible.height() - row.rect.height()).abs() > 0.6 || !window.expand(0.1).contains_rect(row.rect) {
            return Err(format!("{step}: row {at} “{}” is at {:?}, visible {:?}, window {window:?}", row.label, row.rect, row.visible));
        }
    }
    Ok(())
}

/// Walk the open menu with every key. The focus starts on its trigger.
fn walk(hs: &mut Harness<'static, State>, name: &str) -> Result<(), String> {
    let trigger = hs.ctx.memory(|m| m.focused());
    let go = |hs: &mut Harness<'static, State>, key: Key, modifiers: Modifiers, expect: &dyn Fn(usize) -> usize| -> Result<(), String> {
        press(hs, key, modifiers);
        let label = format!("{name}, {key:?}");
        for _ in 0..4 {
            hs.step();
            row_is_whole(hs, &label)?;
        }
        let (_, rows, at) = focused_row(hs, None).ok_or(format!("{label}: no row has the focus"))?;
        let wanted = expect(rows.len());
        if at == wanted {
            Ok(())
        } else {
            Err(format!("{label}: row {at} instead of {wanted}"))
        }
    };
    go(hs, Key::Tab, Modifiers::NONE, &|_| 0)?;
    let count = focused_row(hs, None).unwrap().1.len();
    for i in 1..count {
        go(hs, Key::Tab, Modifiers::NONE, &|_| i)?;
    }
    for i in (0..count - 1).rev() {
        go(hs, Key::Tab, Modifiers::SHIFT, &|_| i)?;
    }
    for i in 1..=count {
        go(hs, Key::ArrowDown, Modifiers::NONE, &|n| i % n)?;
    }
    for i in (0..count).rev() {
        go(hs, Key::ArrowUp, Modifiers::NONE, &|_| i)?;
    }
    go(hs, Key::End, Modifiers::NONE, &|n| n - 1)?;
    go(hs, Key::Home, Modifiers::NONE, &|_| 0)?;
    for key in [Key::PageDown, Key::PageUp] {
        let mut last = focused_row(hs, None).unwrap().2;
        loop {
            press(hs, key, Modifiers::NONE);
            for _ in 0..4 {
                hs.step();
                row_is_whole(hs, &format!("{name}, {key:?}"))?;
            }
            let (_, rows, at) = focused_row(hs, None).ok_or(format!("{name}, {key:?}: no row has the focus"))?;
            if at == last {
                let end = if key == Key::PageDown { rows.len() - 1 } else { 0 };
                if at != end {
                    return Err(format!("{name}, {key:?}: stuck on row {at}"));
                }
                break;
            }
            last = at;
        }
    }
    // Escape gives the focus back to the control that opened the menu.
    press(hs, Key::Escape, Modifiers::NONE);
    settle(hs);
    let focused = hs.ctx.memory(|m| m.focused());
    if focused == trigger {
        Ok(())
    } else {
        Err(format!("{name}: Escape left the focus on {focused:?}"))
    }
}

/// Click a control on its label, then walk the menu it opens.
fn walk_from(hs: &mut Harness<'static, State>, name: &str, find: impl Fn(&Shown) -> bool) -> Result<(), String> {
    let ctx = hs.ctx.clone();
    let shown = widgets(&ctx, LayerId::background());
    let trigger = shown.into_iter().find(|w| w.focusable && find(w)).ok_or(format!("{name}: no trigger"))?;
    ctx.memory_mut(|m| m.request_focus(trigger.id));
    settle(hs);
    hs.key_press(Key::Enter);
    settle(hs);
    let result = walk(hs, name);
    if result.is_err() {
        egui::Popup::close_all(&ctx);
        settle(hs);
    }
    result
}

#[test]
fn project_picker_shows_the_focused_row() {
    for count in [8, 20] {
        let mut hs = harness();
        projects(&mut hs, count);
        // The rows show project names: one language per size and scale is enough here.
        let (mut cases, mut failed) = (0, Vec::new());
        for size in SIZES {
            for scale in SCALES {
                window(&mut hs, size, scale);
                app(&mut hs).settings.lang = Lang::ALL[cases % Lang::ALL.len()];
                for active in [0, count - 1] {
                    app(&mut hs).active = active;
                    settle(&mut hs);
                    cases += 1;
                    if let Err(e) = walk_from(&mut hs, "project picker", |w| w.id == Id::NULL.with("app-tab-more")) {
                        failed.push(format!("{count} projects, {}x{} {scale}: {e}", size.x, size.y));
                    }
                }
            }
        }
        println!("{count} projects: {cases} cases");
        assert!(failed.is_empty(), "{} of {cases} failed:\n{}", failed.len(), failed.join("\n"));
    }
}

#[test]
fn other_scrolling_menus_show_the_focused_row() {
    let mut hs = harness();
    projects(&mut hs, 2);
    sweep(&mut hs, |hs| {
        let lang = app(hs).settings.lang;
        let width = hs.ctx.content_rect().width();
        let mut results = Vec::new();
        if width < 480.0 {
            results.push(walk_from(hs, "More actions", |w| w.label == lang.t("phone_bar.menu")));
        } else {
            results.push(walk_from(hs, "Project actions", |w| w.label == lang.t("template_project_menu")));
        }
        // Each collapsed command group of the ribbon.
        let groups: Vec<Id> = widgets(&hs.ctx, LayerId::background())
            .into_iter()
            .filter(|w| w.focusable && w.role == Some(Role::Button) && w.rect.top() > 36.0 && w.rect.bottom() < 160.0)
            .filter(|w| {
                hs.get_all_by_role(Role::Button).any(|n| {
                    n.accesskit_node().data().is_expanded().is_some() && n.accesskit_node().label().as_deref() == Some(w.label.as_str())
                })
            })
            .map(|w| w.id)
            .collect();
        for id in groups {
            results.push(walk_from(hs, "ribbon group", |w| w.id == id));
        }
        results
    });
}

#[test]
fn miter_zoom_fits_small_windows() {
    let mut hs = harness();
    projects(&mut hs, 1);
    sweep(&mut hs, |hs| {
        app(hs).open_command("miters");
        app(hs).form_select("joint", "seat_bb".into());
        app(hs).form_action("compute");
        for _ in 0..200 {
            settle(hs);
            if app(hs).form().is_some_and(|f| f.field("zoom_preview").is_some_and(|z| z.enabled)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        vec![dialog(hs, ("miter zoom", 2), |a| a.form_action("zoom_preview"), |a| a.close_panel())]
    });
}

/// Each row of the drawer, focused from the far end of the list.
fn home_drawer(hs: &mut Harness<'static, State>) -> Result<(), String> {
    let ctx = hs.ctx.clone();
    ctx.data_mut(|d| d.insert_temp(Id::NULL.with("home-rail-drawer"), true));
    settle(hs);
    let layer = LayerId::new(egui::Order::Foreground, Id::NULL.with("home-rail-drawer-area"));
    let rows: Vec<Id> = widgets(&ctx, layer).into_iter().filter(|w| w.focusable && w.role == Some(Role::Button)).map(|w| w.id).collect();
    let mut result = if rows.len() > 5 { Ok(()) } else { Err(format!("Home drawer: {} rows", rows.len())) };
    if let Some(first) = rows.first() {
        ctx.memory_mut(|m| m.request_focus(*first));
    }
    let down = rows.iter().skip(1).map(|id| (Modifiers::NONE, id));
    let up = rows.iter().rev().skip(1).map(|id| (Modifiers::SHIFT, id));
    for (modifiers, id) in down.chain(up) {
        press(hs, Key::Tab, modifiers);
        settle(hs);
        result = result.and_then(|()| {
            if ctx.memory(|m| m.focused()) != Some(*id) {
                return Err("Home drawer: Tab left the list".into());
            }
            row_is_whole(hs, "Home drawer")
        });
    }
    ctx.data_mut(|d| d.insert_temp(Id::NULL.with("home-rail-drawer"), false));
    settle(hs);
    result
}

/// The menus that do not scroll, and the Home screen's: every row can be seen.
#[test]
fn short_menus_and_the_home_drawer_fit_small_windows() {
    let mut hs = harness();
    projects(&mut hs, 1);
    sweep(&mut hs, |hs| {
        let lang = app(hs).settings.lang;
        let mut results = Vec::new();
        let mut check = |hs: &mut Harness<'static, State>, name: &str, find: &dyn Fn(&Shown) -> bool| {
            results.push(walk_list(hs, name, find).map(|_| ()));
        };
        let wide = hs.ctx.content_rect().width() >= 480.0;
        if wide {
            check(hs, "language", &|w| w.label == lang.t("language_menu"));
        }
        if widgets(&hs.ctx, LayerId::background()).iter().any(|w| w.role == Some(Role::ComboBox) && w.rect.top() < 80.0) {
            check(hs, "ribbon tabs", &|w| w.role == Some(Role::ComboBox) && w.rect.top() < 80.0);
        }
        app(hs).screen = Screen::Home;
        settle(hs);
        check(hs, "Home import", &|w| w.label.starts_with(lang.t("import").trim_end_matches('…')) && w.rect.left() > 60.0);
        if !wide {
            results.push(home_drawer(hs));
        }
        app(hs).screen = Screen::Work;
        settle(hs);
        results
    });
}

/// The panels, the windows they open and the drivetrain configurator: every control stays
/// inside the window's width, and the footer's buttons are whole and do not overlap.
#[test]
fn panels_and_their_windows_fit_small_windows() {
    let mut hs = harness();
    projects(&mut hs, 1);
    let mut commands = bikecraft_egui::forms::commands();
    commands.push(bikecraft_egui::app::KINEMATICS);
    let (mut cases, mut failed) = (0, Vec::new());
    for size in SIZES {
        for scale in [1.0, 1.5] {
            window(&mut hs, size, scale);
            for (i, cmd) in commands.iter().enumerate() {
                app(&mut hs).settings.lang = Lang::ALL[i % Lang::ALL.len()];
                app(&mut hs).open_command(cmd);
                settle(&mut hs);
                cases += 1;
                if let Err(e) = check_panel(&hs) {
                    failed.push(format!("{}x{} {scale} {:?} {cmd}: {e}", size.x, size.y, Lang::ALL[i % Lang::ALL.len()]));
                }
                app(&mut hs).close_panel();
            }
        }
    }
    println!("{cases} cases");
    assert!(failed.is_empty(), "{} of {cases} failed:\n{}", failed.len(), failed.join("\n"));
}

fn check_panel(hs: &Harness<'static, State>) -> Result<(), String> {
    let window = hs.ctx.content_rect();
    let probe = &hs.state().as_ref().unwrap().probe;
    let place = probe.window.or(probe.layout.and_then(|l| l.params)).ok_or("no panel")?;
    if !window.expand(0.1).contains_rect(place) {
        return Err(format!("the panel is at {place:?} in {window:?}"));
    }
    let layer = hs.ctx.memory(|m| m.top_modal_layer()).unwrap_or(LayerId::background());
    let inside: Vec<Shown> = widgets(&hs.ctx, layer).into_iter().filter(|w| place.expand(1.0).contains(w.rect.center())).collect();
    for w in inside.iter().filter(|w| w.role.is_some()) {
        if w.rect.left() < window.left() - 0.1 || w.rect.right() > window.right() + 0.1 {
            return Err(format!("“{}” spans {:?} in {window:?}", w.label, w.rect.x_range()));
        }
    }
    // At 562x260 points the toolbar and the bars leave a docked panel less room than its own
    // header and footer. That is the workspace's limit, not the panel's.
    if place.height() < 88.0 {
        return Ok(());
    }
    // The scrolling body ends above the footer.
    let foot = place.bottom() - 46.0;
    let in_foot = |w: &&Shown| w.visible.is_positive() && w.visible.bottom() > foot;
    let buttons: Vec<&Shown> = inside.iter().filter(|w| w.role == Some(Role::Button)).filter(in_foot).collect();
    for (i, w) in buttons.iter().enumerate() {
        if !place.contains_rect(w.rect) || buttons[..i].iter().any(|o| o.rect.shrink(0.5).intersects(w.rect)) {
            return Err(format!("footer button “{}” at {:?} in {place:?}", w.label, w.rect));
        }
    }
    Ok(())
}

/// Open the list or menu of the first control that `find` accepts in the window in front, and
/// walk it with Tab and with the arrows.
fn walk_list(hs: &mut Harness<'static, State>, name: &str, find: impl Fn(&Shown) -> bool) -> Result<usize, String> {
    let ctx = hs.ctx.clone();
    let layer = ctx.memory(|m| m.top_modal_layer()).unwrap_or(LayerId::background());
    let trigger = widgets(&ctx, layer).into_iter().find(|w| w.focusable && find(w)).ok_or(format!("{name}: no trigger"))?.id;
    let mut most = 0;
    for key in [Key::Tab, Key::ArrowDown] {
        ctx.memory_mut(|m| m.request_focus(trigger));
        settle(hs);
        hs.key_press(Key::Enter);
        settle(hs);
        for i in 0..24 {
            press(hs, key, Modifiers::NONE);
            // An arrow moves the focus in the next frame, and egui's own list scrolls one frame later.
            hs.run_steps(2);
            for _ in 0..3 {
                hs.step();
                row_is_whole(hs, &format!("{name}, {key:?} {i}"))?;
            }
            most = most.max(focused_row(hs, None).map_or(0, |r| r.2));
        }
        egui::Popup::close_all(&ctx);
        settle(hs);
    }
    if most == 0 {
        Err(format!("{name}: the focus never entered the list"))
    } else {
        Ok(most)
    }
}

#[test]
fn drop_down_lists_show_the_focused_option() {
    let mut hs = harness();
    projects(&mut hs, 1);
    let bcad = include_str!("../../../../tests/fixtures/core_contract/v1/bcad_geometry.bcad");
    let (mut failed, mut walked) = (Vec::new(), Vec::new());
    for size in SIZES {
        for scale in SCALES {
            window(&mut hs, size, scale);
            let mut check = |hs: &mut Harness<'static, State>, name: &str| {
                settle(hs);
                match walk_list(hs, name, |w| w.role == Some(Role::ComboBox)) {
                    Ok(rows) => walked.push(format!("{name} {rows}")),
                    Err(e) => failed.push(format!("{}x{} {scale}: {e}", size.x, size.y)),
                }
            };
            app(&mut hs).open_templates();
            check(&mut hs, "template kind");
            app(&mut hs).templates = None;
            let preset = app(&mut hs).default_bcad_preset();
            app(&mut hs).review_bcad("a.bcad".into(), bcad.into(), preset);
            check(&mut hs, "starting project");
            app(&mut hs).import_review = None;
            app(&mut hs).open_command("add_tube");
            check(&mut hs, "form choice");
            app(&mut hs).close_panel();
            app(&mut hs).open_command(bikecraft_egui::app::DRIVE_CONFIG);
            check(&mut hs, "drivetrain part");
            app(&mut hs).close_panel();
            settle(&mut hs);
        }
    }
    println!("{walked:?}");
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Window sizes and what the phone or the window is turned into, both ways.
const TURNS: [(Vec2, Vec2); 4] = [
    (vec2(320.0, 568.0), vec2(568.0, 320.0)),
    (vec2(360.0, 740.0), vec2(740.0, 360.0)),
    (vec2(390.0, 844.0), vec2(844.0, 390.0)),
    (vec2(1440.0, 900.0), vec2(1024.0, 600.0)),
];

/// Change the window and draw only the frames the app asks for itself, with no input.
fn turn(hs: &mut Harness<'static, State>, size: Vec2, scale: f32) {
    hs.set_size(size / scale);
    for _ in 0..12 {
        hs.step();
        if hs.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay != std::time::Duration::ZERO {
            return;
        }
    }
    panic!("{size:?} at {scale}: the app never goes idle");
}

/// A layer above the app: where it is and where its controls are.
type Floating = (LayerId, Rect, Vec<(Id, Rect)>);

/// Every layer above the app with where it and its controls are.
fn floating(ctx: &egui::Context) -> Vec<Floating> {
    let layers: Vec<LayerId> =
        ctx.memory(|m| m.areas().visible_layer_ids().into_iter().filter(|l| l.order != egui::Order::Background).collect());
    let mut floating: Vec<_> = layers
        .into_iter()
        .filter_map(|layer| {
            let rect = ctx.memory(|m| m.area_rect(layer.id)).filter(|r| r.is_finite())?;
            Some((layer, rect, widgets(ctx, layer).iter().filter(|w| w.rect.is_finite()).map(|w| (w.id, w.rect)).collect()))
        })
        .collect();
    floating.sort_by_key(|f| f.0.id.value());
    floating
}

/// What is on screen after a turn is inside the window and stays where it is.
fn settled(hs: &mut Harness<'static, State>, name: &str) -> Result<(), String> {
    let ctx = hs.ctx.clone();
    let window = ctx.content_rect();
    let seen = floating(&ctx);
    if seen.is_empty() {
        return Err(format!("{name}: nothing is open"));
    }
    for (layer, rect, _) in &seen {
        if !window.expand(0.6).contains_rect(*rect) {
            return Err(format!("{name}: {:?} is at {rect:?} in {window:?}", layer.order));
        }
        for w in widgets(&ctx, *layer).iter().filter(|w| w.role.is_some_and(|r| r != Role::Image) && w.visible.is_positive()) {
            if w.visible.left() < window.left() - 0.6 || w.visible.right() > window.right() + 0.6 {
                return Err(format!("{name}: “{}” spans {:?} in {window:?}", w.label, w.visible.x_range()));
            }
        }
    }
    hs.run_steps(5);
    if floating(&ctx) != seen {
        return Err(format!("{name}: it still moves without input, window {window:?}"));
    }
    Ok(())
}

type Case = (&'static str, fn(&mut BikeCraftApp), fn(&mut BikeCraftApp));

#[test]
fn whatever_is_open_is_in_place_after_a_turn_without_input() {
    let cases: [Case; 12] = [
        ("pending change", |a| a.pending_cmd = Some("tubes"), |a| a.pending_cmd = None),
        ("unsaved close", |a| a.prompt = Some(Prompt::Close(a.docs[0].id)), |a| a.prompt = None),
        (
            "quit",
            |a| {
                a.docs[0].history.set_saved(String::new());
                a.prompt = Some(Prompt::Quit);
            },
            |a| {
                a.prompt = None;
                a.docs[0].history.mark_saved();
            },
        ),
        ("link import", |a| a.link_dialog = Some(String::new()), |a| a.link_dialog = None),
        ("About", |a| a.about_open = true, |a| a.about_open = false),
        ("templates", |a| a.open_templates(), |a| a.templates = None),
        ("encrypted sharing", |a| a.open_share(None), |a| a.share = None),
        ("archive", |a| a.open_archive(), |a| a.archive = None),
        (
            "import review",
            |a| {
                let preset = a.default_bcad_preset();
                let bcad = include_str!("../../../../tests/fixtures/core_contract/v1/bcad_geometry.bcad");
                a.review_bcad("Langstreckenrahmen mit integriertem Gepäckträger.bcad".into(), bcad.into(), preset);
            },
            |a| a.import_review = None,
        ),
        ("wizard", |a| a.wizard = Some(bikecraft_egui::wizard::Wizard::new()), |a| a.wizard = None),
        ("settings", |a| a.settings_open = true, |a| a.settings_open = false),
        ("drivetrain configurator", |a| a.open_command(bikecraft_egui::app::DRIVE_CONFIG), |a| a.close_panel()),
    ];
    let mut hs = harness();
    projects(&mut hs, 2);
    app(&mut hs).settings.lang = Lang::De;
    let (mut run, mut failed) = (0, Vec::new());
    for (a, b) in TURNS {
        for (from, to) in [(a, b), (b, a)] {
            for scale in [1.0, 1.3, 1.5] {
                for (name, open, close) in cases {
                    for doc in &mut app(&mut hs).docs {
                        doc.history.mark_saved();
                    }
                    window(&mut hs, from, scale);
                    open(app(&mut hs));
                    settle(&mut hs);
                    turn(&mut hs, to, scale);
                    run += 1;
                    if let Err(e) = settled(&mut hs, name) {
                        failed.push(format!("{}x{} to {}x{} {scale}: {e}", from.x, from.y, to.x, to.y));
                    }
                    close(app(&mut hs));
                    settle(&mut hs);
                }
            }
        }
    }
    println!("{run} cases");
    assert!(failed.is_empty(), "{} of {run} failed:\n{}", failed.len(), failed.join("\n"));
}

/// Menus and lists sit at their buttons.
#[test]
fn menus_follow_a_turn_without_input() {
    let mut hs = harness();
    projects(&mut hs, 2);
    app(&mut hs).settings.lang = Lang::De;
    let (mut run, mut failed) = (0, Vec::new());
    for (a, b) in TURNS {
        for (from, to) in [(a, b), (b, a)] {
            for scale in [1.0, 1.3, 1.5] {
                window(&mut hs, from, scale);
                let lang = app(&mut hs).settings.lang;
                let mut check = |hs: &mut Harness<'static, State>, name: &str| {
                    turn(hs, to, scale);
                    // A menu whose button is gone at the new width closes.
                    if !floating(&hs.ctx).is_empty() {
                        run += 1;
                        if let Err(e) = settled(hs, name) {
                            failed.push(format!("{}x{} to {}x{} {scale}: {e}", from.x, from.y, to.x, to.y));
                        }
                    }
                    egui::Popup::close_all(&hs.ctx);
                    window(hs, from, scale);
                };
                for label in [lang.t("phone_bar.menu"), lang.t("template_project_menu"), lang.t("language_menu")] {
                    let shown = widgets(&hs.ctx, LayerId::background());
                    let Some(trigger) = shown.into_iter().find(|w| w.focusable && w.label == label) else { continue };
                    hs.ctx.memory_mut(|m| m.request_focus(trigger.id));
                    settle(&mut hs);
                    hs.key_press(Key::Enter);
                    settle(&mut hs);
                    check(&mut hs, "menu");
                }
            }
        }
    }
    println!("{run} cases");
    assert!(failed.is_empty(), "{} of {run} failed:\n{}", failed.len(), failed.join("\n"));
}

/// The picker sits at its colour well. A new app each time: after an earlier change of window
/// the Colori panel behind it can work out a position that is not a number, which stops a
/// debug build.
#[test]
fn the_colour_picker_follows_a_turn_without_input() {
    let (mut run, mut failed) = (0, Vec::new());
    for (a, b) in TURNS {
        for (from, to) in [(a, b), (b, a)] {
            for scale in [1.0, 1.3, 1.5] {
                let mut hs = harness();
                projects(&mut hs, 1);
                window(&mut hs, from, scale);
                app(&mut hs).open_command("colours");
                settle(&mut hs);
                let lang = app(&mut hs).lang();
                let part = app(&mut hs).form().unwrap().fields.iter().find(|f| f.key == "base").unwrap().label.clone();
                let well = lang.f("diagram.color_sc2.choosePart", &[("part", &part)]);
                // A short window has no room for the panel's fields, so no well to open.
                let Some(well) = hs.query_by_role_and_label(Role::Button, &well) else { continue };
                well.click_accesskit();
                settle(&mut hs);
                if hs.ctx.memory(|m| m.top_modal_layer()).is_none() {
                    continue;
                }
                turn(&mut hs, to, scale);
                run += 1;
                if let Err(e) = settled(&mut hs, "colour picker") {
                    failed.push(format!("{}x{} to {}x{} {scale}: {e}", from.x, from.y, to.x, to.y));
                }
            }
        }
    }
    println!("{run} cases");
    assert!(run >= 12 && failed.is_empty(), "{} of {run} failed:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn project_picker_keeps_its_row_after_a_turn_without_input() {
    let trigger = Id::NULL.with("app-tab-more");
    for count in [8, 20] {
        let mut hs = harness();
        projects(&mut hs, count);
        let (mut run, mut failed) = (0, Vec::new());
        for (a, b) in TURNS {
            for (from, to) in [(a, b), (b, a)] {
                for scale in [1.0, 1.3, 1.5] {
                    for key in [Key::End, Key::Home, Key::PageDown] {
                        app(&mut hs).active = 0;
                        window(&mut hs, from, scale);
                        if !widgets(&hs.ctx, LayerId::background()).iter().any(|w| w.id == trigger) {
                            continue;
                        }
                        hs.ctx.memory_mut(|m| m.request_focus(trigger));
                        settle(&mut hs);
                        hs.key_press(Key::Enter);
                        settle(&mut hs);
                        for key in [Key::Tab, key] {
                            press(&hs, key, Modifiers::NONE);
                            settle(&mut hs);
                        }
                        turn(&mut hs, to, scale);
                        if focused_row(&hs, None).is_some() {
                            run += 1;
                            let step = format!("{}x{} to {}x{} {scale} {key:?}", from.x, from.y, to.x, to.y);
                            if let Err(e) = row_is_whole(&hs, &step).and_then(|()| settled(&mut hs, &step)) {
                                failed.push(e);
                            }
                        }
                        egui::Popup::close_all(&hs.ctx);
                        settle(&mut hs);
                    }
                }
            }
        }
        println!("{count} projects: {run} cases");
        assert!(run > 0 && failed.is_empty(), "{} of {run} failed:\n{}", failed.len(), failed.join("\n"));
    }
}

/// A list left at its end by the wheel, with no row focused, has no blank room after a turn.
#[test]
fn project_picker_is_never_past_its_end_after_a_turn() {
    let trigger = Id::NULL.with("app-tab-more");
    let mut hs = harness();
    projects(&mut hs, 20);
    for (a, b) in TURNS {
        for (from, to) in [(a, b), (b, a)] {
            for scale in [1.0, 1.3, 1.5] {
                window(&mut hs, from, scale);
                hs.ctx.memory_mut(|m| m.request_focus(trigger));
                settle(&mut hs);
                hs.key_press(Key::Enter);
                settle(&mut hs);
                let layer = floating(&hs.ctx).first().expect("list").0;
                wheel(&mut hs, layer, -20_000.0);
                turn(&mut hs, to, scale);
                if let Some((layer, place, _)) = floating(&hs.ctx).into_iter().next() {
                    let last = widgets(&hs.ctx, layer).into_iter().filter(|w| w.focusable).map(|w| w.visible.bottom()).fold(0.0, f32::max);
                    assert!(place.bottom() - last < 30.0, "{from:?} to {to:?} {scale}: rows end at {last}, the list is {place:?}");
                }
                egui::Popup::close_all(&hs.ctx);
                settle(&mut hs);
            }
        }
    }
}

/// Every row of choices in Settings reads, and is walked by Tab, in the order given here.
#[test]
fn settings_choices_keep_their_reading_and_tab_order() {
    let mut hs = harness();
    projects(&mut hs, 1);
    let mut failed = Vec::new();
    for size in [vec2(320.0, 568.0), vec2(390.0, 844.0), vec2(844.0, 390.0), vec2(1440.0, 900.0)] {
        for scale in [1.0, 1.25, 1.5] {
            window(&mut hs, size, scale);
            for lang in [Lang::It, Lang::De] {
                app(&mut hs).settings.lang = lang;
                let words = |keys: &[&str]| keys.iter().map(|k| lang.t(k).to_owned()).collect::<Vec<_>>();
                let accents = ["blue", "teal", "green", "orange", "violet"].map(|a| format!("colorSc2.accent.{a}"));
                let pages: [(Page, Vec<Vec<String>>); 3] = [
                    (
                        Page::Appearance,
                        vec![
                            words(&["light", "dark", "system"]),
                            words(&accents.each_ref().map(String::as_str)),
                            vec!["100 %".into(), "125 %".into(), "150 %".into()],
                        ],
                    ),
                    (Page::Units, vec![vec!["mm".into(), "in".into()]]),
                    (Page::Navigation, vec![words(&["wheel_zoom", "wheel_pan"])]),
                ];
                for (page, rows) in pages {
                    app(&mut hs).settings_page = page;
                    app(&mut hs).settings_open = true;
                    settle(&mut hs);
                    let layer = hs.ctx.memory(|m| m.top_modal_layer()).expect("settings");
                    let at = format!("{}x{} {scale} {lang:?} {page:?}", size.x, size.y);
                    for row in rows {
                        let found = |hs: &Harness<'static, State>| -> Vec<(Id, Rect)> {
                            let shown = widgets(&hs.ctx, layer);
                            let radios: Vec<Shown> = shown.into_iter().filter(|w| w.role == Some(Role::RadioButton)).collect();
                            row.iter().filter_map(|label| radios.iter().find(|w| &w.label == label).map(|w| (w.id, w.rect))).collect()
                        };
                        let shown = found(&hs);
                        assert_eq!(shown.len(), row.len(), "{at}: {row:?}");
                        let reads =
                            |a: &Rect, b: &Rect| b.center().y > a.bottom() || (b.left() >= a.right() - 0.1 && b.center().y >= a.top());
                        if !shown.windows(2).all(|w| reads(&w[0].1, &w[1].1)) {
                            failed.push(format!("{at}: {row:?} drawn at {:?}", shown.iter().map(|w| w.1.min).collect::<Vec<_>>()));
                        }
                        // Side by side on the desktop they are one control, as before.
                        let joined = row[0] != lang.t("colorSc2.accent.blue");
                        if size.x == 1440.0 && joined && !shown.windows(2).all(|w| (w[1].1.left() - w[0].1.right()).abs() < 0.6) {
                            failed.push(format!("{at}: {row:?} not joined"));
                        }
                        hs.ctx.memory_mut(|m| m.request_focus(shown[0].0));
                        settle(&mut hs);
                        for i in 1..row.len() {
                            press(&hs, Key::Tab, Modifiers::NONE);
                            settle(&mut hs);
                            let focused = hs.ctx.memory(|m| m.focused());
                            if focused != Some(found(&hs)[i].0) {
                                failed.push(format!("{at}: Tab from “{}” does not reach “{}”", row[i - 1], row[i]));
                                break;
                            }
                        }
                    }
                    app(&mut hs).settings_open = false;
                    settle(&mut hs);
                }
            }
        }
    }
    assert!(failed.is_empty(), "{} failed:\n{}", failed.len(), failed.join("\n"));
}

/// The footer's buttons end 16 points inside the desktop Settings window.
#[test]
fn settings_footer_keeps_its_place() {
    let mut hs = harness();
    projects(&mut hs, 1);
    window(&mut hs, vec2(1440.0, 900.0), 1.0);
    app(&mut hs).settings_open = true;
    settle(&mut hs);
    let layer = hs.ctx.memory(|m| m.top_modal_layer()).expect("settings");
    let place = hs.ctx.memory(|m| m.area_rect(layer.id)).unwrap();
    let ok = app(&mut hs).lang().t("ok");
    let ok = widgets(&hs.ctx, layer).into_iter().find(|w| w.label == ok).expect("OK");
    assert_eq!(place.right() - ok.rect.right(), 16.0, "{place:?} {:?}", ok.rect);
}
