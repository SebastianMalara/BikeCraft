//! Native file transport shared by project dialogs.
use crate::area::Cx;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Proof runs keep native pickers inside their isolated data folder, rather than
/// inheriting another application's last-used macOS Open panel directory.
pub fn dialog(cx: &Cx) -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new();
    if std::env::var_os("BIKECRAFT_DESKTOP_SMOKE_DIR").is_some() {
        if let Ok(paths) = &cx.host.paths {
            return dialog.set_directory(&paths.data_dir);
        }
    }
    dialog
}

pub fn open_json(cx: &Cx) -> Option<PathBuf> {
    dialog(cx).add_filter(cx.t("desktop.fileFilter"), &["json"]).pick_file()
}

pub fn read_limited(path: &Path, limit: u64) -> Result<Vec<u8>, &'static str> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|_| "project.badJson")?;
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).map_err(|_| "project.badJson")?;
    if bytes.len() as u64 > limit {
        return Err("preferences.tooLarge");
    }
    Ok(bytes)
}

/// Browser File.text() consumes one leading UTF-8 BOM before JSON.parse().
pub fn parse_json(bytes: &[u8]) -> Result<Value, serde_json::Error> {
    serde_json::from_slice(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes))
}

pub fn write_json(path: &Path, value: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let temporary = path.with_extension(format!("{}.part", std::process::id()));
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    bytes.push(b'\n');
    std::fs::write(&temporary, bytes).map_err(|error| error.to_string())?;
    std::fs::rename(&temporary, path).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        error.to_string()
    })
}

pub fn save_json(cx: &Cx, value: &Value, filename: &str) -> Result<(), String> {
    if let Some(path) = dialog(cx).add_filter(cx.t("desktop.fileFilter"), &["json"]).set_file_name(filename).save_file()
    {
        write_json(&path, value)?;
    }
    Ok(())
}

/// Binary transport with the same atomic replacement guarantee as project JSON.
pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let temporary = path.with_extension(format!("{}-{stamp}.part", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let outcome = options
        .open(&temporary)
        .and_then(|mut file| file.write_all(bytes))
        .and_then(|()| std::fs::rename(&temporary, path));
    if outcome.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    outcome.map_err(|e| e.to_string())
}
