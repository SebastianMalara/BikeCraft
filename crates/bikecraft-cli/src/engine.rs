use std::path::Path;

use bikecraft_core::Resources;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const BUNDLED_CATALOG: &str = include_str!("../../../src/bikecraft/data/catalog.json");
const CORE_REJECTION: &str =
    "The native core rejected the request. Check the input document and tool parameters.";

pub type ToolResult = Result<Value, &'static str>;

pub struct Engine {
    pub catalog: Value,
    resources: Resources,
    provenance: Value,
}

impl Engine {
    pub fn load(path: Option<&Path>) -> Result<Self, String> {
        let (raw, source) = match path {
            Some(path) => (
                std::fs::read_to_string(path)
                    .map_err(|error| format!("Cannot read catalog {}: {error}", path.display()))?,
                path.display().to_string(),
            ),
            None => (
                BUNDLED_CATALOG.to_owned(),
                "embedded:catalog.json".to_owned(),
            ),
        };
        let catalog: Value = serde_json::from_str(&raw).map_err(|error| error.to_string())?;
        for field in ["tubes", "components", "sources"] {
            if !catalog[field].is_array() {
                return Err(format!("Catalog requires an array named {field}"));
            }
        }
        let resources = Resources::from_catalog(&catalog).map_err(|error| error.to_string())?;
        let provenance = json!({
            "catalog_source": source,
            "catalog_sha256": format!("{:x}", Sha256::digest(raw.as_bytes())),
        });
        Ok(Self {
            catalog,
            resources,
            provenance,
        })
    }

    pub fn execute(&self, request: &Value) -> Value {
        let input = serde_json::to_vec(request).expect("serializable JSON");
        let mut response = bikecraft_core_cli::execute_host(&input, &self.resources);
        response["host_adapter"] = self.provenance.clone();
        response
    }

    pub fn run(&self, operation: &str, payload: impl Into<Value>) -> ToolResult {
        let mut response = self.execute(&json!({
            "contract_version": 1,
            "operation": operation,
            "payload": payload.into(),
        }));
        if response["ok"] == true {
            Ok(response["result"].take())
        } else if response["errors"]
            .as_array()
            .is_some_and(|errors| errors.iter().any(|error| error["code"] == "geometry_error"))
        {
            Err("The geometry could not be resolved. Check the dimensions and component choices.")
        } else {
            Err(CORE_REJECTION)
        }
    }
}
