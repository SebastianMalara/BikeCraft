//! Native task reports alongside the Studio revision archive.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    asset_verify::MAX_ASSET_BYTES,
    json::{canonical, sha256_hex},
    store::{wait_for_archive, Hold, Store, ARCHIVE_LOCK_WAIT},
};

const MAX_REPORT_BYTES: usize = 2_000_000;
const LOCK_KEY: &str = "bikecraft-tasks";
const STORE_FAILURE: &str = "Unable to access the local task archive.";
const REPORT_INTEGRITY: &str = "Archived task failed integrity verification.";
const STEP_INTEGRITY: &str = "Archived STEP failed integrity verification.";

#[derive(Serialize, Deserialize)]
struct Record {
    report: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    step_base64: Option<String>,
}

pub fn valid_revision(revision: &str) -> bool {
    revision.len() == 64
        && revision
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn key(revision: &str) -> String {
    format!("bikecraft-task-{revision}")
}

fn verify_step(report: &Value, step: Option<&[u8]>) -> Result<(), &'static str> {
    let digest = step.map(sha256_hex);
    match report.get("step_sha256") {
        Some(Value::Null) if digest.is_none() => Ok(()),
        Some(Value::String(value)) if digest.as_deref() == Some(value.as_str()) => Ok(()),
        _ => Err(STEP_INTEGRITY),
    }
}

fn read(text: &str, revision: &str) -> Result<(Record, Value), &'static str> {
    let record: Record = serde_json::from_str(text).map_err(|_| REPORT_INTEGRITY)?;
    if record.report.len() > MAX_REPORT_BYTES || sha256_hex(record.report.as_bytes()) != revision {
        return Err(REPORT_INTEGRITY);
    }
    let report: Value = serde_json::from_str(&record.report).map_err(|_| REPORT_INTEGRITY)?;
    let step = record
        .step_base64
        .as_deref()
        .map(|encoded| {
            if encoded.len() > MAX_ASSET_BYTES.div_ceil(3) * 4 {
                return Err(STEP_INTEGRITY);
            }
            STANDARD.decode(encoded).map_err(|_| STEP_INTEGRITY)
        })
        .transpose()?;
    if step
        .as_ref()
        .is_some_and(|bytes| bytes.len() > MAX_ASSET_BYTES)
    {
        return Err(STEP_INTEGRITY);
    }
    verify_step(&report, step.as_deref())?;
    Ok((record, report))
}

pub fn save(
    store: &mut dyn Store,
    report: &Value,
    step: Option<&[u8]>,
) -> Result<Value, &'static str> {
    let raw = canonical(report);
    if raw.len() > MAX_REPORT_BYTES {
        return Err("Task report exceeds the 2 MB archive limit.");
    }
    if step.is_some_and(|bytes| bytes.len() > MAX_ASSET_BYTES) {
        return Err("Task STEP exceeds the 16 MiB archive limit.");
    }
    verify_step(report, step)?;
    let revision = sha256_hex(raw.as_bytes());
    let key = key(&revision);
    let record = Record {
        report: raw,
        step_base64: step.map(|bytes| STANDARD.encode(bytes)),
    };
    let _guard =
        match wait_for_archive(store, LOCK_KEY, ARCHIVE_LOCK_WAIT).map_err(|_| STORE_FAILURE)? {
            Hold::Held(guard) => guard,
            Hold::Wait => return Err("The task archive is busy. Try again."),
        };
    let created = match store.get(&key).map_err(|_| STORE_FAILURE)? {
        Some(text) => {
            let (existing, _) = read(&text, &revision)?;
            if existing.report != record.report || existing.step_base64 != record.step_base64 {
                return Err(REPORT_INTEGRITY);
            }
            false
        }
        None => {
            store
                .set(
                    &key,
                    &serde_json::to_string(&record).map_err(|_| STORE_FAILURE)?,
                )
                .map_err(|_| STORE_FAILURE)?;
            true
        }
    };
    Ok(json!({"revision": revision, "created": created, "report": report}))
}

pub fn get(store: &dyn Store, revision: &str, include_step: bool) -> Result<Value, &'static str> {
    if !valid_revision(revision) {
        return Err("Invalid task revision.");
    }
    let text = store
        .get(&key(revision))
        .map_err(|_| STORE_FAILURE)?
        .ok_or("Task revision not found.")?;
    let (record, report) = read(&text, revision)?;
    let mut result = json!({"revision": revision, "report": report});
    if let Some(step) = record.step_base64.filter(|_| include_step) {
        result["step_base64"] = json!(step);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Memory;

    #[test]
    fn task_revisions_share_one_lock_file() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = crate::store::Files(directory.path().to_owned());
        for task in ["change_stem", "check_cage"] {
            let report = json!({"task": task, "step_sha256": null});
            assert_eq!(save(&mut store, &report, None).unwrap()["created"], true);
        }
        let locks: Vec<_> = directory
            .path()
            .read_dir()
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "lock"))
            .collect();
        assert_eq!(locks, [directory.path().join("bikecraft-tasks.lock")]);
    }

    #[test]
    fn report_and_step_round_trip_and_are_both_content_checked() {
        let mut store = Memory::default();
        let data = b"supplied STEP bytes";
        let report = json!({"task":"measure", "step_sha256":sha256_hex(data)});
        let saved = save(&mut store, &report, Some(data)).unwrap();
        let revision = saved["revision"].as_str().unwrap();
        let again = save(&mut store, &report, Some(data)).unwrap();
        assert_eq!(again["revision"], revision);
        assert_eq!(again["created"], false);
        assert_eq!(
            get(&store, revision, false).unwrap(),
            json!({"revision":revision, "report":report})
        );
        assert_eq!(
            get(&store, revision, true).unwrap()["step_base64"],
            STANDARD.encode(data)
        );
        let key = key(revision);
        let mut record: Record = serde_json::from_str(&store.0[&key]).unwrap();
        record.step_base64 = Some(STANDARD.encode(b"altered"));
        store
            .0
            .insert(key.clone(), serde_json::to_string(&record).unwrap());
        assert_eq!(get(&store, revision, false), Err(STEP_INTEGRITY));
        record.report = "{}".into();
        store.0.insert(key, serde_json::to_string(&record).unwrap());
        assert_eq!(get(&store, revision, true), Err(REPORT_INTEGRITY));
        assert_eq!(
            get(&store, "../outside", false),
            Err("Invalid task revision.")
        );
    }
}
