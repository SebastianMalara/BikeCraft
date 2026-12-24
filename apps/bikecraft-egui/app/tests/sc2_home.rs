//! SC2-17 Home, Compatibility and mount-refit regression coverage.

use std::collections::BTreeSet;

use bikecraft_egui::app::{BikeCraftApp, Screen, ViewXf};
use bikecraft_egui::forms::Kind;
use bikecraft_egui::settings::{Recent, Settings};
use egui::Vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

const GRAVEL: &str = include_str!("../../../../examples/gravel-drivetrain.json");
const CONFIGURE: &str = "open_configurator";
type State = Option<BikeCraftApp>;

fn harness_of(size: Vec2, settings: Settings) -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(16).build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
            app.ui(ui);
        },
        None,
    );
    h.step();
    h
}

fn harness(size: Vec2) -> Harness<'static, State> {
    harness_of(size, Settings::default())
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..4 {
        h.step();
    }
}

fn get_app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn steps(app: &BikeCraftApp) -> usize {
    app.doc().history.steps().len()
}

fn set(app: &mut BikeCraftApp, key: &str, value: &str) {
    let form = app.form().expect("form");
    let index = form.fields.iter().position(|field| field.key == key).unwrap_or_else(|| panic!("missing {key}"));
    app.panel_mut().unwrap().draft[index] = value.into();
}

fn configure_label(app: &BikeCraftApp) -> String {
    app.lang().f("cad.open", &[("panel", app.lang().t("cmd.drive_wizard"))]).to_string()
}

fn compatibility_harness(size: Vec2, catalog: Value, sizing_status: Value) -> Harness<'static, State> {
    let mut h = harness(size);
    {
        let app = get_app(&mut h);
        assert!(app.load(serde_json::from_str(GRAVEL).unwrap(), None, "opened", true));
        app.tabs[0] = 3;
        let scene = &mut app.doc_mut().drawing.scene["drivetrain"];
        scene["catalog"] = catalog;
        scene["metrics"]["sizing"]["gates"]["checks"] = Value::Null;
        scene["metrics"]["sizing"]["status"] = sizing_status;
        scene["metrics"]["sizing"]["minimum_links"] = json!(100);
        scene["metrics"]["sizing"]["links"] = json!(90);
        scene["metrics"]["sizing"]["chainline_offset_mm"] = json!(2.5);
        scene["metrics"]["sizing"]["front_teeth"] = json!(42);
        scene["metrics"]["sizing"]["rear_teeth"] = json!(11);
        app.open_command("drive_compat");
    }
    settle(&mut h);
    h
}

#[test]
fn guided_link_and_longtail_card_open_the_existing_frame_only_flow() {
    let mut h = harness(Vec2::new(1440.0, 900.0));
    settle(&mut h);
    let find = get_app(&mut h).lang().t("startWizard.card.find").to_string();
    let link = h.get_by_role_and_label(egui::Role::Link, &find);
    assert!(link.rect().width() >= 24.0 && link.rect().height() >= 24.0, "{}", link.rect());
    link.click();
    settle(&mut h);
    assert!(get_app(&mut h).wizard.is_some());
    get_app(&mut h).wizard = None;
    settle(&mut h);

    assert!(get_app(&mut h).lang().has("home.sc2.longtailHelp"));
    h.get_by_role_and_label(egui::Role::Button, "Longtail 559/406").click();
    settle(&mut h);
    let app = get_app(&mut h);
    assert_eq!(app.screen, Screen::Work);
    assert!(app.doc().document["front_end"].is_null());
    assert!(app.doc().document["seating"].is_null());
    assert!(app.doc().document["drivetrain"].is_null());
    assert!(app.doc_name().contains("Longtail"));
}

#[test]
fn phone_recent_expander_preserves_longtail_and_the_complete_local_list() {
    let recent = (0..5)
        .map(|index| Recent { name: format!("Recent {}", index + 1), path: format!("/tmp/sc2-recent-{index}.json"), when: index as u64 })
        .collect();
    let mut h = harness_of(Vec2::new(390.0, 844.0), Settings { recent, ..Settings::default() });
    settle(&mut h);
    assert!(h.query_by_label("Recent 1").is_some());
    assert!(h.query_by_label("Recent 2").is_none());
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(390.0, 844.0));
    let card = h.get_by_role_and_label(egui::Role::Button, "Longtail 559/406").rect();
    assert!(card.intersect(screen).height() >= 24.0, "Longtail target is not reachable: {card:?}");

    let all = format!("{} · Tutti (5)", get_app(&mut h).lang().t("recent"));
    h.get_by_label(&all).click();
    settle(&mut h);
    for index in 1..=5 {
        assert!(h.query_by_label(&format!("Recent {index}")).is_some(), "Recent {index}");
    }
    let less = format!("{} · Meno", get_app(&mut h).lang().t("recent"));
    h.get_by_label(&less).click();
    settle(&mut h);
    assert!(h.query_by_label("Recent 5").is_none());
    assert!(h.query_by_label("Recent 1").is_some());
}

#[test]
fn compatibility_form_states_have_one_configure_action() {
    let cases = [
        (Value::Null, Value::Null, 0),
        (json!({"verified": {"id": null, "checks": {}}}), Value::Null, 1),
        (
            json!({"rear": {"id": null, "checks": {"rear_speeds": {"status": "incompatible", "required": 11, "component": 12}}}}),
            Value::Null,
            2,
        ),
    ];
    for (catalog, sizing, state) in cases {
        let mut h = compatibility_harness(Vec2::new(1440.0, 900.0), catalog, sizing);
        let app = get_app(&mut h);
        let form = app.form().unwrap();
        assert_eq!(form.diagram, Some("drive_compat"));
        assert!(form.read_only);
        assert_eq!(form.fields.iter().filter(|field| matches!(field.kind, Kind::Button)).count(), 1, "state {state}");
        assert_eq!(form.fields.iter().find(|field| matches!(field.kind, Kind::Button)).unwrap().key, CONFIGURE);
        let configure = configure_label(app);
        assert_eq!(form.fields.iter().find(|field| matches!(field.kind, Kind::Button)).unwrap().label, configure);
        match state {
            0 => {
                let expected = app.lang().f("driveCompat.nothing", &[("place", app.lang().t("cmd.drive_wizard"))]);
                assert!(form.notes.contains(&expected), "{:?}", form.notes);
            }
            1 => assert!(form.notes.contains(&app.lang().t("driveWizard.compatible").to_string())),
            _ => {
                let expected = app.lang().f("driveCompat.open", &[("count", "1")]);
                assert!(form.notes.contains(&expected), "{:?}", form.notes);
            }
        }
    }
}

#[test]
fn compatibility_configure_open_cancel_and_apply_have_exact_history() {
    let mut h = harness(Vec2::new(1440.0, 900.0));
    let app = get_app(&mut h);
    app.new_from_starter("road");
    app.open_command("drive_compat");
    let form = app.form().unwrap();
    assert_eq!(form.fields.iter().filter(|field| matches!(field.kind, Kind::Button)).count(), 1);
    let expected = app.lang().f("driveWizard.missingHelp", &[("setup", app.lang().t("cmd.drive_wizard"))]);
    assert!(form.notes.contains(&expected), "{:?}", form.notes);
    let before = steps(app);
    app.form_action(CONFIGURE);
    assert_eq!(app.panel().unwrap().cmd, "drive_wizard");
    assert_eq!(steps(app), before, "open adds no history");
    app.close_panel();
    assert_eq!(steps(app), before, "cancel adds no history");

    app.open_command("drive_compat");
    app.form_action(CONFIGURE);
    assert!(app.apply_panel(), "{:?}", app.panel().and_then(|panel| panel.error.clone()));
    assert_eq!(steps(app), before + 1, "changed Apply adds one history step");
    assert!(app.doc().document["drivetrain"].is_object());
    app.open_command("drive_compat");
    app.form_action(CONFIGURE);
    let mounted = steps(app);
    assert!(app.apply_panel());
    assert_eq!(steps(app), mounted, "unchanged Apply adds no history");
}

#[test]
fn compatibility_numeric_marks_cover_every_datum_and_use_the_dedicated_key() {
    let catalog = json!({
        "a_cable": {"id": null, "checks": {"rear_speeds": {"status": "unknown", "reason": "check_cable_pull", "required": 11, "component": 12}}},
        "b_chainline": {"id": null, "checks": {"chainline": {"status": "incompatible", "required": 45, "component": 44}}},
        "c_comparison": {"id": null, "checks": {"capacity": {"status": "incompatible", "required": 40, "component": 35}}}
    });
    let mut h = compatibility_harness(Vec2::new(390.0, 844.0), catalog, json!("below_minimum"));
    {
        let app = get_app(&mut h);
        assert!(bikecraft_egui::form_ui::panel_has_drawing(app));
        let form = app.form().unwrap();
        let marks: Vec<_> = form.fields.iter().filter(|field| field.key.starts_with("compat_row:")).collect();
        assert_eq!(marks.len(), 4, "{marks:?}");
        let kinds: BTreeSet<_> = marks.iter().map(|field| field.key.rsplit(':').next().unwrap()).collect();
        assert_eq!(kinds, BTreeSet::from(["cable_pull", "chainline_spec", "capacity_rear", "links"]));
        let letters: Vec<_> = marks.iter().map(|field| field.letter.unwrap()).collect();
        assert_eq!(letters, ['A', 'B', 'C', 'D']);
        for field in marks {
            assert!(matches!(field.kind, Kind::Hidden));
            assert!(field.hint.as_deref().is_some_and(|actual| !actual.is_empty()));
        }
        assert!(!app.settings.flags.get("diagram_open_drive_compat").copied().unwrap_or_default());
    }
    let show = get_app(&mut h).lang().t("diagram.show").to_string();
    h.get_by_label(&show).click();
    settle(&mut h);
    let app = get_app(&mut h);
    assert_eq!(app.settings.flags.get("diagram_open_drive_compat"), Some(&true));
    assert_ne!(app.settings.flags.get("diagram_open_checks"), Some(&true));
}

#[test]
fn compatibility_collapsed_and_phone_modes_keep_one_reachable_close() {
    let catalog = json!({"rear": {"id": null, "checks": {"rear_speeds": {"status": "incompatible", "required": 11, "component": 12}}}});
    let mut h = compatibility_harness(Vec2::new(1440.0, 900.0), catalog.clone(), Value::Null);
    let (configure, close) = {
        let app = get_app(&mut h);
        let mut prefs = app.prefs();
        prefs.params_collapsed = true;
        app.set_prefs(prefs);
        (configure_label(app), app.lang().t("close").to_string())
    };
    settle(&mut h);
    assert_eq!(h.query_all_by_label(&configure).count(), 0, "collapsed body has no CTA");
    assert_eq!(h.query_all_by_label(&close).count(), 1, "collapsed header Close");
    {
        let app = get_app(&mut h);
        let mut prefs = app.prefs();
        prefs.params_collapsed = false;
        app.set_prefs(prefs);
    }
    settle(&mut h);
    assert_eq!(h.query_all_by_label(&configure).count(), 1);
    assert_eq!(h.query_all_by_label(&close).count(), 1);

    let mut phone = compatibility_harness(Vec2::new(390.0, 844.0), catalog, Value::Null);
    settle(&mut phone);
    assert_eq!(phone.query_all_by_label(&configure).count(), 1);
    assert_eq!(phone.query_all_by_label(&close).count(), 1);
}

#[test]
fn mount_refit_is_single_and_each_apply_preserves_a_revision() {
    for (cmd, action, field, value, slot) in [
        ("fork", "mount_front", "fork_offset", "55", "front_end"),
        ("stem", "mount_front", "stem_length_mm", "100", "front_end"),
        ("saddle", "mount_seat", "saddle_fore_aft_mm", "12", "seating"),
    ] {
        let mut h = harness(Vec2::new(1440.0, 900.0));
        let app = get_app(&mut h);
        app.new_from_starter("road");
        settle(&mut h);
        let app = get_app(&mut h);
        let custom = ViewXf { center: [10.0, 20.0], scale: 2.0 };
        let other = ViewXf { center: [30.0, 40.0], scale: 3.0 };
        app.doc_mut().views = [Some(custom), Some(other)];
        app.open_command(cmd);
        let before_index = app.doc().history.current();
        let before = steps(app);
        app.form_action(action);
        assert!(app.doc().document[slot].is_object(), "{cmd}");
        assert_eq!(app.doc().views[0], None, "{cmd} must refit Progetto");
        assert_eq!(app.doc().views[1], Some(other), "{cmd} changed Disegno");
        assert_eq!(steps(app), before + 1, "{cmd} mount history");
        settle(&mut h);
        let app = get_app(&mut h);
        let fitted = app.doc().views[0].expect("fitted view");
        assert_ne!(fitted, custom, "{cmd} kept the old zoom/pan");
        let sheet = app.probe.sheet.expect("sheet");
        let area = app.probe.layout.as_ref().expect("layout").drawing_area();
        assert!(area.contains_rect(sheet), "{cmd}: {sheet:?} outside {area:?}");
        h.step();
        let app = get_app(&mut h);
        assert_eq!(app.doc().views[0], Some(fitted), "{cmd} fit was not stable");
        let mounted = app.doc().document.clone();
        set(app, field, value);
        assert!(app.apply_panel(), "{cmd}: {:?}", app.panel().and_then(|panel| panel.error.clone()));
        assert_eq!(steps(app), before + 2, "{cmd} mount and Apply are separate");
        app.go_to(before_index + 1);
        assert_eq!(app.doc().document, mounted);
        app.go_to(before_index);
        assert!(app.doc().document[slot].is_null(), "{cmd} Undo did not unmount");
        app.go_to(before_index + 1);
        assert!(app.doc().document[slot].is_object(), "{cmd} Redo did not remount");
        app.doc_mut().views[0] = Some(custom);
        app.form_action(action);
        assert_eq!(app.doc().views[0], Some(custom), "{cmd} unchanged mount moved the view");
        assert_eq!(steps(app), before + 2, "{cmd} unchanged mount added history");
    }
}
