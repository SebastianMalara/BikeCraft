//! U2a on the real app frame, headless: opening, saving and reopening project files
//! through `bikecraft-host`, undo and redo over every kind of edit with the history
//! in the bottom bar, and the `.bcad` and geometry-calculator imports with their
//! review.

use std::path::PathBuf;

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::engine::Engine;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::io::{Action, Msg, Purpose};
use bikecraft_egui::settings::Settings;
use egui::Vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type State = Option<BikeCraftApp>;

fn harness() -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(Vec2::new(1650.0, 962.0)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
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

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bikecraft-u2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn open_file(h: &mut Harness<'static, State>, purpose: Purpose, path: PathBuf) {
    let bytes = std::fs::read(&path).unwrap();
    let label = path.file_name().unwrap().to_string_lossy().into_owned();
    let msg = Msg::Opened { purpose, label, path: (purpose == Purpose::Project).then_some(path), bytes };
    app(h).tx.send(msg).unwrap();
    settle(h);
}

#[test]
fn open_edit_undo_redo_save_and_reopen() {
    let mut h = harness();
    let ctx = h.ctx.clone();
    open_file(&mut h, Purpose::Project, repo().join("examples/albarda-custom-m.json"));
    let a = app(&mut h);
    assert_eq!(a.docs.len(), 1);
    assert!(!a.doc().dirty(), "an opened file is clean");
    assert_eq!(a.doc().history.steps().len(), 1);
    let original = a.doc().history.revision().to_string();

    // Edit 1: the primary-dimensions panel (reach + 5 mm, as shown: ground basis).
    a.open_command("primary");
    let shown = |a: &BikeCraftApp| Engine::shown_value(&a.doc().drawing, "reach").unwrap();
    let reach = shown(a);
    a.panel_mut().unwrap().draft[0] = format!("{:.1}", reach + 5.0);
    assert!(a.apply_panel());
    assert!((shown(a) - (reach * 10.0).round() / 10.0 - 5.0).abs() < 0.01);
    // Edit 2: the top-tube dimension, as a drag commits it.
    let dim = a.doc().drawing.dimension.clone().unwrap();
    let next = a.engine.set_dimension(&a.doc().document, &dim, dim.value + 12.0).unwrap();
    a.commit(next, "dimension", "600.0");
    assert!(a.doc().dirty());
    let steps: Vec<&str> = a.doc().history.steps().iter().map(|s| s.kind.as_str()).collect();
    assert_eq!(steps, ["opened", "params", "dimension"]);
    let edited = a.doc().history.revision().to_string();

    // Undo both (⌘Z), back to the file on disk: clean again. Redo both.
    a.run(Action::Undo, &ctx);
    a.run(Action::Undo, &ctx);
    assert_eq!(a.doc().history.revision(), original);
    assert!(!a.doc().dirty());
    assert!((shown(a) - reach).abs() < 0.01, "the drawing follows the undo");
    a.run(Action::Redo, &ctx);
    a.run(Action::Redo, &ctx);
    assert_eq!(a.doc().history.revision(), edited);
    // A history chip goes back several steps at once.
    a.go_to(0);
    assert_eq!(a.doc().history.revision(), original);
    a.go_to(2);

    // Save to a file (native "Save" once the project has a path).
    let path = scratch("albarda-edited.json");
    a.doc_mut().path = Some(path.clone());
    a.save_doc(0, &ctx, false);
    settle(&mut h);
    let a = app(&mut h);
    assert!(!a.doc().dirty(), "saved");
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(bytes, bikecraft_host::project::save(a.doc().history.document()));

    // Reopen it in a second tab (close the first so the path is not already open).
    a.close_doc(0);
    open_file(&mut h, Purpose::Project, path);
    let a = app(&mut h);
    assert_eq!(a.docs.len(), 1);
    assert_eq!(a.doc().history.revision(), edited, "the saved file reopens identical");
    assert!(!a.doc().dirty());
}

#[test]
fn a_save_that_finishes_after_more_edits_leaves_them_unsaved() {
    let mut h = harness();
    app(&mut h).open_sample();
    settle(&mut h);
    let a = app(&mut h);
    let rev0 = a.doc().history.revision().to_string();
    #[cfg(target_family = "wasm")]
    let bytes = bikecraft_host::project::save(a.doc().history.document());
    let reach = a.doc().drawing.reach;
    let next = a.engine.set_geometry(&a.doc().document, &[("reach", reach + 3.0)]).unwrap();
    a.commit(next, "params", "A");
    let id = a.doc().id;
    a.tx.send(Msg::Saved {
        doc: id,
        request: 0,
        label: "x.json".into(),
        path: None,
        revision: rev0,
        pending: false,

        #[cfg(target_family = "wasm")]
        bytes,
    })
    .unwrap();
    settle(&mut h);
    assert!(app(&mut h).doc().dirty());
}

#[test]
fn bad_project_files_are_refused_with_studio_messages() {
    let mut h = harness();
    let path = scratch("broken.json");
    std::fs::write(&path, b"{ not json").unwrap();
    open_file(&mut h, Purpose::Project, path);
    let a = app(&mut h);
    assert!(a.docs.is_empty());
    let it = bikecraft_egui::i18n::Lang::It;
    assert!(a.toasts.iter().any(|t| t.text.contains(it.t("project.badJson"))), "{:?}", a.toasts);
}

/// The frame reference reads an imported document's own numbers, as its review did.
/// The ground reference (list, drawing, sheet) differs when the axles are not level.
fn assert_frame_readings_are_the_documents(a: &BikeCraftApp) {
    let doc = a.doc();
    for key in ["reach", "stack", "head_angle", "seat_angle", "chainstay", "bb_drop"] {
        let shown = Engine::field_value(&doc.drawing, key, true).unwrap();
        let stored = bikecraft_egui::engine::geometry(&doc.document)[key].as_f64().unwrap_or_else(|| panic!("{key} not stored"));
        assert!((shown - stored).abs() < 1e-6, "{key}: drawn {shown}, imported {stored}");
    }
}

/// An imported row can show the sample bike's numbers because the example table
/// holds the sample's values. A second row with another Reach tells them apart.
#[test]
fn csv_rows_are_drawn_and_exported_from_their_own_values() {
    use bikecraft_egui::forms::esporta;
    use bikecraft_presentation::standard_dimensions::readings;
    let mut h = harness();
    app(&mut h).open_sample();
    open_file(&mut h, Purpose::Csv, repo().join("examples/geometry-table-multi.csv"));
    app(&mut h).accept_import();
    let a = app(&mut h);
    assert_eq!(a.docs.len(), 3);
    // Ground: the nominal tyres differ, so the frame sits about 0.6 degrees pitched.
    for (tab, ground, printed) in [(1, 375.33, "375,3"), (2, 395.46, "395,5")] {
        a.switch_to(tab);
        assert_frame_readings_are_the_documents(a);
        let listed = readings(&a.doc().drawing.scene).into_iter().find(|r| r.id == "reach").unwrap().value;
        assert!((listed - ground).abs() < 0.01, "list and drawing: {listed}");
        a.open_command("export_svg");
        let svg = String::from_utf8(esporta::encode(a, "download_svg").unwrap().bytes).unwrap();
        assert!(svg.contains(printed), "the sheet lacks Reach {printed}");
        a.close_panel();
    }
}

#[test]
fn bcad_import_reviews_then_opens_unsaved() {
    let mut h = harness();
    let fixture = repo().join("tests/fixtures/core_contract/v1/bcad_geometry.bcad");
    open_file(&mut h, Purpose::Bcad, fixture);
    let a = app(&mut h);
    let review = a.import_review.as_ref().expect("review shown");
    let imported = review.result.as_ref().expect("imported");
    assert!(imported.rows.len() >= 8, "{:?}", imported.rows);
    assert!(imported.notes.len() >= 3, "{:?}", imported.notes);
    assert!(imported.name.contains("15.0"), "{}", imported.name);
    // Another preset re-runs the import.
    let file = review.file.clone();
    let text = match &review.source {
        bikecraft_egui::app::ImportSource::Bcad { text, .. } => text.clone(),
        _ => unreachable!(),
    };
    a.review_bcad(file, text, "gravel".into());
    match &a.import_review.as_ref().unwrap().source {
        bikecraft_egui::app::ImportSource::Bcad { preset, .. } => assert_eq!(preset, "gravel"),
        _ => unreachable!(),
    }
    a.accept_import();
    assert!(a.import_review.is_none());
    assert_eq!(a.docs.len(), 1);
    assert_frame_readings_are_the_documents(a);
    assert!(a.doc().dirty(), "imported projects open unsaved, as in Studio");
    assert_eq!(a.doc().history.steps()[0].kind, "imported");
    assert!((a.doc().drawing.geometry["head_angle"].as_f64().unwrap() - 73.0).abs() < 1e-9);
    assert_eq!(a.doc().document["origin_format"], "bikecad_bcad");
}

/// A level BikeCAD bike is drawn level: its own fork, lower stack and head tube
/// are read, so the values against the ground are the file's.
#[test]
fn a_level_bcad_bike_shows_the_files_values() {
    let mut h = harness();
    open_file(&mut h, Purpose::Bcad, repo().join("crates/bikecraft-host/tests/fixtures/bcad/level-fork.bcad"));
    app(&mut h).accept_import();
    let a = app(&mut h);
    let drawing = &a.doc().drawing;
    for (key, file) in [("reach", 380.0), ("stack", 571.0), ("head_angle", 72.0), ("bb_drop", 72.0)] {
        let ground = Engine::field_value(drawing, key, false).unwrap();
        assert!((ground - file).abs() < 0.1, "{key}: shown {ground}, file {file}");
    }
}

/// Unequal wheels: the front centre stays the file's straight number, the row says
/// so, and the default project name is in the interface's language.
#[test]
fn an_unconverted_front_centre_is_named_straight_and_the_project_name_is_translated() {
    let mut h = harness();
    app(&mut h).settings.lang = Lang::Fr;
    let fixture = repo().join("crates/bikecraft-host/tests/fixtures/bcad/level-fork.bcad");
    let text = std::fs::read_to_string(fixture)
        .unwrap()
        .replace("measure style\">3<", "measure style\">1<")
        .replace("Wheel diameter front\">680<", "Wheel diameter front\">700<");
    let path = scratch("straight.bcad");
    std::fs::write(&path, text).unwrap();
    open_file(&mut h, Purpose::Bcad, path);
    let labels = dialog_labels(&h);
    assert!(labels.iter().any(|l| l.contains("Distance directe à l’axe avant")), "{labels:?}");
    let a = app(&mut h);
    let review = a.import_review.as_ref().unwrap().result.as_ref().ok().unwrap();
    assert!(review.rows.iter().any(|r| r.field.as_deref() == Some("front_center_straight")), "{:?}", review.rows);
    assert!(review.name.ends_with("Projet BCAD"), "{}", review.name);
    a.accept_import();
    assert_eq!(a.doc().name(Lang::Fr), "Projet BCAD");
}

#[test]
fn bcad_errors_and_bikegeocalc_links_are_reviewed() {
    let mut h = harness();
    let path = scratch("bad.bcad");
    std::fs::write(&path, "<properties><entry key=\"Head angle\">NaN</entry></properties>").unwrap();
    open_file(&mut h, Purpose::Bcad, path);
    let a = app(&mut h);
    let err = a.import_review.as_ref().unwrap().result.as_ref().err().cloned().unwrap();
    assert!(err.contains("Head angle"), "{err}");
    a.import_review = None;
    let link = std::fs::read_to_string(repo().join("tests/fixtures/bikegeocalc/road.url")).unwrap();
    a.review_bikegeocalc(bikecraft_host::bikegeocalc::Source::Link, "link".into(), &link);
    let imported = a.import_review.as_ref().unwrap().result.as_ref().unwrap();
    assert!(imported.rows.len() >= 6);
    a.accept_import();
    assert_eq!(a.docs.len(), 1);
    assert_frame_readings_are_the_documents(a);
    assert!(a.doc().dirty());
}

/// Whether `r` lies in the project tree (left of 320 pt, under the ribbon), where
/// the ribbon's tabs may carry the same label ("Tubi").
fn in_tree_area(r: egui::Rect) -> bool {
    r.left() < 320.0 && r.top() > 150.0
}

/// The node of `label` inside the project tree.
fn tree_node<'a>(h: &'a Harness<'static, State>, label: &'a str) -> egui_kittest::Node<'a> {
    h.get_all_by_label(label).find(|n| in_tree_area(n.rect())).unwrap_or_else(|| panic!("no tree node {label}"))
}

/// A second click on an open tube's tree row keeps its panel and its highlight.
#[test]
fn clicking_the_open_tubes_row_again_keeps_its_highlight() {
    let mut h = harness();
    app(&mut h).open_sample();
    settle(&mut h);
    let a = app(&mut h);
    let lang = a.lang();
    let units = a.settings.units;
    let part = &a.doc().drawing.parts[0];
    let id = part.id.clone();
    let row = format!(
        "{} {} {}",
        bikecraft_egui::workspace::part_label(lang, &a.tubes(), &part.id),
        units.format(part.length.expect("tube length"), lang),
        units.suffix()
    );
    for round in 0..2 {
        // The head tube measurement above reads the same as the tube: the tube's row is the later one.
        h.get_all_by_label(&row).rfind(|n| in_tree_area(n.rect())).expect("tube row").click();
        settle(&mut h);
        let a = app(&mut h);
        assert_eq!(a.doc().selected.as_deref(), Some(id.as_str()), "click {round}: highlighted");
        assert!(a.panel().is_some_and(|p| p.cmd == "dimension"), "click {round}: the tube's panel is open");
    }
    // With no panel open, a click on a selected tube's row still deselects it.
    app(&mut h).close_panel();
    app(&mut h).doc_mut().selected = Some(id.clone());
    h.get_all_by_label(&row).rfind(|n| in_tree_area(n.rect())).expect("tube row").click();
    settle(&mut h);
    assert_eq!(app(&mut h).doc().selected, None, "no panel: the second click deselects");
}

/// The same for a stays panel: its stay's own row keeps the highlight and the panel.
#[test]
fn clicking_an_open_stays_row_keeps_its_highlight() {
    let mut h = harness();
    app(&mut h).open_sample();
    settle(&mut h);
    let a = app(&mut h);
    let (lang, units) = (a.lang(), a.settings.units);
    let part = a.doc().drawing.parts.iter().find(|p| p.id == "chainstay_drive").expect("chainstay_drive part").clone();
    let row = format!(
        "{} {} {}",
        bikecraft_egui::workspace::part_label(lang, &a.tubes(), &part.id),
        units.format(part.length.expect("stay length"), lang),
        units.suffix()
    );
    app(&mut h).open_command("chainstays");
    settle(&mut h);
    assert_eq!(app(&mut h).doc().selected.as_deref(), Some("chainstay_drive"));
    // The row is below the fold of the tall tree: scroll it into view first.
    h.get_all_by_label(&row).find(|n| in_tree_area(n.rect())).expect("stay row").scroll_to_me();
    settle(&mut h);
    h.get_all_by_label(&row).find(|n| in_tree_area(n.rect())).expect("stay row").click();
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.doc().selected.as_deref(), Some("chainstay_drive"), "highlighted still");
    assert!(a.panel().is_some_and(|p| p.cmd == "chainstays"), "the stays panel stays open");
    // With no panel open, a click on the selected stay's row still deselects it.
    app(&mut h).close_panel();
    app(&mut h).doc_mut().selected = Some("chainstay_drive".into());
    settle(&mut h);
    h.get_all_by_label(&row).find(|n| in_tree_area(n.rect())).expect("stay row").scroll_to_me();
    settle(&mut h);
    h.get_all_by_label(&row).find(|n| in_tree_area(n.rect())).expect("stay row").click();
    settle(&mut h);
    assert_eq!(app(&mut h).doc().selected, None, "no panel: the click deselects");
}

#[test]
fn tree_groups_collapse_and_expand_per_tab() {
    let mut h = harness();
    app(&mut h).open_sample();
    settle(&mut h);
    let a = app(&mut h);
    let lang = a.lang();
    let units = a.settings.units;
    let part = &a.doc().drawing.parts[0];
    let row = format!(
        "{} {} {}",
        bikecraft_egui::workspace::part_label(lang, &a.tubes(), &part.id),
        units.format(part.length.expect("tube length"), lang),
        units.suffix()
    );
    let (tubes, dimensions) = (lang.t("tubes").to_string(), lang.t("dimensions.ground").to_string());
    // A reading may share the tube row's text, so count the rows in the tree.
    let in_tree = |h: &Harness<'static, State>| h.query_all_by_label(&row).filter(|n| in_tree_area(n.rect())).count();
    let shown = in_tree(&h);
    assert!(shown >= 1, "tube rows start shown");

    // The header collapses its group and expands it again.
    tree_node(&h, &tubes).click();
    settle(&mut h);
    assert!(app(&mut h).doc().tree_closed.contains("tubes"));
    assert_eq!(in_tree(&h), shown - 1, "the tube row is hidden");
    tree_node(&h, &tubes).click();
    settle(&mut h);
    assert!(app(&mut h).doc().tree_closed.is_empty());
    assert_eq!(in_tree(&h), shown, "the tube row is back");

    // The readings' eye on the Dimensions header does not toggle the group.
    let shown = app(&mut h).settings.readings;
    tree_node(&h, lang.t(if shown { "readings_hide" } else { "readings_show" })).click();
    settle(&mut h);
    assert_ne!(app(&mut h).settings.readings, shown);
    assert!(app(&mut h).doc().tree_closed.is_empty());
    tree_node(&h, &dimensions).click();
    settle(&mut h);
    assert!(app(&mut h).doc().tree_closed.contains("dimensions"));

    // The state belongs to the project tab.
    app(&mut h).open_sample();
    settle(&mut h);
    assert_eq!(app(&mut h).docs.len(), 2);
    assert!(app(&mut h).doc().tree_closed.is_empty(), "a new tab starts expanded");
    app(&mut h).active = 0;
    settle(&mut h);
    assert!(app(&mut h).doc().tree_closed.contains("dimensions"), "the first tab keeps its state");
}

/// #198: CSV geometry tables are reachable from Frame → Import geometry, the Start
/// import menu, the File menu and the command search, and import with the core's
/// mapping presets, explicit units and batch rows.
#[test]
fn csv_import_reviews_rows_and_units_then_opens_each_row() {
    use bikecraft_egui::app::{CsvPreset, ImportSource};
    let mut h = harness();
    // Every entry point names the CSV route.
    assert!(bikecraft_egui::commands::find("import_csv").is_some(), "command table");
    let hits = bikecraft_egui::commands::search("csv", bikecraft_egui::i18n::Lang::En, 8);
    assert!(
        hits.iter().any(|hit| matches!(hit, bikecraft_egui::commands::Hit::Command(c) if c.id == "import_csv")),
        "command search finds the CSV import"
    );
    app(&mut h).open_sample();
    settle(&mut h);
    app(&mut h).open_command("import_geometry");
    settle(&mut h);
    let form = app(&mut h).form().expect("import panel");
    assert!(form.field("csv").is_some(), "Frame → Import geometry offers the CSV table");
    app(&mut h).close_panel();
    app(&mut h).docs.clear();

    // A two-row table in millimetres: both rows open, each in its own tab.
    open_file(&mut h, Purpose::Csv, repo().join("examples/geometry-table-multi.csv"));
    let a = app(&mut h);
    let review = a.import_review.as_ref().expect("review shown");
    let ImportSource::Csv(csv) = &review.source else { panic!("CSV review") };
    assert_eq!(csv.models.len(), 2);
    assert_eq!(csv.chosen.len(), 2, "every row starts chosen");
    assert!(matches!(csv.preset, CsvPreset::Builtin("geometry-table-v1")));
    let imported = review.result.as_ref().expect("imported");
    assert_eq!(imported.rows.len(), 8, "{:?}", imported.rows);
    assert!(imported.notes.iter().any(|n| n.contains("mm")), "the units are stated: {:?}", imported.notes);
    // The review dialog draws with both rows listed.
    settle(&mut h);
    assert!(h.query_by_label("Apri 2 progetti").is_some(), "the batch button names the rows");
    app(&mut h).show_csv_model(1);
    // Rows are numbered from 0 like the core's errors; the default name is not repeated.
    assert_eq!(app(&mut h).import_review.as_ref().unwrap().result.as_ref().unwrap().name, "Riga 1");
    app(&mut h).accept_import();
    let a = app(&mut h);
    assert_eq!(a.docs.len(), 2);
    for (i, row) in [0, 1].into_iter().enumerate() {
        let doc = &a.docs[i];
        assert_eq!(
            bikecraft_egui::project_windows::tab_name(doc, bikecraft_egui::i18n::Lang::It),
            format!("Geometria CSV importata — riga {row}")
        );
        assert_eq!(
            doc.name(bikecraft_egui::i18n::Lang::It),
            format!("Imported CSV geometry — row {row}"),
            "filenames keep the original name"
        );
    }
    let reach = |a: &BikeCraftApp, i: usize| a.docs[i].document["geometry"]["reach"].as_f64().unwrap();
    assert_eq!((reach(a, 0), reach(a, 1)), (382.0, 402.0));
    assert_eq!(a.docs[0].document["origin_format"], "tabular_csv");
    assert!(a.doc().dirty(), "imported projects open unsaved");

    // The same table in inches: read as millimetres it is refused, with inches it opens.
    let inches = scratch("geometry-inches.csv");
    std::fs::write(&inches, "Reach,Stack,HA,HT,SA,ST,CS,Drop\n15.04,23.62,69.5,6.1,74,19.69,16.54,3.35\n").unwrap();
    open_file(&mut h, Purpose::Csv, inches);
    let a = app(&mut h);
    assert!(a.import_review.as_ref().unwrap().result.is_err(), "inch values in a millimetre preset are out of range");
    settle(&mut h);
    let hint = bikecraft_egui::i18n::Lang::It.t("import.csvUnitHint").to_string();
    assert!(h.query_by_label(&hint).is_some(), "a refused table points at the unit choice");
    let a = app(&mut h);
    a.change_csv(|c| c.length = Some("in".into()));
    let review = a.import_review.as_ref().unwrap();
    let imported = review.result.as_ref().expect("inches import");
    assert!(imported.notes.iter().any(|n| n.contains(" in,") || n.contains(" in ")), "{:?}", imported.notes);
    a.accept_import();
    let reach = a.doc().document["geometry"]["reach"].as_f64().unwrap();
    assert!((reach - 382.016).abs() < 1e-9, "{reach}");
    assert_frame_readings_are_the_documents(a);
    assert_eq!(a.doc().document["evidence"]["reach"]["note"], "Input '15.04' in in; normalized to mm.");
}

#[test]
fn csv_custom_names_matching_the_default_keep_their_provenance() {
    let mut h = harness();
    let mut preset: serde_json::Value =
        serde_json::from_str(include_str!("../../../../examples/import-presets/geometry-table-v1.json")).unwrap();
    preset["name_column"] = serde_json::json!("Name");
    let csv = "Name,Reach,Stack,HA,HT,SA,ST,CS,Drop\nImported CSV geometry — row 0,382,600,69.5,155,74,500,420,85\nImported CSV geometry — row 1,402,600,69.5,155,74,500,420,85";
    let a = app(&mut h);
    let report = bikecraft_host::csv_import::import(csv, &preset, None, a.engine.resources()).unwrap();
    for result in report["results"].as_array().unwrap() {
        let row = result["row"].as_u64().unwrap();
        let name = format!("Imported CSV geometry — row {row}");
        assert_eq!(result["document"]["evidence"]["name"]["basis"], "imported");
        assert!(a.load(result["document"].clone(), None, "imported", false));
        let doc = a.doc();
        assert_eq!(doc.document["geometry"]["name"].as_str(), Some(name.as_str()));
        assert_eq!(bikecraft_egui::project_windows::tab_name(doc, bikecraft_egui::i18n::Lang::It), name);
        assert_eq!(doc.name(bikecraft_egui::i18n::Lang::It), name, "custom filenames stay verbatim");
    }
}

/// A file the core refuses is worded as any refusal, with the field and its limit,
/// in the reader's language: not the engine's text, not the general sentence.
#[test]
fn a_bcad_file_the_core_refuses_names_the_field_and_the_limit() {
    let fixture = repo().join("crates/bikecraft-host/tests/fixtures/bcad/level-fork.bcad");
    let text = std::fs::read_to_string(fixture).unwrap().replace("FCD textfield\">380<", "FCD textfield\">99999<");
    assert!(text.contains(">99999<"), "the fixture's reach moved");
    for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
        let mut h = harness();
        app(&mut h).settings.lang = lang;
        let path = scratch("refused.bcad");
        std::fs::write(&path, &text).unwrap();
        open_file(&mut h, Purpose::Bcad, path);
        let a = app(&mut h);
        let said = a.import_review.as_ref().unwrap().result.as_ref().err().cloned().unwrap_or_else(|| panic!("{lang:?}: accepted"));
        assert_ne!(said, lang.t("refusal.project"), "{lang:?}");
        assert!(said.chars().any(|c| c.is_ascii_digit()), "{lang:?}: no limit: {said}");
    }
}

fn harness_sized(size: Vec2, scale: f32, lang: Lang) -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(size).with_pixels_per_point(scale).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang, ..Settings::default() }, false));
            app.ui(ui);
        },
        None,
    );
    h.step();
    h
}

fn dialog_labels(h: &Harness<'static, State>) -> Vec<String> {
    h.query_all_by(|n| n.role() != egui::accesskit::Role::Alert)
        .filter_map(|n| {
            let a = n.accesskit_node();
            a.label().or_else(|| a.value())
        })
        .collect()
}

fn alert_texts(h: &Harness<'static, State>) -> Vec<String> {
    h.query_all_by(|n| n.role() == egui::accesskit::Role::Alert)
        .filter_map(|n| n.accesskit_node().label())
        .collect()
}

fn status_texts(h: &Harness<'static, State>) -> Vec<String> {
    h.query_all_by(|n| n.role() == egui::accesskit::Role::Status)
        .filter_map(|n| n.accesskit_node().label())
        .collect()
}

/// Tests 1-2 (+ extra item 1, findings 3 & 5): two-row CSV shows `In the file`, tilt sentence,
/// each row's own ground Reach (375.3 / 395.5), 1-decimal seat angle (73.4°), named row checkboxes,
/// and Chainstay stays single-value.
#[test]
fn import_review_csv_shows_in_file_and_ground_values_per_row() {
    let mut h = harness_sized(Vec2::new(1440.0, 900.0), 1.0, Lang::En);
    app(&mut h).open_sample();
    settle(&mut h);
    open_file(&mut h, Purpose::Csv, repo().join("examples/geometry-table-multi.csv"));
    let labels = dialog_labels(&h);
    assert!(labels.iter().any(|l| l == "In the file"), "{labels:?}");
    assert!(
        labels.iter().any(|l| l.contains("With both wheels on the ground, the front of the frame sits 0.63° higher than in the file.")),
        "{labels:?}"
    );
    assert!(labels.iter().any(|l| l.contains("Reach: 382 mm; Ground 375.3 mm")), "{labels:?}");
    assert!(labels.iter().any(|l| l.contains("Seat angle (chord): 74°; Ground 73.4°")), "{labels:?}");
    assert!(labels.iter().any(|l| l.contains("Direct chainstay length: 420 mm") && !l.contains("Ground")), "{labels:?}");
    let row_checks: Vec<Option<String>> = h
        .query_all_by(|n| n.role() == egui::accesskit::Role::CheckBox)
        .map(|n| n.accesskit_node().label())
        .collect();
    assert!(row_checks.iter().any(|l| l.as_deref() == Some("Row 0")), "row 0 checkbox needs accessible name: {row_checks:?}");
    assert!(row_checks.iter().any(|l| l.as_deref() == Some("Row 1")), "row 1 checkbox needs accessible name: {row_checks:?}");

    app(&mut h).show_csv_model(1);
    settle(&mut h);
    let labels = dialog_labels(&h);
    assert!(labels.iter().any(|l| l.contains("Reach: 402 mm; Ground 395.5 mm")), "{labels:?}");
    assert!(!labels.iter().any(|l| l.contains("382 mm")), "row 0 leaked into row 1: {labels:?}");
}

/// Test 5 (+ extra item 2): level BikeCAD has heading only; BikeCAD without fork tilts;
/// effective-top-tube.bcad tilts by ~0.91° and shows the sentence and ground values.
#[test]
fn import_review_bcad_level_without_fork_and_effective_top_tube() {
    let mut h = harness_sized(Vec2::new(1440.0, 900.0), 1.0, Lang::En);
    open_file(&mut h, Purpose::Bcad, repo().join("crates/bikecraft-host/tests/fixtures/bcad/level-fork.bcad"));
    let labels = dialog_labels(&h);
    assert!(labels.iter().any(|l| l == "In the file"), "{labels:?}");
    assert!(
        labels.iter().any(|l| l == "· — Axial fork length · FORK0L: 380 mm; Axle to crown 382.9 mm"),
        "FORK0L must name axial input and axle-to-crown output: {labels:?}"
    );
    assert!(!labels.iter().any(|l| l.contains("With both wheels on the ground")), "{labels:?}");
    assert!(!labels.iter().any(|l| l.contains("; Ground ")), "{labels:?}");

    // Fork types 1 and 2 plus zero rake (same number, distinct quantities).
    let raw = std::fs::read_to_string(repo().join("crates/bikecraft-host/tests/fixtures/bcad/level-fork.bcad")).unwrap();
    for (ft, rake, expected_a2c) in [("1", "47", "382.9 mm"), ("2", "47", "382.9 mm"), ("0", "0", "380 mm")] {
        let variant = raw
            .replace("<entry key=\"Fork type\">0</entry>", &format!("<entry key=\"Fork type\">{ft}</entry>"))
            .replace("<entry key=\"ForkLengthMeasurement0\">1</entry>", &format!("<entry key=\"ForkLengthMeasurement{ft}\">1</entry>"))
            .replace("<entry key=\"FORK0L\">380</entry>", &format!("<entry key=\"FORK{ft}L\">380</entry>"))
            .replace("<entry key=\"FORK0R\">47</entry>", &format!("<entry key=\"FORK{ft}R\">{rake}</entry>"));
        let p = scratch(&format!("fork-t{ft}-r{rake}.bcad"));
        std::fs::write(&p, variant).unwrap();
        open_file(&mut h, Purpose::Bcad, p);
        let labels = dialog_labels(&h);
        let want = format!("· — Axial fork length · FORK{ft}L: 380 mm; Axle to crown {expected_a2c}");
        assert!(labels.iter().any(|l| l == &want), "ft={ft} rake={rake}: missing {want:?} in {labels:?}");
    }

    // Just under threshold (680.25): no tilt sentence or Ground line; smaller front wheel (650): front sits lower.
    let under_path = scratch("under-eps.bcad");
    std::fs::write(&under_path, raw.replace("<entry key=\"Wheel diameter front\">680</entry>", "<entry key=\"Wheel diameter front\">680.25</entry>")).unwrap();
    open_file(&mut h, Purpose::Bcad, under_path);
    let labels = dialog_labels(&h);
    assert!(!labels.iter().any(|l| l.contains("With both wheels on the ground")), "just under threshold: {labels:?}");
    assert!(!labels.iter().any(|l| l.contains("; Ground ")), "just under threshold: {labels:?}");

    let down_path = scratch("front-lower.bcad");
    std::fs::write(&down_path, raw.replace("<entry key=\"Wheel diameter front\">680</entry>", "<entry key=\"Wheel diameter front\">650</entry>")).unwrap();
    open_file(&mut h, Purpose::Bcad, down_path);
    let labels = dialog_labels(&h);
    assert!(
        labels.iter().any(|l| l.contains("lower than in the file.")),
        "smaller front wheel must sit lower: {labels:?}"
    );

    // Mode-1 front centre converted from straight 595 mm -> Direct front-centre 595 mm; Horizontal front-centre 590.6 mm.
    let fc_path = scratch("fc-converted.bcad");
    let fc_bcad = raw
        .replace("<entry key=\"Top tube front center measure style\">3</entry>", "<entry key=\"Top tube front center measure style\">1</entry>")
        .replace("<entry key=\"FCD textfield\">380</entry>", "<entry key=\"FCD textfield\">595</entry>")
        .replace("<entry key=\"Stack\">571</entry>", "");
    std::fs::write(&fc_path, fc_bcad).unwrap();
    open_file(&mut h, Purpose::Bcad, fc_path);
    let labels = dialog_labels(&h);
    assert!(
        labels.iter().any(|l| l.contains("Direct front-centre · FCD textfield: 595 mm; Horizontal front-centre 590.6 mm")),
        "FCD must name direct input and horizontal output: {labels:?}"
    );

    // Without fork length, preset fork tilts the frame.
    let raw = std::fs::read_to_string(repo().join("crates/bikecraft-host/tests/fixtures/bcad/level-fork.bcad")).unwrap();
    let no_fork = raw.replace("<entry key=\"FORK0L\">380</entry>", "");
    assert_ne!(no_fork, raw, "FORK0L must be removed");
    let path = scratch("no-fork.bcad");
    std::fs::write(&path, no_fork).unwrap();
    open_file(&mut h, Purpose::Bcad, path);
    let labels = dialog_labels(&h);
    assert!(labels.iter().any(|l| l.contains("With both wheels on the ground")), "expected tilt without fork: {labels:?}");

    // effective-top-tube.bcad fixture opens pitched (0.11° on road);
    // verify the sentence and second values explain it without changing the conversion.
    open_file(&mut h, Purpose::Bcad, repo().join("crates/bikecraft-host/tests/fixtures/bcad/effective-top-tube.bcad"));
    let labels = dialog_labels(&h);
    assert!(labels.iter().any(|l| l.contains("With both wheels on the ground") && l.contains("0.11°")), "{labels:?}");
    assert!(labels.iter().any(|l| l.contains("Effective top tube · FCD textfield: 553 mm; Ground 553.3 mm")), "{labels:?}");
    assert!(labels.iter().any(|l| l.contains("Top tube angle · Top tube angle textfield: 7.9°; Ground 8.01°")), "{labels:?}");

    // ETT mode with every part read (dt3-bcad-check-2.md rows 6b / F-01): pitches -0.91°,
    // ground Reach 380.3 / Stack 559.2 where those rows are listed.
    let ett_all = scratch("ett-all-read.bcad");
    std::fs::write(
        &ett_all,
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<!DOCTYPE properties SYSTEM \"http://java.sun.com/dtd/properties.dtd\">\n",
            "<properties>",
            "<entry key=\"Head angle\">72</entry>",
            "<entry key=\"Top tube front center measure style\">0</entry>",
            "<entry key=\"FCD textfield\">553</entry>",
            "<entry key=\"Top tube angle textfield\">7.9</entry>",
            "<entry key=\"ST measure style\">1</entry>",
            "<entry key=\"Seat tube length\">515</entry>",
            "<entry key=\"Head tube length textfield\">150</entry>",
            "<entry key=\"Lower stack height\">10</entry>",
            "<entry key=\"Fork type\">0</entry>",
            "<entry key=\"ForkLengthMeasurement0\">1</entry>",
            "<entry key=\"FORK0L\">380</entry>",
            "<entry key=\"FORK0R\">47</entry>",
            "</properties>",
        ),
    )
    .unwrap();
    open_file(&mut h, Purpose::Bcad, ett_all);
    let labels = dialog_labels(&h);
    assert!(labels.iter().any(|l| l.contains("With both wheels on the ground") && l.contains("0.91°")), "{labels:?}");
    assert!(labels.iter().any(|l| l.contains("Head angle") && l.contains("; Ground 71.09°")), "{labels:?}");
    if let Some(reach) = labels.iter().find(|l| l.contains("Reach")) {
        assert!(reach.contains("; Ground 380.3 mm"), "{reach}");
    }
    if let Some(stack) = labels.iter().find(|l| l.contains("Stack")) {
        assert!(stack.contains("; Ground 559.2 mm"), "{stack}");
    }
    let solved = app(&mut h).import_review.as_ref().unwrap().result.as_ref().unwrap().document.clone();
    let normalized = app(&mut h).engine.normalize(&solved).expect("ett-all-read normalizes");
    let drawing = app(&mut h).engine.side(&normalized, "en").expect("ett-all-read draws");
    let reach = bikecraft_egui::engine::Engine::field_value(&drawing, "reach", false).expect("ground reach");
    let stack = bikecraft_egui::engine::Engine::field_value(&drawing, "stack", false).expect("ground stack");
    assert!((reach - 380.3).abs() < 0.1, "reach={reach}");
    assert!((stack - 559.2).abs() < 0.1, "stack={stack}");
}

/// Test 6: BikeGeoCalc calculated rows sit below `Calculated by BikeCraft`;
/// removing `headsetBottomStack` tilts and explains it.
#[test]
fn import_review_bikegeocalc_calculated_rows_and_headset_tilt() {
    let mut h = harness_sized(Vec2::new(1440.0, 900.0), 1.0, Lang::En);
    let raw = std::fs::read_to_string(repo().join("tests/fixtures/bikegeocalc/road.json")).unwrap();
    app(&mut h).review_bikegeocalc(bikecraft_host::bikegeocalc::Source::File, "road.json".into(), &raw);
    settle(&mut h);
    let labels = dialog_labels(&h);
    let calc_pos = labels.iter().position(|l| l == "Calculated by BikeCraft").expect("Calculated by BikeCraft heading");
    assert!(labels[calc_pos..].len() >= 3, "expected calculated rows below heading: {:?}", &labels[calc_pos..]);
    let in_file_pos = labels.iter().position(|l| l == "In the file").expect("In the file heading");
    assert!(calc_pos > in_file_pos, "calculated section must sit below file rows");
    for in_file in ["Reach", "Stack", "Head angle", "Seat angle", "Head tube length", "Direct chainstay length", "BB drop"] {
        assert!(labels[in_file_pos..calc_pos].iter().any(|l| l.contains(in_file)), "F2: {in_file} held by road.json must sit under In the file: {:?}", &labels[in_file_pos..calc_pos]);
    }
    for derived in ["Axle to crown", "Hoods from handlebar", "Saddle reference from bottom bracket", "Exposed length", "Fore–aft position"] {
        assert!(!labels[in_file_pos..calc_pos].iter().any(|l| l.contains(derived)), "{derived} must not sit under In the file: {:?}", &labels[in_file_pos..calc_pos]);
        assert!(labels[calc_pos..].iter().any(|l| l.contains(derived)), "{derived} should sit under Calculated by BikeCraft: {:?}", &labels[calc_pos..]);
    }
    // N1 + F4: signed angles live under In the file with the file's own sign and BikeCraft's opposite sign on line 2.
    assert!(
        labels[in_file_pos..calc_pos].iter().any(|l| l == "Angle · stemAngle: -7°; BikeCraft 7° (opposite sign)"),
        "N1: stemAngle must sit under In the file with BikeCraft 7° (opposite sign): {:?}",
        &labels[in_file_pos..calc_pos]
    );
    assert!(
        labels[in_file_pos..calc_pos].iter().any(|l| l == "Tilt · saddleAngle: -2°; BikeCraft 2° (opposite sign)"),
        "N1: saddleAngle must sit under In the file with BikeCraft 2° (opposite sign): {:?}",
        &labels[in_file_pos..calc_pos]
    );

    // N1 + S2: altered reach (390 vs coordinate-derived 382), prefixed with space + BOM (as core accepts).
    let mut conflict: serde_json::Value = serde_json::from_str(&raw).unwrap();
    conflict["reach"] = serde_json::json!(390);
    let bom_spaced = format!(" \u{feff}{conflict}");
    app(&mut h).review_bikegeocalc(bikecraft_host::bikegeocalc::Source::File, "road-conflict.json".into(), &bom_spaced);
    settle(&mut h);
    let cl = dialog_labels(&h);
    let c_in_file = cl.iter().position(|l| l == "In the file").expect("In the file heading");
    let c_calc = cl.iter().position(|l| l == "Calculated by BikeCraft").expect("Calculated by BikeCraft heading");
    assert!(
        cl[c_in_file..c_calc].iter().any(|l| l == "C — Reach · reach: 390 mm; BikeCraft 382 mm"),
        "N1+S2: space+BOM altered Reach must show BikeCraft 382 mm under In the file: {:?}",
        &cl[c_in_file..c_calc]
    );

    let mut json: serde_json::Value = serde_json::from_str(&raw).unwrap();
    json.as_object_mut().unwrap().remove("headsetBottomStack");
    app(&mut h).review_bikegeocalc(bikecraft_host::bikegeocalc::Source::File, "road-no-hs.json".into(), &json.to_string());
    settle(&mut h);
    let labels = dialog_labels(&h);
    assert!(labels.iter().any(|l| l.contains("With both wheels on the ground")), "missing headsetBottomStack should tilt: {labels:?}");
    assert!(labels.iter().any(|l| l.contains("Ground 73.8°")), "seat angle second line must use 1 decimal: {labels:?}");
    assert!(labels.iter().any(|l| l.contains("; Ground ")), "{labels:?}");
}

/// Tests 7, 8, 9 (+ extra item 3): disabled button reason line, accessible description,
/// screen-reader announcement, CSV reading error vs `chooseRow`, and bad previewed row with good chosen row.
#[test]
fn import_review_reason_announcement_and_csv_chosen_rules() {
    let mut h = harness_sized(Vec2::new(1440.0, 900.0), 1.0, Lang::En);
    // Unreadable .bcad: button grey, reason visible, accessible description set, Role::Alert announced.
    open_file(&mut h, Purpose::Bcad, repo().join("crates/bikecraft-host/tests/fixtures/bcad/error-bad-xml.bcad"));
    let expected = app(&mut h).import_review.as_ref().unwrap().result.as_ref().err().cloned().unwrap();
    let btn = h.get_by_role_and_label(egui::accesskit::Role::Button, "Use imported project");
    assert!(btn.accesskit_node().is_disabled());
    assert_eq!(btn.accesskit_node().description().as_deref(), Some(expected.as_str()));
    let shown_count = dialog_labels(&h).iter().filter(|l| l.as_str() == expected).count();
    assert_eq!(shown_count, 1, "unreadable error must appear once above buttons, got {shown_count}: {:?}", dialog_labels(&h));
    let matching_alerts = alert_texts(&h).into_iter().filter(|a| a.trim_end_matches('\u{200b}') == expected).count();
    assert_eq!(matching_alerts, 1, "alert announced once: {:?}", alert_texts(&h));

    // Unreadable CSV: reason is reading error, never chooseRow.
    let bad_csv = scratch("bad.csv");
    std::fs::write(&bad_csv, "Reach,Stack\nnot_a_number,600\n").unwrap();
    open_file(&mut h, Purpose::Csv, bad_csv);
    let csv_err = app(&mut h).import_review.as_ref().unwrap().result.as_ref().err().cloned().unwrap();
    assert!(!csv_err.contains("Choose at least one row"));
    let btn = h.get_by_role_and_label(egui::accesskit::Role::Button, "Use imported project");
    assert!(btn.accesskit_node().is_disabled());
    assert_eq!(btn.accesskit_node().description().as_deref(), Some(csv_err.as_str()));

    // Consecutive identical BikeGeoCalc refusal still changes Role::Alert.
    app(&mut h).review_bikegeocalc(bikecraft_host::bikegeocalc::Source::File, "bad.json".into(), "{broken");
    settle(&mut h);
    let first = alert_texts(&h).first().cloned().unwrap_or_default();
    assert!(!first.is_empty());
    app(&mut h).review_bikegeocalc(bikecraft_host::bikegeocalc::Source::File, "bad.json".into(), "{broken");
    settle(&mut h);
    let second = alert_texts(&h).first().cloned().unwrap_or_default();
    assert_ne!(first, second, "consecutive refusal should re-announce");

    // Multi-row CSV: none chosen -> disabled with chooseRow.
    open_file(&mut h, Purpose::Csv, repo().join("examples/geometry-table-multi.csv"));
    if let Some(bikecraft_egui::app::ImportSource::Csv(csv)) = app(&mut h).import_review.as_mut().map(|r| &mut r.source) {
        csv.chosen.clear();
    }
    settle(&mut h);
    let btn = h.get_by_role_and_label(egui::accesskit::Role::Button, "Use imported project");
    assert!(btn.accesskit_node().is_disabled());
    assert_eq!(btn.accesskit_node().description().as_deref(), Some("Choose at least one row."));
    let announced = status_texts(&h).into_iter().chain(alert_texts(&h)).filter(|t| t.trim_end_matches('\u{200b}') == "Choose at least one row.").count();
    assert_eq!(announced, 1, "chooseRow entry must be announced once: status={:?} alert={:?}", status_texts(&h), alert_texts(&h));
    // Settled frames keep the status without duplicating it.
    let entry_status = status_texts(&h);
    settle(&mut h);
    assert_eq!(status_texts(&h), entry_status, "settled frames must not re-announce chooseRow");
    // Recheck row 0 -> status clears.
    if let Some(bikecraft_egui::app::ImportSource::Csv(csv)) = app(&mut h).import_review.as_mut().map(|r| &mut r.source) {
        csv.chosen.insert(0);
    }
    settle(&mut h);
    assert!(
        status_texts(&h).iter().all(|s| s.trim_end_matches('\u{200b}') != "Choose at least one row."),
        "chooseRow status must clear when recovered: {:?}",
        status_texts(&h)
    );
    // Uncheck again -> re-announces once; Cancel -> clears.
    if let Some(bikecraft_egui::app::ImportSource::Csv(csv)) = app(&mut h).import_review.as_mut().map(|r| &mut r.source) {
        csv.chosen.clear();
    }
    settle(&mut h);
    assert!(
        status_texts(&h).iter().any(|s| s.trim_end_matches('\u{200b}') == "Choose at least one row."),
        "chooseRow must re-announce on re-entry: {:?}",
        status_texts(&h)
    );
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Cancel").click();
    settle(&mut h);
    assert!(
        status_texts(&h).iter().all(|s| s.trim_end_matches('\u{200b}') != "Choose at least one row."),
        "chooseRow status must clear on cancel: {:?}",
        status_texts(&h)
    );

    // S4: validated preset helper matching the picker's validate_preset contract.
    let make_preset = |name: &str, columns: serde_json::Value, vertical: bool| {
        let mut raw = serde_json::json!({
            "schema_version": 1,
            "name": name,
            "delimiter": ",",
            "decimal_mark": ".",
            "seat_angle_reference": "bb_to_seat_top_chord",
            "columns": columns,
        });
        if vertical {
            raw["layout"] = serde_json::json!("vertical");
            raw["label_column"] = serde_json::json!("label");
            raw["value_column"] = serde_json::json!("value");
            raw["unit_column"] = serde_json::json!("unit");
        }
        let valid = bikecraft_host::csv_import::validate_preset(&raw).expect("valid preset");
        bikecraft_egui::app::CsvPreset::File(format!("{name}.json"), valid)
    };

    // M2 + N2 + S4: 3-row tabular CSV (rows 0 and 1 bad with same sentence, row 2 good with explicit zero SSDrop).
    let mixed_preset = make_preset(
        "mixed",
        serde_json::json!({
            "Reach": {"field": "reach", "unit": "mm"},
            "Stack": {"field": "stack", "unit": "mm"},
            "HA": {"field": "head_angle", "unit": "deg"},
            "HT": {"field": "head_length", "unit": "mm"},
            "SA": {"field": "seat_angle", "unit": "deg"},
            "ST": {"field": "seat_length", "unit": "mm"},
            "CS": {"field": "chainstay", "unit": "mm"},
            "Drop": {"field": "bb_drop", "unit": "mm"},
            "Inset": {"field": "seat_joint_inset", "unit": "mm"},
            "SSDrop": {"field": "seat_stay_drop", "unit": "mm"}
        }),
        false,
    );
    let mixed_csv = "Reach,Stack,HA,HT,SA,ST,CS,Drop,Inset,SSDrop\n\
382,600,69.5,155,74,500,420,85,40,600\n\
382,600,69.5,155,74,500,420,85,40,600\n\
402,600,69.5,155,74,500,420,85,40,0\n";
    app(&mut h).review_csv(
        "mixed.csv".into(),
        bikecraft_egui::app::CsvImport {
            text: mixed_csv.into(),
            preset: mixed_preset,
            length: None,
            angle: None,
            models: Vec::new(),
            chosen: Default::default(),
            shown: 0,
        },
    );
    settle(&mut h);
    let bad_err = {
        let r = app(&mut h).import_review.as_ref().unwrap();
        let doc0 = match &r.source {
            bikecraft_egui::app::ImportSource::Csv(c) => c.models[0].document.clone(),
            _ => unreachable!(),
        };
        let err = app(&mut h).engine.normalize(&doc0).unwrap_err();
        app(&mut h).host_error(&err)
    };
    let row0_err = format!("Row 0: {bad_err}");
    let row1_err = format!("Row 1: {bad_err}");
    let btn = h.get_by_role_and_label(egui::accesskit::Role::Button, "Open 3 projects");
    assert!(!btn.accesskit_node().is_disabled(), "good chosen row 2 keeps Import enabled");
    assert!(dialog_labels(&h).iter().any(|l| l.contains(&bad_err)), "bad row refusal must show in body: {bad_err:?} in {:?}", dialog_labels(&h));
    // N2: previewing bad row 0 announces with row identity.
    assert!(
        alert_texts(&h).iter().any(|a| a.trim_end_matches('\u{200b}') == row0_err),
        "N2: bad row 0 preview must announce {row0_err:?}, got {:?}",
        alert_texts(&h)
    );
    // N2: bad row 0 -> bad row 1 (same bare error) announces Row 1 once; settled frame announces nothing.
    app(&mut h).show_csv_model(1);
    settle(&mut h);
    let alert_row1 = alert_texts(&h);
    assert!(
        alert_row1.iter().any(|a| a.trim_end_matches('\u{200b}') == row1_err),
        "N2: bad -> bad with same sentence must announce {row1_err:?}, got {alert_row1:?}"
    );
    settle(&mut h);
    assert_eq!(alert_texts(&h), alert_row1, "N2: settled frame must not re-announce");
    // N2: none ticked, good row 2 -> bad row 0 announces Row 0 alongside chooseRow status.
    if let Some(bikecraft_egui::app::ImportSource::Csv(csv)) = app(&mut h).import_review.as_mut().map(|r| &mut r.source) {
        csv.chosen.clear();
    }
    app(&mut h).show_csv_model(2);
    settle(&mut h);
    app(&mut h).show_csv_model(0);
    settle(&mut h);
    assert!(
        status_texts(&h).iter().any(|s| s.trim_end_matches('\u{200b}') == "Choose at least one row."),
        "N2: chooseRow status expected with no row ticked: {:?}",
        status_texts(&h)
    );
    assert!(
        alert_texts(&h).iter().any(|a| a.trim_end_matches('\u{200b}') == row0_err),
        "N2: bad preview with no row ticked must announce {row0_err:?}, got {:?}",
        alert_texts(&h)
    );
    // Switch preview to good row 2: explicit zero seat_stay_drop must show 0 mm, never "—".
    app(&mut h).show_csv_model(2);
    settle(&mut h);
    let r2_labels = dialog_labels(&h);
    assert!(!r2_labels.iter().any(|l| l.contains("Seatstay drop") && l.contains(": —")), "explicit 0 seat_stay_drop must not show dash: {r2_labels:?}");
    assert!(r2_labels.iter().any(|l| l.contains("Seatstay drop: 0 mm")), "explicit 0 seat_stay_drop must show 0 mm: {r2_labels:?}");
    // Good preview (row 2), ONLY bad row 0 ticked -> button disabled and reason names Row 0 (F5).
    if let Some(bikecraft_egui::app::ImportSource::Csv(csv)) = app(&mut h).import_review.as_mut().map(|r| &mut r.source) {
        csv.chosen.clear();
        csv.chosen.insert(0);
    }
    settle(&mut h);
    let btn = h.get_by_role_and_label(egui::accesskit::Role::Button, "Use imported project");
    assert!(btn.accesskit_node().is_disabled(), "only bad row selected must disable Import");
    assert_eq!(btn.accesskit_node().description().as_deref(), Some(row0_err.as_str()), "F5: reason must name Row 0");
    // Preview bad row 0 while ONLY row 0 is ticked -> one alert, shown once above buttons.
    app(&mut h).show_csv_model(0);
    settle(&mut h);
    let shown_count = dialog_labels(&h).iter().filter(|l| l.as_str() == row0_err).count();
    assert_eq!(shown_count, 1, "N2: same-row refusal must appear once above buttons, got {shown_count}");
    let matching_alerts = alert_texts(&h).into_iter().filter(|a| a.trim_end_matches('\u{200b}') == row0_err).count();
    assert_eq!(matching_alerts, 1, "N2: same-row refusal must produce one alert");
    assert!(!dialog_labels(&h).iter().any(|l| l.contains("; Ground ")), "bad previewed row shows no second values");
    // Tick row 0 and row 2, press real Import button -> exact opened tab count, ground reading, exact toast.
    let docs_before = app(&mut h).docs.len();
    if let Some(bikecraft_egui::app::ImportSource::Csv(csv)) = app(&mut h).import_review.as_mut().map(|r| &mut r.source) {
        csv.chosen.clear();
        csv.chosen.insert(0);
        csv.chosen.insert(2);
    }
    settle(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Open 2 projects").click();
    settle(&mut h);
    assert!(app(&mut h).import_review.is_none(), "Import closes dialog");
    assert_eq!(app(&mut h).docs.len(), docs_before + 1, "S4: only valid row 2 must open");
    let opened_doc = app(&mut h).doc().document.clone();
    let opened_drawing = app(&mut h).engine.side(&opened_doc, "en").expect("opened row 2 draws");
    let opened_reach = bikecraft_egui::engine::Engine::field_value(&opened_drawing, "reach", false).expect("opened reach");
    assert!((opened_reach - 395.5).abs() < 0.1, "S4: opened ground reach expected 395.5, got {opened_reach}");
    assert!(
        app(&mut h).toasts.iter().any(|t| t.kind == bikecraft_egui::app::ToastKind::Error && t.text == bad_err),
        "S4: exact failed-row toast {bad_err:?} expected in {:?}",
        app(&mut h).toasts.iter().map(|t| (&t.kind, &t.text)).collect::<Vec<_>>()
    );

    // M2 vertical CSV explicit zero seat_stay_drop (validated preset).
    let v_preset = make_preset(
        "vertical",
        serde_json::json!({
            "Reach": {"field": "reach", "unit": "mm"},
            "Stack": {"field": "stack", "unit": "mm"},
            "HA": {"field": "head_angle", "unit": "deg"},
            "HT": {"field": "head_length", "unit": "mm"},
            "SA": {"field": "seat_angle", "unit": "deg"},
            "ST": {"field": "seat_length", "unit": "mm"},
            "CS": {"field": "chainstay", "unit": "mm"},
            "Drop": {"field": "bb_drop", "unit": "mm"},
            "SSDrop": {"field": "seat_stay_drop", "unit": "mm"}
        }),
        true,
    );
    let v_csv = "label,value,unit\nReach,382,mm\nStack,600,mm\nHA,69.5,°\nHT,155,mm\nSA,74,°\nST,500,mm\nCS,420,mm\nDrop,85,mm\nSSDrop,0,mm\n";
    app(&mut h).review_csv(
        "vertical.csv".into(),
        bikecraft_egui::app::CsvImport {
            text: v_csv.into(),
            preset: v_preset,
            length: None,
            angle: None,
            models: Vec::new(),
            chosen: Default::default(),
            shown: 0,
        },
    );
    settle(&mut h);
    let v_labels = dialog_labels(&h);
    assert!(v_labels.iter().any(|l| l.contains("Seatstay drop: 0 mm")), "vertical explicit 0 must show 0 mm: {v_labels:?}");

    // S3: short CSV refusal sits above the unit hint on 390x844 phone.
    let mut hp = harness_sized(Vec2::new(390.0, 844.0), 1.0, Lang::En);
    let bad_csv_s3 = scratch("bad-s3.csv");
    std::fs::write(&bad_csv_s3, "Reach,Stack\nnot_a_number,600\n").unwrap();
    open_file(&mut hp, Purpose::Csv, bad_csv_s3);
    let s3_err = app(&mut hp).import_review.as_ref().unwrap().result.as_ref().err().cloned().unwrap();
    let s3_labels = dialog_labels(&hp);
    let s3_err_idx = s3_labels.iter().position(|l| l == &s3_err).expect("S3 short error label");
    let s3_hint_idx = s3_labels.iter().position(|l| l.contains("inches or cm")).expect("S3 unit hint");
    assert!(s3_err_idx < s3_hint_idx, "S3: short refusal must stand above unit hint: err={s3_err_idx} hint={s3_hint_idx}");

    // M3 + S4: very long refusal (8 x ~500-char absent column names) on 390x844 phone keeps buttons on screen,
    // shows BOTH shortened ellipsis summary above buttons AND full text inside scrolling body.
    let long_name = |i: usize| format!("col{i} {}", "very long column name ".repeat(22));
    let long_preset = make_preset(
        "long",
        serde_json::json!({
            long_name(0): {"field": "reach", "unit": "mm"},
            long_name(1): {"field": "stack", "unit": "mm"},
            long_name(2): {"field": "head_angle", "unit": "deg"},
            long_name(3): {"field": "head_length", "unit": "mm"},
            long_name(4): {"field": "seat_angle", "unit": "deg"},
            long_name(5): {"field": "seat_length", "unit": "mm"},
            long_name(6): {"field": "chainstay", "unit": "mm"},
            long_name(7): {"field": "bb_drop", "unit": "mm"}
        }),
        false,
    );
    app(&mut hp).review_csv(
        "long-err.csv".into(),
        bikecraft_egui::app::CsvImport {
            text: std::fs::read_to_string(repo().join("examples/geometry-table-multi.csv")).unwrap(),
            preset: long_preset,
            length: None,
            angle: None,
            models: Vec::new(),
            chosen: Default::default(),
            shown: 0,
        },
    );
    settle(&mut hp);
    let p_bounds = hp.ctx.content_rect();
    let full_err = app(&mut hp).import_review.as_ref().unwrap().result.as_ref().err().cloned().unwrap();
    assert!(full_err.len() > 3000, "expected huge error, got len={}", full_err.len());
    let btn_top = hp.get_by_role_and_label(egui::accesskit::Role::Button, "Use imported project").rect().top();
    let long_nodes: Vec<(egui::accesskit::Role, f32, f32, usize)> = hp
        .query_all_by(|n| {
            n.role() != egui::accesskit::Role::Alert
                && n.role() != egui::accesskit::Role::Button
                && n.label().or_else(|| n.value()).is_some_and(|l| l.len() > 200)
        })
        .map(|n| {
            let a = n.accesskit_node();
            (a.role(), n.rect().top(), n.rect().height(), a.label().or_else(|| a.value()).unwrap().len())
        })
        .collect();
    assert!(
        long_nodes.iter().any(|&(_, top, hgt, len)| len == full_err.len() && hgt < 120.0 && top < btn_top),
        "S4: capped summary label must sit above buttons (btn_top={btn_top}, full_len={}): {long_nodes:?}",
        full_err.len()
    );
    assert!(
        long_nodes.iter().any(|&(_, _, hgt, len)| len == full_err.len() && hgt > 120.0),
        "S4: full refusal text must be present in scrolling body (full_len={}): {long_nodes:?}",
        full_err.len()
    );
    for label in ["Use imported project", "Cancel"] {
        let b = hp.get_by_role_and_label(egui::accesskit::Role::Button, label);
        assert!(p_bounds.expand(1.5).contains_rect(b.rect()), "button {label} ({:?}) pushed off phone {p_bounds:?}", b.rect());
        if label == "Use imported project" {
            assert!(b.accesskit_node().is_disabled());
            assert_eq!(b.accesskit_node().description().as_deref(), Some(full_err.as_str()));
        }
    }
    assert!(alert_texts(&hp).iter().any(|a| a.trim_end_matches('\u{200b}') == full_err), "full error must still be announced");

    // S1: 40 ticked failing rows cache all failures in ImportReview::ref_cache (validated preset);
    // a settled frame performs 0 additional solves.
    let mut rows_40 = String::from("Reach,Stack,HA,HT,SA,ST,CS,Drop,Inset,SSDrop\n");
    for i in 0..40 {
        rows_40.push_str(&format!("{},600,69.5,155,74,500,420,85,40,600\n", 370 + i));
    }
    let fail40_preset = make_preset(
        "fail40",
        serde_json::json!({
            "Reach": {"field": "reach", "unit": "mm"},
            "Stack": {"field": "stack", "unit": "mm"},
            "HA": {"field": "head_angle", "unit": "deg"},
            "HT": {"field": "head_length", "unit": "mm"},
            "SA": {"field": "seat_angle", "unit": "deg"},
            "ST": {"field": "seat_length", "unit": "mm"},
            "CS": {"field": "chainstay", "unit": "mm"},
            "Drop": {"field": "bb_drop", "unit": "mm"},
            "Inset": {"field": "seat_joint_inset", "unit": "mm"},
            "SSDrop": {"field": "seat_stay_drop", "unit": "mm"}
        }),
        false,
    );
    app(&mut h).review_csv(
        "fail40.csv".into(),
        bikecraft_egui::app::CsvImport {
            text: rows_40,
            preset: fail40_preset,
            length: None,
            angle: None,
            models: Vec::new(),
            chosen: Default::default(),
            shown: 0,
        },
    );
    settle(&mut h);
    let solves_after_open = app(&mut h).import_review.as_ref().unwrap().ref_cache.solves;
    assert_eq!(solves_after_open, 40, "all 40 failing rows solved once on open");
    settle(&mut h);
    let solves_after_settle = app(&mut h).import_review.as_ref().unwrap().ref_cache.solves;
    assert_eq!(solves_after_settle, solves_after_open, "settled frame must perform 0 solves");

    // F3: CSV in cm places the units-read note directly under "In the file", not at the bottom.
    app(&mut h).review_csv(
        "cm.csv".into(),
        bikecraft_egui::app::CsvImport {
            text: "Reach,Stack,HA,HT,SA,ST,CS,Drop\n38.2,60.0,69.5,15.5,74,50.0,42.0,8.5\n".into(),
            preset: bikecraft_egui::app::CsvPreset::Builtin(bikecraft_host::csv_import::BUILTIN[0].0),
            length: Some("cm".into()),
            angle: None,
            models: Vec::new(),
            chosen: Default::default(),
            shown: 0,
        },
    );
    settle(&mut h);
    let cm_labels = dialog_labels(&h);
    let in_file_idx = cm_labels.iter().position(|l| l == "In the file").expect("In the file heading");
    let note_idx = cm_labels.iter().position(|l| l.contains("lengths cm")).expect("cm unit note");
    let reach_idx = cm_labels.iter().position(|l| l.contains("Reach: 382 mm")).expect("Reach row");
    assert!(in_file_idx < note_idx && note_idx < reach_idx, "F3: cm note must sit right under In the file: in_file={in_file_idx} note={note_idx} reach={reach_idx}");
    assert!(!cm_labels[reach_idx..].iter().any(|l| l.contains("lengths cm")), "cm unit note must not repeat at bottom: {:?}", &cm_labels[reach_idx..]);

    // Single unsolvable .bcad file: button grey, reason line visible, alert announced.
    let unsolvable_bcad = scratch("unsolvable.bcad");
    let raw_bcad = std::fs::read_to_string(repo().join("crates/bikecraft-host/tests/fixtures/bcad/level-fork.bcad")).unwrap();
    std::fs::write(&unsolvable_bcad, raw_bcad.replace("<entry key=\"FCD textfield\">380</entry>", "<entry key=\"FCD textfield\">99999</entry>")).unwrap();
    open_file(&mut h, Purpose::Bcad, unsolvable_bcad);
    settle(&mut h);
    let solve_err = app(&mut h).import_review.as_ref().unwrap().result.as_ref().err().cloned().expect("unsolvable bcad refused");
    let btn = h.get_by_role_and_label(egui::accesskit::Role::Button, "Use imported project");
    assert!(btn.accesskit_node().is_disabled());
    assert_eq!(btn.accesskit_node().description().as_deref(), Some(solve_err.as_str()));
    assert!(alert_texts(&h).iter().any(|a| a.trim_end_matches('\u{200b}') == solve_err), "{:?}", alert_texts(&h));
}

/// Test 10: preset, unit, row and file changes each recompute.
#[test]
fn import_review_recomputes_on_preset_unit_row_and_file_change() {
    let mut h = harness_sized(Vec2::new(1440.0, 900.0), 1.0, Lang::En);
    open_file(&mut h, Purpose::Csv, repo().join("examples/geometry-table-multi.csv"));
    let row0 = dialog_labels(&h);
    assert!(row0.iter().any(|l| l.contains("Ground 375.3 mm")), "{row0:?}");

    app(&mut h).show_csv_model(1);
    settle(&mut h);
    let row1 = dialog_labels(&h);
    assert!(row1.iter().any(|l| l.contains("Ground 395.5 mm")), "{row1:?}");

    app(&mut h).settings.units = bikecraft_egui::settings::Units::Inches;
    settle(&mut h);
    let inches = dialog_labels(&h);
    assert!(inches.iter().any(|l| l.contains("15.83 in") && l.contains("Ground 15.57 in")), "primary and Ground must both use inches: {inches:?}");

    app(&mut h).settings.units = bikecraft_egui::settings::Units::Millimetres;
    open_file(&mut h, Purpose::Bcad, repo().join("crates/bikecraft-host/tests/fixtures/bcad/effective-top-tube.bcad"));
    let road = dialog_labels(&h);
    let r = app(&mut h).import_review.as_ref().unwrap();
    let (file, text) = match &r.source {
        bikecraft_egui::app::ImportSource::Bcad { text, .. } => (r.file.clone(), text.clone()),
        _ => unreachable!(),
    };
    app(&mut h).review_bcad(file, text, "gravel".into());
    settle(&mut h);
    let gravel = dialog_labels(&h);
    assert_ne!(
        road.iter().find(|l| l.contains("With both wheels on the ground")),
        gravel.iter().find(|l| l.contains("With both wheels on the ground")),
        "preset change should recompute tilt"
    );
}

/// Extra item 5: Escape on the dialog's drop-down keeps focus on that drop-down.
#[test]
fn import_review_escape_keeps_focus_on_dropdown() {
    for (purpose, path) in [
        (Purpose::Bcad, repo().join("crates/bikecraft-host/tests/fixtures/bcad/level-fork.bcad")),
        (Purpose::Csv, repo().join("examples/geometry-table-multi.csv")),
    ] {
        let mut h = harness_sized(Vec2::new(1440.0, 900.0), 1.0, Lang::En);
        open_file(&mut h, purpose, path);
        fn dialog_combo<'a>(h: &'a Harness<'static, State>) -> egui_kittest::Node<'a> {
            h.query_all_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.label().as_deref() != Some("Interface language"))
                .next()
                .expect("dialog combobox")
        }
        dialog_combo(&h).click();
        settle(&mut h);
        h.key_press(egui::Key::Escape);
        settle(&mut h);
        assert!(app(&mut h).import_review.is_some(), "{purpose:?}: dialog must stay open");
        assert!(dialog_combo(&h).is_focused(), "{purpose:?}: focus must stay on combobox");
    }
}

/// Test 11: six languages x four sizes x 100/150% fit without overflow; buttons stay on screen at 563x260.
#[test]
fn import_review_fits_six_languages_four_sizes_and_scales() {
    let fixture = repo().join("crates/bikecraft-host/tests/fixtures/bcad/effective-top-tube.bcad");
    for lang in Lang::ALL {
        for (w, hgt) in [(1440.0, 900.0), (844.0, 390.0), (390.0, 844.0), (320.0, 568.0)] {
            for scale in [1.0, 1.5] {
                let logical = Vec2::new(w / scale, hgt / scale);
                let mut h = harness_sized(logical, scale, lang);
                open_file(&mut h, Purpose::Bcad, fixture.clone());
                let bounds = h.ctx.content_rect();
                for name in [lang.t("cancel"), lang.t("import.apply")] {
                    let btn = h.get_by_role_and_label(egui::accesskit::Role::Button, name);
                    let r = btn.rect();
                    assert!(r.is_positive(), "{lang:?} {w}x{hgt} @{scale} button {name:?} missing/empty");
                    assert!(
                        bounds.expand(1.5).contains_rect(r),
                        "{lang:?} {w}x{hgt} @{scale} button {name:?} ({r:?}) outside {bounds:?}"
                    );
                }
            }
        }
        // Multi-row CSV at 563x260 (844x390 @ 150%): both buttons stay on screen.
        let mut h = harness_sized(Vec2::new(844.0 / 1.5, 390.0 / 1.5), 1.5, lang);
        open_file(&mut h, Purpose::Csv, repo().join("examples/geometry-table-multi.csv"));
        let bounds = h.ctx.content_rect();
        let open_many = lang.f("import.csvOpenMany", &[("count", "2")]);
        for name in [lang.t("cancel"), open_many.as_str()] {
            let btn = h.get_by_role_and_label(egui::accesskit::Role::Button, name);
            let r = btn.rect();
            assert!(r.is_positive(), "{lang:?} CSV 563x260 button {name:?} missing/empty");
            assert!(
                bounds.expand(1.5).contains_rect(r),
                "{lang:?} CSV 563x260 button {name:?} ({r:?}) outside {bounds:?}"
            );
        }
        // Refused file on 390x844 phone: both buttons stay on screen.
        let mut h = harness_sized(Vec2::new(390.0, 844.0), 1.0, lang);
        open_file(&mut h, Purpose::Bcad, repo().join("crates/bikecraft-host/tests/fixtures/bcad/error-bad-xml.bcad"));
        let bounds = h.ctx.content_rect();
        for name in [lang.t("cancel"), lang.t("import.apply")] {
            let btn = h.get_by_role_and_label(egui::accesskit::Role::Button, name);
            let r = btn.rect();
            assert!(r.is_positive(), "{lang:?} refused 390x844 button {name:?} missing/empty");
            assert!(
                bounds.expand(1.5).contains_rect(r),
                "{lang:?} refused 390x844 button {name:?} ({r:?}) outside {bounds:?}"
            );
        }
    }
}

/// Round 4b (F1 + F4): every visible refusal is announced once (preview and other-row button
/// independently), and signed BikeGeoCalc rows add `(opposite sign)` only when exact opposite
/// and non-zero.
#[test]
fn import_review_round_4b_alerts_and_opposite_sign() {
    let mut h = harness_sized(Vec2::new(1440.0, 900.0), 1.0, Lang::En);
    // F1: 4-row CSV: row 0 bad (ST=500), row 1 good, row 2 bad (ST=500, same sentence), row 3 bad (ST=460).
    let raw_preset = serde_json::json!({
        "schema_version": 1,
        "name": "alerts4",
        "delimiter": ",",
        "decimal_mark": ".",
        "seat_angle_reference": "bb_to_seat_top_chord",
        "columns": {
            "Reach": {"field": "reach", "unit": "mm"},
            "Stack": {"field": "stack", "unit": "mm"},
            "HA": {"field": "head_angle", "unit": "deg"},
            "HT": {"field": "head_length", "unit": "mm"},
            "SA": {"field": "seat_angle", "unit": "deg"},
            "ST": {"field": "seat_length", "unit": "mm"},
            "CS": {"field": "chainstay", "unit": "mm"},
            "Drop": {"field": "bb_drop", "unit": "mm"},
            "Inset": {"field": "seat_joint_inset", "unit": "mm"},
            "SSDrop": {"field": "seat_stay_drop", "unit": "mm"}
        }
    });
    let valid_preset = bikecraft_host::csv_import::validate_preset(&raw_preset).unwrap();
    let csv_text = "Reach,Stack,HA,HT,SA,ST,CS,Drop,Inset,SSDrop\n\
382,600,69.5,155,74,500,420,85,40,600\n\
402,600,69.5,155,74,500,420,85,40,0\n\
385,600,69.5,155,74,500,420,85,40,600\n\
388,600,69.5,155,74,460,420,85,40,600\n";
    app(&mut h).review_csv(
        "alerts4.csv".into(),
        bikecraft_egui::app::CsvImport {
            text: csv_text.into(),
            preset: bikecraft_egui::app::CsvPreset::File("alerts4.json".into(), valid_preset),
            length: None,
            angle: None,
            models: Vec::new(),
            chosen: Default::default(),
            shown: 0,
        },
    );
    settle(&mut h);
    let err_for = |h: &mut Harness<'static, State>, idx: usize| {
        let doc = match &app(h).import_review.as_ref().unwrap().source {
            bikecraft_egui::app::ImportSource::Csv(c) => c.models[idx].document.clone(),
            _ => unreachable!(),
        };
        let e = app(h).engine.normalize(&doc).unwrap_err();
        format!("Row {idx}: {}", app(h).host_error(&e))
    };
    let e0 = err_for(&mut h, 0);
    let e2 = err_for(&mut h, 2);
    let e3 = err_for(&mut h, 3);
    let bare = |s: &str| s.trim_end_matches('\u{200b}').to_owned();

    // 1. Preview refused row 0, good row 1 ticked -> alert Row 0.
    assert_eq!(alert_texts(&h).into_iter().map(|s| bare(&s)).collect::<Vec<_>>(), vec![e0.clone()]);

    // 2. Untick all -> status chooseRow, alert stays Row 0 (no repeat).
    let a_before = alert_texts(&h);
    if let Some(bikecraft_egui::app::ImportSource::Csv(c)) = app(&mut h).import_review.as_mut().map(|r| &mut r.source) {
        c.chosen.clear();
    }
    settle(&mut h);
    assert_eq!(status_texts(&h).into_iter().map(|s| bare(&s)).collect::<Vec<_>>(), vec!["Choose at least one row."]);
    assert_eq!(alert_texts(&h), a_before, "unticking all must not repeat preview alert");

    // 3. Red-first core case: preview refused row 0, tick OTHER refused row 3 -> MUST announce Row 3.
    if let Some(bikecraft_egui::app::ImportSource::Csv(c)) = app(&mut h).import_review.as_mut().map(|r| &mut r.source) {
        c.chosen.insert(3);
    }
    settle(&mut h);
    let a_row3 = alert_texts(&h);
    assert_eq!(a_row3.iter().map(|s| bare(s)).collect::<Vec<_>>(), vec![e3.clone()], "F1: ticking other refused row 3 must announce {e3:?}");
    assert!(status_texts(&h).iter().all(|s| bare(s).is_empty()), "chooseRow status cleared");

    // 4. Settled frame -> unchanged.
    settle(&mut h);
    assert_eq!(alert_texts(&h), a_row3, "settled frame must not re-announce");

    // 5. Switch preview to good row 1 while row 3 stays ticked -> alert stays Row 3 (not cleared).
    app(&mut h).show_csv_model(1);
    settle(&mut h);
    assert_eq!(alert_texts(&h), a_row3, "good preview with refused chosen row 3 keeps Row 3 alert without repeating");

    // 6. Switch preview back to refused row 0 while row 3 stays ticked -> announces Row 0.
    app(&mut h).show_csv_model(0);
    settle(&mut h);
    assert_eq!(alert_texts(&h).into_iter().map(|s| bare(&s)).collect::<Vec<_>>(), vec![e0.clone()]);

    // 7. Tick same row 0 as preview, untick row 3 -> no repeat of Row 0.
    let a_row0 = alert_texts(&h);
    if let Some(bikecraft_egui::app::ImportSource::Csv(c)) = app(&mut h).import_review.as_mut().map(|r| &mut r.source) {
        c.chosen.clear();
        c.chosen.insert(0);
    }
    settle(&mut h);
    assert_eq!(alert_texts(&h), a_row0, "same row as preview must stay one alert with no repeat");

    // 8. Switch tick to good row 1 (preview still refused row 0) -> alert stays Row 0 without repeat.
    if let Some(bikecraft_egui::app::ImportSource::Csv(c)) = app(&mut h).import_review.as_mut().map(|r| &mut r.source) {
        c.chosen.clear();
        c.chosen.insert(1);
    }
    settle(&mut h);
    assert_eq!(alert_texts(&h), a_row0, "switching tick to good row must not repeat preview alert");

    // 9. Switch preview to good row 1 -> alert clears.
    app(&mut h).show_csv_model(1);
    settle(&mut h);
    assert!(alert_texts(&h).iter().all(|s| bare(s).is_empty()), "all-good state clears alert: {:?}", alert_texts(&h));

    // 10. Untick all while preview is good row 1 -> chooseRow status, empty alert.
    if let Some(bikecraft_egui::app::ImportSource::Csv(c)) = app(&mut h).import_review.as_mut().map(|r| &mut r.source) {
        c.chosen.clear();
    }
    settle(&mut h);
    assert_eq!(status_texts(&h).into_iter().map(|s| bare(&s)).collect::<Vec<_>>(), vec!["Choose at least one row."]);
    assert!(alert_texts(&h).iter().all(|s| bare(s).is_empty()));

    // 11. None ticked, good -> bad row 0 -> bad row 2 (same bare sentence) -> distinct row alerts.
    app(&mut h).show_csv_model(0);
    settle(&mut h);
    assert_eq!(alert_texts(&h).into_iter().map(|s| bare(&s)).collect::<Vec<_>>(), vec![e0.clone()]);
    app(&mut h).show_csv_model(2);
    settle(&mut h);
    assert_eq!(alert_texts(&h).into_iter().map(|s| bare(&s)).collect::<Vec<_>>(), vec![e2.clone()]);

    // F4: BikeGeoCalc signed angles show "(opposite sign)" only for exact opposite non-zero numbers.
    let bgc_raw = std::fs::read_to_string(repo().join("tests/fixtures/bikegeocalc/road.json")).unwrap();
    app(&mut h).review_bikegeocalc(bikecraft_host::bikegeocalc::Source::File, "road.json".into(), &bgc_raw);
    settle(&mut h);
    let labels = dialog_labels(&h);
    assert!(labels.iter().any(|l| l == "Angle · stemAngle: -7°; BikeCraft 7° (opposite sign)"), "F4 stemAngle: {labels:?}");
    assert!(labels.iter().any(|l| l == "Tilt · saddleAngle: -2°; BikeCraft 2° (opposite sign)"), "F4 saddleAngle: {labels:?}");

    let mut pos: serde_json::Value = serde_json::from_str(&bgc_raw).unwrap();
    pos["stemAngle"] = serde_json::json!(7);
    pos["saddleAngle"] = serde_json::json!(0);
    app(&mut h).review_bikegeocalc(bikecraft_host::bikegeocalc::Source::File, "road-pos.json".into(), &pos.to_string());
    settle(&mut h);
    let pos_labels = dialog_labels(&h);
    assert!(pos_labels.iter().any(|l| l == "Angle · stemAngle: 7°; BikeCraft -7° (opposite sign)"), "F4 +7: {pos_labels:?}");
    assert!(pos_labels.iter().any(|l| l == "Tilt · saddleAngle: 0°"), "F4 zero must omit note: {pos_labels:?}");
    assert!(!pos_labels.iter().any(|l| l.contains("saddleAngle") && l.contains("opposite sign")), "F4 zero must not say opposite sign");
}

/// Round 4c (F-A + F-B): one sentence-set rule for spoken refusals across preview and button.
#[test]
fn import_review_round_4c_alert_rule() {
    let mut h = harness_sized(Vec2::new(1440.0, 900.0), 1.0, Lang::En);
    let raw_preset = serde_json::json!({
        "schema_version": 1,
        "name": "alerts4c",
        "delimiter": ",",
        "decimal_mark": ".",
        "seat_angle_reference": "bb_to_seat_top_chord",
        "columns": {
            "Reach": {"field": "reach", "unit": "mm"},
            "Stack": {"field": "stack", "unit": "mm"},
            "HA": {"field": "head_angle", "unit": "deg"},
            "HT": {"field": "head_length", "unit": "mm"},
            "SA": {"field": "seat_angle", "unit": "deg"},
            "ST": {"field": "seat_length", "unit": "mm"},
            "CS": {"field": "chainstay", "unit": "mm"},
            "Drop": {"field": "bb_drop", "unit": "mm"},
            "Inset": {"field": "seat_joint_inset", "unit": "mm"},
            "SSDrop": {"field": "seat_stay_drop", "unit": "mm"}
        }
    });
    let valid_preset = bikecraft_host::csv_import::validate_preset(&raw_preset).unwrap();
    // Row 0 good, rows 1 and 2 bad (same limit), row 3 bad (other limit).
    let csv_text = "Reach,Stack,HA,HT,SA,ST,CS,Drop,Inset,SSDrop\n\
402,600,69.5,155,74,500,420,85,40,0\n\
382,600,69.5,155,74,500,420,85,40,600\n\
385,600,69.5,155,74,500,420,85,40,600\n\
388,600,69.5,155,74,460,420,85,40,600\n";
    let open = |h: &mut Harness<'static, State>| {
        app(h).review_csv(
            "alerts4c.csv".into(),
            bikecraft_egui::app::CsvImport {
                text: csv_text.into(),
                preset: bikecraft_egui::app::CsvPreset::File("alerts4c.json".into(), valid_preset.clone()),
                length: None,
                angle: None,
                models: Vec::new(),
                chosen: Default::default(),
                shown: 0,
            },
        );
        settle(h);
    };
    let set_chosen = |h: &mut Harness<'static, State>, rows: &[usize]| {
        if let Some(bikecraft_egui::app::ImportSource::Csv(c)) = app(h).import_review.as_mut().map(|r| &mut r.source) {
            c.chosen = rows.iter().copied().collect();
        }
        settle(h);
    };
    let bare = |s: &str| s.trim_end_matches('\u{200b}').to_owned();
    let alerts_bare = |h: &Harness<'static, State>| alert_texts(h).into_iter().map(|s| bare(&s)).collect::<Vec<_>>();
    let err_for = |h: &mut Harness<'static, State>, idx: usize| {
        let doc = match &app(h).import_review.as_ref().unwrap().source {
            bikecraft_egui::app::ImportSource::Csv(c) => c.models[idx].document.clone(),
            _ => unreachable!(),
        };
        let e = app(h).engine.normalize(&doc).unwrap_err();
        format!("Row {idx}: {}", app(h).host_error(&e))
    };

    // 1. Preview 1, tick 3 -> "3" once; move preview to 0 -> holds only "3", nothing spoken.
    open(&mut h);
    let e1 = err_for(&mut h, 1);
    let e2 = err_for(&mut h, 2);
    let e3 = err_for(&mut h, 3);
    app(&mut h).show_csv_model(1);
    settle(&mut h);
    assert_eq!(alerts_bare(&h), vec![e1.clone()]);
    set_chosen(&mut h, &[3]);
    let raw_3 = alert_texts(&h);
    assert_eq!(alerts_bare(&h), vec![e3.clone()]);
    app(&mut h).show_csv_model(0);
    settle(&mut h);
    assert_eq!(alert_texts(&h), raw_3, "1: moving preview to good row 0 must keep only e3 without re-speaking");

    // 2. Preview 1, untick all, tick 2, tick all -> button enabled, region has no off-screen sentence.
    app(&mut h).show_csv_model(1);
    settle(&mut h);
    assert_eq!(alerts_bare(&h), vec![e1.clone()]);
    set_chosen(&mut h, &[]);
    set_chosen(&mut h, &[2]);
    assert_eq!(alerts_bare(&h), vec![e2.clone()]);
    set_chosen(&mut h, &[0, 1, 2, 3]);
    assert!(alerts_bare(&h).iter().all(|s| s.is_empty()), "2 (F-A): off-screen e2 must be cleared when all rows ticked, got {:?}", alert_texts(&h));

    // 3. Preview 3, tick 3, move preview to 1 -> only "1" spoken (not "1 — 3").
    set_chosen(&mut h, &[3]);
    app(&mut h).show_csv_model(3);
    settle(&mut h);
    assert_eq!(alerts_bare(&h), vec![e3.clone()]);
    app(&mut h).show_csv_model(1);
    settle(&mut h);
    assert_eq!(alerts_bare(&h), vec![e1.clone()], "3 (F-B): already-spoken e3 must not be repeated");

    // 4a. Button's refusal goes, preview's stays (preview spoken last -> stays silently).
    let raw_1 = alert_texts(&h);
    set_chosen(&mut h, &[0]);
    assert_eq!(alert_texts(&h), raw_1, "4a: preview e1 stays silently when button e3 clears");

    // 4b. Button's refusal goes, preview's stays (button spoken last -> clears silently).
    set_chosen(&mut h, &[3]);
    assert_eq!(alerts_bare(&h), vec![e3.clone()]);
    set_chosen(&mut h, &[0]);
    assert!(alerts_bare(&h).iter().all(|s| s.is_empty()), "4b (F-A): gone button e3 must clear silently");

    // 4c. Reverse: preview's refusal goes, button's stays (preview spoken last -> clears silently).
    set_chosen(&mut h, &[3]);
    app(&mut h).show_csv_model(0);
    settle(&mut h);
    assert_eq!(alerts_bare(&h), vec![e3.clone()]);
    app(&mut h).show_csv_model(1);
    settle(&mut h);
    assert_eq!(alerts_bare(&h), vec![e1.clone()]);
    app(&mut h).show_csv_model(0);
    settle(&mut h);
    assert!(alerts_bare(&h).iter().all(|s| s.is_empty()), "4c (F-A): gone preview e1 must clear silently");

    // 5. Both go -> empty; close and open a good file -> empty.
    app(&mut h).show_csv_model(1);
    settle(&mut h);
    assert_eq!(alerts_bare(&h), vec![e1.clone()]);
    set_chosen(&mut h, &[0]);
    app(&mut h).show_csv_model(0);
    settle(&mut h);
    assert!(alerts_bare(&h).iter().all(|s| s.is_empty()), "5: both gone clears alert");

    app(&mut h).show_csv_model(1);
    settle(&mut h);
    assert_eq!(alerts_bare(&h), vec![e1.clone()]);
    app(&mut h).import_review = None;
    let bgc_raw = std::fs::read_to_string(repo().join("tests/fixtures/bikegeocalc/road.json")).unwrap();
    app(&mut h).review_bikegeocalc(bikecraft_host::bikegeocalc::Source::File, "road.json".into(), &bgc_raw);
    settle(&mut h);
    assert!(alerts_bare(&h).iter().all(|s| s.is_empty()), "5: good file opens with empty alert");

    // 6. Sentence moving from preview to button without changing text is not spoken again.
    open(&mut h);
    set_chosen(&mut h, &[]);
    app(&mut h).show_csv_model(3);
    settle(&mut h);
    let raw_3_move = alert_texts(&h);
    assert_eq!(alerts_bare(&h), vec![e3.clone()]);
    if let Some(bikecraft_egui::app::ImportSource::Csv(c)) = app(&mut h).import_review.as_mut().map(|r| &mut r.source) {
        c.chosen = [3].into_iter().collect();
    }
    app(&mut h).show_csv_model(0);
    settle(&mut h);
    assert_eq!(alert_texts(&h), raw_3_move, "6: e3 moving from preview to button must not speak again");
    app(&mut h).import_review = None;
    settle(&mut h);

    // 7. Same refusal pressed again in an ordinary panel is spoken again (accessible name changes).
    open_file(&mut h, Purpose::Project, repo().join("examples/albarda-custom-m.json"));
    app(&mut h).open_command("primary");
    app(&mut h).panel_mut().unwrap().draft[0] = "-5".into();
    assert!(!app(&mut h).apply_panel());
    settle(&mut h);
    let first = alert_texts(&h);
    assert!(!first.iter().all(|s| bare(s).is_empty()), "7: panel refusal must be announced");
    assert!(!app(&mut h).apply_panel());
    settle(&mut h);
    let second = alert_texts(&h);
    assert_eq!(
        first.iter().map(|s| bare(s)).collect::<Vec<_>>(),
        second.iter().map(|s| bare(s)).collect::<Vec<_>>()
    );
    assert_ne!(first, second, "7: retry in ordinary panel must change accessible name to re-announce");
}
