//! Shared storage of small JSON records.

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
    /// has no other writers to keep out (for example an in-memory store).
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

#[cfg(not(target_family = "wasm"))]
pub(crate) fn wait_for_archive(
    store: &dyn Store,
    key: &str,
    timeout: std::time::Duration,
) -> Result<Hold, StoreError> {
    use std::{
        thread::sleep,
        time::{Duration, Instant},
    };

    let deadline = Instant::now() + timeout;
    loop {
        let hold = store.hold(key)?;
        let remaining = deadline.saturating_duration_since(Instant::now());
        if !matches!(hold, Hold::Wait) || remaining.is_zero() {
            return Ok(hold);
        }
        sleep(remaining.min(Duration::from_millis(25)));
    }
}

/// SQLite-compatible lock wait for native MCP writes. Studio uses a shorter wait.
pub(crate) const ARCHIVE_LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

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

#[cfg(not(target_family = "wasm"))]
mod files;
#[cfg(not(target_family = "wasm"))]
pub use files::{sync_dir, temporary_file, DirectoryFiles, Files};
