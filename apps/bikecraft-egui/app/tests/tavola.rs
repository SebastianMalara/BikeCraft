//! Sheet rendering, tab state, validation and §3.7 on the real Disegno workspace.

use std::path::PathBuf;
use std::sync::Arc;

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::forms::tavola;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::io::Action;
use bikecraft_egui::settings::{Settings, ThemeMode};
use bikecraft_egui::sheet::{self, Options, PaperTransform, View, MAX_PAGES, VIEWS};
use egui::{pos2, vec2, Rect};
use egui_kittest::Harness;
use serde_json::{json, Value};

type State = Option<BikeCraftApp>;
const SIZES: [(f32, f32); 6] = [(1280., 800.), (1440., 900.), (1650., 962.), (1920., 1080.), (1024., 768.), (1366., 1024.)];

fn harness((w, h): (f32, f32), theme: ThemeMode, scale: f32, render: bool) -> Harness<'static, State> {
    let settings = Settings { lang: Lang::En, theme, ui_scale: scale, ..Settings::default() };
    let builder = Harness::builder().with_size(vec2(w, h)).with_pixels_per_point(1.0).with_max_steps(12);
    let builder = if render { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
            app.ui(ui);
        },
        None,
    );
    app(&mut h).open_sample();
    app(&mut h).workspace = 1;
    settle(&mut h);
    h
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().unwrap()
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..4 {
        h.step();
    }
}

fn examples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples")
}

fn example(name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(examples().join(name)).unwrap()).unwrap()
}

fn edit(a: &mut BikeCraftApp, key: &str, value: &str) {
    let form = a.form().unwrap();
    let index = form.fields.iter().position(|field| field.key == key).unwrap();
    a.panel_mut().unwrap().draft[index] = value.into();
}

fn fit(h: &mut Harness<'static, State>) {
    let ctx = h.ctx.clone();
    app(h).run(Action::FitView, &ctx);
    settle(h);
}

/// #221: on a frame-only project the cockpit plan names the front-end parts it
/// draws and opens their panels.
#[test]
fn cockpit_plan_names_the_front_end_it_needs_and_opens_its_panels() {
    use egui_kittest::kittest::Queryable;
    let mut h = harness((1440., 900.), ThemeMode::Light, 1.0, false);
    assert!(app(&mut h).load(example("albarda-m.json"), None, "example", true));
    app(&mut h).workspace = 1;
    app(&mut h).doc_mut().sheet.view = View::Cockpit;
    settle(&mut h);
    let needs = app(&mut h).lang().t("tavola.cockpitNeeds");
    assert!(h.query_by_label(needs).is_some(), "the specific message");
    for part in ["Fork", "Stem", "Handlebar"] {
        assert!(h.query_by_role_and_label(egui::Role::Button, part).is_some(), "{part}");
    }
    h.get_by_role_and_label(egui::Role::Button, "Stem").click();
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.panel().map(|p| p.cmd), Some("stem"));
    assert_eq!(a.workspace, 0);
}

#[test]
fn sheet_checkbox_changes_the_visible_assembly() {
    use egui_kittest::kittest::Queryable;

    let mut h = harness((1650., 962.), ThemeMode::Light, 1.0, false);
    assert!(sheet::current_page(app(&mut h)).unwrap().svg.contains("data-wheel="));
    h.get_by_label("Components").click();
    settle(&mut h);
    assert!(!Options::for_app(app(&mut h)).show_components);
    assert!(!sheet::current_page(app(&mut h)).unwrap().svg.contains("data-wheel="));
    h.get_by_label("Components").click();
    settle(&mut h);
    assert!(sheet::current_page(app(&mut h)).unwrap().svg.contains("data-wheel="));
}

#[test]
fn studio_sheet_payload_and_svg_match() {
    let mut h = harness((1440., 900.), ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    let mut successes = 0;
    let mut refusals = 0;
    for file in ["albarda-m.json", "gravel-drivetrain.json", "albarda-custom-assembly.json"] {
        let doc = example(file);
        for paper in ["a4", "a3", "letter"] {
            for orientation in ["landscape", "portrait"] {
                for scale in [5, 10] {
                    let settings = json!({
                        "paper": paper, "orientation": orientation, "scale": scale,
                        "units": "in", "title": "Workshop <1>", "subtitle": "Revision A",
                        "grid": true, "font": "mono", "language": "en"
                    });
                    for view in [View::Side, View::Chainstay] {
                        // Independent copy of the Studio render callback and the
                        // core-worker studio.sheet dispatch.
                        let studio = json!({
                            "document": doc, "settings": settings, "centerlines": true,
                            "ui_language": "en", "view": view.id()
                        });
                        let options = Options {
                            paper: paper.into(),
                            orientation: orientation.into(),
                            scale: Some(scale),
                            units: "in".into(),
                            title: "Workshop <1>".into(),
                            subtitle: "Revision A".into(),
                            grid: true,
                            font: "mono".into(),
                            language: "en".into(),
                            ..Options::default()
                        };
                        assert_eq!(sheet::payload(&doc, &options, view, Lang::En, true), studio);
                        let actual = sheet::render_project(&a.engine, &doc, &options, view, Lang::En, true, file.into());
                        match bikecraft_presentation::sheet::from_payload(&studio, a.engine.resources()) {
                            Ok(expected) => {
                                let actual = actual.unwrap_or_else(|error| panic!("{file} {paper} {orientation} {scale}: {error}"));
                                assert_eq!(actual.svg, expected["svg"].as_str().unwrap());
                                assert_eq!(actual.metadata, expected["sheet"]);
                                successes += 1;
                            }
                            Err(error) => {
                                assert_eq!(actual.unwrap_err(), error.message);
                                refusals += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(successes >= 36, "Only {successes} sheets fit.");
    assert!(refusals > 0);
}

#[test]
fn four_views_on_all_openable_examples() {
    let mut h = harness((1440., 900.), ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    let mut seen = [0; 4];
    let mut unavailable = 0;
    for entry in std::fs::read_dir(examples()).unwrap().filter_map(Result::ok) {
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let doc = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        if !a.load(doc, None, "opened", true) {
            continue;
        }
        for (index, view) in VIEWS.into_iter().enumerate() {
            sheet::select_view(a, view);
            let actual = sheet::current_page(a);
            let doc = &a.doc().document;
            if bikecraft_presentation::preview_switchable(doc, view.id(), a.engine.resources()).is_ok() {
                let page = actual.unwrap_or_else(|err| panic!("{} {}: {err}", path.display(), view.id()));
                assert_eq!(page.metadata["view"], view.id());
                assert!(page.svg.contains("<svg"));
                seen[index] += 1;
            } else {
                let expected = match view {
                    View::Cockpit => Lang::En.t("tavola.cockpitNeeds").to_owned(),
                    _ => format!("{} is unavailable for this project.", view.label(Lang::En)),
                };
                assert_eq!(actual.unwrap_err(), expected);
                unavailable += 1;
            }
        }
        a.close_doc(a.active);
    }
    assert!(seen[0] >= 20 && seen.into_iter().all(|count| count > 0), "{seen:?}");
    assert!(unavailable > 0);
}

#[test]
fn edits_change_the_sheet_without_moving_the_camera_or_touching_history() {
    let mut h = harness((1440., 900.), ThemeMode::Dark, 1.0, false);
    let a = app(&mut h);
    let before = a.doc().views[1];
    let byte_copy = bikecraft_host::project::save(&a.doc().document);
    let steps = a.doc().history.steps().len();
    let page = sheet::current_page(a).unwrap();
    assert!(Arc::ptr_eq(&page, &sheet::current_page(a).unwrap()));

    a.open_command("paper");
    edit(a, "paper", "a3");
    edit(a, "scale", "10");
    assert!(a.apply_panel());
    assert_eq!(sheet::current_page(a).unwrap().page_mm, [420., 297.]);
    let valid = sheet::current_page(a).unwrap();
    edit(a, "scale", "1");
    assert!(!a.apply_panel());
    assert!(a.panel().unwrap().error.as_deref().unwrap().contains("The drawing needs"));
    assert!(Arc::ptr_eq(&valid, &sheet::current_page(a).unwrap()));
    for invalid in ["0", "10.5", "201"] {
        edit(a, "scale", invalid);
        assert!(!a.apply_panel());
        assert_eq!(a.panel().unwrap().error.as_deref(), Some(a.lang().t("sheet.invalidScale")));
    }
    edit(a, "scale", "200");
    assert!(a.apply_panel());
    assert_eq!(sheet::current_page(a).unwrap().metadata["scale"], 200);
    a.close_panel();

    a.open_command("title_block");
    edit(a, "title", &"X".repeat(73));
    assert!(!a.apply_panel());
    assert!(a.panel().unwrap().error.as_deref().unwrap().contains("72 characters"));
    assert!(Options::for_app(a).title.is_empty());
    edit(a, "title", "Revision <A>");
    assert!(a.apply_panel());
    assert!(sheet::current_page(a).unwrap().svg.contains("Revision &lt;A&gt;"));
    a.close_panel();

    let ctx = h.ctx.clone();
    app(&mut h).run_command("view_chainstay", &ctx);
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.doc().sheet.view, View::Chainstay);
    assert_eq!(a.doc().views[1], before);
    assert_eq!(a.doc().history.steps().len(), steps);
    assert_eq!(bikecraft_host::project::save(&a.doc().document), byte_copy);
}

#[test]
fn batch_keeps_imports_per_tab_and_encodes_three_pdf_pages() {
    let mut h = harness((1440., 900.), ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    let before = bikecraft_host::project::save(&a.doc().document);
    let steps = a.doc().history.steps().len();
    let import =
        |a: &mut BikeCraftApp, name: &str| tavola::import(a, name.into(), &std::fs::read(examples().join(name)).unwrap(), View::Chainstay);
    import(a, "gravel-drivetrain.json").unwrap();
    import(a, "albarda-m.json").unwrap();
    assert!(tavola::import(a, "broken.json".into(), b"{!", View::Side).unwrap_err().contains("unreadable"));
    a.open_sample();
    assert_eq!(sheet::batch_pages(a).unwrap().len(), 1);
    a.switch_to(0);
    let pages = sheet::batch_pages(a).unwrap();
    assert_eq!(pages.len(), 3);
    assert_eq!(pages[1].label, "gravel-drivetrain.json");
    assert_eq!(pages[2].label, "albarda-m.json");
    let pdf = bikecraft_egui::sheet_pdf::encode(&pages.iter().map(|page| page.pdf()).collect::<Vec<_>>()).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(pdf.windows(b"/Count 3".len()).any(|needle| needle == b"/Count 3"));

    a.open_command("multi_sheet");
    a.form_select("page", "1".into());
    a.form_action("move_up");
    assert_eq!(a.doc().sheet.imported()[0].label, "albarda-m.json");
    a.form_action("remove");
    assert_eq!(a.doc().sheet.imported().len(), 1);
    let page = (*pages[1]).clone();
    for _ in 2..MAX_PAGES {
        assert!(a.doc_mut().sheet.push_import(page.clone()));
    }
    assert!(!a.doc_mut().sheet.push_import(page));
    assert_eq!(sheet::batch_pages(a).unwrap().len(), MAX_PAGES);
    assert_eq!(a.doc().history.steps().len(), steps);
    assert_eq!(bikecraft_host::project::save(&a.doc().document), before);
}

#[test]
fn fits_paper_at_all_six_sizes_and_both_scales_and_themes() {
    for size in SIZES {
        for scale in [1.0, 1.5] {
            for theme in [ThemeMode::Light, ThemeMode::Dark] {
                let mut h = harness(size, theme, scale, false);
                for cmd in ["paper", "title_block", "multi_sheet"] {
                    app(&mut h).open_command(cmd);
                    fit(&mut h);
                    let a = app(&mut h);
                    let canvas = a.probe.canvas.unwrap();
                    let window = Rect::from_min_size(egui::Pos2::ZERO, a.probe.screen_size);
                    let layout = a.probe.layout.unwrap();
                    let paper = a.probe.sheet.unwrap();
                    assert_eq!(canvas.width(), window.width());
                    assert!(layout.free_share() >= 0.55 - 1e-4);
                    assert!(canvas.expand(0.01).contains_rect(paper));
                    assert!((paper.width() / paper.height() - 297. / 210.).abs() < 1e-4);
                    for panel in layout.panels() {
                        assert!(window.contains_rect(panel));
                        assert!(!panel.intersects(paper));
                    }
                    if cmd == "multi_sheet" {
                        assert!(window.contains_rect(a.probe.window.unwrap()));
                    }
                    let fixed = a.doc().views[1];
                    a.close_panel();
                    settle(&mut h);
                    assert_eq!(app(&mut h).doc().views[1], fixed);
                }
            }
        }
    }
}

#[test]
fn picks_a_fixed_point_or_datum_on_the_paper() {
    let mut h = harness((1440., 900.), ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    let page = sheet::current_page(a).unwrap();
    let doc = usvg::roxmltree::Document::parse(&page.svg).unwrap();
    let drawing = doc.root_element().children().find(|n| n.has_tag_name("svg")).unwrap();
    let number = |name| drawing.attribute(name).unwrap().parse::<f32>().unwrap();
    let vb: Vec<f32> = drawing.attribute("viewBox").unwrap().split_whitespace().map(|n| n.parse().unwrap()).collect();
    let mm = page.metadata["scale"].as_f64().unwrap() as f32;
    let transform = PaperTransform { rect: a.probe.sheet.unwrap(), page_mm: page.page_mm };
    let at = |x: f32, z: f32| transform.to_screen([number("x") + (x - vb[0]) / mm, number("y") + (-z - vb[1]) / mm]);
    let datum = &a.doc().drawing.scene["drawing"]["datums"]["bb"];
    let x = datum[0].as_f64().unwrap() as f32;
    let z = datum[1].as_f64().unwrap() as f32;
    assert_eq!(sheet::pick_point(a, at(x, z), true), Some(json!({"kind":"datum", "datum":"bb"})));
    let fixed = sheet::pick_point(a, at(x + 27., z - 11.), false).unwrap();
    assert!((fixed["x_mm"].as_f64().unwrap() - f64::from(x + 27.)).abs() <= 0.005);
    assert!((fixed["z_mm"].as_f64().unwrap() - f64::from(z - 11.)).abs() <= 0.005);
    assert_eq!(sheet::pick_point(a, pos2(2., 2.), false), None);
}

#[test]
fn screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (theme, name) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        let mut h = harness((1440., 900.), theme, 1.0, true);
        let ctx = h.ctx.clone();
        let a = app(&mut h);
        let assembly = example("gravel-drivetrain.json");
        assert!(a.load(assembly, None, "opened", true));
        a.workspace = 1;
        a.open_command("paper");
        edit(a, "paper", "a3");
        edit(a, "scale", "10");
        assert!(a.apply_panel());
        fit(&mut h);
        h.render().unwrap().save(dir.join(format!("paper-{name}.png"))).unwrap();
        for (width, height) in SIZES {
            if (width, height) == (1440., 900.) {
                continue;
            }
            h.set_size(vec2(width, height));
            fit(&mut h);
            h.render().unwrap().save(dir.join(format!("paper-{width}x{height}-{name}.png"))).unwrap();
            if (width, height) == (1920., 1080.) {
                let a = app(&mut h);
                let before = a.doc().views[1];
                let mut prefs = a.prefs();
                prefs.tree_width = bikecraft_ui_kit::panels::TREE.max;
                prefs.params_width = bikecraft_ui_kit::panels::PARAMS.max;
                a.set_prefs(prefs);
                settle(&mut h);
                assert_eq!(app(&mut h).doc().views[1], before);
                h.render().unwrap().save(dir.join(format!("paper-wide-panels-{name}.png"))).unwrap();
            }
        }
        h.set_size(vec2(1440., 900.));
        app(&mut h).open_command("title_block");
        edit(app(&mut h), "title", "Gravel · Workshop drawing");
        assert!(app(&mut h).apply_panel());
        fit(&mut h);
        h.render().unwrap().save(dir.join(format!("title-block-{name}.png"))).unwrap();

        app(&mut h).open_command("multi_sheet");
        tavola::import(app(&mut h), "Albarda".into(), &std::fs::read(examples().join("albarda-m.json")).unwrap(), View::Side).unwrap();
        tavola::import(app(&mut h), "Gravel".into(), &std::fs::read(examples().join("gravel-drivetrain.json")).unwrap(), View::Chainstay)
            .unwrap();
        settle(&mut h);
        h.render().unwrap().save(dir.join(format!("collection-{name}.png"))).unwrap();

        for view in VIEWS {
            app(&mut h).run_command(view.command(), &ctx);
            fit(&mut h);
            h.render().unwrap().save(dir.join(format!("{}-{name}.png", view.id()))).unwrap();
        }
    }
}

#[test]
fn separate_window_registers_a_deferred_native_viewport() {
    let ctx = egui::Context::default();
    ctx.set_embed_viewports(false);
    let mut app = BikeCraftApp::new(&ctx, Settings::default(), false);
    app.open_sample();
    app.run_command("separate_window", &ctx);
    let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1650., 962.))), ..Default::default() };
    let mut frame = ctx.run_ui(input(), |ui| app.ui(ui));
    frame.textures_delta.clear();
    let (&id, window) = frame.viewport_output.iter().find(|(id, _)| **id != egui::ViewportId::ROOT).unwrap();
    assert!(matches!(window.class, egui::ViewportClass::Deferred));
    let child_input = || {
        let mut input = input();
        input.viewport_id = id;
        input.viewports.insert(id, egui::ViewportInfo::default());
        input
    };
    let callback = window.viewport_ui_cb.as_ref().unwrap();
    let mut initial_child = ctx.run_ui(child_input(), |ui| callback(ui));
    let rendered = !initial_child.textures_delta.set.is_empty();
    initial_child.textures_delta.clear();
    assert!(rendered);
    let original = sheet::current_page(&app).unwrap();
    app.settings.flags.insert(sheet::COMPONENTS_FLAG.into(), false);
    assert!(!sheet::current_page(&app).unwrap().svg.contains("data-wheel="));
    let mut updated = ctx.run_ui(input(), |ui| app.ui(ui));
    updated.textures_delta.clear();
    let callback = updated.viewport_output[&id].viewport_ui_cb.as_ref().unwrap();
    let mut updated_child = ctx.run_ui(child_input(), |ui| callback(ui));
    let rendered = !updated_child.textures_delta.set.is_empty();
    updated_child.textures_delta.clear();
    assert!(rendered);
    assert!(!Arc::ptr_eq(&original, &sheet::current_page(&app).unwrap()));
    app.close_doc(app.active);
    let mut closed = ctx.run_ui(input(), |ui| app.ui(ui));
    closed.textures_delta.clear();
    assert!(!closed.viewport_output.contains_key(&id));
}
