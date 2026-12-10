//! U4 step 0.2, the shared pieces the output packages build on: the point pick on
//! the Disegno sheet and the native-only commands. (SVG previews and photo decoding
//! are unit-tested in `preview.rs`.)

use bikecraft_egui::app::{BikeCraftApp, Pick, Screen};
use bikecraft_egui::commands::When;
use bikecraft_egui::settings::Settings;
use egui::{pos2, Event, Key, Modifiers, PointerButton, Pos2, Vec2};
use egui_kittest::{kittest::Queryable, Harness};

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
    let paper = a.probe.sheet.expect("paper on the canvas");
    let grid: Vec<Pos2> = (1..60)
        .flat_map(|i| {
            (1..40).map(move |j| pos2(paper.left() + paper.width() * i as f32 / 60.0, paper.top() + paper.height() * j as f32 / 40.0))
        })
        .collect();
    let pick = |a: &BikeCraftApp, p: Pos2, datum: bool| bikecraft_egui::sheet::pick_point(a, p, datum);
    // A point on the drawing away from every datum: model millimetres.
    let at = *grid.iter().find(|p| pick(a, **p, true).is_none() && pick(a, **p, false).is_some()).expect("a free spot on the drawing");
    let want = pick(a, at, false).unwrap();
    let view_before = a.doc().views[1];
    click(&mut h, at);
    let a = app(&mut h);
    assert_eq!(a.pick_request(), None, "answered");
    assert_eq!(a.last_pick, Some(Pick::Point([want["x_mm"].as_f64().unwrap(), want["z_mm"].as_f64().unwrap()])));
    assert!(a.panel().is_some(), "the panel stays open");
    assert_eq!(a.doc().views[1], view_before, "picking never moves the sheet");

    // Near a datum: that datum.
    let at = *grid.iter().find(|p| pick(a, **p, true).is_some()).expect("a datum on the sheet");
    let want = pick(a, at, true).unwrap();
    app(&mut h).request_pick("probe");
    settle(&mut h);
    click(&mut h, at);
    assert_eq!(app(&mut h).last_pick, Some(Pick::Datum(want["datum"].as_str().unwrap().to_string())));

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

#[test]
fn drawing_exports_show_the_file_they_make_as_a_preview() {
    use bikecraft_egui::forms::{esporta, Kind};
    let mut h = disegno();
    for cmd in ["export_svg", "export_dxf", "export_png", "export_pdf"] {
        app(&mut h).open_command(cmd);
        settle(&mut h);
        let a = app(&mut h);
        let form = a.form().expect("export form");
        let first = &form.fields[0];
        assert_eq!(first.key, "preview", "{cmd}");
        let Kind::Svg { svg, .. } = &first.kind else { panic!("{cmd}: no preview: {}", first.value) };
        assert_eq!(svg, &esporta::preview_svg(a).unwrap(), "{cmd}: the preview is not the exported drawing");
        assert!(h.query_by_role_and_label(egui::accesskit::Role::Image, &first.label).is_some(), "{cmd}: preview not drawn");
    }
    // Panels without a drawing file keep their form as it was.
    app(&mut h).open_command("export_bom");
    settle(&mut h);
    assert!(app(&mut h).form().unwrap().fields.iter().all(|f| f.key != "preview"));
}

#[test]
fn fit_view_zoom_and_the_body_eye_reach_the_3d_view() {
    use bikecraft_egui::{commands::Env, forms, io::Action};
    let mut h = harness(Vec2::new(1440.0, 900.0));
    h.step();
    let a = app(&mut h);
    a.open_sample();
    a.screen = Screen::Work;
    a.workspace = 2;
    settle(&mut h);
    // The sample (Albarda 3 M, sleeved chainstays) opens in 3D.
    let a = app(&mut h);
    assert!(a.doc().model.error.is_none(), "{:?}", a.doc().model.error);
    assert!(a.shows_3d());
    let fitted = a.doc().model.camera.expect("fitted camera").ppm;
    let ctx = h.ctx.clone();
    app(&mut h).run(Action::ZoomIn, &ctx);
    settle(&mut h);
    let zoomed = app(&mut h).doc().model.camera.unwrap().ppm;
    assert!((zoomed / fitted - 1.25).abs() < 1e-4, "⌘+ zooms the 3D camera: {fitted} → {zoomed}");
    app(&mut h).run(Action::FitView, &ctx);
    settle(&mut h);
    let refitted = app(&mut h).doc().model.camera.unwrap().ppm;
    assert!((refitted - fitted).abs() < 1e-3 * fitted, "⌘0 fits the 3D view again: {fitted} → {refitted}");

    // The Bodies rows carry an eye that hides the body without opening a panel.
    let a = app(&mut h);
    let groups = forms::output_tree_groups(a, Env::Model);
    let row = &groups.iter().find(|g| g.rows.iter().any(|r| r.eye.is_some())).expect("Bodies group").rows[0];
    let body = row.sel.iter().find(|(k, _)| k == "body").unwrap().1.clone();
    let hide = a.lang().t("tree_hide").to_owned();
    a.close_panel();
    settle(&mut h);
    h.query_all_by_label(&hide).next().expect("an eye on the Bodies rows").click();
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.doc().model.hidden.contains(&body), "the first body is hidden");
    assert!(a.panel().is_none(), "the eye opens no panel");
}

#[test]
fn the_exported_obj_reopens_in_the_3d_viewer() {
    use bikecraft_egui::{forms::genera, model3d::Model};
    let mut h = harness(Vec2::new(1440.0, 900.0));
    h.step();
    let a = app(&mut h);
    a.open_sample();
    a.screen = Screen::Work;
    a.workspace = 2;
    a.open_command("export_mesh");
    settle(&mut h);
    let a = app(&mut h);
    let shown = a.doc().model.model.clone().expect("the sample's mesh");
    let file = genera::encode(a, genera::DOWNLOAD_OBJ).unwrap();
    let reopened = Model::parse_obj(std::str::from_utf8(&file.bytes).unwrap()).expect("the viewer reads the OBJ");
    let ids = |m: &Model| m.bodies.iter().map(|b| (b.id.clone(), b.count)).collect::<Vec<_>>();
    assert_eq!(ids(&reopened), ids(&shown), "same bodies and triangles");
    for (r, s) in reopened.first.iter().chain(&reopened.last).zip(shown.first.iter().chain(&shown.last)) {
        assert!((r - s).abs() < 0.01, "same box within the OBJ's precision: {r} vs {s}");
    }
}

#[test]
fn open_in_is_offered_only_for_an_installed_program() {
    use bikecraft_egui::commands::{find, search, Hit};
    use bikecraft_egui::forms::genera::Program;
    use bikecraft_egui::i18n::Lang;
    for (id, program) in [("open_solidcraft", Program::SolidCraft), ("open_freecad", Program::FreeCad)] {
        let shown = find(id).unwrap().shown();
        assert_eq!(shown, program.locate().is_some(), "{id}");
        let found = search(program.name(), Lang::En, 20).iter().any(|h| matches!(h, Hit::Command(c) if c.id == id));
        assert_eq!(found, shown, "{id}: the search offers it only when installed");
    }
    assert!(bikecraft_egui::commands::COMMANDS.iter().filter(|c| !c.id.starts_with("open_")).all(|c| c.shown()));
}
