//! Plan-file driver for the independent OCP acceptance checks.

#[cfg(not(target_family = "wasm"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::{env, fs, path::PathBuf};
    let mut args = env::args_os().skip(1);
    let usage = "usage: step_export <plan.json> <output.step> [body-name]";
    let plan = args.next().ok_or(usage)?;
    let output = PathBuf::from(args.next().ok_or(usage)?);
    let selection = args
        .next()
        .map(|name| name.into_string().map_err(|_| usage))
        .transpose()?;
    if args.next().is_some() {
        return Err(usage.into());
    }
    let plan = serde_json::from_slice(&fs::read(plan)?)?;
    let result = bikecraft_cad::step::export(&plan, selection.as_deref())?;
    fs::write(output, result.step)?;
    println!("{}", serde_json::to_string_pretty(&result.report)?);
    Ok(())
}

#[cfg(target_family = "wasm")]
fn main() {}
