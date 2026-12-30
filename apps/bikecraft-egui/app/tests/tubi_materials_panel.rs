//! Materiale panel: the material of the head tube, the stays, the bridges and the
//! Long John steering column (`member_materials`), one row each with its mass.

use bikecraft_egui::{
    app::BikeCraftApp,
    io::Action,
    forms::{Form, Kind},
    i18n::Lang,
    settings::Settings,
};
use serde_json::{json, Value};

fn loaded(lang: Lang, doc: Value) -> BikeCraftApp {
    let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { lang, ..Settings::default() }, false);
    assert!(a.load(doc, None, "opened", true));
    a
}

fn bridge_doc() -> Value {
    serde_json::from_str(include_str!("../../../../tests/fixtures/core_contract/v1/bridge_miters.json")).unwrap()
}

fn panel() -> BikeCraftApp {
    let mut a = loaded(Lang::It, bridge_doc());
    a.open_command("material");
    a
}

fn form(a: &BikeCraftApp) -> Form {
    a.form().expect("form panel")
}

/// The rows of this panel: pickers, split and reset buttons.
fn keys(a: &BikeCraftApp) -> Vec<String> {
    form(a).fields.iter().map(|f| f.key.clone()).filter(|k| k.starts_with("mm.")).collect()
}

fn pickers(a: &BikeCraftApp) -> Vec<String> {
    form(a).fields.iter().filter(|f| f.key.starts_with("mm.") && matches!(f.kind, Kind::Choice(_))).map(|f| f.key[3..].to_owned()).collect()
}

fn set(a: &mut BikeCraftApp, key: &str, text: &str) {
    let i = form(a).fields.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("no field {key}"));
    a.panel_mut().unwrap().draft[i] = text.to_owned();
}

fn typed(a: &BikeCraftApp, key: &str) -> String {
    let i = form(a).fields.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("no field {key}"));
    a.panel().unwrap().draft[i].clone()
}

fn apply(a: &mut BikeCraftApp) {
    assert!(a.apply_panel(), "{:?}", a.panel().and_then(|p| p.error.clone()));
}

fn undo(a: &mut BikeCraftApp) {
    a.close_panel();
    a.run(Action::Undo, &egui::Context::default());
}

fn map(a: &BikeCraftApp) -> Value {
    a.doc().document["geometry"]["member_materials"].clone()
}

fn steps(a: &BikeCraftApp) -> usize {
    a.doc().history.steps().len()
}

fn hint(a: &BikeCraftApp, key: &str) -> String {
    form(a).field(key).unwrap_or_else(|| panic!("no field {key}")).hint.clone().unwrap_or_default()
}

#[test]
fn rows_follow_the_plan_order_and_group_equal_pairs() {
    let mut a = panel();
    assert_eq!(pickers(&a), ["head_tube", "pair.seat", "pair.chain", "chain_bridge", "seat_bridge"]);
    let f = form(&a);
    assert_eq!(f.field("mm.pair.seat").unwrap().label, "Foderi alti ×2");
    assert_eq!(f.field("mm.pair.chain").unwrap().label, "Foderi bassi ×2");
    let Kind::Choice(options) = &f.field("mm.head_tube").unwrap().kind else { panic!("picker") };
    assert_eq!(options.iter().map(|(v, _)| v.as_str()).collect::<Vec<_>>(), ["", "steel", "aluminium", "titanium", "carbon"]);
    assert_eq!(options[0].1, "Non indicato");

    // Separa lati shows both rows and changes nothing.
    let (before, n) = (a.doc().document.clone(), steps(&a));
    a.form_action("mm.split.seat");
    assert_eq!(pickers(&a), ["head_tube", "seat_left", "seat_drive", "pair.chain", "chain_bridge", "seat_bridge"]);
    assert_eq!((a.doc().document.clone(), steps(&a)), (before, n));
}

#[test]
fn a_typed_choice_follows_both_sides_when_they_are_split() {
    let mut a = panel();
    set(&mut a, "mm.pair.chain", "titanium");
    a.form_action("mm.split.chain");
    assert_eq!((typed(&a, "mm.chain_left"), typed(&a, "mm.chain_drive")), ("titanium".into(), "titanium".into()));
    set(&mut a, "mm.chain_left", "carbon");
    apply(&mut a);
    assert_eq!(map(&a), json!({"chain_left": "carbon", "chain_drive": "titanium"}));
    // Different sides stay two rows when the panel is opened again.
    a.close_panel();
    a.open_command("material");
    assert!(pickers(&a).contains(&"chain_left".to_owned()) && !pickers(&a).contains(&"seat_left".to_owned()), "{:?}", pickers(&a));
}

#[test]
fn each_apply_is_one_undo_step_and_the_choice_is_saved() {
    let mut a = panel();
    let start = steps(&a);
    set(&mut a, "mm.head_tube", "titanium");
    set(&mut a, "mm.pair.seat", "aluminium");
    apply(&mut a);
    let first = map(&a);
    assert_eq!(first, json!({"head_tube": "titanium", "seat_left": "aluminium", "seat_drive": "aluminium"}));
    assert_eq!(steps(&a), start + 1);
    set(&mut a, "mm.head_tube", "carbon");
    apply(&mut a);
    assert_eq!((steps(&a), map(&a)["head_tube"].clone()), (start + 2, json!("carbon")));

    // Saved and opened again: the same keys.
    let again = loaded(Lang::It, a.doc().document.clone());
    assert_eq!(again.doc().document["geometry"]["member_materials"], map(&a));

    undo(&mut a);
    assert_eq!(map(&a), first);
    undo(&mut a);
    assert!(map(&a).is_null());
}

#[test]
fn non_indicato_and_the_row_reset_clear_the_choice() {
    let mut a = panel();
    assert!(!keys(&a).iter().any(|k| k.starts_with("mm.reset.")), "nothing to reset yet");
    set(&mut a, "mm.head_tube", "steel");
    set(&mut a, "mm.pair.chain", "carbon");
    apply(&mut a);
    set(&mut a, "mm.head_tube", "");
    a.form_action("mm.reset.pair.chain");
    assert_eq!((typed(&a, "mm.head_tube"), typed(&a, "mm.pair.chain")), ("".into(), "".into()));
    apply(&mut a);
    assert!(map(&a).is_null(), "{}", map(&a));
}

#[test]
fn annulla_before_apply_drops_the_draft() {
    let mut a = panel();
    let (before, n) = (a.doc().document.clone(), steps(&a));
    set(&mut a, "mm.head_tube", "carbon");
    a.close_panel();
    a.answer_pending(Some(false));
    a.open_command("material");
    assert_eq!(typed(&a, "mm.head_tube"), "");
    assert_eq!((a.doc().document.clone(), steps(&a)), (before, n));
}

#[test]
fn each_row_reads_its_mass_and_basis_and_the_sum_names_what_is_left_out() {
    let mut a = panel();
    set(&mut a, "mm.head_tube", "carbon");
    set(&mut a, "mm.pair.seat", "steel");
    apply(&mut a);
    let head = hint(&a, "mm.head_tube");
    for part in ["≈ ", " g", "Carbonio, scelta tua", "Tubo modellato", "1,55 g/cm³", "non un laminato"] {
        assert!(head.contains(part), "{part}: {head}");
    }
    let seat = hint(&a, "mm.pair.seat");
    assert!(seat.starts_with("2 × ≈ ") && seat.contains("Acciaio, scelta tua"), "{seat}");
    // Nothing chosen and nothing to deduce the alloy from: said, never zero.
    let chain = hint(&a, "mm.pair.chain");
    assert!(chain.contains("Materiale sconosciuto") && !chain.contains("≈"), "{chain}");
    let f = form(&a);
    let sum = f.field("mm.subtotal").unwrap();
    assert_eq!(sum.label, "Subtotale delle masse stimate");
    assert!(sum.value.starts_with("≈ "), "{}", sum.value);
    let notes = sum.hint.clone().unwrap_or_default();
    for part in ["Tubi senza stima: 4", "scatola movimento", "Longtail", "Tandem"] {
        assert!(notes.contains(part), "{part}: {notes}");
    }
}

#[test]
fn a_locked_frame_still_takes_a_material() {
    let unlocked = panel();
    let locked = unlocked.engine.set_constraints(&bridge_doc(), json!({"frame_locked": true})).unwrap();
    let mut a = loaded(Lang::It, locked);
    a.open_command("material");
    let f = form(&a);
    assert!(f.field("mm.head_tube").unwrap().enabled);
    assert!(!f.field("mat.top_tube").unwrap().enabled, "profiles stay frozen");
    a.form_action("mm.split.seat");
    set(&mut a, "mm.seat_left", "carbon");
    apply(&mut a);
    assert_eq!(map(&a), json!({"seat_left": "carbon"}));
}

#[test]
fn a_main_tube_and_a_stay_go_in_one_step_and_the_side_switch_keeps_both() {
    let mut a = panel();
    let n = steps(&a);
    set(&mut a, "mat.down_tube", "steel");
    a.form_action("mm.split.seat");
    set(&mut a, "mm.seat_left", "steel");
    set(&mut a, "mm.seat_drive", "titanium");
    apply(&mut a);
    assert_eq!(steps(&a), n + 1);
    let chosen = map(&a);
    a.close_panel();
    a.open_command("seatstays");
    for on in ["true", "false"] {
        a.form_instant("per_side", on);
        assert_eq!(map(&a), chosen, "mirror mode {on}");
    }
}

#[test]
fn a_catalogue_stay_with_another_alloy_shows_both_and_its_code() {
    let mut doc = bridge_doc();
    doc["geometry"]["rear_triangle"]["stays"]["chain_left"]["catalog_tube"] = json!({
        "code": "ZON114V10425", "source": "columbus-2023-bent-stays p. 28", "stock_length_mm": 425.0,
        "bends": [{"from_tip_mm": 100.0, "radius_mm": 60.0, "angle_deg": 5.0, "turn": 1}]
    });
    doc["geometry"]["member_materials"] = json!({"chain_left": "carbon"});
    let mut a = loaded(Lang::It, doc);
    a.open_command("material");
    let row = hint(&a, "mm.chain_left");
    assert!(row.contains("⚠") && row.contains("Carbonio") && row.contains("Acciaio") && row.contains("ZON114V10425"), "{row}");
    assert!(hint(&a, "mm.chain_drive").contains("Materiale sconosciuto"));
}

fn long_john(material: bool) -> Value {
    let road: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/core_contract/v1/road.json")).unwrap();
    let a = loaded(Lang::It, road.clone());
    if material {
        let out = a.engine.query("project.special_frame.apply", json!({"document": road, "family": "long_john", "variant": "diamond"}));
        return out.unwrap()["document"].clone();
    }
    let mut doc = road;
    doc["special_frame"] = json!({"family": "long_john", "variant": "diamond", "configuration": {}});
    doc
}

#[test]
fn the_long_john_column_is_one_row_with_its_own_key_on_both_formats() {
    for material in [true, false] {
        let mut a = loaded(Lang::It, long_john(material));
        a.open_command("material");
        assert_eq!(pickers(&a).last().map(String::as_str), Some("steering_column"), "{material}: {:?}", pickers(&a));
        assert_eq!(form(&a).field("mm.steering_column").unwrap().label, "Colonna sterzo");
        set(&mut a, "mm.steering_column", "carbon");
        apply(&mut a);
        assert_eq!(map(&a), json!({"steering_column": "carbon"}), "{material}");
        let row = hint(&a, "mm.steering_column");
        assert_eq!(row.contains("≈"), material, "{row}");
        assert_eq!(row.contains("vecchio Long John"), !material, "{row}");
    }
}

#[test]
fn every_letter_has_its_own_place_on_the_drawing() {
    for doc in [bridge_doc(), long_john(true), long_john(false)] {
        let mut a = loaded(Lang::It, doc);
        a.open_command("material");
        a.form_action("mm.split.seat");
        a.form_action("mm.split.chain");
        let f = form(&a);
        let Some(Kind::Diagram { marks, svg, .. }) = f.field("mm.drawing").map(|f| &f.kind) else { panic!("no drawing") };
        assert!(!svg.contains("NaN") && !svg.contains("inf"), "{svg}");
        let letters: Vec<char> =
            f.fields.iter().filter(|x| x.key.starts_with("mm.") && matches!(x.kind, Kind::Choice(_))).map(|x| x.letter.unwrap()).collect();
        assert_eq!(marks.iter().map(|m| m.0).collect::<Vec<_>>(), letters, "{:?}", pickers(&a));
        for (i, (letter, [x, y])) in marks.iter().enumerate() {
            assert!((0.02..=0.98).contains(x) && (0.02..=0.98).contains(y), "{letter}: {x} {y}");
            for (other, [u, v]) in &marks[i + 1..] {
                // Left and right stays of a pair are apart by a badge at phone width.
                assert!(((x - u) * 250.0).hypot((y - v) * 305.0) >= 18.0, "{letter} on {other}: {x},{y} {u},{v}");
            }
        }
        // None of the main tubes' letters is taken again.
        assert!(f.fields.iter().filter(|x| x.anchor.is_some()).all(|x| !letters.contains(&x.letter.unwrap())));
    }
}

#[test]
fn on_a_phone_the_schematic_scrolls_away_and_leaves_the_rows_the_sheet() {
    use egui_kittest::{kittest::Queryable as _, Harness};
    let mut h = Harness::builder().with_size(egui::vec2(390.0, 844.0)).with_max_steps(12).build_ui_state(
        |ui, a: &mut Option<BikeCraftApp>| {
            a.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings::default(), false)).ui(ui)
        },
        None,
    );
    h.step();
    let a = h.state_mut().as_mut().unwrap();
    assert!(a.load(bridge_doc(), None, "opened", true));
    a.open_command("material");
    for _ in 0..4 {
        h.step();
    }
    // The schematic's letter for the top tube, above the rows.
    let letter = |h: &Harness<'_, Option<BikeCraftApp>>| {
        let nodes = h.query_all_by_label("A — Tubo orizzontale");
        nodes.map(|n| n.rect()).next()
    };
    let before = letter(&h).expect("the letter A");
    h.hover_at(egui::pos2(200.0, before.bottom() + 110.0));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -120.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Default::default(),
    });
    for _ in 0..6 {
        h.step();
    }
    let after = letter(&h).map_or(f32::MIN, |r| r.top());
    assert!(after < before.top() - 60.0, "the schematic stays pinned: {} then {after}", before.top());
}

#[test]
fn a_saved_choice_for_a_missing_tube_does_not_block_apply() {
    let mut doc = bridge_doc();
    doc["geometry"]["rear_triangle"]["bridges"].as_object_mut().unwrap().remove("chain_bridge");
    // A file may carry a choice for a bridge it does not have; the loader takes it.
    doc["geometry"]["member_materials"] = json!({"chain_bridge": "steel", "seat_left": "titanium"});
    let mut a = loaded(Lang::It, doc);
    a.open_command("material");
    assert!(!pickers(&a).contains(&"chain_bridge".to_owned()), "{:?}", pickers(&a));
    set(&mut a, "mm.head_tube", "carbon");
    apply(&mut a);
    let want = json!({"head_tube": "carbon", "seat_left": "titanium"});
    assert_eq!(map(&a), want);
    let bytes = bikecraft_host::project::save(&a.doc().document);
    let again = bikecraft_host::project::open(&bytes, a.engine.resources()).unwrap();
    assert_eq!(again["geometry"]["member_materials"], want);
}
