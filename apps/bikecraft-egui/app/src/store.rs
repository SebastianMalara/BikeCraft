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

/// What [`Store::hold`] gives.
pub enum Hold {
    /// Other writers stay out until the guard drops; `None` where the store
    /// has no other writers to keep out (memory, a named account).
    Held(Option<Box<dyn std::any::Any>>),
    /// Asked for and not granted yet (another tab or program holds it): ask
    /// again on a later frame. Nothing waits in the meantime.
    Wait,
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
    /// returned guard drops (natively a lock file, online a Web Lock). An
    /// error means the store has a lock and could not take it: do not write.
    fn hold(&self, _key: &str) -> Result<Hold, StoreError> {
        Ok(Hold::Held(None))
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

// One Web Lock per record, shared by every tab of the origin. A request is
// granted later, never during the frame that asks: `lock_take` says whether
// it has been, and takes it; `lock_release` gives it back. A grant nobody
// takes (the panel closed meanwhile) goes back by itself. Without Web Locks
// (an insecure page) there is nothing to hold: 3.
// shortcut: there, two tabs saving in the same instant can still race (the
// last write wins); the read, checks and write of one save run in one call,
// and a copy saved since the editor opened is still refused. Refusing would
// stop every save on such a page.
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = "
    const granted = new Map(), asked = new Set(), failed = new Set();
    export function lock_take(key) {
        if (!navigator.locks) return 3;
        const lock = granted.get(key);
        if (lock) { lock.taken = true; return 2; }
        if (failed.delete(key)) return 4;
        if (!asked.has(key)) {
            asked.add(key);
            navigator.locks.request(key, () => new Promise(resolve => {
                asked.delete(key);
                const lock = { resolve, taken: false };
                granted.set(key, lock);
                setTimeout(() => { if (granted.get(key) === lock && !lock.taken) lock_release(key); }, 2000);
            })).catch(() => { asked.delete(key); failed.add(key); });
        }
        return 1;
    }
    export function lock_release(key) {
        const lock = granted.get(key);
        granted.delete(key);
        if (lock) lock.resolve();
    }
")]
extern "C" {
    fn lock_take(key: &str) -> u32;
    fn lock_release(key: &str);
}

/// Gives the Web Lock of its key back when dropped.
#[cfg(target_family = "wasm")]
struct WebLock(String);

#[cfg(target_family = "wasm")]
impl Drop for WebLock {
    fn drop(&mut self) {
        lock_release(&self.0);
    }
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

    /// The record's Web Lock, as `archive::save_web` takes the archive's.
    fn hold(&self, key: &str) -> Result<Hold, StoreError> {
        match lock_take(key) {
            2 => Ok(Hold::Held(Some(Box::new(WebLock(key.to_owned()))))),
            3 => Ok(Hold::Held(None)),
            4 => Err(StoreError::Unavailable),
            _ => Ok(Hold::Wait),
        }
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

    /// An exclusive lock on `<key>.lock` beside the record, released on drop;
    /// [`Hold::Wait`] while another program holds it.
    fn hold(&self, key: &str) -> Result<Hold, StoreError> {
        std::fs::create_dir_all(&self.0).map_err(|_| StoreError::Unavailable)?;
        let path = self.path(key).with_extension("lock");
        let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(path).map_err(|_| StoreError::Unavailable)?;
        match file.try_lock() {
            Ok(()) => Ok(Hold::Held(Some(Box::new(file)))),
            Err(std::fs::TryLockError::WouldBlock) => Ok(Hold::Wait),
            // shortcut: a folder that cannot lock at all (some network shares)
            // has nothing to hold, as in memory: two programs saving in the
            // same instant can race there (the last write wins); a copy saved
            // since the editor opened is still refused. Refusing would stop
            // every save there.
            Err(std::fs::TryLockError::Error(e)) if e.kind() == std::io::ErrorKind::Unsupported => Ok(Hold::Held(None)),
            Err(_) => Err(StoreError::Unavailable),
        }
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
