mod adapters;
mod cad_build;
mod cad_jobs;
mod cad_tasks;
mod catalog;
mod engine;
mod import_presets;
mod imports;
mod mcp;
mod parts;
mod project_archive;
mod project_share;
mod registry;
mod write_paths;

use std::{
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use clap::{Args, Parser, Subcommand};
use serde_json::{json, Value};

use engine::Engine;
use registry::Registry;

#[derive(Parser)]
#[command(name = "bikecraft-cli", version, about)]
struct Cli {
    /// Use a catalog JSON file in place of the catalog embedded in the binary.
    #[arg(long, global = true)]
    catalog_file: Option<PathBuf>,
    /// Use a different local parts library (also BIKECRAFT_PARTS_DIR).
    #[arg(long, global = true)]
    parts_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Serve MCP over standard input and output.
    Mcp {
        /// Permit MCP file writes under this existing directory. Repeat for more directories.
        #[arg(long, value_name = "DIR")]
        allow_path: Vec<PathBuf>,
    },
    /// List embedded agent guides or print one by name.
    Skill { name: Option<String> },
    /// Manage a local parts library and review drafts.
    #[command(subcommand)]
    Parts(parts::Command),
    /// Run one attempt of a persistent CAD build job (started by the build_job tools).
    #[command(hide = true)]
    CadWorker {
        job: PathBuf,
        #[arg(long)]
        attempt: u64,
    },
    /// List the available MCP tools and input schemas.
    Tools,
    /// Run a tool that needs no write grant. Read a JSON argument object from a file or stdin.
    Call {
        tool: String,
        #[arg(default_value = "-")]
        arguments: PathBuf,
    },
    /// Run a versioned core request and print the complete response envelope.
    CoreRun { request: PathBuf },
    /// Study rider motion or save a rider profile, including bikecraft-body-v2.
    Rider {
        spec: PathBuf,
        /// Rider JSON. Use body_measurements for optional leg and shoulder measurements in mm.
        #[arg(long, conflicts_with = "remove")]
        configuration: Option<PathBuf>,
        /// Return the updated project. Write v2 advisories to stderr.
        #[arg(long, requires = "configuration")]
        save_configuration: bool,
        #[arg(long)]
        remove: bool,
        #[arg(long, conflicts_with_all = ["remove","save_configuration"])]
        phase_deg: Option<f64>,
        #[arg(long, conflicts_with_all = ["remove","save_configuration"])]
        cycle_frames: bool,
    },
    /// Resolve frame centreline geometry and tube cuts.
    Solve { spec: PathBuf },
    /// Resolve a saved assembly and its component fit studies.
    AssemblySolve { spec: PathBuf },
    /// Report named frame assembly datums and axes.
    Interfaces { spec: PathBuf },
    /// Report modeled frame connections and nominal datums.
    Connectivity { spec: PathBuf },
    /// Report nominal connectivity for a frame, assembly or saved general graph.
    ProjectConnectivity {
        spec: PathBuf,
        #[arg(long)]
        kind: Option<String>,
        #[arg(long)]
        configuration: Option<PathBuf>,
        #[arg(long)]
        angle_deg: Option<f64>,
    },
    /// Validate and normalize a specification or assembly file.
    Normalize { spec: PathBuf },
    /// Compare saved geometry and evidence independently.
    Compare { before: PathBuf, after: PathBuf },
    /// Create a generic project from a preset.
    New {
        #[arg(long, default_value = "blank")]
        preset: String,
        #[arg(long)]
        name: Option<String>,
    },
    /// Preview or apply a size family from a project_size_run JSON request.
    SizeRun { request: PathBuf },
    /// List generic project presets.
    ProjectPresets,
    /// Write a drawing as SVG, DXF, PNG, JPG or BMP.
    Draw(Draw),
    /// Write selected assembly inventory rows as CSV.
    ComponentBom {
        spec: PathBuf,
        #[arg(long, required = true)]
        component: Vec<String>,
    },
    /// Find sourced tubes or components.
    Catalog(Catalog),
    /// Report declared catalog and preset coverage.
    CatalogCoverage,
    /// Print reproducible catalog and source fingerprints.
    CatalogManifest,
    /// Import a geometry calculator export or share link locally.
    ImportBikegeocalc {
        #[arg(long, conflicts_with = "link", required_unless_present = "link")]
        file: Option<PathBuf>,
        #[arg(long)]
        link: Option<String>,
        #[arg(long)]
        document: bool,
    },
}

#[derive(Args)]
struct Draw {
    spec: PathBuf,
    #[arg(long, default_value = "side", value_parser = ["side", "top", "seat_plan", "cockpit"])]
    view: String,
    #[arg(long, default_value = "svg", value_parser = ["svg", "dxf", "png", "jpg", "bmp"])]
    format: String,
    #[arg(long, value_parser = ["active", "mean"])]
    chainline: Option<String>,
    #[arg(long)]
    width_px: Option<u32>,
    #[arg(long)]
    component: Vec<String>,
}

#[derive(Args)]
struct Catalog {
    #[arg(default_value = "")]
    query: String,
    #[arg(long)]
    kind: Option<String>,
    #[arg(long)]
    interface: Option<String>,
    #[arg(long)]
    geometry_status: Option<String>,
    #[arg(long, value_parser = ["metadata", "envelope", "dimensioned", "exact_asset"])]
    geometry_quality: Option<String>,
    #[arg(long, value_parser = parse_json)]
    dimension: Vec<Value>,
}

fn parse_json(raw: &str) -> Result<Value, String> {
    serde_json::from_str(raw).map_err(|error| error.to_string())
}

fn read_json(path: &Path) -> Result<Value, String> {
    if path == Path::new("-") {
        serde_json::from_reader(io::stdin().lock()).map_err(|error| error.to_string())
    } else {
        let input = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
        serde_json::from_reader(io::BufReader::new(input))
            .map_err(|error| format!("{}: {error}", path.display()))
    }
}

fn print_json(value: &Value) -> Result<(), String> {
    let output = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    writeln!(io::stdout().lock(), "{output}").map_err(|error| error.to_string())
}

fn write_output(bytes: &[u8]) -> Result<(), String> {
    io::stdout()
        .lock()
        .write_all(bytes)
        .map_err(|error| error.to_string())
}

fn draw(engine: &Engine, registry: &Registry, args: Draw) -> Result<(), String> {
    let document = read_json(&args.spec)?;
    let components = (!args.component.is_empty()).then_some(args.component);
    match args.format.as_str() {
        "svg" => {
            if args.width_px.is_some() {
                return Err("--width-px requires --format png, jpg or bmp.".into());
            }
            adapters::reject_seatless(&document)?;
            let mut payload = json!({"document":document,"view":args.view});
            if let Some(chainline) = args.chainline {
                payload["chainline"] = json!(chainline);
            }
            if let Some(components) = components {
                payload["components"] = json!(components);
            }
            let result = engine.run("studio.preview", payload)?;
            writeln!(
                io::stdout().lock(),
                "{}",
                result["svg"].as_str().expect("generated SVG")
            )
            .map_err(|error| error.to_string())
        }
        _ if args.chainline.is_some() => Err("--chainline requires --format svg.".into()),
        "dxf" => {
            if args.width_px.is_some() {
                return Err("--width-px requires --format png, jpg or bmp.".into());
            }
            let result = registry.call(
                engine,
                "drawing_dxf",
                json!({
                    "document":document,"view":args.view,"components":components,
                }),
            )?;
            write_output(result["dxf"].as_str().expect("generated DXF").as_bytes())
        }
        _ => {
            let result = registry.call(
                engine,
                "drawing_image",
                json!({
                    "document":document,"view":args.view,"components":components,
                    "format":args.format,"width_px":args.width_px,
                }),
            )?;
            let bytes = STANDARD
                .decode(result["content_base64"].as_str().expect("encoded drawing"))
                .map_err(|error| error.to_string())?;
            write_output(&bytes)
        }
    }
}

fn cli_import(
    engine: &Engine,
    file: Option<PathBuf>,
    link: Option<String>,
) -> Result<Value, String> {
    const MAX_BYTES: usize = 64_000;
    let payload = if let Some(file) = file {
        let mut bytes = Vec::new();
        File::open(&file)
            .and_then(|input| input.take((MAX_BYTES + 1) as u64).read_to_end(&mut bytes))
            .map_err(|error| format!("{}: {error}", file.display()))?;
        if bytes.len() > MAX_BYTES {
            return Err("The geometry calculator export exceeds 64 kB.".into());
        }
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| "The geometry calculator export must be UTF-8 JSON.")?;
        json!({"kind":"file","source":text.strip_prefix('\u{feff}').unwrap_or(text)})
    } else {
        json!({"kind":"link","source":link.expect("required import source")})
    };
    engine
        .run("import.bikegeocalc", payload)
        .map_err(str::to_owned)
}

fn run(cli: Cli) -> Result<i32, String> {
    if let Command::Skill { name } = cli.command {
        let output = match name.as_deref() {
            None => concat!(
                "Embedded agent guides. Print one with `bikecraft-cli skill NAME`.\n\n",
                "bikecraft-mcp\n  Drive BikeCraft over MCP, from project geometry to drawings and parts.\n",
            ),
            Some("bikecraft-mcp") => include_str!("../guides/bikecraft-mcp.md"),
            Some(name) => {
                return Err(format!("Unknown guide {name:?}. List guides with `bikecraft-cli skill`."))
            }
        };
        write_output(output.as_bytes())?;
        return Ok(0);
    }

    let mut engine = Engine::load(cli.catalog_file.as_deref())?;
    engine.parts_store = parts::Store(cli.parts_dir);
    let command = match cli.command {
        Command::Parts(command) => {
            return match parts::run(parts::Parts(&engine), command) {
                Ok(status) => Ok(status),
                Err(error) => {
                    eprintln!("{}", error.message);
                    Ok(error.status)
                }
            };
        }
        Command::CadWorker { job, attempt } => {
            return cad_jobs::worker(engine, &job, attempt).map(|()| 0);
        }
        command => command,
    };
    let registry = Registry::load()?;
    let call = |tool: &str, args: Value| registry.call(&engine, tool, args);
    let from_file = |operation, spec: &Path| -> Result<Value, String> {
        engine
            .run(operation, json!({"document": read_json(spec)?}))
            .map_err(str::to_owned)
    };
    let value = match command {
        Command::Parts(_) | Command::CadWorker { .. } | Command::Skill { .. } => {
            unreachable!("handled before registry initialization")
        }
        Command::Mcp { allow_path } => {
            engine.write_paths = Some(write_paths::WritePaths::new(allow_path)?);
            return mcp::serve(&engine, &registry)
                .map(|()| 0)
                .map_err(|error| error.to_string());
        }
        Command::Tools => registry.list(),
        Command::Call { tool, arguments } => call(&tool, read_json(&arguments)?)?,
        Command::CoreRun { request } => {
            let result = engine.execute(&read_json(&request)?);
            print_json(&result)?;
            return Ok(if result["ok"] == true { 0 } else { 2 });
        }
        Command::Rider {
            spec,
            configuration,
            save_configuration,
            remove,
            phase_deg,
            cycle_frames,
        } => {
            let config = configuration.as_deref().map(read_json).transpose()?;
            let mut args = json!({"document":read_json(&spec)?, "configuration":config});
            if save_configuration || remove {
                let mut result = call("assembly_rider", args)?;
                let document = result
                    .as_object_mut()
                    .and_then(|r| r.remove("document"))
                    .ok_or("Missing saved project")?;
                if result.get("avatar_source").is_some() {
                    eprintln!("{result}");
                }
                document
            } else {
                args["phase_deg"] = json!(phase_deg);
                args["include_frames"] = json!(cycle_frames);
                call("project_rider", args)?
            }
        }
        Command::Solve { spec } => from_file("frame.solve", &spec)?,
        Command::AssemblySolve { spec } => from_file("assembly.solve", &spec)?,
        Command::Interfaces { spec } => from_file("frame.interfaces", &spec)?,
        Command::Connectivity { spec } => from_file("frame.connectivity", &spec)?,
        Command::ProjectConnectivity {
            spec,
            kind,
            configuration,
            angle_deg,
        } => call(
            "project_connectivity",
            json!({
                "document":read_json(&spec)?, "kind":kind,
                "configuration":configuration.as_deref().map(read_json).transpose()?,
                "handlebar_deg":angle_deg,
            }),
        )?,
        Command::Normalize { spec } => from_file("document.normalize", &spec)?["document"].take(),
        Command::Compare { before, after } => call(
            "spec_compare",
            json!({
                "before":read_json(&before)?, "after":read_json(&after)?,
            }),
        )?,
        Command::New { preset, name } => {
            engine.run("project.new", json!({"preset":preset,"name":name}))?["document"].take()
        }
        Command::SizeRun { request } => call("project_size_run", read_json(&request)?)?,
        Command::ProjectPresets => call("project_presets", json!({}))?["presets"].take(),
        Command::Draw(args) => return draw(&engine, &registry, args).map(|()| 0),
        Command::ComponentBom { spec, component } => {
            let result = call(
                "component_bom",
                json!({"document":read_json(&spec)?,"components":component}),
            )?;
            return write_output(result["csv"].as_str().expect("generated CSV").as_bytes())
                .map(|()| 0);
        }
        Command::Catalog(args) => call(
            "catalog_search",
            json!({
                "query":args.query,"kind":args.kind,"interface":args.interface,
                "geometry_status":args.geometry_status,"geometry_quality":args.geometry_quality,
                "dimensions":args.dimension,
            }),
        )?["records"]
            .take(),
        Command::CatalogCoverage => call("catalog_coverage", json!({}))?,
        Command::CatalogManifest => call("catalog_manifest", json!({}))?,
        Command::ImportBikegeocalc {
            file,
            link,
            document,
        } => {
            let mut result = cli_import(&engine, file, link)?;
            if document {
                result["document"].take()
            } else {
                result
            }
        }
    };
    print_json(&value)?;
    Ok(0)
}

pub fn run_cli() {
    let cli = Cli::try_parse();
    // Rider edits reserve stderr for a single JSON diagnostics document.
    let rider_edit = cli.as_ref().is_ok_and(|cli| {
        matches!(
            cli.command,
            Command::Rider {
                save_configuration: true,
                ..
            } | Command::Rider { remove: true, .. }
        )
    });
    let legacy_alias = std::env::args_os()
        .next()
        .as_deref()
        .and_then(|path| Path::new(path).file_name())
        .is_some_and(|name| name == "bikecraft" || name.eq_ignore_ascii_case("bikecraft.exe"));
    if legacy_alias && !rider_edit {
        let _ = writeln!(
            io::stderr().lock(),
            "The Rust CLI alias `bikecraft` is deprecated. Use `bikecraft-cli`.",
        );
    }

    match run(cli.unwrap_or_else(|error| error.exit())) {
        Ok(0) => {}
        Ok(status) => std::process::exit(status),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    }
}
