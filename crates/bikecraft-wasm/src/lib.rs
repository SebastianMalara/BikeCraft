use bikecraft_core::{CoreError, Resources};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Engine {
    resources: Resources,
}

#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new(catalog_json: &str) -> Result<Engine, JsValue> {
        let value: Value =
            serde_json::from_str(catalog_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let resources =
            Resources::from_catalog(&value).map_err(|e| JsValue::from_str(&e.to_string()))?;
        Ok(Self { resources })
    }
    pub fn capabilities(&self) -> String {
        let mut value = bikecraft_core::capabilities();
        value["engine"]["id"] = json!("rust-wasm");
        value["preview"] = json!({"version": 1, "sheet": 1, "construction": 1, "comparison": 1, "morph": 1, "steering_animation": 1, "rider_animation": 1, "views": ["side", "top", "seat_plan", "cockpit"]});
        value.to_string()
    }
    pub fn execute(&self, request_json: &str) -> String {
        let mut response = bikecraft_core::execute_json(request_json, &self.resources);
        response["engine"]["id"] = json!("rust-wasm");
        if let Some(engine) = response.pointer_mut("/result/engine_metadata/engine/id") {
            *engine = json!("rust-wasm");
        }
        response.to_string()
    }
    pub fn preview(&self, document_json: &str, view: &str, language: Option<String>) -> String {
        let outcome = serde_json::from_str(document_json)
            .map_err(|e| CoreError::new("invalid_request", "/document", e.to_string()))
            .and_then(|document| {
                bikecraft_presentation::preview_in_language(
                    &document,
                    view,
                    &self.resources,
                    language.map(Value::String).as_ref(),
                    None,
                )
            });
        presentation_response(outcome)
    }
    pub fn preview_switchable(&self, document_json: &str, view: &str) -> String {
        let outcome = serde_json::from_str(document_json)
            .map_err(|e| CoreError::new("invalid_request", "/document", e.to_string()))
            .and_then(|document| {
                bikecraft_presentation::preview_switchable(&document, view, &self.resources)
            });
        presentation_response(outcome)
    }
    pub fn tube_bend(&self, input: &str) -> String {
        let outcome = serde_json::from_str(input)
            .map_err(|e| CoreError::validation(e.to_string()))
            .and_then(|v| bikecraft_presentation::tube_bend::change(&v, &self.resources));
        presentation_response(outcome)
    }
    pub fn component_edit(&self, input: &str) -> String {
        let outcome = serde_json::from_str(input)
            .map_err(|e| CoreError::validation(e.to_string()))
            .and_then(|v| bikecraft_presentation::component_edit::change(&v, &self.resources));
        presentation_response(outcome)
    }
    pub fn tube_editor(&self, input: &str) -> String {
        let outcome = serde_json::from_str(input)
            .map_err(|e| CoreError::validation(e.to_string()))
            .and_then(|v| bikecraft_presentation::tube_editor::change(&v, &self.resources));
        presentation_response(outcome)
    }
    pub fn set_side_dimension(&self, input: &str) -> String {
        let outcome = serde_json::from_str(input)
            .map_err(|e| CoreError::validation(e.to_string()))
            .and_then(|v| bikecraft_presentation::side_dimensions::change(&v, &self.resources));
        presentation_response(outcome)
    }
    pub fn move_node(&self, input: &str) -> String {
        let outcome = serde_json::from_str(input)
            .map_err(|e| CoreError::validation(e.to_string()))
            .and_then(|v| bikecraft_presentation::direct_edit::preview(&v, &self.resources));
        presentation_response(outcome)
    }
    pub fn component_drawing(&self, svg: &str, components: &str) -> String {
        let outcome = serde_json::from_str(components)
            .map_err(|e| CoreError::validation(e.to_string()))
            .and_then(|value| bikecraft_presentation::component_export::filter_svg(svg, &value))
            .map(|svg| json!(svg));
        presentation_response(outcome)
    }
    pub fn component_inventory(&self, report: &str, components: &str) -> String {
        let outcome = (|| {
            let parse = |value| {
                serde_json::from_str(value).map_err(|e| CoreError::validation(e.to_string()))
            };
            bikecraft_presentation::component_export::filter_inventory(
                &parse(report)?,
                &parse(components)?,
            )
        })();
        presentation_response(outcome)
    }
    pub fn dxf_source(&self, payload_json: &str) -> String {
        let outcome = serde_json::from_str(payload_json)
            .map_err(|e| CoreError::new("invalid_request", "/payload", e.to_string()))
            .and_then(|payload| bikecraft_presentation::dxf_source(&payload, &self.resources));
        presentation_response(outcome)
    }
    pub fn sheet(&self, payload_json: &str) -> String {
        let outcome = serde_json::from_str(payload_json)
            .map_err(|e| CoreError::new("invalid_request", "/payload", e.to_string()))
            .and_then(|payload| {
                bikecraft_presentation::sheet::from_payload(&payload, &self.resources)
            });
        presentation_response(outcome)
    }
    pub fn construction_fields(&self) -> String {
        presentation_response(Ok(bikecraft_presentation::construction::catalog()))
    }
    pub fn construction(&self, payload_json: &str) -> String {
        let outcome = serde_json::from_str(payload_json)
            .map_err(|e| CoreError::new("invalid_request", "/payload", e.to_string()))
            .and_then(|payload| {
                bikecraft_presentation::construction::from_payload(&payload, &self.resources)
            });
        presentation_response(outcome)
    }
    pub fn compare(&self, payload_json: &str) -> String {
        let outcome = serde_json::from_str(payload_json)
            .map_err(|e| CoreError::new("invalid_request", "/payload", e.to_string()))
            .and_then(|payload| {
                bikecraft_presentation::comparison::from_payload(&payload, &self.resources)
            });
        presentation_response(outcome)
    }
    pub fn calibrate_photo(&self, payload_json: &str) -> String {
        let outcome = serde_json::from_str(payload_json)
            .map_err(|e| CoreError::new("invalid_request", "/payload", e.to_string()))
            .and_then(|payload| {
                bikecraft_presentation::comparison::calibration(&payload, &self.resources)
            });
        presentation_response(outcome)
    }
    pub fn morph(&self, payload_json: &str) -> String {
        let outcome = serde_json::from_str(payload_json)
            .map_err(|e| CoreError::new("invalid_request", "/payload", e.to_string()))
            .and_then(|payload| {
                bikecraft_presentation::morph::from_payload(&payload, &self.resources)
            });
        presentation_response(outcome)
    }
    pub fn rider_animation(&self, payload_json: &str) -> String {
        let outcome = serde_json::from_str(payload_json)
            .map_err(|e| CoreError::new("invalid_request", "/payload", e.to_string()))
            .and_then(|payload| {
                bikecraft_presentation::rider_animation::from_payload(&payload, &self.resources)
            });
        presentation_response(outcome)
    }
    pub fn steering_animation(&self, payload_json: &str) -> String {
        let outcome = serde_json::from_str(payload_json)
            .map_err(|e| CoreError::new("invalid_request", "/payload", e.to_string()))
            .and_then(|payload| {
                bikecraft_presentation::steering_animation::from_payload(&payload, &self.resources)
            });
        presentation_response(outcome)
    }
}

fn presentation_response(outcome: bikecraft_core::CoreResult<Value>) -> String {
    let mut response = json!({"contract_version":1,"engine":{"id":"rust-wasm","version":env!("CARGO_PKG_VERSION")},"ok":outcome.is_ok(),"errors":[]});
    match outcome {
        Ok(result) => response["result"] = result,
        Err(error) => response["errors"] = json!([error]),
    }
    response.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_exposes_kinematics_operations() {
        let engine = Engine::new(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let capabilities: Value = serde_json::from_str(&engine.capabilities()).unwrap();
        for operation in [
            "kinematics.solve",
            "kinematics.pose",
            "project.kinematics.apply",
        ] {
            assert!(capabilities["operations"]
                .as_array()
                .unwrap()
                .contains(&json!(operation)));
        }
        let study: Value = serde_json::from_str(include_str!(
            "../../bikecraft-core/src/kinematics/fixtures/horst_four_bar.json"
        ))
        .unwrap();
        let execute = |operation, payload| {
            let request = json!({"contract_version":1,"operation":operation,"payload":payload});
            let response: Value =
                serde_json::from_str(&engine.execute(&request.to_string())).unwrap();
            assert_eq!(response["ok"], true, "{response}");
            response["result"].clone()
        };
        let sweep = execute(
            "kinematics.solve",
            json!({"study": study, "sample_count": 3}),
        );
        let pose = execute("kinematics.pose", json!({"study": study, "fraction": 0.5}));
        assert_eq!(sweep["poses"][1], pose);
        let document = execute("project.new", json!({"preset": "gravel"}));
        let applied = execute(
            "project.kinematics.apply",
            json!({"document": document["document"], "study": study}),
        );
        let saved = execute("document.normalize", applied);
        let reopened = &saved["document"]["suspension_kinematics"];
        assert_eq!(
            execute(
                "kinematics.pose",
                json!({"study": reopened, "fraction": 0.5})
            ),
            pose
        );
    }

    #[test]
    fn engine_executes_cad_plan() {
        let engine = Engine::new(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let capabilities: Value = serde_json::from_str(&engine.capabilities()).unwrap();
        assert!(capabilities["operations"]
            .as_array()
            .unwrap()
            .contains(&json!("project.cad_plan")));
        let document: Value =
            serde_json::from_str(include_str!("../../../examples/advanced-tubing.json")).unwrap();
        let request = json!({
            "contract_version":1,"operation":"project.cad_plan","request_id":"cad-example",
            "payload":{"document":document}
        });
        let response: Value = serde_json::from_str(&engine.execute(&request.to_string())).unwrap();
        assert_eq!(response["ok"], true, "{response}");
        assert_eq!(response["engine"]["id"], "rust-wasm");
        assert_eq!(response["request_id"], "cad-example");
        let plan: bikecraft_core::cad::Plan =
            serde_json::from_value(response["result"].clone()).unwrap();
        assert_eq!(plan.profile, "frame");
        assert_eq!(plan.bodies.len(), 9);
        assert!(plan
            .bodies
            .iter()
            .any(|body| matches!(body.shape, bikecraft_core::cad::Shape::SectionLoft { .. })));
    }

    #[test]
    fn engine_executes_cad_mesh() {
        let engine = Engine::new(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let capabilities: Value = serde_json::from_str(&engine.capabilities()).unwrap();
        assert!(capabilities["operations"]
            .as_array()
            .unwrap()
            .contains(&json!("project.cad_mesh")));
        let document: Value =
            serde_json::from_str(include_str!("../../../examples/advanced-tubing.json")).unwrap();
        let request = json!({
            "contract_version":1,"operation":"project.cad_mesh","request_id":"cad-example",
            "payload":{"document":document}
        });
        let response: Value = serde_json::from_str(&engine.execute(&request.to_string())).unwrap();
        assert_eq!(response["ok"], true, "{response}");
        assert_eq!(response["engine"]["id"], "rust-wasm");
        assert_eq!(response["request_id"], "cad-example");
        let mesh: bikecraft_core::cad::PreviewMesh =
            serde_json::from_value(response["result"].clone()).unwrap();
        assert_eq!(mesh.bodies.len(), 9);
        assert!(mesh.bodies.iter().all(|body| !body.indices.is_empty()));
    }

    #[test]
    fn engine_exposes_beam_operations() {
        let engine = Engine::new(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let capabilities: Value = serde_json::from_str(&engine.capabilities()).unwrap();
        for operation in ["beam.document.create", "beam.document.load", "beam.compile"] {
            assert!(capabilities["operations"]
                .as_array()
                .unwrap()
                .contains(&json!(operation)));
        }
        let study: Value =
            serde_json::from_str(include_str!("../../../examples/beam-plate-path-study.json"))
                .unwrap();
        let execute = |operation, payload| {
            let request = json!({"contract_version":1,"operation":operation,"payload":payload});
            serde_json::from_str::<Value>(&engine.execute(&request.to_string())).unwrap()
        };
        let created = execute(
            "beam.document.create",
            json!({"document":study["reference_assembly"],"rear_support":study["rear_support"]}),
        );
        assert_eq!(created["ok"], true, "{created}");
        let mut document = created["result"].clone();
        let loaded = execute("beam.document.load", json!({"study":document}));
        assert_eq!(loaded["ok"], true, "{loaded}");
        let plan = execute("beam.compile", json!({"study":document}));
        assert_eq!(plan["ok"], true, "{plan}");
        assert_eq!(
            plan["result"]["engine_metadata"]["engine"]["id"],
            "rust-wasm"
        );
        assert_eq!(plan["result"]["beam"], loaded["result"]["beam"]);

        document["rear_support"]["axle_length_mm"] = json!(1);
        let invalid = execute("beam.document.load", json!({"study":document}));
        assert_eq!(invalid["ok"], false);
        assert_eq!(
            invalid["errors"][0]["message"],
            "Beam axle must span both dropout plates"
        );
    }
}
