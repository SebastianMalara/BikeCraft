//! The shared 3D build (#363): the app's staged job and, with `step`, the CLI's
//! build folders. The `#[ignore]` tests are the local CAD gate's witnesses
//! (`scripts/verify-cad-local.sh` runs them with `--ignored`): they reopen every
//! STEP in SolidCraft and FreeCAD and compare it with the Python SolidCraft
//! builds, and fail when a tool is missing.

use bikecraft_core::Resources;
use bikecraft_host::cad_build::{self, Failure, Stage};
use serde_json::{json, Value};
use std::path::Path;

mod support;

fn resources() -> Resources {
    let catalog =
        serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
    Resources::from_catalog(&catalog).unwrap()
}

fn example(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap()
}

#[test]
fn build_runs_every_stage_in_order_and_stops_when_cancelled() {
    let resources = resources();
    let payload = json!({"document": example("albarda-custom-m.json")});
    let mut seen = Vec::new();
    let built = cad_build::build(&payload, &resources, &mut |stage, done, total, body| {
        seen.push((stage, done, total, body.to_owned()));
        true
    })
    .unwrap();
    let n = built.bodies.len();
    assert!(n > 5 && built.mesh.bodies.len() == n);
    let stages: Vec<_> = seen.iter().map(|s| s.0).collect();
    if cad_build::STEP {
        let total = 3 + n;
        assert_eq!(seen.len(), 4 + n);
        assert_eq!(&stages[..3], [Stage::Plan, Stage::Mesh, Stage::Step]);
        assert!(seen[3..3 + n]
            .iter()
            .zip(&built.bodies)
            .all(|(s, name)| s.0 == Stage::Bodies && &s.3 == name));
        assert_eq!(
            seen.last().unwrap(),
            &(Stage::Bodies, total, total, String::new())
        );
        assert_eq!(built.report.as_ref().unwrap()["solid_count"], n);
        assert_eq!(
            built.body_steps.iter().map(|(b, _)| b).collect::<Vec<_>>(),
            built.bodies.iter().collect::<Vec<_>>()
        );
    } else {
        assert_eq!(stages, [Stage::Plan, Stage::Mesh, Stage::Bodies]);
        assert!(built.step.is_none() && built.body_steps.is_empty());
    }
    assert_eq!(built.metadata["engine"]["id"], "rust-native");

    let cancelled = cad_build::build(&payload, &resources, &mut |stage, _, _, _| {
        stage != Stage::Mesh
    });
    assert_eq!(cancelled.unwrap_err(), Failure::Cancelled);
    let refused = cad_build::build(
        &json!({"document": {"kind": "beam"}}),
        &resources,
        &mut |_, _, _, _| true,
    );
    assert!(matches!(refused, Err(Failure::Failed(_))), "{refused:?}");
}

#[cfg(all(feature = "step", not(target_family = "wasm")))]
mod step {
    use super::*;
    use bikecraft_host::{cad_build::OutputDirectory, json::sha256_hex};
    use cap_std::{ambient_authority, fs::Dir};
    use std::path::PathBuf;

    /// The bare assembly with one attached section, or `all` of them, as the
    /// generator of the Python references wrote it.
    fn section_document(name: &str) -> Value {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/mcp_parity/inputs/assembly-sections")
            .join(format!("{name}.json"));
        read(&path)
    }

    macro_rules! section_case {
        ($document:literal, $reference:literal) => {
            Case {
                tool: "assembly_build",
                reference: $reference,
                run: |r, root| {
                    cad_build::assembly_build(&section_document($document), false, r, root)
                },
            }
        };
    }

    /// One build tool, its example inputs and the bodies it must produce.
    pub(crate) struct Case {
        pub tool: &'static str,
        /// The Python reference file (`fixtures/cad_build/<reference>.python.json`).
        pub reference: &'static str,
        pub run: fn(&Resources, &OutputDirectory) -> Result<Value, bikecraft_host::HostError>,
    }

    pub(crate) const CASES: [Case; 25] = [
        Case {
            tool: "frame_build",
            reference: "frame_build",
            run: |r, root| cad_build::frame_build(&example("albarda-m.json"), false, r, root),
        },
        Case {
            tool: "document_build",
            reference: "document_build",
            run: |r, root| {
                cad_build::document_build(&example("albarda-custom-m.json"), false, r, root)
            },
        },
        Case {
            tool: "tandem_build",
            reference: "tandem_build",
            run: |r, root| {
                let configuration = example("tandem-two-station-study.json");
                cad_build::tandem_build(
                    &example("tandem-reference-frame.json"),
                    Some(&configuration),
                    r,
                    root,
                )
            },
        },
        Case {
            tool: "bakfiets_build",
            reference: "bakfiets_build",
            run: |r, root| {
                let configuration = example("bakfiets-long-john-study.json");
                cad_build::bakfiets_build(
                    &example("step-through-study.json"),
                    32.,
                    Some(&configuration),
                    r,
                    root,
                )
            },
        },
        Case {
            tool: "beam_document_build",
            reference: "beam_document_build",
            run: |r, root| {
                cad_build::beam_document_build(&example("beam-plate-path-study.json"), r, root)
            },
        },
        Case {
            tool: "power_unit_build",
            reference: "power_unit_build",
            run: |r, root| {
                let portable = example("power-unit-study-document.json");
                cad_build::power_unit_build(
                    &portable["document"],
                    Some(&portable["configuration"]),
                    r,
                    root,
                )
            },
        },
        Case {
            tool: "assembly_build",
            reference: "assembly_build",
            run: |r, root| {
                cad_build::assembly_build(&example("albarda-custom-assembly.json"), false, r, root)
            },
        },
        Case {
            tool: "assembly_build",
            reference: "assembly_build_partial",
            run: |r, root| {
                cad_build::assembly_build(&example("gravel-seating.json"), false, r, root)
            },
        },
        section_case!("seating", "assembly_build_seating"),
        section_case!("drivetrain", "assembly_build_drivetrain"),
        section_case!("brakes", "assembly_build_brakes"),
        section_case!("fenders", "assembly_build_fenders"),
        section_case!("pump", "assembly_build_pump"),
        section_case!("rack", "assembly_build_rack"),
        section_case!("cargo", "assembly_build_cargo"),
        section_case!("seating-custom", "assembly_build_seating_custom"),
        section_case!("seating-thin", "assembly_build_seating_thin"),
        section_case!("seat-sleeves", "assembly_build_seat_sleeves"),
        section_case!("brakes-rim", "assembly_build_brakes_rim"),
        section_case!("cargo-rack", "assembly_build_cargo_rack"),
        section_case!("cargo-outline", "assembly_build_cargo_outline"),
        section_case!("bridge-drilled", "assembly_build_bridge_drilled"),
        section_case!("brakes-bridge", "assembly_build_brakes_bridge"),
        section_case!("bridge-bent", "assembly_build_bridge_bent"),
        section_case!("all", "assembly_build_all_sections"),
    ];

    /// The start of each limitation Python adds for a section, by section.
    const SECTION_LIMITATIONS: [(&str, &[&str]); 7] = [
        ("seating", &["Saddle shell is a loft"]),
        (
            "drivetrain",
            &[
                "Chainrings and cogs are hollow",
                "Declared chainring bolt heads",
                "Shoes and cleats",
                "The rear derailleur uses",
                "The front derailleur uses",
            ],
        ),
        (
            "brakes",
            &["Disc brake track", "Rim brake pads", "Rear brake hardware"],
        ),
        ("fenders", &["Fender shells and optional stays"]),
        ("pump", &["The frame pump uses"]),
        ("rack", &["The rear rack is"]),
        ("cargo", &["Cargo uses rigid study"]),
    ];

    /// Python's limitations without the lines of the sections Rust left out. What
    /// remains is what the Rust build must report, line for line, in Python's order.
    pub(crate) fn limitations_of_built_sections(python: &[Value], omitted: &[Value]) -> Vec<Value> {
        let left_out: Vec<&str> = SECTION_LIMITATIONS
            .iter()
            .filter(|(section, _)| omitted.iter().any(|name| name == section))
            .flat_map(|(_, starts)| starts.iter().copied())
            .collect();
        python
            .iter()
            .filter(|line| {
                let line = line.as_str().unwrap();
                !left_out.iter().any(|start| line.starts_with(start))
            })
            .cloned()
            .collect()
    }

    pub(crate) fn python_reference(tool: &str) -> Value {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("tests/fixtures/cad_build/{tool}.python.json"));
        serde_json::from_slice(
            &std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
        )
        .unwrap()
    }

    fn output(root: &Path) -> OutputDirectory {
        OutputDirectory {
            dir: Dir::open_ambient_dir(root, ambient_authority()).unwrap(),
            path: root.to_owned(),
        }
    }

    fn read(path: &Path) -> Value {
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    /// Run `case` into a fresh folder and check the folder against its manifest and
    /// a cadrum reopen of `frame.step`. Returns the result and the validation report.
    pub(crate) fn built(case: &Case, root: &Path) -> (Value, Value) {
        let result = (case.run)(&resources(), &output(root))
            .unwrap_or_else(|e| panic!("{}: {e}", case.tool));
        let folder = PathBuf::from(result["directory"].as_str().unwrap());
        assert_eq!(folder.parent().unwrap(), root);
        let manifest = read(&folder.join("manifest.json"));
        let mut names: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "document.json",
                "frame.step",
                "manifest.json",
                "plan.json",
                "validation.json"
            ],
            "{}",
            case.tool
        );
        for (name, entry) in manifest["artifacts"].as_object().unwrap() {
            let bytes = std::fs::read(folder.join(name)).unwrap();
            assert_eq!(entry["sha256"], sha256_hex(&bytes), "{}: {name}", case.tool);
            assert_eq!(entry["bytes"], bytes.len());
        }
        assert_eq!(
            manifest["document_sha256"],
            manifest["artifacts"]["document.json"]["sha256"]
        );
        assert_eq!(manifest["engine"]["id"], "rust-native");
        let report = read(&folder.join("validation.json"));
        let step = std::fs::read_to_string(folder.join("frame.step")).unwrap();
        // The STEP the folder holds, reopened by the kernel: one solid per body in plan order.
        let measured = bikecraft_cad::step::measure(&step).unwrap();
        let bodies = report["bodies"].as_array().unwrap();
        assert_eq!(measured.len(), bodies.len(), "{}", case.tool);
        assert_eq!(result["body_count"], bodies.len());
        for ((volume, bounds), body) in measured.iter().zip(bodies) {
            let expected = body["reopened_volume_mm3"].as_f64().unwrap();
            let reopened: [[f64; 3]; 2] =
                serde_json::from_value(body["reopened_bounds_mm"].clone()).unwrap();
            // A kernel-integral body reports exactly what the kernel reads back. A body
            // measured on its tessellated surface (a cut bridge) or by adaptive
            // integration (a lofted saddle) has a kernel integral and box of trimmed or
            // lofted spline faces that are not measures of it: the kernel box only ever
            // encloses the reported one.
            let exact = body["measurement"] == "kernel_integral";
            assert!(
                exact || ["tessellation", "adaptive_integral"].contains(&body["measurement"].as_str().unwrap()),
                "{}: {}",
                case.tool,
                body["name"]
            );
            assert!(
                !exact || (volume - expected).abs() <= 1e-9 * expected,
                "{}: {}",
                case.tool,
                body["name"]
            );
            for k in 0..3 {
                for (side, sign) in [(0, 1.), (1, -1.)] {
                    let slack = sign * (reopened[side][k] - bounds[side][k]);
                    assert!(
                        if exact { slack.abs() < 1e-6 } else { (-1e-6..10.).contains(&slack) },
                        "{}: {} box {bounds:?} reported {reopened:?}",
                        case.tool,
                        body["name"]
                    );
                }
            }
        }
        (result, report)
    }

    #[test]
    fn each_build_tool_writes_a_checked_folder() {
        let root = tempfile::tempdir().unwrap();
        for case in &CASES {
            let (result, report) = built(case, root.path());
            eprintln!(
                "{}: {} bodies, {:.0} mm³",
                case.tool, result["body_count"], report["total_reopened_volume_mm3"]
            );
        }
        // One folder per build; a second build of the same input gets its own.
        built(&CASES[0], root.path());
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), CASES.len() + 1);
    }

    #[test]
    fn beam_build_models_the_declared_rear_axle() {
        let root = tempfile::tempdir().unwrap();
        let (result, report) = built(&CASES[4], root.path());
        let study = example("beam-plate-path-study.json");
        let solved =
            bikecraft_host::run("beam.document.load", json!({"study": study}), &resources())
                .unwrap();
        let axle = &solved["beam"]["rear_support"]["axle"];
        assert!(result["bodies"]
            .as_array()
            .unwrap()
            .contains(&json!("beam_rear_axle")));
        let body = report["bodies"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["name"] == "beam_rear_axle")
            .unwrap();
        let r = axle["diameter_mm"].as_f64().unwrap() / 2.;
        let expected = std::f64::consts::PI * r * r * axle["length_mm"].as_f64().unwrap();
        let volume = body["reopened_volume_mm3"].as_f64().unwrap();
        assert!(
            (volume - expected).abs() / expected < 1e-3,
            "{volume} vs {expected}"
        );
        let [start, end]: [[f64; 3]; 2] = [
            serde_json::from_value(axle["start_mm"].clone()).unwrap(),
            serde_json::from_value(axle["end_mm"].clone()).unwrap(),
        ];
        let bounds: [[f64; 3]; 2] =
            serde_json::from_value(body["reopened_bounds_mm"].clone()).unwrap();
        let want = [
            [start[0] - r, start[1], start[2] - r],
            [start[0] + r, end[1], start[2] + r],
        ];
        assert!(
            bounds
                .iter()
                .flatten()
                .zip(want.iter().flatten())
                .all(|(a, b)| (a - b).abs() < 0.01),
            "{bounds:?} vs {want:?}"
        );
        assert_eq!(result["body_count"], 10);
    }

    #[test]
    fn power_unit_build_places_the_housing_and_battery_at_their_solved_poses() {
        let root = tempfile::tempdir().unwrap();
        let (result, report) = built(&CASES[5], root.path());
        let portable = example("power-unit-study-document.json");
        let solved = bikecraft_host::run(
            "project.power_unit",
            json!({"document": portable["document"], "configuration": portable["configuration"]}),
            &resources(),
        )
        .unwrap();
        let bodies = report["bodies"].as_array().unwrap();
        assert!(bodies.iter().all(|b| b["name"] != "bb_shell"));
        assert_eq!(result["omitted"], json!([]));
        // Every box is checked against its reopened solid, in the response and the report.
        let checks = result["power_unit_checks"].as_array().unwrap();
        assert_eq!(report["power_unit_checks"], result["power_unit_checks"]);
        let checked: Vec<_> = checks.iter().map(|c| c["body"].as_str().unwrap()).collect();
        assert_eq!(checked, ["power_unit_housing", "power_unit_battery"]);
        assert!(checks.iter().all(|c| c["passed"] == true
            && c["max_error_mm"].as_f64().unwrap() <= 0.1
            && c["relative_volume_error"].as_f64().unwrap() <= 0.001));
        for (id, name) in [("housing", "power_unit_housing"), ("battery", "power_unit_battery")] {
            let primitive = solved["primitives"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["id"] == id)
                .unwrap();
            let body = bodies.iter().find(|b| b["name"] == name).unwrap();
            let [l, w, h]: [f64; 3] = serde_json::from_value(primitive["dimensions_mm"].clone()).unwrap();
            let volume = body["reopened_volume_mm3"].as_f64().unwrap();
            assert!((volume - l * w * h).abs() <= 1e-6 * l * w * h, "{name}: {volume}");
            // The unrotated study keeps the axes aligned, so the bounds centre is the pose.
            let bounds: [[f64; 3]; 2] =
                serde_json::from_value(body["reopened_bounds_mm"].clone()).unwrap();
            let centre: [f64; 3] = serde_json::from_value(primitive["center_mm"].clone()).unwrap();
            for axis in 0..3 {
                let middle = (bounds[0][axis] + bounds[1][axis]) / 2.;
                assert!((middle - centre[axis]).abs() < 1e-6, "{name} axis {axis}");
            }
        }
        // A battery mount the document cannot host is refused, not built.
        let mut configuration = portable["configuration"].clone();
        configuration["battery_mount"] = json!("rear_rack");
        assert!(cad_build::power_unit_build(
            &portable["document"],
            Some(&configuration),
            &resources(),
            &output(root.path())
        )
        .is_err());
    }

    /// Python's limitations come first, in its words; Rust then names the sections it
    /// left out. Needs no SolidCraft: the reference holds Python's report.
    #[test]
    fn the_python_builds_report_pythons_limitations() {
        let root = tempfile::tempdir().unwrap();
        let mut checked = 0;
        for case in CASES.iter().filter(|c| matches!(c.tool, "power_unit_build" | "assembly_build")) {
            let (result, _) = built(case, root.path());
            let python = python_reference(case.reference)["response"]["limitations"].clone();
            let ours = result["limitations"].as_array().unwrap();
            let theirs = python.as_array().unwrap();
            let omitted = result["omitted"].as_array().unwrap();
            let common = ours.len() - usize::from(!omitted.is_empty());
            assert!(common > 0, "{}", case.reference);
            // Python's lines of the sections left out are the only ones ours lacks.
            assert_eq!(
                &ours[..common],
                &limitations_of_built_sections(theirs, omitted)[..],
                "{}",
                case.reference
            );
            checked += 1;
        }
        assert_eq!(checked, 20);
    }

    #[test]
    fn seat_sleeves_are_hollow_bodies_of_the_assembly_build() {
        let root = tempfile::tempdir().unwrap();
        let case = CASES.iter().find(|c| c.reference == "assembly_build_seat_sleeves").unwrap();
        let (result, report) = built(case, root.path());
        assert_eq!(result["omitted"], json!([]));
        let document = section_document("seat-sleeves");
        let solved = bikecraft_host::run(
            "assembly.solve",
            json!({"document": document, "space": "ground"}),
            &resources(),
        )
        .unwrap();
        for name in ["seat_sleeve", "seat_sleeve_lower"] {
            let body = report["bodies"].as_array().unwrap().iter().find(|b| b["name"] == name).unwrap();
            let expected = solved["geometry"][name]["volume_mm3"].as_f64().unwrap();
            let volume = body["reopened_volume_mm3"].as_f64().unwrap();
            assert!((volume - expected).abs() <= 1e-3 * expected, "{name}: {volume} vs {expected}");
        }
    }

    #[test]
    fn assembly_build_lists_the_sections_it_leaves_out() {
        let root = tempfile::tempdir().unwrap();
        let (complete, _) = built(&CASES[6], root.path());
        assert_eq!(complete["omitted"], json!([]));
        // A seated gravel assembly is complete now that the saddle and seatpost are bodies.
        let (seated, _) = built(&CASES[7], root.path());
        assert_eq!(seated["omitted"], json!([]));
        assert!(seated["bodies"].as_array().unwrap().iter().any(|n| n == "seating_saddle"));
        let fenders = CASES.iter().find(|c| c.reference == "assembly_build_fenders").unwrap();
        let (whole, _) = built(fenders, root.path());
        assert_eq!(whole["omitted"], json!([]));
        assert!(whole["bodies"].as_array().unwrap().iter().any(|n| n == "fenders_front_shell"));
        // A build that does not model the fenders (the web build) names them instead.
        const WITHOUT: &[&str] = &["seating", "drivetrain", "brakes", "pump", "rack", "cargo"];
        bikecraft_core::cad::with_modelled_sections(WITHOUT, || {
            let (partial, report) = built(fenders, root.path());
            assert_eq!(partial["omitted"], json!(["fenders"]));
            assert_eq!(report["omitted"], json!(["fenders"]));
            let names = partial["bodies"].as_array().unwrap();
            // Python's external names, not the plan's `rear_wheel_` and `head_tube`.
            for name in ["wheel_rear_tire", "wheel_front_tire", "Head_tube_PROXY", "BB_shell_PROXY"] {
                assert!(names.iter().any(|n| n == name), "{name}");
            }
            assert!(!names.iter().any(|n| n == "head_tube" || n == "rear_wheel_tire"));
            assert!(!names.iter().any(|n| n.as_str().unwrap().starts_with("fenders_")));
            let plan = read(&PathBuf::from(partial["directory"].as_str().unwrap()).join("plan.json"));
            assert_eq!(plan["omitted"], json!(["fenders"]));
            // The STEP file itself says it is partial, apart from the report.
            let step = std::fs::read_to_string(partial["step"].as_str().unwrap()).unwrap();
            assert!(step.contains("Partial model. Omitted: fenders"));
            // The strict build keeps refusing the same document.
            assert!(cad_build::document_build(
                &section_document("fenders"),
                false,
                &resources(),
                &output(root.path())
            )
            .is_err());
            // An assembly with a front end keeps it in a partial STEP, which says so.
            let mut document = example("gravel-seating.json");
            document["fenders"] = json!({"front": {"inner_width_mm": 60}});
            let result = cad_build::assembly_build(&document, true, &resources(), &output(root.path())).unwrap();
            assert_eq!(result["omitted"], json!(["fenders"]));
            let names = result["bodies"].as_array().unwrap();
            assert!(names.iter().any(|n| n.as_str().unwrap().starts_with("front_end_")));
            assert!(names.iter().any(|n| n == "seating_saddle"));
            let step = std::fs::read_to_string(result["step"].as_str().unwrap()).unwrap();
            assert!(step.contains("Partial model. Omitted: fenders"));
        });
    }

    #[test]
    fn a_thin_tilted_saddle_builds_within_the_volume_tolerance() {
        // The smallest saddle the solver allows next to a thicker one: 1.01 mm thick, its
        // ends slivers, where a tessellated volume reads 0.16 % low.
        let root = tempfile::tempdir().unwrap();
        for (length, width, thickness, tilt) in [(51., 31., 1.01, 44.), (270., 145., 2., 0.)] {
            let mut document = section_document("seating");
            document["seating"]["saddle_length_mm"] = json!(length);
            document["seating"]["saddle_width_mm"] = json!(width);
            document["seating"]["saddle_thickness_mm"] = json!(thickness);
            document["seating"]["saddle_tilt_deg"] = json!(tilt);
            let result = cad_build::assembly_build(&document, false, &resources(), &output(root.path()))
                .unwrap_or_else(|e| panic!("{length} x {width} x {thickness}: {e}"));
            let report = read(&PathBuf::from(result["directory"].as_str().unwrap()).join("validation.json"));
            let saddle = report["bodies"]
                .as_array()
                .unwrap()
                .iter()
                .find(|b| b["name"] == "seating_saddle")
                .unwrap();
            assert_eq!(saddle["measurement"], "adaptive_integral");
            let expected = saddle["expected_volume_mm3"].as_f64().unwrap();
            let volume = saddle["reopened_volume_mm3"].as_f64().unwrap();
            assert!((volume / expected - 1.).abs() < 1e-4, "{volume} against {expected}");
        }
    }

    #[test]
    fn plan_and_step_functions_wrap_the_core_operations() {
        let resources = resources();
        let document = example("albarda-custom-m.json");
        let plan = cad_build::project_cad_plan(json!({"document": document}), &resources).unwrap();
        let one = plan["bodies"][0]["name"].as_str().unwrap();
        let step = cad_build::project_cad_step(
            json!({"document": document, "body_name": one}),
            &resources,
        )
        .unwrap();
        assert_eq!(step["report"]["solid_count"], 1);
        assert_eq!(
            bikecraft_cad::step::measure(step["step"].as_str().unwrap())
                .unwrap()
                .len(),
            1
        );
        // Since the study document operations (L3), a malformed saved study is refused
        // as an invalid study (`/payload/study`), no longer as `/payload/document`.
        let mut study = example("beam-plate-path-study.json");
        study["kind"] = json!("tandem");
        let refused =
            cad_build::project_cad_plan(json!({"document": study}), &resources).unwrap_err();
        assert_eq!(
            (refused.key.as_str(), refused.message.as_str()),
            ("study_document_invalid", "Invalid study document")
        );
    }

    #[test]
    fn a_refused_build_writes_nothing() {
        let root = tempfile::tempdir().unwrap();
        let mut document = example("albarda-custom-m.json");
        document["geometry"]["reach"] = json!(-5);
        assert!(
            cad_build::document_build(&document, false, &resources(), &output(root.path()))
                .is_err()
        );
        let mut configuration = example("tandem-two-station-study.json");
        configuration["boom_x_mm"] = json!("long");
        assert!(cad_build::tandem_build(
            &example("tandem-reference-frame.json"),
            Some(&configuration),
            &resources(),
            &output(root.path())
        )
        .is_err());
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
    }
}

/// The CAD gate: SolidCraft and FreeCAD reopen every STEP; volumes and bounds
/// match the Python SolidCraft builds (`tests/fixtures/cad_build/*.python.json`)
/// within 0.1 %. A missing tool fails.
#[cfg(all(feature = "step", not(target_family = "wasm")))]
mod gate {
    use super::step::{built, limitations_of_built_sections, python_reference, CASES};
    use super::*;
    use std::path::PathBuf;

    use super::support::{close, freecad_read, solidcraft_eval};

    #[test]
    #[ignore = "CAD gate (scripts/verify-cad-local.sh): needs SolidCraft and FreeCAD"]
    fn solidcraft_freecad_and_python_agree_with_every_build() {
        let root = tempfile::tempdir().unwrap();
        let mut table = Vec::new();
        for case in &CASES {
            let (result, report) = built(case, root.path());
            let step = PathBuf::from(result["step"].as_str().unwrap());
            let ours: Vec<(String, f64, [[f64; 3]; 2])> = report["bodies"]
                .as_array()
                .unwrap()
                .iter()
                .map(|b| {
                    (
                        b["name"].as_str().unwrap().to_owned(),
                        b["reopened_volume_mm3"].as_f64().unwrap(),
                        serde_json::from_value(b["reopened_bounds_mm"].clone()).unwrap(),
                    )
                })
                .collect();
            // SolidCraft: same bodies by name, same volumes and bounds.
            let solidcraft = solidcraft_eval(&step);
            assert_eq!(
                solidcraft.iter().map(|b| &b.0).collect::<Vec<_>>(),
                ours.iter().map(|b| &b.0).collect::<Vec<_>>(),
                "{}",
                case.tool
            );
            for (a, b) in solidcraft.iter().zip(&ours) {
                close(
                    &format!("{} SolidCraft {}", case.tool, b.0),
                    (a.1, a.2),
                    (b.1, b.2),
                );
            }
            // FreeCAD: valid closed solids, read in millimetres.
            let freecad = freecad_read(&step);
            assert_eq!(freecad.len(), ours.len(), "{}", case.tool);
            for ((a, b), row) in freecad.iter().zip(&ours).zip(report["bodies"].as_array().unwrap()) {
                // FreeCAD's own volume integral has the kernel's fixed Gauss order: a body
                // that is not a kernel integral is read back on its tessellated surface,
                // extrapolated to a zero deflection when it is a thin loft.
                let volume = match row["measurement"].as_str().unwrap() {
                    "kernel_integral" => a.0,
                    "adaptive_integral" => a.3,
                    _ => a.2,
                };
                close(&format!("{} FreeCAD {}", case.tool, b.0), (volume, a.1), (b.1, b.2));
            }
            // Python's SolidCraft build of the same input, body by body.
            let python = python_reference(case.reference);
            let names = python["names"].as_object().cloned().unwrap_or_default();
            assert_eq!(python["rust_only"], json!([]), "{}", case.tool);
            // Python builds more only where Rust names what it left out (an empty list
            // is not written to `validation.json`).
            let python_only = python["python_only"].as_array().unwrap();
            let omitted = report["omitted"].as_array().cloned().unwrap_or_default();
            assert_eq!(
                python["omitted"].as_array().cloned().unwrap_or_default(),
                omitted,
                "{}",
                case.tool
            );
            assert!(
                python_only.is_empty() || !omitted.is_empty(),
                "{}: Python-only bodies without an omitted list",
                case.tool
            );
            // Each Python-only body belongs to one of the sections Rust names as omitted,
            // and every omitted section has one.
            if let Some(by_section) = python.get("python_only_by_section") {
                let by_section = by_section.as_object().unwrap();
                let sections: Vec<_> = by_section.keys().map(|k| json!(k)).collect();
                assert_eq!(sections, omitted, "{}: omitted sections", case.tool);
                let mut tied: Vec<_> = by_section.iter().flat_map(|(section, names)| {
                    names.as_array().unwrap().iter().map(move |name| {
                        let name = name.as_str().unwrap();
                        assert!(name.starts_with(&format!("{section}_")), "{name}");
                        name.to_owned()
                    })
                }).collect();
                tied.sort();
                let listed: Vec<_> = python_only.iter().map(|n| n.as_str().unwrap().to_owned()).collect();
                assert_eq!(tied, listed, "{}: Python-only bodies by section", case.tool);
                assert!(by_section.values().all(|names| !names.as_array().unwrap().is_empty()));
            }
            // The report Python returns: its body count, warnings and cut joints.
            if let Some(response) = python.get("response") {
                assert_eq!(
                    result["body_count"].as_u64().unwrap() as usize + python_only.len(),
                    response["body_count"].as_u64().unwrap() as usize,
                    "{}: body_count",
                    case.tool
                );
                assert_eq!(result["warnings"], response["warnings"], "{}", case.tool);
                // Python's limitations come first, in its words; Rust then names what it left out.
                let ours = result["limitations"].as_array().unwrap();
                let theirs = response["limitations"].as_array().unwrap();
                let common = ours.len() - usize::from(!omitted.is_empty());
                assert_eq!(
                    &ours[..common],
                    &limitations_of_built_sections(theirs, &omitted)[..],
                    "{}: limitations",
                    case.tool
                );
                if !omitted.is_empty() {
                    let names: Vec<_> = omitted.iter().map(|n| n.as_str().unwrap()).collect();
                    assert_eq!(
                        ours[common],
                        format!("Attached sections the CAD plan does not model are left out: {}.", names.join(", "))
                    );
                }
                assert_eq!(result.get("miter_joints"), response.get("miter_joints"), "{}", case.tool);
                assert!(names.is_empty(), "{}: Python's names are used as they are", case.tool);
            }
            let mut matched = std::collections::BTreeSet::new();
            let mut worst = (0f64, 0f64);
            for (name, volume, bounds) in &ours {
                let theirs = names.get(name).and_then(Value::as_str).unwrap_or(name);
                let reference = python["bodies"]
                    .get(theirs)
                    .unwrap_or_else(|| panic!("{}: {name} has no Python body", case.tool));
                assert!(
                    matched.insert(theirs),
                    "{}: repeated match {theirs}",
                    case.tool
                );
                let reference_bounds = serde_json::from_value(reference["bbox"].clone()).unwrap();
                let dv = close(
                    &format!("{} Python {name}", case.tool),
                    (*volume, *bounds),
                    (reference["volume_mm3"].as_f64().unwrap(), reference_bounds),
                );
                let diagonal = (0..3)
                    .map(|i| (reference_bounds[1][i] - reference_bounds[0][i]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                let corner = (0..2)
                    .flat_map(|c| (0..3).map(move |i| (c, i)))
                    .map(|(c, i)| (bounds[c][i] - reference_bounds[c][i]).abs() / diagonal)
                    .fold(0., f64::max);
                worst = (worst.0.max(dv), worst.1.max(corner));
            }
            let python_count = python["bodies"].as_object().unwrap().len();
            assert_eq!(
                matched.len() + python_only.len(),
                python_count,
                "{}: body count",
                case.tool
            );
            table.push(format!(
                "{:<20} {:>2} bodies, {:>2} matched Python; max volume delta {:.2e}, max corner delta {:.2e} of the diagonal",
                case.tool,
                ours.len(),
                matched.len(),
                worst.0,
                worst.1
            ));
        }
        eprintln!("{}", table.join("\n"));
    }
}
