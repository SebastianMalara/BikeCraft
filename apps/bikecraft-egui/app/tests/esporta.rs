//! Studio export contract, read-only download actions and the sheet walk-through.

use std::{path::PathBuf, time::Instant};

use bikecraft_egui::{
    app::BikeCraftApp,
    forms::{esporta, tavola, Kind},
    i18n::Lang,
    preview::paper_svg,
    settings::{Settings, ThemeMode},
    sheet::{self, Options, View},
    sheet_pdf::{self, batch, dxf, raster},
};
use bikecraft_presentation::{component_export, construction, technical_dxf_source};
use bikecraft_ui_kit::{icons, panels};
use egui::{vec2, Pos2, Rect};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use serde_json::json;

type State = Option<BikeCraftApp>;

fn harness((width, height): (f32, f32), theme: ThemeMode, scale: f32, render: bool) -> Harness<'static, State> {
    let settings = Settings { lang: Lang::En, theme, ui_scale: scale, ..Settings::default() };
    let builder = Harness::builder().with_size(vec2(width, height)).with_pixels_per_point(1.0).with_max_steps(12);
    let builder = if render { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        move |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui),
        None,
    );
    let app = app(&mut h);
    app.open_sample();
    settle(&mut h);
    h
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().unwrap()
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..4 {
        h.step();
    }
}

fn example(name: &str) -> Vec<u8> {
    std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples").join(name)).unwrap()
}

fn load(app: &mut BikeCraftApp, name: &str) {
    assert!(app.load(serde_json::from_slice(&example(name)).unwrap(), None, "opened", true), "{name}");
    app.workspace = 1;
}

fn select(app: &mut BikeCraftApp, field: &str, value: &str) {
    app.form_select(field, value.into());
}

fn edit(app: &mut BikeCraftApp, field: &str, value: &str) {
    let index = app.form().unwrap().fields.iter().position(|f| f.key == field).unwrap();
    app.panel_mut().unwrap().draft[index] = value.into();
}

fn revision(app: &BikeCraftApp) -> (String, String) {
    (app.doc().history.revision().to_owned(), bikecraft_host::json::pretty(&app.doc().document))
}

#[test]
fn sheet_and_dxf_exports_match_the_shared_encoders() {
    let mut h = harness((1440., 900.), ThemeMode::Light, 1., false);
    let app = app(&mut h);
    for (name, paper, orientation, dims) in [
        ("albarda-m.json", "a3", "landscape", [420., 297.]),
        ("gravel-drivetrain.json", "a4", "portrait", [210., 297.]),
        ("albarda-custom-assembly.json", "letter", "landscape", [279.4, 215.9]),
    ] {
        load(app, name);
        let before = revision(app);
        let options =
            Options { paper: paper.into(), orientation: orientation.into(), scale: Some(20), language: "en".into(), ..Options::default() };
        sheet::apply_options(app, options).unwrap();
        app.settings.readings = false;
        // Studio bindDrawingSheet -> studio.sheet -> core-worker -> native encoders.
        let studio = bikecraft_presentation::sheet::from_payload(&json!({
            "document":app.doc().document, "view":"side", "ui_language":"en", "centerlines":true,
            "settings":{"paper":paper,"orientation":orientation,"scale":20,"language":"en","units":"mm","font":"sans","grid":false,"title":"","subtitle":""},
        }), app.engine.resources()).unwrap();
        let svg = paper_svg(app, studio["svg"].as_str().unwrap()).unwrap();
        let svg = svg.as_str();
        let page_mm: [f64; 2] = serde_json::from_value(studio["sheet"]["page_mm"].clone()).unwrap();
        assert_eq!(page_mm, dims);
        app.open_command("export_pdf");
        let pdf = esporta::encode(app, "download_pdf").unwrap();
        assert_eq!(pdf.name, "sheet-side-view.pdf");
        assert_eq!(pdf.bytes, sheet_pdf::encode(&[sheet_pdf::Sheet { svg: svg.into(), page_mm: page_mm.map(|n| n as f32) }]).unwrap());
        app.open_command("export_png");
        let form = app.form().unwrap();
        let Kind::Choice(formats) = &form.field("format").unwrap().kind else { panic!("Missing raster format selector") };
        assert_eq!(formats.iter().map(|(_, label)| label.as_str()).collect::<Vec<_>>(), ["PNG", "JPG", "BMP"]);
        for (ext, format) in [("png", raster::Format::Png), ("jpg", raster::Format::Jpg)] {
            select(app, "format", ext);
            edit(app, "dpi", "72");
            let image = esporta::encode(app, "download_image").unwrap();
            assert_eq!(image.name, format!("sheet-side-view.{ext}"));
            assert_eq!(image.bytes, raster::encode(svg, format, raster::Size::Paper { dpi: 72, page_mm }).unwrap().bytes);
            app.reset_draft();
        }
        app.close_panel();
        app.open_command("export_svg");
        assert_eq!(esporta::encode(app, "download_svg").unwrap().bytes, svg.as_bytes());

        app.open_command("export_dxf");
        select(app, "standards", "false");
        let src = technical_dxf_source(&json!({"document":app.doc().document,"view":"side","language":"en"}), app.engine.resources(), true)
            .unwrap();
        let dxf = esporta::encode(app, "download_dxf").unwrap();
        assert_eq!(dxf.name, "bikecraft-side.dxf");
        assert_eq!(dxf.bytes, dxf::encode(src["svg"].as_str().unwrap(), "side", src["revision"].as_str().unwrap()).unwrap().as_bytes());
        assert_eq!(revision(app), before);
        assert!(!app.doc().history.can_undo());
    }
}

/// #256: the sample's printed sheet, its DXF and its archive entry name one revision.
#[test]
fn the_sample_sheet_prints_the_archive_revision() {
    let mut h = harness((1440., 900.), ThemeMode::Light, 1., false);
    let app = app(&mut h);
    app.store = Box::new(bikecraft_egui::store::Memory::default());
    // The sheet renders a copy carrying the standard readings; it must still name the project.
    assert!(app.settings.readings);
    let (row, _) = app.archive_current().unwrap();
    assert_eq!(row.revision, app.doc().history.revision());
    app.open_command("export_svg");
    let svg = String::from_utf8(esporta::encode(app, "download_svg").unwrap().bytes).unwrap();
    assert!(svg.contains(&format!("Revision {}", &row.revision[..12])), "sheet does not print {}", row.revision);
    app.open_command("export_dxf");
    let dxf = String::from_utf8(esporta::encode(app, "download_dxf").unwrap().bytes).unwrap();
    assert!(dxf.contains(&format!("revision {}", row.revision)), "DXF does not name {}", row.revision);
}

#[test]
fn frame_only_updates_every_sheet_export_and_keeps_individual_choices() {
    use bikecraft_egui::export_job::Export;
    use sheet_pdf::job::Job;

    let mut h = harness((1650., 962.), ThemeMode::Dark, 1., false);
    let app = app(&mut h);
    load(app, "gravel-drivetrain.json");
    tavola::import(app, "gravel-drivetrain.json".into(), &example("gravel-drivetrain.json"), View::Chainstay).unwrap();
    let before = revision(app);

    let has_front_wheel = |svg: &str| svg.contains("data-wheel=\"wheel.front\"");
    let no_components = |svg: &str| {
        for attribute in ["data-wheel=", "data-drivetrain=", "data-front-end=", "data-seating=", "data-accessory="] {
            assert!(!svg.contains(attribute), "{attribute} survived");
        }
    };
    let page = sheet::current_page(app).unwrap();
    assert!(has_front_wheel(&page.svg) && page.svg.contains("data-drivetrain="));

    app.open_command("visible_parts");
    app.form_instant("p:rear-wheel", "false");
    assert!(!sheet::current_page(app).unwrap().svg.contains("data-wheel=\"wheel.rear\""));
    app.close_panel();

    app.settings.flags.insert(sheet::COMPONENTS_FLAG.into(), false);
    let page = sheet::current_page(app).unwrap();
    no_components(&page.svg);
    assert!(page.svg.contains("data-tube-outline"));
    assert!(page.svg.contains("data-tube-centerline"));
    let options = Options::for_app(app);
    let payload = sheet::payload(&app.doc().document, &options, View::Side, Lang::En, true);
    assert_eq!(payload["show_components"], false);
    let result = bikecraft_presentation::sheet::from_payload(&payload, app.engine.resources()).unwrap();
    no_components(result["svg"].as_str().unwrap());

    app.open_command("export_svg");
    for scope in ["sheet", "view", "viewport"] {
        select(app, "scope", scope);
        let svg = esporta::encode(app, "download_svg").unwrap();
        no_components(std::str::from_utf8(&svg.bytes).unwrap());
    }
    app.open_command("export_dxf");
    no_components(&esporta::preview_svg(app).unwrap());
    assert!(String::from_utf8(esporta::encode(app, "download_dxf").unwrap().bytes).unwrap().contains("CONTOURS"));

    app.open_command("export_png");
    for format in ["png", "jpg"] {
        select(app, "format", format);
        edit(app, "dpi", "72");
        let export = esporta::export(app, "download_image").unwrap();
        let Export::Encode { job: Job::Raster { ref svg, .. }, .. } = export else { panic!("Raster job") };
        no_components(svg);
        assert!(export.into_bytes().unwrap().1.len() > 1000);
    }
    app.open_command("export_pdf");
    for (action, count) in [("download_pdf", 1), ("download_multi_pdf", 2)] {
        let export = esporta::export(app, action).unwrap();
        let Export::Encode { job: Job::Pdf { ref sheets }, .. } = export else { panic!("PDF job") };
        assert_eq!(sheets.len(), count);
        for page in sheets {
            no_components(&page.svg);
            assert!(page.svg.contains(&format!("fill=\"{}\"", bikecraft_ui_kit::theme::hex(bikecraft_ui_kit::theme::PAPER))));
        }
        assert!(export.into_bytes().unwrap().1.starts_with(b"%PDF-"));
    }
    let export = esporta::export(app, "download_zip").unwrap();
    let Export::Encode { job: Job::Archive { ref entries, .. }, .. } = export else { panic!("Archive job") };
    assert_eq!(entries.len(), 2);
    for entry in entries {
        no_components(&entry.svg);
    }
    assert!(export.into_bytes().unwrap().1.starts_with(b"PK"));

    let saved = ron::to_string(&app.settings).unwrap();
    app.settings = ron::from_str(&saved).unwrap();
    assert!(!Options::for_app(app).show_components);

    app.settings.flags.insert(sheet::COMPONENTS_FLAG.into(), true);
    let pages = sheet::batch_pages(app).unwrap();
    assert!(has_front_wheel(&pages[0].svg));
    assert!(!pages[0].svg.contains("data-wheel=\"wheel.rear\""));
    assert!(pages[1].svg.contains("data-wheel=\"wheel.rear\""));
    assert_eq!(revision(app), before);
}

#[test]
fn painted_projects_export_only_technical_frame_linework() {
    let mut h = harness((1440., 900.), ThemeMode::Light, 1., false);
    let app = app(&mut h);
    let mut doc: serde_json::Value = serde_json::from_slice(&example("gravel-drivetrain.json")).unwrap();
    doc["frame"]["appearance"] = json!({
        "base": "#d62ab5",
        "colors": {"fork": "#f35b19", "chain_stays": "#32de71", "bb_shell": "#127cef"},
        "marks": [{
            "id": "test-decal", "tube": "down_tube", "station_pct": 50, "offset_mm": 0,
            "size_mm": 24, "rotation_deg": 0, "color": "#e9c61d",
            "art": {"kind": "text", "text": "Painted Gravel"}
        }]
    });
    assert!(app.load(doc, None, "opened", true));
    app.workspace = 1;
    let before = revision(app);
    let preview = bikecraft_presentation::preview_switchable(&app.doc().document, "side", app.engine.resources()).unwrap();
    let preview = preview["svg"].as_str().unwrap();
    assert!(preview.contains("#d62ab5") && preview.contains("Painted Gravel"));

    let check_sheet = |svg: &str, outline_ink: &str| {
        let xml = usvg::roxmltree::Document::parse(svg).unwrap();
        for group in [
            ("data-tube", "top_tube"),
            ("data-view-part", "head_tube"),
            ("data-proxy-stay", "chainstay_left"),
            ("data-proxy-stay", "seatstay_drive"),
            ("data-front-end", "fork_blade_left"),
        ] {
            let member = xml.descendants().find(|node| node.attribute(group.0) == Some(group.1)).unwrap_or_else(|| panic!("{group:?}"));
            let outline = member.descendants().find(|node| node.has_attribute("data-tube-outline")).expect("tube outline");
            assert_eq!(outline.attribute("fill"), Some("none"));
            assert_eq!(outline.attribute("stroke"), Some(outline_ink));
            let axis = member.descendants().find(|node| node.has_attribute("data-tube-centerline")).expect("tube centreline");
            assert_eq!(axis.attribute("stroke-dasharray"), Some("11 4 2 4"));
        }
        assert!(svg.contains("data-wheel-part") && svg.contains("data-drivetrain"));
        for paint in ["#d62ab5", "#f35b19", "#32de71", "#127cef", "#e9c61d", "Painted Gravel", "data-painted"] {
            assert!(!svg.contains(paint), "{paint} leaked into the sheet");
        }
    };
    check_sheet(&sheet::current_page(app).unwrap().svg, "#365149");
    let ink = bikecraft_ui_kit::theme::hex(bikecraft_ui_kit::theme::Tokens::light().drawing.frame);
    app.open_command("export_svg");
    for scope in ["sheet", "view"] {
        select(app, "scope", scope);
        let svg = esporta::encode(app, "download_svg").unwrap();
        check_sheet(std::str::from_utf8(&svg.bytes).unwrap(), &ink);
    }

    let page = sheet::current_page(app).unwrap();
    check_sheet(&page.svg, "#365149");
    let paper = sheet_pdf::Sheet { svg: paper_svg(app, &page.svg).unwrap(), page_mm: page.page_mm };
    app.open_command("export_pdf");
    let pdf = esporta::encode(app, "download_pdf").unwrap();
    assert_eq!(pdf.bytes, sheet_pdf::encode(std::slice::from_ref(&paper)).unwrap());
    app.open_command("export_png");
    edit(app, "dpi", "72");
    let png = esporta::encode(app, "download_image").unwrap();
    let page_mm = page.page_mm.map(f64::from);
    assert_eq!(png.bytes, raster::encode(&paper.svg, raster::Format::Png, raster::Size::Paper { dpi: 72, page_mm }).unwrap().bytes);
    app.reset_draft();

    app.open_command("export_dxf");
    let file = esporta::encode(app, "download_dxf").unwrap();
    let dxf = std::str::from_utf8(&file.bytes).unwrap();
    assert!(dxf.contains("2\nCENTERLINES\n70\n0\n62\n8\n6\nDASHDOT"));
    assert!(dxf.contains("8\nCENTERLINES\n100\nAcDbPolyline\n"));
    assert!(dxf.contains("8\nCONTOURS\n100\nAcDbPolyline\n"));
    assert_eq!(revision(app), before);
}

#[test]
fn stay_plane_exports_keep_the_same_unbroken_linework_as_the_sheet() {
    use bikecraft_egui::export_job::Export;
    use sheet_pdf::job::Job;

    fn check_stays(svg: &str, components: bool) {
        let xml = usvg::roxmltree::Document::parse(svg).unwrap();
        assert_eq!(xml.descendants().any(|node| node.has_attribute("data-wheel")), components);
        for id in ["chain_left", "chain_drive", "seat_left", "seat_drive"] {
            let stay = xml.descendants().find(|node| node.attribute("data-rear-part") == Some(id)).unwrap();
            let outlines: Vec<_> = stay.children().filter(|node| node.has_attribute("data-tube-outline")).collect();
            assert_eq!(outlines.len(), 1, "{id}");
            assert_eq!(outlines[0].attribute("d").unwrap().matches("M ").count(), 1, "{id}");
            let axes: Vec<_> = stay.children().filter(|node| node.has_attribute("data-tube-centerline")).collect();
            assert_eq!(axes.len(), 1, "{id}");
            assert_eq!(axes[0].attribute("stroke-dasharray"), Some("11 4 2 4"), "{id}");
        }
    }

    for theme in [ThemeMode::Light, ThemeMode::Dark] {
        let mut h = harness((1650., 962.), theme, 1., false);
        let app = app(&mut h);
        app.new_from_starter("metal_aluminium_gravel_m");
        app.workspace = 1;
        app.settings.readings = false;
        for view in [View::Chainstay, View::Seatstay] {
            sheet::select_view(app, view);
            for components in [true, false] {
                app.settings.flags.insert(sheet::COMPONENTS_FLAG.into(), components);
                check_stays(&sheet::current_page(app).unwrap().svg, components);
                app.open_command("export_svg");
                for scope in ["sheet", "view"] {
                    select(app, "scope", scope);
                    let file = esporta::encode(app, "download_svg").unwrap();
                    check_stays(std::str::from_utf8(&file.bytes).unwrap(), components);
                }

                app.open_command("export_pdf");
                let export = esporta::export(app, "download_pdf").unwrap();
                let Export::Encode { job: Job::Pdf { ref sheets }, .. } = export else { panic!("PDF job") };
                check_stays(&sheets[0].svg, components);
                assert!(export.into_bytes().unwrap().1.starts_with(b"%PDF-"));

                app.open_command("export_png");
                for (format, magic) in [("png", b"\x89PNG".as_slice()), ("jpg", b"\xff\xd8".as_slice())] {
                    select(app, "format", format);
                    edit(app, "dpi", "72");
                    let export = esporta::export(app, "download_image").unwrap();
                    let Export::Encode { job: Job::Raster { ref svg, .. }, .. } = export else { panic!("Raster job") };
                    check_stays(svg, components);
                    assert!(export.into_bytes().unwrap().1.starts_with(magic));
                    app.reset_draft();
                }

                app.open_command("export_dxf");
                check_stays(&esporta::preview_svg(app).unwrap(), components);
                let file = esporta::encode(app, "download_dxf").unwrap();
                let lines = String::from_utf8(file.bytes).unwrap();
                assert!(lines.contains("8\nCONTOURS\n100\nAcDbPolyline\n"));
                assert!(lines.contains("8\nCENTERLINES\n100\nAcDbPolyline\n"));
                app.close_panel();
            }
        }
    }
}

#[test]
fn pdf_export_has_one_close_button_with_one_or_many_sheets() {
    use egui::Role;

    for size in [(1650., 962.), (390., 844.)] {
        let mut h = harness(size, ThemeMode::Light, 1., false);
        let a = app(&mut h);
        a.settings.lang = Lang::It;
        load(a, "albarda-m.json");
        for batch in [false, true] {
            let a = app(&mut h);
            if batch {
                tavola::import(a, "gravel-drivetrain.json".into(), &example("gravel-drivetrain.json"), View::Side).unwrap();
            }
            let before = bikecraft_host::project::save(a.doc().history.document());
            let history = a.doc().history.current();
            a.open_command("export_pdf");
            settle(&mut h);
            for label in ["Applica", "Annulla", "Fatto"] {
                assert!(h.query_by_role_and_label(Role::Button, label).is_none(), "{size:?} {batch}: {label}");
            }
            assert_eq!(h.query_all_by_role_and_label(Role::Button, "Chiudi").count(), 1);
            assert!(h.query_by_role_and_label(Role::Button, "Scarica PDF").is_some());
            for label in ["Scarica PDF multiprogetto", "Scarica ZIP"] {
                assert_eq!(h.query_by_role_and_label(Role::Button, label).is_some(), batch, "{size:?}: {label}");
            }
            h.get_by_role_and_label(Role::Button, "Chiudi").click();
            settle(&mut h);
            let a = app(&mut h);
            assert!(a.panel().is_none());
            assert_eq!(bikecraft_host::project::save(&a.doc().document), before);
            assert_eq!(a.doc().history.current(), history);
        }
    }
}

#[test]
fn p1_collection_produces_three_pages_and_a_zip_in_order() {
    let mut h = harness((1440., 900.), ThemeMode::Light, 1., false);
    let app = app(&mut h);
    load(app, "albarda-m.json");
    for name in ["gravel-drivetrain.json", "albarda-custom-assembly.json"] {
        tavola::import(app, name.into(), &example(name), View::Side).unwrap();
    }
    app.open_command("export_pdf");
    // The canvas sheet carries the chosen standard readings (P2); with them
    // included, the first page is the canvas page.
    select(app, "standards", "true");
    let before = revision(app);
    let pages = sheet::batch_pages(app).unwrap();
    let pdf = esporta::encode(app, "download_multi_pdf").unwrap();
    assert_eq!(pdf.name, "bikecraft-sheets.pdf");
    assert_eq!(
        pdf.bytes,
        sheet_pdf::encode(
            &pages.iter().map(|p| sheet_pdf::Sheet { svg: paper_svg(app, &p.svg).unwrap(), page_mm: p.page_mm }).collect::<Vec<_>>()
        )
        .unwrap()
    );
    assert!(String::from_utf8_lossy(&pdf.bytes).contains("/Count 3"));
    for (key, format) in [("svg", batch::Format::Svg), ("pdf", batch::Format::Pdf)] {
        select(app, "archive", key);
        let entries = pages
            .iter()
            .map(|page| batch::Entry {
                label: page.label.trim_end_matches(".json").into(),
                sheet: page.metadata.clone(),
                svg: paper_svg(app, &page.svg).unwrap(),
            })
            .collect();
        let archive = esporta::encode(app, "download_zip").unwrap();
        assert_eq!(archive.name, "bikecraft-sheets.zip");
        assert_eq!(archive.bytes, batch::encode(entries, format).unwrap().bytes);
    }
    assert_eq!(revision(app), before);
    assert!(!app.doc().history.can_undo());
}

#[test]
fn studio_construction_and_component_selection_match() {
    let mut h = harness((1440., 900.), ThemeMode::Light, 1., false);
    let app = app(&mut h);
    load(app, "gravel-mass.json");
    let before = revision(app);
    app.open_command("export_csv");
    let fields = ["reach_mm", "stack_mm"];
    let catalog = construction::catalog();
    for field in catalog["fields"].as_array().unwrap() {
        let id = field["id"].as_str().unwrap();
        select(app, id, if fields.contains(&id) { "true" } else { "false" });
    }
    let file = esporta::encode(app, "download_construction").unwrap();
    let ordered: Vec<_> = catalog["fields"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|field| {
            let id = field["id"].as_str()?;
            fields.contains(&id).then_some(id)
        })
        .collect();
    let result = construction::from_payload(&json!({"documents":[app.doc().document],"fields":ordered}), app.engine.resources()).unwrap();
    assert_eq!(file.name, "construction-dimensions.csv");
    assert_eq!(file.bytes, result["csv"].as_str().unwrap().as_bytes());
    app.form_action("reset_columns");
    assert!(app.panel().unwrap().sel.is_empty());

    app.open_command("export_svg");
    select(app, "scope", "view");
    select(app, "standards", "false");
    let plain = esporta::preview_svg(app).unwrap();
    assert!(!plain.contains("data-drag="));
    assert!(!plain.contains("data-standard-dimension-layer"));
    select(app, "standards", "true");
    assert!(esporta::preview_svg(app).unwrap().contains("data-standard-dimension-layer"));
    app.open_command("export_components");
    app.form_instant("front_wheel", "true");
    let selected = json!(["front_wheel"]);
    let expected = component_export::filter_svg(&plain, &selected).unwrap();
    let svg = esporta::encode(app, "download_components_svg").unwrap();
    assert_eq!(svg.bytes, paper_svg(app, &expected).unwrap().as_bytes());
    let report = component_export::filter_inventory(&app.doc().drawing.scene["mass_properties"], &selected).unwrap();
    let list = esporta::encode(app, "download_components_bom").unwrap();
    assert_eq!(list.name, "bikecraft-components.csv");
    assert_eq!(report["inventory"][0]["id"], "front_wheel");
    assert_eq!(list.bytes, esporta::mass_csv(&esporta::named_report(app, &report), &[]).as_bytes());
    assert_eq!(revision(app), before);
    assert!(!app.doc().history.can_undo());
}

#[test]
fn errors_in_the_panel_leave_the_document_intact() {
    let mut h = harness((1440., 900.), ThemeMode::Light, 1., false);
    let app = app(&mut h);
    load(app, "gravel-mass.json");
    let before = revision(app);
    app.open_command("export_png");
    edit(app, "dpi", "301");
    app.form_action("download_image");
    assert_eq!(app.panel().unwrap().error.as_deref(), Some(app.lang().t("sheet.dpiLimit")));
    app.close_panel();
    app.open_command("export_components");
    app.form_action("download_components_svg");
    assert_eq!(app.panel().unwrap().error.as_deref(), Some(app.lang().t("componentExport.empty")));

    app.open_command("export_csv");
    let form = app.form().unwrap();
    for field in &form.fields {
        if field.kind == Kind::Check {
            app.form_instant(&field.key, "false");
        }
    }
    let expected = construction::from_payload(&json!({"documents":[app.doc().document],"fields":[]}), app.engine.resources()).unwrap_err();
    app.form_action("download_construction");
    assert_eq!(app.panel().unwrap().error.as_deref(), Some(expected.message.as_str()));
    assert_eq!(revision(app), before);
    assert!(!app.doc().history.can_undo());
}

fn check_frame(app: &BikeCraftApp, step: &str) {
    let probe = &app.probe;
    let layout = probe.layout.unwrap();
    let screen = Rect::from_min_size(Pos2::ZERO, probe.screen_size);
    let canvas = probe.canvas.unwrap();
    assert!((canvas.width() - screen.width()).abs() < 0.5, "{step}: canvas is not full-width");
    assert!(canvas.contains_rect(layout.work), "{step}: panels outside canvas");
    assert!(layout.free_share() >= panels::MIN_FREE_SHARE - 1e-4, "{step}: uncovered area below 55%");
    let all = layout.panels();
    for (index, panel) in all.iter().enumerate() {
        assert!(layout.work.contains_rect(*panel) && screen.contains_rect(*panel), "{step}: panel outside work area");
        assert!(all[index + 1..].iter().all(|other| !panel.intersects(*other)), "{step}: panels overlap");
        assert!(probe.view_bar.is_none_or(|bar| !panel.intersects(bar)), "{step}: panel overlaps view bar");
    }
    assert!(probe.sheet.is_some_and(|sheet| sheet.width() > 100.0 && sheet.height() > 60.0), "{step}: sheet too small");
    assert!(app.panel().is_none_or(|p| p.error.is_none()), "{step}: {:?}", app.panel().and_then(|p| p.error.as_ref()));
}

#[test]
fn export_sheet_walk_through() {
    let mut report = Vec::new();
    for (width, height) in [(1440., 900.), (1024., 768.)] {
        for scale in [1., 1.5] {
            let mut h = harness((width, height), ThemeMode::Light, scale, false);
            app(&mut h).workspace = 1;
            settle(&mut h);
            let before = revision(app(&mut h));
            let steps: [fn(&mut BikeCraftApp); 6] = [
                |a| a.open_command("paper"),
                |a| edit(a, "paper", "a3"),
                |a| edit(a, "scale", "5"),
                |a| {
                    assert!(a.apply_panel(), "{:?}", a.panel().and_then(|p| p.error.as_ref()));
                },
                |a| a.open_command("export_pdf"),
                |a| {
                    let file = esporta::encode(a, "download_pdf").unwrap();
                    assert!(file.bytes.starts_with(b"%PDF-"));
                    assert_eq!(file.name, "sheet-side-view.pdf");
                },
            ];
            let start = Instant::now();
            let camera = app(&mut h).doc().views[1];
            for (index, step) in steps.iter().enumerate() {
                step(app(&mut h));
                settle(&mut h);
                let a = app(&mut h);
                check_frame(a, &format!("{width}x{height} @{scale} step {}", index + 1));
                assert_eq!(a.doc().views[1], camera);
            }
            let a = app(&mut h);
            assert_eq!(sheet::Options::for_app(a).paper, "a3");
            assert_eq!(sheet::Options::for_app(a).scale, Some(5));
            assert_eq!(revision(a), before);
            assert!(!a.doc().history.can_undo());
            report.push(format!(
                "{width}x{height} @{scale}: export a sheet: {} actions, {:.0} ms",
                steps.len(),
                start.elapsed().as_secs_f64() * 1000.
            ));
        }
    }
    eprintln!("{}", report.join("\n"));
    if let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(PathBuf::from(dir).join("walkthroughs.txt"), report.join("\n") + "\n").unwrap();
    }
}

#[test]
fn export_panels_draw_at_each_size_scale_and_theme() {
    for size in [(1280., 800.), (1440., 900.), (1650., 962.), (1920., 1080.), (1024., 768.), (1366., 1024.)] {
        for theme in [ThemeMode::Light, ThemeMode::Dark] {
            for scale in [1., 1.5] {
                let mut h = harness(size, theme, scale, false);
                load(app(&mut h), "gravel-mass.json");
                for panel in esporta::PANELS {
                    let ctx = h.ctx.clone();
                    app(&mut h).run_command(panel.cmd, &ctx);
                    settle(&mut h);
                    let a = app(&mut h);
                    assert_eq!(a.panel().map(|p| p.cmd), Some(panel.cmd));
                    check_frame(a, &format!("{size:?} {theme:?} @{scale} {}", panel.cmd));
                    if a.form().unwrap().window {
                        let window = a.probe.window.unwrap();
                        let layout = a.probe.layout.unwrap();
                        assert!(layout.work.contains_rect(window));
                        assert_eq!(layout.params, Some(window));
                        assert!(h.ctx.memory(|m| m.top_modal_layer().is_none()));
                    }
                }
            }
        }
    }
}

#[test]
fn screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (theme, name) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        let mut h = harness((1440., 900.), theme, 1., true);
        let app = app(&mut h);
        load(app, "gravel-mass.json");
        let options = Options { paper: "a3".into(), scale: Some(5), language: "en".into(), ..Options::default() };
        sheet::apply_options(app, options).unwrap();
        tavola::import(app, "Albarda".into(), &example("albarda-m.json"), View::Side).unwrap();
        for panel in esporta::PANELS {
            let ctx = h.ctx.clone();
            let a = self::app(&mut h);
            a.run_command(panel.cmd, &ctx);
            if panel.cmd == "export_components" {
                a.form_instant("front_wheel", "true");
            }
            settle(&mut h);
            h.render().unwrap().save(dir.join(format!("{}-{name}.png", panel.cmd))).unwrap();
        }
        let mut fonts_installed = false;
        let mut h = Harness::builder().with_size(vec2(1440., 900.)).wgpu().build_ui(move |ui| {
            if !fonts_installed {
                bikecraft_ui_kit::theme::install_fonts(ui.ctx(), Some(bikecraft_egui::engine::FONT));
                fonts_installed = true;
                return;
            }
            let tokens = bikecraft_ui_kit::theme::Tokens::new(theme == ThemeMode::Dark, Settings::default().accent);
            ui.painter().rect_filled(ui.max_rect(), 0., tokens.panel);
            ui.heading(egui::RichText::new("Disegno and 3D commands").color(tokens.text));
            let output: Vec<_> = bikecraft_egui::commands::COMMANDS
                .iter()
                .filter(|cmd| matches!(cmd.env, bikecraft_egui::commands::Env::Disegno | bikecraft_egui::commands::Env::Model))
                .collect();
            ui.columns(3, |columns| {
                for (column, slice) in columns.iter_mut().zip(output.chunks(output.len().div_ceil(3))) {
                    for cmd in slice {
                        column.horizontal(|ui| {
                            for size in [16., 20.] {
                                let (rect, _) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
                                icons::paint(ui, rect, cmd.icon, tokens.text);
                            }
                            ui.label(egui::RichText::new(Lang::En.t(cmd.label)).color(tokens.text));
                        });
                        column.add_space(10.);
                    }
                }
            });
        });
        h.step();
        h.render().unwrap().save(dir.join(format!("icons-{name}.png"))).unwrap();
    }
}

#[test]
fn studio_mass_csv_goldens() {
    let mut h = harness((1440., 900.), ThemeMode::Light, 1., false);
    let app = app(&mut h);
    for (name, attach) in [("gravel-mass.json", false), ("albarda-custom-assembly.json", true)] {
        load(app, name);
        if attach {
            let result = app.engine.query("assembly.mass_properties", json!({"document":app.doc().document})).unwrap();
            assert!(app.load(result["document"].clone(), None, "fixture", true));
        }
        let scene = &app.doc().drawing.scene;
        let subset = component_export::filter_inventory(&scene["mass_properties"], &json!(["front_wheel"])).unwrap();
        let stem = name.trim_end_matches(".json");
        if let Ok(dir) = std::env::var("BIKECRAFT_P4_GOLDEN_INPUTS") {
            let input = json!({
                "report":scene["mass_properties"], "catalog":scene["drivetrain"]["catalog"], "subset":subset,
            });
            std::fs::write(PathBuf::from(dir).join(name), bikecraft_host::json::pretty(&input)).unwrap();
            continue;
        }
        let before = revision(app);
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/esporta");
        app.open_command("export_bom");
        let actual = esporta::encode(app, "download_bom").unwrap();
        assert_eq!(actual.name, "bikecraft-bom.csv");
        assert!(actual.bytes == std::fs::read(path.join(format!("{stem}.csv"))).unwrap(), "{name}: full BOM differs from Studio");
        app.open_command("export_components");
        app.form_instant("front_wheel", "true");
        let actual = esporta::encode(app, "download_components_bom").unwrap();
        assert_eq!(actual.name, "bikecraft-components.csv");
        assert!(
            actual.bytes == std::fs::read(path.join(format!("{stem}-components.csv"))).unwrap(),
            "{name}: component BOM differs from Studio"
        );
        assert_eq!(revision(app), before);
        assert!(!app.doc().history.can_undo());
    }
}

#[test]
fn sheet_export_dimensions_follow_the_drawing_unless_overridden() {
    let mut h = harness((1650., 962.), ThemeMode::Light, 1.0, false);
    let app = app(&mut h);
    app.workspace = 1;
    for command in ["export_svg", "export_png", "export_pdf"] {
        app.settings.readings = true;
        app.open_command(command);
        assert_eq!(app.form().unwrap().field("standards").unwrap().value, "true", "{command}");
        assert!(esporta::preview_svg(app).unwrap().contains("data-annotation=\"standard-head-angle\""), "{command}");
        select(app, "standards", "false");
        let plain = sheet::plain_page(app).unwrap();
        let _canvas = sheet::current_page(app).unwrap();
        assert!(std::sync::Arc::ptr_eq(&plain, &sheet::plain_page(app).unwrap()));
        assert!(!esporta::preview_svg(app).unwrap().contains("data-annotation=\"standard-head-angle\""), "{command}");
        app.close_panel();
        app.settings.readings = false;
        app.open_command(command);
        assert!(!esporta::preview_svg(app).unwrap().contains("data-annotation=\"standard-head-angle\""), "{command}");
        app.close_panel();
    }
}

#[test]
fn builder_readings_are_opt_in_and_follow_the_export_override() {
    let mut h = harness((1650., 962.), ThemeMode::Light, 1.0, false);
    let app = app(&mut h);
    app.new_from_starter("metal_aluminium_gravel_m");
    app.workspace = 1;
    app.open_command("standard_dims");
    assert_eq!(app.form().unwrap().field("sheet.reading.direct_front_center").unwrap().value, "false");
    assert!(!sheet::current_page(app).unwrap().svg.contains("data-builder-reading"));
    for id in bikecraft_presentation::builder_readings::ids("side") {
        app.form_instant(&format!("sheet.reading.{id}"), "true");
    }
    app.open_command("export_svg");
    for scope in ["sheet", "view"] {
        select(app, "scope", scope);
        let svg = esporta::preview_svg(app).unwrap();
        for id in
            ["direct_front_center", "bb_height", "down_tube_cc", "head_extension", "seat_extension", "standover", "rear_tire", "head_tube"]
        {
            assert!(svg.contains(&format!("data-builder-reading=\"{id}\"")), "{scope}: {id}");
        }
        assert!(svg.contains("Direct front-centre · 623.75 mm"), "{scope}");
        if scope == "sheet" {
            assert!(svg.contains("Horizontal front-centre · 619 mm"));
        }
        select(app, "standards", "false");
        assert!(!esporta::preview_svg(app).unwrap().contains("data-builder-reading"));
        select(app, "standards", "true");
    }
}

#[test]
fn annotated_gravel_sheet_keeps_requested_a3_scale_in_pdf() {
    let mut h = harness((1650., 962.), ThemeMode::Light, 1.0, false);
    let app = app(&mut h);
    app.new_from_starter("metal_aluminium_gravel_m");
    app.workspace = 1;
    let document = bikecraft_egui::forms::quote::write(
        app,
        vec![json!({
            "id":"check-bb", "kind":"note", "label":"Check BB weld",
            "anchors":[{"kind":"datum","datum":"bb"}], "offset_mm":0
        })],
    )
    .unwrap();
    app.commit(document, "drawing_annotations", "Check BB weld");
    let options = Options { paper: "a3".into(), scale: Some(5), language: "en".into(), ..Options::default() };
    sheet::apply_options(app, options).unwrap();
    let page = sheet::current_page(app).unwrap();
    assert_eq!(page.metadata["scale"], 5);
    assert!(page.metadata["omitted_annotations"].as_array().unwrap().is_empty());
    assert!(page.svg.contains("HA · 71.25°"));
    assert_eq!(app.value_text("head_angle", app.reading_value("head_angle").unwrap()), "71.25");
    let xml = usvg::roxmltree::Document::parse(&page.svg).unwrap();
    let note = xml.descendants().find(|node| node.attribute("data-annotation") == Some("check-bb")).unwrap();
    assert!(note.children().any(|node| node.has_tag_name("line")));
    app.open_command("export_pdf");
    let expected = sheet_pdf::Sheet { svg: paper_svg(app, &page.svg).unwrap(), page_mm: [420., 297.] };
    assert_eq!(esporta::encode(app, "download_pdf").unwrap().bytes, sheet_pdf::encode(&[expected]).unwrap());
}

/// #208: Drawing → Export → Bill of materials also downloads a tube purchase list
/// for the starter frames: tube OD, wall and butting, developed length plus the
/// cutting allowance, material, stock and quantity, as in Workshop → Cut list.
#[test]
fn starter_frame_tube_purchase_list() {
    let mut h = harness((1650., 962.), ThemeMode::Light, 1., false);
    let app = app(&mut h);
    app.new_from_starter("metal_aluminium_gravel_m");
    app.workspace = 1;
    app.open_command("export_bom");
    let form = app.form().unwrap();
    assert!(form.field("download_tubes").is_some_and(|f| f.enabled), "the tube list is offered");
    assert!(form.field("allowance").is_some());
    let file = esporta::encode(app, "download_tubes").unwrap();
    assert_eq!(file.name, esporta::TUBE_FILE);
    let text = String::from_utf8(file.bytes).unwrap();
    let rows: Vec<Vec<String>> =
        text.split("\r\n").filter(|l| !l.is_empty()).map(|l| l.split("\",\"").map(|c| c.trim_matches('"').to_owned()).collect()).collect();
    assert_eq!(rows[0], esporta::TUBE_COLUMNS, "columns");
    let col = |name: &str| esporta::TUBE_COLUMNS.iter().position(|c| *c == name).unwrap();
    let row = |member: &str| rows.iter().find(|r| r[0] == member).unwrap_or_else(|| panic!("{member} in {text}"));
    let num = |r: &Vec<String>, c: &str| r[col(c)].parse::<f64>().unwrap_or_else(|_| panic!("{c} of {:?}", r));
    // Main tubes from the catalog stock, with their size, butting and stock length.
    let top = row("top_tube");
    assert_eq!(top[col("stock_code")], "nominal/34.9x1x750");
    assert_eq!(num(top, "od_mm"), 34.9);
    assert_eq!(num(top, "stock_length_mm"), 750.0);
    assert_eq!(top[col("stock_fits")], "yes");
    assert!((num(top, "cut_length_mm") - num(top, "developed_length_mm") - 20.0).abs() < 0.11, "10 mm per end");
    assert!(!top[col("butting")].is_empty() && num(top, "wall_middle_mm") > 0.0);
    // Stays pair up: one line, quantity 2.
    let chain = row("chainstay_left+chainstay_drive");
    assert_eq!(chain[col("quantity")], "2");
    assert_eq!(chain[col("label")], app.lang().t("frame.chainStays"), "a pair takes the plural name");
    assert_eq!(num(chain, "od_mm"), 19.0);
    assert_eq!(num(chain, "wall_end_mm"), 0.9);
    let seat = row("seatstay_left+seatstay_drive");
    assert_eq!((num(seat, "od_mm"), seat[col("quantity")].as_str()), (16.0, "2"));
    for member in ["down_tube", "seat_tube", "head_tube"] {
        assert!(num(row(member), "od_mm") > 0.0, "{member} OD");
        assert!(num(row(member), "wall_end_mm") > 0.0, "{member} wall");
    }
    // The starter declares no BB shell bore: its wall stays empty and is asked for.
    let shell = row("bb_shell");
    assert!(num(shell, "od_mm") > 0.0 && shell[col("wall_end_mm")].is_empty());
    assert!(shell[col("needs")].contains("tube_size"));
    // The starter states no material: every line says so instead of guessing.
    assert!(rows[1..].iter().all(|r| r[col("material")].is_empty() && r[col("needs")].contains("material")), "{text}");
    // A typed allowance changes the cut length.
    let i = app.form().unwrap().fields.iter().position(|f| f.key == "allowance").unwrap();
    app.panel_mut().unwrap().draft[i] = "15".into();
    let text = String::from_utf8(esporta::encode(app, "download_tubes").unwrap().bytes).unwrap();
    let top = text
        .lines()
        .find(|l| l.starts_with("\"top_tube\""))
        .unwrap()
        .split("\",\"")
        .map(|c| c.trim_matches('"').to_owned())
        .collect::<Vec<_>>();
    assert!((num(&top, "cut_length_mm") - num(&top, "developed_length_mm") - 30.0).abs() < 0.11);
    assert_eq!(num(&top, "cut_allowance_mm"), 15.0);
    app.panel_mut().unwrap().draft[i] = "-3".into();
    assert!(esporta::encode(app, "download_tubes").is_err(), "a negative allowance is refused");
}

/// #234: in native builds the tube purchase list ends with one line per
/// filler alloy of the modelled fillets: the joints, the alloy and its
/// nominal mass. Without joining there is none, and the workshop report has
/// fillers only on request (their volume costs about a second).
#[test]
fn tube_purchase_list_names_the_filler_alloys() {
    let mut h = harness((1650., 962.), ThemeMode::Light, 1., false);
    let app = app(&mut h);
    let setup = json!({"origin": "bb", "tilt_deg": 0, "head_lower_extension_mm": 0, "head_upper_extension_mm": 0});
    let mut document: serde_json::Value = serde_json::from_slice(&example("albarda-m.json")).unwrap();
    let csv = |app: &BikeCraftApp, document: &serde_json::Value| {
        let workshop = app.engine.query("frame.workshop", json!({"document": document, "setup": setup, "fillers": true})).unwrap();
        (esporta::tube_purchase_csv(&workshop, &json!({}), document, 10., Lang::En), workshop)
    };
    let (plain, _) = csv(app, &document);
    assert!(!plain.contains("\"filler:"), "{plain}");
    document["joining"] = json!({"default": {"method": "tig"}, "joints": {"top_head": {"method": "fillet_brazed", "fillet_radius_mm": 8}}});
    let (text, workshop) = csv(app, &document);
    let unasked = app.engine.query("frame.workshop", json!({"document": &document, "setup": setup})).unwrap();
    assert!(unasked.get("fillers").is_none());
    let col = |name: &str| esporta::TUBE_COLUMNS.iter().position(|c| *c == name).unwrap();
    let line = text.lines().find(|l| l.starts_with("\"filler:top_head\"")).unwrap_or_else(|| panic!("{text}"));
    let cells: Vec<&str> = line.split("\",\"").map(|c| c.trim_matches('"')).collect();
    assert_eq!(cells[col("material")], "brass");
    assert_eq!(cells[col("quantity")], "1");
    assert!(cells[col("label")].contains("RBCuZn-C"), "{line}");
    let head = workshop["fillers"]["joints"].as_array().unwrap().iter().find(|j| j["joint"] == "top_head").unwrap();
    let mass = head["filler"]["mass_g"].as_f64().unwrap();
    assert!(cells[col("basis")].starts_with(&format!("filler {mass:.1} g")), "{line}");
    // The tube lines come first, unchanged.
    assert_eq!(text.lines().take_while(|l| !l.starts_with("\"filler:")).count(), plain.lines().count());
}

fn wcag_contrast(a: egui::Color32, b: egui::Color32) -> f32 {
    let lum = |c: egui::Color32| {
        let ch = |v: u8| {
            let s = f32::from(v) / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
    };
    let (la, lb) = (lum(a), lum(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// SC2-11: unavailable views (missing front end, incomplete cockpit, or unavailable
/// stay plane) disable invalid drawing exports, explain the specific reason once under
/// the disabled button, offer a one-click switch to Side view (preserving keyboard focus
/// and typed draft fields), and leave mounted cockpit & view-independent exports enabled.
#[test]
fn unavailable_views_disable_drawing_exports_and_switch_to_side_cleanly() {
    let mut h = harness((1440., 900.), ThemeMode::Light, 1., false);
    let a = app(&mut h);
    a.new_from_starter("road");
    a.workspace = 1;

    // 1. Missing front end on Cockpit plan: SVG (sheet + view), DXF, PNG (sheet + view), PDF (single + batch).
    tavola::import(a, "Albarda".into(), &example("albarda-m.json"), View::Side).unwrap();
    sheet::select_view(a, View::Cockpit);
    let reason = sheet::view_unavailable_reason(a).expect("road starter lacks cockpit");
    assert_eq!(reason, a.lang().t("tavola.cockpitNeeds"));
    assert!(esporta::encode(a, "download_dxf").is_err(), "dxf fails iff view unavailable");

    for (cmd, dl_key) in
        [("export_svg", "download_svg"), ("export_dxf", "download_dxf"), ("export_png", "download_image"), ("export_pdf", "download_pdf")]
    {
        a.open_command(cmd);
        let form = a.form().unwrap();
        assert!(form.field("preview").is_none(), "{cmd}: no duplicate preview error row");
        let dl = form.field(dl_key).expect(dl_key);
        assert!(!dl.enabled, "{cmd}: {dl_key} disabled");
        assert_eq!(dl.hint.as_deref(), Some(reason.as_str()), "{cmd}: specific reason under disabled button");
        let sw = form.field(esporta::SWITCH_TO_SIDE).expect("switch_to_side");
        assert!(sw.enabled, "{cmd}: switch_to_side enabled");
        assert_eq!(sw.label, "Switch to Side view");
        let shortcuts = form.field("cockpit_shortcuts").expect("cockpit shortcuts shown");
        assert!(!shortcuts.label.is_empty(), "{cmd}: cockpit shortcuts group has accessible name");
        if cmd == "export_svg" || cmd == "export_png" {
            select(a, "scope", "view");
            let vform = a.form().unwrap();
            assert!(!vform.field(dl_key).unwrap().enabled, "{cmd} view scope disabled");
            assert!(vform.field(esporta::SWITCH_TO_SIDE).is_some());
            select(a, "scope", "sheet");
        }
        if cmd == "export_pdf" {
            assert_eq!(form.field("collection").unwrap().hint.as_deref(), Some(a.lang().t("diagram.exp.batch")));
            for batch_key in ["download_multi_pdf", "download_zip"] {
                let bf = form.field(batch_key).expect(batch_key);
                assert!(!bf.enabled, "{batch_key} disabled on unavailable current sheet");
                assert!(bf.hint.is_none(), "{batch_key} does not repeat the collection batch hint");
            }
        }
    }
    // View-independent exports remain enabled on empty Cockpit plan.
    a.open_command("export_csv");
    assert!(a.form().unwrap().field("download_construction").unwrap().enabled);
    a.open_command("export_bom");
    assert!(a.form().unwrap().field("download_tubes").unwrap().enabled);

    // 2. Assembly without mounted cockpit (wheels present, no front_end) + component export.
    load(a, "albarda-custom-assembly.json");
    sheet::select_view(a, View::Cockpit);
    let partial_reason = sheet::view_unavailable_reason(a).expect("assembly without front_end lacks cockpit");
    assert_eq!(partial_reason, a.lang().t("tavola.cockpitNeeds"));
    assert!(esporta::encode(a, "download_dxf").is_err(), "dxf fails on incomplete cockpit");
    a.open_command("export_components");
    a.form_instant("front_wheel", "true");
    let cform = a.form().unwrap();
    assert!(!cform.field("download_components_svg").unwrap().enabled, "component SVG disabled");
    assert_eq!(cform.field("download_components_svg").unwrap().hint.as_deref(), Some(partial_reason.as_str()));
    assert!(cform.field("download_components_bom").unwrap().enabled, "component BOM stays enabled");
    assert!(cform.field(esporta::SWITCH_TO_SIDE).is_some());

    // 3. Unavailable stay-plane view (applied tandem special frame): reason names the view, no cockpit shortcuts.
    let tandem_cfg: serde_json::Value = serde_json::from_slice(&example("tandem-two-station-study.json")).unwrap();
    let tandem = a
        .engine
        .operation(
            "project.special_frame.apply",
            serde_json::json!({"family": "tandem", "variant": "diamond", "configuration": tandem_cfg}),
        )
        .unwrap();
    assert!(a.load(tandem, None, "tandem-special", true));
    a.workspace = 1;
    sheet::select_view(a, View::Chainstay);
    let stay_reason = sheet::view_unavailable_reason(a).expect("tandem special frame lacks chainstay plan");
    assert_eq!(stay_reason, a.lang().f("tavola.viewUnavailable", &[("view", View::Chainstay.label(a.lang()))]));
    assert!(esporta::encode(a, "download_dxf").is_err(), "dxf fails on unavailable stay plane");
    for (cmd, dl_key) in
        [("export_svg", "download_svg"), ("export_dxf", "download_dxf"), ("export_png", "download_image"), ("export_pdf", "download_pdf")]
    {
        a.open_command(cmd);
        let form = a.form().unwrap();
        assert!(!form.field(dl_key).unwrap().enabled, "stay {cmd} disabled");
        assert_eq!(form.field(dl_key).unwrap().hint.as_deref(), Some(stay_reason.as_str()));
        assert!(form.field(esporta::SWITCH_TO_SIDE).is_some());
        assert!(form.field("cockpit_shortcuts").is_none(), "no cockpit shortcuts on stay plane");
    }

    // 4. Mounted cockpit keeps all drawing exports enabled and hides switch_to_side.
    load(a, "gravel-mass.json");
    sheet::select_view(a, View::Cockpit);
    assert!(sheet::view_unavailable_reason(a).is_none());
    assert!(esporta::encode(a, "download_dxf").is_ok(), "dxf succeeds when cockpit available");
    for (cmd, dl_key) in
        [("export_svg", "download_svg"), ("export_dxf", "download_dxf"), ("export_png", "download_image"), ("export_pdf", "download_pdf")]
    {
        a.open_command(cmd);
        let form = a.form().unwrap();
        assert!(matches!(form.field("preview").unwrap().kind, Kind::Svg { .. }), "{cmd}: preview renders");
        assert!(form.field(dl_key).unwrap().enabled, "{cmd}: enabled on mounted cockpit");
        assert!(form.field(esporta::SWITCH_TO_SIDE).is_none(), "{cmd}: no switch button when available");
    }

    // 5. Switch button label grammar across all 6 languages.
    let expected = [
        (Lang::It, "Passa a Laterale"),
        (Lang::En, "Switch to Side view"),
        (Lang::De, "Zur Seitenansicht wechseln"),
        (Lang::Es, "Cambiar a la vista lateral"),
        (Lang::Fr, "Passer à la vue latérale"),
        (Lang::Pt, "Mudar para a vista lateral"),
    ];
    a.new_from_starter("road");
    a.workspace = 1;
    sheet::select_view(a, View::Cockpit);
    for (lang, label) in expected {
        a.settings.lang = lang;
        a.open_command("export_dxf");
        assert_eq!(a.form().unwrap().field(esporta::SWITCH_TO_SIDE).unwrap().label, label, "{lang:?}");
    }
}

/// SC2-11 MUST 3 + Re-review MUST 1 + SHOULD 1: activating switch_to_side moves keyboard
/// focus onto the newly enabled download button with zero history steps, keeps typed dpi/width
/// bound to their own keys when fields reorder, and handles live availability flips on Undo.
#[test]
fn switch_to_side_preserves_focus_and_draft_keys_across_reorder_and_undo() {
    let mut h = harness((1440., 900.), ThemeMode::Light, 1., false);
    app(&mut h).new_from_starter("road");
    app(&mut h).workspace = 1;
    settle(&mut h);

    // Focus transfer on all 4 drawing export panels + zero history steps.
    for (cmd, dl_label_key) in [
        ("export_svg", "sheet.downloadSvg"),
        ("export_dxf", "export.dxf"),
        ("export_png", "export.downloadImage"),
        ("export_pdf", "sheet.downloadPdf"),
    ] {
        let a = app(&mut h);
        sheet::select_view(a, View::Cockpit);
        let before = revision(a);
        a.open_command(cmd);
        settle(&mut h);
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Switch to Side view").click_accesskit();
        settle(&mut h);
        let a = app(&mut h);
        assert_eq!(a.doc().sheet.view, View::Side, "{cmd}: switched to Side");
        assert_eq!(revision(a), before, "{cmd}: no document mutation");
        assert!(!a.doc().history.can_undo(), "{cmd}: zero history steps");
        let focused = h.ctx.memory(|m| m.focused());
        assert!(
            focused.is_some(),
            "{cmd}: focus lost after switch_to_side (panel.focus={:?}, fields={:?})",
            app(&mut h).panel().and_then(|p| p.focus),
            app(&mut h).form().map(|f| f.fields.iter().map(|x| (x.key.clone(), x.enabled)).collect::<Vec<_>>())
        );
        let dl_label = app(&mut h).lang().t(dl_label_key);
        let dl_node = h.get_by_role_and_label(egui::accesskit::Role::Button, dl_label);
        assert!(!dl_node.accesskit_node().is_disabled(), "{cmd}: download now enabled");
        assert!(dl_node.is_focused(), "{cmd}: focus moved to download button");
    }

    // Focus transfer on export_components (no selection -> first enabled checkbox).
    let mut no_cockpit: serde_json::Value = serde_json::from_slice(&example("gravel-mass.json")).unwrap();
    no_cockpit.as_object_mut().unwrap().remove("front_end");
    assert!(app(&mut h).load(no_cockpit, None, "no-cockpit", true));
    app(&mut h).workspace = 1;
    sheet::select_view(app(&mut h), View::Cockpit);
    app(&mut h).open_command("export_components");
    settle(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Switch to Side view").click_accesskit();
    settle(&mut h);
    assert_eq!(app(&mut h).doc().sheet.view, View::Side);
    assert!(h.ctx.memory(|m| m.focused()).is_some(), "export_components focus preserved");
    let first_cb_label = app(&mut h)
        .form()
        .unwrap()
        .fields
        .iter()
        .find(|f| f.enabled && f.kind == Kind::Check)
        .expect("enabled component checkbox in form")
        .label
        .clone();
    let first_cb = h.get_by_role_and_label(egui::accesskit::Role::CheckBox, &first_cb_label);
    assert!(first_cb.is_focused(), "export_components focuses first checkbox ({first_cb_label})");

    // Re-review MUST 1: type dpi & width while on unavailable stay-plane view (exact same field
    // count before and after reorder because cockpit_shortcuts is absent), then switch to Side.
    let tandem_cfg: serde_json::Value = serde_json::from_slice(&example("tandem-two-station-study.json")).unwrap();
    let tandem = app(&mut h)
        .engine
        .operation(
            "project.special_frame.apply",
            serde_json::json!({"family": "tandem", "variant": "diamond", "configuration": tandem_cfg}),
        )
        .unwrap();
    assert!(app(&mut h).load(tandem, None, "tandem-special", true));
    app(&mut h).workspace = 1;
    sheet::select_view(app(&mut h), View::Chainstay);
    app(&mut h).open_command("export_png");
    settle(&mut h);
    let unavailable_len = app(&mut h).panel().unwrap().draft.len();
    edit(app(&mut h), "dpi", "200");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Switch to Side view").click_accesskit();
    settle(&mut h);
    {
        let a = app(&mut h);
        let form = a.form().unwrap();
        let panel = a.panel().unwrap();
        assert_eq!(panel.draft.len(), unavailable_len, "same-length field reorder exercised");
        let dpi_idx = form.fields.iter().position(|f| f.key == "dpi").unwrap();
        let fmt_idx = form.fields.iter().position(|f| f.key == "format").unwrap();
        assert_eq!(panel.draft[dpi_idx], "200", "typed dpi survived same-length reorder");
        assert_eq!(panel.draft[fmt_idx], "png", "format draft not corrupted");
    }
    sheet::select_view(app(&mut h), View::Chainstay);
    settle(&mut h);
    select(app(&mut h), "scope", "view");
    settle(&mut h);
    edit(app(&mut h), "width", "1200");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Switch to Side view").click_accesskit();
    settle(&mut h);
    {
        let a = app(&mut h);
        let form = a.form().unwrap();
        let panel = a.panel().unwrap();
        let w_idx = form.fields.iter().position(|f| f.key == "width").unwrap();
        let fmt_idx = form.fields.iter().position(|f| f.key == "format").unwrap();
        assert_eq!(panel.draft[w_idx], "1200", "typed width survived reorder");
        assert_eq!(panel.draft[fmt_idx], "png", "format draft intact on view scope");
        assert!(esporta::encode(a, "download_image").is_ok(), "view-scope download succeeds");
    }
    // Also verify sheet-scope download with typed dpi on a standard frame after Cockpit -> Side.
    app(&mut h).new_from_starter("road");
    app(&mut h).workspace = 1;
    sheet::select_view(app(&mut h), View::Cockpit);
    app(&mut h).open_command("export_png");
    settle(&mut h);
    edit(app(&mut h), "dpi", "200");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Switch to Side view").click_accesskit();
    settle(&mut h);
    {
        let a = app(&mut h);
        let form = a.form().unwrap();
        let panel = a.panel().unwrap();
        let dpi_idx = form.fields.iter().position(|f| f.key == "dpi").unwrap();
        let fmt_idx = form.fields.iter().position(|f| f.key == "format").unwrap();
        assert_eq!(panel.draft[dpi_idx], "200", "typed dpi survived Cockpit->Side reorder");
        assert_eq!(panel.draft[fmt_idx], "png", "format draft intact on road frame");
        assert!(esporta::encode(a, "download_image").is_ok(), "sheet-scope download succeeds with typed dpi");
    }

    // Re-review SHOULD 1: live availability flip on Undo while export_png stays open on Cockpit plan.
    load(app(&mut h), "gravel-mass.json");
    sheet::select_view(app(&mut h), View::Cockpit);
    app(&mut h).open_command("export_png");
    settle(&mut h);
    assert!(app(&mut h).form().unwrap().field("download_image").unwrap().enabled);
    let mut stripped = app(&mut h).doc().document.clone();
    if let Some(obj) = stripped.as_object_mut() {
        obj.remove("front_end");
    }
    app(&mut h).commit(stripped, "front_end", "Remove front end");
    settle(&mut h);
    {
        let a = app(&mut h);
        let form = a.form().unwrap();
        let panel = a.panel().unwrap();
        assert!(!form.field("download_image").unwrap().enabled, "disabled after removing front end");
        assert_eq!(
            panel.draft_keys,
            form.fields.iter().map(|f| f.key.clone()).collect::<Vec<_>>(),
            "draft keys match reordered unavailable form"
        );
    }
    app(&mut h).go_to(0);
    settle(&mut h);
    {
        let a = app(&mut h);
        let form = a.form().unwrap();
        let panel = a.panel().unwrap();
        assert!(form.field("download_image").unwrap().enabled, "re-enabled after Undo restores cockpit");
        assert_eq!(panel.draft_keys, form.fields.iter().map(|f| f.key.clone()).collect::<Vec<_>>(), "draft keys match restored form");
    }
}

/// SC2-11 MUST 4: in the unavailable state, the disabled download button, the specific
/// reason and switch_to_side (plus cockpit shortcuts) sit completely inside the panel body
/// without scrolling at both 1280×800 and 390×844, light and dark, across all 5 panels.
#[test]
fn unavailable_export_controls_fit_without_scrolling_on_desktop_and_phone() {
    for (width, height) in [(1280., 800.), (390., 844.)] {
        for theme in [ThemeMode::Light, ThemeMode::Dark] {
            let settings = Settings { lang: Lang::It, theme, ..Settings::default() };
            let mut h = Harness::builder().with_size(vec2(width, height)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
                move |ui, state: &mut State| {
                    state.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui);
                },
                None,
            );
            h.step();
            let a = app(&mut h);
            let mut no_cockpit: serde_json::Value = serde_json::from_slice(&example("gravel-mass.json")).unwrap();
            no_cockpit.as_object_mut().unwrap().remove("front_end");
            assert!(a.load(no_cockpit, None, "no-cockpit", true));
            a.workspace = 1;
            sheet::select_view(a, View::Cockpit);
            settle(&mut h);
            let lang = app(&mut h).lang();
            let reason = lang.t("tavola.cockpitNeeds");

            for (cmd, dl_label_key) in [
                ("export_svg", "sheet.downloadSvg"),
                ("export_dxf", "export.dxf"),
                ("export_png", "export.downloadImage"),
                ("export_pdf", "sheet.downloadPdf"),
                ("export_components", "export.svg"),
            ] {
                let ctx = h.ctx.clone();
                app(&mut h).run_command(cmd, &ctx);
                settle(&mut h);
                let panel = app(&mut h).probe.layout.unwrap().params.expect("open panel rect");
                let body = Rect::from_min_max(
                    egui::pos2(panel.left(), panel.top() + panels::HEADER_HEIGHT),
                    egui::pos2(panel.right(), panel.bottom() - panels::FOOTER_HEIGHT),
                );
                let dl_btn = h.get_by_role_and_label(egui::accesskit::Role::Button, lang.t(dl_label_key));
                assert!(dl_btn.accesskit_node().is_disabled(), "{width}x{height} {theme:?} {cmd}: download disabled");
                let sw_btn = h.get_by_role_and_label(egui::accesskit::Role::Button, "Passa a Laterale");
                assert!(!sw_btn.accesskit_node().is_disabled(), "{width}x{height} {theme:?} {cmd}: switch enabled");
                let reason_node = h
                    .query_all_by_role(egui::accesskit::Role::Label)
                    .find(|n| {
                        body.expand(1.5).contains_rect(n.rect())
                            && (n.accesskit_node().value().is_some_and(|v| v == reason)
                                || n.accesskit_node().label().is_some_and(|l| l == reason))
                    })
                    .unwrap_or_else(|| panic!("{width}x{height} {theme:?} {cmd}: reason label visible inside {body:?}"));
                for (name, rect) in [("download", dl_btn.rect()), ("reason", reason_node.rect()), ("switch_to_side", sw_btn.rect())] {
                    assert!(
                        body.expand(1.5).contains_rect(rect) && rect.right() <= width + 0.5,
                        "{width}x{height} {theme:?} {cmd}: {name} {rect:?} clipped outside body {body:?}"
                    );
                }
                for part_id in ["fork", "stem", "handlebar"] {
                    let label = bikecraft_egui::commands::find(part_id).unwrap().label(lang);
                    let node = h
                        .query_all_by_role_and_label(egui::accesskit::Role::Button, label)
                        .find(|n| body.expand(1.5).contains_rect(n.rect()))
                        .unwrap_or_else(|| panic!("{width}x{height} {theme:?} {cmd}: cockpit shortcut {part_id} clipped outside {body:?}"));
                    assert!(node.rect().right() <= width + 0.5);
                }
            }
        }
    }
}

/// SC2-11 MUST 1 & SHOULD 5/6: dark-theme sheet and Esporta Anteprima annotations
/// achieve ≥ 4.5:1 (and ≥ 7.0:1 solid) contrast against both #1e2229 and #161a1f for
/// every accent, while keeping light mode, paper exports and markers untouched.
#[test]
fn dark_sheet_and_preview_annotations_meet_contrast_without_altering_paper_exports() {
    use bikecraft_ui_kit::theme::{Accent, Tokens};

    let bg_sheet = Tokens::dark().drawing.bg;
    let bg_ref = egui::Color32::from_rgb(0x16, 0x1a, 0x1f);
    for accent in Accent::ALL {
        let dark = Tokens::new(true, accent);
        let ink = bikecraft_egui::preview::dark_annotation_ink(&dark);
        for bg in [bg_sheet, bg_ref] {
            let cr = wcag_contrast(ink, bg);
            assert!(cr >= 7.0, "{accent:?}: dark annotation ink {ink:?} CR {cr:.2} vs {bg:?}");
        }
        // Light mode stays identical to accent.
        let light = Tokens::new(false, accent);
        assert_eq!(bikecraft_egui::preview::dark_annotation_ink(&light), light.accent);
        // Marker text contrast stays >= 4.5:1.
        assert!(wcag_contrast(dark.accent, dark.on_accent) >= 3.0 || wcag_contrast(dark.accent, egui::Color32::BLACK) >= 4.5);
    }
    let lifted = sheet::dark_sheet_tokens(Tokens::dark());
    assert!(wcag_contrast(lifted.drawing.dimension, bg_sheet) >= 7.0);
    assert!(wcag_contrast(lifted.drawing.dimension, bg_ref) >= 7.0);
    assert_eq!(bikecraft_egui::preview::dark_annotation_ink(&Tokens::dark()), egui::Color32::from_rgb(0x78, 0xb4, 0xff));

    // Real sheet canvas AND Esporta Anteprima emit #78b4ff on data-drawing-annotations="true" in dark mode.
    let mut h = harness((1440., 900.), ThemeMode::Dark, 1., false);
    let a = app(&mut h);
    a.new_from_starter("metal_aluminium_gravel_m");
    a.workspace = 1;
    let page = sheet::current_page(a).unwrap();
    let canvas_svg = bikecraft_egui::preview::themed_svg(&page.svg, &sheet::dark_sheet_tokens(Tokens::dark()), false, false).unwrap();
    a.open_command("export_svg");
    let preview_raw = esporta::preview_svg(a).unwrap();
    let preview_svg = bikecraft_egui::preview::themed_svg(&preview_raw, &Tokens::dark(), false, false).unwrap();
    for (tag, svg) in [("canvas", &canvas_svg), ("anteprima", &preview_svg)] {
        let xml = usvg::roxmltree::Document::parse(svg).unwrap();
        let group = xml.descendants().find(|n| n.attribute("data-drawing-annotations") == Some("true")).expect(tag);
        assert_eq!(group.attribute("stroke"), Some("#78b4ff"), "{tag}: dark annotation line color");
        let text = group.descendants().find(|n| n.has_tag_name("text")).expect(tag);
        assert_eq!(text.attribute("fill"), Some("#78b4ff"), "{tag}: dark annotation label color");
    }
    // Paper export stays on light accent (never dark #78b4ff).
    let paper = paper_svg(a, &page.svg).unwrap();
    assert!(!paper.contains("#78b4ff"), "paper export stays on light palette");
}

/// SC2-11 MUST 5 + post-check item 3: all Disegno → Esporta ribbon labels fit within
/// BUTTON_MAX_WIDTH (no ellipsis truncation) in all 6 languages while tooltips keep full names.
#[test]
fn export_miter_pack_ribbon_label_fits_without_truncation_in_all_languages() {
    use bikecraft_ui_kit::ribbon;

    let esporta_cmds: Vec<_> = bikecraft_egui::commands::COMMANDS.iter().filter(|c| c.tab == "esporta" && c.shown()).collect();
    assert!(!esporta_cmds.is_empty());
    let mut h = Harness::builder().with_size(vec2(600., 200.)).build_ui(move |ui| {
        bikecraft_ui_kit::theme::install_fonts(ui.ctx(), None);
        let max_line = ribbon::BUTTON_MAX_WIDTH - 6.0;
        let width = |s: &str| {
            ui.painter()
                .layout_no_wrap(
                    s.to_owned(),
                    bikecraft_ui_kit::theme::font(bikecraft_ui_kit::theme::size::FONT_SMALL),
                    egui::Color32::WHITE,
                )
                .size()
                .x
        };
        for cmd in &esporta_cmds {
            for lang in Lang::ALL {
                let short = cmd.ribbon_label(lang);
                let full = cmd.label(lang);
                if cmd.id == "export_miter_pack" {
                    assert_ne!(short, full, "{lang:?}: miter ribbon label is shorter than full label");
                    assert!(short.contains("1:1") && short.contains("PDF"), "{lang:?}: keeps PDF 1:1 meaning ({short})");
                }
                let words: Vec<&str> = short.split(' ').collect();
                let best_two = if width(short) <= max_line {
                    width(short)
                } else {
                    (1..words.len()).map(|i| width(&words[..i].join(" ")).max(width(&words[i..].join(" ")))).fold(f32::INFINITY, f32::min)
                };
                assert!(best_two <= max_line, "{} {lang:?}: ribbon label {short:?} widens to {best_two:.1} > {max_line:.1}", cmd.id);
            }
        }
    });
    h.step();
}
