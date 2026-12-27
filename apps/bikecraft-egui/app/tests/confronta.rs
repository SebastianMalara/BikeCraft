//! Disegno › Confronta (U4 P2): the comparison against a history step, a project
//! file and a photo, with Studio's `studio.compare`, `studio.calibrate_photo`,
//! `studio.morph` and `studio.gif` results; nothing changes the document.

use bikecraft_egui::{
    app::BikeCraftApp,
    forms::{confronta, Kind},
    i18n::Lang,
    settings::{Settings, ThemeMode},
    sheet_pdf,
};
use bikecraft_presentation::{comparison, morph};
use egui::vec2;
use egui_kittest::Harness;
use serde_json::{json, Value};

type State = Option<BikeCraftApp>;

fn harness() -> Harness<'static, State> {
    let settings = Settings { lang: Lang::En, theme: ThemeMode::Light, ..Settings::default() };
    let mut h = Harness::builder().with_size(vec2(1440., 900.)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui),
        None,
    );
    let a = app(&mut h);
    a.open_sample();
    a.workspace = 1;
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

fn pretty(value: &Value) -> String {
    bikecraft_host::json::pretty(value)
}

fn edit(app: &mut BikeCraftApp, field: &str, value: &str) {
    let index = app.form().unwrap().fields.iter().position(|f| f.key == field).unwrap_or_else(|| panic!("no field {field}"));
    app.panel_mut().unwrap().draft[index] = value.into();
}

/// A second history step: a longer stack, as an edit in the primary panel would.
fn edit_stack(app: &mut BikeCraftApp) {
    let d = app.doc();
    let next = app.engine.set_reading(&d.document, &d.drawing.scene, "stack", app.reading_value("stack").unwrap() + 12.0).unwrap();
    app.commit(next, "dimension", "STK");
}

/// Two history steps of the sample: the deltas, the CSV and the SVG come from
/// `comparison::from_payload` with Studio's payload, and the GIF has
/// `studio.gif`'s bytes. No step is added and the document is untouched.
#[test]
fn a_fraction_of_a_gif_frame_is_refused_and_not_truncated() {
    let mut h = harness();
    let a = app(&mut h);
    edit_stack(a);
    let before = (pretty(&a.doc().document), a.doc().history.steps().len());
    a.open_command("vs_revision");
    a.form_action("use_history");
    settle(&mut h);
    let a = app(&mut h);
    edit(a, "frames", "3.5");
    a.form_action("gif");
    let said = a.panel().and_then(|p| p.error.clone()).expect("refused");
    assert!(said.contains(Lang::En.t("diagram.refusal.whole")) && said.contains('2') && said.contains("48"), "{said}");
    assert!(confronta::file(a, "gif").is_err(), "no file from a fraction");
    assert_eq!((pretty(&a.doc().document), a.doc().history.steps().len()), before);
}

/// What a GIF box holds is read as typed: an empty one keeps its default, and
/// anything else that is not a whole number in range is refused on that box.
#[test]
fn a_gif_box_is_read_as_typed_or_refused_on_itself() {
    let mut h = harness();
    let a = app(&mut h);
    edit_stack(a);
    a.open_command("vs_revision");
    a.form_action("use_history");
    settle(&mut h);
    let mut wrong = Vec::new();
    for (key, typed, low, high) in [
        ("frames", "abc", "2", "48"),
        ("frames", "3.5", "2", "48"),
        ("width", "abc", "160", "1200"),
        ("width", "200.5", "160", "1200"),
        ("delay", "1.5", "20", "5000"),
        ("delay", "abc", "20", "5000"),
        ("width", "12.0.0", "160", "1200"),
    ] {
        let a = app(&mut h);
        a.close_panel();
        a.open_command("vs_revision");
        edit(a, key, typed);
        a.form_action("gif");
        settle(&mut h);
        let a = app(&mut h);
        let panel = a.panel().unwrap();
        let said = panel.error.clone().unwrap_or_default();
        let marked = panel.error_field.map(|i| panel.draft_keys[i].clone());
        // The delay's sentence names its step; the others say whole numbers.
        let whole = if key == "delay" { "10 ms" } else { Lang::En.t("diagram.refusal.whole") };
        if !(said.contains(whole) && said.contains(low) && said.contains(high) && marked.as_deref() == Some(key)) {
            wrong.push(format!("{key}={typed}: {said:?} on {marked:?}"));
        }
        if confronta::file(a, "gif").is_ok() {
            wrong.push(format!("{key}={typed}: a file"));
        }
    }
    let a = app(&mut h);
    a.close_panel();
    a.open_command("vs_revision");
    for key in ["frames", "width", "delay"] {
        edit(a, key, " ");
    }
    assert_eq!(confronta::morph_payload(a).unwrap()["frame_count"], 12);
    let settings = confronta::gif_settings(a).unwrap();
    assert_eq!((&settings["width_px"], &settings["delay_ms"]), (&json!(800), &json!(120)));
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}

#[test]
fn history_comparison_matches_studio_compare_and_gif() {
    let mut h = harness();
    let a = app(&mut h);
    edit_stack(a);
    let before = (pretty(&a.doc().document), a.doc().history.steps().len());
    a.open_command("vs_revision");
    let form = a.form().unwrap();
    let Kind::Choice(options) = &form.field("history").unwrap().kind else { panic!("history choice") };
    assert_eq!(options.len(), 1, "one earlier state");
    a.form_action("use_history");
    let reference = a.doc().history.steps()[0].document.clone();
    // drawing-comparison.js refresh(): {current, reference, anchor, language}.
    let studio = comparison::from_payload(
        &json!({"current": a.doc().document, "reference": reference, "anchor": "bb", "language": "en"}),
        a.engine.resources(),
    )
    .unwrap();
    let ours = confronta::current(a).unwrap();
    assert_eq!(ours["deltas"], studio["deltas"]);
    assert_eq!(ours["csv"], studio["csv"]);
    let stack = studio["deltas"].as_array().unwrap().iter().find(|row| row["id"] == "stack").unwrap();
    assert!((stack["delta"].as_f64().unwrap() - 12.0).abs() < 1e-6, "{stack}");
    let (name, csv) = confronta::file(a, "download_csv").unwrap();
    assert_eq!((name, csv.as_slice()), ("revision-differences.csv", studio["csv"].as_str().unwrap().as_bytes()));
    let (name, svg) = confronta::file(a, "download_svg").unwrap();
    assert_eq!(name, "bikecraft-comparison.svg");
    let raw = studio["svg"].as_str().unwrap().replacen("opacity=\".55\"", "opacity=\"0.55\"", 1);
    assert_eq!(String::from_utf8(svg).unwrap(), bikecraft_egui::preview::paper_svg(a, &raw).unwrap());
    let form = a.form().unwrap();
    let Kind::Table { rows, .. } = &form.field("deltas").unwrap().kind else { panic!("deltas table") };
    assert_eq!(rows.len(), studio["deltas"].as_array().unwrap().len());
    assert!(matches!(form.field("preview").unwrap().kind, Kind::Svg { .. }));

    // Another anchor is another studio.compare.
    a.form_instant("anchor", "front_axle");
    let studio_front = comparison::from_payload(
        &json!({"current": a.doc().document, "reference": reference, "anchor": "front_axle", "language": "en"}),
        a.engine.resources(),
    )
    .unwrap();
    assert_eq!(confronta::current(a).unwrap()["svg"], studio_front["svg"]);

    // Morph GIF: studio.morph then studio.gif with the form's settings.
    edit(a, "frames", "3");
    edit(a, "width", "160");
    edit(a, "delay", "200");
    edit(a, "alignment", "rear_wheel");
    edit(a, "boomerang", "true");
    let payload = json!({"from": reference, "to": a.doc().document, "frame_count": 3, "alignment": "rear_wheel", "language": "en"});
    assert_eq!(confronta::morph_payload(a).unwrap(), payload);
    let settings = json!({"width_px": 160, "delay_ms": 200, "repeat": true, "boomerang": true});
    assert_eq!(confronta::gif_settings(a).unwrap(), settings);
    let frames: Vec<String> =
        serde_json::from_value(morph::from_payload(&payload, a.engine.resources()).unwrap()["frames"].clone()).unwrap();
    let frames = frames.iter().map(|frame| bikecraft_egui::preview::paper_svg(a, frame).unwrap()).collect();
    let studio_gif =
        sheet_pdf::job::Job::Gif { frames, options: settings, background: Some(bikecraft_ui_kit::theme::PAPER.to_array()) }.run().unwrap();
    let (name, gif) = confronta::file(a, "gif").unwrap();
    assert_eq!(name, "bikecraft-morph.gif");
    assert_eq!(gif, studio_gif);

    assert_eq!((pretty(&a.doc().document), a.doc().history.steps().len()), before);
}

/// A project file as the reference; bad files show Studio's messages and keep
/// the previous reference.
#[test]
fn project_files_become_the_reference_or_explain_why_not() {
    let mut h = harness();
    let a = app(&mut h);
    a.open_command("vs_revision");
    let lang = a.lang();
    assert_eq!(confronta::open_project(a, "x.json".into(), b"{nope"), Err(lang.t("comparison.unreadableJson").into()));
    assert_eq!(confronta::open_project(a, "big.json".into(), &vec![b' '; 600_000]), Err(lang.t("comparison.projectTooBig").into()));
    assert!(confronta::current(a).unwrap()["reference"].is_null());
    let file =
        std::fs::read(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/gravel-drivetrain.json")).unwrap();
    confronta::open_project(a, "gravel-drivetrain.json".into(), &file).unwrap();
    let reference: Value = serde_json::from_slice(&file).unwrap();
    let studio = comparison::from_payload(
        &json!({"current": a.doc().document, "reference": reference, "anchor": "bb", "language": "en"}),
        a.engine.resources(),
    )
    .unwrap();
    assert_eq!(confronta::current(a).unwrap()["deltas"], studio["deltas"]);
    // The deltas panel shows the same table on its own.
    a.open_command("deltas");
    let form = a.form().unwrap();
    let Kind::Table { rows, .. } = &form.field("deltas").unwrap().kind else { panic!("deltas table") };
    assert_eq!(rows.len(), studio["deltas"].as_array().unwrap().len());
    // With a reference pinned there is still nothing to apply.
    assert!(form.read_only);
    a.open_command("vs_revision");
    assert!(a.form().unwrap().read_only);
}

fn photo_png(width: u32, height: u32) -> Vec<u8> {
    let mut pixmap = tiny_skia::Pixmap::new(width, height).unwrap();
    pixmap.fill(tiny_skia::Color::from_rgba8(200, 210, 220, 255));
    pixmap.encode_png().unwrap()
}

/// Two-point calibration returns `studio.calibrate_photo`'s scale for the same
/// points; bad photos show Studio's messages.
#[test]
fn photo_calibration_returns_studios_scale() {
    let mut h = harness();
    let a = app(&mut h);
    a.open_command("vs_photo");
    let lang = a.lang();
    assert_eq!(confronta::load_photo(a, "x.gif", b"GIF89a....."), Err(lang.t("comparison.photoFormat").into()));
    assert_eq!(confronta::load_photo(a, "x.png", b"\x89PNG\r\n\x1a\nbroken"), Err(lang.t("comparison.photoUnreadable").into()));
    let jpeg = include_bytes!("data/photo-16x8.jpg");
    confronta::load_photo(a, "small.jpg", jpeg).unwrap();
    confronta::load_photo(a, "bike.png", &photo_png(2000, 1200)).unwrap();
    let form = a.form().unwrap();
    assert!(form.field("ax").is_some() && form.field("btarget").is_some());
    edit(a, "ax", "300");
    edit(a, "ay", "900");
    edit(a, "bx", "1700");
    edit(a, "by", "880");
    a.form_action("calibrate");
    assert_eq!(a.panel().unwrap().error, None);
    let ours = confronta::calibration(a).expect("calibrated");
    // fitPhoto: the datums of the current drawing as targets.
    let current =
        comparison::from_payload(&json!({"current": a.doc().document, "anchor": "bb", "language": "en"}), a.engine.resources()).unwrap();
    let datums = &current["current"]["datums_mm"];
    let studio = comparison::calibration(
        &json!({"image_size_px":[2000,1200], "source_points_px":[[300.0,900.0],[1700.0,880.0]],
            "target_points_mm":[datums["rear_axle"], datums["front_axle"]], "language":"en"}),
        a.engine.resources(),
    )
    .unwrap();
    assert_eq!(ours["scale_mm_per_px"], studio["scale_mm_per_px"]);
    assert_eq!(ours, studio);
    // The typed points survive the calibration; the preview shows the photo under the drawing.
    let form = a.form().unwrap();
    assert_eq!(form.field("ax").unwrap().value, "300");
    let Kind::Svg { svg, .. } = &form.field("preview").unwrap().kind else { panic!("preview") };
    assert!(svg.contains("data:image/png;base64,") && svg.contains("data-comparison-layer=\"reference\""));

    // A manual target with no coordinates: Studio's message, calibration kept.
    a.form_instant("atarget", "manual");
    a.form_action("calibrate");
    assert_eq!(a.panel().unwrap().error.as_deref(), Some(lang.t("comparison.fillPoints")));
    assert_eq!(confronta::calibration(a), Some(studio));
    assert!(!a.doc().history.can_undo());
}

#[test]
fn studio_photo_template_round_trips_the_applied_recipe() {
    let mut h = harness();
    let a = app(&mut h);
    a.open_command("vs_photo");
    let bytes = photo_png(2000, 1200);
    confronta::load_photo(a, "bike.png", &bytes).unwrap();
    a.form_instant("btarget", "manual");
    for (field, value) in [("ax", "300"), ("ay", "900"), ("bx", "1700"), ("by", "880"), ("bmx", "600"), ("bmz", "62.25")] {
        edit(a, field, value);
    }
    a.form_action("calibrate");
    a.form_instant("opacity", "70");
    let calibrated = confronta::calibration(a).unwrap();
    edit(a, "ax", "350");
    let template = confronta::photo_template(a).unwrap();
    assert_eq!(
        template,
        json!({
            "template_version": 1, "kind": "photo_calibration", "data": {
                "sha256": bikecraft_host::json::sha256_hex(&bytes), "image_size_px": [2000, 1200],
                "points": [{"pixel": [300.0, 900.0], "datum": "rear_axle"}, {"pixel": [1700.0, 880.0], "xz_mm": [600.0, 62.25]}],
                "opacity": 70
            }
        })
    );

    confronta::load_photo(a, "renamed.png", &bytes).unwrap();
    a.form_instant("opacity", "15");
    confronta::apply_photo_template(a, &template).unwrap();
    assert_eq!(confronta::calibration(a), Some(calibrated.clone()));
    assert_eq!(confronta::photo_template(a), Some(template.clone()));
    let form = a.form().unwrap();
    assert_eq!(form.field("ax").unwrap().value, "300");
    assert_eq!(form.field("btarget").unwrap().value, "manual");
    assert_eq!(form.field("bmz").unwrap().value, "62.25");
    assert_eq!(form.field("opacity").unwrap().value, "70");

    let mut wrong_hash = template.clone();
    wrong_hash["data"]["sha256"] = json!("0".repeat(64));
    let err = confronta::apply_photo_template(a, &wrong_hash).unwrap_err();
    assert_eq!(err, a.lang().t("comparison.templateOtherPhoto"));
    let mut invalid = template.clone();
    invalid["data"]["points"][0]["xz_mm"] = json!([0.0, 0.0]);
    let err = confronta::apply_photo_template(a, &invalid).unwrap_err();
    assert_eq!(err, a.lang().t("comparison.invalidTemplate"));
    assert_eq!(confronta::calibration(a), Some(calibrated));
    assert!(!a.doc().history.can_undo());
}

#[test]
fn photo_picker_maps_letterboxed_clicks_to_pixels_and_alternates_markers() {
    use egui::{pos2, Event, Modifiers, PointerButton};
    use egui_kittest::kittest::Queryable;

    let mut h = Harness::builder().with_size(vec2(740.0, 500.0)).with_pixels_per_point(1.0).build_ui_state(
        |ui, app: &mut State| {
            let a = app.get_or_insert_with(|| {
                let mut a = BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::En, ..Default::default() }, false);
                a.open_sample();
                a.open_command("vs_photo");
                confronta::load_photo(&mut a, "bike.png", &photo_png(800, 800)).unwrap();
                a
            });
            let form = a.form().unwrap();
            let picker = form.field(confronta::PHOTO_PICKER_FIELD).unwrap();
            let Kind::Svg { svg, height } = &picker.kind else { panic!("photo picker") };
            if let Some(pixel) = confronta::draw_photo_picker(a, ui, &picker.label, svg, *height) {
                confronta::pick_photo_point(a, pixel);
            }
        },
        None,
    );
    settle(&mut h);
    let picker = h.get_by_role_and_label(egui::Role::Image, "Photo for choosing points A and B").rect();
    let click = |h: &mut Harness<'static, State>, pos| {
        h.event(Event::PointerMoved(pos));
        h.step();
        for pressed in [true, false] {
            h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            h.step();
        }
        settle(h);
    };
    click(&mut h, pos2(picker.left() + 10.0, picker.center().y));
    assert!(app(&mut h).form().unwrap().field("ax").unwrap().value.is_empty());

    // The fitted photo is 272 by 272 points, centred in a wider frame.
    click(&mut h, picker.center() + vec2(-68.0, 68.0));
    click(&mut h, picker.center() + vec2(68.0, -68.0));
    let a = app(&mut h);
    let form = a.form().unwrap();
    for (field, value) in [("ax", "200"), ("ay", "600"), ("bx", "600"), ("by", "200"), ("pick_point", "A")] {
        assert_eq!(form.field(field).unwrap().value, value, "{field}");
    }
    let Kind::Svg { svg, .. } = &form.field(confronta::PHOTO_PICKER_FIELD).unwrap().kind else { panic!("photo picker") };
    assert!(svg.contains("cx=\"200\" cy=\"600\""));
    assert!(svg.contains("cx=\"600\" cy=\"200\""));
    a.form_action("calibrate");
    assert!(confronta::calibration(a).is_some());
}

/// The encoder takes 20 to 5000 ms in steps of 10: the press says so, on the box.
#[test]
fn a_gif_delay_off_the_10_ms_step_is_refused_at_the_press() {
    let mut h = harness();
    let a = app(&mut h);
    edit_stack(a);
    a.open_command("vs_revision");
    a.form_action("use_history");
    settle(&mut h);
    for lang in [Lang::En, Lang::It, Lang::De, Lang::Fr, Lang::Es, Lang::Pt] {
        // A frame in the new language first, as when a person picks it and then presses.
        app(&mut h).settings.lang = lang;
        app(&mut h).close_panel();
        settle(&mut h);
        for typed in ["125", "19", "10", "5010", "abc", "1.5"] {
            let a = app(&mut h);
            a.settings.lang = lang;
            a.close_panel();
            a.open_command("vs_revision");
            edit(a, "delay", typed);
            a.form_action("gif");
            settle(&mut h);
            let a = app(&mut h);
            let panel = a.panel().unwrap();
            let said = panel.error.clone().unwrap_or_default();
            let marked = panel.error_field.map(|i| panel.draft_keys[i].clone());
            assert!(
                said.contains("20") && said.contains("5000") && said.contains("10 ms"),
                "{lang:?} {typed}: {said:?}"
            );
            assert_eq!(marked.as_deref(), Some("delay"), "{lang:?} {typed}");
            assert!(confronta::file(a, "gif").is_err(), "{lang:?} {typed}: a file");
        }
    }
    for typed in ["20", "130", "5000"] {
        let a = app(&mut h);
        a.close_panel();
        a.open_command("vs_revision");
        edit(a, "delay", typed);
        assert_eq!(confronta::gif_settings(a).unwrap()["delay_ms"], json!(typed.parse::<i64>().unwrap()));
    }
}
