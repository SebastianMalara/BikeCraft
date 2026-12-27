//! Native dialogs through `rfd` (from the Phase 0 prototype); in the browser Open
//! shows the file chooser and Save downloads the file, as the web Studio does
//! ([`web`]). Results come back as messages so the UI thread never blocks.

#[cfg(not(target_family = "wasm"))]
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
    ImportBcad,
    /// A CSV geometry table read with a mapping preset (docs/IMPORT_PRESETS.md).
    ImportCsv,
    /// A JSON mapping preset for the CSV import under review.
    ImportCsvPreset,
    /// The project revision archive window.
    Archive,
    /// The encrypted sharing window (create or open a `.bikecraft-share` copy).
    Share,
    /// The reusable project templates window.
    Templates,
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
    /// Pick a JSON file for the open panel; when one is chosen the panel's action
    /// `key` runs again with the file ([`crate::app::BikeCraftApp::pick_panel_file`]).
    PickPanelFile(&'static str, u64),
    /// Pick a rider profile (`.bcrider`) for the bike wizard or Rider → Profile.
    OpenRider(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Project,
    Bikegeocalc,
    Bcad,
    Csv,
    CsvPreset,
    /// An encrypted `.bikecraft-share` copy for the sharing window.
    Share,
    /// A template file to apply to the open project.
    Template,
    /// A template file to start a new project from.
    TemplateStart,
    /// A JSON file for the open panel's action `key` (a study to load).
    Panel(&'static str, u64),
    /// A rider profile (`.bcrider`, or a project with a rider).
    Rider(u64),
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
    /// Document `doc` (its tab id) was written; `revision` is the one written.
    Saved {
        doc: u64,
        request: u64,
        label: String,
        path: Option<PathBuf>,
        revision: String,
        pending: bool,
        #[cfg(target_family = "wasm")]
        bytes: Vec<u8>,
    },
    /// The save dialog for `doc` was dismissed.
    SaveCancelled {
        doc: u64,
        request: u64,
    },
    SaveFailed {
        doc: u64,
        request: u64,
        error: String,
    },
    Failed(String),
}

/// macOS opens dialogs only from the main thread, which runs the app's frames.
/// Off it (the headless tests) rfd panics in a helper thread, so the pickers act
/// as cancelled instead.
#[cfg(not(target_family = "wasm"))]
fn no_dialogs() -> bool {
    cfg!(target_os = "macos") && std::thread::current().name() != Some("main")
}

#[cfg(not(target_family = "wasm"))]
fn spawn(fut: impl Future<Output = ()> + Send + 'static) {
    std::thread::spawn(move || pollster::block_on(fut));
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

/// File extensions a picker offers for `purpose`.
fn filter(purpose: Purpose) -> (&'static str, &'static [&'static str]) {
    match purpose {
        Purpose::Project => ("BikeCraft JSON", &["json"]),
        Purpose::Bikegeocalc => ("JSON", &["json", "txt"]),
        Purpose::Bcad => (".bcad file", &["bcad", "xml"]),
        Purpose::Csv => ("CSV", &["csv", "tsv", "txt"]),
        Purpose::CsvPreset => ("JSON", &["json"]),
        Purpose::Share => ("BikeCraft share", &["bikecraft-share"]),
        Purpose::Template | Purpose::TemplateStart => ("BikeCraft template", &["json"]),
        Purpose::Panel("inventory.import", _) => ("CSV", &["csv"]),
        Purpose::Panel("confronta.photo", _) => ("JPEG or PNG", &["jpg", "jpeg", "png"]),
        Purpose::Panel(..) => ("JSON", &["json"]),
        Purpose::Rider(_) => ("BikeCraft rider", &["bcrider", "json"]),
    }
}

/// Open a file: the native dialog, or in the browser the file chooser straight away
/// (as Studio's Open does). The bytes come back as [`Msg::Opened`].
#[cfg(not(target_family = "wasm"))]
pub fn pick_open(tx: Sender<Msg>, ctx: egui::Context, purpose: Purpose, current: Option<PathBuf>) {
    if no_dialogs() {
        return;
    }
    let (name, ext) = filter(purpose);
    let dialog = rfd::AsyncFileDialog::new().add_filter(name, ext).set_directory(default_dir(current.as_ref()));
    spawn(async move {
        if let Some(handle) = dialog.pick_file().await {
            let bytes = handle.read().await;
            let _ = tx.send(Msg::Opened { purpose, label: handle.file_name(), path: Some(handle.path().to_path_buf()), bytes });
            ctx.request_repaint();
        }
    });
}

/// Save: the native dialog, or in the browser a download named `name` (Studio's
/// Save); a browser cannot tell whether the file reached the disk, so the save
/// counts as done once the download starts. The result comes back as [`Msg::Saved`].
#[cfg(not(target_family = "wasm"))]
pub fn pick_save(
    tx: Sender<Msg>,
    ctx: egui::Context,
    (doc, request, pending): (u64, u64, bool),
    current: Option<PathBuf>,
    name: String,
    bytes: Vec<u8>,
    revision: String,
) {
    if no_dialogs() {
        let _ = tx.send(Msg::SaveCancelled { doc, request });
        ctx.request_repaint();
        return;
    }
    let file_name = current.as_ref().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or(name);
    let dialog = rfd::AsyncFileDialog::new()
        .add_filter("BikeCraft JSON", &["json"])
        .set_file_name(file_name)
        .set_directory(default_dir(current.as_ref()));
    spawn(async move {
        let msg = match dialog.save_file().await {
            Some(handle) => match handle.write(&bytes).await {
                Ok(()) => {
                    Msg::Saved { doc, request, label: handle.file_name(), path: Some(handle.path().to_path_buf()), revision, pending }
                }
                Err(e) => Msg::SaveFailed { doc, request, error: e.to_string() },
            },
            None => Msg::SaveCancelled { doc, request },
        };
        let _ = tx.send(msg);
        ctx.request_repaint();
    });
}

#[cfg(target_family = "wasm")]
pub fn pick_open(tx: Sender<Msg>, ctx: egui::Context, purpose: Purpose, _current: Option<PathBuf>) {
    if let Err(e) = web::pick_open(tx.clone(), ctx.clone(), purpose) {
        let _ = tx.send(Msg::Failed(e));
        ctx.request_repaint();
    }
}

#[cfg(target_family = "wasm")]
pub fn pick_save(
    tx: Sender<Msg>,
    ctx: egui::Context,
    (doc, request, pending): (u64, u64, bool),
    _current: Option<PathBuf>,
    name: String,
    bytes: Vec<u8>,
    revision: String,
) {
    let msg = match web::download(&bytes, &name) {
        Ok(()) => Msg::Saved { doc, request, label: name, path: None, revision, pending, bytes },
        Err(error) => Msg::SaveFailed { doc, request, error },
    };
    let _ = tx.send(msg);
    ctx.request_repaint();
}

#[cfg(target_family = "wasm")]
pub use web::set_lang;

/// Browser file access without a server: an `<input type=file>` for Open and an
/// `<a download>` for Save, as the web Studio does, plus the leave-page question
/// while projects have unsaved changes.
#[cfg(target_family = "wasm")]
pub mod web {
    use std::cell::Cell;
    use std::sync::mpsc::Sender;

    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};

    use super::{Msg, Purpose, filter};
    use crate::settings::{RECENT_LIMIT, Recent};

    #[derive(serde::Deserialize, serde::Serialize)]
    struct Snapshot {
        entry: Recent,
        json: String,
    }

    /// Keep a small, origin-local list of reopenable project snapshots separate
    /// from UI preferences, so storage limits cannot prevent saving settings.
    #[derive(Default)]
    pub(crate) struct Recents(Vec<Snapshot>);

    impl Recents {
        const KEY: &str = "bikecraft.recent-projects.v1";

        fn storage() -> Option<web_sys::Storage> {
            if crate::selfhost::named_account() {
                return None;
            }
            web_sys::window()?.local_storage().ok()?
        }

        pub(crate) fn load() -> Self {
            Self(
                Self::storage()
                    .and_then(|store| store.get_item(Self::KEY).ok().flatten())
                    .and_then(|json| serde_json::from_str(&json).ok())
                    .unwrap_or_default(),
            )
        }

        pub(crate) fn entries(&self) -> impl Iterator<Item = &Recent> {
            self.0.iter().map(|snapshot| &snapshot.entry)
        }

        pub(crate) fn open(&self, name: &str) -> Option<Vec<u8>> {
            self.0.iter().find(|snapshot| snapshot.entry.path == name).map(|snapshot| snapshot.json.as_bytes().to_vec())
        }

        /// Forget every snapshot (Settings → Privacy).
        pub(crate) fn clear(&mut self) {
            self.0.clear();
            if let Some(storage) = Self::storage() {
                let _ = storage.remove_item(Self::KEY);
            }
        }

        pub(crate) fn record(&mut self, entry: Recent, bytes: Vec<u8>) -> bool {
            let Ok(json) = String::from_utf8(bytes) else { return false };
            // Another tab may have cleared or changed the list since this one loaded it.
            if !crate::selfhost::named_account() {
                self.0 = Self::load().0;
            }
            self.0.retain(|snapshot| snapshot.entry.path != entry.path);
            self.0.insert(0, Snapshot { entry, json });
            self.0.truncate(RECENT_LIMIT);
            let Some(storage) = Self::storage() else { return crate::selfhost::named_account() };
            serde_json::to_string(&self.0).is_ok_and(|json| storage.set_item(Self::KEY, &json).is_ok())
        }
    }

    fn err(e: JsValue) -> String {
        e.as_string().unwrap_or_else(|| format!("{e:?}"))
    }

    pub fn pick_open(tx: Sender<Msg>, ctx: egui::Context, purpose: Purpose) -> Result<(), String> {
        let document = web_sys::window().and_then(|w| w.document()).ok_or("no document")?;
        let input: web_sys::HtmlInputElement = document.create_element("input").map_err(err)?.dyn_into().map_err(|_| "input")?;
        input.set_type("file");
        let (_, ext) = filter(purpose);
        input.set_accept(&ext.iter().map(|e| format!(".{e}")).collect::<Vec<_>>().join(","));
        let target = input.clone();
        let on_change = Closure::once(move || {
            let Some(file) = target.files().and_then(|f| f.get(0)) else { return };
            let label = file.name();
            wasm_bindgen_futures::spawn_local(async move {
                let msg = match wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await {
                    Ok(buffer) => Msg::Opened { purpose, label, path: None, bytes: js_sys::Uint8Array::new(&buffer).to_vec() },
                    Err(_) => Msg::Failed(LANG.get().t("core.fileUnreadable").to_owned()),
                };
                let _ = tx.send(msg);
                ctx.request_repaint();
            });
        });
        input.set_onchange(Some(on_change.as_ref().unchecked_ref()));
        on_change.forget();
        input.click();
        Ok(())
    }

    pub fn download(bytes: &[u8], name: &str) -> Result<(), String> {
        download_typed(bytes, name, "application/json")
    }

    thread_local! {
        static LANG: std::cell::Cell<crate::i18n::Lang> = Default::default();
    }

    /// The language a browser's refusal is told in.
    pub fn set_lang(lang: crate::i18n::Lang) {
        LANG.set(lang);
    }

    /// A download of `bytes` named `name` with the media type `mime`. When the
    /// browser refuses, its own words are not for the person.
    pub fn download_typed(bytes: &[u8], name: &str, mime: &str) -> Result<(), String> {
        start_download(bytes, name, mime).map_err(|_| LANG.get().t("core.exportFailed").to_owned())
    }

    fn start_download(bytes: &[u8], name: &str, mime: &str) -> Result<(), String> {
        let document = web_sys::window().and_then(|w| w.document()).ok_or("no document")?;
        let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
        let options = web_sys::BlobPropertyBag::new();
        options.set_type(mime);
        let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options).map_err(err)?;
        let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(err)?;
        let link: web_sys::HtmlAnchorElement = document.create_element("a").map_err(err)?.dyn_into().map_err(|_| "a")?;
        link.set_href(&url);
        link.set_download(name);
        link.click();
        // The browser may start reading a large blob after the click returns.
        let revoke = Closure::once(move || {
            let _ = web_sys::Url::revoke_object_url(&url);
        });
        if let Some(w) = web_sys::window() {
            let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(revoke.as_ref().unchecked_ref(), 10_000);
        }
        revoke.forget();
        Ok(())
    }

    thread_local! {
        static UNSAVED: Cell<bool> = const { Cell::new(false) };
        static HOOKED: Cell<bool> = const { Cell::new(false) };
    }

    /// Tell the page whether projects have unsaved changes; while they do, closing or
    /// reloading the tab asks first (the browser's own question).
    pub fn set_unsaved(unsaved: bool) {
        UNSAVED.with(|u| u.set(unsaved));
        if HOOKED.with(|h| h.replace(true)) {
            return;
        }
        let Some(window) = web_sys::window() else { return };
        let hook = Closure::<dyn FnMut(web_sys::BeforeUnloadEvent)>::new(|e: web_sys::BeforeUnloadEvent| {
            if UNSAVED.with(Cell::get) {
                e.prevent_default();
                e.set_return_value("");
            }
        });
        let _ = window.add_event_listener_with_callback("beforeunload", hook.as_ref().unchecked_ref());
        hook.forget();
    }

    /// Whether the page currently asks before leaving (for smokes).
    pub fn unsaved() -> bool {
        UNSAVED.with(Cell::get)
    }
}

/// Save straight to a known path (native "Save" after the first "Save as").
#[cfg(not(target_family = "wasm"))]
pub fn write_now(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

/// Export a file that is not the project (a study, a plan, a report): the native
/// save dialog, or in the browser a download named `name`. Cancelling is not an
/// error. Panels call it from their actions.
pub fn export_file(name: &str, bytes: &[u8]) -> Result<(), String> {
    save_file(name, bytes).map(drop)
}

/// [`export_file`] that tells whether the file was written: `Ok(false)` when the
/// user cancelled the native save dialog.
#[cfg(not(target_family = "wasm"))]
pub fn save_file(name: &str, bytes: &[u8]) -> Result<bool, String> {
    if no_dialogs() {
        return Ok(true);
    }
    match rfd::FileDialog::new().set_file_name(name).save_file() {
        Some(path) => write_now(&path, bytes).map(|()| true),
        None => Ok(false),
    }
}

#[cfg(target_family = "wasm")]
pub fn save_file(name: &str, bytes: &[u8]) -> Result<bool, String> {
    web::download(bytes, name).map(|()| true)
}

/// Export a binary file (an encrypted share): the native save dialog, or in the
/// browser a download of media type `mime`. `Ok(false)`: the user cancelled.
pub fn export_bytes(name: &str, bytes: &[u8], mime: &str) -> Result<bool, String> {
    #[cfg(target_family = "wasm")]
    return web::download_typed(bytes, name, mime).map(|()| true);
    #[cfg(not(target_family = "wasm"))]
    {
        let _ = mime;
        save_file(name, bytes)
    }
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

    #[test]
    fn bcad_import_names_the_file_format_only() {
        let (label, ext) = super::filter(super::Purpose::Bcad);
        assert_eq!((label, ext), (".bcad file", &["bcad", "xml"][..]));
        for lang in crate::i18n::Lang::ALL {
            let item = lang.t("import_bcad");
            assert!(item.contains(".bcad") && !item.contains("BCAD"), "{lang:?}: {item}");
            assert!(!item.to_lowercase().contains("bikecad"), "{lang:?}: {item}");
        }
    }
}
