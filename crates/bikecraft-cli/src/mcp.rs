use std::io::{self, BufRead, Write};

use serde_json::{json, Value};

use crate::{engine::Engine, registry::Registry};

const PROTOCOLS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

#[derive(Default, PartialEq)]
enum State {
    #[default]
    Initial,
    AwaitingNotification,
    Ready,
}

pub fn serve(engine: &Engine, registry: &Registry) -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut line = Vec::new();
    let mut state = State::default();
    while input.read_until(b'\n', &mut line)? != 0 {
        if let Some(response) = handle(&line, &mut state, engine, registry) {
            writeln!(output, "{response}")?;
            output.flush()?;
        }
        line.clear();
    }
    Ok(())
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0", "id":id, "error":{"code":code, "message":message}})
}

fn handle(line: &[u8], state: &mut State, engine: &Engine, registry: &Registry) -> Option<Value> {
    let Ok(request) = serde_json::from_slice::<Value>(line) else {
        return Some(error(&Value::Null, -32700, "Parse error"));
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
                "instructions": "Bicycle geometry in mm/degrees. Read provenance and limitations. Catalog dimensions are not manufacturing certification.",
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
            match registry.call(engine, name, arguments) {
                Ok(value) => {
                    json!({"content":[{"type":"text","text":value.to_string()}], "isError":false})
                }
                Err(message) => json!({"content":[{"type":"text","text":message}], "isError":true}),
            }
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0", "id":id, "result":result}))
}
