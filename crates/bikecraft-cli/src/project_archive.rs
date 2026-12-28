use std::{
    env,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use bikecraft_host::{
    archive::{self, Error, Row},
    json::canonical,
    store::{DirectoryFiles, Files},
    task_archive, tasks,
};
use serde_json::{json, Value};

use crate::{
    engine::{Engine, ToolResult},
    registry::{Arguments, INVALID_ARGUMENTS},
    write_paths::WRITE_REFUSAL,
};

const ARCHIVE_SIZE: &str = "Il progetto supera il limite di 512 kB dell’archivio.";
const MULTIUSER_DB: &str = "studio-multiuser.sqlite";
const MULTIUSER_ARCHIVE: &str = "La cartella contiene un archivio multiutente (studio-multiuser.sqlite): esporta i progetti con la versione che lo gestiva.";

fn root() -> Result<PathBuf, &'static str> {
    env::var_os("BIKECRAFT_DATA_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            if cfg!(target_os = "macos") {
                env::home_dir().map(|path| path.join("Library/Application Support/BikeCraft"))
            } else if cfg!(windows) {
                env::var_os("APPDATA")
                    .map(PathBuf::from)
                    .map(|path| path.join("BikeCraft/data"))
            } else {
                env::var_os("XDG_DATA_HOME")
                    .map(PathBuf::from)
                    .filter(|path| path.is_absolute())
                    .or_else(|| env::home_dir().map(|path| path.join(".local/share")))
                    .map(|path| path.join("bikecraft"))
            }
        })
        .ok_or("Archivio locale non disponibile. Riprova.")
}

/// The local archive folder, opened for writing inside an allowed directory.
pub(crate) fn writable(engine: &Engine) -> Result<DirectoryFiles, &'static str> {
    let paths = engine.write_paths.as_ref().ok_or(WRITE_REFUSAL)?;
    let (dir, _) = paths.create_dir(&root()?)?;
    if dir.symlink_metadata(MULTIUSER_DB).is_ok() {
        return Err(MULTIUSER_ARCHIVE);
    }
    Ok(DirectoryFiles(dir))
}

fn readable() -> Result<Files, &'static str> {
    let root = root()?;
    if root.join(MULTIUSER_DB).symlink_metadata().is_ok() {
        return Err(MULTIUSER_ARCHIVE);
    }
    Ok(Files(root))
}

fn entry(row: &Row) -> Value {
    json!({
        "revision": row.revision, "name": row.name, "kind": row.kind,
        "archived_at": row.archived_at, "note": row.note, "changes": row.changes,
    })
}

fn refuse(error: Error) -> &'static str {
    match error {
        Error::Full => "L’archivio locale è pieno.",
        Error::Busy => "The archive is busy. Try again.",
        Error::DocumentSize => ARCHIVE_SIZE,
        Error::DocumentName => "Il progetto da archiviare deve essere un oggetto JSON.",
        Error::Note => "An archive note can contain up to 120 characters, without line breaks or control characters.",
        Error::Query => "La ricerca può contenere fino a 120 caratteri.",
        Error::Missing => "Revisione non trovata nell’archivio.",
        Error::Altered | Error::Unreadable | Error::Storage | Error::Unavailable => INVALID_ARGUMENTS,
    }
}

fn save(engine: &Engine, args: &Value) -> ToolResult {
    let note = args["note"].as_str().unwrap_or_default();
    archive::note(note).map_err(refuse)?;
    if canonical(&args["document"]).len() > archive::MAX_DOCUMENT_BYTES {
        return Err(ARCHIVE_SIZE);
    }
    let mut store = writable(engine)?;
    let document =
        engine.run("studio.preview", json!({"document": args["document"]}))?["document"].take();
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let (row, created) =
        archive::save(&mut store, &document, note, archive::iso_time(millis)).map_err(refuse)?;
    Ok(json!({"entry": entry(&row), "created": created}))
}

fn list(args: &Value) -> ToolResult {
    let query = args["query"].as_str().expect("validated query");
    if query.encode_utf16().count() > archive::QUERY_MAX {
        return Err(refuse(Error::Query));
    }
    let limit = args["limit"]
        .as_u64()
        .filter(|n| (1..=50).contains(n))
        .ok_or("La pagina deve contenere da 1 a 50 revisioni.")? as usize;
    let before = if args["before"].is_null() {
        None
    } else {
        Some(
            args["before"]
                .as_i64()
                .filter(|n| *n > 0)
                .ok_or("Pagina dell’archivio non valida.")? as u64,
        )
    };
    let rows = archive::list(&readable()?, query).map_err(refuse)?;
    let mut rows = rows
        .iter()
        .filter(|row| before.is_none_or(|before| row.sequence < before));
    let page = rows.by_ref().take(limit).collect::<Vec<_>>();
    let next = if rows.next().is_some() {
        page.last().map(|row| row.sequence)
    } else {
        None
    };
    Ok(json!({"entries": page.into_iter().map(entry).collect::<Vec<_>>(), "next_before": next}))
}

fn revision(args: &Value) -> &str {
    args["revision"]
        .as_str()
        .expect("validated revision string")
}

fn run_task(engine: &Engine, task: &str, args: &Value) -> Result<Value, String> {
    let report = tasks::report(
        task,
        &args["document"],
        &args["parameters"],
        &args["context"],
        &engine.resources,
    )
    .map_err(|error| match error.key.as_str() {
        "task_input" => error.message,
        "task_invalid" => INVALID_ARGUMENTS.into(),
        "geometry_error" => {
            "The geometry could not be resolved. Check the dimensions and component choices.".into()
        }
        _ => "The native core rejected the request. Check the input document and tool parameters."
            .into(),
    })?;
    if args["archive"] == true {
        task_archive::save(&mut writable(engine)?, &report, None).map_err(str::to_owned)
    } else {
        Ok(json!({"report":report}))
    }
}

pub fn call(
    engine: &Engine,
    name: &str,
    operation: &str,
    args: Arguments,
) -> Result<Value, String> {
    let args = Value::Object(args);
    let response = match name {
        "project_archive_save" => save(engine, &args),
        "project_archive_list" => list(&args),
        "project_archive_get" => {
            let revision = revision(&args);
            if !task_archive::valid_revision(revision) {
                return Err("Identificatore di revisione non valido.".into());
            }
            let (row, document) = archive::get(&readable()?, revision).map_err(refuse)?;
            Ok(json!({"entry": entry(&row), "document": document}))
        }
        "project_task_get" => task_archive::get(
            &readable()?,
            revision(&args),
            args["include_step"] == true,
        ),
        "project_task_change_stem" | "project_task_check_cage" => {
            return run_task(engine, operation, &args)
        }
        _ => unreachable!("archive tool registration"),
    };
    response.map_err(str::to_owned)
}
