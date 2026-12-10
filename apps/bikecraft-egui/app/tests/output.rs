//! U4 step 0.2, the shared pieces the output packages build on: the point pick on
//! the Disegno sheet and the native-only commands. (SVG previews and photo decoding
//! are unit-tested in `preview.rs`.)

use bikecraft_egui::app::{BikeCraftApp, Pick, Screen};
use bikecraft_egui::commands::When;
use bikecraft_egui::settings::Settings;
use egui::{pos2, Event, Key, Modifiers, PointerButton, Pos2, Vec2};
use egui_kittest::Harness;

type State = Option<BikeCraftApp>;

fn harness(size: Vec2) -> Harness<'static, State> {
    Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings::default(), false));
            app.ui(ui);
        },
        None,
    )
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..4 {
        h.step();
    }
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn click(h: &mut Harness<'static, State>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.step();
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    settle(h);
}

/// Disegno with a project and a panel open (a pick belongs to a panel).
fn disegno() -> Harness<'static, State> {
    let mut h = harness(Vec2::new(1440.0, 900.0));
    h.step();
    let a = app(&mut h);
    a.open_sample();
    a.screen = Screen::Work;
    a.workspace = 1;
    a.open_command("primary");
    settle(&mut h);
    h
}

#[test]
fn a_click_on_the_sheet_answers_a_pick_with_a_point_or_a_datum() {
    let mut h = disegno();
    app(&mut h).request_pick("probe");
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.pick_request(), Some("probe"));
    let view = a.probe.sheet_view.expect("side view on the sheet");
    // The sheet's nested drawing (its viewBox grows with the standard readings).
    let page = bikecraft_egui::sheet::current_page(a).unwrap();
    let xml = usvg::roxmltree::Document::parse(&page.svg).unwrap();
    let nested = xml.root_element().children().find(|n| n.has_tag_name("svg")).unwrap();
    let vb: Vec<f32> = nested.attribute("viewBox").unwrap().split_whitespace().map(|n| n.parse().unwrap()).collect();
    let vb = [vb[0], vb[1], vb[2], vb[3]];
    let covered = a.probe.layout.unwrap().panels();
    let to_screen =
        |xy: [f32; 2]| pos2(view.left() + (xy[0] - vb[0]) / vb[2] * view.width(), view.top() + (xy[1] - vb[1]) / vb[3] * view.height());
    let nodes: Vec<(String, Pos2)> = a.doc().drawing.nodes.iter().map(|n| (n.id.clone(), to_screen(n.xy))).collect();
    // A point far from every node: drawing millimetres.
    let at = (0..40)
        .flat_map(|i| {
            (0..20)
                .map(move |j| pos2(view.left() + 4.0 + i as f32 * view.width() / 40.0, view.top() + 4.0 + j as f32 * view.height() / 20.0))
        })
        .find(|p| nodes.iter().all(|(_, n)| n.distance(*p) > 30.0) && !covered.iter().any(|r| r.expand(4.0).contains(*p)))
        .expect("an empty spot");
    click(&mut h, at);
    let a = app(&mut h);
    assert_eq!(a.pick_request(), None, "answered");
    let Some(Pick::Point([x, y])) = a.last_pick.clone() else { panic!("point expected, got {:?}", a.last_pick) };
    let want = [vb[0] + (at.x - view.left()) / view.width() * vb[2], vb[1] + (at.y - view.top()) / view.height() * vb[3]];
    assert!((x - want[0] as f64).abs() < 0.01 && (y - want[1] as f64).abs() < 0.01, "{x},{y} vs {want:?}");
    assert!(a.panel().is_some(), "the panel stays open");
    let view_before = a.doc().views[1];

    // Near one of Studio's datums (annotations.js pickView, model x and z): that
    // datum, which is what an annotation anchor takes.
    let datums: Vec<(String, Pos2)> = a.doc().drawing.scene["drawing"]["datums"]
        .as_object()
        .expect("datums")
        .iter()
        .map(|(id, xz)| (id.clone(), to_screen([xz[0].as_f64().unwrap() as f32, -xz[1].as_f64().unwrap() as f32])))
        .collect();
    let (id, at) = datums
        .iter()
        .find(|(id, p)| {
            view.contains(*p)
                && !covered.iter().any(|r| r.expand(12.0).contains(*p))
                && datums.iter().all(|(other, q)| other == id || q.distance(*p) > 24.0)
        })
        .cloned()
        .expect("a free datum");
    app(&mut h).request_pick("probe");
    settle(&mut h);
    click(&mut h, at + egui::vec2(3.0, -2.0));
    assert_eq!(app(&mut h).last_pick, Some(Pick::Datum(id)));
    assert_eq!(app(&mut h).doc().views[1], view_before, "picking never moves the sheet");

    // Without a pick request a click picks nothing.
    app(&mut h).last_pick = None;
    click(&mut h, at);
    assert_eq!(app(&mut h).last_pick, None);
}

#[test]
fn esc_cancels_a_pick_and_keeps_the_panel() {
    let mut h = disegno();
    app(&mut h).request_pick("probe");
    settle(&mut h);
    h.event(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.pick_request(), None);
    assert!(a.panel().is_some(), "Esc cancelled the pick, not the panel");
    // Closing the panel drops a pending pick too.
    a.request_pick("probe");
    a.close_panel();
    assert_eq!(a.pick_request(), None);
}

#[test]
fn native_only_commands_run_natively_with_a_project() {
    let mut h = harness(Vec2::new(1440.0, 900.0));
    h.step();
    assert!(!app(&mut h).enabled(When::Native), "no project open");
    app(&mut h).open_sample();
    settle(&mut h);
    assert!(app(&mut h).enabled(When::Native));
}
