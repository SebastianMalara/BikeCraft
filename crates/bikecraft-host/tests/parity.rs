//! Parity with the Python host and Studio, on the repository's fixtures and
//! examples (read only):
//!
//! - `.bcad` imports give the Python reference's document and report
//!   (`tests/fixtures/bcad`, written by `make_bcad_fixtures.py`) and its errors;
//! - geometry-calculator files and links import as the Python tests expect;
//! - every project in `examples/` opens, saves and reopens with the same values,
//!   and a second save writes the same bytes.

use std::path::{Path, PathBuf};

use bikecraft_core::Resources;
use bikecraft_host::{bcad, bikegeocalc, history::History, json, project};
use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn resources() -> Resources {
    let catalog: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("src/bikecraft/data/catalog.json")).unwrap(),
    )
    .unwrap();
    Resources::from_catalog(&catalog).unwrap()
}

/// Numbers equal to 1e-9 relative (Python and Rust share the solver, so this only
/// absorbs the last bit of float printing).
fn close(a: &Value, b: &Value, path: &str, diffs: &mut Vec<String>) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            if (x - y).abs() > 1e-9 * x.abs().max(y.abs()).max(1.0) {
                diffs.push(format!("{path}: {x} != {y}"));
            }
        }
        (Value::Object(m), Value::Object(n)) => {
            for k in m.keys().chain(n.keys().filter(|k| !m.contains_key(*k))) {
                let path = format!("{path}/{k}");
                match (m.get(k), n.get(k)) {
                    (Some(a), Some(b)) => close(a, b, &path, diffs),
                    (None, _) => diffs.push(format!("{path}: missing from Rust output")),
                    (_, None) => diffs.push(format!("{path}: missing from Python output")),
                }
            }
        }
        (Value::Array(m), Value::Array(n)) if m.len() == n.len() => {
            for (i, (x, y)) in m.iter().zip(n).enumerate() {
                close(x, y, &format!("{path}/{i}"), diffs);
            }
        }
        _ if a == b => {}
        _ => diffs.push(format!("{path}: {a} != {b}")),
    }
}

#[test]
fn bcad_imports_match_the_python_reference() {
    let resources = resources();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bcad");
    let mut cases: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "bcad"))
        .collect();
    cases.sort();
    assert!(cases.len() >= 15, "{} cases", cases.len());
    for case in cases {
        let name = case.file_stem().unwrap().to_string_lossy().into_owned();
        let expected: Value =
            serde_json::from_str(&std::fs::read_to_string(case.with_extension("json")).unwrap())
                .unwrap();
        let preset = expected["preset"].as_str().unwrap();
        let text = bcad::decode(&std::fs::read(&case).unwrap()).unwrap();
        let got = bcad::import(&text, preset, None, &resources);
        if let Some(error) = expected["error"].as_str() {
            let e = got.expect_err(&name);
            assert_eq!(e.message, error, "{name}");
            continue;
        }
        let got = got.unwrap_or_else(|e| panic!("{name}: {e}"));
        let result = &expected["result"];
        let mut diffs = Vec::new();
        close(&got.document, &result["document"], "document", &mut diffs);
        for key in [
            "source_version",
            "bcad_sha256",
            "preset",
            "mapped_fields",
            "assumed_fields",
            "ignored_count",
            "warnings",
        ] {
            close(&got.report[key], &result[key], key, &mut diffs);
        }
        assert!(diffs.is_empty(), "{name}: {diffs:#?}");
        // The key order of the document is Python's too (Studio shows the file as is).
        assert_eq!(
            got.document.as_object().unwrap().keys().collect::<Vec<_>>(),
            result["document"]
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            "{name}"
        );
        // Every warning has a Studio message.
        for w in got.report["warnings"].as_array().unwrap() {
            assert!(
                bcad::message_key(w.as_str().unwrap()).is_some(),
                "{name}: {w}"
            );
        }
    }
}

/// The level bike of `tests/fixtures/bcad/level-fork.bcad` with `changed`
/// properties (`None` removes one), imported over the road preset.
fn level(changed: &[(&str, Option<&str>)], resources: &Resources) -> bcad::Import {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bcad/level-fork.bcad");
    let text = std::fs::read_to_string(path).unwrap();
    let mut entries: Vec<(String, String)> = bcad::read_properties(&text).unwrap().0;
    for (key, value) in changed {
        entries.retain(|(k, _)| k != key);
        if let Some(value) = value {
            entries.push((key.to_string(), value.to_string()));
        }
    }
    let body: String = entries
        .iter()
        .map(|(k, v)| format!("<entry key=\"{k}\">{v}</entry>"))
        .collect();
    bcad::import(&format!("<properties>{body}</properties>"), "road", None, resources)
        .unwrap_or_else(|e| panic!("{changed:?}: {e}"))
}

#[test]
fn bcad_takes_the_files_fork_or_says_it_did_not() {
    const FORK: &str = "Forcella, serie sterzo o tubo sterzo del file non sono stati letti del tutto. Si usano i valori del preset: controllali.";
    const SAG: &str = "Forcella ammortizzata: lunghezza presa dal file, senza togliere il sag.";
    const STYLE: &str = "Top tube front center measure style";
    let resources = resources();
    let g = |i: &bcad::Import, k: &str| i.document["geometry"][k].as_f64().unwrap();
    let warns = |i: &bcad::Import, w: &str| i.report["warnings"].as_array().unwrap().iter().any(|x| x == w);
    const FRONT: &str = "La coppia di quote anteriori è incompleta o non supportata. Si usano reach e stack del preset.";
    const FRONT_CENTRE: &str = "L’avancentro del file è misurato in linea retta e qui non si può convertire in orizzontale: controlla Reach e avancentro.";
    let front_row =|i: &bcad::Import| {
        let rows = i.report["mapped_fields"].as_array().unwrap();
        rows.iter().find(|r| r["key"] == "FCD textfield").unwrap()["value"].as_f64().unwrap()
    };
    const STACK: &str = "Lo stack non si può ricavare da questo file: si usa quello del preset, controllalo.";
    let front_centre = [(STYLE, Some("1")),("FCD textfield", Some("595.93")), ("Stack", None)];
    let with = |base: &[(&'static str, Option<&'static str>)], extra: &[(&'static str, Option<&'static str>)]| {
        [base, extra].concat()
    };

    // 1: reach and stack, the file's own parts.
    let i = level(&[], &resources);
    assert!((g(&i, "fork_length") - 382.8955).abs() < 1e-3);
    assert_eq!((g(&i, "fork_offset"), g(&i, "lower_headset_stack"), g(&i, "head_length")), (47., 10., 150.));
    assert!(!warns(&i, FORK) && !warns(&i, SAG));
    // 2, 3: front centre, BB drop or BB height.
    for bb in [vec![], vec![("BB measure style", Some("1")), ("BB textfield", Some("268"))]] {
        let i = level(&with(&front_centre, &bb), &resources);
        assert!((g(&i, "stack") - 571.).abs() < 0.1, "{}", g(&i, "stack"));
        assert!((g(&i, "reach") - 380.).abs() < 0.1, "{}", g(&i, "reach"));
        assert!(!warns(&i, FORK) && !warns(&i, FRONT));
        // The straight 595.93, 72 below the hubs: 591.56 horizontal.
        assert!((front_row(&i) - 591.5646).abs() < 1e-3, "{}", front_row(&i));
    }
    // Without a drop or with unequal wheels the number stays, and the report says so.
    for no in [("Wheel diameter front", Some("700")), ("BB textfield", None)] {
        let i = level(&with(&front_centre, &[no]), &resources);
        assert_eq!(front_row(&i), 595.93, "{no:?}");
        assert!(warns(&i, FRONT_CENTRE) && !warns(&i, FRONT), "{no:?}");
        let rows = i.report["mapped_fields"].as_array().unwrap();
        assert!(rows.iter().any(|r| r["field"] == "front_center_straight"), "{no:?}");
    }
    // 4, 5: the preset's stack is named, with or without a part that fell back.
    for (no, fell_back) in [
        (vec![("Wheel diameter front", Some("700"))], false),
        (vec![("Fork type", None)], true),
        (vec![("BB textfield", None)], false),
        (vec![("Fork type", None), ("Wheel diameter front", Some("700"))], true),
    ] {
        let i = level(&with(&front_centre, &no), &resources);
        assert_eq!(g(&i, "stack"), 555., "{no:?}");
        assert!(warns(&i, STACK), "{no:?}");
        assert_eq!(warns(&i, FORK), fell_back, "{no:?}");
    }
    // A front centre shorter than the drop gives no stack.
    let short = [("FCD textfield", Some("130")), ("Head angle", Some("89")), ("Head tube length textfield", Some("65")),
        ("FORK0L", Some("210")), ("FORK0R", Some("0")), ("BB textfield", Some("150"))];
    let mut entries: Vec<_> = front_centre.iter().filter(|(k, _)| *k != "FCD textfield").copied().collect();
    entries.extend(short);
    let i = level(&entries, &resources);
    assert_eq!(g(&i, "stack"), 555.);
    assert!(warns(&i, STACK) && warns(&i, FRONT_CENTRE));
    // A stack outside the solver's limits is not used.
    let long = [("Head tube length textfield", Some("399")), ("Lower stack height", Some("49")),
        ("FORK0L", Some("690")), ("FORK0R", Some("0")), ("BB textfield", Some("70"))];
    let i = level(&with(&front_centre, &long), &resources);
    assert_eq!((g(&i, "stack"), g(&i, "head_length"), g(&i, "fork_length")), (555., 399., 690.));
    assert!(warns(&i, STACK) && !warns(&i, FORK));
    // 6: effective top tube.
    let i = level(&[(STYLE, Some("0")), ("FCD textfield", Some("540")), ("Top tube angle textfield", Some("5")), ("Stack", None)], &resources);
    assert_eq!((g(&i, "fork_offset"), g(&i, "head_length"), g(&i, "lower_headset_stack")), (47., 150., 10.));
    assert!((g(&i, "fork_length") - 382.8955).abs() < 1e-3);
    assert!(!warns(&i, FORK) && !warns(&i, STACK));
    // 7: forks not accepted, then types 1 and 2.
    for no in [("Fork type", None), ("Fork type", Some("9")), ("ForkLengthMeasurement0", Some("2")), ("FORK0L", None), ("FORK0R", None)] {
        let i = level(&[no], &resources);
        assert_eq!((g(&i, "fork_length"), g(&i, "fork_offset")), (370., 45.), "{no:?}");
        assert!(warns(&i, FORK), "{no:?}");
    }
    for (kind, measure, l, r) in [("1", "ForkLengthMeasurement1", "FORK1L", "FORK1R"), ("2", "ForkLengthMeasurement2", "FORK2L", "FORK2R")] {
        let i = level(&[("Fork type", Some(kind)), (measure, Some("1")), (l, Some("500")), (r, Some("44"))], &resources);
        assert!((g(&i, "fork_length") - 501.9323).abs() < 1e-3);
        assert_eq!(warns(&i, SAG), kind == "1");
        assert!(!warns(&i, FORK));
    }
    // 8: out of limits.
    for (key, value, field, preset) in [
        ("FORK0L", "150", "fork_length", 370.),
        ("FORK0R", "110", "fork_offset", 45.),
        ("FORK0L", "-380", "fork_length", 370.),
        ("FORK0L", "n/a", "fork_length", 370.),
        ("Lower stack height", "60", "lower_headset_stack", 12.),
        ("Lower stack height", "-1", "lower_headset_stack", 12.),
        ("FORK0R", "-5", "fork_offset", 45.),
        ("FORK0L", "720", "fork_length", 370.),
        ("Head tube length textfield", "55", "head_length", 141.7),
        ("Head tube length textfield", "420", "head_length", 141.7),
    ] {
        let i = level(&[(key, Some(value))], &resources);
        assert_eq!(g(&i, field), preset, "{key}={value}");
        assert!(warns(&i, FORK), "{key}={value}");
    }
    let i = level(&with(&front_centre, &[("Head tube length textfield", Some("55"))]), &resources);
    assert_eq!((g(&i, "head_length"), g(&i, "stack")), (141.7, 555.));
    assert!(warns(&i, FORK));
    // 9: no offset is a value.
    let i = level(&[("FORK0R", Some("0"))], &resources);
    assert_eq!((g(&i, "fork_length"), g(&i, "fork_offset")), (380., 0.));
    assert!(!warns(&i, FORK));
    // 10: the straight length, never L; one head length row; file_values pins raw inputs for converted rows only.
    for extra in [vec![], front_centre.to_vec()] {
        let i = level(&extra, &resources);
        let rows = i.report["mapped_fields"].as_array().unwrap();
        let fork = rows.iter().find(|r| r["key"] == "FORK0L").expect("fork row");
        assert!((fork["value"].as_f64().unwrap() - 382.8955).abs() < 1e-3);
        assert_eq!(rows.iter().filter(|r| r["field"] == "head_length").count(), 1);
        let fv = i.report["file_values"].as_object().expect("file_values map");
        assert_eq!(fv.get("FORK0L").and_then(Value::as_f64), Some(380.0));
        assert!(fv.get("Head angle").is_none(), "unconverted property omitted from file_values: {fv:?}");
        if extra.is_empty() {
            assert!(fv.get("FCD textfield").is_none(), "mode-3 reach omitted: {fv:?}");
        } else {
            assert_eq!(fv.get("FCD textfield").and_then(Value::as_f64), Some(595.93));
        }
    }
    let unconverted = level(&with(&front_centre, &[("Wheel diameter front", Some("700"))]), &resources);
    assert!(
        unconverted.report["file_values"].as_object().expect("file_values").get("FCD textfield").is_none(),
        "unconverted straight front centre omitted from file_values"
    );
}

#[test]
fn bikegeocalc_files_and_links_import_the_same_project() {
    let resources = resources();
    let dir = root().join("tests/fixtures/bikegeocalc");
    for bike in ["road", "gravel", "touring"] {
        let raw = std::fs::read(dir.join(format!("{bike}.json"))).unwrap();
        let text = bikegeocalc::decode(&raw).unwrap();
        let mut file = bikegeocalc::import(bikegeocalc::Source::File, &text, &resources).unwrap();
        let link = std::fs::read_to_string(dir.join(format!("{bike}.url"))).unwrap();
        let mut shared = bikegeocalc::import(bikegeocalc::Source::Link, &link, &resources).unwrap();
        assert_eq!(
            shared.as_object_mut().unwrap().remove("shadow"),
            Some(Value::Bool(bike == "touring"))
        );
        assert_eq!(
            file.as_object_mut().unwrap().remove("shadow"),
            Some(Value::Bool(false))
        );
        assert!(json::same(&file, &shared), "{bike}");
        let source: Value = serde_json::from_slice(&raw).unwrap();
        let geometry = &file["document"]["frame"]["geometry"];
        assert_eq!(geometry["name"], source["name"]);
        assert_eq!(geometry["source_id"], "user-bikegeocalc");
        // The imported document opens as a project.
        project::normalize(&file["document"], &resources).unwrap();
    }
    assert_eq!(
        bikegeocalc::decode(&vec![b' '; bikegeocalc::MAX_FILE_BYTES + 1])
            .unwrap_err()
            .key,
        "bikegeocalc.error.size"
    );
    assert_eq!(
        bikegeocalc::decode(&[0xff, 0xfe]).unwrap_err().key,
        "bikegeocalc.error.file"
    );
    let bad = bikegeocalc::import(
        bikegeocalc::Source::Link,
        "https://example.org/?x",
        &resources,
    )
    .unwrap_err();
    assert!(bad.key.starts_with("bikegeocalc.error."), "{bad:?}");
}

/// Example files that are not projects (MCP configuration, CSV) and why.
fn not_a_project(name: &str, doc: &Value) -> Option<&'static str> {
    if name == "mcp-server.json" {
        return Some("MCP client configuration");
    }
    if !name.ends_with(".json") {
        return Some("not JSON");
    }
    let _ = doc;
    None
}

/// Examples the core's side preview refuses, so Studio's Open refuses them as well:
/// study documents and configurations (tandem, bakfiets, beam, power unit, longtail
/// study, appearance, cable steering, frame graphs), which Studio opens in their own
/// dialogs, and seat-tube-less frames (connectivity operations only).
const REFUSED: &[&str] = &[
    "appearance-study.json",
    "bakfiets-bucket-study-document.json",
    "bakfiets-long-john-study.json",
    "bakfiets-study-document.json",
    "bakfiets-tie-interface-steered-study.json",
    "bakfiets-tie-interface-study.json",
    "beam-hosted-joint-study.json",
    "beam-plate-path-study.json",
    "beam-rear-support-study.json",
    "beam-seatless-export-study.json",
    "cable-steering-study.json",
    "explicit-beam-study.json",
    "general-graph-coaxial-joint-study.json",
    "general-graph-study.json",
    "longtail-559-406-study.json",
    "open-branched-frame-graph.json",
    "power-unit-mount-interface-study.json",
    "power-unit-study-document.json",
    "power-unit-study.json",
    "seat-tube-less-connectivity-study.json",
    "seat-tube-less-rear-connected-study.json",
    "seat-tube-less-rear-hosted-study.json",
    "seat-tube-less-rear-study.json",
    "tandem-rear-bb-study.json",
    "tandem-step-through-study-document.json",
    "tandem-study-document.json",
    "tandem-two-station-study.json",
];

#[test]
fn every_example_project_round_trips() {
    let resources = resources();
    let mut names: Vec<String> = std::fs::read_dir(root().join("examples"))
        .unwrap()
        .filter_map(|e| {
            let e = e.unwrap();
            e.file_type()
                .unwrap()
                .is_file()
                .then(|| e.file_name().to_string_lossy().into_owned())
        })
        .collect();
    names.sort();
    let mut opened = 0;
    let mut report = Vec::new();
    let mut refused: Vec<&str> = Vec::new();
    for name in &names {
        let bytes = std::fs::read(root().join("examples").join(name)).unwrap();
        let parsed = project::parse(&bytes);
        if let Some(why) = parsed
            .as_ref()
            .ok()
            .and_then(|d| not_a_project(name, d))
            .or(parsed.is_err().then_some("not a JSON object"))
        {
            report.push(format!("skip {name}: {why}"));
            continue;
        }
        let first = match project::open(&bytes, &resources) {
            Ok(d) => d,
            Err(e) => {
                // Studio's Open refuses these too (same core call): listed, not round-tripped.
                refused.push(name.as_str());
                report.push(format!("refused {name}: {e} ({})", e.key));
                continue;
            }
        };
        let saved = project::save(&first);
        let second =
            project::open(&saved, &resources).unwrap_or_else(|e| panic!("{name} reopened: {e}"));
        assert!(
            json::same(&first, &second),
            "{name}: reopening the saved file changed the document"
        );
        assert_eq!(
            project::save(&second),
            saved,
            "{name}: a second save wrote different bytes"
        );
        // The saved text parses back to the same values (no lost precision).
        let reparsed: Value = serde_json::from_slice(&saved).unwrap();
        assert!(json::same(&reparsed, &first), "{name}");
        // A history over the opened file starts clean and stays clean after a no-op.
        let mut h = History::new(second, "opened", "", true);
        assert!(!h.commit(reparsed, "params", "") && !h.dirty(), "{name}");
        // For the Studio cross-check (`tests/studio_files.cjs`): what the WebAssembly
        // core hands to JavaScript (compact) and what this crate saves.
        if let Ok(dir) = std::env::var("BIKECRAFT_ROUNDTRIP_DIR") {
            let dir = Path::new(&dir);
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(
                dir.join(format!("{name}.compact")),
                serde_json::to_string(&first).unwrap(),
            )
            .unwrap();
            std::fs::write(dir.join(format!("{name}.saved")), &saved).unwrap();
        }
        opened += 1;
        report.push(format!(
            "ok   {name}: {} bytes, revision {}",
            saved.len(),
            &h.revision()[..12]
        ));
    }
    if let Ok(out) = std::env::var("BIKECRAFT_ROUNDTRIP_REPORT") {
        std::fs::write(out, report.join("\n") + "\n").unwrap();
    }
    assert_eq!(refused, REFUSED, "{}", report.join("\n"));
    assert!(
        opened >= 27,
        "only {opened} example projects opened:\n{}",
        report.join("\n")
    );
}

/// Files saved by today's web Studio (Online build, Chromium: New road, New gravel,
/// and `examples/albarda-m.json` opened and saved) open here and save back
/// byte-identical.
#[test]
fn files_saved_by_studio_open_and_save_identically() {
    let resources = resources();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/studio-saved");
    for name in [
        "studio-road.json",
        "studio-gravel.json",
        "studio-albarda-m.json",
    ] {
        let bytes = std::fs::read(dir.join(name)).unwrap();
        let doc = project::open(&bytes, &resources).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            String::from_utf8(project::save(&doc)).unwrap(),
            String::from_utf8(bytes).unwrap(),
            "{name}"
        );
    }
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn check_beam_parity(name: &str, study: &Value, expected: &Value, resources: &Resources) -> usize {
    let loaded = bikecraft_host::run(
        "beam.document.load",
        serde_json::json!({"study": study}),
        resources,
    )
    .unwrap_or_else(|e| panic!("{name}: {e}"));
    let created = bikecraft_host::run(
        "beam.document.create",
        serde_json::json!({
            "document": &study["reference_assembly"],
            "rear_support": study.get("rear_support"),
        }),
        resources,
    )
    .unwrap_or_else(|e| panic!("{name}: {e}"));
    let plan = bikecraft_host::run(
        "beam.compile",
        serde_json::json!({"study": study}),
        resources,
    )
    .unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut diffs = Vec::new();
    close(&created, &expected["study"], "/create", &mut diffs);
    close(
        &loaded,
        &serde_json::json!({"study":expected["study"],"beam":expected["plan"]["beam"]}),
        "/load",
        &mut diffs,
    );
    // The snapshots pin the plan, while generated metadata uses the workspace version.
    let mut expected_plan = expected["plan"].clone();
    expected_plan["engine_metadata"]["engine"]["version"] = env!("CARGO_PKG_VERSION").into();
    // Commands and array-valued parameters retain their order.
    close(&plan, &expected_plan, "/plan", &mut diffs);
    assert!(diffs.is_empty(), "{name}: {diffs:#?}");
    assert_eq!(
        bikecraft_host::run(
            "beam.document.load",
            serde_json::json!({"study": &loaded["study"]}),
            resources,
        )
        .unwrap(),
        loaded
    );
    plan["commands"].as_array().unwrap().len()
}

#[test]
fn beam_documents_and_plans_match_python() {
    let resources = resources();
    let examples = root().join("examples");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/beam");
    let mut example_count = 0;
    let mut command_count = 0;
    for entry in std::fs::read_dir(&examples).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        if name.contains("beam") && name.ends_with("study.json") {
            command_count += check_beam_parity(
                name,
                &read_json(&path),
                &read_json(&fixtures.join(name)),
                &resources,
            );
            example_count += 1;
        }
    }

    let edges = read_json(&fixtures.join("edges.json"));
    let mut errors = 0;
    for case in edges.as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let mut study = read_json(&examples.join(case["example"].as_str().unwrap()));
        for (pointer, replacement) in case["replace"].as_object().into_iter().flatten() {
            if let Some(value) = study.pointer_mut(pointer) {
                *value = replacement.clone();
            } else {
                let (parent, key) = pointer.rsplit_once('/').unwrap();
                study.pointer_mut(parent).unwrap()[key] = replacement.clone();
            }
        }
        for pointer in case["remove"].as_array().into_iter().flatten() {
            let (parent, key) = pointer.as_str().unwrap().rsplit_once('/').unwrap();
            assert!(study
                .pointer_mut(parent)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(key)
                .is_some());
        }
        if let Some(error) = case["error"].as_str() {
            for result in [
                bikecraft_host::run(
                    "beam.document.load",
                    serde_json::json!({"study": &study}),
                    &resources,
                ),
                bikecraft_host::run(
                    "beam.compile",
                    serde_json::json!({"study": &study}),
                    &resources,
                ),
            ] {
                assert_eq!(result.expect_err(name).message, error, "{name}");
            }
            errors += 1;
        } else {
            command_count += check_beam_parity(
                name,
                &study,
                &read_json(&fixtures.join(format!("{name}.json"))),
                &resources,
            );
        }
    }
    let source = read_json(&examples.join("explicit-beam-study.json"));
    let expected = read_json(&fixtures.join("create-errors.json"));
    let error = bikecraft_host::run(
        "beam.document.create",
        serde_json::json!({
            "document": &source["reference_assembly"]["frame"],
            "rear_support": Value::Null,
        }),
        &resources,
    )
    .unwrap_err();
    assert_eq!(error.message, expected["frame_only"]);
    errors += 1;
    assert_eq!(example_count, 5);
    eprintln!("{example_count} beam examples, 1 valid edge case, {errors} errors, {command_count} commands");
}

#[test]
fn kinematics_study_survives_edits_and_project_save_and_reopen() {
    let resources = resources();
    let fixture = read_json(
        &root().join("crates/bikecraft-core/src/kinematics/fixtures/twin_short_link.json"),
    );
    let document = bikecraft_host::run(
        "project.new",
        serde_json::json!({"preset": "gravel"}),
        &resources,
    )
    .unwrap()["document"]
        .clone();
    let attached = bikecraft_host::run(
        "project.kinematics.apply",
        serde_json::json!({"document": &document, "study": &fixture}),
        &resources,
    )
    .unwrap()["document"]
        .clone();
    let study = &attached["suspension_kinematics"];
    let samples = bikecraft_host::run(
        "kinematics.solve",
        serde_json::json!({"study": study, "sample_count": 3}),
        &resources,
    )
    .unwrap();
    assert_eq!(
        samples["poses"][1],
        bikecraft_host::run(
            "kinematics.pose",
            serde_json::json!({"study": &fixture, "fraction": 0.5}),
            &resources,
        )
        .unwrap()
    );
    assert_eq!(
        bikecraft_host::run(
            "kinematics.solve",
            serde_json::json!({"study": study}),
            &resources
        )
        .unwrap()["poses"]
            .as_array()
            .unwrap()
            .len(),
        101
    );

    let edited = bikecraft_host::run(
        "project.geometry",
        serde_json::json!({
            "document": attached,
            "changes": {"name": "Kinematics round trip"},
        }),
        &resources,
    )
    .unwrap();
    let reopened = project::open(&project::save(&edited["document"]), &resources).unwrap();
    assert_eq!(reopened["suspension_kinematics"], *study);
    assert_eq!(
        reopened["frame"]["geometry"]["name"],
        "Kinematics round trip"
    );

    let assembly_without_study = bikecraft_host::run(
        "project.kinematics.apply",
        serde_json::json!({"document": &reopened, "study": Value::Null}),
        &resources,
    )
    .unwrap();
    assert!(assembly_without_study["document"]
        .get("suspension_kinematics")
        .is_none());
    let mut future = reopened.clone();
    future["suspension_kinematics"]["version"] = serde_json::json!(2);
    assert!(project::open(&project::save(&future), &resources).is_err());
}

/// `run` says what the JSON contract says, code and text, and keeps the refused
/// field's data beside them.
#[test]
fn a_refused_document_keeps_its_code_and_text_and_carries_the_refusal() {
    let resources = resources();
    let new = serde_json::json!({"preset": "gravel", "name": "x"});
    let base = bikecraft_host::run("project.new", new, &resources).unwrap()["document"].clone();
    let payload = serde_json::json!({"document": base, "changes": {"reach": 99999}});
    let request = serde_json::json!({"contract_version": 1, "operation": "project.geometry", "payload": payload.clone()});
    let said = bikecraft_core::execute(&request, &resources)["errors"][0].clone();
    let error = bikecraft_host::run("project.geometry", payload, &resources).unwrap_err();
    assert_eq!(said["code"], error.key.as_str());
    assert_eq!(said["message"], error.message.as_str());
    assert!(error.refusal.is_some(), "{error:?}");
}
