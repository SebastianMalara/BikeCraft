//! Per-user storage locations of the desktop application.
//!
//! The same folders are used by the window, by the `cli` mode and by the
//! `mcp` mode, so a project archived from one is visible to the others.
//! They follow each platform's convention for application folders.

use std::ffi::OsString;
use std::path::PathBuf;

/// Names the per-user folders and the macOS bundle.
pub const IDENTIFIER: &str = "io.github.sebastianmalara.bikecraft";
pub const DATA_DIR_ENV: &str = "BIKECRAFT_DESKTOP_DATA_DIR";
pub const CONFIG_DIR_ENV: &str = "BIKECRAFT_DESKTOP_CONFIG_DIR";
pub const LOG_DIR_ENV: &str = "BIKECRAFT_DESKTOP_LOG_DIR";

#[derive(Debug, Clone, PartialEq)]
pub struct AppPaths {
    /// Host output, job store, project archive and the remembered port.
    pub data_dir: PathBuf,
    /// Holds the optional, user-edited `settings.json`.
    pub config_dir: PathBuf,
    /// Holds `host.log`.
    pub log_dir: PathBuf,
}

/// Platform roots, separated from the process environment for testing.
pub struct Roots {
    pub data: Option<PathBuf>,
    pub config: Option<PathBuf>,
    pub log: Option<PathBuf>,
}

impl Roots {
    pub fn system() -> Self {
        #[cfg(target_os = "macos")]
        let log = dirs::home_dir().map(|home| home.join("Library/Logs"));
        #[cfg(not(target_os = "macos"))]
        let log = dirs::data_local_dir();
        Self { data: dirs::data_dir(), config: dirs::config_dir(), log }
    }
}

impl AppPaths {
    pub fn resolve() -> Result<Self, String> {
        Self::from_sources(IDENTIFIER, Roots::system(), |name| std::env::var_os(name))
    }

    pub fn from_sources(
        identifier: &str,
        roots: Roots,
        variable: impl Fn(&str) -> Option<OsString>,
    ) -> Result<Self, String> {
        let choose = |name: &str, root: Option<PathBuf>, suffix: &[&str]| -> Result<PathBuf, String> {
            if let Some(value) = variable(name).filter(|value| !value.is_empty()) {
                let path = PathBuf::from(value);
                return if path.is_absolute() { Ok(path) } else { Err(format!("{name} must be an absolute path")) };
            }
            let mut path = root.ok_or_else(|| format!("No per-user folder is available; set {name}"))?;
            path.push(identifier);
            path.extend(suffix);
            Ok(path)
        };
        let log_suffix: &[&str] = if cfg!(target_os = "macos") { &[] } else { &["logs"] };
        Ok(Self {
            data_dir: choose(DATA_DIR_ENV, roots.data, &[])?,
            config_dir: choose(CONFIG_DIR_ENV, roots.config, &[])?,
            log_dir: choose(LOG_DIR_ENV, roots.log, log_suffix)?,
        })
    }

    pub fn host_log(&self) -> PathBuf {
        self.log_dir.join("host.log")
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config_dir.join("settings.json")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roots() -> Roots {
        let base = std::env::temp_dir();
        Roots { data: Some(base.join("data")), config: Some(base.join("config")), log: Some(base.join("log")) }
    }

    #[test]
    fn defaults_are_scoped_by_identifier() {
        let paths = AppPaths::from_sources("org.example.app", roots(), |_| None).unwrap();
        let base = std::env::temp_dir();
        assert_eq!(paths.data_dir, base.join("data").join("org.example.app"));
        assert_eq!(paths.config_dir, base.join("config").join("org.example.app"));
        assert!(paths.log_dir.starts_with(base.join("log").join("org.example.app")));
        assert_eq!(paths.host_log().file_name().unwrap(), "host.log");
        assert_eq!(paths.settings_file(), paths.config_dir.join("settings.json"));
    }

    #[test]
    fn environment_overrides_each_folder() {
        let chosen = std::env::temp_dir().join("chosen");
        let paths = AppPaths::from_sources("org.example.app", roots(), |name| {
            (name == DATA_DIR_ENV).then(|| chosen.clone().into_os_string())
        })
        .unwrap();
        assert_eq!(paths.data_dir, chosen);
        assert!(paths.config_dir.ends_with("org.example.app"));
    }

    #[test]
    fn relative_override_and_missing_root_are_errors() {
        let relative = AppPaths::from_sources("a.b", roots(), |name| {
            (name == LOG_DIR_ENV).then(|| OsString::from("relative/logs"))
        });
        assert!(relative.unwrap_err().contains(LOG_DIR_ENV));
        let missing = AppPaths::from_sources("a.b", Roots { data: None, config: None, log: None }, |_| None);
        assert!(missing.unwrap_err().contains(DATA_DIR_ENV));
    }
}
