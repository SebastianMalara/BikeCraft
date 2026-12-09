//! Native dialogs through `rfd` (from the Phase 0 prototype); in the browser the
//! same calls open the file chooser (Open) and download a file (Save). Results come
//! back as messages so the UI thread never blocks.

use std::future::Future;
use std::path::PathBuf;
use std::sync::mpsc::Sender;

/// Everything a menu item, shortcut or button can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(target_family = "wasm", allow(dead_code))]
pub enum Action {
    Home,
    New,
    Open,
    Save,
    SaveAs,
    ImportBikegeocalc,
    /// Close the active project's tab (asks when it has unsaved changes).
    CloseTab,
    NextTab,
    PrevTab,
    Undo,
    Redo,
    Settings,
    ToggleTheme,
    SetLang(crate::i18n::Lang),
    Workspace(usize),
    ToggleTree,
    ToggleParams,
    /// Fit the frame into the area the panels leave uncovered (the only thing that
    /// moves the view besides the user's own zoom and pan).
    FitView,
    ZoomIn,
    ZoomOut,
    About,
    Quit,
}

/// What a picked file is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Project,
    Bikegeocalc,
}

pub enum Msg {
    Action(Action),
    /// A command of the table by id (the macOS menu).
    Command(String),
    Opened {
        purpose: Purpose,
        label: String,
        path: Option<PathBuf>,
        bytes: Vec<u8>,
    },
    /// Document `doc` (its tab id) was written.
    Saved {
        doc: u64,
        label: String,
        path: Option<PathBuf>,
    },
    /// The save dialog for `doc` was dismissed.
    SaveCancelled {
        doc: u64,
    },
    Failed(String),
}

#[cfg(not(target_family = "wasm"))]
fn spawn(fut: impl Future<Output = ()> + Send + 'static) {
    std::thread::spawn(move || pollster::block_on(fut));
}

#[cfg(target_family = "wasm")]
fn spawn(fut: impl Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(fut);
}

/// Default folder for Open/Save: `BIKECRAFT_DIR`, else next to the current file, else home.
#[cfg(not(target_family = "wasm"))]
pub fn default_dir(current: Option<&PathBuf>) -> PathBuf {
    std::env::var_os("BIKECRAFT_DIR")
        .map(PathBuf::from)
        .or_else(|| current.and_then(|p| p.parent().map(PathBuf::from)))
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn path_of(_h: &rfd::FileHandle) -> Option<PathBuf> {
    #[cfg(not(target_family = "wasm"))]
    return Some(_h.path().to_path_buf());
    #[cfg(target_family = "wasm")]
    None
}

pub fn pick_open(tx: Sender<Msg>, ctx: egui::Context, purpose: Purpose, _current: Option<PathBuf>) {
    let dialog = rfd::AsyncFileDialog::new().add_filter("JSON", &["json"]);
    #[cfg(not(target_family = "wasm"))]
    let dialog = dialog.set_directory(default_dir(_current.as_ref()));
    spawn(async move {
        if let Some(handle) = dialog.pick_file().await {
            let bytes = handle.read().await;
            let _ = tx.send(Msg::Opened { purpose, label: handle.file_name(), path: path_of(&handle), bytes });
            ctx.request_repaint();
        }
    });
}

pub fn pick_save(tx: Sender<Msg>, ctx: egui::Context, doc: u64, current: Option<PathBuf>, name: String, bytes: Vec<u8>) {
    let file_name = current.as_ref().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or(name);
    let dialog = rfd::AsyncFileDialog::new().add_filter("JSON", &["json"]).set_file_name(file_name);
    #[cfg(not(target_family = "wasm"))]
    let dialog = dialog.set_directory(default_dir(current.as_ref()));
    spawn(async move {
        let msg = match dialog.save_file().await {
            Some(handle) => match handle.write(&bytes).await {
                Ok(()) => Msg::Saved { doc, label: handle.file_name(), path: path_of(&handle) },
                Err(e) => Msg::Failed(e.to_string()),
            },
            None => Msg::SaveCancelled { doc },
        };
        let _ = tx.send(msg);
        ctx.request_repaint();
    });
}

/// Save straight to a known path (native "Save" after the first "Save as").
#[cfg(not(target_family = "wasm"))]
pub fn write_now(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

/// A file name from a project name: letters, digits, dashes.
pub fn file_name_for(name: &str) -> String {
    let mut s: String = name.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    let s = s.trim_matches('-');
    format!("{}.json", if s.is_empty() { "bikecraft-project" } else { s })
}

#[cfg(test)]
mod tests {
    #[test]
    fn file_names() {
        assert_eq!(super::file_name_for("Albarda 3 M - reference"), "albarda-3-m-reference.json");
        assert_eq!(super::file_name_for("  "), "bikecraft-project.json");
    }
}
