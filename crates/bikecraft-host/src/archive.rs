//! Studio's project revision archive. Browser and native stores use the
//! original record shape, revision fingerprints and limits.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[cfg(not(target_family = "wasm"))]
use crate::store::Hold;
use crate::store::{Store, StoreError};

/// The `localStorage` key of the previous Online Studio, kept so its archive still opens.
pub const KEY: &str = "bikecraft-static-demo-archive-v1";
pub const MAX_ENTRIES: usize = 24;
pub const MAX_BYTES: usize = 4_000_000;
pub const MAX_DOCUMENT_BYTES: usize = 512_000;
pub const NOTE_MAX: usize = 120;
pub const QUERY_MAX: usize = 120;

/// One archived revision as stored (field order as Studio's `JSON.stringify`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub sequence: u64,
    pub revision: String,
    pub name: String,
    #[serde(default)]
    pub name_search: String,
    #[serde(default)]
    pub kind: String,
    pub archived_at: String,
    /// The canonical JSON text of the document; its SHA-256 is `revision`.
    pub document: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub changes: Option<Value>,
    /// Anything a later version adds, kept on rewrite.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub next_sequence: u64,
    pub entries: Vec<Row>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            next_sequence: 1,
            entries: Vec::new(),
            extra: Map::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Storage is blocked in this browser.
    Unavailable,
    /// The stored record is not an archive.
    Unreadable,
    /// 24 revisions or 4 MB already.
    Full,
    /// The browser refused the write.
    Storage,
    #[cfg(not(target_family = "wasm"))]
    Busy,
    DocumentSize,
    DocumentName,
    Note,
    Query,
    Missing,
    /// The stored text no longer matches its revision id.
    Altered,
}

impl Error {
    /// Message key (Studio's adapter diagnostics, ported into the shell table).
    pub fn key(self) -> &'static str {
        match self {
            Self::Unavailable => "archive_err_unavailable",
            Self::Unreadable => "archive_err_unreadable",
            Self::Full => "archive_err_full",
            Self::Storage => "archive_err_storage",
            #[cfg(not(target_family = "wasm"))]
            Self::Busy => "archive_err_busy",
            Self::DocumentSize => "archive_err_size",
            Self::DocumentName => "archive_err_name",
            Self::Note => "archive_err_note",
            Self::Query => "archive_err_query",
            Self::Missing => "archive.missing",
            Self::Altered => "archive_err_altered",
        }
    }
}

/// Read the archive (an empty one when nothing is stored yet).
pub fn read(store: &dyn Store) -> Result<State, Error> {
    let raw = store.get(KEY).map_err(|_| Error::Unavailable)?;
    match raw {
        None => Ok(State::default()),
        Some(text) => serde_json::from_str(&text).map_err(|_| Error::Unreadable),
    }
}

fn write(store: &mut dyn Store, state: &State) -> Result<(), Error> {
    let text = serde_json::to_string(state).map_err(|_| Error::Storage)?;
    store.set(KEY, &text).map_err(|e| match e {
        StoreError::Unavailable => Error::Unavailable,
        StoreError::Full => Error::Storage,
    })
}

/// A note as Studio accepts it: at most 120 UTF-16 code units, no control characters,
/// trimmed; blank is no note.
pub fn note(text: &str) -> Result<Option<String>, Error> {
    if text.encode_utf16().count() > NOTE_MAX || text.chars().any(|c| c.is_control()) {
        return Err(Error::Note);
    }
    let t = text.trim();
    Ok((!t.is_empty()).then(|| t.to_string()))
}

fn frame(document: &Value) -> &Value {
    match document.get("frame") {
        Some(f) if f.is_object() => f,
        _ => document,
    }
}

/// Archive `document` (already normalised, as the open project is). Returns the
/// stored row and whether it is new: archiving a revision that is already there
/// returns the stored row unchanged, note included.
pub fn save(
    store: &mut dyn Store,
    document: &Value,
    note_text: &str,
    archived_at: String,
) -> Result<(Row, bool), Error> {
    save_with_wait(
        store,
        document,
        note_text,
        archived_at,
        crate::store::ARCHIVE_LOCK_WAIT,
    )
}

/// Give a native Studio save one short interval to acquire the writer lock.
#[cfg(not(target_family = "wasm"))]
pub fn save_interactive(
    store: &mut dyn Store,
    document: &Value,
    note_text: &str,
    archived_at: String,
) -> Result<(Row, bool), Error> {
    save_with_wait(
        store,
        document,
        note_text,
        archived_at,
        Duration::from_millis(25),
    )
}

fn save_with_wait(
    store: &mut dyn Store,
    document: &Value,
    note_text: &str,
    archived_at: String,
    timeout: Duration,
) -> Result<(Row, bool), Error> {
    let note = note(note_text)?;
    if !document.is_object() {
        return Err(Error::DocumentName);
    }
    let stored = crate::json::canonical(document);
    if stored.len() > MAX_DOCUMENT_BYTES {
        return Err(Error::DocumentSize);
    }
    let revision = crate::json::sha256_hex(stored.as_bytes());
    // Online Studio already holds its asynchronous Web Lock here.
    #[cfg(target_family = "wasm")]
    let _ = timeout;
    #[cfg(not(target_family = "wasm"))]
    let _guard = match crate::store::wait_for_archive(store, KEY, timeout)
        .map_err(|_| Error::Unavailable)?
    {
        Hold::Held(guard) => guard,
        Hold::Wait => return Err(Error::Busy),
    };
    let mut state = read(store)?;
    if let Some(existing) = state.entries.iter().find(|r| r.revision == revision) {
        if existing.document != stored {
            return Err(Error::Altered);
        }
        return Ok((existing.clone(), false));
    }
    let name = frame(document)["geometry"]["name"]
        .as_str()
        .filter(|n| !n.is_empty())
        .ok_or(Error::DocumentName)?
        .to_string();
    let kind = if document.get("assembly_version").is_some() {
        "assembly"
    } else {
        "frame"
    };
    let bytes: usize = state.entries.iter().map(|r| r.document.len()).sum();
    if state.entries.len() >= MAX_ENTRIES || bytes + stored.len() > MAX_BYTES {
        return Err(Error::Full);
    }
    let name_search = name.to_lowercase();
    let changes = state
        .entries
        .iter()
        .filter(|r| r.name_search == name_search && r.kind == kind)
        .max_by_key(|r| r.sequence)
        .and_then(|prev| {
            let before: Value = serde_json::from_str(&prev.document).ok()?;
            Some(crate::changes::changed_dimensions(
                &prev.revision,
                &before,
                document,
            ))
        });
    let row = Row {
        sequence: state.next_sequence,
        revision,
        name,
        name_search,
        kind: kind.into(),
        archived_at,
        document: stored,
        note,
        changes,
        extra: Map::new(),
    };
    state.next_sequence = state.next_sequence.checked_add(1).ok_or(Error::Full)?;
    state.entries.push(row.clone());
    write(store, &state)?;
    Ok((row, true))
}

/// Archived revisions whose name contains `query` (case-insensitive), newest first.
pub fn list(store: &dyn Store, query: &str) -> Result<Vec<Row>, Error> {
    if query.encode_utf16().count() > QUERY_MAX {
        return Err(Error::Query);
    }
    let needle = query.trim().to_lowercase();
    let mut rows: Vec<Row> = read(store)?
        .entries
        .into_iter()
        .filter(|r| r.name_search.contains(&needle))
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.sequence));
    Ok(rows)
}

/// The document of `revision`, checked against its id before it is parsed.
pub fn get(store: &dyn Store, revision: &str) -> Result<(Row, Value), Error> {
    let row = read(store)?
        .entries
        .into_iter()
        .find(|r| r.revision == revision)
        .ok_or(Error::Missing)?;
    if crate::json::sha256_hex(row.document.as_bytes()) != row.revision {
        return Err(Error::Altered);
    }
    let document: Value = serde_json::from_str(&row.document).map_err(|_| Error::Unreadable)?;
    if !document.is_object() {
        return Err(Error::Unreadable);
    }
    Ok((row, document))
}

/// The first 12 characters of a revision hash, as the archive lists it (a stored
/// row's revision is not checked, so a short or odd one is shown whole).
pub fn short(revision: &str) -> &str {
    revision.get(..12).unwrap_or(revision)
}

/// `new Date(ms).toISOString()`: `2026-12-10T08:05:03.120Z`.
pub fn iso_time(ms: u64) -> String {
    let secs = ms / 1000;
    let day = crate::utc_date(secs);
    let rem = secs % 86_400;
    format!(
        "{day}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3600,
        rem / 60 % 60,
        rem % 60,
        ms % 1000
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_and_queries_count_utf16_code_units() {
        let valid = "🚲".repeat(60);
        let too_long = "🚲".repeat(61);
        let store = crate::store::Memory::default();
        assert_eq!(note(&valid).unwrap().as_deref(), Some(valid.as_str()));
        assert_eq!(note(&too_long), Err(Error::Note));
        assert!(list(&store, &valid).unwrap().is_empty());
        assert!(matches!(list(&store, &too_long), Err(Error::Query)));
    }
    use crate::store::Memory;
    use serde_json::json;

    fn doc(name: &str, reach: f64) -> Value {
        json!({"schema_version": 1, "geometry": {"name": name, "reach": reach, "stack": 560.0}, "evidence": {}})
    }

    #[test]
    fn iso_times_match_javascript() {
        assert_eq!(iso_time(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            iso_time(1_796_774_400_000 + 8 * 3_600_000 + 5 * 60_000 + 3_120),
            "2026-12-09T08:05:03.120Z"
        );
    }

    #[test]
    fn save_list_get_and_limits() {
        let mut store = Memory::default();
        let (first, created) = save(&mut store, &doc("Road", 380.0), "", "t1".into()).unwrap();
        assert!(created && first.changes.is_none() && first.note.is_none());
        assert_eq!(first.revision, crate::json::revision(&doc("Road", 380.0)));
        let (again, created) =
            save(&mut store, &doc("Road", 380.0), "ignored", "t2".into()).unwrap();
        assert!(!created);
        assert_eq!(
            again, first,
            "a repeated save returns the stored row unchanged"
        );
        let (second, _) =
            save(&mut store, &doc("Road", 392.0), " reach 392 ", "t3".into()).unwrap();
        assert_eq!(second.note.as_deref(), Some("reach 392"));
        let changes = second.changes.unwrap();
        assert_eq!(changes["against"], first.revision.as_str());
        assert!(crate::json::same(
            &changes["fields"][0],
            &json!({"field": "reach", "before": 380.0, "after": 392.0})
        ));
        let rows = list(&store, "ROAD").unwrap();
        assert_eq!(rows.iter().map(|r| r.sequence).collect::<Vec<_>>(), [2, 1]);
        assert!(list(&store, "gravel").unwrap().is_empty());
        let (row, document) = get(&store, &first.revision).unwrap();
        assert_eq!(row.sequence, 1);
        assert!(crate::json::same(&document, &doc("Road", 380.0)));
        assert_eq!(note(&"x".repeat(121)), Err(Error::Note));
        assert_eq!(note("a\nb"), Err(Error::Note));
        assert_eq!(get(&store, &"0".repeat(64)).unwrap_err(), Error::Missing);
    }

    #[test]
    fn altered_rows_and_full_archive_are_refused() {
        let mut store = Memory::default();
        let (row, _) = save(&mut store, &doc("Road", 380.0), "", "t".into()).unwrap();
        let text = store.0[KEY].replace("380", "381");
        store.0.insert(KEY.into(), text);
        assert_eq!(get(&store, &row.revision).unwrap_err(), Error::Altered);
        let mut store = Memory::default();
        for i in 0..MAX_ENTRIES {
            save(&mut store, &doc("Road", 300.0 + i as f64), "", "t".into()).unwrap();
        }
        assert_eq!(
            save(&mut store, &doc("Road", 999.0), "", "t".into()).unwrap_err(),
            Error::Full
        );
        store.0.insert(KEY.into(), "[]".into());
        assert_eq!(list(&store, "").unwrap_err(), Error::Unreadable);
        // A corrupt record is never overwritten by a save.
        assert_eq!(
            save(&mut store, &doc("Road", 380.0), "", "t".into()).unwrap_err(),
            Error::Unreadable
        );
        assert_eq!(store.0[KEY], "[]");
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn native_app_and_scoped_cli_share_archive_file_and_writer_lock() {
        use std::{sync::Barrier, thread, time::Instant};

        use crate::store::{DirectoryFiles, Files};
        use cap_std::{ambient_authority, fs::Dir};

        let temp = tempfile::tempdir().unwrap();
        let mut app = Files(temp.path().to_owned());
        let cli = DirectoryFiles(Dir::open_ambient_dir(temp.path(), ambient_authority()).unwrap());
        let frame = doc("Road", 380.);
        let (row, _) = save(&mut app, &frame, "", "t1".into()).unwrap();
        assert_eq!(get(&cli, &row.revision).unwrap().0, row);
        let hold = app.hold(KEY).unwrap();
        assert!(matches!(cli.hold(KEY).unwrap(), Hold::Wait));
        let started = Instant::now();
        let result = save_interactive(&mut app, &frame, "", "t2".into());
        assert!(matches!(result, Err(Error::Busy)));
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "Studio used the MCP wait"
        );

        let start = &Barrier::new(3);
        let (app_row, cli_row) = thread::scope(|scope| {
            let mut app_writer = Files(temp.path().to_owned());
            let app_save = scope.spawn(move || {
                start.wait();
                save(&mut app_writer, &doc("Road", 390.), "", "t2".into()).unwrap()
            });
            let cli_save = scope.spawn(move || {
                let mut cli = cli;
                start.wait();
                save(&mut cli, &doc("Road", 400.), "", "t3".into()).unwrap()
            });
            start.wait();
            thread::sleep(Duration::from_millis(100));
            drop(hold);
            (app_save.join().unwrap().0, cli_save.join().unwrap().0)
        });
        let rows = list(&app, "road").unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2], row);
        assert!(rows[..2].contains(&app_row) && rows[..2].contains(&cli_row));
        assert_ne!(app_row.sequence, cli_row.sequence);
    }

    /// A hand-edited row: a short or non-ASCII revision is listed whole (it used
    /// to panic the window), and a row without `name_search` or `kind` still reads.
    #[test]
    fn odd_rows_are_listed_without_a_panic() {
        assert_eq!(short("abc"), "abc");
        assert_eq!(
            short(&format!("a{}", "é".repeat(6))),
            format!("a{}", "é".repeat(6))
        );
        assert_eq!(short(&"f".repeat(64)), "f".repeat(12));
        let mut store = Memory::default();
        save(&mut store, &doc("Road", 380.0), "", "t".into()).unwrap();
        let mut record: Value = serde_json::from_str(&store.0[KEY]).unwrap();
        let row = record["entries"][0].as_object_mut().unwrap();
        row.remove("name_search");
        row.remove("kind");
        store.0.insert(KEY.into(), record.to_string());
        assert_eq!(list(&store, "").unwrap().len(), 1);
    }
}
