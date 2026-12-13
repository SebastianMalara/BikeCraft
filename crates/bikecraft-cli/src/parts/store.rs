use std::{
    collections::BTreeMap,
    env, fs,
    fs::{File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use bikecraft_core::parts::{self, Profile};
use bikecraft_host::parts::Records;
use serde_json::Value;
use tempfile::NamedTempFile;

use super::{missing, Error, Result};

const SUFFIX: &str = ".bcpart.json";
const IMPORT_JOURNAL: &str = ".import-pending.json";

#[derive(Default)]
pub struct Store(pub Option<PathBuf>);

pub struct Library<'a> {
    root: &'a Path,
    pub records: Records,
    unreadable: BTreeMap<String, String>,
}

impl Store {
    pub fn access<T>(
        &self,
        write: bool,
        action: impl FnOnce(Library<'_>) -> Result<T>,
    ) -> Result<T> {
        let root = self
            .0
            .clone()
            .or_else(|| {
                env::var_os("BIKECRAFT_PARTS_DIR")
                    .filter(|dir| !dir.is_empty())
                    .map(PathBuf::from)
            })
            .or_else(|| {
                env::home_dir().map(|dir| dir.join("Documents").join("BikeCraft").join("Parts"))
            })
            .ok_or_else(|| Error::usage("Set --parts-dir or BIKECRAFT_PARTS_DIR."))?;
        if write {
            fs::create_dir_all(&root)?;
        } else if !root.try_exists()? {
            return action(Library {
                root: &root,
                records: Records::new(),
                unreadable: BTreeMap::new(),
            });
        }

        // CLI and MCP share this lock. The file stays in place after unlock so
        // all waiters keep locking the same file, including after a crash.
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join(".lock"))?;
        lock.lock()?;
        recover(&root)?;
        let mut records = Records::new();
        let mut unreadable = BTreeMap::new();
        for entry in fs::read_dir(&root)? {
            let entry = entry?;
            let filename = entry.file_name();
            let filename = filename.to_string_lossy();
            let Some(id) = filename.strip_suffix(SUFFIX) else {
                continue;
            };
            let part = if parts::is_slug(id) {
                read(&entry.path()).and_then(|part| {
                    if parts::validate(&part, Profile::Draft).valid
                        && parts::part_id(&part) == Some(id)
                    {
                        Ok(part)
                    } else {
                        Err(Error::usage(
                            "The part is invalid or does not match its filename.",
                        ))
                    }
                })
            } else {
                Err(Error::usage("The filename needs a lowercase part id."))
            };
            match part {
                Ok(part) => {
                    records.insert(id.to_owned(), part);
                }
                Err(error) => {
                    let message = format!("Cannot use part file {filename:?}. {}", error.message);
                    eprintln!("Warning: {message}");
                    unreadable.insert(id.to_owned(), message);
                }
            }
        }
        action(Library {
            root: &root,
            records,
            unreadable,
        })
    }
}

impl Library<'_> {
    pub fn ensure_readable(&self, id: &str) -> Result<()> {
        if let Some(message) = self.unreadable.get(id) {
            return Err(Error::usage(message));
        }
        if !self.records.contains_key(id) {
            // On case-insensitive file systems a differently cased name can
            // resolve to the same path. Preserve it even if it was skipped.
            match fs::symlink_metadata(part_path(self.root, id)) {
                Ok(_) => {
                    return Err(Error::usage(format!(
                        "Cannot use part file {id}{SUFFIX}. Check its filename."
                    )))
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<&Value> {
        self.ensure_readable(id)?;
        self.records.get(id).ok_or_else(missing)
    }

    pub fn next_revision(&self, id: &str) -> Result<u64> {
        let current = self
            .records
            .get(id)
            .and_then(|part| part["revision"].as_u64());
        let revision = match current {
            Some(current) => current,
            None => {
                let prefix = format!("{id}@");
                let dir = match fs::read_dir(self.root.join(".deleted")) {
                    Ok(dir) => dir,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(1),
                    Err(error) => return Err(error.into()),
                };
                let mut max = 0;
                for entry in dir {
                    if let Some(revision) = entry?
                        .file_name()
                        .to_str()
                        .and_then(|name| name.strip_suffix(SUFFIX))
                        .and_then(|name| name.strip_prefix(&prefix))
                        .and_then(|revision| revision.parse::<u64>().ok())
                    {
                        max = max.max(revision);
                    }
                }
                max
            }
        };
        revision
            .checked_add(1)
            .ok_or_else(|| Error::conflict("The revision counter is exhausted."))
    }

    pub fn save(&self, id: &str, part: &Value) -> Result<()> {
        atomic_json(&part_path(self.root, id), part)
    }

    pub fn delete(&self, id: &str, part: &Value) -> Result<()> {
        let archived = archive_path(self.root, id, part)?;
        fs::rename(part_path(self.root, id), &archived)?;
        sync_dir(&self.root.join(".deleted"))?;
        sync_dir(self.root)?;
        Ok(())
    }

    pub fn import(&self, writes: Records) -> Result<()> {
        if writes.is_empty() {
            return Ok(());
        }
        // Persist the whole validated batch before any replacements. If the
        // process stops mid-batch, the next locked access finishes the same
        // writes with the same revisions before exposing the library.
        atomic_json(
            &self.root.join(IMPORT_JOURNAL),
            &serde_json::to_value(writes)?,
        )?;
        recover(self.root)
    }
}

fn part_path(root: &Path, id: &str) -> PathBuf {
    root.join(format!("{id}{SUFFIX}"))
}

fn read(path: &Path) -> Result<Value> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(Error::usage("Expected a regular part file."));
    }
    Ok(serde_json::from_reader(io::BufReader::new(File::open(
        path,
    )?))?)
}

fn recover(root: &Path) -> Result<()> {
    let path = root.join(IMPORT_JOURNAL);
    if !path.try_exists()? {
        return Ok(());
    }
    let pending: Records = serde_json::from_value(read(&path)?)?;
    for (id, part) in &pending {
        if !parts::is_slug(id)
            || parts::part_id(part) != Some(id)
            || !parts::validate(part, Profile::Draft).valid
        {
            return Err(Error::usage(
                "The interrupted import contains an invalid part.",
            ));
        }
    }
    for (id, part) in &pending {
        let target = part_path(root, id);
        match fs::symlink_metadata(&target) {
            Ok(meta) if meta.is_file() => {
                let current = read(&target)?;
                if current != *part {
                    let archive = archive_path(root, id, &current)?;
                    atomic_json(&archive, &current)?;
                }
            }
            Ok(_) => return Err(Error::usage("An import target is not a regular part file.")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    for (id, part) in pending {
        atomic_json(&part_path(root, &id), &part)?;
    }
    fs::remove_file(path)?;
    sync_dir(root)?;
    Ok(())
}

fn archive_path(root: &Path, id: &str, part: &Value) -> Result<PathBuf> {
    let dir = root.join(".deleted");
    fs::create_dir_all(&dir)?;
    let revision = part["revision"]
        .as_u64()
        .ok_or_else(|| Error::usage("Invalid stored revision."))?;
    Ok(dir.join(format!("{id}@{revision}{SUFFIX}")))
}

pub fn atomic_json(path: &Path, value: &Value) -> Result<()> {
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(&mut temp, value)?;
    temp.write_all(b"\n")?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|error| error.error)?;
    sync_dir(parent)?;
    Ok(())
}

fn sync_dir(_path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(_path)?.sync_all()?;
    Ok(())
}
