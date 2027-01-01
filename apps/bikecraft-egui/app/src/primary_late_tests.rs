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
/// Below this height in points (text at 150 % on a short window) the panel's body shows no
/// more than its first rows: Retry and Hide need a scroll there before they can be clicked.
const SHORT: f32 = 520.0;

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

/// A real pointer press and release on the button, each on its own frame.
fn press(h: &mut Harness<'static, State>, label: &str) {
    let pos = button(h, label).unwrap_or_else(|| panic!("no button {label}")).center();
    h.event(egui::Event::PointerMoved(pos));
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.step();
    }
}

fn click(h: &mut Harness<'static, State>, label: &str) {
    press(h, label);
    h.run_steps(8);
}

/// The fields on every displayed frame, from the panel's first one.
fn frames(case: Case, start: (Status, Status), steps: &[(usize, Step)]) -> Vec<Vec<Option<Rect>>> {
    MODULE.set(start.0);
    TEXTS.set(start.1);
    let mut h = open(case);
    let seen = (0..FRAMES)
        .map(|frame| {
            for (_, step) in steps.iter().filter(|(at, _)| *at == frame) {
                match step {
                    Step::Module(s) => MODULE.set(*s),
                    Step::Texts(s) => TEXTS.set(*s),
                    Step::Retry => {
                        let retries = RETRIES.get();
                        press(&mut h, case.lang.t("diagram.retry"));
                        let short = h.ctx.content_rect().height() < SHORT;
                        assert!(short || RETRIES.get() > retries, "{}: Retry not clicked", case.name());
                    }
                }
            }
            h.step();
            fields(&h)
        })
        .collect();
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

/// A failure that stays: note and Retry stand in the drawing's place, with no hole under them,
/// and an open strip can still be closed, moving the fields only then.
#[test]
fn a_lasting_failure_keeps_its_place_and_an_open_strip_still_folds() {
    let mut strips = 0;
    for (window, scale) in SIZES.iter().flat_map(|s| [(*s, 1.0), (*s, 1.5)]) {
        for lang in Lang::ALL {
            let case = Case { window, scale, lang, frame: false, open: false, special: false };
            // A card on which the loaded drawing is a closed strip.
            MODULE.set(Status::Ready);
            TEXTS.set(Status::Ready);
            let mut h = open(case);
            h.run_steps(8);
            let strip = button(&h, lang.t("diagram.show")).is_some();
            TEXTS.set(Status::Failed);
            let mut h = open(case);
            h.run_steps(8);
            let closed = fields(&h);
            let first = closed[0].unwrap().top();
            let retry = button(&h, lang.t("diagram.retry")).unwrap_or_else(|| panic!("{}: no Retry", case.name()));
            assert!(retry.bottom() <= first, "{}: Retry {retry:?} reaches the first field at {first}", case.name());
            h.run_steps(30);
            assert_eq!(fields(&h), closed, "{}: drifts", case.name());
            if !strip {
                continue;
            }
            assert!(first - retry.bottom() < 45.0, "{}: {} empty under Retry", case.name(), first - retry.bottom());
            if h.ctx.content_rect().height() < SHORT {
                continue;
            }
            strips += 1;
            let mut h = open(Case { open: true, ..case });
            h.run_steps(8);
            let opened = fields(&h)[0].unwrap().top();
            assert!(opened > first, "{}: not open", case.name());
            assert!(button(&h, lang.t("diagram.retry")).unwrap().bottom() <= opened, "{}", case.name());
            click(&mut h, lang.t("diagram.hide"));
            assert_eq!(fields(&h), closed, "{}: closed", case.name());
        }
    }
    TEXTS.set(Status::Ready);
    assert!(strips > 12, "only {strips} cards had the strip");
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
