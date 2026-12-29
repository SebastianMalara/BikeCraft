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
    pub parts_store: crate::parts::Store,
    pub(crate) resources: Resources,
    pub(crate) write_paths: Option<crate::write_paths::WritePaths>,
    /// `--catalog-file`, absolute, handed on to CAD workers.
    #[cfg(feature = "step")]
    pub(crate) catalog_file: Option<std::path::PathBuf>,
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
        let mut catalog: Value = serde_json::from_str(&raw).map_err(|error| error.to_string())?;
        // Also recognize the packaged base when explicitly supplied. Custom
        // catalogs are complete inputs and must keep their original contents.
        if raw == BUNDLED_CATALOG {
            bikecraft_host::parts::append_slider_catalog(&mut catalog)?;
        } else {
            bikecraft_core::catalog::validate(&catalog)?;
        }
        let resources = Resources::from_catalog(&catalog).map_err(|error| error.to_string())?;
        let provenance = json!({
            "catalog_source": source,
            "catalog_sha256": format!("{:x}", Sha256::digest(raw.as_bytes())),
        });
        Ok(Self {
            catalog,
            parts_store: Default::default(),
            resources,
            write_paths: Default::default(),
            #[cfg(feature = "step")]
            catalog_file: path
                .map(std::path::absolute)
                .transpose()
                .map_err(|e| e.to_string())?,
            provenance,
        })
    }

    /// The engine and catalog a CAD job is bound to: a retry needs the same.
    #[cfg(feature = "step")]
    pub(crate) fn identity(&self) -> Value {
        json!({
            "engine": bikecraft_core::engine_metadata(),
            "catalog_sha256": self.provenance["catalog_sha256"],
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
        } else {
            Err(core_rejection(&response))
        }
    }

    pub(crate) fn run_mapped(
        &self,
        operation: &str,
        payload: impl Into<Value>,
        public_message: impl FnOnce(&Value) -> Option<&str>,
    ) -> Result<Value, String> {
        let mut response = self.execute(&json!({
            "contract_version": 1,
            "operation": operation,
            "payload": payload.into(),
        }));
        if response["ok"] == true {
            return Ok(response["result"].take());
        }
        Err(public_message(&response["errors"][0])
            .unwrap_or_else(|| core_rejection(&response))
            .to_owned())
    }
}

pub fn core_rejection(response: &Value) -> &'static str {
    if response["errors"]
        .as_array()
        .is_some_and(|errors| errors.iter().any(|error| error["code"] == "geometry_error"))
    {
        "The geometry could not be resolved. Check the dimensions and component choices."
    } else {
        CORE_REJECTION
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn write_catalog(catalog: &Value) -> std::path::PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "bikecraft-cli-catalog-test-{}-{id}.json",
            std::process::id()
        ));
        std::fs::write(&path, serde_json::to_vec(catalog).unwrap()).unwrap();
        path
    }

    fn load_mutated(mutate: impl FnOnce(&mut Value)) -> Result<Engine, String> {
        let mut catalog: Value = serde_json::from_str(BUNDLED_CATALOG).unwrap();
        mutate(&mut catalog);
        let path = write_catalog(&catalog);
        let result = Engine::load(Some(&path));
        let _ = std::fs::remove_file(&path);
        result
    }

    #[test]
    fn bundled_catalog_loads() {
        assert!(Engine::load(None).is_ok());
    }

    #[test]
    fn alternate_catalog_rejects_duplicate_drivetrain_component_id() {
        let err = load_mutated(|catalog| {
            let drivetrain = catalog["components"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["drivetrain"].is_object())
                .unwrap()
                .clone();
            catalog["components"]
                .as_array_mut()
                .unwrap()
                .push(drivetrain);
        })
        .err()
        .expect("duplicate drivetrain component ID must be rejected");
        assert!(err.to_lowercase().contains("duplicate"), "{err}");
    }

    #[test]
    fn alternate_catalog_rejects_duplicate_source_id() {
        let err = load_mutated(|catalog| {
            let source = catalog["sources"][0].clone();
            catalog["sources"].as_array_mut().unwrap().push(source);
        })
        .err()
        .expect("duplicate source ID must be rejected");
        assert!(err.to_lowercase().contains("duplicate"), "{err}");
    }

    #[test]
    fn alternate_catalog_rejects_missing_source_reference() {
        let err = load_mutated(|catalog| {
            catalog["components"][0]["source_ids"] = json!(["missing-source"]);
        })
        .err()
        .expect("missing component source reference must be rejected");
        assert!(err.to_lowercase().contains("source"), "{err}");
    }

    #[test]
    fn alternate_catalog_rejects_missing_unofficial_citation_source() {
        let err = load_mutated(|catalog| {
            let row = catalog["components"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|row| {
                    row["unofficial_values"]
                        .as_object()
                        .is_some_and(|map| !map.is_empty())
                })
                .unwrap();
            let (_, evidence) = row["unofficial_values"]
                .as_object_mut()
                .unwrap()
                .iter_mut()
                .next()
                .unwrap();
            evidence["citations"][0]["source_id"] = json!("missing-unofficial-source");
        })
        .err()
        .expect("missing unofficial citation source must be rejected");
        assert!(
            err.to_lowercase().contains("citation") || err.to_lowercase().contains("source"),
            "{err}"
        );
    }
}
