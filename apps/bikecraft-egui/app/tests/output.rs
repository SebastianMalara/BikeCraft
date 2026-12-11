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
    // A point far from every node: model millimetres, z up.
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
    let Some(Pick::Point([x, z])) = a.last_pick.clone() else { panic!("point expected, got {:?}", a.last_pick) };
    let want = [vb[0] + (at.x - view.left()) / view.width() * vb[2], -(vb[1] + (at.y - view.top()) / view.height() * vb[3])];
    assert!((x - want[0] as f64).abs() < 0.01 && (z - want[1] as f64).abs() < 0.01, "{x},{z} vs {want:?}");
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
    // The drivetrain lab has its own switch (`forms::trasmissione::DRIVE_LAB`).
    assert!(bikecraft_egui::commands::COMMANDS.iter().filter(|c| !c.id.starts_with("open_") && c.id != "drive_lab").all(|c| c.shown()));
}

#[test]
fn opening_another_panel_cancels_a_pick() {
    let mut h = disegno();
    app(&mut h).request_pick("probe");
    settle(&mut h);
    assert_eq!(app(&mut h).pick_request(), Some("probe"));
    // Another panel opens: the pick is gone, and a click on the drawing goes nowhere.
    app(&mut h).open_command("paper");
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.pick_request(), None, "the pick belonged to the other panel");
    let paper = a.probe.sheet.expect("paper");
    click(&mut h, paper.center());
    assert_eq!(app(&mut h).last_pick, None);
    // Back to the first panel: the pick does not come back by itself.
    app(&mut h).open_command("primary");
    settle(&mut h);
    assert_eq!(app(&mut h).pick_request(), None);
}

#[test]
fn the_photo_picker_takes_clicks_in_the_shell() {
    use bikecraft_egui::forms::confronta;
    let mut h = disegno();
    let a = app(&mut h);
    a.open_command("vs_photo");
    let photo = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/photo-16x8.jpg")).unwrap();
    confronta::load_photo(a, "photo-16x8.jpg", &photo).unwrap();
    settle(&mut h);
    let label = app(&mut h).form().unwrap().field(confronta::PHOTO_PICKER_FIELD).expect("the photo picker").label.clone();
    let picker = h.get_by_role_and_label(egui::accesskit::Role::Image, &label).rect();
    click(&mut h, picker.center());
    let form = app(&mut h).form().unwrap();
    let value = |key: &str| form.field(key).unwrap().value.parse::<f64>().unwrap_or(f64::NAN);
    assert!(
        (value("ax") - 8.0).abs() < 0.6 && (value("ay") - 4.0).abs() < 0.6,
        "point A at the photo's centre: {} {}",
        value("ax"),
        value("ay")
    );
    assert_eq!(form.field("pick_point").unwrap().value, "B", "the next click sets B");
}
