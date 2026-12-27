//! U2c on the real app frame, headless: the Telaio and Tubi panels build on every
//! openable example and draw; each panel's edit goes through the engine as one
//! undo step; Studio's range checks refuse a value before solving; Dimensioni
//! principali reads and edits in the ground or the frame reference.

use std::path::PathBuf;

use bikecraft_egui::app::{BikeCraftApp, PRIMARY};
use bikecraft_egui::engine::{self, Engine};
use bikecraft_egui::forms::{self, Behaviour, Kind};
use bikecraft_egui::settings::Settings;
use egui::Vec2;
use egui_kittest::Harness;
use serde_json::Value;

type State = Option<BikeCraftApp>;

fn harness() -> Harness<'static, State> {
    harness_of(Vec2::new(1650.0, 962.0))
}

fn harness_of(size: Vec2) -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings::default(), false));
            app.ui(ui);
        },
        None,
    );
    h.step();
    h
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..3 {
        h.step();
    }
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn with_sample() -> Harness<'static, State> {
    let mut h = harness();
    app(&mut h).open_sample();
    settle(&mut h);
    h
}

/// A window tall enough for the Primary diagram next to its six fields.
fn tall_sample() -> Harness<'static, State> {
    let mut h = harness_of(Vec2::new(1650.0, 1500.0));
    app(&mut h).open_sample();
    settle(&mut h);
    h
}

fn examples() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples");
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    out.sort();
    out
}

/// Type `text` into field `key` of the open form panel.
fn set(a: &mut BikeCraftApp, key: &str, text: &str) {
    let form = a.form().expect("form panel");
    let i = form.fields.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("no field {key}"));
    a.panel_mut().unwrap().draft[i] = text.to_owned();
}

fn steps(a: &BikeCraftApp) -> usize {
    a.doc().history.steps().len()
}

fn geo(a: &BikeCraftApp) -> Value {
    engine::geometry(&a.doc().document).clone()
}

/// Apply the panel and check it made exactly one new undo step.
fn apply_one(a: &mut BikeCraftApp) {
    let before = steps(a);
    assert!(a.apply_panel(), "apply failed: {:?}", a.panel().and_then(|p| p.error.clone()));
    assert_eq!(steps(a), before + 1, "one undo step");
}

#[test]
fn localized_starter_note_round_trips_when_editing_sources() {
    for (starter, stored, italian) in [
        ("road", "Illustrative starting value; not a measured dimension.", "Stima non misurata."),
        (
            "metal_aluminium_gravel_m",
            "Original size-specific fit target, measured from the bottom bracket to the head tube top.",
            "Quote di assetto per la taglia, dal movimento centrale alla sommità del tubo sterzo.",
        ),
    ] {
        let mut h = harness();
        let a = app(&mut h);
        a.new_from_starter(starter);
        a.open_command("sources");
        a.form_select("field", "reach".into());
        let note = |app: &BikeCraftApp| {
            let doc = &app.doc().document;
            doc.get("frame").unwrap_or(doc)["evidence"]["reach"]["note"].clone()
        };
        let shown = |a: &BikeCraftApp| a.form().unwrap().field("note").unwrap().value.clone();
        assert_eq!(note(a), stored);
        assert_eq!(shown(a), italian);
        assert!(!a.panel_pending());
        set(a, "reference", "scheda 42");
        apply_one(a);
        assert_eq!(note(a), stored);
        let custom = format!("{stored} Quota provvisoria, verifica a 71,25°.");
        set(a, "note", &custom);
        apply_one(a);
        assert_eq!(shown(a), custom);
        assert_eq!(note(a), custom);
    }
}

#[test]
fn numeric_fields_accept_both_decimal_marks() {
    use bikecraft_egui::forms::Unit;
    use bikecraft_egui::settings::Units;
    for text in ["71.25", "71,25"] {
        assert_eq!(forms::parse(Units::Millimetres, Unit::Deg, text), Some(71.25));
    }
}

#[test]
fn every_panel_builds_on_every_openable_example() {
    let mut h = harness();
    let mut opened = 0;
    for path in examples() {
        let Ok(document) = serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap()) else { continue };
        let a = app(&mut h);
        if !a.load(document, None, "opened", true) {
            continue;
        }
        opened += 1;
        for cmd in &forms::commands() {
            a.open_command(cmd);
            let form = a.form().unwrap_or_else(|| panic!("{}: {cmd} has no form", path.display()));
            assert!(!form.fields.is_empty() || !form.notes.is_empty(), "{}: {cmd} empty", path.display());
            // Every number shown parses back, and each drawing owns distinct letters.
            let units = a.settings.units;
            let mut letters = Vec::new();
            for f in &form.fields {
                if *cmd == "features" && matches!(f.kind, Kind::PanelDiagram(_)) {
                    letters.clear();
                }
                if let Kind::Number { unit, .. } = f.kind {
                    if !f.value.is_empty() {
                        assert!(forms::parse(units, unit, &f.value).is_some(), "{}: {cmd}.{} = {:?}", path.display(), f.key, f.value);
                    }
                }
                if let Some(l) = f.letter {
                    assert!(!letters.contains(&l), "{cmd}: letter {l} twice");
                    letters.push(l);
                }
            }
            // Nothing typed: nothing pending, and Apply changes nothing.
            assert!(!a.panel_pending(), "{}: {cmd} pending when opened", path.display());
            let before = steps(a);
            // The drivetrain window's proposal is itself the edit on a project without one.
            // The first motor Apply likewise saves its default configuration; later no-op Applies do not add a step.
            let adds_drivetrain = cmd == &"drive_wizard" && !a.doc().document["drivetrain"].is_object();
            let adds_power_unit =
                cmd == &"power_unit" && !bikecraft_egui::engine::frame(&a.doc().document)["studies"]["power_unit"].is_object();
            if cmd == &"add_tube" {
                a.dismiss_panel();
            } else {
                assert!(a.apply_panel());
            }
            assert_eq!(
                steps(a),
                before + usize::from(adds_drivetrain || adds_power_unit),
                "{}: {cmd} applied without changes",
                path.display()
            );
        }
        a.close_panel();
        let last = a.docs.len() - 1;
        a.close_doc(last);
    }
    assert!(opened >= 20, "only {opened} examples opened");
}

#[test]
fn every_panel_draws() {
    let mut h = with_sample();
    for cmd in &forms::commands() {
        app(&mut h).open_command(cmd);
        settle(&mut h);
        assert_eq!(app(&mut h).panel().unwrap().cmd, *cmd);
    }
}

/// UXA-8: history steps are named in words ("Reach 385 → 391"), not by key or letter.
#[test]
fn history_names_say_what_changed_in_words() {
    let mut h = with_sample();
    let a = app(&mut h);
    let name = |a: &BikeCraftApp| bikecraft_egui::app::step_label(a.lang(), a.doc().history.steps().last().unwrap()).0;
    a.open_command("rear");
    let form = a.form().unwrap();
    let field = form.field("bb_width").expect("bb_width field");
    let (label, old) = (field.label.clone(), field.value.trim().trim_end_matches(".0").to_string());
    set(a, "bb_width", "73,5");
    apply_one(a);
    let text = name(a);
    // The typed value is shown like the old one, with the unit.
    assert!(text.contains(&format!("{label} {old} → 73,5 mm")), "{text}");
    // The primary dimensions named their fields in words too, not by letter.
    a.open_command("primary");
    a.panel_mut().unwrap().draft[0] = "391".into();
    assert!(a.apply_panel());
    let text = name(a);
    assert!(text.contains("→ 391 mm") && !text.contains(" A"), "{text}");
    // An instant field: its label and on/off, not its key.
    a.open_command("lock");
    let label = a.form().unwrap().field("frame_locked").expect("frame_locked").label.clone();
    a.form_instant("frame_locked", "true");
    assert!(a.apply_panel());
    let text = name(a);
    assert!(text.contains(&label) && text.contains(a.lang().t("p4.on")) && !text.contains("frame_locked"), "{text}");
    a.close_panel();
    a.open_command("lock");
    a.form_instant("frame_locked", "false");
    assert!(a.apply_panel());
    assert!(name(a).contains(a.lang().t("p4.off")));
}

/// Instant project fields keep a preview until a changed confirmation.
#[test]
fn instant_lock_edits_commit_only_changed_confirmations() {
    let mut h = with_sample();
    let a = app(&mut h);
    let start = steps(a);
    a.open_command("lock");
    a.form_instant("frame_locked", "true");
    assert_eq!(steps(a), start);
    assert!(a.panel_pending());
    a.form_instant("frame_locked", "false");
    assert!(a.apply_panel());
    assert_eq!(steps(a), start, "tick and untick: no step");
    a.form_instant("frame_locked", "true");
    apply_one(a);
    let locked = a.doc().document.clone();
    a.doc_mut().history.mark_saved();
    a.form_instant("frame_locked", "false");
    assert_eq!(steps(a), start + 1);
    apply_one(a);
    assert_eq!(steps(a), start + 2);
    a.go_to(start);
    assert_eq!(a.doc().document, locked);
    assert!(!a.doc().dirty(), "Undo returns to the saved revision");
}

/// A confirmation's step is named by each changed field once, with its last value, and
/// by no field that is back at the value the session began with.
#[test]
fn confirmation_names_each_changed_field_once_with_its_last_value() {
    let mut h = with_sample();
    let a = app(&mut h);
    let name = |a: &BikeCraftApp| bikecraft_egui::app::step_label(a.lang(), a.doc().history.steps().last().unwrap()).0;
    // The current value of a choice and its options (value, label).
    let choice = |a: &BikeCraftApp, key: &str| {
        let form = a.form().unwrap();
        let field = form.field(key).unwrap();
        let Kind::Choice(options) = &field.kind else { panic!("{key} is a choice") };
        (field.value.clone(), options.clone())
    };
    let start = steps(a);
    a.open_command("solve_modes");
    let (first, rear) = choice(a, "rear_mode");
    let others: Vec<_> = rear.iter().filter(|(v, _)| *v != first).cloned().collect();
    assert!(others.len() >= 2, "the rear dimension has three or more options");
    let (bb_now, bb) = choice(a, "bb_mode");
    let bb_other = bb.iter().find(|(v, _)| *v != bb_now).unwrap().0.clone();
    a.form_instant("rear_mode", &others[0].0);
    a.form_instant("bb_mode", &bb_other);
    a.form_instant("rear_mode", &others[1].0);
    assert_eq!(steps(a), start);
    apply_one(a);
    let text = name(a);
    assert_eq!(text.matches(" → ").count(), 2, "one entry per field: {text}");
    assert!(text.contains(&format!("→ {}", others[1].1)) && !text.contains(&format!("→ {}", others[0].1)), "last value only: {text}");
    // Returning one field to its confirmed value leaves it out of the next description.
    a.form_instant("rear_mode", &first);
    a.form_instant("rear_mode", &others[1].0);
    a.form_instant("bb_mode", &bb_now);
    assert_eq!(steps(a), start + 1);
    apply_one(a);
    let text = name(a);
    assert_eq!(text.matches(" → ").count(), 1, "the rear field is back at its start: {text}");
}

#[test]
fn rear_sections_and_sleeves_edit_as_one_step() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("rear");
    set(a, "bb_width", "73");
    apply_one(a);
    assert_eq!(geo(a)["bb_width"], 73.0);
    // The step is named after the panel.
    let last = a.doc().history.steps().last().unwrap().clone();
    assert_eq!(last.kind, "rear");

    a.open_command("sections");
    set(a, "seat_od", "31.8");
    apply_one(a);
    assert_eq!(geo(a)["seat_od"], 31.8);

    a.open_command("sleeves");
    set(a, "seat_sleeve.on", "true");
    set(a, "seat_sleeve.length_mm", "80");
    apply_one(a);
    assert_eq!(geo(a)["seat_sleeve"]["length_mm"], 80.0);
    let after_first_apply = steps(a);
    set(a, "seat_sleeve.on", "false");
    assert!(a.apply_panel());
    assert_eq!(steps(a), after_first_apply + 1);
    assert!(geo(a)["seat_sleeve"].is_null());
    // Undo walks back over all of them.
    a.go_to(0);
    assert_ne!(geo(a)["bb_width"], 73.0);
}

#[test]
fn range_checks_refuse_before_solving() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("sections");
    set(a, "seat_od", "60");
    let before = steps(a);
    assert!(!a.apply_panel());
    let err = a.panel().unwrap().error.clone().unwrap();
    assert!(err.contains("20") && err.contains("50"), "{err}");
    assert_eq!(steps(a), before);
    a.open_command("rear");
    // Pending changes ask before switching: discard them.
    a.close_panel();
    a.open_command("rear");
    set(a, "bb_drop", "abc");
    assert!(!a.apply_panel());
}

#[test]
fn tube_profile_catalogue_and_stays() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("profile");
    a.form_select("member", "down_tube".into());
    // The draft starts from the butted stock's own stations (#310 final review
    // 4): the first becomes an oval, the others keep the stock's round section.
    set(a, "s0.shape", "oval");
    set(a, "s0.width_mm", "40");
    set(a, "s0.height_mm", "30");
    apply_one(a);
    let o = &geo(a)["tube_overrides"]["down_tube"];
    assert_eq!(o["centreline_stations"][0]["kind"], "oval");
    assert_eq!(o["centreline_stations"][0]["width_mm"], 40.0);
    assert_eq!(o["centreline_stations"][2]["kind"], "round");
    assert_eq!(o["centreline_stations"][2]["width_mm"], 38.0);
    a.form_action("reset");
    assert!(a.apply_panel());
    assert!(geo(a)["tube_overrides"]["down_tube"].is_null());

    a.open_command("tube_catalog");
    a.form_select("top_tube.supplier", "".into());
    let form = a.form().unwrap();
    let Kind::Choice(codes) = &form.field("top_tube").unwrap().kind else { panic!() };
    let generic = codes.iter().find(|(code, _)| code == "nominal/28.6x0.9x650").expect("generic catalogue tube");
    assert!(generic.1.starts_with("28,6×0,9×650 ·"), "{}", generic.1);
    assert!(!generic.1.contains("nominal/"));
    let current = form.field("top_tube").unwrap().value.clone();
    let other = codes.iter().find(|(c, _)| *c != current).expect("another tube").0.clone();
    set(a, "top_tube", &other);
    apply_one(a);
    assert_eq!(geo(a)["top_tube"]["code"], other.as_str());

    // The sample's schematic yoke has no stays to edit: switch to two tubular stays first.
    a.open_command("seatstays");
    assert!(!a.form().unwrap().field("diameter_mm").unwrap().enabled);
    a.open_command("rear");
    set(a, "chainstay_layout", "tubular");
    apply_one(a);
    a.open_command("seatstays");
    let d = a.form().unwrap().field("diameter_mm").unwrap().value.clone();
    let next = a.lang().number(d.replace(',', ".").parse::<f64>().unwrap() + 2.0, 1);
    set(a, "diameter_mm", &next);
    apply_one(a);
    let shown = a.form().unwrap().field("diameter_mm").unwrap().value.clone();
    assert_eq!(shown, next);

    a.open_command("chainstays");
    let before = steps(a);
    a.form_instant("per_side", "true");
    assert_eq!(steps(a), before);
    assert_eq!(geo(a)["rear_triangle"]["chain_stays_per_side"], true);
    apply_one(a);
}

#[test]
fn catalogue_selected_code_fallback_uses_the_readable_label() {
    let mut h = with_sample();
    let a = app(&mut h);
    let raw = "nominal/99.5x0.9x650";
    a.doc_mut().document["geometry"]["top_tube"]["code"] = Value::String(raw.into());
    a.open_command("tube_catalog");
    let form = a.form().unwrap();
    let field = form.field("top_tube").unwrap();
    assert_eq!(field.value, raw, "the option value stays raw");
    let Kind::Choice(codes) = &field.kind else { panic!() };
    assert_eq!(codes[0].0, raw);
    assert_eq!(codes[0].1, "99,5×0,9×650");
}

#[test]
fn add_tube_session_and_saved_tubes() {
    let mut h = with_sample();
    let a = app(&mut h);
    let initial = geo(a);
    a.open_command("add_tube");
    assert_eq!(geo(a), initial);
    let f = a.form().unwrap();
    assert_eq!(f.diagram, Some("add_tube"));
    assert_eq!(f.fields.iter().filter_map(|f| f.letter).collect::<String>(), "ABCDEF");
    assert!(f.field("add").is_none());
    set(a, "diameter_mm", "25.4");
    apply_one(a);
    assert_eq!(geo(a)["topology"]["extra_tubes"][0]["diameter_mm"], 25.4);
    assert!(a.doc().history.steps().last().unwrap().detail.contains('→'));
    a.close_panel();

    let saved = geo(a);
    a.open_command("add_tube");
    set(a, "start_fraction", "30");
    a.dismiss_panel();
    assert!(a.pending_cmd.is_some());
    a.answer_pending(Some(false));
    assert_eq!(geo(a), saved);
    a.open_command("add_tube");
    a.form_select("member", "aggiuntivo-1".into());
    let f = a.form().unwrap();
    assert_eq!(f.field("diameter_mm").unwrap().value, "25,4");
    assert!(!f.field("remove").unwrap().label.contains("{id}"));
    a.form_action("remove");
    assert_eq!(geo(a), saved);
    apply_one(a);
    assert!(geo(a)["topology"]["extra_tubes"].is_null());
    a.close_panel();

    a.send(bikecraft_egui::io::Action::Undo);
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(geo(a), saved);
    assert!(a.doc().history.can_redo());
    a.open_command("add_tube");
    a.dismiss_panel();
    assert_eq!(geo(a), saved);
    assert!(a.doc().history.can_redo());
}

#[test]
fn add_tube_offers_saved_hosts_for_both_ends() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("add_tube");
    apply_one(a);
    a.close_panel();
    a.open_command("add_tube");

    let verify_hosts = |a: &BikeCraftApp, offered: &str, excluded: &str| {
        let form = a.form().unwrap();
        for end in ["start", "end"] {
            let Kind::Choice(ref options) = form.field(end).unwrap().kind else { panic!("{end} must be a host choice") };
            assert_eq!(options[0], (offered.into(), a.lang().f("extraTube.name", &[("n", offered.strip_prefix("aggiuntivo-").unwrap())])));
            assert!(!options.iter().any(|(id, _)| id == excluded));
        }
    };
    verify_hosts(a, "aggiuntivo-1", "aggiuntivo-2");
    set(a, "start", "aggiuntivo-1");
    apply_one(a);
    assert_eq!(geo(a)["topology"]["extra_tubes"][1]["start"]["tube"], "aggiuntivo-1");
    a.close_panel();
    a.open_command("add_tube");
    a.form_select("member", "aggiuntivo-2".into());
    verify_hosts(a, "aggiuntivo-1", "aggiuntivo-2");
    set(a, "start", "head_tube");
    set(a, "end", "aggiuntivo-1");
    apply_one(a);
    assert_eq!(geo(a)["topology"]["extra_tubes"][1]["end"]["tube"], "aggiuntivo-1");
    a.close_panel();
    a.open_command("add_tube");
    a.form_select("member", "aggiuntivo-1".into());
    verify_hosts(a, "aggiuntivo-2", "aggiuntivo-1");
}

#[test]
fn add_tube_rejects_bad_dimensions_and_locked_frame() {
    let mut h = with_sample();
    let a = app(&mut h);
    let initial = geo(a);
    a.open_command("add_tube");
    for (field, invalid, valid, message) in [
        ("start_fraction", "110", "48", "extraTube.percent"),
        ("wall_mm", "20", "1", "extraTube.thickness"),
        ("end", "seat_tube", "down_tube", "extraTube.distinct"),
        ("end", "absent", "down_tube", "extraTube.refused"),
    ] {
        set(a, field, invalid);
        assert!(!a.apply_panel(), "{field}");
        assert_eq!(a.panel().unwrap().error.as_deref(), Some(a.lang().t(message)));
        set(a, field, valid);
    }
    assert_eq!(geo(a), initial);
    a.close_panel();
    a.open_command("lock");
    a.form_instant("frame_locked", "true");
    assert!(a.apply_panel());
    let locked_geo = geo(a);
    a.open_command("add_tube");
    assert!(a.form().unwrap().field("unlock").is_some());
    assert!(a.form().unwrap().field("start").is_none());
    assert!(a.apply_panel());
    assert_eq!(geo(a), locked_geo);
    a.form_action("unlock");
    assert_eq!(a.panel().unwrap().cmd, "lock");
}

#[test]
fn topology_and_rear_triangle() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("topology");
    set(a, "preset", "step-through");
    apply_one(a);
    assert!(geo(a)["topology"]["step_through"].is_object());
    assert!(a.form().unwrap().field("st.head").is_some());

    a.open_command("rear_triangle");
    if geo(a)["rear_triangle"]["dropouts"].is_null() {
        let before = steps(a);
        a.form_action("seed");
        assert_eq!(steps(a), before);
        apply_one(a);
    }
    set(a, "plate_thickness_mm", "6");
    apply_one(a);
    assert_eq!(geo(a)["rear_triangle"]["dropouts"]["plate_thickness_mm"], 6.0);
}

#[test]
fn dropout_plate_fittings_fit_and_export_from_the_rear_editor() {
    use bikecraft_core::dropout_plate;
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("rear_triangle");
    if geo(a)["rear_triangle"]["dropouts"].is_null() {
        a.form_action("seed");
        apply_one(a);
    }
    // The legacy plate: one axle hole, no fittings.
    let legacy = geo(a)["rear_triangle"]["dropouts"].clone();
    assert!(legacy.get("fittings").is_none());
    let scene = |a: &BikeCraftApp| a.doc().drawing.scene["rear_triangle"]["dropouts"].clone();
    let [l, d] = dropout_plate::profiles(&scene(a)).unwrap();
    assert_eq!((l.holes.len(), d.holes.len()), (1, 1));
    assert_eq!(l.length_mm, legacy["plate_length_mm"].as_f64().unwrap());
    // The hanger area: one undo step, the plate grows to cover it.
    let before = steps(a);
    a.form_instant("fitting:hanger", "true");
    assert_eq!(steps(a), before, "{:?}", a.panel().and_then(|p| p.error.clone()));
    let hanger = geo(a)["rear_triangle"]["dropouts"]["fittings"]["hanger"].clone();
    assert_eq!(hanger["hole_diameter_mm"], 10.0);
    assert!(a.form().unwrap().field("hanger.z_mm").is_some());
    let height = geo(a)["rear_triangle"]["dropouts"]["plate_height_mm"].as_f64().unwrap();
    assert!(height >= 2. * (24. + 9.) - 1e-9, "{height}");
    // Moving it lower grows the plate again on the next confirmation.
    set(a, "hanger.z_mm", "-30");
    apply_one(a);
    let height = geo(a)["rear_triangle"]["dropouts"]["plate_height_mm"].as_f64().unwrap();
    assert!(height >= 2. * (30. + 9.) - 1e-9, "{height}");
    a.form_instant("fitting:eyelet", "true");
    assert_eq!(geo(a)["rear_triangle"]["dropouts"]["fittings"]["eyelets"][0]["diameter_mm"], 5.0);
    // Fit: an oversized plate shrinks to the derived outline, exactly.
    set(a, "plate_length_mm", "120");
    apply_one(a);
    assert_eq!(geo(a)["rear_triangle"]["dropouts"]["plate_length_mm"], 120.0);
    let spec: bikecraft_core::rear_triangle::RearTriangle = serde_json::from_value(geo(a)["rear_triangle"].clone()).unwrap();
    let (length, height) = dropout_plate::fit(&spec);
    let before = steps(a);
    a.form_action("fit_plate");
    assert_eq!(steps(a), before);
    assert!(a.apply_panel());
    assert_eq!(steps(a), before + 1, "{:?}", a.panel().and_then(|p| p.error.clone()));
    let d = geo(a)["rear_triangle"]["dropouts"].clone();
    assert_eq!((d["plate_length_mm"].as_f64(), d["plate_height_mm"].as_f64()), (Some(length), Some(height)));
    // Export: no error and no new step; the DXF has both plates' holes.
    let before = steps(a);
    a.form_action("export_dxf");
    assert!(a.panel().unwrap().error.is_none(), "{:?}", a.panel().unwrap().error);
    assert_eq!(steps(a), before);
    let dxf = dropout_plate::dxf(&scene(a), ["SINISTRA", "DESTRA", "NOTA"]).unwrap();
    assert_eq!(dxf.matches("\nCIRCLE\n").count(), 2 + 3, "left: axle, eyelet; drive: axle, eyelet, hanger");
    // Read the same drawing coordinates the DXF uses, before the SVG's Z flip.
    let profiles = dropout_plate::profiles(&scene(a)).unwrap();
    for p in &profiles {
        a.form_select("diagram_view", p.side.into());
        let form = a.form().unwrap();
        let Kind::Diagram { svg, .. } = &form.field("plate_profile").unwrap().kind else { panic!() };
        let xml = usvg::roxmltree::Document::parse(svg).unwrap();
        let [ox, oz] = dropout_plate::dxf_origin(&profiles, p.side);
        let outline = xml.descendants().find(|e| e.has_tag_name("polygon")).unwrap().attribute("points").unwrap();
        for [x, z] in p.outline() {
            assert!(outline.contains(&format!("{},{} ", ox + x, oz + z)));
            assert!(dxf.contains(&format!("10\n{:.6}\n20\n{:.6}\n", ox + x, oz + z)));
        }
        let circles: Vec<_> = xml.descendants().filter(|e| e.has_tag_name("circle")).collect();
        assert_eq!(circles.len(), p.holes.len());
        assert_eq!(svg.contains("data-hole=\"hanger\""), p.side == "drive");
        for (circle, hole) in circles.iter().zip(&p.holes) {
            let at = |key: &str| circle.attribute(key).unwrap().parse::<f64>().unwrap();
            assert_eq!([at("cx"), at("cy"), at("r")], [ox + hole.x_mm, oz + hole.z_mm, hole.diameter_mm / 2.]);
            assert!(dxf.contains(&format!("10\n{:.6}\n20\n{:.6}\n30\n0.0\n40\n{:.6}\n", at("cx"), at("cy"), at("r"))));
        }
    }
    assert_eq!(steps(a), before);
    assert!(dxf.contains("\nNOTA\n"));
    assert_eq!(a.form().unwrap().notes.last().map(String::as_str), Some(a.lang().t("rear.plate.generic")));
    // (The sample's sleeved chain stays have no CAD plan; the core test
    // `dxf_matches_the_3d_plate_bodies_within_0_05_mm` covers the 3D plates.)
    // Turning both off restores the legacy one-hole plate.
    a.form_instant("fitting:hanger", "false");
    a.form_instant("fitting:eyelet", "false");
    assert!(geo(a)["rear_triangle"]["dropouts"].get("fittings").is_none());
}

#[test]
fn kickstand_plate_is_added_edited_checked_and_removed_from_the_rear_editor() {
    use bikecraft_core::kickstand_plate;
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("rear_triangle");
    if geo(a)["rear_triangle"]["dropouts"].is_null() {
        a.form_action("seed");
        apply_one(a);
    }
    assert!(geo(a)["rear_triangle"].get("kickstand_plate").is_none());
    assert_eq!(a.form().unwrap().field("kickstand").map(|f| f.value.as_str()), Some("false"));
    // On: the generic 18 mm plate behind the shell, one undo step.
    let before = steps(a);
    a.form_instant("kickstand", "true");
    assert_eq!(steps(a), before, "{:?}", a.panel().and_then(|p| p.error.clone()));
    let declared: Value = serde_json::from_str(kickstand_plate::DEFAULT_JSON).unwrap();
    assert_eq!(geo(a)["rear_triangle"]["kickstand_plate"], declared);
    let scene = |a: &BikeCraftApp| a.doc().drawing.scene["rear_triangle"]["kickstand_plate"].clone();
    let plate = scene(a);
    assert_eq!(plate["holes"].as_array().map(Vec::len), Some(2));
    assert_eq!(plate["length_mm"], 36.0);
    let form = a.form().unwrap();
    assert_eq!(form.field("kickstand.hole_spacing_mm").map(|f| f.value.as_str()), Some("18"));
    assert!(form.field("kickstand_clearance").is_some(), "clearance table");
    assert!(
        matches!(&form.field("kickstand_plan").unwrap().kind,Kind::Diagram{svg,..} if svg.matches("<circle").count()==2 && svg.contains("18 mm"))
    );
    assert!(form.notes.iter().any(|n| n == a.lang().t("rear.kickstand.generic")));
    // Every fitted target has a row; the sample's rows are evaluated or say why not.
    let rows = plate["clearance"]["rows"].as_array().unwrap();
    assert!(rows.iter().any(|r| r["target_id"] == "rear_tire"));
    assert!(rows.iter().any(|r| r["target_id"] == "rear_rotor"));
    // The 40 mm pair: the plate takes its derived length.
    set(a, "kickstand.hole_spacing_mm", "40");
    apply_one(a);
    assert_eq!(geo(a)["rear_triangle"]["kickstand_plate"]["hole_spacing_mm"], 40.0);
    assert!(geo(a)["rear_triangle"]["kickstand_plate"].get("length_mm").is_none());
    let plate = scene(a);
    assert_eq!(plate["length_mm"], 58.0);
    let hole = |i: usize| plate["holes"][i]["x_mm"].as_f64().unwrap();
    assert_eq!((hole(0), hole(1)), (20.0, -20.0));
    // Moving the front edge back moves the plate centre along the stays.
    let station = plate["station_mm"].as_f64().unwrap();
    set(a, "kickstand.front_edge_mm", "12");
    apply_one(a);
    assert_eq!(scene(a)["station_mm"].as_f64().unwrap(), station + 4.0);
    // Off: the rear triangle has no plate again.
    a.form_instant("kickstand", "false");
    assert!(geo(a)["rear_triangle"].get("kickstand_plate").is_none());
    assert!(scene(a).is_null());
}

#[test]
fn modes_locks_and_sources() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("solve_modes");
    a.form_instant("mode", "effective_top_tube_stack");
    assert_eq!(a.doc().drawing.scene["constraints"]["mode"], "effective_top_tube_stack");
    assert!(engine::active_controls(&a.doc().drawing.scene).contains(&"effective_top_tube"));
    assert!(a.apply_panel());

    a.open_command("lock");
    assert_eq!(a.form().unwrap().notes, [a.lang().t("geometry.lockFormHelp")]);
    assert!(a.form().unwrap().notes.iter().all(|note| !note.contains("{field}")));
    a.form_instant("lock:stack", "true");
    assert_eq!(a.doc().drawing.scene["constraints"]["locked_fields"], serde_json::json!(["stack"]));
    a.form_instant("frame_locked", "true");
    assert!(a.apply_panel());
    a.open_command("rear");
    let form = a.form().unwrap();
    assert!(form.fields.iter().filter(|f| f.behaviour == Behaviour::Draft && matches!(f.kind, Kind::Number { .. })).all(|f| !f.enabled));

    a.open_command("sources");
    let form = a.form().unwrap();
    assert!(form.field("field").is_some(), "the sample has evidence");
    // Studio's rule: a measured value needs its reference; locking the frame leaves the sources open.
    set(a, "basis", "measured");
    set(a, "note", "tape");
    assert!(!a.apply_panel());
    set(a, "reference", "Workshop sheet 12");
    apply_one(a);
    let field = a.panel().unwrap().sel.get("field").cloned().unwrap_or_else(|| a.form().unwrap().field("field").unwrap().value.clone());
    let doc = &a.doc().document;
    let e = &doc.get("frame").unwrap_or(doc)["evidence"][field.as_str()];
    assert_eq!(e["basis"], "measured");
    assert_eq!(e["reference"], "Workshop sheet 12");
}

#[test]
fn driving_diagram_badges_focus_the_selectors_without_editing_the_bike() {
    use egui_kittest::kittest::Queryable;

    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("solve_modes");
    let document = a.doc().document.clone();
    let original_geometry = geo(a);
    let history = steps(a);
    let lang = a.lang();
    let view = |letter, key| format!("{letter} — {}", lang.t(key));
    let a_badge = view('A', "geometry.frontMode");
    let b_badge = view('B', "geometry.rearMode");
    settle(&mut h);
    let rect = h.get_by_role_and_label(egui::Role::Button, &a_badge).rect();
    h.get_by_role_and_label(egui::Role::Button, &b_badge).click();
    h.run();
    assert!(h.get_by_role_and_label(egui::Role::ComboBox, lang.t("geometry.rearMode")).is_focused());
    assert_eq!(h.get_by_role_and_label(egui::Role::Button, &a_badge).rect(), rect);
    let a = app(&mut h);
    assert_eq!(a.doc().document, document);
    assert_eq!(steps(a), history);

    a.form_instant("mode", "effective_top_tube_stack");
    assert_eq!(a.doc().drawing.scene["constraints"]["mode"], "effective_top_tube_stack");
    assert_eq!(geo(a), original_geometry);
    assert_eq!(steps(a), history);
    apply_one(a);

    a.open_command("lock");
    a.form_instant("frame_locked", "true");
    assert!(a.apply_panel());
    a.open_command("solve_modes");
    settle(&mut h);
    assert!(app(&mut h).form().unwrap().fields.iter().all(|field| !field.enabled));
    h.get_by_role_and_label(egui::Role::Button, &b_badge).click();
    h.run();
    let caption = format!("{} · CS", lang.t("diagram.solve_modes.set"));
    assert!(h.query_by_label_contains(&caption).is_some());

    let mut phone = harness_of(Vec2::new(390.0, 844.0));
    app(&mut phone).open_sample();
    app(&mut phone).open_command("solve_modes");
    settle(&mut phone);
    phone.get_by_role_and_label(egui::Role::Button, lang.t("diagram.show")).click();
    settle(&mut phone);
    for (letter, key) in [('B', "geometry.rearMode"), ('C', "geometry.bbMode")] {
        let badge_name = view(letter, key);
        let badge = phone.get_by_role_and_label(egui::Role::Button, &badge_name);
        let top = badge.rect().bottom();
        badge.click();
        phone.run();
        let selector = phone.get_by_role_and_label(egui::Role::ComboBox, lang.t(key));
        let footer = phone.get_by_role_and_label(egui::Role::Button, lang.t("done"));
        assert!(selector.is_focused());
        assert!(selector.rect().top() >= top && selector.rect().bottom() <= footer.rect().top());
    }
}

#[test]
fn primary_dimensions_switch_between_ground_and_frame() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("primary");
    let d = &a.doc().drawing;
    let (ground, frame) = (Engine::field_value(d, "reach", false).unwrap(), Engine::field_value(d, "reach", true).unwrap());
    assert!((ground - frame).abs() > 0.05, "the sample's frame and ground reach differ");
    let shown = a.panel().unwrap().draft[0].clone();
    assert_eq!(shown, a.settings.units.format(ground, a.lang()));
    a.set_reference(true);
    assert_eq!(a.panel().unwrap().draft[0], a.settings.units.format(frame, a.lang()));
    // In the frame basis, the typed reach is the frame's own.
    a.panel_mut().unwrap().draft[0] = format!("{:.1}", frame + 5.0);
    apply_one(a);
    let after = Engine::field_value(&a.doc().drawing, "reach", true).unwrap();
    assert!((after - (frame + 5.0)).abs() < 0.06, "frame reach {after}");
    // A project load goes back to the ground, as Studio does.
    a.open_sample();
    assert!(!a.reference_frame);
}

/// Frame → Primary: each letter has a line on the diagram; focusing a field (or
/// clicking its letter) puts its datum under the drawing, in every language.
#[test]
fn primary_diagram_names_the_datum_of_the_focused_field() {
    use egui_kittest::kittest::Queryable;
    let mut h = tall_sample();
    app(&mut h).open_command("primary");
    settle(&mut h);
    let lang = app(&mut h).lang();
    assert!(h.query_by_label(lang.t("letter_hint")).is_some(), "no datum before a field is focused");
    for f in PRIMARY {
        let name = format!("{} — {}", f.letter, f.label(lang));
        let badge = h.get_by_role_and_label(egui::Role::Button, &name);
        assert!(badge.rect().width() >= 24.0 && badge.rect().height() >= 24.0, "{name}");
        badge.click();
        h.run();
        assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("primary-field", f.key)))), "{name} focuses its field");
        let caption = lang.t(&format!("diagram.primary.{}", f.key));
        assert!(h.query_by_label(caption).is_some(), "{}: datum caption", f.key);
        assert!(h.query_by_label(lang.t("letter_hint")).is_none(), "{}: the caption replaces the hint", f.key);
    }
    use bikecraft_egui::i18n::Lang::{De, En, Es, Fr, It, Pt};
    for lang in [It, En, De, Es, Fr, Pt] {
        for f in PRIMARY {
            assert!(!lang.t(&format!("diagram.primary.{}", f.key)).starts_with("diagram.primary"), "{lang:?} {}", f.key);
        }
    }
}

/// The lit field is the hovered one, else the focused one; a pointer that only rests
/// does not outvote a focus that moved; the caption is the focused row's description.
#[test]
fn primary_diagram_follows_hover_and_keyboard_focus() {
    use egui_kittest::kittest::{NodeT, Queryable};
    let mut h = tall_sample();
    app(&mut h).open_command("primary");
    settle(&mut h);
    let lang = app(&mut h).lang();
    let caption = |key: &str| lang.t(&format!("diagram.primary.{key}"));
    let letter = |i: usize| format!("{} — {}", PRIMARY[i].letter, PRIMARY[i].label(lang));
    // Hovering a letter shows that field's datum without focusing anything.
    // (egui reports no pointer movement for the very first pointer event.)
    h.get_by_role_and_label(egui::Role::Button, &letter(0)).hover();
    h.run();
    h.get_by_role_and_label(egui::Role::Button, &letter(1)).hover();
    h.run();
    assert!(h.query_by_label(caption("stack")).is_some(), "hover shows the datum");
    assert!(h.query_by_label(caption("reach")).is_none(), "only the hovered field");
    // Focus moves by keyboard while the pointer stays where it was: the focused field wins.
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("primary-field", "seat_angle"))));
    h.run();
    assert!(h.query_by_label(caption("seat_angle")).is_some(), "keyboard focus outvotes a resting pointer");
    assert!(h.query_by_label(caption("stack")).is_none());
    // A screen reader reads the lit field's datum as its description.
    let field = h.get_by_role_and_label(egui::Role::TextInput, PRIMARY[3].label(lang));
    let described = field.accesskit_node().data().described_by().to_vec();
    let text = h.get_by_label(caption("seat_angle"));
    assert_eq!(described, [text.accesskit_node().locate().0], "the field is described by the caption");
}

/// On a narrow panel the six letters leave the drawing for a row of chips under it.
#[test]
fn primary_diagram_letters_move_to_a_chip_row_on_a_narrow_panel() {
    use egui_kittest::kittest::Queryable;
    let positions = |narrow: bool| {
        let mut h = harness_of(Vec2::new(1650.0, 1500.0));
        let a = app(&mut h);
        let mut prefs = a.prefs();
        prefs.params_width = if narrow { bikecraft_ui_kit::panels::PARAMS.min } else { bikecraft_ui_kit::panels::PARAMS.max };
        a.set_prefs(prefs);
        a.open_sample();
        a.open_command("primary");
        settle(&mut h);
        let lang = app(&mut h).lang();
        PRIMARY
            .iter()
            .map(|f| h.get_by_role_and_label(egui::Role::Button, &format!("{} — {}", f.letter, f.label(lang))).rect())
            .collect::<Vec<_>>()
    };
    let chips = positions(true);
    let top = chips[0].top();
    assert!(chips.iter().all(|r| (r.top() - top).abs() < 0.5), "one row");
    for pair in chips.windows(2) {
        assert!(pair[1].left() >= pair[0].right(), "chips do not touch: {pair:?}");
    }
    let drawn = positions(false);
    assert!(drawn.iter().any(|r| (r.top() - drawn[0].top()).abs() > 8.0), "on the drawing the letters sit at different heights");
}

/// At 1650x962 Primary shows the drawing open with all six fields in view, no fold, and a
/// letter's click or a focus on the last fields does not scroll the drawing away.
#[test]
fn primary_diagram_and_all_six_fields_are_in_view_at_1650_by_962() {
    use egui_kittest::kittest::Queryable;
    let mut h = with_sample();
    app(&mut h).open_command("primary");
    settle(&mut h);
    let lang = app(&mut h).lang();
    assert!(h.query_by_role_and_label(egui::Role::Button, lang.t("diagram.show")).is_none(), "no fold at 962");
    let panel = app(&mut h).probe.layout.unwrap().params.unwrap();
    let in_view = |rects: &[egui::Rect]| rects.iter().all(|r| panel.contains_rect(*r));
    let rects = |h: &mut Harness<'static, State>| -> Vec<egui::Rect> {
        PRIMARY.iter().map(|f| h.get_by_role_and_label(egui::Role::TextInput, f.label(lang)).rect()).collect()
    };
    let r = rects(&mut h);
    assert!(in_view(&r), "all six fields are in the panel: {r:?} in {panel:?}");
    let drawing = |h: &mut Harness<'static, State>| {
        h.get_by_role_and_label(egui::Role::Button, &format!("{} — {}", PRIMARY[0].letter, PRIMARY[0].label(lang))).rect()
    };
    let letter_a = drawing(&mut h);
    assert!(panel.contains_rect(letter_a), "the drawing's letters are in the panel");
    assert!(letter_a.bottom() < r[0].top(), "the drawing sits above the fields");
    // The last field's letter, then Tab on to it: the drawing stays where it is.
    for f in PRIMARY.iter().skip(3) {
        h.get_by_role_and_label(egui::Role::Button, &format!("{} — {}", f.letter, f.label(lang))).click();
        settle(&mut h);
        assert_eq!(drawing(&mut h), letter_a, "{}: the drawing did not scroll", f.key);
        let r = rects(&mut h);
        assert!(in_view(&r), "{}: the fields stay in view", f.key);
    }
}

/// In a window too low for the drawing next to the six fields, Primary folds it into a strip
/// (a button with its state), the letters stay as chips, every field stays in view, and the
/// choice is kept in the settings.
#[test]
fn primary_diagram_folds_into_a_strip_in_a_low_window() {
    use egui_kittest::kittest::{NodeT, Queryable};
    let mut h = harness_of(Vec2::new(1280.0, 600.0));
    app(&mut h).open_sample();
    app(&mut h).open_command("primary");
    settle(&mut h);
    let lang = app(&mut h).lang();
    let letter = format!("{} — {}", PRIMARY[0].letter, PRIMARY[0].label(lang));
    let show = h.get_by_role_and_label(egui::Role::Button, lang.t("diagram.show"));
    assert_eq!(show.accesskit_node().data().is_expanded(), Some(false), "a screen reader hears it is folded");
    assert!(h.query_by_role_and_label(egui::Role::Button, &letter).is_some(), "folded: the letters are chips");
    let chip = h.get_by_role_and_label(egui::Role::Button, &letter).rect();
    show.click();
    settle(&mut h);
    assert!(app(&mut h).settings.flags["diagram_open"], "kept in the settings");
    let hide = h.get_by_role_and_label(egui::Role::Button, lang.t("diagram.hide"));
    assert_eq!(hide.accesskit_node().data().is_expanded(), Some(true));
    assert_ne!(h.get_by_role_and_label(egui::Role::Button, &letter).rect(), chip, "opened: the letter moved onto the drawing");
    h.get_by_role_and_label(egui::Role::Button, lang.t("diagram.hide")).click();
    settle(&mut h);
    assert_eq!(h.get_by_role_and_label(egui::Role::Button, &letter).rect(), chip, "folded again");
}

/// On the frame reference the datum of a field read on the frame's axes says so; the
/// chainstay, which reads the same on both, keeps its datum alone.
#[test]
fn primary_diagram_caption_follows_the_frame_reference() {
    use egui_kittest::kittest::Queryable;
    let mut h = tall_sample();
    app(&mut h).open_command("primary");
    settle(&mut h);
    let lang = app(&mut h).lang();
    let note = lang.t("diagram.primary.frame");
    let focus = |h: &mut Harness<'static, State>, key: &str| {
        h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("primary-field", key))));
        settle(h);
    };
    focus(&mut h, "head_angle");
    assert!(h.query_by_label_contains(note).is_none(), "ground reference: no note");
    app(&mut h).set_reference(true);
    focus(&mut h, "head_angle");
    assert!(h.query_by_label_contains(note).is_some(), "frame reference: the note is in the caption");
    focus(&mut h, "chainstay");
    assert!(h.query_by_label_contains(note).is_none(), "the chainstay is the same on both");
}

#[test]
fn rear_badges_focus_editable_and_derived_rows_below_the_pinned_drawing() {
    use egui_kittest::kittest::Queryable;
    for size in [Vec2::new(1650., 962.), Vec2::new(1280., 800.), Vec2::new(390., 844.)] {
        let mut h = harness_of(size);
        app(&mut h).open_sample();
        app(&mut h).open_command("rear");
        settle(&mut h);
        let lang = app(&mut h).lang();
        if size.x == 390. {
            h.get_by_role_and_label(egui::Role::Button, lang.t("diagram.show")).click();
            settle(&mut h);
        }
        let form = app(&mut h).form().unwrap();
        let badge_name = |key| {
            let field = form.field(key).unwrap();
            format!("{} — {}", field.letter.unwrap(), field.label)
        };
        let first = badge_name("chainstay");
        let drawing = h.get_by_role_and_label(egui::Role::Button, &first).rect();
        for key in ["bb_od", "rear_horizontal", "chainstay"] {
            h.get_by_role_and_label(egui::Role::Button, &badge_name(key)).click();
            h.run();
            assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("form-field", key)))), "{size:?} {key}");
            assert!(h.query_by_label(lang.t(&format!("diagram.rear.{key}"))).is_some(), "{size:?} {key}: datum");
            assert_eq!(h.get_by_role_and_label(egui::Role::Button, &first).rect(), drawing, "{size:?}: drawing stays visible");
        }
    }
}

#[test]
fn references_pairs_keep_their_order_and_focus_when_the_basis_switches() {
    use egui_kittest::kittest::Queryable;
    let mut h = harness_of(Vec2::new(390., 844.));
    app(&mut h).open_sample();
    app(&mut h).open_command("references");
    settle(&mut h);
    let lang = app(&mut h).lang();
    h.get_by_role_and_label(egui::Role::Button, lang.t("diagram.show")).click();
    settle(&mut h);
    let form = app(&mut h).form().unwrap();
    for (letter, key) in ('A'..='I').zip(engine::REFERENCE_FIELDS) {
        let field = form.field(key).unwrap();
        assert_eq!(field.letter, Some(letter));
        assert!(matches!(field.kind, Kind::Info));
        let badge = format!("{letter} — {}", field.label);
        h.get_by_role_and_label(egui::Role::Button, &badge).click();
        h.run();
        assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("form-field", *key)))), "{key}");
    }
    app(&mut h).form_instant("reference", "frame");
    settle(&mut h);
    assert!(app(&mut h).reference_frame);
    let switched = app(&mut h).form().unwrap();
    for key in engine::REFERENCE_FIELDS {
        assert_eq!(switched.field(key).unwrap().value, form.field(key).unwrap().value);
    }
}

#[test]
fn fork_diagram_labels_unmounted_component_dimensions() {
    use egui_kittest::kittest::Queryable;
    let mut h = with_sample();
    assert!(app(&mut h).doc().document["front_end"].is_null());
    app(&mut h).open_command("fork");
    settle(&mut h);
    let form = app(&mut h).form().unwrap();
    for (letter, key) in
        [('C', "steerer_diameter_mm"), ('D', "fork_hub_old_mm"), ('E', "fork_axle_diameter_mm"), ('F', "fork_blade_diameter_mm")]
    {
        let field = form.field(key).unwrap();
        assert_eq!(field.letter, Some(letter));
        assert!(matches!(field.kind, Kind::Info));
        assert_eq!(field.value, "—");
        let badge = format!("{letter} — {}", field.label);
        h.get_by_role_and_label(egui::Role::Button, &badge).click();
        h.run();
        assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("form-field", key)))), "{key}");
    }
    assert!(app(&mut h).doc().document["front_end"].is_null());
    app(&mut h).form_action("mount_front");
    let form = app(&mut h).form().unwrap();
    assert!(matches!(form.field("steerer_diameter_mm").unwrap().kind, Kind::Number { .. }));
}

#[test]
fn front_end_badges_focus_their_rows_in_the_phone_sheet() {
    use egui_kittest::kittest::Queryable;
    let mut h = harness_of(Vec2::new(390., 844.));
    let mut project: Value = serde_json::from_str(include_str!("../../../../examples/gravel-mass.json")).unwrap();
    project["front_end"]["suspension"] = serde_json::json!({"travel_mm": 80, "compression_mm": 20});
    assert!(app(&mut h).load(project, None, "opened", true));
    let lang = app(&mut h).lang();
    for (panel, key, letter) in [("fork", "actual_length", 'I'), ("headset", "spacer_stack_mm", 'C')] {
        app(&mut h).open_command(panel);
        settle(&mut h);
        h.get_by_role_and_label(egui::Role::Button, lang.t("diagram.show")).click();
        settle(&mut h);
        let form = app(&mut h).form().unwrap();
        let field = form.field(key).unwrap();
        assert_eq!(field.letter, Some(letter));
        let badge = format!("{letter} — {}", field.label);
        let at = h.get_by_role_and_label(egui::Role::Button, &badge).rect();
        h.get_by_role_and_label(egui::Role::Button, &badge).click();
        h.run();
        assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("form-field", key)))), "{panel}: {key}");
        assert!(h.query_by_label(lang.t(&format!("diagram.{panel}.{key}"))).is_some());
        assert_eq!(h.get_by_role_and_label(egui::Role::Button, &badge).rect(), at);
    }
}

#[test]
fn wheels_letters_and_history_follow_the_open_panel() {
    let mut h = with_sample();
    let a = app(&mut h);
    let mut frame_only = a.doc().document.clone();
    frame_only.as_object_mut().unwrap().remove("wheels");
    assert!(a.load(frame_only, None, "test", true));
    a.open_command("wheels");
    for (side, expected) in [("front", "ABC"), ("rear", "ABC")] {
        a.form_select("side", side.into());
        let form = a.form().unwrap();
        assert_eq!(form.diagram, Some("wheels"));
        assert!(!form.schematic);
        assert_eq!(form.fields.iter().filter_map(|field| field.letter).collect::<String>(), expected);
    }
    a.close_panel();

    let document: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/rear_clearance_assumed_29.json")).unwrap();
    assert!(a.load(document, None, "test", true));
    let before = a.doc().document.clone();
    let start = steps(a);
    a.open_command("wheels");
    for (index, side) in ["front", "rear"].into_iter().enumerate() {
        a.form_select("side", side.into());
        let form = a.form().unwrap();
        assert_eq!(form.diagram, Some("wheels"));
        assert!(!form.schematic);
        assert_eq!(form.fields.iter().filter_map(|field| field.letter).collect::<String>(), "ABCDEFGHIJ");
        set(a, "wheel_size", "622");
        set(a, "rim_depth_mm", "12");
        set(a, "rim_width_mm", "25");
        assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
        assert_eq!(steps(a), start + index + 1);
    }
    assert_eq!(a.doc().document["wheels"]["front"]["rim_depth_mm"], 12.0);
    assert_eq!(a.doc().document["wheels"]["rear"]["rim_width_mm"], 25.0);
    a.close_panel();
    a.open_command("wheels");
    set(a, "rim_depth_mm", "13");
    apply_one(a);
    a.go_to(start);
    assert_eq!(a.doc().document["wheels"]["front"]["rim_depth_mm"], 12.0);
    assert_eq!(a.doc().document["wheels"]["rear"], before["wheels"]["rear"]);
    a.go_to(start - 1);
    assert_eq!(a.doc().document, before);
}

#[test]
fn stem_diagram_letters_and_each_confirmation_are_preserved() {
    use egui_kittest::kittest::Queryable;
    let mut h = with_sample();
    let before_doc = app(&mut h).doc().document.clone();
    let before_steps = steps(app(&mut h));
    assert!(before_doc["front_end"].is_null());

    // Unsupported special frame reserves no diagram even if front_end is present.
    let mut special = before_doc.clone();
    special["special_frame"] = serde_json::json!({"family": "tandem"});
    special["front_end"] = serde_json::json!({"stem_length_mm": 90.});
    assert!(!bikecraft_egui::forms::componenti::mounted_cockpit(&special));

    // Unmounted frame-only project: no stem diagram and no dangling letters.
    app(&mut h).open_command("stem");
    settle(&mut h);
    let form = app(&mut h).form().unwrap();
    assert_eq!(form.diagram, None);
    assert!(form.fields.iter().all(|f| f.letter.is_none()));

    // Mount inside Attacco opens the diagram and starts one undo session.
    app(&mut h).form_action("mount_front");
    settle(&mut h);
    assert!(app(&mut h).settings.flags.get("diagram_open_stem").copied().unwrap_or_default());
    let form = app(&mut h).form().unwrap();
    assert_eq!(form.diagram, Some("stem"));
    let expected = [
        ('A', "stem_length_mm"),
        ('B', "stem_angle_deg"),
        ('C', "stem_clamp_height_mm"),
        ('D', "stem_steerer_clamp_diameter_mm"),
        ('E', "stem_bar_clamp_diameter_mm"),
    ];
    let lang = app(&mut h).lang();
    // Keyboard focus on a letter badge lights its guide and datum caption without pressing Enter.
    let diagram_id = egui::Id::NULL.with(("diagram", "stem"));
    h.ctx.memory_mut(|m| m.request_focus(diagram_id.with('A')));
    settle(&mut h);
    for (letter, key) in expected.into_iter().skip(1) {
        h.key_press(egui::Key::Tab);
        settle(&mut h);
        assert!(h.ctx.memory(|m| m.has_focus(diagram_id.with(letter))), "Tab must focus {letter}");
        assert!(h.query_by_label(lang.t(&format!("diagram.stem.{key}"))).is_some(), "Tab must show the {key} caption");
    }

    for (letter, key) in expected {
        let field = form.field(key).unwrap();
        assert_eq!(field.letter, Some(letter));
        let badge = format!("{letter} — {}", field.label);
        h.get_by_role_and_label(egui::Role::Button, &badge).click();
        h.run();
        assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("form-field", key)))), "{key}");
        assert!(h.query_by_label(lang.t(&format!("diagram.stem.{key}"))).is_some(), "{key} caption");
    }

    // Incompatible bore edits surface localized errors naming the mating component.
    set(app(&mut h), "stem_steerer_clamp_diameter_mm", "31.8");
    assert!(!app(&mut h).apply_panel());
    let steerer_err = app(&mut h).panel().and_then(|p| p.error.clone()).unwrap_or_default();
    assert!(steerer_err.contains("cannotto della forcella") && steerer_err.contains("28,6"), "steerer err: {steerer_err}");
    set(app(&mut h), "stem_steerer_clamp_diameter_mm", "28.6");
    set(app(&mut h), "stem_bar_clamp_diameter_mm", "25.4");
    assert!(!app(&mut h).apply_panel());
    let bar_err = app(&mut h).panel().and_then(|p| p.error.clone()).unwrap_or_default();
    assert!(bar_err.contains("diametro del manubrio") && bar_err.contains("31,8"), "bar err: {bar_err}");
    set(app(&mut h), "stem_bar_clamp_diameter_mm", "31.8");

    // Invalid Apply adds no step, then each changed Apply is undoable.
    assert_eq!(steps(app(&mut h)), before_steps + 1);
    set(app(&mut h), "stem_length_mm", "105");
    assert!(app(&mut h).apply_panel());
    assert_eq!(steps(app(&mut h)), before_steps + 2);
    set(app(&mut h), "stem_angle_deg", "-10");
    assert!(app(&mut h).apply_panel());
    assert_eq!(steps(app(&mut h)), before_steps + 3);
    let previous = app(&mut h).doc().document.clone();
    set(app(&mut h), "stem_clamp_height_mm", "44");
    assert!(app(&mut h).apply_panel());
    assert_eq!(steps(app(&mut h)), before_steps + 4);
    assert_eq!(app(&mut h).doc().document["front_end"]["stem_length_mm"], 105.0);
    assert_eq!(app(&mut h).doc().document["front_end"]["stem_angle_deg"], -10.0);
    assert_eq!(app(&mut h).doc().document["front_end"]["stem_clamp_height_mm"], 44.0);

    app(&mut h).go_to(before_steps + 2);
    assert_eq!(app(&mut h).doc().document, previous);
    app(&mut h).go_to(before_steps - 1);
    assert_eq!(app(&mut h).doc().document, before_doc);
}

#[test]
fn handlebar_diagram_remaps_only_on_apply_and_undoes_each_confirmation() {
    use egui_kittest::kittest::Queryable;
    let mut h = with_sample();
    let before = app(&mut h).doc().document.clone();
    let initial_steps = steps(app(&mut h));
    app(&mut h).open_command("handlebar");
    assert!(!bikecraft_egui::form_ui::panel_has_drawing(app(&mut h)));
    app(&mut h).form_action("mount_front");
    let lang = app(&mut h).lang();
    assert!(bikecraft_egui::form_ui::panel_has_drawing(app(&mut h)));
    assert_eq!(app(&mut h).settings.flags.get("diagram_open_handlebar"), Some(&true));
    set(app(&mut h), "handlebar_kind", "drop");
    settle(&mut h);
    let form = app(&mut h).form().unwrap();
    assert_eq!(form.diagram, Some("handlebar-flat-upsweep"));
    assert_eq!(form.field("handlebar_clamp_diameter_mm").unwrap().letter, Some('E'));
    assert!(h.query_by_label(lang.t("diagram.handlebar.pending")).is_some());

    assert!(app(&mut h).apply_panel());
    settle(&mut h);
    let form = app(&mut h).form().unwrap();
    assert_eq!(form.diagram, Some("handlebar-drop"));
    for (key, letter) in [
        ("handlebar_kind", 'T'),
        ("drop_hand_position", 'F'),
        ("handlebar_clamp_diameter_mm", 'G'),
        ("hand_offset_x_mm", 'H'),
        ("hand_offset_z_mm", 'I'),
    ] {
        assert_eq!(form.field(key).unwrap().letter, Some(letter), "{key}");
    }
    assert!(h.query_by_label(lang.t("diagram.handlebar.pending")).is_none());
    let drop = app(&mut h).doc().document.clone();
    set(app(&mut h), "handlebar_clamp_diameter_mm", "25.4");
    assert!(!app(&mut h).apply_panel());
    assert!(app(&mut h).panel().unwrap().error.as_deref().unwrap().contains("attacco"));
    set(app(&mut h), "handlebar_clamp_diameter_mm", "31.8");
    set(app(&mut h), "drop_reach_mm", "85");
    assert!(app(&mut h).apply_panel());
    assert_eq!(app(&mut h).doc().document["front_end"]["drop_reach_mm"], 85.);
    assert_eq!(steps(app(&mut h)), initial_steps + 3);
    let target = app(&mut h).doc().history.current() - 1;
    app(&mut h).go_to(target);
    assert_eq!(app(&mut h).doc().document, drop);
    app(&mut h).go_to(initial_steps - 1);
    assert_eq!(app(&mut h).doc().document, before);
}

#[test]
fn stem_phone_sheet_keeps_badges_on_drawing_and_honors_fold_state() {
    use egui_kittest::kittest::Queryable;
    let mut h = harness_of(Vec2::new(390., 844.));
    let project: Value = serde_json::from_str(include_str!("../../../../examples/gravel-mass.json")).unwrap();
    assert!(app(&mut h).load(project, None, "opened", true));
    let lang = app(&mut h).lang();

    // Already-mounted phone panel starts folded (honors saved flag = false).
    app(&mut h).open_command("stem");
    settle(&mut h);
    assert!(!app(&mut h).settings.flags.get("diagram_open_stem").copied().unwrap_or_default());
    h.get_by_role_and_label(egui::Role::Button, lang.t("diagram.show")).click();
    settle(&mut h);
    assert!(app(&mut h).settings.flags.get("diagram_open_stem").copied().unwrap_or_default());

    // Open drawing keeps A-E on the drawing (spread in Y, not a single horizontal chip row),
    // all >= 24x24 pt and non-overlapping.
    let form = app(&mut h).form().unwrap();
    let mut rects = Vec::new();
    for (letter, key) in [
        ('A', "stem_length_mm"),
        ('B', "stem_angle_deg"),
        ('C', "stem_clamp_height_mm"),
        ('D', "stem_steerer_clamp_diameter_mm"),
        ('E', "stem_bar_clamp_diameter_mm"),
    ] {
        let field = form.field(key).unwrap();
        let badge = format!("{letter} — {}", field.label);
        let rect = h.get_by_role_and_label(egui::Role::Button, &badge).rect();
        assert!(rect.width() >= 24.0 && rect.height() >= 24.0, "{key}: {rect:?}");
        for (other_key, other) in &rects {
            assert!(!rect.intersects(*other), "{key} overlaps {other_key}: {rect:?} vs {other:?}");
        }
        rects.push((key, rect));
    }
    let min_y = rects.iter().map(|(_, r)| r.center().y).fold(f32::INFINITY, f32::min);
    let max_y = rects.iter().map(|(_, r)| r.center().y).fold(f32::NEG_INFINITY, f32::max);
    assert!(max_y - min_y > 30.0, "badges must stay on the drawing, not on one chip row: {rects:?}");

    // Clicking Hide persists the folded state across reopen.
    h.get_by_role_and_label(egui::Role::Button, lang.t("diagram.hide")).click();
    settle(&mut h);
    app(&mut h).close_panel();
    app(&mut h).open_command("stem");
    settle(&mut h);
    assert!(h.query_by_role_and_label(egui::Role::Button, lang.t("diagram.show")).is_some());
}

/// With `BIKECRAFT_SHOTS=<dir>`: a Telaio panel (Carro e movimento, and Dimensioni
/// principali on the frame reference) and a Tubi panel (Profilo tubo) in light and
/// dark (needs a GPU adapter).
#[test]
fn u2c_screenshots() {
    use bikecraft_egui::settings::ThemeMode;
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    for dark in [false, true] {
        let theme = if dark { ThemeMode::Dark } else { ThemeMode::Light };
        let name = if dark { "dark" } else { "light" };
        let settings = Settings { theme, ..Settings::default() };
        let mut h =
            Harness::builder().with_size(Vec2::new(1440.0, 900.0)).with_pixels_per_point(1.0).with_max_steps(12).wgpu().build_ui_state(
                move |ui, app: &mut State| {
                    let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
                    app.ui(ui);
                },
                None,
            );
        h.step();
        app(&mut h).open_sample();
        app(&mut h).doc_mut().views = [None; 2];
        let mut shots = Vec::new();
        for (cmd, file) in [("rear", "telaio-carro"), ("primary", "telaio-dimensioni-telaio"), ("profile", "tubi-profilo")] {
            let a = app(&mut h);
            a.open_command(cmd);
            if cmd == "primary" {
                a.set_reference(true);
            }
            if cmd == "profile" {
                a.form_select("member", "down_tube".into());
            }
            settle(&mut h);
            settle(&mut h);
            shots.push((format!("{dir}/u2c-{file}-{name}.png"), h.render().expect("render")));
        }
        for (path, img) in shots {
            img.save(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        }
    }
}

fn blank_primary(a: &mut BikeCraftApp) {
    a.new_from_starter("blank");
    a.open_command("primary");
    assert_eq!(a.doc().drawing.scene["constraints"]["mode"], "reach_stack");
}

fn set_primary(a: &mut BikeCraftApp, key: &str, value: &str) {
    let panel = a.panel_mut().unwrap();
    assert_eq!(panel.cmd, "primary");
    let index = PRIMARY.iter().position(|field| field.key == key).unwrap();
    panel.draft[index] = value.into();
}

fn ground(a: &BikeCraftApp, key: &str) -> f64 {
    a.doc().drawing.scene["ground_controls"][key].as_f64().unwrap_or_else(|| geo(a)[key].as_f64().unwrap())
}

#[test]
fn stack_edit_keeps_ground_geometry_with_and_without_locks() {
    let mut h = harness();
    let a = app(&mut h);
    let keys = ["reach", "head_angle", "seat_angle", "bb_drop"];
    for locked in [false, true] {
        blank_primary(a);
        set_primary(a, "reach", "385");
        apply_one(a);
        assert!((ground(a, "reach") - 385.).abs() < 1e-7);
        if locked {
            a.open_command("lock");
            for key in keys {
                a.form_instant(&format!("lock:{key}"), "true");
            }
            assert_eq!(a.doc().drawing.scene["constraints"]["locked_fields"].as_array().unwrap().len(), keys.len());
            apply_one(a);
            a.open_command("primary");
        }
        let before = keys.map(|key| ground(a, key));
        let head_length = ground(a, "head_length");
        let locks = a.doc().drawing.scene["constraints"]["locked_fields"].clone();
        let controls = &a.doc().drawing.scene["controls"];
        let api_doc = a
            .engine
            .operation(
                "project.geometry",
                serde_json::json!({
                    "document": a.doc().document,
                    "mode": "reach_stack",
                    "values": {
                        "reach": controls["reach"],
                        "stack": controls["stack"],
                        "chainstay": controls["chainstay"],
                        "bb_drop": controls["bb_drop"],
                    },
                    "ground_targets": { "stack": 590 },
                }),
            )
            .unwrap();
        set_primary(a, "stack", "590");
        apply_one(a);
        assert_eq!(&geo(a), engine::geometry(&api_doc));
        assert!((ground(a, "stack") - 590.).abs() < 1e-7);
        for (key, old) in keys.into_iter().zip(before) {
            assert!((ground(a, key) - old).abs() < 1e-7, "{key}: {old} -> {}", ground(a, key));
        }
        assert!((ground(a, "head_length") - head_length).abs() > 1.);
        assert_eq!(a.doc().drawing.scene["constraints"]["locked_fields"], locks);
        if locked {
            a.open_command("lock");
            a.form_instant("lock:head_length", "true");
            apply_one(a);
            a.open_command("primary");
            let before = a.doc().document.clone();
            let history = steps(a);
            set_primary(a, "stack", "600");
            assert!(!a.apply_panel());
            assert_eq!(a.doc().document, before);
            assert_eq!(steps(a), history);
        }
    }
}

#[test]
fn primary_applies_six_compatible_ground_targets_in_one_step() {
    let mut h = harness();
    let a = app(&mut h);
    blank_primary(a);
    let targets =
        [("reach", "385"), ("stack", "590"), ("head_angle", "70.5"), ("seat_angle", "73.5"), ("chainstay", "435"), ("bb_drop", "72")];
    for (key, value) in targets {
        set_primary(a, key, value);
    }
    apply_one(a);
    for (key, value) in targets {
        assert!((ground(a, key) - value.parse::<f64>().unwrap()).abs() < 1e-7, "{key}: {}", ground(a, key));
    }
}

/// #243: the seat slot is edited next to the seat sleeves; a slot that
/// reaches the top-tube or seatstay joints warns, and the slot and relief
/// hole are outlined on the model and offered as a seat-tube drill wrap.
#[test]
fn seat_slot_is_edited_with_the_sleeves_and_warns_at_the_joint() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("sleeves");
    set(a, "seat_slot.on", "true");
    set(a, "seat_slot.length_mm", "30");
    set(a, "seat_slot.clamp", "binder_bosses");
    apply_one(a);
    let slot = &geo(a)["seat_slot"];
    assert_eq!((slot["length_mm"].as_f64(), slot["clamp"].as_str()), (Some(30.0), Some("binder_bosses")));
    assert_eq!(slot["angle_deg"], 180.0);
    assert_eq!(forms::features::outlines(a).len(), 2);
    let joints = forms::officina::miter_joints(a);
    assert!(joints.iter().any(|(id, _)| id == "drill:seat_tube"), "{joints:?}");
    // The sample's seat tube shows little above the top tube and stays:
    // a 30 mm slot with its 5 mm relief reaches all three joints.
    let notes = a.form().unwrap().notes;
    let warnings = a.doc().drawing.scene["seat_slot"]["warnings"].as_array().unwrap().len();
    assert_eq!((notes.len(), warnings), (3, 3), "{notes:?}");
    assert!(notes[0].contains("32,5") && notes[0].contains("Orizzontale"), "{notes:?}");
    set(a, "seat_slot.on", "false");
    assert!(a.apply_panel());
    assert_eq!(steps(a), 3);
    assert!(geo(a)["seat_slot"].is_null());
}

#[test]
fn blank_sleeve_measurement_reveals_its_group_and_keeps_other_drafts() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("sleeves");
    let row = |a: &BikeCraftApp, key: &str| a.form().unwrap().fields.iter().position(|f| f.key == key).unwrap();
    let initial = a.doc().document.clone();
    set(a, "seat_sleeve.on", "true");
    set(a, "seat_sleeve.length_mm", "55");
    set(a, "seat_sleeve_lower.on", "true");
    let gap = row(a, "seat_sleeve_lower.radial_gap_mm");
    set(a, "seat_sleeve_lower.radial_gap_mm", "");
    assert!(!a.apply_panel());
    assert_eq!(a.panel().unwrap().focus, Some(gap));
    assert_eq!(a.doc().document, initial);
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.panel().unwrap().draft[gap], "");
    set(a, "seat_sleeve_lower.radial_gap_mm", "0");
    apply_one(a);
    assert_eq!(geo(a)["seat_sleeve"]["length_mm"], 55.0);
    assert_eq!(geo(a)["seat_sleeve_lower"]["radial_gap_mm"], 0.0);
}

/// #244: a gusset per joint is edited next to the sleeves, drawn from the
/// resolved scene and offered as a flat 1:1 pattern in the workshop.
#[test]
fn gussets_are_edited_with_the_sleeves_and_offered_flat() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("sleeves");
    set(a, "gusset.top_head.on", "true");
    set(a, "gusset.top_head.length_mm", "70");
    set(a, "gusset.down_bb.on", "true");
    set(a, "gusset.down_bb.form", "wrap");
    apply_one(a);
    let gussets = geo(a)["gussets"].as_array().unwrap().clone();
    let joints: Vec<(&str, &str, f64)> =
        gussets.iter().map(|g| (g["id"].as_str().unwrap(), g["form"].as_str().unwrap(), g["length_mm"].as_f64().unwrap())).collect();
    assert_eq!(joints, [("top_head", "plate", 70.0), ("down_bb", "wrap", 60.0)]);
    assert_eq!(a.doc().drawing.scene["gussets"]["items"].as_array().unwrap().len(), 2);
    let offered = forms::officina::miter_joints(a);
    for id in ["gusset:top_head", "gusset:down_bb"] {
        assert!(offered.iter().any(|(j, _)| j == id), "{offered:?}");
    }
    a.close_panel();
    a.open_command("sleeves");
    set(a, "gusset.top_head.on", "false");
    set(a, "gusset.down_bb.on", "false");
    apply_one(a);
    assert!(geo(a)["gussets"].as_array().is_none_or(|g| g.is_empty()), "{}", geo(a)["gussets"]);
}

/// #267: one control per setting. The stays panels start with the per-side
/// switch; only when it is on does "Edit side" appear, and switching sides
/// moves the drawing's highlight to the stay edited.
#[test]
fn stays_show_the_side_switch_only_per_side() {
    let mut h = harness();
    app(&mut h).new_from_starter("road");
    settle(&mut h);
    for (cmd, family) in [("chainstays", "chain"), ("seatstays", "seat")] {
        let a = app(&mut h);
        a.open_command(cmd);
        let form = a.form().expect("stays panel");
        assert_eq!(form.fields[0].key, "per_side", "{cmd}");
        assert!(form.field("side").is_none(), "{cmd}: no side switch while the stays match");
        a.form_instant("per_side", "true");
        assert_eq!(a.panel().and_then(|p| p.error.clone()), None, "{cmd}");
        let form = a.form().expect("stays panel");
        let keys: Vec<&str> = form.fields.iter().take(2).map(|f| f.key.as_str()).collect();
        assert_eq!(keys, ["per_side", "side"], "{cmd}");
        assert_ne!(form.fields[0].label, form.fields[1].label, "{cmd}: two settings, two labels");
        a.form_select("side", "left".into());
        assert_eq!(a.doc().selected.as_deref(), Some(format!("{family}stay_left").as_str()));
        assert_eq!(a.form().unwrap().field("side").unwrap().value, "left");
        a.form_instant("per_side", "false");
        assert!(a.form().unwrap().field("side").is_none(), "{cmd}: the switch goes with the setting");
        assert_eq!(a.doc().selected.as_deref(), Some(format!("{family}stay_drive").as_str()));
        a.close_panel();
    }
}

/// UXA-17: a tube highlighted on the drawing belongs to the panel that
/// selected it; closing that panel or opening another one clears it.
#[test]
fn no_tube_stays_highlighted_after_its_panel_goes() {
    let mut h = harness();
    app(&mut h).new_from_starter("road");
    settle(&mut h);
    let a = app(&mut h);
    a.open_command("chainstays");
    assert!(a.doc().selected.is_some(), "the stays panel highlights its stay");
    a.close_panel();
    assert_eq!(a.doc().selected, None, "closing the panel clears the highlight");
    a.open_command("chainstays");
    a.open_command("primary");
    assert_eq!(a.doc().selected, None, "another panel does not inherit it");
    a.open_command("seatstays");
    assert_eq!(a.doc().selected.as_deref(), Some("seatstay_drive"), "a stays panel still highlights its own stay");
    a.open_tube("down_tube");
    assert_eq!(a.doc().selected.as_deref(), Some("down_tube"), "opening a tube's panel highlights it");
    a.close_panel();
    assert_eq!(a.doc().selected, None);
}

/// Cancelling "pending changes" leaves the open panel with its own highlight; the
/// other tube is highlighted only once the question is answered Discard or Apply.
#[test]
fn cancelling_the_pending_question_keeps_the_open_panels_highlight() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_tube("top_tube");
    set(a, "top_tube", "700");
    assert!(a.panel_pending());
    a.open_tube("down_tube");
    assert!(a.pending_cmd.is_some(), "the question is asked");
    assert_eq!(a.doc().selected.as_deref(), Some("top_tube"), "the target waits for the answer");
    a.answer_pending(None);
    assert_eq!(a.doc().selected.as_deref(), Some("top_tube"), "Cancel: the open panel keeps its tube");
    assert!(a.tube_panel_open("top_tube") && a.panel_pending(), "and its typed value");
    a.open_tube("down_tube");
    a.answer_pending(Some(false));
    assert_eq!(a.doc().selected.as_deref(), Some("down_tube"), "Discard: the other tube is opened and highlighted");
    assert!(a.tube_panel_open("down_tube"));
}

#[test]
fn stay_plans_keep_drafts_and_lettered_dimensions() {
    let mut h = harness();
    let a = app(&mut h);
    let mut doc: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/rear_clearance_assumed_29.json")).unwrap();
    doc["wheels"]["rear"]["tire_width_mm"] = 50.into();
    assert!(a.load(doc, None, "test", false));
    for cmd in ["chainstays", "seatstays"] {
        a.open_command(cmd);
        assert!(a.form().unwrap().schematic);
        set(a, "wall_mm", "1.23");
        a.form_select("diagram_view", "plan".into());
        let form = a.form().unwrap();
        assert!(!form.schematic);
        assert_eq!(a.panel().unwrap().draft[form.fields.iter().position(|f| f.key == "wall_mm").unwrap()], "1.23");
        let (drawing, third) = if cmd == "chainstays" { ("chainstay_section", "rear_old") } else { ("seatstay_section", "seat_stay_drop") };
        assert!(form.fields.iter().any(|f| matches!(f.kind, Kind::PanelDiagram(id) if id == drawing)));
        for (key, letter) in [("diameter_mm", 'A'), ("wall_mm", 'B'), (third, 'C')] {
            assert_eq!(form.field(key).unwrap().letter, Some(letter), "{cmd} keeps {key} lettered in plan view");
        }
        assert!(form.field("stay_plan").is_none(), "{cmd} uses the Project canvas");
        a.close_panel();
    }
}

#[test]
fn stay_plan_explains_absent_ring_and_yoke() {
    let mut h = harness();
    let a = app(&mut h);
    a.new_from_starter("road");
    a.open_command("chainstays");
    a.form_select("diagram_view", "plan".into());
    let form = a.form().unwrap();
    assert!(form.field("stay_plan").is_none());
    assert!(form.notes.iter().all(|note| !note.contains(a.lang().t("plan.noRing"))), "clearance is shown on the canvas");
    set(a, "chainstay_layout", "legacy_yoke");
    apply_one(a);
    let form = a.form().unwrap();
    assert!(form.field("stay_plan").is_none());
    assert!(form.fields.iter().any(|f| f.label == a.lang().t("plan.yoke")));
}

#[test]
fn rear_plate_preview_distinguishes_slider_recess_and_asymmetric_kickstand() {
    let mut h = harness();
    let a = app(&mut h);
    let mut doc: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/rear_clearance_assumed_29.json")).unwrap();
    let r = &mut doc["frame"]["geometry"]["rear_triangle"];
    r["dropouts"]["hub_seat_diameter_mm"] = 20.into();
    r["chain_stays_per_side"] = true.into();
    r["stays"]["chain_drive"]["start_offset_mm"] = serde_json::json!([-15., -26., 6.]);
    r["kickstand_plate"] = serde_json::from_str(bikecraft_core::kickstand_plate::DEFAULT_JSON).unwrap();
    assert!(a.load(doc.clone(), None, "test", false));
    a.open_command("rear_triangle");
    let f = a.form().unwrap();
    assert!(f.fields.iter().any(|field| field.label == a.lang().t("plate.hubSeat")));
    assert!(f.field("plate_profile").is_none());
    let label = &f.field("kickstand_plan").unwrap().label;
    assert!(label.contains(a.lang().t("plan.drive")) && label.contains(a.lang().t("plan.left")));
    let d = &mut doc["frame"]["geometry"]["rear_triangle"]["dropouts"];
    d["mode"] = "slider".into();
    d["hub_seat_diameter_mm"] = Value::Null;
    d["slider_min_mm"] = (-5).into();
    d["slider_max_mm"] = 15.into();
    d["slider_position_mm"] = 0.into();
    assert!(a.load(doc, None, "test", false));
    a.open_command("rear_triangle");
    let f = a.form().unwrap();
    assert_eq!(f.diagram, Some("slider_fit"));
    assert!(f.field("slide.state").unwrap().value.starts_with("0:-5:15:"));
    assert!(f.field("plate_profile").is_none());
    assert_eq!(f.field("kickstand.front_edge_mm").unwrap().letter, Some('D'));
}

#[test]
fn one_untick_repairs_either_saved_longtail_stay_fault() {
    let mut h = harness();
    let a = app(&mut h);
    let longtail = a.engine.operation("project.longtail.apply", serde_json::json!({})).unwrap();
    for wrong_joint in [false, true] {
        let mut old = longtail.clone();
        let stays = &mut old["geometry"]["rear_triangle"]["stays"];
        let bend = serde_json::json!([{"fraction":0.4,"offset_y_mm":-10.,"radius_mm":80.}]);
        stays["chain_drive"]["bends"] = bend;
        if wrong_joint {
            stays["chain_left"]["start_host"]["fraction"] = 0.15.into();
            stays["chain_left"]["bends"] = serde_json::json!([{"fraction":0.4,"offset_y_mm":10.,"radius_mm":80.}]);
        }
        let left_host = stays["chain_left"]["start_host"].clone();
        assert!(a.load(old, None, "test", true));
        let before = a.doc().document.clone();
        a.open_command("chainstays");
        a.form_select("diagram_view", "plan".into());
        assert_eq!(a.form().unwrap().field("per_side").unwrap().value, "true");
        assert_eq!(geo(a)["rear_triangle"]["stays"]["chain_left"]["start_host"], left_host);
        assert_eq!(a.doc().document, before);
        let history = steps(a);
        a.form_instant("per_side", "false");
        assert_eq!(steps(a), history);
        apply_one(a);
        assert_eq!(a.form().unwrap().field("per_side").unwrap().value, "false");
        let repaired = geo(a);
        let stays = &repaired["rear_triangle"]["stays"];
        assert_eq!(stays["chain_left"]["start_host"]["fraction"], 0.85);
        assert_eq!(stays["chain_drive"]["start_host"]["fraction"], 0.15);
        let starts = &a.doc().drawing.scene["rear_triangle"]["stays"];
        assert!(starts["chain_left"]["start_mm"][1].as_f64().unwrap() > 0.);
        assert!(starts["chain_drive"]["start_mm"][1].as_f64().unwrap() < 0.);
        assert_eq!(geo(a)["rear_triangle"]["stays"]["chain_left"]["bends"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn chainstay_bends_have_numeric_fields_and_catalogue_unlock() {
    let mut h = harness();
    let a = app(&mut h);
    let doc: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/rear_clearance_assumed_29.json")).unwrap();
    assert!(a.load(doc, None, "test", false));
    a.open_command("chainstays");
    let button = a.form().unwrap().field("add_bend").expect("add_bend button").label.clone();
    let initial_steps = steps(a);
    a.form_action("add_bend");
    assert_eq!(steps(a), initial_steps, "Add is a preview before Apply");
    assert!(a.apply_panel());
    // The step is named after the button, not just the panel.
    let step = bikecraft_egui::app::step_label(a.lang(), a.doc().history.steps().last().unwrap()).0;
    assert!(step.contains(&button), "{step}");
    let before = steps(a);
    for (field, text) in [("offset_y_mm", "-12.5"), ("radius_mm", "105"), ("offset_z_mm", "3"), ("fraction", "57")] {
        set(a, &format!("bend:0:{field}"), text);
    }
    assert!(a.apply_panel());
    let bends = geo(a)["rear_triangle"]["stays"].clone();
    assert_eq!(steps(a), before + 1);
    let bend = &bends["chain_drive"]["bends"][0];
    assert_eq!(bend["offset_y_mm"], -12.5);
    assert_eq!(bend["radius_mm"], 105.0);
    assert_eq!(bend["offset_z_mm"], 3.0);
    assert_eq!(bend["fraction"], 0.57);
    assert_eq!(bends["chain_left"]["bends"][0]["offset_y_mm"], 12.5);

    let tube = serde_json::json!({"code":"ZON114OV425133","source":"columbus-2023-bent-stays p. 28","stock_length_mm":425.,
        "bends":[{"from_tip_mm":150.,"radius_mm":230.,"angle_deg":8.,"turn":1,"angle_label":"Y"},
                 {"from_tip_mm":310.,"radius_mm":230.,"angle_deg":12.,"turn":-1,"angle_label":"X"}]});
    let doc = a.doc();
    let catalogued = a
        .engine
        .stay_edit(
            &doc.document,
            &doc.drawing.scene,
            "chainstay_drive",
            serde_json::json!({"set_catalog":{"tube":tube,"diameter_mm":24.,"wall_mm":0.6}}),
        )
        .unwrap();
    a.commit(catalogued, "test", "");
    a.close_panel();
    a.open_command("chainstays");
    assert!(a.form().unwrap().field("unlock_catalog").is_some());
    assert!(a.form().unwrap().field("bend:0:offset_y_mm").is_none());
    a.form_action("unlock_catalog");
    assert!(a.form().unwrap().field("unlock_catalog").is_none());
    assert!(a.form().unwrap().field("bend:0:offset_y_mm").is_some());
}

#[test]
fn removing_a_chainstay_bend_respects_pending_edits_and_stay_linkage() {
    let mut h = harness();
    let a = app(&mut h);
    let doc: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/rear_clearance_assumed_29.json")).unwrap();
    assert!(a.load(doc, None, "test", false));
    a.open_command("chainstays");
    let original = a.doc().document.clone();
    a.form_action("add_bend");
    a.form_action("add_bend");
    assert!(a.apply_panel(), "commit the two Adds as one session step");
    let before = a.doc().document.clone();
    let step = a.doc().history.current();
    let form = a.form().unwrap();
    assert!(form.field("remove_bend:0").unwrap().enabled);
    assert!(form.field("remove_bend:1").unwrap().enabled);
    set(a, "wall_mm", "1.25");
    a.form_action("remove_bend:0");
    assert_eq!(a.doc().document, before);
    assert!(a.panel_pending());
    a.reset_draft();
    a.form_action("remove_bend:0");
    assert_eq!(a.doc().history.current(), step, "Remove is a preview before Apply");
    let stays = &geo(a)["rear_triangle"]["stays"];
    let left = stays["chain_left"]["bends"].as_array().unwrap();
    let drive = stays["chain_drive"]["bends"].as_array().unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(drive.len(), 1);
    let before_stays = &engine::geometry(&before)["rear_triangle"]["stays"];
    assert_eq!(drive[0], before_stays["chain_drive"]["bends"][1]);
    assert!(a.apply_panel());
    assert_eq!(a.doc().history.current(), step + 1);
    a.go_to(step - 1);
    assert_eq!(a.doc().document, original);
}

#[test]
fn cable_guide_diagram_tracks_live_draft_tube_and_end_before_apply() {
    use egui_kittest::kittest::Queryable;
    let mut h = harness();
    let lang = app(&mut h).lang();
    app(&mut h).open_sample();
    settle(&mut h);
    app(&mut h).open_command("routing");
    settle(&mut h);
    // Empty cables: overview schematic shown (SC2-7).
    assert!(bikecraft_egui::form_ui::panel_has_drawing(app(&mut h)));
    assert_eq!(app(&mut h).form().unwrap().diagram, Some("cable_overview"));

    // Adding a guide opens the diagram immediately and gives the item selector its own label.
    app(&mut h).form_action("add_guide");
    settle(&mut h);
    assert!(bikecraft_egui::form_ui::panel_has_drawing(app(&mut h)));
    let form = app(&mut h).form().unwrap();
    assert_eq!(form.diagram, Some("cable_guide"));
    assert_eq!(form.field("item").unwrap().label, lang.t("cables.itemLabel"));
    assert_ne!(form.field("item").unwrap().label, lang.t("cables.heading"));

    // Focus B (distance): default down_tube + start names Bottom bracket.
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("form-field", "g.distance_mm"))));
    settle(&mut h);
    let dist_bb = lang.f(
        "diagram.cable_guide.g.distance_mm",
        &[("from", lang.t("cables.guide.start")), ("joint", lang.t("diagram.cable_guide.joint_bb"))],
    );
    assert!(h.query_by_label(&dist_bb).is_some(), "missing start BB caption: {dist_bb}");

    // Change draft tube to top_tube and reference to end BEFORE Apply: caption updates immediately!
    set(app(&mut h), "g.tube", "top_tube");
    set(app(&mut h), "g.reference", "end");
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("form-field", "g.distance_mm"))));
    settle(&mut h);
    let dist_end = lang.f(
        "diagram.cable_guide.g.distance_mm",
        &[("from", lang.t("cables.guide.end")), ("joint", lang.t("diagram.cable_guide.joint_head"))],
    );
    assert!(h.query_by_label(&dist_end).is_some(), "live draft end caption missing before Apply: {dist_end}");
    // Still unapplied in document.
    assert_eq!(app(&mut h).doc().document["cables"]["guides"][0]["tube"], "down_tube");
    assert_eq!(app(&mut h).doc().document["cables"]["guides"][0]["reference"], "start");

    // Boss and steering views show their Rule Zero schematics (SC2-7).
    app(&mut h).form_select("view", "boss".into());
    settle(&mut h);
    assert!(bikecraft_egui::form_ui::panel_has_drawing(app(&mut h)));
    assert_eq!(app(&mut h).form().unwrap().diagram, Some("boss_access"));
    app(&mut h).form_select("view", "steering".into());
    settle(&mut h);
    assert!(bikecraft_egui::form_ui::panel_has_drawing(app(&mut h)));
    assert_eq!(app(&mut h).form().unwrap().diagram, Some("cable_steering"));
}

#[test]
fn cable_route_diagram_links_free_and_guide_waypoints_by_draft_type() {
    use egui_kittest::kittest::Queryable;
    let mut h = harness();
    let lang = app(&mut h).lang();
    app(&mut h).open_sample();
    settle(&mut h);
    app(&mut h).open_command("routing");
    app(&mut h).form_action("add_guide");
    app(&mut h).form_action("add_route");
    settle(&mut h);
    assert_eq!(app(&mut h).form().unwrap().diagram, Some("cable_route"));
    // Plain-text BB origin is shown right at the first waypoint heading.
    assert!(h.query_by_label(lang.t("cables.route.origin")).is_some());

    // Default route has two free points (w0, w1) and no guide points: F badge must not exist.
    let route_id = egui::Id::NULL.with(("diagram", "cable_route"));
    assert!(
        h.ctx.accesskit_node_builder(route_id.with('C'), |_| {}).is_some()
            || h.query_by_label(lang.t("diagram.cable_route.idle")).is_some()
    );
    // Focusing w0.channel on a free point must NOT light F / channel caption.
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("form-field", "w0.channel"))));
    settle(&mut h);
    assert!(h.query_by_label(lang.t("diagram.cable_route.route_channel")).is_none(), "free point channel must not light F");

    // Guide-first draft: switch w0.type to "guide", keep w1 free.
    set(app(&mut h), "w0.type", "guide");
    settle(&mut h);
    // Focusing w0.x (now a guide point) must NOT light C (route_x).
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("form-field", "w0.x"))));
    settle(&mut h);
    assert!(h.query_by_label(lang.t("diagram.cable_route.route_x")).is_none(), "guide point x must not light C");
    // Focusing w0.channel (now a guide point) MUST light F (route_channel).
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("form-field", "w0.channel"))));
    settle(&mut h);
    assert!(h.query_by_label(lang.t("diagram.cable_route.route_channel")).is_some(), "guide point channel must light F");
    // Focusing w1.z (free point) MUST light E (route_z).
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("form-field", "w1.z"))));
    settle(&mut h);
    assert!(h.query_by_label(lang.t("diagram.cable_route.route_z")).is_some(), "free point z must light E");

    // Reorder: move w1 above w0 and add a new point nw0 (starts free in draft).
    app(&mut h).form_action("w1.up");
    app(&mut h).form_action("add_point");
    settle(&mut h);
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("form-field", "nw0.y"))));
    settle(&mut h);
    assert!(h.query_by_label(lang.t("diagram.cable_route.route_y")).is_some(), "new free point nw0.y must light D");

    // All-guide draft: switch w1 and nw0 to guide too -> C/D/E no longer link, F stays active.
    set(app(&mut h), "w1.type", "guide");
    set(app(&mut h), "nw0.type", "guide");
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("form-field", "w1.x"))));
    settle(&mut h);
    assert!(h.query_by_label(lang.t("diagram.cable_route.route_x")).is_none(), "all-guide route must not light C");
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("form-field", "nw0.channel"))));
    settle(&mut h);
    assert!(h.query_by_label(lang.t("diagram.cable_route.route_channel")).is_some(), "all-guide route must light F");
}

#[test]
fn cable_guide_placed_and_phone_fold_behave_predictably() {
    use egui_kittest::kittest::Queryable;
    let mut h = harness_of(Vec2::new(390.0, 844.0));
    let lang = app(&mut h).lang();
    app(&mut h).open_sample();
    settle(&mut h);
    app(&mut h).open_command("routing");
    settle(&mut h);
    // Adding a guide on phone opens the diagram immediately.
    app(&mut h).form_action("add_guide");
    settle(&mut h);
    assert_eq!(app(&mut h).settings.flags.get("diagram_open_routing"), Some(&true));
    assert!(h.query_by_role_and_label(egui::Role::Button, lang.t("diagram.hide")).is_some());
    // Folding hides it and persists.
    h.get_by_role_and_label(egui::Role::Button, lang.t("diagram.hide")).click();
    settle(&mut h);
    assert_eq!(app(&mut h).settings.flags.get("diagram_open_routing"), Some(&false));
    assert!(h.query_by_role_and_label(egui::Role::Button, lang.t("diagram.show")).is_some());

    // Feature-placed guide (#225) uses cable_guide-placed variant without legacy clock/distance.
    let mut doc = app(&mut h).doc().document.clone();
    doc["cables"]["guides"] = serde_json::json!([{
        "id": "guida-p",
        "kind": "port",
        "tube": "down_tube",
        "placement": {"reference": "start", "offset_mm": 95.0, "around": "angle", "angle_deg": 0.0},
        "length_mm": 12.0,
        "width_mm": 5.0,
        "channels": 1,
        "stand_off_mm": 0.0
    }]);
    assert!(app(&mut h).load(doc, None, "test", false));
    app(&mut h).open_command("routing");
    settle(&mut h);
    assert_eq!(app(&mut h).form().unwrap().diagram, Some("cable_guide-placed"));
}

#[test]
fn seating_diagrams_cover_mount_modes_dropper_pitched_ground_undo_and_detached() {
    let mut h = harness();
    let a = app(&mut h);
    a.new_from_starter("road");
    settle(&mut h);

    // Unmounted: neither Sella nor Reggisella reserves drawing space or exposes letters.
    for cmd in ["saddle", "seatpost"] {
        let a = app(&mut h);
        a.open_command(cmd);
        let form = a.form().unwrap();
        assert_eq!(form.diagram, None, "{cmd} unmounted has no diagram");
        assert!(!form.schematic, "{cmd} unmounted has no thumbnail");
        assert!(!bikecraft_egui::form_ui::panel_has_drawing(a), "{cmd} unmounted panel_has_drawing");
        assert!(form.fields.iter().all(|f| f.letter.is_none()), "{cmd} unmounted has no letters");
    }

    // Mount opens the saddle diagram and records one confirmation.
    let a = app(&mut h);
    a.open_command("saddle");
    let before_mount = a.doc().document.clone();
    let before_idx = a.doc().history.current();
    let base_steps = steps(a);
    a.form_action("mount_seat");
    assert!(bikecraft_egui::form_ui::panel_has_drawing(a));
    assert_eq!(a.settings.flags.get("diagram_open_saddle"), Some(&true));
    assert_eq!(steps(a), base_steps + 1);
    let form = a.form().unwrap();
    assert_eq!(form.diagram, Some("saddle"));
    assert!(!form.schematic);
    assert_eq!(form.field("position_control").and_then(|f| f.letter), Some('M'));

    // Pending edit blocks instant position_control switch without discarding draft.
    set(a, "saddle_fore_aft_mm", "12");
    assert!(a.panel_pending());
    a.form_instant("position_control", "height");
    assert_eq!(a.doc().document["seating"]["position_control"], Value::Null);
    assert!(a.panel().and_then(|p| p.error.as_deref()).is_some());
    assert!(a.panel_pending());
    assert!(a.apply_panel());
    assert_eq!(steps(a), base_steps + 2);

    // Switch to height and confirm that mode and the numeric edit together.
    a.form_instant("position_control", "height");
    assert_eq!(a.form().unwrap().diagram, Some("saddle-height"));
    assert_eq!(a.form().unwrap().field("height_mm").and_then(|f| f.letter), Some('I'));
    set(a, "height_mm", "745");
    assert!(a.apply_panel());
    assert_eq!(steps(a), base_steps + 3);

    a.go_to(before_idx + 2);
    assert_eq!(a.doc().document["seating"]["saddle_fore_aft_mm"], 12.0);
    assert!(a.doc().document["seating"]["position_control"].is_null());
    a.go_to(before_idx);
    assert_eq!(a.doc().document, before_mount);

    // Reopen starts a fresh step after mount.
    a.close_panel();
    a.open_command("seatpost");
    a.form_action("mount_seat");
    assert_eq!(a.settings.flags.get("diagram_open_seatpost"), Some(&true));
    let mounted_step = steps(a);
    // Rigid by default, unknown free depth note present.
    let post_form = a.form().unwrap();
    assert_eq!(post_form.diagram, Some("seatpost-rigid"));
    assert_eq!(post_form.field("post_kind").and_then(|f| f.letter), Some('T'));
    assert!(post_form.notes.iter().any(|n| n == a.lang().t("seat.unknown")));

    // Draft switch to dropper keeps rigid diagram until Apply; commits cleanly with 0 travel / 0 compression.
    set(a, "post_kind", "dropper");
    assert_eq!(a.form().unwrap().diagram, Some("seatpost-rigid"));
    assert!(a.apply_panel());
    assert_eq!(steps(a), mounted_step + 1);
    let dropper_form = a.form().unwrap();
    assert_eq!(dropper_form.diagram, Some("seatpost-dropper"));
    assert_eq!(dropper_form.field("dropper_travel_mm").and_then(|f| f.letter), Some('G'));
    assert_eq!(dropper_form.field("dropper_compression_mm").and_then(|f| f.letter), Some('H'));

    // Reopening starts a fresh history step.
    a.close_panel();
    a.open_command("seatpost");
    set(a, "dropper_travel_mm", "125");
    set(a, "dropper_compression_mm", "125");
    assert!(a.apply_panel(), "full compression (compression == travel) is valid");
    assert_eq!(steps(a), mounted_step + 2);

    // Validation errors are localized; exceeded free depth warns without blocking.
    set(a, "dropper_compression_mm", "140");
    assert!(!a.apply_panel());
    assert_eq!(a.panel().and_then(|p| p.error.as_deref()), Some(a.lang().t("diagram.seating.err_dropper_compression")));
    a.reset_draft();
    set(a, "insertion_mm", "50");
    assert!(!a.apply_panel());
    assert_eq!(a.panel().and_then(|p| p.error.as_deref()), Some(a.lang().t("diagram.seating.err_min_insertion")));
    a.reset_draft();
    set(a, "free_insertion_depth_mm", "100");
    assert!(a.apply_panel(), "exceeding free depth warns rather than blocking");
    assert!(a.form().unwrap().notes.iter().any(|n| n == a.lang().t("seat.exceeds")));
    set(a, "free_insertion_depth_mm", "180");
    assert!(a.apply_panel());
    assert!(a.form().unwrap().notes.iter().any(|n| n == a.lang().t("seat.fits")));

    // Target mode marks Reggisella A as calculated and disabled.
    a.open_command("saddle");
    a.form_instant("position_control", "saddle_xy");
    assert_eq!(a.form().unwrap().diagram, Some("saddle-xy"));
    assert!(a.apply_panel());
    a.open_command("seatpost");
    let calc_form = a.form().unwrap();
    assert_eq!(calc_form.diagram, Some("seatpost-dropper-calc"));
    assert!(!calc_form.field("exposed_length_mm").unwrap().enabled);

    // Pitched bike: saddle_xy and clamp_xy display and apply ground_controls X/Z consistently.
    let mut pitched: Value = serde_json::from_str(include_str!("../../../../examples/mixte-mounted-assembly-study.json")).unwrap();
    pitched["frame"]["geometry"]["stack"] = serde_json::json!(595.0);
    assert!(a.load(pitched, None, "pitched", false));
    for (mode, prefix, diag, datum) in
        [("saddle_xy", "saddle", "saddle-xy", "extended_saddle_reference"), ("clamp_xy", "clamp", "saddle-clamp", "extended_clamp")]
    {
        a.open_command("saddle");
        a.form_instant("position_control", mode);
        let form = a.form().unwrap();
        assert_eq!(form.diagram, Some(diag));
        let gx = a.doc().drawing.scene["ground_controls"][format!("{prefix}_x")].as_f64().unwrap();
        let gz = a.doc().drawing.scene["ground_controls"][format!("{prefix}_z")].as_f64().unwrap();
        let lx = a.doc().drawing.scene["seating_setup_datums"][datum][0].as_f64().unwrap();
        assert!((gx - lx).abs() > 1.0, "{mode}: pitched bike ground X ({gx}) differs from local setup X ({lx})");
        let shown_x: f64 = form.field("x_mm").unwrap().value.replace(',', ".").parse().unwrap();
        let shown_z: f64 = form.field("z_mm").unwrap().value.replace(',', ".").parse().unwrap();
        assert!((shown_x - gx).abs() < 0.15, "{mode}: shown {shown_x} vs ground {gx}");
        assert!((shown_z - gz).abs() < 0.15, "{mode}: shown {shown_z} vs ground {gz}");
        // Edit only Z by +5 mm; X must stay at its ground coordinate, not jump to local setup datum.
        set(a, "z_mm", &format!("{:.1}", gz + 5.0));
        assert!(a.apply_panel(), "{mode} single-axis ground edit applies");
        let after_x = a.doc().drawing.scene["ground_controls"][format!("{prefix}_x")].as_f64().unwrap();
        let after_z = a.doc().drawing.scene["ground_controls"][format!("{prefix}_z")].as_f64().unwrap();
        assert!((after_x - gx).abs() < 0.2, "{mode}: X drifted {gx} -> {after_x}");
        assert!((after_z - (gz + 5.0)).abs() < 0.2, "{mode}: Z {after_z} vs {}", gz + 5.0);
    }

    // Independent fit datum study: explicit detached state on both panels, no BB targets.
    let detached: Value = serde_json::from_str(include_str!("../../../../examples/independent-seat-fit-study.json")).unwrap();
    assert!(a.load(detached, None, "independent", false));
    a.open_command("saddle");
    let sf = a.form().unwrap();
    assert_eq!(sf.diagram, Some("saddle-detached"));
    assert!(!sf.field("position_control").unwrap().enabled);
    assert!(sf.field("height_mm").is_none() && sf.field("x_mm").is_none());
    a.open_command("seatpost");
    let pf = a.form().unwrap();
    assert_eq!(pf.diagram, Some("seatpost-rigid-detached"));
    assert!(pf.notes.iter().any(|n| n == a.lang().t("seat.unavailable")));
}

#[test]
fn seating_phone_sheet_keeps_badges_on_drawing_and_persists_fold() {
    use egui_kittest::kittest::Queryable as _;
    let mut h = Harness::builder().with_size(Vec2::new(390.0, 844.0)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings::default(), false));
            app.ui(ui);
        },
        None,
    );
    h.step();
    app(&mut h).new_from_starter("road");
    settle(&mut h);
    let lang = app(&mut h).lang();

    for (cmd, key_flag) in [("saddle", "diagram_open_saddle"), ("seatpost", "diagram_open_seatpost")] {
        app(&mut h).open_command(cmd);
        settle(&mut h);
        if app(&mut h).doc().document["seating"].is_null() {
            app(&mut h).form_action("mount_seat");
            settle(&mut h);
        } else {
            // Already mounted on phone starts folded; open via toggle.
            assert!(h.query_by_role_and_label(egui::Role::Button, lang.t("diagram.show")).is_some(), "{cmd} starts folded");
            h.get_by_role_and_label(egui::Role::Button, lang.t("diagram.show")).click();
            settle(&mut h);
        }
        assert_eq!(app(&mut h).settings.flags.get(key_flag), Some(&true));
        let form = app(&mut h).form().unwrap();
        let mut rects = Vec::new();
        for f in form.fields.iter().filter(|f| f.letter.is_some()) {
            let letter = f.letter.unwrap();
            let badge = format!("{letter} — {}", f.label);
            let rect = h.get_by_role_and_label(egui::Role::Button, &badge).rect();
            assert!(rect.width() >= 23.9 && rect.height() >= 23.9, "{cmd} {letter}: {rect:?}");
            for (other, orect) in &rects {
                assert!(!rect.intersects(*orect), "{cmd}: {letter} overlaps {other}: {rect:?} vs {orect:?}");
            }
            rects.push((letter, rect));
        }
        let min_y = rects.iter().map(|(_, r)| r.center().y).fold(f32::INFINITY, f32::min);
        let max_y = rects.iter().map(|(_, r)| r.center().y).fold(f32::NEG_INFINITY, f32::max);
        assert!(max_y - min_y > 60.0, "{cmd}: badges stay on drawing, not one chip row");

        h.get_by_role_and_label(egui::Role::Button, lang.t("diagram.hide")).click();
        settle(&mut h);
        app(&mut h).close_panel();
        app(&mut h).open_command(cmd);
        settle(&mut h);
        assert!(h.query_by_role_and_label(egui::Role::Button, lang.t("diagram.show")).is_some(), "{cmd} fold persists");
    }
}

#[test]
fn tube_profile_diagram_keyboard_bends_phone_and_undo_per_apply() {
    use egui_kittest::kittest::Queryable;

    let mut h = with_sample();
    let lang = app(&mut h).lang();
    let initial = app(&mut h).doc().document.clone();
    let start_steps = steps(app(&mut h));

    app(&mut h).open_command("profile");
    app(&mut h).form_select("member", "down_tube".into());
    settle(&mut h);
    let form = app(&mut h).form().unwrap();
    assert_eq!(form.diagram, Some("tube_profile"));

    // Enabled cross-section and roll badges are focusable buttons on the Section view;
    // switching to Blank & bends shows unavailable badges (C/D in nodes mode, E/F/G with 0 bends) as non-interactive labels.
    let roll_badge = format!("A — {}", form.field("roll_deg").unwrap().label);
    let w_label = form.field("s0.width_mm").unwrap().label.clone();
    let w_badge = format!("W — {w_label}");
    let w_drag = format!("W — {}", lang.f("diagram.tube_profile.drag_handle", &[("field", &w_label)]));
    assert!(h.query_by_role_and_label(egui::Role::Button, &w_badge).is_some(), "schematic W button");
    assert!(h.query_by_role_and_label(egui::Role::Button, &w_drag).is_some(), "live sketch W drag handle has distinct name");

    // Keyboard activation (focus + Enter) on badge A focuses roll_deg.
    h.get_by_role_and_label(egui::Role::Button, &roll_badge).focus();
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("form-field", "roll_deg")))));

    // Keyboard activation on the live sketch W drag handle focuses the W numeric input.
    h.get_by_role_and_label(egui::Role::Button, &w_drag).focus();
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("form-field", "s0.width_mm")))));

    // Switch to Blank & bends view manually: unavailable C/D/E badges are non-interactive labels.
    h.get_by_role_and_label(egui::Role::Button, lang.t("diagram.tube_profile.path_tab")).click();
    settle(&mut h);
    for label in [
        format!("C — {}", form.field("stock_length_mm").unwrap().label),
        format!("D — {}", form.field("trim_start_mm").unwrap().label),
        format!("E — {}", lang.t("tube.chordPosition").trim_end_matches(" (%)")),
    ] {
        assert!(h.query_by_role_and_label(egui::Role::Label, &label).is_some(), "{label} is non-interactive label");
        assert!(h.query_by_role_and_label(egui::Role::Button, &label).is_none(), "{label} is not a clickable button");
    }

    // Read-only C row in nodes mode is keyboard-focusable and auto-selects Blank & bends.
    h.get_by_role_and_label(egui::Role::Button, lang.t("diagram.tube_profile.section")).click();
    settle(&mut h);
    let stock_field = form.field("stock_length_mm").unwrap();
    let stock_row = format!("C — {}: {} mm", stock_field.label, stock_field.value);
    h.get_by_role_and_label(egui::Role::Button, &stock_row).focus();
    settle(&mut h);
    assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("form-field", "stock_length_mm")))));
    assert!(
        h.query_by_role_and_label(egui::Role::Label, &format!("C — {}", stock_field.label)).is_some(),
        "focusing C row auto-switches to Blank & bends view"
    );

    // Pending reference hint before Apply; switching to stock enables C/D and intermediate station B.
    set(app(&mut h), "reference", "stock");
    settle(&mut h);
    assert!(h.query_by_label(lang.t("diagram.tube_profile.pending_reference")).is_some());
    assert!(app(&mut h).apply_panel());
    assert_eq!(steps(app(&mut h)), start_steps + 1);
    app(&mut h).form_action("add_station");
    settle(&mut h);
    let form = app(&mut h).form().unwrap();
    let b_badge = format!("B — {}", form.field("n0.pos").unwrap().label);
    let c_badge = format!("C — {}", form.field("stock_length_mm").unwrap().label);
    assert!(h.query_by_role_and_label(egui::Role::Button, &b_badge).is_some(), "intermediate station enables B");
    assert!(h.query_by_role_and_label(egui::Role::Button, &c_badge).is_some(), "stock mode enables C");
    h.get_by_role_and_label(egui::Role::Button, &b_badge).click();
    settle(&mut h);
    settle(&mut h);
    assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("form-field", "n0.pos")))));

    // Multi-bend end-to-end: add 2 bends, apply, then reorder the committed bends by editing the
    // second saved bend from 70% to 20% and verify each bend keeps its offset/radius and unique names.
    app(&mut h).form_action("add_bend");
    app(&mut h).form_action("add_bend");
    set(app(&mut h), "nb0.fraction", "30");
    set(app(&mut h), "nb0.offset_mm", "-12");
    set(app(&mut h), "nb0.radius_mm", "45");
    set(app(&mut h), "nb1.fraction", "70");
    set(app(&mut h), "nb1.offset_mm", "18");
    set(app(&mut h), "nb1.radius_mm", "60");
    assert!(app(&mut h).apply_panel(), "apply failed: {:?}", app(&mut h).panel().and_then(|p| p.error.clone()));
    assert_eq!(steps(app(&mut h)), start_steps + 2);
    settle(&mut h);
    let bends = geo(app(&mut h))["tube_overrides"]["down_tube"]["bends"].as_array().unwrap().clone();
    assert_eq!(bends.len(), 2);
    assert!((bends[0]["fraction"].as_f64().unwrap() - 0.30).abs() < 1e-6);
    assert!((bends[1]["fraction"].as_f64().unwrap() - 0.70).abs() < 1e-6);

    // Reorder saved bends: move the second committed bend (70%, +18 mm, R 60) ahead of 30% to 20%.
    set(app(&mut h), "b1.fraction", "20");
    assert!(app(&mut h).apply_panel(), "reorder apply failed: {:?}", app(&mut h).panel().and_then(|p| p.error.clone()));
    assert_eq!(steps(app(&mut h)), start_steps + 3);
    settle(&mut h);
    let bends = geo(app(&mut h))["tube_overrides"]["down_tube"]["bends"].as_array().unwrap().clone();
    assert_eq!(bends.len(), 2);
    assert!((bends[0]["fraction"].as_f64().unwrap() - 0.20).abs() < 1e-6);
    assert!((bends[0]["offset_mm"].as_f64().unwrap() - 18.0).abs() < 1e-6);
    assert!((bends[0]["radius_mm"].as_f64().unwrap() - 60.0).abs() < 1e-6);
    assert!((bends[1]["fraction"].as_f64().unwrap() - 0.30).abs() < 1e-6);
    assert!((bends[1]["offset_mm"].as_f64().unwrap() - (-12.0)).abs() < 1e-6);
    assert!((bends[1]["radius_mm"].as_f64().unwrap() - 45.0).abs() < 1e-6);

    let b1 = lang.f("tube.bend", &[("index", "1")]);
    let b2 = lang.f("tube.bend", &[("index", "2")]);
    let offset_label = form.field("stock_length_mm").map(|_| lang.t("tube.offset").trim_end_matches(" (mm)")).unwrap();
    let b1_offset = format!("{b1} · {offset_label}");
    let b2_offset = format!("{b2} · {offset_label}");
    assert_eq!(h.query_all_by_role_and_label(egui::Role::TextInput, &b1_offset).count(), 1);
    assert_eq!(h.query_all_by_role_and_label(egui::Role::TextInput, &b2_offset).count(), 1);
    assert_eq!(h.query_all_by_role_and_label(egui::Role::CheckBox, &lang.f("tube.removeRow", &[("label", &b1)])).count(), 1);
    assert_eq!(h.query_all_by_role_and_label(egui::Role::CheckBox, &lang.f("tube.removeRow", &[("label", &b2)])).count(), 1);

    // Focus Bend 2 offset -> active bend becomes b1 -> clicking badge G focuses b1.radius_mm.
    h.get_by_role_and_label(egui::Role::TextInput, &b2_offset).focus();
    settle(&mut h);
    let g_badge = format!("G — {}", lang.t("tube.radius").trim_end_matches(" (mm)"));
    h.get_by_role_and_label(egui::Role::Button, &g_badge).click();
    settle(&mut h);
    settle(&mut h);
    assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("form-field", "b1.radius_mm")))));

    let before_removal = app(&mut h).doc().document.clone();
    // Remove Bend 1 + Apply -> only one bend remains; clicking G falls back to b0.radius_mm cleanly.
    set(app(&mut h), "b0.remove", "true");
    assert!(app(&mut h).apply_panel());
    assert_eq!(steps(app(&mut h)), start_steps + 4);
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::Button, &g_badge).click();
    settle(&mut h);
    settle(&mut h);
    assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("form-field", "b0.radius_mm")))));

    // Undo restores both bends and the preceding confirmations retain their own revisions.
    let current = app(&mut h).doc().history.current();
    app(&mut h).go_to(current - 1);
    assert_eq!(app(&mut h).doc().document, before_removal);
    app(&mut h).go_to(start_steps - 1);
    assert_eq!(app(&mut h).doc().document, initial);
    app(&mut h).go_to(current);
    app(&mut h).close_panel();
    app(&mut h).open_command("profile");
    app(&mut h).form_select("member", "down_tube".into());
    set(app(&mut h), "roll_deg", "15");
    assert!(app(&mut h).apply_panel());
    assert_eq!(steps(app(&mut h)), start_steps + 5);

    // Phone layout (390x844): starts folded, expands with all 11 disjoint >=24 pt targets, persists fold.
    let mut phone = harness_of(Vec2::new(390.0, 844.0));
    app(&mut phone).open_sample();
    settle(&mut phone);
    app(&mut phone).open_command("profile");
    settle(&mut phone);
    assert!(phone.query_by_role_and_label(egui::Role::Button, lang.t("diagram.show")).is_some(), "phone starts folded");
    phone.get_by_role_and_label(egui::Role::Button, lang.t("diagram.show")).click();
    settle(&mut phone);
    assert_eq!(app(&mut phone).settings.flags.get("diagram_open_profile"), Some(&true));
    assert!(phone.query_by_role_and_label(egui::Role::Button, lang.t("diagram.hide")).is_some(), "phone expanded");
    phone.get_by_role_and_label(egui::Role::Button, lang.t("diagram.hide")).click();
    settle(&mut phone);
    app(&mut phone).close_panel();
    app(&mut phone).open_command("profile");
    settle(&mut phone);
    assert!(phone.query_by_role_and_label(egui::Role::Button, lang.t("diagram.show")).is_some(), "fold persists across reopen");

    // 1280x800 fast Tab with pointer resting inside the form on a Section field:
    // Tabbing from "Grezzo e pieghe" must traverse all six path badges B->C->D->E->F->G in order
    // without switching back to Sezione or jumping focus out to the app toolbar.
    let mut tab_h = harness_of(Vec2::new(1280.0, 800.0));
    app(&mut tab_h).open_sample();
    settle(&mut tab_h);
    app(&mut tab_h).open_command("profile");
    app(&mut tab_h).form_select("member", "down_tube".into());
    set(app(&mut tab_h), "reference", "stock");
    assert!(app(&mut tab_h).apply_panel());
    app(&mut tab_h).form_action("add_station");
    app(&mut tab_h).form_action("add_bend");
    settle(&mut tab_h);

    // Park the pointer on the Section W input inside the form, then switch to Blank & bends.
    let w_input_pos = tab_h.get_by_role_and_label(egui::Role::TextInput, &w_label).rect().center();
    tab_h.event(egui::Event::PointerMoved(w_input_pos));
    tab_h.step();
    tab_h.get_by_role_and_label(egui::Role::Button, lang.t("diagram.tube_profile.path_tab")).focus();
    tab_h.key_press(egui::Key::Enter);
    tab_h.step();
    // Move pointer back onto the form field and leave it resting there while fast-Tabbing.
    tab_h.event(egui::Event::PointerMoved(w_input_pos));
    tab_h.step();
    tab_h.get_by_role_and_label(egui::Role::Button, lang.t("diagram.tube_profile.path_tab")).focus();
    tab_h.step();

    let path_state = egui::Id::NULL.with(("diagram", "tube_profile-path"));
    for expected in ['B', 'C', 'D', 'E', 'F', 'G'] {
        tab_h.key_press(egui::Key::Tab);
        tab_h.step();
        let focused = tab_h.ctx.memory(|m| m.focused());
        assert_eq!(
            focused,
            Some(path_state.with(expected)),
            "fast Tab must stay on Blank & bends badge {expected} even with pointer resting on form (got {focused:?})"
        );
    }
    // Next Tab after G enters the panel's own controls (member selector), never the app toolbar.
    tab_h.key_press(egui::Key::Tab);
    tab_h.step();
    let panel_rect = app(&mut tab_h).probe.window.expect("floating profile panel");
    let next_focus = tab_h.ctx.memory(|m| m.focused()).expect("focus after G");
    let next_rect = tab_h.ctx.read_response(next_focus).expect("response after G").rect;
    assert!(
        panel_rect.intersects(next_rect),
        "Tab after G must stay inside the profile panel ({panel_rect:?}), not jump to toolbar ({next_rect:?})"
    );
}

#[test]
fn slider_picker_numeric_and_stop_edits_each_confirm_separately() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("from_catalog");
    a.form_select("slot", "rear_dropout".into());
    if geo(a)["rear_triangle"].is_null() {
        a.form_action("slide.seed");
    }
    a.form_select("slide.wheel.12", "true".into());
    let form = a.form().unwrap();
    assert_eq!(form.diagram, Some("slider_fit"));
    assert!(
        form.field("slide.apply").is_some_and(|field| field.enabled),
        "{:?}",
        form.fields.iter().map(|f| (&f.key, &f.value)).collect::<Vec<_>>()
    );
    let tip = a.doc().history.current();
    a.form_action("slide.apply");
    let pair = &a.doc().document["component_presets"]["rear_dropout"];
    assert_eq!(pair["interfaces"]["motion"], "horizontal", "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().history.current(), tip + 1);
    a.form_action("slide.edit");
    let before = a.doc().document.clone();
    let start = geo(a)["chainstay"].as_f64().unwrap();
    for p in ["7.5", "0", "-7.5", "2.2"] {
        a.form_action(&format!("slide.move.{p}"));
        assert_eq!(geo(a)["rear_triangle"]["dropouts"]["slider_position_mm"].as_f64(), p.parse().ok(), "{:?}", a.panel().unwrap().error);
    }
    set(a, "slider_position_mm", "3.4");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert!(geo(a)["chainstay"].as_f64().unwrap() > start + 3.);
    assert_eq!(a.doc().history.current(), tip + 6);
    a.form_select("slide.view", "shell".into());
    let form = a.form().unwrap();
    assert_eq!(form.fields.iter().filter_map(|f| f.letter).collect::<String>(), "GHIJKLM");
    assert!(form.field("hub_old_mm").is_some_and(|f| f.value.contains("1")));
    a.go_to(tip + 1);
    assert!(a.doc().document == before);
}

#[test]
fn slider_live_readings_follow_chain_and_selected_belt_at_both_stops() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("from_catalog");
    a.form_select("slot", "rear_dropout".into());
    a.form_action("slide.seed");
    a.form_select("slide.wheel.12", "true".into());
    a.form_action("slide.apply");
    let mut doc = a.doc().document.clone();
    let gravel: Value = serde_json::from_str(include_str!("../../../../examples/gravel-drivetrain.json")).unwrap();
    let drive = &mut doc["drivetrain"];
    *drive = gravel["drivetrain"].clone();
    drive["chainrings"] = serde_json::json!([{"teeth":40,"chainline_mm":47.5,"thickness_mm":3.}]);
    drive["cassette"] = serde_json::json!([{"teeth":18,"chainline_mm":47.5,"thickness_mm":2.}]);
    drive["selected_chainring"] = 0.into();
    drive["selected_cog"] = 0.into();
    for mode in ["single_speed", "belt"] {
        doc["drivetrain"]["sizing"] =
            serde_json::json!({"mode":mode,"belt_pitch_mm":11,"belt_teeth":if mode=="belt"{vec![104,106]}else{vec![]}});
        assert!(a.load(doc.clone(), None, "test", false));
        a.open_command("rear_triangle");
        if mode == "belt" {
            a.form_select("slide.belt", "106".into());
        }
        let mut previous = String::new();
        for p in ["-7.5", "0", "7.5"] {
            a.form_action(&format!("slide.move.{p}"));
            let form = a.form().unwrap();
            let sizing = &a.doc().drawing.scene["drivetrain"]["metrics"]["sizing"];
            let fit = if mode == "belt" { &sizing["candidates"][1] } else { &sizing["fixed_chain_fit"] };
            assert!(fit["center_distance_mm"].is_number(), "{sizing}");
            assert_eq!(
                form.field("slide.delta").unwrap().value,
                format!("{} mm", a.settings.units.format(fit["delta_mm"].as_f64().unwrap(), a.lang()))
            );
            assert!(!form.field("slide.reserve").unwrap().value.is_empty());
            for key in ["derailleur_mount", "brake_mount"] {
                assert!(form.field(key).unwrap().value.contains(&a.settings.units.format(p.parse().unwrap(), a.lang())));
            }
            let wheelbase = form.field("wheelbase").unwrap().value.clone();
            assert_ne!(wheelbase, previous);
            previous = wheelbase;
        }
    }
}

#[test]
fn slider_resize_requires_consent_and_fractional_stops_survive_apply_and_reopen() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("rear_triangle");
    a.form_action("seed");
    let mut doc = a.doc().document.clone();
    // Keep the new endpoints on the shorter fixed plate and outside the proposed sweep.
    let rear = &mut doc["geometry"]["rear_triangle"];
    for stay in rear["stays"].as_object_mut().unwrap().values_mut() {
        stay["end_offset_mm"] = serde_json::json!([15., 0., 6.]);
    }
    rear["dropouts"]["plate_length_mm"] = serde_json::json!(20.32 + 12.);
    assert!(a.load(doc, None, "test", false));
    a.settings.units = bikecraft_egui::settings::Units::Inches;
    a.open_command("from_catalog");
    a.form_select("slot", "rear_dropout".into());
    a.form_select("slide.pair", "pmw-ds1004-dr4041-dr4137".into());
    a.form_select("slide.wheel.12", "true".into());
    let f = a.form().unwrap();
    let key = &f.fields.iter().find(|f| f.key.starts_with("resize.")).unwrap().key;
    assert!(!f.field("slide.apply").unwrap().enabled);
    let unchanged = a.doc().document.clone();
    a.form_action("slide.apply");
    assert!(a.doc().document == unchanged);
    a.form_select(key, "true".into());
    a.form_action("slide.apply");
    assert!(geo(a)["rear_triangle"]["dropouts"]["plate_length_mm"].as_f64().unwrap() > 32.32, "{:?}", a.panel().unwrap().error);
    a.form_action("slide.edit");
    assert_eq!(a.panel().unwrap().cmd, "rear_triangle");
    set(a, "slider_position_mm", "0,4");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    let doc = a.doc().document.clone();
    assert_eq!(geo(a)["rear_triangle"]["dropouts"]["slider_position_mm"], 10.16);
    assert!(a.load(doc, None, "test", false));
    a.open_command("rear_triangle");
    a.form_select("slide.view", "shell".into());
    assert_eq!(geo(a)["rear_triangle"]["dropouts"]["slider_max_mm"], 10.16);
    assert!(a.form().unwrap().field("slide.details").is_some());
}

fn mount_slider(a: &mut BikeCraftApp, id: &str) {
    a.open_command("from_catalog");
    a.form_select("slot", "rear_dropout".into());
    a.form_select("slide.pair", id.into());
    a.form_action("slide.seed");
    a.form_select("slide.wheel.12", "true".into());
    a.form_action("slide.apply");
    assert_eq!(a.doc().document["component_presets"]["rear_dropout"]["id"], id, "{:?}", a.panel().unwrap().error);
}

#[test]
fn slider_sources_follow_spacing_in_the_picker_and_offline_snapshot() {
    use bikecraft_egui::i18n::Lang;
    let mut h = with_sample();
    let a = app(&mut h);
    mount_slider(a, "alternator-fm-142-geared");
    for picker in [true, false] {
        if !picker {
            a.form_action("slide.edit");
        }
        a.form_select("slide.view", "shell".into());
        a.form_action("slide.details");
        for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
            a.settings.lang = lang;
            a.reset_draft();
            assert_eq!(a.panel().unwrap().cmd, if picker { "from_catalog" } else { "rear_triangle" });
            let f = a.form().unwrap();
            assert!(f.field("slide.oldPair").is_none());
            let k = f.field("hub_old_mm").unwrap();
            assert!(k.value.starts_with("142"));
            assert_eq!(k.hint.as_deref(), Some(lang.t("slide.maker")));
            assert!(f.notes.iter().any(|note| note.contains(&format!("K {}", lang.t("slide.maker")))));
            let Kind::Table { columns, rows } = &f.field("slide.sources").unwrap().kind else { panic!() };
            assert_eq!(columns[0], lang.t("slide.field"));
            let mount = rows.iter().filter(|r| r[0] == lang.t("slide.derailleur_mount")).collect::<Vec<_>>();
            assert_eq!(mount.len(), 1);
            assert_eq!(mount[0][1], lang.t("slide.hanger"));
            assert_eq!(mount[0][2].lines().count(), 2);
            assert!(rows.iter().all(|r| r[..2].iter().all(|v| !v.contains('_') && !v.starts_with("slide."))));
        }
    }
    a.form_action("slide.detach");
    assert!(a.form().unwrap().field("slide.custom").is_some());
    a.form_action("slide.detach");
    assert!(a.form().unwrap().field("slide.custom").is_none());
}

#[test]
fn slider_rejects_bad_position_inline_and_a_post_mount_brake_on_a_flat_insert() {
    let mut h = with_sample();
    let a = app(&mut h);
    mount_slider(a, "alternator-fm-142-ss");
    a.form_action("slide.edit");
    for (bad, stop) in [("25", "7,5"), ("-25", "-7,5")] {
        let before = a.doc().document.clone();
        set(a, "slider_position_mm", bad);
        assert!(!a.apply_panel());
        let form = a.form().unwrap();
        let i = a.panel().unwrap().focus.unwrap();
        assert_eq!(form.fields[i].key, "slider_position_mm");
        assert!(form.fields[i].error.as_ref().unwrap().contains(stop));
        assert_eq!(a.doc().document, before);
        set(a, "slider_position_mm", stop);
        assert!(a.apply_panel());
    }
    a.open_command("brakes");
    a.form_select("side", "rear".into());
    a.form_action("add");
    assert_eq!(a.form().unwrap().field("mount_family").unwrap().value, "flat_mount");
    let before = a.doc().document.clone();
    set(a, "mount_family", "post_mount");
    assert!(!a.apply_panel());
    let reason = a.panel().unwrap().error.as_deref().unwrap();
    assert!(reason.contains("flat mount") && reason.contains("post mount"), "{reason}");
    assert_eq!(a.doc().document, before);
}

#[test]
fn slider_configure_chain_reports_single_speed_fit_and_geared_status() {
    use bikecraft_core::drive_config::Rear;
    let mut h = with_sample();
    let a = app(&mut h);
    mount_slider(a, "alternator-fm-142-geared");
    for rear in [Rear::Cog, Rear::Cassette] {
        a.open_command("drive_wizard");
        let drive = a.panel_mut().unwrap().drive.as_mut().unwrap();
        drive.set_rear(rear);
        if rear == Rear::Cassette {
            drive.set_speeds(10);
        }
        assert!(a.apply_panel(), "{:?}", a.panel().and_then(|p| p.drive.as_ref()).and_then(|d| d.error.clone()));
        a.open_command("rear_triangle");
        let f = a.form().unwrap();
        let sizing = &a.doc().drawing.scene["drivetrain"]["metrics"]["sizing"];
        if rear == Rear::Cog {
            assert_eq!(sizing["mode"], "single_speed");
            assert!(sizing["fixed_chain_fit"]["center_distance_mm"].is_number(), "{sizing}");
            for key in ["slide.target", "slide.delta", "slide.range", "slide.reserve"] {
                assert!(f.field(key).is_some_and(|field| !field.value.is_empty()), "{key}");
            }
        } else {
            assert_eq!(f.field("slide.target").unwrap().value, a.lang().t("slide.derailleur"), "{sizing}");
            assert!(f.field("derailleur_mount").unwrap().value.contains(a.lang().t("slide.mounted")));
        }
    }
}

#[test]
fn slider_picker_localizes_every_variant_and_keeps_fixture_spacing_distinct() {
    use bikecraft_egui::i18n::Lang;
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("from_catalog");
    a.form_select("slot", "rear_dropout".into());
    a.form_select("slide.view", "shell".into());
    a.form_action("slide.details");
    let picker = a.form().unwrap();
    let Kind::Choice(options) = &picker.field("slide.pair").unwrap().kind else { panic!() };
    assert_eq!(options.len(), 19);
    for (id, _) in options {
        a.form_select("slide.pair", id.clone());
        for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
            a.settings.lang = lang;
            let f = a.form().unwrap();
            let Kind::Table { rows, .. } = &f.field("slide.sources").unwrap().kind else { panic!() };
            for row in rows {
                assert!(row[..2].iter().all(|v| !v.is_empty() && !v.contains('_') && !v.starts_with("slide.")), "{id} {lang:?} {row:?}");
                assert!(!row[2].is_empty(), "{id} {lang:?} {row:?}");
            }
            if id == "pmw-ds1004-dr4009-dr4006" {
                assert_eq!(f.field("hub_old_mm").unwrap().hint.as_deref(), Some(lang.t("slide.fixture")));
                assert!(f.notes.iter().any(|note| note.contains(&format!("K {}", lang.t("slide.fixture")))));
            }
        }
    }
}

/// A cable guide's channels and a waypoint's channel are counts: a fraction is
/// refused with the range, never rounded or saved.
#[test]
fn a_fraction_of_a_cable_channel_is_refused_and_not_rounded() {
    for key in ["g.channels", "w0.channel"] {
        let mut h = with_sample();
        app(&mut h).open_command("routing");
        app(&mut h).form_action("add_guide");
        if key == "w0.channel" {
            app(&mut h).form_action("add_route");
            settle(&mut h);
            set(app(&mut h), "w0.type", "guide");
        }
        settle(&mut h);
        let before = (app(&mut h).doc().document.clone(), steps(app(&mut h)));
        set(app(&mut h), key, "1.5");
        settle(&mut h);
        assert!(!app(&mut h).apply_panel(), "{key}: accepted");
        settle(&mut h);
        let lang = app(&mut h).lang();
        let said = app(&mut h).panel().unwrap().error.clone().unwrap();
        assert!(said.contains(lang.t("diagram.refusal.whole")) && said.contains('1') && said.contains('4'), "{key}: {said}");
        let panel = app(&mut h).panel().unwrap();
        assert_eq!(panel.error_field.map(|i| panel.draft_keys[i].as_str()), Some(key), "{said}");
        assert_eq!((app(&mut h).doc().document.clone(), steps(app(&mut h))), before, "{key}");
    }
}

/// Types over a box as a person does, through the window's own reading of its boxes.
fn type_box(h: &mut Harness<'static, State>, key: &str, text: &str) {
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("form-field", key))));
    h.run_steps(2);
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(egui::Id::NULL.with(("form-field", key))), "no box {key}");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.to_owned()));
    h.run_steps(3);
    let panel = app(h).panel().unwrap();
    let i = panel.draft_keys.iter().position(|k| k == key).unwrap_or_else(|| panic!("{key} in {:?}", panel.draft_keys));
    assert_eq!(panel.draft[i], text, "{key} not typed");
}

/// Press on a refused box, type in another one, then in its own: the sentence
/// stays through the first and goes with the second.
fn refusal_keeps_to_its_box(h: &mut Harness<'static, State>, key: &str, bad: &str, other: &str, typed: &str, good: &str) -> Option<String> {
    settle(h);
    type_box(h, key, bad);
    assert!(!app(h).apply_panel(), "{key} {bad:?}: accepted");
    settle(h);
    let said = app(h).panel().unwrap().error.clone().expect("a sentence");
    type_box(h, other, typed);
    let after = app(h).panel().unwrap().error.clone();
    if after.as_ref() != Some(&said) {
        return Some(format!("{key}={bad:?} {said:?}: typing {other} left {after:?}"));
    }
    type_box(h, key, good);
    let after = app(h).panel().unwrap().error.clone();
    after.map(|e| format!("{key}={bad:?}: typing {key} left {e:?}"))
}

/// R8B-02: a count box's refusal is about that box only, typed as a person types, in
/// the chain panel too, which used to drop every refusal on any edit.
#[test]
fn a_refusal_of_one_box_stays_while_another_is_typed() {
    let chain = |h: &mut Harness<'static, State>| {
        let doc = serde_json::from_str(include_str!("../../../../examples/gravel-drivetrain.json")).unwrap();
        assert!(app(h).load(doc, None, "opened", true));
        app(h).open_command("chain");
    };
    let mut wrong = Vec::new();
    // (A blank box is not refused here: the value is then left to the core.)
    for bad in ["1.5", "abc"] {
        let mut h = harness();
        chain(&mut h);
        wrong.extend(refusal_keeps_to_its_box(&mut h, "extra_pairs", bad, "chain_pitch_mm", "13", "1"));
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}

/// A chain panel's mode turns boxes off: choosing another one takes the refusal of
/// such a box with it.
#[test]
fn a_new_chain_mode_takes_a_refusal_away() {
    let mut h = harness();
    let doc = serde_json::from_str(include_str!("../../../../examples/gravel-drivetrain.json")).unwrap();
    assert!(app(&mut h).load(doc, None, "opened", true));
    app(&mut h).open_command("chain");
    settle(&mut h);
    type_box(&mut h, "extra_pairs", "1.5");
    assert!(!app(&mut h).apply_panel());
    settle(&mut h);
    assert!(app(&mut h).panel().unwrap().error.is_some());
    let (label, belt) = {
        let form = app(&mut h).form().unwrap();
        let mode = form.field("mode").unwrap();
        let Kind::Choice(options) = &mode.kind else { panic!("mode is not a list") };
        (mode.label.clone(), options.iter().find(|(v, _)| v == "belt").unwrap().1.clone())
    };
    {
        use egui_kittest::kittest::Queryable as _;
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, &label).click();
        h.run_steps(3);
        h.get_by_label(&belt).click();
        h.run_steps(3);
    }
    let panel = app(&mut h).panel().unwrap();
    assert_eq!(panel.error, None, "{:?}", panel.draft);
}
