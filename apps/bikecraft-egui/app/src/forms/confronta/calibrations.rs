//! Named photo calibration recipes. Every entry is a Studio template JSON object.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub(super) type Library = BTreeMap<String, Value>;

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Point {
    Datum { pixel: [f64; 2], datum: Datum },
    Manual { pixel: [f64; 2], xz_mm: [f64; 2] },
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Datum {
    Bb,
    RearAxle,
    FrontAxle,
    HeadTop,
}

impl Datum {
    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Bb => "bb",
            Self::RearAxle => "rear_axle",
            Self::FrontAxle => "front_axle",
            Self::HeadTop => "head_top",
        }
    }

    pub(super) fn from_id(id: &str) -> Option<Self> {
        [Self::Bb, Self::RearAxle, Self::FrontAxle, Self::HeadTop].into_iter().find(|datum| datum.id() == id)
    }
}

impl Point {
    pub(super) fn parts(&self) -> super::CalibrationPoint<'static> {
        match *self {
            Self::Datum { pixel, datum } => (pixel, datum.id(), None),
            Self::Manual { pixel, xz_mm } => (pixel, "manual", Some(xz_mm)),
        }
    }
}

#[derive(Deserialize, Serialize)]
pub(super) struct Data {
    pub sha256: String,
    pub image_size_px: [u32; 2],
    pub points: [Point; 2],
    pub opacity: u8,
}

#[derive(Deserialize, Serialize)]
pub(super) struct Template {
    pub template_version: u32,
    pub kind: String,
    pub data: Data,
}

impl Template {
    pub(super) fn read(value: &Value) -> Option<Data> {
        // drawing-comparison.js: readPhotoTemplate.
        let Self { template_version, kind, data } = serde_json::from_value(value.clone()).ok()?;
        (template_version == 1
            && kind == "photo_calibration"
            && data.opacity <= 100
            && data.image_size_px.iter().all(|&size| size > 0)
            && data.sha256.len() == 64
            && data.sha256.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)))
        .then_some(data)
    }
}

fn decode(text: Option<String>) -> Result<Library, String> {
    text.map_or_else(|| Ok(Library::new()), |s| serde_json::from_str(&s).map_err(|e| e.to_string()))
}

#[cfg(not(target_family = "wasm"))]
mod storage {
    use super::*;
    use std::{
        fs,
        io::Write,
        path::{Path, PathBuf},
    };

    fn path() -> Result<PathBuf, String> {
        eframe::storage_dir("BikeCraft").map(|dir| dir.join("photo-calibrations.json")).ok_or_else(|| "BikeCraft".into())
    }

    pub(super) fn load_at(path: &Path) -> Result<Library, String> {
        match fs::read_to_string(path) {
            Ok(text) => decode(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Library::new()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub(crate) fn load() -> Result<Library, String> {
        load_at(&path()?)
    }

    pub(super) fn update_at(path: &Path, edit: impl FnOnce(&mut Library)) -> Result<Library, String> {
        let dir = path.parent().expect("library directory");
        let io = |error: std::io::Error| error.to_string();
        fs::create_dir_all(dir).map_err(io)?;
        let guard =
            fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(path.with_extension("lock")).map_err(io)?;
        guard.lock().map_err(io)?;
        let mut library = load_at(path)?;
        edit(&mut library);
        let text = serde_json::to_string(&library).map_err(|e| e.to_string())?;
        let staged = path.with_extension("tmp");
        let result = (|| {
            let mut file = fs::File::create(&staged)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            fs::rename(&staged, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(staged);
        }
        result.map_err(io)?;
        Ok(library)
    }

    pub(crate) fn update(edit: impl FnOnce(&mut Library)) -> Result<Library, String> {
        update_at(&path()?, edit)
    }
}

#[cfg(target_family = "wasm")]
mod storage {
    use super::*;

    const KEY: &str = "bikecraft:photo-calibrations:v1";

    fn storage() -> Result<web_sys::Storage, String> {
        web_sys::window().ok_or("window")?.local_storage().map_err(|e| format!("{e:?}"))?.ok_or_else(|| "localStorage".into())
    }

    pub(crate) fn load() -> Result<Library, String> {
        decode(storage()?.get_item(KEY).map_err(|e| format!("{e:?}"))?)
    }

    pub(crate) fn update(edit: impl FnOnce(&mut Library)) -> Result<Library, String> {
        let mut library = load()?;
        edit(&mut library);
        let text = serde_json::to_string(&library).map_err(|e| e.to_string())?;
        storage()?.set_item(KEY, &text).map_err(|e| format!("{e:?}"))?;
        Ok(library)
    }
}

pub(super) use storage::{load, update};

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn native_library_lists_saved_templates_on_reopen_and_deletes_only_the_selected_one() {
        let dir = std::env::temp_dir().join(format!("bikecraft-egui-calibrations-test-{}", std::process::id()));
        let path = dir.join("photo-calibrations.json");
        assert!(storage::load_at(&path).unwrap().is_empty());
        let template = json!({
            "template_version": 1, "kind": "photo_calibration", "data": {
                "sha256": "a".repeat(64), "image_size_px": [800, 600], "opacity": 33,
                "points": [{"pixel": [200, 300], "datum": "rear_axle"}, {"pixel": [600, 300], "datum": "front_axle"}]
            }
        });
        storage::update_at(&path, |lib| {
            assert!(Template::read(&template).is_some());
            lib.insert("Axles".into(), template.clone());
            lib.insert("Frame".into(), template.clone());
        })
        .unwrap();
        let reloaded = storage::load_at(&path).unwrap();
        assert_eq!(reloaded.keys().map(String::as_str).collect::<Vec<_>>(), ["Axles", "Frame"]);
        assert_eq!(reloaded["Axles"], template);
        storage::update_at(&path, |lib| {
            lib.remove("Axles");
        })
        .unwrap();
        assert_eq!(storage::load_at(&path).unwrap(), Library::from([("Frame".into(), template)]));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
