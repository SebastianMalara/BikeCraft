//! Native file transport shared by project dialogs.
use crate::area::Cx;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub fn open_json(cx: &Cx) -> Option<PathBuf> {
    rfd::FileDialog::new().add_filter(cx.t("desktop.fileFilter"), &["json"]).pick_file()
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
    if let Some(path) =
        rfd::FileDialog::new().add_filter(cx.t("desktop.fileFilter"), &["json"]).set_file_name(filename).save_file()
    {
        write_json(&path, value)?;
    }
    Ok(())
}
