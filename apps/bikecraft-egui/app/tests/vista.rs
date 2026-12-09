//! P6 acceptance on the real frame and toolbar renderer.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::{Settings, ThemeMode};
use bikecraft_ui_kit::{icons, theme};
use egui::{vec2, Event, Modifiers, Pos2, Rect, Vec2};
use egui_kittest::{kittest::Queryable, Harness};

type State = Option<BikeCraftApp>;

fn harness(theme: ThemeMode, scale: f32, render: bool) -> Harness<'static, State> {
    let settings = Settings { lang: Lang::En, theme, ui_scale: scale, ..Settings::default() };
    let builder = Harness::builder().with_size(vec2(1440.0, 900.0)).with_pixels_per_point(1.0).with_max_steps(12);
    let builder = if render { builder.wgpu() } else { builder };
    builder.build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
            app.ui(ui);
        },
        None,
    )
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().unwrap()
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..4 {
        h.step();
    }
}

fn seed_history(a: &mut BikeCraftApp, edits: usize) {
    for i in 0..edits {
        let stack = a.reading_value("stack").unwrap() + 1.0;
        let doc = a.doc();
        let next = a.engine.set_reading(&doc.document, &doc.drawing.scene, "stack", stack).unwrap();
        a.commit(next, "dimension", &format!("Stack {stack:.1} ({})", i + 1));
    }
}

#[test]
fn the_bottom_tables_scroll_recall_steps_and_leave_the_view_put() {
    for theme in [ThemeMode::Light, ThemeMode::Dark] {
        for scale in [1.0, 1.5] {
            let mut h = harness(theme, scale, false);
            h.step();
            let a = app(&mut h);
            a.open_sample();
            seed_history(a, 16);
            settle(&mut h);
            let a = app(&mut h);
            let sheet = a.probe.sheet.unwrap();
            let view = a.doc().views[0].unwrap();
            let work = a.probe.canvas.unwrap();
            let open_label = a.lang().t("measures_open");
            h.get_by_label(open_label).click();
            settle(&mut h);
            let a = app(&mut h);
            assert!(a.settings.bottom_open);
            assert_eq!(a.probe.sheet, Some(sheet));
            assert_eq!(a.probe.canvas, Some(work));
            let closed_area = a.probe.view_bar.unwrap().bottom() + 8.0;
            assert!(work.bottom() - closed_area + 32.0 <= work.height() * 0.35 + 0.1);

            // Scroll the history well past the visible chips and activate the
            // opening revision using its row in the expanded history.
            let initial = bikecraft_egui::app::step_label(a.lang(), &a.doc().history.steps()[0]).0;
            h.event(Event::PointerMoved(Pos2::new(100.0, closed_area + 75.0)));
            h.step();
            h.event(Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -1800.0),
                modifiers: Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            });
            settle(&mut h);
            let matches: Vec<_> = h.query_all_by_label(&initial).collect();
            // The original revision has long since scrolled out of the collapsed strip.
            assert_eq!(matches.len(), 1);
            matches[0].click();
            settle(&mut h);
            assert_eq!(app(&mut h).doc().history.current(), 0);
            let after_recall = app(&mut h).doc().views[0].unwrap();
            assert_eq!((after_recall.center, after_recall.scale), (view.center, view.scale));
            let recalled_sheet = app(&mut h).probe.sheet;
            h.get_by_label("Close history and measurements").click();
            settle(&mut h);
            assert!(!app(&mut h).settings.bottom_open);
            assert_eq!(app(&mut h).probe.sheet, recalled_sheet);
        }
    }
}

fn open_rider(a: &mut BikeCraftApp) {
    let mut doc: serde_json::Value = serde_json::from_str(include_str!("../../../../examples/gravel-mass.json")).unwrap();
    doc["rider"] = serde_json::json!({});
    assert!(a.load(doc, None, "opened", true));
    assert_eq!(a.doc().drawing.scene["rider_drawing"]["status"], "ready");
}

#[test]
fn rider_visibility_changes_the_rendering_without_a_document_edit() {
    let mut h = harness(ThemeMode::Light, 1.0, true);
    h.step();
    open_rider(app(&mut h));
    settle(&mut h);
    let hidden = h.render().expect("rider hidden");
    let a = app(&mut h);
    let view = a.probe.sheet;
    let handles = a.probe.handles.len();
    let before = bikecraft_host::project::save(&a.doc().document);
    a.settings.flags.insert("show_rider".into(), true);
    settle(&mut h);
    let shown = h.render().expect("rider shown");
    let a = app(&mut h);
    assert!(a.probe.handles.len() > handles);
    assert!(hidden.pixels().zip(shown.pixels()).filter(|(a, b)| a != b).count() > 350);
    assert_eq!(a.probe.sheet, view);
    assert_eq!(bikecraft_host::project::save(&a.doc().document), before);
    assert_eq!(a.doc().history.steps().len(), 1);
    a.settings.flags.insert("show_rider".into(), false);
    settle(&mut h);
    assert_eq!(h.render().expect("rider hidden again"), hidden);
}

#[test]
fn vista_screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    let dir = std::path::Path::new(&dir);
    std::fs::create_dir_all(dir).unwrap();
    for (mode, dark, name) in [(ThemeMode::Light, false, "light"), (ThemeMode::Dark, true, "dark")] {
        let mut h = harness(mode, 1.0, true);
        h.step();
        let a = app(&mut h);
        a.open_sample();
        a.open_command("primary");
        settle(&mut h);
        h.render().unwrap().save(dir.join(format!("frame-{name}.png"))).unwrap();

        let a = app(&mut h);
        a.close_panel();
        a.tabs[0] = 2;
        settle(&mut h);
        h.render().unwrap().save(dir.join(format!("components-{name}.png"))).unwrap();

        open_rider(app(&mut h));
        let a = app(&mut h);
        a.settings.flags.insert("show_rider".into(), true);
        seed_history(a, 4);
        settle(&mut h);
        h.render().unwrap().save(dir.join(format!("rider-{name}.png"))).unwrap();
        let key = app(&mut h).lang().t("measures_open");
        h.get_by_label(key).click();
        settle(&mut h);
        h.render().unwrap().save(dir.join(format!("bottom-{name}.png"))).unwrap();

        let mut atlas = Harness::builder()
            .with_size(Vec2::new(1440.0, 900.0))
            .with_pixels_per_point(1.0)
            .with_context_setup(|ctx| theme::install_fonts(ctx, None))
            .wgpu()
            .build_ui(move |ui| {
                let t = if dark { theme::Tokens::dark() } else { theme::Tokens::light() };
                ui.painter().rect_filled(ui.max_rect(), 0.0, t.toolbar);
                let all = icons::NAMES.iter().filter(|n| n.starts_with("bc-"));
                for (i, icon) in all.enumerate() {
                    let x = 25.0 + (i % 7) as f32 * 201.0;
                    let y = 50.0 + (i / 7) as f32 * 104.0;
                    for (offset, size) in [(18.0, 16.0), (68.0, 20.0)] {
                        icons::paint(ui, Rect::from_center_size(Pos2::new(x + offset, y), vec2(size, size)), icon, t.icon);
                        ui.painter().text(
                            Pos2::new(x + offset, y + 23.0),
                            egui::Align2::CENTER_CENTER,
                            size,
                            theme::font(12.0),
                            t.text_dim,
                        );
                    }
                    ui.painter().text(
                        Pos2::new(x, y + 49.0),
                        egui::Align2::LEFT_CENTER,
                        &icon[3..],
                        egui::FontId::proportional(16.0),
                        t.text,
                    );
                }
            });
        atlas.step();
        atlas.render().unwrap().save(dir.join(format!("icons-{name}.png"))).unwrap();
    }
}

/// The engine keeps the rider layer: the paths of presentation's `draw_rider`
/// groups are tagged, so Show rider hides exactly them (not paths of the same colour).
#[test]
fn the_rider_outline_is_tagged_by_its_svg_group() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    h.step();
    let a = app(&mut h);
    let doc: serde_json::Value = serde_json::from_str(include_str!("../../../../examples/gravel-mass.json")).unwrap();
    assert!(a.load(doc, None, "opened", true));
    assert!(!a.doc().drawing.prims.iter().any(|p| p.rider), "no rider, no rider paths");
    open_rider(a);
    let prims = &a.doc().drawing.prims;
    let rider = prims.iter().filter(|p| p.rider).count();
    assert!(rider > 0 && rider < prims.len(), "{rider} rider paths of {}", prims.len());
}
