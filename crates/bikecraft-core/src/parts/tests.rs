//! Acceptance of #310: parts format, validation and record-to-project mapping.
use std::collections::BTreeMap;

use serde_json::{json, Value};

use super::*;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures");

fn read(path: &str) -> Value {
    let text = std::fs::read_to_string(format!("{FIXTURES}/{path}")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn part(name: &str) -> Value {
    read(&format!("parts/v1/{name}"))
}

fn catalog() -> Value {
    serde_json::from_str(include_str!("../../../../src/bikecraft/data/catalog.json")).unwrap()
}

fn resources() -> Resources {
    Resources::from_catalog(&catalog()).unwrap()
}

fn run(operation: &str, payload: Value, resources: &Resources) -> Value {
    let response = crate::execute(
        &json!({"contract_version":1,"operation":operation,"payload":payload}),
        resources,
    );
    assert_eq!(response["ok"], true, "{operation}: {}", response["errors"]);
    response["result"].clone()
}

fn codes(report: &Report) -> Vec<&'static str> {
    report.errors.iter().map(|issue| issue.code).collect()
}

/// A user copy of a catalog component, as Copy to My parts makes it.
fn user_copy(row: &Value, catalog: &Value, id: &str) -> Value {
    let wanted: Vec<&str> = row["source_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let sources: Vec<Value> = catalog["sources"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| wanted.contains(&s["id"].as_str().unwrap()))
        .cloned()
        .collect();
    let mut record = row.clone();
    record["id"] = json!(id);
    json!({"format":"bikecraft.part","format_version":1,"type":"component","status":"ready",
        "revision":1,"updated_on":"2026-12-13","licence":"private",
        "derived_from":{"catalog_id":row["id"],"catalog_digest":"sha256:0"},
        "record":record,"sources":sources})
}

fn catalog_snapshot(catalog: &Value, id: &str) -> Value {
    let sources: BTreeMap<&str, &Value> = catalog["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["id"].as_str().unwrap(), s))
        .collect();
    let row = catalog["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == id)
        .unwrap();
    reference_snapshots(row, &sources).remove(0)
}

fn apply_part(
    document: &Value,
    slot: &str,
    part: &Value,
    extra: Value,
    resources: &Resources,
) -> Value {
    let mut payload = json!({"document":document,"slot":slot,"part":part});
    payload
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    run("part.apply", payload, resources)
}

fn sub(a: &Value, b: &Value) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i].as_f64().unwrap() - b[i].as_f64().unwrap())
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

// Acceptance 1: user and catalog forks, direct and axial spans.

#[test]
fn a_user_fork_and_a_catalog_fork_give_identical_geometry() {
    let resources = resources();
    let catalog = catalog();
    // The SEIDO fork takes a 12 mm thru-axle.
    let road = run(
        "project.geometry",
        json!({"document":read("core_contract/v1/assembly_flat.json"),"wheel_changes":{"front":{"axle_diameter_mm":12.}}}),
        &resources,
    )["document"]
        .clone();
    let row = catalog["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "seido-mgv410")
        .unwrap();
    let copy = user_copy(row, &catalog, "my-seido-mgv410-q3k8");
    assert!(
        validate(&copy, Profile::Local).valid,
        "{:?}",
        validate(&copy, Profile::Local).errors
    );

    let from_catalog = run(
        "component.catalog_apply",
        json!({"document":road,"slot":"fork","snapshot":catalog_snapshot(&catalog, "seido-mgv410")}),
        &resources,
    )["document"]
        .clone();
    let from_user = apply_part(&road, "fork", &copy, json!({}), &resources);
    let user_doc = &from_user["document"];
    assert_eq!(
        from_user["pin"],
        format!("user:my-seido-mgv410-q3k8@{}", digest(&copy).unwrap())
    );
    // The same geometry values; the user fork adds only its pin.
    let mut values = user_doc["frame"]["geometry"].clone();
    assert!(values
        .as_object_mut()
        .unwrap()
        .remove("parts_used")
        .is_some());
    assert_eq!(values, from_catalog["frame"]["geometry"]);
    assert_eq!(user_doc["front_end"], from_catalog["front_end"]);
    let solve = |doc: &Value| run("assembly.solve", json!({"document":doc}), &resources);
    assert_eq!(
        solve(user_doc)["geometry"],
        solve(&from_catalog)["geometry"]
    );
    // The binding names the user part and pins its copy, without private data.
    let binding = &user_doc["component_presets"]["fork"];
    assert_eq!(
        binding["parameters"],
        from_catalog["component_presets"]["fork"]["parameters"]
    );
    assert_eq!(binding["id"], "user:my-seido-mgv410-q3k8");
    assert_eq!(
        binding["part"],
        json!({"origin":"user","revision":1,"digest":digest(&copy)})
    );
    let key = from_user["pin"].as_str().unwrap();
    assert_eq!(
        parts_used(user_doc).unwrap().keys().collect::<Vec<_>>(),
        [key]
    );
}

#[test]
fn a_direct_395_mm_span_with_45_mm_offset_projects_to_392_43_mm() {
    let resources = resources();
    let fork = part("fork-measured.bcpart.json");
    let applied = apply_part(
        &read("core_contract/v1/road.json"),
        "fork",
        &fork,
        json!({}),
        &resources,
    );
    let solved = run(
        "assembly.solve",
        json!({"document":applied["document"]}),
        &resources,
    )["geometry"]
        .clone();
    let points = &solved["points"];
    let span = sub(&points["fork_crown"], &points["front_axle"]);
    let axis: [f64; 3] = serde_json::from_value(solved["steering_axis"].clone()).unwrap();
    let axial = dot(span, axis);
    assert!((dot(span, span).sqrt() - 395.).abs() < 1e-9);
    assert!((axial - 392.43).abs() < 0.005, "{axial}");
    assert!((axial - fork_axial_from_direct(395., 45.)).abs() < 1e-9);
    assert!(((dot(span, span) - axial * axial).sqrt() - 45.).abs() < 1e-9);
    // Private notes stay in the library.
    let key = applied["pin"].as_str().unwrap();
    let pinned = &parts_used(&applied["document"]).unwrap()[key];
    assert!(pinned["part"].get("private_notes").is_none());
    assert_eq!(fork["private_notes"], "Bought used; on the green tourer");
}

#[test]
fn an_axial_reading_requires_an_explicit_conversion() {
    let resources = resources();
    let axial = part("negative/axial-span.bcpart.json");
    let report = validate(&axial, Profile::Local);
    let issue = report
        .errors
        .iter()
        .find(|i| i.code == "axial_span")
        .unwrap();
    assert_eq!(issue.path, "/record/dimensions_mm/axle_to_crown");
    assert!(issue.fix.contains("397.56 mm"), "{}", issue.fix);
    // A draft keeps it as a warning; applying refuses it.
    assert!(validate(&axial, Profile::Draft).valid);
    let road = read("core_contract/v1/road.json");
    let refused = crate::execute(
        &json!({"contract_version":1,"operation":"part.apply","payload":{"document":road,"slot":"fork","part":axial}}),
        &resources,
    );
    assert_eq!(refused["ok"], false);
    assert!(refused["errors"][0]["message"]
        .as_str()
        .unwrap()
        .contains("axial_span"));

    let converted = convert_axial_span(&axial).unwrap();
    let record = &converted["record"];
    assert!((record["dimensions_mm"]["axle_to_crown"].as_f64().unwrap() - 397.555).abs() < 0.001);
    assert_eq!(
        record["derived"]["dimensions_mm.axle_to_crown"]["inputs"],
        json!({"axial_mm":395.0,"offset_mm":45.0})
    );
    assert_eq!(
        record["printed"]["dimensions_mm.axle_to_crown"],
        "395 axial"
    );
    assert!(record.get("datums").is_none());
    assert!(
        validate(&converted, Profile::Local).valid,
        "{:?}",
        validate(&converted, Profile::Local).errors
    );
    let applied = apply_part(&road, "fork", &converted, json!({}), &resources);
    let solved = run(
        "assembly.solve",
        json!({"document":applied["document"]}),
        &resources,
    )["geometry"]
        .clone();
    let span = sub(
        &solved["points"]["fork_crown"],
        &solved["points"]["front_axle"],
    );
    let axis: [f64; 3] = serde_json::from_value(solved["steering_axis"].clone()).unwrap();
    assert!((dot(span, axis) - 395.).abs() < 1e-9);
    // A derivation that does not reproduce its value is refused.
    let mut tampered = converted.clone();
    tampered["record"]["dimensions_mm"]["axle_to_crown"] = json!(400.);
    assert!(codes(&validate(&tampered, Profile::Local)).contains(&"derived_mismatch"));
}

// Acceptance 2: stock orientation, physical rules and evidence.

#[test]
fn reversing_asymmetric_stock_preserves_end_citations() {
    let resources = resources();
    let tube = part("tube-measured-asymmetric.bcpart.json");
    let road = read("core_contract/v1/road.json");
    let wall_at_start = |reverse: bool| {
        let applied = apply_part(
            &road,
            "down_tube",
            &tube,
            json!({"reverse":reverse,"trim_start":0.}),
            &resources,
        );
        let solved = run(
            "frame.solve",
            json!({"document":applied["document"]}),
            &resources,
        );
        let key = applied["pin"].as_str().unwrap().to_owned();
        let pinned = parts_used(&applied["document"]).unwrap()[&key]["part"].clone();
        (
            solved["tubes"]["down_tube"]["profile"][0][1]
                .as_f64()
                .unwrap(),
            pinned,
        )
    };
    let (forward, pinned_forward) = wall_at_start(false);
    let (reversed, pinned_reversed) = wall_at_start(true);
    assert_eq!((forward, reversed), (0.9, 0.8));
    // The evidence stays with the physical ends whichever way the stock is mounted.
    assert_eq!(pinned_forward, pinned_reversed);
    assert_eq!(
        pinned_reversed["record"]["field_sources"],
        tube["record"]["field_sources"]
    );
    let ends = tube_ends(&tube, true);
    assert_eq!(
        ends["start"],
        json!({"end":"B","wall_mm":0.8,"sources":["m-end-b"]})
    );
    assert_eq!(
        ends["end"],
        json!({"end":"A","wall_mm":0.9,"sources":["m-end-a"]})
    );
    assert_eq!(
        tube_ends(&tube, false)["start"]["sources"],
        json!(["m-end-a"])
    );
    assert_eq!(ends["end_a"], "Printed end, label DT-318-AS");
}

#[test]
fn impossible_walls_zone_sums_and_assumed_internal_walls_are_rejected() {
    let walls = validate(&part("negative/wall-too-thick.bcpart.json"), Profile::Local);
    assert!(codes(&walls).contains(&"wall_too_thick"));
    let zones = validate(&part("negative/zones-sum.bcpart.json"), Profile::Local);
    let issue = zones.errors.iter().find(|i| i.code == "zones_sum").unwrap();
    assert_eq!(
        issue.message,
        "Zone lengths add up to 698 mm but the tube is 700 mm long."
    );
    assert_eq!(issue.fix, "Change one zone or the length.");
    // End readings alone cannot support a shared centre wall...
    let ends_only = part("negative/assumed-internal-wall.bcpart.json");
    assert!(validate(&ends_only, Profile::Local).valid);
    let shared = validate(&ends_only, Profile::Contribution);
    assert!(codes(&shared).contains(&"assumed_internal_wall"));
    // ...nor can a design value, which is fine locally with a visible warning.
    let guessed = part("negative/design-centre-wall.bcpart.json");
    let local = validate(&guessed, Profile::Local);
    assert!(local.valid);
    assert!(local
        .warnings
        .iter()
        .any(|i| i.code == "wall_profile_unverified"));
    let shared = codes(&validate(&guessed, Profile::Contribution));
    assert!(shared.contains(&"design_source") && shared.contains(&"assumed_internal_wall"));
    // Unknown walls stay unknown in a draft and block readiness.
    let unknown = part("negative/unknown-wall.bcpart.json");
    assert!(validate(&unknown, Profile::Draft).valid);
    assert!(codes(&validate(&unknown, Profile::Local)).contains(&"unknown_wall"));
}

#[test]
fn traceable_caliper_values_are_accepted_for_sharing() {
    let tube = part("tube-measured-asymmetric.bcpart.json");
    let report = validate(&tube, Profile::Contribution);
    assert!(report.valid, "{:?}", report.errors);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    // A file hash is a digit run, not a phone number; contact details in a name are.
    let mut hashed = tube.clone();
    hashed["sources"][0]["sha256"] = json!("1234567890".repeat(6) + "abcd");
    let report = validate(&hashed, Profile::Contribution);
    assert!(report.valid, "{:?}", report.errors);
    let mut contact = tube.clone();
    contact["record"]["end_a"] = json!("Label end, ask someone@example.com");
    let report = validate(&contact, Profile::Contribution);
    assert!(report
        .errors
        .iter()
        .any(|i| i.code == "personal_data" && i.path == "/record/end_a"));
    // A thickness survey of the centre zone, cited under its own index, is evidence.
    let mut surveyed = tube.clone();
    surveyed["sources"].as_array_mut().unwrap().push(json!({"id":"m-survey","kind":"measurement",
        "title":"Ultrasonic wall survey","reviewed_on":"2026-12-13","official":false,
        "measurement":{"instrument":"Ultrasonic thickness gauge","resolution_mm":0.01,"uncertainty_mm":0.03,
        "method":"Wall every 20 mm along the top line"}}));
    for field in ["thickness.1", "lengths.1", "lengths.2", "lengths.3"] {
        surveyed["record"]["field_sources"][field] = json!(["m-survey"]);
    }
    surveyed["sources"]
        .as_array_mut()
        .unwrap()
        .retain(|s| s["id"] != "acme-dt-sheet");
    let record = surveyed["record"].as_object_mut().unwrap();
    record.insert("source_id".into(), json!("m-survey"));
    record.remove("source_page");
    record["field_sources"]["thickness"] = json!(["m-survey"]);
    record["field_sources"]["lengths"] = json!(["m-survey"]);
    let report = validate(&surveyed, Profile::Contribution);
    assert!(report.valid, "{:?}", report.errors);
    // The measured fork lacks the sharing declaration and licence, but its readings are fine.
    let fork = validate(&part("fork-measured.bcpart.json"), Profile::Contribution);
    let codes = codes(&fork);
    assert!(
        codes.iter().all(|c| matches!(
            *c,
            "licence" | "declaration_missing" | "private_data" | "official_unset"
        )),
        "{codes:?}"
    );
}

// Acceptance 3: shared stock reopens without the library and stays pinned.

fn workshop(doc: &Value, resources: &Resources) -> Value {
    let mut members =
        run("frame.workshop", json!({"document":doc}), resources)["cutlist"]["members"].clone();
    for member in members.as_array_mut().unwrap() {
        // The stock's name and source differ from a catalog twin by design.
        if let Some(stock) = member["stock"].as_object_mut() {
            stock.remove("code");
            stock.remove("source");
        }
    }
    members
}

#[test]
fn two_slots_sharing_stock_reopen_without_the_library() {
    let resources = resources();
    let tube = part("tube-datasheet.bcpart.json");
    let assembly = read("core_contract/v1/assembly_flat.json");
    let top = apply_part(&assembly, "top_tube", &tube, json!({}), &resources);
    let both = apply_part(&top["document"], "down_tube", &tube, json!({}), &resources);
    assert_eq!(top["pin"], both["pin"]);
    let doc = &both["document"];
    assert_eq!(
        parts_used(doc).unwrap().len(),
        1,
        "identical revisions share one copy"
    );
    let key = both["pin"].as_str().unwrap();
    for slot in ["top_tube", "down_tube"] {
        assert_eq!(doc["frame"]["geometry"][slot]["code"], key);
    }
    // Save, reopen and normalize with the curated catalog only.
    let saved = crate::json::pretty(doc);
    let reopened = run(
        "document.normalize",
        json!({"document":serde_json::from_str::<Value>(&saved).unwrap()}),
        &resources,
    )["document"]
        .clone();
    assert_eq!(&reopened, doc);
    let outputs = |doc: &Value| {
        json!({
            "workshop": workshop(doc, &resources),
            "miter": run("frame.miter", json!({"document":doc,"joint":"top_head"}), &resources)["cut_profile"],
            "mass": run("assembly.solve", json!({"document":doc}), &resources)["mass_properties"],
            "tubes": run("assembly.solve", json!({"document":doc}), &resources)["geometry"]["tubes"],
        })
    };
    let before = outputs(doc);
    assert_eq!(outputs(&reopened), before);
    assert_eq!(
        before["tubes"]["top_tube"]["stock"]["code"],
        "user:acme-tt-286-08-05-08-x7p4"
    );
    // Hosts that call the core directly (Studio drawing, PDF sheets) read the
    // pinned stock from the geometry, with no extra step.
    let direct = crate::assembly::solve(doc, &resources).unwrap();
    assert_eq!(direct["geometry"]["tubes"], before["tubes"]);
    // A catalog tube with the same values gives the same cut list, miters and mass.
    let mut twin_catalog = catalog();
    let mut twin = serde_json::from_value::<Value>(
        json!({"code":"TWIN700","source_id":"columbus-2021","source_page":1}),
    )
    .unwrap();
    for key in [
        "family",
        "od",
        "length",
        "thickness",
        "lengths",
        "transition_model",
    ] {
        twin[key] = tube["record"][key].clone();
    }
    twin_catalog["tubes"].as_array_mut().unwrap().push(twin);
    twin_catalog
        .as_object_mut()
        .unwrap()
        .remove("tube_counts_by_source");
    let twin_resources = Resources::from_catalog(&twin_catalog).unwrap();
    let mut twin_doc = assembly.clone();
    for slot in ["top_tube", "down_tube"] {
        twin_doc["frame"]["geometry"][slot] = json!({"code":"TWIN700","trim_start":both["document"]["frame"]["geometry"][slot]["trim_start"],"reverse":false});
    }
    let twin_outputs = |doc: &Value| {
        json!({
            "workshop": workshop(doc, &twin_resources),
            "miter": run("frame.miter", json!({"document":doc,"joint":"top_head"}), &twin_resources)["cut_profile"],
            "mass": run("assembly.solve", json!({"document":doc}), &twin_resources)["mass_properties"],
        })
    };
    let twin = twin_outputs(&twin_doc);
    assert_eq!(twin["workshop"], before["workshop"]);
    assert_eq!(twin["miter"], before["miter"]);
    assert_eq!(twin["mass"], before["mass"]);
}

#[test]
fn updating_one_slot_leaves_the_other_pinned() {
    let resources = resources();
    let rev1 = part("tube-datasheet.bcpart.json");
    let mut rev2 = rev1.clone();
    rev2["revision"] = json!(2);
    rev2["record"]["thickness"] = json!([0.9, 0.6, 0.9]);
    let assembly = read("core_contract/v1/assembly_flat.json");
    let mut doc = assembly.clone();
    for slot in ["top_tube", "down_tube"] {
        doc = apply_part(&doc, slot, &rev1, json!({}), &resources)["document"].clone();
    }
    let updated = apply_part(&doc, "top_tube", &rev2, json!({}), &resources);
    let doc = &updated["document"];
    let used = parts_used(doc).unwrap();
    assert_eq!(used.len(), 2, "two slots pin two revisions");
    let solved = run("assembly.solve", json!({"document":doc}), &resources)["geometry"].clone();
    assert_eq!(
        solved["tubes"]["top_tube"]["stock"]["thickness"],
        json!([0.9, 0.6, 0.9])
    );
    assert_eq!(
        solved["tubes"]["down_tube"]["stock"]["thickness"],
        json!([0.8, 0.5, 0.8])
    );
    assert_eq!(
        used[updated["pin"].as_str().unwrap()]["part"]["revision"],
        2
    );
    // Updating the second slot drops the copy nothing uses.
    let both = apply_part(doc, "down_tube", &rev2, json!({}), &resources);
    assert_eq!(parts_used(&both["document"]).unwrap().len(), 1);
    // Back on catalog stock, the project carries no parts at all.
    let mut back = both["document"].clone();
    for slot in ["top_tube", "down_tube"] {
        back = run(
            "project.geometry",
            json!({"document":back,"changes":{(slot):assembly["frame"]["geometry"][slot]}}),
            &resources,
        )["document"]
            .clone();
    }
    prune(&mut back);
    assert!(parts_used(&back).is_none());
    for slot in ["top_tube", "down_tube"] {
        assert_eq!(
            back["frame"]["geometry"][slot],
            assembly["frame"]["geometry"][slot]
        );
    }
}

#[test]
fn a_changed_pinned_copy_is_refused_on_reopen() {
    let resources = resources();
    let tube = part("tube-datasheet.bcpart.json");
    let applied = apply_part(
        &read("core_contract/v1/road.json"),
        "top_tube",
        &tube,
        json!({}),
        &resources,
    );
    let key = applied["pin"].as_str().unwrap();
    let mut doc = applied["document"].clone();
    doc["geometry"]["parts_used"][key]["part"]["record"]["od"] = json!(31.8);
    let response = crate::execute(
        &json!({"contract_version":1,"operation":"document.normalize","payload":{"document":doc}}),
        &resources,
    );
    assert_eq!(response["ok"], false);
    assert_eq!(
        response["errors"][0]["message"],
        "The pinned part no longer matches its digest"
    );
    // A pin whose copy is missing names the problem instead of an unknown code.
    let mut missing = applied["document"].clone();
    missing["geometry"]
        .as_object_mut()
        .unwrap()
        .remove("parts_used");
    let response = crate::execute(
        &json!({"contract_version":1,"operation":"frame.solve","payload":{"document":missing}}),
        &resources,
    );
    assert!(response["errors"][0]["message"]
        .as_str()
        .unwrap()
        .contains("is not in this project's parts_used"));
}

// Acceptance 4: old projects, the catalog and negative fixtures.

#[test]
fn old_projects_and_the_catalog_are_unchanged() {
    let resources = resources();
    crate::catalog::validate(&catalog()).unwrap();
    for name in [
        "road.json",
        "assembly_flat.json",
        "gravel.json",
        "legacy_road.json",
    ] {
        let doc = read(&format!("core_contract/v1/{name}"));
        let normalized =
            run("document.normalize", json!({"document":doc}), &resources)["document"].clone();
        assert!(parts_used(&normalized).is_none());
    }
    let mut colon = catalog();
    colon["components"][0]["id"] = json!("user:shadow");
    assert_eq!(
        crate::catalog::validate(&colon).unwrap_err(),
        "Catalog IDs cannot contain ':': user:shadow"
    );
    // Every catalog fork maps as before the move out of Studio.
    let catalog = catalog();
    let sources: BTreeMap<&str, &Value> = catalog["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["id"].as_str().unwrap(), s))
        .collect();
    let mut families = BTreeMap::new();
    for row in catalog["components"].as_array().unwrap() {
        for snapshot in reference_snapshots(row, &sources) {
            *families
                .entry(snapshot["family"].as_str().unwrap().to_owned())
                .or_insert(0) += 1;
        }
    }
    for family in [
        "fork",
        "headset",
        "stem",
        "handlebar",
        "seatpost",
        "rotor",
        "hub",
        "caliper",
        "crankset",
        "cassette",
    ] {
        assert!(
            families.get(family).is_some_and(|n| *n > 0),
            "{family}: {families:?}"
        );
    }
    assert_eq!(families["fork"], 5);
}

#[test]
fn negative_fixtures_fail_with_their_codes() {
    let manifest = part("negative/manifest.json");
    let cases = manifest["cases"].as_array().unwrap();
    assert!(cases.len() >= 10);
    for case in cases {
        let file = case["file"].as_str().unwrap();
        let profile = Profile::parse(case["profile"].as_str().unwrap()).unwrap();
        let report = validate(&part(&format!("negative/{file}")), profile);
        assert!(!report.valid, "{file} passed");
        assert!(
            report
                .errors
                .iter()
                .any(|i| i.code == case["code"] && i.path == case["path"]),
            "{file}: {:?}",
            report.errors
        );
    }
}

#[test]
fn valid_fixtures_pass_their_profiles_and_the_json_schemas() {
    for (name, profile) in [
        ("fork-measured.bcpart.json", Profile::Local),
        ("tube-datasheet.bcpart.json", Profile::Local),
        (
            "tube-measured-asymmetric.bcpart.json",
            Profile::Contribution,
        ),
    ] {
        let report = validate(&part(name), profile);
        assert!(report.valid, "{name}: {:?}", report.errors);
    }
    let bundle = part("bundle-share.bcparts.json");
    assert_eq!(validate_bundle(&bundle, Profile::Local)["valid"], true);
    let part_schema = json_schema("part").unwrap();
    let validator = jsonschema::validator_for(&part_schema).unwrap();
    let registry = jsonschema::Registry::new()
        .add(
            "https://bikecraft.app/schemas/bikecraft.part/v1.json",
            part_schema.clone(),
        )
        .unwrap()
        .prepare()
        .unwrap();
    let bundle_validator = jsonschema::options()
        .with_registry(&registry)
        .build(&json_schema("parts-bundle").unwrap())
        .unwrap();
    for name in [
        "fork-measured.bcpart.json",
        "tube-datasheet.bcpart.json",
        "tube-measured-asymmetric.bcpart.json",
    ] {
        let errors: Vec<String> = validator
            .iter_errors(&part(name))
            .map(|e| e.to_string())
            .collect();
        assert!(errors.is_empty(), "{name}: {errors:?}");
    }
    assert!(bundle_validator.is_valid(&bundle));
    // Structural negatives fail the schema too.
    for name in [
        "newer-format",
        "unknown-field",
        "source-folder-path",
        "reserved-separator",
    ] {
        let file = part(&format!("negative/{name}.bcpart.json"));
        let schema_ok = validator.is_valid(&file);
        // A reserved separator is a profile rule, not a structural one.
        assert_eq!(schema_ok, name == "reserved-separator", "{name}");
    }
}

#[test]
fn bundles_check_purpose_size_and_conflicting_ids() {
    let tube = part("tube-measured-asymmetric.bcpart.json");
    let mut changed = tube.clone();
    changed["record"]["od"] = json!(31.7);
    let bundle = json!({"format":"bikecraft.parts-bundle","format_version":1,"purpose":"contribution",
        "parts":[tube, changed]});
    let report = validate_bundle(&bundle, Profile::Local);
    assert_eq!(report["profile"], "contribution");
    assert_eq!(report["valid"], false);
    assert_eq!(report["errors"][0]["code"], "duplicate_id");
    let many = json!({"format":"bikecraft.parts-bundle","format_version":1,"purpose":"contribution",
        "parts":vec![tube.clone(); 21]});
    assert!(validate_bundle(&many, Profile::Local)["errors"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["code"] == "too_many_parts"));
    let newer = json!({"format":"bikecraft.parts-bundle","format_version":2,"parts":[]});
    assert_eq!(
        validate_bundle(&newer, Profile::Local)["errors"][0]["code"],
        "newer_format"
    );
}

#[test]
fn the_digest_covers_record_and_sources_only() {
    let fork = part("fork-measured.bcpart.json");
    let digest_of = |v: &Value| digest(v).unwrap();
    let base = digest_of(&fork);
    assert!(base.starts_with("sha256:") && base.len() == 71);
    let mut same = fork.clone();
    same["revision"] = json!(9);
    same["private_notes"] = json!("other");
    same["record"]["dimensions_mm"]["axle_to_crown"] = json!(395);
    assert_eq!(digest_of(&same), base);
    let reordered: Value = serde_json::from_str(&crate::json::canonical(&fork)).unwrap();
    assert_eq!(digest_of(&reordered), base);
    let mut changed = fork.clone();
    changed["sources"][0]["measurement"]["uncertainty_mm"] = json!(0.5);
    assert_ne!(digest_of(&changed), base);
}

#[test]
fn drafts_list_every_gap_without_blocking() {
    let draft = json!({"format":"bikecraft.part","format_version":1,"type":"component","status":"draft",
        "revision":1,"record":{"id":"own-fork-a1b2","kind":"fork","dimensions_mm":{"axle_to_crown":395,"offset":null}},
        "sources":[],"draft_input":{"dimensions_mm.offset":"4 5"}});
    let report = validate(&draft, Profile::Draft);
    assert!(report.valid, "{:?}", report.errors);
    let gaps: Vec<_> = report
        .warnings
        .iter()
        .map(|w| (w.code, w.path.as_str()))
        .collect();
    for expected in [
        ("missing_field", "/record/brand"),
        ("missing_field", "/record/dimensions_mm/offset"),
        ("missing_field", "/record/dimensions_mm/steerer_upper"),
        ("missing_citation", "/record/dimensions_mm/axle_to_crown"),
    ] {
        assert!(gaps.contains(&expected), "{expected:?} in {gaps:?}");
    }
    let local = validate(&draft, Profile::Local);
    assert!(!local.valid && codes(&local).contains(&"not_ready"));
    // Wrong JSON types are errors even in a draft.
    let mut typed = draft.clone();
    typed["record"]["dimensions_mm"]["offset"] = json!("45");
    assert_eq!(codes(&validate(&typed, Profile::Draft)), ["invalid_type"]);
}

#[test]
fn kinds_table_and_operations_are_shared() {
    let resources = resources();
    let all = run("part.kinds", json!({}), &resources);
    let fork = run("part.kinds", json!({"kind":"fork"}), &resources)["kinds"][0].clone();
    assert_eq!(fork["authoring"], true);
    assert_eq!(fork["slots"], json!(["fork"]));
    let required: Vec<&str> = fork["fields"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["required"] == true)
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        required,
        [
            "brand",
            "name",
            "dimensions_mm.axle_to_crown",
            "dimensions_mm.offset",
            "dimensions_mm.steerer_upper"
        ]
    );
    let authorable: Vec<&str> = all["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|k| k["authoring"] == true)
        .map(|k| k["kind"].as_str().unwrap())
        .collect();
    assert_eq!(authorable, ["tube", "fork"]);
    let slots: Vec<&str> = all["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|k| k["slots"].as_array().unwrap())
        .map(|s| s.as_str().unwrap())
        .collect();
    for slot in [
        "fork",
        "headset",
        "stem",
        "handlebar",
        "seatpost",
        "hub_front",
        "hub_rear",
        "rotor_front",
        "rotor_rear",
        "caliper_front",
        "caliper_rear",
        "crankset",
        "cassette",
    ] {
        assert!(slots.contains(&slot), "{slot}");
    }
    let report = run(
        "part.validate",
        json!({"part":part("negative/zones-sum.bcpart.json")}),
        &resources,
    );
    assert_eq!(report["profile"], "local");
    assert_eq!(report["errors"][0]["code"], "zones_sum");
    let bundle = run(
        "part.validate",
        json!({"bundle":part("bundle-share.bcparts.json"),"profile":"draft"}),
        &resources,
    );
    assert_eq!(bundle["valid"], true);
    let wrong_slot = crate::execute(
        &json!({"contract_version":1,"operation":"part.apply","payload":{"document":read("core_contract/v1/road.json"),"slot":"fork","part":part("tube-datasheet.bcpart.json")}}),
        &resources,
    );
    assert_eq!(
        wrong_slot["errors"][0]["message"],
        "A tube part fits top_tube or down_tube"
    );
}

#[test]
fn lengths_read_as_typed_or_printed() {
    for (text, mm) in [
        ("28.6", 28.6),
        ("28,6 mm", 28.6),
        ("1 1/8 in", 28.575),
        ("1-1/8\"", 28.575),
        ("1.125\"", 28.575),
        ("1in", 25.4),
        ("3/4 in", 19.05),
    ] {
        assert!((parse_length(text).unwrap() - mm).abs() < 1e-9, "{text}");
    }
    assert!(parse_length("1,234.5")
        .unwrap_err()
        .contains("mixes separators"));
    assert!(parse_length("1 1/0 in")
        .unwrap_err()
        .contains("divides by zero"));
    assert!(parse_length("395 axial").is_err());
}
