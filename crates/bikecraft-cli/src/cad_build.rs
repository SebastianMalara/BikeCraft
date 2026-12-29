use crate::{
    engine::{Engine, ToolResult},
    registry::Arguments,
};

#[cfg(not(feature = "step"))]
pub const NO_STEP: &str =
    "This build has no CAD/STEP support. Use the packaged CLI or build with the step feature.";

#[cfg(not(feature = "step"))]
pub fn call(_: &Engine, _: &str, _: Arguments) -> ToolResult {
    Err(NO_STEP)
}

#[cfg(feature = "step")]
pub fn call(engine: &Engine, name: &str, mut args: Arguments) -> ToolResult {
    use bikecraft_host::{cad_build, HostError};
    use serde_json::Value;
    use std::cell::Cell;

    let cope = cope_tube_ends(&mut args)?;
    let resources = &engine.resources;
    // The output folder is created only once the build has passed its checks.
    let refusal = Cell::new(None);
    let result = match name {
        "project_cad_plan" => cad_build::project_cad_plan(args.into(), resources),
        "project_cad_step" => cad_build::project_cad_step(args.into(), resources),
        _ => {
            let output = Output::new(engine, args.remove("output_dir").as_ref())?;
            let root = || {
                output.create().map_err(|message| {
                    refusal.set(Some(message));
                    HostError::new("output_dir", message)
                })
            };
            let args = Value::Object(args);
            let configuration = args.get("configuration");
            match name {
                "frame_build" => cad_build::frame_build(&args["spec"], cope, resources, &root),
                "document_build" => {
                    cad_build::document_build(&args["document"], cope, resources, &root)
                }
                "tandem_build" => {
                    cad_build::tandem_build(&args["document"], configuration, resources, &root)
                }
                "bakfiets_build" => cad_build::bakfiets_build(
                    &args["document"],
                    args["handlebar_deg"]
                        .as_f64()
                        .expect("validated handlebar angle"),
                    configuration,
                    resources,
                    &root,
                ),
                "power_unit_build" => {
                    cad_build::power_unit_build(&args["document"], configuration, resources, &root)
                }
                "assembly_build" => {
                    cad_build::assembly_build(&args["document"], cope, resources, &root)
                }
                "beam_document_build" => {
                    cad_build::beam_document_build(&args["study"], resources, &root)
                }
                _ => unreachable!("CAD build tool registration"),
            }
        }
    };
    if let Some(message) = refusal.get() {
        return Err(message);
    }
    result.map_err(|error| match error.key.as_str() {
        "geometry_error" => {
            "The geometry could not be resolved. Check the dimensions and component choices."
        }
        "build_failed" => {
            "Could not publish a validated CAD build. Check the output directory and try again."
        }
        _ => "The native core rejected the request. Check the input document and tool parameters.",
    })
}

/// An authorised output folder (`output_dir`, `BIKECRAFT_OUTPUT_DIR` or
/// `build/bikecraft`), checked against `--allow-path` but not yet created.
#[cfg(feature = "step")]
pub(crate) struct Output<'a> {
    paths: &'a crate::write_paths::WritePaths,
    path: std::path::PathBuf,
}

#[cfg(feature = "step")]
impl<'a> Output<'a> {
    pub(crate) fn new(
        engine: &'a Engine,
        requested: Option<&serde_json::Value>,
    ) -> Result<Self, &'static str> {
        use std::{env, path::PathBuf};

        let paths = engine
            .write_paths
            .as_ref()
            .ok_or(crate::write_paths::WRITE_REFUSAL)?;
        let path = requested
            .and_then(serde_json::Value::as_str)
            .map(PathBuf::from)
            .or_else(|| env::var_os("BIKECRAFT_OUTPUT_DIR").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("build/bikecraft"));
        paths.check(&path)?;
        Ok(Self { paths, path })
    }

    /// The folder, created when missing.
    pub(crate) fn create(
        &self,
    ) -> Result<bikecraft_host::cad_build::OutputDirectory, &'static str> {
        let (dir, path) = self.paths.create_dir(&self.path)?;
        Ok(bikecraft_host::cad_build::OutputDirectory { dir, path })
    }

    /// The folder if it exists.
    pub(crate) fn existing(
        &self,
    ) -> Result<bikecraft_host::cad_build::OutputDirectory, &'static str> {
        let (dir, path) = self.paths.existing_dir(&self.path)?;
        Ok(bikecraft_host::cad_build::OutputDirectory { dir, path })
    }
}

#[cfg(feature = "step")]
pub(crate) fn cope_tube_ends(args: &mut Arguments) -> Result<bool, &'static str> {
    use serde_json::{json, Value};

    const ALL: [&str; 4] = ["top_seat", "top_head", "down_bb_seat", "down_head"];
    let Some(selection) = args.remove("miter_joints") else {
        return Ok(args
            .get("cope_tube_ends")
            .and_then(Value::as_bool)
            .unwrap_or(false));
    };
    if args.contains_key("cope_tube_ends") {
        return Err("Send either cope_tube_ends or miter_joints.");
    }
    let cope = match selection {
        Value::Bool(cope) => cope,
        Value::Array(joints) if joints.is_empty() => false,
        Value::Array(joints) if joints.len() == ALL.len() && ALL.iter().all(|name| joints.contains(&json!(name))) => true,
        _ => return Err("Partial or unsupported miter selection. Set cope_tube_ends to true for all supported tube ends, or false for none."),
    };
    args.insert("cope_tube_ends".into(), json!(cope));
    Ok(cope)
}

#[cfg(all(test, feature = "step"))]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn miter_selection_is_all_or_none() {
        for (selection, expected) in [
            (json!(false), false),
            (json!([]), false),
            (json!(true), true),
            (
                json!(["down_head", "top_seat", "down_bb_seat", "top_head"]),
                true,
            ),
        ] {
            let mut args = Arguments::from_iter([("miter_joints".into(), selection)]);
            assert_eq!(cope_tube_ends(&mut args), Ok(expected));
            assert_eq!(args["cope_tube_ends"], expected);
            assert!(!args.contains_key("miter_joints"));
        }
        for selection in [
            json!(["top_head"]),
            json!(["top_head", "top_head", "down_bb_seat", "down_head"]),
        ] {
            let mut args = Arguments::from_iter([("miter_joints".into(), selection)]);
            assert!(cope_tube_ends(&mut args)
                .unwrap_err()
                .contains("Partial or unsupported"));
        }
    }
}
