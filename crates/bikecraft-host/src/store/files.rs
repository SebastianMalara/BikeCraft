use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
};

use cap_std::{
    ambient_authority,
    fs::{Dir, OpenOptions},
};

use super::{Hold, Store, StoreError};

/// A native app data folder, opened on demand to keep reads side-effect free.
pub struct Files(pub PathBuf);

/// A directory already opened within the CLI's approved roots.
pub struct DirectoryFiles(pub Dir);

fn filename(key: &str, extension: &str) -> String {
    // Windows file names cannot hold ':' (`bikecraft:parts:v1`).
    format!("{}.{extension}", key.replace(':', "_"))
}

impl Store for DirectoryFiles {
    fn get(&self, key: &str) -> Result<Option<String>, StoreError> {
        match self.0.read_to_string(filename(key, "json")) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(StoreError::Unavailable),
        }
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
        let (mut file, temporary) =
            temporary_file(&self.0, ".record-").map_err(|_| StoreError::Full)?;
        let result = (|| {
            file.write_all(value.as_bytes())?;
            file.sync_all()?;
            drop(file);
            self.0.rename(&temporary, &self.0, filename(key, "json"))?;
            sync_dir(&self.0)
        })();
        if result.is_err() {
            let _ = self.0.remove_file(temporary);
        }
        result.map_err(|_| StoreError::Full)
    }

    fn hold(&self, key: &str) -> Result<Hold, StoreError> {
        let file = self
            .0
            .open_with(
                filename(key, "lock"),
                OpenOptions::new().create(true).write(true).truncate(false),
            )
            .map_err(|_| StoreError::Unavailable)?
            .into_std();
        match file.try_lock() {
            Ok(()) => Ok(Hold::Held(Some(Box::new(file)))),
            Err(fs::TryLockError::WouldBlock) => Ok(Hold::Wait),
            Err(fs::TryLockError::Error(error)) if error.kind() == io::ErrorKind::Unsupported => {
                Ok(Hold::Held(None))
            }
            Err(_) => Err(StoreError::Unavailable),
        }
    }
}

impl Files {
    fn open_for_write(&self) -> Result<DirectoryFiles, StoreError> {
        fs::create_dir_all(&self.0).map_err(|_| StoreError::Unavailable)?;
        Dir::open_ambient_dir(&self.0, ambient_authority())
            .map(DirectoryFiles)
            .map_err(|_| StoreError::Unavailable)
    }
}

impl Store for Files {
    fn get(&self, key: &str) -> Result<Option<String>, StoreError> {
        match Dir::open_ambient_dir(&self.0, ambient_authority()) {
            Ok(dir) => DirectoryFiles(dir).get(key),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(StoreError::Unavailable),
        }
    }

    fn stamp(&self, key: &str) -> Option<String> {
        let path = self.0.join(filename(key, "json"));
        match fs::metadata(&path) {
            Ok(m) => Some(format!(
                "{} {:?} {}",
                path.display(),
                m.modified().ok()?,
                m.len()
            )),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                Some(format!("{} none", path.display()))
            }
            Err(_) => None,
        }
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
        self.open_for_write()?.set(key, value)
    }

    fn hold(&self, key: &str) -> Result<Hold, StoreError> {
        self.open_for_write()?.hold(key)
    }
}

/// Stage a private file in the same directory as the destination.
pub fn temporary_file(
    dir: &Dir,
    prefix: &str,
) -> io::Result<(cap_std::fs::File, std::ffi::OsString)> {
    let mut options = cap_std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    // Tempfile supplies a unique, retried name. The caller publishes and
    // removes the staging file through the same directory handle.
    let temporary = tempfile::Builder::new()
        .disable_cleanup(true)
        .prefix(prefix)
        .make_in(".", |path| {
            dir.open_with(path.file_name().unwrap(), &options)
        })?;
    let name = temporary.path().file_name().unwrap().to_owned();
    Ok((temporary.into_file(), name))
}

pub fn sync_dir(_dir: &Dir) -> io::Result<()> {
    #[cfg(unix)]
    _dir.open(".")?.sync_all()?;
    Ok(())
}
