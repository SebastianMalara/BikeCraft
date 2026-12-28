//! The STEP tasks over MCP (#365): supplied yoke import, the three reference mounts
//! and the tube interior sections, run on cadrum by [`bikecraft_host::cad_tasks`].
//!
//! A mount writes its study folder under the output root chosen as for the build
//! tools (`output_dir`, `BIKECRAFT_OUTPUT_DIR`, then `build/bikecraft`) and
//! authorised with `--allow-path`; a refused or failed task writes nothing. A
//! section check reads a build folder of those tools, which must lie inside an
//! allowed directory too. `archive=true` of the yoke import keeps its report and
//! STEP in the local task archive, as Python does.

use crate::{engine::Engine, registry::Arguments};

#[cfg(not(feature = "step"))]
pub fn call(_: &Engine, _: &str, _: Arguments) -> Result<serde_json::Value, String> {
    Err(crate::cad_build::NO_STEP.into())
}

#[cfg(feature = "step")]
pub use step::call;

#[cfg(feature = "step")]
mod step {
    use std::cell::Cell;

    use bikecraft_host::{
        cad_tasks::{self, YokeChecks},
        task_archive, HostError,
    };
    use serde_json::Value;

    use super::{Arguments, Engine};
    use crate::{cad_build::Output, catalog::supplied_bytes};

    const CORE: &str =
        "The native core rejected the request. Check the input document and tool parameters.";
    const DL0009: &[u8] = include_bytes!(
        "../../../src/bikecraft/data/assets/openframe-dl0009-v02/DL0009-as-assembled.step"
    );
    const DL0009_LICENSE: &[u8] =
        include_bytes!("../../../src/bikecraft/data/assets/openframe-dl0009-v02/LICENSE.txt");

    /// The reviewed asset store, embedded so a packaged CLI needs no data folder.
    fn assets(file: &str) -> Option<Vec<u8>> {
        match file {
            "openframe-dl0009-v02/DL0009-as-assembled.step" => Some(DL0009.to_vec()),
            "openframe-dl0009-v02/LICENSE.txt" => Some(DL0009_LICENSE.to_vec()),
            _ => None,
        }
    }

    /// The task keys carry host-written messages; any other failure stays private.
    fn public(error: HostError) -> String {
        match error.key.as_str() {
            "task_refused" | "task_failed" | "invalid_section" | "section_failed" => error.message,
            _ => CORE.into(),
        }
    }

    pub fn call(engine: &Engine, name: &str, mut args: Arguments) -> Result<Value, String> {
        if matches!(name, "tube_interior_check" | "tube_interior_check_stations") {
            return section(engine, name, &args);
        }
        let resources = &engine.resources;
        // The output folder is created only once the task has passed its checks.
        let output = match name {
            "project_task_import_yoke" => None,
            _ => Some(Output::new(engine, args.remove("output_dir").as_ref())?),
        };
        let refusal = Cell::new(None);
        let root = || {
            output
                .as_ref()
                .expect("a mount has an output")
                .create()
                .map_err(|message| {
                    refusal.set(Some(message));
                    HostError::new("output_dir", message)
                })
        };
        let args = Value::Object(args);
        let step = match name {
            "project_task_mount_catalog_reference" => Vec::new(),
            _ => supplied_bytes(args["step_base64"].as_str().expect("validated STEP"))?,
        };
        let result = match name {
            "project_task_import_yoke" => {
                let result = cad_tasks::project_task_import_yoke(
                    &args["document"],
                    &args["parameters"],
                    &step,
                    &args["context"],
                    resources,
                )
                .map_err(public)?;
                return if args["archive"] == true {
                    let mut store = crate::project_archive::writable(engine)?;
                    task_archive::save(&mut store, &result["report"], Some(&step))
                        .map_err(str::to_owned)
                } else {
                    Ok(result)
                };
            }
            "project_task_mount_supplied_yoke" => cad_tasks::project_task_mount_supplied_yoke(
                &args["document"],
                &args["parameters"],
                &args["target"],
                &step,
                YokeChecks {
                    chainring_id: args["chainring_id"].as_str(),
                    rear_tire: args["check_rear_tire"] == true,
                    crank_arms: args["check_crank_arms"] == true,
                    crank_sweep: args["check_crank_sweep"] == true,
                    chainstay_crank_sweep: args["check_chainstay_crank_sweep"] == true,
                },
                resources,
                &root,
            ),
            "project_task_mount_supplied_accessory" => {
                cad_tasks::project_task_mount_supplied_accessory(
                    &args["document"],
                    args["kind"].as_str().expect("validated kind"),
                    &args["parameters"],
                    &args["target"],
                    &step,
                    args.get("corridor_check"),
                    args.get("capsule_check"),
                    args.get("fastener_check"),
                    resources,
                    &root,
                )
            }
            "project_task_mount_catalog_reference" => {
                cad_tasks::project_task_mount_catalog_reference(
                    &args["document"],
                    args["component_id"].as_str().expect("validated component"),
                    args["target"].as_str().expect("validated target"),
                    &engine.catalog,
                    &assets,
                    resources,
                    &root,
                )
            }
            _ => unreachable!("CAD task registration"),
        };
        if let Some(message) = refusal.get() {
            return Err(message.into());
        }
        result.map_err(public)
    }

    /// One or several sections of a build folder of the CAD build tools.
    fn section(engine: &Engine, name: &str, args: &Arguments) -> Result<Value, String> {
        let bundle = Output::new(engine, args.get("bundle")).map_err(|message| {
            if message == crate::write_paths::WRITE_REFUSAL {
                "Checking a CAD bundle requires an allowed directory. Start MCP with --allow-path DIR."
            } else {
                message
            }
        })?;
        let folder = bundle.existing()?.dir;
        let role = args["role"].as_str().expect("validated role");
        if name == "tube_interior_check" {
            let fraction = args["fraction"].as_f64().expect("validated fraction");
            cad_tasks::tube_interior_check(&folder, role, fraction)
        } else {
            let fractions: Vec<f64> = args["fractions"]
                .as_array()
                .expect("validated fractions")
                .iter()
                .filter_map(Value::as_f64)
                .collect();
            cad_tasks::tube_interior_check_stations(&folder, role, &fractions)
        }
        .map_err(public)
    }
}
