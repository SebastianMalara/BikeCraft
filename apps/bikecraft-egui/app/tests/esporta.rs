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
use egui_kittest::Harness;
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
    assert_eq!(file.name, result["filename"].as_str().unwrap());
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
    assert_eq!(list.bytes, esporta::mass_csv(&report, &[]).as_bytes());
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
                        let screen = Rect::from_min_size(Pos2::ZERO, a.probe.screen_size);
                        assert!(screen.contains_rect(window));
                        assert!(window.width() <= screen.width() * 0.85 + 0.5);
                        assert!(window.height() <= screen.height() * 0.85 + 0.5);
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
        assert_eq!(actual.name, "bikecraft-distinta.csv");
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
            assert!(svg.contains("Horizontal front-centre · 618.98 mm"));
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
