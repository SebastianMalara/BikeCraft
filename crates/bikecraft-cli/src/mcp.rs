use std::{
    borrow::Cow,
    io::{self, BufRead, Write},
};

use serde::Deserialize;
use serde_json::{json, Value};

use crate::{catalog::MAX_SUPPLIED_BASE64_BYTES, engine::Engine, registry::Registry};

const PROTOCOLS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

#[derive(Default, PartialEq)]
enum State {
    #[default]
    Initial,
    AwaitingNotification,
    Ready,
}

pub const MAX_FRAME_BYTES: usize = 4 * 1024 * 1024;
const MAX_VERIFICATION_FRAME_BYTES: usize = MAX_FRAME_BYTES + MAX_SUPPLIED_BASE64_BYTES;
const RETAINED_LINE_CAPACITY: usize = 64 * 1024;

#[derive(Debug, PartialEq, Eq)]
enum LineRead {
    Eof,
    Frame,
    Oversized,
}

fn read_bounded_line(
    input: &mut impl BufRead,
    line: &mut Vec<u8>,
    max_bytes: usize,
) -> io::Result<LineRead> {
    line.clear();
    let mut oversized = false;
    let mut saw_any = false;
    loop {
        let buf = input.fill_buf()?;
        if buf.is_empty() {
            return Ok(if !saw_any {
                LineRead::Eof
            } else if oversized {
                LineRead::Oversized
            } else {
                LineRead::Frame
            });
        }
        saw_any = true;
        let nl = buf.iter().position(|&b| b == b'\n');
        let content_len = nl.unwrap_or(buf.len());
        let consume_len = nl.map_or(buf.len(), |i| i + 1);
        if !oversized {
            if content_len > max_bytes.saturating_sub(line.len()) {
                oversized = true;
                *line = Vec::new();
            } else {
                line.extend_from_slice(&buf[..content_len]);
            }
        }
        input.consume(consume_len);
        if nl.is_some() {
            return Ok(if oversized {
                LineRead::Oversized
            } else {
                LineRead::Frame
            });
        }
    }
}

pub fn serve(engine: &Engine, registry: &Registry) -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    serve_io(
        &mut input,
        &mut output,
        engine,
        registry,
        MAX_VERIFICATION_FRAME_BYTES,
    )
}

fn serve_io(
    input: &mut impl BufRead,
    output: &mut impl Write,
    engine: &Engine,
    registry: &Registry,
    max_frame_bytes: usize,
) -> io::Result<()> {
    let mut line = Vec::new();
    let mut state = State::default();
    loop {
        let response = match read_bounded_line(input, &mut line, max_frame_bytes)? {
            LineRead::Eof => break,
            LineRead::Oversized => Some(error(&Value::Null, -32600, "Frame exceeds maximum size")),
            LineRead::Frame => handle(&line, &mut state, engine, registry),
        };
        if let Some(response) = response {
            writeln!(output, "{response}")?;
            output.flush()?;
        }
        if line.capacity() > RETAINED_LINE_CAPACITY {
            line = Vec::new();
        }
    }
    Ok(())
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0", "id":id, "error":{"code":code, "message":message}})
}

fn verification_frame(line: &[u8]) -> bool {
    // Skip unrelated JSON fields before allocating a full request over the normal limit.
    #[derive(Deserialize)]
    struct Request<'a> {
        #[serde(borrow)]
        method: Cow<'a, str>,
        #[serde(borrow)]
        params: Params<'a>,
    }
    #[derive(Deserialize)]
    struct Params<'a> {
        #[serde(borrow)]
        name: Cow<'a, str>,
        #[serde(borrow)]
        arguments: ByteArguments<'a>,
    }
    #[derive(Deserialize)]
    struct ByteArguments<'a> {
        #[serde(borrow)]
        content_base64: Cow<'a, str>,
    }
    serde_json::from_slice::<Request<'_>>(line).is_ok_and(|request| {
        request.method == "tools/call"
            && matches!(
                request.params.name.as_ref(),
                "catalog_source_verify" | "component_asset_verify"
            )
            && line
                .len()
                .saturating_sub(request.params.arguments.content_base64.len())
                <= MAX_FRAME_BYTES
    })
}

fn handle(line: &[u8], state: &mut State, engine: &Engine, registry: &Registry) -> Option<Value> {
    let oversized = line.len() > MAX_FRAME_BYTES;
    if oversized && !verification_frame(line) {
        return Some(error(&Value::Null, -32600, "Frame exceeds maximum size"));
    }
    let Ok(request) = serde_json::from_slice::<Value>(line) else {
        return Some(if oversized {
            error(&Value::Null, -32600, "Frame exceeds maximum size")
        } else {
            error(&Value::Null, -32700, "Parse error")
        });
    };
    let id = request.get("id").unwrap_or(&Value::Null);
    let valid_id = id.is_string() || id.is_i64() || id.is_u64();
    let method = request["method"].as_str();
    if request["jsonrpc"] != "2.0" || method.is_none() || (request.get("id").is_some() && !valid_id)
    {
        return Some(error(
            if valid_id { id } else { &Value::Null },
            -32600,
            "Invalid Request",
        ));
    }
    let method = method.expect("validated method");
    if !valid_id {
        if method == "notifications/initialized" && *state == State::AwaitingNotification {
            *state = State::Ready;
        }
        return None;
    }
    let params = &request["params"];
    if !(params.is_object() || request.get("params").is_none()) {
        return Some(error(id, -32602, "Invalid params"));
    }
    let result = match method {
        "ping" => json!({}),
        "initialize" if *state == State::Initial => {
            let Some(requested) = params["protocolVersion"].as_str() else {
                return Some(error(id, -32602, "Invalid initialize params"));
            };
            if !params["capabilities"].is_object()
                || !params["clientInfo"]["name"].is_string()
                || !params["clientInfo"]["version"].is_string()
            {
                return Some(error(id, -32602, "Invalid initialize params"));
            }
            *state = State::AwaitingNotification;
            let version = if PROTOCOLS.contains(&requested) {
                requested
            } else {
                PROTOCOLS[0]
            };
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "BikeCraft", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "Bicycle geometry in mm/degrees. Read provenance and limitations. Catalog dimensions are not manufacturing certification. Run `bikecraft-cli skill bikecraft-mcp` for the embedded agent guide.",
            })
        }
        "initialize" => return Some(error(id, -32600, "Already initialized")),
        _ if *state != State::Ready => return Some(error(id, -32002, "Server not initialized")),
        "tools/list" => {
            if params.get("cursor").is_some() {
                return Some(error(id, -32602, "Invalid cursor"));
            }
            json!({"tools": registry.list()})
        }
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return Some(error(id, -32602, "Missing tool name"));
            };
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            if !arguments.is_object() {
                return Some(error(id, -32602, "Tool arguments must be an object"));
            }
            match registry.invoke_mcp(engine, name, arguments) {
                Ok(result) => {
                    let mut response = json!({
                        "content":[{"type":"text","text":result.value.to_string()}], "isError":false
                    });
                    if result.structured {
                        response["structuredContent"] = result.value;
                    }
                    response
                }
                Err(message) => json!({"content":[{"type":"text","text":message}], "isError":true}),
            }
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0", "id":id, "result":result}))
}

#[cfg(test)]
#[path = "../tests/provider/mod.rs"]
mod provider_tests;

#[cfg(test)]
#[path = "../tests/core_tools/mod.rs"]
mod core_tools_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufReader;

    #[cfg(not(feature = "step"))]
    #[test]
    fn cad_tools_explain_when_step_support_is_disabled() {
        let engine = Engine::load(None).unwrap();
        let registry = Registry::load().unwrap();
        let listed = registry.list();
        let spec: Value =
            serde_json::from_str(include_str!("../../../examples/albarda-m.json")).unwrap();
        let assembly: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/assembly_flat.json"
        )).unwrap();
        for (name, arguments) in [
            ("project_cad_plan", json!({"document":{}})),
            ("project_cad_step", json!({"document":{}})),
            ("frame_build", json!({"spec":spec})),
            ("document_build", json!({"document":{"assembly_version":1}})),
            ("tandem_build", json!({"document":{}})),
            ("bakfiets_build", json!({"document":{}})),
            ("power_unit_build", json!({"document":{}})),
            ("assembly_build", json!({"document":assembly})),
            ("beam_document_build", json!({"study":{}})),
            ("build_job_start", json!({"document":{}})),
            ("build_job_status", json!({"job_id":"0"})),
            ("build_job_bodies", json!({"job_id":"0"})),
            (
                "build_job_body_step",
                json!({"job_id":"0","body":"top_tube"}),
            ),
            ("build_job_cancel", json!({"job_id":"0"})),
            ("build_job_retry", json!({"job_id":"0"})),
            ("tandem_document_build", json!({"study":{}})),
            ("bakfiets_document_build", json!({"study":{}})),
            (
                "tube_interior_check",
                json!({"bundle":"b","role":"top_tube"}),
            ),
            (
                "tube_interior_check_stations",
                json!({"bundle":"b","role":"top_tube","fractions":[0.5]}),
            ),
            (
                "project_task_mount_catalog_reference",
                json!({"document":{},"component_id":"openframe-dl0009-v02"}),
            ),
        ] {
            assert!(listed
                .as_array()
                .unwrap()
                .iter()
                .any(|tool| tool["name"] == name));
            let request = json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
                "params":{"name":name,"arguments":arguments}});
            let reply = handle(
                &serde_json::to_vec(&request).unwrap(),
                &mut State::Ready,
                &engine,
                &registry,
            )
            .unwrap();
            assert_eq!(reply["result"]["isError"], true);
            assert!(
                reply["result"]["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains("no CAD/STEP support"),
                "{name}: {reply}"
            );
        }
    }

    #[test]
    fn verification_bytes_can_exceed_the_regular_frame_budget() {
        let engine = Engine::load(None).unwrap();
        let registry = Registry::load().unwrap();
        let content = "A".repeat(MAX_FRAME_BYTES);
        let byte_count = content.len() / 4 * 3;
        let sha256 = bikecraft_host::json::sha256_hex(&vec![0; byte_count]);
        let catalog = json!({
            "schema_version":1,"units":{"length":"mm","angle":"deg","mass":"g"},
            "sources":[{"id":"fixture","title":"Fixture","reviewed_on":"2026-01-01","sha256":sha256}],
            "tubes":[],"components":[],"curation":{}
        });
        let request = json!({
            "jsonrpc":"2.0","id":1,"method":"tools/call",
            "params":{"name":"catalog_source_verify","arguments":{
                "source_id":"fixture","catalog":catalog,"content_base64":content
            }}
        });
        let line = serde_json::to_vec(&request).unwrap();
        assert!(line.len() > MAX_FRAME_BYTES);
        let reply = handle(&line, &mut State::Ready, &engine, &registry).unwrap();
        assert_eq!(reply["result"]["isError"], false, "{reply}");
        let result: Value =
            serde_json::from_str(reply["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(result["bytes"], byte_count);
        assert_eq!(result["sha256"], sha256);
    }

    #[test]
    fn advertised_schema_rejects_an_extra_serialized_kinematics_key() {
        #[derive(serde::Serialize)]
        struct ExpandedPoint<'a> {
            #[serde(flatten)]
            coordinates: &'a Value,
            unadvertised: i32,
        }

        let engine = Engine::load(None).unwrap();
        let registry = Registry::load().unwrap();
        let tools = registry.list();
        let geometry = tools
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["name"] == "project_geometry")
            .unwrap();
        let schema = jsonschema::options()
            .with_draft(jsonschema::Draft::Draft202012)
            .build(&geometry["inputSchema"])
            .unwrap();
        let saved = bikecraft_host::project::parse(include_bytes!(
            "../../../tests/fixtures/core_contract/v1/saved_studies_assembly.json"
        ))
        .unwrap();
        let mut arguments = engine
            .run("project.geometry", json!({"document": saved}))
            .unwrap();
        assert!(schema.is_valid(&arguments));

        let point = &mut arguments["document"]["suspension_kinematics"]["axle"]["top_out"];
        *point = serde_json::to_value(ExpandedPoint {
            coordinates: point,
            unadvertised: 0,
        })
        .unwrap();
        assert!(point.get("unadvertised").is_some());
        assert!(!schema.is_valid(&arguments));
    }

    #[test]
    fn oversized_frame_is_rejected_and_subsequent_request_succeeds() {
        let engine = Engine::load(None).unwrap();
        let registry = Registry::load().unwrap();
        let padding = " ".repeat(256);
        let oversized = format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\",\"params\":{{{padding}}}}}\n"
        );
        let followup = "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n";
        let payload = format!("{oversized}{followup}");
        let mut reader = BufReader::with_capacity(64, payload.as_bytes());
        let mut out = Vec::new();

        serve_io(&mut reader, &mut out, &engine, &registry, 128).unwrap();

        let frames: Vec<Value> = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(frames.len(), 2, "{frames:?}");
        assert_eq!(frames[0]["id"], Value::Null);
        assert_eq!(frames[0]["error"]["code"], -32600);
        assert_eq!(frames[1]["id"], 2);
        assert_eq!(frames[1]["result"], json!({}));
    }

    #[test]
    fn typed_tools_accept_saved_frame_metadata() {
        let engine = Engine::load(None).unwrap();
        let registry = Registry::load().unwrap();
        let bytes =
            include_bytes!("../../../tests/fixtures/core_contract/v1/saved_studies_assembly.json");
        let saved = bikecraft_host::project::parse(bytes).unwrap();
        assert_eq!(bikecraft_host::project::save(&saved), bytes);
        let tools = [
            ("project_geometry", false),
            ("project_geometry", true),
            ("assembly_solve", true),
            ("assembly_draw", true),
        ];

        for (has_studies, has_standard) in
            [(true, true), (true, false), (false, true), (false, false)]
        {
            let mut frame = saved["frame"].clone();
            let frame_fields = frame.as_object_mut().unwrap();
            if !has_studies {
                frame_fields.remove("studies");
            }
            if !has_standard {
                frame_fields.remove("headset_standard");
            }
            for (name, wrapped) in tools {
                let mut document = frame.clone();
                if wrapped {
                    document = saved.clone();
                    document["frame"] = frame.clone();
                }
                let request = json!({
                    "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                    "params": {"name": name, "arguments": {"document": document}}
                });
                let reply = handle(
                    request.to_string().as_bytes(),
                    &mut State::Ready,
                    &engine,
                    &registry,
                )
                .unwrap();
                let result = &reply["result"];
                assert_eq!(
                    result["isError"], false,
                    "{name} (wrapped={wrapped}, studies={has_studies}, headset={has_standard}): {reply}"
                );
                let output: Value =
                    serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
                match name {
                    "project_geometry" => {
                        let returned = if wrapped {
                            &output["document"]["frame"]
                        } else {
                            &output["document"]
                        };
                        for key in ["studies", "headset_standard"] {
                            assert_eq!(returned.get(key), frame.get(key), "{name}: {key}");
                        }
                        if wrapped {
                            assert!(bikecraft_host::json::same(
                                &output["document"]["suspension_kinematics"],
                                &saved["suspension_kinematics"],
                            ));
                        }
                    }
                    "assembly_solve" => {
                        assert!(output["geometry"]["points"]["front_axle"].is_array())
                    }
                    "assembly_draw" => assert!(output["svg"].as_str().unwrap().contains("<svg")),
                    _ => unreachable!(),
                }
            }
        }
    }

    #[test]
    fn advertised_document_schema_rejects_bad_metadata_and_unknown_keys() {
        use bikecraft_core::documents::{HEADSET_LOWER_CODES, HEADSET_UPPER_CODES};

        let registry = Registry::load().unwrap();
        let saved: Value = serde_json::from_str(include_str!(
            "../../../examples/albarda-custom-assembly.json"
        ))
        .unwrap();
        let tools = registry.list();
        for (name, wrapped) in [
            ("project_geometry", false),
            ("project_geometry", true),
            ("assembly_solve", true),
            ("assembly_draw", true),
        ] {
            let tool = tools
                .as_array()
                .unwrap()
                .iter()
                .find(|t| t["name"] == name)
                .unwrap();
            let schema = &tool["inputSchema"];
            let ends = &schema["$defs"]["HeadsetStandard"]["properties"];
            assert_eq!(ends["upper"]["enum"], json!(HEADSET_UPPER_CODES));
            assert_eq!(ends["lower"]["enum"], json!(HEADSET_LOWER_CODES));
            let validator = jsonschema::validator_for(schema).unwrap();
            for (key, value) in [
                ("unexpected_frame_key", json!(true)),
                ("studies", json!([])),
                ("studies", json!({"unknown": {}})),
                (
                    "studies",
                    json!({"tandem": {"configuration": {"boom_x_mm": "731"}}}),
                ),
                ("studies", json!({"long_john": {"configuration": {}}})),
                (
                    "studies",
                    json!({"longtail": {"source": "preset", "project": {"configuration": {}}}}),
                ),
                (
                    "studies",
                    json!({"power_unit": {"configuration": {"battery_mount": "frame"}}}),
                ),
                ("headset_standard", json!(null)),
                ("headset_standard", json!({"top": "ZS44/28.6"})),
                ("headset_standard", json!({"lower": "ZS44/28.6"})),
            ] {
                let mut document = if wrapped {
                    saved.clone()
                } else {
                    saved["frame"].clone()
                };
                let frame = if wrapped {
                    &mut document["frame"]
                } else {
                    &mut document
                };
                frame[key] = value.clone();
                assert!(
                    !validator.is_valid(&json!({"document": document})),
                    "{name} (wrapped={wrapped}) accepted {key}={value}"
                );
            }
        }
    }

    #[test]
    fn read_bounded_line_caps_buffer_and_handles_oversized_eof() {
        let mut line = Vec::new();
        let data = vec![b'a'; 1024];
        let mut reader = BufReader::with_capacity(64, data.as_slice());
        assert_eq!(
            read_bounded_line(&mut reader, &mut line, 128).unwrap(),
            LineRead::Oversized
        );
        assert!(line.is_empty());
        assert_eq!(line.capacity(), 0);
        assert_eq!(
            read_bounded_line(&mut reader, &mut line, 128).unwrap(),
            LineRead::Eof
        );
    }
}
