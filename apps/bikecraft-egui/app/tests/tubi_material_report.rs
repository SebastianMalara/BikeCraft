//! Piece 2 integration tests: section inspector unpinned catalogue alloy
//! fallback, stock conflict across every consumer (inspector, workshop detail,
//! joint sheet, PDF, procurement CSV), suppressed filler export, and both Long
//! John paths.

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
        notes.iter().any(|n| n.contains("carbon") && n.contains("steel") && n.contains("ZON114V10425")),
        "inspector must show both alloys and unchanged SKU: {notes:?}"
    );

    // 2. Workshop cut-list detail view.
    a.open_command("cut_list");
    a.form_select("view", "cutlist".into());
    a.form_select("member", "chainstay_left".into());
    let detail_form = a.form().unwrap();
    assert!(detail_form.field("member.mass").is_some(), "missing member.mass in cut-list detail");
    assert!(
        detail_form.notes.iter().any(|n| n.contains("carbon") && n.contains("steel") && n.contains("ZON114V10425")),
        "workshop detail must show both alloys and unchanged SKU: {:?}",
        detail_form.notes
    );

    // 3. Joint sheet & PDF.
    a.form_select("view", "joints".into());
    let joint_form = a.form().unwrap();
    assert!(
        joint_form.notes.iter().any(|n| n.contains("carbon") && n.contains("steel") && n.contains("ZON114V10425")),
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
        table.notes.iter().any(|(_, t)| t.contains("carbon") && t.contains("steel") && t.contains("ZON114V10425")),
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
    assert!(cl_line.contains("carbon"), "{cl_line}");
    assert!(cl_line.contains("steel"), "{cl_line}");
    assert!(cl_line.contains("ZON114V10425"), "{cl_line}");
    assert!(
        !csv.contains("filler:top_head") && !csv.contains("filler:down_head"),
        "suppressed carbon joints must not appear in filler export:\n{csv}"
    );
}
