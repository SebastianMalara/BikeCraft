#![cfg(not(target_family = "wasm"))]

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::settings::Settings;
use egui::accesskit::Role;
use egui::Vec2;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;

type State = Option<BikeCraftApp>;

fn harness() -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(Vec2::new(1440.0, 900.0)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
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
    for _ in 0..4 {
        h.step();
    }
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn open(app: &mut BikeCraftApp) {
    app.open_sample();
    app.open_command("colours");
}

fn set(app: &mut BikeCraftApp, value: &str) {
    let index = app.form().unwrap().fields.iter().position(|f| f.key == "base").unwrap();
    app.panel_mut().unwrap().draft[index] = value.into();
}

fn apply(app: &mut BikeCraftApp, value: &str) {
    set(app, value);
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
}

fn revision(app: &BikeCraftApp) -> String {
    app.doc().history.revision().to_string()
}

fn steps(app: &BikeCraftApp) -> usize {
    app.doc().history.steps().len()
}

#[test]
fn repeated_apply_folds_but_undo_redo_and_reopen_start_new_steps() {
    let mut h = harness();
    let a = app(&mut h);
    open(a);
    let initial = revision(a);
    apply(a, "#111111");
    apply(a, "#222222");
    assert_eq!(steps(a), 2, "two Apply actions in one opening fold into one step");
    let b = revision(a);

    a.go_to(0);
    a.go_to(1);
    assert_eq!(revision(a), b);
    apply(a, "#333333");
    assert_eq!(steps(a), 3, "Undo → Redo clears the old folding session");
    let c = revision(a);
    a.close_panel();
    a.go_to(1);
    assert_eq!(revision(a), b);
    a.go_to(2);
    assert_eq!(revision(a), c);
    a.go_to(0);
    assert_eq!(revision(a), initial);

    a.open_command("colours");
    apply(a, "#444444");
    assert_eq!(steps(a), 2, "reopening after Undo starts a new branch and session");
}

#[test]
fn cancel_discards_only_the_unapplied_draft() {
    let mut h = harness();
    let a = app(&mut h);
    open(a);
    apply(a, "#111111");
    let committed = revision(a);
    set(a, "#222222");
    a.close_panel();
    assert_eq!(revision(a), committed);
    assert!(a.panel().is_none());

    a.open_command("colours");
    let index = a.form().unwrap().fields.iter().position(|f| f.key == "base").unwrap();
    assert_eq!(a.panel().unwrap().draft[index], "#111111");
    apply(a, "#333333");
    assert_eq!(steps(a), 3, "the next opening has a separate history step");
}

#[test]
fn completed_save_is_a_history_boundary() {
    let mut h = harness();
    let ctx = h.ctx.clone();
    let path = std::env::temp_dir().join(format!("bikecraft-color-save-{}.json", std::process::id()));
    let a = app(&mut h);
    open(a);
    apply(a, "#111111");
    let saved = revision(a);
    a.doc_mut().path = Some(path.clone());
    a.save_doc(0, &ctx, false);
    settle(&mut h);
    let a = app(&mut h);
    assert!(!a.doc().dirty());
    let before = steps(a);
    apply(a, "#222222");
    assert_eq!(steps(a), before + 1, "Apply after Save cannot fold into the clean tip");
    let current = a.doc().history.current();
    a.go_to(current - 1);
    assert_eq!(revision(a), saved);
    assert!(!a.doc().dirty());
    let _ = std::fs::remove_file(path);
}

#[test]
fn save_a_acknowledged_while_b_is_dirty_clears_the_session() {
    let mut h = harness();
    let ctx = h.ctx.clone();
    let path = std::env::temp_dir().join(format!("bikecraft-color-inflight-{}.json", std::process::id()));
    let a = app(&mut h);
    open(a);
    apply(a, "#111111");
    let saved = revision(a);
    let saved_document = a.doc().document.clone();
    a.doc_mut().path = Some(path.clone());
    a.save_doc(0, &ctx, false);
    let saved_bytes = std::fs::read(&path).unwrap();
    assert_eq!(saved_bytes, bikecraft_host::project::save(&saved_document));

    apply(a, "#222222");
    let b = revision(a);
    assert_ne!(b, saved);
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(revision(a), b);
    assert!(a.doc().dirty(), "acknowledging A never marks newer B clean");
    assert_eq!(std::fs::read(&path).unwrap(), saved_bytes);
    // The acknowledgement itself clears the Colori folding session: the next Apply starts
    // a new step with no history navigation in between (go_to would clear it independently).
    assert!(a.panel().unwrap().session.is_none(), "the Save acknowledgement clears the Colori session");
    let before = steps(a);
    apply(a, "#333333");
    assert_eq!(steps(a), before + 1, "the first Apply after the acknowledgement is separate");
    // The step the save captured survives the in-flight fold: Undo from C reaches B (dirty),
    // then the saved A (clean), and the file on disk never changed.
    let current = a.doc().history.current();
    a.go_to(current - 1);
    assert_eq!(revision(a), b, "undoing from C reaches B");
    assert!(a.doc().dirty());
    a.go_to(current - 2);
    assert_eq!(revision(a), saved, "the saved step survives the in-flight fold");
    assert!(!a.doc().dirty(), "undoing to the saved step is clean");
    assert_eq!(std::fs::read(&path).unwrap(), saved_bytes);
    let _ = std::fs::remove_file(path);
}

fn picker_sliders(h: &Harness<'static, State>, names: &[String]) -> usize {
    h.root()
        .children_recursive()
        .filter(|n| {
            let node = n.accesskit_node();
            node.role() == Role::Slider && node.label().is_some_and(|label| names.iter().any(|name| name == &label))
        })
        .count()
}

#[test]
fn well_opens_the_picker_and_escape_and_swatch_drive_the_draft() {
    let mut h = harness();
    {
        let a = app(&mut h);
        open(a);
    }
    settle(&mut h);
    let (well, hue, saturation, value, numeric, red, base) = {
        let a = app(&mut h);
        let lang = a.lang();
        let form = a.form().unwrap();
        let base = form.fields.iter().position(|f| f.key == "base").unwrap();
        let label = form.fields[base].label.clone();
        (
            lang.f("diagram.color_sc2.choosePart", &[("part", &label)]),
            format!("{} · {}", lang.t("diagram.color_sc2.hue"), label),
            format!("{} · {}", lang.t("diagram.color_sc2.saturation"), label),
            format!("{} · {}", lang.t("diagram.color_sc2.value"), label),
            format!("{} · {} · {}", lang.t("diagram.color_sc2.hue"), lang.t("diagram.color_sc2.numeric"), label),
            lang.t("diagram.color_sc2.paint.red").to_owned(),
            base,
        )
    };
    let names = vec![hue.clone(), saturation.clone(), value.clone()];
    // The well opens the ready picker: named sliders and numeric textboxes.
    h.get_by_role_and_label(Role::Button, &well).click_accesskit();
    settle(&mut h);
    assert_eq!(picker_sliders(&h, &names), 3, "the picker shows the three HSV channels");
    h.get_by_role_and_label(Role::Slider, &hue);
    h.get_by_role_and_label(Role::TextInput, &numeric);
    // Escape closes the popup and leaves the draft untouched.
    let before = app(&mut h).panel().unwrap().draft.clone();
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert_eq!(picker_sliders(&h, &names), 0, "Escape closes the picker");
    assert_eq!(app(&mut h).panel().unwrap().draft, before, "Escape preserves the draft");
    // Reopen: accesskit SetValue moves two channels and rewrites the draft hex.
    h.get_by_role_and_label(Role::Button, &well).click_accesskit();
    settle(&mut h);
    h.get_by_role_and_label(Role::Slider, &saturation).set_value_accesskit(100.0);
    h.get_by_role_and_label(Role::Slider, &value).set_value_accesskit(50.0);
    settle(&mut h);
    let moved = app(&mut h).panel().unwrap().draft[base].clone();
    assert_ne!(moved, before[base], "the moved channels rewrite the draft");
    assert!(
        moved.len() == 7 && moved.starts_with('#') && moved[1..].chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
        "lowercase #rrggbb: {moved}"
    );
    // A swatch click sets only that row's draft and closes the popup.
    h.get_by_role_and_label(Role::Button, &red).click_accesskit();
    settle(&mut h);
    assert_eq!(picker_sliders(&h, &names), 0, "a swatch choice closes the picker");
    let a = app(&mut h);
    assert_eq!(a.panel().unwrap().draft[base], "#c0392b");
}
