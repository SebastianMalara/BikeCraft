use serde_json::{json, Value};

use crate::{
    catalog,
    engine::{Engine, ToolResult},
    registry::{Adapter, Arguments, INVALID_ARGUMENTS},
};

pub(crate) fn beam(engine: &Engine, operation: &str, payload: Arguments) -> Result<Value, String> {
    let mut result =
        engine.run_mapped(operation, payload, |error| match error["code"].as_str() {
            Some("validation_error") if error["path"] == "/payload/beam" => {
                Some(error["message"].as_str().unwrap_or(INVALID_ARGUMENTS))
            }
            Some("studio_invalid_input") => Some(INVALID_ARGUMENTS),
            _ => None,
        })?;
    Ok(match operation {
        "beam.document.load" => result["study"].take(),
        "beam.compile" => result["beam"].take(),
        _ => result,
    })
}

pub(crate) fn component_catalog(
    engine: &Engine,
    operation: &str,
    payload: Arguments,
) -> Result<Value, String> {
    engine.run_mapped(operation, payload, |error| {
        // These input paths use fixed catalog diagnostics. Other errors may include documents or IDs.
        (error["code"] == "validation_error"
            && matches!(
                error["path"].as_str(),
                Some(
                    "/payload/slot"
                        | "/payload/snapshot/id"
                        | "/payload/snapshot/parameters"
                        | "/payload/gear_rows"
                )
            ))
        .then(|| error["message"].as_str().unwrap_or(INVALID_ARGUMENTS))
    })
}

pub(crate) fn study_document(
    engine: &Engine,
    name: &str,
    operation: &str,
    mut payload: Arguments,
) -> Result<Value, String> {
    let (kind, action) = name.split_once("_document_").ok_or(INVALID_ARGUMENTS)?;
    match action {
        "apply_battery" => payload.insert("slot".into(), json!("battery")),
        "apply_housing" => payload.insert("slot".into(), json!("power_housing")),
        _ => payload.insert("kind".into(), json!(kind)),
    };
    engine.run_mapped(operation, payload, |error| match error["code"].as_str() {
        // Only the study validator's fixed public messages can reach the client.
        Some("study_document_rejected") => {
            Some(error["message"].as_str().unwrap_or(INVALID_ARGUMENTS))
        }
        Some("study_document_invalid") => Some(INVALID_ARGUMENTS),
        _ => None,
    })
}

pub(crate) fn frame_graph(
    engine: &Engine,
    operation: &str,
    payload: Arguments,
) -> Result<Value, String> {
    engine.run_mapped(operation, payload, |error| {
        if error["code"] == "frame_graph_refused" {
            error["message"].as_str()
        } else {
            None
        }
    })
}

pub fn call(
    engine: &Engine,
    name: &str,
    operation: &str,
    adapter: Adapter,
    mut args: Arguments,
) -> ToolResult {
    match adapter {
        Adapter::Parts
        | Adapter::BrakeEvidence
        | Adapter::Beam
        | Adapter::StudyDocument
        | Adapter::ComponentCatalog
        | Adapter::FrameGraph
        | Adapter::Import
        | Adapter::CadJob
        | Adapter::CadTask
        | Adapter::ProjectArchive => {
            unreachable!("tool is handled by the registry")
        }
        Adapter::Direct => engine.run(operation, args),
        Adapter::CadBuild => crate::cad_build::call(engine, name, args),
        Adapter::ProjectShare => crate::project_share::call(engine, name, args),
        Adapter::Envelope => Ok(engine.execute(&take(&mut args, "request"))),
        Adapter::Catalog => catalog::call(engine, name, operation, &args),
        Adapter::AssetVerify => {
            use bikecraft_host::asset_verify::{verify_asset_bytes, AssetError};
            let data = catalog::supplied_bytes(
                args["content_base64"]
                    .as_str()
                    .expect("validated base64 field"),
            )?;
            verify_asset_bytes(&data, &args["metadata"], false).map_err(|error| match error {
                AssetError::InvalidMetadata => INVALID_ARGUMENTS,
                AssetError::InvalidAsset(message) => message,
            })
        }
        Adapter::RenameDocument => {
            let from = if name == "spec_normalize" {
                "payload"
            } else {
                "spec"
            };
            rename(&mut args, from, "document");
            engine.run(operation, args)
        }
        Adapter::Controls => {
            let mut result = engine.run(operation, args)?;
            result["controls"] = preview(engine, &result["document"])?["controls"].take();
            Ok(result)
        }
        Adapter::PatchedReport | Adapter::PatchReport => {
            if matches!(adapter, Adapter::PatchReport) {
                args.entry("changes").or_insert_with(|| json!({}));
            }
            let mut result = engine.run(operation, args)?;
            let field = operation.strip_prefix("assembly.").expect("assembly edit");
            let mut solved =
                engine.run("assembly.solve", json!({"document": result["document"]}))?;
            if matches!(adapter, Adapter::PatchedReport) {
                result = json!({"document": result["document"]});
            }
            result[field] = solved[field].take();
            Ok(result)
        }
        Adapter::Variant => {
            let document = take(&mut args, "document");
            engine.run(operation, json!({"document": document, "options": args}))
        }
        Adapter::BagPdf => {
            if args.get("paper").is_some_and(|paper| paper == "full") {
                args.remove("paper");
            }
            engine.run(operation, args)
        }
        Adapter::Workshop => {
            let output = take(&mut args, "output");
            let document = take(&mut args, "document");
            let head = take(&mut args, "head_allowance_mm");
            let bb = take(&mut args, "bb_allowance_mm");
            let stock = take(&mut args, "stock");
            args.insert("head_top_allowance_mm".into(), head[0].clone());
            args.insert("head_bottom_allowance_mm".into(), head[1].clone());
            args.insert("bb_left_allowance_mm".into(), bb[0].clone());
            args.insert("bb_drive_allowance_mm".into(), bb[1].clone());
            let mut payload = json!({"document": document, "setup": args, "fillers": true});
            if stock.as_object().is_some_and(|fields| !fields.is_empty()) {
                payload["stock"] = stock;
            }
            let mut result = engine.run(operation, payload)?;
            if let Some((kind, name)) = output
                .as_str()
                .and_then(|kind| kind.strip_suffix("_csv").map(|name| (kind, name)))
            {
                return Ok(
                    json!({"format": "csv", "filename": format!("{name}.csv"), "csv": result[kind]}),
                );
            }
            let report = result.as_object_mut().expect("workshop report");
            for key in [
                "fixture_csv",
                "cutlist_csv",
                "inspection_csv",
                "drilling_csv",
                "stock_csv",
            ] {
                report.remove(key);
            }
            Ok(result)
        }
        Adapter::Miter => miter(engine, operation, args),
        Adapter::Sheet => {
            let document = take(&mut args, "document");
            reject_seatless(&document)?;
            let scope = select(&mut args, &["view", "components"]);
            let template = take(&mut args, "template");
            let settings = if template.is_null() {
                args.entry("scale").or_insert(Value::Null);
                args.into()
            } else if template.get("template_version").is_some() {
                template
            } else {
                return Err("Expected a versioned sheet template.");
            };
            let mut payload = scope;
            payload.insert("document".into(), document);
            payload.insert("settings".into(), settings);
            engine.run(operation, payload)
        }
        Adapter::Visual => {
            reject_seatless(&args["document"])?;
            engine.run(operation, args)
        }
        Adapter::Drawing => {
            if name == "frame_draw" {
                rename(&mut args, "spec", "document");
            }
            reject_seatless(&args["document"])?;
            let view = args["view"].clone();
            let mut result = engine.run(operation, args)?;
            let mut drawing = json!({"view":view,"svg":result["svg"].take()});
            if name == "project_drawing" {
                drawing["drawing"] = result["drawing"].take();
            }
            Ok(drawing)
        }
        Adapter::Review => Ok(preview(engine, &args["document"])?["project_review"].take()),
        Adapter::Gif => {
            let gif = select(&mut args, &["width_px", "delay_ms", "repeat", "boomerang"]);
            let study = match name {
                "morph_gif" => {
                    rename(&mut args, "start", "from");
                    rename(&mut args, "end", "to");
                    "morph"
                }
                "steering_gif" => "steering",
                _ => "rider",
            };
            engine.run(operation, json!({(study): args, "gif": gif}))
        }
        Adapter::Bom => {
            rename(&mut args, "components", "bom_components");
            let result = engine.run(operation, args)?;
            Ok(json!({
                "filename":"bikecraft-components.csv",
                "content_type":"text/csv",
                "csv":bom_csv(&result["mass_properties"]),
            }))
        }
        Adapter::Connectivity => connectivity(engine, operation, args),
        Adapter::FrontStack => front_stack(engine, operation, args),
    }
}

fn take(args: &mut Arguments, name: &str) -> Value {
    args.shift_remove(name).unwrap_or(Value::Null)
}

fn rename(args: &mut Arguments, from: &str, to: &str) {
    let value = take(args, from);
    args.insert(to.into(), value);
}

fn select(args: &mut Arguments, names: &[&str]) -> Arguments {
    names
        .iter()
        .filter_map(|&name| {
            args.shift_remove(name)
                .map(|value| (name.to_owned(), value))
        })
        .collect()
}

pub fn reject_seatless(document: &Value) -> Result<(), &'static str> {
    if document["geometry"]["topology"]["omit_seat_tube"] == true {
        return Err("Seat-tube-less topology is supported only by frame.connectivity and project.connectivity");
    }
    Ok(())
}

pub fn preview(engine: &Engine, document: &Value) -> ToolResult {
    reject_seatless(document)?;
    engine.run(
        "studio.preview",
        json!({"document": document, "view": "side"}),
    )
}

fn miter(engine: &Engine, operation: &str, mut args: Arguments) -> ToolResult {
    let output = take(&mut args, "output");
    if output != "pdf" && args.contains_key("paper") {
        return Err("Paper size applies only to PDF templates.");
    }
    if output == "pdf" || output == "dxf" {
        args.insert("template_format".into(), output.clone());
    } else if output == "svg" {
        // A drawing to print: refused, not left empty, when its captions do not fit.
        args.insert("include_template_geometry".into(), json!(true));
    }
    let mut result = engine.run(operation, args)?;
    let template_available = !result["template_svg"].is_null();
    result["template_available"] = json!(template_available);
    let fields = result.as_object_mut().expect("miter report");
    fields.remove("template_geometry");
    if output != "profile" {
        fields.remove("samples");
    }
    if output != "svg" {
        fields.remove("template_svg");
    }
    Ok(result)
}

fn connectivity(engine: &Engine, operation: &str, mut args: Arguments) -> ToolResult {
    let document = &args["document"];
    if document.get("study_document_version").is_some() {
        return Err("Saved study documents require the BikeCraft host adapter.");
    }
    if document["graph_version"] == 1 && document["kind"] == "graph" {
        if args.get("kind").is_some_and(|kind| kind != "graph") {
            return Err("Requested connectivity kind does not match the saved graph");
        }
        if args.contains_key("configuration") || args.contains_key("handlebar_deg") {
            return Err("Saved graphs already contain their datums and joints; remove overrides");
        }
        args.insert("kind".into(), json!("graph"));
    } else if !args.contains_key("kind") {
        return Err("Select a connectivity kind for a frame or assembly document");
    } else if args["kind"] == "beam" {
        return Err("Beam connectivity requires a saved beam study");
    }
    engine.run(operation, args)
}

fn front_stack(engine: &Engine, operation: &str, args: Arguments) -> ToolResult {
    let solved = engine.run(operation, json!({"document":args["document"]}))?;
    let front = &solved["front_end"];
    if front.is_null() {
        return Err("Mount a front end before checking the steerer stack.");
    }
    let points = &solved["geometry"]["points"];
    let datums = &front["datums"];
    let distance = |a: &Value, b: &Value| {
        a.as_array()
            .expect("resolved point")
            .iter()
            .zip(b.as_array().expect("resolved point"))
            .map(|(x, y)| {
                (x.as_f64().expect("coordinate") - y.as_f64().expect("coordinate")).powi(2)
            })
            .sum::<f64>()
            .sqrt()
    };
    let length = |id| {
        front["primitives"]
            .as_array()
            .expect("front end primitives")
            .iter()
            .find(|body| body["id"] == id)
            .map_or(0.0, |body| distance(&body["start_mm"], &body["end_mm"]))
    };
    let head = distance(&points["head_bottom"], &points["head_top"]);
    let spacers = length("spacers");
    let stem = length("stem_steerer_clamp");
    let model = json!({
        "head_tube_mm": head,
        "lower_headset_stack_mm": length("headset_lower"),
        "upper_headset_stack_mm": length("headset_upper"),
        "spacer_below_stem_mm": spacers,
        "stem_clamp_height_mm": stem,
        "required_to_stem_top_mm": distance(&datums["fork_crown"], &datums["steerer_top"]),
    });
    let names = [
        "lower_headset_stack_mm",
        "upper_headset_stack_mm",
        "available_steerer_mm",
    ];
    let measurements = args.get("measurements").unwrap_or(&Value::Null);
    let requested: Vec<_> = names
        .into_iter()
        .filter(|name| measurements[name].is_null())
        .collect();
    let supplied: Arguments = names
        .into_iter()
        .map(|name| (name.to_owned(), measurements[name].clone()))
        .collect();
    let required = supplied[names[0]]
        .as_f64()
        .zip(supplied[names[1]].as_f64())
        .map(|(lower, upper)| lower + upper + head + spacers + stem);
    let delta = required
        .zip(supplied[names[2]].as_f64())
        .map(|(required, available)| {
            let delta = available - required;
            if delta.abs() <= 1e-9 {
                0.0
            } else {
                delta
            }
        });
    let status = match delta {
        Some(delta) if delta < 0.0 => "short_of_nominal_top",
        Some(_) => "reaches_nominal_top",
        None => "unknown",
    };
    Ok(json!({
        "check": "front_stack_to_stem_top",
        "status": status,
        "model": model,
        "measurements": supplied,
        "measurements_requested": requested,
        "required_with_measured_headset_mm": required,
        "available_minus_required_mm": delta,
        "scope": concat!(
            "Axial reach to the nominal top of the stem. The measured headset values replace model ",
            "headset heights only in this calculation. The frame, spacer and clamp dimensions come ",
            "from the model. Cutting, clamping overlap, tapered sections, preload and compatibility ",
            "are outside this check."
        ),
    }))
}

fn bom_csv(properties: &Value) -> String {
    const COLUMNS: [&str; 15] = [
        "row_type",
        "id",
        "label",
        "category",
        "variant",
        "quantity",
        "status",
        "unit_mass_g",
        "known_mass_g",
        "mass_min_g",
        "mass_max_g",
        "center_x_mm",
        "center_y_mm",
        "center_z_mm",
        "record_json",
    ];
    const CABLE_COLUMNS: [&str; 5] = [
        "preset_id",
        "preset_revision",
        "nominal_length_mm",
        "route_status",
        "routing",
    ];
    let inventory = properties["inventory"].as_array().expect("inventory array");
    let cable_columns = if inventory.iter().any(|row| row.get("preset_id").is_some()) {
        &CABLE_COLUMNS[..]
    } else {
        &[]
    };
    let mut csv = String::new();
    csv_row(
        &mut csv,
        COLUMNS.iter().chain(cable_columns).map(|&name| json!(name)),
    );
    for (key, kind) in [
        ("inventory", "inventory"),
        ("orphan_components", "orphan"),
        ("loads", "load"),
    ] {
        for row in properties[key].as_array().expect("resolved mass rows") {
            let mut cells = vec![json!(kind)];
            cells.extend(COLUMNS[1..9].iter().map(|&name| row[name].clone()));
            cells.extend((0..2).map(|index| row["mass_interval_g"][index].clone()));
            cells.extend((0..3).map(|index| row["center_mm"][index].clone()));
            cells.push(row["record"].clone());
            cells.extend(cable_columns.iter().map(|&name| row[name].clone()));
            csv_row(&mut csv, cells);
        }
    }
    csv
}

fn csv_row(output: &mut String, cells: impl IntoIterator<Item = Value>) {
    for (index, cell) in cells.into_iter().enumerate() {
        if index != 0 {
            output.push(',');
        }
        let mut text = match cell {
            Value::Null => String::new(),
            Value::String(ref text) => text.clone(),
            Value::Bool(true) => "True".into(),
            Value::Bool(false) => "False".into(),
            _ => catalog::canonical_json(&cell),
        };
        if cell.is_string() || cell.is_object() || cell.is_array() {
            let stripped = text.trim_start();
            let leading = &text[..text.len() - stripped.len()];
            if leading.contains(['\t', '\r', '\n'])
                || stripped.starts_with(['=', '+', '-', '@', '−'])
            {
                text.insert(0, '\'');
            }
        }
        output.push('"');
        output.push_str(&text.replace('"', "\"\""));
        output.push('"');
    }
    output.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Registry;

    /// M9: a wrap refused only for its captions still gives this caller its
    /// numbers; the drawing to print stays refused.
    #[test]
    fn a_refused_template_keeps_the_numbers_for_a_tool_caller() {
        let (engine, registry) = (Engine::load(None).unwrap(), Registry::load().unwrap());
        let study: Value = serde_json::from_str(include_str!("../../../examples/custom-joint-frame-study.json")).unwrap();
        // Two ports on one spot of a 20 mm brace, with names wider than its wrap.
        let guides: Vec<Value> = ["a", "b"]
            .iter()
            .map(|c| json!({"id":c.repeat(32),"kind":"port","tube":"brace","length_mm":6,"width_mm":4,"channels":1,
                "stand_off_mm":0,"placement":{"reference":"start","offset_mm":60,"around":"angle","angle_deg":90}}))
            .collect();
        let fitted = engine.run("assembly.cables", json!({"document":study,"changes":{"guides":guides,"routes":[]}})).unwrap();
        let ask = |output: &str| {
            let arguments = json!({"document":fitted["document"],"joint":"extra:brace:start","output":output});
            registry.call(&engine, "frame_miter", arguments)
        };
        for output in ["summary", "profile"] {
            let result = ask(output).unwrap();
            assert_eq!(result["template_available"], false, "{output}");
            assert_eq!(result["template_unavailable"]["subcode"], "caption_room", "{output}");
            assert!(result["outer_depth_range_mm"].is_array(), "{output}");
        }
        assert!(ask("profile").unwrap()["samples"].as_array().unwrap().len() > 100);
        for output in ["svg", "pdf", "dxf"] {
            assert!(ask(output).is_err(), "{output}");
        }
    }
}
