//! Native host only. The core library never reads these paths or stdin.
use bikecraft_core::{execute_json_bytes, CoreError, CoreResult, Resources};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{self, BufRead, Write},
    time::Instant,
};

fn preview_payload(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    for key in payload
        .as_object()
        .expect("validated request payload")
        .keys()
    {
        if !["document", "view"].contains(&key.as_str()) {
            return Err(CoreError::new(
                "validation_error",
                format!("/payload/{}", key.replace('~', "~0").replace('/', "~1")),
                "Unknown field",
            ));
        }
    }
    let document = payload
        .get("document")
        .ok_or_else(|| CoreError::new("validation_error", "/payload/document", "Field required"))?;
    let view = payload
        .get("view")
        .map_or(Some("side"), Value::as_str)
        .ok_or_else(|| CoreError::new("validation_error", "/payload/view", "Expected string"))?;
    bikecraft_presentation::preview(document, view, resources)
}

// Host presentation extension, separate from the pure domain operation list.
fn execute_host(input: &[u8], resources: &Resources) -> Value {
    let mut response = execute_json_bytes(input, resources);
    let Ok(request) = serde_json::from_slice::<Value>(input) else {
        return response;
    };
    if !matches!(
        request["operation"].as_str(),
        Some("studio.preview" | "studio.sheet")
    ) || response["errors"][0]["code"] != "unknown_operation"
    {
        return response;
    }
    let render = if request["operation"] == "studio.sheet" {
        bikecraft_presentation::sheet::from_payload
    } else {
        preview_payload
    };
    match render(&request["payload"], resources) {
        Ok(result) => {
            response["ok"] = json!(true);
            response["errors"] = json!([]);
            response["result"] = result;
        }
        Err(error) => response["errors"] = json!([error]),
    }
    response
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut catalog = None;
    let mut benchmark = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--capabilities" => {
                let mut capabilities = bikecraft_core::capabilities();
                capabilities["presentation"] = json!({"operation":"studio.preview","sheet_operation":"studio.sheet","version":1,"views":["side","top","cockpit"]});
                println!("{capabilities}");
                return Ok(());
            }
            "--catalog" => catalog = args.next(),
            "--benchmark" => {
                benchmark = Some(
                    args.next()
                        .ok_or("Expected sample count")?
                        .parse::<usize>()
                        .map_err(|e| e.to_string())?,
                )
            }
            "--help" | "-h" => {
                println!("bikecraft-core-cli --catalog FILE [--benchmark N]\nbikecraft-core-cli --capabilities\nOne contract request/response per JSON line. Benchmark uses 10 warmups and excludes JSON parsing and serialization.");
                return Ok(());
            }
            _ => return Err(format!("Unknown argument: {arg}")),
        }
    }
    if matches!(benchmark, Some(0)) {
        return Err("Benchmark sample count must be positive".into());
    }
    let path = catalog.ok_or("--catalog FILE is required")?;
    let raw = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let catalog_sha256 = format!("{:x}", Sha256::digest(raw.as_bytes()));
    let resources =
        Resources::from_catalog(&serde_json::from_str(&raw).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let mut line = Vec::new();
    let mut stdout = io::stdout().lock();
    loop {
        line.clear();
        if input
            .read_until(b'\n', &mut line)
            .map_err(|e| e.to_string())?
            == 0
        {
            break;
        }
        let mut result = if let Some(count) = benchmark {
            let request: Value = serde_json::from_slice(&line).map_err(|e| e.to_string())?;
            let action = || bikecraft_core::execute(&request, &resources);
            let first_start = Instant::now();
            let first = action();
            let first_call_ms = first_start.elapsed().as_secs_f64() * 1000.;
            if first["ok"] != true {
                return Err(first.to_string());
            }
            for _ in 0..10 {
                std::hint::black_box(action());
            }
            let samples: Vec<f64> = (0..count)
                .map(|_| {
                    let start = Instant::now();
                    std::hint::black_box(action());
                    start.elapsed().as_secs_f64() * 1000.
                })
                .collect();
            json!({"result":first,"samples_ms":samples,"first_call_ms":first_call_ms,"warmups":10})
        } else {
            execute_host(&line, &resources)
        };
        let response = if benchmark.is_some() {
            &mut result["result"]
        } else {
            &mut result
        };
        response["host_adapter"] = json!({"catalog_source":path,"catalog_sha256":catalog_sha256});
        writeln!(stdout, "{result}").map_err(|e| e.to_string())?;
        stdout.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(2);
    }
}
