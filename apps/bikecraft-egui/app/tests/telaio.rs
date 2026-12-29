//! U3 P1 on the real app frame, headless: the station-by-station profile editor,
//! Materiale, Telai speciali, Studio's step-through layout and Instradamento
//! cavi. Each edit is checked against the document the core returns for the
//! payload Studio sends, as one undo step that undoes byte for byte; core
//! refusals show in the panel and leave the document as it was.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::engine::{self, Engine};
use bikecraft_egui::forms::{self, Kind};
use bikecraft_egui::settings::Settings;
use egui::Vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use egui_kittest::kittest::NodeT as _;
use serde_json::{json, Value};

type State = Option<BikeCraftApp>;

fn harness() -> Harness<'static, State> {
    harness_at(Vec2::new(1650.0, 962.0))
}

fn harness_at(size: Vec2) -> Harness<'static, State> {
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

fn draw_special<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.step();
    h.input_mut().time = Some(h.ctx.input(|input| input.time) + 0.301);
    h.step();
    app(h)
}

fn with_sample() -> Harness<'static, State> {
    let mut h = harness();
    app(&mut h).open_sample();
    settle(&mut h);
    h
}

fn set(a: &mut BikeCraftApp, key: &str, text: &str) {
    let form = a.form().expect("form panel");
    let i = form.fields.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("no field {key}"));
    a.panel_mut().unwrap().draft[i] = text.to_owned();
}

fn shown(a: &BikeCraftApp, key: &str) -> String {
    a.form().unwrap().field(key).unwrap_or_else(|| panic!("no field {key}")).value.clone()
}

fn steps(a: &BikeCraftApp) -> usize {
    a.doc().history.steps().len()
}

fn doc(a: &BikeCraftApp) -> Value {
    a.doc().document.clone()
}

fn geo(a: &BikeCraftApp) -> Value {
    engine::geometry(&a.doc().document).clone()
}

fn bytes(v: &Value) -> String {
    serde_json::to_string(v).unwrap()
}

/// Apply the panel: exactly one new undo step, which undoes byte for byte and redoes.
#[track_caller]
fn apply_one(a: &mut BikeCraftApp) {
    let before = doc(a);
    let n = steps(a);
    assert!(a.apply_panel(), "apply failed: {:?}", a.panel().and_then(|p| p.error.clone()));
    assert_eq!(steps(a), n + 1, "one undo step");
    check_undo(a, &before);
}

/// The last step undoes to `before` byte for byte and redoes to the edit.
fn check_undo(a: &mut BikeCraftApp, before: &Value) {
    let after = doc(a);
    let last = a.doc().history.current();
    a.go_to(last - 1);
    assert_eq!(bytes(&doc(a)), bytes(before), "undo restores the document");
    a.go_to(last);
    assert_eq!(bytes(&doc(a)), bytes(&after), "redo brings the edit back");
}

/// The document the core returns for Studio's `project.geometry` edit of the tube overrides.
fn studio_overrides(a: &BikeCraftApp, before: &Value, overrides: Value) -> Value {
    let scene = a.engine.side(before, "it").unwrap().scene;
    a.engine.set_fields(before, &scene, &[("tube_overrides", overrides)], false).unwrap()
}

fn override_of(a: &BikeCraftApp, member: &str) -> Value {
    a.doc().drawing.scene["effective_geometry"]["tube_overrides"][member].clone()
}

/// The stations of a profile override.
fn stations_of(o: &Value) -> Vec<Value> {
    o["centreline_stations"].as_array().unwrap().clone()
}

/// The stock's wall profile rows `[position mm, wall mm]`, trimmed and oriented.
fn stock_walls(a: &BikeCraftApp, member: &str) -> Vec<Value> {
    a.doc().drawing.scene["tube_details"][member]["profile"].as_array().unwrap().clone()
}

#[test]
fn station_editor_starts_from_the_trimmed_stock_walls() {
    let mut h = with_sample();
    app(&mut h).settings.lang = bikecraft_egui::i18n::Lang::En;
    settle(&mut h);
    let a = app(&mut h);
    a.open_command("profile");
    a.form_select("member", "down_tube".into());
    assert!(override_of(a, "down_tube").is_null(), "the sample's down tube follows the catalogue");
    // The draft starts from the butted stock's own stations, as trimmed and
    // oriented, not from one uniform section (#310 final review 4).
    let stock = stock_walls(a, "down_tube");
    let walls: Vec<f64> = stock.iter().map(|r| r[1].as_f64().unwrap()).collect();
    assert!(walls.iter().any(|w| *w != walls[0]), "the sample down tube is butted: {walls:?}");
    let rows = a.form().unwrap().fields.iter().filter(|f| f.key.ends_with(".wall_mm")).count();
    assert!(rows > 3, "{rows} stations");
    assert_eq!(shown(a, "uniform"), "false");
    assert_eq!(shown(a, "source"), "Initial study dimensions");
    assert!(!a.panel_pending());

    // Edit one inner station only: the others keep the stock's walls.
    let shown_walls: Vec<f64> = (0..rows).map(|i| shown(a, &format!("s{i}.wall_mm")).parse().unwrap()).collect();
    let before = doc(a);
    set(a, "source", "Measured from shop drawing 27");
    set(a, "s1.width_mm", "44");
    set(a, "s1.wall_mm", "1.2");
    apply_one(a);
    let o = override_of(a, "down_tube");
    let st = stations_of(&o);
    assert_eq!(st.len(), rows);
    assert_eq!((st[1]["width_mm"].clone(), st[1]["wall_mm"].clone()), (json!(44.0), json!(1.2)));
    for (i, s) in st.iter().enumerate().filter(|(i, _)| *i != 1) {
        assert!((s["wall_mm"].as_f64().unwrap() - shown_walls[i]).abs() < 1e-9, "station {i}: {s}");
    }
    // One edit: the document the core returns for these tube overrides.
    let expected = studio_overrides(a, &before, json!({"down_tube": o}));
    assert_eq!(bytes(&doc(a)), bytes(&expected), "same document as the core's geometry edit");

    // Editing one station changes only that station and records an independent confirmation.
    let before = override_of(a, "down_tube");
    let before_steps = steps(a);
    set(a, "s2.wall_mm", "1.1");
    assert!(a.apply_panel(), "apply failed: {:?}", a.panel().and_then(|p| p.error.clone()));
    assert_eq!(steps(a), before_steps + 1);
    let after = override_of(a, "down_tube");
    let (b, n) = (stations_of(&before), stations_of(&after));
    assert_eq!(b.len(), n.len());
    for i in (0..n.len()).filter(|i| *i != 2) {
        assert_eq!(b[i], n[i], "station {i}");
    }
    assert_eq!(n[2]["wall_mm"], 1.1);
    for k in ["kind", "width_mm", "height_mm", "corner_radius_mm", "at"] {
        assert_eq!(b[2][k], n[2][k], "{k}");
    }
    for k in ["roll_deg", "source", "bends"] {
        assert_eq!(before[k], after[k], "{k}");
    }
}

#[test]
fn adding_and_removing_stations_keeps_the_tube_ends() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("profile");
    a.form_select("member", "top_tube".into());
    set(a, "s2.width_mm", "30");
    apply_one(a);
    let ends = |o: &Value| {
        let st = stations_of(o);
        (st.first().unwrap().clone(), st.last().unwrap().clone())
    };
    let o = override_of(a, "top_tube");
    let (first, last) = ends(&o);
    let count = stations_of(&o).len();
    // The new row goes to the middle of the first widest gap (Studio's rule).
    let at: Vec<f64> = stations_of(&o).iter().map(|s| s["at"].as_f64().unwrap()).collect();
    let mut gap = (0.0, 0.0);
    for w in at.windows(2) {
        if w[1] - w[0] > gap.1 - gap.0 {
            gap = (w[0], w[1]);
        }
    }
    let middle = (gap.0 + gap.1) / 2.0;

    // Add a station: a new row at the middle of the widest gap, applied with the rest.
    set(a, "s0.wall_mm", "1.0");
    a.form_action("add_station");
    let form = a.form().unwrap();
    assert!(form.field("n0.pos").is_some(), "a new row");
    assert!(a.panel_pending(), "the new row is pending");
    // What was typed before the add is kept.
    let i = form.fields.iter().position(|f| f.key == "s0.wall_mm").unwrap();
    assert_eq!(a.panel().unwrap().draft[i], "1.0");
    let pos = a.panel().unwrap().draft[form.fields.iter().position(|f| f.key == "n0.pos").unwrap()].clone();
    // From the shown positions, rounded to 0.1 %.
    assert!((pos.replace(',', ".").parse::<f64>().unwrap() - middle * 100.0).abs() < 0.11, "the widest gap's midpoint: {pos}");
    set(a, "s0.wall_mm", &shown(a, "s0.wall_mm"));
    let before_steps = steps(a);
    assert!(a.apply_panel(), "apply failed: {:?}", a.panel().and_then(|p| p.error.clone()));
    assert_eq!(steps(a), before_steps + 1);
    let o = override_of(a, "top_tube");
    let st = stations_of(&o);
    assert_eq!(st.len(), count + 1);
    assert_eq!(ends(&o), (first.clone(), last.clone()), "the ends are kept");
    let added = st.iter().position(|s| (s["at"].as_f64().unwrap() - middle).abs() < 1e-3).expect("the added station");
    assert!(a.form().unwrap().field("n0.pos").is_none(), "added rows go once applied");

    // Remove it again in the next confirmation, preserving the ends.
    set(a, &format!("s{added}.remove"), "true");
    assert!(a.apply_panel(), "apply failed: {:?}", a.panel().and_then(|p| p.error.clone()));
    assert_eq!(steps(a), before_steps + 2);
    let o = override_of(a, "top_tube");
    assert_eq!(stations_of(&o).len(), count);
    assert_eq!(ends(&o), (first.clone(), last.clone()));

    // A bend in the draft, then the stock reference (the start and end sections stay).
    a.form_action("add_bend");
    assert!(a.form().unwrap().field("nb0.fraction").is_some());
    assert!(a.apply_panel(), "apply failed: {:?}", a.panel().and_then(|p| p.error.clone()));
    assert_eq!(steps(a), before_steps + 3);
    assert_eq!(override_of(a, "top_tube")["bends"].as_array().unwrap().len(), 1);
    set(a, "reference", "stock");
    assert!(a.apply_panel(), "apply failed: {:?}", a.panel().and_then(|p| p.error.clone()));
    assert_eq!(steps(a), before_steps + 4);
    let o = override_of(a, "top_tube");
    let st = o["stations"].as_array().unwrap();
    assert_eq!(st.first().unwrap()["s_mm"], 0.0);
    for k in ["kind", "width_mm", "wall_mm"] {
        assert_eq!(st.first().unwrap()[k], first[k], "start {k}");
        assert_eq!(st.last().unwrap()[k], last[k], "end {k}");
    }
    // Reset previews the catalogue tube and can be confirmed as its own step.
    let edited = doc(a);
    a.form_action("reset");
    assert_eq!(steps(a), before_steps + 4);
    assert!(override_of(a, "top_tube").is_null());
    assert!(a.apply_panel());
    assert_eq!(steps(a), before_steps + 5);
    check_undo(a, &edited);
}

/// #310 final review 4: Profilo from the command on a butted catalogue tube
/// keeps every wall of the trimmed stock.
#[test]
fn profile_from_command_keeps_the_butted_catalog_walls() {
    let mut h = with_sample();
    let a = app(&mut h);
    let stock = stock_walls(a, "top_tube");
    let walls: Vec<f64> = stock.iter().map(|r| r[1].as_f64().unwrap()).collect();
    assert!(walls.iter().any(|w| *w != walls[0]), "the sample top tube is butted: {walls:?}");
    a.open_command("profile");
    a.form_select("member", "top_tube".into());
    set(a, "material", "steel");
    apply_one(a);
    let length = stock.last().unwrap()[0].as_f64().unwrap();
    let stations = stations_of(&override_of(a, "top_tube"));
    for row in stock {
        let at = row[0].as_f64().unwrap() / length;
        assert!(stations.iter().any(|s| (s["at"].as_f64().unwrap() - at).abs() < 1e-10 && s["wall_mm"] == row[1]), "{row}: {stations:?}");
    }
}

#[test]
fn station_editor_refusals_leave_the_document() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("profile");
    a.form_select("member", "seat_tube".into());
    let before = doc(a);
    let n = steps(a);
    // A wall that closes the bore: the core refuses, in Studio's words.
    set(a, "s0.wall_mm", "20");
    assert!(!a.apply_panel());
    let err = a.panel().unwrap().error.clone().unwrap();
    assert!(!err.is_empty() && !err.contains("Invalid tube section"), "{err}");
    assert_eq!(steps(a), n);
    assert_eq!(bytes(&doc(a)), bytes(&before));
    // Studio's input ranges are checked before solving.
    set(a, "s0.wall_mm", &shown(a, "s0.wall_mm"));
    set(a, "s0.width_mm", "250");
    assert!(!a.apply_panel());
    assert!(a.panel().unwrap().error.clone().unwrap().contains("200"));
    assert_eq!(steps(a), n);
}

#[test]
fn material_changes_update_the_mass_reading() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("material");
    let before = doc(a);
    set(a, "mat.down_tube", "steel");
    apply_one(a);
    let tube = &a.doc().drawing.scene["tubing"]["down_tube"];
    assert_eq!(tube["material"], "steel");
    let steel = tube["estimated_mass_g"].as_f64().expect("a mass");
    // The material goes on a profile at the stations of the trimmed stock: the
    // butted catalog tube keeps its 0.7 mm butts and 0.5 mm centre (#310 review).
    let scene = a.engine.side(&before, "it").unwrap().scene;
    let walls = |profile: &Value| -> Vec<f64> { profile.as_array().unwrap().iter().map(|s| s[1].as_f64().unwrap()).collect() };
    let stock = walls(&scene["tube_details"]["down_tube"]["profile"]);
    let stations = &override_of(a, "down_tube")["centreline_stations"];
    let stated: Vec<f64> = stations.as_array().unwrap().iter().map(|s| s["wall_mm"].as_f64().unwrap()).collect();
    let thinnest = |w: &[f64]| w.iter().copied().fold(f64::INFINITY, f64::min);
    assert_eq!((stated[0], stated[stated.len() - 1], thinnest(&stated)), (stock[0], stock[stock.len() - 1], thinnest(&stock)));
    assert_eq!((stock[0], thinnest(&stock)), (0.7, 0.5), "{stock:?}");
    let solved = walls(&a.doc().drawing.scene["tube_details"]["down_tube"]["profile"]);
    assert_eq!((solved[0], solved[solved.len() - 1]), (stock[0], stock[stock.len() - 1]), "{solved:?}");
    assert_eq!(override_of(a, "down_tube")["material"], "steel");
    // The panel's table shows the mass.
    let form = a.form().unwrap();
    let Kind::Table { rows, .. } = &form.field("masses").unwrap().kind else { panic!() };
    assert!(rows.iter().any(|r| r[3] == format!("{steel:.0} g")), "{rows:?}");
    // Aluminium is lighter by the density ratio.
    set(a, "mat.down_tube", "aluminium");
    apply_one(a);
    let alu = a.doc().drawing.scene["tubing"]["down_tube"]["estimated_mass_g"].as_f64().unwrap();
    assert!((alu / steel - 2.70 / 7.85).abs() < 1e-6, "{alu} / {steel}");
    // Back to "not specified": the material leaves the override.
    set(a, "mat.down_tube", "");
    apply_one(a);
    assert!(override_of(a, "down_tube")["material"].is_null());
    assert!(a.doc().drawing.scene["tubing"]["down_tube"]["estimated_mass_g"].is_null());
}

#[test]
fn each_special_frame_preset_applies_and_the_drawing_solves() {
    let mut h = with_sample();
    let mut a = app(&mut h);
    let catalog = bikecraft_core::special_frames::catalog();
    a.open_command("special");
    let form = a.form().unwrap();
    let Kind::Choice(options) = &form.field("family").unwrap().kind else { panic!("expected a family selector") };
    assert_eq!(options.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["", "tandem", "long_john", "wheel_deck", "longtail"]);

    let mut applied = 0;
    for fam in catalog["families"].as_array().unwrap().iter().filter(|fam| fam["apply"] == true) {
        let id = fam["id"].as_str().unwrap();
        for variant in fam["variants"].as_array().unwrap() {
            let variant = variant.as_str().unwrap();
            a.open_sample();
            a.open_command("special");
            a.form_select("family", id.into());
            set(a, "variant", variant);
            let before = doc(a);
            // Studio's payload: the family, the variant, its default configuration, change_type.
            let mut configuration = serde_json::Map::new();
            for f in fam["launch_fields"].as_array().into_iter().flatten() {
                configuration.insert(f["key"].as_str().unwrap().into(), f["default"].clone());
            }
            if let Some(p) = fam["cargo_presets"].as_array().and_then(|p| p.first()) {
                configuration = p["inputs"].as_object().unwrap().clone();
            }
            let mut payload = json!({"document": before, "family": id, "variant": variant, "change_type": true});
            if !configuration.is_empty() {
                payload["configuration"] = Value::Object(configuration);
            }
            let expected = a.engine.operation("project.special_frame.apply", payload);
            a = draw_special(&mut h);
            apply_one(a);
            let expected = expected.unwrap_or_else(|e| panic!("{id}/{variant}: {e}"));
            assert_eq!(bytes(&doc(a)), bytes(&expected), "{id}/{variant}: Studio's result");
            // The drawing solves and the core resolves the special frame.
            let drawing = a.engine.side(&doc(a), "it").unwrap_or_else(|e| panic!("{id}/{variant}: {e}"));
            assert!(!drawing.parts.is_empty());
            assert_eq!(shown(a, "variant"), variant, "{id}/{variant}: picker after redo");
            assert!(a.form().unwrap().diagram.is_some());
            for part in drawing.parts.iter().filter_map(|p| p.id.strip_prefix("extra_tube_")) {
                let key = format!("shop.memberLabels.{part}");
                for lang in bikecraft_egui::i18n::Lang::ALL {
                    assert!(lang.has(&key), "{id}/{variant}/{part}: missing {}", lang.code());
                    assert_eq!(bikecraft_egui::workspace::part_label(lang, &a.tubes(), &format!("extra_tube_{part}")), lang.t(&key));
                }
            }
            let r = bikecraft_core::execute(
                &json!({"contract_version": 1, "operation": "project.special_frame.resolve", "payload": {"document": doc(a)}}),
                a.engine.resources(),
            );
            assert_eq!(r["ok"], true, "{id}/{variant}: {}", r["errors"]);
            assert_eq!(r["result"]["family"], id);
            applied += 1;
        }
    }
    assert!(applied >= 16, "{applied} presets");
}

#[test]
fn special_frame_refusals_show_in_the_panel() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("special");
    a.form_select("family", "tandem".into());
    let before = doc(a);
    let n = steps(a);
    // Outside Studio's input range: refused before the core.
    set(a, "cfg.boom_x_mm", "2000");
    let a = draw_special(&mut h);
    assert!(!a.apply_panel());
    assert!(a.panel().unwrap().error.clone().unwrap().contains("1050"));
    assert_eq!(steps(a), n);
    assert_eq!(bytes(&doc(a)), bytes(&before));
    // Inside the input ranges but refused by the core: a longtail deck that ends before the axle.
    a.form_select("family", "longtail".into());
    set(a, "cfg.deck_length_mm", "200");
    set(a, "cfg.deck_top_from_axle_mm", "50");
    set(a, "cfg.deck_front_from_axle_mm", "900");
    set(a, "cfg.deck_width_mm", "80");
    let a = draw_special(&mut h);
    assert!(!a.apply_panel());
    let err = a.panel().unwrap().error.clone().unwrap();
    assert_eq!(err, a.lang().t("longtail.error.deckBehind"));
    assert_eq!(steps(a), n);
    assert_eq!(bytes(&doc(a)), bytes(&before));
}

#[test]
fn a_deck_the_tyre_touches_is_refused_with_the_clearance_it_needs() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("special");
    a.form_select("family", "longtail".into());
    set(a, "cfg.deck_top_from_axle_mm", "240");
    let before = doc(a);
    let a = draw_special(&mut h);
    assert!(!a.apply_panel());
    let err = a.panel().unwrap().error.clone().unwrap();
    assert_eq!(err, a.lang().f("diagram.refusal.deckTyre", &[("clearance", "10 mm")]));
    assert_eq!(bytes(&doc(a)), bytes(&before));
}

#[test]
fn piece_f_special_waits_for_quiet_typing_and_enter_never_applies() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("special");
    a.form_select("family", "tandem".into());
    settle(&mut h);
    let before = doc(app(&mut h));
    let n = steps(app(&mut h));
    for (time, digits) in [(1.0, "740"), (1.05, "750"), (1.10, "760")] {
        set(app(&mut h), "cfg.boom_x_mm", digits);
        h.input_mut().time = Some(time);
        h.step();
        assert!(h.query_by_label_contains("Quote modificate (").is_none());
    }
    h.input_mut().time = Some(1.39);
    h.step();
    assert!(h.query_by_label_contains("Quote modificate (").is_none());
    h.input_mut().time = Some(1.41);
    h.step();
    assert!(h.query_by_label_contains("Quote modificate (").is_some());
    let id = egui::Id::NULL.with(("form-field", "cfg.boom_x_mm"));
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.input_mut().time = Some(1.42);
    h.step();
    set(app(&mut h), "cfg.boom_x_mm", "765");
    h.key_press(egui::Key::Enter);
    h.input_mut().time = Some(1.43);
    h.step();
    assert!(h.query_by_label_contains("Quote modificate (").is_some(), "Enter previews the current value without waiting");
    assert_eq!(doc(app(&mut h)), before);
    assert_eq!(steps(app(&mut h)), n);
    settle(&mut h);
    let causes = h.ctx.repaint_causes();
    assert!(causes.iter().all(|cause| !cause.file.ends_with("forms/telaio.rs")), "{causes:?}");
    h.get_by_label("Conferma conversione").click();
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(steps(a), n + 1);
    let geometry = engine::geometry(&a.doc().document);
    let bb = geometry["topology"]["joints"].as_array().unwrap().iter().find(|j| j["id"] == "captain-bb-drive").unwrap();
    assert_eq!(bb["position_mm"][0], 765.0);
}

#[test]
fn piece_f_r2_summary_reveals_the_changes() {
    let mut h = harness_at(Vec2::new(390.0, 844.0));
    app(&mut h).open_sample();
    app(&mut h).open_command("special");
    app(&mut h).form_select("family", "long_john".into());
    settle(&mut h);
    let reveal = h.get_by_label_contains("Vedi cosa cambia");
    let target = reveal.rect();
    assert!(reveal.accesskit_node().label().unwrap().contains("Quote:"));
    assert!(target.height() >= 44.0);
    for label in ["Conferma conversione", "Annulla"] {
        assert!(h.get_by_role_and_label(egui::Role::Button, label).rect().height() >= 44.0);
    }
    let first = ["Componenti montati", "Telaio e progetto", "Quote modificate ("]
        .into_iter().find(|label| h.query_by_label_contains(label).is_some()).unwrap();
    let heading = h.get_by_label_contains(first).rect();
    assert!(heading.top() > target.top());
    reveal.click();
    settle(&mut h);
    let shown = h.get_by_label_contains(first).rect();
    assert!(shown.bottom() < target.top());
    assert!(shown.top() >= app(&mut h).probe.layout.unwrap().params.unwrap().top());
}

#[test]
fn piece_f_r2_wheel_state_leads_and_height_is_not_repeated() {
    let mut h = harness();
    assert!(app(&mut h).load(serde_json::from_str(include_str!("../../../../examples/gravel-drivetrain.json")).unwrap(), None, "Gravel", true));
    app(&mut h).open_command("special");
    app(&mut h).form_select("family", "long_john".into());
    settle(&mut h);
    let change = h.get_by_label_contains("Sostituito · Ruota anteriore");
    let node = change.accesskit_node();
    assert!(!node.label().or_else(|| node.value()).unwrap().contains("Altezza gomma"));
}

#[test]
fn piece_f_r2_invalid_conversion_keeps_its_caption() {
    let mut h = with_sample();
    app(&mut h).open_command("special");
    app(&mut h).form_select("family", "tandem".into());
    for bad in ["abc", "100"] {
        set(app(&mut h), "cfg.boom_x_mm", bad);
        draw_special(&mut h);
        settle(&mut h);
        assert!(h.get_by_label("Conferma conversione").accesskit_node().is_disabled());
        assert!(h.query_by_label("Applica modifiche").is_none());
    }
    let a = app(&mut h);
    let tandem = a.engine.operation("project.special_frame.apply", json!({
        "family":"tandem", "variant":"diamond", "configuration":{"boom_x_mm":765}
    })).unwrap();
    assert!(a.load(tandem, None, "opened", true));
    a.open_command("special");
    set(a, "variant", "step-through");
    set(a, "cfg.boom_x_mm", "abc");
    draw_special(&mut h);
    settle(&mut h);
    assert!(h.get_by_label("Conferma conversione").accesskit_node().is_disabled());
}

#[test]
fn piece_f_r2_calculating_does_not_leave_a_toast() {
    let mut h = with_sample();
    app(&mut h).open_command("special");
    app(&mut h).form_select("family", "tandem".into());
    settle(&mut h);
    set(app(&mut h), "cfg.boom_x_mm", "765");
    h.input_mut().time = Some(1.0);
    h.step();
    let button = h.get_by_label("Conferma conversione").rect().center();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: button, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.step();
    }
    h.input_mut().time = Some(1.31);
    settle(&mut h);
    assert!(h.query_by_label_contains("Quote modificate (").is_some());
    assert!(!app(&mut h).toasts.iter().any(|toast| toast.text.contains("Calcolo dell")));
}

#[test]
fn piece_f_r2_fixed_tubes_show_no_loading() {
    let mut h = with_sample();
    let a = app(&mut h);
    let config: Value = serde_json::from_str(include_str!("../../../../examples/tandem-two-station-study.json")).unwrap();
    let marker = a.engine.operation("project.special_frame.apply", json!({
        "family":"tandem", "variant":"diamond", "configuration":config
    })).unwrap();
    assert!(a.load(marker, None, "opened", true));
    a.open_command("add_tube");
    settle(&mut h);
    assert!(h.query_by_label_contains("tubi fissi").is_some());
    assert!(h.query_by_label("Caricamento dello schema…").is_none());
}

#[test]
fn piece_f_r2_construction_losses_are_named() {
    let mut h = harness();
    assert!(app(&mut h).load(serde_json::from_str(include_str!("../../../../examples/advanced-tubing.json")).unwrap(), None, "opened", true));
    app(&mut h).open_command("special");
    app(&mut h).form_select("family", "tandem".into());
    settle(&mut h);
    let before = doc(app(&mut h));
    assert!(before["geometry"]["tube_overrides"].is_object());
    let profile = app(&mut h).lang().t("cmd.profile");
    let named = h.query_by_label_contains(profile).is_some();
    assert!(app(&mut h).apply_panel());
    assert!(doc(app(&mut h))["geometry"]["tube_overrides"].is_null());
    assert!(named, "the preview omitted the author-defined tube profiles");
}

#[test]
fn piece_f_marker_frames_have_fixed_tubes_in_add_and_import() {
    let mut h = with_sample();
    let a = app(&mut h);
    for (family, fixture, name) in [
        ("tandem", include_str!("../../../../examples/tandem-two-station-study.json"), "Tandem"),
        ("long_john", include_str!("../../../../examples/bakfiets-long-john-study.json"), "Long"),
    ] {
        let fixture: Value = serde_json::from_str(fixture).unwrap();
        let frame = a.engine.operation("project.special_frame.apply", json!({
            "family":family, "variant":"diamond", "configuration":fixture
        })).unwrap();
        assert!(a.load(frame.clone(), None, "opened", true));
        a.open_command("add_tube");
        let form = a.form().unwrap();
        assert!(form.read_only && form.fields.is_empty());
        assert!(form.notes.iter().any(|note| note.contains(name) && note.contains("tubi fissi")));
        let before = doc(a);
        assert!(!a.apply_panel());
        assert!(a.panel().unwrap().error.as_deref().is_some_and(|error| error.contains("tubi fissi")));
        assert_eq!(doc(a), before);
        assert_eq!(steps(a), 1);
        a.close_panel();
        let mut changed = frame;
        changed["geometry"]["topology"]["omit_top_tube"] = json!(true);
        let tabs = a.docs.len();
        assert!(!a.load(changed, None, "opened", true));
        assert_eq!(a.docs.len(), tabs);
        assert!(a.toasts.last().unwrap().text.contains("questa variante ha tubi fissi"));
    }
}

#[test]
fn special_apply_before_first_draw_leaves_document_and_history_alone() {
    let mut h = with_sample();
    let a = app(&mut h);
    let before = doc(a);
    let n = steps(a);
    a.open_command("special");
    a.form_select("family", "tandem".into());
    assert!(!a.apply_panel());
    assert_eq!(doc(a), before);
    assert_eq!(steps(a), n);
    assert!(a.panel_pending());
}

#[test]
fn special_preview_for_mounted_gravel_must_match_the_current_draft() {
    let mut h = harness();
    let mut gravel: Value = serde_json::from_str(include_str!("../../../../examples/gravel-drivetrain.json")).unwrap();
    gravel["wheels"]["rear"]["tire_width_mm"] = json!(40.0);
    for (family, measured_field) in [
        ("tandem", "cfg.boom_x_mm"),
        ("long_john", "cfg.deck_length_mm"),
        ("wheel_deck", "cfg.deck_length_mm"),
        ("longtail", "cfg.deck_length_mm"),
    ] {
        let a = app(&mut h);
        assert!(a.load(gravel.clone(), None, "Gravel", true));
        a.open_command("special");
        a.form_select("family", family.into());
        let a = draw_special(&mut h);
        let before = doc(a);
        let n = steps(a);
        assert_ne!(before["wheels"]["front"]["tire_width_mm"], before["wheels"]["rear"]["tire_width_mm"]);
        let change = shown(a, measured_field).replace(',', ".").parse::<f64>().unwrap() + 10.0;
        set(a, measured_field, &change.to_string());
        assert!(!a.apply_panel(), "{family}: stale preview committed");
        assert_eq!(doc(a), before, "{family}");
        assert_eq!(steps(a), n, "{family}");
        let a = draw_special(&mut h);
        apply_one(a);
        assert_eq!(shown(a, measured_field).replace(',', ".").parse::<f64>().unwrap(), change, "{family}");
        assert!(!a.panel_pending(), "{family}: panel stays open and clean");
        a.close_panel();
    }
}

#[test]
fn special_footer_keeps_untouched_frames_and_records_each_changed_apply() {
    let mut h = with_sample();
    let a = app(&mut h);
    let before = doc(a);
    let n = steps(a);
    a.open_command("special");
    assert!(!a.panel_pending());
    let a = draw_special(&mut h);
    assert!(a.apply_panel());
    a.close_panel();
    assert_eq!(doc(a), before);
    assert_eq!(steps(a), n);
    a.open_command("special");
    a.form_select("family", "tandem".into());
    assert!(a.panel_holds());
    let a = draw_special(&mut h);
    assert!(a.apply_panel());
    assert_eq!(steps(a), n + 1);
    assert_eq!(shown(a, "family"), "tandem");
    assert!(a.doc().views.iter().all(Option::is_none));
    assert!(a.toasts.last().unwrap().text.contains("Tandem"));
    assert!(!a.panel_pending());
    let last_toast = a.toasts.last().unwrap().at;
    let a = draw_special(&mut h);
    assert!(a.apply_panel());
    assert_eq!(steps(a), n + 1);
    assert_eq!(a.toasts.last().unwrap().at, last_toast);
    a.doc_mut().views[0] = Some(bikecraft_egui::app::ViewXf { center: [10.0, 20.0], scale: 2.0 });
    set(a, "cfg.boom_x_mm", "730.00");
    assert!(!a.panel_pending(), "equivalent numeric input leaves the panel clean");
    let a = draw_special(&mut h);
    assert!(a.apply_panel());
    assert_eq!(a.doc().views[0].unwrap().scale, 2.0);
    assert_eq!(a.toasts.last().unwrap().at, last_toast);
    assert_eq!(steps(a), n + 1, "equivalent numeric input leaves history unchanged");
    let previous = doc(a);
    set(a, "cfg.boom_x_mm", "780");
    set(a, "cfg.stoker_seat_length_mm", "510");
    set(a, "cfg.stoker_seat_angle_deg", "74");
    set(a, "cfg.stoker_bb_z_mm", "15");
    set(a, "variant", "mixte");
    let a = draw_special(&mut h);
    assert!(a.apply_panel());
    assert_eq!(steps(a), n + 2);
    check_undo(a, &previous);
    a.close_panel();
    a.open_command("special");
    assert_eq!(shown(a, "variant"), "mixte");
    for (field, value) in
        [("boom_x_mm", "780"), ("stoker_seat_length_mm", "510"), ("stoker_seat_angle_deg", "74"), ("stoker_bb_z_mm", "15")]
    {
        assert_eq!(shown(a, &format!("cfg.{field}")).parse::<f64>().unwrap(), value.parse::<f64>().unwrap());
    }
    a.go_to(n - 1);
    assert_eq!(doc(a), before);
    assert!(shown(a, "family").is_empty());
    assert!(!a.panel_pending());
}

#[test]
fn starter_conversion_names_follow_the_family_and_preserve_explicit_names() {
    let mut h = with_sample();
    let mut a = app(&mut h);
    for code in bikecraft_core::projects::STARTER_LANGUAGES {
        a.settings.lang = bikecraft_egui::i18n::Lang::from_code(code).unwrap();
        let starter = a.engine.new_project("road", code).unwrap();
        let old = engine::geometry(&starter)["name"].clone();
        let bytes = bikecraft_host::project::save(&starter);
        let reopened = bikecraft_host::project::open(&bytes, a.engine.resources()).unwrap();
        assert!(a.load(reopened, None, "opened", true));
        a.open_command("special");
        a.form_select("family", "tandem".into());
        a = draw_special(&mut h);
        assert!(a.apply_panel(), "{code}: {:?}", a.panel().unwrap().error);
        let expected = a
            .form()
            .unwrap()
            .field("family")
            .and_then(|f| match &f.kind {
                bikecraft_egui::forms::Kind::Choice(choices) => {
                    choices.iter().find(|(id, _)| id == "tandem").map(|(_, label)| label.clone())
                }
                _ => None,
            })
            .unwrap();
        assert_eq!(a.doc_name(), expected, "{code}");
        a.go_to(0);
        assert_eq!(engine::geometry(&a.doc().document)["name"], old);
        a.go_to(1);
        assert_eq!(a.doc_name(), expected);
        let bytes = bikecraft_host::project::save(&a.doc().document);
        let reopened = bikecraft_host::project::open(&bytes, a.engine.resources()).unwrap();
        assert_eq!(engine::geometry(&reopened)["name"], expected);
        a.close_panel();
        let mut named = starter;
        named["evidence"]["name"]["basis"] = json!("declared");
        assert!(a.load(named, None, "opened", true));
        a.open_command("special");
        a.form_select("family", "tandem".into());
        a = draw_special(&mut h);
        assert!(a.apply_panel());
        assert_eq!(engine::geometry(&a.doc().document)["name"], old);
    }
}

#[test]
fn special_cargo_custom_configuration_can_return_to_preset_zero() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("special");
    a.form_select("family", "long_john".into());
    a.form_select("cargo", "1".into());
    set(a, "variant", "mixte");
    set(a, "cfg.deck_length_mm", "900");
    let a = draw_special(&mut h);
    assert!(a.apply_panel());
    assert_eq!(shown(a, "cargo"), "custom");
    assert_eq!(shown(a, "cfg.deck_length_mm"), "900");
    a.close_panel();
    a.open_command("special");
    assert_eq!(shown(a, "variant"), "mixte");
    assert_eq!(shown(a, "cargo"), "custom");
    a.form_select("cargo", "0".into());
    assert!(a.panel_pending());
    let a = draw_special(&mut h);
    assert!(a.apply_panel());
    assert_eq!(shown(a, "cargo"), "0");
    assert_eq!(shown(a, "cfg.deck_length_mm"), "710");
}

#[test]
fn special_footer_refuses_frame_and_dimension_locks_through_pending_dialog() {
    let mut h = with_sample();
    let mut a = app(&mut h);
    let unlocked = doc(a);
    for constraints in [json!({"frame_locked": true}), json!({"locked_fields": ["reach"]})] {
        let locked = a.engine.set_constraints(&unlocked, constraints).unwrap();
        assert!(a.load(locked, None, "opened", true));
        let before = doc(a);
        a.open_command("special");
        a.form_select("family", "tandem".into());
        a = draw_special(&mut h);
        a.open_command("rear");
        a.answer_pending(Some(true));
        assert_eq!(a.panel().unwrap().cmd, "special");
        assert_eq!(a.panel().unwrap().error.as_deref(), Some(a.lang().t("special.catalog.locked")));
        assert_eq!(doc(a), before);
        assert!(a.panel_pending());
        assert_eq!(steps(a), 1);
        a.close_panel();
    }
}

#[test]
fn step_through_layout_applies_as_studio() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("topology");
    set(a, "preset", "step-through");
    apply_one(a);
    assert!(a.form().unwrap().field("st.head").is_some(), "Studio's step-through form");
    let before = doc(a);
    set(a, "st.bridge", "true");
    set(a, "st.diameter", "19");
    apply_one(a);
    let topo = &geo(a)["topology"];
    let bridge = topo["extra_tubes"].as_array().unwrap().iter().find(|t| t["id"] == "step-through-bridge").unwrap().clone();
    assert_eq!(bridge["diameter_mm"], 19.0);
    assert_eq!(bridge["start"]["tube"], "top_tube");
    assert_eq!(bridge["end"]["fraction"], 0.55);
    // Parity with Studio's submit.
    let t = &engine::geometry(&before)["topology"];
    let mut next = t.clone();
    let mut extra: Vec<Value> = t["extra_tubes"].as_array().cloned().unwrap_or_default();
    extra.push(json!({"id": "step-through-bridge", "start": {"tube": "top_tube", "fraction": 0.5}, "end": {"tube": "down_tube", "fraction": 0.55}, "diameter_mm": 19.0, "wall_mm": 1.0}));
    next["omit_top_tube"] = json!(t["omit_top_tube"] == true);
    next["extra_tubes"] = json!(extra);
    next["step_through"] = json!({"spacing_diameters": t["step_through"]["spacing_diameters"].as_f64().unwrap_or(1.5), "head_offset_mm": t["step_through"]["head_offset_mm"].as_f64().unwrap_or(0.0), "seat_offset_mm": t["step_through"]["seat_offset_mm"].as_f64().unwrap_or(0.0)});
    let scene = a.engine.side(&before, "it").unwrap().scene;
    let expected = a.engine.set_fields(&before, &scene, &[("topology", next)], false).unwrap();
    assert_eq!(bytes(&doc(a)), bytes(&expected));
    // Studio's wall check.
    set(a, "st.diameter", "8");
    set(a, "st.wall", "4.5");
    let n = steps(a);
    assert!(!a.apply_panel());
    assert_eq!(a.panel().unwrap().error.clone().unwrap(), a.lang().t("topology.invalidWall"));
    assert_eq!(steps(a), n);
}

#[test]
fn routing_add_validates_the_old_row_before_switching() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("routing");
    a.form_action("add_guide");
    assert!(a.apply_panel());
    let baseline = doc(a);
    let history = steps(a);

    set(a, "g.distance_mm", "bad");
    let selection = a.panel().unwrap().sel.clone();
    a.form_action("add_guide");
    let panel = a.panel().unwrap();
    assert_eq!(panel.sel, selection);
    assert_eq!(panel.draft[panel.focus.unwrap()], "bad");
    assert!(panel.error.is_some());
    assert_eq!(doc(a), baseline);

    set(a, "g.distance_mm", "180");
    a.form_action("add_guide");
    assert_eq!(shown(a, "item"), "g:guida-2");
    assert_eq!(doc(a)["cables"]["guides"][0]["distance_mm"], 180.0);
    assert_eq!(steps(a), history);
    a.close_panel();
    assert_eq!(doc(a), baseline);

    a.open_command("routing");
    a.form_select("item", "g:guida-1".into());
    set(a, "g.distance_mm", "180");
    a.form_action("add_guide");
    assert!(a.apply_panel());
    assert_eq!(steps(a), history + 1);
    assert_eq!(doc(a)["cables"]["guides"][0]["distance_mm"], 180.0);
    assert_eq!(doc(a)["cables"]["guides"][1]["id"], "guida-2");
    check_undo(a, &baseline);
}

#[test]
fn cable_routing_applies() {
    let mut h = with_sample();
    let a = app(&mut h);
    let initial = doc(a);
    let start_steps = steps(a);
    a.open_command("routing");
    // Add a guide with Studio's defaults and edit the same preview.
    a.form_action("add_guide");
    assert_eq!(steps(a), start_steps);
    let guides = doc(a)["cables"]["guides"].clone();
    assert_eq!(guides[0]["id"], "guida-1");
    assert_eq!(guides[0]["tube"], "down_tube");
    assert_eq!(shown(a, "item"), "g:guida-1");
    // Edit it: Studio's `assembly.cables` with the guide list.
    let before = doc(a);
    set(a, "g.distance_mm", "180");
    set(a, "g.channels", "2");
    assert!(a.apply_panel(), "apply failed: {:?}", a.panel().and_then(|p| p.error.clone()));
    assert_eq!(steps(a), start_steps + 1, "guide add and edit share one confirmation");
    let mut g = guides[0].clone();
    g["distance_mm"] = json!(180.0);
    g["channels"] = json!(2);
    let expected = a.engine.operation("assembly.cables", json!({"document": before, "changes": {"guides": [g]}})).unwrap();
    assert_eq!(bytes(&doc(a)), bytes(&expected));
    check_undo(a, &initial);
    let saved_guide = doc(a);

    a.form_action("add_route");
    assert_eq!(steps(a), start_steps + 1, "the added route is staged");
    assert_eq!(shown(a, "item"), "r:percorso-1");
    // Route through the guide's second channel, external.
    a.form_action("add_point");
    assert!(a.form().unwrap().field("nw0.type").is_some());
    set(a, "nw0.x", "300");
    set(a, "nw0.z", "40");
    set(a, "w1.type", "guide");
    set(a, "w1.guide", "guida-1");
    set(a, "w1.channel", "2");
    set(a, "r.routing", "external");
    assert!(a.apply_panel(), "apply failed: {:?}", a.panel().and_then(|p| p.error.clone()));
    assert_eq!(steps(a), start_steps + 2, "the route adds one confirmation");
    check_undo(a, &saved_guide);
    let route = doc(a)["cables"]["routes"][0].clone();
    assert_eq!(route["routing"], "external");
    assert_eq!(route["waypoints"][1], json!({"guide": "guida-1", "channel": 2}));
    assert_eq!(route["waypoints"][2], json!([300.0, 0.0, 40.0]));
    // The line's report comes back in the table.
    let form = a.form().unwrap();
    let Kind::Table { rows, .. } = &form.field("lines").unwrap().kind else { panic!() };
    assert_eq!(rows.len(), 2);

    // Reopening starts a new session step.
    a.close_panel();
    a.open_command("routing");
    // A guide in use cannot go; a refused edit leaves the document.
    a.form_select("item", "g:guida-1".into());
    let before = doc(a);
    let n = steps(a);
    a.form_action("remove_item");
    assert_eq!(a.panel().unwrap().error.clone().unwrap(), a.lang().t("cables.error.inUse"));
    set(a, "g.kind", "port");
    set(a, "g.length_mm", "4");
    assert!(!a.apply_panel());
    assert_eq!(a.panel().unwrap().error.clone().unwrap(), a.lang().t("cables.error.portLength"));
    assert_eq!(steps(a), n);
    assert_eq!(bytes(&doc(a)), bytes(&before));

    // Discard the refused edit, then run the steering sweep without recording an undo step.
    a.reset_draft();
    a.form_select("view", "steering".into());
    set(a, "mv:percorso-1:3", "true");
    a.form_action("run_steering");
    let form = a.form().unwrap();
    assert!(form.field("steer.results").is_some(), "{:?} {:?}", a.panel().unwrap().error, form.notes);
    assert_eq!(steps(a), n);
    assert!(!a.panel_pending(), "the run's settings are the shown ones");

    // Remove the line and then the guide in the same preview.
    a.form_select("view", "lines".into());
    a.form_select("item", "r:percorso-1".into());
    a.form_action("remove_item");
    a.form_select("item", "g:guida-1".into());
    a.form_action("remove_item");
    assert_eq!(steps(a), n);
    assert!(a.apply_panel());
    assert_eq!(steps(a), n + 1);
    assert!(doc(a)["cables"]["guides"].as_array().unwrap().is_empty());
    check_undo(a, &before);
}

/// Studio's Move up / Move down on a line's points: the order changes in the panel
/// (typed values follow their point) and lands with Apply as one step.
#[test]
fn cable_points_move_up_and_down_before_apply() {
    let mut h = with_sample();
    let a = app(&mut h);
    let initial = doc(a);
    let start_steps = steps(a);
    a.open_command("routing");
    a.form_action("add_route");
    assert_eq!(steps(a), start_steps);
    // Saved points [0,0,0], [100,0,0]; add a third and type into the first.
    a.form_action("add_point");
    set(a, "nw0.x", "300");
    set(a, "w0.z", "15");
    assert!(!a.form().unwrap().field("w0.up").unwrap().enabled, "the first point cannot go up");
    assert!(!a.form().unwrap().field("nw0.down").unwrap().enabled, "the last point cannot go down");
    // The new point to the front, then the first saved point to the end.
    a.form_action("nw0.up");
    a.form_action("nw0.up");
    a.form_action("w0.down");
    let order: Vec<String> = a.form().unwrap().fields.iter().filter_map(|f| f.key.strip_suffix(".type").map(str::to_string)).collect();
    assert_eq!(order, ["nw0", "w1", "w0"]);
    let typed = |a: &BikeCraftApp, key: &str| {
        let form = a.form().unwrap();
        let i = form.fields.iter().position(|f| f.key == key).unwrap();
        a.panel().unwrap().draft[i].clone()
    };
    assert_eq!((typed(a, "nw0.x"), typed(a, "w0.z")), ("300".to_string(), "15".to_string()), "typed values follow their point");
    assert!(a.apply_panel(), "apply failed: {:?}", a.panel().and_then(|p| p.error.clone()));
    assert_eq!(steps(a), start_steps + 1, "add and reorder share one confirmation");
    check_undo(a, &initial);
    let route = doc(a)["cables"]["routes"][0].clone();
    assert_eq!(route["waypoints"], json!([[300.0, 0.0, 0.0], [100.0, 0.0, 0.0], [0.0, 0.0, 15.0]]));
}

#[test]
fn boss_access_runs_on_a_mount() {
    let mut h = with_sample();
    let a = app(&mut h);
    // A bottle mount with bosses (Studio's accessories panel).
    let d = doc(a);
    // Without a mount the view says why.
    a.open_command("routing");
    a.form_select("view", "boss".into());
    assert!(a.form().unwrap().notes.contains(&a.lang().t("bossAccess.unavailable").to_string()));
    a.close_panel();
    // Studio's `assembly.accessories` payload (`{mounts}`), core defaults for the rest.
    let next =
        a.engine.operation("assembly.accessories", json!({"document": d, "mounts": [{"id": "bottle-1", "tube": "down_tube"}]})).unwrap();
    a.commit(next, "test", "");
    a.open_command("routing");
    a.form_select("view", "boss".into());
    let n = steps(a);
    a.form_action("run_boss");
    let form = a.form().unwrap();
    assert!(form.field("boss.results").is_some(), "{:?}", a.panel().unwrap().error);
    assert_eq!(steps(a), n, "a study makes no undo step");
}

/// With `BIKECRAFT_SHOTS=<dir>`: every P1 panel in light and dark at 1440 × 900
/// (needs a GPU adapter).
#[test]
fn p1_screenshots() {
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
                    let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { ..settings.clone() }, false));
                    app.ui(ui);
                },
                None,
            );
        h.step();
        app(&mut h).open_sample();
        app(&mut h).doc_mut().views = [None; 2];
        // A cable line and a steel down tube, so the panels show results.
        {
            let a = app(&mut h);
            a.open_command("routing");
            a.form_action("add_guide");
            a.form_action("add_route");
            a.open_command("material");
            set(a, "mat.down_tube", "steel");
            a.apply_panel();
        }
        let mut shots = Vec::new();
        for (cmd, file, sel) in [
            ("profile", "tubi-profilo-stazioni", Some(("member", "down_tube"))),
            ("material", "tubi-materiale", None),
            ("routing", "tubi-cavi", None),
            ("routing", "tubi-cavi-sterzata", Some(("view", "steering"))),
            ("routing", "tubi-cavi-boss", Some(("view", "boss"))),
            ("special", "telaio-speciali-tandem", Some(("family", "tandem"))),
            ("special", "telaio-speciali-longjohn", Some(("family", "long_john"))),
            ("topology", "telaio-topologie", None),
        ] {
            let a = app(&mut h);
            a.close_panel();
            a.open_command(cmd);
            if let Some((k, v)) = sel {
                a.form_select(k, v.into());
            }
            if cmd == "profile" {
                a.form_action("add_station");
            }
            settle(&mut h);
            settle(&mut h);
            shots.push((format!("{dir}/p1-{file}-{name}.png"), h.render().expect("render")));
        }
        for (path, img) in shots {
            img.save(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        }
    }
}

#[test]
fn p1_panels_are_registered() {
    for cmd in ["special", "material", "routing", "profile"] {
        assert!(forms::has_form(cmd), "{cmd}");
    }
    let _ = Engine::sample_document();
}

#[test]
fn tube_inspector_follows_trimmed_stock_and_keeps_the_reading_edit() {
    use bikecraft_egui::forms::Kind;
    let mut h = with_sample();
    let a = app(&mut h);
    a.settings.lang = bikecraft_egui::i18n::Lang::En;
    a.open_tube("down_tube");
    let d = &a.doc().drawing.scene["tube_details"]["down_tube"];
    let profile = d["profile"].as_array().unwrap().clone();
    let lang = a.lang();
    let mm = |v: &Value| format!("{} mm", lang.number(v.as_f64().unwrap(), 1));
    assert_eq!(shown(a, "wall"), mm(&profile[0][1]));
    let start = a.form().unwrap();
    let Kind::Chips(opts) = &start.field("station").unwrap().kind else { panic!() };
    assert!(opts.iter().any(|(_, label)| label == "Middle"));
    assert!(shown(a, "mass").contains("estimate"));
    assert_eq!(shown(a, "finished_mm"), "622.2 mm");
    assert_eq!(shown(a, "rough_cut_mm"), "633 mm");
    a.form_select("station", opts.last().unwrap().0.clone());
    assert_eq!(shown(a, "wall"), mm(&profile.last().unwrap()[1]));
    assert_ne!(a.form().unwrap().field("longitudinal").unwrap().kind, start.field("longitudinal").unwrap().kind);
    assert!(!a.panel_pending());
    a.settings.units = bikecraft_egui::settings::Units::Inches;
    a.reset_draft();
    assert_eq!(shown(a, "rough_cut_mm"), "24.92 in");
    for key in ["s", "outside", "wall", "cc", "finished_mm", "butting"] {
        assert!(shown(a, key).ends_with(" in"), "{key} {}", shown(a, key));
    }
    a.form_action("edit_profile");
    assert_eq!(shown(a, "member"), "down_tube");
    assert_eq!(a.panel().unwrap().sel["at"], "1");
    a.close_panel();
    a.settings.units = bikecraft_egui::settings::Units::Millimetres;
    a.open_tube("head_tube");
    assert!(shown(a, "mass").starts_with("Not available"));
    set(a, "head_length", "150");
    a.form_select("station", "1".into());
    assert_eq!(a.panel().unwrap().draft[0], "150");
    apply_one(a);
}

#[test]
fn reversed_stock_orders_the_chips_and_preserves_the_trimmed_station() {
    use egui_kittest::kittest::Queryable;
    let mut h = with_sample();
    let a = app(&mut h);
    a.new_from_starter("road");
    a.open_command("profile");
    let initial = doc(a);
    let start_steps = steps(a);
    a.form_select("member", "down_tube".into());
    set(a, "reference", "stock");
    assert!(a.apply_panel(), "apply failed: {:?}", a.panel().and_then(|p| p.error.clone()));
    assert_eq!(steps(a), start_steps + 1, "first Apply saves the stock reference");
    let stock = doc(a);
    check_undo(a, &initial);
    a.form_action("add_station");
    set(a, "n0.pos", "600");
    set(a, "n0.wall_mm", "1.2");
    set(a, "reverse", "true");
    set(a, "trim_start_mm", "50");
    assert!(a.apply_panel(), "apply failed: {:?}", a.panel().and_then(|p| p.error.clone()));
    assert_eq!(steps(a), start_steps + 2, "second Apply saves the added and reversed station");
    check_undo(a, &stock);
    a.open_tube("down_tube");
    let f = a.form().unwrap();
    let Kind::Chips(opts) = &f.field("station").unwrap().kind else { panic!() };
    let selected = opts.iter().find(|(k, _)| {
        a.form_select("station", k.clone());
        shown(a, "s") == "350 mm"
    });
    assert!(selected.is_some(), "{opts:?}");
    assert_eq!(shown(a, "wall"), "1,2 mm");
    a.form_action("edit_profile");
    let start = a.lang().t("section.start");
    let end = a.lang().t("section.end");
    settle(&mut h);
    let at = h.get_by_label("40%").rect().center();
    let chip = |label: &str| h.query_all_by_label(label).map(|node| node.rect()).find(|r| r.y_range().contains(at.y)).unwrap().center().x;
    assert!(chip(start) < at.x && at.x < chip(end));
}

#[test]
fn inspector_uses_the_rolled_aero_outline() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("profile");
    a.form_select("member", "down_tube".into());
    set(a, "uniform", "true");
    set(a, "s0.shape", "aero");
    set(a, "s0.height_mm", "54");
    set(a, "roll_deg", "25");
    apply_one(a);
    a.open_tube("down_tube");
    let f = a.form().unwrap();
    let Kind::Diagram { svg, .. } = &f.field("section").unwrap().kind else { panic!() };
    assert!(svg.contains("rotate(25)") && svg.matches("<polygon").count() == 2, "{svg}");
}

#[test]
fn bend_hint_applies_only_to_the_seat_tube() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.open_command("profile");
    assert!(a.form().unwrap().field("add_bend").unwrap().hint.is_none());
    a.form_select("member", "seat_tube".into());
    assert_eq!(a.form().unwrap().field("add_bend").unwrap().hint.as_deref(), Some(a.lang().t("tube.bendSeatHint")));
}

#[test]
fn a_pinned_tube_keeps_its_section_and_mass() {
    let mut h = with_sample();
    let a = app(&mut h);
    a.settings.lang = bikecraft_egui::i18n::Lang::En;
    let mut part: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/parts/v1/tube-datasheet.bcpart.json")).unwrap();
    part["record"]["material"] = json!("4130 steel");
    let applied =
        bikecraft_core::parts::apply(&doc(a), "top_tube", &part, bikecraft_core::parts::Origin::User, &json!({}), a.engine.resources())
            .unwrap();
    a.commit(applied["document"].clone(), "params", "");
    // The inspector reads the pinned stock and its stated material.
    a.open_tube("top_tube");
    let mass = shown(a, "mass");
    assert!(mass.contains("estimate") && mass.contains(a.lang().t("tube.authored.material.steel")), "{mass}");
    a.close_panel();
    // A material edit starts from the pinned section, not from a 35 × 0.8 default,
    // and keeps the walls of the trimmed stock: the butts stay 0.8 mm.
    let walls = |a: &BikeCraftApp| -> Vec<f64> {
        let profile = &a.doc().drawing.scene["tube_details"]["top_tube"]["profile"];
        profile.as_array().unwrap().iter().map(|s| s[1].as_f64().unwrap()).collect()
    };
    let thinnest = |walls: &[f64]| walls.iter().copied().fold(f64::INFINITY, f64::min);
    let before = walls(a);
    assert_eq!((before[0], thinnest(&before)), (0.8, 0.5), "{before:?}");
    a.open_command("material");
    set(a, "mat.top_tube", "titanium");
    apply_one(a);
    let stations = override_of(a, "top_tube")["centreline_stations"].as_array().unwrap().clone();
    assert!(stations.iter().all(|s| s["width_mm"].as_f64() == Some(28.6)), "{stations:?}");
    let stated: Vec<f64> = stations.iter().map(|s| s["wall_mm"].as_f64().unwrap()).collect();
    assert_eq!((stated[0], thinnest(&stated)), (0.8, 0.5), "{stated:?}");
    let after = walls(a);
    assert_eq!((after[0], after[after.len() - 1], thinnest(&after)), (before[0], before[before.len() - 1], 0.5), "{after:?}");
}

#[test]
fn profile_from_command_keeps_the_trimmed_and_reversed_pinned_walls() {
    let mut h = with_sample();
    let a = app(&mut h);
    let part: Value =
        serde_json::from_str(include_str!("../../../../tests/fixtures/parts/v1/tube-measured-asymmetric.bcpart.json")).unwrap();
    let applied = bikecraft_core::parts::apply(
        &doc(a),
        "top_tube",
        &part,
        bikecraft_core::parts::Origin::User,
        &json!({"trim_start":15,"reverse":true}),
        a.engine.resources(),
    )
    .unwrap();
    a.commit(applied["document"].clone(), "params", "");
    let stock = a.doc().drawing.scene["tube_details"]["top_tube"]["profile"].as_array().unwrap().clone();
    assert_eq!(stock[0][1], 0.8);
    assert_eq!(stock[1][0], 85.);
    a.open_command("profile");
    a.form_select("member", "top_tube".into());
    set(a, "material", "titanium");
    apply_one(a);
    let length = stock.last().unwrap()[0].as_f64().unwrap();
    let profile = override_of(a, "top_tube");
    let stations = profile["centreline_stations"].as_array().unwrap();
    for row in stock {
        let at = row[0].as_f64().unwrap() / length;
        assert!(stations.iter().any(|s| (s["at"].as_f64().unwrap() - at).abs() < 1e-10 && s["wall_mm"] == row[1]), "{row}: {stations:?}");
    }
    assert_eq!(profile["material"], "titanium");
}

#[test]
fn profile_bend_keeps_the_pinned_titanium_and_its_joining_check() {
    let mut h = with_sample();
    let a = app(&mut h);
    let mut part: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/parts/v1/tube-datasheet.bcpart.json")).unwrap();
    part["record"]["material"] = json!("Titanium 3Al-2.5V");
    let applied =
        bikecraft_core::parts::apply(&doc(a), "top_tube", &part, bikecraft_core::parts::Origin::User, &json!({}), a.engine.resources())
            .unwrap();
    a.commit(applied["document"].clone(), "params", "");
    a.open_tube("top_tube");
    a.form_action("edit_profile");
    assert_eq!(shown(a, "material"), "titanium");
    a.form_action("add_bend");
    apply_one(a);
    let profile = override_of(a, "top_tube");
    assert_eq!(profile["material"], "titanium");
    assert_eq!(profile["bends"][0]["offset_mm"], 15.);
    assert_eq!(profile["bends"][0]["radius_mm"], 40.);
    let tube = &a.doc().drawing.scene["tubing"]["top_tube"];
    assert_eq!(tube["assumed_density_g_cm3"], 4.51);
    assert!(tube["estimated_mass_g"].as_f64().unwrap() > 0.);
    let brazed = json!({"default":{"method":"fillet_brazed"}});
    let error = bikecraft_core::joining::apply(&doc(a), Some(&brazed), a.engine.resources()).unwrap_err();
    assert!(error.message.contains("fillet_brazed cannot join titanium"), "{}", error.message);
}

/// D12: a frame-type change that drops the saved headset standard must say so
/// in the notice after Apply, on frame-only documents too; one Undo restores
/// the declaration. A conversion that keeps the bore stays silent.
#[test]
fn frame_type_drop_notices_the_removed_headset_standard() {
    // The notice exists in all six languages.
    for lang in bikecraft_egui::i18n::Lang::ALL {
        assert!(lang.has("special.headsetDropped"), "missing special.headsetDropped in {}", lang.code());
    }
    let mut h = with_sample();
    let a = app(&mut h);
    let notice = a.lang().t("special.headsetDropped").to_string();
    let standard = |a: &BikeCraftApp| engine::frame(&doc(a))["headset_standard"].clone();

    // Declare a standard on the frame-only sample, then set the head tube
    // bore to 34 (EC34) through the sections panel: a bore no cargo family
    // keeps, so the conversion must drop the declaration.
    let declare_and_bore_34 = |a: &mut BikeCraftApp| {
        a.open_command("headset");
        set(a, "headset_upper", "ZS44/28.6");
        set(a, "headset_lower", "EC44/40");
        assert!(a.apply_panel(), "declare: {:?}", a.panel().unwrap().error);
        assert_eq!(standard(a)["upper"], json!("ZS44/28.6"));
        a.open_command("sections");
        set(a, "head_id", "34");
        assert!(a.apply_panel(), "bore: {:?}", a.panel().unwrap().error);
        assert_eq!(geo(a)["head_id"], json!(34.0));
        assert_eq!(standard(a)["lower"], json!("EC44/40"), "a plain geometry edit keeps the declaration");
    };
    declare_and_bore_34(a);

    // Long-john clears the bore: the declaration drops and the notice says so.
    a.open_command("special");
    a.form_select("family", "long_john".into());
    let before = doc(a);
    let n = steps(a);
    let a = draw_special(&mut h);
    assert!(a.apply_panel(), "long_john: {:?}", a.panel().unwrap().error);
    assert_eq!(steps(a), n + 1, "one undo step");
    assert_ne!(geo(a)["head_id"], json!(34.0), "premise: Long-john replaces the bore");
    assert!(standard(a).is_null(), "the declaration is dropped");
    let toast = a.toasts.last().unwrap().text.clone();
    assert!(toast.contains(&notice), "the notice names the removed standard: {toast}");
    // One Undo restores the declaration byte for byte; redo drops it again.
    let last = a.doc().history.current();
    a.go_to(last - 1);
    assert_eq!(bytes(&doc(a)), bytes(&before), "undo restores the document");
    assert_eq!(standard(a)["upper"], json!("ZS44/28.6"), "undo restores the declaration");
    a.go_to(last);
    assert!(standard(a).is_null(), "redo drops it again");

    // A conversion that keeps the bore carries the declaration and stays silent.
    a.open_sample();
    declare_and_bore_34(a);
    a.open_command("special");
    a.form_select("family", "tandem".into());
    let a = draw_special(&mut h);
    assert!(a.apply_panel(), "tandem: {:?}", a.panel().unwrap().error);
    assert_eq!(geo(a)["head_id"], json!(34.0), "premise: tandem keeps the bore");
    assert_eq!(standard(a)["upper"], json!("ZS44/28.6"), "the declaration rides along");
    let toast = a.toasts.last().unwrap().text.clone();
    assert!(!toast.contains(&notice), "no notice when the bore is kept: {toast}");
}
