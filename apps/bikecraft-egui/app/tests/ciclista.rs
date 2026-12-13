//! Rider edits and assisted fit through the same app entry points as the UI.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::commands::{self, Env};
use bikecraft_egui::forms::{self, Kind};
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::{Settings, ThemeMode};
use egui::Vec2;
use egui_kittest::Harness;
use serde_json::{json, Value};

type State = Option<BikeCraftApp>;

fn equipped() -> Value {
    serde_json::from_str(include_str!("../../../../examples/gravel-mass.json")).unwrap()
}

fn app() -> BikeCraftApp {
    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false);
    assert!(app.load(equipped(), None, "opened", true));
    app
}

fn set(app: &mut BikeCraftApp, field: &str, value: &str) {
    let index = app.form().unwrap().fields.iter().position(|f| f.key == field).unwrap_or_else(|| panic!("missing {field}"));
    app.panel_mut().unwrap().draft[index] = value.into();
}

fn core(app: &BikeCraftApp, op: &str, args: Value) -> Value {
    let reply = bikecraft_core::execute(&json!({"contract_version":1,"operation":op,"payload":args}), app.engine.resources());
    assert_eq!(reply["ok"], true, "{op}: {}", reply["errors"]);
    reply["result"].clone()
}

fn bytes(data: &Value) -> Vec<u8> {
    bikecraft_host::project::save(data)
}

fn check_edit(app: &mut BikeCraftApp, before: &Value, expected: &Value, count: usize) {
    assert_eq!(app.doc().history.steps().len(), count + 1);
    let next = bytes(&app.doc().document);
    assert!(next == bytes(expected), "saved document differs from the Studio edit");
    app.go_to(count - 1);
    assert_eq!(bytes(&app.doc().document), bytes(before));
    app.go_to(count);
    assert_eq!(bytes(&app.doc().document), next);
}

#[test]
fn profile_anthropometry_matches_studio_and_is_undoable() {
    let mut app = app();
    let before = app.doc().document.clone();
    app.open_command("rider_profile");
    set(&mut app, "height_mm", "1756");
    set(&mut app, "reference_group", "male");
    set(&mut app, "posture_preference", "endurance");
    app.form_action("prefill");
    assert!(app.panel().unwrap().error.is_none(), "{:?}", app.panel().unwrap().error);
    assert_eq!(app.doc().history.steps().len(), 1);
    let expected_body = json!({
        "protocol":"bikecraft-body-v1","provenance":"self_measured","reference_group":"male",
        "prefill_method":"ansur2-height-quantile-p50-v1","estimated_fields":["inseam_mm","torso_mm","arm_mm","foot_mm"],
        "height_mm":1756,"inseam_mm":839,"torso_mm":616,"arm_mm":697,"foot_mm":269
    });
    let prefill =
        bikecraft_core::anthropometry::estimate_body_from_height(1756., bikecraft_core::anthropometry::ReferenceGroup::Male).unwrap();
    // Use the canonical regression readings from the core with Studio's provenance schema.
    let mut body = expected_body;
    for key in ["inseam_mm", "torso_mm", "arm_mm", "foot_mm"] {
        body[key] = json!(prefill)[key].clone();
    }
    let avatar = bikecraft_core::anthropometry::estimate_avatar_from_body(bikecraft_core::anthropometry::BodyInputs {
        height_mm: Some(1756.),
        inseam_mm: Some(prefill.inseam_mm),
        torso_mm: Some(prefill.torso_mm),
        arm_mm: Some(prefill.arm_mm),
        foot_mm: Some(prefill.foot_mm),
        reference_group: Some(prefill.reference_group),
    });
    let mut config = json!({"body_measurements":body,"posture_preference":"endurance","avatar_basis":"profile_estimated"});
    for key in [
        "thigh_mm",
        "shank_mm",
        "torso_mm",
        "upper_arm_mm",
        "forearm_mm",
        "nominal_foot_mm",
        "nominal_heel_to_pedal_mm",
        "ankle_above_sole_mm",
    ] {
        config[key] = json!(avatar)[key].clone();
    }
    let expected = app.engine.operation("assembly.rider", json!({"document":before,"configuration":config})).unwrap();
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    check_edit(&mut app, &before, &expected, 1);
}

#[test]
fn posture_matches_studio_and_rejects_bad_core_input() {
    let mut app = app();
    let before = app.doc().document.clone();
    app.open_command("posture");
    let mut report = core(&app, "project.rider", json!({"document":before}));
    let mut config = report["configuration"].take();
    config["thigh_mm"] = json!(455);
    let pose = core(&app, "project.rider", json!({"document":before,"configuration":config,"phase_deg":report["phase_deg"]}));
    config = pose["configuration"].clone();
    config["avatar_basis"] = json!("entered");
    let expected = app.engine.operation("assembly.rider", json!({"document":before,"configuration":config})).unwrap();
    set(&mut app, "thigh_mm", "8000");
    assert!(!app.apply_panel());
    assert_eq!(app.doc().history.steps().len(), 1);
    assert!(app.panel().unwrap().error.is_some());
    assert_eq!(bytes(&app.doc().document), bytes(&before));
    set(&mut app, "thigh_mm", "455");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    check_edit(&mut app, &before, &expected, 1);
}

#[test]
fn shoes_match_studio_payload_and_preserve_the_other_foot() {
    let mut app = app();
    let before = app.doc().document.clone();
    let shoe = json!({"mounting":"clipless","fore_aft_reference":"toe","length_mm":272,"width_mm":100,
        "fore_aft_mm":95,"height_mm":48,"lateral_offset_mm":0,"pitch_deg":0,"yaw_deg":0,
        "cleat_length_mm":35,"cleat_width_mm":35,"cleat_stack_mm":6});
    let expected = app
        .engine
        .operation(
            "project.geometry",
            json!({"document":before,"drivetrain_changes":{"pedal_fit":{
                "left":shoe,"right":before["drivetrain"]["pedal_fit"]["right"]
            }}}),
        )
        .unwrap();
    app.open_command("shoes");
    set(&mut app, "mounting", "clipless");
    set(&mut app, "length_mm", "272");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    check_edit(&mut app, &before, &expected, 1);
}

#[test]
fn fit_proposal_uses_the_studio_scheme_and_applies_in_one_step() {
    let mut app = app();
    let before = app.doc().document.clone();
    let scheme = core(&app, "project.fit", json!({"document":before}))["scheme"].clone();
    let expected = app
        .engine
        .operation(
            "project.fit.apply",
            json!({"document":before,"scheme":scheme,
        "measurements":{"crank":175},"target":"crank_length"}),
        )
        .unwrap();
    app.open_command("assisted_fit");
    app.form_select("target_bike", "crank_length".into());
    set(&mut app, "measurement:crank", "175");
    app.form_action("compare");
    assert!(app.panel().unwrap().error.is_none(), "{:?}", app.panel().unwrap().error);
    assert_eq!(app.doc().history.steps().len(), 1);
    assert_eq!(bytes(&app.doc().document), bytes(&before));
    let form = app.form().unwrap();
    let Kind::Table { rows, .. } = &form.field("comparison").unwrap().kind else {
        panic!("no comparison");
    };
    assert!(rows[0][2].starts_with("175"));
    assert!(form.field("apply_proposal").unwrap().enabled);
    app.form_action("apply_proposal");
    assert!(app.panel().unwrap().error.is_none(), "{:?}", app.panel().unwrap().error);
    check_edit(&mut app, &before, &expected, 1);
}

#[test]
fn show_rider_changes_only_the_flag_and_tree_rows_open_panels() {
    let mut app = app();
    let before = bytes(&app.doc().document);
    app.open_command("show_rider");
    app.form_instant("show_rider", "true");
    assert_eq!(app.settings.flags.get("show_rider"), Some(&true));
    assert_eq!(bytes(&app.doc().document), before);
    assert_eq!(app.doc().history.steps().len(), 1);
    let group = forms::tree_groups(&app).into_iter().find(|group| group.label == "Rider").unwrap();
    for row in group.rows {
        assert!(forms::has_form(row.cmd));
    }
}

fn shots(theme: ThemeMode) -> Harness<'static, State> {
    let settings = Settings { theme, lang: Lang::It, ..Settings::default() };
    let mut h = Harness::builder().with_size(Vec2::new(1440., 900.)).with_pixels_per_point(1.).with_max_steps(12).wgpu().build_ui_state(
        move |ui, state: &mut State| {
            state.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui);
        },
        None,
    );
    h.step();
    assert!(h.state_mut().as_mut().unwrap().load(equipped(), None, "opened", true));
    h
}

#[test]
fn p4_rider_screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    for (mode, theme) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        let mut h = shots(theme);
        for cmd in ["rider_profile", "posture", "shoes", "assisted_fit", "show_rider"] {
            let app = h.state_mut().as_mut().unwrap();
            app.close_panel();
            app.tabs[0] = commands::tabs(Env::Progetto).iter().position(|tab| *tab == "ciclista").unwrap();
            app.open_command(cmd);
            if cmd == "assisted_fit" {
                app.form_select("target_bike", "crank_length".into());
                set(app, "measurement:crank", "175");
                app.form_action("compare");
            }
            if cmd == "show_rider" {
                app.form_instant("show_rider", "true");
            }
            for _ in 0..3 {
                h.step();
            }
            h.render().expect("render").save(format!("{dir}/{cmd}-{mode}.png")).unwrap();
        }
    }
}

fn guide(app: &BikeCraftApp, keys: &[&str]) -> String {
    let form = app.form().unwrap();
    let diagram = form.fields.iter().find(|f| matches!(f.kind, Kind::Diagram { .. })).expect("rider diagram");
    let Kind::Diagram { marks, .. } = &diagram.kind else { unreachable!() };
    let linked: Vec<_> = form.fields.iter().filter_map(|f| f.letter.map(|l| (l, f.key.as_str()))).collect();
    assert_eq!(linked, ('A'..='Z').zip(keys.iter().copied()).collect::<Vec<_>>());
    assert_eq!(marks.iter().map(|m| m.0).collect::<String>(), linked.iter().map(|p| p.0).collect::<String>());
    diagram.hint.clone().unwrap()
}

#[test]
fn body_guide_tracks_prefill_edits_and_saved_sources() {
    let mut app = app();
    app.open_command("rider_profile");
    let readings = |a: &BikeCraftApp| guide(a, &["height_mm", "inseam_mm", "torso_mm", "arm_mm", "foot_mm"]);
    assert!(!readings(&app).contains("ANSUR"));
    set(&mut app, "height_mm", "1756");
    set(&mut app, "reference_group", "male");
    app.form_action("prefill");
    assert_eq!(readings(&app).matches("ANSUR II").count(), 4);
    set(&mut app, "inseam_mm", "821");
    let edited = readings(&app);
    assert!(edited.contains("821.0 mm") && edited.contains("Measured"));
    assert_eq!(edited.matches("ANSUR II").count(), 3);
    assert!(app.apply_panel());
    app.close_panel();
    app.open_command("rider_profile");
    assert_eq!(readings(&app), edited);
    app.settings.units = bikecraft_egui::settings::Units::Inches;
    app.reset_draft();
    assert!(readings(&app).contains("32.32 in"));
    assert_eq!(readings(&app).matches("ANSUR II").count(), 3);
}

#[test]
fn shoe_guide_matches_resolved_feet_and_zero_platform_stack() {
    let mut app = app();
    app.open_command("shoes");
    let readings = |a: &BikeCraftApp| guide(a, &["fore_aft_mm", "lateral_offset_mm", "cleat_stack_mm"]);
    set(&mut app, "mounting", "clipless");
    set(&mut app, "lateral_offset_mm", "-4");
    set(&mut app, "cleat_stack_mm", "9");
    assert!(readings(&app).contains("9.0 mm"));
    assert!(app.apply_panel());
    app.form_select("side", "right".into());
    set(&mut app, "mounting", "platform");
    set(&mut app, "lateral_offset_mm", "7");
    set(&mut app, "fore_aft_reference", "heel");
    let readings = |a: &BikeCraftApp| guide(a, &["fore_aft_mm", "lateral_offset_mm"]);
    assert_eq!(app.form().unwrap().field("shoe_guide").unwrap().label, Lang::En.t("riderGuide.platform"));
    assert!(matches!(app.form().unwrap().field("cleat_stack_mm").unwrap().kind, Kind::Hidden));
    let preview = readings(&app);
    assert!(preview.contains("175.0 mm") && preview.contains("95.0 mm"), "{preview}");
    assert!(!preview.contains("Cleat") && preview.contains("243.0 mm"), "{preview}");
    assert!(app.apply_panel());
    let feet = &app.doc().drawing.scene["drivetrain"]["pedal_fit"]["feet"];
    let lateral = |side: &str| feet[side]["pedal_axis_point_mm"][1].as_f64().unwrap();
    assert_eq!(lateral("left") - lateral("right"), 243.);
    assert_eq!(readings(&app), preview);
    set(&mut app, "lateral_offset_mm", "-");
    assert!(!readings(&app).contains("243.0 mm"));
    set(&mut app, "mounting", "none");
    assert!(matches!(app.form().unwrap().field("shoe_guide").unwrap().kind, Kind::Info));
}

#[test]
fn floor_heights_drive_links_only_as_differences_and_clear_with_undo() {
    let mut a = app();
    let bike = a.doc().document.clone();
    a.open_command("rider_profile");
    set(&mut a, "inseam_mm", "840");
    set(&mut a, "hip_height", "900");
    assert!(!a.apply_panel());
    assert_eq!(a.doc().document, bike);
    set(&mut a, "knee_height", "474");
    set(&mut a, "ankle_height", "72");
    set(&mut a, "leg_provenance", "assisted");
    set(&mut a, "shoulder_width_mm", "390");
    set(&mut a, "shoulder_provenance", "fitter");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    let measured = a.doc().document.clone();
    let rider = &measured["rider"];
    assert_eq!(
        rider["body_measurements"],
        json!({"protocol":"bikecraft-body-v2","provenance":"self_measured",
        "inseam_mm":840.,"thigh_mm":426.,"shank_mm":402.,"leg_provenance":"assisted",
        "shoulder_width_mm":390.,"shoulder_provenance":"fitter"})
    );
    assert_eq!(rider["thigh_mm"], 426.);
    assert_eq!(rider["shank_mm"], 402.);
    for key in ["front_end", "seating", "drivetrain", "frame"] {
        assert_eq!(bike[key], measured[key]);
    }
    set(&mut a, "thigh_mm", "");
    assert!(!a.apply_panel());
    assert_eq!(a.panel().unwrap().error.as_deref(), Some("Enter both leg segments or clear both."));
    set(&mut a, "shank_mm", "");
    assert!(a.apply_panel());
    let cleared = &a.doc().document["rider"];
    assert_eq!(cleared["thigh_mm"], 406.);
    assert_eq!(cleared["shank_mm"], 422.);
    assert!(cleared["body_measurements"].get("leg_provenance").is_none());
    assert_eq!(cleared["body_measurements"]["shoulder_width_mm"], 390.);
    a.go_to(1);
    assert_eq!(a.doc().document, measured);
    a.open_command("posture");
    let form = a.form().unwrap();
    for key in ["thigh_mm", "shank_mm"] {
        assert_eq!(form.field(key).unwrap().hint.as_deref(), Some("Measured"));
    }
    let Kind::Plot { series, .. } = &form.field("knee_path").unwrap().kind else { panic!("missing knee path") };
    let report = core(&a, "project.rider", json!({"document":measured,"include_frames":true}));
    for (index, side) in ["right", "left"].into_iter().enumerate() {
        let reachable = 72 - report["cycle"][side]["unreachable_samples"].as_u64().unwrap() as usize;
        assert!(reachable > 0);
        let name = a.lang().t(if index == 0 { "rider.kneeRight" } else { "rider.kneeLeft" });
        assert_eq!(series.iter().filter(|(k, _)| k == name).map(|(_, points)| points.len()).sum::<usize>(), reachable);
    }
}

#[test]
fn protected_avatars_keep_lengths_through_prefill_and_export_until_apply() {
    use bikecraft_egui::{rider_file, settings::Units};
    for basis in [Some("entered"), None] {
        let mut a = app();
        let mut manual = json!({"thigh_mm":470.,"torso_deg":31.,"body_measurements":{
            "protocol":"bikecraft-body-v2","provenance":"fitter","shoulder_width_mm":390.35
        }});
        if let Some(b) = basis {
            manual["avatar_basis"] = json!(b);
        }
        a.open_command("rider_profile");
        a.rider_opened("assisted.bcrider".into(), &rider_file::save(&manual));
        a.settings.units = Units::Inches;
        a.reset_draft();
        set(&mut a, "height_mm", "69");
        set(&mut a, "reference_group", "male");
        set(&mut a, "thigh_mm", "18");
        set(&mut a, "shank_mm", "16");
        set(&mut a, "replace_manual", "true");
        a.form_action("prefill");
        assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
        let rider = &a.doc().document["rider"];
        let body = &rider["body_measurements"];
        assert_eq!(body["shoulder_width_mm"], 390.35);
        assert_eq!(body["estimated_fields"], json!(["inseam_mm", "torso_mm", "arm_mm", "foot_mm"]));
        assert_eq!(body["thigh_mm"], 18. * 25.4);
        assert_eq!(body["shank_mm"], 16. * 25.4);
        assert_eq!(rider["thigh_mm"], 470.);
        assert_eq!(rider["avatar_basis"].as_str(), basis);
        assert_eq!(rider_file::load(&rider_file::save(rider), &a.engine).unwrap(), *rider);
        a.form_action("estimates");
        let applied = &a.doc().document["rider"];
        assert_eq!(applied["thigh_mm"], 18. * 25.4);
        assert_eq!(applied["avatar_basis"], "profile_estimated");
        assert_eq!(applied["torso_deg"], 31.);
    }
}
