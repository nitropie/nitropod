//! Shared fixture-root test support.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[allow(dead_code)]
pub const TOOL_ALIASES_FIXTURE: &str = "catalog/retroarch/aliases.json";

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
pub struct TempRootHooks {
    pub path: Option<PathBuf>,
    pub fail_copy_after: Option<usize>,
    pub fail_cleanup: bool,
}

pub struct TempRoot {
    path: PathBuf,
    fail_cleanup: bool,
}

impl TempRoot {
    pub fn from_fixture(label: &str) -> Self {
        Self::from_fixture_with_hooks(label, TempRootHooks::default())
    }

    pub fn from_fixture_with_hooks(label: &str, hooks: TempRootHooks) -> Self {
        let TempRootHooks {
            path,
            fail_copy_after,
            fail_cleanup,
        } = hooks;
        let path = match path {
            Some(path) => path,
            None => {
                let sequence = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
                std::env::temp_dir().join(format!(
                    "nitropod-test-{}-{}-{}",
                    sanitize_label(label),
                    std::process::id(),
                    sequence
                ))
            }
        };
        if let Err(error) = create_root_directory(&path) {
            if error.kind() == io::ErrorKind::AlreadyExists {
                panic!("temporary root already exists: {}", path.display());
            }
            panic!(
                "cannot create temporary root \"{}\": {}",
                path.display(),
                error
            );
        }
        let root = TempRoot { path, fail_cleanup };
        if let Err(error) = restrict_root_permissions(root.path()) {
            panic!(
                "cannot restrict temporary root permissions \"{}\": {}",
                root.path().display(),
                error
            );
        }
        if let Err(error) = copy_directory(&fixture_root(), root.path(), fail_copy_after) {
            panic!(
                "failed to populate temporary root \"{}\": {}",
                root.path().display(),
                error
            );
        }
        root
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let result = if self.fail_cleanup {
            Err(io::Error::other("injected cleanup failure"))
        } else {
            fs::remove_dir_all(&self.path)
        };
        if let Err(error) = result {
            if std::thread::panicking() {
                eprintln!(
                    "nitropod test temporary root cleanup failed at {}: {}",
                    self.path.display(),
                    error
                );
            } else {
                panic!(
                    "failed to remove temporary root \"{}\": {}",
                    self.path.display(),
                    error
                );
            }
        }
    }
}

pub fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/root")
}

fn sanitize_label(label: &str) -> String {
    label
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(unix)]
fn create_root_directory(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    let mut builder = fs::DirBuilder::new();
    builder.mode(0o700);
    builder.create(path)
}

#[cfg(not(unix))]
fn create_root_directory(path: &Path) -> io::Result<()> {
    fs::create_dir(path)
}

#[cfg(unix)]
fn restrict_root_permissions(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn restrict_root_permissions(_path: &Path) -> io::Result<()> {
    Ok(())
}

fn io_context(path: &Path, action: &str, error: io::Error) -> io::Error {
    io::Error::new(
        error.kind(),
        format!("{} \"{}\": {}", action, path.display(), error),
    )
}

fn copy_directory(source: &Path, target: &Path, fail_after: Option<usize>) -> io::Result<()> {
    let mut copied = 0usize;
    copy_directory_inner(source, target, fail_after, &mut copied)
}

fn copy_directory_inner(
    source: &Path,
    target: &Path,
    fail_after: Option<usize>,
    copied: &mut usize,
) -> io::Result<()> {
    fs::create_dir_all(target)
        .map_err(|error| io_context(target, "cannot create directory", error))?;
    let entries =
        fs::read_dir(source).map_err(|error| io_context(source, "cannot read directory", error))?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry =
            entry.map_err(|error| io_context(source, "cannot inspect directory entry", error))?;
        paths.push(entry.path());
    }
    paths.sort();
    for path in paths {
        let metadata =
            fs::symlink_metadata(&path).map_err(|error| io_context(&path, "cannot stat", error))?;
        let file_name = path.file_name().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("source entry \"{}\" has no file name", path.display()),
            )
        })?;
        let destination = target.join(file_name);
        if metadata.is_dir() {
            copy_directory_inner(&path, &destination, fail_after, copied)?;
        } else if metadata.is_file() {
            if let Some(limit) = fail_after {
                if *copied >= limit {
                    return Err(io::Error::other("injected copy failure"));
                }
            }
            fs::copy(&path, &destination)
                .map_err(|error| io_context(&path, "cannot copy file", error))?;
            *copied += 1;
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("unsupported fixture entry \"{}\"", path.display()),
            ));
        }
    }
    Ok(())
}
