use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::engine;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::Settings;
use bikecraft_ui_kit::panels;
use egui::{Event, Key, Modifiers, Pos2, Rect, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::Value;

type State = Option<BikeCraftApp>;
type HistoryRow = (String, String, Value, String);

fn harness() -> Harness<'static, State> {
    harness_at(Vec2::new(1440.0, 900.0))
}

fn harness_at(size: Vec2) -> Harness<'static, State> {
    let settings = Settings { lang: Lang::It, ..Settings::default() };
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

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..4 {
        h.step();
    }
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn history(app: &BikeCraftApp) -> (usize, Vec<HistoryRow>, bool) {
    (
        app.doc().history.current(),
        app.doc()
            .history
            .steps()
            .iter()
            .map(|step| (step.kind.clone(), step.detail.clone(), step.document.clone(), step.revision.clone()))
            .collect(),
        app.doc().history.can_redo(),
    )
}

fn load_longtail(h: &mut Harness<'static, State>) {
    let doc = serde_json::from_str(include_str!("../../../../examples/longtail-559-406-frame.json")).unwrap();
    assert!(app(h).load(doc, None, "test", true));
    app(h).open_command("chainstays");
    settle(h);
}

fn cancel(h: &mut Harness<'static, State>) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Annulla").click();
    settle(h);
}

fn set(app: &mut BikeCraftApp, key: &str, text: &str) {
    let form = app.form().expect("form");
    let index = form.fields.iter().position(|field| field.key == key).unwrap_or_else(|| panic!("missing {key}"));
    app.panel_mut().unwrap().draft[index] = text.into();
}

fn bends(app: &BikeCraftApp, role: &str) -> Vec<Value> {
    engine::geometry(&app.doc().document)["rear_triangle"]["stays"][role]["bends"].as_array().cloned().unwrap_or_default()
}

fn edit_number(h: &mut Harness<'static, State>, key: &str, text: &str) {
    let (label, current, index) = {
        let app = app(h);
        let form = app.form().expect("form");
        let (index, field) = form.fields.iter().enumerate().find(|(_, field)| field.key == key).expect("numeric field");
        (field.label.clone(), field.value.clone(), index)
    };
    app(h).panel_mut().unwrap().focus = Some(index);
    settle(h);
    let input = h
        .query_all_by_role_and_label(egui::accesskit::Role::TextInput, &label)
        .find(|node| node.accesskit_node().value().as_deref() == Some(current.as_str()))
        .expect("numeric input");
    input.click();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(Event::Text(text.into()));
    h.key_press(Key::Enter);
    settle(h);
}

fn canvas_text(h: &Harness<'static, State>) -> Vec<String> {
    h.output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some(text.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

fn painted_clearance_rows<'a>(h: &'a Harness<'static, State>) -> Vec<(&'a egui::epaint::TextShape, Rect)> {
    let panel = h.state().as_ref().unwrap().probe.layout.unwrap().params.unwrap();
    h.output().shapes.iter().filter_map(|s| {
        let egui::Shape::Text(t) = &s.shape else { return None };
        let text = t.galley.text();
        let rect = t.galley.rect.translate(t.pos.to_vec2());
        (panel.intersect(s.clip_rect).intersect(rect).is_positive() && (text.contains("H · ") || text.contains("I · ")))
            .then_some((t, s.clip_rect))
    }).collect()
}

fn painted_clearance(h: &Harness<'static, State>) -> String {
    painted_clearance_rows(h).iter().map(|(row, _)| row.galley.text()).collect::<Vec<_>>().join(" · ")
}

fn scroll_clearance(h: &mut Harness<'static, State>) {
    let panel = app(h).probe.layout.unwrap().params.unwrap();
    let y = h.query_all_by(|n| n.role() == egui::Role::ScrollBar)
        .map(|n| n.rect())
        .find(|r| r.height() > r.width() && panel.contains(r.center()))
        .map_or(panel.bottom() - 62.0, |r| r.center().y);
    h.event(Event::PointerMoved(egui::pos2(panel.right() - 26.0, y)));
    for _ in 0..30 {
        let readings = painted_clearance(h);
        if readings.contains("H · ") && readings.contains("I · ") {
            break;
        }
        h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -32.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(3);
    }
}

#[test]
fn piece_h_stay_clearance_readout_matches_the_canvas_during_drag_and_after_escape() {
    let mut h = harness_at(Vec2::new(1650.0, 962.0));
    let doc = serde_json::from_str(include_str!("../../../../tests/fixtures/rear_clearance_assumed_29.json")).unwrap();
    assert!(app(&mut h).load(doc, None, "test", true));
    app(&mut h).open_command("chainstays");
    app(&mut h).form_action("add_bend");
    assert!(app(&mut h).apply_panel());
    app(&mut h).close_panel();
    app(&mut h).open_command("chainstays");
    app(&mut h).form_select("diagram_view", "plan".into());
    settle(&mut h);
    scroll_clearance(&mut h);
    let read = |h: &Harness<'static, State>| {
        let panel = h.state().as_ref().unwrap().probe.layout.unwrap().params.unwrap();
        let canvas: Vec<_> = h.output().shapes.iter().filter_map(|s| {
            let egui::Shape::Text(t) = &s.shape else { return None };
            let text = t.galley.text();
            (!panel.contains(t.pos) && (text.contains("H · ") || text.contains("I · ")) && text.contains(':')).then_some(text)
        }).collect();
        assert_eq!(canvas.len(), 2, "{canvas:?}");
        let full = canvas.join(" · ");
        let expected = full.replace("Luce pneumatico posteriore", "Pneumatico posteriore").replace("Luce corona:", "Corona:");
        let actual = painted_clearance(h);
        assert_eq!(actual, expected, "the panel shows both full canvas readings");
        actual
    };
    let initial = read(&h);
    assert_eq!(
        initial,
        "⚠ H · Pneumatico posteriore (effettivo): 0,6…1,6 mm · Gioco ridotto · ⚠ I · Corona: -2,7…-1,7 mm · Interferenza"
    );
    let drag = |h: &mut Harness<'static, State>, delta| {
        let a = app(h);
        let at = a.probe.handles[0].center();
        let moved = at + egui::vec2(0.0, delta * a.doc().plan_view.unwrap().scale);
        h.event(Event::PointerMoved(at));
        h.step();
        h.event(Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.step();
        h.event(Event::PointerMoved(moved));
        settle(h);
        assert!(app(h).drag.is_some());
        moved
    };
    let release = |h: &mut Harness<'static, State>, pos| {
        h.event(Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.run();
    };
    let moved = drag(&mut h, 12.5);
    assert_ne!(read(&h), initial);
    let tokens = app(&mut h).tokens;
    let check_rows = |h: &Harness<'static, State>, tyre_warning: bool| {
        let rows = painted_clearance_rows(h);
        assert_eq!(rows.len(), 2, "H and I have separate visible rows");
        for ((row, clip), warned) in rows.iter().zip([tyre_warning, !tyre_warning]) {
            assert!(clip.contains_rect(Rect::from_min_size(row.pos, row.galley.size())), "clipped: {}", row.galley.text());
            let ink = row.override_text_color.unwrap_or(row.galley.job.sections[0].format.color);
            let ink = if ink == egui::Color32::PLACEHOLDER { row.fallback_color } else { ink };
            assert_eq!(ink, if warned { tokens.warning } else { tokens.text_dim }, "{}", row.galley.text());
        }
        if tyre_warning {
            assert_eq!(rows[0].0.galley.rows.len(), 2, "H wraps as it enters the warning state");
        }
    };
    check_rows(&h, false);
    let scale = app(&mut h).doc().plan_view.unwrap().scale;
    let moved = moved - egui::vec2(0.0, 42.0 * scale);
    h.event(Event::PointerMoved(moved));
    settle(&mut h);
    assert!(app(&mut h).drag.is_some());
    check_rows(&h, true);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(read(&h), initial);
    release(&mut h, moved);
    let moved = drag(&mut h, 12.5);
    let preview = read(&h);
    release(&mut h, moved);
    assert_eq!(read(&h), preview, "release keeps the preview values");
    edit_number(&mut h, "bend:0:offset_y_mm", "-5");
    scroll_clearance(&mut h);
    assert_ne!(read(&h), preview);

    assert!(app(&mut h).apply_panel(), "{:?}", app(&mut h).panel().unwrap().error);
    app(&mut h).form_instant("per_side", "true");
    assert!(app(&mut h).apply_panel(), "{:?}", app(&mut h).panel().unwrap().error);
    assert_eq!(app(&mut h).form().unwrap().field("per_side").unwrap().value, "true");
    app(&mut h).form_select("side", "drive".into());
    settle(&mut h);
    edit_number(&mut h, "bend:0:offset_y_mm", "15");
    assert!(app(&mut h).apply_panel(), "{:?}", app(&mut h).panel().unwrap().error);
    settle(&mut h);
    scroll_clearance(&mut h);
    let drive = read(&h);
    app(&mut h).form_select("side", "left".into());
    settle(&mut h);
    scroll_clearance(&mut h);
    let left = read(&h);
    assert_ne!(drive, left);
    app(&mut h).form_select("side", "drive".into());
    settle(&mut h);
    scroll_clearance(&mut h);
    assert_eq!(read(&h), drive);
    app(&mut h).form_select("diagram_view", "side".into());
    h.run();
    assert!(!painted_clearance(&h).contains("(effettivo):"), "the live Plan row leaves the side view");
    app(&mut h).form_select("diagram_view", "plan".into());
    h.run();
    scroll_clearance(&mut h);
    assert_ne!(read(&h), left);

    app(&mut h).settings.units = bikecraft_egui::settings::Units::Inches;
    settle(&mut h);
    scroll_clearance(&mut h);
    assert!(read(&h).contains(" in"));
    app(&mut h).settings.ui_scale = 1.5;
    h.set_size(egui::vec2(320.0, 568.0));
    h.run();
    scroll_clearance(&mut h);
    assert!(!canvas_text(&h).iter().any(|line| line.contains("H · Luce pneumatico posteriore")));
    assert!(painted_clearance(&h).contains(" in"), "the panel keeps the readings on a phone");

    app(&mut h).settings.ui_scale = 1.0;
    h.set_size(egui::vec2(1650.0, 962.0));
    app(&mut h).new_from_starter("metal_aluminium_gravel_m");
    app(&mut h).open_command("chainstays");
    app(&mut h).form_select("diagram_view", "plan".into());
    h.run();
    scroll_clearance(&mut h);
    let nominal = read(&h);
    assert!(nominal.contains("nominale") && nominal.contains("Nessuna corona selezionata"), "{nominal}");
}

#[test]
fn stay_actions_share_a_preview_until_apply_or_discard() {
    let mut h = harness();
    load_longtail(&mut h);
    let original_doc = app(&mut h).doc().document.clone();
    let original_history = history(app(&mut h));

    app(&mut h).form_action("add_bend");
    settle(&mut h);
    assert!(
        !h.get_by_role_and_label(egui::accesskit::Role::Button, "Applica").accesskit_node().is_disabled(),
        "button-only preview enables Apply"
    );
    assert_ne!(app(&mut h).doc().document, original_doc);
    assert_eq!(history(app(&mut h)), original_history, "preview must not touch history");
    app(&mut h).form_instant("per_side", "true");
    assert_eq!(app(&mut h).form().unwrap().field("per_side").unwrap().value, "true");
    assert_eq!(history(app(&mut h)), original_history, "side mode stays in the bend preview");
    app(&mut h).form_action("unlock_catalog");
    assert_eq!(history(app(&mut h)), original_history, "catalogue unlock must not commit");
    cancel(&mut h);
    assert_eq!(app(&mut h).doc().document, original_doc);
    assert_eq!(history(app(&mut h)), original_history, "Annulla restores document and history exactly");
    assert!(app(&mut h).panel().is_none());

    app(&mut h).open_command("chainstays");
    app(&mut h).form_action("add_bend");
    assert!(app(&mut h).apply_panel(), "Apply failed: {:?}", app(&mut h).panel().unwrap().error);
    let applied_history = history(app(&mut h));
    assert_eq!(applied_history.1.len(), original_history.1.len() + 1);
    app(&mut h).form_instant("per_side", "true");
    assert_eq!(history(app(&mut h)), applied_history);
    assert!(app(&mut h).apply_panel());
    assert_eq!(history(app(&mut h)).1.len(), applied_history.1.len() + 1, "confirmed side mode is its own step");
}

#[test]
fn previews_preserve_redo_and_each_apply_is_one_step() {
    let mut h = harness();
    load_longtail(&mut h);
    app(&mut h).form_instant("per_side", "true");
    assert!(app(&mut h).apply_panel());
    let current = app(&mut h).doc().history.current();
    app(&mut h).go_to(current - 1);
    let original_doc = app(&mut h).doc().document.clone();
    let original_history = history(app(&mut h));
    assert!(original_history.2, "test needs a pre-existing redo branch");

    app(&mut h).form_action("add_bend");
    app(&mut h).form_action("add_bend");
    assert_ne!(app(&mut h).doc().document, original_doc);
    assert_eq!(history(app(&mut h)), original_history, "Add and redo branch stay untouched before Apply");
    let ctx = h.ctx.clone();
    app(&mut h).run(bikecraft_egui::io::Action::Undo, &ctx);
    app(&mut h).run(bikecraft_egui::io::Action::Redo, &ctx);
    assert_eq!(history(app(&mut h)), original_history, "pending Undo/Redo is guarded");
    assert!(app(&mut h).apply_panel());
    let once = history(app(&mut h));
    assert_eq!(once.0, original_history.0 + 1, "Apply advances exactly one step from the pre-session current index");
    assert_eq!(once.1.len(), original_history.0 + 2, "Apply truncates the old redo branch before pushing one step");

    edit_number(&mut h, "bend:0:fraction", "20");
    assert_eq!(history(app(&mut h)).0, once.0, "the repeated edit is still a preview");
    assert!(app(&mut h).apply_panel());
    assert_eq!(history(app(&mut h)).1.len(), once.1.len() + 1, "A new Apply adds one step");

    let mut h = harness();
    load_longtail(&mut h);
    app(&mut h).form_instant("per_side", "true");
    assert!(app(&mut h).apply_panel());
    let current = app(&mut h).doc().history.current();
    app(&mut h).go_to(current - 1);
    let original_doc = app(&mut h).doc().document.clone();
    let original_history = history(app(&mut h));
    app(&mut h).form_action("add_bend");
    cancel(&mut h);
    assert_eq!(app(&mut h).doc().document, original_doc);
    assert_eq!(history(app(&mut h)), original_history, "Cancel preserves the original redo branch");
}

#[test]
fn actual_result_identifies_new_row_and_remove_clears_marker() {
    let mut h = harness();
    load_longtail(&mut h);
    app(&mut h).form_action("add_bend");
    settle(&mut h);
    let rows = bends(app(&mut h), "chain_drive");
    assert_eq!(rows.len(), 2, "inherited B1 is materialized alongside new B2");
    assert!(rows[1]["offset_z_mm"].as_f64().unwrap().abs() < 1e-9, "new row is in plane");
    assert!((rows[1]["fraction"].as_f64().unwrap() - 0.63).abs() < 0.02, "actual result, not predicted 50%: {}", rows[1]);
    let _ = h.get_by_role_and_label(egui::accesskit::Role::Heading, "B2 · Nuova");
    assert!(
        h.ctx.memory(|memory| memory.has_focus(egui::Id::NULL.with(("form-field", "bend:1:offset_y_mm")))),
        "the actual inserted row receives focus"
    );

    app(&mut h).form_action("remove_bend:1");
    settle(&mut h);
    assert_eq!(bends(app(&mut h), "chain_drive").len(), 1);
    assert_eq!(
        h.query_all_by_role_and_label(egui::accesskit::Role::Heading, "B2 · Nuova").count(),
        0,
        "Removing the tracked row clears Nuova"
    );
}

#[test]
fn save_completion_during_next_edit_preserves_dirty_state() {
    let mut h = harness();
    load_longtail(&mut h);
    let dir = std::env::temp_dir().join(format!("bikecraft-sc2-stays-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    app(&mut h).doc_mut().path = Some(dir.join("stay.json"));

    app(&mut h).form_action("add_bend");
    assert!(app(&mut h).apply_panel());
    let applied_doc = app(&mut h).doc().document.clone();
    let applied_history = history(app(&mut h));
    let ctx = h.ctx.clone();
    app(&mut h).save_doc(0, &ctx, false);
    app(&mut h).form_action("add_bend");
    settle(&mut h); // Save completion arrives while the next bend is pending.
    cancel(&mut h);
    assert_eq!(app(&mut h).doc().document, applied_doc);
    assert_eq!(history(app(&mut h)), applied_history);
    assert!(!app(&mut h).doc().dirty(), "Cancel keeps the completed Save clean");

    app(&mut h).open_command("chainstays");
    let before = history(app(&mut h));
    app(&mut h).form_action("add_bend");
    assert!(app(&mut h).apply_panel());
    let ctx = h.ctx.clone();
    app(&mut h).save_doc(0, &ctx, false);
    set(app(&mut h), "bend:0:fraction", "20");
    settle(&mut h);
    assert!(app(&mut h).apply_panel());
    let after = history(app(&mut h));
    assert_eq!(after.1.len(), before.1.len() + 2, "each Apply adds one step");
    assert!(app(&mut h).doc().dirty(), "the new revision is dirty against the completed Save");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn straight_stay_marks_only_the_actual_inserted_row() {
    let mut h = harness();
    let doc = serde_json::from_str(include_str!("../../../../tests/fixtures/rear_clearance_assumed_29.json")).unwrap();
    assert!(app(&mut h).load(doc, None, "test", true));
    app(&mut h).open_command("chainstays");
    settle(&mut h);
    app(&mut h).form_action("add_bend");
    settle(&mut h);
    let rows = bends(app(&mut h), "chain_drive");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["offset_z_mm"].as_f64().unwrap(), 0.0);
    let _ = h.get_by_role_and_label(egui::accesskit::Role::Heading, "B1 · Nuova");
}

#[test]
fn independent_canvas_drag_is_blocked_while_preview_is_pending() {
    let mut h = harness();
    load_longtail(&mut h);
    app(&mut h).form_action("add_bend");
    settle(&mut h);
    let preview = app(&mut h).doc().document.clone();
    let before = history(app(&mut h));
    let at = app(&mut h)
        .probe
        .handles
        .iter()
        .map(|rect| rect.center())
        .find(|point| point.x > 260.0 && point.x < 1150.0 && point.y > 150.0 && point.y < 800.0)
        .expect("an uncovered canvas handle");
    h.event(Event::PointerMoved(at));
    h.step();
    h.event(Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerMoved(at + egui::vec2(30.0, 0.0)));
    h.step();
    h.event(Event::PointerButton {
        pos: at + egui::vec2(30.0, 0.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    settle(&mut h);
    assert!(app(&mut h).drag.is_none(), "independent canvas drag must not start");
    assert_eq!(app(&mut h).doc().document, preview);
    assert_eq!(history(app(&mut h)), before);
    let pending = app(&mut h).lang().t("plan.pending");
    assert_eq!(app(&mut h).panel().unwrap().error.as_deref(), Some(pending));
}

#[test]
fn dismiss_and_tab_prompts_cancel_without_losing_preview() {
    let mut h = harness();
    load_longtail(&mut h);
    app(&mut h).open_sample();
    app(&mut h).switch_to(0);
    app(&mut h).form_action("add_bend");
    let preview = app(&mut h).doc().document.clone();
    let before = history(app(&mut h));
    app(&mut h).dismiss_panel();
    assert!(app(&mut h).pending_cmd.is_some());
    app(&mut h).answer_pending(None);
    assert!(app(&mut h).panel().is_some());
    assert_eq!(app(&mut h).doc().document, preview);
    app(&mut h).switch_to(1);
    assert!(app(&mut h).pending_cmd.is_some());
    app(&mut h).answer_pending(None);
    assert_eq!(app(&mut h).active, 0);
    assert_eq!(app(&mut h).doc().document, preview);
    app(&mut h).switch_to(1);
    app(&mut h).answer_pending(Some(false));
    assert_eq!(app(&mut h).active, 1);
    app(&mut h).switch_to(0);
    assert_eq!(history(app(&mut h)), before);
}

#[test]
fn valid_preview_survives_side_switch_but_invalid_text_stays_on_its_side() {
    let mut h = harness();
    load_longtail(&mut h);
    app(&mut h).form_instant("per_side", "true");
    app(&mut h).form_action("add_bend");
    let preview = app(&mut h).doc().document.clone();
    app(&mut h).form_select("side", "left".into());
    assert_eq!(app(&mut h).doc().document, preview, "view-only side switch preserves the staged bend");
    app(&mut h).form_select("side", "drive".into());
    settle(&mut h);
    let _ = h.get_by_role_and_label(egui::accesskit::Role::Heading, "B2 · Nuova");
    set(app(&mut h), "bend:1:offset_y_mm", "not-a-number");
    app(&mut h).form_select("side", "left".into());
    assert_eq!(app(&mut h).panel().unwrap().sel.get("side").map(String::as_str), Some("drive"));
    let form = app(&mut h).form().unwrap();
    let index = form.fields.iter().position(|field| field.key == "bend:1:offset_y_mm").unwrap();
    assert_eq!(app(&mut h).panel().unwrap().draft[index], "not-a-number");
}

#[test]
fn home_keeps_dirty_project_open_but_dirty_tab_close_asks() {
    let mut h = harness();
    load_longtail(&mut h);
    app(&mut h).form_instant("per_side", "true");
    assert!(app(&mut h).apply_panel());
    let baseline = app(&mut h).doc().document.clone();
    assert!(app(&mut h).doc().dirty());
    app(&mut h).form_action("add_bend");
    let ctx = h.ctx.clone();
    app(&mut h).run(bikecraft_egui::io::Action::Home, &ctx);
    assert!(app(&mut h).pending_cmd.is_some());
    app(&mut h).answer_pending(None);
    assert_eq!(app(&mut h).screen, bikecraft_egui::app::Screen::Work);
    app(&mut h).run(bikecraft_egui::io::Action::Home, &ctx);
    app(&mut h).answer_pending(Some(false));
    assert_eq!(app(&mut h).screen, bikecraft_egui::app::Screen::Home);
    assert_eq!(app(&mut h).docs.len(), 1, "Home keeps the dirty project open");
    assert_eq!(app(&mut h).doc().document, baseline);
    assert!(app(&mut h).doc().dirty());

    app(&mut h).switch_to(0);
    app(&mut h).open_command("chainstays");
    app(&mut h).form_action("add_bend");
    app(&mut h).request_close(0);
    assert!(app(&mut h).pending_cmd.is_some());
    app(&mut h).answer_pending(Some(false));
    assert!(matches!(app(&mut h).prompt, Some(bikecraft_egui::app::Prompt::Close(_))), "dirty tab close still asks");
    assert_eq!(app(&mut h).docs.len(), 1);
}

#[test]
fn inicio_tab_routes_through_stay_pending_guard() {
    let mut h = harness();
    load_longtail(&mut h);
    app(&mut h).form_instant("per_side", "true");
    assert!(app(&mut h).apply_panel());
    let baseline = app(&mut h).doc().document.clone();
    app(&mut h).form_action("add_bend");
    // The visible Start tab must ask, not jump straight to Start with a bend pending.
    app(&mut h).request_home_tab();
    assert!(app(&mut h).pending_cmd.is_some(), "Start tab shows the pending prompt");
    assert_eq!(app(&mut h).screen, bikecraft_egui::app::Screen::Work, "stays on Work while the prompt is up");
    // Cancel (Annulla) keeps the staged bend and the panel.
    app(&mut h).answer_pending(None);
    assert_eq!(app(&mut h).screen, bikecraft_egui::app::Screen::Work);
    assert_ne!(app(&mut h).doc().document, baseline, "Cancel keeps the staged bend");
    // Discard (Scarta) goes to Start, keeps the dirty project open, restores the baseline.
    app(&mut h).request_home_tab();
    assert!(app(&mut h).pending_cmd.is_some());
    app(&mut h).answer_pending(Some(false));
    assert_eq!(app(&mut h).screen, bikecraft_egui::app::Screen::Home);
    assert_eq!(app(&mut h).docs.len(), 1, "Start keeps the dirty project open");
    assert_eq!(app(&mut h).doc().document, baseline);
    // Already on Start with a project open: the tab is a no-op and never toggles to Work.
    app(&mut h).request_home_tab();
    assert_eq!(app(&mut h).screen, bikecraft_egui::app::Screen::Home, "Start tab on Start stays on Start");
    assert!(app(&mut h).pending_cmd.is_none());
}

#[test]
fn marker_follows_g_edit_and_insertion_preserves_warning_owner() {
    let mut h = harness();
    load_longtail(&mut h);
    app(&mut h).form_select("diagram_view", "plan".into());
    settle(&mut h);
    app(&mut h).form_action("add_bend");
    let before = history(app(&mut h));
    edit_number(&mut h, "bend:1:fraction", "80");
    let rows = bends(app(&mut h), "chain_drive");
    assert!((rows[1]["fraction"].as_f64().unwrap() - 0.8).abs() < 1e-6);
    assert_eq!(history(app(&mut h)), before, "a valid G edit is also only a preview");
    let _ = h.get_by_role_and_label(egui::accesskit::Role::Heading, "B2 · Nuova");
    assert!(app(&mut h).apply_panel());

    edit_number(&mut h, "bend:1:fraction", "95");
    assert!(app(&mut h).apply_panel());
    edit_number(&mut h, "bend:0:fraction", "75");
    assert!(app(&mut h).apply_panel());
    let before_add = history(app(&mut h));
    app(&mut h).form_action("add_bend");
    settle(&mut h);
    assert_eq!(history(app(&mut h)), before_add);
    let rows = bends(app(&mut h), "chain_drive");
    assert_eq!(rows.len(), 3);
    assert!(rows[0]["fraction"].as_f64().unwrap() < 0.5, "the actual new row is inserted ahead: {rows:?}");
    assert!(rows[1]["offset_z_mm"].as_f64().unwrap().abs() > 0.0, "the inherited compound row moved to B2");
    let _ = h.get_by_role_and_label(egui::accesskit::Role::Heading, "B1 · Nuova");
    let texts = canvas_text(&h);
    assert!(texts.iter().any(|text| text.contains("B2 · Piega 3D")), "warning stays with inherited row: {texts:?}");
    assert!(!texts.iter().any(|text| text.contains("B1 · Piega 3D")), "new row did not inherit the old warning: {texts:?}");
}

/// Post-check round 2 regression: at 390x844 with the schematic sheet open, the
/// focused `Aggiungi piega` control must be fully inside the panel's scrolling
/// body. `scroll_to_me(None)` only brings the control's nearest edge into the
/// viewport, leaving just its top border visible above the footer; the focus
/// scroll must center a below-viewport control so the whole target is usable.
#[test]
fn focused_add_bend_is_fully_inside_the_scroll_body_at_phone_size() {
    let settings = Settings { lang: Lang::It, ..Settings::default() };
    let mut h = Harness::builder().with_size(Vec2::new(390.0, 844.0)).with_pixels_per_point(1.0).with_max_steps(48).build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
            app.ui(ui);
        },
        None,
    );
    h.step();
    load_longtail(&mut h);
    app(&mut h).form_select("diagram_view", "plan".into());
    settle(&mut h);
    app(&mut h).form_action("add_bend");
    settle(&mut h);
    // Open the schematic sheet (Mostra schema), which caps the panel height and
    // shortens the scroll viewport above the fixed footer.
    app(&mut h).settings.flags.insert("tube_diagram_open".into(), true);
    // The sheet expansion re-measures the panel height over several frames
    // (remember_height -> request_discard); wait until the panel rect is stable
    // before focusing, so the focus scroll target is computed against the final
    // viewport rather than a mid-settle one.
    let mut last_panel = None;
    for _ in 0..24 {
        h.step();
        let panel = app(&mut h).probe.layout.and_then(|l| l.params);
        if panel.is_some() && panel == last_panel {
            break;
        }
        last_panel = panel;
    }
    // Focus the Add button without activating it, then let the focus scroll settle.
    // Clear any pending form-field focus first: add_bend's focus_new sets
    // panel.focus to the new bend's field, and while that field is not yet
    // visible form_panel re-requests its focus every frame, which would steal
    // focus back from the button and override its scroll target.
    app(&mut h).panel_mut().unwrap().focus = None;
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Aggiungi piega").focus();
    settle(&mut h);
    settle(&mut h);
    let panel = app(&mut h).probe.layout.and_then(|l| l.params).expect("parameter panel");
    let body = Rect::from_min_max(
        Pos2::new(panel.left(), panel.top() + panels::HEADER_HEIGHT),
        Pos2::new(panel.right(), panel.bottom() - panels::FOOTER_HEIGHT),
    );
    let add = h.get_by_role_and_label(egui::accesskit::Role::Button, "Aggiungi piega");
    let rect = add.rect();
    assert!(body.contains_rect(rect), "focused Aggiungi piega {rect:?} must be fully inside the scroll body {body:?} (panel {panel:?})");
}

#[cfg(not(target_family = "wasm"))]
fn cancel_then_save(cmd: &'static str, edit: impl Fn(&mut Harness<'static, State>)) {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    for (preset, size) in ["blank", "gravel"]
        .into_iter()
        .flat_map(|preset| [Vec2::new(1440.0, 900.0), Vec2::new(390.0, 844.0)].into_iter().map(move |size| (preset, size)))
    {
        let mut h = harness_at(size);
        let ctx = h.ctx.clone();
        let tick = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("bikecraft-cancel-{}-{tick}-{cmd}-{preset}.json", std::process::id()));
        let a = app(&mut h);
        if cmd == "saddle" && preset == "gravel" {
            let fixture = serde_json::from_str(include_str!("../../../../examples/gravel-drivetrain.json")).unwrap();
            assert!(a.load(fixture, None, "opened", true));
        } else {
            a.new_from_starter(preset);
        }
        if cmd == "saddle" && a.doc().document["seating"].is_null() {
            a.open_command(cmd);
            a.form_action("mount_seat");
            assert!(a.doc().document["seating"].is_object());
        }
        app(&mut h).doc_mut().path = Some(path.clone());
        let index = app(&mut h).active;
        app(&mut h).save_doc(index, &ctx, false);
        settle(&mut h);
        let baseline = fs::read(&path).unwrap();
        let before = app(&mut h).doc().document.clone();
        let before_history = history(app(&mut h));
        app(&mut h).open_command(cmd);
        settle(&mut h);
        edit(&mut h);
        settle(&mut h);
        assert_ne!(app(&mut h).doc().document, before, "{cmd}, {preset}");
        assert_eq!(history(app(&mut h)), before_history);
        app(&mut h).toasts.clear();
        app(&mut h).save_doc(index, &ctx, false);
        settle(&mut h);
        assert_eq!(fs::read(&path).unwrap(), baseline, "Save with pending edits: {cmd}, {preset}");
        assert!(app(&mut h).staged_panel());
        let toasts = &app(&mut h).toasts;
        assert_eq!(toasts.len(), 1);
        assert_eq!(toasts[0].text, Lang::It.t("panel.unapplied"));
        assert_eq!(toasts[0].kind, bikecraft_egui::app::ToastKind::Warning);
        cancel(&mut h);
        app(&mut h).save_doc(index, &ctx, false);
        settle(&mut h);
        assert_eq!(fs::read(path).unwrap(), baseline, "{cmd}, {preset}");
        assert_eq!(app(&mut h).doc().document, before);
        assert_eq!(history(app(&mut h)), before_history);
        assert!(!app(&mut h).doc().dirty());

        app(&mut h).open_command(cmd);
        settle(&mut h);
        edit(&mut h);
        settle(&mut h);
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Applica").click();
        settle(&mut h);
        let a = app(&mut h);
        assert_eq!(a.doc().history.current(), before_history.0 + 1);
        assert_eq!(&a.doc().document, a.doc().history.document());
        a.go_to(before_history.0);
        assert_eq!(a.doc().document, before);
        assert!(!a.doc().dirty());
    }
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn cancel_seatstays_preserves_saved_bytes() {
    cancel_then_save("seatstays", |h| app(h).form_instant("per_side", "true"));
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn cancel_chainstays_preserves_saved_bytes() {
    cancel_then_save("chainstays", |h| app(h).form_instant("per_side", "true"));
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn cancel_frame_lock_preserves_saved_bytes() {
    cancel_then_save("lock", |h| app(h).form_instant("frame_locked", "true"));
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn cancel_solve_mode_preserves_saved_bytes() {
    cancel_then_save("solve_modes", |h| app(h).form_instant("bb_mode", "bb_height"));
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn cancel_joining_method_preserves_saved_bytes() {
    cancel_then_save("joints", |h| app(h).form_instant("frame_method", "tig"));
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn cancel_saddle_position_mode_preserves_saved_bytes() {
    use egui::accesskit::Role;

    cancel_then_save("saddle", |h| {
        let label = Lang::It.t("equipment.saddleControl");
        assert_eq!(app(h).form().unwrap().field("position_control").unwrap().value, "manual");
        h.get_by_role_and_label(Role::ComboBox, label).focus();
        settle(h);
        h.get_by_role_and_label(Role::ComboBox, label).click();
        settle(h);
        h.get_by_role_and_label(Role::ListBoxOption, "Altezza radiale della sella").click();
        settle(h);
        let a = app(h);
        let target = &a.doc().document["seating"]["position_control"];
        assert_eq!(target["mode"], "height");
        assert!(target["height_mm"].as_f64().is_some_and(|height| height > 0.));
        assert_eq!(a.form().unwrap().diagram, Some("saddle-height"));
    });
}
