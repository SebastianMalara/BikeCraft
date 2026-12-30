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
    assert_eq!(sum.label, "Subtotale: tubo sterzo, foderi e ponticelli");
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
        // The fitted column: pi x wall x (outer - wall) x solved length x 1.55 g/cm3 of carbon.
        if material {
            let spec = bikecraft_core::models::frame_spec(&a.doc().document["geometry"]).unwrap();
            let solved = bikecraft_core::geometry::solve(&spec, a.engine.resources()).unwrap();
            let tubes = &solved["extra_tubes"];
            let column = tubes.as_array().unwrap().iter().find(|t| t["id"] == "steering-column").expect("the column");
            let of = |key: &str| column[key].as_f64().unwrap();
            let grams = std::f64::consts::PI * of("wall_mm") * (of("diameter_mm") - of("wall_mm")) * of("length_mm") * 1.55 / 1000.0;
            assert!((grams - 166.0).abs() < 0.5, "{grams}");
            assert!(row.starts_with("≈ 166 g"), "{row}");
        }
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
    let mut h = Harness::builder().with_size(egui::vec2(390.0, 540.0)).with_max_steps(12).build_ui_state(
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

// ----- the drawing against the solved frame ------------------------------------------------

type P = [f64; 3];

struct Drawing {
    /// Thin lines of the side view.
    frame: Vec<Vec<[f64; 2]>>,
    /// Head tube, column, then seat and chain views: left, right, bridge.
    tubes: Vec<Vec<[f64; 2]>>,
    svg: String,
    letters: std::collections::BTreeMap<String, [f64; 2]>,
}

fn drawn(a: &BikeCraftApp) -> Drawing {
    let f = form(a);
    let Kind::Diagram { svg, marks, .. } = &f.field("mm.drawing").unwrap().kind else { panic!("no drawing") };
    let size: Vec<f64> = svg.split("viewBox=\"").nth(1).unwrap().split('"').next().unwrap().split(' ').map(|n| n.parse().unwrap()).collect();
    let lines = |strong: bool| {
        svg.split("<polyline ")
            .skip(1)
            .filter(|s| s.starts_with("data-drawing") == strong)
            .map(|s| {
                let points = s.split("points=\"").nth(1).unwrap().split('"').next().unwrap();
                points.split_whitespace().map(|p| p.split_once(',').unwrap()).map(|(x, y)| [x.parse().unwrap(), y.parse().unwrap()]).collect()
            })
            .collect()
    };
    let letters = marks
        .iter()
        .map(|(letter, [x, y])| {
            let row = f.fields.iter().find(|r| r.letter == Some(*letter)).unwrap();
            (row.key[3..].to_owned(), [f64::from(*x) * size[2], f64::from(*y) * size[3]])
        })
        .collect();
    Drawing { frame: lines(false), tubes: lines(true), svg: svg.clone(), letters }
}

fn p3(v: &Value) -> P {
    [v[0].as_f64().unwrap(), v[1].as_f64().unwrap(), v[2].as_f64().unwrap()]
}

/// Model to drawing, from two solved points and where the drawing put them.
fn view(from: [(P, [f64; 2]); 2], up: usize, other: (P, [f64; 2])) -> impl Fn(P) -> [f64; 2] {
    let [(a, pa), (b, pb)] = from;
    let kx = (pb[0] - pa[0]) / (b[0] - a[0]);
    let ky = (other.1[1] - pa[1]) / (other.0[up] - a[up]);
    let _ = pb;
    move |p: P| [pa[0] + (p[0] - a[0]) * kx, pa[1] + (p[up] - a[up]) * ky]
}

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1.0 && (a[1] - b[1]).abs() < 1.0
}

/// The point at `fraction` of a path's length.
fn along(path: &[P], fraction: f64) -> P {
    let step = |a: &P, b: &P| (0..3).map(|i| (b[i] - a[i]).powi(2)).sum::<f64>().sqrt();
    let mut left = path.windows(2).map(|w| step(&w[0], &w[1])).sum::<f64>() * fraction;
    for w in path.windows(2) {
        let length = step(&w[0], &w[1]);
        if length >= left && length > 0.0 {
            return std::array::from_fn(|i| w[0][i] + (w[1][i] - w[0][i]) * left / length);
        }
        left -= length;
    }
    path[path.len() - 1]
}

/// Check every line and letter of the drawing against the solved frame.
fn check_drawing(a: &BikeCraftApp, split: bool) {
    let d = drawn(a);
    let scene = a.doc().drawing.scene.clone();
    let at = |name: &str| p3(&scene["ground_points"][name]);
    let (hb, ht) = (at("head_bottom"), at("head_top"));
    // Uniform scale, so the long rear axle to bottom bracket line fixes the side view.
    let (rear, bb) = (at("rear_axle"), at("bb"));
    let [from, to] = [d.frame[0][0], d.frame[0][1]];
    let k = (to[0] - from[0]) / (bb[0] - rear[0]);
    let side = |p: P| [from[0] + (p[0] - rear[0]) * k, from[1] - (p[2] - rear[2]) * k];
    assert!(near(side(hb), d.tubes[0][0]) && near(side(ht), d.tubes[0][1]), "head tube");
    let has = |a: &str, b: &str| d.frame.iter().any(|l| near(l[0], side(at(a))) && near(l[1], side(at(b))));
    assert!(has("rear_axle", "bb") && has("head_bottom", "front_axle"), "{:?}", d.frame);
    let doc = a.doc().document.clone();
    let omitted = |key: &str| doc["geometry"]["topology"][key] == true;
    assert_eq!(has("seat_top", "head_top"), !omitted("omit_top_tube"), "top tube");
    assert_eq!(has("bb", "head_bottom"), !omitted("omit_down_tube"), "down tube");
    let badge = |member: &str, want: [f64; 2]| {
        let got = d.letters.get(member).unwrap_or_else(|| panic!("no letter for {member}: {:?}", d.letters));
        assert!(near(*got, want), "{member}: {got:?} not {want:?}");
    };
    let beside = |p: [f64; 2]| [p[0] + 16.0, p[1]];
    badge("head_tube", beside(side(along(&[hb, ht], 0.5))));
    if d.letters.contains_key("steering_column") {
        let spec = bikecraft_core::models::frame_spec(&doc["geometry"]).unwrap();
        let solved = bikecraft_core::geometry::solve(&spec, a.engine.resources()).unwrap();
        let tube = solved["extra_tubes"].as_array().unwrap().iter().find(|t| t["id"] == "steering-column").unwrap();
        let pose = bikecraft_core::ground::GroundPose::for_geometry(&solved);
        let ends = [pose.place(p3(&tube["start"])), pose.place(p3(&tube["end"]))];
        assert!(near(d.tubes[1][0], side(ends[0])) && near(d.tubes[1][1], side(ends[1])), "column: {:?}", d.tubes[1]);
        // Left of the column, on the cargo side: a phone's badge is wider than 16 units.
        let middle = side(along(&ends, 0.5));
        badge("steering_column", [middle[0] - 28.0, middle[1]]);
    }
    for (pair, first) in [("seat", 2), ("chain", 5)] {
        let stay = |end: &str| -> Vec<P> {
            let sections = &scene["rear_triangle"]["stays"][format!("{pair}_{end}")]["sections"];
            sections.as_array().unwrap().iter().map(|s| p3(&s["origin_mm"])).collect()
        };
        let (l, r) = (stay("left"), stay("drive"));
        let last = l.len() - 1;
        // The sides are furthest apart at the dropout, which fixes the width.
        let (far, near_end) = if l[0][0] <= l[last][0] { (0, last) } else { (last, 0) };
        let top = view([(l[far], d.tubes[first][far]), (l[near_end], d.tubes[first][near_end])], 1, (r[far], d.tubes[first + 1][far]));
        for (path, line) in [(&l, &d.tubes[first]), (&r, &d.tubes[first + 1])] {
            let off = path.iter().zip(line).find(|(p, got)| !near(top(**p), **got));
            assert!(path.len() == line.len() && off.is_none(), "{pair}: {:?}", off.map(|(p, got)| (p, top(*p), got)));
        }
        assert!(top(l[far])[1] < top(r[far])[1], "left is drawn above right");
        if split {
            badge(&format!("{pair}_left"), top(along(&l, 0.5)));
            badge(&format!("{pair}_drive"), top(along(&r, 0.5)));
        } else {
            // One letter between the sides, with a leader to each.
            // A third of the way from the dropout, the rearward end.
            let from_dropout = |p: &[P]| along(p, if p[0][0] <= p[p.len() - 1][0] { 0.3 } else { 0.7 });
            let ends = [top(from_dropout(&l)), top(from_dropout(&r))];
            let mid = [(ends[0][0] + ends[1][0]) / 2.0, (ends[0][1] + ends[1][1]) / 2.0];
            badge(&format!("pair.{pair}"), mid);
            for end in ends {
                let leader = d.svg.split("d=\"M ").skip(1).any(|s| {
                    let n: Vec<f64> = s.split('"').next().unwrap().split([' ', 'L']).filter_map(|n| n.parse().ok()).collect();
                    near([n[0], n[1]], mid) && near([n[2], n[3]], end)
                });
                assert!(leader, "{pair}: no leader to {end:?}");
            }
        }
        if let Some(b) = scene["rear_triangle"]["bridges"][format!("{pair}_bridge")]["sections"].as_array() {
            let b: Vec<P> = b.iter().map(|s| p3(&s["origin_mm"])).collect();
            badge(&format!("{pair}_bridge"), beside(top(along(&b, 0.5))));
        }
    }
}

#[test]
fn every_letter_sits_on_its_own_solved_tube() {
    let mut a = panel();
    check_drawing(&a, false);
    a.form_action("mm.split.seat");
    a.form_action("mm.split.chain");
    check_drawing(&a, true);
}

#[test]
fn a_long_john_draws_the_tubes_it_has_with_the_column_in_place() {
    let mut a = loaded(Lang::It, long_john(true));
    a.open_command("material");
    assert!(pickers(&a).contains(&"steering_column".to_owned()), "{:?}", pickers(&a));
    check_drawing(&a, false);
}

/// The bridge frame with a Columbus steel stay on the left.
fn steel_stay_doc() -> Value {
    let mut doc = bridge_doc();
    doc["geometry"]["rear_triangle"]["stays"]["chain_left"]["catalog_tube"] = json!({
        "code": "ZON114V10425", "source": "columbus-2023-bent-stays p. 28", "stock_length_mm": 425.0,
        "bends": [{"from_tip_mm": 100.0, "radius_mm": 60.0, "angle_deg": 5.0, "turn": 1}]
    });
    doc
}

#[test]
fn an_unapplied_choice_shows_no_old_mass_and_warns_about_the_catalogue_alloy() {
    let mut a = loaded(Lang::It, steel_stay_doc());
    a.open_command("material");
    let recalc = "La massa si ricalcola con Applica.";
    let remedy = "Togli la scelta per usare il tubo del catalogo (Acciaio). Per costruire in carbonio cambia il tubo.";
    set(&mut a, "mm.head_tube", "carbon");
    assert_eq!(hint(&a, "mm.head_tube"), recalc);
    assert_eq!(form(&a).field("mm.subtotal").unwrap().value, "—");
    // The conflict is said before Apply, with what to do about it.
    set(&mut a, "mm.chain_left", "carbon");
    let draft = hint(&a, "mm.chain_left");
    for part in [recalc, "⚠", "ZON114V10425", remedy] {
        assert!(draft.contains(part), "{part}: {draft}");
    }
    apply(&mut a);
    assert!(hint(&a, "mm.head_tube").starts_with("≈ "), "{}", hint(&a, "mm.head_tube"));
    let applied = hint(&a, "mm.chain_left");
    assert!(applied.contains(remedy) && !applied.contains(recalc), "{applied}");
    assert!(form(&a).field("mm.subtotal").unwrap().value.starts_with("≈ "));
    // Back to what was saved is not a draft.
    set(&mut a, "mm.head_tube", "steel");
    set(&mut a, "mm.head_tube", "carbon");
    assert!(hint(&a, "mm.head_tube").starts_with("≈ "));
}

#[test]
fn the_two_totals_say_which_tubes_they_add() {
    let front_total = |a: &BikeCraftApp| {
        let f = form(a);
        let Some(Kind::Table { rows, .. }) = f.field("masses").map(|f| &f.kind) else { panic!("no table") };
        rows.last().unwrap()[0].clone()
    };
    let mut a = panel();
    assert_eq!(form(&a).field("mm.subtotal").unwrap().label, "Subtotale: tubo sterzo, foderi e ponticelli");
    assert_eq!(front_total(&a), "Subtotale dei tubi anteriori");
    for key in ["mm.head_tube", "mm.pair.seat", "mm.pair.chain"] {
        set(&mut a, key, "steel");
    }
    let bridges: Vec<String> = pickers(&a).into_iter().filter(|k| k.ends_with("bridge")).collect();
    for bridge in &bridges {
        set(&mut a, &format!("mm.{bridge}"), "steel");
    }
    apply(&mut a);
    let notes = form(&a).field("mm.subtotal").unwrap().hint.clone().unwrap();
    assert!(notes.contains("Tubi senza stima: 0"), "{notes}");
    let mut lj = loaded(Lang::It, long_john(true));
    lj.open_command("material");
    assert_eq!(form(&lj).field("mm.subtotal").unwrap().label, "Subtotale: tubo sterzo, foderi, ponticelli e colonna sterzo");
}

#[test]
fn a_front_tube_from_the_catalogue_says_what_choosing_its_material_does() {
    let note = |a: &BikeCraftApp| hint(a, "mat.top_tube");
    let mut a = panel();
    assert!(note(&a).contains("sostituisce il tubo del catalogo"), "{}", note(&a));
    for member in ["mat.top_tube", "mat.down_tube", "mat.seat_tube"] {
        set(&mut a, member, "steel");
    }
    apply(&mut a);
    // All three are plain tubes of their own now: nothing left to replace.
    assert_eq!(note(&a), "");
}

#[test]
fn a_conflicting_stay_survives_edit_save_reopen_export_and_undo() {
    let purchase = |a: &BikeCraftApp| {
        let setup = json!({"origin":"bb","tilt_deg":0,"head_lower_extension_mm":0,"head_upper_extension_mm":0});
        let workshop = a.engine.query("frame.workshop", json!({"document": &a.doc().document, "setup": setup, "fillers": true})).unwrap();
        let csv = bikecraft_egui::forms::esporta::tube_purchase_csv(
            &workshop, &a.doc().drawing.scene["tube_details"], &a.doc().document, 10.0, Lang::It);
        let line = |file: &str| file.lines().find(|l| l.contains("chainstay_left")).unwrap().to_owned();
        (line(&csv), line(workshop["cutlist_csv"].as_str().unwrap()))
    };
    let mut a = loaded(Lang::It, steel_stay_doc());
    a.open_command("material");
    set(&mut a, "mm.head_tube", "carbon");
    set(&mut a, "mm.chain_left", "carbon");
    apply(&mut a);
    let saved = map(&a);
    assert_eq!(saved, json!({"head_tube": "carbon", "chain_left": "carbon"}));
    let bytes = bikecraft_host::project::save(&a.doc().document);
    let mut again = loaded(Lang::It, bikecraft_host::project::open(&bytes, a.engine.resources()).unwrap());
    again.open_command("material");
    assert_eq!(map(&again), saved);
    // 52 mm outside, 44 mm bore, 155 mm long, carbon at 1.55 g/cm³: 144.9 g.
    assert!(hint(&again, "mm.head_tube").starts_with("≈ 145 g"), "{}", hint(&again, "mm.head_tube"));
    let row = hint(&again, "mm.chain_left");
    // The stay's metal: its annulus along the solved centreline, at carbon's density.
    let stay = &again.doc().drawing.scene["rear_triangle"]["stays"]["chain_left"];
    let path: Vec<P> = stay["sections"].as_array().unwrap().iter().map(|s| p3(&s["origin_mm"])).collect();
    let length: f64 = path.windows(2).map(|w| (0..3).map(|i| (w[1][i] - w[0][i]).powi(2)).sum::<f64>().sqrt()).sum();
    let (outer, wall) = (stay["diameter_mm"].as_f64().unwrap(), stay["wall_mm"].as_f64().unwrap());
    let grams = std::f64::consts::PI * wall * (outer - wall) * length * 1.55 / 1000.0;
    assert!(row.starts_with(&format!("≈ {grams:.0} g")), "{grams}: {row}");
    for part in ["Tubo modellato", "innesti dei forcellini", "1,55 g/cm³", "Acciaio", "ZON114V10425"] {
        assert!(row.contains(part), "{part}: {row}");
    }
    let (bought, cut) = purchase(&again);
    assert!(bought.contains("carbon") && bought.contains("ZON114V10425"), "{bought}");
    assert!(cut.ends_with("\"carbon\",\"steel\",\"material_conflict\""), "{cut}");
    undo(&mut a);
    assert!(map(&a).is_null());
    assert!(purchase(&a).1.ends_with("\"\",\"steel\",\"\""), "{}", purchase(&a).1);
}

#[test]
fn a_refused_choice_applies_nothing() {
    let mut a = panel();
    let (before, n) = (a.doc().document.clone(), steps(&a));
    set(&mut a, "mat.down_tube", "steel");
    set(&mut a, "mm.head_tube", "unobtainium");
    assert!(!a.apply_panel());
    assert_eq!((a.doc().document.clone(), steps(&a)), (before, n));
}

#[test]
fn a_bridge_removed_and_added_again_comes_back_without_a_material() {
    let mut a = panel();
    set(&mut a, "mm.chain_bridge", "steel");
    set(&mut a, "mm.head_tube", "steel");
    apply(&mut a);
    // No panel removes a bridge; this is the public edit the app's engine sends.
    let rear = a.doc().document["geometry"]["rear_triangle"].clone();
    let change = |a: &BikeCraftApp, rear: &Value| {
        a.engine.operation("project.geometry", json!({"document": a.doc().document, "changes": {"rear_triangle": rear}})).unwrap()
    };
    let mut without = rear.clone();
    without["bridges"].as_object_mut().unwrap().remove("chain_bridge");
    let doc = change(&a, &without);
    let mut a = loaded(Lang::It, doc);
    a.open_command("material");
    assert!(!pickers(&a).contains(&"chain_bridge".to_owned()));
    assert_eq!(map(&a), json!({"head_tube": "steel"}));
    let doc = change(&a, &rear);
    let mut a = loaded(Lang::It, doc);
    a.open_command("material");
    assert_eq!(typed(&a, "mm.chain_bridge"), "");
    assert_eq!(map(&a), json!({"head_tube": "steel"}));
}

#[test]
fn a_frame_without_a_rear_triangle_takes_a_stay_material_and_says_it_has_no_mass() {
    let road: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/core_contract/v1/road.json")).unwrap();
    assert!(road["geometry"]["rear_triangle"].is_null());
    let mut a = loaded(Lang::It, road);
    a.open_command("material");
    set(&mut a, "mm.pair.seat", "steel");
    apply(&mut a);
    assert_eq!(map(&a), json!({"seat_left": "steel", "seat_drive": "steel"}));
    let row = hint(&a, "mm.pair.seat");
    assert!(row.contains("Nessun carro posteriore") && !row.contains("≈"), "{row}");
}

#[test]
fn each_size_keeps_its_material_and_an_older_size_run_preview_is_refused() {
    let mut a = panel();
    set(&mut a, "mm.head_tube", "carbon");
    apply(&mut a);
    let run = |a: &BikeCraftApp, p: Value| bikecraft_core::size_run::run(&p, a.engine.resources());
    let rules = json!({"base": "M", "source": "metal_endurance_road_m", "smaller": 1, "larger": 1});
    let preview = run(&a, json!({"action": "preview", "document": a.doc().document, "rules": rules})).unwrap();
    let family =
        run(&a, json!({"action": "apply", "document": a.doc().document, "rules": rules, "expected": preview["expected"]})).unwrap();
    let size = |a: &BikeCraftApp, doc: &Value, id: i64| {
        let doc = run(a, json!({"action": "activate", "document": doc, "id": id})).unwrap()["document"].clone();
        let mut b = loaded(Lang::It, doc);
        b.open_command("material");
        b
    };
    let mut large = size(&a, &family["document"], 1);
    assert_eq!(typed(&large, "mm.head_tube"), "carbon");
    let before = run(&large, json!({"action": "preview", "document": large.doc().document})).unwrap();
    set(&mut large, "mm.head_tube", "steel");
    apply(&mut large);
    let doc = large.doc().document.clone();
    let stale = run(&large, json!({"action": "apply", "document": doc, "expected": before["expected"]}));
    assert!(stale.unwrap_err().message.contains("Preview the current base"));
    assert_eq!(typed(&size(&a, &doc, 0), "mm.head_tube"), "carbon");
    let base = size(&a, &doc, 0).doc().document.clone();
    assert_eq!(typed(&size(&a, &base, 1), "mm.head_tube"), "steel");
}

#[test]
fn a_rows_letter_lights_with_it_and_leads_back_to_it() {
    use egui_kittest::{kittest::Queryable as _, Harness};
    for (width, height) in [(1440.0, 900.0), (390.0, 844.0)] {
        let mut h = Harness::builder().with_size(egui::vec2(width, height)).with_max_steps(12).build_ui_state(
            |ui, a: &mut Option<BikeCraftApp>| {
                a.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings::default(), false)).ui(ui)
            },
            None,
        );
        h.step();
        let a = h.state_mut().as_mut().unwrap();
        assert!(a.load(bridge_doc(), None, "opened", true));
        a.open_command("material");
        a.form_action("mm.split.seat");
        a.form_action("mm.split.chain");
        for _ in 0..6 {
            h.step();
        }
        let letter = |h: &Harness<'_, Option<BikeCraftApp>>, key: &str| {
            let f = h.state().as_ref().unwrap().form().unwrap();
            let field = f.field(key).unwrap();
            (field.letter.unwrap(), field.label.clone())
        };
        // Whether the badge of a row is painted in its active colour.
        // On a phone the letter is in the followed view too: every copy agrees.
        let lit = |h: &Harness<'_, Option<BikeCraftApp>>, name: &str| {
            let on = bikecraft_ui_kit::theme::tokens(&h.ctx).badge_colors(true).0;
            h.query_all_by_label(name).any(|node| {
                let center = node.rect().center();
                h.output().shapes.iter().any(|s| {
                    matches!(&s.shape, egui::Shape::Circle(c) if c.center.distance(center) < 1.0 && c.radius == 9.0 && c.fill == on)
                })
            })
        };
        let rows = ["mm.head_tube", "mm.chain_left", "mm.chain_drive"];
        for key in rows {
            let (mark, label) = letter(&h, key);
            let name = format!("{mark} — {label}");
            h.query_all_by_label(&name).next().expect("a letter").click_accesskit();
            for _ in 0..6 {
                h.step();
            }
            let focused = h.query_all_by_label(&label).any(|n| n.is_focused());
            assert!(focused, "{width}: the letter {mark} does not reach the row {label}");
            assert!(lit(&h, &name), "{width}: {name} is not lit while its row has the focus");
            for other in rows.iter().filter(|k| **k != key) {
                let (mark, label) = letter(&h, other);
                assert!(!lit(&h, &format!("{mark} — {label}")), "{width}: {label} is lit too");
            }
        }
    }
}

/// On a phone the focused row's drawing, picker and reading are in view above Apply.
#[test]
fn on_a_phone_the_focused_tube_is_seen_with_its_picker_and_reading() {
    use egui_kittest::{kittest::NodeT as _, kittest::Queryable as _, Harness};
    let mut failures = Vec::new();
    // 390x844, and the same phone with a keyboard over the lower part.
    for (height, lang) in [(844.0, Lang::It), (844.0, Lang::De), (540.0, Lang::De)] {
        // The longest reading: a mass with its basis, and a catalogue conflict with its remedy.
        let mut filled = steel_stay_doc();
        filled["geometry"]["member_materials"] = json!({"head_tube": "titanium", "chain_left": "carbon", "chain_drive": "titanium",
            "seat_left": "steel", "seat_drive": "steel", "chain_bridge": "aluminium", "seat_bridge": "carbon"});
        for (name, doc) in [("frame", bridge_doc()), ("filled", filled), ("long john", long_john(true))] {
            let mut h = Harness::builder().with_size(egui::vec2(390.0, height)).with_max_steps(12).build_ui_state(
                move |ui, a: &mut Option<BikeCraftApp>| {
                    a.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang, ..Settings::default() }, false)).ui(ui)
                },
                None,
            );
            h.step();
            let a = h.state_mut().as_mut().unwrap();
            assert!(a.load(doc, None, "opened", true));
            a.open_command("material");
            // The panel offers the split only while the pair is one row.
            if a.form().unwrap().field("mm.split.chain").is_some() {
                a.form_action("mm.split.chain");
            }
            for _ in 0..6 {
                h.step();
            }
            let rows: Vec<(String, char, String)> = {
                let f = h.state().as_ref().unwrap().form().unwrap();
                f.fields.iter().filter(|r| r.key.starts_with("mm.") || r.key.starts_with("mat."))
                    .filter_map(|r| Some((r.key.clone(), r.letter?, r.label.clone())))
                    .collect()
            };
            // Front rows while the frame schematic shows their letters, then the material
            // rows bottom first, so every jump has somewhere to go.
            let (front, material): (Vec<_>, Vec<_>) = rows.iter().partition(|r| r.0.starts_with("mat."));
            for &(ref key, letter, ref label) in front.into_iter().chain(material.into_iter().rev()) {
                let badge = format!("{letter} — {label}");
                h.query_all_by_label(&badge).next().unwrap_or_else(|| panic!("no letter {badge}")).click_accesskit();
                for _ in 0..8 {
                    h.step();
                }
                let at = format!("{height} {lang:?} {name} {key}");
                let hint = h.state().as_ref().unwrap().form().unwrap().field(key).unwrap().hint.clone().unwrap_or_default();
                let apply = h.get_by_label(lang.t("apply")).rect();
                let Some(picker) = h.query_all_by_role(egui::Role::ComboBox).find(|n| n.is_focused()).map(|n| n.rect()) else {
                    failures.push(format!("{at}: the letter does not reach the row"));
                    continue;
                };
                // Rows may read the same: the reading is the one under this picker.
                let reading = (!hint.is_empty()).then(|| h.query_all_by_label(&hint).map(|n| n.rect()).find(|r| r.min.y >= picker.max.y - 1.0)).flatten();
                if !hint.is_empty() && reading.is_none() {
                    failures.push(format!("{at}: no reading under the picker"));
                }
                let low = reading.map_or(picker.max.y, |r| r.max.y);
                // A keyboard leaves no room for both: the picker and reading come first.
                // The fields end where the footer's line above Apply begins.
                let foot = h.query_all_by_label(lang.t("refusal.editToApply")).map(|n| n.rect().min.y).fold(apply.min.y, f32::min);
                // With a keyboard open the longest reading scrolls; the picker never goes under Apply.
                let low = if height > 600.0 { low } else { picker.max.y };
                if low > foot + 0.5 || low > apply.min.y + 0.5 {
                    failures.push(format!("{at}: reading or picker cut at the bottom ({low} > {foot})"));
                }
                if key.starts_with("mm.") {
                    let drawing = h.query_all_by_role(egui::Role::Image).find(|n| n.accesskit_node().label().as_deref() == Some(label)).map(|n| n.rect());
                    match drawing {
                        Some(d) if d.max.y <= picker.min.y + 0.5 && d.min.y >= 0.0 => {
                            let lettered = h.query_all_by_label(&badge).any(|b| d.expand(12.0).contains(b.rect().center()));
                            if !lettered {
                                failures.push(format!("{at}: the drawing lacks {letter}"));
                            }
                        }
                        Some(d) if height > 600.0 => failures.push(format!("{at}: drawing {d:?} covers picker {picker:?}")),
                        None if height > 600.0 => failures.push(format!("{at}: no drawing follows the focus")),
                        _ => {}
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A taller front tyre tips the whole frame on the ground: the column's ends and
/// letter stand with it, on both formats.
#[test]
fn a_pitched_long_john_keeps_the_column_in_place() {
    for material in [true, false] {
        let mut doc = long_john(material);
        let tyre = doc["geometry"]["front_tire_height"].as_f64().unwrap_or(28.0);
        doc["geometry"]["front_tire_height"] = json!(tyre + 40.0);
        let mut a = loaded(Lang::It, doc);
        a.open_command("material");
        let scene = &a.doc().drawing.scene;
        let pitch = scene["ground_points"]["seat_top"].clone();
        let d = drawn(&a);
        let doc = a.doc().document.clone();
        let spec = bikecraft_core::models::frame_spec(&doc["geometry"]).unwrap();
        // The frame the schematic shows is this one, posed.
        let solved = bikecraft_core::geometry::solve(&spec, a.engine.resources()).unwrap();
        let pose = bikecraft_core::ground::GroundPose::for_geometry(&solved);
        assert!(pose.pitch.to_degrees().abs() > 1.0, "{material}: level frame proves nothing ({pitch})");
        let ends = if material {
            let tube = solved["extra_tubes"].as_array().unwrap().iter().find(|t| t["id"] == "steering-column").unwrap();
            [p3(&tube["start"]), p3(&tube["end"])]
        } else {
            let special = bikecraft_core::special_frames::resolve(&doc, a.engine.resources()).unwrap();
            let anchors = &special["geometry"]["frame_connectivity"]["anchors_mm"];
            [p3(&anchors["front_bottom"]), p3(&anchors["front_top"])]
        }
        .map(|p| pose.place(p));
        let at = |name: &str| p3(&scene["ground_points"][name]);
        let (rear, bb) = (at("rear_axle"), at("bb"));
        let [from, to] = [d.frame[0][0], d.frame[0][1]];
        let k = (to[0] - from[0]) / (bb[0] - rear[0]);
        let side = |p: P| [from[0] + (p[0] - rear[0]) * k, from[1] - (p[2] - rear[2]) * k];
        let column = &d.tubes[1];
        assert!(near(column[0], side(ends[0])) && near(column[1], side(ends[1])), "{material}: {column:?} not {:?}", ends.map(side));
        let letter = d.letters["steering_column"];
        let want = side(along(&ends, 0.5));
        assert!(near(letter, [want[0] - 28.0, want[1]]), "{material}: {letter:?}");
    }
}

/// After a rear row, a front picker reached by focus or by a tap brings the frame
/// schematic back over the rows.
#[test]
fn a_front_picker_after_a_rear_row_brings_the_schematic_back() {
    use egui_kittest::{kittest::NodeT as _, kittest::Queryable as _, Harness};
    for tap in [false, true] {
        let mut h = Harness::builder().with_size(egui::vec2(390.0, 844.0)).with_max_steps(12).build_ui_state(
            |ui, a: &mut Option<BikeCraftApp>| {
                a.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false)).ui(ui)
            },
            None,
        );
        h.step();
        let a = h.state_mut().as_mut().unwrap();
        assert!(a.load(bridge_doc(), None, "opened", true));
        a.open_command("material");
        let steps = |h: &mut Harness<'_, Option<BikeCraftApp>>| (0..8).for_each(|_| h.step());
        steps(&mut h);
        let f = h.state().as_ref().unwrap().form().unwrap();
        let rear = f.fields.iter().find(|r| r.key == "mm.pair.chain").expect("a rear pair");
        let front = f.field("mat.down_tube").unwrap().label.clone();
        let badge = format!("{} — {}", rear.letter.unwrap(), rear.label);
        let view = |h: &Harness<'_, Option<BikeCraftApp>>| {
            h.query_all_by_role(egui::Role::Image).any(|n| n.accesskit_node().label().as_deref() == Some(rear.label.as_str()))
        };
        h.query_all_by_label(&badge).next().expect("its letter").click_accesskit();
        steps(&mut h);
        assert!(view(&h), "the rear row's view");
        let picker = h.query_all_by_role(egui::Role::ComboBox).find(|n| {
            n.accesskit_node().label().as_deref() == Some(front.as_str())
        });
        let picker = picker.expect("the down tube's picker");
        if tap {
            picker.scroll_to_me();
            steps(&mut h);
            h.query_all_by_role(egui::Role::ComboBox).find(|n| n.accesskit_node().label().as_deref() == Some(front.as_str())).unwrap().click();
        } else {
            picker.focus();
        }
        steps(&mut h);
        assert!(!view(&h), "tap {tap}: the rear view stays over a front picker");
        // With the keyboard on the picker, its badge on the frame is lit.
        if !tap {
            let f = h.state().as_ref().unwrap().form().unwrap();
            let mark = f.field("mat.down_tube").unwrap().letter.unwrap();
            let on = bikecraft_ui_kit::theme::tokens(&h.ctx).badge_colors(true).0;
            let lit = h.query_all_by_label(&format!("{mark} — {front}")).any(|node| {
                let center = node.rect().center();
                h.output().shapes.iter().any(|s| {
                    matches!(&s.shape, egui::Shape::Circle(c) if c.center.distance(center) < 1.0 && c.radius == 9.0 && c.fill == on)
                })
            });
            assert!(lit, "{mark} — {front} is not lit while its picker has the focus");
        }
    }
}

/// A lofted stay's mass, worked out by hand: a constant ellipse of 30 x 20 mm with
/// a 1 mm wall has pi/4 x (30 x 20 - 28 x 18) = 75.398 mm2 of metal.
#[test]
fn a_profiled_stay_weighs_its_section_times_its_length_times_the_density() {
    let mut doc = bridge_doc();
    doc["geometry"]["rear_triangle"]["stays"]["chain_left"]["wall_mm"] = json!(1.0);
    doc["geometry"]["rear_triangle"]["stays"]["chain_left"]["section"] =
        json!({"stations": [{"from_tip_mm": 0.0, "side_mm": 30.0, "plan_mm": 20.0}]});
    doc["geometry"]["member_materials"] = json!({"chain_left": "steel"});
    let mut a = loaded(Lang::It, doc);
    a.open_command("material");
    // A straight stay: its length is the distance between its ends.
    let sections = &a.doc().drawing.scene["rear_triangle"]["stays"]["chain_left"]["sections"];
    let sections = sections.as_array().unwrap();
    let (from, to) = (p3(&sections[0]["origin_mm"]), p3(&sections[sections.len() - 1]["origin_mm"]));
    let length = (0..3).map(|i| (to[i] - from[i]).powi(2)).sum::<f64>().sqrt();
    let grams = 75.398 * length * 7.85 / 1000.0;
    let row = hint(&a, "mm.chain_left");
    assert!(row.starts_with(&format!("≈ {grams:.0} g")), "{grams} g by hand, {length} mm: {row}");
}

/// The side switch and back leaves both rear rows with their own material.
#[test]
fn materiale_reopened_after_the_side_switch_still_reads_each_side() {
    let mut a = panel();
    a.form_action("mm.split.seat");
    set(&mut a, "mm.seat_left", "steel");
    set(&mut a, "mm.seat_drive", "titanium");
    apply(&mut a);
    a.close_panel();
    a.open_command("seatstays");
    for on in ["true", "false"] {
        a.form_instant("per_side", on);
    }
    a.close_panel();
    a.open_command("material");
    assert_eq!((typed(&a, "mm.seat_left").as_str(), typed(&a, "mm.seat_drive").as_str()), ("steel", "titanium"));
    for (side, alloy) in [("left", "Acciaio"), ("drive", "Titanio")] {
        let row = hint(&a, &format!("mm.seat_{side}"));
        assert!(row.contains(alloy) && row.starts_with('≈'), "{side}: {row}");
    }
}
