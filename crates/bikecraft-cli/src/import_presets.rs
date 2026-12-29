use std::{
    env,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use bikecraft_host::csv_import::{preset_id, preset_json, validate_preset};
use cap_std::{ambient_authority, fs::Dir};
use serde_json::{json, Value};

use crate::{
    engine::ToolResult,
    registry::INVALID_ARGUMENTS,
    write_paths::{sync_dir, temporary_file, WritePaths},
};

const STORE_FAILURE: &str = "Unable to access the local CSV preset store.";
const MAX_PRESET_BYTES: u64 = crate::mcp::MAX_FRAME_BYTES as u64 + 1024;
const INVALID_FILE: &str = "Unable to read or validate the saved preset.";

fn configured_path(key: &str) -> Option<PathBuf> {
    env::var_os(key)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

fn expand_home(path: PathBuf) -> PathBuf {
    path.strip_prefix("~")
        .ok()
        .and_then(|suffix| env::home_dir().map(|home| home.join(suffix)))
        .unwrap_or(path)
}

pub fn root() -> Result<PathBuf, &'static str> {
    if let Some(path) = configured_path("BIKECRAFT_PRESET_DIR") {
        return Ok(expand_home(path));
    }
    if let Some(path) = configured_path("BIKECRAFT_OUTPUT_DIR") {
        return Ok(expand_home(path).join("presets"));
    }
    let data = configured_path("BIKECRAFT_DATA_DIR")
        .or_else(|| configured_path("XDG_DATA_HOME").map(|path| path.join("BikeCraft")))
        .or_else(|| {
            let home = env::home_dir()?;
            let base = if cfg!(target_os = "macos") {
                home.join("Library/Application Support")
            } else if cfg!(windows) {
                configured_path("APPDATA").unwrap_or_else(|| home.join("AppData/Roaming"))
            } else {
                home.join(".local/share")
            };
            Some(base.join("BikeCraft"))
        })
        .ok_or(STORE_FAILURE)?;
    Ok(data.join("presets"))
}

fn open(root: &Path) -> Result<Option<Dir>, &'static str> {
    match Dir::open_ambient_dir(root, ambient_authority()) {
        Ok(dir) => Ok(Some(dir)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(STORE_FAILURE),
    }
}

fn filename(id: &str) -> Result<String, &'static str> {
    if id.len() != 64
        || !id
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err("Preset ID must be a SHA-256 hex string");
    }
    Ok(format!("{id}.json"))
}

fn load_file(dir: &Dir, name: &str, id: &str) -> ToolResult {
    match dir.symlink_metadata(name) {
        Ok(meta) if meta.is_file() && meta.len() <= MAX_PRESET_BYTES => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err("Preset not found"),
        _ => return Err(INVALID_ARGUMENTS),
    }
    let file = dir.open(name).map_err(|_| INVALID_ARGUMENTS)?;
    // A stored file originates in a size-bounded MCP request.
    let payload: Value =
        serde_json::from_reader(file.take(MAX_PRESET_BYTES + 1)).map_err(|_| INVALID_ARGUMENTS)?;
    let preset = validate_preset(&payload).map_err(|_| INVALID_ARGUMENTS)?;
    if preset_id(&preset) != id {
        return Err(INVALID_ARGUMENTS);
    }
    Ok(preset)
}

pub fn load(root: &Path, id: &str) -> ToolResult {
    let name = filename(id)?;
    let dir = open(root)?.ok_or("Preset not found")?;
    load_file(&dir, &name, id)
}

pub fn list(root: &Path) -> ToolResult {
    let mut presets = Vec::new();
    let mut errors = Vec::new();
    if let Some(dir) = open(root)? {
        let mut filenames = Vec::new();
        for entry in dir.entries().map_err(|_| STORE_FAILURE)? {
            let entry = entry.map_err(|_| STORE_FAILURE)?;
            let name = entry.file_name();
            if Path::new(&name)
                .extension()
                .is_some_and(|ext| ext == "json")
            {
                filenames.push(name);
            }
        }
        filenames.sort_unstable();
        for name in filenames {
            let row = name.to_str().and_then(|name| {
                let id = name.strip_suffix(".json")?;
                filename(id).ok()?;
                let preset = load_file(&dir, name, id).ok()?;
                Some(json!({"id": id, "name": preset["name"], "preset": preset}))
            });
            match row {
                Some(row) => presets.push(row),
                None => errors.push(json!({"file": name.to_string_lossy(), "error": INVALID_FILE})),
            }
        }
    }
    Ok(json!({"presets": presets, "errors": errors}))
}

pub fn save(paths: &WritePaths, root: &Path, preset: &Value) -> ToolResult {
    let preset = validate_preset(preset).map_err(|_| INVALID_ARGUMENTS)?;
    let (dir, root) = paths.create_dir(root)?;
    let id = preset_id(&preset);
    let name = filename(&id).expect("SHA-256 ID");
    let (mut file, temporary) = temporary_file(&dir, ".preset-").map_err(|_| STORE_FAILURE)?;
    let result = (|| -> io::Result<()> {
        writeln!(file, "{}", preset_json(&preset))?;
        file.sync_all()?;
        dir.hard_link(&temporary, &dir, &name)
    })();
    drop(file);
    let cleanup = dir.remove_file(&temporary);
    let created = match result {
        Ok(()) => {
            sync_dir(&dir).map_err(|_| STORE_FAILURE)?;
            true
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            load_file(&dir, &name, &id)?;
            false
        }
        Err(_) => return Err(STORE_FAILURE),
    };
    cleanup.map_err(|_| STORE_FAILURE)?;
    Ok(
        json!({"id": id, "name": preset["name"], "created": created, "path": root.join(name).to_string_lossy()}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, sync::Barrier, thread};

    fn recipe() -> Value {
        serde_json::from_str(include_str!(
            "../../../examples/import-presets/geometry-table-v1.json"
        ))
        .unwrap()
    }

    #[test]
    fn only_a_leading_tilde_component_expands_to_the_home_folder() {
        let home = env::home_dir().expect("test user has a home directory");
        assert_eq!(
            expand_home(PathBuf::from("~/bikecraft/presets")),
            home.join("bikecraft/presets")
        );
        assert_eq!(expand_home(PathBuf::from("~")), home);
        assert_eq!(
            expand_home(PathBuf::from("recipes/~")),
            PathBuf::from("recipes/~")
        );
    }

    #[test]
    fn concurrent_saves_publish_one_complete_preset_and_no_staging_files() {
        let temp = tempfile::tempdir().unwrap();
        let paths = WritePaths::new(vec![temp.path().into()]).unwrap();
        let root = temp.path().join("presets");
        let preset = recipe();
        let barrier = Barrier::new(4);
        let replies = thread::scope(|scope| {
            let jobs: Vec<_> = (0..4)
                .map(|_| {
                    scope.spawn(|| {
                        barrier.wait();
                        save(&paths, &root, &preset).unwrap()
                    })
                })
                .collect();
            jobs.into_iter()
                .map(|job| job.join().unwrap())
                .collect::<Vec<_>>()
        });
        let id = replies[0]["id"].as_str().unwrap();
        assert_eq!(
            replies
                .iter()
                .filter(|reply| reply["created"] == true)
                .count(),
            1
        );
        assert!(replies.iter().all(|reply| reply["id"] == id));
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        assert_eq!(load(&root, id).unwrap(), validate_preset(&preset).unwrap());
    }

    #[test]
    fn corrupt_name_or_content_is_reported_and_never_overwritten() {
        let temp = tempfile::tempdir().unwrap();
        let paths = WritePaths::new(vec![temp.path().into()]).unwrap();
        let preset = recipe();
        let id = preset_id(&validate_preset(&preset).unwrap());
        let target = temp.path().join(filename(&id).unwrap());
        let mut wrong = preset.clone();
        wrong["name"] = json!("Mismatched recipe");
        let wrong = serde_json::to_string(&wrong).unwrap();
        fs::write(&target, &wrong).unwrap();
        fs::write(temp.path().join("not-an-id.json"), "[]").unwrap();
        assert_eq!(save(&paths, temp.path(), &preset), Err(INVALID_ARGUMENTS));
        assert_eq!(fs::read_to_string(target).unwrap(), wrong);
        let listing = list(temp.path()).unwrap();
        assert_eq!(listing["presets"], json!([]));
        assert_eq!(listing["errors"].as_array().unwrap().len(), 2);
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2);
    }

    #[test]
    fn writes_require_a_matching_root_and_refuse_parent_traversal() {
        let temp = tempfile::tempdir().unwrap();
        let allowed = temp.path().join("allowed");
        let another = temp.path().join("second");
        fs::create_dir(&allowed).unwrap();
        fs::create_dir(&another).unwrap();
        let paths = WritePaths::new(vec![allowed.clone(), another.clone()]).unwrap();
        let preset = recipe();
        use crate::write_paths::{OUTSIDE_PATH, PARENT_PATH, WRITE_REFUSAL};
        for (paths, target, reason) in [
            (&WritePaths::default(), allowed.join("new"), WRITE_REFUSAL),
            (&paths, temp.path().join("allowed-sibling"), OUTSIDE_PATH),
            (&paths, allowed.join("../escaped"), PARENT_PATH),
            (&paths, allowed.join("../allowed"), PARENT_PATH),
        ] {
            assert_eq!(save(paths, &target, &preset), Err(reason));
            assert_eq!(
                list(&allowed).unwrap(),
                json!({"presets": [], "errors": []})
            );
        }
        assert!(!temp.path().join("escaped").exists());
        assert_eq!(
            save(&paths, &another.join("valid"), &preset).unwrap()["created"],
            true
        );
    }

    #[cfg(unix)]
    #[test]
    fn refuses_directory_escape_and_never_follows_a_preset_symlink() {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir().unwrap();
        let allowed = temp.path().join("allowed");
        let outside = temp.path().join("outside");
        fs::create_dir(&allowed).unwrap();
        fs::create_dir(&outside).unwrap();
        let paths = WritePaths::new(vec![allowed.clone()]).unwrap();
        let preset = recipe();
        symlink(&outside, allowed.join("link")).unwrap();
        assert_eq!(
            save(&paths, &allowed.join("link/subdir"), &preset),
            Err(crate::write_paths::UNREACHABLE_PATH)
        );
        assert!(!outside.join("subdir").exists());
        let preset = validate_preset(&preset).unwrap();
        let id = preset_id(&preset);
        let outside_file = outside.join("outside.json");
        fs::write(&outside_file, preset_json(&preset)).unwrap();
        symlink(&outside_file, allowed.join(filename(&id).unwrap())).unwrap();
        assert_eq!(load(&allowed, &id), Err(INVALID_ARGUMENTS));
        assert_eq!(save(&paths, &allowed, &preset), Err(INVALID_ARGUMENTS));
        assert_eq!(
            list(&allowed).unwrap()["errors"].as_array().unwrap().len(),
            1
        );
        assert_eq!(
            fs::read_to_string(outside_file).unwrap(),
            preset_json(&preset)
        );
    }
}
