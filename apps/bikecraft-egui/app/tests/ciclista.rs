//! Rider edits and assisted fit through the same app entry points as the UI.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::commands::{self, Env};
use bikecraft_egui::forms::{self, Kind};
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::{Settings, ThemeMode};
use egui::Vec2;
use egui_kittest::Harness;
use serde_json::{Value, json};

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

#[test]
fn show_rider_has_a_close_only_footer_and_keeps_the_view_setting() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;

    for size in [Vec2::new(1440., 900.), Vec2::new(390., 844.)] {
        let mut h = Harness::builder().with_size(size).with_max_steps(16).build_ui_state(
            |ui, state: &mut State| {
                state.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false)).ui(ui);
            },
            None,
        );
        h.step();
        let a = h.state_mut().as_mut().unwrap();
        assert!(a.load(equipped(), None, "opened", true));
        let baseline = bytes(a.doc().history.document());
        a.settings.flags.insert("show_rider".into(), false);
        a.open_command("show_rider");
        h.run();
        let check_footer = |h: &Harness<'static, State>| {
            assert!(h.query_by_role_and_label(Role::Button, "Applica").is_none());
            assert!(h.query_by_role_and_label(Role::Button, "Annulla").is_none());
            assert!(h.query_by_role_and_label(Role::Button, "Fatto").is_none());
            assert_eq!(h.query_all_by_role_and_label(Role::Button, "Chiudi").count(), 1);
        };
        check_footer(&h);
        h.get_by_role_and_label(Role::CheckBox, Lang::It.t("riderProfile.drawing.showLayer")).click();
        h.run();
        assert_eq!(h.state().as_ref().unwrap().settings.flags.get("show_rider"), Some(&true));
        check_footer(&h);
        h.get_by_role_and_label(Role::Button, "Chiudi").click();
        h.run();
        let a = h.state_mut().as_mut().unwrap();
        assert!(a.panel().is_none());
        assert_eq!(bytes(&a.doc().document), baseline);
        assert_eq!(bytes(a.doc().history.document()), baseline);
        assert_eq!(a.doc().history.steps().len(), 1);
        a.open_command("show_rider");
        assert_eq!(a.form().unwrap().field("show_rider").unwrap().value, "true");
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
    assert!(edited.contains("821 mm") && edited.contains("Measured"));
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
fn piece_h_rider_caption_follows_hover_and_gives_focus_priority() {
    use egui::{Event, Id, Role};
    use egui_kittest::kittest::Queryable;

    let mut h = Harness::builder().with_size(Vec2::new(1440.0, 900.0)).with_max_steps(16)
        .build_ui_state(|ui, a: &mut State| {
            let a = a.get_or_insert_with(|| {
                let mut a = BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::En, ..Settings::default() }, false);
                a.load(equipped(), None, "opened", true);
                a.open_command("rider_profile");
                a
            });
            a.ui(ui);
        }, None);
    for _ in 0..6 { h.step(); }
    let fields = h.state().as_ref().unwrap().form().unwrap();
    let height = fields.field("height_mm").unwrap();
    let inseam = fields.field("inseam_mm").unwrap();
    let (a, b) = (height.hint.as_deref().unwrap(), inseam.hint.as_deref().unwrap());
    let guide = h.get_by_role_and_label(Role::Image, Lang::En.t("riderGuide.body")).rect();
    let h_id = Id::NULL.with(("form-field", "height_mm"));
    let b_id = Id::NULL.with(("form-field", "inseam_mm"));
    let badge = Id::NULL.with(("form-field", "body_guide")).with('A');
    let above = guide.bottom() + 6.0;
    let caption = |h: &Harness<'static, State>, want: &str| {
        h.output().shapes.iter().any(|s| match &s.shape {
            egui::Shape::Text(t) => t.galley.text() == want && t.pos.y >= above - 1.0 && t.pos.y < above + 55.0,
            _ => false,
        })
    };
    h.event(Event::PointerMoved(h.ctx.read_response(badge).unwrap().rect.center()));
    h.step();
    h.step();
    assert!(caption(&h, a), "hovered badge supplies its method");
    h.ctx.memory_mut(|m| m.request_focus(b_id));
    h.step();
    h.step();
    assert!(caption(&h, b) && !caption(&h, a), "focused field wins over the hovered badge");
    h.ctx.memory_mut(|m| m.surrender_focus(b_id));
    h.event(Event::PointerGone);
    h.step();
    h.step();
    assert!(!caption(&h, a) && !caption(&h, b));
    h.event(Event::PointerMoved(h.ctx.read_response(h_id).unwrap().rect.center()));
    h.step();
    h.step();
    assert!(caption(&h, a), "hovered field supplies its method");
}

#[test]
fn shoe_guide_matches_resolved_feet_and_zero_platform_stack() {
    let mut app = app();
    app.open_command("shoes");
    assert_eq!(app.form().unwrap().diagram, None);
    assert!(!bikecraft_egui::form_ui::panel_has_drawing(&app));
    assert!(matches!(app.form().unwrap().field("length_mm").unwrap().kind, Kind::Hidden));

    let linked = |a: &BikeCraftApp| -> Vec<(char, String)> {
        a.form().unwrap().fields.iter().filter_map(|f| f.letter.map(|l| (l, f.key.clone()))).collect()
    };
    let summary = |a: &BikeCraftApp| a.form().unwrap().field("shoe_guide").unwrap().hint.clone().unwrap();

    set(&mut app, "mounting", "clipless");
    assert_eq!(app.form().unwrap().diagram, Some("shoes-clipless"));
    assert!(bikecraft_egui::form_ui::panel_has_drawing(&app));
    assert_eq!(
        linked(&app),
        ('A'..='K')
            .zip([
                "fore_aft_mm",
                "lateral_offset_mm",
                "cleat_stack_mm",
                "length_mm",
                "width_mm",
                "height_mm",
                "pitch_deg",
                "yaw_deg",
                "cleat_length_mm",
                "cleat_width_mm",
                "stance_width_mm",
            ])
            .map(|(l, k)| (l, k.to_string()))
            .collect::<Vec<_>>()
    );
    set(&mut app, "lateral_offset_mm", "-4");
    set(&mut app, "cleat_stack_mm", "9");
    assert!(summary(&app).contains("9 mm"));
    assert!(app.apply_panel());

    app.form_select("side", "right".into());
    set(&mut app, "mounting", "platform");
    set(&mut app, "lateral_offset_mm", "7");
    set(&mut app, "fore_aft_reference", "heel");
    assert_eq!(app.form().unwrap().diagram, Some("shoes-platform"));
    assert_eq!(
        linked(&app),
        ('A'..='H')
            .zip(["fore_aft_mm", "lateral_offset_mm", "length_mm", "width_mm", "height_mm", "pitch_deg", "yaw_deg", "stance_width_mm"])
            .map(|(l, k)| (l, k.to_string()))
            .collect::<Vec<_>>()
    );
    assert_eq!(app.form().unwrap().field("shoe_guide").unwrap().label, Lang::En.t("riderGuide.platform"));
    assert!(matches!(app.form().unwrap().field("cleat_stack_mm").unwrap().kind, Kind::Hidden));
    let preview = summary(&app);
    assert!(preview.contains("175 mm") && preview.contains("95 mm"), "{preview}");
    assert!(!preview.contains("Cleat") && preview.contains("243 mm"), "{preview}");
    assert!(app.apply_panel());
    assert_eq!(app.doc().history.steps().len(), 3);

    let feet = &app.doc().drawing.scene["drivetrain"]["pedal_fit"]["feet"];
    let lateral = |side: &str| feet[side]["pedal_axis_point_mm"][1].as_f64().unwrap();
    assert_eq!(lateral("left") - lateral("right"), 243.);
    assert_eq!(summary(&app), preview);
    set(&mut app, "lateral_offset_mm", "-");
    assert!(!summary(&app).contains("243 mm"));
    set(&mut app, "mounting", "none");
    assert_eq!(app.form().unwrap().diagram, None);
    assert!(matches!(app.form().unwrap().field("shoe_guide").unwrap().kind, Kind::Info));
    assert!(matches!(app.form().unwrap().field("fore_aft_mm").unwrap().kind, Kind::Hidden));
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
        assert_eq!(series.iter().filter(|line| line.name == name && line.group == Some(side)).map(|line| line.points.len()).sum::<usize>(), reachable);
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

#[test]
fn shoe_reference_toggle_preserves_axle_unsaved_edits_and_session_undo() {
    let mut app = app();
    let before = app.doc().document.clone();
    app.open_command("shoes");
    // Mount clipless left shoe with default toe reference (95 mm on 270 mm shoe).
    set(&mut app, "mounting", "clipless");
    assert!(app.form().unwrap().field("fore_aft_mm").unwrap().label.contains(Lang::En.t("drive.toe")));
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    assert_eq!(app.doc().history.steps().len(), 2);

    // 1) Toggle toe -> heel WITHOUT prior distance edit: value converts 95 -> 175 immediately,
    // label flips to Heel, live summary keeps toe 95 / heel 175, Apply preserves axle.
    let form = app.form().unwrap();
    set(&mut app, "fore_aft_reference", "heel");
    forms::ciclista::on_shoe_reference_change(&mut app, &form, "toe", "heel");
    let dist_i = form.fields.iter().position(|f| f.key == "fore_aft_mm").unwrap();
    assert_eq!(app.panel().unwrap().draft[dist_i], "175");
    assert!(app.form().unwrap().field("fore_aft_mm").unwrap().label.contains(Lang::En.t("drive.heel")));
    let hint = app.form().unwrap().field("shoe_guide").unwrap().hint.clone().unwrap();
    assert!(hint.contains("95 mm") && hint.contains("175 mm"), "{hint}");

    // Switching side with unsaved edits is blocked without losing the draft.
    app.form_select("side", "right".into());
    assert_eq!(app.panel().unwrap().sel.get("side").map(String::as_str), None);
    assert_eq!(app.panel().unwrap().draft[dist_i], "175");
    assert_eq!(app.panel().unwrap().error.as_deref(), Some(Lang::En.t("diagram.shoes.pending_side")));

    // Switching mounting clipless -> platform -> none -> clipless preserves typed values.
    set(&mut app, "cleat_stack_mm", "11");
    set(&mut app, "mounting", "platform");
    assert!(matches!(app.form().unwrap().field("cleat_stack_mm").unwrap().kind, Kind::Hidden));
    set(&mut app, "mounting", "none");
    assert_eq!(app.form().unwrap().diagram, None);
    set(&mut app, "mounting", "clipless");
    let stack_i = app.form().unwrap().fields.iter().position(|f| f.key == "cleat_stack_mm").unwrap();
    assert_eq!(app.panel().unwrap().draft[stack_i], "11");
    assert_eq!(app.panel().unwrap().draft[dist_i], "175");

    // Validation error does not mutate document or add a step.
    set(&mut app, "fore_aft_mm", "290");
    assert!(!app.apply_panel());
    assert_eq!(app.panel().unwrap().error.as_deref(), Some(Lang::En.t("diagram.shoes.err_reference")));
    set(&mut app, "fore_aft_mm", "175");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    assert_eq!(app.doc().document["drivetrain"]["pedal_fit"]["left"]["fore_aft_reference"], "heel");
    assert_eq!(app.doc().document["drivetrain"]["pedal_fit"]["left"]["fore_aft_mm"], 175.0);
    assert_eq!(app.doc().document["drivetrain"]["pedal_fit"]["left"]["cleat_stack_mm"], 11.0);
    assert_eq!(app.doc().history.steps().len(), 3);

    // 2) Edit distance to 95 (from heel), then toggle heel -> toe: converts to 175,
    // which happens to equal saved 175! Verify Apply saves toe: 175 without double-converting.
    set(&mut app, "fore_aft_mm", "95");
    let form = app.form().unwrap();
    set(&mut app, "fore_aft_reference", "toe");
    forms::ciclista::on_shoe_reference_change(&mut app, &form, "heel", "toe");
    assert_eq!(app.panel().unwrap().draft[dist_i], "175");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    assert_eq!(app.doc().document["drivetrain"]["pedal_fit"]["left"]["fore_aft_reference"], "toe");
    assert_eq!(app.doc().document["drivetrain"]["pedal_fit"]["left"]["fore_aft_mm"], 175.0);
    assert_eq!(app.doc().history.steps().len(), 4);
    let left = app.doc().document.clone();

    // Applying a change to the right shoe preserves the prior left shoe revision.
    app.form_select("side", "right".into());
    set(&mut app, "mounting", "platform");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    assert_eq!(app.doc().history.steps().len(), 5);
    app.go_to(3);
    assert_eq!(app.doc().document, left);
    app.go_to(0);
    assert_eq!(bytes(&app.doc().document), bytes(&before));
    app.go_to(4);

    // Closing and reopening starts a fresh history step.
    app.close_panel();
    app.open_command("shoes");
    set(&mut app, "length_mm", "275");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    assert_eq!(app.doc().history.steps().len(), 6);
}

#[test]
fn posture_diagram_letters_session_undo_and_missing_components() {
    // Missing components: no diagram, no reserved drawing height.
    let mut bare = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false);
    bare.open_sample();
    bare.open_command("posture");
    assert_eq!(bare.form().unwrap().diagram, None);
    assert!(!bikecraft_egui::form_ui::panel_has_drawing(&bare));

    // Complete bike: all 17 numeric fields lettered A..Q on the shared posture diagram.
    let mut a = app();
    let before = a.doc().document.clone();
    a.open_command("posture");
    let form = a.form().unwrap();
    assert_eq!(form.diagram, Some("posture"));
    assert!(bikecraft_egui::form_ui::panel_has_drawing(&a));
    let linked: Vec<_> = form.fields.iter().filter_map(|f| f.letter.map(|l| (l, f.key.as_str()))).collect();
    assert_eq!(
        linked,
        vec![
            ('A', "phase_deg"),
            ('R', "pose_knee"),
            ('S', "pose_elbow"),
            ('T', "pose_gap"),
            ('B', "torso_deg"),
            ('C', "thigh_mm"),
            ('D', "shank_mm"),
            ('E', "torso_mm"),
            ('F', "upper_arm_mm"),
            ('G', "forearm_mm"),
            ('H', "hip_x_mm"),
            ('I', "hip_z_mm"),
            ('J', "ankle_from_heel_mm"),
            ('K', "ankle_above_sole_mm"),
            ('L', "nominal_foot_mm"),
            ('M', "nominal_heel_to_pedal_mm"),
            ('N', "phase_a_deg"),
            ('O', "pitch_a_deg"),
            ('P', "phase_b_deg"),
            ('Q', "pitch_b_deg"),
        ]
    );
    assert!(!a.panel_pending(), "readout rows must not make posture pending on open");

    // Localized validation failure on duplicate phases.
    // Varia is a selector since E5: toggling it rebuilds the form in place.
    a.choose_form_selector("vary_pitch", "true".into());
    set(&mut a, "phase_a_deg", "90");
    set(&mut a, "phase_b_deg", "90");
    assert!(!a.apply_panel());
    assert_eq!(a.panel().unwrap().error.as_deref(), Some(Lang::En.t("diagram.posture.err_foot_motion")));
    assert_eq!(a.doc().history.steps().len(), 1);

    // The two applies are each undoable. Remove previews the initial rider state.
    set(&mut a, "phase_b_deg", "270");
    set(&mut a, "torso_deg", "42");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().history.steps().len(), 2);
    set(&mut a, "thigh_mm", "456");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().history.steps().len(), 3);
    a.form_action("remove");
    assert_eq!(a.doc().history.steps().len(), 3);
    assert_eq!(bytes(&a.doc().document), bytes(&before));
    assert!(a.apply_panel());
    assert_eq!(a.doc().history.steps().len(), 4);

    // Reopen the panel, make two confirmations and then confirm removal.
    set(&mut a, "torso_deg", "44");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().history.steps().len(), 5);
    let saved = a.doc().document.clone();
    a.close_panel();
    a.open_command("posture");
    set(&mut a, "torso_deg", "46");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().history.steps().len(), 6);
    set(&mut a, "thigh_mm", "460");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().history.steps().len(), 7);
    let last_rider = a.doc().document.clone();
    a.form_action("remove");
    assert_eq!(a.doc().history.steps().len(), 7);
    assert!(a.doc().document["rider"].is_null());
    assert!(a.apply_panel());
    assert_eq!(a.doc().history.steps().len(), 8);
    a.go_to(6);
    assert_eq!(a.doc().document, last_rider);
    a.go_to(4);
    assert_eq!(bytes(&a.doc().document), bytes(&saved));
}

#[test]
fn rider_diagrams_accessibility_focus_hover_collapse_and_chip_transition() {
    use egui_kittest::kittest::{NodeT, Queryable};
    let build_harness = |size: Vec2| {
        let settings = Settings { lang: Lang::En, ..Settings::default() };
        let mut h = Harness::builder().with_size(size).with_pixels_per_point(1.).with_max_steps(16).build_ui_state(
            move |ui, state: &mut State| {
                state.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui);
            },
            None,
        );
        h.step();
        assert!(h.state_mut().as_mut().unwrap().load(equipped(), None, "opened", true));
        h.run();
        h
    };

    // 1) Desktop posture: badge names, field hover, keyboard focus -> described_by caption.
    let mut h = build_harness(Vec2::new(1280., 800.));
    h.state_mut().as_mut().unwrap().open_command("posture");
    h.run();
    let lang = Lang::En;
    let torso_badge = format!("B — {}", lang.t("rider.torso"));
    let thigh_badge = format!("C — {}", lang.t("fit.axis.thigh_mm"));
    h.get_by_role_and_label(egui::Role::Button, &torso_badge).hover();
    h.run();
    h.get_by_role_and_label(egui::Role::Button, &thigh_badge).hover();
    h.run();
    assert!(h.query_by_label(lang.t("diagram.posture.thigh_mm")).is_some(), "badge hover shows caption");
    // Field hover on a visible field highlights its guide and caption.
    h.get_by_role_and_label(egui::Role::TextInput, lang.t("rider.phase")).hover();
    h.run();
    assert!(h.query_by_label(lang.t("diagram.posture.phase_deg")).is_some(), "field hover shows caption");
    // Clicking badge B scrolls Torso angle into view, focuses it, and links described_by.
    h.get_by_role_and_label(egui::Role::Button, &torso_badge).click();
    h.run();
    let torso_caption = h.get_by_label(lang.t("diagram.posture.torso_deg"));
    let torso_input = h.get_by_role_and_label(egui::Role::TextInput, lang.t("rider.torso"));
    assert!(
        torso_input.accesskit_node().data().described_by().contains(&torso_caption.accesskit_node().locate().0),
        "clicked badge must focus field described by its diagram caption"
    );
    // Keyboard Tab reaches letter badges (both on drawing and chips).
    let a_badge_label = format!("A — {}", lang.t("rider.phase"));
    let a_badge = h.get_by_role_and_label(egui::Role::Button, &a_badge_label);
    let a_badge_id = a_badge.accesskit_node().locate().0;
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("diagram", "posture")).with('A')));
    h.run();
    assert!(h.get_by_role_and_label(egui::Role::Button, &a_badge_label).is_focused(), "posture letter A must be keyboard-focusable");
    h.key_press(egui::Key::Tab);
    h.run();
    let r_badge_label = format!("R — {}", lang.t("diagram.posture.knee_row"));
    assert!(
        h.get_by_role_and_label(egui::Role::Button, &r_badge_label).is_focused(),
        "Tab from posture badge A must advance to the next letter badge (R)"
    );
    assert!(h.query_by_label(lang.t("diagram.posture.pose_knee")).is_some(), "focused readout badge R shows knee-angle caption");
    let _ = a_badge_id;
    // Keyboard focus sets described_by to the diagram caption node AND keeps it when hovering another field.
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("form-field", "shank_mm"))));
    h.run();
    let shank_caption = h.get_by_label(lang.t("diagram.posture.shank_mm"));
    let shank_input = h.get_by_role_and_label(egui::Role::TextInput, lang.t("fit.axis.shank_mm"));
    assert!(
        shank_input.accesskit_node().data().described_by().contains(&shank_caption.accesskit_node().locate().0),
        "focused posture field must be described by its diagram caption"
    );
    // Hovering badge C while shank_mm has focus previews C's caption without dropping shank_mm's own description.
    h.get_by_role_and_label(egui::Role::Button, &thigh_badge).hover();
    h.run();
    assert!(h.query_by_label(lang.t("diagram.posture.thigh_mm")).is_some(), "hover previews thigh caption");
    let shank_own = h.get_by_label(lang.t("diagram.posture.shank_mm"));
    let shank_input = h.get_by_role_and_label(egui::Role::TextInput, lang.t("fit.axis.shank_mm"));
    assert!(
        shank_input.accesskit_node().data().described_by().contains(&shank_own.accesskit_node().locate().0),
        "hovering another badge must not drop the focused field's own diagram description"
    );

    // 2) Desktop posture resized narrow (< 248 pt inner): transitions cleanly to chip row.
    {
        let a = h.state_mut().as_mut().unwrap();
        let mut prefs = a.prefs();
        prefs.card_mut(true).size = Some([248.0, 620.0]);
        a.set_prefs(prefs);
    }
    h.run();
    let a_rect = h.get_by_role_and_label(egui::Role::Button, &format!("A — {}", lang.t("rider.phase"))).rect();
    let b_rect = h.get_by_role_and_label(egui::Role::Button, &torso_badge).rect();
    assert!((a_rect.top() - b_rect.top()).abs() < 0.5 && b_rect.left() >= a_rect.right(), "narrow posture uses chip row");

    // 3) Phone 390x844: collapsed posture exposes toggle expanded=false with chips, clicking expands.
    let mut phone = build_harness(Vec2::new(390., 844.));
    phone.state_mut().as_mut().unwrap().open_command("posture");
    phone.run();
    let show_btn = phone.get_by_role_and_label(egui::Role::Button, lang.t("diagram.show"));
    assert_eq!(show_btn.accesskit_node().data().is_expanded(), Some(false));
    show_btn.click();
    phone.run();
    let hide_btn = phone.get_by_role_and_label(egui::Role::Button, lang.t("diagram.hide"));
    assert_eq!(hide_btn.accesskit_node().data().is_expanded(), Some(true));

    // 4) Desktop shoes (clipless): field hover, heel caption swap, focus -> described_by caption, phone collapsed toggle.
    let mut sh = build_harness(Vec2::new(1280., 800.));
    {
        let a = sh.state_mut().as_mut().unwrap();
        a.open_command("shoes");
        set(a, "mounting", "clipless");
    }
    sh.run();
    let toe_label = sh.state().as_ref().unwrap().form().unwrap().field("fore_aft_mm").unwrap().label.clone();
    sh.get_by_role_and_label(egui::Role::Button, &format!("A — {toe_label}")).click();
    sh.run();
    sh.get_by_role_and_label(egui::Role::Button, &format!("C — {}", lang.t("shoe.cleatStack").trim_end_matches(" (mm)"))).hover();
    sh.run();
    sh.get_by_role_and_label(egui::Role::TextInput, &toe_label).hover();
    sh.run();
    let toe_cap = format!("{} · {}", lang.t("drive.leftShoe"), lang.t("diagram.shoes.fore_aft_mm"));
    assert!(sh.query_by_label(&toe_cap).is_some(), "shoe field hover shows caption");
    sh.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("form-field", "length_mm"))));
    sh.run();
    let want_cap = format!("{} · {}", lang.t("drive.leftShoe"), lang.t("diagram.shoes.length_mm"));
    let cap_node = sh.get_by_label(&want_cap);
    let len_input = sh.get_by_role_and_label(egui::Role::TextInput, lang.t("shoe.length").trim_end_matches(" (mm)"));
    assert!(
        len_input.accesskit_node().data().described_by().contains(&cap_node.accesskit_node().locate().0),
        "focused shoe field must be described by its diagram caption"
    );
    // Heel reference updates the diagram A caption immediately.
    {
        let a = sh.state_mut().as_mut().unwrap();
        let form = a.form().unwrap();
        set(a, "fore_aft_reference", "heel");
        forms::ciclista::on_shoe_reference_change(a, &form, "toe", "heel");
    }
    sh.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("form-field", "fore_aft_mm"))));
    sh.run();
    let heel_cap = format!("{} · {}", lang.t("drive.leftShoe"), lang.t("diagram.shoes.fore_aft_mm_heel"));
    assert!(sh.query_by_label(&heel_cap).is_some(), "heel reference swaps diagram A caption");

    // Keyboard Tab reaches shoe badges, including stance-width readout K (clipless) / H (platform).
    let k_badge_label = format!("K — {}", lang.t("diagram.shoes.stance_row"));
    sh.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("diagram", "shoes-clipless")).with('J')));
    sh.run();
    sh.key_press(egui::Key::Tab);
    sh.run();
    assert!(
        sh.get_by_role_and_label(egui::Role::Button, &k_badge_label).is_focused(),
        "Tab from shoe badge J must reach stance-width badge K"
    );
    let stance_cap = format!("{} · {}", lang.t("drive.leftShoe"), lang.t("diagram.shoes.stance_width_mm"));
    assert!(sh.query_by_label(&stance_cap).is_some(), "stance-width badge K shows two-foot caption");
    // Hovering another badge while fore_aft_mm is focused keeps fore_aft_mm's own description.
    sh.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("form-field", "fore_aft_mm"))));
    sh.run();
    sh.get_by_role_and_label(egui::Role::Button, &format!("C — {}", lang.t("shoe.cleatStack").trim_end_matches(" (mm)"))).hover();
    sh.run();
    let cleat_cap = format!("{} · {}", lang.t("drive.leftShoe"), lang.t("diagram.shoes.cleat_stack_mm"));
    assert!(sh.query_by_label(&cleat_cap).is_some(), "hover previews cleat stack caption");
    let heel_own = sh.get_by_label(&heel_cap);
    let heel_label = sh.state().as_ref().unwrap().form().unwrap().field("fore_aft_mm").unwrap().label.clone();
    let heel_input = sh.get_by_role_and_label(egui::Role::TextInput, &heel_label);
    assert!(
        heel_input.accesskit_node().data().described_by().contains(&heel_own.accesskit_node().locate().0),
        "hovering another shoe badge must keep the focused shoe field's own description"
    );

    phone.state_mut().as_mut().unwrap().open_command("shoes");
    set(phone.state_mut().as_mut().unwrap(), "mounting", "clipless");
    phone.run();
    let shoe_toggle = phone.get_by_role_and_label(egui::Role::Button, lang.t("diagram.show"));
    assert_eq!(shoe_toggle.accesskit_node().data().is_expanded(), Some(false));
}

#[test]
fn posture_gap_readout_matches_highlighted_contact_and_caption() {
    use bikecraft_egui::forms::Kind;
    use egui_kittest::kittest::Queryable;

    let settings = Settings { lang: Lang::En, ..Settings::default() };
    let mut h = Harness::builder().with_size(Vec2::new(1280., 800.)).with_pixels_per_point(1.).with_max_steps(16).build_ui_state(
        move |ui, state: &mut State| {
            state.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui);
        },
        None,
    );
    h.step();
    assert!(h.state_mut().as_mut().unwrap().load(equipped(), None, "opened", true));
    h.state_mut().as_mut().unwrap().open_command("posture");
    h.run();

    let lang = Lang::En;
    let table_gaps = |app: &BikeCraftApp| -> (String, String, String) {
        let form = app.form().unwrap();
        let Kind::Table { rows, .. } = &form.field("pose").unwrap().kind else { panic!("pose table") };
        (rows[0][2].clone(), rows[1][2].clone(), rows[2][2].clone())
    };

    // 1) Reachable default pose: all 0.0 mm -> T shows 0.0 mm and "both" label/caption.
    {
        let a = h.state().as_ref().unwrap();
        let form = a.form().unwrap();
        let gap = form.field("pose_gap").unwrap();
        assert_eq!(gap.label, lang.t("diagram.posture.gap_row_both"));
        assert_eq!(gap.value, "0 mm");
    }
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("diagram", "posture")).with('T')));
    h.run();
    assert!(h.query_by_label(lang.t("diagram.posture.pose_gap")).is_some(), "reachable T shows both-contacts caption");

    // 2) Unequal gaps where right knee > elbow > 0: T must show right knee's exact gap,
    // label it as right pedal, and show the right-pedal caption (not handlebar).
    {
        let a = h.state_mut().as_mut().unwrap();
        set(a, "phase_deg", "270");
        set(a, "thigh_mm", "260");
        set(a, "shank_mm", "250");
        set(a, "upper_arm_mm", "220");
        set(a, "forearm_mm", "200");
        a.form_action("phase");
    }
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("diagram", "posture")).with('T')));
    h.run();
    {
        let a = h.state().as_ref().unwrap();
        let (right_gap, _left_gap, arm_gap) = table_gaps(a);
        assert_ne!(right_gap, "0 mm");
        assert_ne!(arm_gap, "0 mm");
        assert_ne!(right_gap, arm_gap, "must exercise unequal knee vs elbow gaps");
        let form = a.form().unwrap();
        let gap = form.field("pose_gap").unwrap();
        assert_eq!(gap.value, right_gap, "T must match right-knee gap");
        assert_eq!(gap.label, lang.t("diagram.posture.gap_row_pedal_right"));
    }
    assert!(h.query_by_label(lang.t("diagram.posture.pose_gap_pedal_right")).is_some(), "T caption names right pedal");
    assert!(h.query_by_label(lang.t("diagram.posture.pose_gap_bar")).is_none(), "T must not show handlebar caption");

    // 3) Unequal gaps where elbow > knees: T must show elbow's exact gap, label it as
    // handlebar, and show the handlebar caption.
    {
        let a = h.state_mut().as_mut().unwrap();
        set(a, "thigh_mm", "450");
        set(a, "shank_mm", "430");
        set(a, "upper_arm_mm", "200");
        set(a, "forearm_mm", "180");
        a.form_action("phase");
    }
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("diagram", "posture")).with('T')));
    h.run();
    {
        let a = h.state().as_ref().unwrap();
        let (right_gap, _left_gap, arm_gap) = table_gaps(a);
        assert_ne!(arm_gap, "0 mm");
        assert_ne!(arm_gap, right_gap, "must exercise unequal elbow > knee gaps");
        let form = a.form().unwrap();
        let gap = form.field("pose_gap").unwrap();
        assert_eq!(gap.value, arm_gap, "T must match handlebar/elbow gap");
        assert_eq!(gap.label, lang.t("diagram.posture.gap_row_bar"));
    }
    assert!(h.query_by_label(lang.t("diagram.posture.pose_gap_bar")).is_some(), "T caption names handlebar");
}

#[test]
fn varia_off_disables_the_four_pitch_inputs_and_restores_their_drafts() {
    // E5: with Varia off, the four phase/tilt inputs are disabled; toggling it
    // on brings them back with what was typed; Apply commits once.
    let mut app = app();
    app.open_command("posture");
    // The fixture saves no foot_motion: Varia starts off and the pitch inputs
    // are disabled.
    let form = app.form().unwrap();
    let vary = form.field("vary_pitch").expect("vary_pitch");
    assert_eq!(vary.value, "false", "fixture saves no foot_motion");
    for key in ["phase_a_deg", "pitch_a_deg", "phase_b_deg", "pitch_b_deg"] {
        assert!(!form.field(key).expect(key).enabled, "{key} disabled while Varia is off");
    }
    // The independent pedal phase stays available.
    assert!(form.field("phase_deg").expect("phase_deg").enabled, "phase_deg stays enabled");
    // Turn Varia on: the pitch inputs enable.
    app.choose_form_selector("vary_pitch", "true".into());
    let form = app.form().unwrap();
    for key in ["phase_a_deg", "pitch_a_deg", "phase_b_deg", "pitch_b_deg"] {
        assert!(form.field(key).expect(key).enabled, "{key} enabled while Varia is on");
    }
    // Type a draft into Fase B, then turn Varia off: the field disables but keeps the draft.
    set(&mut app, "phase_b_deg", "271");
    app.choose_form_selector("vary_pitch", "false".into());
    let form = app.form().unwrap();
    for key in ["phase_a_deg", "pitch_a_deg", "phase_b_deg", "pitch_b_deg"] {
        assert!(!form.field(key).expect(key).enabled, "{key} disabled again");
    }
    // Turn Varia back on: the typed draft returns.
    app.choose_form_selector("vary_pitch", "true".into());
    let form = app.form().unwrap();
    for key in ["phase_a_deg", "pitch_a_deg", "phase_b_deg", "pitch_b_deg"] {
        assert!(form.field(key).expect(key).enabled, "{key} enabled again");
    }
    let panel = app.panel().unwrap();
    let idx = panel.draft_keys.iter().position(|k| k == "phase_b_deg").unwrap();
    assert_eq!(panel.draft[idx].trim(), "271", "typed draft survives the off/on round trip");
    // Apply commits once.
    let steps = app.doc().history.steps().len();
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    assert_eq!(app.doc().history.steps().len(), steps + 1, "one undo step");
}

#[test]
fn varia_off_apply_keeps_the_saved_foot_motion() {
    // E5: with Varia off, Apply writes foot_motion null and does not commit the
    // disabled fields' drafts; the saved JSON changes only by the toggle.
    let mut app = app();
    app.open_command("posture");
    // Turn Varia on, type a pitch value, then turn Varia off again.
    app.choose_form_selector("vary_pitch", "true".into());
    set(&mut app, "phase_b_deg", "271");
    app.choose_form_selector("vary_pitch", "false".into());
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    let doc = &app.doc().document;
    assert!(doc["rider"]["configuration"]["foot_motion"].is_null(), "Varia off writes null foot_motion");
}

#[test]
fn unmounted_posture_names_the_missing_part_and_offers_its_setup() {
    // E6: a project without a drivetrain shows the missing part and one button
    // that opens Configura.
    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false);
    let mut doc = equipped();
    doc["drivetrain"] = Value::Null;
    doc["rider"] = Value::Null;
    assert!(app.load(doc, None, "opened", true));
    app.open_command("posture");
    let form = app.form().unwrap();
    let button = form.field("open_setup").expect("setup button");
    assert!(button.label.contains("Configura") || button.label.contains("Open"), "button names the setup panel: {}", button.label);
    // The note names the missing part.
    assert!(form.notes.iter().any(|n| n.contains("drivetrain")), "note names the drivetrain: {:?}", form.notes);
}

#[test]
fn unmounted_shoes_offers_configura() {
    // E6: shoes without a drivetrain offer one button that opens Configura.
    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false);
    let mut doc = equipped();
    doc["drivetrain"] = Value::Null;
    assert!(app.load(doc, None, "opened", true));
    app.open_command("shoes");
    let form = app.form().unwrap();
    let button = form.field("open_setup").expect("setup button");
    assert!(button.label.contains("Configura") || button.label.contains("Open"), "button names Configura: {}", button.label);
}
