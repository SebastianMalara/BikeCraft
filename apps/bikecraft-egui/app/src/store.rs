//! Studio storage adapters.

pub use bikecraft_host::store::{Hold, Memory, Store, StoreError};
#[cfg(not(target_family = "wasm"))]
pub use bikecraft_host::store::Files;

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

/// The store the app starts with: `localStorage` in the browser; natively the
/// folder in `BIKECRAFT_DATA_DIR`, else eframe's data folder for BikeCraft.
pub fn default_store() -> Box<dyn Store> {
    #[cfg(target_family = "wasm")]
    return Box::new(Local);
    #[cfg(not(target_family = "wasm"))]
    {
        let dir = std::env::var_os("BIKECRAFT_DATA_DIR").map(std::path::PathBuf::from).or_else(|| eframe::storage_dir("BikeCraft"));
        match dir {
            Some(dir) => Box::new(Files(dir)),
            None => Box::new(Memory::default()),
        }
    }
}
