use std::{
    io,
    path::{self, Component, Path, PathBuf},
};

use cap_std::{ambient_authority, fs::Dir};

pub const WRITE_REFUSAL: &str =
    "File writes require an allowed directory. Start MCP with --allow-path DIR.";
pub const OUTSIDE_PATH: &str = "The write folder is outside the allowed directories.";
pub const MISSING_PATH: &str =
    "An --allow-path directory was missing at startup. Create it and restart MCP.";

pub const PARENT_PATH: &str = "File write paths cannot contain '..'.";
pub const UNREACHABLE_PATH: &str =
    "The write folder cannot be reached inside an allowed directory.";

#[derive(Default)]
pub struct WritePaths(Vec<AllowedDir>);

struct AllowedDir {
    alias: PathBuf,
    opened: Result<(PathBuf, Dir), &'static str>,
}

fn absolute(path: &Path) -> Result<PathBuf, &'static str> {
    if path.components().any(|part| part == Component::ParentDir) {
        return Err(PARENT_PATH);
    }
    path::absolute(path).map_err(|_| "The file write path could not be resolved.")
}

fn open(path: &Path) -> Result<(PathBuf, Dir), &'static str> {
    let open_error = |error: io::Error| match error.kind() {
        io::ErrorKind::NotFound => MISSING_PATH,
        io::ErrorKind::NotADirectory => "--allow-path must name a directory.",
        _ => "An --allow-path directory could not be opened.",
    };
    let path = path.canonicalize().map_err(open_error)?;
    let dir = Dir::open_ambient_dir(&path, ambient_authority()).map_err(open_error)?;
    Ok((path, dir))
}

impl WritePaths {
    pub fn new(paths: Vec<PathBuf>) -> Result<Self, &'static str> {
        let mut roots = Vec::new();
        for path in paths {
            let alias = absolute(&path)?;
            let opened = open(&alias);
            roots.push(AllowedDir { alias, opened });
        }
        // Prefer an opened root, then an explicitly allowed subdirectory.
        roots.sort_by_key(|root| {
            (
                root.opened.is_err(),
                std::cmp::Reverse(root.alias.components().count()),
            )
        });
        Ok(Self(roots))
    }

    pub fn create_dir(&self, path: &Path) -> Result<(Dir, PathBuf), &'static str> {
        self.dir(path, true)
    }

    /// An allowed folder that already exists; nothing is created.
    #[cfg(feature = "step")]
    pub fn existing_dir(&self, path: &Path) -> Result<(Dir, PathBuf), &'static str> {
        self.dir(path, false)
    }

    /// Refuse a path outside the allowed directories without touching it.
    #[cfg(feature = "step")]
    pub fn check(&self, path: &Path) -> Result<(), &'static str> {
        self.locate(path).map(drop)
    }

    /// The opened allowed root and the path relative to it.
    fn locate(&self, path: &Path) -> Result<(&PathBuf, &Dir, PathBuf), &'static str> {
        if self.0.is_empty() {
            return Err(WRITE_REFUSAL);
        }
        let path = absolute(path)?;
        let (root, relative) = self
            .0
            .iter()
            .find_map(|root| {
                let relative = path.strip_prefix(&root.alias).ok().or_else(|| {
                    let (canonical, _) = root.opened.as_ref().ok()?;
                    path.strip_prefix(canonical).ok()
                })?;
                Some((root, relative.to_owned()))
            })
            .ok_or(OUTSIDE_PATH)?;
        let (base, directory) = root.opened.as_ref().map_err(|error| *error)?;
        Ok((base, directory, relative))
    }

    fn dir(&self, path: &Path, create: bool) -> Result<(Dir, PathBuf), &'static str> {
        let (base, directory, relative) = self.locate(path)?;
        if relative.as_os_str().is_empty() {
            return Ok((
                directory
                    .try_clone()
                    .map_err(|_| "The allowed write directory is unavailable.")?,
                base.clone(),
            ));
        }
        // Descendants are resolved relative to the already opened root.
        if create {
            directory
                .create_dir_all(&relative)
                .map_err(|_| UNREACHABLE_PATH)?;
        }
        let dir = directory
            .open_dir(&relative)
            .map_err(|_| UNREACHABLE_PATH)?;
        let display = directory
            .canonicalize(&relative)
            .map_err(|_| UNREACHABLE_PATH)?;
        Ok((dir, base.join(display)))
    }
}

pub use bikecraft_host::store::{sync_dir, temporary_file};
