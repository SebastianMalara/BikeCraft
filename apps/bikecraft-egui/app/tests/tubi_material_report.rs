//! Piece 2 integration tests: section inspector unpinned catalogue alloy
//! fallback, stock conflict across every consumer (inspector, workshop detail,
//! joint sheet, PDF, procurement CSV), suppressed filler export, empty-map
//! parity with `62d6dc7f` in CSV and PDF, steering column mapping on material
//! Long John vs `wheel_deck` exclusion, and Italian/German localization without
//! internal tokens or English prose.

use bikecraft_egui::{
    app::BikeCraftApp,
    forms::{esporta, officina},
    i18n::Lang,
    settings::Settings,
    sheet_pdf::{self, job::Job},
};
use serde_json::{json, Value};

fn app() -> BikeCraftApp {
    BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false)
}

fn bridge_doc() -> Value {
    serde_json::from_str(include_str!("../../../../tests/fixtures/core_contract/v1/bridge_miters.json")).unwrap()
}

#[test]
fn section_inspector_uses_closed_catalog_alloy_table_for_unpinned_stock() {
    let cases = [
        ("SLFG11600", Some("steel"), "section.steel"),
        ("MTO360E301", Some("aluminium"), "tube.authored.material.aluminium"),
        ("MTO317T101", Some("titanium"), "tube.authored.material.titanium"),
        ("nominal/25.4x0.8x600", None, "section.materialUnknown"),
    ];
    for (code, expected_alloy, expected_label_key) in cases {
        let mut a = app();
        let mut doc = bridge_doc();
        doc["geometry"]["top_tube"]["code"] = json!(code);
        doc["geometry"]["top_tube"]["trim_start"] = json!(0.0);
        doc["geometry"]["top_tube"]["reverse"] = json!(false);
        assert!(a.load(doc, None, "opened", true), "failed to load {code}");
        a.open_tube("top_tube");
        let mass = a.form().unwrap().field("mass").unwrap().value.clone();
        let expected_label = Lang::En.t(expected_label_key);
        match expected_alloy {
            Some(_) => assert!(mass.ends_with(expected_label), "{code}: expected label {expected_label:?}, got {mass:?}"),
            None => assert_eq!(mass, expected_label, "{code}: nominal stock must show unavailable, got {mass:?}"),
        }
    }
}

#[test]
fn conflict_shows_both_alloys_and_unchanged_sku_across_outputs_and_suppresses_filler() {
    let mut a = app();
    let mut doc = bridge_doc();
    doc["geometry"]["joining"] = json!({"default": {"method": "tig"}});
    doc["geometry"]["member_materials"] = json!({
        "chain_left": "carbon",
        "head_tube": "carbon"
    });
    doc["geometry"]["rear_triangle"]["stays"]["chain_left"]["catalog_tube"] = json!({
        "code": "ZON114V10425",
        "source": "columbus-2023-bent-stays p. 28",
        "stock_length_mm": 425.0,
        "bends": [{"from_tip_mm": 100.0, "radius_mm": 60.0, "angle_deg": 5.0, "turn": 1}]
    });
    assert!(a.load(doc, None, "opened", true));

    // 1. Section inspector (chainstay_left -> role chain_left).
    a.open_tube("chainstay_left");
    let notes = a.form().unwrap().notes;
    assert!(
        notes.iter().any(|n| n.contains("Carbon") && n.contains("Steel") && n.contains("ZON114V10425")),
        "inspector must show both alloys and unchanged SKU: {notes:?}"
    );

    // 2. Workshop cut-list detail view.
    a.open_command("cut_list");
    a.form_select("view", "cutlist".into());
    a.form_select("member", "chainstay_left".into());
    let detail_form = a.form().unwrap();
    assert!(detail_form.field("member.mass").is_some(), "missing member.mass in cut-list detail");
    assert!(
        detail_form.notes.iter().any(|n| n.contains("Carbon") && n.contains("Steel") && n.contains("ZON114V10425")),
        "workshop detail must show both alloys and unchanged SKU: {:?}",
        detail_form.notes
    );

    // 3. Joint sheet & PDF.
    a.form_select("view", "joints".into());
    let joint_form = a.form().unwrap();
    assert!(
        joint_form.notes.iter().any(|n| n.contains("Carbon") && n.contains("Steel") && n.contains("ZON114V10425")),
        "joint sheet must show both alloys and unchanged SKU: {:?}",
        joint_form.notes
    );
    let Some(bikecraft_egui::export_job::Export::Encode { name: pdf_name, job: Job::Table { table } }) =
        officina::export(&mut a, "pdf").unwrap()
    else {
        panic!("expected joint sheet PDF export job");
    };
    assert_eq!(pdf_name, "joint-sheet.pdf");
    assert!(
        table.notes.iter().any(|(_, t)| t.contains("Carbon") && t.contains("Steel") && t.contains("ZON114V10425")),
        "joint PDF table must carry conflict warning"
    );
    let pdf_pages = sheet_pdf::table::pages(&table).unwrap();
    assert!(!pdf_pages.is_empty());
    let (_, pdf_bytes) = bikecraft_egui::export_job::Export::encode(pdf_name, Job::Table { table }).into_bytes().unwrap();
    assert!(pdf_bytes.starts_with(b"%PDF-"));

    // 4. Procurement CSV: conflict shows both alloys + unchanged SKU, and filler is suppressed.
    let setup = json!({"origin":"bb","tilt_deg":0,"head_lower_extension_mm":0,"head_upper_extension_mm":0});
    let workshop = a.engine.query("frame.workshop", json!({"document": &a.doc().document, "setup": setup, "fillers": true})).unwrap();
    let csv = esporta::tube_purchase_csv(&workshop, &a.doc().drawing.scene["tube_details"], &a.doc().document, 10.0, Lang::En);
    let cl_line = csv.lines().find(|line| line.contains("chainstay_left")).expect("chainstay_left line in procurement CSV");
    assert!(cl_line.contains("carbon") && cl_line.contains("Carbon"), "{cl_line}");
    assert!(cl_line.contains("Steel"), "{cl_line}");
    assert!(cl_line.contains("ZON114V10425"), "{cl_line}");
    assert!(
        !csv.contains("filler:top_head") && !csv.contains("filler:down_head"),
        "suppressed carbon joints must not appear in filler export:\n{csv}"
    );
}

#[test]
fn empty_map_csv_and_pdf_match_62d6dc7f_behavior() {
    let mut a = app();
    let mut doc = bridge_doc();
    doc["geometry"]["rear_triangle"]["stays"]["chain_left"]["catalog_tube"] = json!({
        "code": "ZON114V10425",
        "source": "columbus-2023-bent-stays p. 28",
        "stock_length_mm": 425.0,
        "bends": [{"from_tip_mm": 100.0, "radius_mm": 60.0, "angle_deg": 5.0, "turn": 1}]
    });
    assert!(a.load(doc.clone(), None, "opened", true));
    let setup = json!({"origin":"bb","tilt_deg":0,"head_lower_extension_mm":0,"head_upper_extension_mm":0});
    let workshop = a.engine.query("frame.workshop", json!({"document": &a.doc().document, "setup": setup, "fillers": true})).unwrap();
    let csv = esporta::tube_purchase_csv(&workshop, &a.doc().drawing.scene["tube_details"], &a.doc().document, 10.0, Lang::En);
    let cl_line = csv.lines().find(|line| line.contains("chainstay_left")).expect("chainstay_left line");
    // In 62d6dc7f, material comes from details/frame mass record (empty here), not inferred "steel".
    assert!(!cl_line.contains("\"steel\""), "empty map CSV must not replace catalogue stay material with inferred steel: {cl_line}");

    // Custom bent stay source in PDF printed "Steel" in 62d6dc7f.
    let mut custom_doc = bridge_doc();
    custom_doc["geometry"]["rear_triangle"]["stays"]["chain_left"]["catalog_tube"] = json!({
        "code": "CUSTOM-CS-01",
        "source": "custom steel bent stay",
        "stock_length_mm": 425.0,
        "bends": [{"from_tip_mm": 100.0, "radius_mm": 60.0, "angle_deg": 5.0, "turn": 1}]
    });
    let page =
        sheet_pdf::shop::sheets(&custom_doc, a.engine.resources(), "en", [297., 210.], Some("chainstay_left"), "").unwrap().remove(0);
    assert!(page.svg.contains("Steel"), "empty map PDF custom bent stay must keep 62d6dc7f Steel label: {}", page.svg);
    assert!(!page.svg.contains("Material unspecified"), "empty map PDF regressed: {}", page.svg);
}

#[test]
fn steering_column_choice_reaches_inspector_workshop_pdf_and_csv() {
    let mut a = app();
    let road: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/core_contract/v1/road.json")).unwrap();
    let applied =
        a.engine.query("project.special_frame.apply", json!({"document": road, "family": "long_john", "variant": "diamond"})).unwrap();
    let mut doc = applied["document"].clone();
    doc["geometry"]["member_materials"] = json!({"steering_column": "carbon"});
    assert!(a.load(doc, None, "opened", true));

    // Section inspector shows chosen Carbon mass for extra_tube_steering-column.
    a.open_tube("extra_tube_steering-column");
    let insp_mass = a.form().unwrap().field("mass").unwrap().value.clone();
    assert!(insp_mass.contains("Carbon"), "inspector must show Carbon for steering column: {insp_mass}");

    // Workshop cut-list detail shows mass for extra_tube_steering-column.
    a.open_command("cut_list");
    a.form_select("view", "cutlist".into());
    a.form_select("member", "extra_tube_steering-column".into());
    let detail = a.form().unwrap();
    assert!(detail.field("member.mass").is_some(), "workshop detail must show mass for extra_tube_steering-column");

    // Tube shop PDF shows Carbon.
    let page = sheet_pdf::shop::sheets(&a.doc().document, a.engine.resources(), "en", [297., 210.], Some("extra_tube_steering-column"), "")
        .unwrap()
        .remove(0);
    assert!(page.svg.contains("Carbon"), "PDF must show chosen Carbon for steering column: {}", page.svg);

    // Procurement CSV shows carbon for extra_tube_steering-column.
    let setup = json!({"origin":"bb","tilt_deg":0,"head_lower_extension_mm":0,"head_upper_extension_mm":0});
    let workshop = a.engine.query("frame.workshop", json!({"document": &a.doc().document, "setup": setup, "fillers": true})).unwrap();
    let csv = esporta::tube_purchase_csv(&workshop, &a.doc().drawing.scene["tube_details"], &a.doc().document, 10.0, Lang::En);
    let col_line = csv.lines().find(|line| line.contains("extra_tube_steering-column")).expect("extra_tube_steering-column line in CSV");
    assert!(col_line.contains("\"carbon\""), "CSV must show carbon for steering column: {col_line}");

    // wheel_deck extra named steering-column stays outside this feature (§10 text 2).
    let wd_applied =
        a.engine.query("project.special_frame.apply", json!({"document": road, "family": "wheel_deck", "variant": "diamond"})).unwrap();
    let mut wd_doc = wd_applied["document"].clone();
    wd_doc["geometry"].as_object_mut().unwrap().remove("member_materials");
    assert!(a.load(wd_doc, None, "opened", true));
    a.open_command("cut_list");
    a.form_select("view", "cutlist".into());
    a.form_select("member", "extra_tube_steering-column".into());
    assert!(a.form().unwrap().field("member.mass").is_none(), "wheel_deck steering-column must not map to steering_column mass row");
}

#[test]
fn localized_outputs_avoid_internal_tokens_and_english_and_csv_needs_uses_tokens() {
    for (lang, chosen_word, stock_word) in [(Lang::It, "Carbonio", "Acciaio"), (Lang::De, "Carbon", "Stahl")] {
        let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { lang, ..Settings::default() }, false);
        let mut doc = bridge_doc();
        doc["geometry"]["joining"] = json!({"default": {"method": "tig"}});
        doc["geometry"]["member_materials"] = json!({"chain_left": "carbon"});
        doc["geometry"]["rear_triangle"]["stays"]["chain_left"]["catalog_tube"] = json!({
            "code": "ZON114V10425",
            "source": "columbus-2023-bent-stays p. 28",
            "stock_length_mm": 425.0,
            "bends": [{"from_tip_mm": 100.0, "radius_mm": 60.0, "angle_deg": 5.0, "turn": 1}]
        });
        assert!(a.load(doc, None, "opened", true));

        // Workshop detail must not contain raw tokens or English conflict prose.
        a.open_command("cut_list");
        a.form_select("view", "cutlist".into());
        a.form_select("member", "chainstay_left".into());
        let detail = a.form().unwrap();
        let mass = detail.field("member.mass").unwrap().value.clone();
        assert!(!mass.contains("modelled_stock"), "{lang:?} raw basis token leaked into UI: {mass}");
        for note in &detail.notes {
            assert!(!note.contains("choice ") && !note.contains(" vs stock "), "{lang:?} English conflict leaked: {note}");
            assert!(
                note.contains(chosen_word) && note.contains(stock_word) && note.contains("ZON114V10425"),
                "{lang:?} conflict note missing localized alloys/SKU: {note}"
            );
        }

        // Joint sheet & PDF conflict notes localize member and material names.
        a.form_select("view", "joints".into());
        let joint_notes = a.form().unwrap().notes;
        assert!(
            joint_notes
                .iter()
                .any(|n| n.contains(chosen_word) && n.contains(stock_word) && !n.contains("chain_left:") && !n.contains("choice ")),
            "{lang:?} joint sheet conflict notes leaked raw tokens: {joint_notes:?}"
        );

        // Tube shop PDF conflict localizes material names.
        let page = sheet_pdf::shop::sheets(&a.doc().document, a.engine.resources(), lang.code(), [297., 210.], Some("chainstay_left"), "")
            .unwrap()
            .remove(0);
        assert!(
            page.svg.contains(chosen_word) && page.svg.contains(stock_word),
            "{lang:?} PDF must localize conflict materials: {}",
            page.svg
        );
        assert!(!page.svg.contains("carbon / steel"), "{lang:?} PDF leaked English material names: {}", page.svg);

        // CSV `needs` column uses tokens only, never English prose; basis carries localized conflict.
        let setup = json!({"origin":"bb","tilt_deg":0,"head_lower_extension_mm":0,"head_upper_extension_mm":0});
        let workshop = a.engine.query("frame.workshop", json!({"document": &a.doc().document, "setup": setup, "fillers": true})).unwrap();
        let csv = esporta::tube_purchase_csv(&workshop, &a.doc().drawing.scene["tube_details"], &a.doc().document, 10.0, lang);
        let cl_line = csv.lines().find(|line| line.contains("chainstay_left")).expect("chainstay_left line");
        let last_col = cl_line.rsplit(',').next().unwrap();
        assert!(!last_col.contains("choice ") && !last_col.contains("SKU"), "{lang:?} CSV needs mixed prose with tokens: {last_col}");
        assert!(last_col.contains("material_conflict"), "{lang:?} CSV needs missing material_conflict token: {last_col}");
        assert!(
            cl_line.contains(chosen_word) && cl_line.contains(stock_word) && cl_line.contains("ZON114V10425"),
            "{lang:?} CSV conflict line missing localized alloys/SKU: {cl_line}"
        );
    }
}
