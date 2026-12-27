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
use egui_kittest::kittest::Queryable;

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
    let a = app(&mut h);
    let review = a.import_review.as_ref().unwrap().result.as_ref().ok().unwrap();
    assert!(review.rows.iter().any(|(label, _)| label.starts_with("Distance directe à l’axe avant")), "{:?}", review.rows);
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
    let (tubes, dimensions) = (lang.t("tubes").to_string(), lang.t("dimensions").to_string());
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
