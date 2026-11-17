//! Core-backed behavioural witnesses and real egui interaction for area 3.
use super::*;
use crate::{
    area::{Area, Cx, Request},
    core::Engine,
    i18n::{I18n, LANGUAGES},
    project::{road, Project},
};
use eframe::egui;
use serde_json::{json, Value};
use std::sync::Arc;

fn guide(project: &mut Project) {
    let editor = cables::Editor::new(project.document(), "guides", None);
    project.edit("assembly.cables", editor.changes(project.document(), false).unwrap(), None).unwrap();
}
fn route(project: &mut Project) {
    let editor = cables::Editor::new(project.document(), "routes", None);
    project.edit("assembly.cables", editor.changes(project.document(), false).unwrap(), None).unwrap();
}
fn cargo_save(project: &mut Project, kind: &'static str) {
    let editor = cargo::Editor::new(kind, project.document(), &project.preview()["cargo"]);
    project.edit("assembly.cargo", editor.changes(false).unwrap(), None).unwrap();
}
fn assembled() -> Project {
    let mut p = road();
    p.edit("assembly.rack", json!({"changes":{}}), None).unwrap();
    guide(&mut p);
    route(&mut p);
    for kind in ["frame_bag", "rack_load", "pannier_left", "pannier_right"] {
        cargo_save(&mut p, kind);
    }
    p.edit("assembly.accessories", json!({"mounts":[{"id":"water","tube":"down_tube","equipment":"bottle"}]}), None)
        .unwrap();
    p.edit("assembly.mass_properties", json!({"changes":{}}), None).unwrap();
    let mut components = json!({});
    for row in masses::rows(&p.preview()["mass_properties"]).into_iter().filter(|r| r["type"] == "inventory") {
        components[row["id"].as_str().unwrap()] = json!({"basis":"declared","mass_g":500,"mass_uncertainty_g":1,"center_uncertainty_mm":[1,1,1],"source":"Measured component inventory","center_basis":"assumed","center_mm":[0,0,300],"center_source":"Balance fixture"});
    }
    let load = |id, label, category, mass, center: Value| json!({"id":id,"label":label,"category":category,"record":{"basis":"measured","mass_g":mass,"mass_uncertainty_g":1,"center_uncertainty_mm":[1,1,1],"source":"Calibrated scale","center_basis":"declared","center_mm":center,"center_source":"Balance fixture"}});
    p.edit("project.geometry",json!({"mass_properties_changes":{"components":components,"loads":[load("rider","Rider","rider",75000,json!([30,0,1000])),load("cargo","Cargo","cargo",5000,json!([-300,0,500]))],"ground_uncertainty":{"front_axle_xz_mm":[1,1],"rear_axle_xz_mm":[1,1],"front_radius_mm":1,"rear_radius_mm":1,"source":"Measured tolerances"}}}),None).unwrap();
    p
}

#[test]
fn cable_lists_ports_references_and_history_match_studio() {
    let mut p = road();
    guide(&mut p);
    assert_eq!(p.document()["cables"]["guides"][0]["id"], "guida-1");
    let mut port = cables::Editor::new(p.document(), "guides", None);
    port.draft["kind"] = json!("port");
    port.draft["channels"] = json!(4);
    port.draft["stand_off_mm"] = json!(9);
    p.edit("assembly.cables", port.changes(p.document(), false).unwrap(), None).unwrap();
    let saved = &p.document()["cables"]["guides"][1];
    assert_eq!(saved["channels"], 1);
    assert_eq!(saved["stand_off_mm"], 0.0);
    let mut editor = cables::Editor::new(p.document(), "routes", None);
    editor.points[0].attached = true;
    editor.points[0].guide = "guida-1".into();
    editor.points[1].position = [500.0, 20.0, 450.0];
    p.edit("assembly.cables", editor.changes(p.document(), false).unwrap(), None).unwrap();
    assert_eq!(
        cables::Editor::new(p.document(), "guides", Some("guida-1")).changes(p.document(), true),
        Err("cables.error.inUse")
    );
    let before = p.document().clone();
    let mut bad = cables::Editor::new(p.document(), "guides", Some("guida-1"));
    bad.draft["width_mm"] = json!(2);
    let error = p.edit("assembly.cables", bad.changes(p.document(), false).unwrap(), None).unwrap_err();
    assert_ne!(cables::error_text(&error, &I18n::new("it")), error);
    assert_eq!(p.document(), &before);
    p.undo().unwrap();
    assert!(cables::rows(p.document(), "routes").is_empty());
    p.redo().unwrap();
    assert_eq!(p.document(), &before);
    port.draft["width_mm"] = json!(15);
    assert_eq!(port.changes(p.document(), false), Err("cables.error.portLength"));
    editor.points.clear();
    assert_eq!(editor.changes(p.document(), false), Err("cables.error.needPoints"));
}
#[test]
fn route_point_kind_switch_preserves_free_coordinates_and_guide_channels() {
    let guides = vec![json!({"id":"one","channels":3})];
    let mut point = cables::Point::new(&json!([1.23456789, -8, 15]), &guides);
    point.attached = true;
    point.channel = 3;
    assert_eq!(point.value(), json!({"guide":"one","channel":3}));
    point.attached = false;
    assert_eq!(point.value(), json!([1.23456789, -8.0, 15.0]));
    let mut p = road();
    guide(&mut p);
    let mut route = cables::Editor::new(p.document(), "routes", None);
    route.points.swap(0, 1);
    p.edit("assembly.cables", route.changes(p.document(), false).unwrap(), None).unwrap();
    assert_eq!(p.document()["cables"]["routes"][0]["waypoints"][0], json!([100.0, 0.0, 0.0]));
    let mut bad = cables::Editor::new(p.document(), "routes", Some("percorso-1"));
    bad.points[1] = bad.points[0].clone();
    let error = p.edit("assembly.cables", bad.changes(p.document(), false).unwrap(), None).unwrap_err();
    assert!(error.contains("coincident"));
}
#[test]
fn cable_sweep_requires_explicit_one_based_free_points_and_invalidates_on_edit() {
    let mut p = road();
    route(&mut p);
    let mut study = cable_steering::Study::default();
    study.open(p.document());
    assert_eq!(study.configuration(), Err("cableStudy.selectPoint"));
    study.moving.entry("percorso-1".into()).or_default().insert(2);
    study.bottles = true;
    let configuration = study.configuration().unwrap();
    assert_eq!(configuration["moving_waypoints"]["percorso-1"], json!([2]));
    let report =
        p.query("project.cable_steering", json!({"document":p.document(),"configuration":configuration})).unwrap();
    assert!(report["routes"][0]["poses"].as_array().unwrap().len() > 2);
    for (code, _) in LANGUAGES {
        let lines = cable_steering::report_lines(&report, &I18n::new(code));
        assert!(lines.iter().any(|line| !line.is_empty()));
        assert!(!lines.iter().any(|line| line.starts_with("cableStudy.")));
    }
    study.report = Some(report);
    p.apply(json!({"name":"Changed"}), None).unwrap();
    study.sync(p.document());
    assert!(study.report.is_none() && study.moving.is_empty());
    study.settings["from_deg"] = json!(70);
    assert_eq!(study.configuration(), Err("cableStudy.badRange"));
}
#[test]
fn cargo_default_round_trip_custom_outline_and_area_are_core_edits() {
    let mut p = road();
    p.edit("assembly.rack", json!({"changes":{}}), None).unwrap();
    for kind in ["frame_bag", "rack_load", "pannier_left", "pannier_right"] {
        cargo_save(&mut p, kind);
        let editor = cargo::Editor::new(kind, p.document(), &p.preview()["cargo"]);
        let changes = editor.changes(false).unwrap();
        let result = p.query("assembly.cargo", json!({"document":p.document(),"changes":changes["changes"]})).unwrap();
        assert_eq!(p.document(), &result["document"]);
    }
    let mut bag = cargo::Editor::new("frame_bag", p.document(), &p.preview()["cargo"]);
    assert!(!bag.custom && bag.vertices.len() >= 3);
    bag.custom = true;
    bag.draft["offset_x_mm"] = json!(3.123);
    bag.area = "bad".into();
    p.edit("assembly.cargo", bag.changes(false).unwrap(), None).unwrap();
    assert!(p.document()["cargo"]["frame_bag"]["area_percent"].is_null());
    assert_eq!(cargo::Editor::new("frame_bag", p.document(), &p.preview()["cargo"]).vertices, bag.vertices);
    bag.custom = false;
    bag.area = "42,5".into();
    p.edit("assembly.cargo", bag.changes(false).unwrap(), None).unwrap();
    assert_eq!(p.document()["cargo"]["frame_bag"]["area_percent"], 42.5);
    let before = p.document().clone();
    bag.custom = true;
    bag.vertices = vec![[0.0, 0.0], [100.0, 0.0], [20.0, 20.0], [0.0, 100.0]];
    let error = p.edit("assembly.cargo", bag.changes(false).unwrap(), None).unwrap_err();
    assert_eq!(cargo::error_text(&error, &I18n::new("en")), I18n::new("en").t("cargo.error.convex"));
    assert_eq!(p.document(), &before);
    p.undo().unwrap();
    assert!(p.document()["cargo"]["frame_bag"]["outline_mm"].is_array());
}
#[test]
fn rack_cargo_dependencies_clearances_and_template_exports_are_physical_scale() {
    let mut p = road();
    assert!(p.edit("assembly.cargo", json!({"changes":{"rack_load":{}}}), None).is_err());
    cargo_save(&mut p, "frame_bag");
    let template = p.query("project.frame_bag_template", json!({"document":p.document()})).unwrap();
    let svg = cargo::template_bytes(&template, "svg", false).unwrap();
    assert_eq!(svg, template["svg"].as_str().unwrap().as_bytes());
    let pdf = cargo::template_bytes(&template, "pdf", false).unwrap();
    let a4 = cargo::template_bytes(&template, "pdf", true).unwrap();
    assert!(pdf.starts_with(b"%PDF-") && a4.starts_with(b"%PDF-"));
    assert!(String::from_utf8_lossy(&pdf).contains("/MediaBox"));
    let mut huge = template.clone();
    huge["width_mm"] = json!(2001);
    assert_eq!(cargo::template_bytes(&huge, "pdf", false).unwrap_err(), "cargo.bag.pdfTooLarge");
    for (code, _) in LANGUAGES {
        let lines = cargo::summary(&p.preview()["cargo"], &I18n::new(code));
        assert!(!lines.is_empty());
        assert!(!lines.iter().any(|s| s.starts_with("cargo.")));
    }
    if let Some(dir) = std::env::var_os("BIKECRAFT_EQUIPMENT_PROOF_DIR") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, bytes) in [("sagoma-borsa.svg", svg), ("sagoma-borsa.pdf", pdf), ("sagoma-borsa-a4.pdf", a4)] {
            std::fs::write(dir.join(name), bytes).unwrap();
        }
    }
}
#[test]
fn mass_record_preserves_unknowns_and_requires_provenance_and_complete_bounds() {
    let mut record = mass_record::Record::new(&Value::Null);
    let value = record.value().unwrap();
    assert!(value["mass_g"].is_null());
    assert_eq!(value["source"], "Da rilevare");
    record.data.insert("mass_g".into(), "123,456".into());
    assert_eq!(record.value().unwrap_err(), "source");
    record.data.insert("source".into(), "Measured on scale".into());
    assert_eq!(record.value().unwrap()["mass_g"], 123.456);
    record.choices["center_basis"] = json!("measured");
    assert_eq!(record.value().unwrap_err(), "center_x");
    for id in ["center_x", "center_y", "center_z"] {
        record.data.insert(id.into(), "-1.25".into());
    }
    record.data.insert("center_source".into(), "Balance".into());
    record.data.insert("uncertainty_x".into(), "0".into());
    assert_eq!(record.value().unwrap_err(), "uncertainty_y");
    for id in ["uncertainty_y", "uncertainty_z"] {
        record.data.insert(id.into(), "2".into());
    }
    let value = record.value().unwrap();
    assert_eq!(mass_record::Record::new(&value).value().unwrap(), value);
    record.data.insert("quantity".into(), "1.2".into());
    assert_eq!(record.value().unwrap_err(), "quantity");
    record.data.insert("quantity".into(), "2".into());
    record.data.insert("mass_g".into(), "NaN".into());
    assert_eq!(record.value().unwrap_err(), "mass_g");
}
#[test]
fn calculated_mass_uses_qualified_physical_volume_with_material_evidence() {
    let mut p = road();
    p.edit("assembly.mass_properties", json!({"changes":{}}), None).unwrap();
    let row = masses::rows(&p.preview()["mass_properties"]).into_iter().find(|r| r["id"] == "frame").unwrap();
    let mut editor = masses::Editor::new(Some(row), false);
    editor.record.choices["basis"] = json!("calculated");
    editor.record.data.insert("source".into(), "Physical record".into());
    assert_eq!(editor.record.value().unwrap_err(), "physical");
    editor.record.physical = true;
    for (id, value) in [
        ("volume_mm3", "100000"),
        ("volume_source", "Fluid displacement"),
        ("material_name", "Steel"),
        ("density_g_cm3", "7.85"),
        ("material_source", "Material certificate"),
        ("density_uncertainty_g_cm3", "0.1"),
        ("volume_uncertainty_mm3", "100"),
    ] {
        editor.record.data.insert(id.into(), value.into());
    }
    p.edit("project.geometry", json!({"mass_properties_changes":editor.changes(p.document()).unwrap()}), None).unwrap();
    let report = &p.preview()["mass_properties"];
    let frame = report["inventory"].as_array().unwrap().iter().find(|r| r["id"] == "frame").unwrap();
    assert_eq!(frame["unit_mass_g"], 785.0);
    assert!(frame["mass_interval_g"].is_array());
}
#[test]
fn rider_and_cargo_load_edits_preserve_other_categories_and_support_requires_all_inputs() {
    let mut p = road();
    p.edit("assembly.mass_properties", json!({"changes":{}}), None).unwrap();
    for rider in [true, false] {
        let mut editor = masses::Editor::new(None, rider);
        editor.record.data.insert("label".into(), if rider { "Rider" } else { "Cargo" }.into());
        editor.record.data.insert("source".into(), "Scale".into());
        editor.record.data.insert("mass_g".into(), if rider { "75000" } else { "5000" }.into());
        editor.record.choices["category"] = json!("cargo");
        p.edit("project.geometry", json!({"mass_properties_changes":editor.changes(p.document()).unwrap()}), None)
            .unwrap();
    }
    assert_eq!(p.document()["mass_properties"]["loads"].as_array().unwrap().len(), 2);
    assert_eq!(p.document()["mass_properties"]["loads"][0]["category"], "rider");
    let mut support = masses::Support::new(p.document());
    assert_eq!(support.changes().unwrap_err(), "front_x");
    for id in ["front_x", "front_z", "rear_x", "rear_z", "front_radius", "rear_radius"] {
        support.data.insert(id.into(), "1.25".into());
    }
    assert_eq!(support.changes().unwrap_err(), "source");
    support.data.insert("source".into(), "Tolerance sheet".into());
    p.edit("project.geometry", json!({"mass_properties_changes":support.changes().unwrap()}), None).unwrap();
    assert_eq!(p.preview()["mass_properties"]["ground_support"]["status"], "bounded");
    let roundtrip = masses::Support::new(p.document());
    assert_eq!(roundtrip.changes().unwrap(), support.changes().unwrap());
    support.data.insert("front_x".into(), "501".into());
    assert_eq!(support.changes().unwrap_err(), "front_x");
}
#[test]
fn stale_mass_reconfirmation_and_csv_formula_escaping_keep_evidence_explicit() {
    let mut p = road();
    p.edit(
        "assembly.mass_properties",
        json!({"changes":{"components":{"frame":{"basis":"declared","source":"Supplier","mass_g":2000}}}}),
        None,
    )
    .unwrap();
    p.apply(json!({"reach":400}), None).unwrap();
    let row = masses::rows(&p.preview()["mass_properties"]).into_iter().find(|r| r["id"] == "frame").unwrap();
    assert_eq!(row["status"], "stale");
    p.edit("project.geometry", json!({"mass_properties_changes":{"reconfirm_components":["frame"]}}), None).unwrap();
    assert_eq!(
        masses::rows(&p.preview()["mass_properties"]).into_iter().find(|r| r["id"] == "frame").unwrap()["status"],
        "current"
    );
    let report = json!({"inventory":[],"orphan_components":[],"loads":[{"id":"one","label":" \t=SUM(1,2)","category":"cargo","variant":"−1","quantity":1,"status":"current","unit_mass_g":-5,"record":{"source":"quoted \"source\""}}]});
    let csv = mass_record::csv(&report);
    assert!(csv.ends_with("\r\n"));
    assert!(csv.contains("\"' \t=SUM(1,2)\"") && csv.contains("\"'−1\"") && csv.contains("\"-5\""));
    assert!(!csv.contains("\"'-5\""));
    assert!(csv.contains("\"\"source\\\"\""));
}
#[test]
fn library_storage_preserves_corruption_concurrent_changes_and_original_exports() {
    let engine = Engine::new().unwrap();
    let catalog = engine.run("component.library", json!({})).unwrap();
    let builtins = catalog["presets"].as_array().unwrap();
    let mut personal = builtins[0].clone();
    personal["id"] = json!("my-part");
    let tr = I18n::new("en");
    let dir = std::env::temp_dir().join(format!("bikecraft-equipment-library-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("library.json");
    let _ = std::fs::remove_file(&path);
    let mut storage = library_model::Storage::new(Some(path.clone()));
    assert!(storage.read(&engine, builtins, &tr).unwrap().is_empty());
    assert!(storage.write(&[personal.clone()]));
    let first = std::fs::read(&path).unwrap();
    std::fs::write(&path, b"external version").unwrap();
    assert!(!storage.write(&[]));
    assert_eq!(std::fs::read(&path).unwrap(), b"external version");
    let mut corrupt = library_model::Storage::new(Some(path.clone()));
    assert!(corrupt.read(&engine, builtins, &tr).is_err());
    assert_eq!(corrupt.original.as_deref(), Some(b"external version".as_slice()));
    assert!(!corrupt.write(&[]));
    std::fs::write(&path, first).unwrap();
    let mut valid = library_model::Storage::new(Some(path));
    assert_eq!(valid.read(&engine, builtins, &tr).unwrap(), vec![personal]);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn library_merges_identical_revisions_rejects_conflicts_and_uses_unicode_slugs() {
    let engine = Engine::new().unwrap();
    let cat = engine.run("component.library", json!({})).unwrap();
    let builtins = cat["presets"].as_array().unwrap();
    let tr = I18n::new("it");
    assert!(library_model::merge(builtins, &[], &[builtins[0].clone()], &tr).unwrap().is_empty());
    let mut conflict = builtins[0].clone();
    conflict["name"] = json!("Changed");
    assert!(library_model::merge(builtins, &[], &[conflict], &tr)
        .unwrap_err()
        .contains(builtins[0]["id"].as_str().unwrap()));
    for (name, slug) in [
        ("Élite Ø Ⅱ — ½", "elite-ii-1-2"),
        ("Bòrsa Caffè", "borsa-caffe"),
        ("ＡＢＣ ①", "abc-1"),
        ("日本語", "parte"),
        (" e\u{301} ", "e"),
    ] {
        assert_eq!(library_model::short_code(name), slug);
    }
    assert_eq!(library_model::short_code(&"a".repeat(70)).len(), 64);
}

#[test]
fn extracted_personal_presets_validate_merge_roundtrip_and_apply_without_moving_the_part() {
    let p = assembled();
    let engine = Engine::new().unwrap();
    let catalog = engine.run("component.library", json!({})).unwrap();
    let extracted = p
        .query(
            "component.extract",
            json!({"document":p.document(),"slot":"frame_bag","id":"my-bag","name":"Personal bag","revision":2}),
        )
        .unwrap()["preset"]
        .clone();
    assert_eq!(extracted["family"], "frame_bag");
    assert_eq!(extracted["revision"], 2);
    let next = library_model::merge(
        catalog["presets"].as_array().unwrap(),
        &[],
        std::slice::from_ref(&extracted),
        &I18n::new("en"),
    )
    .unwrap();
    library_model::validate(&engine, &[catalog["presets"].as_array().unwrap().as_slice(), next.as_slice()].concat())
        .unwrap();
    let bytes = serde_json::to_vec(&library_model::collection(&next)).unwrap();
    let decoded: Value = serde_json::from_slice(&bytes).unwrap();
    let result = engine.run("component.validate_library", json!({"library":decoded})).unwrap();
    assert_eq!(result["library"]["presets"][0], extracted);
    let result =
        p.query("component.apply", json!({"document":p.document(),"slot":"frame_bag","preset":extracted})).unwrap();
    assert_eq!(result["document"]["cargo"]["frame_bag"], p.document()["cargo"]["frame_bag"]);
    let review = library::Review { base: p.document().clone(), result, preset: extracted, slot: "frame_bag".into() };
    assert!(library::visible_changes(&review).iter().any(|r| r["path"] == "/component_presets"));
}

#[test]
fn every_new_tool_reuses_the_special_family_gate_and_longtail_keeps_ordinary_tools() {
    let mut p = road();
    for family in ["tandem", "long_john"] {
        for variant in ["diamond", "step-through", "mixte", "branched"] {
            let document = p.query("project.special_frame.apply", json!({"family":family,"variant":variant})).unwrap()
                ["document"]
                .clone();
            p.replace(document, None).unwrap();
            for area in [
                Box::new(cables::Cables::default()) as Box<dyn Area>,
                Box::new(cargo::Cargo::default()),
                Box::new(masses::Masses::default()),
                Box::new(library::Library::default()),
            ] {
                let mut project = road();
                project.replace(p.document().clone(), None).unwrap();
                let mut ui = Ui::new(area, project, "en");
                let before = ui.project.document().clone();
                for id in [
                    "cable-guide",
                    "cable-route",
                    "cable-steering",
                    "cargo:frame_bag",
                    "mass-editor",
                    "mass-support",
                    "component-library",
                ] {
                    ui.with_cx(|area, cx| {
                        area.handle(&Request::Open(id.into()), cx);
                    });
                }
                let output = ui.frame(vec![]);
                assert!(output.shapes.is_empty(), "{family} {variant}");
                assert_eq!(ui.project.document(), &before);
            }
        }
    }
    let document = p.query("project.special_frame.apply", json!({"family":"longtail","variant":"diamond"})).unwrap()
        ["document"]
        .clone();
    p.replace(document, None).unwrap();
    guide(&mut p);
    cargo_save(&mut p, "frame_bag");
    assert!(p.document()["cables"].is_object() && p.document()["cargo"].is_object());
}
#[test]
fn library_dynamic_targets_and_vendor_inclusive_filters_are_read_only() {
    let p = assembled();
    let engine = Engine::new().unwrap();
    let cat = engine.run("component.library", json!({})).unwrap();
    let tr = I18n::new("en");
    let slots = library_model::slots(&cat, "cable_guide", p.document(), &tr);
    assert_eq!(slots[0].0, "");
    assert_eq!(slots[1].0, "cable_guide:guida-1");
    assert!(library_model::slots(&cat, "bottle", p.document(), &tr)
        .iter()
        .any(|(id, _)| id == "accessory_mount:water"));
    assert_eq!(library_model::slots(&cat, "battery", p.document(), &tr).last().unwrap().0, "");
    let mut vendor = vendor::Vendor::default();
    let all = vendor.matches().unwrap().len();
    assert!(all > 0);
    let row = vendor
        .matches()
        .unwrap()
        .into_iter()
        .find(|r| r["dimensions_mm"].as_object().is_some_and(|m| !m.is_empty()))
        .unwrap();
    let (field, value) = row["dimensions_mm"].as_object().unwrap().iter().next().unwrap();
    vendor.dimension = format!("dimensions_mm.{field}");
    vendor.minimum = value.to_string();
    vendor.maximum = value.to_string();
    assert!(vendor.matches().unwrap().contains(&row));
    vendor.minimum = (value.as_f64().unwrap() + 1.0).to_string();
    assert!(vendor.matches().is_err());
    vendor.dimension.clear();
    vendor.search = "missing-vendor-forever".into();
    assert!(vendor.matches().unwrap().is_empty());
    assert!(vendor::safe_url("https://example.com/reference"));
    for url in ["http://x.test", "javascript:alert(1)", "https://a:b@x.test", "https:///x", "https://bad host/"] {
        assert!(!vendor::safe_url(url));
    }
}

#[test]
fn cargo_and_cable_drawing_hit_masks_follow_core_tags_in_side_and_plan_views() {
    let mut p = assembled();
    for view in [crate::project::View::Side, crate::project::View::Top] {
        p.set_view(view).unwrap();
        let hits = picking::hits(p.preview()["svg"].as_str().unwrap());
        for id in [
            "cargo:frame_bag",
            "cargo:rack_load",
            "cargo:pannier_left",
            "cargo:pannier_right",
            "cable-guide:guida-1",
            "cable-route:percorso-1",
        ] {
            assert!(hits.iter().any(|hit| hit.request == id), "{view:?}: {id}");
        }
    }
}
#[test]
fn native_mass_and_support_apply_cancel_remove_use_shared_history() {
    let p = assembled();
    let row = masses::rows(&p.preview()["mass_properties"]).into_iter().find(|r| r["id"] == "frame").unwrap();
    let mut editor = masses::Editor::new(Some(row), false);
    editor.record.data.insert("mass_g".into(), "765.4321".into());
    let mut area = masses::Masses::default();
    area.editor = Some(editor);
    let mut ui = Ui::new(Box::new(area), p, "en");
    let before = ui.project.document().clone();
    ui.click("mass.apply");
    assert_eq!(ui.project.document()["mass_properties"]["components"]["frame"]["mass_g"], 765.4321);
    ui.project.undo().unwrap();
    assert_eq!(ui.project.document(), &before);
    ui.open("mass-support");
    ui.click("massSupport.remove");
    assert!(ui.project.document()["mass_properties"].get("ground_uncertainty").is_none());
    ui.project.undo().unwrap();
    assert_eq!(ui.project.document(), &before);
    ui.open("mass-support");
    ui.click("massSupport.apply");
    assert!(ui.project.document()["mass_properties"]["ground_uncertainty"].is_object());
    ui.open("rider-mass-editor");
    ui.click("common.cancel");
    assert_eq!(ui.project.document()["mass_properties"]["loads"].as_array().unwrap().len(), 2);
}
#[test]
fn pannier_copy_button_copies_only_measurements_and_preserves_the_other_side() {
    let mut p = assembled();
    let mut left = cargo::Editor::new("pannier_left", p.document(), &p.preview()["cargo"]);
    left.draft["length_mm"] = json!(311.123);
    p.edit("assembly.cargo", left.changes(false).unwrap(), None).unwrap();
    let before = p.document()["cargo"]["pannier_left"].clone();
    let mut ui = Ui::new(Box::new(cargo::Cargo::default()), p, "en");
    ui.open("cargo:pannier_right");
    ui.click("cargo.pannier.copy");
    ui.click("cargo.pannier.save");
    assert_eq!(ui.project.document()["cargo"]["pannier_right"], before);
    assert_eq!(ui.project.document()["cargo"]["pannier_left"], before);
}
#[test]
fn mass_report_metadata_and_ground_results_match_studio_contract() {
    let p = assembled();
    let metadata = masses::core_metadata();
    assert_eq!(metadata["engine_version"], "0.1.0");
    assert!(metadata["generator_versions"].get("miters").is_none());
    assert_eq!(metadata["generator_versions"]["cargo"], "rust-0.2.0");
    let report = &p.preview()["mass_properties"];
    assert!(report["ground_loads"]["front_load_interval_N"].is_array());
    for (code, _) in LANGUAGES {
        let tr = I18n::new(code);
        let lines = masses::ground_lines(report, &tr);
        assert_eq!(lines.len(), 7);
        assert!(!lines.iter().any(|s| s.starts_with("mass.")));
        assert!(!masses::group_summary(report, "combined", &tr).contains("mass."));
    }
}

struct Ui {
    context: egui::Context,
    project: Project,
    area: Box<dyn Area>,
    tr: I18n,
    host: Arc<crate::service::HostService>,
}
impl Ui {
    fn new(area: Box<dyn Area>, project: Project, language: &str) -> Self {
        Self {
            context: egui::Context::default(),
            project,
            area,
            tr: I18n::new(language),
            host: Arc::new(crate::service::HostService::new(|| {})),
        }
    }
    fn with_cx<T>(&mut self, action: impl FnOnce(&mut dyn Area, &mut Cx) -> T) -> T {
        let mut notice = None;
        let mut requests = vec![];
        let mut events = vec![];
        let mut cx = Cx {
            project: &mut self.project,
            tr: &self.tr,
            host: &self.host,
            egui: &self.context,
            notice: &mut notice,
            requests: &mut requests,
            events: &mut events,
        };
        action(self.area.as_mut(), &mut cx)
    }
    fn open(&mut self, id: &str) {
        assert!(self.with_cx(|area, cx| area.handle(&Request::Open(id.into()), cx)));
    }
    fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        let context = self.context.clone();
        context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 1100.0))),
                events,
                ..Default::default()
            },
            |_| self.with_cx(|area, cx| area.windows(cx)),
        )
    }
    fn click(&mut self, key: &str) {
        self.frame(vec![]);
        let mut output = self.frame(vec![]);
        let label = self.tr.t(key);
        for _ in 0..10 {
            if output.shapes.iter().any(|s| matches!(&s.shape,egui::epaint::Shape::Text(t)if t.galley.text()==label)) {
                break;
            }
            output = self.frame(vec![
                egui::Event::PointerMoved(egui::pos2(750.0, 600.0)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    phase: egui::TouchPhase::Move,
                    delta: egui::vec2(0.0, -180.0),
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
            for _ in 0..5 {
                output = self.frame(vec![]);
            }
        }
        let position = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::epaint::Shape::Text(s) if s.galley.text() == label => Some(s.pos + s.galley.size() / 2.0),
                _ => None,
            })
            .unwrap_or_else(|| {
                panic!(
                    "Missing painted button {label}: {:?}",
                    output
                        .shapes
                        .iter()
                        .filter_map(|s| match &s.shape {
                            egui::epaint::Shape::Text(s) => Some(s.galley.text()),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                )
            });
        self.frame(vec![
            egui::Event::PointerMoved(position),
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        self.frame(vec![egui::Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }]);
    }
}
#[test]
fn real_native_cable_and_cargo_save_cancel_remove_buttons_use_one_history_step() {
    for (id, save, remove, field) in [
        ("cable-guide", "cables.guide.save", "cables.guide.remove", "cables"),
        ("cable-route", "cables.route.save", "cables.route.remove", "cables"),
        ("cargo:frame_bag", "cargo.bag.save", "cargo.bag.remove", "cargo"),
        ("cargo:rack_load", "cargo.load.save", "cargo.load.remove", "cargo"),
        ("cargo:pannier_left", "cargo.pannier.save", "cargo.pannier.remove", "cargo"),
    ] {
        let area: Box<dyn Area> = if id.starts_with("cable") {
            Box::new(cables::Cables::default())
        } else {
            Box::new(cargo::Cargo::default())
        };
        let mut p = road();
        if id.starts_with("cargo:") && id != "cargo:frame_bag" {
            p.edit("assembly.rack", json!({"changes":{}}), None).unwrap();
        }
        let mut ui = Ui::new(area, p, "en");
        let before = ui.project.document().clone();
        ui.open(id);
        ui.click("common.cancel");
        assert_eq!(ui.project.document(), &before);
        ui.open(id);
        let revision = ui.project.revision();
        ui.click(save);
        assert_eq!(ui.project.revision(), revision + 1, "{id}");
        assert!(ui.project.document()[field].is_object());
        let edit_id = match id {
            "cable-guide" => "cable-guide:guida-1",
            "cable-route" => "cable-route:percorso-1",
            _ => id,
        };
        ui.open(edit_id);
        ui.click(remove);
        ui.project.undo().unwrap();
        assert!(ui.project.document()[field].is_object());
    }
}
#[test]
fn library_review_and_confirmation_use_current_document_one_undo_and_special_gates() {
    let mut ui = Ui::new(Box::new(library::Library::default()), road(), "en");
    ui.open("component-library");
    let before = ui.project.document().clone();
    ui.click("library.review");
    assert_eq!(ui.project.document(), &before);
    ui.click("library.apply");
    assert_ne!(ui.project.document(), &before);
    ui.project.undo().unwrap();
    assert_eq!(ui.project.document(), &before);
    ui.open("component-library");
    ui.click("library.review");
    ui.project.apply(json!({"name":"New revision"}), None).unwrap();
    ui.click("library.apply");
    assert_eq!(ui.project.document()["geometry"]["name"], "New revision");
}
#[test]
fn all_new_windows_render_without_mutation_in_six_languages_and_emit_proof_fixtures() {
    let p = assembled();
    if let Some(dir) = std::env::var_os("BIKECRAFT_EQUIPMENT_PROOF_DIR") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("complete.json"), serde_json::to_vec_pretty(p.document()).unwrap()).unwrap();
        let mut custom = road();
        custom.replace(p.document().clone(), None).unwrap();
        let mut bag = cargo::Editor::new("frame_bag", custom.document(), &custom.preview()["cargo"]);
        bag.custom = true;
        custom.edit("assembly.cargo", bag.changes(false).unwrap(), None).unwrap();
        std::fs::write(dir.join("custom.json"), serde_json::to_vec_pretty(custom.document()).unwrap()).unwrap();
        let row = masses::rows(&p.preview()["mass_properties"]).into_iter().find(|r| r["id"] == "frame").unwrap();
        let mut editor = masses::Editor::new(Some(row), false);
        editor.record.choices["basis"] = json!("calculated");
        editor.record.physical = true;
        for (id, value) in [
            ("material_name", "Steel"),
            ("density_g_cm3", "7.85"),
            ("material_source", "Certificate"),
            ("volume_mm3", "100000"),
            ("volume_source", "Qualified displacement"),
        ] {
            editor.record.data.insert(id.into(), value.into());
        }
        let mut calculated = road();
        calculated.replace(p.document().clone(), None).unwrap();
        calculated
            .edit(
                "project.geometry",
                json!({"mass_properties_changes":editor.changes(calculated.document()).unwrap()}),
                None,
            )
            .unwrap();
        std::fs::write(dir.join("calculated.json"), serde_json::to_vec_pretty(calculated.document()).unwrap()).unwrap();

        std::fs::write(dir.join("bikecraft-distinta.csv"), mass_record::csv(&p.preview()["mass_properties"])).unwrap();
        std::fs::write(dir.join("bikecraft-masse.json"),serde_json::to_vec_pretty(&json!({"schema_version":1,"document":p.document(),"core":masses::core_metadata(),"mass_properties":p.preview()["mass_properties"]})).unwrap()).unwrap();
    }
    for (code, _) in LANGUAGES {
        for id in [
            "cable-guide",
            "cable-route",
            "cable-steering",
            "cargo:frame_bag",
            "cargo:pannier_right",
            "mass-editor",
            "mass-support",
            "rider-mass-editor",
            "component-library",
            "vendor-references",
        ] {
            let document = p.document().clone();
            let mut project = road();
            project.replace(document.clone(), None).unwrap();
            let area: Box<dyn Area> = if id.starts_with("cable") {
                Box::new(cables::Cables::default())
            } else if id.starts_with("cargo") {
                Box::new(cargo::Cargo::default())
            } else if id.starts_with("mass") || id.starts_with("rider") {
                Box::new(masses::Masses::default())
            } else {
                Box::new(library::Library::default())
            };
            let mut ui = Ui::new(area, project, code);
            ui.open(id);
            ui.frame(vec![]);
            let output = ui.frame(vec![]);
            assert!(!output.shapes.is_empty());
            assert_eq!(ui.project.document(), &document, "{code} {id}");
            ui.click(if ["cable-steering", "component-library", "vendor-references"].contains(&id) {
                "common.close"
            } else {
                "common.cancel"
            });
        }
    }
}

fn string_literals(source: &str) -> Vec<String> {
    let bytes = source.as_bytes();
    let mut literals = Vec::new();
    let mut cursor = 0;
    while cursor < bytes.len() {
        if bytes[cursor] == b'r' {
            let mut quote = cursor + 1;
            while bytes.get(quote) == Some(&b'#') {
                quote += 1;
            }
            if bytes.get(quote) == Some(&b'"') {
                let hashes = quote - cursor - 1;
                let start = quote + 1;
                cursor = start;
                while cursor < bytes.len() {
                    if bytes[cursor] == b'"'
                        && bytes.get(cursor + 1..cursor + 1 + hashes).is_some_and(|s| s.iter().all(|b| *b == b'#'))
                    {
                        literals.push(source[start..cursor].to_string());
                        cursor += 1 + hashes;
                        break;
                    }
                    cursor += 1;
                }
                continue;
            }
        }
        if bytes[cursor] != b'"' {
            cursor += 1;
            continue;
        }
        let quote = cursor;
        cursor += 1;
        while cursor < bytes.len() {
            if bytes[cursor] == b'\\' {
                cursor = (cursor + 2).min(bytes.len());
            } else if bytes[cursor] == b'"' {
                literals.push(
                    serde_json::from_str(&source[quote..=cursor])
                        .unwrap_or_else(|_| source[quote + 1..cursor].to_string()),
                );
                cursor += 1;
                break;
            } else {
                cursor += 1;
            }
        }
    }
    literals
}

#[test]
fn all_new_message_keys_match_studio_in_six_languages() {
    let prefixes = [
        "cables.",
        "cableStudy.",
        "cargo.",
        "mass.",
        "massSupport.",
        "rider.mass.",
        "library.",
        "vendor.",
        "common.",
        "inspector.",
        "desktop.equipment.",
    ];
    let partial = [
        "cables.guide",
        "cables.route",
        "cargo.bag",
        "cargo.load",
        "cargo.pannier",
        "library.accessoryBoss",
        "library.basis",
        "library.bottle",
        "library.bottleCage",
        "library.cableGuide",
        "library.cablePort",
        "library.cableStop",
        "library.imported",
        "library.items",
        "library.kind",
    ];
    for source in [
        include_str!("cables.rs"),
        include_str!("cable_steering.rs"),
        include_str!("cargo.rs"),
        include_str!("mass_record.rs"),
        include_str!("masses.rs"),
        include_str!("library.rs"),
        include_str!("library_model.rs"),
        include_str!("library_text.rs"),
        include_str!("vendor.rs"),
    ] {
        for key in string_literals(source).into_iter().filter(|s| {
            prefixes.iter().any(|p| s.starts_with(p))
                && !s.contains(['{', ' ', '\n'])
                && !s.ends_with('.')
                && !partial.contains(&s.as_str())
        }) {
            assert!(I18n::has(&key), "Missing Studio key {key}");
            for (code, _) in LANGUAGES {
                let text = I18n::new(code).t(&key);
                assert!(!text.is_empty() && text != key, "{code}: {key}");
            }
        }
    }
}
