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

/// The cells of one procurement line: quoted text or bare numbers.
fn cells(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(String::new()),
            _ => out.last_mut().unwrap().push(c),
        }
    }
    out
}

fn procurement(a: &BikeCraftApp, lang: Lang) -> String {
    let setup = json!({"origin":"bb","tilt_deg":0,"head_lower_extension_mm":0,"head_upper_extension_mm":0});
    let workshop = a.engine.query("frame.workshop", json!({"document": &a.doc().document, "setup": setup, "fillers": true})).unwrap();
    esporta::tube_purchase_csv(&workshop, &a.doc().drawing.scene["tube_details"], &a.doc().document, 10.0, lang)
}

fn filler_rows(csv: &str) -> Vec<Vec<String>> {
    csv.lines().filter(|l| l.starts_with("\"filler:")).map(cells).collect()
}

fn loaded(lang: Lang, doc: Value) -> BikeCraftApp {
    let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { lang, ..Settings::default() }, false);
    assert!(a.load(doc, None, "opened", true));
    a
}

#[test]
fn procurement_file_names_the_joints_without_a_filler_amount() {
    let mut doc = bridge_doc();
    doc["geometry"]["joining"] = json!({"default": {"method": "tig", "fillet_radius_mm": 4.0}});
    let steel = procurement(&loaded(Lang::It, doc.clone()), Lang::It);
    let complete = filler_rows(&steel);
    assert!(!complete.is_empty() && complete.iter().all(|r| !r[3].is_empty()), "nothing missing, no extra line: {complete:?}");

    doc["geometry"]["member_materials"] = json!({"head_tube": "carbon"});
    let rows = filler_rows(&procurement(&loaded(Lang::It, doc), Lang::It));
    let (missing, filled): (Vec<_>, Vec<_>) = rows.into_iter().partition(|r| r[3].is_empty());
    assert_eq!(filled.len(), 1, "{filled:?}");
    let alloy = &filled[0];
    assert_eq!(
        (alloy[0].as_str(), alloy[2].as_str(), alloy[3].as_str(), alloy[15].as_str()),
        (
            "filler:seat_bb+down_bb_seat+chain_bridge_drive+chain_bridge_left",
            "4",
            "er70s_2",
            "filler 3.5 g: nominal fillet volume × alloy density"
        )
    );
    assert_eq!(missing.len(), 1, "{missing:?}");
    let line = &missing[0];
    assert_eq!(line[0], "filler:top_head+down_head");
    assert_eq!(line[1], format!("{} + {}", Lang::It.t("miter.joint.top_head"), Lang::It.t("miter.joint.down_head")));
    assert_eq!(line[2], "2");
    assert!(line[15].starts_with("Apporto non calcolato: "), "{line:?}");
    assert!(line[4..15].iter().all(String::is_empty), "{line:?}");
}

#[test]
fn dropouts_and_the_long_john_column_are_named_in_every_language() {
    let mut doc: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/core_contract/v1/dropout_miters.json")).unwrap();
    doc["geometry"]["joining"] = json!({"default": {"method": "tig"}});
    doc["geometry"]["member_materials"] = json!({"chain_left": "steel"});
    let names = ["Forcellino sinistro", "Left dropout", "Linkes Ausfallende", "Puntera izquierda", "Patte gauche", "Ponteira esquerda"];
    for (lang, name) in Lang::ALL.into_iter().zip(names) {
        let mut a = loaded(lang, doc.clone());
        a.open_command("cut_list");
        a.form_select("view", "joints".into());
        let notes = a.form().unwrap().notes;
        assert!(notes.iter().any(|n| n.contains(name)), "{lang:?}: {notes:?}");
        assert!(!notes.iter().any(|n| n.contains("dropout_")), "{lang:?}: {notes:?}");
    }
}

#[test]
fn tube_sheet_prints_chosen_materials_and_the_column_in_the_persons_language() {
    let road: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/core_contract/v1/road.json")).unwrap();
    let a = app();
    let long_john =
        a.engine.query("project.special_frame.apply", json!({"document": road, "family": "long_john", "variant": "diamond"})).unwrap();
    let mut doc = long_john["document"].clone();
    doc["geometry"]["member_materials"] = json!({"steering_column": "carbon"});
    let cases = [
        ("it", "COLONNA STERZO", "Carbonio", "Titanio"),
        ("en", "STEERING COLUMN", "Carbon", "Titanium"),
        ("de", "LENKSÄULE", "Carbon", "Titan"),
        ("es", "COLUMNA DE DIRECCIÓN", "Carbono", "Titanio"),
        ("fr", "COLONNE DE DIRECTION", "Carbone", "Titane"),
        ("pt", "COLUNA DE DIREÇÃO", "Carbono", "Titânio"),
    ];
    let mut titanium_stay = bridge_doc();
    titanium_stay["geometry"]["member_materials"] = json!({"chain_left": "titanium"});
    let page = |doc: &Value, lang: &str, member: &str| {
        sheet_pdf::shop::sheets(doc, a.engine.resources(), lang, [297., 210.], Some(member), "").unwrap().remove(0).svg
    };
    for (lang, column, carbon, titanium) in cases {
        let svg = page(&doc, lang, "extra_tube_steering-column");
        assert!(svg.contains(&format!(">{column}<")) && svg.contains(&format!("· {carbon}")), "{lang}: {svg}");
        let svg = page(&titanium_stay, lang, "chainstay_left");
        assert!(svg.contains(&format!("· {titanium}")), "{lang}: {svg}");
    }
}

#[test]
fn inspector_and_cut_list_say_the_alloy_and_what_the_weight_counts() {
    let road: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/core_contract/v1/road.json")).unwrap();
    let mut doc = road;
    doc["geometry"]["member_materials"] = json!({"head_tube": "carbon"});
    let mut a = loaded(Lang::It, doc);
    a.open_tube("head_tube");
    let mass = a.form().unwrap().field("mass").unwrap().value.clone();
    assert_eq!(mass, "≈ 131 g (stima) · Carbonio, scelta tua · solo tubo grezzo, senza giunti né vernice");
    a.open_command("cut_list");
    a.form_select("view", "cutlist".into());
    a.form_select("member", "head_tube".into());
    let detail = a.form().unwrap().field("member.mass").unwrap().value.clone();
    assert_eq!(
        detail,
        "≈ 130,9 g (stima) · Carbonio, scelta tua · solo tubo grezzo, senza giunti né vernice · composito nominale, non un laminato"
    );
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
            Some(_) => assert!(
                mass.ends_with(&format!("{expected_label} · {}", Lang::En.t("diagram.mass.scope"))),
                "{code}: expected label {expected_label:?}, got {mass:?}"
            ),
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
    for line in csv.lines().filter(|l| l.contains("top_head") || l.contains("down_head")) {
        assert_eq!(cells(line).get(3).map(String::as_str), Some(""), "a suppressed carbon joint has no alloy row: {line}");
    }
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
    assert_eq!(insp_mass, "≈ 166 g (estimate) · Carbon, your choice · raw tube only, no joints or paint");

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

#[test]
fn joint_diagnostics_and_suppressed_fillers_are_localized_across_all_six_languages() {
    let mut a = app();
    let mut doc = bridge_doc();
    doc["geometry"]["joining"] = json!({"default": {"method": "tig", "fillet_radius_mm": 4.0}});
    doc["geometry"]["member_materials"] = json!({"head_tube": "carbon", "chain_left": "steel"});
    assert!(a.load(doc, None, "opened", true));

    // Also test a dissimilar-metals TIG frame (aluminium head tube vs steel top/down tubes)
    // and a filler_mismatch TIG frame (steel default with er4043 override).
    let mut dis_doc = bridge_doc();
    dis_doc["geometry"]["joining"] = json!({"default": {"method": "tig", "fillet_radius_mm": 4.0}});
    dis_doc["geometry"]["member_materials"] = json!({"head_tube": "aluminium"});

    let mut mm_doc = bridge_doc();
    mm_doc["geometry"]["joining"] = json!({
        "default": {"method": "tig"},
        "joints": {"top_head": {"filler_alloy": "er4043"}}
    });

    let mut lug_doc = bridge_doc();
    lug_doc["geometry"]["top_tube"]["code"] = json!("MTO317T101");
    lug_doc["geometry"]["joining"] = json!({"default": {"method": "lugged_brazed"}});

    let setup = json!({"origin":"bb","tilt_deg":0,"head_lower_extension_mm":0,"head_upper_extension_mm":0});

    let core_rep = a.engine.query("frame.workshop", json!({"document": &a.doc().document, "setup": setup})).unwrap();
    // Core contract stays untouched (original English code + message).
    let core_diags: Vec<&str> = core_rep["joints"]["joints"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|j| j["diagnostics"].as_array().into_iter().flatten())
        .filter_map(|d| d["message"].as_str())
        .collect();
    assert!(core_diags.iter().any(|m| m.contains("top_head: tig cannot join carbon tubes")), "{core_diags:?}");

    let cases =
        [("carbon+unknown", a.doc().document.clone()), ("dissimilar", dis_doc), ("filler_mismatch", mm_doc), ("lugged_titanium", lug_doc)];

    let raw_ids = [
        "top_head:",
        "down_head:",
        "chain_left_bb:",
        "chain_bridge_left:",
        "bb_shell",
        "chain_bridge",
        "head_tube",
        "lugged_brazed",
        "fillet_brazed",
    ];
    let english_phrases =
        ["cannot join", "cannot fuse", "does not match", "has no known material", "compatibility is not checked", "to each other"];

    for lang in Lang::ALL {
        for (case, doc) in &cases {
            let mut app_lang = BikeCraftApp::new(&egui::Context::default(), Settings { lang, ..Settings::default() }, false);
            assert!(app_lang.load(doc.clone(), None, "opened", true), "{lang:?} {case}");
            app_lang.open_command("cut_list");
            app_lang.form_select("view", "joints".into());
            let form = app_lang.form().unwrap();
            for text in &form.notes {
                for id in raw_ids {
                    assert!(!text.contains(id), "{lang:?} {case} leaked raw id {id:?}: {text:?}");
                }
                if lang != Lang::En {
                    for en in english_phrases {
                        assert!(!text.contains(en), "{lang:?} {case} leaked English {en:?}: {text:?}");
                    }
                }
            }
            // Suppressed fillers on carbon+unknown and dissimilar must show a reason, never bare "—".
            if matches!(*case, "carbon+unknown" | "dissimilar") {
                let Some(bikecraft_egui::forms::Kind::Table { rows, .. }) = form.field("joints.rows").map(|f| &f.kind) else {
                    panic!("{lang:?} {case} missing joints.rows table");
                };
                for row in rows {
                    let filler = &row[5];
                    assert_ne!(filler, "—", "{lang:?} {case} joint {:?} has bare dash filler: {row:?}", row[0]);
                }
            }
            // Also verify the joint sheet PDF table carries no raw IDs / English and no bare dash filler.
            if *case == "carbon+unknown" && matches!(lang, Lang::It | Lang::De) {
                let Some(bikecraft_egui::export_job::Export::Encode { job: Job::Table { table }, .. }) =
                    officina::export(&mut app_lang, "pdf").unwrap()
                else {
                    panic!("expected joint sheet PDF");
                };
                for (_, text) in &table.notes {
                    for id in raw_ids {
                        assert!(!text.contains(id), "{lang:?} PDF leaked raw id {id:?}: {text:?}");
                    }
                    for en in english_phrases {
                        assert!(!text.contains(en), "{lang:?} PDF leaked English {en:?}: {text:?}");
                    }
                }
                for row in &table.rows {
                    assert_ne!(row[5], "—", "{lang:?} PDF joint {:?} has bare dash filler: {row:?}", row[0]);
                }
            }
        }
    }
}

#[test]
fn no_rear_triangle_prefix_and_singular_mass_label() {
    let cases = [
        (Lang::It, "Massa", "Non disponibile · ", "dati del grezzo assenti"),
        (Lang::En, "Mass", "Not available · ", "blank data missing"),
        (Lang::De, "Masse", "Nicht verfügbar · ", "keine Rohdaten"),
        (Lang::Es, "Masa", "No disponible · ", "faltan datos"),
        (Lang::Fr, "Masse", "Indisponible · ", "données du brut absentes"),
        (Lang::Pt, "Massa", "Indisponível · ", "dados em branco"),
    ];
    let road: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/core_contract/v1/road.json")).unwrap();
    for (lang, expected_label, expected_prefix, forbidden_prefix) in cases {
        let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { lang, ..Settings::default() }, false);
        let mut doc = road.clone();
        doc["geometry"]["member_materials"] = json!({"chain_left": "carbon"});
        assert!(a.load(doc, None, "opened", true));
        a.open_tube("chainstay_left");
        let f = a.form().unwrap();
        let field = f.field("mass").unwrap();
        assert_eq!(field.label, expected_label, "{lang:?}: expected singular tube mass label");
        assert!(field.value.starts_with(expected_prefix), "{lang:?}: expected prefix {expected_prefix:?}, got {:?}", field.value);
        assert!(!field.value.contains(forbidden_prefix), "{lang:?}: forbidden raw-blank prefix {forbidden_prefix:?} in {:?}", field.value);
    }
}

#[test]
fn a_deduced_weight_says_what_it_counts_too() {
    for lang in Lang::ALL {
        let mut doc = bridge_doc();
        doc["geometry"]["top_tube"]["code"] = json!("SLFG11600");
        doc["geometry"]["top_tube"]["trim_start"] = json!(0.0);
        doc["geometry"]["top_tube"]["reverse"] = json!(false);
        let mut a = loaded(lang, doc);
        a.open_tube("top_tube");
        let mass = a.form().unwrap().field("mass").unwrap().value.clone();
        let tail = format!("{} · {}", lang.t("section.steel"), lang.t("diagram.mass.scope"));
        assert!(mass.ends_with(&tail), "{lang:?}: {mass}");
    }
}

#[test]
fn joints_panel_words_diagnostics_as_the_joint_sheet_does() {
    let mut doc = bridge_doc();
    doc["geometry"]["joining"] = json!({"default": {"method": "tig"}});
    doc["geometry"]["member_materials"] = json!({"head_tube": "carbon"});
    for lang in Lang::ALL {
        let mut a = loaded(lang, doc.clone());
        a.open_command("joints");
        let panel = a.form().unwrap().notes;
        a.open_command("cut_list");
        a.form_select("view", "joints".into());
        let sheet: Vec<String> = a.form().unwrap().notes.into_iter().filter(|n| n.starts_with('⚠')).collect();
        assert_eq!(sheet.len(), 2, "{lang:?}: {sheet:?}");
        for note in &sheet {
            assert!(panel.contains(note), "{lang:?}: {note:?} missing from {panel:?}");
        }
        assert!(!panel.iter().any(|n| n.contains("top_head") || n.contains("tig cannot")), "{lang:?}: {panel:?}");
    }
}

/// Exact grams on both bases: the catalogue stock, and a fitted extra tube
/// whose modelled end cuts are already taken off the number.
#[test]
fn inspector_says_which_weight_is_raw_stock_and_which_has_the_cuts_off() {
    let mut doc: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/core_contract/v1/road.json")).unwrap();
    doc["geometry"]["topology"]["extra_tubes"] = json!([{
        "id": "brace", "start": {"tube": "top_tube", "fraction": 0.5}, "end": {"tube": "down_tube", "fraction": 0.55},
        "diameter_mm": 19.0, "wall_mm": 1.0, "material": "steel"
    }]);
    // Raw catalogue stock for the other basis.
    doc["geometry"]["top_tube"]["code"] = json!("SLFG11600");
    doc["geometry"]["top_tube"]["trim_start"] = json!(0.0);
    doc["geometry"]["top_tube"]["reverse"] = json!(false);
    let mut a = loaded(Lang::It, doc);
    let fabrication = a.doc().drawing.scene["tube_details"]["extra_tube_brace"]["fabrication"].clone();
    assert!(fabrication["estimated_removed_mm3"].as_f64().unwrap() > 0.0, "{fabrication}");
    a.open_tube("extra_tube_brace");
    let cut = a.form().unwrap().field("mass").unwrap().value.clone();
    assert_eq!(cut, "≈ 97 g (stima) · tagli modellati già tolti, senza giunti né vernice");
    a.open_tube("top_tube");
    let raw = a.form().unwrap().field("mass").unwrap().value.clone();
    assert_eq!(raw, "≈ 221 g (stima) · Acciaio ipotizzato · solo tubo grezzo, senza giunti né vernice");
}

/// The same tube weighed in each alloy, and the Long John column.
#[test]
fn chosen_alloys_give_exact_grams() {
    for (material, expected) in [("steel", "734"), ("aluminium", "252"), ("titanium", "422")] {
        let mut doc = bridge_doc();
        doc["geometry"]["member_materials"] = json!({"head_tube": material});
        let mut a = loaded(Lang::It, doc);
        a.open_tube("head_tube");
        let mass = a.form().unwrap().field("mass").unwrap().value.clone();
        assert!(mass.starts_with(&format!("≈ {expected} g (stima) · ")), "{material}: {mass}");
    }
}

/// TIG asked for on a carbon tube: the refusal gives the reason in Italian, in
/// the warning's words.
#[test]
fn a_refused_joining_edit_names_the_method_and_material() {
    let mut doc = bridge_doc();
    doc["geometry"]["member_materials"] = json!({"head_tube": "carbon"});
    let mut a = loaded(Lang::It, doc);
    a.open_command("joints");
    a.form_instant("frame_method", "tig");
    let said = a.panel().and_then(|p| p.error.clone()).unwrap_or_default();
    assert_eq!(said, "Orizzontale → tubo sterzo: materiale non adatto al metodo scelto (Carbonio, Saldatura TIG)");
}
