use std::{
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
};

use bikecraft_core::parts::{self, Profile, FORMAT_VERSION, PART_FORMAT};
use bikecraft_host::parts::{self as library, Conflict};
use clap::{Subcommand, ValueEnum};
use serde_json::{json, Value};

use super::{date, missing, store::atomic_json, user_id, Error, Parts, Result};
use crate::{print_json, read_json};

#[derive(Clone, Copy, ValueEnum)]
pub enum Status {
    Draft,
    Ready,
}

impl Status {
    fn name(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Ready => "ready",
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum ProfileArg {
    Draft,
    Local,
    Contribution,
}

impl From<ProfileArg> for Profile {
    fn from(value: ProfileArg) -> Self {
        match value {
            ProfileArg::Draft => Self::Draft,
            ProfileArg::Local => Self::Local,
            ProfileArg::Contribution => Self::Contribution,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum ConflictArg {
    Keep,
    Replace,
    Both,
}

impl From<ConflictArg> for Conflict {
    fn from(value: ConflictArg) -> Self {
        match value {
            ConflictArg::Keep => Self::Keep,
            ConflictArg::Replace => Self::Replace,
            ConflictArg::Both => Self::Both,
        }
    }
}

#[derive(Subcommand)]
pub enum Command {
    /// Describe supported kinds, fields, units and datums.
    Kinds {
        #[arg(long)]
        kind: Option<String>,
        #[arg(long, conflicts_with = "kind")]
        json_schema: bool,
    },
    /// List library records. Use --status ready for parts eligible for selection.
    List {
        #[arg(long)]
        kind: Option<String>,
        #[arg(long, value_enum)]
        status: Option<Status>,
        #[arg(long)]
        query: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Show a part and its evidence. Use --json to save the editable envelope.
    Show {
        reference: String,
        #[arg(long)]
        json: bool,
        /// Emit the review data as JSON, including individual check tokens.
        #[arg(long, requires = "json")]
        review: bool,
    },
    /// Create a draft from a blank, a catalog record or a JSON envelope.
    New {
        #[arg(long)]
        kind: String,
        #[arg(long, conflicts_with = "file")]
        from: Option<String>,
        #[arg(long, conflicts_with = "file")]
        id: Option<String>,
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Save a repaired draft using the revision you edited.
    Update {
        reference: String,
        #[arg(long)]
        revision: u64,
        #[arg(long)]
        file: PathBuf,
        /// Convert a documented axial fork span to its direct dimension.
        #[arg(long)]
        convert_axial: bool,
    },
    /// Check a reference, a file, or JSON read from stdin (-).
    Validate {
        input: String,
        #[arg(long, value_enum, default_value = "local")]
        profile: ProfileArg,
        #[arg(long)]
        json: bool,
    },
    /// Review the evidence and mark a draft ready.
    Confirm {
        reference: String,
        #[arg(long)]
        revision: Option<u64>,
        /// Acknowledge one item from show --json --review. Repeat for all items.
        #[arg(long, requires = "revision")]
        check: Vec<String>,
        #[arg(long)]
        json: bool,
    },
    /// Move a user part to .deleted. Saved projects retain their pinned copies.
    Delete {
        reference: String,
        #[arg(long)]
        revision: Option<u64>,
    },
    /// Preview or import a bundle or single part file (- reads stdin).
    Import {
        file: PathBuf,
        #[arg(long, value_enum)]
        on_conflict: Option<ConflictArg>,
        #[arg(long)]
        skip_invalid: bool,
        #[arg(long)]
        dry_run: bool,
    },
    /// Write a portable bundle to a file (- writes stdout).
    Export {
        #[arg(required_unless_present = "all", conflicts_with = "all")]
        refs: Vec<String>,
        #[arg(long)]
        all: bool,
        #[arg(short = 'o', long)]
        output: PathBuf,
        /// Include private notes and draft inputs for a personal backup.
        #[arg(long, conflicts_with = "contribution")]
        backup: bool,
        /// Review and sign the public copy locally.
        #[arg(long)]
        contribution: bool,
    },
    /// Propose use of a part in a project. No project file is written.
    Apply {
        document: PathBuf,
        reference: String,
        slot: String,
        #[arg(long)]
        variant: Option<String>,
        #[arg(long)]
        trim_start: Option<f64>,
        #[arg(long)]
        reverse: Option<bool>,
        /// Read the selected catalog gear rows from a JSON file.
        #[arg(long)]
        gear_rows: Option<PathBuf>,
    },
}

pub fn run(parts: Parts<'_>, command: Command) -> Result<i32> {
    let value = match command {
        Command::Kinds { kind, json_schema } => {
            if json_schema {
                parts::json_schema("part").expect("bundled part schema")
            } else {
                parts::kinds_json(kind.as_deref()).map_err(|error| Error::usage(error.message))?
            }
        }
        Command::List {
            kind,
            status,
            query,
            json,
        } => {
            let rows = parts.list(kind.as_deref(), status.map(Status::name), query.as_deref())?;
            if !json {
                for row in rows.as_array().expect("library rows") {
                    println!(
                        "{}  {}  rev {}  {}",
                        row["ref"].as_str().unwrap_or_default(),
                        row["status"].as_str().unwrap_or_default(),
                        row["revision"],
                        row["name"]
                    );
                }
                return Ok(0);
            }
            rows
        }
        Command::Show {
            reference,
            json,
            review,
        } => {
            let part = parts.get(&reference)?;
            if json && !review {
                part
            } else {
                let info = review_info(&part);
                if !json {
                    println!("{reference}  {}  rev {}", part["status"], part["revision"]);
                    render_review(&info["review"], &mut io::stdout().lock())?;
                    print_json(&info["validation"])?;
                    return Ok(0);
                }
                info
            }
        }
        Command::New {
            kind,
            from,
            id,
            file,
        } => {
            let entry = parts::kind(&kind).ok_or_else(|| Error::usage("Unknown part kind."))?;
            let part = match (file, from) {
                (Some(file), None) => read_json(&file)?,
                (None, Some(reference)) => {
                    let (mut part, _) = parts.catalog_part(&reference)?;
                    let catalog_id = parts::part_id(&part).expect("catalog id");
                    let from = json!({"catalog_id":catalog_id,"catalog_digest":crate::catalog::digest(&parts.0.catalog)});
                    part["derived_from"] = from;
                    let key = if part["type"] == "tube" { "code" } else { "id" };
                    part["record"][key] = json!(id.unwrap_or_else(|| generated_id(&kind)));
                    part
                }
                (None, None) => blank(entry, id.unwrap_or_else(|| generated_id(&kind))),
                _ => unreachable!("command arguments conflict"),
            };
            if library::kind(&part) != kind {
                return Err(Error::usage(
                    "The envelope or catalog record does not match --kind.",
                ));
            }
            parts.save_draft(part, None)?
        }
        Command::Update {
            reference,
            revision,
            file,
            convert_axial,
        } => {
            let mut part = read_json(&file)?;
            if convert_axial {
                part = parts::convert_axial_span(&part)
                    .map_err(|error| Error::new(1, error.message))?;
            }
            parts.save_draft(part, Some((&reference, revision)))?
        }
        Command::Validate {
            input,
            profile,
            json,
        } => {
            let path = Path::new(&input);
            // A real filename wins over the bare catalog-id shorthand.
            let part = if input == "-" || path.is_file() {
                read_json(path)?
            } else {
                parts.get(&input)?
            };
            let report = library::validation(&part, profile.into());
            let status = i32::from(report["valid"] != true);
            if json {
                print_json(&report)?;
            } else {
                print_report(&report);
            }
            return Ok(status);
        }
        Command::Confirm {
            reference,
            revision,
            check,
            json,
        } => {
            return confirm(parts, &reference, revision, &check, json);
        }
        Command::Delete {
            reference,
            revision,
        } => {
            let id = user_id(&reference)?;
            parts.0.parts_store.access(true, |library| {
                let part = library.records.get(id).ok_or_else(missing)?;
                require_revision(part, revision)?;
                library.delete(id, part)?;
                Ok(())
            })?;
            json!({"ref":reference,"deleted":true})
        }
        Command::Import {
            file,
            on_conflict,
            skip_invalid,
            dry_run,
        } => {
            let input = read_json(&file)?;
            let report = parts.transfer(
                &input,
                on_conflict.map(Into::into),
                dry_run,
                false,
                skip_invalid,
            )?;
            print_json(&report)?;
            return Ok(transfer_status(&report));
        }
        Command::Export {
            refs,
            all,
            output,
            backup,
            contribution,
        } => {
            let purpose = if contribution {
                "contribution"
            } else if backup {
                "backup"
            } else {
                "share"
            };
            let mut bundle = parts.export(&refs, all, purpose)?;
            if contribution {
                let status = sign_contribution(&mut bundle)?;
                if status != 0 {
                    return Ok(status);
                }
            }
            if output == Path::new("-") {
                bundle
            } else {
                atomic_json(&output, &bundle)?;
                json!({"exported":bundle["parts"].as_array().expect("bundle entries").len()})
            }
        }
        Command::Apply {
            document,
            reference,
            slot,
            variant,
            trim_start,
            reverse,
            gear_rows,
        } => {
            if trim_start.is_some_and(|trim| !trim.is_finite() || trim < 0.0) {
                return Err(Error::usage(
                    "--trim-start expects a finite number of 0 mm or more.",
                ));
            }
            let gear_rows = gear_rows.as_deref().map(read_json).transpose()?;
            if gear_rows.as_ref().is_some_and(|rows| !rows.is_object()) {
                return Err(Error::usage("--gear-rows expects a JSON object."));
            }
            let mut input = json!({"document":read_json(&document)?,"slot":slot});
            for (key, value) in [
                ("variant", json!(variant)),
                ("trim_start", json!(trim_start)),
                ("reverse", json!(reverse)),
                ("gear_rows", json!(gear_rows)),
            ] {
                if !value.is_null() {
                    input[key] = value;
                }
            }
            parts.apply(&reference, &input)?
        }
    };
    print_json(&value)?;
    Ok(0)
}

pub(super) fn transfer_status(report: &Value) -> i32 {
    if report["valid"] != true {
        1
    } else if report["conflict"] == true {
        3
    } else {
        0
    }
}

fn generated_id(kind: &str) -> String {
    format!(
        "{kind}-{:x}",
        time::OffsetDateTime::now_utc().unix_timestamp_nanos()
    )
}

fn blank(kind: &parts::Kind, id: String) -> Value {
    let record = if kind.record == "tube" {
        json!({"code":id,"od":null,"length":null,"thickness":[null,null,null],"lengths":[null,null,null,null,null]})
    } else {
        json!({"id":id,"kind":kind.kind,"dimensions_mm":{}})
    };
    json!({"format":PART_FORMAT,"format_version":FORMAT_VERSION,"type":kind.record,
        "status":"draft","revision":1,"updated_on":date(),"licence":"private","record":record,"sources":[]})
}

fn review_info(part: &Value) -> Value {
    let mut candidate = part.clone();
    candidate["status"] = json!("ready");
    json!({"revision":part["revision"],"review":library::review(part),
        "validation":parts::validate(&candidate,Profile::Local)})
}

fn render_review(review: &Value, out: &mut impl Write) -> io::Result<()> {
    for group in array(&review["groups"]) {
        writeln!(out, "Sources {}", group["sources"])?;
        for row in array(&group["fields"]) {
            writeln!(
                out,
                "  {}  {} {}  printed {}  parsed mm {}  conversion {}{}{}",
                row["field"],
                row["value"],
                row["unit"],
                row["printed"],
                row["parsed_mm"],
                row["conversion"],
                if row["missing_value"] == true {
                    "  [missing value]"
                } else {
                    ""
                },
                if row["missing_source"] == true {
                    "  [no field source]"
                } else {
                    ""
                }
            )?;
            if let Some(family) = row.get("material_family") {
                writeln!(
                    out,
                    "    Material family {}",
                    family.as_str().unwrap_or("unknown")
                )?;
            }
        }
    }
    for conflict in array(&review["conflicts"]) {
        writeln!(out, "Conflict {}", conflict["conflict"])?;
    }
    Ok(())
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn print_report(report: &Value) {
    for key in ["errors", "warnings"] {
        for issue in array(&report[key]) {
            println!(
                "{} {} [{}] {} {}",
                key,
                issue["path"],
                issue["code"],
                issue["message"],
                issue["fix"].as_str().unwrap_or_default()
            );
        }
    }
    println!("Valid ({})  {}", report["profile"], report["valid"]);
}

fn require_revision(part: &Value, expected: Option<u64>) -> Result<()> {
    if expected.is_some_and(|expected| part["revision"].as_u64() != Some(expected)) {
        return Err(Error::conflict(
            "The part changed since review. Read the current revision before retrying.",
        ));
    }
    Ok(())
}

fn confirm(
    parts: Parts<'_>,
    reference: &str,
    revision: Option<u64>,
    supplied: &[String],
    json: bool,
) -> Result<i32> {
    let id = user_id(reference)?;
    let part = parts.get(reference)?;
    require_revision(&part, revision)?;
    if part["status"] != "draft" {
        return Err(Error::conflict("Only a draft can be confirmed."));
    }
    let checked_revision = part["revision"].as_u64();
    let info = review_info(&part);
    if info["validation"]["valid"] != true {
        print_json(&info)?;
        return Ok(1);
    }
    let review = &info["review"];
    let mut required = Vec::new();
    for group in array(&review["groups"]) {
        if let Some(check) = group["check"].as_str() {
            required.push((
                check,
                format!("Reviewed the other fields for {}", group["sources"]),
            ));
        }
        for row in array(&group["fields"]) {
            if let Some(check) = row["check"].as_str() {
                required.push((
                    check,
                    format!("Checked {} against its source and conversion", row["field"]),
                ));
            }
        }
    }
    for conflict in array(&review["conflicts"]) {
        required.push((
            conflict["check"].as_str().expect("conflict check"),
            format!("Reviewed conflict {}", conflict["conflict"]),
        ));
    }
    if supplied.is_empty() && !json && io::stdin().is_terminal() {
        render_review(review, &mut io::stderr().lock())?;
        print_report(&info["validation"]);
        for (_, prompt) in &required {
            if !acknowledge(prompt)? {
                return Err(Error::new(1, "The review was cancelled."));
            }
        }
    } else if required
        .iter()
        .any(|(token, _)| !supplied.iter().any(|check| check == token))
        || supplied
            .iter()
            .any(|check| !required.iter().any(|(token, _)| check == token))
    {
        print_json(&json!({"error":"review_checks_required","current":info}))?;
        return Ok(1);
    }
    let result = parts.0.parts_store.access(true, |library| {
        let current = library.records.get(id).ok_or_else(missing)?;
        require_revision(current, checked_revision)?;
        if *current != part {
            return Err(Error::conflict(
                "The part changed during review. Review the current draft.",
            ));
        }
        let mut ready = part;
        ready["status"] = json!("ready");
        let revision = library.next_revision(id)?;
        library::stamp(&mut ready, revision, &date());
        library.save(id, &ready)?;
        Ok(json!({"ref":reference,"status":"ready","revision":revision}))
    })?;
    print_json(&result)?;
    Ok(0)
}

fn acknowledge(prompt: &str) -> Result<bool> {
    eprint!("{prompt}? [y/N] ");
    io::stderr().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

fn sign_contribution(bundle: &mut Value) -> Result<i32> {
    let declaration = json!({"text_version":"1","accepted_on":date()});
    // Validate the exact candidate before the interactive declaration. The
    // declaration reaches the output file only after explicit acceptance.
    bundle["declaration"] = declaration.clone();
    for part in bundle["parts"].as_array_mut().expect("bundle entries") {
        part["licence"] = json!("CC0-1.0");
        part["declaration"] = declaration.clone();
    }
    let report = parts::validate_bundle(bundle, Profile::Contribution);
    if report["valid"] != true {
        print_json(&report)?;
        return Ok(1);
    }
    if !io::stdin().is_terminal() {
        return Err(Error::usage(
            "Contribution export requires an interactive declaration.",
        ));
    }
    let mut preview = bundle.clone();
    preview
        .as_object_mut()
        .expect("bundle")
        .remove("declaration");
    for part in preview["parts"].as_array_mut().expect("bundle entries") {
        part.as_object_mut().expect("part").remove("declaration");
    }
    eprintln!("{}", serde_json::to_string_pretty(&preview)?);
    eprintln!("I cite the official document or describe my own measurements.\n\
        I include only facts, links and original notes, without copied material.\n\
        I release my contribution under CC0 1.0.\n\
        I understand that my submission and GitHub handle are public and an intake commit credits me with my GitHub noreply address in Git history.");
    if !acknowledge("Accept this declaration and export the contribution")? {
        return Err(Error::new(1, "The declaration was declined."));
    }
    Ok(0)
}
