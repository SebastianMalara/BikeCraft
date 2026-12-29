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
use egui::{pos2, vec2, Event, Id, Key, LayerId, Modifiers, MouseWheelUnit, Rect, Role, Vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use serde_json::json;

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

#[test]
fn piece_f_dirty_motor_keeps_its_named_save_button() {
    let mut h = harness();
    window(&mut h, vec2(390.0, 844.0), 1.0);
    let a = app(&mut h);
    a.new_from_starter("road");
    a.open_command("power_unit");
    a.form_instant("battery_mount", "downtube_outer");
    let form = a.form().unwrap();
    let index = form.fields.iter().position(|f| f.key == "battery_length_mm").unwrap();
    assert!(form.fields[index].enabled);
    a.panel_mut().unwrap().draft[index] = "320".into();
    assert!(a.panel_pending());
    settle(&mut h);
    let button = h.get_by_role_and_label(Role::Button, "Salva studio motore e batteria");
    assert!(!button.accesskit_node().is_disabled());
    assert!(h.ctx.content_rect().contains_rect(button.rect()));
}

#[test]
fn piece_f_tree_hides_empty_component_groups() {
    let mut h = harness();
    window(&mut h, vec2(1440.0, 900.0), 1.0);
    let fixture = [
        ("tandem", include_str!("../../../../examples/tandem-two-station-study.json")),
        ("long_john", include_str!("../../../../examples/bakfiets-long-john-study.json")),
    ];
    for (family, configuration) in fixture {
        let a = app(&mut h);
        let configuration: serde_json::Value = serde_json::from_str(configuration).unwrap();
        let marker = a.engine.operation("project.special_frame.apply", json!({
            "family":family,"variant":"diamond","configuration":configuration
        })).unwrap();
        assert!(a.load(marker, None, "opened", true));
        let mut prefs = a.prefs();
        prefs.tree_collapsed = false;
        a.set_prefs(prefs);
        settle(&mut h);
        assert_eq!(app(&mut h).probe.layout.unwrap().tree_mode, bikecraft_ui_kit::panels::TreeMode::Full);
        assert!(h.query_by_role_and_label(Role::DisclosureTriangle, "Componenti").is_none(), "{family}");
    }
    app(&mut h).new_from_starter("road");
    settle(&mut h);
    assert!(h.query_by_role_and_label(Role::DisclosureTriangle, "Componenti").is_some());
}

#[test]
fn piece_f_size_run_explains_material_family_dimensions() {
    let mut h = harness();
    window(&mut h, vec2(1440.0, 900.0), 1.0);
    for (family, caption) in [
        ("tandem", "Movimento e cima piantone anteriori restano quelli della taglia base: verifica la posizione di entrambi i ciclisti."),
        ("long_john", "Pianale, colonna di sterzo e rinvio restano quelli della taglia base: verifica gli ingombri."),
        ("wheel_deck", "Pianale, colonna di sterzo e rinvio restano quelli della taglia base: verifica gli ingombri."),
        ("longtail", "Il pianale resta della taglia base: verifica la luce sopra la ruota."),
    ] {
        let a = app(&mut h);
        let frame = a.engine.operation("project.special_frame.apply", json!({"family":family,"variant":"diamond"})).unwrap();
        assert!(a.load(frame, None, "opened", true));
        a.open_command("size_run");
        settle(&mut h);
        assert!(h.query_by_label(caption).is_some(), "{family}");
        app(&mut h).close_panel();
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

#[test]
fn piece_h_ribbon_labels_fit_the_group_row_at_large_text_sizes() {
    use bikecraft_ui_kit::{panels, ribbon, theme::size};

    let mut h = harness();
    app(&mut h).new_from_starter("road");
    app(&mut h).settings.lang = Lang::De;
    for (view, scale) in SIZES.into_iter().flat_map(|size| [1.3, 1.5].map(|scale| (size, scale)))
        .chain([(vec2(1280.0, 800.0), 1.0), (vec2(1280.0, 800.0), 1.5)])
    {
        window(&mut h, view, scale);
        for panel in [false, true] {
            if panel {
                app(&mut h).open_command("primary");
            } else {
                app(&mut h).close_panel();
            }
            settle(&mut h);
            let canvas_top = app(&mut h).probe.layout.unwrap().work.top();
            let groups = h.output().shapes.iter().filter(|s| s.clip_rect != Rect::EVERYTHING).filter_map(|s| match &s.shape {
                egui::Shape::Text(text) => Some((text, text.galley.rect.translate(text.pos.to_vec2()))),
                _ => None,
            });
            let tile = if view.x / scale < ribbon::COMPACT_RIBBON { ribbon::COMPACT_TILE_WIDTH } else { ribbon::TILE_WIDTH };
            let ribbon_top = canvas_top - ribbon::height();
            let labels: Vec<_> = groups.filter(|(text, rect)| {
                rect.left() >= tile && rect.top() >= ribbon_top + size::TAB_ROW_HEIGHT
                    && rect.center().y < canvas_top && text.galley.text() != "»"
            }).collect();
            let command_buttons: Vec<_> = h.query_all_by(|n| n.role() == Role::Button)
                .map(|n| n.rect()).filter(|r| (r.height() - ribbon::BUTTON_HEIGHT).abs() < 0.1
                    && r.top() >= ribbon_top + size::TAB_ROW_HEIGHT && r.bottom() <= canvas_top).collect();
            if panel && view.y / scale < panels::SHORT_WINDOW {
                assert!(command_buttons.is_empty(), "suppressed ribbon at {view:?}, {scale}");
                continue;
            }
            assert!(!labels.is_empty(), "{view:?}, {scale}, panel={panel}");
            for (i, (text, rect)) in labels.iter().enumerate() {
                assert_eq!(text.galley.job.sections[0].format.font_id.size, 11.0, "{}", text.galley.text());
                assert!(rect.bottom() <= canvas_top - 0.5, "{} overlaps the bottom rule", text.galley.text());
                if let Some(button) = command_buttons.iter().find(|r| r.contains(rect.center())) {
                    assert!(rect.top() >= button.top() + 24.0 - 0.75, "{} overlaps its icon", text.galley.text());
                    assert!(rect.width() <= button.width() - 6.0 + 0.75, "{} exceeds its button width", text.galley.text());
                }
                for (other, second) in &labels[i + 1..] {
                    let overlap = rect.intersect(*second);
                    assert!(
                        overlap.width() <= 0.1 || overlap.height() <= 0.1,
                        "{view:?} at {scale}, panel={panel}: {} {rect:?} crosses {} {second:?}",
                        text.galley.text(),
                        other.galley.text()
                    );
                }
            }
            let menus = h.query_all_by(|n| n.data().is_expanded().is_some()).map(|n| n.rect());
            for menu in menus.filter(|r| {
                r.top() >= ribbon_top + size::TAB_ROW_HEIGHT && r.bottom() <= canvas_top
                    && ((r.height() - ribbon::BUTTON_HEIGHT).abs() < 0.1 || (r.height() - 16.0).abs() < 0.1)
            }) {
                let last = labels.iter().filter(|(_, rect)| menu.contains(rect.center()))
                    .max_by(|(_, a), (_, b)| a.center().y.total_cmp(&b.center().y))
                    .expect("a ribbon menu paints a label");
                assert!(last.0.galley.text().ends_with('▾'), "{}", last.0.galley.text());
            }
            if view.x == 1280.0 && scale == 1.0 {
                assert!(labels.iter().any(|(t, _)| !t.galley.text().ends_with('▾')));
            }
        }
    }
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

#[derive(Clone)]
struct Shown {
    id: Id,
    label: String,
    /// What a list shows as picked.
    value: String,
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
                    value: info.and_then(|i| i.current_text_value.clone()).unwrap_or_default(),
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

/// Every command in one language on the two tight windows: the longest words of
/// each panel are in one language or another, so no rotation finds them all.
fn every_command_fits_in(lang: Lang) {
    let mut hs = harness();
    projects(&mut hs, 1);
    let mut commands = bikecraft_egui::forms::commands();
    commands.push(bikecraft_egui::app::KINEMATICS);
    let (mut cases, mut failed) = (0, Vec::new());
    for size in [SIZES[2], SIZES[0]] {
        for scale in [1.0, 1.5] {
            window(&mut hs, size, scale);
            app(&mut hs).settings.lang = lang;
            for cmd in &commands {
                app(&mut hs).open_command(cmd);
                settle(&mut hs);
                cases += 1;
                if let Err(e) = check_panel(&hs) {
                    failed.push(format!("{}x{} {scale} {lang:?} {cmd}: {e}", size.x, size.y));
                }
                app(&mut hs).close_panel();
            }
        }
    }
    println!("{cases} cases");
    assert!(failed.is_empty(), "{} of {cases} failed:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn every_command_fits_small_windows_it() {
    every_command_fits_in(Lang::It);
}

#[test]
fn every_command_fits_small_windows_en() {
    every_command_fits_in(Lang::En);
}

#[test]
fn every_command_fits_small_windows_de() {
    every_command_fits_in(Lang::De);
}

#[test]
fn every_command_fits_small_windows_es() {
    every_command_fits_in(Lang::Es);
}

#[test]
fn every_command_fits_small_windows_fr() {
    every_command_fits_in(Lang::Fr);
}

#[test]
fn every_command_fits_small_windows_pt() {
    every_command_fits_in(Lang::Pt);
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
    // The controls that leave the panel are found by what they are, wherever they were
    // drawn: one is there, and each is whole inside the panel, footer or beside the title.
    let lang = hs.state().as_ref().unwrap().settings.lang;
    // A floating panel has its own layer.
    let own = panel_place(hs).map_or(layer, |(own, _)| own);
    let leaving: Vec<Shown> = widgets(&hs.ctx, own)
        .into_iter()
        .filter(|w| w.role == Some(Role::Button) && ["cancel", "close", "done"].iter().any(|key| w.label == lang.t(key)))
        .collect();
    if leaving.is_empty() {
        return Err("no Cancel, Close or Done".into());
    }
    if let Some(w) = leaving.iter().find(|w| place.height() >= 88.0 && !place.expand(0.1).contains_rect(w.rect)) {
        return Err(format!("“{}” at {:?} in {place:?}", w.label, w.rect));
    }
    // At 562x260 points the toolbar and the bars leave a docked panel less room than its own
    // header and footer. That is the workspace's limit, not the panel's.
    if place.height() < 88.0 {
        return Ok(());
    }
    // The scrolling body ends above the footer.
    let foot = place.bottom() - 46.0;
    // Where the footer's buttons sit beside the title, the body runs to the window's edge: a
    // control its scrolling cuts short of that edge is not a footer button.
    let scrolled = |w: &Shown| w.visible.bottom() < w.rect.bottom() - 0.5 && w.visible.bottom() <= place.bottom() - 4.0;
    let in_foot = |w: &&Shown| w.visible.is_positive() && w.visible.bottom() > foot && !scrolled(w);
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
    let layer = ctx.memory(|m| m.top_modal_layer()).or(panel_place(hs).map(|(layer, _)| layer)).unwrap_or(LayerId::background());
    let trigger = widgets(&ctx, layer).into_iter().find(|w| w.focusable && find(w)).ok_or(format!("{name}: no trigger"))?.id;
    let mut most = 0;
    // Tab closes a list, so only the arrows walk it.
    for key in [Key::ArrowDown] {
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

/// The panels' drop-down lists stay inside the window, with the focused option whole.
#[test]
fn a_drop_down_list_follows_a_turn_without_input() {
    let (mut run, mut none, mut gone, mut failed) = (0, Vec::new(), 0, Vec::new());
    for cmd in ["chain", "add_tube", "chainrings"] {
        for (a, b) in TURNS {
            for (from, to) in [(a, b), (b, a)] {
                for scale in [1.0, 1.5] {
                    let mut hs = harness();
                    full_project(&mut hs, Lang::De);
                    window(&mut hs, from, scale);
                    app(&mut hs).open_command(cmd);
                    settle(&mut hs);
                    let Some((layer, _)) = panel_place(&hs) else { continue };
                    let combo = widgets(&hs.ctx, layer).into_iter().find(|w| w.role == Some(Role::ComboBox) && w.focusable);
                    // No list to open: none in the panel, or scrolled out of view.
                    let Some(combo) = combo.filter(|w| w.visible.height() > 20.0) else {
                        none.push(format!("{cmd} {}x{} {scale}", from.x, from.y));
                        continue;
                    };
                    give_focus(&mut hs, combo.id);
                    press(&hs, Key::Enter, Modifiers::NONE);
                    settle(&mut hs);
                    let popup = LayerId::new(egui::Order::Foreground, combo.id.with("popup"));
                    assert!(egui::Popup::is_id_open(&hs.ctx, popup.id), "{cmd} {from:?} {scale}: the list does not open");
                    press(&hs, Key::End, Modifiers::NONE);
                    settle(&mut hs);
                    turn(&mut hs, to, scale);
                    let step = format!("{cmd} {}x{} to {}x{} {scale}", from.x, from.y, to.x, to.y);
                    // A list closes only with its control: one still in view has its list open.
                    if !egui::Popup::is_id_open(&hs.ctx, popup.id) {
                        let shown = panel_place(&hs).map(|(layer, _)| widgets(&hs.ctx, layer)).unwrap_or_default();
                        if shown.iter().any(|w| w.id == combo.id && w.visible.height() > 20.0) {
                            failed.push(format!("{step}: the list closed, its control is in view"));
                        } else {
                            gone += 1;
                        }
                        continue;
                    }
                    run += 1;
                    let place = hs.ctx.memory(|m| m.area_rect(popup.id)).unwrap();
                    if !hs.ctx.content_rect().expand(0.6).contains_rect(place) {
                        failed.push(format!("{step}: {place:?}"));
                    } else if let Err(e) = row_is_whole(&hs, &step) {
                        failed.push(e);
                    }
                }
            }
        }
    }
    println!("{run} cases, {} with no list to open, {gone} with the control gone", none.len());
    assert!(failed.is_empty(), "{} of {run} failed:\n{}", failed.len(), failed.join("\n"));
    // These start with the list scrolled out of view in a low or a wide window.
    let low = [
        "chain 568x320 1.5",
        "chain 740x360 1.5",
        "chain 1440x900 1.5",
        "chain 1024x600 1",
        "add_tube 568x320 1.5",
        "add_tube 740x360 1.5",
    ];
    assert_eq!(none, low, "turns with no list to open in view");
    assert_eq!((run, gone), (42, 0), "cases walked, with the control gone");
}

/// A row scrolled out of its list takes its focus ring with it: no edge of one stays behind.
#[test]
fn a_scrolled_list_leaves_no_ring_of_a_row_out_of_view() {
    let mut hs = harness();
    app(&mut hs).settings.lang = Lang::De;
    window(&mut hs, vec2(320.0, 440.0), 1.5);
    app(&mut hs).settings_open = true;
    settle(&mut hs);
    let modal = hs.ctx.memory(|m| m.top_modal_layer()).expect("settings");
    let pages = widgets(&hs.ctx, modal).into_iter().find(|w| w.role == Some(Role::ComboBox) && w.focusable).unwrap();
    give_focus(&mut hs, pages.id);
    press(&hs, Key::Enter, Modifiers::NONE);
    settle(&mut hs);
    let (layer, ..) = focused_row(&hs, None).expect("a row of the list has the focus");
    let (mut slivers, mut whole) = (Vec::new(), 0);
    for step in 0..60 {
        wheel(&mut hs, layer, -3.0);
        settle(&mut hs);
        for shape in &hs.output().shapes {
            if let egui::Shape::Rect(ring) = &shape.shape {
                if ring.stroke.width == 3.0 && ring.stroke.color == egui::Color32::WHITE {
                    if ring.rect.height() < 14.0 {
                        slivers.push(format!("step {step}: {:?}", ring.rect));
                    } else {
                        whole += 1;
                    }
                }
            }
        }
    }
    assert!(whole > 0, "no ring was drawn at all");
    let (_, rows, at) = focused_row(&hs, Some(layer)).expect("the focus stays on its row");
    assert!(rows[at].visible.height() < 1.0, "the focused row did not leave the view: {:?}", rows[at].visible);
    assert!(slivers.is_empty(), "{}", slivers.join("\n"));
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

/// Every panel of the app, the ones with a window of their own included.
fn every_panel() -> Vec<&'static str> {
    let mut commands = bikecraft_egui::forms::commands();
    commands.extend([bikecraft_egui::app::KINEMATICS, bikecraft_egui::app::DRIVE_CONFIG]);
    commands.extend(["primary", "size_run"].into_iter().filter(|c| !commands.contains(c)).collect::<Vec<_>>());
    commands
}

/// A project with a drivetrain, wheels and a cockpit, so that no panel opens empty.
fn full_project(hs: &mut Harness<'static, State>, lang: Lang) {
    let project = include_str!("../../../../examples/gravel-drivetrain.json");
    assert!(app(hs).load(serde_json::from_str(project).unwrap(), None, "opened", true));
    app(hs).screen = Screen::Work;
    speak(hs, lang);
}

/// Change the language, which draws the project again, and give it eight parts that do not fit.
fn speak(hs: &mut Harness<'static, State>, lang: Lang) {
    app(hs).settings.lang = lang;
    settle(hs);
    let wrong = |required: serde_json::Value, component: serde_json::Value| json!({ "status": "incompatible", "required": required, "component": component });
    app(hs).doc_mut().drawing.scene["drivetrain"]["catalog"] = json!({
        "front_derailleur": { "id": "shimano-fd-rx822-f", "checks": {
            "largest_ring": wrong(json!(44), json!({ "min": 46, "max": 48 })), "chainline": wrong(json!(45.0), json!(47.0)),
            "front_speeds": wrong(json!(3), json!(2)), "ring_jump": wrong(json!(20), json!({ "max": 16 })),
        } },
        "rear_derailleur": { "id": "shimano-rd-rx822-sgs", "checks": {
            "largest_cog": wrong(json!(46), json!({ "min": 32, "max": 36 })), "smallest_cog": wrong(json!(10), json!({ "min": 11 })),
            "capacity": wrong(json!(56), json!({ "max": 41 })), "rear_speeds": wrong(json!(11), json!(12)),
        } },
    });
    settle(hs);
}

/// Where the open panel is, and its layer.
fn panel_place(hs: &Harness<'static, State>) -> Option<(LayerId, Rect)> {
    let probe = &hs.state().as_ref().unwrap().probe;
    let place = match hs.ctx.memory(|m| m.top_modal_layer()) {
        Some(_) => probe.window?,
        None => probe.layout?.params?,
    };
    Some((hs.ctx.layer_id_at(place.center())?, place))
}

/// Run `check` on every panel, a share of them for each of the `SHARDS` tests.
const SHARDS: usize = 6;
fn every_panel_at(shard: usize, sizes: &[(Vec2, f32)], lang: Lang, check: impl Fn(&mut Harness<'static, State>, &str) -> Vec<String>) {
    let mut hs = harness();
    full_project(&mut hs, lang);
    let (mut cases, mut failed) = (0, Vec::new());
    for &(size, scale) in sizes {
        window(&mut hs, size, scale);
        for cmd in every_panel().into_iter().skip(shard).step_by(SHARDS) {
            println!("{shard}: {}x{} {scale} {cmd}", size.x, size.y);
            // The drawing is fitted again in what the panel leaves of the window.
            app(&mut hs).doc_mut().views = Default::default();
            app(&mut hs).open_command(cmd);
            settle(&mut hs);
            if app(&mut hs).panel().is_none() {
                continue;
            }
            cases += 1;
            for e in check(&mut hs, cmd) {
                failed.push(format!("{}x{} {scale} {cmd}: {e}", size.x, size.y));
                println!("BAD {}", failed.last().unwrap());
            }
            app(&mut hs).close_panel();
            settle(&mut hs);
            // A list left open goes with its panel: nothing is closed for it here.
            if egui::Popup::is_any_open(&hs.ctx) {
                failed.push(format!("{}x{} {scale} {cmd}: a list outlives its panel", size.x, size.y));
                egui::Popup::close_all(&hs.ctx);
                settle(&mut hs);
            }
        }
    }
    println!("{cases} cases");
    assert!(cases > 10 && failed.is_empty(), "{} failures in {cases} cases:\n{}", failed.len(), failed.join("\n"));
}

const ON_ITS_SIDE: [(Vec2, f32); 5] =
    [(vec2(844.0, 390.0), 1.0), (vec2(844.0, 390.0), 1.5), (vec2(667.0, 375.0), 1.0), (vec2(667.0, 340.0), 1.0), (vec2(667.0, 340.0), 1.3)];

/// On a phone on its side the drawing stays in view beside the field in use, whichever it is, and
/// every field, message and button of the panel comes whole into view.
fn drawing_beside_each_field(hs: &mut Harness<'static, State>, cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let ctx = hs.ctx.clone();
    let Some((layer, place)) = panel_place(hs) else { return vec!["no panel in view".into()] };
    let header = place.top() + 40.0;
    let drawing = |hs: &Harness<'static, State>| {
        let shown = widgets(&hs.ctx, layer).into_iter().filter(|w| w.role == Some(Role::Image)).map(|w| w.visible);
        shown.filter(|r| r.is_positive() && place.contains_rect(*r)).max_by(|a, b| a.area().total_cmp(&b.area()))
    };
    let has_drawing = drawing(hs);
    if has_drawing.is_none() {
        println!("no drawing: {cmd}");
    }
    if app(hs).probe.layout.is_some_and(|l| l.params_columns) {
        // The column of a window under 300 points (844x390 with text 150 %) or of 667x340 at 130 %
        // is about 120: a drawing and a caption of several lines cannot both show on opening. There
        // every text cut on opening has to come whole by scrolling the column.
        let low = ctx.content_rect().height() < 300.0;
        let cut = cut_beside_the_drawing(hs, place, has_drawing);
        if low {
            out.extend(never_whole_by_scrolling(hs, place, &cut));
        } else {
            out.extend(cut.into_iter().map(|c| c.1));
        }
    }
    let control = |w: &Shown| {
        w.focusable
            && w.rect.top() > header
            && w.rect.is_positive()
            && w.role.is_some_and(|r| r != Role::ScrollBar && r != Role::Image && r != Role::Region)
            && has_drawing.is_none_or(|d| !d.expand(1.0).contains_rect(w.rect))
    };
    let controls: Vec<(Id, String)> = widgets(&ctx, layer).into_iter().filter(|w| control(w)).map(|w| (w.id, w.label)).collect();
    // The first, the last and some between them.
    let step = (controls.len() / 6).max(1);
    let last = controls.len().saturating_sub(1);
    for (i, (id, label)) in controls.iter().enumerate().filter(|(i, _)| i % step == 0 || *i == last) {
        give_focus(hs, *id);
        let Some(field) = ctx.read_response(*id) else {
            out.push(format!("control {i} “{label}” left"));
            continue;
        };
        let whole = field.interact_rect.height() + 0.6 >= field.rect.height().min(place.height() / 3.0);
        if !whole || !place.contains_rect(field.interact_rect) {
            out.push(format!("control {i} “{label}” is at {:?}, visible {:?}, panel {place:?}", field.rect, field.interact_rect));
        }
        // A letter or a view button beside the fields belongs to the drawing itself, and so does
        // a handle on a second drawing among them.
        let on_a_drawing = widgets(&ctx, layer).iter().any(|w| w.role == Some(Role::Image) && w.rect.contains(field.rect.center()));
        if let Some(before) = has_drawing.filter(|d| !on_a_drawing && !d.x_range().contains(field.rect.center().x)) {
            match drawing(hs) {
                Some(now) if now.height() >= 72.0_f32.min(before.height() - 1.0) && !now.shrink(1.0).intersects(field.interact_rect) => {}
                now => out.push(format!("with “{label}” in use the drawing is at {now:?}, the field at {:?}", field.interact_rect)),
            }
        }
    }
    ctx.memory_mut(|m| m.stop_text_input());
    out.extend(never_whole(hs, layer, place));
    out
}

/// Those of the texts cut on opening that no scroll of the drawing's column shows whole. The panel
/// is left scrolled.
fn never_whole_by_scrolling(hs: &mut Harness<'static, State>, place: Rect, cut: &[(String, String)]) -> Vec<String> {
    let mut left: Vec<&(String, String)> = cut.iter().collect();
    for _ in 0..40 {
        if left.is_empty() {
            break;
        }
        scroll_panel(hs, place, &COLUMNS[..1], -6.0);
        // Off the letters, whose hover would change the caption.
        hs.event(Event::PointerMoved(pos2(1.0, 1.0)));
        settle(hs);
        let shown = texts(hs, place);
        left.retain(|c| {
            !shown
                .iter()
                .any(|(text, at, clip)| *text == c.0 && clip.expand(0.6).y_range().contains(at.top()) && at.bottom() <= clip.bottom() + 0.6)
        });
    }
    left.into_iter().map(|c| format!("{} and never whole", c.1)).collect()
}

/// The texts under a drawing that stands beside the fields which the panel opens with cut through,
/// each with what to say of it.
fn cut_beside_the_drawing(hs: &Harness<'static, State>, place: Rect, drawing: Option<Rect>) -> Vec<(String, String)> {
    let Some(drawing) = drawing else { return Vec::new() };
    let under = |at: &Rect| at.center().y > drawing.bottom() && drawing.x_range().expand(12.0).contains(at.center().x);
    texts(hs, place)
        .into_iter()
        .filter(|(_, at, clip)| under(at) && at.height() < clip.height() && at.bottom() > clip.bottom() + 0.6)
        .map(|(text, at, clip)| {
            let said = format!("“{text}” {:?} is cut at {:?} on opening", at.y_range(), clip.y_range());
            (text, said)
        })
        .collect()
}

#[test]
fn the_text_under_the_drawing_is_whole_beside_the_belt_fields() {
    let mut hs = harness();
    full_project(&mut hs, Lang::De);
    let mut failed = Vec::new();
    for size in [vec2(667.0, 340.0), vec2(667.0, 375.0), vec2(844.0, 390.0)] {
        for scale in [1.0, 1.3, 1.5] {
            for lang in Lang::ALL {
                window(&mut hs, size, scale);
                speak(&mut hs, lang);
                for mode in ["derailleur", "belt"] {
                    app(&mut hs).open_command("chain");
                    let panel = app(&mut hs).panel_mut().unwrap();
                    let i = panel.draft_keys.iter().position(|k| k == "mode").unwrap();
                    panel.draft[i] = mode.into();
                    settle(&mut hs);
                    let (layer, place) = panel_place(&hs).unwrap();
                    let images = widgets(&hs.ctx, layer).into_iter().filter(|w| w.role == Some(Role::Image)).map(|w| w.visible);
                    let drawing = images.filter(|r| r.is_positive()).max_by(|a, b| a.area().total_cmp(&b.area()));
                    if app(&mut hs).probe.layout.is_some_and(|l| l.params_columns) {
                        let cut = cut_beside_the_drawing(&hs, place, drawing);
                        // 667x340 with text 130 %: the column is 121 points, the drawing 99 and the belt
                        // caption 40 (55 in German, too much even under the least drawing of 72). The
                        // longest caption of its letters keeps the drawing from shrinking.
                        let low =
                            (size.y, scale, mode) == (340.0, 1.3, "belt") && matches!(lang, Lang::De | Lang::It | Lang::Fr | Lang::Pt);
                        let cut = if low {
                            assert!(!cut.is_empty(), "the {lang:?} belt caption fits at 667x340 130 %: drop this exception");
                            never_whole_by_scrolling(&mut hs, place, &cut)
                        } else {
                            cut.into_iter().map(|c| c.1).collect()
                        };
                        for e in cut {
                            failed.push(format!("{}x{} {scale} {lang:?} {mode}: {e}", size.x, size.y));
                        }
                    }
                    app(&mut hs).close_panel();
                    settle(&mut hs);
                }
            }
        }
    }
    assert!(failed.is_empty(), "{} failures:\n{}", failed.len(), failed.join("\n"));
}

/// Focus a control the way a screen reader and the letters of a drawing do.
fn give_focus(hs: &mut Harness<'static, State>, id: Id) {
    hs.event(Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Focus,
        target_tree: egui::accesskit::TreeId::ROOT,
        target_node: id.accesskit_id(),
        data: None,
    }));
    settle(hs);
}

/// A panel that takes the toolbar's height leaves the open bottom tables no more room than before.
#[test]
fn a_panel_over_the_toolbar_shows_no_sliver_of_the_bottom_tables() {
    let mut hs = harness();
    full_project(&mut hs, Lang::En);
    // Only the tables spell out the wheelbase; the bar has a shorter word.
    let tables = |hs: &Harness<'static, State>| widgets(&hs.ctx, LayerId::background()).iter().any(|w| w.label == Lang::En.t("wheelbase"));
    app(&mut hs).settings.bottom_open = true;
    window(&mut hs, vec2(667.0, 700.0), 1.3);
    assert!(tables(&hs), "a tall window has room for the tables");
    window(&mut hs, vec2(667.0, 340.0), 1.3);
    assert!(!tables(&hs), "a low window has none");
    app(&mut hs).open_command("primary");
    settle(&mut hs);
    assert!(!tables(&hs), "the panel must not uncover the tables");
}

/// A drawing the user has scrolled stays there while the letter of the field in use is in view.
#[test]
fn a_scrolled_drawing_stays_while_the_letter_of_the_field_is_in_view() {
    let mut hs = harness();
    full_project(&mut hs, Lang::It);
    window(&mut hs, vec2(667.0, 340.0), 1.3);
    let (mut scrolled, mut kept, mut below, mut low, mut moved_for_nothing) = (0, Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for cmd in every_panel() {
        app(&mut hs).open_command(cmd);
        settle(&mut hs);
        let beside = app(&mut hs).panel().is_some() && app(&mut hs).probe.layout.is_some_and(|l| l.params_columns);
        let at = panel_place(&hs).filter(|_| beside);
        if let Some((layer, place)) = at {
            let top = |hs: &Harness<'static, State>| {
                let images = widgets(&hs.ctx, layer).into_iter().filter(|w| w.role == Some(Role::Image) && place.contains(w.rect.center()));
                images.max_by(|a, b| a.rect.area().total_cmp(&b.rect.area())).map(|w| w.rect)
            };
            // The first opening of all may move its drawing to a letter; the ones after it are alike.
            app(&mut hs).close_panel();
            settle(&mut hs);
            app(&mut hs).open_command(cmd);
            settle(&mut hs);
            let before = top(&hs);
            // Opened again, it starts from the top: the scroll does not outlive the panel.
            app(&mut hs).close_panel();
            settle(&mut hs);
            app(&mut hs).open_command(cmd);
            settle(&mut hs);
            assert_eq!(top(&hs), before, "{cmd} opens where the last scroll left a drawing");
            scroll_panel(&mut hs, place, &COLUMNS[..1], -12.0);
            if let Some((before, moved)) = before.zip(top(&hs)).filter(|(a, b)| b.top() < a.top() - 4.0) {
                scrolled += 1;
                let field = widgets(&hs.ctx, layer).into_iter().find(|w| w.role == Some(Role::TextInput) && w.rect.left() > before.right());
                if let Some(field) = field {
                    // The drawing may move for a letter of this row that is cut, or when little of it shows.
                    let shown = widgets(&hs.ctx, layer);
                    give_focus(&mut hs, field.id);
                    let y = hs.ctx.read_response(field.id).map_or(f32::NAN, |r| r.rect.center().y);
                    let marks =
                        texts(&hs, place).into_iter().filter(|(_, at, _)| at.left() > before.right() && (at.center().y - y).abs() < 14.0);
                    let marks: Vec<String> = marks.map(|(t, _, _)| format!("{t} \u{2014} ")).collect();
                    let cut = shown.iter().any(|w| {
                        w.role == Some(Role::Button)
                            && marks.iter().any(|m| w.label.starts_with(m))
                            && w.visible.height() + 0.5 < w.rect.height()
                    });
                    let little = shown.iter().any(|w| w.role == Some(Role::Image) && w.rect == moved && w.visible.height() < 72.0);
                    if top(&hs).is_some_and(|now| (now.top() - moved.top()).abs() < 1.0) {
                        kept.push(cmd);
                    } else if cut {
                        below.push(cmd);
                    } else if little {
                        low.push(cmd);
                    } else {
                        moved_for_nothing.push(cmd);
                    }
                }
            }
        }
        app(&mut hs).close_panel();
        settle(&mut hs);
    }
    // The first field of these has its letter in view after a small scroll.
    for cmd in ["stem", "saddle", "seatpost", "derailleurs", "tolerances", "inspection"] {
        assert!(kept.contains(&cmd), "{cmd} moved its drawing: {kept:?} of {scrolled} stayed");
    }
    assert!(moved_for_nothing.is_empty(), "moved with the letter and the drawing in view: {moved_for_nothing:?}");
    // These cannot stay: the first field's letter is under the view, or under 72 pt of the drawing show.
    for cmd in ["rear", "profile", "sleeves", "posture"] {
        assert!(below.contains(&cmd), "{cmd}: below {below:?}, low {low:?}");
    }
    assert!(low.contains(&"mass"), "mass: below {below:?}, low {low:?}");
}

/// The other way: scrolled out of view, the letter of the field in use comes back with its drawing.
#[test]
fn a_hidden_letter_scrolls_into_view_with_its_field() {
    let mut hs = harness();
    full_project(&mut hs, Lang::It);
    let (mut tried, mut failed) = (Vec::new(), Vec::new());
    for (size, scale) in [(vec2(667.0, 340.0), 1.3), (vec2(844.0, 390.0), 1.5)] {
        window(&mut hs, size, scale);
        // The drawings of chainline and rider_profile are plain ones: nothing there follows the field.
        for cmd in every_panel().into_iter().filter(|c| !matches!(*c, "chainline" | "rider_profile")) {
            app(&mut hs).open_command(cmd);
            settle(&mut hs);
            let beside = app(&mut hs).panel().is_some() && app(&mut hs).probe.layout.is_some_and(|l| l.params_columns);
            if let Some((layer, place)) = panel_place(&hs).filter(|_| beside) {
                let shown = |hs: &Harness<'static, State>| widgets(&hs.ctx, layer);
                let letter = |hs: &Harness<'static, State>| {
                    shown(hs).into_iter().find(|w| w.label.starts_with("A \u{2014} ") && w.role == Some(Role::Button))
                };
                let drawing = shown(&hs).into_iter().filter(|w| w.role == Some(Role::Image) && place.contains(w.rect.center()));
                let drawing = drawing.max_by(|a, b| a.rect.area().total_cmp(&b.rect.area())).map(|w| w.rect);
                // A letter on the drawing, not one in the row of letters under it.
                let on_it = letter(&hs).zip(drawing).filter(|(a, d)| d.contains(a.rect.center()));
                if let Some((_, drawing)) = on_it {
                    scroll_panel(&mut hs, place, &COLUMNS[..1], -600.0);
                    hs.event(Event::PointerMoved(pos2(1.0, 1.0)));
                    settle(&mut hs);
                    let hidden = letter(&hs).is_none_or(|w| w.visible.height() < 20.0);
                    let fields = shown(&hs).into_iter().filter(|w| w.role == Some(Role::TextInput) && w.rect.left() > drawing.right());
                    // The field whose row is marked A.
                    let marks: Vec<Rect> = texts(&hs, place)
                        .into_iter()
                        .filter(|(text, at, _)| text == "A" && at.left() > drawing.right())
                        .map(|t| t.1)
                        .collect();
                    let marked = |w: &Shown| marks.iter().any(|m| (m.center().y - w.rect.center().y).abs() < 14.0);
                    if let Some(field) = fields.into_iter().find(marked).filter(|_| hidden) {
                        give_focus(&mut hs, field.id);
                        let now = letter(&hs);
                        tried.push(format!("{cmd} {scale}"));
                        if now.as_ref().is_none_or(|w| w.visible.height() < 20.0) {
                            failed.push(format!("{cmd} {scale}: {:?}", now.map(|w| (w.rect, w.visible))));
                        }
                    }
                }
            }
            app(&mut hs).close_panel();
            settle(&mut hs);
        }
    }
    println!("{tried:?}");
    let hide = ["stem 1.3", "handlebar 1.3", "saddle 1.3", "seatpost 1.3", "chainrings 1.3", "tolerances 1.3", "fork_travel 1.3"];
    let hide: Vec<&str> = hide.into_iter().chain(["seatpost 1.5", "chainrings 1.5", "fork_travel 1.5"]).collect();
    assert_eq!(tried, hide, "panels whose first letter the drawing can hide");
    assert!(failed.is_empty(), "{} of {tried:?}:\n{}", failed.len(), failed.join("\n"));
}

/// On a phone on its side with text at 150 % (563x260 points) the field that takes the focus ends
/// whole in view, however it took it and wherever the panel was scrolled.
#[test]
fn a_field_of_the_main_dimensions_stays_in_view_with_the_focus() {
    const KEYS: [&str; 6] = ["reach", "stack", "head_angle", "seat_angle", "chainstay", "bb_drop"];
    let mut failed = Vec::new();
    let check = |hs: &Harness<'static, State>, step: String, failed: &mut Vec<String>| {
        let field = hs.ctx.memory(|m| m.focused()).and_then(|id| hs.ctx.read_response(id));
        let place = panel_place(hs).map(|p| p.1);
        match field.zip(place) {
            Some((f, place)) if f.interact_rect.height() + 0.6 >= f.rect.height() && place.expand(0.6).contains_rect(f.rect) => {}
            at => failed.push(format!("{step}: {:?}", at.map(|(f, place)| (f.rect, f.interact_rect, place)))),
        }
    };
    // Tapping a reading on the drawing, on a fresh page: the panel opens on its field.
    for key in KEYS {
        let mut hs = harness();
        full_project(&mut hs, Lang::It);
        window(&mut hs, vec2(844.0, 390.0), 1.5);
        app(&mut hs).open_reading(key);
        settle(&mut hs);
        check(&hs, format!("tap {key}"), &mut failed);
        // The same reading again, with the panel open and scrolled to either end.
        let (_, place) = panel_place(&hs).unwrap();
        for by in [-600.0, 600.0] {
            for again in KEYS {
                scroll_panel(&mut hs, place, &COLUMNS[1..], by);
                app(&mut hs).open_reading(again);
                settle(&mut hs);
                check(&hs, format!("tap {again} after {key}, scrolled {by}"), &mut failed);
            }
        }
    }
    let mut hs = harness();
    full_project(&mut hs, Lang::It);
    window(&mut hs, vec2(844.0, 390.0), 1.5);
    app(&mut hs).open_command("primary");
    settle(&mut hs);
    let (layer, place) = panel_place(&hs).unwrap();
    let fields: Vec<Id> =
        widgets(&hs.ctx, layer).into_iter().filter(|w| w.role == Some(Role::TextInput) && w.focusable).map(|w| w.id).collect();
    assert_eq!(fields.len(), KEYS.len());
    for by in [-600.0, 600.0] {
        for (i, id) in fields.iter().enumerate() {
            scroll_panel(&mut hs, place, &COLUMNS[1..], by);
            give_focus(&mut hs, *id);
            check(&hs, format!("focus field {i}, scrolled {by}"), &mut failed);
        }
    }
    for key in [Modifiers::NONE, Modifiers::SHIFT] {
        give_focus(&mut hs, if key.shift { fields[fields.len() - 1] } else { fields[0] });
        for i in 1..fields.len() {
            press(&hs, Key::Tab, key);
            settle(&mut hs);
            check(&hs, format!("Tab {i}, shift {}", key.shift), &mut failed);
        }
    }
    assert!(failed.is_empty(), "{} failed:\n{}", failed.len(), failed.join("\n"));
}

/// Where the pointer turns the wheel: over the drawing's column, and over the fields.
const COLUMNS: [f32; 2] = [0.25, 0.8];
fn scroll_panel(hs: &mut Harness<'static, State>, place: Rect, columns: &[f32], by: f32) {
    for x in columns {
        // A drawing pinned above the fields does not scroll: its bar says which part does.
        let shown = panel_place(hs).map(|(layer, _)| widgets(&hs.ctx, layer)).unwrap_or_default();
        let bars = shown.iter().filter(|w| w.role == Some(Role::ScrollBar) && w.rect.height() > w.rect.width());
        let x = place.lerp_inside(vec2(*x, 0.6)).x;
        let beside = |r: &&Shown| if r.rect.right() >= x { r.rect.right() - x } else { f32::INFINITY };
        let bar = bars.min_by(|a, b| beside(a).total_cmp(&beside(b)));
        hs.event(Event::PointerMoved(pos2(x, bar.map_or(place.lerp_inside(vec2(0.0, 0.6)).y, |b| b.visible.center().y))));
        hs.event(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, by),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        hs.run_steps(if by.abs() > 1000.0 { 8 } else { 3 });
    }
}

/// Turn the wheel sideways over each table that is wider than the panel.
fn scroll_tables(hs: &mut Harness<'static, State>, layer: LayerId, by: f32) {
    for bar in widgets(&hs.ctx, layer).iter().filter(|w| w.role == Some(Role::ScrollBar) && w.rect.width() > w.rect.height()) {
        hs.event(Event::PointerMoved(pos2(bar.rect.center().x, bar.rect.top() - 6.0)));
        hs.event(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(by, 0.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        hs.run_steps(4);
    }
}

/// Scroll each column of the panel from its top to its end: the texts and controls that never
/// show whole. A drawing changes its view while the fields beside it scroll.
fn never_whole(hs: &mut Harness<'static, State>, layer: LayerId, place: Rect) -> Vec<String> {
    let mut left: Vec<(Id, String)> = Vec::new();
    let mut seen: HashSet<Id> = HashSet::new();
    // Again in small steps for what the first ones jump over.
    // The last pair is for a text a point or two shorter than what it scrolls in.
    let passes = [-24.0, -6.0, -1.5].into_iter().flat_map(|step| COLUMNS.map(|column| (column, step)));
    for (column, step) in passes {
        // A wide table scrolls sideways too.
        let sideways = step == -6.0;
        if step > -24.0 && left.iter().all(|(id, _)| seen.contains(id)) {
            break;
        }
        scroll_panel(hs, place, &COLUMNS, 40_000.0);
        let mut last = Vec::new();
        for _ in 0..(3840.0 / -step) as usize {
            let mut at = Vec::new();
            for by in if sideways { &[4000.0, -80.0, -80.0, -80.0, -4000.0][..] } else { &[0.0] } {
                if sideways {
                    scroll_tables(hs, layer, *by);
                }
                let now = widgets(&hs.ctx, layer);
                let bars: Vec<Rect> =
                    now.iter().filter(|w| w.role == Some(Role::ScrollBar) && w.rect.height() > w.rect.width()).map(|w| w.rect).collect();
                let split = bars.iter().map(|b| b.right()).fold(f32::INFINITY, f32::min);
                at.extend(now.iter().map(|w| w.rect));
                for w in now.into_iter().filter(|w| {
                    w.role.is_some_and(|r| r != Role::Image && r != Role::ScrollBar) && w.rect.is_positive() && w.rect.width() > 12.0
                }) {
                    // Only a text taller than the visible area, a row's own included, may be partly out of
                    // view: it is read while it scrolls. The header and the buttons take their part of the panel.
                    let body = bars.iter().filter(|b| b.right() >= w.rect.center().x).min_by(|a, b| a.right().total_cmp(&b.right()));
                    let view = body.map_or(place.height() - 86.0, |b| b.height());
                    // Two rows of the vents report are taller than what its fields scroll in (88 pt in 74 at
                    // 1440x900 with text 150 %, 216 in 60 at 320x568): they are read while they scroll.
                    let paragraph =
                        ["E \u{2014} Oberrohr \u{2192} ", "F \u{2014} Unterrohr \u{2192} "].iter().any(|p| w.label.starts_with(p));
                    let long = (!w.focusable || paragraph) && w.rect.height() + 1.0 > view && w.visible.height() > 36.0;
                    let room = w.visible.height() + 1.0 >= w.rect.height() || long;
                    if w.visible.is_positive()
                        && room
                        && w.visible.width() + 1.0 >= w.rect.width()
                        && place.expand(0.6).contains_rect(w.visible)
                    {
                        seen.insert(w.id);
                    } else if !sideways
                        && (bars.len() < 2 || (w.rect.center().x < split) == (column == COLUMNS[0]))
                        // What comes up above the fields is the drawing's other view.
                        && w.rect.bottom() > place.top()
                        && !left.iter().any(|(id, _)| *id == w.id)
                    {
                        left.push((w.id, format!("“{}” {:?}", w.label, w.rect)));
                    }
                }
            }
            if at == last {
                break;
            }
            last = at;
            scroll_panel(hs, place, &[column], step);
        }
    }
    left.retain(|(id, _)| !seen.contains(id));
    left.into_iter().map(|(_, what)| format!("never whole: {what}, panel {place:?}")).collect()
}

macro_rules! shards {
    ($name:ident, $sizes:expr, $check:expr) => {
        mod $name {
            use super::*;
            #[test]
            fn part_1() {
                every_panel_at(0, &$sizes, Lang::De, $check)
            }
            #[test]
            fn part_2() {
                every_panel_at(1, &$sizes, Lang::De, $check)
            }
            #[test]
            fn part_3() {
                every_panel_at(2, &$sizes, Lang::De, $check)
            }
            #[test]
            fn part_4() {
                every_panel_at(3, &$sizes, Lang::De, $check)
            }
            #[test]
            fn part_5() {
                every_panel_at(4, &$sizes, Lang::De, $check)
            }
            #[test]
            fn part_6() {
                every_panel_at(5, &$sizes, Lang::De, $check)
            }
        }
    };
}

shards!(a_phone_on_its_side_shows_the_drawing_beside_each_field, ON_ITS_SIDE, drawing_beside_each_field);

const NOT_ON_ITS_SIDE: [(Vec2, f32); 10] = [
    (vec2(1440.0, 900.0), 1.0),
    (vec2(1440.0, 900.0), 1.5),
    (vec2(632.0, 900.0), 1.0),
    (vec2(632.0, 900.0), 1.5),
    (vec2(390.0, 844.0), 1.0),
    (vec2(390.0, 844.0), 1.5),
    (vec2(360.0, 740.0), 1.0),
    (vec2(360.0, 740.0), 1.5),
    (vec2(320.0, 568.0), 1.0),
    (vec2(320.0, 568.0), 1.5),
];
/// On an upright phone and a computer every field, message and button of a panel comes whole into view too.
fn everything_comes_into_view(hs: &mut Harness<'static, State>, _cmd: &str) -> Vec<String> {
    let Some((layer, place)) = panel_place(hs) else { return vec!["no panel in view".into()] };
    never_whole(hs, layer, place)
}
shards!(every_field_comes_into_view, NOT_ON_ITS_SIDE, everything_comes_into_view);

/// The keyboard of an upright phone takes half the window: the field in use stays whole above it.
fn field_above_the_keyboard(hs: &mut Harness<'static, State>, _cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let ctx = hs.ctx.clone();
    let full = ctx.content_rect().size();
    let Some((layer, _)) = panel_place(hs) else { return vec!["no panel in view".into()] };
    let fields: Vec<(Id, String)> =
        widgets(&ctx, layer).into_iter().filter(|w| w.focusable && w.role == Some(Role::TextInput)).map(|w| (w.id, w.label)).collect();
    let step = (fields.len() / 3).max(1);
    let last = fields.len().saturating_sub(1);
    for (i, (id, label)) in fields.iter().enumerate().filter(|(i, _)| i % step == 0 || *i == last) {
        give_focus(hs, *id);
        for height in [420.0, 400.0] {
            hs.set_size(vec2(full.x, height));
            settle(hs);
            let place = panel_place(hs).map(|p| p.1);
            match ctx.read_response(*id) {
                Some(f)
                    if ctx.memory(|m| m.has_focus(*id))
                        && f.interact_rect.height() + 0.6 >= f.rect.height()
                        && place.is_some_and(|p| p.contains_rect(f.rect)) => {}
                f => out.push(format!("{height}: field {i} “{label}” shows {:?} in {place:?}", f.map(|f| (f.rect, f.interact_rect)))),
            }
        }
        hs.set_size(full);
        settle(hs);
    }
    ctx.memory_mut(|m| m.stop_text_input());
    out
}
shards!(the_field_in_use_stays_above_the_keyboard, [(vec2(390.0, 844.0), 1.0), (vec2(360.0, 740.0), 1.0)], field_above_the_keyboard);

/// Every drop-down list: inside the window and with whole names, from the chosen option to the
/// last one; Enter and Space accept, the chosen option too; Escape and accepting close the list
/// only and give the focus back to its control.
fn selected(ctx: &egui::Context, popup: LayerId) -> Vec<Id> {
    let rows = widgets(ctx, popup).into_iter().filter(|r| r.focusable && r.role != Some(Role::TextInput));
    rows.filter(|r| ctx.viewport(|v| v.prev_pass.widgets.info(r.id).is_some_and(|i| i.selected == Some(true)))).map(|r| r.id).collect()
}

fn lists_work(hs: &mut Harness<'static, State>, _cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Some((layer, _)) = panel_place(hs) else { return vec!["no panel in view".into()] };
    let ctx = hs.ctx.clone();
    let lists: Vec<Shown> = widgets(&ctx, layer).into_iter().filter(|w| w.role == Some(Role::ComboBox) && w.focusable).collect();
    for list in lists {
        for accept in [Key::Enter, Key::Space] {
            let mut bad = |what: String| out.push(format!("list “{}”, {accept:?}: {what}", list.label));
            give_focus(hs, list.id);
            press(hs, accept, Modifiers::NONE);
            settle(hs);
            let popup = LayerId::new(egui::Order::Foreground, list.id.with("popup"));
            if !egui::Popup::is_id_open(&ctx, popup.id) {
                bad("does not open".into());
                break;
            }
            let window = ctx.content_rect();
            let place = ctx.memory(|m| m.area_rect(popup.id)).unwrap();
            if !window.expand(0.6).contains_rect(place) {
                bad(format!("is at {place:?} in {window:?}"));
            }
            let row = |r: &&Shown| r.role.is_some_and(|r| r != Role::ScrollBar && r != Role::TextInput) && r.rect.is_positive();
            let rows = widgets(&ctx, popup);
            for r in rows.iter().filter(row).filter(|r| r.rect.left() < place.left() || r.rect.right() > place.right()) {
                bad(format!("“{}” spans {:?} in {place:?}", r.label, r.rect.x_range()));
            }
            // The chosen option is under the focus, or the first one that can be chosen.
            let options: Vec<&Shown> = rows.iter().filter(row).filter(|r| r.focusable).collect();
            let chosen = selected(&ctx, popup);
            // As wide as its longest text asks for, or as its control.
            let font = egui::TextStyle::Button.resolve(&ctx.global_style());
            let name = |r: &Shown| ctx.fonts_mut(|f| f.layout_no_wrap(r.label.clone(), font.clone(), egui::Color32::BLACK).size().x);
            let widest = rows.iter().filter(row).map(name).fold(list.rect.width(), f32::max);
            if place.width() > widest + 60.0 {
                bad(format!("is {} wide for names of {widest}", place.width()));
            }
            let first = chosen.first().copied().or(options.first().map(|r| r.id));
            let focused = ctx.memory(|m| m.focused());
            if first.is_none() || focused != first {
                bad(format!("starts with the focus on {:?}", rows.iter().find(|r| Some(r.id) == focused).map(|r| &r.label)));
            }
            if let Err(e) = row_is_whole(hs, "on opening") {
                bad(e);
            }
            let count = options.len();
            // No key in an open list moves the panel, or the drawing, behind it. Closing the list may
            // put the panel back as it was, so Tab is compared with Escape.
            let behind =
                |hs: &Harness<'static, State>| -> Vec<(Id, Rect)> { widgets(&hs.ctx, layer).into_iter().map(|w| (w.id, w.rect)).collect() };
            let still = behind(hs);
            use Key::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, End, Home, PageDown, PageUp};
            for key in [PageDown, PageDown, PageUp, PageUp, Home, ArrowUp, ArrowDown, ArrowLeft, ArrowRight, End, PageUp] {
                press(hs, key, Modifiers::NONE);
                settle(hs);
                let now = behind(hs);
                let moved = still.iter().find_map(|(id, at)| {
                    let new = now.iter().find(|w| w.0 == *id)?.1;
                    ((new.min - at.min).length() > 0.6).then_some((*at, new))
                });
                if let Some((from, to)) = moved {
                    bad(format!("{key:?} moves the panel behind it: {from:?} to {to:?}"));
                    break;
                }
            }
            press(hs, Key::Escape, Modifiers::NONE);
            settle(hs);
            let escaped = behind(hs);
            give_focus(hs, list.id);
            press(hs, accept, Modifiers::NONE);
            settle(hs);
            press(hs, Key::Tab, Modifiers::NONE);
            settle(hs);
            if egui::Popup::is_id_open(&ctx, popup.id) {
                bad("Tab leaves the list open".into());
            }
            // A control with no role may take over another one's id as the list goes.
            let now = behind(hs);
            let named: HashSet<Id> = widgets(&ctx, layer).iter().filter(|w| w.role.is_some()).map(|w| w.id).collect();
            if escaped.iter().any(|(id, at)| named.contains(id) && now.iter().any(|w| w.0 == *id && (w.1.min - at.min).length() > 0.6)) {
                bad("Tab leaves the panel other than Escape does".into());
            }
            // Tab and Shift+Tab close the list, stay on its control and pick nothing.
            for back in [Modifiers::NONE, Modifiers::SHIFT] {
                give_focus(hs, list.id);
                press(hs, accept, Modifiers::NONE);
                settle(hs);
                press(hs, Key::ArrowDown, Modifiers::NONE);
                press(hs, Key::Tab, back);
                settle(hs);
                if egui::Popup::is_id_open(&ctx, popup.id) || ctx.memory(|m| m.focused()) != Some(list.id) {
                    bad(format!("Tab, shift {}, leaves the focus on {:?}", back.shift, ctx.memory(|m| m.focused())));
                }
                give_focus(hs, list.id);
                press(hs, accept, Modifiers::NONE);
                settle(hs);
                let now = selected(&ctx, popup);
                if now != chosen {
                    bad(format!("Tab, shift {}, changes the choice", back.shift));
                }
                press(hs, Key::Escape, Modifiers::NONE);
                settle(hs);
            }
            give_focus(hs, list.id);
            press(hs, accept, Modifiers::NONE);
            settle(hs);
            press(hs, Key::End, Modifiers::NONE);
            settle(hs);
            match focused_row(hs, Some(popup)) {
                Some((_, rows, at)) if at + 1 == rows.len() => {}
                at => bad(format!("End goes to row {:?} of {count}", at.map(|a| a.2))),
            }
            if let Err(e) = row_is_whole(hs, "at the end") {
                bad(e);
            }
            // Down from the last row is the first, and up from there the last one again.
            for (key, down) in [(Key::ArrowDown, true), (Key::ArrowUp, false), (Key::ArrowUp, false), (Key::ArrowDown, true)] {
                let option = |id: Option<Id>| options.iter().position(|r| Some(r.id) == id);
                let before = option(ctx.memory(|m| m.focused()));
                press(hs, key, Modifiers::NONE);
                settle(hs);
                let now = option(ctx.memory(|m| m.focused()));
                let next = before.map(|at| (at + if down { 1 } else { count - 1 }) % count);
                if count > 1 && now != next {
                    bad(format!("{key:?} goes from {before:?} to {now:?}"));
                }
                if let Err(e) = row_is_whole(hs, "after an arrow") {
                    bad(e);
                }
            }
            // The first Escape closes the list alone.
            press(hs, Key::Escape, Modifiers::NONE);
            settle(hs);
            if egui::Popup::is_any_open(&ctx) || panel_place(hs).is_none() || ctx.memory(|m| m.focused()) != Some(list.id) {
                bad(format!("Escape leaves the focus on {:?}", ctx.memory(|m| m.focused())));
            }
            give_focus(hs, list.id);
            press(hs, accept, Modifiers::NONE);
            settle(hs);
            press(hs, accept, Modifiers::NONE);
            settle(hs);
            if egui::Popup::is_any_open(&ctx) || panel_place(hs).is_none() || ctx.memory(|m| m.focused()) != Some(list.id) {
                bad(format!("accepting the chosen option leaves the focus on {:?}", ctx.memory(|m| m.focused())));
            }
            egui::Popup::close_all(&ctx);
            settle(hs);
        }
    }
    out
}

/// Tab in a long list's filter box goes to the first row the filter leaves, as Enter does.
#[test]
fn tab_from_the_filter_box_goes_to_the_first_row_it_leaves() {
    let mut hs = harness();
    full_project(&mut hs, Lang::It);
    window(&mut hs, vec2(1440.0, 900.0), 1.0);
    let mut tried = 0;
    for cmd in every_panel() {
        app(&mut hs).open_command(cmd);
        settle(&mut hs);
        let ctx = hs.ctx.clone();
        let shown = panel_place(&hs).map(|(layer, _)| widgets(&ctx, layer)).unwrap_or_default();
        for list in shown.into_iter().filter(|w| w.role == Some(Role::ComboBox) && w.focusable && w.visible.height() > 20.0) {
            give_focus(&mut hs, list.id);
            press(&hs, Key::Enter, Modifiers::NONE);
            settle(&mut hs);
            let popup = LayerId::new(egui::Order::Foreground, list.id.with("popup"));
            let rows = |ctx: &egui::Context| widgets(ctx, popup);
            if let Some(filter) = rows(&ctx).into_iter().find(|r| r.role == Some(Role::TextInput)) {
                tried += 1;
                hs.event(Event::Text("a".into()));
                settle(&mut hs);
                assert_eq!(ctx.memory(|m| m.focused()), Some(filter.id), "{cmd}: typing goes to the filter");
                let first =
                    rows(&ctx).into_iter().find(|r| r.focusable && r.role.is_some_and(|x| x != Role::TextInput && x != Role::ScrollBar));
                press(&hs, Key::Tab, Modifiers::NONE);
                settle(&mut hs);
                assert_eq!(ctx.memory(|m| m.focused()), first.as_ref().map(|r| r.id), "{cmd}: Tab does not reach the first row");
                press(&hs, Key::Tab, Modifiers::SHIFT);
                settle(&mut hs);
                assert!(egui::Popup::is_id_open(&ctx, popup.id), "{cmd}: Shift+Tab from the first row closes the list");
                assert_eq!(ctx.memory(|m| m.focused()), Some(filter.id), "{cmd}: Shift+Tab does not go back to the box");
                press(&hs, Key::Tab, Modifiers::SHIFT);
                settle(&mut hs);
                assert!(!egui::Popup::is_id_open(&ctx, popup.id), "{cmd}: Shift+Tab does not leave the list");
                assert_eq!(ctx.memory(|m| m.focused()), Some(list.id), "{cmd}: the control is not focused");
                press(&hs, Key::Enter, Modifiers::NONE);
                settle(&mut hs);
                hs.event(Event::Text("a".into()));
                settle(&mut hs);
                press(&hs, Key::Tab, Modifiers::NONE);
                settle(&mut hs);
                assert!(egui::Popup::is_id_open(&ctx, popup.id), "{cmd}: Tab in the filter closes the list");
                assert_eq!(ctx.memory(|m| m.focused()), first.map(|r| r.id), "{cmd}: Tab does not reach the first row");
            }
            egui::Popup::close_all(&ctx);
            settle(&mut hs);
        }
        app(&mut hs).close_panel();
        settle(&mut hs);
    }
    assert!(tried > 0, "no list has a filter box");
}

/// A phone that loses height and width, one turned on its side and a computer made small: an open
/// list keeps its row, whole, or closes and leaves the focus on its control.
fn lists_keep_their_row(hs: &mut Harness<'static, State>, _cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let ctx = hs.ctx.clone();
    let scale = app(hs).settings.ui_scale;
    let from = ctx.content_rect().size() * scale;
    // Settings is a dialog of its own, the panel may be one.
    let place = |hs: &Harness<'static, State>| hs.ctx.memory(|m| m.top_modal_layer()).or_else(|| panel_place(hs).map(|p| p.0));
    let drawn = |hs: &Harness<'static, State>| -> Vec<Shown> {
        let shown = place(hs).map(|layer| widgets(&hs.ctx, layer)).unwrap_or_default();
        shown.into_iter().filter(|w| w.role == Some(Role::ComboBox) && w.focusable).collect()
    };
    // A new layout can give the controls other ids: find each one again by its place in the panel.
    for n in 0..drawn(hs).len() {
        for to in [vec2(320.0, 568.0), vec2(844.0, 390.0)] {
            let Some(list) = drawn(hs).into_iter().nth(n) else { continue };
            give_focus(hs, list.id);
            press(hs, Key::Enter, Modifiers::NONE);
            settle(hs);
            let popup = LayerId::new(egui::Order::Foreground, list.id.with("popup"));
            if !egui::Popup::is_id_open(&ctx, popup.id) {
                out.push(format!("list {n} does not open"));
                break;
            }
            press(hs, Key::End, Modifiers::NONE);
            settle(hs);
            let row = ctx.memory(|m| m.focused());
            turn(hs, to, scale);
            let mut bad = |what: String| out.push(format!("list {n} to {}x{}: {what}", to.x, to.y));
            let focused = ctx.memory(|m| m.focused());
            if egui::Popup::is_id_open(&ctx, popup.id) {
                if focused != row {
                    bad(format!("is open and the focus left its row for {focused:?}"));
                } else if let Err(e) = row_is_whole(hs, "after the resize") {
                    bad(e);
                } else if focused.and_then(|id| ctx.read_response(id)).is_none_or(|r| ctx.layer_id_at(r.rect.center()) != Some(popup)) {
                    bad("the row is under another layer".into());
                }
            } else {
                let now = place(hs).map(|layer| widgets(&ctx, layer)).unwrap_or_default();
                let there = now.iter().any(|w| w.id == list.id);
                if focused.is_none() || there && focused != Some(list.id) {
                    let names: Vec<_> =
                        now.iter().filter(|w| w.role == Some(Role::ComboBox)).map(|w| (w.id == list.id, w.visible.height())).collect();
                    bad(format!("closed with the focus on {focused:?}; lists {names:?}, panel {}", app(hs).panel().is_some()));
                }
            }
            press(hs, Key::Tab, Modifiers::NONE);
            settle(hs);
            if ctx.memory(|m| m.focused()).is_none() {
                bad("Tab reaches nothing".into());
            }
            egui::Popup::close_all(&ctx);
            // Back without the idle check: `a_panel_turned_while_open_goes_idle` holds that.
            hs.set_size(from / scale);
            hs.run_steps(8);
        }
    }
    out
}

const RESIZED: [(Vec2, f32); 3] = [(vec2(390.0, 844.0), 1.5), (vec2(390.0, 844.0), 1.0), (vec2(1440.0, 900.0), 1.0)];
shards!(an_open_list_keeps_its_row_after_a_resize, RESIZED, lists_keep_their_row);

#[test]
fn a_settings_list_keeps_its_row_after_a_resize() {
    let mut hs = harness();
    full_project(&mut hs, Lang::De);
    let mut failed = Vec::new();
    for (size, scale) in RESIZED {
        window(&mut hs, size, scale);
        app(&mut hs).settings_open = true;
        settle(&mut hs);
        failed.extend(lists_keep_their_row(&mut hs, "settings").into_iter().map(|e| format!("{}x{} {scale}: {e}", size.x, size.y)));
        app(&mut hs).settings_open = false;
        settle(&mut hs);
    }
    assert!(failed.is_empty(), "{} failures:\n{}", failed.len(), failed.join("\n"));
}

/// A phone upright and on its side, the smallest one, and a computer.
const LIST_SIZES: [(Vec2, f32); 7] = [
    (vec2(667.0, 375.0), 1.0),
    (vec2(390.0, 844.0), 1.0),
    (vec2(360.0, 740.0), 1.5),
    (vec2(320.0, 568.0), 1.5),
    (vec2(844.0, 390.0), 1.5),
    (vec2(632.0, 900.0), 1.5),
    (vec2(1440.0, 900.0), 1.0),
];
shards!(every_drop_down_list_can_be_used, LIST_SIZES, lists_work);

/// The texts drawn over the open panel, each with the place it may be seen in.
fn texts(hs: &Harness<'static, State>, place: Rect) -> Vec<(String, Rect, Rect)> {
    // What was painted before the card itself lies under it.
    let covers = |r: Rect| r.contains_rect(place.shrink(2.0)) && place.expand(2.0).contains_rect(r);
    let card = |s: &egui::epaint::ClippedShape| matches!(&s.shape, egui::Shape::Rect(r) if covers(r.rect) && r.fill.is_opaque());
    let first = hs.output().shapes.iter().rposition(card).unwrap_or_default();
    let shapes = hs.output().shapes[first..].iter().filter(|s| place.expand(1.0).contains_rect(s.clip_rect));
    let texts = shapes.filter_map(|s| match &s.shape {
        egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.visual_bounding_rect(), s.clip_rect)),
        _ => None,
    });
    texts.filter(|(_, at, clip)| at.is_positive() && at.intersects(*clip)).collect()
}

/// From its top to its end no text or unit of the panel is under a scroll bar, or cut at a side.
fn clear_of_the_scroll_bar(hs: &mut Harness<'static, State>, _cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Some((layer, place)) = panel_place(hs) else { return vec!["no panel in view".into()] };
    let mut last = Vec::new();
    for page in 0..24 {
        let shown = widgets(&hs.ctx, layer);
        let bars: Vec<Rect> =
            shown.iter().filter(|w| w.role == Some(Role::ScrollBar) && w.rect.height() > w.rect.width()).map(|w| w.rect).collect();
        let now = texts(hs, place);
        let at: Vec<Rect> = now.iter().map(|t| t.1).collect();
        if at == last {
            break;
        }
        last = at;
        // The title is the header's own, and a long value scrolls inside its field.
        let fields: Vec<Rect> = shown.iter().filter(|w| w.role == Some(Role::TextInput)).map(|w| w.rect.expand(1.0)).collect();
        let body =
            |t: &&(String, Rect, Rect)| t.1.top() > place.top() + 40.0 && !fields.iter().any(|f| f.contains_rect(t.1.intersect(t.2)));
        for (text, at, clip) in now.iter().filter(body) {
            let sideways = shown.iter().any(|w| w.role == Some(Role::ScrollBar) && w.rect.width() > w.rect.height());
            if let Some(bar) = bars.iter().find(|b| b.shrink(0.5).intersects(at.intersect(*clip))) {
                out.push(format!("page {page}: “{text}” {:?} is under the bar at {:?}", at.x_range(), bar.x_range()));
            } else if !sideways && (at.right() > clip.right() + 0.6 || at.left() < clip.left() - 0.6) {
                out.push(format!("page {page}: “{text}” {:?} is cut at {:?}", at.x_range(), clip.x_range()));
            }
        }
        scroll_panel(hs, place, &COLUMNS, -place.height() / 3.0);
    }
    out
}

const EVERY_SIZE: [(Vec2, f32); 12] = [
    (vec2(1440.0, 900.0), 1.0),
    (vec2(1440.0, 900.0), 1.5),
    (vec2(632.0, 900.0), 1.0),
    (vec2(632.0, 900.0), 1.5),
    (vec2(390.0, 844.0), 1.0),
    (vec2(390.0, 844.0), 1.5),
    (vec2(360.0, 740.0), 1.0),
    (vec2(360.0, 740.0), 1.5),
    (vec2(320.0, 568.0), 1.0),
    (vec2(320.0, 568.0), 1.5),
    (vec2(844.0, 390.0), 1.0),
    (vec2(844.0, 390.0), 1.5),
];
shards!(no_text_is_under_the_scroll_bar, EVERY_SIZE, clear_of_the_scroll_bar);

/// The same on cards that the user made as wide as they go.
#[test]
fn a_widened_table_is_clear_of_the_scroll_bar() {
    let mut hs = harness();
    full_project(&mut hs, Lang::It);
    window(&mut hs, vec2(1440.0, 900.0), 1.0);
    let mut failed = Vec::new();
    for lang in Lang::ALL {
        speak(&mut hs, lang);
        for width in [304.0, 420.0, 520.0, 632.0] {
            let prefs = bikecraft_ui_kit::panels::PanelPrefs { params_width: width, ..app(&mut hs).prefs() };
            app(&mut hs).set_prefs(prefs);
            for cmd in
                ["drive_compat", "inspection", "uci", "steering", "lean", "mass", "fork_travel", "chain", "gear_table", "tube_catalog"]
            {
                app(&mut hs).open_command(cmd);
                settle(&mut hs);
                failed.extend(clear_of_the_scroll_bar(&mut hs, cmd).into_iter().map(|e| format!("{lang:?} {width} {cmd}: {e}")));
                app(&mut hs).close_panel();
                settle(&mut hs);
            }
        }
    }
    assert!(failed.is_empty(), "{} failures:\n{}", failed.len(), failed.join("\n"));
}

/// On an upright phone, with the drawing open, one whole result of a check stays in view.
#[test]
fn a_check_shows_a_whole_result_beside_its_open_drawing_on_a_phone() {
    let mut hs = harness();
    full_project(&mut hs, Lang::It);
    let mut failed = Vec::new();
    for (size, lang) in
        [vec2(390.0, 844.0), vec2(360.0, 740.0), vec2(320.0, 568.0)].into_iter().flat_map(|size| Lang::ALL.map(|lang| (size, lang)))
    {
        window(&mut hs, size, 1.0);
        speak(&mut hs, lang);
        for cmd in ["drive_compat", "inspection", "uci"] {
            app(&mut hs).open_command(cmd);
            settle(&mut hs);
            open_drawing(&mut hs);
            let (_, place) = panel_place(&hs).unwrap();
            let shown = texts(&hs, place);
            let rows: Vec<Rect> = hs
                .query_all_by_role(Role::Row)
                .filter_map(|row| row.query_all_by_role(Role::Cell).map(|cell| cell.rect()).reduce(|a, b| a.union(b)))
                .collect();
            let whole = rows.iter().any(|row| {
                let mut inside = shown.iter().filter(|(_, at, _)| row.expand(1.0).contains_rect(*at)).peekable();
                inside.peek().is_some()
                    && inside.all(|(_, _, clip)| {
                        clip.expand(0.6).y_range().contains(row.top()) && clip.expand(0.6).y_range().contains(row.bottom())
                    })
            });
            let image =
                widgets(&hs.ctx, panel_place(&hs).unwrap().0).into_iter().any(|w| w.role == Some(Role::Image) && w.visible.height() > 80.0);
            if !whole || !image {
                failed.push(format!(
                    "{size:?} {lang:?} {cmd}: drawing {image}, rows {:?} in {place:?}, texts {:?}",
                    rows.iter().take(3).collect::<Vec<_>>(),
                    shown.iter().map(|t| (&t.0, t.1.y_range(), t.2.y_range())).collect::<Vec<_>>()
                ));
            }
            app(&mut hs).close_panel();
            settle(&mut hs);
        }
    }
    assert!(failed.is_empty(), "{} failures:\n{}", failed.len(), failed.join("\n"));
}

/// Press the panel's “show the drawing” strip, if the drawing is folded.
fn open_drawing(hs: &mut Harness<'static, State>) {
    let label = app(hs).lang().t("diagram.show");
    let (layer, _) = panel_place(hs).unwrap();
    if let Some(strip) = widgets(&hs.ctx, layer).into_iter().find(|w| w.label == label) {
        give_focus(hs, strip.id);
        press(hs, Key::Enter, Modifiers::NONE);
        settle(hs);
    }
}

/// The buttons that end a panel are whole, apart from each other and inside its card.
fn footer_inside_the_card(hs: &mut Harness<'static, State>, cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    for lang in Lang::ALL {
        speak(hs, lang);
        let Some((layer, place)) = panel_place(hs) else { return vec!["no panel in view".into()] };
        let shown = widgets(&hs.ctx, layer);
        for w in shown.iter().filter(|w| {
            w.focusable && w.role.is_some() && !place.expand(0.6).x_range().contains(w.rect.left())
                || w.focusable && w.role.is_some() && !place.expand(0.6).x_range().contains(w.rect.right())
        }) {
            out.push(format!("{lang:?}: “{}” {:?} is outside {place:?}", w.label, w.rect));
        }
        let ends =
            ["close", "common.close", "cancel", "apply", "done", "power.study.save", "shop.apply", "componenti.add"].map(|k| lang.t(k));
        // Elsewhere Add is a button among the fields.
        let ends = &ends[..if cmd == bikecraft_egui::app::DRIVE_CONFIG { 8 } else { 7 }];
        let ends: Vec<&Shown> = shown.iter().filter(|w| w.role == Some(Role::Button) && ends.contains(&w.label.as_str())).collect();
        if ends.is_empty() {
            out.push(format!("{lang:?}: no button ends it"));
        }
        // Between them and the header a list of fields has room for two of them.
        let foot = ends.iter().map(|w| w.rect.top()).filter(|y| *y > place.top() + 40.0).fold(place.bottom(), f32::min);
        let scrolls = shown.iter().any(|w| w.role == Some(Role::ScrollBar) && w.rect.height() > w.rect.width());
        if scrolls && foot - place.top() < 40.0 + 96.0 {
            out.push(format!("{lang:?}: {} points for its fields in {place:?}", foot - place.top() - 40.0));
        }
        // Where they share the header, on a short window, they leave its title whole.
        {
            for (text, at, clip) in texts(hs, place).iter().filter(|t| t.1.bottom() < place.top() + 42.0) {
                if at.right() > clip.right() + 0.6 {
                    out.push(format!("{lang:?}: “{text}” {:?} is cut at {:?}", at.x_range(), clip.x_range()));
                }
            }
        }
        for (i, w) in ends.iter().enumerate() {
            let whole = (w.visible.area() - w.rect.area()).abs() < 1.0;
            if !whole || !place.contains_rect(w.rect) || ends[..i].iter().any(|o| o.rect.shrink(0.5).intersects(w.rect)) {
                out.push(format!("{lang:?}: “{}” {:?}, visible {:?}, in {place:?}", w.label, w.rect, w.visible));
            }
        }
    }
    speak(hs, Lang::De);
    out.extend(view_switch_whole_or_gone(hs));
    out
}

/// The 2D/3D switch is whole on the screen and clear of the panel, or gone with its keyboard stop.
fn view_switch_whole_or_gone(hs: &mut Harness<'static, State>) -> Option<String> {
    let window = hs.ctx.content_rect();
    // A dialog lies over everything: what is under it is not in use.
    if app(hs).probe.window.is_some() {
        return None;
    }
    let place = app(hs).probe.layout.and_then(|l| l.params);
    let (switch, label) = (app(hs).probe.view_bar, app(hs).lang().t("view_2d"));
    match switch {
        Some(bar) if !window.contains_rect(bar) || place.is_some_and(|p| p.shrink(0.5).intersects(bar)) => {
            Some(format!("the view switch is at {bar:?}, the panel at {place:?} in {window:?}"))
        }
        None if hs.query_by_label(label).is_some() => Some("the view switch is hidden and reachable".into()),
        _ => None,
    }
}

/// The sizes the footer's sweep does not have: the title is whole or ends in an ellipsis, and the
/// view switch is whole or gone.
fn header_and_switch(hs: &mut Harness<'static, State>, _cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    for lang in Lang::ALL {
        speak(hs, lang);
        let Some((_, place)) = panel_place(hs) else { return vec!["no panel in view".into()] };
        for (text, at, clip) in texts(hs, place).iter().filter(|t| t.1.bottom() < place.top() + 42.0) {
            if at.right() > clip.right() + 0.6 {
                out.push(format!("{lang:?}: “{text}” {:?} is cut at {:?}", at.x_range(), clip.x_range()));
            }
        }
        out.extend(view_switch_whole_or_gone(hs));
    }
    speak(hs, Lang::De);
    out
}

const HEADER_SIZES: [(Vec2, f32); 7] = [
    (vec2(667.0, 375.0), 1.0),
    (vec2(667.0, 375.0), 1.5),
    (vec2(667.0, 340.0), 1.0),
    (vec2(667.0, 340.0), 1.5),
    (vec2(568.0, 320.0), 1.0),
    (vec2(568.0, 320.0), 1.3),
    (vec2(568.0, 320.0), 1.5),
];
shards!(every_header_and_switch_is_whole, HEADER_SIZES, header_and_switch);

const FOOTER_SIZES: [(Vec2, f32); 16] = [
    (vec2(390.0, 844.0), 1.0),
    (vec2(390.0, 844.0), 1.3),
    (vec2(390.0, 844.0), 1.5),
    (vec2(360.0, 740.0), 1.0),
    (vec2(360.0, 740.0), 1.3),
    (vec2(360.0, 740.0), 1.5),
    (vec2(320.0, 568.0), 1.0),
    (vec2(320.0, 568.0), 1.3),
    (vec2(320.0, 568.0), 1.5),
    (vec2(844.0, 390.0), 1.0),
    (vec2(844.0, 390.0), 1.3),
    (vec2(844.0, 390.0), 1.5),
    (vec2(632.0, 900.0), 1.0),
    (vec2(632.0, 900.0), 1.5),
    (vec2(1440.0, 900.0), 1.0),
    (vec2(1440.0, 900.0), 1.5),
];
shards!(every_footer_stays_in_its_card, FOOTER_SIZES, footer_inside_the_card);

/// A phone on its side leaves a low canvas, lower still with large text: the whole bicycle is on it
/// from the first view, and after the phone turns, while the user has not moved the view.
#[test]
fn the_first_view_shows_the_whole_bicycle_between_the_bars() {
    let mut hs = harness();
    full_project(&mut hs, Lang::It);
    let mut out = Vec::new();
    let sizes = [
        vec2(1440.0, 900.0),
        vec2(632.0, 900.0),
        vec2(390.0, 844.0),
        vec2(360.0, 740.0),
        vec2(320.0, 568.0),
        vec2(844.0, 390.0),
        vec2(667.0, 340.0),
        vec2(568.0, 320.0),
    ];
    for size in sizes {
        for scale in [1.0, 1.3, 1.5] {
            // A computer's window does not turn.
            for turned in [false, true].into_iter().take(if size.x > 1000.0 { 1 } else { 2 }) {
                window(&mut hs, if turned { vec2(size.y, size.x) } else { size }, scale);
                app(&mut hs).doc_mut().views = [None; 2];
                settle(&mut hs);
                if turned {
                    turn(&mut hs, size, scale);
                }
                let probe = &app(&mut hs).probe;
                let (bike, canvas, bar) = (probe.sheet.unwrap(), probe.canvas.unwrap(), probe.bottom_bar.unwrap());
                let room = Rect::from_min_max(canvas.min, egui::pos2(canvas.right(), bar.top()));
                // Clear of the edges too, so that no handle of a node is cut in half.
                if !room.shrink(6.0).contains_rect(bike) {
                    out.push(format!("{size:?} at {scale}, turned {turned}: {bike:?} leaves {room:?}"));
                }
                // At 568x320 and 150 % the canvas is 29 points high, lower than the switch: it goes.
                let no_room = size == vec2(568.0, 320.0) && scale == 1.5;
                match probe.view_bar {
                    None if no_room => (),
                    Some(switch) if !no_room && room.expand(0.6).contains_rect(switch) && !switch.intersects(bike) => (),
                    switch => out.push(format!("{size:?} at {scale}, turned {turned}: the switch {switch:?}, the bicycle {bike:?}")),
                }
            }
        }
    }
    assert!(out.is_empty(), "{}", out.join("\n"));
}

/// A panel that closes under its open list takes the list with it: the focus goes back to what
/// opened the panel, and the next opening starts afresh.
#[test]
fn a_panel_closed_with_its_list_open_leaves_nothing_behind() {
    let mut hs = harness();
    full_project(&mut hs, Lang::It);
    let mut without_opener = Vec::new();
    for size in [vec2(1440.0, 900.0), vec2(390.0, 844.0), vec2(844.0, 390.0)] {
        window(&mut hs, size, 1.0);
        let label = app(&mut hs).lang().t("cmd.add_tube");
        let shown = widgets(&hs.ctx, LayerId::background());
        let opener = shown.into_iter().find(|w| w.focusable && w.label == label);
        if opener.is_none() {
            without_opener.push((size.x, size.y));
        }
        let mut first = None;
        for round in 0..2 {
            match &opener {
                Some(opener) => {
                    give_focus(&mut hs, opener.id);
                    press(&hs, Key::Enter, Modifiers::NONE);
                }
                // A narrow window has no button for it in the ribbon.
                None => app(&mut hs).open_command("add_tube"),
            }
            settle(&mut hs);
            let (layer, _) = panel_place(&hs).unwrap();
            let combo = widgets(&hs.ctx, layer).into_iter().find(|w| w.role == Some(Role::ComboBox) && w.focusable).unwrap();
            give_focus(&mut hs, combo.id);
            press(&hs, Key::Enter, Modifiers::NONE);
            settle(&mut hs);
            let chosen = focused_row(&hs, None).map(|(_, _, at)| at);
            assert!(chosen.is_some(), "{size:?}, opening {round}: the focus is not in the list");
            assert_eq!(*first.get_or_insert(chosen), chosen, "{size:?}: the list does not start afresh");
            press(&hs, Key::End, Modifiers::NONE);
            settle(&mut hs);
            app(&mut hs).close_panel();
            settle(&mut hs);
            assert!(!egui::Popup::is_any_open(&hs.ctx) && floating(&hs.ctx).is_empty(), "{size:?}: {:?}", floating(&hs.ctx).len());
            if let Some(opener) = &opener {
                assert_eq!(hs.ctx.memory(|m| m.focused()), Some(opener.id), "{size:?}: the focus after closing");
            }
        }
    }
    // An upright phone has no ribbon button for the panel: the focus check needs one, so it is left out there.
    assert_eq!(without_opener, [(390.0, 844.0)], "sizes with no button to give the focus back to");
}

/// Settings has a page list on a phone and tabs on a computer: a resize with a list open puts the
/// focus on that list's own control, or on the tab, never on the other list.
#[test]
fn settings_never_hands_the_focus_to_its_other_list() {
    let mut hs = harness();
    full_project(&mut hs, Lang::It);
    let (phone, desktop) = (vec2(320.0, 568.0), vec2(1440.0, 900.0));
    for (list, from, to) in [(0, phone, desktop), (1, desktop, phone)] {
        window(&mut hs, from, 1.0);
        app(&mut hs).settings_open = true;
        settle(&mut hs);
        let ctx = hs.ctx.clone();
        let lists = |ctx: &egui::Context| -> Vec<Id> {
            let layer = ctx.memory(|m| m.top_modal_layer()).expect("settings");
            widgets(ctx, layer).into_iter().filter(|w| w.role == Some(Role::ComboBox)).map(|w| w.id).collect()
        };
        // A phone has the page list and then the language list; a computer the language list alone.
        let before = lists(&ctx);
        give_focus(&mut hs, before[if from == phone { list } else { 0 }]);
        press(&hs, Key::Enter, Modifiers::NONE);
        settle(&mut hs);
        press(&hs, Key::End, Modifiers::NONE);
        settle(&mut hs);
        window(&mut hs, to, 1.0);
        let (after, focused) = (lists(&ctx), ctx.memory(|m| m.focused()));
        assert!(!egui::Popup::is_any_open(&ctx), "list {list} stays open");
        assert!(focused.is_some(), "list {list}: the focus is lost");
        let language = after.last().copied();
        if list == 0 {
            assert_ne!(focused, language, "the page list became tabs and the language list took the focus");
        } else {
            assert_eq!(focused, language, "the language list lost the focus to the page list");
        }
        app(&mut hs).settings_open = false;
        settle(&mut hs);
    }
}

/// A list closed by a new layout takes the focus back only from itself: the search field keeps it.
#[test]
fn a_list_closed_by_a_resize_leaves_the_focus_on_the_search_field() {
    let mut hs = harness();
    full_project(&mut hs, Lang::De);
    window(&mut hs, vec2(390.0, 844.0), 1.5);
    app(&mut hs).settings_open = true;
    settle(&mut hs);
    let ctx = hs.ctx.clone();
    let layer = ctx.memory(|m| m.top_modal_layer()).expect("settings");
    let of = |role| widgets(&ctx, layer).into_iter().filter(|w| w.role == Some(role)).map(|w| w.id).collect::<Vec<_>>();
    let (language, search) = (*of(Role::ComboBox).last().unwrap(), of(Role::TextInput)[0]);
    give_focus(&mut hs, language);
    press(&hs, Key::Enter, Modifiers::NONE);
    settle(&mut hs);
    give_focus(&mut hs, search);
    assert!(egui::Popup::is_any_open(&ctx));
    window(&mut hs, vec2(320.0, 568.0), 1.5);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert_eq!(ctx.memory(|m| m.focused()), Some(search));
}

/// Left alone, an open panel stops asking for frames: nothing in it moves by itself. A caret
/// blink or an animation asks for a later frame or comes to an end, so neither needs an
/// exception here.
fn goes_idle(hs: &mut Harness<'static, State>, _cmd: &str) -> Vec<String> {
    for _ in 0..30 {
        hs.step();
        if hs.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay != std::time::Duration::ZERO {
            return Vec::new();
        }
    }
    vec!["never goes idle".into()]
}

const LEFT_ALONE: [(Vec2, f32); 8] = [
    (vec2(1440.0, 900.0), 1.0),
    (vec2(1440.0, 900.0), 1.5),
    (vec2(1024.0, 600.0), 1.0),
    (vec2(1024.0, 600.0), 1.5),
    (vec2(844.0, 390.0), 1.0),
    (vec2(844.0, 390.0), 1.5),
    (vec2(390.0, 844.0), 1.0),
    (vec2(390.0, 844.0), 1.5),
];
shards!(an_open_panel_left_alone_goes_idle, LEFT_ALONE, goes_idle);

/// The same for a panel that stays open while the window goes through the other sizes and back.
/// Its lists keep their order of drawing on the way: `follow_control` finds a list again by it.
fn turned_goes_idle(hs: &mut Harness<'static, State>, _cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let scale = app(hs).settings.ui_scale;
    let from = hs.ctx.content_rect().size() * scale;
    // A list is known by what it shows as picked: its id moves with the layout, and egui's
    // printed names live in a bounded map shared by every test thread. The accessory panels'
    // view picker is not drawn on a phone, and no list stands for it there.
    let lists = |hs: &Harness<'static, State>| -> Vec<String> {
        let shown = panel_place(hs).map(|(layer, _)| widgets(&hs.ctx, layer)).unwrap_or_default();
        let picker = hs.state().as_ref().expect("app").lang().t("diagram.acc.picker");
        let views: Vec<String> =
            hs.query_all_by(|n| n.role() == Role::ComboBox && n.label().as_deref() == Some(picker)).filter_map(|n| n.value()).collect();
        let all = shown.into_iter().filter(|w| w.role == Some(Role::ComboBox)).map(|w| w.value);
        all.filter(|value| !views.contains(value)).collect()
    };
    let before = lists(hs);
    for size in [vec2(1440.0, 900.0), vec2(1024.0, 600.0), vec2(844.0, 390.0), vec2(390.0, 844.0), from] {
        hs.set_size(size / scale);
        if !goes_idle(hs, _cmd).is_empty() {
            out.push(format!("never goes idle at {}x{}", size.x, size.y));
        }
        let now = lists(hs);
        if now != before {
            out.push(format!("at {}x{} the lists {before:?} are drawn as {now:?}", size.x, size.y));
        }
    }
    out
}

const TURNED: [(Vec2, f32); 3] = [(vec2(390.0, 844.0), 1.0), (vec2(390.0, 844.0), 1.5), (vec2(1440.0, 900.0), 1.0)];
shards!(a_panel_turned_while_open_goes_idle, TURNED, turned_goes_idle);

fn point_at(hs: &mut Harness<'static, State>, at: egui::Pos2, finger: bool) {
    let touch = |phase| Event::Touch { device_id: egui::TouchDeviceId(0), id: egui::TouchId(1), phase, pos: at, force: None };
    let button = |pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    if finger {
        hs.event(touch(egui::TouchPhase::Start));
    }
    hs.event(Event::PointerMoved(at));
    hs.event(button(true));
    hs.step();
    // The harness gives each event a frame: the finger lifts after the pointer, or it reads as a mouse.
    hs.event(button(false));
    if finger {
        hs.event(touch(egui::TouchPhase::End));
        hs.event(Event::PointerGone);
    }
    settle(hs);
}

/// A click or a tap on a list's filter box keeps the list open and types into the box; one
/// outside closes it, and so does picking a row.
#[test]
fn the_filter_box_takes_a_click_and_a_tap() {
    use bikecraft_core::drive_config::{Line, Rear};
    let mut hs = harness();
    full_project(&mut hs, Lang::It);
    // Tall, so that every list of a long panel is on screen.
    window(&mut hs, vec2(1440.0, 2400.0), 1.0);
    let (mut seen, mut failed) = (HashSet::new(), Vec::new());
    let mut cases: Vec<(&str, usize)> = every_panel().into_iter().map(|c| (c, 0)).collect();
    cases.extend([(bikecraft_egui::app::DRIVE_CONFIG, 1), (bikecraft_egui::app::DRIVE_CONFIG, 2)]);
    for (cmd, setup) in cases {
        app(&mut hs).open_command(cmd);
        settle(&mut hs);
        if setup > 0 {
            let drive = app(&mut hs).panel_mut().and_then(|p| p.drive.as_deref_mut()).expect("configurator");
            if setup == 1 {
                drive.set_rear(Rear::Hub);
            } else {
                drive.set_line(Line::Belt);
            }
            settle(&mut hs);
        }
        let ctx = hs.ctx.clone();
        let count = |hs: &Harness<'static, State>| -> Vec<Shown> {
            let shown = panel_place(hs).map(|(layer, _)| widgets(&hs.ctx, layer)).unwrap_or_default();
            shown.into_iter().filter(|w| w.role == Some(Role::ComboBox) && w.focusable && w.visible.height() > 20.0).collect()
        };
        for n in 0..count(&hs).len() {
            for finger in [false, true] {
                // Read again for each pointer: a picked row can move the lists, or take one away.
                let Some(list) = count(&hs).into_iter().nth(n) else { break };
                let popup = LayerId::new(egui::Order::Foreground, list.id.with("popup"));
                let open = |ctx: &egui::Context| egui::Popup::is_id_open(ctx, popup.id);
                let filter = |ctx: &egui::Context| widgets(ctx, popup).into_iter().find(|r| r.role == Some(Role::TextInput));
                point_at(&mut hs, list.rect.center(), finger);
                if !open(&ctx) {
                    failed.push(format!("{cmd}/{setup} list {n} finger {finger}: does not open"));
                    continue;
                }
                let Some(field) = filter(&ctx) else {
                    egui::Popup::close_all(&ctx);
                    settle(&mut hs);
                    break;
                };
                seen.insert((cmd, setup, n));
                let mut bad = |what: &str| failed.push(format!("{cmd}/{setup} list {n} finger {finger}: {what}"));
                // Away from the box first, so that the click has to bring the focus.
                press(&hs, Key::ArrowDown, Modifiers::NONE);
                settle(&mut hs);
                point_at(&mut hs, field.rect.center(), finger);
                if !open(&ctx) {
                    bad("the filter box closes the list");
                    continue;
                }
                if ctx.memory(|m| m.focused()) != Some(field.id) {
                    bad("the filter box does not take the focus");
                }
                let rows = |ctx: &egui::Context| widgets(ctx, popup).into_iter().filter(|r| r.focusable).count();
                let all = rows(&ctx);
                hs.event(Event::Text("zzzz".into()));
                settle(&mut hs);
                if !open(&ctx) || rows(&ctx) >= all {
                    bad("the box does not take typing");
                }
                for _ in 0..4 {
                    press(&hs, Key::Backspace, Modifiers::NONE);
                    hs.step();
                }
                settle(&mut hs);
                // Outside: the far corner of the panel from the list.
                let (_, place) = panel_place(&hs).expect("panel");
                let area = ctx.memory(|m| m.area_rect(popup.id)).expect("list");
                let corners =
                    [place.right_bottom() - vec2(3.0, 3.0), place.left_bottom() + vec2(3.0, -3.0), place.left_top() + vec2(3.0, 3.0)];
                let outside = corners.into_iter().find(|p| !area.expand(8.0).contains(*p)).expect("a corner beside the list");
                point_at(&mut hs, outside, finger);
                if open(&ctx) {
                    bad("a click outside leaves the list open");
                }
                // The control itself still opens its list and closes it.
                point_at(&mut hs, list.rect.center(), finger);
                point_at(&mut hs, list.rect.center(), finger);
                if open(&ctx) {
                    bad("a second click on the control leaves the list open");
                }
                point_at(&mut hs, list.rect.center(), finger);
                let row = widgets(&ctx, popup)
                    .into_iter()
                    .find(|r| r.focusable && r.role != Some(Role::TextInput) && r.role != Some(Role::ScrollBar));
                match row {
                    Some(row) => {
                        point_at(&mut hs, row.visible.center(), finger);
                        if open(&ctx) {
                            bad("picking a row leaves the list open");
                        }
                    }
                    None => bad("no row to pick"),
                }
                egui::Popup::close_all(&ctx);
                settle(&mut hs);
            }
        }
        app(&mut hs).close_panel();
        settle(&mut hs);
    }
    println!("filtered lists: {seen:?}");
    assert!(failed.is_empty(), "{} failures:\n{}", failed.len(), failed.join("\n"));
    assert!(seen.len() >= 5, "only {} filtered lists", seen.len());
}

/// On a low window an open filtered list leaves room for a finger above or below it, to tap
/// outside and close it, and its rows still scroll.
#[test]
fn a_filtered_list_on_a_low_window_leaves_room_to_tap_outside() {
    let mut hs = harness();
    full_project(&mut hs, Lang::It);
    let (mut tried, mut failed) = (0, Vec::new());
    for (size, scale) in [(vec2(844.0, 390.0), 1.5), (vec2(844.0, 390.0), 1.0), (vec2(667.0, 340.0), 1.0)] {
        window(&mut hs, size, scale);
        for cmd in every_panel() {
            app(&mut hs).open_command(cmd);
            settle(&mut hs);
            let ctx = hs.ctx.clone();
            let shown = panel_place(&hs).map(|(layer, _)| widgets(&ctx, layer)).unwrap_or_default();
            for list in shown.into_iter().filter(|w| w.role == Some(Role::ComboBox) && w.focusable) {
                give_focus(&mut hs, list.id);
                press(&hs, Key::Enter, Modifiers::NONE);
                settle(&mut hs);
                let popup = list.id.with("popup");
                let layer = LayerId::new(egui::Order::Foreground, popup);
                let filtered = widgets(&ctx, layer).iter().any(|r| r.role == Some(Role::TextInput));
                if let Some(rect) = ctx.memory(|m| m.area_rect(popup)).filter(|_| filtered) {
                    tried += 1;
                    let screen = ctx.content_rect();
                    let free = (rect.top() - screen.top()).max(screen.bottom() - rect.bottom());
                    if free < 44.0 {
                        failed.push(format!("{}x{} {scale} {cmd}: {free} free beside {rect:?} of {screen:?}", size.x, size.y));
                    }
                }
                egui::Popup::close_all(&ctx);
                settle(&mut hs);
            }
            app(&mut hs).close_panel();
            settle(&mut hs);
        }
    }
    assert!(tried >= 6, "only {tried} filtered lists opened");
    assert!(failed.is_empty(), "{} of {tried}:\n{}", failed.len(), failed.join("\n"));
}

/// In a check, the focus can move by key while the mouse still rests on another field: the letter
/// that scrolls into view is the focused field's, not the hovered one's.
#[test]
fn a_check_scrolls_to_the_focused_letter_not_the_hovered_one() {
    let mut hs = harness();
    full_project(&mut hs, Lang::It);
    let (mut tried, mut failed) = (0, Vec::new());
    for (size, scale) in [(vec2(667.0, 340.0), 1.3), (vec2(844.0, 390.0), 1.5)] {
        window(&mut hs, size, scale);
        // The panels whose drawing is `checks.rs`.
        for cmd in every_panel().into_iter().filter(|c| matches!(*c, "tolerances" | "fork_travel" | "steering" | "lean" | "uci" | "mass")) {
            app(&mut hs).open_command(cmd);
            settle(&mut hs);
            let beside = app(&mut hs).probe.layout.is_some_and(|l| l.params_columns);
            if let Some((layer, place)) = panel_place(&hs).filter(|_| beside) {
                let ctx = hs.ctx.clone();
                let shown = |ctx: &egui::Context| widgets(ctx, layer);
                let letter = |ctx: &egui::Context, c: &str| {
                    shown(ctx).into_iter().find(|w| w.label.starts_with(&format!("{c} \u{2014} ")) && w.role == Some(Role::Button))
                };
                // The fields by the letter their row is marked with.
                let marks = texts(&hs, place);
                let fields: Vec<(String, Shown)> = shown(&ctx)
                    .into_iter()
                    .filter(|w| w.role == Some(Role::TextInput) && w.visible.height() > 20.0)
                    .filter_map(|w| {
                        let near = |m: &&(String, Rect, Rect)| {
                            m.0.len() == 1 && m.1.right() <= w.rect.right() && (m.1.center().y - w.rect.center().y).abs() < 14.0
                        };
                        marks.iter().find(near).map(|m| (m.0.clone(), w.clone()))
                    })
                    .collect();
                // Partly scrolled too: the drawing stays in sight while the focused letter is not.
                for (name, field) in &fields {
                    for ((other_name, other), by) in fields.iter().flat_map(|f| (0..24).map(move |step| (f, step as f32 * -5.0))) {
                        if name == other_name {
                            continue;
                        }
                        ctx.memory_mut(|m| m.surrender_focus(field.id));
                        scroll_panel(&mut hs, place, &COLUMNS[..1], 600.0);
                        if by < 0.0 {
                            scroll_panel(&mut hs, place, &COLUMNS[..1], by);
                        }
                        if letter(&ctx, name).is_some_and(|w| w.visible.height() >= w.rect.height() - 0.5) {
                            continue;
                        }
                        hs.event(Event::PointerMoved(other.rect.center()));
                        settle(&mut hs);
                        // The focus moves as a key moves it, in a frame in which the mouse moves too.
                        ctx.memory_mut(|m| m.request_focus(field.id));
                        hs.event(Event::PointerMoved(other.rect.center() + vec2(1.0, 0.0)));
                        hs.step();
                        settle(&mut hs);
                        if letter(&ctx, name).is_none() {
                            continue;
                        }
                        tried += 1;
                        if letter(&ctx, name).is_none_or(|w| w.visible.height() < w.rect.height() - 0.5) {
                            failed.push(format!("{cmd} {scale}: {name} with the mouse on {other_name}, scrolled {by}"));
                        }
                        hs.event(Event::PointerMoved(pos2(1.0, 1.0)));
                        settle(&mut hs);
                    }
                }
            }
            app(&mut hs).close_panel();
            settle(&mut hs);
        }
    }
    assert!(tried > 0, "no hidden letter to try");
    assert!(failed.is_empty(), "{} of {tried}:\n{}", failed.len(), failed.join("\n"));
}

/// A tube's code stays whole in its closed list, also on a phone.
#[test]
fn a_tube_code_is_not_broken_in_the_middle() {
    let mut hs = harness();
    app(&mut hs).open_sample();
    settle(&mut hs);
    let (mut codes, mut failed) = (0, Vec::new());
    for lang in [Lang::It, Lang::En, Lang::De] {
        app(&mut hs).settings.lang = lang;
        for (size, scale) in [(vec2(390.0, 844.0), 1.0), (vec2(320.0, 568.0), 1.0), (vec2(390.0, 844.0), 1.5), (vec2(1440.0, 900.0), 1.0)] {
            window(&mut hs, size, scale);
            app(&mut hs).open_command("tube_catalog");
            settle(&mut hs);
            for clipped in &hs.output().shapes {
                let egui::Shape::Text(t) = &clipped.shape else { continue };
                let full = t.galley.text();
                let Some(code) = full.split_whitespace().find(|w| w.len() >= 8 && w.chars().any(|c| c.is_ascii_digit())) else {
                    continue;
                };
                codes += 1;
                let whole = t.galley.rows.iter().any(|r| r.row.glyphs.iter().map(|g| g.chr).collect::<String>().contains(code));
                if !whole {
                    failed.push(format!("{lang:?} {}x{} {scale}: {code} is broken", size.x, size.y));
                }
            }
            app(&mut hs).close_panel();
            settle(&mut hs);
        }
    }
    assert!(codes > 0, "no code painted");
    assert!(failed.is_empty(), "{} of {codes}:\n{}", failed.len(), failed.join("\n"));
}
