use std::collections::HashSet;

use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::{adapters, engine::Engine};

pub type Arguments = Map<String, Value>;

type ProviderCall = fn(&str, Value) -> Result<Value, String>;
type Provider<'a> = (&'a str, &'a str, ProviderCall);

const PROVIDERS: &[Provider<'static>] = &[];
const PROVIDER_SCHEMA: &str = include_str!("../../../docs/specs/mcp-tool-spec.schema.json");

pub(crate) const INVALID_ARGUMENTS: &str =
    "BikeCraft tool failed. Check the inputs or local server log and retry.";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Adapter {
    Direct,
    Beam,
    BrakeEvidence,
    CadBuild,
    CadJob,
    CadTask,
    StudyDocument,
    Envelope,
    Catalog,
    AssetVerify,
    FrameGraph,
    ComponentCatalog,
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
    Import,
    ProjectArchive,
    ProjectShare,
}

#[derive(Deserialize)]
struct Table {
    definitions: Arguments,
    tools: Vec<MainEntry>,
}

#[derive(Deserialize)]
struct MainEntry {
    #[serde(flatten)]
    entry: Entry,
    operation: String,
    adapter: Adapter,
}

#[derive(Deserialize)]
struct ProviderSpec {
    provider: String,
    #[serde(default)]
    definitions: Arguments,
    tools: Vec<ProviderEntry>,
}

#[derive(Deserialize)]
struct ProviderEntry {
    #[serde(flatten)]
    entry: Entry,
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    description: String,
    input_schema: Value,
    #[serde(default)]
    definitions: Vec<String>,
    #[serde(default)]
    keep_null: Vec<String>,
    /// FastMCP's wrapped schema for a tool that returns a list.
    output_schema: Option<Value>,
}

enum Owner {
    Main { operation: String, adapter: Adapter },
    Provider(ProviderCall),
}

struct Tool {
    entry: Entry,
    owner: Owner,
    validator: jsonschema::Validator,
    output: Option<(Value, jsonschema::Validator)>,
}

pub struct ToolResult {
    pub value: Value,
    pub structured: bool,
}

pub struct Registry(Vec<Tool>);

impl Registry {
    pub fn load() -> Result<Self, String> {
        Self::with_providers(PROVIDERS)
    }

    pub(crate) fn with_providers(providers: &[Provider<'_>]) -> Result<Self, String> {
        let table: Table =
            serde_json::from_str(include_str!("tools.json")).map_err(|err| err.to_string())?;
        let mut tools = Vec::with_capacity(table.tools.len());
        let mut names = HashSet::new();
        for row in table.tools {
            tools.push(Tool::load(
                row.entry,
                Owner::Main {
                    operation: row.operation,
                    adapter: row.adapter,
                },
                &table.definitions,
                &mut names,
            )?);
        }

        if !providers.is_empty() {
            let schema: Value =
                serde_json::from_str(PROVIDER_SCHEMA).map_err(|err| err.to_string())?;
            let validator = jsonschema::options()
                .with_draft(jsonschema::Draft::Draft202012)
                .build(&schema)
                .map_err(|err| format!("Invalid provider spec schema: {err}"))?;
            for &(provider, raw_spec, call) in providers {
                let spec: Value = serde_json::from_str(raw_spec)
                    .map_err(|err| format!("Invalid provider spec for {provider}: {err}"))?;
                validator.validate(&spec).map_err(|err| {
                    format!(
                        "Invalid provider spec for {provider} at {}: {err}",
                        err.instance_path()
                    )
                })?;
                let spec: ProviderSpec =
                    serde_json::from_value(spec).map_err(|err| err.to_string())?;
                if spec.provider != provider {
                    return Err(format!(
                        "Provider {provider} declares itself as {}",
                        spec.provider
                    ));
                }
                let prefix = format!("{provider}_");
                for row in spec.tools {
                    let name = &row.entry.name;
                    if name.strip_prefix(&prefix).is_none_or(str::is_empty) {
                        return Err(format!(
                            "Provider tool {name} must start with {prefix} and have a suffix"
                        ));
                    }
                    tools.push(Tool::load(
                        row.entry,
                        Owner::Provider(call),
                        &spec.definitions,
                        &mut names,
                    )?);
                }
            }
        }
        Ok(Self(tools))
    }

    pub fn list(&self) -> Value {
        Value::Array(
            self.0
                .iter()
                .map(|tool| {
                    let mut listed = json!({
                        "name": tool.entry.name,
                        "description": tool.entry.description,
                        "inputSchema": tool.entry.input_schema,
                    });
                    if let Some((schema, _)) = &tool.output {
                        listed["outputSchema"] = schema.clone();
                    }
                    listed
                })
                .collect(),
        )
    }

    pub fn call(&self, engine: &Engine, name: &str, arguments: Value) -> Result<Value, String> {
        self.tool(name)?.call(engine, arguments)
    }

    fn tool(&self, name: &str) -> Result<&Tool, String> {
        self.0
            .iter()
            .find(|tool| tool.entry.name == name)
            .ok_or_else(|| "Unknown BikeCraft tool. Check the tool list and retry.".into())
    }

    pub fn invoke_mcp(
        &self,
        engine: &Engine,
        name: &str,
        mut arguments: Value,
    ) -> Result<ToolResult, String> {
        let tool = self.tool(name)?;
        let properties = &tool.entry.input_schema["properties"];
        bikecraft_core_cli::fastmcp::decode_json_strings_except(&mut arguments, |key| {
            properties
                .get(key)
                .is_none_or(|schema| schema["type"] == "string")
        });
        if matches!(
            tool.owner,
            Owner::Main {
                adapter: Adapter::BrakeEvidence,
                ..
            }
        ) {
            if let Some(inputs) = arguments.get_mut("inputs") {
                // In the legacy brake tools these were the top-level parameters.
                *inputs = bikecraft_core_cli::fastmcp::decode_json_strings(inputs);
            }
        }
        Ok(ToolResult {
            value: tool.call(engine, arguments)?,
            structured: tool.output.is_some(),
        })
    }
}

impl Tool {
    fn load(
        mut entry: Entry,
        owner: Owner,
        definitions: &Arguments,
        names: &mut HashSet<String>,
    ) -> Result<Self, String> {
        let mut output_schema = entry.output_schema.take();
        if !names.insert(entry.name.clone()) {
            return Err(format!("Duplicate tool name {}", entry.name));
        }
        if !entry.definitions.is_empty() {
            if entry.input_schema.get("$defs").is_some() {
                return Err(format!(
                    "Input schema for {} already declares $defs",
                    entry.name
                ));
            }
            let mut selected = Arguments::new();
            for name in &entry.definitions {
                let definition = definitions.get(name).ok_or_else(|| {
                    format!("Missing tool schema definition {name} for {}", entry.name)
                })?;
                selected.insert(name.clone(), definition.clone());
            }
            if let Some(schema) = &mut output_schema {
                if schema.get("$defs").is_some() {
                    return Err(format!(
                        "Output schema for {} already declares $defs",
                        entry.name
                    ));
                }
                schema["$defs"] = json!(selected);
            }
            entry.input_schema["$defs"] = selected.into();
        }
        let compile = |schema: &Value, direction| {
            jsonschema::options()
                .with_draft(jsonschema::Draft::Draft202012)
                .build(schema)
                .map_err(|err| format!("Invalid {direction} schema for {}: {err}", entry.name))
        };
        let validator = compile(&entry.input_schema, "input")?;
        let output = output_schema
            .map(|schema| compile(&schema, "output").map(|validator| (schema, validator)))
            .transpose()?;
        Ok(Self {
            entry,
            owner,
            validator,
            output,
        })
    }

    fn call(&self, engine: &Engine, arguments: Value) -> Result<Value, String> {
        let entry = &self.entry;
        if !self.validator.is_valid(&arguments) {
            if entry.name == "geometry_import_csv" && arguments["row"] == true {
                return Err(bikecraft_host::csv_import::MAPPED_ROW_MISSING.into());
            }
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

        match &self.owner {
            Owner::Provider(call) => {
                let arguments = Value::Object(payload);
                if !self.validator.is_valid(&arguments) {
                    return Err(INVALID_ARGUMENTS.into());
                }
                let value = call(&entry.name, arguments)?;
                if self
                    .output
                    .as_ref()
                    .is_some_and(|(_, validator)| !validator.is_valid(&value))
                {
                    return Err("BikeCraft tool returned an invalid result.".into());
                }
                Ok(value)
            }
            Owner::Main { operation, adapter } => {
                call_main(engine, &entry.name, operation, *adapter, payload)
            }
        }
    }
}

fn call_main(
    engine: &Engine,
    name: &str,
    operation: &str,
    adapter: Adapter,
    payload: Arguments,
) -> Result<Value, String> {
    // Only expose controlled field corrections. Keep raw parser errors and
    // arbitrary document contents out of MCP diagnostics.
    if matches!(name, "assembly_rider" | "project_rider") {
        let mut response =
            engine.execute(&json!({"contract_version":1,"operation":operation,"payload":payload}));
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
    match adapter {
        Adapter::ProjectArchive => crate::project_archive::call(engine, name, operation, payload),
        Adapter::CadJob => crate::cad_jobs::call(engine, name, payload),
        Adapter::CadTask => crate::cad_tasks::call(engine, name, payload),
        Adapter::Import => crate::imports::call(engine, name, operation, payload),
        Adapter::Parts => crate::parts::mcp_call(engine, name, payload.into()),
        Adapter::BrakeEvidence => bikecraft_core::brake_evidence::brake_mount_check(
            payload["check"].as_str().expect("validated brake check"),
            &payload["inputs"],
        ),
        Adapter::Beam => adapters::beam(engine, operation, payload),
        Adapter::ComponentCatalog => adapters::component_catalog(engine, operation, payload),
        Adapter::StudyDocument => adapters::study_document(engine, name, operation, payload),
        Adapter::FrameGraph => adapters::frame_graph(engine, operation, payload),
        _ => adapters::call(engine, name, operation, adapter, payload).map_err(str::to_owned),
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
