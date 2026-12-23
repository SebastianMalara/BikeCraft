//! Integration & regression tests for SC2-6 (Intestature) and SC2-7 (Passaggio cavi).

use bikecraft_egui::app::{BikeCraftApp, Screen};
use bikecraft_egui::forms::{Kind, miter_angle_deg, miter_quarter_words, miter_quarter_words_for_joint, officina};
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::io::Action;
use bikecraft_egui::settings::Settings;
use egui::{Key, Modifiers, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

const ALL_LANGS: [Lang; 6] = [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt];

fn harness_in(size: Vec2, lang: Lang) -> Harness<'static, Option<BikeCraftApp>> {
    let settings = Settings { lang, ..Settings::default() };
    let mut h = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        move |ui, app: &mut Option<BikeCraftApp>| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
            app.ui(ui);
        },
        None,
    );
    h.step();
    h
}

fn app<'a>(h: &'a mut Harness<'static, Option<BikeCraftApp>>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn settle(h: &mut Harness<'static, Option<BikeCraftApp>>) {
    for _ in 0..5 {
        h.step();
    }
}

fn steps(a: &BikeCraftApp) -> usize {
    a.doc().history.steps().len()
}

fn compute_miter(a: &mut BikeCraftApp, cmd: &'static str, joint: &str) {
    a.open_command(cmd);
    a.form_select("joint", joint.into());
    a.form_action("compute");
    for _ in 0..40 {
        let _ = a.form();
        if officina::miter_preview_svg(a).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

// ----- SC2-6: Intestature ----------------------------------------------------------------------

#[test]
fn miter_schematic_before_compute_and_pack_first_landing() {
    let mut h = harness_in(Vec2::new(1440.0, 900.0), Lang::It);
    app(&mut h).open_sample();
    settle(&mut h);

    // Progetto -> Tubi -> Intestature opens directly on joint study with miter_joint diagram.
    app(&mut h).open_command("miters");
    settle(&mut h);
    let form = app(&mut h).form().unwrap();
    assert_eq!(form.diagram, Some("miter_joint"));
    assert_eq!(form.field("joint").unwrap().letter, Some('T'));
    assert!(bikecraft_egui::form_ui::panel_has_drawing(app(&mut h)));

    // Head joint exposes A/B study diameters linked to the diagram.
    app(&mut h).form_select("joint", "top_head".into());
    settle(&mut h);
    let form = app(&mut h).form().unwrap();
    assert_eq!(form.field("head_lower").unwrap().letter, Some('A'));
    assert_eq!(form.field("head_upper").unwrap().letter, Some('B'));

    // Disegno -> Esporta -> export_miter_pack lands pack-first with study folded.
    app(&mut h).close_panel();
    app(&mut h).open_command("export_miter_pack");
    settle(&mut h);
    let form = app(&mut h).form().unwrap();
    assert_eq!(form.diagram, None, "pack-first hides joint study diagram while folded");
    assert!(form.field("pack").is_some());
    assert_eq!(form.field("toggle_study").unwrap().label, app(&mut h).lang().t("diagram.miter_joint.study_open"));
    assert_ne!(form.field("toggle_study").unwrap().label, "?");
    assert_eq!(form.fields.iter().filter(|f| f.key == "paper").count(), 1);
    assert!(
        form.fields.iter().any(|f| f.kind == Kind::Heading && f.label == app(&mut h).lang().t("diagram.miter_joint.pack_heading")),
        "pack-first shows dedicated heading"
    );

    // Expanding single-joint study shows miter_joint without duplicating paper selector.
    app(&mut h).form_action("toggle_study");
    settle(&mut h);
    let form = app(&mut h).form().unwrap();
    assert_eq!(form.diagram, Some("miter_joint"));
    assert_eq!(form.field("toggle_study").unwrap().label, app(&mut h).lang().t("diagram.miter_joint.study_hide"));
    assert_eq!(form.fields.iter().filter(|f| f.key == "paper").count(), 1);
}

#[test]
fn miter_precompute_angle_matches_core_template_within_tenth_degree() {
    let mut h = harness_in(Vec2::new(1440.0, 900.0), Lang::It);
    app(&mut h).open_sample();
    settle(&mut h);
    let a = app(&mut h);
    let scene = a.doc().drawing.scene.clone();
    let doc = a.doc().document.clone();
    for joint in ["seat_bb", "top_head", "down_head", "down_bb", "top_seat"] {
        let pre = miter_angle_deg(&scene, joint).unwrap_or_else(|| panic!("missing pre-compute angle for {joint}"));
        let report = a.engine.query("frame.miter", json!({"document": doc, "joint": joint, "template_language": "it"})).unwrap();
        let vec3 = |v: &Value| [v[0].as_f64().unwrap(), v[1].as_f64().unwrap(), v[2].as_f64().unwrap()];
        let inward = vec3(&report["source"]["inward_axis"]);
        let s = vec3(&report["target"]["start_mm"]);
        let e = vec3(&report["target"]["end_mm"]);
        let t = [e[0] - s[0], e[1] - s[1], e[2] - s[2]];
        let tl = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
        let il = (inward[0] * inward[0] + inward[1] * inward[1] + inward[2] * inward[2]).sqrt();
        let dot = (inward[0] * t[0] + inward[1] * t[1] + inward[2] * t[2]) / (il * tl);
        let actual = dot.abs().min(1.0).acos().to_degrees();
        assert!((pre - actual).abs() <= 0.1, "{joint}: pre-compute angle {pre:.3}° disagrees with core {actual:.3}°");
    }
}

#[test]
fn miter_schematic_reference_words_match_template_svg_across_families_and_languages() {
    let engine = bikecraft_egui::engine::Engine::new().unwrap();
    let doc = engine.new_project("road", "it").unwrap();
    let scene = engine.side(&doc, "it").unwrap().scene;
    let doc = engine
        .operation(
            "assembly.accessories",
            json!({"document": doc, "mounts": [{"id": "attacco-1", "tube": "seat_tube", "equipment": "bosses", "count": 2, "reference": "start", "distance_mm": 130, "clock_deg": -90, "spacing_mm": 64, "boss_diameter_mm": 10, "boss_height_mm": 6}]}),
        )
        .unwrap();
    let doc = engine
        .set_fields(
            &doc,
            &scene,
            &[(
                "gussets",
                json!([{"id": "down_head", "joint": "down_head", "form": "plate", "length_mm": 60, "height_mm": 40, "thickness_mm": 1.2, "outline": "triangle"}]),
            )],
            false,
        )
        .unwrap();

    for lang in ALL_LANGS {
        let [q0, q1, q2, q3, q4] = miter_quarter_words(lang);
        for joint in ["seat_bb", "top_head", "down_bb"] {
            let report = engine.query("frame.miter", json!({"document": doc, "joint": joint, "template_language": lang.code()})).unwrap();
            let svg = report["template_svg"].as_str().unwrap();
            for word in [&q0, &q1, &q2, &q3, &q4] {
                assert!(svg.contains(word.as_str()), "{lang:?} {joint}: schematic word {word:?} missing from template_svg");
            }
            if joint == "seat_bb" {
                let plane = lang.t("diagram.miter_joint.seat_bb_plane");
                assert!(svg.contains(plane), "{lang:?} seat_bb: plane line {plane:?} missing from template_svg");
            }
        }
        // Drill wrap family shares the same 0° top seam & quarter words.
        let drill =
            engine.query("frame.miter", json!({"document": doc, "joint": "drill:seat_tube", "template_language": lang.code()})).unwrap();
        if let Some(svg) = drill["template_svg"].as_str() {
            assert!(svg.contains(q0.as_str()), "{lang:?} drill:seat_tube: {q0:?} missing from template_svg");
        }
        // Gusset pattern family returns a valid template_svg.
        let gusset =
            engine.query("frame.miter", json!({"document": doc, "joint": "gusset:down_head", "template_language": lang.code()})).unwrap();
        assert!(gusset["template_svg"].as_str().is_some(), "{lang:?} gusset template_svg present");
    }
}

#[test]
fn miter_zoom_modal_esc_closes_only_zoom_and_frame_bag_preview_height_unchanged() {
    let mut h = harness_in(Vec2::new(1440.0, 900.0), Lang::It);
    app(&mut h).open_sample();
    settle(&mut h);
    compute_miter(app(&mut h), "miters", "seat_bb");
    settle(&mut h);

    // Open zoom modal via action button.
    let zoom_label = app(&mut h).lang().t("diagram.miter_joint.zoom_open").to_string();
    assert!(app(&mut h).form().unwrap().field("zoom_preview").unwrap().enabled);
    app(&mut h).form_action("zoom_preview");
    settle(&mut h);
    assert_eq!(app(&mut h).panel().unwrap().sel.get("preview_zoom").map(String::as_str), Some("true"));

    // Pressing Esc closes ONLY the zoom lightbox; Intestature panel stays open!
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(app(&mut h).panel().is_some(), "Intestature panel must stay open after Esc closes zoom");
    assert_eq!(app(&mut h).panel().unwrap().cmd, "miters");
    assert!(!app(&mut h).panel().unwrap().sel.contains_key("preview_zoom"), "zoom must close on Esc");
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Button, &zoom_label).is_some());

    // MUST 8 regression: Dima borsa telaio (frame_bag) preview height remains 220.0.
    let doc = app(&mut h).doc().document.clone();
    let doc = app(&mut h)
        .engine
        .operation(
            "assembly.cargo",
            json!({"document": doc, "changes": {"frame_bag": {"width_mm": 64, "gap_mm": 12, "offset_x_mm": 0, "offset_z_mm": 0, "outline_mm": null, "area_percent": null}}}),
        )
        .unwrap();
    assert!(app(&mut h).load(doc, None, "bag", false));
    app(&mut h).open_command("frame_bag");
    for _ in 0..30 {
        settle(&mut h);
        if app(&mut h).form().is_some_and(|f| f.field("template").is_some()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    if let Some(field) = app(&mut h).form().unwrap().field("template") {
        let Kind::Svg { height, .. } = field.kind else { panic!("expected Kind::Svg") };
        assert!((height - 220.0).abs() < 1e-3, "frame_bag preview height must stay 220.0, got {height}");
    }
}

#[test]
fn miter_zoom_close_button_visible_at_phone_390x844() {
    let mut h = harness_in(Vec2::new(390.0, 844.0), Lang::It);
    app(&mut h).open_sample();
    settle(&mut h);
    compute_miter(app(&mut h), "miters", "seat_bb");
    settle(&mut h);
    app(&mut h).form_action("zoom_preview");
    settle(&mut h);
    let close_label = app(&mut h).lang().t("common.close").to_string();
    let visible = h.query_all_by_role_and_label(egui::accesskit::Role::Button, &close_label).any(|btn| {
        let r = btn.rect();
        r.height() >= 24.0 && r.max.x <= 390.0 && r.max.y <= 844.0
    });
    assert!(visible, "Chiudi must be >= 24pt and inside 390x844");
}

// ----- SC2-7: Passaggio cavi -------------------------------------------------------------------

#[test]
fn routing_segmented_switch_fits_all_languages_and_arrow_keys_work() {
    for lang in ALL_LANGS {
        let mut h = harness_in(Vec2::new(1440.0, 900.0), lang);
        app(&mut h).open_sample();
        settle(&mut h);
        app(&mut h).open_command("routing");
        settle(&mut h);
        let tabs: Vec<String> =
            ["tab_lines", "tab_boss", "tab_steering"].into_iter().map(|k| lang.t(&format!("diagram.routing.{k}")).to_string()).collect();
        let mut rects = Vec::new();
        for label in &tabs {
            let n = h.get_by_role_and_label(egui::accesskit::Role::RadioButton, label);
            let r = n.rect();
            assert!(r.height() >= 24.0, "{lang:?} tab {label:?} height < 24pt: {r:?}");
            rects.push(r);
        }
        let total_w = rects.last().unwrap().max.x - rects.first().unwrap().min.x;
        assert!(total_w <= 276.0, "{lang:?}: 3-way switch width {total_w:.1}pt exceeds 276pt");
        // Verify arrow keys navigate across all 3 segments.
        if lang == Lang::It {
            let first = h.get_by_role_and_label(egui::accesskit::Role::RadioButton, &tabs[0]);
            first.click();
            settle(&mut h);
            let id = egui::Id::NULL.with(("form-field", "view")).with(&tabs[0]);
            h.ctx.memory_mut(|m| m.request_focus(id));
            settle(&mut h);
            h.key_press_modifiers(Modifiers::NONE, Key::ArrowRight);
            settle(&mut h);
            assert_eq!(app(&mut h).panel().unwrap().sel.get("view").map(String::as_str), Some("boss"));
            h.key_press_modifiers(Modifiers::NONE, Key::End);
            settle(&mut h);
            assert_eq!(app(&mut h).panel().unwrap().sel.get("view").map(String::as_str), Some("steering"));
            h.key_press_modifiers(Modifiers::NONE, Key::Home);
            settle(&mut h);
            assert_eq!(app(&mut h).panel().unwrap().sel.get("view").map(String::as_str), Some("lines"));
        }
    }

    // Post-check 1: existing 2-way Switch (references in telaio.rs) also gains Left/Right arrow keys.
    let mut h = harness_in(Vec2::new(1440.0, 900.0), Lang::It);
    app(&mut h).open_sample();
    settle(&mut h);
    app(&mut h).open_command("references");
    settle(&mut h);
    let ground = app(&mut h).lang().t("geometry.reference.ground").to_string();
    assert!(!app(&mut h).reference_frame);
    let id = egui::Id::NULL.with(("form-field", "reference")).with(&ground);
    h.ctx.memory_mut(|m| m.request_focus(id));
    settle(&mut h);
    h.key_press_modifiers(Modifiers::NONE, Key::ArrowRight);
    settle(&mut h);
    assert!(app(&mut h).reference_frame, "ArrowRight on 2-way Switch should switch ground -> frame");
}

#[test]
fn routing_boss_direct_add_matches_borracce_and_handoff_requires_apply() {
    let mut h1 = harness_in(Vec2::new(1440.0, 900.0), Lang::It);
    let mut h2 = harness_in(Vec2::new(1440.0, 900.0), Lang::It);
    app(&mut h1).open_sample();
    app(&mut h2).open_sample();
    settle(&mut h1);
    settle(&mut h2);

    // Compare mount created by Borracce › Aggiungi vs Boss access › Aggiungi attacco borraccia (empty project).
    app(&mut h1).open_command("bottles");
    app(&mut h1).form_action("add");
    let borracce_mount = app(&mut h1).doc().document["accessories"][0].clone();

    app(&mut h2).open_command("routing");
    app(&mut h2).form_select("view", "boss".into());
    app(&mut h2).form_action("add_bottle_mount");
    let boss_mount = app(&mut h2).doc().document["accessories"][0].clone();
    assert_eq!(boss_mount, borracce_mount, "default mount must match Borracce › Aggiungi identically");

    // Pending note is shown while unapplied.
    assert!(app(&mut h2).staged_panel());
    assert!(app(&mut h2).form().unwrap().field("session_pending").is_some());

    // Post-check 3: if apply_panel() fails in "Modifica in Borracce", stay in panel with error shown.
    {
        app(&mut h2).form_select("view", "lines".into());
        app(&mut h2).form_action("add_guide");
        let idx = app(&mut h2).form().unwrap().fields.iter().position(|f| f.key == "g.length_mm").unwrap();
        let orig = app(&mut h2).panel().unwrap().draft[idx].clone();
        app(&mut h2).panel_mut().unwrap().draft[idx] = "not-a-number".into();
        app(&mut h2).form_action("edit_bottles");
        app(&mut h2).answer_pending(Some(true));
        settle(&mut h2);
        assert_eq!(app(&mut h2).panel().unwrap().cmd, "routing", "must stay in routing on apply error");
        assert!(app(&mut h2).panel().unwrap().error.is_some(), "error must be displayed");
        app(&mut h2).panel_mut().unwrap().draft[idx] = orig;
        app(&mut h2).answer_pending(None);
        app(&mut h2).panel_mut().unwrap().error = None;
        app(&mut h2).form_action("remove_item");
        app(&mut h2).form_select("view", "boss".into());
    }

    // Clicking "Modifica in Borracce" applies the session first (1 named step), then opens Borracce on attacco-1!
    let start_steps = steps(app(&mut h2));
    app(&mut h2).form_action("edit_bottles");
    assert_eq!(app(&mut h2).panel().unwrap().cmd, "routing");
    app(&mut h2).answer_pending(Some(true));
    settle(&mut h2);
    assert_eq!(app(&mut h2).panel().unwrap().cmd, "bottles");
    assert_eq!(app(&mut h2).panel().unwrap().sel.get("mount").map(String::as_str), Some("attacco-1"));
    assert_eq!(app(&mut h2).doc().document["accessories"].as_array().unwrap().len(), 1);
    assert_eq!(steps(app(&mut h2)), start_steps + 1, "confirming the handoff commits one history step");

    // Post-check 4: project that ALREADY has attacco-1 allocates attacco-2 matching Borracce › Aggiungi.
    app(&mut h1).form_select("mount", String::new());
    app(&mut h1).form_action("add");
    let second_borracce = app(&mut h1).doc().document["accessories"][1].clone();

    app(&mut h2).open_command("routing");
    app(&mut h2).form_select("view", "boss".into());
    app(&mut h2).form_action("add_bottle_mount");
    let second_boss = app(&mut h2).doc().document["accessories"][1].clone();
    assert_eq!(second_boss["id"], "attacco-2");
    assert_eq!(second_boss, second_borracce, "attacco-2 must match Borracce › Aggiungi identically");
}

#[test]
fn routing_steering_direct_add_guide_only_fallback_and_plot() {
    let mut h = harness_in(Vec2::new(1440.0, 900.0), Lang::It);
    app(&mut h).open_sample();
    settle(&mut h);
    app(&mut h).open_command("routing");
    app(&mut h).form_select("view", "steering".into());
    settle(&mut h);
    assert_eq!(app(&mut h).form().unwrap().diagram, Some("cable_steering"));
    assert!(app(&mut h).form().unwrap().field("add_steering_route").is_some());

    // Direct add creates a 3-point route while staying in steering view, ready to run immediately!
    app(&mut h).form_action("add_steering_route");
    settle(&mut h);
    assert_eq!(app(&mut h).panel().unwrap().sel.get("view").map(String::as_str), Some("steering"));
    let form = app(&mut h).form().unwrap();
    assert_eq!(form.field("s.from_deg").unwrap().letter, Some('A'));
    assert_eq!(form.field("s.to_deg").unwrap().letter, Some('B'));
    assert_eq!(form.field("s.step_deg").unwrap().letter, Some('C'));

    app(&mut h).form_action("run_steering");
    settle(&mut h);
    let form = app(&mut h).form().unwrap();
    assert!(form.field("steering_plot").is_some(), "steering_plot must render after run_steering");
    let raw_report = app(&mut h).panel().unwrap().sel.get("steer.report").expect("steer.report present");
    let report: Value = serde_json::from_str(raw_report).unwrap();
    assert!(!report["routes"][0]["poses"].as_array().unwrap().is_empty());

    // SHOULD 2: guide-only route triggers go_to_route shortcut.
    let mut doc = app(&mut h).doc().document.clone();
    doc["cables"] = json!({
        "guides": [{"id": "g1", "kind": "guide", "tube": "down_tube", "reference": "start", "distance_mm": 120, "clock_deg": 0, "length_mm": 12, "width_mm": 5, "channels": 1, "stand_off_mm": 1},
                   {"id": "g2", "kind": "guide", "tube": "down_tube", "reference": "start", "distance_mm": 260, "clock_deg": 0, "length_mm": 12, "width_mm": 5, "channels": 1, "stand_off_mm": 1}],
        "routes": [{"id": "p-fixed", "purpose": "rear_shift", "diameter_mm": 4, "bend_radius_mm": 30, "waypoints": [{"guide": "g1", "channel": 1}, {"guide": "g2", "channel": 1}]}]
    });
    assert!(app(&mut h).load(doc, None, "fixed-only", false));
    app(&mut h).open_command("routing");
    app(&mut h).form_select("view", "steering".into());
    settle(&mut h);
    assert!(app(&mut h).form().unwrap().field("go_to_route").is_some());
    app(&mut h).form_action("go_to_route");
    assert_eq!(app(&mut h).panel().unwrap().sel.get("view").map(String::as_str), Some("lines"));
    assert_eq!(app(&mut h).panel().unwrap().sel.get("item").map(String::as_str), Some("r:p-fixed"));
}

#[test]
fn pending_navigation_labels_the_action_that_keeps_the_preview() {
    for lang in ALL_LANGS {
        let mut h = harness_in(Vec2::new(390.0, 844.0), lang);
        let a = app(&mut h);
        a.new_from_starter("blank");
        a.open_command("chainstays");
        a.form_instant("per_side", "true");
        assert!(a.staged_panel());
        a.open_command("seatstays");
        settle(&mut h);
        h.get_by_role_and_label(egui::Role::Button, lang.t("panel.stay")).click();
        settle(&mut h);
        let a = app(&mut h);
        assert_eq!(a.panel().map(|p| p.cmd), Some("chainstays"));
        assert!(a.pending_cmd.is_none() && a.staged_panel());
        a.open_command("seatstays");
        settle(&mut h);
        h.key_press(Key::Escape);
        settle(&mut h);
        let a = app(&mut h);
        assert_eq!(a.panel().map(|p| p.cmd), Some("chainstays"));
        assert!(a.pending_cmd.is_none() && a.staged_panel());
    }
}

#[test]
fn routing_row_actions_reveal_the_invalid_field_without_changing_the_project() {
    for size in [Vec2::new(1440.0, 900.0), Vec2::new(390.0, 844.0)] {
        let mut h = harness_in(size, Lang::It);
        let a = app(&mut h);
        a.open_sample();
        a.open_command("routing");
        a.form_action("add_guide");
        assert!(a.apply_panel());
        a.settings.flags.insert("diagram_open_routing".into(), false);
        settle(&mut h);
        let a = app(&mut h);
        let index = a.panel().unwrap().draft_keys.iter().position(|key| key == "g.distance_mm").unwrap();
        let baseline = a.doc().document.clone();
        let history = steps(a);
        let selection = a.panel().unwrap().sel.clone();
        a.panel_mut().unwrap().draft[index].clear();
        for action in ["add_route", "add_guide", "remove_item"] {
            app(&mut h).form_action(action);
            settle(&mut h);
            let a = app(&mut h);
            assert_eq!(a.doc().document, baseline);
            assert_eq!(steps(a), history);
            assert_eq!(a.panel().unwrap().sel, selection);
            assert!(a.panel().unwrap().draft[index].is_empty());
            let panel = a.probe.layout.unwrap().params.unwrap();
            let field = h.get_by_role_and_label(egui::Role::TextInput, "Distanza lungo il tubo");
            assert!(field.is_focused(), "{size:?} {action}");
            assert!(field.rect().bottom() <= panel.bottom() - bikecraft_ui_kit::panels::FOOTER_HEIGHT, "{size:?} {action}");
        }
    }
}

#[test]
fn routing_discard_preserves_history_on_each_exit_path() {
    // Test all 6 exit paths (MUST 1): Annulla/×/Esc, command switch, tab switch, Home.
    for path in ["annulla", "esc", "command", "tab", "home", "apply_keeps"] {
        let mut h = harness_in(Vec2::new(1440.0, 900.0), Lang::It);
        app(&mut h).open_sample();
        if path == "tab" {
            app(&mut h).new_from_starter("road");
        }
        settle(&mut h);
        let base_doc = app(&mut h).doc().document.clone();
        let base_steps = steps(app(&mut h));
        app(&mut h).open_command("routing");
        app(&mut h).form_action("add_guide");
        app(&mut h).form_action("add_route");
        settle(&mut h);
        assert!(app(&mut h).staged_panel());
        assert_eq!(app(&mut h).doc().document["cables"]["guides"].as_array().unwrap().len(), 1);
        assert_eq!(app(&mut h).doc().document["cables"]["routes"].as_array().unwrap().len(), 1);

        match path {
            "annulla" => {
                h.get_by_role_and_label(egui::Role::Button, "Annulla").click();
                settle(&mut h);
                assert_eq!(app(&mut h).doc().document, base_doc, "Annulla must revert");
                assert_eq!(steps(app(&mut h)), base_steps, "no leftover history step");
                assert!(!app(&mut h).doc().history.can_redo(), "no redo ghost");
            }
            "esc" => {
                // Simulate pointer click on Aggiungi guida (clears widget focus inside card, post-check MUST 1).
                h.ctx.memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
                settle(&mut h);
                h.key_press(Key::Escape);
                settle(&mut h);
                assert!(app(&mut h).pending_cmd.is_some());
                app(&mut h).answer_pending(Some(false));
                assert!(app(&mut h).panel().is_none(), "Discard closes Passaggio cavi");
                assert_eq!(app(&mut h).doc().document, base_doc, "Esc must revert");
                assert_eq!(steps(app(&mut h)), base_steps);
            }
            "command" => {
                app(&mut h).open_command("material");
                app(&mut h).answer_pending(Some(false));
                assert_eq!(app(&mut h).panel().unwrap().cmd, "material");
                assert_eq!(app(&mut h).doc().document, base_doc, "command switch must revert unapplied additions");
                assert_eq!(steps(app(&mut h)), base_steps);
            }
            "tab" => {
                app(&mut h).switch_to(0);
                app(&mut h).answer_pending(Some(false));
                app(&mut h).switch_to(1);
                assert_eq!(app(&mut h).doc().document, base_doc, "tab switch must revert unapplied additions");
                assert_eq!(steps(app(&mut h)), base_steps);
            }
            "home" => {
                let ctx = h.ctx.clone();
                app(&mut h).run(Action::Home, &ctx);
                app(&mut h).answer_pending(Some(false));
                assert_eq!(app(&mut h).screen, Screen::Home);
                assert_eq!(app(&mut h).doc().document, base_doc, "Home must revert unapplied additions");
                assert_eq!(steps(app(&mut h)), base_steps);
            }
            "apply_keeps" => {
                assert!(app(&mut h).apply_panel());
                assert!(!app(&mut h).staged_panel());
                assert!(app(&mut h).form().unwrap().field("session_pending").is_none());
                assert_eq!(steps(app(&mut h)), base_steps + 1, "one single history step after Apply");
                let detail = &app(&mut h).doc().history.steps().last().unwrap().detail;
                assert!(!detail.is_empty(), "history chip must name the additions");
                app(&mut h).dismiss_panel();
                assert_eq!(app(&mut h).doc().document["cables"]["guides"].as_array().unwrap().len(), 1);
                assert_eq!(app(&mut h).doc().document["cables"]["routes"].as_array().unwrap().len(), 1);
            }
            _ => unreachable!(),
        }
    }

    // Re-review MUST 2: add guide -> top-bar Undo -> Annulla leaves document & redo stack unchanged.
    let mut h = harness_in(Vec2::new(1440.0, 900.0), Lang::It);
    app(&mut h).open_sample();
    settle(&mut h);
    app(&mut h).open_command("routing");
    app(&mut h).form_action("add_guide");
    assert!(app(&mut h).apply_panel());
    let ctx = h.ctx.clone();
    app(&mut h).run(Action::Undo, &ctx);
    let base_doc = app(&mut h).doc().document.clone();
    assert!(app(&mut h).doc().history.can_redo(), "Undo leaves redo available");
    let steps_after_undo = steps(app(&mut h));
    app(&mut h).form_action("add_guide");
    app(&mut h).run(Action::Undo, &ctx);
    assert!(app(&mut h).staged_panel(), "Undo waits for the pending preview");
    app(&mut h).close_panel();
    assert_eq!(app(&mut h).doc().document, base_doc, "Annulla after Undo must not restore stale doc");
    assert_eq!(steps(app(&mut h)), steps_after_undo, "Annulla after Undo must preserve redo stack");
    assert!(app(&mut h).doc().history.can_redo(), "redo stack unchanged");

    // Post-check 2 MUST 1: Esc inside command-search or a number field with an unapplied addition
    // must ONLY leave the text field (panel stays open and addition survives); a second Esc reverts & closes.
    for focus_id in [egui::Id::NULL.with("command-search"), egui::Id::NULL.with(("form-field", "g.distance_mm"))] {
        let mut h = harness_in(Vec2::new(1440.0, 900.0), Lang::It);
        app(&mut h).open_sample();
        settle(&mut h);
        let base_doc = app(&mut h).doc().document.clone();
        let base_steps = steps(app(&mut h));
        app(&mut h).open_command("routing");
        settle(&mut h);
        app(&mut h).form_action("add_guide");
        settle(&mut h);
        h.ctx.memory_mut(|m| m.request_focus(focus_id));
        settle(&mut h);
        assert!(h.ctx.egui_wants_keyboard_input(), "text field {focus_id:?} must hold keyboard focus");
        // First Esc: leaves the text field only, Passaggio cavi & unapplied guide stay intact!
        h.key_press(Key::Escape);
        settle(&mut h);
        assert!(app(&mut h).panel().is_some(), "first Esc in {focus_id:?} must NOT close Passaggio cavi");
        assert!(app(&mut h).staged_panel(), "first Esc in {focus_id:?} must keep unapplied addition");
        assert_eq!(app(&mut h).doc().document["cables"]["guides"].as_array().unwrap().len(), 1);
        assert!(!h.ctx.egui_wants_keyboard_input(), "first Esc must leave {focus_id:?}");
        // Second Esc (no text field focused): reverts and closes cleanly.
        h.key_press(Key::Escape);
        settle(&mut h);
        assert!(app(&mut h).pending_cmd.is_some());
        app(&mut h).answer_pending(Some(false));
        assert!(app(&mut h).panel().is_none(), "Discard closes Passaggio cavi");
        assert_eq!(app(&mut h).doc().document, base_doc, "second Esc must revert unapplied addition");
        assert_eq!(steps(app(&mut h)), base_steps);
    }
}

#[test]
fn miter_paper_inset_quarter_positions_match_template_svg_per_joint() {
    let mut h = harness_in(Vec2::new(1440.0, 900.0), Lang::It);
    app(&mut h).open_sample();
    settle(&mut h);
    let sample_doc = app(&mut h).doc().document.clone();
    let sample_scene = app(&mut h).doc().drawing.scene.clone();
    let sample_joints: Vec<String> = officina::miter_joints(app(&mut h)).into_iter().map(|(id, _)| id).collect();
    assert!(sample_joints.len() >= 14, "expected all sample project joints (main, stays, dropouts, bridges), got {sample_joints:?}");

    let engine = bikecraft_egui::engine::Engine::new().unwrap();
    let road_doc = engine.new_project("road", "it").unwrap();
    let road_scene = engine.side(&road_doc, "it").unwrap().scene;
    let road_joints: Vec<String> = ["seat_bb", "top_head", "down_head", "down_bb", "top_seat"].into_iter().map(str::to_owned).collect();

    let mut checked = 0usize;
    for (project_name, doc, scene, joints) in
        [("sample", &sample_doc, &sample_scene, &sample_joints), ("road", &road_doc, &road_scene, &road_joints)]
    {
        for joint in joints {
            let Ok(report) = engine.query("frame.miter", json!({"document": doc, "joint": joint, "template_language": "it"})) else {
                continue;
            };
            let Some(svg) = report["template_svg"].as_str() else { continue };
            // Parse the top row of quarter <text x="..." y="...">word</text> labels sorted left-to-right by x.
            // Narrow wraps step odd quarters up by 4.5 mm (y ~ 53.5 vs 58.0), so y in 40..90 captures all 5 top-row labels.
            let mut found: Vec<(f64, f64, String)> = Vec::new();
            for part in svg.split("<text ").skip(1) {
                let Some((attrs, rest)) = part.split_once('>') else { continue };
                let Some((txt, _)) = rest.split_once("</text>") else { continue };
                if !matches!(txt, "ALTO" | "ALTO 0°" | "SX" | "BASSO" | "DX" | "ANT" | "POST") {
                    continue;
                }
                let parse_attr = |k: &str| {
                    attrs.split_once(&format!("{k}=\"")).and_then(|(_, t)| t.split_once('"')).and_then(|(v, _)| v.parse::<f64>().ok())
                };
                if let (Some(x), Some(y)) = (parse_attr("x"), parse_attr("y")) {
                    found.push((x, y, txt.to_owned()));
                }
            }
            let mut top_row: Vec<(f64, String)> =
                found.into_iter().filter(|(_, y, _)| *y > 40.0 && *y < 90.0).map(|(x, _, w)| (x, w)).collect();
            top_row.sort_by(|a, b| a.0.total_cmp(&b.0));
            let template_order: Vec<String> = top_row.into_iter().map(|(_, w)| w).collect();
            let schematic_order = miter_quarter_words_for_joint(Lang::It, scene, joint).to_vec();
            assert_eq!(
                template_order.len(),
                5,
                "{project_name} {joint}: expected 5 top-row quarter labels in template_svg, got {template_order:?}"
            );
            assert_eq!(
                schematic_order, template_order,
                "{project_name} {joint}: schematic paper inset order must match printed template_svg left-to-right"
            );
            checked += 1;
        }
    }
    assert!(checked >= 17, "expected >= 17 joints verified across sample and road, got {checked}");
    // Verify concrete orientations called out in UX post-check MUST 2 & Post-check 2 MUST 2.
    assert_eq!(miter_quarter_words_for_joint(Lang::It, &sample_scene, "seat_bb"), ["ALTO", "DX", "BASSO", "SX", "ALTO 0°"]);
    assert_eq!(miter_quarter_words_for_joint(Lang::It, &sample_scene, "top_head"), ["ALTO", "DX", "BASSO", "SX", "ALTO 0°"]);
    assert_eq!(miter_quarter_words_for_joint(Lang::It, &sample_scene, "down_bb"), ["ALTO 0°", "SX", "BASSO", "DX", "ALTO"]);
    assert_eq!(miter_quarter_words_for_joint(Lang::It, &sample_scene, "seat_left_seat"), ["ALTO", "DX", "BASSO", "SX", "ALTO 0°"]);
    assert_eq!(miter_quarter_words_for_joint(Lang::It, &sample_scene, "chain_left_bb"), ["ALTO", "DX", "BASSO", "SX", "ALTO 0°"]);
}

#[test]
fn inline_tubes_sc2_svgs_render_labels_at_least_11_px_at_default_panel_width() {
    let raw: Value = serde_json::from_str(include_str!("../assets/i18n/shell-diagram-tubes-sc2.json")).unwrap();
    let default_inner_w = 264.0_f64; // 272 pt panel content width minus 8 px padding
    for id in ["miter_joint", "miter_joint-wrap", "cable_overview", "boss_access", "cable_steering"] {
        let key = format!("diagram.{id}.svg");
        let svg = raw[&key]["*"].as_str().unwrap_or_else(|| panic!("missing {key}"));
        let vb = svg.split_once(r#"viewBox=""#).and_then(|(_, t)| t.split_once('"')).unwrap().0;
        let vb_w: f64 = vb.split_whitespace().nth(2).unwrap().parse().unwrap();
        let scale = default_inner_w / vb_w;
        // Check every <g font-size=...> and <text font-size=...> effective size.
        let mut group_fs = 12.0_f64;
        for part in svg.split('<').skip(1) {
            let Some((tag, _)) = part.split_once('>') else { continue };
            let fs = tag.split_once(r#"font-size=""#).and_then(|(_, t)| t.split_once('"')).and_then(|(v, _)| v.parse::<f64>().ok());
            if tag.starts_with("g ") {
                if let Some(v) = fs {
                    group_fs = v;
                }
            } else if tag.starts_with("text ") {
                let effective = fs.unwrap_or(group_fs) * scale;
                assert!(effective >= 11.0, "{key}: <{tag}> renders at {effective:.2} px (< 11 px) at default panel width");
            }
        }
    }
}

#[test]
fn steering_angle_labels_are_unambiguous_in_all_six_languages() {
    for lang in ALL_LANGS {
        let from_lbl = lang.t("diagram.cable_steering.from_angle");
        let to_lbl = lang.t("diagram.cable_steering.to_angle");
        assert!(from_lbl.len() >= 10 && from_lbl != "Da", "{lang:?}: ambiguous from label {from_lbl:?}");
        assert!(to_lbl.len() >= 10 && to_lbl != "A", "{lang:?}: ambiguous to label {to_lbl:?}");
    }
}

#[test]
fn tubes_sc2_i18n_complete_in_all_six_languages() {
    let raw: Value = serde_json::from_str(include_str!("../assets/i18n/shell-diagram-tubes-sc2.json")).unwrap();
    for (key, map) in raw.as_object().unwrap() {
        let obj = map.as_object().unwrap();
        if obj.contains_key("*") {
            continue;
        }
        for lang in ALL_LANGS {
            let v = obj.get(lang.code()).and_then(Value::as_str).unwrap_or("");
            assert!(!v.is_empty(), "missing {key} for {}", lang.code());
        }
    }
}
