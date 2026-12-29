use std::{
    collections::BTreeMap,
    env, fs,
    fs::File,
    io::{self, Write},
    path::{Path, PathBuf},
};

use crate::write_paths::{temporary_file, WritePaths};
use bikecraft_core::parts::{self, Profile};
use bikecraft_host::parts::Records;
use cap_std::{ambient_authority, fs::Dir};
use serde_json::Value;
use tempfile::NamedTempFile;

use super::{missing, Error, Result};

const SUFFIX: &str = ".bcpart.json";
const IMPORT_JOURNAL: &str = ".import-pending.json";

#[derive(Default)]
pub struct Store(pub Option<PathBuf>);

pub struct Library<'a> {
    dir: Option<&'a Dir>,
    pub records: Records,
    unreadable: BTreeMap<String, String>,
}

impl Store {
    pub fn access<T>(
        &self,
        write: bool,
        action: impl FnOnce(Library<'_>) -> Result<T>,
    ) -> Result<T> {
        self.access_with_paths(None, write, action)
    }

    pub fn access_with_paths<T>(
        &self,
        paths: Option<&WritePaths>,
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
        let dir = if let Some(paths) = paths.filter(|_| write) {
            paths.create_dir(&root).map_err(Error::usage)?.0
        } else {
            if write {
                fs::create_dir_all(&root)?;
            }
            match Dir::open_ambient_dir(&root, ambient_authority()) {
                Ok(dir) => dir,
                Err(error) if !write && error.kind() == io::ErrorKind::NotFound => {
                    return action(Library {
                        dir: None,
                        records: Records::new(),
                        unreadable: BTreeMap::new(),
                    });
                }
                Err(error) => return Err(error.into()),
            }
        };

        // CLI and MCP share this lock. The file stays in place after unlock so
        // all waiters keep locking the same file, including after a crash.
        let can_recover = paths.is_none() || write;
        let mut open = cap_std::fs::OpenOptions::new();
        open.read(true).write(can_recover).create(can_recover);
        let lock = match dir.open_with(".lock", &open) {
            Ok(lock) => Some(lock.into_std()),
            Err(error) if !can_recover && error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        if can_recover {
            lock.as_ref().expect("writable lock").lock()?;
            recover(&dir)?;
        } else {
            if let Some(lock) = &lock {
                lock.lock_shared()?;
            }
            if dir.try_exists(IMPORT_JOURNAL)? {
                return Err(Error::usage("An interrupted import needs recovery. Open the library with the local Parts CLI."));
            }
        }
        let mut records = Records::new();
        let mut unreadable = BTreeMap::new();
        for entry in dir.entries()? {
            let path = entry?.file_name();
            let filename = path.to_string_lossy();
            let Some(id) = filename.strip_suffix(SUFFIX) else {
                continue;
            };
            let part = if parts::is_slug(id) {
                read(&dir, Path::new(&path)).and_then(|part| {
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
            dir: Some(&dir),
            records,
            unreadable,
        })
    }
}

impl Library<'_> {
    fn dir(&self) -> Result<&Dir> {
        self.dir.ok_or_else(missing)
    }

    pub fn ensure_readable(&self, id: &str) -> Result<()> {
        if let Some(message) = self.unreadable.get(id) {
            return Err(Error::usage(message));
        }
        if let Some(dir) = self.dir.filter(|_| !self.records.contains_key(id)) {
            // On case-insensitive file systems a differently cased name can
            // resolve to the same path. Preserve it even if it was skipped.
            match dir.symlink_metadata(part_path(id)) {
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
                let Some(dir) = self.dir else {
                    return Ok(1);
                };
                let dir = match dir.read_dir(".deleted") {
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
        atomic_json_in(self.dir()?, &part_path(id), part)
    }

    pub fn delete(&self, id: &str, part: &Value) -> Result<()> {
        let dir = self.dir()?;
        let (archive, archived) = archive_entry(dir, id, part)?;
        dir.rename(part_path(id), &archive, archived)?;
        crate::write_paths::sync_dir(&archive)?;
        crate::write_paths::sync_dir(dir)?;
        Ok(())
    }

    pub fn import(&self, writes: Records) -> Result<()> {
        if writes.is_empty() {
            return Ok(());
        }
        // Persist the whole validated batch before any replacements. If the
        // process stops mid-batch, the next locked access finishes the same
        // writes with the same revisions before exposing the library.
        let dir = self.dir()?;
        atomic_json_in(dir, IMPORT_JOURNAL, &serde_json::to_value(writes)?)?;
        recover(dir)
    }
}

fn part_path(id: &str) -> String {
    format!("{id}{SUFFIX}")
}

fn read(dir: &Dir, path: impl AsRef<Path>) -> Result<Value> {
    let path = path.as_ref();
    if !dir.symlink_metadata(path)?.is_file() {
        return Err(Error::usage("Expected a regular part file."));
    }
    Ok(serde_json::from_reader(io::BufReader::new(
        dir.open(path)?,
    ))?)
}

fn recover(dir: &Dir) -> Result<()> {
    let path = IMPORT_JOURNAL;
    if !dir.try_exists(path)? {
        return Ok(());
    }
    let pending: Records = serde_json::from_value(read(dir, path)?)?;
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
        let target = part_path(id);
        match dir.symlink_metadata(&target) {
            Ok(meta) if meta.is_file() => {
                let current = read(dir, &target)?;
                if current != *part {
                    let (archive, name) = archive_entry(dir, id, &current)?;
                    atomic_json_in(&archive, &name, &current)?;
                }
            }
            Ok(_) => return Err(Error::usage("An import target is not a regular part file.")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    for (id, part) in pending {
        atomic_json_in(dir, &part_path(&id), &part)?;
    }
    dir.remove_file(path)?;
    crate::write_paths::sync_dir(dir)?;
    Ok(())
}

fn archive_entry(root: &Dir, id: &str, part: &Value) -> Result<(Dir, String)> {
    root.create_dir_all(".deleted")?;
    let dir = root.open_dir(".deleted")?;
    let revision = part["revision"]
        .as_u64()
        .ok_or_else(|| Error::usage("Invalid stored revision."))?;
    Ok((dir, format!("{id}@{revision}{SUFFIX}")))
}

fn atomic_json_in(dir: &Dir, path: &str, value: &Value) -> Result<()> {
    let (mut file, stage) = temporary_file(dir, ".part-")?;
    let result = (|| -> Result<()> {
        serde_json::to_writer_pretty(&mut file, value)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        drop(file);
        dir.rename(&stage, dir, path)?;
        crate::write_paths::sync_dir(dir)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = dir.remove_file(&stage);
    }
    result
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
