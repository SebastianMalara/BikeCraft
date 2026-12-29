use bikecraft_host::csv_import;
use serde_json::{json, Value};

use crate::{
    engine::Engine,
    import_presets,
    registry::{Arguments, INVALID_ARGUMENTS},
};

pub fn call(
    engine: &Engine,
    name: &str,
    operation: &str,
    args: Arguments,
) -> Result<Value, String> {
    let mut args = Value::Object(args);
    match name {
        "geometry_import_bcad" => engine.run_mapped(operation, args, |error| {
            (error["code"] == "import_bcad_input")
                .then(|| error["message"].as_str())
                .flatten()
        }),
        "geometry_import_csv" => csv_import::import_mapped_row(
            args["csv_text"].as_str().expect("validated CSV text"),
            args["column_map"]
                .as_object()
                .expect("validated column map"),
            args["row"].as_i64().ok_or_else(|| {
                if args["row"].as_f64().is_some_and(f64::is_sign_negative) {
                    "row must be nonnegative"
                } else {
                    csv_import::MAPPED_ROW_MISSING
                }
            })?,
            args["delimiter"].as_str().expect("validated delimiter"),
            &engine.resources,
        )
        .map_err(|error| {
            if error.key == "import.csv_input" {
                error.message
            } else {
                INVALID_ARGUMENTS.into()
            }
        }),
        "import_preset_save" => import_presets::save(
            engine
                .write_paths
                .as_ref()
                .ok_or(crate::write_paths::WRITE_REFUSAL)?,
            &import_presets::root()?,
            &args["preset"],
        )
        .map_err(str::to_owned),
        "import_preset_list" => {
            import_presets::list(&import_presets::root()?).map_err(str::to_owned)
        }
        "geometry_import_preset" => {
            let preset = import_presets::load(
                &import_presets::root()?,
                args["preset_id"].as_str().expect("validated preset ID"),
            )?;
            engine.run_mapped(operation, json!({
                "csv_text": args["csv_text"].take(),
                "preset": preset,
                "rows": args["rows"].take(),
            }), |error| {
                Some(if error["code"] == "import_csv_input" {
                    "Check the CSV layout, numeric values and row selection against the saved preset."
                } else {
                    INVALID_ARGUMENTS
                })
            })
        }
        _ => unreachable!("import tool registration"),
    }
}
