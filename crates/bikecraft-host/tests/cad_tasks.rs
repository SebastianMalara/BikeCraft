//! The STEP tasks on cadrum (#365). The plain tests check analytic results, the
//! output folders and the refusals. The `#[ignore]` test is the local CAD gate's
//! witness (`scripts/verify-cad-local.sh`): it runs every case of
//! `fixtures/cad_tasks/python.json` (made by `make_cad_tasks_fixtures.py` with
//! Python's SolidCraft scripts), compares the results, and reopens every study
//! STEP in SolidCraft and FreeCAD. A missing tool fails.
#![cfg(all(feature = "step", not(target_family = "wasm")))]

use bikecraft_core::Resources;
use bikecraft_host::cad_build::{OutputDirectory, Root};
use bikecraft_host::cad_tasks::{self, YokeChecks};
use bikecraft_host::json::sha256_hex;
use cap_std::{ambient_authority, fs::Dir};
use serde_json::{json, Value};
use std::f64::consts::PI;
use std::path::{Path, PathBuf};

mod support;

fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

fn read(path: &Path) -> Value {
    serde_json::from_slice(
        &std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
    )
    .unwrap()
}

fn catalog() -> Value {
    serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap()
}

fn resources() -> Resources {
    Resources::from_catalog(&catalog()).unwrap()
}

fn fixtures() -> Value {
    read(&repo(
        "crates/bikecraft-host/tests/fixtures/cad_tasks/python.json",
    ))
}

fn step(name: &str) -> Vec<u8> {
    std::fs::read(repo(&format!(
        "crates/bikecraft-host/tests/fixtures/cad_tasks/{name}"
    )))
    .unwrap()
}

/// The inputs of one fixture case.
fn case(name: &str) -> Value {
    fixtures()["cases"][name]["inputs"].clone()
}

fn document(inputs: &Value) -> Value {
    inputs
        .get("document_json")
        .cloned()
        .unwrap_or_else(|| read(&repo(inputs["document"].as_str().unwrap())))
}

/// The asset store files of the repository, as the packaged CLI embeds them.
fn assets(file: &str) -> Option<Vec<u8>> {
    std::fs::read(repo("src/bikecraft/data/assets").join(file)).ok()
}

/// The output root as the MCP server opens it: a directory capability and its path.
fn output(root: &Path) -> OutputDirectory {
    OutputDirectory {
        dir: Dir::open_ambient_dir(root, ambient_authority()).unwrap(),
        path: root.to_owned(),
    }
}

/// Run one fixture case with cadrum, as the registration lane will call it.
fn run(inputs: &Value, root: &Path) -> Result<Value, bikecraft_host::HostError> {
    // Opened only by a task that publishes, as the server does.
    run_into(inputs, &|| Ok(output(root)))
}

fn run_into(inputs: &Value, root: &dyn Root) -> Result<Value, bikecraft_host::HostError> {
    let r = resources();
    let document = document(inputs);
    let data = || step(inputs["step"].as_str().unwrap());
    match inputs["task"].as_str().unwrap() {
        "import_yoke" => cad_tasks::project_task_import_yoke(
            &document,
            &inputs["parameters"],
            &data(),
            &inputs["context"],
            &r,
        ),
        "mount_supplied_yoke" => cad_tasks::project_task_mount_supplied_yoke(
            &document,
            &inputs["parameters"],
            &inputs["target"],
            &data(),
            YokeChecks {
                chainring_id: inputs["chainring_id"].as_str(),
                rear_tire: inputs["check_rear_tire"] == true,
                crank_arms: inputs["check_crank_arms"] == true,
                crank_sweep: inputs["check_crank_sweep"] == true,
                chainstay_crank_sweep: inputs["check_chainstay_crank_sweep"] == true,
            },
            &r,
            root,
        ),
        "mount_supplied_accessory" => cad_tasks::project_task_mount_supplied_accessory(
            &document,
            inputs["kind"].as_str().unwrap(),
            &inputs["parameters"],
            &inputs["target"],
            &data(),
            inputs.get("corridor_check"),
            inputs.get("capsule_check"),
            inputs.get("fastener_check"),
            &r,
            root,
        ),
        "mount_catalog_reference" => cad_tasks::project_task_mount_catalog_reference(
            &document,
            inputs["component_id"].as_str().unwrap(),
            "rear_axle_left",
            &catalog(),
            &assets,
            &r,
            root,
        ),
        task => panic!("{task}"),
    }
}

/// The folder a mount wrote: exactly its files, each matching the report's hashes.
fn checked_folder(report: &Value, files: &[&str]) -> PathBuf {
    let folder = PathBuf::from(report["directory"].as_str().unwrap());
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, files);
    assert_eq!(read(&folder.join("reference-report.json")), *report);
    let artifacts = report["artifacts"].as_object().unwrap();
    assert_eq!(artifacts.len(), files.len() - 1);
    for (name, entry) in artifacts {
        let bytes = std::fs::read(folder.join(name)).unwrap();
        assert_eq!(
            (
                entry["sha256"].as_str().unwrap(),
                entry["bytes"].as_u64().unwrap()
            ),
            (sha256_hex(&bytes).as_str(), bytes.len() as u64)
        );
    }
    folder
}

fn vector(value: &Value) -> Vec<f64> {
    serde_json::from_value(value.clone()).unwrap()
}

fn same(what: &str, a: &Value, b: &Value, tolerance: f64) {
    let (a, b) = (vector(a), vector(b));
    assert!(
        a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| near(*x, *y, tolerance)),
        "{what}: {a:?} vs {b:?}"
    );
}

fn near(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

#[test]
fn import_yoke_measures_the_one_supplied_solid() {
    let inputs = case("import_yoke_passed");
    let report = run(&inputs, Path::new("/nonexistent")).unwrap()["report"].take();
    let evidence = &report["evidence"];
    assert_eq!(
        (
            evidence["status"].as_str(),
            evidence["closed_body_count"].as_u64()
        ),
        (Some("passed"), Some(1))
    );
    assert!(near(
        evidence["volume_mm3"].as_f64().unwrap(),
        (40. * 70. - 30. * 50.) * 8.,
        0.01
    ));
    let size: Vec<f64> = serde_json::from_value(evidence["size_mm"].clone()).unwrap();
    assert!(
        size.iter()
            .zip([40., 70., 8.])
            .all(|(a, b)| near(*a, b, 1e-3)),
        "{size:?}"
    );
    assert_eq!(report["context"], inputs["context"]);
    assert_eq!(report["document_changed"], false);
    let failed = run(&case("import_yoke_failed"), Path::new("/nonexistent")).unwrap();
    assert_eq!(failed["report"]["evidence"]["status"], "failed");

    let r = resources();
    let road = document(&inputs);
    let mut data = step("yoke.step");
    data.push(b' ');
    let corrupted = cad_tasks::project_task_import_yoke(
        &road,
        &inputs["parameters"],
        &data,
        &inputs["context"],
        &r,
    )
    .unwrap_err();
    assert!(corrupted.message.contains("SHA-256"), "{corrupted:?}");
    let external = String::from_utf8(step("yoke.step")).unwrap().replacen(
        "DATA;",
        "DATA;\n#999999=EXTERNAL_SOURCE('external.step');",
        1,
    );
    let mut parameters = inputs["parameters"].clone();
    parameters["metadata"]["sha256"] = json!(sha256_hex(external.as_bytes()));
    let linked = cad_tasks::project_task_import_yoke(
        &road,
        &parameters,
        external.as_bytes(),
        &inputs["context"],
        &r,
    )
    .unwrap_err();
    assert!(linked.message.contains("self-contained"), "{linked:?}");
    let context = json!({"sources": ["x"], "command": "touch marker"});
    assert!(cad_tasks::project_task_import_yoke(
        &road,
        &inputs["parameters"],
        &step("yoke.step"),
        &context,
        &r
    )
    .is_err());
}

#[test]
fn a_supplied_open_shell_is_not_a_closed_solid() {
    // The STEP reader still returns one solid with a volume and the declared box for
    // a shell missing a face; only the topology shows that it is open.
    let inputs = case("import_yoke_passed");
    let text = String::from_utf8(step("yoke.step")).unwrap();
    let shell = text.find("CLOSED_SHELL(").unwrap();
    let end = shell + text[shell..].find("));").unwrap();
    let last = shell + text[shell..end].rfind(",#").unwrap();
    let open = format!("{}{}", &text[..last], &text[end..]);
    let mut parameters = inputs["parameters"].clone();
    parameters["metadata"]["sha256"] = json!(sha256_hex(open.as_bytes()));
    let r = resources();
    let refused = cad_tasks::project_task_import_yoke(
        &document(&inputs),
        &parameters,
        open.as_bytes(),
        &inputs["context"],
        &r,
    )
    .unwrap_err();
    assert_eq!(refused.key, "task_refused");
    assert_eq!(
        refused.message,
        "A yoke import requires one closed STEP solid."
    );
    let root = tempfile::tempdir().unwrap();
    let mount = cad_tasks::project_task_mount_supplied_yoke(
        &document(&inputs),
        &parameters,
        &case("yoke_road")["target"],
        open.as_bytes(),
        YokeChecks::default(),
        &r,
        &output(root.path()),
    )
    .unwrap_err();
    assert_eq!(mount.key, "task_refused");
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
}

#[test]
fn a_yoke_mount_writes_its_study_and_a_refused_one_writes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let inputs = case("yoke_road");
    let report = run(&inputs, root.path()).unwrap();
    let folder = checked_folder(&report, &["reference-report.json", "reference.step"]);
    // The study holds the project's bodies and the yoke, moved by the matrix.
    let solids = bikecraft_cad::step::measure(
        &std::fs::read_to_string(folder.join("reference.step")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        solids.len(),
        report["evidence"]["original_bodies"].as_u64().unwrap() as usize + 1
    );
    let (volume, [low, high]) = solids.last().unwrap();
    assert!(near(*volume, 10400., 0.01));
    // Source origin [10, 5, 2] goes to [-30, -15, 25]; source X runs along +Y and Y along -X.
    let want = [
        [-30. - 30., -15. - 10., 25. - 6.],
        [-30. + 40., -15. + 30., 25. + 2.],
    ];
    assert!(
        low.iter()
            .chain(high)
            .zip(want.iter().flatten())
            .all(|(a, b)| near(*a, *b, 1e-6)),
        "{low:?} {high:?}"
    );

    let mut bad = inputs.clone();
    bad["parameters"]["expected_size_mm"] = json!([39, 70, 8]);
    let refused = run(&bad, root.path()).unwrap_err();
    assert_eq!(
        refused.message,
        "The supplied yoke dimensions exceed the declared tolerance."
    );
    let r = resources();
    let road = document(&inputs);
    let drivetrain = YokeChecks {
        crank_sweep: true,
        ..Default::default()
    };
    assert!(cad_tasks::project_task_mount_supplied_yoke(
        &road,
        &inputs["parameters"],
        &inputs["target"],
        &step("yoke.step"),
        drivetrain,
        &r,
        &output(root.path())
    )
    .is_err());
    let tire = YokeChecks {
        rear_tire: true,
        ..Default::default()
    };
    let frame_only = cad_tasks::project_task_mount_supplied_yoke(
        &road,
        &inputs["parameters"],
        &inputs["target"],
        &step("yoke.step"),
        tire,
        &r,
        &output(root.path()),
    )
    .unwrap_err();
    assert_eq!(
        frame_only.message,
        "A rear tire clearance check requires an assembly."
    );
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
}

#[test]
fn a_mount_studies_a_frame_with_seat_sleeves_as_bodies() {
    let root = tempfile::tempdir().unwrap();
    let inputs = case("yoke_road");
    let mut sleeved = document(&inputs);
    sleeved["geometry"]["seat_sleeve"] =
        json!({"length_mm": 60, "wall_mm": 1, "setback_mm": 10, "radial_gap_mm": 0});
    // The plan builds the sleeve, so nothing is left out of the study.
    let plan =
        bikecraft_host::cad_build::project_cad_plan(json!({"document": sleeved}), &resources())
            .unwrap();
    assert!(plan
        .get("omitted")
        .is_none_or(|omitted| omitted == &json!([])));
    assert!(plan["bodies"]
        .as_array()
        .unwrap()
        .iter()
        .any(|body| body["name"] == "seat_sleeve"));
    let mut with_sleeve = inputs.clone();
    with_sleeve["document_json"] = sleeved;
    let result = run(&with_sleeve, root.path()).unwrap();
    let folder = PathBuf::from(result["directory"].as_str().unwrap());
    let step = std::fs::read_to_string(folder.join("reference.step")).unwrap();
    assert!(
        step.contains("'seat_sleeve'"),
        "the study keeps the sleeve body"
    );
    // The accessory mount goes through the same `mount`.
    let mut cage = case("cage_corridor_separated");
    let mut cage_document = document(&cage);
    cage_document["frame"]["geometry"]["seat_sleeve"] =
        with_sleeve["document_json"]["geometry"]["seat_sleeve"].clone();
    cage["document_json"] = cage_document;
    run(&cage, root.path()).unwrap();
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 2);
}

#[test]
fn task_failures_carry_the_task_keys() {
    let dir = tempfile::tempdir().unwrap();
    let inputs = case("yoke_road");
    // An output root that cannot be opened is a failed task, not the writer's key.
    let unopened = || -> Result<OutputDirectory, _> {
        Err(bikecraft_host::HostError::new("build_failed", "no root"))
    };
    assert_eq!(run_into(&inputs, &unopened).unwrap_err().key, "task_failed");
    // So is a folder the writer cannot create; nothing is left behind.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let sealed = dir.path().join("sealed");
        std::fs::create_dir(&sealed).unwrap();
        std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o500)).unwrap();
        // A user who may write regardless of the mode (root) cannot show the failure.
        if std::fs::File::create(sealed.join("probe")).is_err() {
            let error = run(&inputs, &sealed).unwrap_err();
            assert_eq!(error.key, "task_failed");
            assert_eq!(error.message, "Could not write the build files.");
            assert_eq!(std::fs::read_dir(&sealed).unwrap().count(), 0);
        }
        std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::remove_dir(&sealed).unwrap();
    }
    // The core rejects the document: a refused task, not the core's own key.
    let mut bad = inputs.clone();
    bad["document_json"] = json!({"kind": "nonsense"});
    let rejected = run(&bad, dir.path()).unwrap_err();
    assert_eq!(rejected.key, "task_refused", "{rejected:?}");
    // The explicit refusals.
    let mut wrong_size = inputs.clone();
    wrong_size["parameters"]["expected_size_mm"] = json!([39, 70, 8]);
    assert_eq!(
        run(&wrong_size, dir.path()).unwrap_err().key,
        "task_refused"
    );
    let drivetrain = YokeChecks {
        crank_sweep: true,
        ..Default::default()
    };
    let refused = cad_tasks::project_task_mount_supplied_yoke(
        &document(&inputs),
        &inputs["parameters"],
        &inputs["target"],
        &step("yoke.step"),
        drivetrain,
        &resources(),
        &output(dir.path()),
    )
    .unwrap_err();
    assert_eq!(refused.key, "task_refused");
    let mut other = case("catalog_reference");
    other["component_id"] = json!("nothing");
    assert_eq!(run(&other, dir.path()).unwrap_err().key, "task_refused");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn a_datum_rounded_within_the_contract_is_placed_by_a_corrected_basis() {
    // The datum check and the core placement accept axes off by 1e-6; a target X axis
    // of 1.0000001 must not pass them and then fail in the kernel.
    let root = tempfile::tempdir().unwrap();
    let mut inputs = case("yoke_road");
    inputs["target"]["x_axis"] = json!([1.0000001, 0, 0]);
    inputs["target"]["y_axis"] = json!([0, 1, 0]);
    // A distant source origin: a translation left over from the uncorrected rotation
    // would put the datum 1e-7 × 10 000 mm = 1e-3 mm off its target.
    inputs["parameters"]["metadata"]["datum"]["origin_mm"] = json!([10000, 0, 0]);
    let report = run(&inputs, root.path()).unwrap();
    let matrix: Vec<f64> = serde_json::from_value(report["matrix_row_major_3x4"].clone()).unwrap();
    let rows: Vec<[f64; 3]> = (0..3)
        .map(|i| [matrix[4 * i], matrix[4 * i + 1], matrix[4 * i + 2]])
        .collect();
    for (i, a) in rows.iter().enumerate() {
        for (j, b) in rows.iter().enumerate() {
            let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
            assert!(near(dot, f64::from(u8::from(i == j)), 1e-12), "{rows:?}");
        }
    }
    // The declared source origin lands on the target origin, and the nested placement
    // report is the applied matrix, not the core's uncorrected one.
    let landed: Vec<f64> = (0..3)
        .map(|i| rows[i][0] * 10000. + matrix[4 * i + 3])
        .collect();
    for (a, b) in landed.iter().zip([-30., -15., 25.]) {
        assert!(near(*a, b, 1e-9), "{landed:?}");
    }
    let nested: Vec<Vec<f64>> =
        serde_json::from_value(report["placement"]["matrix4x4"].clone()).unwrap();
    for i in 0..3 {
        assert_eq!(nested[i], matrix[4 * i..4 * i + 4], "row {i}");
    }
    assert_eq!(nested[3], [0., 0., 0., 1.]);
    let translation: Vec<f64> =
        serde_json::from_value(report["placement"]["transform"]["translation_mm"].clone()).unwrap();
    assert_eq!(translation, [matrix[3], matrix[7], matrix[11]]);
    // The study STEP holds the yoke where the corrected matrix puts it.
    let folder = PathBuf::from(report["directory"].as_str().unwrap());
    let solids = bikecraft_cad::step::measure(
        &std::fs::read_to_string(folder.join("reference.step")).unwrap(),
    )
    .unwrap();
    let (volume, [low, high]) = solids.last().unwrap();
    assert!(near(*volume, 10400., 0.01));
    let source = [[0., -35., -4.], [40., 35., 4.]];
    let moved = |p: [f64; 3]| -> [f64; 3] {
        std::array::from_fn(|i| (0..3).map(|j| rows[i][j] * p[j]).sum::<f64>() + matrix[4 * i + 3])
    };
    let (a, b) = (moved(source[0]), moved(source[1]));
    for i in 0..3 {
        assert!(near(low[i], a[i].min(b[i]), 1e-3) && near(high[i], a[i].max(b[i]), 1e-3));
    }
}

/// The study STEP holds a body of this name, so a client can resolve a `reference_body`.
fn assert_study_has_body(report: &Value, name: &str) {
    let step = std::fs::read_to_string(report["step"].as_str().unwrap()).unwrap();
    assert!(
        step.contains(&format!("'{name}'")),
        "no body {name} in the study STEP"
    );
}

#[test]
fn the_drivetrain_checks_name_the_modelled_arms_and_refuse_what_python_refuses() {
    let root = tempfile::tempdir().unwrap();
    let report = run(&case("yoke_drivetrain_overlap"), root.path()).unwrap();
    let evidence = &report["evidence"];
    // The arms are the plan's own drivetrain bodies, checked at the saved phase.
    for side in ["left", "right"] {
        assert_eq!(
            evidence["crank_arm_clearance"]["sides"][side]["envelope_body"],
            format!("drivetrain_crank_{side}")
        );
    }
    assert!(evidence["crank_arm_clearance"]["phase_deg"].is_number());
    assert_eq!(evidence["crank_sweep_clearance"]["rotation_deg"], 360);
    assert_eq!(
        evidence["chainring_envelope"]["envelope"]["id"],
        "chainring_0_outer"
    );
    // Every refusal is Python's, before anything is built or written.
    let inputs = case("yoke_drivetrain_overlap");
    let r = resources();
    let refuse = |document: &Value, checks: YokeChecks| {
        let error = cad_tasks::project_task_mount_supplied_yoke(
            document,
            &inputs["parameters"],
            &inputs["target"],
            &step("yoke.step"),
            checks,
            &r,
            &output(root.path()),
        )
        .unwrap_err();
        assert_eq!(error.key, "task_refused");
        error.message
    };
    let sweep = YokeChecks {
        crank_sweep: true,
        ..Default::default()
    };
    let road = document(&case("yoke_road"));
    assert_eq!(
        refuse(&road, sweep),
        "A crank arm clearance check requires an assembly."
    );
    let ring = YokeChecks {
        chainring_id: Some("chainring_0_outer"),
        ..Default::default()
    };
    assert_eq!(
        refuse(&road, ring),
        "A chainring envelope requires an assembly."
    );
    let bare = document(&case("yoke_assembly"));
    assert_eq!(
        refuse(&bare, sweep),
        "A crank arm clearance check requires an installed drivetrain."
    );
    let drive = document(&inputs);
    let unknown = YokeChecks {
        chainring_id: Some("chainring_1_outer"),
        ..Default::default()
    };
    assert_eq!(
        refuse(&drive, unknown),
        "The requested chainring has no declared outer envelope."
    );
    // Only a declared outer diameter gives a chainring an envelope, and only a chainring.
    let cog = YokeChecks {
        chainring_id: Some("cog_0"),
        ..Default::default()
    };
    assert_eq!(
        refuse(&drive, cog),
        "The requested chainring has no declared outer envelope."
    );
    // The gravel project has a drivetrain but no explicit rear triangle.
    let gravel = read(&repo("examples/gravel-drivetrain.json"));
    let stays = YokeChecks {
        chainstay_crank_sweep: true,
        ..Default::default()
    };
    assert_eq!(
        refuse(&gravel, stays),
        "A chainstay crank sweep requires an explicit rear triangle."
    );
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
}

#[test]
fn the_rear_tire_check_separates_or_overlaps_the_yoke() {
    let root = tempfile::tempdir().unwrap();
    let separated = run(&case("yoke_tire_separated"), root.path()).unwrap();
    let tire = &separated["evidence"]["rear_tire_clearance"];
    // Python's external names: the rear tire as `wheel_rear_tire`, the reference as the
    // body named in the study STEP.
    assert_eq!(
        (
            tire["status"].as_str(),
            tire["envelope_body"].as_str(),
            tire["reference_body"].as_str()
        ),
        (
            Some("separated"),
            Some("wheel_rear_tire"),
            Some("Supplied_yoke_reference")
        )
    );
    assert_study_has_body(&separated, "Supplied_yoke_reference");
    let overlap = run(&case("yoke_tire_overlap"), root.path()).unwrap();
    assert_eq!(
        overlap["evidence"]["rear_tire_clearance"]["status"],
        "envelope_overlap"
    );
}

#[test]
fn accessory_checks_match_the_analytic_cage_witnesses() {
    let root = tempfile::tempdir().unwrap();
    let overlap = run(&case("cage_corridor_overlap"), root.path()).unwrap();
    let folder = checked_folder(
        &overlap,
        &["reference-report.json", "reference.step", "source.step"],
    );
    assert_eq!(
        std::fs::read(folder.join("source.step")).unwrap(),
        step("cage.step")
    );
    let corridor = &overlap["evidence"]["boss_cylinder_clearance"];
    assert_eq!(
        (
            corridor["status"].as_str(),
            corridor["mount_id"].as_str(),
            corridor["boss_index"].as_u64()
        ),
        (Some("envelope_overlap"), Some("water"), Some(1))
    );
    assert!(near(
        corridor["cylinder"]["length_mm"].as_f64().unwrap(),
        40.,
        1e-9
    ));
    assert_eq!(corridor["reference_body"], "Supplied_cage_reference");
    assert_study_has_body(&overlap, "Supplied_cage_reference");

    let separated = run(&case("cage_corridor_separated"), root.path()).unwrap();
    assert_eq!(
        separated["evidence"]["boss_cylinder_clearance"]["status"],
        "separated"
    );
    let fastener = &separated["evidence"]["boss_fastener_clearance"];
    for phase in ["seated", "insertion_sweep"] {
        assert_eq!(
            fastener[phase]["parts"].as_object().unwrap().len(),
            2,
            "{fastener}"
        );
        assert_ne!(fastener[phase]["status"], "unknown", "{fastener}");
    }

    // A cage side beyond the cylinder end crosses the end cap: cap height 1.5, radius 2.
    let cap = run(&case("cage_capsule_cap"), root.path()).unwrap();
    let capsule = &cap["evidence"]["boss_capsule_clearance"];
    assert_eq!(capsule["status"], "envelope_overlap");
    assert_eq!(capsule["parts"]["cylinder"]["status"], "separated");
    assert!(
        near(
            capsule["parts"]["cylinder"]["distance_mm"]
                .as_f64()
                .unwrap(),
            0.5,
            1e-3
        ),
        "{capsule}"
    );
    assert_eq!(capsule["parts"]["start_sphere"]["status"], "separated");
    let cap_volume = PI * 1.5f64.powi(2) * (2. - 1.5 / 3.);
    assert!(
        near(
            capsule["parts"]["end_sphere"]["overlap_volume_mm3"]
                .as_f64()
                .unwrap(),
            cap_volume,
            0.02
        ),
        "{capsule}"
    );
    assert!(capsule.get("overlap_volume_mm3").is_none());
    let apart = run(&case("cage_capsule_separated"), root.path()).unwrap();
    let capsule = &apart["evidence"]["boss_capsule_clearance"];
    assert_eq!(capsule["status"], "separated");
    assert!(
        near(capsule["distance_mm"].as_f64().unwrap(), 9., 1e-3),
        "{capsule}"
    );

    let mut both = case("cage_capsule_cap");
    both["corridor_check"] = both["capsule_check"].clone();
    assert!(run(&both, root.path())
        .unwrap_err()
        .message
        .contains("either"));
    let mut other_boss = case("cage_corridor_separated");
    other_boss["fastener_check"]["boss_index"] = json!(2);
    assert_eq!(
        run(&other_boss, root.path()).unwrap_err().message,
        "Tool and fastener checks must target the same boss."
    );
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 4);
}

#[test]
fn a_fastener_too_small_for_the_kernel_is_unknown_not_a_crash() {
    // 1e-200 mm passes the input range (> 0) but underflows OCCT's direction vector;
    // a C++ exception there would abort the host process.
    let root = tempfile::tempdir().unwrap();
    let mut inputs = case("cage_corridor_separated");
    inputs["fastener_check"]["head_height_mm"] = json!(1e-200);
    let report = run(&inputs, root.path()).unwrap();
    let fastener = &report["evidence"]["boss_fastener_clearance"];
    // The seated head is 1e-200 mm long; the sweep adds the travel, so it is buildable.
    assert_eq!(fastener["seated"]["status"], "unknown", "{fastener}");
    assert_eq!(fastener["seated"]["parts"]["head"]["status"], "unknown");
    assert_eq!(fastener["seated"]["parts"]["shank"]["status"], "separated");
    assert_eq!(fastener["insertion_sweep"]["status"], "separated");
}

#[test]
fn the_catalog_reference_carries_its_licence_and_refuses_other_ids() {
    let root = tempfile::tempdir().unwrap();
    let inputs = case("catalog_reference");
    let report = run(&inputs, root.path()).unwrap();
    let folder = checked_folder(
        &report,
        &["LICENSE.txt", "reference-report.json", "reference.step"],
    );
    assert_eq!(
        std::fs::read(folder.join("LICENSE.txt")).unwrap(),
        std::fs::read(repo(
            "src/bikecraft/data/assets/openframe-dl0009-v02/LICENSE.txt"
        ))
        .unwrap()
    );
    assert_eq!(report["component"]["id"], "openframe-dl0009-v02");
    let mut outside = inputs.clone();
    outside["component_id"] = json!("../outside");
    assert!(run(&outside, root.path()).is_err());
    let r = resources();
    assert!(cad_tasks::project_task_mount_catalog_reference(
        &document(&inputs),
        "openframe-dl0009-v02",
        "front",
        &catalog(),
        &assets,
        &r,
        &output(root.path())
    )
    .is_err());
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
}

#[test]
fn the_placement_residual_is_measured_from_the_applied_matrix() {
    // A rounded target axis makes the mount correct the core's rotation and recompute its
    // translation. With a source origin 1e6 mm away and a target with fine digits, the f64 sums
    // do not cancel exactly, so a residual reported as a constant 0 is wrong; the reported one must be the measured distance
    // of the landed source origin from the target point (target origin plus offset).
    let root = tempfile::tempdir().unwrap();
    let mut inputs = case("yoke_road");
    let (c, s) = (0.6_f64, 0.8_f64);
    inputs["target"]["x_axis"] = json!([c * 1.0000001, s * 1.0000001, 0]);
    inputs["target"]["y_axis"] = json!([-s, c, 0]);
    inputs["parameters"]["metadata"]["datum"]["origin_mm"] = json!([1.0e6, -7.3e5, 3.1e5]);
    inputs["target"]["origin_mm"] = json!([-30.123456789012, -15.987654321098, 25.456789012345]);
    let report = run(&inputs, root.path()).unwrap();
    let matrix: Vec<f64> = serde_json::from_value(report["matrix_row_major_3x4"].clone()).unwrap();
    let origin = [1.0e6, -7.3e5, 3.1e5];
    let target: [f64; 3] = serde_json::from_value(inputs["target"]["origin_mm"].clone()).unwrap();
    let z: [f64; 3] = serde_json::from_value(inputs["target"]["z_axis"].clone()).unwrap();
    let offset = report["placement"]["offset_mm"].as_f64().unwrap();
    let residual = (0..3)
        .map(|i| {
            let landed =
                (0..3).map(|j| matrix[4 * i + j] * origin[j]).sum::<f64>() + matrix[4 * i + 3];
            (landed - (target[i] + offset * z[i])).powi(2)
        })
        .sum::<f64>()
        .sqrt();
    let reported = report["placement"]["origin_residual_mm"].as_f64().unwrap();
    assert!(reported > 0., "{reported} is not a measurement");
    assert!(near(reported, residual, 1e-12), "{reported} vs {residual}");
    // It stays far below the 1e-3 mm the uncorrected translation would leave.
    assert!(reported < 1e-6, "{reported}");
}

/// The authorised folder handle a section check reads a bundle through.
fn dir(path: &Path) -> Dir {
    Dir::open_ambient_dir(path, ambient_authority()).unwrap()
}

/// A Rust build folder of a recorded tube spec.
fn tube_bundle(root: &Path, spec: &Value) -> PathBuf {
    let built =
        bikecraft_host::cad_build::frame_build(spec, false, &resources(), &output(root)).unwrap();
    PathBuf::from(built["directory"].as_str().unwrap())
}

/// The sections of a recorded `tube_interior` case, as Rust checks them from its own
/// build, against Python's witnesses of the same spec.
fn sections_match_python(name: &str, inputs: &Value, python: &Value, root: &Path) {
    let folder = tube_bundle(root, &inputs["spec"]);
    let role = inputs["role"].as_str().unwrap();
    for (fraction, theirs) in inputs["fractions"]
        .as_array()
        .unwrap()
        .iter()
        .zip(python["witnesses"].as_array().unwrap())
    {
        let ours = cad_tasks::tube_interior_check(&dir(&folder), role, fraction.as_f64().unwrap())
            .unwrap();
        assert!(
            near(
                ours["station_mm"].as_f64().unwrap(),
                theirs["station_mm"].as_f64().unwrap(),
                1e-6
            ),
            "{name} {fraction}"
        );
        same(
            &format!("{name} {fraction} centre"),
            &ours["center_mm"],
            &theirs["center_mm"],
            1e-6,
        );
        for half in ["left", "right"] {
            let (a, b) = (&ours["step"][half], &theirs["step"][half]);
            for key in ["inner_radius_mm", "outer_radius_mm", "wall_mm"] {
                assert!(
                    near(a[key].as_f64().unwrap(), b[key].as_f64().unwrap(), 1e-6),
                    "{name} {fraction} {half} {key}"
                );
            }
            let (x, y) = (
                a["measured_face_area_mm2"].as_f64().unwrap(),
                b["measured_face_area_mm2"].as_f64().unwrap(),
            );
            assert!(
                (x - y).abs() <= 1e-4 * y,
                "{name} {fraction} {half} area {x} vs {y}"
            );
        }
    }
    let fractions: Vec<f64> = vector(&inputs["fractions"]);
    let stations =
        cad_tasks::tube_interior_check_stations(&dir(&folder), role, &fractions).unwrap();
    let statuses: Vec<&Value> = stations["stations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["status"])
        .collect();
    assert_eq!(
        statuses,
        python["stations"]
            .as_array()
            .unwrap()
            .iter()
            .collect::<Vec<_>>(),
        "{name}"
    );
    eprintln!("{name:<26} {} sections match Python", fractions.len());
}

#[test]
fn a_section_check_reads_the_opened_folder_when_its_path_is_swapped() {
    // Another process replaces the authorised folder by another bundle after it was opened:
    // the check must still read the folder it was handed, not what the path now names.
    let root = tempfile::tempdir().unwrap();
    let folder = tube_bundle(root.path(), &case("tube_interior")["spec"]);
    let handle = dir(&folder);
    let before = cad_tasks::tube_interior_check(&handle, "top_tube", 0.5).unwrap();

    let other_root = tempfile::tempdir().unwrap();
    let mut spec = case("tube_interior")["spec"].clone();
    spec["tube_overrides"]["top_tube"]["stations"][1]["wall_mm"] = json!(0.9);
    let other = bikecraft_host::cad_build::frame_build(
        &spec,
        false,
        &resources(),
        &output(other_root.path()),
    )
    .unwrap();
    let moved = root.path().join("moved");
    std::fs::rename(&folder, &moved).unwrap();
    std::fs::rename(other["directory"].as_str().unwrap(), &folder).unwrap();

    let after = cad_tasks::tube_interior_check(&handle, "top_tube", 0.5).unwrap();
    assert_eq!(after, before);
    // The swapped-in bundle is a different, valid one: reading by path would differ.
    let swapped = cad_tasks::tube_interior_check(&dir(&folder), "top_tube", 0.5).unwrap();
    assert_ne!(
        swapped["source_manifest_sha256"],
        before["source_manifest_sha256"]
    );
}

#[cfg(unix)]
#[test]
fn a_section_check_does_not_follow_a_swapped_artifact_or_read_a_huge_manifest() {
    let root = tempfile::tempdir().unwrap();
    let folder = tube_bundle(root.path(), &case("tube_interior")["spec"]);
    // An artifact replaced by a symlink to a file with the same bytes is not read.
    let step = folder.join("frame.step");
    std::fs::copy(&step, folder.join("copy.step")).unwrap();
    std::fs::remove_file(&step).unwrap();
    std::os::unix::fs::symlink("copy.step", &step).unwrap();
    let linked = cad_tasks::tube_interior_check(&dir(&folder), "top_tube", 0.5).unwrap_err();
    assert!(linked.message.contains("unreadable artifact"), "{linked:?}");
    // A manifest that lists more files than the build wrote (hard links to one big file
    // would each be kept in memory) is refused before any is read.
    let folder = tube_bundle(root.path(), &case("tube_interior")["spec"]);
    std::fs::hard_link(folder.join("frame.step"), folder.join("again.step")).unwrap();
    let path = folder.join("manifest.json");
    let mut manifest: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    manifest["artifacts"]["again.step"] = manifest["artifacts"]["frame.step"].clone();
    std::fs::write(&path, manifest.to_string()).unwrap();
    let extra = cad_tasks::tube_interior_check(&dir(&folder), "top_tube", 0.5).unwrap_err();
    assert!(extra.message.contains("unexpected artifact"), "{extra:?}");
    // An artifact replaced by a FIFO is refused, not waited on (checked on a thread: a
    // reader that blocks would otherwise hang the test run).
    let folder = tube_bundle(root.path(), &case("tube_interior")["spec"]);
    let step = folder.join("frame.step");
    std::fs::remove_file(&step).unwrap();
    assert!(std::process::Command::new("mkfifo")
        .arg(&step)
        .status()
        .unwrap()
        .success());
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(cad_tasks::tube_interior_check(
            &dir(&folder),
            "top_tube",
            0.5,
        ));
    });
    let piped = receiver
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("the check waited on a FIFO")
        .unwrap_err();
    assert!(piped.message.contains("unreadable artifact"), "{piped:?}");
    // A manifest over the size limit is refused without being read whole.
    let folder = tube_bundle(root.path(), &case("tube_interior")["spec"]);
    std::fs::write(folder.join("manifest.json"), vec![b' '; (1 << 20) + 1]).unwrap();
    let huge = cad_tasks::tube_interior_check(&dir(&folder), "top_tube", 0.5).unwrap_err();
    assert!(
        huge.message.contains("Invalid or incompatible CAD bundle"),
        "{huge:?}"
    );
}

#[test]
fn tube_sections_match_the_stock_and_leave_the_bundle_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let folder = tube_bundle(root.path(), &case("tube_interior")["spec"]);
    let hashes = || -> Vec<String> {
        let mut files: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        files
            .iter()
            .map(|p| sha256_hex(&std::fs::read(p).unwrap()))
            .collect()
    };
    let before = hashes();
    assert_eq!(
        cad_tasks::tube_interior_check(&dir(&folder), "top_tube", 0.5).unwrap()["body"],
        "top_tube"
    );
    for fraction in [0.25, 0.75] {
        let report = cad_tasks::tube_interior_check(&dir(&folder), "top_tube", fraction).unwrap();
        // Independent stock coordinate: trimmed 20 mm, outer 32 → 56 mm, wall 1.2 → 0.8 → 1.4 mm.
        let length = report["station_mm"].as_f64().unwrap() / fraction;
        let s = 20. + length * fraction;
        let wall = if s <= 300. {
            1.2 - 0.4 * s / 300.
        } else {
            0.8 + 0.6 * (s - 300.) / 600.
        };
        let outer = (32. + 8. * s / 300.) / 2.;
        for half in ["left", "right"] {
            let row = &report["step"][half];
            assert!(near(row["wall_mm"].as_f64().unwrap(), wall, 1e-7), "{row}");
            assert!(
                near(row["outer_radius_mm"].as_f64().unwrap(), outer, 1e-7),
                "{row}"
            );
            assert!(
                near(
                    row["measured_outer_radius_mm"].as_f64().unwrap(),
                    outer,
                    1e-3
                ),
                "{row}"
            );
            assert_eq!(row["passed"], true);
        }
    }
    let stations =
        cad_tasks::tube_interior_check_stations(&dir(&folder), "top_tube", &[0.25, 0.5, 0.75])
            .unwrap();
    assert!(
        stations["stations"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["status"] == "verified"),
        "{stations}"
    );
    assert_eq!(hashes(), before);

    for (role, fractions) in [
        ("other", vec![0.5]),
        ("top_tube", vec![0.]),
        ("top_tube", vec![0.5, 0.5]),
        ("top_tube", vec![]),
    ] {
        let refused =
            cad_tasks::tube_interior_check_stations(&dir(&folder), role, &fractions).unwrap_err();
        assert_eq!(refused.key, "invalid_section", "{role} {fractions:?}");
    }
    let plain = cad_tasks::tube_interior_check(&dir(&folder), "down_tube", 0.5).unwrap_err();
    assert_eq!(
        plain.message,
        "Requires an uncut straight tapered round custom tube"
    );
    std::fs::write(folder.join("frame.step"), b"altered").unwrap();
    let tampered = cad_tasks::tube_interior_check(&dir(&folder), "top_tube", 0.5).unwrap_err();
    assert!(tampered.message.contains("integrity"), "{tampered:?}");
    assert!(
        cad_tasks::tube_interior_check(&dir(root.path()), "top_tube", 0.5)
            .unwrap_err()
            .message
            .contains("Invalid or incompatible")
    );
}

/// Python's recorded number of bodies in each study is the Rust baseline plus the
/// reference; a mount that consistently drops a baseline body is caught here and
/// by the gate, which compares the reopened files with the same recorded count.
#[test]
fn every_study_holds_the_bodies_python_recorded() {
    let root = tempfile::tempdir().unwrap();
    for (name, case) in fixtures()["cases"].as_object().unwrap() {
        let task = case["inputs"]["task"].as_str().unwrap();
        if !task.starts_with("mount_") {
            continue;
        }
        let ours = run(&case["inputs"], root.path()).unwrap();
        let count = ours["evidence"]["original_bodies"].as_u64().unwrap() + 1;
        assert_eq!(Some(count), case["python"]["body_count"].as_u64(), "{name}");
    }
}

/// The CAD gate: every case matches Python's SolidCraft scripts, and SolidCraft
/// and FreeCAD reopen every study STEP.
mod gate {
    use super::support::{self, close, freecad_open, solidcraft_eval};
    use super::*;

    /// The fields and parts Python reports must be there, and nothing besides:
    /// statuses equal; overlap volumes within 0.02 mm³ or 0.1 %; distances within 1 µm.
    /// Body names are not compared (the envelope names differ by design; see the
    /// rear tire check).
    fn same_clearance(what: &str, ours: &Value, python: &Value) {
        let (Value::Object(a), Value::Object(b)) = (ours, python) else {
            panic!("{what}: not both objects: {ours} vs {python}");
        };
        let pair = |key: &str| match (a.get(key), b.get(key)) {
            (Some(x), Some(y)) => Some((x, y)),
            (None, None) => None,
            (x, y) => panic!("{what}: `{key}` is in only one result: ours {x:?}, Python {y:?}"),
        };
        if let Some((x, y)) = pair("status") {
            assert_eq!(x, y, "{what}");
        }
        if let Some((x, y)) = pair("overlap_volume_mm3") {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            assert!(
                near(x, y, 0.02f64.max(1e-3 * y)),
                "{what}: overlap {x} vs {y}"
            );
        }
        if let Some((x, y)) = pair("distance_mm") {
            assert!(
                near(x.as_f64().unwrap(), y.as_f64().unwrap(), 1e-3),
                "{what}: distance {x} vs {y}"
            );
        }
        for key in [
            "sides",
            "left",
            "right",
            "rear_chain_left",
            "rear_chain_drive",
            "parts",
            "seated",
            "insertion_sweep",
            "head",
            "shank",
            "cylinder",
            "start_sphere",
            "end_sphere",
        ] {
            if let Some((x, y)) = pair(key) {
                same_clearance(&format!("{what}.{key}"), x, y);
            }
        }
    }

    /// The clearance objects a case asks for, by its inputs.
    fn requested(inputs: &Value) -> Vec<&'static str> {
        let mut keys = Vec::new();
        for (input, key) in [
            ("check_rear_tire", "rear_tire_clearance"),
            ("chainring_id", "chainring_envelope"),
            ("check_crank_arms", "crank_arm_clearance"),
            ("check_crank_sweep", "crank_sweep_clearance"),
            (
                "check_chainstay_crank_sweep",
                "chainstay_crank_sweep_clearance",
            ),
            ("corridor_check", "boss_cylinder_clearance"),
            ("capsule_check", "boss_capsule_clearance"),
            ("fastener_check", "boss_fastener_clearance"),
        ] {
            if inputs
                .get(input)
                .is_some_and(|v| !v.is_null() && *v != false)
            {
                keys.push(key);
            }
        }
        keys
    }

    /// One classified result: a status, and the number that status promises.
    fn outcome(what: &str, value: &Value) {
        let status = value["status"]
            .as_str()
            .unwrap_or_else(|| panic!("{what}: no status in {value}"));
        let number = |key: &str| {
            assert!(
                value[key].as_f64().is_some(),
                "{what}: {status} without {key}"
            );
        };
        match status {
            "separated" | "contact_or_near" => number("distance_mm"),
            // A result made of parts has the parts' overlaps, not one of its own.
            "envelope_overlap" if value.get("parts").is_some() => {}
            "envelope_overlap" => number("overlap_volume_mm3"),
            other => panic!("{what}: unexpected status {other}"),
        }
    }

    /// The structure each requested clearance must have, in Python's record and in ours.
    fn require(what: &str, key: &str, evidence: &Value) {
        let what = format!("{what} {key}");
        let Some(clearance) = evidence.get(key).filter(|v| v.is_object()) else {
            panic!("{what}: missing");
        };
        let parts = |names: &[&str], value: &Value| {
            for name in names {
                outcome(&format!("{what}.{name}"), &value["parts"][name]);
            }
        };
        match key {
            "rear_tire_clearance" | "boss_cylinder_clearance" | "chainring_envelope" => {
                outcome(&what, clearance)
            }
            "crank_arm_clearance" | "crank_sweep_clearance" => {
                for side in ["left", "right"] {
                    outcome(&format!("{what}.{side}"), &clearance["sides"][side]);
                }
            }
            "chainstay_crank_sweep_clearance" => {
                for side in ["left", "right"] {
                    for stay in ["rear_chain_left", "rear_chain_drive"] {
                        outcome(
                            &format!("{what}.{side}.{stay}"),
                            &clearance["sides"][side][stay],
                        );
                    }
                }
            }
            "boss_capsule_clearance" => {
                outcome(&what, clearance);
                parts(&["cylinder", "start_sphere", "end_sphere"], clearance);
            }
            "boss_fastener_clearance" => {
                for phase in ["seated", "insertion_sweep"] {
                    outcome(&format!("{what}.{phase}"), &clearance[phase]);
                    parts(&["head", "shank"], &clearance[phase]);
                }
            }
            _ => unreachable!("{key}"),
        }
    }

    /// Every clearance the case requests is in both records with its full structure,
    /// has the same fields and parts in both, and we report none Python does not.
    pub(super) fn clearances(name: &str, inputs: &Value, ours: &Value, python: &Value) {
        let evidence = ours["evidence"].as_object().unwrap();
        let theirs = python["evidence"].as_object().unwrap();
        let wanted = requested(inputs);
        for key in &wanted {
            require(&format!("{name} (ours)"), key, &ours["evidence"]);
            require(&format!("{name} (Python)"), key, &python["evidence"]);
        }
        for (key, theirs) in theirs {
            if theirs.is_object() {
                let ours = evidence
                    .get(key)
                    .unwrap_or_else(|| panic!("{name}: no {key} in our evidence"));
                same_clearance(&format!("{name} {key}"), ours, theirs);
            }
        }
        // A clearance nobody asked for, or only we report, would be unchecked evidence.
        for key in evidence.keys().filter(|k| k.ends_with("_clearance")) {
            assert!(theirs.contains_key(key), "{name}: Python has no {key}");
            assert!(
                wanted.contains(&key.as_str()),
                "{name}: {key} not requested"
            );
        }
    }

    /// Every mount case of the fixture, run with cadrum: name, inputs, ours, Python.
    fn mounts() -> Vec<(String, Value, Value, Value)> {
        let root = tempfile::tempdir().unwrap();
        fixtures()["cases"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(_, c)| c["inputs"]["task"].as_str().unwrap().starts_with("mount_"))
            .map(|(name, c)| {
                let ours = run(&c["inputs"], root.path()).unwrap();
                (name.clone(), c["inputs"].clone(), ours, c["python"].clone())
            })
            .collect()
    }

    #[test]
    fn clearances_match_pythons_fields_and_parts() {
        let mounts = mounts();
        for (name, inputs, ours, python) in &mounts {
            clearances(name, inputs, ours, python);
        }
        // The fixture exercises every kind of clearance.
        let kinds: std::collections::BTreeSet<_> =
            mounts.iter().flat_map(|m| requested(&m.1)).collect();
        assert_eq!(kinds.len(), 8, "{kinds:?}");
    }

    /// Remove `key` (its first occurrence, depth first) from `value`.
    fn strip(value: &mut Value, key: &str) -> bool {
        match value {
            Value::Object(o) => o.remove(key).is_some() || o.values_mut().any(|v| strip(v, key)),
            _ => false,
        }
    }

    #[test]
    fn the_comparison_fails_when_requested_evidence_is_missing_on_either_or_both_sides() {
        let mounts = mounts();
        let mut caught = 0;
        for (name, inputs, ours, python) in &mounts {
            let clearances_of = requested(inputs);
            let pieces = ["distance_mm", "overlap_volume_mm3", "parts", "status"]
                .into_iter()
                .chain(clearances_of.iter().copied());
            for key in pieces {
                // Ours only, Python's only, and the same piece gone from both.
                for sides in [[true, false], [false, true], [true, true]] {
                    let (mut ours, mut python) = (ours.clone(), python.clone());
                    let gone = [
                        sides[0] && strip(&mut ours["evidence"], key),
                        sides[1] && strip(&mut python["evidence"], key),
                    ];
                    if gone != sides {
                        continue;
                    }
                    let outcome =
                        std::panic::catch_unwind(|| clearances(name, inputs, &ours, &python));
                    assert!(
                        outcome.is_err(),
                        "{name}: dropping {key} from {sides:?} passed"
                    );
                    caught += 1;
                }
            }
        }
        assert!(caught >= 30, "only {caught} removals were possible");
        // A clearance only we report is refused as well.
        let (name, inputs, ours, python) = &mounts[0];
        let mut extra = ours.clone();
        extra["evidence"]["rear_tire_clearance"] =
            json!({"status": "separated", "distance_mm": 1.});
        assert!(std::panic::catch_unwind(|| clearances(name, inputs, &extra, python)).is_err());
    }

    fn measurement(what: &str, ours: &Value, python: &Value) {
        assert_eq!(ours["status"], python["status"], "{what}");
        let (a, b) = (
            ours["volume_mm3"].as_f64().unwrap(),
            python["volume_mm3"].as_f64().unwrap(),
        );
        assert!((a - b).abs() <= 1e-6 * b, "{what}: volume {a} vs {b}");
        same(
            &format!("{what} size"),
            &ours["size_mm"],
            &python["size_mm"],
            1e-6,
        );
        same(
            &format!("{what} min"),
            &ours["bbox_mm"]["min"],
            &python["bbox_mm"]["min"],
            1e-6,
        );
        assert!(near(
            ours["max_size_error_mm"].as_f64().unwrap(),
            python["max_size_error_mm"].as_f64().unwrap(),
            1e-6
        ));
    }

    /// The one body whose FreeCAD bounds are not compared strictly.
    const CATALOG_LUG: &str = "openframe-dl0009-v02";

    fn freecad_agrees(what: &str, (va, a): (f64, [[f64; 3]; 2]), (vb, b): (f64, [[f64; 3]; 2])) {
        assert!(
            (va - vb).abs() <= support::TOLERANCE * vb,
            "{what}: volume {va} vs {vb}"
        );
        assert!(
            (0..3).all(|i| a[0][i] <= b[0][i] + 1e-6 && a[1][i] >= b[1][i] - 1e-6),
            "{what}: {a:?} does not hold {b:?}"
        );
    }

    #[test]
    #[ignore = "CAD gate (scripts/verify-cad-local.sh): needs SolidCraft and FreeCAD"]
    fn solidcraft_freecad_and_python_agree_with_every_task() {
        let root = tempfile::tempdir().unwrap();
        let fixture = fixtures();
        for (name, case) in fixture["cases"].as_object().unwrap() {
            let (inputs, python) = (&case["inputs"], &case["python"]);
            if inputs["task"] == "tube_interior" {
                sections_match_python(name, inputs, python, root.path());
                continue;
            }
            let ours = run(inputs, root.path()).unwrap_or_else(|e| panic!("{name}: {e}"));
            if inputs["task"] == "import_yoke" {
                measurement(name, &ours["report"]["evidence"], &python["evidence"]);
                eprintln!("{name:<26} measurement matches Python");
                continue;
            }
            for key in ["matrix_row_major_3x4", "target_point_mm"] {
                if let Some(theirs) = python.get(key) {
                    same(&format!("{name} {key}"), &ours[key], theirs, 1e-6);
                }
            }
            if let Some(theirs) = python.get("measurement") {
                measurement(name, &ours["measurement"], theirs);
            }
            clearances(name, inputs, &ours, python);
            // SolidCraft and FreeCAD reopen the study; the reference body matches Python's.
            let step = Path::new(ours["step"].as_str().unwrap());
            let bodies = solidcraft_eval(step);
            let freecad = freecad_open(step);
            // Python's own count of the study's bodies, not ours.
            let count = python["body_count"].as_u64().unwrap() as usize;
            assert_eq!((bodies.len(), freecad.len()), (count, count), "{name}");
            let reference = &python["reference"];
            let theirs = (
                reference["volume_mm3"].as_f64().unwrap(),
                serde_json::from_value(reference["bbox"].clone()).unwrap(),
            );
            // Both studies add the reference last.
            let last = bodies.last().unwrap();
            let expected = inputs
                .get("component_id")
                .and_then(Value::as_str)
                .map_or_else(
                    || {
                        format!(
                            "Supplied_{}_reference",
                            inputs.get("kind").and_then(Value::as_str).unwrap_or("yoke")
                        )
                    },
                    str::to_owned,
                );
            assert_eq!(last.0, expected, "{name}");
            let delta = close(
                &format!("{name} SolidCraft reference"),
                (last.1, last.2),
                theirs,
            );
            // FreeCAD must agree strictly (volume, extents, corners) on every body,
            // and on the reference as Python measured it. The one exception is the
            // catalog lug: its B-spline faces make FreeCAD's BoundBox loose (X extent
            // 103.42 mm against 92.64 mm in SolidCraft), so it keeps FreeCAD's validity,
            // closure and volume, and requires its box to contain SolidCraft's.
            let what = |body: &str| format!("{name} FreeCAD {body}");
            for (a, b) in bodies.iter().zip(&freecad) {
                if a.0 == CATALOG_LUG {
                    freecad_agrees(&what(&a.0), *b, (a.1, a.2));
                } else {
                    close(&what(&a.0), *b, (a.1, a.2));
                }
            }
            let (freecad_last, last_name) = (*freecad.last().unwrap(), &last.0);
            if last_name != CATALOG_LUG {
                close(&what("reference against Python"), freecad_last, theirs);
            }
            eprintln!(
                "{name:<26} {} bodies reopened; reference volume delta {delta:.2e} of Python",
                bodies.len()
            );
        }
    }
}

#[test]
fn recorded_tube_sections_match_python() {
    // Every recorded tube case, a top tube and a tapered seat tube, without the CAD gate.
    let root = tempfile::tempdir().unwrap();
    for (name, case) in fixtures()["cases"].as_object().unwrap() {
        if case["inputs"]["task"] == "tube_interior" {
            sections_match_python(name, &case["inputs"], &case["python"], root.path());
        }
    }
}
