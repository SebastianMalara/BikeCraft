//! #311: My parts in Parts (study §§1–2.6). The user's own straight tubes and
//! forks: measured, saved as drafts and ready revisions in `bikecraft:parts:v1`,
//! previewed and applied as one undo step, exported and imported with explicit
//! conflict choices. Screen readers, touch and gloved use are not covered here.

use std::{fs, path::Path};

use bikecraft_egui::{
    app::BikeCraftApp,
    forms::{Kind, componenti::my_parts},
    i18n::Lang,
    io::Msg,
    settings::Settings,
    store::{Memory, Store, StoreError},
};
use egui::Vec2;
use egui_kittest::Harness;
use serde_json::{Value, json};

const KEY: &str = my_parts::KEY;

fn example(name: &str) -> Value {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples");
    serde_json::from_slice(&fs::read(dir.join(format!("{name}.json"))).unwrap()).unwrap()
}

fn fixture(name: &str) -> Value {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/parts/v1");
    serde_json::from_slice(&fs::read(dir.join(name)).unwrap()).unwrap()
}

/// A clean profile: English, an empty store, the Albarda example open.
fn app() -> BikeCraftApp {
    let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false);
    a.store = Box::new(Memory::default());
    assert!(a.load(example("albarda-m"), None, "opened", true));
    a
}

fn t(key: &str) -> String {
    Lang::En.t(key).to_owned()
}

fn open_mine(a: &mut BikeCraftApp) {
    a.open_command("from_catalog");
    a.form_select("view", "mine".into());
}

fn choose(a: &mut BikeCraftApp, key: &str, value: &str) {
    a.form_select(key, value.into());
}

fn typ(a: &mut BikeCraftApp, key: &str, text: &str) {
    let i = a.form().unwrap().fields.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("no field {key}"));
    a.panel_mut().unwrap().draft[i] = text.to_owned();
}

fn act(a: &mut BikeCraftApp, key: &str) {
    assert!(a.form().unwrap().field(key).is_some(), "no button {key}");
    a.form_action(key);
}

/// Delete the picked part: the button names it and asks once more.
fn delete(a: &mut BikeCraftApp) {
    act(a, "mine.delete");
    act(a, "mine.delete_yes");
}

fn error(a: &BikeCraftApp) -> Option<String> {
    a.panel().unwrap().error.clone()
}

fn sel(a: &BikeCraftApp, key: &str) -> Option<String> {
    a.panel().unwrap().sel.get(key).cloned()
}

fn field(a: &BikeCraftApp, key: &str) -> bikecraft_egui::forms::Field {
    a.form().unwrap().field(key).unwrap_or_else(|| panic!("no field {key}")).clone()
}

fn texts(a: &BikeCraftApp) -> Vec<String> {
    let form = a.form().unwrap();
    let mut out: Vec<String> = form.fields.iter().filter_map(|f| f.hint.clone()).collect();
    out.extend(form.fields.iter().filter_map(|f| f.error.clone()));
    out.extend(form.notes);
    out
}

fn table(a: &BikeCraftApp, key: &str) -> Vec<Vec<String>> {
    match &field(a, key).kind {
        Kind::Table { rows, .. } => rows.clone(),
        _ => panic!("{key} is not a table"),
    }
}

fn library(a: &BikeCraftApp) -> my_parts::Library {
    (*my_parts::load(a).unwrap()).clone()
}

fn stored(parts: &[Value]) -> String {
    my_parts::Library { parts: parts.to_vec(), last_export: None, changes: 0 }.text()
}

fn only(a: &BikeCraftApp, status: &str) -> Value {
    let lib = library(a);
    let found: Vec<&Value> = lib.parts.iter().filter(|p| p["status"] == status).collect();
    assert_eq!(found.len(), 1, "{status}: {:?}", lib.parts);
    found[0].clone()
}

/// Start a new part in the My parts view.
fn start(a: &mut BikeCraftApp, kind: &str, route: &str) {
    open_mine(a);
    choose(a, "mine.new_kind", kind);
    choose(a, "mine.route", route);
    act(a, "mine.start");
    assert_eq!(error(a), None);
}

#[test]
fn parts_and_saved_shapes_are_the_new_names() {
    for (lang, parts, shapes) in [(Lang::En, "Parts", "Saved shapes"), (Lang::It, "Parti", "Forme salvate")] {
        assert_eq!(lang.t("cmd.from_catalog"), parts);
        assert_eq!(lang.t("cmd.parts_library"), shapes);
    }
    let mut a = app();
    a.open_command("from_catalog");
    // The catalog view is unchanged; My parts is the second view.
    assert!(a.form().unwrap().field("slot").is_some());
    choose(&mut a, "view", "mine");
    assert!(texts(&a).contains(&t("mine.empty")), "{:?}", texts(&a));
    assert!(texts(&a).contains(&t("mine.whereNative")));
    assert_eq!(field(&a, "mine.lastExport").value, t("mine.never"));
}

/// Acceptance: measure a tube with calipers and a rule; the A and B ends and
/// the unknown centre stay separate; each value cites its own source.
#[test]
fn a_tube_measured_with_calipers_and_a_rule_keeps_its_ends_and_centre_apart() {
    let mut a = app();
    start(&mut a, "tube", "measured");
    assert_eq!(sel(&a, "mine.source").as_deref(), Some("m-1"), "the measured route starts with a measurement");
    for (key, text) in [
        ("src.title", "Calipers"),
        ("src.instrument", "Digital calipers"),
        ("src.method", "Three readings at each end"),
        ("src.resolution_mm", "0,01"),
        ("src.uncertainty_mm", "0.03"),
        ("rec.maker", "Acme"),
        ("rec.family", "Test 4130"),
        ("rec.end_a", "Printed end"),
        ("rec.material", "4130 steel"),
    ] {
        typ(&mut a, key, text);
    }
    choose(&mut a, "mine.profile", "butted");
    // Diagram letters for the butted profile: A OD, B length, C–E walls, F–J zones.
    assert_eq!(field(&a, "rec.od").letter, Some('A'));
    assert_eq!(field(&a, "rec.thickness.1").letter, Some('D'));
    assert!(matches!(field(&a, "mine.diagram").kind, Kind::Diagram { .. }));
    typ(&mut a, "rec.od", "31,8");
    typ(&mut a, "rec.thickness.0", "0.9");
    typ(&mut a, "rec.thickness.2", "0.8");
    // The rule is a second measurement, for the lengths.
    choose(&mut a, "mine.source", "+measurement");
    assert_eq!(sel(&a, "mine.source").as_deref(), Some("m-2"));
    typ(&mut a, "src.title", "Rule");
    typ(&mut a, "src.instrument", "Steel rule");
    typ(&mut a, "src.method", "End to end");
    for (key, text) in
        [("rec.length", "750"), ("rec.lengths.0", "80"), ("rec.lengths.1", "40"), ("rec.lengths.3", "40"), ("rec.lengths.4", "100")]
    {
        typ(&mut a, key, text);
    }
    // Provenance beside the value: the calipers for the wall at end A.
    act(&mut a, "mine.save");
    assert_eq!(error(&a), None);
    let hint = field(&a, "rec.thickness.0").hint.unwrap();
    assert!(hint.contains(&t("mine.badge.measured")) && hint.contains("Digital calipers"), "{hint}");
    assert!(field(&a, "rec.thickness.1").hint.unwrap().contains(&t("mine.unknown")));
    let draft = only(&a, "draft");
    let r = &draft["record"];
    assert_eq!(r["thickness"], json!([0.9, null, 0.8]), "ends apart, centre unknown");
    assert_eq!(r["od"], json!(31.8));
    assert!(r["printed"].get("od").is_none(), "a decimal comma is not a printed value: {r}");
    assert_eq!(r["field_sources"]["thickness.0"], json!(["m-1"]));
    assert_eq!(r["field_sources"]["thickness.2"], json!(["m-1"]));
    assert_eq!(r["field_sources"]["length"], json!(["m-2"]));
    assert_eq!(draft["sources"][0]["measurement"]["resolution_mm"], json!(0.01));
    // Mark ready names what is missing, beside the fields.
    act(&mut a, "mine.ready");
    assert!(error(&a).is_some());
    assert!(field(&a, "rec.thickness.1").error.is_some(), "{:?}", texts(&a));
    act(&mut a, "mine.first");
    let focus = a.panel().unwrap().focus.unwrap();
    assert!(a.form().unwrap().fields[focus].error.is_some());
    typ(&mut a, "rec.thickness.1", "0.6");
    typ(&mut a, "rec.lengths.2", "490");
    act(&mut a, "mine.ready");
    assert_eq!(error(&a), None, "{:?}", texts(&a));
    let ready = only(&a, "ready");
    // One up on every save: the draft was 1, the ready revision is 2.
    assert_eq!((ready["revision"].clone(), ready["record"]["thickness"].clone()), (json!(2), json!([0.9, 0.6, 0.8])));
    assert!(library(&a).parts.iter().all(|p| p["status"] == "ready"), "the draft goes when the revision is ready");
    // The printable card: A4, not to scale, A/B and the values with their sources.
    let (name, svg) = my_parts::card(Lang::En, "tube", Some(&ready));
    assert!(name.starts_with("measurement-card-") && name.ends_with(".svg"));
    for text in ["210mm", "297mm", "NOT TO SCALE", "Outside diameter", "31.8", "Calipers", "Rule", "Wall at end B"] {
        assert!(svg.contains(text), "{text} missing from the card");
    }
    // #311 UX check: the drawing keeps its outline strokes, carries the
    // table's letters, and a filled card names the measuring instruments.
    assert!(svg.contains("<svg x='15' y='34' width='180' height='70' xmlns='http://www.w3.org/2000/svg' viewBox='0 0 400 150'"));
    assert!(svg.contains("font-size='11' fill='none' stroke='#111'"), "the tube is outlined, not a black block");
    for letter in 'A'..='J' {
        assert!(svg.contains(&format!("fill='white' stroke='none'>{letter}</text>")), "letter {letter} on the drawing");
    }
    let today = bikecraft_egui::app::date(bikecraft_egui::app::unix_now());
    // Both instruments the rows cite, each day once.
    let line =
        Lang::En.f("mine.cardInstrument", &[("instrument", "Digital calipers / Steel rule"), ("resolution", "0.01 mm"), ("date", &today)]);
    assert!(svg.contains(&line), "{line}");
    let (_, blank) = my_parts::card(Lang::It, "fork", None);
    assert!(blank.contains("NON IN SCALA") && blank.contains("Asse – sede della ralla"));
    assert!(blank.contains("Strumento: ______________") && blank.contains(r#"viewBox="0 0 400 420""#));
    for letter in 'A'..='G' {
        assert!(blank.contains(&format!("fill='white' stroke='none'>{letter}</text>")), "fork letter {letter}");
    }
}

/// A long name still gives an id that fits the 80-byte stock reference.
#[test]
fn a_long_name_gives_an_id_within_the_stock_reference() {
    let mut a = app();
    start(&mut a, "tube", "blank");
    typ(&mut a, "rec.maker", &"Workshop ".repeat(8));
    typ(&mut a, "rec.family", &"Lightweight ".repeat(5));
    act(&mut a, "mine.save");
    assert_eq!(error(&a), None);
    let draft = only(&a, "draft");
    let id = draft["record"]["code"].as_str().unwrap();
    assert!(id.len() <= 75, "{id}");
    let report = bikecraft_core::parts::validate(&draft, bikecraft_core::parts::Profile::Local);
    assert!(report.errors.iter().all(|i| i.code != "invalid_id"), "{:?}", report.errors);
}

/// Acceptance: fork spans, decimal comma or point, fractional inches; 1 1/8 in
/// stays 28.575 mm unless the nominal 28.6 mm is chosen.
#[test]
fn fork_spans_accept_commas_and_fractions_and_keep_the_exact_inch() {
    let mut a = app();
    start(&mut a, "fork", "blank");
    choose(&mut a, "mine.source", "+measurement");
    typ(&mut a, "src.instrument", "Tape and square");
    typ(&mut a, "src.method", "Axle centre to crown race seat");
    typ(&mut a, "rec.brand", "Acme");
    typ(&mut a, "rec.name", "Rigid 400");
    choose(&mut a, "mine.datum", "axial");
    typ(&mut a, "rec.dimensions_mm.axle_to_crown", "395,5");
    typ(&mut a, "rec.dimensions_mm.offset", "45.0");
    typ(&mut a, "rec.dimensions_mm.steerer_upper", "1 1/8 in");
    act(&mut a, "mine.save");
    assert_eq!(error(&a), None);
    let r = only(&a, "draft")["record"].clone();
    assert_eq!(r["dimensions_mm"]["axle_to_crown"], json!(395.5));
    assert_eq!(r["dimensions_mm"]["steerer_upper"], json!(28.575), "1 1/8 in is 28.575 mm");
    assert_eq!(r["printed"]["dimensions_mm.steerer_upper"], json!("1 1/8 in"));
    assert_eq!(r["datums"]["dimensions_mm.axle_to_crown"], json!("axial"));
    // Both spans side by side; the conversion is an explicit step.
    let direct = bikecraft_core::parts::fork_direct_from_axial(395.5, 45.0);
    assert_eq!(field(&a, "mine.direct").value, format!("{} mm", (direct * 100.).round() / 100.));
    act(&mut a, "mine.ready");
    assert!(field(&a, "rec.dimensions_mm.axle_to_crown").error.is_some(), "an axial reading is not ready: {:?}", texts(&a));
    act(&mut a, "mine.convert");
    act(&mut a, "mine.save");
    let r = only(&a, "draft")["record"].clone();
    assert!((r["dimensions_mm"]["axle_to_crown"].as_f64().unwrap() - direct).abs() < 1e-9);
    assert!(r.get("datums").is_none() && r["derived"]["dimensions_mm.axle_to_crown"]["inputs"]["axial_mm"] == json!(395.5));
    assert!(field(&a, "mine.axial").value.starts_with("395.5"), "the axial projection is shown back");
    // Other spellings of the same inch, and the explicit nominal size.
    for text in ["1-1/8\"", "1.125\"", "28,575 mm"] {
        typ(&mut a, "rec.dimensions_mm.steerer_upper", text);
        act(&mut a, "mine.save");
        assert_eq!(only(&a, "draft")["record"]["dimensions_mm"]["steerer_upper"], json!(28.575), "{text}");
    }
    typ(&mut a, "rec.dimensions_mm.steerer_upper", "1 1/8 inch");
    act(&mut a, "mine.save");
    assert!(field(&a, "rec.dimensions_mm.steerer_upper").error.unwrap().contains("1 1/8 inch"), "unreadable text is shown back");
    assert_eq!(only(&a, "draft")["draft_input"]["dimensions_mm.steerer_upper"], json!("1 1/8 inch"));
    choose(&mut a, "mine.nominal", "28.6");
    act(&mut a, "mine.save");
    let saved = only(&a, "draft");
    assert_eq!(saved["record"]["dimensions_mm"]["steerer_upper"], json!(28.6));
    assert!(saved["record"]["printed"].get("dimensions_mm.steerer_upper").is_none());
    assert!(saved.get("draft_input").is_none(), "{saved}");
}

/// Acceptance: save, resume and reopen in a clean profile; another window's
/// newer revision is not overwritten.
#[test]
fn a_draft_resumes_and_a_ready_part_reopens_in_a_clean_profile() {
    let mut a = app();
    start(&mut a, "fork", "measured");
    typ(&mut a, "rec.brand", "Acme");
    typ(&mut a, "rec.dimensions_mm.offset", "47");
    typ(&mut a, "env.private_notes", "Bought used, small dent");
    act(&mut a, "mine.save");
    let text = a.store.get(KEY).unwrap().unwrap();
    // A new app on the same storage: the draft and its typed values come back.
    let mut b = app();
    b.store = Box::new(Memory([(KEY.to_owned(), text)].into()));
    open_mine(&mut b);
    let id = bikecraft_core::parts::part_id(&only(&b, "draft")).unwrap().to_owned();
    assert_eq!(table(&b, "mine.row")[0][2], t("mine.draft"));
    choose(&mut b, "mine.pick", &format!("{id}|draft"));
    act(&mut b, "mine.open");
    assert_eq!(field(&b, "rec.dimensions_mm.offset").value, "47");
    assert_eq!(field(&b, "env.private_notes").value, "Bought used, small dent");
    // Ready, then a second revision: the ready one stays until the next passes.
    let ready = fixture("fork-measured.bcpart.json");
    b.store.set(KEY, &stored(std::slice::from_ref(&ready))).unwrap();
    let fork_id = bikecraft_core::parts::part_id(&ready).unwrap().to_owned();
    act(&mut b, "mine.close");
    choose(&mut b, "mine.pick", &format!("{fork_id}|ready"));
    act(&mut b, "mine.open");
    assert_eq!(field(&b, "mine.summary").value, t("mine.noProblems"), "{:?}", texts(&b));
    typ(&mut b, "rec.dimensions_mm.offset", "50");
    act(&mut b, "mine.ready");
    assert_eq!(error(&b), None, "{:?}", texts(&b));
    assert_eq!(only(&b, "ready")["revision"], json!(4), "the fixture is at revision 3");
    // Another window saves revision 5 meanwhile: Mark ready refuses to overwrite it.
    let mut newer = only(&b, "ready");
    newer["revision"] = json!(5);
    b.store.set(KEY, &stored(&[newer])).unwrap();
    typ(&mut b, "rec.dimensions_mm.offset", "51");
    act(&mut b, "mine.ready");
    assert_eq!(error(&b), Some(t("mine.changedElsewhere")));
    assert_eq!(only(&b, "ready")["revision"], json!(5));
}

/// Acceptance: a failed write keeps the form and offers the draft as a file.
#[test]
fn a_failed_write_keeps_the_values_and_downloads_the_draft() {
    struct Refusing(Memory);
    impl Store for Refusing {
        fn get(&self, key: &str) -> Result<Option<String>, StoreError> {
            self.0.get(key)
        }
        fn set(&mut self, _: &str, _: &str) -> Result<(), StoreError> {
            Err(StoreError::Full)
        }
    }
    let mut a = app();
    a.store = Box::new(Refusing(Memory::default()));
    start(&mut a, "tube", "measured");
    typ(&mut a, "rec.maker", "Acme");
    typ(&mut a, "rec.od", "1 1/4 in");
    act(&mut a, "mine.save");
    assert_eq!(error(&a), Some(t("mine.notSaved")));
    assert!(texts(&a).contains(&t("mine.notSaved")));
    assert_eq!(field(&a, "rec.od").value, "1 1/4 in", "the form keeps the values");
    let (name, bytes) = my_parts::draft_file(&a).unwrap();
    assert!(name.ends_with(".draft.bcpart.json"), "{name}");
    let draft: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(draft["record"]["od"], json!(31.75));
    assert_eq!(draft["record"]["maker"], "Acme");
    act(&mut a, "mine.download_draft");
    assert_eq!(error(&a), None);
    // The storage works again: Retry saves the same values.
    a.store = Box::new(Memory::default());
    act(&mut a, "mine.retry");
    assert_eq!(error(&a), None);
    assert_eq!(only(&a, "draft")["record"]["od"], json!(31.75));
    assert!(sel(&a, "mine.failed").is_none());
}

/// Acceptance: reverse asymmetric stock; the remaining butt and `butt_short`
/// follow the physical end to the other joint. One undo step; private notes
/// stay out of the project.
#[test]
fn reversed_asymmetric_stock_moves_butt_short_to_the_other_joint() {
    let mut a = app();
    let mut document = a.doc().document.clone();
    document["geometry"]["joining"] = json!({"default": {"method": "lugged_brazed", "socket_depth_mm": 60}});
    assert!(a.load(document, None, "opened", true));
    // The rough length the top tube needs, so both ends keep their butts.
    let mut part = fixture("tube-measured-asymmetric.bcpart.json");
    part["record"]["code"] = json!("acme-tt-asym-m2c5");
    let mut long = part.clone();
    long["record"]["length"] = json!(1000);
    long["record"]["lengths"] = json!([20, 10, 800, 20, 150]);
    let origin = bikecraft_core::parts::Origin::User;
    let applied = bikecraft_core::parts::apply(&a.doc().document, "top_tube", &long, origin, &json!({}), a.engine.resources()).unwrap();
    let report = a.engine.query("frame.workshop", json!({"document": applied["document"]})).unwrap();
    let top = report["cutlist"]["members"].as_array().unwrap().iter().find(|m| m["id"] == "top_tube").unwrap().clone();
    let used = top["stock"]["trim_start_mm"].as_f64().unwrap() + top["developed_length_mm"].as_f64().unwrap();
    let rough = used.ceil() + 4.;
    part["record"]["length"] = json!(rough);
    part["record"]["lengths"] = json!([20, 10, rough - 20. - 10. - 150. - 20., 20, 150]);
    part["private_notes"] = json!("Bought from a friend");
    a.store.set(KEY, &stored(std::slice::from_ref(&part))).unwrap();
    open_mine(&mut a);
    choose(&mut a, "mine.pick", "acme-tt-asym-m2c5|ready");
    act(&mut a, "mine.use");
    assert_eq!(sel(&a, "mine.slot").as_deref().unwrap_or("top_tube"), "top_tube");
    let short = |a: &BikeCraftApp| -> Vec<String> {
        let notes = texts(a);
        ["top_seat", "top_head"]
            .into_iter()
            .filter(|j| notes.iter().any(|n| n.contains(Lang::En.t(&format!("shop.jointLabels.{j}")))))
            .map(str::to_owned)
            .collect()
    };
    choose(&mut a, "mine.reverse", "false");
    act(&mut a, "mine.review");
    assert_eq!(error(&a), None, "{:?}", texts(&a));
    assert!(texts(&a).iter().any(|n| n.starts_with("Start: end A")), "{:?}", texts(&a));
    assert_eq!(short(&a), ["top_seat"], "end A (20 mm butt) at the seat joint: {:?}", texts(&a));
    let rows = table(&a, "mine.changes");
    assert!(rows.iter().any(|r| r[0] == t("mine.stock") && r[2] == "user:acme-tt-asym-m2c5"), "{rows:?}");
    choose(&mut a, "mine.reverse", "true");
    assert!(a.form().unwrap().field("mine.apply").is_none(), "a changed choice needs a new preview");
    act(&mut a, "mine.review");
    assert!(texts(&a).iter().any(|n| n.starts_with("Start: end B")), "{:?}", texts(&a));
    assert_eq!(short(&a), ["top_head"], "reversed: end A at the head joint");
    // Apply: one undo step, the reversed pinned copy, no private notes.
    let steps = a.doc().history.steps().len();
    act(&mut a, "mine.apply");
    assert_eq!(error(&a), None);
    assert_eq!(a.doc().history.steps().len(), steps + 1);
    let geometry = &a.doc().document["geometry"];
    assert_eq!(geometry["top_tube"]["reverse"], json!(true));
    let code = geometry["top_tube"]["code"].as_str().unwrap();
    assert!(code.starts_with("user:acme-tt-asym-m2c5@sha256:"));
    assert!(!a.doc().document.to_string().contains("Bought from a friend"), "private notes stay in My parts");
    let workshop = a.engine.query("frame.workshop", json!({"document": a.doc().document})).unwrap();
    let joints: Vec<&Value> = workshop["cutlist"]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["code"] == "butt_short" && d["member"] == "top_tube")
        .map(|d| &d["joint"])
        .collect();
    assert_eq!(joints, [&json!("top_head")]);
    // The section inspector names the pinned revision and the material basis.
    a.open_tube("top_tube");
    let form = a.form().unwrap();
    assert!(form.fields.iter().any(|f| matches!(f.kind, Kind::Heading) && f.label.contains("My part user:acme-tt-asym-m2c5 · rev 1")));
    assert_eq!(form.field("mass").unwrap().value, "≈ 272 g (estimate) · Steel · raw tube only, no joints or paint");
    // The tube picker shows the pinned stock length, the revision, and lists My tubes.
    a.open_command("tube_catalog");
    let Kind::Choice(options) = &field(&a, "top_tube").kind else { panic!() };
    assert_eq!(options[0].1, format!("user:acme-tt-asym-m2c5 · {rough} mm · rev 1"));
    assert_eq!(field(&a, "top_tube.supplier").value, "mine");
    // Undo returns the catalog stock.
    a.go_to(a.doc().history.current() - 1);
    assert!(!a.doc().document["geometry"]["top_tube"]["code"].as_str().unwrap().starts_with("user:"));
}

/// Acceptance: titanium and steel tubes of equal size show their material
/// assumption; a part with no material flags the unknown density.
#[test]
fn equal_titanium_and_steel_tubes_differ_by_material_and_unknown_is_flagged() {
    let mut masses = Vec::new();
    let grams = |s: &str| s.split_whitespace().find_map(|w| w.parse::<f64>().ok()).unwrap();
    for (material, basis) in [("4130 steel", Some("Steel")), ("3Al-2.5V titanium", Some("Titanium")), ("", None)] {
        let mut a = app();
        let mut part = fixture("tube-datasheet.bcpart.json");
        if material.is_empty() {
            part["record"].as_object_mut().unwrap().remove("material");
        } else {
            part["record"]["material"] = json!(material);
        }
        a.store.set(KEY, &stored(std::slice::from_ref(&part))).unwrap();
        let id = bikecraft_core::parts::part_id(&part).unwrap().to_owned();
        // Through the tube picker: My tubes, applied with the footer Apply.
        a.open_command("tube_catalog");
        choose(&mut a, "top_tube.supplier", "mine");
        typ(&mut a, "top_tube", &format!("mine:{id}"));
        assert!(a.apply_panel(), "{:?}", error(&a));
        a.open_tube("top_tube");
        let mass = a.form().unwrap().field("mass").unwrap().value.clone();
        match basis {
            // The grams are read back here and compared between the materials below.
            Some(m) => assert_eq!(mass, format!("≈ {} g (estimate) · {m} · raw tube only, no joints or paint", grams(&mass))),
            None => assert_eq!(mass, t("section.materialUnknown")),
        }
        masses.push(mass);
    }
    let (steel, titanium) = (grams(&masses[0]), grams(&masses[1]));
    assert!((titanium / steel - 4.43 / 7.85).abs() < 0.02, "{masses:?}");
}

/// A newer revision in My parts: the project keeps its copy until Update.
#[test]
fn a_newer_library_revision_offers_update_and_keep() {
    let mut a = app();
    let part = fixture("tube-datasheet.bcpart.json");
    let id = bikecraft_core::parts::part_id(&part).unwrap().to_owned();
    a.store.set(KEY, &stored(std::slice::from_ref(&part))).unwrap();
    a.open_command("tube_catalog");
    typ(&mut a, "top_tube", &format!("mine:{id}"));
    assert!(a.apply_panel());
    let mut newer = part.clone();
    newer["revision"] = json!(2);
    newer["record"]["label"] = json!("Second batch");
    a.store.set(KEY, &stored(&[newer])).unwrap();
    a.open_command("tube_catalog");
    assert!(texts(&a).contains(&Lang::En.f("mine.newerRev", &[("from", "1"), ("to", "2")])), "{:?}", texts(&a));
    let pin = a.doc().document["geometry"]["top_tube"]["code"].as_str().unwrap().to_owned();
    act(&mut a, "mine.keep.top_tube|2");
    assert!(!texts(&a).contains(&Lang::En.f("mine.newerRev", &[("from", "1"), ("to", "2")])), "Keep hides the offer");
    assert_eq!(a.doc().document["geometry"]["top_tube"]["code"], json!(pin));
    a.close_panel();
    a.open_command("tube_catalog");
    // Update shows the preview first; the project changes on its Apply.
    act(&mut a, &format!("mine.update.top_tube|{id}"));
    assert_eq!(error(&a), None);
    assert_eq!(a.panel().unwrap().cmd, "from_catalog");
    assert_eq!(a.doc().document["geometry"]["top_tube"]["revision"], json!(1));
    assert!(table(&a, "mine.changes").iter().any(|r| r[0] == t("mine.stock")));
    act(&mut a, "mine.apply");
    assert_eq!(error(&a), None);
    assert_eq!(a.doc().document["geometry"]["top_tube"]["revision"], json!(2));
    // A project part the library does not hold can be added.
    a.store = Box::new(Memory::default());
    a.close_panel();
    a.open_command("tube_catalog");
    let pin = a.doc().document["geometry"]["top_tube"]["code"].as_str().unwrap().to_owned();
    act(&mut a, &format!("mine.addcopy.top_tube|2|{pin}"));
    assert_eq!(only(&a, "ready")["revision"], json!(2));
}

type State = Option<BikeCraftApp>;

fn harness() -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(Vec2::new(1440.0, 900.0)).build_ui_state(
        |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::En, ..Settings::default() }, false));
            app.ui(ui);
        },
        None,
    );
    h.step();
    let a = h.state_mut().as_mut().unwrap();
    a.store = Box::new(Memory::default());
    assert!(a.load(example("albarda-m"), None, "opened", true));
    h
}

fn import(h: &mut Harness<'static, State>, bytes: Vec<u8>) {
    let a = h.state_mut().as_mut().unwrap();
    let purpose = a.panel_file_purpose("mine.import");
    a.tx.send(Msg::Opened { purpose, label: "parts.bcparts.json".into(), path: None, bytes }).unwrap();
    for _ in 0..4 {
        h.step();
    }
}

/// Acceptance: import conflicts (Keep mine, Use imported, Keep both), Undo,
/// and private notes left out of a share export.
#[test]
fn import_offers_keep_mine_use_imported_keep_both_and_undo() {
    let mut h = harness();
    let a = h.state_mut().as_mut().unwrap();
    let mut mine = fixture("fork-measured.bcpart.json");
    mine["private_notes"] = json!("Serial 12345, receipt in the drawer");
    let id = bikecraft_core::parts::part_id(&mine).unwrap().to_owned();
    a.store.set(KEY, &stored(std::slice::from_ref(&mine))).unwrap();
    open_mine(a);
    // Share leaves private notes out; backup keeps them.
    let (_, share) = my_parts::bundle(&library(a), false).unwrap();
    let (_, backup) = my_parts::bundle(&library(a), true).unwrap();
    assert!(!String::from_utf8_lossy(&share).contains("Serial 12345"));
    assert!(String::from_utf8_lossy(&backup).contains("Serial 12345"));
    let bundle: Value = serde_json::from_slice(&share).unwrap();
    assert_eq!(bundle["purpose"], "share");
    assert_eq!(bikecraft_core::parts::validate_bundle(&bundle, bikecraft_core::parts::Profile::Local)["valid"], true);
    act(a, "mine.backup");
    assert_eq!(library(a).last_export.as_deref(), Some(bikecraft_egui::app::date(bikecraft_egui::app::unix_now()).as_str()));
    // Their file: a newer revision of the same fork and a new tube.
    let mut theirs = bundle["parts"][0].clone();
    theirs["revision"] = json!(4);
    theirs["record"]["dimensions_mm"]["offset"] = json!(52);
    let tube = fixture("tube-datasheet.bcpart.json");
    let file =
        json!({"format":"bikecraft.parts-bundle","format_version":1,"purpose":"share","parts":[theirs, tube, {"format":"bikecraft.part"}]});
    let bytes = serde_json::to_vec(&file).unwrap();
    let before = a.store.get(KEY).unwrap();
    for (choice, revisions, count) in [("keep_mine", vec![3], 2), ("use_imported", vec![4], 2), ("keep_both", vec![3, 4], 3)] {
        import(&mut h, bytes.clone());
        let a = h.state_mut().as_mut().unwrap();
        let rows = table(a, "mine.importRows");
        let states: Vec<&str> = rows.iter().map(|r| r[1].as_str()).collect();
        assert_eq!(states, [t("mine.import.conflict"), t("mine.import.new"), t("mine.import.invalid")], "{rows:?}");
        assert_eq!(field(a, "mine.conflict.0").value, "keep_mine", "Keep mine is the default");
        // The conflict shows the values that differ; Import counts what changes.
        let hint = field(a, "mine.conflict.0").hint.unwrap();
        assert!(hint.contains(&format!("{}: ", t("mine.field.offset"))) && hint.contains("→ 52"), "{hint}");
        assert_eq!(field(a, "mine.import_apply").label, t("mine.importOne"), "only the new tube changes");
        choose(a, "mine.conflict.0", choice);
        let changes = if choice == "keep_mine" { t("mine.importOne") } else { Lang::En.f("mine.importN", &[("count", "2")]) };
        assert_eq!(field(a, "mine.import_apply").label, changes);
        act(a, "mine.import_apply");
        assert_eq!(error(a), None);
        let lib = library(a);
        assert_eq!(lib.parts.len(), count, "{choice}");
        let mut forks: Vec<u64> = lib.parts.iter().filter(|p| p["type"] == "component").map(|p| p["revision"].as_u64().unwrap()).collect();
        forks.sort();
        assert_eq!(forks, revisions, "{choice}");
        // Private notes of mine survive Keep mine and Keep both.
        if choice != "use_imported" {
            assert!(lib.parts.iter().any(|p| p["private_notes"] == "Serial 12345, receipt in the drawer"));
        }
        if choice == "keep_both" {
            let copy = lib.parts.iter().find(|p| p["revision"] == 4).unwrap();
            assert_ne!(bikecraft_core::parts::part_id(copy), Some(id.as_str()));
            assert_eq!(copy["derived_from"]["catalog_id"], format!("user:{id}"));
        }
        // Undo puts the library back as it was.
        act(a, "mine.undo");
        assert_eq!(a.store.get(KEY).unwrap(), before, "{choice}");
    }
    // A file that holds no parts is refused without touching the library.
    import(&mut h, b"{\"format\":\"something\"}".to_vec());
    let a = h.state_mut().as_mut().unwrap();
    assert_eq!(error(a), Some(t("mine.notParts")));
    assert_eq!(a.store.get(KEY).unwrap(), before);
}

/// Closing a window with unsaved work asks first; Apply there saves the draft.
#[test]
fn closing_with_unsaved_work_asks_and_apply_saves_the_draft() {
    let mut a = app();
    start(&mut a, "tube", "blank");
    choose(&mut a, "mine.profile", "butted");
    a.dismiss_panel();
    assert_eq!(a.pending_cmd, Some("dismiss"), "a folded change asks before closing");
    assert!(a.panel().is_some());
    a.pending_cmd = None;
    // Back to the list refuses while there is unsaved work; Discard leaves it.
    typ(&mut a, "rec.maker", "Acme");
    act(&mut a, "mine.close");
    assert_eq!(error(&a), Some(t("mine.saveOrDiscard")));
    // The question's Apply (as on opening another command) saves the draft.
    a.open_command("fork");
    assert!(a.pending_cmd.is_some());
    assert!(a.apply_panel());
    assert_eq!(only(&a, "draft")["record"]["maker"], "Acme");
    a.pending_cmd = None;
    a.dismiss_panel();
    assert!(a.panel().is_none(), "saved work closes at once");
    // Typed and still in the field (⌘W from inside it): the tab asks too.
    start(&mut a, "tube", "blank");
    typ(&mut a, "rec.maker", "Acme");
    a.request_close(0);
    assert_eq!((a.docs.len(), a.pending_cmd), (1, Some("dismiss")));
}

/// The Fork card's Add your own fork starts from the mounted fork's values.
#[test]
fn add_your_own_fork_starts_from_the_mounted_fork() {
    let mut a = app();
    a.open_command("fork");
    act(&mut a, "mine.own.fork");
    assert_eq!(a.panel().unwrap().cmd, "from_catalog");
    let offset = bikecraft_egui::engine::geometry(&a.doc().document)["fork_offset"].as_f64().unwrap();
    let shown = field(&a, "rec.dimensions_mm.offset").value;
    assert_eq!(shown.parse::<f64>().unwrap(), (offset * 1000.).round() / 1000.);
    assert!(field(&a, "rec.dimensions_mm.offset").hint.unwrap().contains(&t("mine.badge.design")));
}

/// Acceptance: the cut list labels and the miter wraps of a pinned tube print
/// on A4, A3 and Letter (page content not checked by eye here).
#[test]
fn a_pinned_tube_prints_labels_and_wraps_on_each_paper() {
    let mut a = app();
    let part = fixture("tube-measured-asymmetric.bcpart.json");
    a.store.set(KEY, &stored(std::slice::from_ref(&part))).unwrap();
    a.open_command("tube_catalog");
    typ(&mut a, "down_tube", &format!("mine:{}", bikecraft_core::parts::part_id(&part).unwrap()));
    assert!(a.apply_panel(), "{:?}", error(&a));
    a.open_command("cut_list");
    a.form_select("view", "cutlist".into());
    for paper in ["a4", "letter"] {
        a.form_select("labels.paper", paper.into());
        let (_, pdf) = bikecraft_egui::forms::officina::export_bytes(&mut a, "labels").unwrap().unwrap();
        assert!(pdf.starts_with(b"%PDF"), "labels {paper}");
    }
    a.open_command("miter_templates");
    a.form_select("joint", "down_head".into());
    a.form_action("compute");
    assert_eq!(error(&a), None);
    for paper in ["a4", "a3", "letter"] {
        a.form_select("format", "pdf".into());
        a.form_select("paper", paper.into());
        let (name, pdf) = bikecraft_egui::forms::officina::export_bytes(&mut a, "download").unwrap().unwrap();
        assert!(pdf.starts_with(b"%PDF") && name.ends_with(&format!("{paper}.pdf")), "{name}");
    }
}

/// A copy keeps the catalog's facts and citations; an edited value loses the
/// stale citation (Source needed) until a source is chosen, and typing the
/// original back restores it.
#[test]
fn an_edited_copy_loses_its_stale_citation() {
    let mut a = app();
    let tube = a.engine.tubes()[0].clone();
    open_mine(&mut a);
    choose(&mut a, "mine.route", "copy");
    choose(&mut a, "mine.copy", &tube.code);
    act(&mut a, "mine.start");
    assert_eq!(error(&a), None);
    let od = field(&a, "rec.od");
    assert!(od.hint.unwrap().contains(&t("mine.badge.document")), "the copy cites the catalogue");
    assert_eq!(sel(&a, "mine.source"), None, "no source for new values yet");
    typ(&mut a, "rec.od", "36");
    typ(&mut a, "rec.end_a", "Logo end");
    act(&mut a, "mine.save");
    assert_eq!(error(&a), None);
    let draft = only(&a, "draft");
    assert_eq!(draft["record"]["field_sources"]["od"], json!(["source-needed"]));
    assert_eq!(draft["derived_from"]["catalog_id"], json!(tube.code));
    assert!(field(&a, "rec.od").hint.unwrap().contains(&t("mine.sourceNeeded")));
    act(&mut a, "mine.ready");
    assert!(error(&a).is_some(), "a value without a source is not ready");
    assert!(field(&a, "rec.od").error.is_some(), "{:?}", texts(&a));
    // The original value back: the catalogue citation returns.
    typ(&mut a, "rec.od", &tube.od.to_string());
    act(&mut a, "mine.ready");
    assert_eq!(error(&a), None, "{:?}", texts(&a));
    let ready = only(&a, "ready");
    assert!(ready["record"]["field_sources"].get("od").is_none(), "{}", ready["record"]);
    // A chosen source is cited by the next edit.
    choose(&mut a, "mine.source", "+document");
    typ(&mut a, "rec.od", "35.5");
    act(&mut a, "mine.save");
    let id = sel(&a, "mine.source").unwrap();
    assert_eq!(only(&a, "draft")["record"]["field_sources"]["od"], json!([id]));
}

/// Undo of a delete never brings an older library back over a later save.
#[test]
fn undo_is_dropped_once_the_library_changes_again() {
    let mut a = app();
    let fork = fixture("fork-measured.bcpart.json");
    let id = bikecraft_core::parts::part_id(&fork).unwrap().to_owned();
    a.store.set(KEY, &stored(std::slice::from_ref(&fork))).unwrap();
    open_mine(&mut a);
    choose(&mut a, "mine.pick", &format!("{id}|ready"));
    delete(&mut a);
    assert!(library(&a).parts.is_empty());
    assert!(a.form().unwrap().field("mine.undo").is_some());
    // A new draft is saved: Undo would now wipe it, so it is gone.
    choose(&mut a, "mine.new_kind", "tube");
    act(&mut a, "mine.start");
    typ(&mut a, "rec.maker", "Acme");
    act(&mut a, "mine.save");
    act(&mut a, "mine.close");
    assert!(a.form().unwrap().field("mine.undo").is_none());
    assert_eq!(only(&a, "draft")["record"]["maker"], "Acme");
}

/// Mark ready never drops text it could not read, even in an optional field.
#[test]
fn mark_ready_keeps_unread_text_and_refuses() {
    let mut a = app();
    let fork = fixture("fork-measured.bcpart.json");
    let id = bikecraft_core::parts::part_id(&fork).unwrap().to_owned();
    a.store.set(KEY, &stored(std::slice::from_ref(&fork))).unwrap();
    open_mine(&mut a);
    choose(&mut a, "mine.pick", &format!("{id}|ready"));
    act(&mut a, "mine.open");
    typ(&mut a, "rec.mass_g", "about 700");
    act(&mut a, "mine.ready");
    assert!(error(&a).is_some(), "unread text is not ready");
    let mass = field(&a, "rec.mass_g");
    assert_eq!(mass.value, "about 700");
    assert!(mass.error.unwrap().contains("about 700"));
    assert_eq!(only(&a, "ready")["revision"], fork["revision"], "nothing saved");
}

/// Review and use takes the ready revision; a resumed draft is saved as the
/// next ready revision before the preview, so the project gets what is shown.
#[test]
fn review_and_use_previews_what_the_form_shows() {
    let mut a = app();
    let fork = fixture("fork-measured.bcpart.json");
    let id = bikecraft_core::parts::part_id(&fork).unwrap().to_owned();
    let mut draft = fork.clone();
    draft["status"] = json!("draft");
    draft["revision"] = json!(4);
    draft["record"]["dimensions_mm"]["offset"] = json!(50);
    a.store.set(KEY, &stored(&[fork.clone(), draft])).unwrap();
    open_mine(&mut a);
    choose(&mut a, "mine.pick", &format!("{id}|ready"));
    act(&mut a, "mine.use");
    assert_eq!(field(&a, "rec.dimensions_mm.offset").value, "45", "the ready revision");
    assert_eq!(only(&a, "ready")["revision"], json!(3), "an unchanged ready part is not saved again");
    let offset =
        |a: &BikeCraftApp| table(a, "mine.changes").into_iter().find(|r| r[0] == t("geometry.field.fork_offset")).unwrap()[2].clone();
    assert_eq!(offset(&a), "45 mm");
    act(&mut a, "mine.close");
    choose(&mut a, "mine.pick", &format!("{id}|draft"));
    act(&mut a, "mine.open");
    assert_eq!(field(&a, "rec.dimensions_mm.offset").value, "50", "Edit resumes the draft");
    act(&mut a, "mine.review");
    assert_eq!(error(&a), None, "{:?}", texts(&a));
    assert_eq!(only(&a, "ready")["revision"], json!(5), "past the draft's 4");
    assert_eq!(offset(&a), "50 mm");
}

/// A typed trim survives a choice made after it.
#[test]
fn a_typed_trim_survives_the_next_choice() {
    let mut a = app();
    let part = fixture("tube-measured-asymmetric.bcpart.json");
    a.store.set(KEY, &stored(std::slice::from_ref(&part))).unwrap();
    open_mine(&mut a);
    choose(&mut a, "mine.pick", &format!("{}|ready", bikecraft_core::parts::part_id(&part).unwrap()));
    act(&mut a, "mine.open");
    choose(&mut a, "mine.slot", "down_tube");
    let cut = |a: &BikeCraftApp| {
        assert_eq!(field(a, "mine.trim").letter, Some('K'));
        let Kind::Diagram { svg, marks, .. } = field(a, "mine.trim_diagram").kind else { panic!("missing stock diagram") };
        assert_eq!(marks[0].0, 'K');
        (svg, marks[0].1[0])
    };
    let (forward_svg, forward_mark) = cut(&a);
    assert!(!forward_svg.contains("scale(-1 1)") && forward_mark < 0.5);
    typ(&mut a, "mine.trim", "12,5");
    choose(&mut a, "mine.reverse", "true");
    let (reverse_svg, reverse_mark) = cut(&a);
    assert!(reverse_svg.contains("translate(400 0) scale(-1 1)") && reverse_mark > 0.5);
    assert_eq!(field(&a, "mine.trim").value, "12,5");
    act(&mut a, "mine.review");
    let trim = table(&a, "mine.changes").into_iter().find(|r| r[0] == t("mine.trim")).unwrap();
    assert_eq!(trim[2], "12.5 mm");
}

/// The library stays in memory: panels ask for it every frame, the store is
/// read again only when its stamp says someone else wrote it.
#[test]
fn the_library_is_read_again_only_when_it_changes() {
    use std::{cell::RefCell, rc::Rc};

    #[derive(Default)]
    struct Shared {
        records: Memory,
        reads: usize,
        /// Bumped by "another tab".
        changes: u32,
    }
    struct Stamped(Rc<RefCell<Shared>>);
    impl Store for Stamped {
        fn get(&self, key: &str) -> Result<Option<String>, StoreError> {
            let mut s = self.0.borrow_mut();
            s.reads += 1;
            s.records.get(key)
        }
        fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
            self.0.borrow_mut().records.set(key, value)
        }
        fn stamp(&self, _: &str) -> Option<String> {
            Some(format!("test {}", self.0.borrow().changes))
        }
    }

    let mut a = app();
    let shared = Rc::new(RefCell::new(Shared::default()));
    let fork = fixture("fork-measured.bcpart.json");
    shared.borrow_mut().records.set(KEY, &stored(std::slice::from_ref(&fork))).unwrap();
    a.store = Box::new(Stamped(shared.clone()));
    open_mine(&mut a);
    for _ in 0..3 {
        assert_eq!(library(&a).parts, std::slice::from_ref(&fork));
        a.form();
    }
    assert_eq!(shared.borrow().reads, 1, "one read for every frame and call");
    // Another tab writes: the next frame reads the new library.
    let mut newer = fork.clone();
    newer["revision"] = json!(9);
    shared.borrow_mut().records.set(KEY, &stored(std::slice::from_ref(&newer))).unwrap();
    assert_eq!(library(&a).parts, std::slice::from_ref(&fork), "the stamp has not changed yet");
    shared.borrow_mut().changes += 1;
    assert_eq!(library(&a).parts, [newer.clone()]);
    assert_eq!(shared.borrow().reads, 2);
    // Our own write is kept as written, with no read.
    let id = bikecraft_core::parts::part_id(&newer).unwrap().to_owned();
    choose(&mut a, "mine.pick", &format!("{id}|ready"));
    delete(&mut a);
    assert_eq!(error(&a), None);
    assert!(library(&a).parts.is_empty());
    assert_eq!(shared.borrow().reads, 3, "a change reads the store itself, never the copy kept");
    assert_eq!(shared.borrow().records.get(KEY).unwrap().unwrap(), (*my_parts::load(&a).unwrap()).text());
    assert_eq!(shared.borrow().reads, 3);
}

/// One store for two windows (two tabs, or two projects with their own
/// panels): what one writes, the other reads.
#[derive(Clone, Default)]
struct Shared(std::rc::Rc<std::cell::RefCell<Memory>>);

impl Store for Shared {
    fn get(&self, key: &str) -> Result<Option<String>, StoreError> {
        self.0.borrow().get(key)
    }
    fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
        self.0.borrow_mut().set(key, value)
    }
}

/// Two windows on one store, the library holding `parts`.
fn two_windows(parts: &[Value]) -> (BikeCraftApp, BikeCraftApp, Shared) {
    let shared = Shared::default();
    shared.0.borrow_mut().set(KEY, &stored(parts)).unwrap();
    let (mut a, mut b) = (app(), app());
    a.store = Box::new(shared.clone());
    b.store = Box::new(shared.clone());
    (a, b, shared)
}

/// Review finding 2: Undo of a delete never wipes what another window saved
/// after it; it is refused and goes.
#[test]
fn undo_is_refused_once_another_window_wrote() {
    let fork = fixture("fork-measured.bcpart.json");
    let id = bikecraft_core::parts::part_id(&fork).unwrap().to_owned();
    let (mut a, mut b, _) = two_windows(std::slice::from_ref(&fork));
    open_mine(&mut a);
    choose(&mut a, "mine.pick", &format!("{id}|ready"));
    delete(&mut a);
    assert!(a.form().unwrap().field("mine.undo").is_some());
    start(&mut b, "tube", "blank");
    typ(&mut b, "rec.maker", "Acme");
    act(&mut b, "mine.save");
    assert_eq!(error(&b), None);
    act(&mut a, "mine.undo");
    assert_eq!(error(&a), Some(t("mine.undoStale")));
    assert!(a.form().unwrap().field("mine.undo").is_none(), "the refused Undo goes");
    let lib = library(&a);
    assert_eq!(lib.parts.len(), 1, "{:?}", lib.parts);
    assert_eq!(only(&a, "draft")["record"]["maker"], "Acme", "the other window's draft stays");
    // With nothing written in between, Undo still works.
    let new_id = bikecraft_core::parts::part_id(&only(&a, "draft")).unwrap().to_owned();
    choose(&mut a, "mine.pick", &format!("{new_id}|draft"));
    delete(&mut a);
    act(&mut a, "mine.undo");
    assert_eq!(error(&a), None);
    assert_eq!(only(&a, "draft")["record"]["maker"], "Acme");
}

/// Review finding 3: two windows on one draft never overwrite each other, and
/// Mark ready takes away only the draft it came from.
#[test]
fn two_windows_never_overwrite_each_others_draft() {
    let mut draft = fixture("fork-measured.bcpart.json");
    draft["status"] = json!("draft");
    draft["revision"] = json!(1);
    let id = bikecraft_core::parts::part_id(&draft).unwrap().to_owned();
    let (mut a, mut b, _) = two_windows(std::slice::from_ref(&draft));
    for w in [&mut a, &mut b] {
        open_mine(w);
        choose(w, "mine.pick", &format!("{id}|draft"));
        act(w, "mine.open");
    }
    typ(&mut b, "rec.dimensions_mm.offset", "47");
    act(&mut b, "mine.save");
    assert_eq!(error(&b), None);
    typ(&mut a, "rec.dimensions_mm.offset", "49");
    act(&mut a, "mine.save");
    assert_eq!(error(&a), Some(t("mine.changedElsewhere")));
    assert_eq!(only(&a, "draft")["record"]["dimensions_mm"]["offset"], json!(47.0), "B's reading stays");
    // The work still leaves as a file; retrying would only fail again.
    assert!(texts(&a).contains(&t("mine.changedElsewhere")));
    assert!(a.form().unwrap().field("mine.download_draft").is_some());
    assert!(a.form().unwrap().field("mine.retry").is_none());
    let (_, bytes) = my_parts::draft_file(&a).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap()["record"]["dimensions_mm"]["offset"], json!(49.0));
    // B saved its own draft last: B goes on saving it.
    typ(&mut b, "rec.dimensions_mm.offset", "48");
    act(&mut b, "mine.save");
    assert_eq!(error(&b), None);
    // A ready revision opened while another draft exists leaves that draft.
    let mut ready = fixture("fork-measured.bcpart.json");
    ready["revision"] = json!(3);
    let (mut c, _, shared) = two_windows(&[ready, only(&b, "draft")]);
    open_mine(&mut c);
    choose(&mut c, "mine.pick", &format!("{id}|ready"));
    act(&mut c, "mine.use");
    typ(&mut c, "rec.dimensions_mm.offset", "46");
    act(&mut c, "mine.ready");
    assert_eq!(error(&c), None, "{:?}", texts(&c));
    let stored: Value = serde_json::from_str(&shared.0.borrow().get(KEY).unwrap().unwrap()).unwrap();
    let offsets: Vec<(String, Value)> = stored["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["status"].as_str().unwrap().to_owned(), p["record"]["dimensions_mm"]["offset"].clone()))
        .collect();
    assert!(offsets.contains(&("ready".into(), json!(46.0))), "{offsets:?}");
    assert!(offsets.contains(&("draft".into(), json!(48.0))), "the other draft stays: {offsets:?}");
}

/// Review round 2, #3: an import that replaces the ready copy under the same
/// revision number is not overwritten by an editor opened before it, and a
/// reopened draft counts on from its own number.
#[test]
fn an_import_under_the_same_revision_is_not_overwritten() {
    let fork = fixture("fork-measured.bcpart.json");
    let id = bikecraft_core::parts::part_id(&fork).unwrap().to_owned();
    let (mut a, _, shared) = two_windows(std::slice::from_ref(&fork));
    open_mine(&mut a);
    choose(&mut a, "mine.pick", &format!("{id}|ready"));
    act(&mut a, "mine.open");
    typ(&mut a, "env.private_notes", "Bought used");
    // Another window imports the same fork, still revision 3, at 52 mm (Use imported).
    let mut theirs = fork.clone();
    theirs["record"]["dimensions_mm"]["offset"] = json!(52);
    shared.0.borrow_mut().set(KEY, &stored(&[theirs])).unwrap();
    act(&mut a, "mine.ready");
    assert_eq!(error(&a), Some(t("mine.changedElsewhere")));
    assert_eq!(only(&a, "ready")["record"]["dimensions_mm"]["offset"], json!(52), "the imported measure stays");
    assert!(a.form().unwrap().field("mine.download_draft").is_some(), "the note can still leave as a file");
    // A draft at revision 7 with no ready copy: every save is one more.
    let mut draft = fork.clone();
    draft["status"] = json!("draft");
    draft["revision"] = json!(7);
    let mut b = app();
    b.store.set(KEY, &stored(&[draft])).unwrap();
    open_mine(&mut b);
    choose(&mut b, "mine.pick", &format!("{id}|draft"));
    act(&mut b, "mine.open");
    for (offset, revision) in [("46", 8), ("47", 9)] {
        typ(&mut b, "rec.dimensions_mm.offset", offset);
        act(&mut b, "mine.save");
        assert_eq!(error(&b), None);
        assert_eq!(only(&b, "draft")["revision"], json!(revision));
    }
}

/// Review round 2, #24: the delete question names the copy it showed; a
/// revision another window saved since is asked about again.
#[test]
fn delete_asks_again_when_another_window_saved_since() {
    let fork = fixture("fork-measured.bcpart.json");
    let id = bikecraft_core::parts::part_id(&fork).unwrap().to_owned();
    let (mut a, mut b, _) = two_windows(std::slice::from_ref(&fork));
    open_mine(&mut a);
    choose(&mut a, "mine.pick", &format!("{id}|ready"));
    act(&mut a, "mine.delete");
    open_mine(&mut b);
    choose(&mut b, "mine.pick", &format!("{id}|ready"));
    act(&mut b, "mine.open");
    typ(&mut b, "rec.dimensions_mm.offset", "49");
    act(&mut b, "mine.ready");
    assert_eq!(error(&b), None);
    act(&mut a, "mine.delete_yes");
    assert_eq!(error(&a), Some(t("mine.deleteChanged")));
    assert_eq!(only(&a, "ready")["record"]["dimensions_mm"]["offset"], json!(49.0), "revision 4 stays");
    assert!(a.form().unwrap().field("mine.delete_yes").is_some(), "the question is asked again");
    act(&mut a, "mine.delete_yes");
    assert_eq!(error(&a), None);
    assert!(library(&a).parts.is_empty());
}

/// Review round 2, #26: an id with a bar in it ("a|b") never hides a draft:
/// a saved one opens and deletes, an imported one gets a part id.
#[test]
fn a_draft_id_with_a_bar_opens_deletes_and_is_renamed_on_import() {
    let mut h = harness();
    let mut draft = fixture("fork-measured.bcpart.json");
    draft["status"] = json!("draft");
    draft["record"]["id"] = json!("a|b");
    let a = h.state_mut().as_mut().unwrap();
    a.store.set(KEY, &stored(std::slice::from_ref(&draft))).unwrap();
    open_mine(a);
    a.form_instant("mine.row", "0");
    assert_eq!(sel(a, "mine.pick").as_deref(), Some("a|b|draft"));
    act(a, "mine.open");
    assert_eq!(error(a), None);
    act(a, "mine.close");
    a.form_instant("mine.row", "0");
    delete(a);
    assert_eq!(error(a), None);
    assert!(library(a).parts.is_empty());
    let file = json!({"format":"bikecraft.parts-bundle","format_version":1,"purpose":"backup","parts":[draft]});
    import(&mut h, serde_json::to_vec(&file).unwrap());
    let a = h.state_mut().as_mut().unwrap();
    assert_eq!(table(a, "mine.importRows")[0][1], t("mine.import.new"));
    act(a, "mine.import_apply");
    assert_eq!(error(a), None);
    let id = bikecraft_core::parts::part_id(&only(a, "draft")).unwrap().to_owned();
    assert!(!id.contains('|') && !id.is_empty(), "{id}");
}

/// Review finding 6: Apply mounts the revision the preview showed; a newer
/// one saved meanwhile needs its own preview.
#[test]
fn apply_mounts_only_the_revision_previewed() {
    let mut a = app();
    let fork = fixture("fork-measured.bcpart.json");
    let id = bikecraft_core::parts::part_id(&fork).unwrap().to_owned();
    a.store.set(KEY, &stored(std::slice::from_ref(&fork))).unwrap();
    open_mine(&mut a);
    choose(&mut a, "mine.pick", &format!("{id}|ready"));
    act(&mut a, "mine.use");
    assert!(a.form().unwrap().field("mine.apply").is_some());
    let offset = |a: &BikeCraftApp| bikecraft_egui::engine::geometry(&a.doc().document)["fork_offset"].clone();
    let before = offset(&a);
    // Another window saves revision 4 with another offset.
    let mut newer = fork.clone();
    newer["revision"] = json!(4);
    newer["record"]["dimensions_mm"]["offset"] = json!(52);
    a.store.set(KEY, &stored(&[newer])).unwrap();
    act(&mut a, "mine.apply");
    assert_eq!(error(&a), Some(t("mine.reviewAgain")));
    assert_eq!(offset(&a), before, "nothing unseen is mounted");
    act(&mut a, "mine.close");
    choose(&mut a, "mine.pick", &format!("{id}|ready"));
    act(&mut a, "mine.use");
    act(&mut a, "mine.apply");
    assert_eq!(error(&a), None);
    assert_eq!(offset(&a).as_f64(), Some(52.0));
}

/// Review finding 8: a measured tube starts butted; one wall reading stays at
/// its end until the wall is said to be plain.
#[test]
fn one_wall_reading_stays_at_its_end_until_the_wall_is_plain() {
    let mut a = app();
    start(&mut a, "tube", "measured");
    assert_eq!(field(&a, "mine.profile").value, "butted");
    assert!(a.form().unwrap().field("rec.wall").is_none());
    typ(&mut a, "rec.thickness.0", "0,8");
    act(&mut a, "mine.save");
    assert_eq!(only(&a, "draft")["record"]["thickness"], json!([0.8, null, null]));
    choose(&mut a, "mine.profile", "plain");
    assert_eq!(field(&a, "rec.wall").value, "0.8");
    act(&mut a, "mine.save");
    assert_eq!(only(&a, "draft")["record"]["thickness"], json!([0.8, 0.8, 0.8]), "after the explicit choice");
}

/// Review finding 10: an imported tube draft with no walls turns butted
/// without stopping the app.
#[test]
fn a_draft_without_walls_turns_butted() {
    let mut a = app();
    let mut part = fixture("tube-datasheet.bcpart.json");
    part["status"] = json!("draft");
    part["record"].as_object_mut().unwrap().remove("thickness");
    part["record"]["length"] = json!(600);
    part["record"]["lengths"] = json!([0, 0, 600, 0, 0]);
    let id = bikecraft_core::parts::part_id(&part).unwrap().to_owned();
    a.store.set(KEY, &stored(std::slice::from_ref(&part))).unwrap();
    open_mine(&mut a);
    choose(&mut a, "mine.pick", &format!("{id}|draft"));
    act(&mut a, "mine.open");
    choose(&mut a, "mine.profile", "butted");
    assert_eq!(error(&a), None);
    assert!(a.form().unwrap().field("rec.thickness.1").is_some());
    act(&mut a, "mine.save");
    assert_eq!(only(&a, "draft")["record"]["thickness"], json!([null, null, null]));
}

/// Review findings 9 and 12: a reopened copy chooses no source for new values,
/// and the next part starts with its own profile and a slot it fits.
#[test]
fn a_reopened_part_starts_clean() {
    let mut a = app();
    let tube = a.engine.tubes()[0].clone();
    open_mine(&mut a);
    choose(&mut a, "mine.route", "copy");
    choose(&mut a, "mine.copy", &tube.code);
    act(&mut a, "mine.start");
    act(&mut a, "mine.save");
    act(&mut a, "mine.close");
    let id = bikecraft_core::parts::part_id(&only(&a, "draft")).unwrap().to_owned();
    choose(&mut a, "mine.pick", &format!("{id}|draft"));
    act(&mut a, "mine.open");
    assert_eq!(sel(&a, "mine.source"), None, "the maker's document is not the source of new values");
    typ(&mut a, "rec.od", "36");
    act(&mut a, "mine.save");
    assert_eq!(only(&a, "draft")["record"]["field_sources"]["od"], json!(["source-needed"]));
    // The down tube and the plain profile chosen here do not follow.
    choose(&mut a, "mine.slot", "down_tube");
    choose(&mut a, "mine.profile", "plain");
    act(&mut a, "mine.discard");
    let fork = fixture("fork-measured.bcpart.json");
    let mut lib = library(&a);
    lib.parts.push(fork.clone());
    a.store.set(KEY, &lib.text()).unwrap();
    choose(&mut a, "mine.pick", &format!("{}|ready", bikecraft_core::parts::part_id(&fork).unwrap()));
    act(&mut a, "mine.use");
    assert_eq!(field(&a, "mine.slot").value, "fork");
    assert!(a.form().unwrap().field("mine.apply").is_some(), "{:?}", texts(&a));
    act(&mut a, "mine.close");
    let asym = fixture("tube-measured-asymmetric.bcpart.json");
    let mut lib = library(&a);
    lib.parts.push(asym.clone());
    a.store.set(KEY, &lib.text()).unwrap();
    choose(&mut a, "mine.pick", &format!("{}|ready", bikecraft_core::parts::part_id(&asym).unwrap()));
    act(&mut a, "mine.open");
    assert_eq!(field(&a, "mine.profile").value, "butted");
    assert_eq!(field(&a, "mine.slot").value, "down_tube", "the chosen tube slot stays for tubes");
}

/// Review finding 11: a failed Mark ready is retried as Mark ready, and its
/// file is a draft.
#[test]
fn retry_repeats_mark_ready() {
    struct Refusing(Memory);
    impl Store for Refusing {
        fn get(&self, key: &str) -> Result<Option<String>, StoreError> {
            self.0.get(key)
        }
        fn set(&mut self, _: &str, _: &str) -> Result<(), StoreError> {
            Err(StoreError::Full)
        }
    }
    let mut a = app();
    let fork = fixture("fork-measured.bcpart.json");
    let id = bikecraft_core::parts::part_id(&fork).unwrap().to_owned();
    let records = Memory([(KEY.to_owned(), stored(std::slice::from_ref(&fork)))].into());
    a.store = Box::new(Refusing(records.clone()));
    open_mine(&mut a);
    choose(&mut a, "mine.pick", &format!("{id}|ready"));
    act(&mut a, "mine.open");
    typ(&mut a, "rec.dimensions_mm.offset", "46");
    act(&mut a, "mine.ready");
    assert_eq!(error(&a), Some(t("mine.notSaved")));
    let (_, bytes) = my_parts::draft_file(&a).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap()["status"], "draft");
    a.store = Box::new(records);
    act(&mut a, "mine.retry");
    assert_eq!(error(&a), None);
    let ready = only(&a, "ready");
    assert_eq!((ready["revision"].clone(), ready["record"]["dimensions_mm"]["offset"].clone()), (json!(4), json!(46.0)));
    assert!(library(&a).parts.iter().all(|p| p["status"] == "ready"), "no draft left behind");
}

/// Review finding 13: a converted span shows the number it now holds; the
/// card prints every value in its mm column as a number.
#[test]
fn a_converted_span_and_the_card_show_millimetres() {
    let mut a = app();
    start(&mut a, "fork", "measured");
    choose(&mut a, "mine.datum", "axial");
    typ(&mut a, "rec.dimensions_mm.axle_to_crown", "395 mm");
    typ(&mut a, "rec.dimensions_mm.offset", "45");
    typ(&mut a, "rec.dimensions_mm.steerer_upper", "1 1/8 in");
    act(&mut a, "mine.save");
    assert_eq!(field(&a, "rec.dimensions_mm.axle_to_crown").value, "395 mm", "the reading as written");
    let form = a.form().unwrap();
    assert_eq!(form.diagram, Some("own_fork_axial"));
    for (letter, path) in [('D', "hub_spacing"), ('E', "axle_diameter"), ('F', "crown_race_seat"), ('G', "uncut_steerer")] {
        assert_eq!(form.field(&format!("rec.dimensions_mm.{path}")).unwrap().letter, Some(letter));
    }
    assert_eq!(form.field("mine.direct").unwrap().letter, Some('H'));
    act(&mut a, "mine.convert");
    let span = field(&a, "rec.dimensions_mm.axle_to_crown").value;
    assert!(span.starts_with("397.5"), "{span}");
    act(&mut a, "mine.save");
    let (_, svg) = my_parts::card(Lang::En, "fork", Some(&only(&a, "draft")));
    assert!(svg.contains(">28.575<") && !svg.contains("1 1/8 in"), "the mm column holds mm");
    assert!(svg.contains(">397.5"), "the converted span");
}

/// Review finding 14: Add saves the revision the project names, even when an
/// earlier revision with the same values holds the pinned copy.
#[test]
fn add_saves_the_revision_the_project_names() {
    let mut a = app();
    let part = fixture("tube-datasheet.bcpart.json");
    let id = bikecraft_core::parts::part_id(&part).unwrap().to_owned();
    a.store.set(KEY, &stored(std::slice::from_ref(&part))).unwrap();
    a.open_command("tube_catalog");
    typ(&mut a, "top_tube", &format!("mine:{id}"));
    assert!(a.apply_panel());
    let mut noted = part.clone();
    noted["revision"] = json!(2);
    noted["private_notes"] = json!("Second batch, same values");
    a.store.set(KEY, &stored(&[noted])).unwrap();
    a.close_panel();
    a.open_command("tube_catalog");
    act(&mut a, &format!("mine.update.top_tube|{id}"));
    act(&mut a, "mine.apply");
    assert_eq!(error(&a), None);
    assert_eq!(a.doc().document["geometry"]["top_tube"]["revision"], json!(2));
    a.store = Box::new(Memory::default());
    a.close_panel();
    a.open_command("tube_catalog");
    let key = a.form().unwrap().fields.iter().find(|f| f.key.starts_with("mine.addcopy.")).unwrap().key.clone();
    act(&mut a, &key);
    assert_eq!(only(&a, "ready")["revision"], json!(2));
}

/// Review findings 4 and 15: import checks the library again before it writes,
/// refuses a part twice in one file and names a draft that has no id.
#[test]
fn import_checks_the_library_again_and_the_file_itself() {
    let mut h = harness();
    let tube = fixture("tube-datasheet.bcpart.json");
    let mut changed = tube.clone();
    changed["record"]["label"] = json!("Other batch");
    let mut nameless = fixture("fork-measured.bcpart.json");
    nameless["status"] = json!("draft");
    nameless["record"]["id"] = json!("");
    let file = json!({"format":"bikecraft.parts-bundle","format_version":1,"purpose":"backup","parts":[tube, changed, nameless]});
    let a = h.state_mut().as_mut().unwrap();
    open_mine(a);
    import(&mut h, serde_json::to_vec(&file).unwrap());
    let a = h.state_mut().as_mut().unwrap();
    let rows = table(a, "mine.importRows");
    let states: Vec<&str> = rows.iter().map(|r| r[1].as_str()).collect();
    assert_eq!(states, [t("mine.import.new"), t("mine.import.invalid"), t("mine.import.new")], "{rows:?}");
    assert_eq!(rows[1][2], t("mine.twiceInFile"));
    // Another window saves the tube before Import: the row is asked again.
    let mut theirs = fixture("tube-datasheet.bcpart.json");
    theirs["record"]["label"] = json!("Saved meanwhile");
    a.store.set(KEY, &stored(&[theirs])).unwrap();
    act(a, "mine.import_apply");
    assert_eq!(error(a), Some(t("mine.importChanged")));
    assert_eq!(only(a, "ready")["record"]["label"], "Saved meanwhile", "nothing written");
    assert_eq!(table(a, "mine.importRows")[0][1], t("mine.import.conflict"));
    act(a, "mine.import_apply");
    assert_eq!(error(a), None);
    assert_eq!(only(a, "ready")["record"]["label"], "Saved meanwhile", "Keep mine");
    // The draft got an id: it can be opened and deleted.
    let draft = only(a, "draft");
    let id = bikecraft_core::parts::part_id(&draft).unwrap().to_owned();
    assert!(!id.is_empty());
    choose(a, "mine.pick", &format!("{id}|draft"));
    act(a, "mine.open");
    assert_eq!(error(a), None);
    act(a, "mine.close");
    choose(a, "mine.pick", &format!("{id}|draft"));
    delete(a);
    assert!(library(a).parts.iter().all(|p| p["status"] == "ready"));
}

/// Review finding 17: the reminder asks for a full backup and says what it
/// holds; a share copy does not count as one.
#[test]
fn the_reminder_asks_for_a_full_backup() {
    let mut a = app();
    let mut fork = fixture("fork-measured.bcpart.json");
    fork["private_notes"] = json!("Serial 12345");
    let library = my_parts::Library { parts: vec![fork], last_export: None, changes: 12 };
    a.store.set(KEY, &library.text()).unwrap();
    open_mine(&mut a);
    assert!(texts(&a).iter().any(|n| n.starts_with("12 changes")));
    assert_eq!(field(&a, "mine.backup_now").hint, Some(t("mine.backupHint")));
    assert!(a.form().unwrap().fields.iter().all(|f| f.key != "mine.export_private"), "no choice that carries over");
    act(&mut a, "mine.share");
    assert_eq!((my_parts::load(&a).unwrap().changes, my_parts::load(&a).unwrap().last_export.clone()), (12, None));
    act(&mut a, "mine.backup_now");
    assert_eq!(my_parts::load(&a).unwrap().changes, 0);
    assert!(a.form().unwrap().field("mine.backup_now").is_none());
}

/// Review finding 1: a store that forgets on reload says so; one that keeps
/// its records does not.
#[test]
fn a_session_only_store_says_so() {
    let mut a = app();
    open_mine(&mut a);
    assert!(texts(&a).contains(&t("mine.sessionOnly")), "Memory forgets on reload");
    let dir = std::env::temp_dir().join(format!("bikecraft-parts-{}", std::process::id()));
    a.store = Box::new(bikecraft_egui::store::Files(dir.clone()));
    a.reset_draft();
    assert!(!texts(&a).contains(&t("mine.sessionOnly")));
    let _ = fs::remove_dir_all(dir);
}

/// Review finding 5: a change starts from the stored library, not from the
/// copy kept for showing, and the file store holds other writers off.
#[test]
fn a_change_starts_from_the_stored_library() {
    #[derive(Clone, Default)]
    struct Unstamped(Shared);
    impl Store for Unstamped {
        fn get(&self, key: &str) -> Result<Option<String>, StoreError> {
            self.0.get(key)
        }
        fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
            self.0.set(key, value)
        }
        // The other tab's write has not been announced yet.
        fn stamp(&self, _: &str) -> Option<String> {
            Some("unchanged".into())
        }
    }
    let mut a = app();
    let store = Unstamped::default();
    let fork = fixture("fork-measured.bcpart.json");
    store.0.0.borrow_mut().set(KEY, &stored(std::slice::from_ref(&fork))).unwrap();
    a.store = Box::new(store.clone());
    open_mine(&mut a);
    assert_eq!(library(&a).parts.len(), 1);
    let tube = fixture("tube-datasheet.bcpart.json");
    store.0.0.borrow_mut().set(KEY, &stored(&[fork, tube])).unwrap();
    start(&mut a, "tube", "blank");
    typ(&mut a, "rec.maker", "Acme");
    act(&mut a, "mine.save");
    assert_eq!(error(&a), None);
    let saved: Value = serde_json::from_str(&store.0.get(KEY).unwrap().unwrap()).unwrap();
    assert_eq!(saved["parts"].as_array().unwrap().len(), 3, "the other tab's tube stays");
    // Files: a lock beside the record, and no shared temporary file left.
    let dir = std::env::temp_dir().join(format!("bikecraft-lock-{}", std::process::id()));
    let mut files = bikecraft_egui::store::Files(dir.clone());
    let held = files.hold(KEY).unwrap();
    let lock = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.extension().is_some_and(|e| e == "lock")).unwrap();
    let other = fs::OpenOptions::new().write(true).open(&lock).unwrap();
    assert!(other.try_lock().is_err(), "held");
    drop(held);
    assert!(other.try_lock().is_ok(), "released");
    files.set(KEY, "{}").unwrap();
    let names: Vec<String> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert!(names.iter().all(|n| !n.ends_with(".tmp")), "{names:?}");
    let _ = fs::remove_dir_all(dir);
}

/// Frames until the parked save has run. A lock just let go can still read as held for a
/// moment (a process forked meanwhile keeps its handle until it execs): a frame that finds
/// it so rightly leaves the save parked.
fn run_parked(a: &mut BikeCraftApp, ctx: &egui::Context) {
    use bikecraft_egui::forms::componenti::deferred;
    for _ in 0..200 {
        deferred::frame(a, ctx);
        if !deferred::parked(a) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the parked save never ran");
}

/// Review round 2, #5 and #25: a save waits while another program holds the
/// lock and runs once it is free; a lock that cannot be taken, or a library
/// that cannot be read, writes nothing and keeps the editor, Download draft
/// and Retry.
#[test]
fn a_save_waits_for_the_lock_and_never_writes_unheld() {
    use bikecraft_egui::forms::componenti::deferred;
    use bikecraft_egui::store::Files;
    let dir = std::env::temp_dir().join(format!("bikecraft-wait-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let mut a = app();
    a.store = Box::new(Files(dir.clone()));
    start(&mut a, "tube", "blank");
    typ(&mut a, "rec.maker", "Acme");
    let other = Files(dir.clone()).hold(KEY).unwrap();
    act(&mut a, "mine.save");
    assert_eq!(error(&a), None, "nothing to fix: the save waits");
    assert!(deferred::parked(&a));
    assert!(a.store.get(KEY).unwrap().is_none(), "nothing written while another program holds the lock");
    let ctx = egui::Context::default();
    deferred::frame(&mut a, &ctx);
    assert!(deferred::parked(&a), "still waiting");
    // The storage itself, not the app's copy of the library.
    let raw = || Files(dir.clone()).get(KEY).unwrap();
    assert_eq!(raw(), None, "the locked frame wrote nothing");
    drop(other);
    run_parked(&mut a, &ctx);
    assert_eq!(error(&a), None);
    assert!(raw().is_some_and(|text| text.contains("\"Acme\"")), "written once the lock was free");
    assert_eq!(only(&a, "draft")["record"]["maker"], "Acme");
    // A folder where the lock file goes: the lock cannot be taken.
    let lock = dir.join("bikecraft_parts_v1.lock");
    fs::remove_file(&lock).unwrap();
    fs::create_dir(&lock).unwrap();
    typ(&mut a, "rec.maker", "Acme Two");
    act(&mut a, "mine.save");
    assert_eq!(error(&a), Some(t("mine.unavailable")));
    assert_eq!(only(&a, "draft")["record"]["maker"], "Acme", "never written unheld");
    let form = a.form().unwrap();
    assert!(form.field("mine.download_draft").is_some() && form.field("mine.retry").is_some());
    fs::remove_dir(&lock).unwrap();
    act(&mut a, "mine.retry");
    assert_eq!(error(&a), None);
    assert_eq!(only(&a, "draft")["record"]["maker"], "Acme Two");
    // Closing with Apply while the lock is held: the window stays until the save has run.
    typ(&mut a, "rec.maker", "Acme Three");
    let other = Files(dir.clone()).hold(KEY).unwrap();
    a.dismiss_panel();
    a.answer_pending(Some(true));
    assert!(a.panel().is_some() && deferred::parked(&a), "the waiting save keeps its window");
    let before = raw();
    deferred::frame(&mut a, &ctx);
    assert_eq!(raw(), before, "the locked frame wrote nothing");
    drop(other);
    run_parked(&mut a, &ctx);
    assert!(raw().is_some_and(|text| text.contains("\"Acme Three\"")), "written once the lock was free");
    assert_eq!(only(&a, "draft")["record"]["maker"], "Acme Three");
    let _ = fs::remove_dir_all(&dir);
    // A library that cannot be read when the save reads it again.
    struct Unreadable;
    impl Store for Unreadable {
        fn get(&self, _: &str) -> Result<Option<String>, StoreError> {
            Err(StoreError::Unavailable)
        }
        fn set(&mut self, _: &str, _: &str) -> Result<(), StoreError> {
            Ok(())
        }
    }
    let mut b = app();
    start(&mut b, "fork", "blank");
    typ(&mut b, "rec.brand", "Acme fork");
    b.store = Box::new(Unreadable);
    act(&mut b, "mine.save");
    assert_eq!(error(&b), Some(t("mine.unavailable")));
    assert_eq!(field(&b, "rec.brand").value, "Acme fork", "the editor stays");
    let form = b.form().unwrap();
    assert!(form.field("mine.download_draft").is_some() && form.field("mine.retry").is_some());
    assert!(my_parts::draft_file(&b).is_some());
}

/// Review round 2, #27 and #28: text the plain profile no longer shows goes
/// with the values it replaces, and any other unseen unread text is named in
/// the summary; a converted axial span is not a transcription slip.
#[test]
fn hidden_unread_text_is_named_and_a_converted_span_is_not_a_slip() {
    let mut a = app();
    let tube = fixture("tube-measured-asymmetric.bcpart.json");
    let id = bikecraft_core::parts::part_id(&tube).unwrap().to_owned();
    a.store.set(KEY, &stored(std::slice::from_ref(&tube))).unwrap();
    open_mine(&mut a);
    choose(&mut a, "mine.pick", &format!("{id}|ready"));
    act(&mut a, "mine.open");
    typ(&mut a, "rec.thickness.1", "0,x");
    a.form_instant("rec.thickness.1", "0,x");
    assert!(field(&a, "rec.thickness.1").error.is_some());
    choose(&mut a, "mine.profile", "plain");
    assert_eq!(field(&a, "mine.summary").value, t("mine.noProblems"));
    act(&mut a, "mine.save");
    assert_eq!(error(&a), None);
    assert!(only(&a, "draft").get("draft_input").is_none(), "the centre wall's text went with the centre wall");
    // Unread text for a value the form does not show still counts, by name.
    let mut hidden = only(&a, "draft");
    hidden["draft_input"] = json!({"lengths.2": "abc"});
    a.store.set(KEY, &stored(&[tube, hidden])).unwrap();
    act(&mut a, "mine.close");
    choose(&mut a, "mine.pick", &format!("{id}|draft"));
    act(&mut a, "mine.open");
    assert_eq!(field(&a, "mine.summary").value, t("mine.oneProblem"));
    act(&mut a, "mine.ready");
    assert_eq!(error(&a), Some(t("mine.notReady")));
    assert!(field(&a, "mine.summary").error.unwrap().contains("abc"));
    // An axial reading converted to the span: the printed reading matches.
    let mut b = app();
    start(&mut b, "fork", "blank");
    choose(&mut b, "mine.datum", "axial");
    typ(&mut b, "rec.dimensions_mm.axle_to_crown", "395 mm");
    typ(&mut b, "rec.dimensions_mm.offset", "45");
    act(&mut b, "mine.save");
    act(&mut b, "mine.convert");
    act(&mut b, "mine.save");
    assert_eq!(only(&b, "draft")["record"]["printed"]["dimensions_mm.axle_to_crown"], json!("395 mm"));
    let hint = field(&b, "rec.dimensions_mm.axle_to_crown").hint.unwrap_or_default();
    assert!(!hint.contains(&t("mine.issue.printed_differs")), "{hint}");
}

/// Review finding 19: changing one tube's supplier keeps the other tube's
/// pick, and Apply sets both in one step, in either order.
#[test]
fn a_supplier_change_keeps_the_other_tubes_pick() {
    for mine_first in [true, false] {
        let mut a = app();
        let part = fixture("tube-datasheet.bcpart.json");
        let id = bikecraft_core::parts::part_id(&part).unwrap().to_owned();
        a.store.set(KEY, &stored(std::slice::from_ref(&part))).unwrap();
        let down = a.doc().document["geometry"]["down_tube"]["code"].as_str().unwrap().to_owned();
        // Long enough for the down tube.
        let length = |code: &str| bikecraft_core::parts::stock(None, code, a.engine.resources()).unwrap().length;
        let tubes = a.engine.tubes();
        let other = tubes
            .iter()
            .filter(|t| t.code != down && !t.supplier.is_empty())
            .max_by(|x, y| length(&x.code).total_cmp(&length(&y.code)))
            .unwrap()
            .clone();
        a.open_command("tube_catalog");
        for step in if mine_first { [0, 1] } else { [1, 0] } {
            if step == 0 {
                choose(&mut a, "top_tube.supplier", "mine");
                typ(&mut a, "top_tube", &format!("mine:{id}"));
            } else {
                choose(&mut a, "down_tube.supplier", &other.supplier);
                typ(&mut a, "down_tube", &other.code);
            }
        }
        let steps = a.doc().history.steps().len();
        assert!(a.apply_panel(), "{:?}", error(&a));
        assert_eq!(a.doc().history.steps().len(), steps + 1, "one step");
        let geometry = &a.doc().document["geometry"];
        assert!(geometry["top_tube"]["code"].as_str().unwrap().starts_with(&format!("user:{id}@")), "mine first: {mine_first}");
        assert_eq!(geometry["down_tube"]["code"], json!(other.code), "mine first: {mine_first}");
    }
}

/// Review finding 20: texts or fields that arrive while a pick is open keep it.
#[test]
fn late_texts_and_fields_keep_what_is_typed() {
    let mut h = harness();
    let a = h.state_mut().as_mut().unwrap();
    let part = fixture("tube-datasheet.bcpart.json");
    let id = bikecraft_core::parts::part_id(&part).unwrap().to_owned();
    a.store.set(KEY, &stored(std::slice::from_ref(&part))).unwrap();
    a.open_command("tube_catalog");
    typ(a, "top_tube", &format!("mine:{id}"));
    assert!(a.apply_panel());
    let down = a.doc().document["geometry"]["down_tube"]["code"].as_str().unwrap().to_owned();
    let other = a.engine.tubes().iter().find(|t| t.code != down).unwrap().code.clone();
    a.open_command("tube_catalog");
    h.step();
    let a = h.state_mut().as_mut().unwrap();
    typ(a, "down_tube", &other);
    // A text table arrives (as a fetched language or My parts' texts do).
    let _ = bikecraft_egui::i18n::install_parts(Lang::Pt, "{}");
    h.step();
    let a = h.state_mut().as_mut().unwrap();
    assert_eq!(field_draft(a, "down_tube"), other, "after the texts");
    // A newer revision appears: Update and Keep join the form.
    let mut newer = part.clone();
    newer["revision"] = json!(2);
    newer["record"]["label"] = json!("Second batch");
    a.store.set(KEY, &stored(&[newer])).unwrap();
    h.step();
    let a = h.state_mut().as_mut().unwrap();
    assert!(a.form().unwrap().field(&format!("mine.update.top_tube|{id}")).is_some());
    assert_eq!(field_draft(a, "down_tube"), other, "after the new fields");
}

/// Texts that arrive while the panel shows why it refused a file keep that
/// message; one that only said to wait for them goes, also when it was set in
/// the fallback language (Italian or English) before the panel's own came.
#[test]
fn late_texts_keep_the_panel_error() {
    let mut h = harness();
    open_mine(h.state_mut().as_mut().unwrap());
    import(&mut h, b"{\"format\":\"something\"}".to_vec());
    assert_eq!(error(h.state().as_ref().unwrap()), Some(t("mine.notParts")));
    let _ = bikecraft_egui::i18n::install_parts(Lang::Pt, "{}");
    h.step();
    assert_eq!(error(h.state().as_ref().unwrap()), Some(t("mine.notParts")), "after the texts");
    for key in ["parts.loading", "plan.loading", "diagram.loading", "diagram.failed"] {
        for lang in Lang::ALL {
            h.state_mut().as_mut().unwrap().panel_mut().unwrap().error = Some(lang.t(key).to_owned());
            let _ = bikecraft_egui::i18n::install_parts(Lang::Pt, "{}");
            h.step();
            assert_eq!(error(h.state().as_ref().unwrap()), None, "{key} set in {}", lang.code());
        }
    }
}

/// The text in the open panel for a field (what is typed or picked).
fn field_draft(a: &BikeCraftApp, key: &str) -> String {
    let i = a.form().unwrap().fields.iter().position(|f| f.key == key).unwrap();
    a.panel().unwrap().draft[i].clone()
}

/// Review finding 7: Update of a pinned fork shows the suspension it takes
/// away before anything changes; Apply then takes it away in one step.
#[test]
fn update_shows_the_suspension_it_removes_first() {
    let mut a = app();
    let fork = fixture("fork-measured.bcpart.json");
    let id = bikecraft_core::parts::part_id(&fork).unwrap().to_owned();
    a.store.set(KEY, &stored(std::slice::from_ref(&fork))).unwrap();
    open_mine(&mut a);
    choose(&mut a, "mine.pick", &format!("{id}|ready"));
    act(&mut a, "mine.use");
    act(&mut a, "mine.apply");
    assert_eq!(error(&a), None);
    let mut document = a.doc().document.clone();
    document["front_end"]["suspension"] = json!({"travel_mm": 63, "compression_mm": 15});
    assert!(a.load(document, None, "opened", true));
    let mut newer = fork.clone();
    newer["revision"] = json!(4);
    newer["record"]["dimensions_mm"]["offset"] = json!(47);
    a.store.set(KEY, &stored(&[newer])).unwrap();
    a.close_panel();
    a.open_command("fork");
    act(&mut a, &format!("mine.update.fork|{id}"));
    assert_eq!(error(&a), None);
    assert!(a.doc().document["front_end"]["suspension"].is_object(), "nothing changes before Apply");
    let removed = Lang::En.f("mine.suspensionRemoved", &[("travel", "63 mm"), ("compression", "15 mm")]);
    assert!(texts(&a).contains(&removed), "{:?}", texts(&a));
    let steps = a.doc().history.steps().len();
    act(&mut a, "mine.apply");
    assert_eq!(error(&a), None);
    assert_eq!(a.doc().history.steps().len(), steps + 1);
    assert!(!a.doc().document["front_end"]["suspension"].is_object());
}

/// Review round 2, #23: Update over an offset typed in the Fork card asks
/// first. Cancel keeps the typed value; Apply puts it in the project, then
/// the update preview opens. Keep leaves the typed value alone too.
#[test]
fn update_over_a_typed_offset_asks_and_keeps_it() {
    let mut a = app();
    let fork = fixture("fork-measured.bcpart.json");
    let id = bikecraft_core::parts::part_id(&fork).unwrap().to_owned();
    a.store.set(KEY, &stored(std::slice::from_ref(&fork))).unwrap();
    open_mine(&mut a);
    choose(&mut a, "mine.pick", &format!("{id}|ready"));
    act(&mut a, "mine.use");
    act(&mut a, "mine.apply");
    let mut newer = fork.clone();
    newer["revision"] = json!(4);
    newer["record"]["dimensions_mm"]["offset"] = json!(47);
    a.store.set(KEY, &stored(&[newer])).unwrap();
    a.close_panel();
    a.open_command("fork");
    let typed = |a: &BikeCraftApp| {
        let i = a.form().unwrap().fields.iter().position(|f| f.key == "fork_offset").unwrap();
        a.panel().unwrap().draft[i].clone()
    };
    typ(&mut a, "fork_offset", "51");
    let update = format!("mine.update.fork|{id}");
    act(&mut a, &update);
    assert_eq!((error(&a), a.pending_cmd), (None, Some("from_catalog")), "the typed offset asks first");
    assert_eq!(typed(&a), "51", "nothing is dropped while the question is open");
    a.answer_pending(None);
    assert_eq!((a.panel().unwrap().cmd, typed(&a).as_str()), ("fork", "51"), "Cancel keeps it");
    act(&mut a, "mine.keep.fork|4");
    assert_eq!(typed(&a), "51", "Keep keeps it too");
    a.panel_mut().unwrap().sel.remove("mine.keep.fork");
    a.reset_draft();
    typ(&mut a, "fork_offset", "51");
    act(&mut a, &update);
    a.answer_pending(Some(true));
    assert_eq!(error(&a), None);
    let offset = bikecraft_egui::engine::geometry(&a.doc().document)["fork_offset"].as_f64().unwrap();
    assert!((offset - 51.0).abs() < 1e-9, "Apply put 51 in the project: {offset}");
    assert_eq!(a.panel().unwrap().cmd, "from_catalog");
    assert!(a.form().unwrap().field("mine.apply").is_some(), "then the update preview opens");
    assert_eq!(a.pending_action, None);
}

/// #311 UX check: a new part opens without red; Mark ready marks what is
/// missing in the user's language, beside its value, and the counts agree.
#[test]
fn a_new_part_is_quiet_until_mark_ready_and_speaks_the_language() {
    let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::It, ..Settings::default() }, false);
    a.store = Box::new(Memory::default());
    assert!(a.load(example("albarda-m"), None, "opened", true));
    open_mine(&mut a);
    choose(&mut a, "mine.new_kind", "tube");
    choose(&mut a, "mine.route", "measured");
    act(&mut a, "mine.start");
    let form = a.form().unwrap();
    assert!(form.read_only && form.bench, "My parts closes and has bench-size buttons");
    assert!(form.fields.iter().all(|f| f.error.is_none()), "{:?}", texts(&a));
    act(&mut a, "mine.ready");
    assert_eq!(error(&a), Some(Lang::It.t("mine.notReady").to_owned()));
    let form = a.form().unwrap();
    let marked: Vec<&String> = form.fields.iter().filter_map(|f| f.error.as_ref()).collect();
    assert!(marked.len() > 3, "{marked:?}");
    for text in &marked {
        assert!(!text.contains("unknown") && !text.contains("missing"), "English left in: {text}");
    }
    let summary = Lang::It.f("mine.problems", &[("count", &marked.len().to_string())]);
    assert_eq!(field(&a, "mine.summary").value, summary, "the summary counts the marked values");
    assert_eq!(form.fields[a.panel().unwrap().focus.unwrap()].error, Some(marked[0].clone()), "the first problem comes into view");
    // A value read when the typing ends: its conversion shows at once.
    typ(&mut a, "rec.od", "1 1/8 in");
    a.form_instant("rec.od", "1 1/8 in");
    assert!(field(&a, "rec.od").hint.unwrap().contains("= 28.575 mm"), "{:?}", field(&a, "rec.od").hint);
    // Zones that do not add up say by how much; an odd length says so beside it.
    typ(&mut a, "rec.length", "0,9");
    a.form_instant("rec.length", "0,9");
    assert!(field(&a, "rec.length").hint.unwrap().contains(Lang::It.t("mine.issue.unusual_value")));
    for (key, text) in [("rec.length", "600"), ("rec.lengths.0", "100"), ("rec.lengths.1", "50"), ("rec.lengths.2", "300")] {
        typ(&mut a, key, text);
        a.form_instant(key, text);
    }
    typ(&mut a, "rec.lengths.3", "50");
    a.form_instant("rec.lengths.3", "50");
    typ(&mut a, "rec.lengths.4", "98");
    a.form_instant("rec.lengths.4", "98");
    let gap = Lang::It.f("mine.unaccounted", &[("sum", "598"), ("length", "600"), ("gap", "2")]);
    assert_eq!(field(&a, "rec.lengths.2").error, Some(gap));
}

/// #311 UX check: one problem is said in the singular.
#[test]
fn one_problem_is_one() {
    let mut a = app();
    start(&mut a, "fork", "measured");
    for (key, text) in [
        ("src.title", "Calipers"),
        ("src.instrument", "Digital calipers"),
        ("src.method", "Three readings"),
        ("rec.brand", "Acme"),
        ("rec.name", "Rigid"),
        ("rec.dimensions_mm.axle_to_crown", "395"),
        ("rec.dimensions_mm.offset", "45"),
    ] {
        typ(&mut a, key, text);
    }
    act(&mut a, "mine.save");
    assert_eq!(error(&a), None, "{:?}", texts(&a));
    assert_eq!(field(&a, "mine.summary").value, t("mine.oneProblem"), "{:?}", texts(&a));
}

/// #311 UX check: a row of the list picks its part; Delete names it and asks
/// once more; the fork slot reads as a fork and Review and use shows its preview.
#[test]
fn a_row_picks_delete_asks_and_the_fork_preview_comes_into_view() {
    let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::It, ..Settings::default() }, false);
    a.store = Box::new(Memory::default());
    assert!(a.load(example("albarda-m"), None, "opened", true));
    let fork = fixture("fork-measured.bcpart.json");
    let id = bikecraft_core::parts::part_id(&fork).unwrap().to_owned();
    a.store.set(KEY, &stored(std::slice::from_ref(&fork))).unwrap();
    open_mine(&mut a);
    a.form_instant("mine.row", "0");
    assert_eq!(sel(&a, "mine.pick"), Some(format!("{id}|ready")));
    assert_eq!(field(&a, "mine.row").value, "0", "the picked row is highlighted");
    let name = my_parts::name(&fork);
    assert_eq!(field(&a, "mine.delete").label, Lang::It.f("mine.deleteNamed", &[("name", &name)]));
    act(&mut a, "mine.delete");
    assert_eq!(library(&a).parts.len(), 1, "nothing goes before the second click");
    a.form_instant("mine.row", "0");
    assert!(a.form().unwrap().field("mine.delete_yes").is_none(), "a row click drops the pending question");
    act(&mut a, "mine.delete");
    act(&mut a, "mine.delete_no");
    assert!(a.form().unwrap().field("mine.delete_yes").is_none());
    act(&mut a, "mine.use");
    assert_eq!(error(&a), None);
    let Kind::Choice(options) = field(&a, "mine.slot").kind else { panic!("slot is a choice") };
    assert_eq!(options, [("fork".to_owned(), "Forcella".to_owned())]);
    let form = a.form().unwrap();
    let at = form.fields.iter().position(|f| f.key == "mine.changes").unwrap();
    assert_eq!(a.panel().unwrap().focus, Some(at), "the preview comes into view");
    assert_eq!(field(&a, "mine.apply").label, Lang::It.f("mine.applyTo", &[("slot", "Forcella")]));
}

/// #311 UX check: in the window, Tab starts in the content (not on the move
/// bar, the resize grips or ×), each field it reaches comes into view, and a
/// value typed there is read when Tab leaves it.
#[test]
fn tab_walks_the_editor_in_view_and_reads_each_value_on_leaving() {
    let mut h = harness();
    start(h.state_mut().as_mut().unwrap(), "tube", "measured");
    for _ in 0..3 {
        h.step();
    }
    let window = h.state().as_ref().unwrap().probe.window.expect("the Parts window is drawn");
    let body = egui::Rect::from_min_max(egui::pos2(window.left(), window.top() + 40.0), egui::pos2(window.right(), window.bottom() - 44.0));
    let mut typed = false;
    let mut after = 0;
    for step in 0..40 {
        if typed {
            after += 1;
            if after > 3 {
                break;
            }
        }
        h.key_press(egui::Key::Tab);
        // The scroll is animated: let it finish.
        for _ in 0..20 {
            h.step();
        }
        let focused = h.ctx.memory(|m| m.focused()).expect("Tab keeps the focus in the window");
        let rect = h.ctx.read_response(focused).expect("a drawn control").rect;
        assert!(body.expand(0.5).contains_rect(rect), "step {step}: {rect:?} outside {body:?}");
        // The outside diameter, typed and left with Tab: its conversion shows.
        if focused == egui::Id::NULL.with(("form-field", "rec.od")) && !typed {
            typ(h.state_mut().as_mut().unwrap(), "rec.od", "1 1/8 in");
            typed = true;
        }
    }
    assert!(typed, "Tab reached the outside diameter");
    assert!(field(h.state().as_ref().unwrap(), "rec.od").hint.unwrap().contains("= 28.575 mm"));
}

fn id(part: &Value) -> String {
    bikecraft_core::parts::part_id(part).unwrap().to_owned()
}

/// Review round 3, #29: a change that waits for the lock runs as it was
/// clicked. The panel takes no input meanwhile, so another pick, question or
/// typed text cannot change what it deletes or saves.
#[test]
fn a_waiting_change_runs_as_it_was_clicked() {
    use bikecraft_egui::forms::componenti::deferred;
    use bikecraft_egui::store::Files;
    let dir = std::env::temp_dir().join(format!("bikecraft-frozen-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let (fork, tube) = (fixture("fork-measured.bcpart.json"), fixture("tube-datasheet.bcpart.json"));
    let mut a = app();
    a.store = Box::new(Files(dir.clone()));
    a.store.set(KEY, &stored(&[fork.clone(), tube.clone()])).unwrap();
    let ctx = egui::Context::default();
    open_mine(&mut a);
    choose(&mut a, "mine.pick", &format!("{}|ready", id(&fork)));
    act(&mut a, "mine.delete");
    let other = Files(dir.clone()).hold(KEY).unwrap();
    act(&mut a, "mine.delete_yes");
    assert!(deferred::parked(&a));
    let form = a.form().unwrap();
    assert!(form.fields.iter().all(|f| !f.enabled), "nothing takes input while it waits");
    assert_eq!(form.notes[0], t("parts.waitLock"));
    // The tube's question, asked as a click would: nothing changes.
    choose(&mut a, "mine.pick", &format!("{}|ready", id(&tube)));
    a.form_action("mine.delete");
    assert_eq!(sel(&a, "mine.pick"), Some(format!("{}|ready", id(&fork))));
    drop(other);
    deferred::frame(&mut a, &ctx);
    assert_eq!(error(&a), None);
    let left: Vec<String> = library(&a).parts.iter().map(id).collect();
    assert_eq!(left, [id(&tube)], "the fork confirmed goes, the tube stays");
    // A save runs with the values of its click, not with text typed later.
    start(&mut a, "tube", "blank");
    typ(&mut a, "rec.maker", "Acme");
    let other = Files(dir.clone()).hold(KEY).unwrap();
    act(&mut a, "mine.save");
    assert!(deferred::parked(&a));
    typ(&mut a, "rec.maker", "Typed later");
    drop(other);
    deferred::frame(&mut a, &ctx);
    assert_eq!(only(&a, "draft")["record"]["maker"], "Acme");
    let _ = fs::remove_dir_all(&dir);
}

/// Review round 3, #30: closing, or Apply on the way to another panel, while a
/// change waits for the lock: the window stays until the change has run, then
/// goes where the user asked. A failure keeps it with its error; Stop waiting
/// drops the change and the destination.
#[test]
fn a_waiting_change_keeps_where_the_user_was_going() {
    use bikecraft_egui::forms::componenti::deferred;
    use bikecraft_egui::store::Files;
    let dir = std::env::temp_dir().join(format!("bikecraft-going-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let mut draft = fixture("fork-measured.bcpart.json");
    draft["status"] = json!("draft");
    let mut a = app();
    a.store = Box::new(Files(dir.clone()));
    a.store.set(KEY, &stored(std::slice::from_ref(&draft))).unwrap();
    let ctx = egui::Context::default();
    let hold = || Files(dir.clone()).hold(KEY).unwrap();
    let reopen = |a: &mut BikeCraftApp, status: &str| {
        open_mine(a);
        choose(a, "mine.pick", &format!("{}|{status}", id(&draft)));
        act(a, "mine.open");
    };
    // Mark ready, then close: the part becomes ready, then the window closes.
    reopen(&mut a, "draft");
    let other = hold();
    act(&mut a, "mine.ready");
    a.dismiss_panel();
    a.request_close(0);
    assert!(a.panel().is_some() && deferred::parked(&a), "the window, and its tab, wait for the change");
    assert_eq!((a.docs.len(), a.pending_cmd), (1, Some("dismiss")));
    drop(other);
    deferred::frame(&mut a, &ctx);
    assert_eq!(only(&a, "ready")["revision"], json!(4));
    assert!(a.panel().is_none(), "then it closes");
    // A change, then Fork with Apply: the draft is saved, then Fork opens.
    reopen(&mut a, "ready");
    typ(&mut a, "rec.dimensions_mm.offset", "47");
    a.open_command("fork");
    let other = hold();
    a.answer_pending(Some(true));
    assert_eq!((a.panel().map(|p| p.cmd), a.pending_cmd), (Some("from_catalog"), Some("fork")), "Fork waits for the save");
    drop(other);
    deferred::frame(&mut a, &ctx);
    assert_eq!(only(&a, "draft")["record"]["dimensions_mm"]["offset"], json!(47.0));
    assert_eq!(a.panel().map(|p| p.cmd), Some("fork"));
    // A failure keeps the window and suspends the destination for repair.
    reopen(&mut a, "draft");
    typ(&mut a, "rec.dimensions_mm.offset", "abc");
    let other = hold();
    act(&mut a, "mine.ready");
    a.dismiss_panel();
    drop(other);
    deferred::frame(&mut a, &ctx);
    assert_eq!((error(&a), a.pending_cmd), (Some(t("mine.notReady")), Some("dismiss")));
    a.answer_pending(None);
    assert!(a.panel().is_some());
    // Stop waiting: the save never runs, the panel takes input again, and
    // nothing closes it afterwards.
    typ(&mut a, "rec.dimensions_mm.offset", "48");
    let other = hold();
    act(&mut a, "mine.save");
    a.dismiss_panel();
    deferred::stop(&mut a);
    assert!(!deferred::parked(&a) && a.pending_cmd.is_none());
    assert!(field(&a, "mine.save").enabled);
    drop(other);
    deferred::frame(&mut a, &ctx);
    assert_eq!(only(&a, "draft")["record"]["dimensions_mm"]["offset"], json!(47.0), "the stopped save never ran");
    // Closing the tab or clicking a tube on the drawing asks first about the
    // unsaved work.
    a.request_close(0);
    assert_eq!((a.docs.len(), a.pending_cmd), (1, Some("dismiss")));
    a.pending_cmd = None;
    a.open_tube("down_tube");
    assert_eq!((a.panel().map(|p| p.cmd), a.pending_cmd), (Some("from_catalog"), Some("tube_inspector")));
    let _ = fs::remove_dir_all(&dir);
}

/// Review round 3, #31: a draft imported at the largest revision number cannot
/// go one up: the save says so, writes nothing and keeps the work.
#[test]
fn the_largest_revision_refuses_to_save_and_keeps_the_work() {
    let mut draft = fixture("fork-measured.bcpart.json");
    draft["status"] = json!("draft");
    draft["revision"] = json!(u64::MAX);
    let mut a = app();
    a.store.set(KEY, &stored(std::slice::from_ref(&draft))).unwrap();
    open_mine(&mut a);
    choose(&mut a, "mine.pick", &format!("{}|draft", id(&draft)));
    act(&mut a, "mine.open");
    typ(&mut a, "rec.dimensions_mm.offset", "47");
    act(&mut a, "mine.save");
    assert_eq!(error(&a), Some(t("mine.revisionMax")));
    assert!(field(&a, "rec.dimensions_mm.offset").value.starts_with("47"));
    assert_eq!(only(&a, "draft")["revision"], json!(u64::MAX), "nothing written");
}

/// UX recheck of round 2, point 1: Esc on the pending-changes question is its
/// Cancel: the panel and its typed value stay.
#[test]
fn esc_on_the_pending_question_keeps_the_typed_value() {
    let mut h = harness();
    let a = h.state_mut().as_mut().unwrap();
    a.open_command("fork");
    typ(a, "fork_offset", "48");
    a.open_command("from_catalog");
    assert_eq!(a.pending_cmd, Some("from_catalog"));
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    let a = h.state_mut().as_mut().unwrap();
    assert_eq!((a.pending_cmd, a.panel().map(|p| p.cmd)), (None, Some("fork")));
    let i = a.form().unwrap().fields.iter().position(|f| f.key == "fork_offset").unwrap();
    assert_eq!(a.panel().unwrap().draft[i], "48", "the typed value stays");
}

/// Review round 4, #33: while a change waits for the lock its tab stays in
/// view: switching to or closing another tab waits, and the destination asked
/// meanwhile is kept.
#[test]
fn a_waiting_change_keeps_its_tab() {
    use bikecraft_egui::forms::componenti::deferred;
    use bikecraft_egui::store::Files;
    let dir = std::env::temp_dir().join(format!("bikecraft-tab-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let mut a = app();
    a.store = Box::new(Files(dir.clone()));
    assert!(a.load(example("albarda-m"), None, "opened", true));
    a.switch_to(0);
    start(&mut a, "tube", "blank");
    typ(&mut a, "rec.maker", "Acme");
    let other = Files(dir.clone()).hold(KEY).unwrap();
    act(&mut a, "mine.save");
    a.dismiss_panel();
    a.switch_to(1);
    a.request_close(1);
    assert_eq!((a.active, a.docs.len(), a.pending_cmd), (0, 2, Some("dismiss")));
    drop(other);
    deferred::frame(&mut a, &egui::Context::default());
    assert_eq!(only(&a, "draft")["record"]["maker"], "Acme");
    assert!(a.panel().is_none(), "then it closes");
    a.switch_to(1);
    assert_eq!(a.active, 1);
    let _ = fs::remove_dir_all(&dir);
}

/// Review round 4, #34: a load that failed while Add your own waited for it
/// keeps Try again on; the start still waits (the web smoke runs it).
#[test]
fn a_failed_load_keeps_try_again_while_the_start_waits() {
    use bikecraft_egui::forms::{Ctx, Field, Form, componenti::deferred};
    let a = app();
    let sel = [("parts.pending".to_owned(), "mine.start".to_owned())].into();
    let c = Ctx { lang: Lang::En, units: a.settings.units, app: &a, sel: &sel };
    let mut form = Form::default();
    form.push(Field::new("parts.retry", "Try again", Kind::Button, ""));
    form.push(Field::new("view", "View", Kind::Button, ""));
    deferred::freeze(&c, &mut form);
    assert!(form.field("parts.retry").unwrap().enabled);
    assert!(!form.field("view").unwrap().enabled);
}

#[test]
fn hidden_measured_draft_obeys_cancel_discard_and_apply() {
    let draft = fixture("tube-datasheet.bcpart.json");
    for answer in [None, Some(false), Some(true)] {
        let mut a = app();
        let initial = stored(std::slice::from_ref(&draft));
        a.store.set(KEY, &initial).unwrap();
        open_mine(&mut a);
        choose(&mut a, "mine.pick", &format!("{}|{}", id(&draft), draft["status"].as_str().unwrap()));
        act(&mut a, "mine.open");
        typ(&mut a, "rec.maker", "Edited manufacturer");
        let project_step = a.doc().history.current();
        a.open_command("parts_library");
        assert_eq!(field(&a, "view").value, "shapes");
        assert!(a.panel_holds());
        if answer == Some(true) {
            a.open_command("fork");
        } else {
            a.dismiss_panel();
        }
        assert!(a.pending_cmd.is_some());
        a.answer_pending(answer);
        match answer {
            None => {
                assert_eq!(field(&a, "view").value, "shapes");
                choose(&mut a, "view", "mine");
                assert_eq!(field(&a, "rec.maker").value, "Edited manufacturer");
                assert_eq!(a.store.get(KEY).unwrap().as_deref(), Some(initial.as_str()));
            }
            Some(false) => {
                assert!(a.panel().is_none());
                assert_eq!(a.store.get(KEY).unwrap().as_deref(), Some(initial.as_str()));
            }
            Some(true) => {
                assert_eq!(a.panel().unwrap().cmd, "fork");
                assert_eq!(only(&a, "draft")["record"]["maker"], "Edited manufacturer");
            }
        }
        assert_eq!(a.doc().history.current(), project_step);
    }
}

#[test]
fn tube_chooser_shows_full_label_at_390_and_uses_inches_for_my_tubes() {
    use bikecraft_egui::settings::Units;
    use egui_kittest::kittest::{NodeT, Queryable};

    let part = fixture("tube-datasheet.bcpart.json");
    let id = bikecraft_core::parts::part_id(&part).unwrap().to_owned();
    let digest = bikecraft_core::parts::digest(&part).unwrap();
    let pin_key = format!("user:{id}@{digest}");
    // Keep tube_summary in mm elsewhere.
    assert!(my_parts::tube_summary(&part).contains("700 mm"), "{}", my_parts::tube_summary(&part));

    // A My tubes part whose name contains "· 500 mm" while its actual stock length is 700 mm
    // must still show its true length (700 mm / 27.56 in) and full text at 390 px wide.
    let mut misleading = part.clone();
    misleading["record"]["maker"] = json!("");
    misleading["record"]["family"] = json!("");
    misleading["record"]["label"] = json!("4130 · 500 mm");
    let misleading_id = bikecraft_core::parts::part_id(&misleading).unwrap().to_owned();

    // Library choice in mm and inches.
    for (units, want_len, forbidden) in [(Units::Millimetres, "700 mm", "27.56 in"), (Units::Inches, "27.56 in", "700 mm")] {
        let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, units, ..Settings::default() }, false);
        a.store = Box::new(Memory::default());
        assert!(a.load(example("albarda-m"), None, "opened", true));
        a.store.set(KEY, &stored(std::slice::from_ref(&misleading))).unwrap();
        a.open_command("tube_catalog");
        choose(&mut a, "down_tube.supplier", "mine");
        let Kind::Choice(options) = &field(&a, "down_tube").kind else { panic!("down_tube choice") };
        let label = options.iter().find(|(v, _)| v == &format!("mine:{misleading_id}")).map(|(_, l)| l.clone()).expect("mine option");
        assert!(label.starts_with("4130 · 500 mm · Ø"), "keeps full name: {label}");
        assert!(label.contains("Ø28.6 mm · 0.8/0.5/0.8 mm · "), "nominal diameter and walls keep mm unit: {label}");
        assert!(label.contains(&format!(" · {want_len} · rev ")), "actual stock length expected ({want_len}): {label}");
        assert!(!label.contains(&format!(" · {forbidden} · ")), "wrong unit ({forbidden}): {label}");
    }
    // Italian uses comma decimal mark on nominal diameter and walls.
    {
        let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::It, units: Units::Inches, ..Settings::default() }, false);
        a.store = Box::new(Memory::default());
        assert!(a.load(example("albarda-m"), None, "opened", true));
        a.store.set(KEY, &stored(std::slice::from_ref(&misleading))).unwrap();
        a.open_command("tube_catalog");
        choose(&mut a, "down_tube.supplier", "mine");
        let Kind::Choice(options) = &field(&a, "down_tube").kind else { panic!("down_tube choice") };
        let label = options.iter().find(|(v, _)| v == &format!("mine:{misleading_id}")).map(|(_, l)| l.clone()).expect("mine option");
        assert!(label.contains("Ø28,6 mm · 0,8/0,5/0,8 mm · "), "Italian decimal sign on nominal dims: {label}");
        assert!(label.contains(" · 27,56 in · "), "stock length keeps inches with comma: {label}");
    }

    // At 390 px wide in inches, both pinned and misleadingly named library choices show their full text.
    let mut doc = example("albarda-m");
    doc["down_tube"] = json!({"code": pin_key, "trim_start": 0.0, "reverse": false, "revision": 1});
    doc["parts_used"] = json!({pin_key.clone(): {"origin": "user", "part": part}});
    let mut h = Harness::builder().with_size(Vec2::new(390.0, 844.0)).build_ui_state(
        |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| {
                BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::En, units: Units::Inches, ..Settings::default() }, false)
            });
            app.ui(ui);
        },
        None,
    );
    h.step();
    {
        let a = h.state_mut().as_mut().unwrap();
        a.store = Box::new(Memory::default());
        assert!(a.load(doc, None, "opened", true));
        a.open_command("tube_catalog");
    }
    for _ in 0..4 {
        h.step();
    }
    let combo_text = |n: &egui_kittest::Node<'_>| {
        let node = n.accesskit_node();
        node.value().or_else(|| node.label()).unwrap_or_default()
    };
    let full_pin = format!("user:{id} · 27.56 in · rev 1");
    let combos: Vec<String> = h.query_all_by_role(egui::Role::ComboBox).map(|n| combo_text(&n)).collect();
    let combo = h
        .query_all_by_role(egui::Role::ComboBox)
        .find(|n| combo_text(n).contains("user:"))
        .unwrap_or_else(|| panic!("pinned tube combobox missing in {combos:?}"));
    assert_eq!(combo_text(&combo), full_pin, "closed pinned choice at 390px must keep full text");

    // Switch to the misleadingly named library option in inches.
    let full_mine = {
        let a = h.state_mut().as_mut().unwrap();
        a.store.set(KEY, &stored(&[misleading])).unwrap();
        choose(a, "down_tube.supplier", "mine");
        typ(a, "down_tube", &format!("mine:{misleading_id}"));
        let Kind::Choice(opts) = &field(a, "down_tube").kind else { panic!("down_tube choice") };
        opts.iter().find(|(v, _)| v == &format!("mine:{misleading_id}")).unwrap().1.clone()
    };
    for _ in 0..4 {
        h.step();
    }
    let combos: Vec<String> = h.query_all_by_role(egui::Role::ComboBox).map(|n| combo_text(&n)).collect();
    let lib_combo = h
        .query_all_by_role(egui::Role::ComboBox)
        .find(|n| combo_text(n).contains("27.56 in"))
        .unwrap_or_else(|| panic!("library tube combobox missing in {combos:?}"));
    assert_eq!(combo_text(&lib_combo), full_mine, "closed library choice at 390px must keep full text and 27.56 in");
}

#[test]
fn closed_tube_box_fits_in_two_lines_at_390_mm_and_inches() {
    use bikecraft_egui::settings::Units;
    use egui_kittest::kittest::{NodeT, Queryable};
    for (units, code, want_unit) in [
        (Units::Millimetres, "ZONL12670", "670 mm"),
        (Units::Inches, "ZONL12670", "26.38 in"),
        (Units::Millimetres, "MTQ380B803", "740 mm"),
        (Units::Inches, "MTQ380B803", "29.13 in"),
    ] {
        let mut doc = example("albarda-m");
        doc["top_tube"] = json!({"code": code, "trim_start": 0.0, "reverse": false});
        let mut h = Harness::builder().with_size(Vec2::new(390.0, 844.0)).build_ui_state(
            |ui, app: &mut State| {
                let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::En, units, ..Settings::default() }, false));
                app.ui(ui);
            },
            None,
        );
        h.step();
        let full = {
            let a = h.state_mut().as_mut().unwrap();
            assert!(a.load(doc, None, "opened", true));
            a.open_command("tube_catalog");
            let Kind::Choice(opts) = &field(a, "top_tube").kind else { panic!("top_tube choice") };
            opts.iter().find(|(v, _)| v == code).unwrap_or_else(|| panic!("missing {code}")).1.clone()
        };
        for _ in 0..4 {
            h.step();
        }
        assert!(full.contains(want_unit), "{code} ({units:?}): {full}");
        let combo = h
            .query_all_by_role(egui::Role::ComboBox)
            .find(|n| n.accesskit_node().value().or_else(|| n.accesskit_node().label()).is_some_and(|v| v.contains(code)))
            .unwrap_or_else(|| panic!("closed combobox for {code} ({units:?})"));
        let val = combo.accesskit_node().value().or_else(|| combo.accesskit_node().label()).unwrap_or_default();
        assert_eq!(val, full, "closed box and list text must match verbatim");
        let rect = combo.rect();
        assert!(rect.width() >= 260.0, "{code} ({units:?}) must use full phone row width, got {}pt", rect.width());
        assert!(rect.height() <= 54.0, "{code} ({units:?}) must fit in <=2 lines (~54pt), got {}pt (w={}pt) for {full}", rect.height(), rect.width());
    }
}
