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
        if ![
            "document",
            "view",
            "chainline",
            "language",
            "components",
            "bom_components",
        ]
        .contains(&key.as_str())
        {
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
    use bikecraft_presentation::PlanChainline;
    let chainline = match payload.get("chainline").map(Value::as_str) {
        None => None,
        Some(Some("active")) => Some(PlanChainline::Active),
        Some(Some("mean")) => Some(PlanChainline::Mean),
        _ => {
            return Err(CoreError::new(
                "validation_error",
                "/payload/chainline",
                "Expected active or mean",
            ))
        }
    };
    let mut result = bikecraft_presentation::preview_in_language(
        document,
        view,
        resources,
        payload.get("language"),
        chainline,
    )?;
    if let Some(components) = payload.get("components") {
        result["svg"] = json!(bikecraft_presentation::component_export::filter_svg(
            result["svg"].as_str().expect("generated SVG"),
            components,
        )?);
    }
    if let Some(components) = payload.get("bom_components") {
        result["mass_properties"] = bikecraft_presentation::component_export::filter_inventory(
            &result["mass_properties"],
            components,
        )?;
    }
    Ok(result)
}

fn dxf_payload(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let source = bikecraft_presentation::dxf_source(payload, resources)?;
    let svg = source["svg"].as_str().expect("generated SVG");
    let view = source["view"].as_str().expect("validated view");
    let revision = source["revision"].as_str().expect("revision hash");
    let dxf = bikecraft_sheet_pdf::dxf::encode(svg, view, revision)
        .map_err(|message| CoreError::new("dxf_export_error", "/payload", message))?;
    Ok(
        json!({"content_type":"application/dxf","filename":format!("bikecraft-{view}.dxf"),
        "dxf":dxf,"view":view,"revision":revision,"units":"mm","scale":1}),
    )
}

fn bag_pdf_payload(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let Some(fields) = payload.as_object() else {
        return Err(CoreError::new(
            "validation_error",
            "/payload",
            "Expected document and optional paper",
        ));
    };
    if fields.keys().any(|key| key != "document" && key != "paper") {
        return Err(CoreError::new(
            "validation_error",
            "/payload",
            "Expected document and optional paper",
        ));
    }
    let document = fields
        .get("document")
        .ok_or_else(|| CoreError::new("validation_error", "/payload/document", "Field required"))?;
    let a4 = match fields.get("paper").map(Value::as_str) {
        None | Some(Some("full")) => false,
        Some(Some("a4")) => true,
        _ => {
            return Err(CoreError::new(
                "validation_error",
                "/payload/paper",
                "Expected full or a4",
            ))
        }
    };
    let request = json!({"contract_version":1,"operation":"project.frame_bag_template","payload":{"document":document}});
    let response = execute_json_bytes(&serde_json::to_vec(&request).unwrap(), resources);
    if response["ok"] != true {
        let e = &response["errors"][0];
        return Err(CoreError::new(
            e["code"].as_str().unwrap_or("geometry_error"),
            e["path"].as_str().unwrap_or("/payload/document"),
            e["message"]
                .as_str()
                .unwrap_or("Cannot generate bag template"),
        ));
    }
    let result = &response["result"];
    let sheet = bikecraft_sheet_pdf::Sheet {
        svg: result["svg"].as_str().unwrap().to_string(),
        page_mm: [
            format!("{:.6}", result["width_mm"].as_f64().unwrap())
                .parse()
                .unwrap(),
            format!("{:.6}", result["height_mm"].as_f64().unwrap())
                .parse()
                .unwrap(),
        ],
    };
    if a4 {
        let (pdf, [columns, rows]) = bikecraft_sheet_pdf::encode_bag_a4(&sheet)
            .map_err(|message| CoreError::new("pdf_export_error", "/payload/document", message))?;
        return Ok(json!({
            "content_type":"application/pdf", "filename":"frame-bag-template-a4.pdf",
            "content_base64":STANDARD.encode(pdf), "width_mm":210, "height_mm":297,
            "pages":columns * rows, "columns":columns, "rows":rows, "overlap_mm":10,
            "scope":"nominal_outline",
        }));
    }
    let pdf = bikecraft_sheet_pdf::encode_bag_template(sheet).map_err(|_| {
        CoreError::new(
            "pdf_export_error",
            "/payload/document",
            "Bag PDF page must be between 100 and 2000 mm on each side.",
        )
    })?;
    Ok(
        json!({"content_type":"application/pdf", "filename":"frame-bag-template.pdf", "content_base64":STANDARD.encode(pdf), "width_mm":result["width_mm"], "height_mm":result["height_mm"], "scope":"nominal_outline"}),
    )
}

fn pdf_payload(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use bikecraft_sheet_pdf::{Sheet, MAX_PAGES};

    if payload.as_object().is_none_or(|object| object.len() != 1) {
        return Err(CoreError::new(
            "validation_error",
            "/payload",
            "Expected only pages",
        ));
    }
    let pages = payload["pages"]
        .as_array()
        .filter(|pages| (1..=MAX_PAGES).contains(&pages.len()))
        .ok_or_else(|| {
            CoreError::new(
                "validation_error",
                "/payload/pages",
                format!("Expected 1–{MAX_PAGES} pages"),
            )
        })?;
    let mut sheets = Vec::with_capacity(pages.len());
    let mut metadata = Vec::with_capacity(pages.len());
    for (index, page) in pages.iter().enumerate() {
        let (svg, meta) = render_sheet(page, index, resources)?;
        let page_mm =
            serde_json::from_value(meta["page_mm"].clone()).expect("physical sheet dimensions");
        sheets.push(Sheet { svg, page_mm });
        metadata.push(meta);
    }
    let pdf = bikecraft_sheet_pdf::encode(&sheets)
        .map_err(|message| CoreError::new("pdf_export_error", "/payload/pages", message))?;
    Ok(
        json!({"content_type":"application/pdf","filename":"tavole-bikecraft.pdf",
        "content_base64":STANDARD.encode(pdf),"pages":metadata}),
    )
}

fn render_sheet(page: &Value, index: usize, resources: &Resources) -> CoreResult<(String, Value)> {
    let mut result =
        bikecraft_presentation::sheet::from_payload(page, resources).map_err(|error| {
            let suffix = error.path.strip_prefix("/payload").unwrap_or(&error.path);
            CoreError::new(
                error.code,
                format!("/payload/pages/{index}{suffix}"),
                format!("Pagina {}. {}", index + 1, error.message),
            )
        })?;
    let svg = match result["svg"].take() {
        Value::String(svg) => svg,
        _ => unreachable!("generated SVG"),
    };
    Ok((svg, result["sheet"].take()))
}

fn batch_payload(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use bikecraft_sheet_pdf::{batch, MAX_PAGES};

    let invalid = |path, message| CoreError::new("validation_error", path, message);
    if payload.as_object().is_none_or(|fields| {
        fields
            .keys()
            .any(|key| !["pages", "format"].contains(&key.as_str()))
    }) {
        return Err(invalid("/payload", "Usa solo pages e format."));
    }
    let format = payload.get("format").cloned().unwrap_or(json!("svg"));
    let format = serde_json::from_value(format)
        .map_err(|_| invalid("/payload/format", "Scegli SVG o PDF."))?;
    let pages = payload["pages"]
        .as_array()
        .filter(|pages| (1..=MAX_PAGES).contains(&pages.len()))
        .ok_or_else(|| {
            CoreError::new(
                "validation_error",
                "/payload/pages",
                format!("Scegli da 1 a {MAX_PAGES} tavole per l’archivio."),
            )
        })?;
    let mut entries = Vec::with_capacity(pages.len());
    for (index, page) in pages.iter().enumerate() {
        let mut page = page.clone();
        let label = page
            .as_object_mut()
            .and_then(|fields| fields.remove("label"));
        let (svg, sheet) = render_sheet(&page, index, resources)?;
        let label = match label {
            Some(Value::String(label)) if label.chars().count() <= 256 => label,
            Some(_) => {
                return Err(CoreError::new(
                    "validation_error",
                    format!("/payload/pages/{index}/label"),
                    format!(
                        "Pagina {}. Usa un nome di massimo 256 caratteri.",
                        index + 1
                    ),
                ))
            }
            None => page["document"]
                .pointer("/frame/geometry/name")
                .or_else(|| page["document"].pointer("/geometry/name"))
                .and_then(Value::as_str)
                .unwrap_or("Tavola")
                .chars()
                .take(256)
                .collect(),
        };
        entries.push(batch::Entry { label, svg, sheet });
    }
    let archive = batch::encode(entries, format)
        .map_err(|message| CoreError::new("batch_export_error", "/payload/pages", message))?;
    Ok(
        json!({"content_type":"application/zip", "filename":"tavole-bikecraft.zip",
        "content_base64":STANDARD.encode(archive.bytes), "manifest":archive.manifest}),
    )
}

fn raster_payload(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use bikecraft_sheet_pdf::raster::{encode, Format, Size};

    let invalid = |path, message| CoreError::new("validation_error", path, message);
    let mut drawing = payload.clone();
    let fields = drawing.as_object_mut().expect("validated request payload");
    let format: Format = serde_json::from_value(fields.remove("format").unwrap_or(json!("png")))
        .map_err(|_| invalid("/payload/format", "Scegli PNG, JPG o BMP."))?;
    let width = fields.remove("width_px");
    let dpi = fields.remove("dpi");
    let is_sheet = fields.contains_key("settings");
    if (is_sheet && width.is_some()) || (!is_sheet && dpi.is_some()) {
        return Err(invalid(
            "/payload",
            "Usa width_px per la vista o dpi per la tavola.",
        ));
    }
    let view = drawing["view"].as_str().unwrap_or("side");
    let (rendered, size, revision, metadata) = if is_sheet {
        let dpi: u16 = serde_json::from_value(dpi.unwrap_or(json!(150)))
            .ok()
            .filter(|dpi| (72..=300).contains(dpi))
            .ok_or_else(|| invalid("/payload/dpi", "Imposta una risoluzione da 72 a 300 dpi."))?;
        let rendered = bikecraft_presentation::sheet::from_payload(&drawing, resources)?;
        let metadata = rendered["sheet"].clone();
        let page_mm =
            serde_json::from_value(metadata["page_mm"].clone()).expect("physical sheet dimensions");
        let revision = metadata["revision"].clone();
        (rendered, Size::Paper { dpi, page_mm }, revision, metadata)
    } else {
        let width_px: u32 = serde_json::from_value(width.unwrap_or(json!(1600)))
            .ok()
            .filter(|width| (1..=6000).contains(width))
            .ok_or_else(|| {
                invalid(
                    "/payload/width_px",
                    "Imposta una larghezza da 1 a 6.000 pixel.",
                )
            })?;
        let rendered = preview_payload(&drawing, resources)?;
        let revision = format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&rendered["document"]).expect("normalized document"))
        );
        (
            rendered,
            Size::Width { width_px },
            json!(revision),
            Value::Null,
        )
    };
    let svg = rendered["svg"].as_str().expect("generated SVG");
    let image = encode(svg, format, size)
        .map_err(|message| CoreError::new("image_export_error", "/payload", message))?;
    Ok(json!({
        "content_type":format.media_type(), "content_base64":STANDARD.encode(image.bytes),
        "filename":format!("bikecraft-{view}.{}", format.extension()),
        "width_px":image.width, "height_px":image.height,
        "view":view, "revision":revision, "sheet":metadata,
        "dpi":match size { Size::Paper {dpi, ..} => Some(dpi), _ => None },
    }))
}

fn gif_payload(
    payload: &Value,
    resources: &Resources,
    key: &str,
    filename: &str,
    render: fn(&Value, &Resources) -> CoreResult<Value>,
) -> CoreResult<Value> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use bikecraft_sheet_pdf::animation;

    let object = payload.as_object().expect("validated request payload");
    if object
        .keys()
        .any(|key| ![key, "gif"].contains(&key.as_str()))
        || !object.contains_key(key)
    {
        return Err(CoreError::new(
            "validation_error",
            "/payload",
            format!("Indica {key} e le impostazioni gif facoltative."),
        ));
    }
    let options = object
        .get("gif")
        .map_or(Ok(animation::Options::default()), |value| {
            serde_json::from_value(value.clone()).map_err(|_| {
                CoreError::new(
                    "validation_error",
                    "/payload/gif",
                    "Impostazioni GIF non valide.",
                )
            })
        })?;
    let mut animation_data = render(&payload[key], resources).map_err(|error| {
        let suffix = error.path.strip_prefix("/payload").unwrap_or(&error.path);
        CoreError::new(error.code, format!("/payload/{key}{suffix}"), error.message)
    })?;
    let frames: Vec<String> =
        serde_json::from_value(animation_data["frames"].take()).expect("generated SVG frames");
    let gif = animation::encode(&frames, options)
        .map_err(|message| CoreError::new("gif_export_error", "/payload/gif", message))?;
    let fields = animation_data.as_object_mut().expect("generated animation");
    fields.shift_remove("frames");
    fields.insert("content_base64".into(), json!(STANDARD.encode(gif.bytes)));
    fields.insert("content_type".into(), json!("image/gif"));
    fields.insert("filename".into(), json!(filename));
    fields.insert("width_px".into(), json!(gif.width));
    fields.insert("height_px".into(), json!(gif.height));
    fields.insert("frame_count".into(), json!(gif.frame_count));
    Ok(animation_data)
}

fn morph_gif_payload(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    gif_payload(
        payload,
        resources,
        "morph",
        "morph-bikecraft.gif",
        bikecraft_presentation::morph::from_payload,
    )
}

fn steering_gif_payload(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    gif_payload(
        payload,
        resources,
        "steering",
        "sterzo-bikecraft.gif",
        bikecraft_presentation::steering_animation::from_payload,
    )
}

fn rider_gif_payload(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    gif_payload(
        payload,
        resources,
        "rider",
        "pedalata-bikecraft.gif",
        bikecraft_presentation::rider_animation::from_payload,
    )
}

// Host presentation extension, separate from the pure domain operation list.
fn execute_host(input: &[u8], resources: &Resources) -> Value {
    let mut response = execute_json_bytes(input, resources);
    let Ok(request) = serde_json::from_slice::<Value>(input) else {
        return response;
    };
    if !matches!(
        request["operation"].as_str(),
        Some(
            "studio.preview"
                | "studio.sheet"
                | "studio.pdf"
                | "studio.frame_bag_pdf"
                | "studio.dxf"
                | "studio.raster"
                | "studio.batch"
                | "studio.construction"
                | "studio.construction_fields"
                | "studio.compare"
                | "studio.calibrate_photo"
                | "studio.morph"
                | "studio.morph_gif"
                | "studio.steering_animation"
                | "studio.steering_gif"
                | "studio.rider_animation"
                | "studio.rider_gif"
        )
    ) || response["errors"][0]["code"] != "unknown_operation"
    {
        return response;
    }
    let render = match request["operation"].as_str() {
        Some("studio.pdf") => pdf_payload,
        Some("studio.frame_bag_pdf") => bag_pdf_payload,
        Some("studio.dxf") => dxf_payload,
        Some("studio.raster") => raster_payload,
        Some("studio.batch") => batch_payload,
        Some("studio.construction") => bikecraft_presentation::construction::from_payload,
        Some("studio.construction_fields") => |payload: &Value, _: &Resources| {
            if payload.as_object().is_some_and(|fields| fields.is_empty()) {
                Ok(bikecraft_presentation::construction::catalog())
            } else {
                Err(CoreError::new(
                    "validation_error",
                    "/payload",
                    "Expected empty object",
                ))
            }
        },
        Some("studio.morph") => bikecraft_presentation::morph::from_payload,
        Some("studio.morph_gif") => morph_gif_payload,
        Some("studio.steering_animation") => {
            bikecraft_presentation::steering_animation::from_payload
        }
        Some("studio.steering_gif") => steering_gif_payload,
        Some("studio.rider_animation") => bikecraft_presentation::rider_animation::from_payload,
        Some("studio.rider_gif") => rider_gif_payload,
        Some("studio.compare") => bikecraft_presentation::comparison::from_payload,
        Some("studio.calibrate_photo") => bikecraft_presentation::comparison::calibration,
        Some("studio.sheet") => bikecraft_presentation::sheet::from_payload,
        _ => preview_payload,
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
