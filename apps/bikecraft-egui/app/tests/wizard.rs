//! The bike wizard of the Start page (#188), the beginner size guide (#196) and
//! the reusable rider profile with the rider-first entry (Q128), on the real app
//! frame, headless.

use bikecraft_egui::app::{BikeCraftApp, Screen};
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::{Settings, Units};
use bikecraft_egui::wizard::{self, Wizard};
use bikecraft_egui::{rider_file, rider_file::LoadError};
use egui::Vec2;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use serde_json::json;

type State = Option<BikeCraftApp>;

fn harness(size: Vec2) -> Harness<'static, State> {
    let settings = Settings { lang: Lang::En, ..Settings::default() };
    Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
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

fn open_wizard(size: Vec2) -> Harness<'static, State> {
    let mut h = harness(size);
    settle(&mut h);
    h.get_by_label("Start from the rider").click();
    settle(&mut h);
    h
}

/// #188: the Start card opens the wizard (it only showed a toast) in one window
/// that fits the screen, and Create builds the matching starter with the chosen
/// frame type and the rider's measurements.
#[test]
fn start_card_opens_the_wizard_and_creates_the_matching_project() {
    let mut h = open_wizard(Vec2::new(1280.0, 720.0));
    {
        let a = app(&mut h);
        assert!(a.wizard.is_some(), "the Start card opens the wizard");
        assert!(a.toasts.is_empty(), "no placeholder toast");
        let window = a.probe.window.expect("the wizard window");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, a.probe.screen_size);
        assert!(screen.contains_rect(window), "{window:?} inside {screen:?}");
        let w = a.wizard.as_mut().unwrap();
        w.use_index = 0; // road
        w.frame = 1; // step-through
        w.body[0] = "1750".into();
        w.body[1] = "840".into();
    }
    settle(&mut h);
    assert_eq!(h.query_all_by_label("Create project").count(), 1, "one primary action");
    h.get_by_label("Create project").click();
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.wizard.is_none());
    assert_eq!(a.screen, Screen::Work);
    assert_eq!(a.docs.len(), 1);
    let doc = &a.doc().document;
    let frame = bikecraft_egui::engine::frame(doc);
    assert_eq!(frame["geometry"]["source_id"], "metal_endurance_road_m", "{}", frame["geometry"]["source_id"]);
    assert!(frame["geometry"]["topology"]["step_through"].is_object(), "step-through applied");
    let body = &doc["rider"]["body_measurements"];
    assert_eq!(body["height_mm"], json!(1750.0));
    assert_eq!(body["inseam_mm"], json!(840.0));
    assert_eq!(body["protocol"], "bikecraft-body-v1");
    assert_eq!(a.panel().map(|p| p.cmd), Some("rider_profile"), "ends in the fit tools");
}

#[test]
fn wizard_without_measurements_creates_a_frame_and_cancel_changes_nothing() {
    let mut h = open_wizard(Vec2::new(1280.0, 720.0));
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert!(app(&mut h).wizard.is_none());
    assert!(app(&mut h).docs.is_empty(), "Cancel creates nothing");
    h.get_by_label("Start from the rider").click();
    settle(&mut h);
    h.get_by_label("Create project").click();
    settle(&mut h);
    let a = app(&mut h);
    let doc = &a.doc().document;
    assert!(doc["rider"].is_null(), "no rider without measurements");
    assert_eq!(bikecraft_egui::engine::frame(doc)["geometry"]["source_id"], "metal_aluminium_gravel_m");
}

/// The window never opens clipped, also at phone width.
#[test]
fn wizard_window_fits_phone_and_desktop() {
    for size in [Vec2::new(390.0, 844.0), Vec2::new(1280.0, 720.0), Vec2::new(1650.0, 962.0)] {
        let mut h = open_wizard(size);
        let a = app(&mut h);
        let window = a.probe.window.expect("window");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, a.probe.screen_size);
        assert!(screen.contains_rect(window), "{size:?}: {window:?}");
        assert!(window.width() >= size.x.min(760.0) * 0.9, "{size:?}: {window:?}");
    }
    let phone = wizard::window_rect(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(390.0, 844.0)));
    assert!((phone.width() - 390.0 * 0.94).abs() < 0.01, "{phone:?}");
}

/// Q128: the proposal is deterministic for given measurements and use.
#[test]
fn rider_first_proposal_is_deterministic() {
    let mut h = harness(Vec2::new(1280.0, 720.0));
    settle(&mut h);
    let a = app(&mut h);
    let units = a.settings.units;
    let mut w = Wizard::new();
    w.use_index = 3; // trail
    w.body[0] = "1820".into();
    w.body[1] = "870".into();
    let first = wizard::document(a, &w).unwrap();
    for _ in 0..3 {
        assert_eq!(wizard::document(a, &w).unwrap(), first, "same measurements, same project");
    }
    let guide = w.guide(a.engine.resources(), units);
    assert_eq!(w.starter_id(guide.as_ref()), "metal_trail_hardtail_l");
    assert_eq!(bikecraft_egui::engine::frame(&first)["geometry"]["source_id"], "metal_trail_hardtail_l");
}

fn sample_rider(a: &BikeCraftApp) -> serde_json::Value {
    let mut w = Wizard::new();
    w.body = ["1680".into(), "790".into(), "540".into(), "600".into(), "262".into()];
    let doc = wizard::document(a, &w).unwrap();
    doc["rider"].clone()
}

/// Q128: a rider profile saved to `.bcrider` reads back identical, and the file
/// is checked (format, version, the core's rider model).
#[test]
fn rider_profile_round_trip() {
    let mut h = harness(Vec2::new(1280.0, 720.0));
    settle(&mut h);
    let a = app(&mut h);
    let rider = sample_rider(a);
    assert!(rider["body_measurements"]["torso_mm"].is_number(), "{rider}");
    let bytes = rider_file::save(&rider);
    let file: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(file["format"], "bikecraft-rider");
    assert_eq!(file["version"], 1);
    assert_eq!(rider_file::load(&bytes, &a.engine).unwrap(), rider);
    assert_eq!(rider_file::file_name("Road M"), "road-m-rider.bcrider");
    // A project with a rider is accepted; other files are refused with a reason.
    let project = json!({"assembly_version": 1, "rider": rider});
    assert_eq!(rider_file::load(project.to_string().as_bytes(), &a.engine).unwrap(), rider);
    assert_eq!(rider_file::load(b"not json", &a.engine), Err(LoadError::NotRider));
    let newer = json!({"format": "bikecraft-rider", "version": 2, "rider": rider});
    assert_eq!(rider_file::load(newer.to_string().as_bytes(), &a.engine), Err(LoadError::Version(2)));
    let bad = json!({"format": "bikecraft-rider", "version": 1, "rider": {"thigh_mm": "long"}});
    assert!(matches!(rider_file::load(bad.to_string().as_bytes(), &a.engine), Err(LoadError::Invalid(_))));
}

/// Q128: a profile loaded into an open project replaces its rider in one undo step.
#[test]
fn rider_profile_loads_into_an_existing_project() {
    let mut h = harness(Vec2::new(1280.0, 720.0));
    h.step();
    app(&mut h).open_sample();
    settle(&mut h);
    let rider = sample_rider(app(&mut h));
    // The file comes from Rider → Profile's Load button.
    app(&mut h).open_command("rider_profile");
    settle(&mut h);
    let before = app(&mut h).doc().document.clone();
    assert_ne!(before["rider"], rider);
    app(&mut h).rider_opened("me.bcrider".into(), &rider_file::save(&rider));
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.doc().document["rider"], rider);
    assert!(a.doc().dirty());
    let ctx = h.ctx.clone();
    app(&mut h).run(bikecraft_egui::io::Action::Undo, &ctx);
    assert_eq!(app(&mut h).doc().document, before, "one undo step");
}

/// Q128: in the wizard a loaded profile fills the measurements, and Create keeps
/// the rest of the profile (avatar lengths, basis).
#[test]
fn rider_profile_loads_into_the_wizard() {
    let mut h = open_wizard(Vec2::new(1280.0, 720.0));
    let rider = sample_rider(app(&mut h));
    app(&mut h).rider_opened("me.bcrider".into(), &rider_file::save(&rider));
    settle(&mut h);
    {
        let w = app(&mut h).wizard.as_ref().expect("still open");
        assert_eq!(w.body[0], "1680");
        assert_eq!(w.body[1], "790");
        assert_eq!(w.body[4], "262");
        assert_eq!(w.profile.as_ref().map(|p| p.0.as_str()), Some("me.bcrider"));
    }
    h.get_by_label("Create project").click();
    settle(&mut h);
    let doc = &app(&mut h).doc().document;
    assert_eq!(doc["rider"], rider, "the profile is carried over unchanged");
}

/// A rider file that arrives after the wizard was cancelled (the browser's picker
/// answers late) does not touch the open project.
#[test]
fn rider_file_after_a_cancelled_wizard_changes_nothing() {
    let mut h = harness(Vec2::new(1280.0, 720.0));
    h.step();
    app(&mut h).open_sample();
    settle(&mut h);
    let rider = sample_rider(app(&mut h));
    let before = app(&mut h).doc().document.clone();
    app(&mut h).rider_opened("me.bcrider".into(), &rider_file::save(&rider));
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.doc().document, before);
    assert!(!a.doc().dirty());
}

/// Fields a loaded profile filled in and the user left alone keep the profile's
/// exact value and estimate flag (the field shows them rounded, in inches too);
/// an edited field takes the typed value and stops being an estimate.
#[test]
fn untouched_profile_fields_keep_their_value_and_estimate() {
    let mut h = harness(Vec2::new(1280.0, 720.0));
    settle(&mut h);
    let mut rider = sample_rider(app(&mut h));
    rider["body_measurements"]["height_mm"] = json!(1681.7);
    rider["body_measurements"]["torso_mm"] = json!(561.3);
    rider["body_measurements"]["estimated_fields"] = json!(["torso_mm", "arm_mm"]);
    for units in [Units::Millimetres, Units::Inches] {
        let mut w = Wizard::new();
        w.load_profile("me.bcrider".into(), rider.clone(), units, Lang::En);
        let out = wizard::rider(&w, units).unwrap();
        assert_eq!(out["body_measurements"], rider["body_measurements"], "{units:?}");
        w.body[2] = if units == Units::Inches { "22.0".into() } else { "559".into() };
        let body = wizard::rider(&w, units).unwrap()["body_measurements"].clone();
        let torso = body["torso_mm"].as_f64().unwrap();
        assert!((torso - if units == Units::Inches { 558.8 } else { 559.0 }).abs() < 1e-9, "{units:?}: {torso}");
        assert_eq!(body["height_mm"], 1681.7);
        assert_eq!(body["estimated_fields"], json!(["arm_mm"]));
    }
}

#[test]
fn assisted_groups_are_optional_and_keep_imported_precision() {
    let mut h = open_wizard(Vec2::new(390., 844.));
    let a = app(&mut h);
    let mut w = Wizard::new();
    w.body[1] = "840".into();
    let mm = Units::Millimetres;
    assert_eq!(
        wizard::rider(&w, mm).unwrap()["body_measurements"],
        json!({
            "protocol":"bikecraft-body-v1","provenance":"self_measured","inseam_mm":840.
        })
    );
    w.assisted[0] = "460".into();
    assert!(!w.valid(mm));
    w.assisted[1] = "402".into();
    assert!(w.valid(mm));
    let doc = wizard::document(a, &w).unwrap();
    assert_eq!(doc["rider"]["thigh_mm"], 460.);
    let mut w = Wizard::new();
    w.assisted[2] = "390.35".into();
    w.assisted[7] = "assisted".into();
    let doc = wizard::document(a, &w).unwrap();
    let rider = &doc["rider"];
    assert_eq!(
        rider["body_measurements"],
        json!({"protocol":"bikecraft-body-v2","provenance":"self_measured",
        "shoulder_width_mm":390.35,"shoulder_provenance":"assisted"})
    );
    w.load_profile("sample.bcrider".into(), rider.clone(), Units::Inches, Lang::En);
    w.body[0] = "70".into();
    let out = wizard::rider(&w, Units::Inches).unwrap();
    assert_eq!(out["body_measurements"]["shoulder_width_mm"], 390.35);
    assert_eq!(out["body_measurements"]["shoulder_provenance"], "assisted");
}

#[test]
fn assisted_diagrams_and_errors_are_reachable_in_the_phone_wizard() {
    let mut h = open_wizard(Vec2::new(390., 844.));
    for label in ["+  Leg segments · helper recommended", "+  Shoulder width"] {
        h.get_by_label(label).click();
        settle(&mut h);
    }
    app(&mut h).wizard.as_mut().unwrap().assisted[0] = "430".into();
    settle(&mut h);
    h.get_by_label("Enter both leg segments or clear both.");
    h.get_by_label("Calculate from three floor heights").click();
    settle(&mut h);
    h.get_by_label("Outer ankle");
    h.get_by_label("Clear both segments").scroll_to_me();
    settle(&mut h);
    h.get_by_label("Clear both segments").click();
    settle(&mut h);
    assert!(app(&mut h).wizard.as_ref().unwrap().valid(Units::Millimetres));
}
