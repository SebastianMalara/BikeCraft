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

pub const MAX_FRAME_BYTES: usize = 4 * 1024 * 1024;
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
            if line.len() + content_len > max_bytes {
                oversized = true;
                line.clear();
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
    serve_io(&mut input, &mut output, engine, registry, MAX_FRAME_BYTES)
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
        line.clear();
        if line.capacity() > RETAINED_LINE_CAPACITY {
            line = Vec::new();
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufReader;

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
    fn read_bounded_line_caps_buffer_and_handles_oversized_eof() {
        let mut line = Vec::new();
        let data = vec![b'a'; 1024];
        let mut reader = BufReader::with_capacity(64, data.as_slice());
        assert_eq!(
            read_bounded_line(&mut reader, &mut line, 128).unwrap(),
            LineRead::Oversized
        );
        assert!(line.is_empty());
        assert!(line.capacity() <= 128);
        assert_eq!(
            read_bounded_line(&mut reader, &mut line, 128).unwrap(),
            LineRead::Eof
        );
    }
}
