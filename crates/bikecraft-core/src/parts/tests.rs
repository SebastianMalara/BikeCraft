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
    // The printed text is the axial reading: checked against it, so a real
    // slip still shows and a correct conversion does not (review #28).
    for (printed, differs) in [("395 mm", false), ("396 mm", true)] {
        let mut typed = converted.clone();
        typed["record"]["printed"]["dimensions_mm.axle_to_crown"] = json!(printed);
        let report = validate(&typed, Profile::Local);
        let flagged = report.warnings.iter().any(|w| w.code == "printed_differs");
        assert_eq!(flagged, differs, "{printed}: {:?}", report.warnings);
    }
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
        "method":"Wall every 20 mm along the top line",
        "covers":["thickness.1","lengths.1","lengths.2","lengths.3"]}}));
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
    // The stock code is the full pin, so cut lists never merge revisions.
    assert_eq!(before["tubes"]["top_tube"]["stock"]["code"], key);
    assert_eq!(label(key), "user:acme-tt-286-08-05-08-x7p4");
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

// Review of #310: one test per reproduced finding.

/// A plain 2000 mm tube of `od`, as two revisions of one user part.
fn plain_tube(od: f64, revision: u64) -> Value {
    let mut tube = part("tube-datasheet.bcpart.json");
    tube["revision"] = json!(revision);
    let record = &mut tube["record"];
    record["od"] = json!(od);
    record["length"] = json!(2000);
    record["thickness"] = json!([0.9, 0.9, 0.9]);
    record["lengths"] = json!([0, 0, 2000, 0, 0]);
    tube
}

#[test]
fn two_revisions_of_one_id_are_cut_from_separate_bars() {
    let resources = resources();
    let assembly = read("core_contract/v1/assembly_flat.json");
    let top = apply_part(
        &assembly,
        "top_tube",
        &plain_tube(28.6, 1),
        json!({}),
        &resources,
    );
    let both = apply_part(
        &top["document"],
        "down_tube",
        &plain_tube(31.8, 2),
        json!({}),
        &resources,
    );
    let report = run(
        "frame.workshop",
        json!({"document":both["document"],"stock":{"kerf_mm":3,"pieces":[]}}),
        &resources,
    );
    let code = |id: &str| {
        report["cutlist"]["members"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == id)
            .unwrap()["stock"]["code"]
            .clone()
    };
    assert_eq!(code("top_tube"), top["pin"]);
    assert_eq!(code("down_tube"), both["pin"]);
    // Each bar holds one diameter: the two tubes never share stock.
    #[cfg(feature = "stock-plan")]
    {
        let bars = report["stock_plan"]["pieces"].as_array().unwrap();
        for bar in bars {
            let members: Vec<&str> = bar["cuts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c["member"].as_str().unwrap())
                .collect();
            assert!(
                !(members.contains(&"top_tube") && members.contains(&"down_tube")),
                "{bar}"
            );
        }
        let specs: Vec<&Value> = bars.iter().map(|b| &b["spec"]).collect();
        assert!(specs.contains(&&top["pin"]) && specs.contains(&&both["pin"]));
    }
}

#[test]
fn a_pinned_titanium_tube_keeps_its_joining_checks() {
    let resources = resources();
    let mut tube = part("tube-datasheet.bcpart.json");
    tube["record"]["material"] = json!("Titanium 3Al-2.5V");
    let road = read("core_contract/v1/road.json");
    let doc = apply_part(&road, "top_tube", &tube, json!({}), &resources)["document"].clone();
    let spec = crate::models::frame_spec(&doc["geometry"]).unwrap();
    assert_eq!(
        crate::joining::material(&spec, "top_tube", &resources),
        Some("titanium")
    );
    let brazed = json!({"default": {"method": "fillet_brazed"}});
    let err = crate::joining::apply(&doc, Some(&brazed), &resources).unwrap_err();
    assert!(
        err.message.contains("fillet_brazed cannot join titanium"),
        "{}",
        err.message
    );
    // A material the table does not know is reported, never assumed to be steel,
    // and does not block the edit.
    tube["record"]["material"] = json!("Mystery alloy");
    let doc = apply_part(&road, "top_tube", &tube, json!({}), &resources)["document"].clone();
    let report = crate::joining::apply(&doc, Some(&brazed), &resources).unwrap();
    let codes: Vec<&str> = report["joining"]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"unknown_material"), "{codes:?}");
    assert!(!codes.contains(&"incompatible_material"), "{codes:?}");
}

#[test]
fn apply_refuses_slots_where_the_tube_would_not_change() {
    let resources = resources();
    let tube = part("tube-datasheet.bcpart.json");
    let refused = |document: &Value| {
        let response = crate::execute(
            &json!({"contract_version":1,"operation":"part.apply",
                "payload":{"document":document,"slot":"top_tube","part":tube}}),
            &resources,
        );
        assert_eq!(response["ok"], false, "{response}");
        response["errors"][0]["message"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    // A custom profile wins over the stock when solving.
    let road = read("core_contract/v1/road.json");
    let station =
        |s: f64| json!({"s_mm":s,"kind":"round","width_mm":31.8,"height_mm":31.8,"wall_mm":0.9});
    let profile = json!({"source":"Drawn by hand","stock_length_mm":1000,"stations":[station(0.), station(1000.)]});
    let custom = run(
        "project.geometry",
        json!({"document":road,"changes":{"tube_overrides":{"top_tube":profile}}}),
        &resources,
    )["document"]
        .clone();
    assert!(refused(&custom).contains("custom profile"));
    // An omitted member is not solved at all.
    let long_john = crate::special_frames::apply(
        &json!({"family":"long_john","variant":"branched"}),
        &resources,
    )
    .unwrap();
    assert!(refused(&long_john["document"]).contains("no top_tube"));
}

#[test]
fn reversing_a_zero_transition_keeps_the_physical_wall() {
    let tube = crate::models::Tube {
        code: "STEP".into(),
        family: "Step".into(),
        od: 31.8,
        length: 750.,
        thickness: [0.9, 0.6, 0.8],
        lengths: [80., 40., 530., 0., 100.],
        source_id: "s".into(),
        source_page: None,
        transition_model: "linear_assumption".into(),
    };
    let profile = crate::catalog::trimmed_profile(&tube, 100., 0., true).unwrap();
    // 50 mm from end B lies in end B's 0.8 mm zone, not halfway into 0.6.
    let wall_at = |x: f64| {
        profile
            .windows(2)
            .find(|p| p[0].0 <= x && x <= p[1].0)
            .map(|p| p[0].1 + (p[1].1 - p[0].1) * (x - p[0].0) / (p[1].0 - p[0].0))
            .unwrap()
    };
    assert!((wall_at(50.) - 0.8).abs() < 1e-12, "{profile:?}");
    // The format refuses the step itself; a plain tube keeps its zero zones.
    let mut stepped = part("tube-measured-asymmetric.bcpart.json");
    stepped["record"]["lengths"] = json!([80, 40, 530, 0, 100]);
    let report = validate(&stepped, Profile::Local);
    assert!(report
        .errors
        .iter()
        .any(|i| i.code == "zero_transition" && i.path == "/record/lengths/3"));
    let plain = plain_tube(28.6, 1);
    assert!(validate(&plain, Profile::Local).valid);
}

#[test]
fn local_paths_and_credentials_stay_out_of_source_links() {
    let tube = part("tube-datasheet.bcpart.json");
    let schema = jsonschema::validator_for(&json_schema("part").unwrap()).unwrap();
    for (url, code) in [
        ("file:///Users/someone/Private/fork.pdf", "invalid_value"),
        ("C:\\Parts\\fork.pdf", "invalid_value"),
        ("https://name:secret@example.com/acme.pdf", "url_token"),
        (
            "https://example.com/acme.pdf?X-Amz-Signature=abc",
            "url_token",
        ),
    ] {
        let mut copy = tube.clone();
        copy["sources"][0]["url"] = json!(url);
        let report = validate(&copy, Profile::Local);
        assert!(
            report
                .errors
                .iter()
                .any(|i| i.code == code && i.path == "/sources/0/url"),
            "{url}: {:?}",
            report.errors
        );
        if code == "invalid_value" {
            assert!(!schema.is_valid(&copy), "{url}");
        }
    }
}

#[test]
fn a_pinned_copy_must_stay_a_ready_portable_part() {
    let resources = resources();
    let applied = apply_part(
        &read("core_contract/v1/road.json"),
        "top_tube",
        &part("tube-datasheet.bcpart.json"),
        json!({}),
        &resources,
    );
    let key = applied["pin"].as_str().unwrap();
    for (field, value) in [
        ("private_notes", json!("not for the project")),
        ("draft_input", json!({"od":"28,6"})),
        ("status", json!("draft")),
        ("format_version", json!(2)),
    ] {
        let mut doc = applied["document"].clone();
        doc["geometry"]["parts_used"][key]["part"][field] = value;
        let response = crate::execute(
            &json!({"contract_version":1,"operation":"document.normalize","payload":{"document":doc}}),
            &resources,
        );
        assert_eq!(response["ok"], false, "{field}");
        assert!(response["errors"][0]["path"]
            .as_str()
            .unwrap()
            .starts_with("/geometry/parts_used/"));
    }
}

#[test]
fn a_pinned_fork_preset_follows_its_copy() {
    let resources = resources();
    let applied = apply_part(
        &read("core_contract/v1/road.json"),
        "fork",
        &part("fork-measured.bcpart.json"),
        json!({}),
        &resources,
    );
    let doc = applied["document"].clone();
    let binding = doc["component_presets"]["fork"].clone();
    assert_eq!(pinned_binding(&doc, &binding).unwrap(), binding);
    // A preset edited by hand no longer opens, nor one whose link was dropped
    // (#310 review 8).
    let mut tampered = doc.clone();
    tampered["component_presets"]["fork"]["parameters"]["fork_length"] = json!(410);
    let mut unlinked = tampered.clone();
    unlinked["component_presets"]["fork"]
        .as_object_mut()
        .unwrap()
        .remove("part");
    for document in [&tampered, &unlinked] {
        let response = crate::execute(
            &json!({"contract_version":1,"operation":"document.normalize","payload":{"document":document}}),
            &resources,
        );
        assert_eq!(response["ok"], false);
        assert_eq!(response["errors"][0]["path"], "/component_presets/fork");
    }
    // Restoring rebuilds the preset from the pinned copy, not from the stored one.
    assert_eq!(
        pinned_binding(&tampered, &tampered["component_presets"]["fork"]).unwrap(),
        binding
    );
    // The current geometry stays free to adjust.
    let adjusted = run(
        "project.geometry",
        json!({"document":doc,"changes":{"fork_length":400}}),
        &resources,
    );
    assert_eq!(adjusted["document"]["component_presets"]["fork"], binding);
    // A components template carries the copy its preset names.
    let template = run(
        "project.template.extract",
        json!({"document":doc,"kind":"components"}),
        &resources,
    )["template"]
        .clone();
    let target = read("core_contract/v1/assembly_flat.json");
    let moved = run(
        "project.template.apply",
        json!({"document":target,"template":template}),
        &resources,
    )["document"]
        .clone();
    assert_eq!(moved["component_presets"]["fork"], binding);
    assert_eq!(
        parts_used(&moved).unwrap().keys().collect::<Vec<_>>(),
        [applied["pin"].as_str().unwrap()]
    );
    // A geometry template keeps the target's pinned fork.
    let geometry = run(
        "project.template.extract",
        json!({"document":target,"kind":"geometry"}),
        &resources,
    )["template"]
        .clone();
    let kept = run(
        "project.template.apply",
        json!({"document":moved,"template":geometry}),
        &resources,
    )["document"]
        .clone();
    assert_eq!(kept["component_presets"]["fork"], binding);
    assert!(parts_used(&kept)
        .unwrap()
        .contains_key(applied["pin"].as_str().unwrap()));
}

/// #310 review 19: a geometry template carries only the tubes' pinned copies,
/// and applies on a locked frame whose fork names a copy the template lacks,
/// or that still holds a copy nothing uses.
#[test]
fn a_geometry_template_leaves_the_component_copies_to_the_project() {
    let resources = resources();
    let assembly = read("core_contract/v1/assembly_flat.json");
    let tube = apply_part(
        &assembly,
        "top_tube",
        &part("tube-datasheet.bcpart.json"),
        json!({}),
        &resources,
    );
    let fork = apply_part(
        &tube["document"],
        "fork",
        &part("fork-measured.bcpart.json"),
        json!({}),
        &resources,
    );
    let mut doc = fork["document"].clone();
    let (tube_pin, fork_pin) = (tube["pin"].as_str().unwrap(), fork["pin"].as_str().unwrap());
    assert!(parts_used(&doc).unwrap().contains_key(fork_pin));
    let unused = apply_part(
        &assembly,
        "top_tube",
        &plain_tube(28.6, 1),
        json!({}),
        &resources,
    );
    let key = unused["pin"].as_str().unwrap();
    insert_pin(
        &mut doc,
        key,
        parts_used(&unused["document"]).unwrap()[key].clone(),
    );
    doc["frame"]["constraints"]["frame_locked"] = json!(true);
    let template = run(
        "project.template.extract",
        json!({"document":doc,"kind":"geometry"}),
        &resources,
    )["template"]
        .clone();
    let carried = template["data"]["geometry"]["parts_used"]
        .as_object()
        .unwrap();
    assert_eq!(carried.keys().collect::<Vec<_>>(), [tube_pin]);
    let applied = run(
        "project.template.apply",
        json!({"document":doc,"template":template}),
        &resources,
    )["document"]
        .clone();
    assert_eq!(
        applied["component_presets"]["fork"],
        doc["component_presets"]["fork"]
    );
    let mut kept: Vec<_> = parts_used(&applied).unwrap().keys().collect();
    kept.sort();
    let mut expected = [tube_pin, fork_pin];
    expected.sort();
    assert_eq!(kept, expected);
}

/// #310 review 17: the public catalog apply refuses a pinned preset whose copy
/// the project lacks, instead of returning a project that no longer opens.
#[test]
fn catalog_apply_needs_the_copy_a_pinned_preset_names() {
    let resources = resources();
    let applied = apply_part(
        &read("core_contract/v1/road.json"),
        "fork",
        &part("fork-measured.bcpart.json"),
        json!({}),
        &resources,
    );
    let snapshot = applied["document"]["component_presets"]["fork"].clone();
    let catalog_apply = |document: &Value| {
        crate::execute(
            &json!({"contract_version":1,"operation":"component.catalog_apply",
                "payload":{"document":document,"slot":"fork","snapshot":snapshot}}),
            &resources,
        )
    };
    let target = read("core_contract/v1/assembly_flat.json");
    let refused = catalog_apply(&target);
    assert_eq!(refused["ok"], false, "{refused}");
    assert_eq!(refused["errors"][0]["path"], "/payload/snapshot");
    // With the copy in the project, the same snapshot applies and reopens.
    let mut with_copy = target.clone();
    let key = applied["pin"].as_str().unwrap();
    insert_pin(
        &mut with_copy,
        key,
        parts_used(&applied["document"]).unwrap()[key].clone(),
    );
    let done = catalog_apply(&with_copy);
    assert_eq!(done["ok"], true, "{done}");
    run(
        "document.normalize",
        json!({"document":done["result"]["document"]}),
        &resources,
    );
}

#[test]
fn end_readings_do_not_cover_the_interior() {
    let mut tube = part("negative/assumed-internal-wall.bcpart.json");
    let sources = &mut tube["record"]["field_sources"];
    sources["thickness.1"] = json!(["m-end-a"]);
    for field in ["lengths.1", "lengths.2", "lengths.3"] {
        sources[field] = json!(["m-rule"]);
    }
    let report = validate(&tube, Profile::Contribution);
    assert!(
        report
            .errors
            .iter()
            .any(|i| i.code == "assumed_internal_wall" && i.path == "/record/thickness/1"),
        "{:?}",
        report.errors
    );
    // A covers list must name dotted fields.
    tube["sources"][2]["measurement"]["covers"] = json!("thickness.1");
    let report = validate(&tube, Profile::Draft);
    assert!(report
        .errors
        .iter()
        .any(|i| i.code == "invalid_type" && i.path == "/sources/2/measurement/covers"));
}

#[test]
fn contributions_refuse_contact_details_in_measurement_details() {
    let mut tube = part("tube-measured-asymmetric.bcpart.json");
    tube["sources"][1]["measurement"]["method"] = json!("Ask mario@example.org for the readings");
    let report = validate(&tube, Profile::Contribution);
    assert!(
        report
            .errors
            .iter()
            .any(|i| i.code == "personal_data" && i.path == "/sources/1/measurement/method"),
        "{:?}",
        report.errors
    );
    assert!(validate(&tube, Profile::Local).valid);
}

/// #310 review 10: a reading covers values of its record, and a link carries
/// no token in its fragment either.
#[test]
fn covers_names_record_values_and_fragments_carry_no_token() {
    let mut tube = part("tube-measured-asymmetric.bcpart.json");
    tube["sources"][1]["measurement"]["covers"] = json!(["od", "mario@example.org"]);
    let report = validate(&tube, Profile::Contribution);
    for code in ["unknown_path", "personal_data"] {
        assert!(
            report
                .errors
                .iter()
                .any(|i| i.code == code && i.path == "/sources/1/measurement/covers/1"),
            "{code}: {:?}",
            report.errors
        );
    }
    assert!(!validate(&tube, Profile::Local).valid);
    tube["sources"][1]["measurement"]["covers"] = json!(["od"]);
    assert!(validate(&tube, Profile::Local).valid);
    let mut fork = part("fork-measured.bcpart.json");
    fork["sources"][0]["measurement"]["covers"] = json!(["dimensions_mm.offset", "offset"]);
    let report = validate(&fork, Profile::Local);
    let unknown: Vec<_> = report
        .errors
        .iter()
        .filter(|i| i.code == "unknown_path")
        .map(|i| i.path.as_str())
        .collect();
    assert_eq!(unknown, ["/sources/0/measurement/covers/1"]);
    for (url, token) in [
        ("https://example.com/acme.pdf#access_token=abc", true),
        ("https://example.com/acme.pdf?page=2#token=abc", true),
        ("https://example.com/acme.pdf?api_key=abc", true),
        ("https://example.com/acme.pdf#page=3", false),
    ] {
        let mut copy = part("tube-datasheet.bcpart.json");
        copy["sources"][0]["url"] = json!(url);
        let report = validate(&copy, Profile::Local);
        let found = report
            .errors
            .iter()
            .any(|i| i.code == "url_token" && i.path == "/sources/0/url");
        assert_eq!(found, token, "{url}: {:?}", report.errors);
    }
}

/// #310 review 13: like the JSON Schema, a null `conflicts` or
/// `unofficial_values` is the wrong type in every profile.
#[test]
fn null_conflicts_and_unofficial_values_are_wrong_types() {
    let schema = jsonschema::validator_for(&json_schema("part").unwrap()).unwrap();
    for key in ["unofficial_values", "conflicts"] {
        let mut fork = part("fork-measured.bcpart.json");
        fork["record"][key] = Value::Null;
        assert!(!schema.is_valid(&fork), "{key}");
        for profile in [Profile::Draft, Profile::Local, Profile::Contribution] {
            let report = validate(&fork, profile);
            assert!(
                report
                    .errors
                    .iter()
                    .any(|i| i.code == "invalid_type" && i.path == format!("/record/{key}")),
                "{key} {profile:?}: {:?}",
                report.errors
            );
        }
    }
    let mut fork = part("fork-measured.bcpart.json");
    fork["record"]["drivetrain"] = Value::Null;
    assert!(schema.is_valid(&fork));
    assert!(validate(&fork, Profile::Local).valid);
}

#[test]
fn a_new_revision_with_the_same_values_keeps_each_slot_revision() {
    let resources = resources();
    let rev1 = part("tube-datasheet.bcpart.json");
    let mut doc = read("core_contract/v1/assembly_flat.json");
    for slot in ["top_tube", "down_tube"] {
        doc = apply_part(&doc, slot, &rev1, json!({}), &resources)["document"].clone();
    }
    let frame_mass =
        json!({"components":{"frame":{"basis":"measured","source":"Hanging scale","mass_g":1800}}});
    doc = run(
        "assembly.mass_properties",
        json!({"document":doc,"changes":frame_mass}),
        &resources,
    )["document"]
        .clone();
    let status = |doc: &Value| {
        run("assembly.solve", json!({"document":doc}), &resources)["mass_properties"]["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == "frame")
            .unwrap()["status"]
            .clone()
    };
    assert_eq!(status(&doc), "current");
    // Revision 2 changes only the private notes: same digest, same copy.
    let mut rev2 = rev1.clone();
    rev2["revision"] = json!(2);
    rev2["private_notes"] = json!("Moved to the blue rack");
    let updated = apply_part(&doc, "top_tube", &rev2, json!({}), &resources);
    let doc = &updated["document"];
    let geometry = &doc["frame"]["geometry"];
    assert_eq!(geometry["top_tube"]["revision"], 2);
    assert_eq!(geometry["down_tube"]["revision"], 1);
    let used = parts_used(doc).unwrap();
    assert_eq!(used.len(), 1);
    assert_eq!(
        used[updated["pin"].as_str().unwrap()]["part"]["revision"],
        1
    );
    // Provenance alone does not make a filled-in mass stale.
    assert_eq!(status(doc), "current");
    // Neither does a corrected source title, though the digest and so the
    // stock key change (#310 review 18). A different diameter does.
    let mut retitled = rev1.clone();
    retitled["revision"] = json!(3);
    retitled["sources"][0]["title"] = json!("Acme tubing catalogue 2025, corrected");
    let fixed = apply_part(doc, "top_tube", &retitled, json!({}), &resources);
    assert_ne!(fixed["pin"], updated["pin"]);
    assert_eq!(status(&fixed["document"]), "current");
    let mut wider = rev1.clone();
    wider["record"]["od"] = json!(31.8);
    let wider = apply_part(doc, "top_tube", &wider, json!({}), &resources);
    assert_eq!(status(&wider["document"]), "stale");
}

#[test]
fn ids_are_unique_across_part_types_and_catalog_hosts() {
    let tube = part("tube-datasheet.bcpart.json");
    let mut fork = part("fork-measured.bcpart.json");
    fork["record"]["id"] = tube["record"]["code"].clone();
    let bundle = json!({"format":"bikecraft.parts-bundle","format_version":1,"purpose":"share",
        "parts":[tube, fork]});
    let report = validate_bundle(&bundle, Profile::Local);
    assert!(report["errors"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["code"] == "duplicate_id"));
    // Studio and WebAssembly load catalogs through Resources, with the CLI's rule.
    for (list, field) in [("tubes", "code"), ("components", "id")] {
        let mut shadow = catalog();
        shadow[list][0][field] = json!("user:shadow");
        let error = Resources::from_catalog(&shadow).unwrap_err();
        assert!(error.message.contains("':'"), "{}", error.message);
    }
}

#[test]
fn the_validator_rejects_what_the_schemas_reject() {
    let schema = jsonschema::validator_for(&json_schema("part").unwrap()).unwrap();
    let fork = part("fork-measured.bcpart.json");
    let mut cases = Vec::new();
    let mut envelope = fork.clone();
    envelope["record"]["envelope_mm"] = json!("120 x 40 x 30");
    cases.push((envelope, "/record/envelope_mm"));
    let mut kind = fork.clone();
    kind["status"] = json!("draft");
    kind["record"]["kind"] = json!(7);
    cases.push((kind, "/record/kind"));
    let mut derived = fork.clone();
    derived["record"]["derived"] = json!({"dimensions_mm.axle_to_crown": 42});
    cases.push((derived, "/record/derived/dimensions_mm.axle_to_crown"));
    for (case, path) in cases {
        assert!(!schema.is_valid(&case), "{path}");
        let report = validate(&case, Profile::Draft);
        assert!(
            report
                .errors
                .iter()
                .any(|i| i.code == "invalid_type" && i.path == path),
            "{path}: {:?}",
            report.errors
        );
    }
    let mut formula = fork.clone();
    formula["record"]["derived"] =
        json!({"dimensions_mm.axle_to_crown": {"formula":"guess","inputs":{}}});
    assert!(!schema.is_valid(&formula));
    let path = "/record/derived/dimensions_mm.axle_to_crown/formula";
    let report = validate(&formula, Profile::Draft);
    assert!(report
        .errors
        .iter()
        .any(|i| i.code == "invalid_value" && i.path == path));
    let bundle = json!({"format":"bikecraft.parts-bundle","format_version":1,"purpose":"share",
        "declaration":42,"parts":[]});
    let report = validate_bundle(&bundle, Profile::Local);
    assert_eq!(report["errors"][0]["code"], "invalid_type");
    assert_eq!(report["errors"][0]["path"], "/declaration");
    // Every issue carries advice, also when the rule has no specific one.
    let mut thin = part("tube-datasheet.bcpart.json");
    thin["record"]["thickness"][1] = json!(0);
    let report = validate(&thin, Profile::Local);
    let issue = report
        .errors
        .iter()
        .find(|i| i.code == "not_positive")
        .unwrap();
    assert!(!issue.fix.is_empty());
    assert!(serde_json::to_value(issue).unwrap()["fix"].is_string());
}

#[test]
fn a_negative_axial_reading_is_refused() {
    let mut axial = part("negative/axial-span.bcpart.json");
    axial["record"]["dimensions_mm"]["axle_to_crown"] = json!(-395);
    assert!(convert_axial_span(&axial).is_err());
    // A derivation that claims a negative input does not verify either.
    let mut converted = convert_axial_span(&part("negative/axial-span.bcpart.json")).unwrap();
    converted["record"]["derived"]["dimensions_mm.axle_to_crown"]["inputs"]["axial_mm"] =
        json!(-395.0);
    assert!(codes(&validate(&converted, Profile::Local)).contains(&"derived_mismatch"));
}

#[test]
fn public_identifiers_reject_emails_but_accept_numeric_codes() {
    for (id, valid) in [("\nmario@example.org\n", false), ("1234567890123", true)] {
        let tube = part("tube-measured-asymmetric.bcpart.json");
        let mut source = tube.clone();
        source["sources"][1]["id"] = json!(id);
        source["record"]["field_sources"]["od"][0] = json!(id);
        let mut sku = tube;
        sku["record"]["sku"] = json!(id);
        for (case, path) in [(source, "/sources/1/id"), (sku, "/record/sku")] {
            assert!(validate(&case, Profile::Local).valid);
            let report = validate(&case, Profile::Contribution);
            assert_eq!(report.valid, valid, "{path}: {:?}", report.errors);
            if !valid {
                assert!(report
                    .errors
                    .iter()
                    .any(|i| i.path == path && i.code == "personal_data"));
            }
        }
    }
}

#[test]
fn explicit_nulls_agree_with_the_part_schema() {
    let schema = jsonschema::validator_for(&json_schema("part").unwrap()).unwrap();
    let fork = part("fork-measured.bcpart.json");
    let tube = part("tube-measured-asymmetric.bcpart.json");
    let cases: [(&Value, &str, &[&str]); 5] = [
        (
            &fork,
            "/record",
            &[
                "kind",
                "dimensions_mm",
                "angles_deg",
                "interfaces",
                "clearance_claims",
                "compatibility_conditions",
                "notes",
                "printed",
                "datums",
                "derived",
            ],
        ),
        (
            &tube,
            "/record",
            &["transition_model", "field_sources", "printed", "notes"],
        ),
        (&tube, "/sources/1", &["kind"]),
        (
            &tube,
            "/sources/1/measurement",
            &["resolution_mm", "uncertainty_mm", "datum"],
        ),
        (&tube, "", &["licence"]),
    ];
    for (fixture, parent, fields) in cases {
        for field in fields {
            let mut case = fixture.clone();
            case.pointer_mut(parent).unwrap()[field] = Value::Null;
            let path = format!("{parent}/{field}");
            assert!(!schema.is_valid(&case), "{path}");
            for profile in [Profile::Draft, Profile::Local, Profile::Contribution] {
                let report = validate(&case, profile);
                assert!(
                    report.errors.iter().any(|i| i.path == path),
                    "{path}, {profile:?}: {:?}",
                    report.errors
                );
            }
        }
    }
    let mut nullable = tube;
    nullable["record"]["material"] = Value::Null;
    nullable["record"]["sku"] = Value::Null;
    assert!(schema.is_valid(&nullable));
    assert!(validate(&nullable, Profile::Contribution).valid);
}

#[test]
fn document_and_template_require_a_tube_copy_for_each_reserved_assignment() {
    let resources = resources();
    let base = read("core_contract/v1/assembly_flat.json");
    let tube = part("tube-datasheet.bcpart.json");
    let fork = apply_part(
        &base,
        "fork",
        &part("fork-measured.bcpart.json"),
        json!({}),
        &resources,
    );
    for slot in ["top_tube", "down_tube"] {
        let applied = apply_part(&base, slot, &tube, json!({}), &resources);
        let mut missing = applied["document"].clone();
        missing["frame"]["geometry"]
            .as_object_mut()
            .unwrap()
            .remove("parts_used");
        let mut wrong_kind = fork["document"].clone();
        wrong_kind["frame"]["geometry"][slot]["code"] = fork["pin"].clone();
        for (document, message) in [
            (missing, "is not in this project's parts_used"),
            (wrong_kind, "needs a pinned tube part"),
        ] {
            for operation in ["document.normalize", "project.template.extract"] {
                let mut payload = json!({"document":document});
                if operation == "project.template.extract" {
                    payload["kind"] = json!("geometry");
                }
                let response = crate::execute(
                    &json!({"contract_version":1,"operation":operation,"payload":payload}),
                    &resources,
                );
                assert_eq!(response["ok"], false, "{slot} {operation}");
                assert!(
                    response["errors"][0]["message"]
                        .as_str()
                        .unwrap()
                        .contains(message),
                    "{response}"
                );
            }
        }
    }
}

#[test]
fn document_rejects_a_pinned_fork_in_the_headset_slot() {
    let resources = resources();
    let mut document = apply_part(
        &read("core_contract/v1/assembly_flat.json"),
        "fork",
        &part("fork-measured.bcpart.json"),
        json!({}),
        &resources,
    )["document"]
        .clone();
    let presets = document["component_presets"].as_object_mut().unwrap();
    let fork = presets.remove("fork").unwrap();
    presets.insert("headset".into(), fork);
    let response = crate::execute(
        &json!({"contract_version":1,"operation":"document.normalize","payload":{"document":document}}),
        &resources,
    );
    assert_eq!(response["ok"], false);
    assert_eq!(response["errors"][0]["path"], "/component_presets/headset");
}

#[test]
fn tube_defaults_keep_existing_measured_mass_current() {
    let resources = resources();
    let mut tube = part("tube-datasheet.bcpart.json");
    let doc = apply_part(
        &read("core_contract/v1/assembly_flat.json"),
        "top_tube",
        &tube,
        json!({}),
        &resources,
    )["document"]
        .clone();
    let mut doc = run(
        "assembly.mass_properties",
        json!({"document":doc,"changes":{"components":{"frame":{
            "basis":"measured","source":"Hanging scale","mass_g":1800
        }}}}),
        &resources,
    )["document"]
        .clone();
    // A snapshot written before the defaults were canonicalised.
    doc["mass_properties"]["components"]["frame"]["component_snapshot"]["geometry"]["top_tube"]
        ["code"]["transition_model"] = json!("linear_assumption");
    let status = |doc: &Value| {
        let solved = run("assembly.solve", json!({"document":doc}), &resources);
        solved["mass_properties"]["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == "frame")
            .unwrap()["status"]
            .clone()
    };
    assert_eq!(status(&doc), "current");
    let original_pin = doc["frame"]["geometry"]["top_tube"]["code"].clone();
    tube["record"]
        .as_object_mut()
        .unwrap()
        .remove("transition_model");
    let implicit = apply_part(&doc, "top_tube", &tube, json!({}), &resources);
    assert_ne!(implicit["pin"], original_pin);
    assert_eq!(status(&implicit["document"]), "current");
    tube["record"]["material"] = Value::Null;
    let nullable = apply_part(
        &implicit["document"],
        "top_tube",
        &tube,
        json!({}),
        &resources,
    );
    assert_ne!(nullable["pin"], implicit["pin"]);
    assert_eq!(status(&nullable["document"]), "current");
}

/// #310 final review 1: e-mail addresses inside interfaces, conflicts and
/// unofficial values are personal data in a contribution too.
#[test]
fn shared_text_nested_in_interfaces_and_conflicts_has_no_email() {
    for (key, value, path) in [
        (
            "interfaces",
            json!({"steerer": "mario@example.org"}),
            "/record/interfaces/steerer",
        ),
        (
            "conflicts",
            json!([{"note": "ask mario@example.org"}]),
            "/record/conflicts/0/note",
        ),
        (
            "unofficial_values",
            json!({"rake": {"by": "mario@example.org"}}),
            "/record/unofficial_values/rake/by",
        ),
    ] {
        let mut fork = part("fork-measured.bcpart.json");
        fork["record"][key] = value;
        let report = validate(&fork, Profile::Contribution);
        assert!(
            report
                .errors
                .iter()
                .any(|i| i.code == "personal_data" && i.path == path),
            "{key}: {:?}",
            report.errors
        );
    }
}

/// #310 final review 3: `user:<id>` fits the 80-byte stock reference.
#[test]
fn a_user_id_fits_the_stock_reference() {
    for (len, valid) in [(75, true), (76, false)] {
        let mut fork = part("fork-measured.bcpart.json");
        let id = "a".repeat(len);
        fork["record"]["id"] = json!(id);
        assert_eq!(
            !codes(&validate(&fork, Profile::Local)).contains(&"invalid_id"),
            valid,
            "{len}"
        );
        #[cfg(feature = "stock-plan")]
        assert_eq!(
            bikecraft_stock::spec_fits(&format!("user:{id}@sha256:{}", "0".repeat(64))),
            valid,
            "{len}"
        );
    }
}

/// #310 final review 5: reading a document refuses a pinned part of a kind
/// that cannot be authored yet, as `apply` does.
#[test]
fn reading_refuses_a_pinned_kind_that_cannot_be_authored() {
    let resources = resources();
    let doc = apply_part(
        &read("core_contract/v1/road.json"),
        "fork",
        &part("fork-measured.bcpart.json"),
        json!({}),
        &resources,
    )["document"]
        .clone();
    let mut used = parts_used(&doc).unwrap().clone();
    for pin in used.values_mut() {
        pin["part"]["record"]["kind"] = json!("stem");
    }
    let presets = BTreeMap::from([("stem".to_owned(), doc["component_presets"]["fork"].clone())]);
    let error = check_bindings(Some(&used), &presets).unwrap_err();
    assert!(
        error
            .message
            .contains("cannot be used in this component slot"),
        "{}",
        error.message
    );
}

/// #310 final review 6: a custom profile set to no material over a pinned
/// titanium tube reports the unknown material instead of skipping the check.
#[test]
fn no_material_over_a_pinned_tube_is_reported() {
    let resources = resources();
    let mut tube = part("tube-datasheet.bcpart.json");
    tube["record"]["material"] = json!("Titanium 3Al-2.5V");
    let road = read("core_contract/v1/road.json");
    let doc = apply_part(&road, "top_tube", &tube, json!({}), &resources)["document"].clone();
    let station =
        |s: f64| json!({"s_mm":s,"kind":"round","width_mm":31.8,"height_mm":31.8,"wall_mm":0.9});
    let profile = json!({"source":"Drawn by hand","stock_length_mm":1000,"stations":[station(0.), station(1000.)]});
    let custom = run(
        "project.geometry",
        json!({"document":doc,"changes":{"tube_overrides":{"top_tube":profile}}}),
        &resources,
    )["document"]
        .clone();
    let brazed = json!({"default": {"method": "fillet_brazed"}});
    let report = crate::joining::apply(&custom, Some(&brazed), &resources).unwrap();
    let codes: Vec<&str> = report["joining"]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"unknown_material"), "{codes:?}");
}

/// #311 UX check: the material is read in the app's languages, so a tube
/// typed as "Acciaio" gets a mass like one typed as "steel".
#[test]
fn material_names_are_read_in_every_language() {
    let family = |text: &str| tube_material(&json!({ "material": text }));
    for steel in [
        "Acciaio",
        "Stahl",
        "Acero",
        "Acier",
        "Aço",
        "acciaio al carbonio",
        "acier carbone",
        "4130 steel",
    ] {
        assert_eq!(family(steel), Some("steel"), "{steel}");
    }
    for aluminium in [
        "Alluminio",
        "Aluminium",
        "Aluminio",
        "Alumínio",
        "Aluminum 6061",
    ] {
        assert_eq!(family(aluminium), Some("aluminium"), "{aluminium}");
    }
    for titanium in ["Titanio", "Titan", "Titane", "Titânio"] {
        assert_eq!(family(titanium), Some("titanium"), "{titanium}");
    }
    for carbon in ["Carbonio", "Carbono", "Carbone", "carbon fibre"] {
        assert_eq!(family(carbon), Some("carbon"), "{carbon}");
    }
    assert_eq!(family("Mystery alloy"), None);
}
