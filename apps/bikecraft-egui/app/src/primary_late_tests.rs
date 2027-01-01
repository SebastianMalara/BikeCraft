//! Primary dimensions while its drawing is still loading, or failed to: the drawing's
//! place has its final height from the first frame, so no field moves when it arrives.
//! Every displayed frame is compared with the frames of a panel whose load never ends.

use crate::app::BikeCraftApp;
use crate::forms::componenti::deferred::{MODULE, RETRIES, Status, TEXTS};
use crate::i18n::Lang;
use crate::settings::Settings;
use egui::accesskit::Role;
use egui::{Id, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

type State = Option<BikeCraftApp>;

const FIELDS: [&str; 6] = ["reach", "stack", "head_angle", "seat_angle", "chainstay", "bb_drop"];
/// The five window sizes; 150 % is the app's own text size, which leaves two thirds of the points.
const SIZES: [(f32, f32); 5] = [(1440.0, 900.0), (1024.0, 768.0), (390.0, 844.0), (360.0, 740.0), (844.0, 390.0)];
const FRAMES: usize = 14;
/// The drawing's Hide and Show, whatever has loaded.
fn toggle_id() -> Id {
    Id::NULL.with("primary-diagram-toggle")
}

#[derive(Clone, Copy)]
struct Case {
    window: (f32, f32),
    scale: f32,
    lang: Lang,
    frame: bool,
    open: bool,
    special: bool,
}

impl Case {
    fn name(&self) -> String {
        let Case { window: (w, h), scale, lang, frame, open, special } = *self;
        format!("{w}x{h} at {scale}, {}, frame {frame}, open {open}, special {special}", lang.code())
    }
}

/// What arrives, and on which frame after the panel opens.
#[derive(Clone, Copy)]
enum Step {
    Module(Status),
    Texts(Status),
    Retry,
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().unwrap()
}

fn open(case: Case) -> Harness<'static, State> {
    let Case { window: (w, h_), scale, lang, frame, open, special } = case;
    let settings = Settings { lang, ui_scale: scale, ..Settings::default() };
    let mut h = Harness::builder().with_size(vec2(w, h_)).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui),
        None,
    );
    h.run_steps(2);
    if special {
        let configuration: serde_json::Value = serde_json::from_str(include_str!("../../../../examples/tandem-two-station-study.json")).unwrap();
        let a = app(&mut h);
        let marker = serde_json::json!({"family": "tandem", "variant": "diamond", "configuration": configuration});
        let document = a.engine.operation("project.special_frame.apply", marker).unwrap();
        assert!(a.load(document, None, "opened", true));
    } else {
        app(&mut h).new_from_starter("gravel");
    }
    h.run_steps(4);
    assert!((h.ctx.zoom_factor() - scale).abs() < 1e-3, "text size not applied");
    let screen = h.ctx.content_rect().size();
    assert!((screen - vec2(w / scale, h_ / scale)).length() < 1.0, "{screen:?}");
    app(&mut h).set_reference(frame);
    app(&mut h).settings.flags.insert("diagram_open".into(), open);
    app(&mut h).open_command("primary");
    h
}

fn fields(h: &Harness<'static, State>) -> Vec<Option<Rect>> {
    FIELDS.iter().map(|key| h.ctx.read_response(Id::NULL.with(("primary-field", *key))).map(|r| r.rect)).collect()
}

/// A button's place in points.
fn button(h: &Harness<'static, State>, label: &str) -> Option<Rect> {
    h.query_all_by(|n| n.data().role() == Role::Button && n.label().as_deref() == Some(label)).map(|n| n.rect()).next()
}

/// Scroll the control into view, as a person on a short window has to. Returns how far the
/// fields went up with it.
fn reveal(h: &mut Harness<'static, State>, label: &str) -> f32 {
    let before = fields(h)[0].map_or(0.0, |r| r.top());
    h.query_all_by(|n| n.data().role() == Role::Button && n.label().as_deref() == Some(label))
        .next()
        .unwrap_or_else(|| panic!("no button {label}"))
        .scroll_to_me();
    h.run_steps(6);
    before - fields(h)[0].map_or(0.0, |r| r.top())
}

/// A real pointer press and release on the button, each on its own frame; the fields on
/// every one of them.
fn press(h: &mut Harness<'static, State>, label: &str) -> Vec<Vec<Option<Rect>>> {
    let pos = button(h, label).unwrap_or_else(|| panic!("no button {label}")).center();
    h.event(egui::Event::PointerMoved(pos));
    h.step();
    let mut seen = vec![fields(h)];
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.step();
        seen.push(fields(h));
    }
    seen
}

fn click(h: &mut Harness<'static, State>, label: &str) {
    reveal(h, label);
    press(h, label);
    h.run_steps(8);
}

/// The fields as they would be without the scroll `by`.
fn unscrolled(mut fields: Vec<Option<Rect>>, by: f32) -> Vec<Option<Rect>> {
    for r in fields.iter_mut().flatten() {
        *r = r.translate(vec2(0.0, by));
    }
    fields
}

/// The fields on every displayed frame, from the panel's first one.
fn frames(case: Case, start: (Status, Status), steps: &[(usize, Step)]) -> Vec<Vec<Option<Rect>>> {
    MODULE.set(start.0);
    TEXTS.set(start.1);
    let mut h = open(case);
    let mut scrolled = 0.0;
    let mut pressed = Vec::new();
    let mut seen: Vec<_> = (0..FRAMES)
        .map(|frame| {
            for (_, step) in steps.iter().filter(|(at, _)| *at == frame) {
                match step {
                    Step::Module(s) => MODULE.set(*s),
                    Step::Texts(s) => TEXTS.set(*s),
                    Step::Retry => {
                        let retries = RETRIES.get();
                        let retry = case.lang.t("diagram.retry");
                        scrolled += reveal(&mut h, retry);
                        pressed.extend(press(&mut h, retry).into_iter().map(|f| unscrolled(f, scrolled)));
                        assert!(RETRIES.get() > retries, "{}: Retry asked for nothing", case.name());
                    }
                }
            }
            h.step();
            unscrolled(fields(&h), scrolled)
        })
        .collect();
    // The frames of the press itself: none of them may differ from the last.
    if let Some(moved) = pressed.iter().find(|f| Some(*f) != seen.last()) {
        seen[0] = moved.clone();
    }
    MODULE.set(Status::Ready);
    TEXTS.set(Status::Ready);
    seen
}

fn differs(moved: &mut Vec<String>, case: Case, what: &str, reference: &[Vec<Option<Rect>>], seen: &[Vec<Option<Rect>>]) {
    let top = |f: &Vec<Option<Rect>>| f[0].map(|r| r.top());
    if let Some(at) = (0..reference.len()).find(|&i| reference[i] != seen[i]) {
        moved.push(format!("{}: {what}: frame {at}: first field at {:?}, not {:?}", case.name(), top(&seen[at]), top(&reference[at])));
    }
}

const LOADING: (Status, Status) = (Status::Ready, Status::Loading);

#[test]
fn no_field_of_primary_moves_when_its_drawing_arrives_or_fails() {
    let mut moved = Vec::new();
    for (window, scale) in SIZES.iter().flat_map(|s| [(*s, 1.0), (*s, 1.5)]) {
        for lang in Lang::ALL {
            for (frame, open) in [(false, false), (true, false), (true, true)] {
                let case = Case { window, scale, lang, frame, open, special: false };
                let reference = frames(case, LOADING, &[]);
                assert!(reference.last().unwrap().iter().all(Option::is_some), "{}", case.name());
                let ready = frames(case, (Status::Ready, Status::Ready), &[]);
                differs(&mut moved, case, "there from the start", &reference, &ready);
                let arrives = frames(case, LOADING, &[(3, Step::Texts(Status::Ready))]);
                differs(&mut moved, case, "arrives", &reference, &arrives);
                let fails = frames(case, LOADING, &[(3, Step::Texts(Status::Failed)), (8, Step::Texts(Status::Ready))]);
                differs(&mut moved, case, "fails, then arrives", &reference, &fails);
            }
        }
    }
    assert!(moved.is_empty(), "{} cases:\n{}", moved.len(), moved.join("\n"));
}

#[test]
fn no_field_of_primary_moves_in_any_order_of_arrival_or_on_retry() {
    let mut moved = Vec::new();
    let both = (Status::Loading, Status::Loading);
    for (window, scale) in SIZES.iter().flat_map(|s| [(*s, 1.0), (*s, 1.5)]) {
        for special in [false, true] {
            let case = Case { window, scale, lang: Lang::De, frame: false, open: false, special };
            let reference = frames(case, both, &[]);
            for at in [0, 1, 6] {
                let module_first = [(at, Step::Module(Status::Ready)), (at + 3, Step::Texts(Status::Ready))];
                differs(&mut moved, case, "module first", &reference, &frames(case, both, &module_first));
                let texts_first = [(at, Step::Texts(Status::Ready)), (at + 3, Step::Module(Status::Ready))];
                differs(&mut moved, case, "texts first", &reference, &frames(case, both, &texts_first));
            }
            let retried = [
                (2, Step::Module(Status::Failed)),
                (6, Step::Retry),
                (7, Step::Module(Status::Loading)),
                (9, Step::Module(Status::Ready)),
                (11, Step::Texts(Status::Ready)),
            ];
            differs(&mut moved, case, "failed and retried", &reference, &frames(case, both, &retried));
        }
    }
    assert!(moved.is_empty(), "{} cases:\n{}", moved.len(), moved.join("\n"));
}

/// A failure that stays: note and Retry stand in the drawing's place, with no hole under them.
/// Retry, scrolled into view where it has to be, asks again and the drawing arrives.
#[test]
fn a_lasting_failure_keeps_its_place_and_retry_brings_the_drawing() {
    for (window, scale) in SIZES.iter().flat_map(|s| [(*s, 1.0), (*s, 1.5)]) {
        for lang in Lang::ALL {
            for open_strip in [false, true] {
                let case = Case { window, scale, lang, frame: false, open: open_strip, special: false };
                MODULE.set(Status::Ready);
                TEXTS.set(Status::Failed);
                let mut h = open(case);
                h.run_steps(8);
                let failed = fields(&h);
                let first = failed[0].unwrap().top();
                let retry = button(&h, lang.t("diagram.retry")).unwrap_or_else(|| panic!("{}: no Retry", case.name()));
                assert!(retry.bottom() <= first, "{}: Retry {retry:?} reaches the first field at {first}", case.name());
                h.run_steps(30);
                assert_eq!(fields(&h), failed, "{}: drifts", case.name());
                let scrolled = reveal(&mut h, lang.t("diagram.retry"));
                let retries = RETRIES.get();
                press(&mut h, lang.t("diagram.retry"));
                assert!(RETRIES.get() > retries, "{}: Retry asked for nothing", case.name());
                TEXTS.set(Status::Loading);
                h.run_steps(4);
                TEXTS.set(Status::Ready);
                h.run_steps(8);
                assert!(button(&h, lang.t("diagram.retry")).is_none(), "{}: no drawing", case.name());
                assert_eq!(unscrolled(fields(&h), scrolled), failed, "{}: arrived", case.name());
            }
        }
    }
    TEXTS.set(Status::Ready);
}

/// Hide while loading and after a failure, by mouse and by keyboard: the strip closes, the
/// focus is on its Show, and it stays closed when the panel is opened again.
#[test]
fn an_open_strip_closes_while_the_drawing_is_missing() {
    let mut strips = Vec::new();
    for (window, scale) in SIZES.iter().flat_map(|s| [(*s, 1.0), (*s, 1.5)]) {
        for status in [Status::Loading, Status::Failed] {
            for keyboard in [false, true] {
                let case = Case { window, scale, lang: Lang::De, frame: false, open: true, special: false };
                let (hide, show) = (case.lang.t("diagram.hide"), case.lang.t("diagram.show"));
                let at = format!("{}, {status:?}, keyboard {keyboard}", case.name());
                MODULE.set(Status::Ready);
                TEXTS.set(status);
                let mut h = open(case);
                h.run_steps(8);
                if button(&h, hide).is_none() {
                    continue;
                }
                strips.push((window, scale));
                if keyboard {
                    h.ctx.memory_mut(|m| m.request_focus(toggle_id()));
                    h.run_steps(2);
                    assert_eq!(h.ctx.memory(|m| m.focused()), Some(toggle_id()), "{at}: Hide takes no focus");
                    h.key_press(egui::Key::Enter);
                    h.run_steps(8);
                } else {
                    click(&mut h, hide);
                }
                assert!(button(&h, hide).is_none() && button(&h, show).is_some(), "{at}: not closed");
                if keyboard {
                    assert_eq!(h.ctx.memory(|m| m.focused()), Some(toggle_id()), "{at}: focus lost");
                }
                app(&mut h).close_panel();
                h.run_steps(4);
                app(&mut h).open_command("primary");
                h.run_steps(8);
                assert!(button(&h, show).is_some(), "{at}: open again");
                let closed = fields(&h);
                TEXTS.set(Status::Ready);
                h.run_steps(8);
                assert!(button(&h, show).is_some() && button(&h, hide).is_none(), "{at}: arrived open");
                assert_eq!(fields(&h), closed, "{at}: moved on arrival");
            }
        }
    }
    TEXTS.set(Status::Ready);
    for short in [((1024.0, 768.0), 1.5), ((360.0, 740.0), 1.5)] {
        assert!(strips.contains(&short), "{short:?} had no strip");
    }
}

/// A press that begins before the drawing arrives and ends after it still counts, and the
/// keyboard focus stays on the strip's control.
#[test]
fn hide_and_show_are_the_same_control_before_and_after_arrival() {
    for open_strip in [false, true] {
        let case = Case { window: (390.0, 844.0), scale: 1.0, lang: Lang::De, frame: false, open: open_strip, special: false };
        let label = case.lang.t(if open_strip { "diagram.hide" } else { "diagram.show" });
        MODULE.set(Status::Ready);
        TEXTS.set(Status::Loading);
        let mut h = open(case);
        h.run_steps(8);
        h.ctx.memory_mut(|m| m.request_focus(toggle_id()));
        h.run_steps(2);
        assert_eq!(h.ctx.memory(|m| m.focused()), Some(toggle_id()), "{}: no control", case.name());
        TEXTS.set(Status::Ready);
        h.run_steps(4);
        assert_eq!(h.ctx.memory(|m| m.focused()), Some(toggle_id()), "{}: focus lost on arrival", case.name());
        TEXTS.set(Status::Loading);
        h.run_steps(4);
        // The upper part of the control is where the loaded button will be too.
        let rect = button(&h, label).unwrap();
        let pos = egui::pos2(rect.center().x, rect.top() + 10.0);
        h.event(egui::Event::PointerMoved(pos));
        h.step();
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.step();
        TEXTS.set(Status::Ready);
        h.step();
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run_steps(8);
        assert_eq!(app(&mut h).settings.flags.get("diagram_open"), Some(&!open_strip), "{}: press lost", case.name());
    }
    TEXTS.set(Status::Ready);
}

/// A field focused while loading, in the frame's reference.
#[test]
fn a_focused_field_does_not_move_when_the_drawing_arrives() {
    let mut moved = Vec::new();
    for (window, scale) in SIZES.iter().flat_map(|s| [(*s, 1.0), (*s, 1.5)]) {
        let case = Case { window, scale, lang: Lang::De, frame: true, open: false, special: false };
        MODULE.set(Status::Ready);
        TEXTS.set(Status::Loading);
        let mut h = open(case);
        h.run_steps(4);
        h.ctx.memory_mut(|m| m.request_focus(Id::NULL.with(("primary-field", "reach"))));
        h.run_steps(6);
        let loading = fields(&h);
        TEXTS.set(Status::Ready);
        h.run_steps(8);
        if fields(&h) != loading {
            moved.push(format!("{}: {:?} -> {:?}", case.name(), loading[0], fields(&h)[0]));
        }
    }
    assert!(moved.is_empty(), "{}", moved.join("\n"));
}
