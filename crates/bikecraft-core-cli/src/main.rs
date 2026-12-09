//! Native host command for the versioned core contract.
use bikecraft_core::Resources;
use bikecraft_core_cli::execute_host;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{self, BufRead, Write},
    time::Instant,
};

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut catalog = None;
    let mut benchmark = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--capabilities" => {
                let mut capabilities = bikecraft_core::capabilities();
                capabilities["presentation"] = json!({"operation":"studio.preview","sheet_operation":"studio.sheet","pdf_operation":"studio.pdf","dxf_operation":"studio.dxf","raster_operation":"studio.raster","batch_operation":"studio.batch","construction_operation":"studio.construction","construction_fields_operation":"studio.construction_fields","compare_operation":"studio.compare","calibrate_photo_operation":"studio.calibrate_photo","morph_operation":"studio.morph","morph_gif_operation":"studio.morph_gif","steering_animation_operation":"studio.steering_animation","steering_gif_operation":"studio.steering_gif","rider_animation_operation":"studio.rider_animation","rider_gif_operation":"studio.rider_gif","version":1,"views":["side","top","seat_plan","cockpit"]});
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
