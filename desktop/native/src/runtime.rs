//! Locates the bundled host runtime staged by `desktop/scripts/build_runtime.py`.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths::AppPaths;

pub const RUNTIME_ENV: &str = "BIKECRAFT_DESKTOP_RUNTIME";
pub const MANIFEST_FILE: &str = "runtime.json";
const SCHEMA: u32 = 1;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Manifest {
    pub schema: u32,
    pub python: String,
    pub launcher: String,
    pub python_version: String,
    pub target: String,
    pub package_version: String,
    pub wheel_mode: String,
    pub step_ocp: bool,
    #[serde(default)]
    pub source_commit: Option<String>,
    #[serde(default)]
    pub source_dirty: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Runtime {
    pub root: PathBuf,
    pub python: PathBuf,
    pub launcher: PathBuf,
    pub manifest: Manifest,
}

/// A manifest path must stay inside the runtime folder.
fn inside(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let path = Path::new(relative);
    if relative.is_empty() || !path.components().all(|part| matches!(part, Component::Normal(_))) {
        return Err(format!("Invalid path in {MANIFEST_FILE}: {relative}"));
    }
    Ok(root.join(path))
}

impl Runtime {
    pub fn load(root: &Path) -> Result<Self, String> {
        let manifest_path = root.join(MANIFEST_FILE);
        let raw = std::fs::read_to_string(&manifest_path)
            .map_err(|error| format!("Cannot read {}: {error}", manifest_path.display()))?;
        let manifest: Manifest =
            serde_json::from_str(&raw).map_err(|error| format!("Invalid {}: {error}", manifest_path.display()))?;
        if manifest.schema != SCHEMA {
            return Err(format!("Unsupported runtime schema {}", manifest.schema));
        }
        let python = inside(root, &manifest.python)?;
        let launcher = inside(root, &manifest.launcher)?;
        for path in [&python, &launcher] {
            if !path.is_file() {
                return Err(format!("Runtime file is missing: {}", path.display()));
            }
        }
        Ok(Self { root: root.to_path_buf(), python, launcher, manifest })
    }

    /// Folders searched in order: an explicit override, the folders an
    /// installed application keeps its resources in, then (development builds
    /// only) the runtime staged in this checkout.
    pub fn candidates(executable: Option<&Path>, override_dir: Option<OsString>) -> Vec<PathBuf> {
        if let Some(value) = override_dir.filter(|value| !value.is_empty()) {
            // An explicit choice is never silently replaced by another runtime.
            return vec![PathBuf::from(value)];
        }
        let mut candidates = Vec::new();
        if let Some(folder) = executable.and_then(Path::parent) {
            // macOS bundle: Contents/MacOS/<executable> beside Contents/Resources.
            candidates.push(folder.join("../Resources/runtime"));
            // Portable folder on Linux and Windows: runtime beside the executable.
            candidates.push(folder.join("runtime"));
        }
        #[cfg(debug_assertions)]
        candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/desktop/runtime"));
        candidates
    }

    pub fn locate() -> Result<Self, String> {
        let executable = std::env::current_exe().ok();
        let candidates = Self::candidates(executable.as_deref(), std::env::var_os(RUNTIME_ENV));
        let mut errors = Vec::new();
        for candidate in &candidates {
            match Self::load(candidate) {
                Ok(runtime) => return Ok(runtime),
                Err(error) => errors.push(error),
            }
        }
        Err(format!(
            "The bundled BikeCraft runtime was not found. {} Build it with desktop/scripts/build_runtime.py or set {RUNTIME_ENV}.",
            errors.join(" ")
        ))
    }

    /// Arguments that run the launcher with an isolated interpreter that
    /// ignores the user's Python settings and never writes into the bundle.
    pub fn launcher_arguments(&self, command: &str, paths: &AppPaths) -> Vec<OsString> {
        let mut arguments: Vec<OsString> = ["-I", "-B", "-X", "utf8"].iter().map(OsString::from).collect();
        arguments.push(self.launcher.clone().into_os_string());
        arguments.push(command.into());
        arguments.push("--data-dir".into());
        arguments.push(paths.data_dir.clone().into_os_string());
        arguments.push("--config-dir".into());
        arguments.push(paths.config_dir.clone().into_os_string());
        arguments
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(name: &str, manifest: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("bikecraft-runtime-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("python/bin")).unwrap();
        std::fs::create_dir_all(root.join("host")).unwrap();
        std::fs::write(root.join("python/bin/python3.12"), "").unwrap();
        std::fs::write(root.join("host/launcher.py"), "").unwrap();
        std::fs::write(root.join(MANIFEST_FILE), manifest).unwrap();
        root
    }

    fn manifest(python: &str, schema: u32) -> String {
        serde_json::json!({
            "schema": schema, "python": python, "launcher": "host/launcher.py",
            "python_version": "3.12.12", "target": "aarch64-apple-darwin", "package_version": "0.1.0",
            "wheel_mode": "platform", "step_ocp": true, "native_core_sha256": "00",
            "source_commit": null, "source_dirty": null
        })
        .to_string()
    }

    #[test]
    fn loads_a_staged_runtime_and_builds_isolated_arguments() {
        let root = stage("ok", &manifest("python/bin/python3.12", 1));
        let runtime = Runtime::load(&root).unwrap();
        assert_eq!(runtime.python, root.join("python/bin/python3.12"));
        let paths =
            AppPaths { data_dir: root.join("data"), config_dir: root.join("config"), log_dir: root.join("logs") };
        let arguments = runtime.launcher_arguments("serve", &paths);
        assert_eq!(&arguments[..4], ["-I", "-B", "-X", "utf8"].map(OsString::from));
        assert_eq!(arguments[4], runtime.launcher.clone().into_os_string());
        assert_eq!(arguments[5], "serve");
        assert_eq!(arguments[7], root.join("data").into_os_string());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_escaping_paths_unknown_schema_and_missing_files() {
        let escaping = stage("escape", &manifest("../python", 1));
        assert!(Runtime::load(&escaping).unwrap_err().contains("Invalid path"));
        let absolute = stage("absolute", &manifest("/usr/bin/python3", 1));
        assert!(Runtime::load(&absolute).unwrap_err().contains("Invalid path"));
        let schema = stage("schema", &manifest("python/bin/python3.12", 2));
        assert!(Runtime::load(&schema).unwrap_err().contains("schema"));
        let missing = stage("missing", &manifest("python/bin/python3.13", 1));
        assert!(Runtime::load(&missing).unwrap_err().contains("missing"));
        for root in [escaping, absolute, schema, missing] {
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn an_explicit_override_is_the_only_candidate() {
        let executable = Path::new("/Applications/BikeCraft.app/Contents/MacOS/BikeCraft");
        let chosen = Runtime::candidates(Some(executable), Some(OsString::from("/chosen")));
        assert_eq!(chosen, vec![PathBuf::from("/chosen")]);
        let installed = Runtime::candidates(Some(executable), None);
        assert_eq!(installed[0], PathBuf::from("/Applications/BikeCraft.app/Contents/MacOS/../Resources/runtime"));
        assert_eq!(installed[1], PathBuf::from("/Applications/BikeCraft.app/Contents/MacOS/runtime"));
    }
}
