//! The workshop panels arrive with the second module: on a phone they open cold
//! from the rail's list and from a tap, keep the focus in view when their rows
//! come late, offer Retry after a failed download, and then refuse as the rest.

use crate::app::BikeCraftApp;
use crate::forms::componenti::deferred::{MODULE, Status, TEXTS};
use crate::i18n::Lang;
use crate::settings::Settings;
use egui::accesskit::Role;
use egui::{Event, PointerButton, Pos2, Rect, TouchPhase};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};

type State = Option<BikeCraftApp>;

const SCREEN: Rect = Rect::from_min_max(Pos2::ZERO, egui::pos2(390.0, 844.0));
const WORKSHOP: [&str; 7] = ["cut_list", "tube_stock", "miter_templates", "miters", "export_miter_pack", "cnc", "frame_bag"];

/// A phone with the road sample in the Drawing workspace, no panel open and the
/// second module still on its way.
fn phone() -> Harness<'static, State> {
    MODULE.set(Status::Loading);
    TEXTS.set(Status::Ready);
    let mut h = Harness::builder().with_size(SCREEN.size()).with_max_steps(12).build_ui_state(
        |ui, app: &mut State| {
            app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false)).ui(ui)
        },
        None,
    );
    h.step();
    app(&mut h).new_from_starter("road");
    app(&mut h).set_workspace(1);
    settle(&mut h);
    app(&mut h).close_panel();
    settle(&mut h);
    h
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn settle(h: &mut Harness<'static, State>) {
    h.run_steps(8);
}

/// A finger's tap: the pointer's events come with the touch's.
fn tap(h: &mut Harness<'static, State>, pos: Pos2) {
    let touch = |phase| Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(1), phase, pos, force: None };
    let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    h.event(touch(TouchPhase::Start));
    h.event(Event::PointerMoved(pos));
    h.event(button(true));
    h.step();
    h.event(button(false));
    h.event(touch(TouchPhase::End));
    h.event(Event::PointerGone);
    settle(h);
}

/// The box of the first node whose name starts with `name`, if one is drawn.
fn find(h: &Harness<'static, State>, role: Role, name: &str) -> Option<Rect> {
    h.query_all_by(|n| n.role() == role && n.label().is_some_and(|l| l.starts_with(name)) && n.bounding_box().is_some())
        .next()
        .map(|n| n.rect())
}

/// Taps the node named `name`, which must be whole on the screen.
fn tap_on(h: &mut Harness<'static, State>, role: Role, name: &str) {
    let rect = find(h, role, name).unwrap_or_else(|| panic!("no {role:?} {name}"));
    assert!(SCREEN.contains_rect(rect.shrink(1.0)), "{name} off the screen: {rect:?}");
    tap(h, rect.center());
}

fn said(h: &Harness<'static, State>, text: &str) -> bool {
    h.query_all_by(|n| n.label().as_deref() == Some(text) || n.value().as_deref() == Some(text)).next().is_some()
}

/// The button named `name` has the keyboard.
fn assert_focus_on(h: &Harness<'static, State>, name: &str, what: &str) {
    let has = h.query_all_by(|n| n.is_focused() && n.role() == Role::Button && n.label().as_deref() == Some(name)).count();
    assert_eq!(has, 1, "{what}: {name} has not the keyboard");
}

/// The control with the keyboard, if any, is on the screen and not scrolled away.
fn assert_focus_in_view(h: &Harness<'static, State>, what: &str) {
    let Some(response) = h.ctx.memory(|m| m.focused()).and_then(|id| h.ctx.read_response(id)) else { return };
    assert!(SCREEN.contains_rect(response.rect.shrink(1.0)), "{what}: focus at {:?}", response.rect);
    assert!(response.interact_rect.height() + 1.0 >= response.rect.height(), "{what}: focus clipped to {:?}", response.interact_rect);
}

/// Loading is said and Close is at hand; then the panel's rows arrive.
fn arrives(h: &mut Harness<'static, State>, cmd: &str, what: &str) {
    assert_eq!(app(h).panel().map(|p| p.cmd), Some(cmd), "{what}");
    assert!(said(h, Lang::It.t("officina.loading")), "{what}: no loading text");
    assert_focus_in_view(h, what);
    MODULE.set(Status::Ready);
    settle(h);
    assert!(app(h).form().is_some_and(|f| f.deferred.is_none() && !f.fields.is_empty()), "{what}: no rows");
    // Drawn, not only built: the loading line is gone from the panel.
    let drawn = h.query_all_by(|n| n.role() == Role::Label && n.value().as_deref() == Some(Lang::It.t("officina.loading"))).count();
    assert_eq!(drawn, 0, "{what}: still says loading");
    assert_focus_on(h, "Chiudi (Esc)", what);
    assert_focus_in_view(h, what);
}

#[test]
fn a_workshop_panel_opens_cold_from_the_rails_list_on_a_phone() {
    let mut h = phone();
    tap_on(&mut h, Role::Button, "Espandi (");
    // The parts list is long: folded, the workshop's members come on screen.
    tap_on(&mut h, Role::DisclosureTriangle, "Parti visibili");
    tap_on(&mut h, Role::Button, "Obliquo ");
    assert_eq!(app(&mut h).panel().and_then(|p| p.sel.get("member").cloned()).as_deref(), Some("down_tube"));
    arrives(&mut h, "cut_list", "rail list");
    assert_eq!(app(&mut h).panel().and_then(|p| p.sel.get("member").cloned()).as_deref(), Some("down_tube"));
}

#[test]
fn a_workshop_panel_opens_cold_from_a_tap_on_a_phone() {
    for cmd in ["miter_templates", "cnc"] {
        let mut h = phone();
        tap_on(&mut h, Role::Button, "Cerca comandi (");
        let name = Lang::It.t(&format!("cmd.{cmd}")).to_owned();
        h.event(Event::Text(name.clone()));
        settle(&mut h);
        tap_on(&mut h, Role::Button, &name);
        arrives(&mut h, cmd, cmd);
    }
}

/// Opens `cmd` with its download failed, then taps Retry and lets it arrive.
fn retried(h: &mut Harness<'static, State>, cmd: &'static str) {
    app(h).close_panel();
    settle(h);
    MODULE.set(Status::Failed);
    app(h).open_command(cmd);
    settle(h);
    assert!(said(h, Lang::It.t("officina.loadFailed")), "{cmd}: no failure text");
    assert_focus_on(h, Lang::It.t("parts.retry"), cmd);
    assert_focus_in_view(h, cmd);
    tap_on(h, Role::Button, Lang::It.t("parts.retry"));
    // On the web the tap starts the download anew.
    MODULE.set(Status::Loading);
    settle(h);
    arrives(h, cmd, cmd);
}

#[test]
fn a_failed_download_offers_retry_in_view_in_every_workshop_panel() {
    let mut h = phone();
    for cmd in WORKSHOP {
        retried(&mut h, cmd);
    }
}

/// In a browser nothing may be drawn between Try again and the arrival.
#[test]
fn a_panel_that_arrives_at_once_after_retry_keeps_the_keyboard() {
    let mut h = phone();
    app(&mut h).close_panel();
    settle(&mut h);
    MODULE.set(Status::Failed);
    app(&mut h).open_command("frame_bag");
    settle(&mut h);
    assert_focus_on(&h, Lang::It.t("parts.retry"), "frame_bag");
    MODULE.set(Status::Ready);
    settle(&mut h);
    assert_focus_on(&h, "Chiudi (Esc)", "frame_bag");
}

#[test]
fn a_workshop_panel_refuses_a_value_after_retry_as_the_others_do() {
    let mut h = phone();
    retried(&mut h, "cut_list");
    let apply = Lang::It.t("apply");
    // The sentence is the panel's own: the drawings' wording need not be here.
    TEXTS.set(Status::Loading);
    let index = app(&mut h).panel().unwrap().draft_keys.iter().position(|k| k == "tilt").expect("tilt");
    app(&mut h).panel_mut().unwrap().draft[index] = "999".into();
    settle(&mut h);
    tap_on(&mut h, Role::Button, apply);
    let refused = Lang::It.t("shop.invalidFixture");
    assert_eq!(app(&mut h).panel().and_then(|p| p.error.clone()).as_deref(), Some(refused));
    assert!(!app(&mut h).panel().unwrap().wording_due());
    assert_eq!(h.query_all_by(|n| n.role() == Role::Alert && n.label().as_deref() == Some(refused)).count(), 1);
    let marked: Vec<_> = h.query_all_by(|n| n.data().invalid().is_some() && n.bounding_box().is_some()).map(|n| n.rect()).collect();
    assert_eq!(marked.len(), 1, "one marked field: {marked:?}");
    assert!(SCREEN.contains_rect(marked[0].shrink(1.0)), "marked field off the screen: {:?}", marked[0]);
    assert_focus_in_view(&h, "refused");
}

#[test]
fn a_grey_workshop_button_says_why_under_it() {
    let mut h = phone();
    retried(&mut h, "cnc");
    let why = Lang::It.t("officina.needProfile");
    let calculate = h
        .query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some(Lang::It.t("cnc.calculate")))
        .next()
        .expect("calculate");
    assert!(calculate.accesskit_node().is_disabled());
    let button = calculate.rect();
    let reason = h.query_all_by(|n| n.value().as_deref() == Some(why) && n.bounding_box().is_some()).next().expect("reason").rect();
    assert!(reason.top() >= button.bottom() && reason.top() - button.bottom() < 24.0, "{reason:?} under {button:?}");
}

/// Retry, a refusal's line and a grey button's reason stay on a small phone, at
/// the normal and the largest text size.
#[test]
fn retry_refusal_and_reason_lines_fit_small_phones() {
    for (size, scale) in [(egui::vec2(320.0, 568.0), 1.0), (egui::vec2(320.0, 568.0), 1.5), (egui::vec2(390.0, 844.0), 1.0), (egui::vec2(390.0, 844.0), 1.5)] {
        for lang in Lang::ALL {
            let at = format!("{size:?} x{scale} {lang:?}");
            let mut h = phone();
            app(&mut h).settings.lang = lang;
            app(&mut h).settings.ui_scale = scale;
            settle(&mut h);
            h.set_size(size / scale);
            settle(&mut h);
            let screen = h.ctx.content_rect().expand(0.5);
            let fits = |rect: Option<Rect>, what: &str| {
                let rect = rect.unwrap_or_else(|| panic!("{at}: no {what}"));
                assert!(screen.contains_rect(rect), "{at}: {what} off the screen: {rect:?}");
            };
            let line = |h: &Harness<'static, State>, text: &str| {
                h.query_all_by(|n| (n.label().as_deref() == Some(text) || n.value().as_deref() == Some(text)) && n.bounding_box().is_some())
                    .next()
                    .map(|n| n.rect())
            };
            for cmd in ["cut_list", "cnc"] {
                app(&mut h).close_panel();
                settle(&mut h);
                MODULE.set(Status::Failed);
                app(&mut h).open_command(cmd);
                settle(&mut h);
                fits(line(&h, lang.t("officina.loadFailed")), "failure line");
                fits(find(&h, Role::Button, lang.t("parts.retry")), "Retry");
                MODULE.set(Status::Ready);
                settle(&mut h);
                // What is under the fold has to be whole once scrolled to.
                let scroll = |h: &mut Harness<'static, State>| {
                    h.event(Event::PointerMoved(screen.lerp_inside(egui::vec2(0.5, 0.45))));
                    let delta = egui::vec2(0.0, -300.0);
                    let unit = egui::MouseWheelUnit::Point;
                    h.event(Event::MouseWheel { unit, delta, phase: TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Default::default() });
                    h.run_steps(20);
                };
                if cmd == "cnc" {
                    scroll(&mut h);
                    fits(line(&h, lang.t("officina.needProfile")), "reason under Calculate");
                } else {
                    let index = app(&mut h).panel().unwrap().draft_keys.iter().position(|k| k == "tilt").expect("tilt");
                    app(&mut h).panel_mut().unwrap().draft[index] = "999".into();
                    settle(&mut h);
                    assert!(!app(&mut h).apply_panel(), "{at}: accepted");
                    settle(&mut h);
                    fits(line(&h, lang.t("shop.invalidFixture")), "refusal line");
                }
            }
        }
    }
}
