//! Small text records that outlive the tab: the project revision archive
//! ([`crate::archive`]). In the browser they live in `localStorage` under the
//! same keys the previous Online Studio used, so what it stored still opens; the
//! native app keeps one file per key in its data folder; tests use [`Memory`].
//! Nothing is read or written until a feature asks for its key.

use std::collections::BTreeMap;

/// Why a record could not be read or written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// Storage is switched off or blocked (private mode, site data disabled).
    Unavailable,
    /// The browser refused the write (quota) or the file could not be written.
    Full,
}

pub trait Store {
    fn get(&self, key: &str) -> Result<Option<String>, StoreError>;
    fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError>;
    /// For callers that keep what they read: a mark that changes when someone
    /// else (another tab or program) may have changed the record. After its own
    /// `set` a caller keeps what it wrote under the mark read then. `None`: the
    /// store cannot tell, so read every time.
    fn stamp(&self, _key: &str) -> Option<String> {
        None
    }
    /// For a read, check and write of `key`: keeps other writers out until the
    /// returned guard drops, where the store can (natively, a lock file).
    fn hold(&self, _key: &str) -> Option<Box<dyn std::any::Any>> {
        None
    }
    /// Whether the record outlives this session (a reload, a restart).
    fn persistent(&self, _key: &str) -> bool {
        true
    }
}

/// Records in memory (tests, and a fallback when no folder is known).
#[derive(Clone, Debug, Default)]
pub struct Memory(pub BTreeMap<String, String>);

impl Store for Memory {
    fn get(&self, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self.0.get(key).cloned())
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
        self.0.insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn persistent(&self, _key: &str) -> bool {
        false
    }
}

/// This origin's `localStorage`, with the record's key unchanged.
#[cfg(target_family = "wasm")]
pub struct Local;

#[cfg(target_family = "wasm")]
impl Local {
    fn storage() -> Result<web_sys::Storage, StoreError> {
        web_sys::window().and_then(|w| w.local_storage().ok().flatten()).ok_or(StoreError::Unavailable)
    }
}

// The browser tells other tabs of a change to `localStorage` with a `storage` event.
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(
    inline_js = "let n = 0; addEventListener('storage', () => { n += 1; }); export function storage_changes() { return n; }"
)]
extern "C" {
    fn storage_changes() -> u32;
}

#[cfg(target_family = "wasm")]
impl Store for Local {
    fn get(&self, key: &str) -> Result<Option<String>, StoreError> {
        Self::storage()?.get_item(key).map_err(|_| StoreError::Unavailable)
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
        Self::storage()?.set_item(key, value).map_err(|_| StoreError::Full)
    }

    /// Changes when another tab writes any record.
    fn stamp(&self, _key: &str) -> Option<String> {
        Some(format!("local {}", storage_changes()))
    }
}

/// One `<key>.json` file per record in a folder (native).
#[cfg(not(target_family = "wasm"))]
pub struct Files(pub std::path::PathBuf);

#[cfg(not(target_family = "wasm"))]
impl Files {
    fn path(&self, key: &str) -> std::path::PathBuf {
        // Windows file names cannot hold ':' (`bikecraft:parts:v1`).
        self.0.join(format!("{}.json", key.replace(':', "_")))
    }
}

#[cfg(not(target_family = "wasm"))]
impl Store for Files {
    fn get(&self, key: &str) -> Result<Option<String>, StoreError> {
        match std::fs::read_to_string(self.path(key)) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(StoreError::Unavailable),
        }
    }

    /// The file's path, time and size: another program's write changes them.
    fn stamp(&self, key: &str) -> Option<String> {
        let path = self.path(key);
        match std::fs::metadata(&path) {
            Ok(m) => Some(format!("{} {:?} {}", path.display(), m.modified().ok()?, m.len())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(format!("{} none", path.display())),
            Err(_) => None,
        }
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
        static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        std::fs::create_dir_all(&self.0).map_err(|_| StoreError::Unavailable)?;
        // Write beside, then rename: a crash never leaves half a record. The
        // name is this write's own, so two programs never share it.
        let n = WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = self.path(key).with_extension(format!("json.{}-{n}.tmp", std::process::id()));
        let written = std::fs::write(&tmp, value).and_then(|()| std::fs::rename(&tmp, self.path(key)));
        if written.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        written.map_err(|_| StoreError::Full)
    }

    /// An exclusive lock on `<key>.lock` beside the record, released on drop.
    fn hold(&self, key: &str) -> Option<Box<dyn std::any::Any>> {
        std::fs::create_dir_all(&self.0).ok()?;
        let path = self.path(key).with_extension("lock");
        let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(path).ok()?;
        file.lock().ok()?;
        Some(Box::new(file))
    }
}

/// The store the app starts with: `localStorage` in the browser; natively the
/// folder in `BIKECRAFT_DATA_DIR`, else eframe's data folder for BikeCraft.
pub fn default_store() -> Box<dyn Store> {
    #[cfg(target_family = "wasm")]
    return if crate::selfhost::named_account() { Box::new(crate::selfhost::AccountStore::default()) } else { Box::new(Local) };
    #[cfg(not(target_family = "wasm"))]
    {
        let dir = std::env::var_os("BIKECRAFT_DATA_DIR").map(std::path::PathBuf::from).or_else(|| eframe::storage_dir("BikeCraft"));
        match dir {
            Some(dir) => Box::new(Files(dir)),
            None => Box::new(Memory::default()),
        }
    }
}
