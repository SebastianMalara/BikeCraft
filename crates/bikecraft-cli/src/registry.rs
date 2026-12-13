use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::{adapters, engine::Engine};

pub type Arguments = Map<String, Value>;

const INVALID_ARGUMENTS: &str =
    "BikeCraft tool failed. Check the inputs or local server log and retry.";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Adapter {
    Direct,
    Envelope,
    Catalog,
    RenameDocument,
    Controls,
    PatchedReport,
    PatchReport,
    Variant,
    BagPdf,
    Workshop,
    Miter,
    Sheet,
    Visual,
    Drawing,
    Review,
    Gif,
    Bom,
    Connectivity,
    FrontStack,
    Parts,
}

#[derive(Deserialize)]
struct Table {
    definitions: Arguments,
    tools: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    description: String,
    operation: String,
    adapter: Adapter,
    input_schema: Value,
    #[serde(default)]
    definitions: Vec<String>,
    #[serde(default)]
    keep_null: Vec<String>,
}

struct Tool {
    entry: Entry,
    validator: jsonschema::Validator,
}

pub struct Registry(Vec<Tool>);

impl Registry {
    pub fn load() -> Result<Self, String> {
        let table: Table =
            serde_json::from_str(include_str!("tools.json")).map_err(|err| err.to_string())?;
        let mut tools = Vec::with_capacity(table.tools.len());
        for mut entry in table.tools {
            if !entry.definitions.is_empty() {
                let mut definitions = Arguments::new();
                for name in &entry.definitions {
                    let definition = table
                        .definitions
                        .get(name)
                        .ok_or_else(|| format!("Missing tool schema definition {name}"))?;
                    definitions.insert(name.clone(), definition.clone());
                }
                entry.input_schema["$defs"] = definitions.into();
            }
            let validator = jsonschema::options()
                .with_draft(jsonschema::Draft::Draft202012)
                .build(&entry.input_schema)
                .map_err(|err| format!("Invalid input schema for {}: {err}", entry.name))?;
            tools.push(Tool { entry, validator });
        }
        Ok(Self(tools))
    }

    pub fn list(&self) -> Value {
        Value::Array(
            self.0
                .iter()
                .map(|tool| {
                    json!({
                        "name": tool.entry.name,
                        "description": tool.entry.description,
                        "inputSchema": tool.entry.input_schema,
                    })
                })
                .collect(),
        )
    }

    pub fn call(&self, engine: &Engine, name: &str, arguments: Value) -> Result<Value, String> {
        let tool = self
            .0
            .iter()
            .find(|tool| tool.entry.name == name)
            .ok_or("Unknown BikeCraft tool. Check the tool list and retry.")?;
        let entry = &tool.entry;
        if !tool.validator.is_valid(&arguments) {
            return Err(INVALID_ARGUMENTS.into());
        }

        // FastMCP exposes the function parameters and ignores extra top-level
        // kwargs. Each core adapter receives only declared inputs and defaults.
        let empty = Arguments::new();
        let properties = entry.input_schema["properties"]
            .as_object()
            .unwrap_or(&empty);
        let payload: Arguments = properties
            .iter()
            .filter_map(|(name, schema)| {
                let value = arguments.get(name).or_else(|| schema.get("default"))?;
                if value.is_null() && !entry.keep_null.contains(name) {
                    return None;
                }
                Some((name.clone(), typed_argument(value, schema)))
            })
            .collect();

        // Only expose controlled field corrections. Keep raw parser errors and
        // arbitrary document contents out of MCP diagnostics.
        if matches!(name, "assembly_rider" | "project_rider") {
            let mut response = engine.execute(
                &json!({"contract_version":1,"operation":entry.operation,"payload":payload}),
            );
            if response["ok"] == true {
                return Ok(response["result"].take());
            }
            let error = &response["errors"][0];
            if error["path"]
                .as_str()
                .is_some_and(|p| p.starts_with("/payload/configuration/body_measurements/"))
            {
                return Err(error["message"]
                    .as_str()
                    .unwrap_or(INVALID_ARGUMENTS)
                    .into());
            }
            return Err(INVALID_ARGUMENTS.into());
        }
        if matches!(entry.adapter, Adapter::Parts) {
            return crate::parts::mcp_call(engine, name, payload.into());
        }
        adapters::call(engine, name, &entry.operation, entry.adapter, payload)
            .map_err(str::to_owned)
    }
}

fn typed_argument(value: &Value, schema: &Value) -> Value {
    // JSON Schema and FastMCP accept integral JSON numbers such as 2.0 for
    // integer parameters. The native wire structs use integer tokens.
    let integer = schema["type"] == "integer"
        || schema["anyOf"]
            .as_array()
            .is_some_and(|options| options.iter().any(|option| option["type"] == "integer"));
    if integer && value.is_f64() {
        let number = value.as_f64().expect("validated number");
        if (i64::MIN as f64..i64::MAX as f64).contains(&number) && number.fract() == 0.0 {
            return json!(number as i64);
        }
    }
    if let Some((items, types)) = value.as_array().zip(schema["prefixItems"].as_array()) {
        return Value::Array(
            items
                .iter()
                .enumerate()
                .map(|(index, item)| match types.get(index) {
                    Some(ty) => typed_argument(item, ty),
                    None => item.clone(),
                })
                .collect(),
        );
    }
    value.clone()
}
