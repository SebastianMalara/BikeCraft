//! Native dialogs through `rfd`; in the browser the same calls open the
//! file chooser (Open) and download a file (Save). Results come back as
//! messages so the UI thread never blocks.

use std::future::Future;
use std::path::PathBuf;
use std::sync::mpsc::Sender;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(target_family = "wasm", allow(dead_code))]
pub enum Action {
    Open,
    Save,
    ToggleTheme,
    LangIt,
    LangEn,
    Quit,
}

pub enum Msg {
    Action(Action),
    Opened { label: String, path: Option<PathBuf>, bytes: Vec<u8> },
    Saved { label: String, path: Option<PathBuf> },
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

/// Default folder for Open/Save: `BIKECRAFT_PROTO_DIR`, else the home folder.
#[cfg(not(target_family = "wasm"))]
pub fn default_dir(current: Option<&PathBuf>) -> PathBuf {
    std::env::var_os("BIKECRAFT_PROTO_DIR")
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

pub fn pick_open(tx: Sender<Msg>, ctx: egui::Context, _current: Option<PathBuf>) {
    let dialog = rfd::AsyncFileDialog::new().add_filter("JSON", &["json"]);
    #[cfg(not(target_family = "wasm"))]
    let dialog = dialog.set_directory(default_dir(_current.as_ref()));
    spawn(async move {
        if let Some(handle) = dialog.pick_file().await {
            let bytes = handle.read().await;
            let _ = tx.send(Msg::Opened { label: handle.file_name(), path: path_of(&handle), bytes });
            ctx.request_repaint();
        }
    });
}

pub fn pick_save(tx: Sender<Msg>, ctx: egui::Context, _current: Option<PathBuf>, bytes: Vec<u8>) {
    let dialog = rfd::AsyncFileDialog::new().add_filter("JSON", &["json"]).set_file_name("frame.json");
    #[cfg(not(target_family = "wasm"))]
    let dialog = dialog.set_directory(default_dir(_current.as_ref()));
    spawn(async move {
        if let Some(handle) = dialog.save_file().await {
            let msg = match handle.write(&bytes).await {
                Ok(()) => Msg::Saved { label: handle.file_name(), path: path_of(&handle) },
                Err(e) => Msg::Failed(e.to_string()),
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        }
    });
}
