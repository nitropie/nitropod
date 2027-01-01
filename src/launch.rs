//! Shared per-launch runtime for emulator handlers.

use crate::document::StdinPolicy;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

mod env;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

static NEXT_RUN: AtomicU64 = AtomicU64::new(0);
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

pub const OWNER_RECORD_FILE: &str = ".nitropod-owner";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaunchError {
    RuntimeBase {
        path: PathBuf,
        message: String,
    },
    LaunchDirectory {
        path: PathBuf,
        message: String,
    },
    DirectoryExists {
        path: PathBuf,
    },
    PathEscapes {
        path: PathBuf,
    },
    InvalidPath {
        path: PathBuf,
    },
    Io {
        operation: &'static str,
        path: PathBuf,
        message: String,
    },
    MissingExecutable {
        program: String,
    },
    NotExecutable {
        program: String,
    },
    ExecFormat {
        program: String,
    },
    ExecFailed {
        program: String,
        message: String,
    },
    StdinSetup {
        message: String,
    },
    EnvSetup {
        message: String,
    },
}

impl LaunchError {
    pub fn code(&self) -> &'static str {
        match self {
            LaunchError::MissingExecutable { .. }
            | LaunchError::NotExecutable { .. }
            | LaunchError::ExecFormat { .. }
            | LaunchError::ExecFailed { .. } => "exec_failed",
            LaunchError::EnvSetup { .. } => "config_error",
            LaunchError::RuntimeBase { .. }
            | LaunchError::LaunchDirectory { .. }
            | LaunchError::DirectoryExists { .. }
            | LaunchError::PathEscapes { .. }
            | LaunchError::InvalidPath { .. }
            | LaunchError::Io { .. }
            | LaunchError::StdinSetup { .. } => "io_error",
        }
    }
}

impl fmt::Display for LaunchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LaunchError::RuntimeBase { path, message } => {
                write!(
                    formatter,
                    "runtime base \"{}\": {}",
                    path.display(),
                    message
                )
            }
            LaunchError::LaunchDirectory { path, message } => write!(
                formatter,
                "cannot create launch directory \"{}\": {}",
                path.display(),
                message
            ),
            LaunchError::DirectoryExists { path } => {
                write!(
                    formatter,
                    "launch directory \"{}\" already exists",
                    path.display()
                )
            }
            LaunchError::PathEscapes { path } => write!(
                formatter,
                "path \"{}\" resolves outside the launch directory",
                path.display()
            ),
            LaunchError::InvalidPath { path } => write!(
                formatter,
                "path \"{}\" is not a valid launch destination",
                path.display()
            ),
            LaunchError::Io {
                operation,
                path,
                message,
            } => write!(
                formatter,
                "cannot {} \"{}\": {}",
                operation,
                path.display(),
                message
            ),
            LaunchError::MissingExecutable { program } => {
                write!(
                    formatter,
                    "emulator executable \"{}\" does not exist",
                    program
                )
            }
            LaunchError::NotExecutable { program } => {
                write!(
                    formatter,
                    "emulator executable \"{}\" is not executable",
                    program
                )
            }
            LaunchError::ExecFormat { program } => {
                write!(
                    formatter,
                    "emulator executable \"{}\" has an invalid format",
                    program
                )
            }
            LaunchError::ExecFailed { program, message } => {
                write!(formatter, "cannot execute \"{}\": {}", program, message)
            }
            LaunchError::StdinSetup { message } => {
                write!(formatter, "cannot set up stdin: {}", message)
            }
            LaunchError::EnvSetup { message } => {
                write!(formatter, "cannot prepare launch environment: {}", message)
            }
        }
    }
}

impl std::error::Error for LaunchError {}

#[derive(Debug)]
pub struct LaunchRuntime {
    dir: PathBuf,
    canonical_dir: PathBuf,
}

struct Destination {
    logical: PathBuf,
    canonical: PathBuf,
}

impl LaunchRuntime {
    pub fn create() -> Result<Self, LaunchError> {
        match std::env::var_os("XDG_RUNTIME_DIR").filter(|value| !value.is_empty()) {
            Some(base) => Self::create_under(&PathBuf::from(base)),
            None => Self::create_temp_fallback(),
        }
    }

    fn create_temp_fallback() -> Result<Self, LaunchError> {
        let base = std::env::temp_dir();
        let metadata = fs::metadata(&base).map_err(|error| LaunchError::RuntimeBase {
            path: base.clone(),
            message: format!("cannot inspect: {}", error),
        })?;
        if !metadata.is_dir() {
            return Err(LaunchError::RuntimeBase {
                path: base,
                message: "is not a directory".to_string(),
            });
        }
        sweep_stale_launches(&base, "nitropod-run-");
        let sequence = NEXT_RUN.fetch_add(1, Ordering::Relaxed);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = base.join(format!(
            "nitropod-run-{}-{}-{}",
            std::process::id(),
            stamp,
            sequence
        ));
        Self::create_at(&path)
    }

    pub fn create_under(base: &Path) -> Result<Self, LaunchError> {
        let metadata = fs::metadata(base).map_err(|error| LaunchError::RuntimeBase {
            path: base.to_path_buf(),
            message: format!("cannot inspect: {}", error),
        })?;
        if !metadata.is_dir() {
            return Err(LaunchError::RuntimeBase {
                path: base.to_path_buf(),
                message: "is not a directory".to_string(),
            });
        }
        let nitropod = base.join("nitropod");
        match create_directory_exclusive(&nitropod) {
            Ok(()) => {
                restrict_directory_permissions(&nitropod).map_err(|error| {
                    LaunchError::RuntimeBase {
                        path: base.to_path_buf(),
                        message: format!(
                            "cannot set private permissions on \"{}\": {}",
                            nitropod.display(),
                            error
                        ),
                    }
                })?;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                verify_existing_runtime_parent(&nitropod, base, &metadata)?;
            }
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                return Err(LaunchError::RuntimeBase {
                    path: base.to_path_buf(),
                    message: "is not writable".to_string(),
                });
            }
            Err(error) => {
                return Err(LaunchError::RuntimeBase {
                    path: base.to_path_buf(),
                    message: format!("cannot create \"{}\": {}", nitropod.display(), error),
                });
            }
        }

        sweep_stale_launches(&nitropod, "run-");
        let sequence = NEXT_RUN.fetch_add(1, Ordering::Relaxed);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = nitropod.join(format!("run-{}-{}-{}", std::process::id(), stamp, sequence));
        Self::create_at(&path)
    }

    pub fn create_at(path: &Path) -> Result<Self, LaunchError> {
        match create_directory_exclusive(path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                return Err(LaunchError::DirectoryExists {
                    path: path.to_path_buf(),
                });
            }
            Err(error) => {
                return Err(LaunchError::LaunchDirectory {
                    path: path.to_path_buf(),
                    message: error.to_string(),
                });
            }
        }
        let mut runtime = LaunchRuntime {
            dir: path.to_path_buf(),
            canonical_dir: PathBuf::new(),
        };
        restrict_directory_permissions(path).map_err(|error| LaunchError::LaunchDirectory {
            path: path.to_path_buf(),
            message: format!("cannot set permissions: {}", error),
        })?;
        runtime.canonical_dir =
            fs::canonicalize(path).map_err(|error| LaunchError::LaunchDirectory {
                path: path.to_path_buf(),
                message: format!("cannot resolve directory: {}", error),
            })?;
        let start_time = current_process_start_time().map_err(|message| LaunchError::Io {
            operation: "read process start time",
            path: PathBuf::from("/proc/self/stat"),
            message,
        })?;
        let owner_record = format!("{} {}\n", std::process::id(), start_time);
        runtime.write_file(
            Path::new(OWNER_RECORD_FILE),
            owner_record.as_bytes(),
            Some(0o600),
        )?;
        Ok(runtime)
    }

    pub fn path(&self) -> &Path {
        &self.dir
    }

    /// Changes the working directory of the calling process to a path inside
    /// the launch directory. `None` keeps the current working directory. The
    /// launch directory itself is valid, and so are its existing
    /// subdirectories such as symlinked content.
    pub fn change_working_dir(&self, working_dir: Option<&Path>) -> Result<(), LaunchError> {
        let Some(working_dir) = working_dir else {
            return Ok(());
        };
        if working_dir.as_os_str().is_empty() {
            return Err(LaunchError::InvalidPath {
                path: working_dir.to_path_buf(),
            });
        }
        let relative = if let Ok(relative) = working_dir.strip_prefix(&self.dir) {
            relative.to_path_buf()
        } else if let Ok(relative) = working_dir.strip_prefix(&self.canonical_dir) {
            relative.to_path_buf()
        } else if working_dir.is_absolute() {
            return Err(LaunchError::PathEscapes {
                path: working_dir.to_path_buf(),
            });
        } else {
            working_dir.to_path_buf()
        };
        let mut clean = PathBuf::new();
        for component in relative.components() {
            match component {
                Component::Normal(part) => clean.push(part),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(LaunchError::PathEscapes {
                        path: working_dir.to_path_buf(),
                    });
                }
            }
        }
        let canonical = self.canonical_dir.join(&clean);
        self.check_existing_ancestor(&canonical, working_dir)?;
        std::env::set_current_dir(&canonical).map_err(|error| LaunchError::LaunchDirectory {
            path: working_dir.to_path_buf(),
            message: error.to_string(),
        })
    }

    pub fn write_file(
        &self,
        destination: &Path,
        content: &[u8],
        mode: Option<u32>,
    ) -> Result<PathBuf, LaunchError> {
        let destination = self.resolve_destination(destination)?;
        let parent = self.prepare_parent(&destination)?;
        let sequence = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let mut attempt = 0u64;
        let (temp_path, mut file) = loop {
            let temp_path = parent.join(format!(
                ".nitropod-tmp-{}-{}-{}",
                std::process::id(),
                sequence,
                attempt
            ));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp_path)
            {
                Ok(file) => break (temp_path, file),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists && attempt < 1024 => {
                    attempt += 1;
                }
                Err(error) => {
                    return Err(LaunchError::Io {
                        operation: "create temporary file",
                        path: temp_path,
                        message: error.to_string(),
                    });
                }
            }
        };
        let result = write_temporary_file(&temp_path, &mut file, content, mode, &destination);
        if let Err(error) = result {
            if let Err(cleanup_error) = fs::remove_file(&temp_path) {
                if cleanup_error.kind() != io::ErrorKind::NotFound {
                    eprintln!(
                        "nitropod launch temporary file cleanup failed at {}: {}",
                        temp_path.display(),
                        cleanup_error
                    );
                }
            }
            return Err(error);
        }
        Ok(destination.logical)
    }

    pub fn link_catalog(
        &self,
        link_path: &Path,
        catalog_path: &Path,
    ) -> Result<PathBuf, LaunchError> {
        let destination = self.resolve_destination(link_path)?;
        self.prepare_parent(&destination)?;
        create_symlink(catalog_path, &destination.canonical).map_err(|error| LaunchError::Io {
            operation: "create symlink",
            path: destination.logical.clone(),
            message: error.to_string(),
        })?;
        Ok(destination.logical)
    }

    pub fn exec(self, program: &str, template_args: &[String], rom: Option<&Path>) -> LaunchError {
        self.exec_with_prefix(program, &[], template_args, rom, StdinPolicy::Inherit)
    }

    pub fn exec_with_prefix(
        self,
        program: &str,
        prefix_args: &[String],
        template_args: &[String],
        rom: Option<&Path>,
        stdin: StdinPolicy,
    ) -> LaunchError {
        let empty = BTreeMap::new();
        self.exec_with_env(program, prefix_args, template_args, rom, stdin, &empty, &[])
    }

    #[allow(clippy::too_many_arguments)]
    pub fn exec_with_env(
        self,
        program: &str,
        prefix_args: &[String],
        template_args: &[String],
        rom: Option<&Path>,
        stdin: StdinPolicy,
        env_overrides: &BTreeMap<String, String>,
        ensure_dirs: &[PathBuf],
    ) -> LaunchError {
        let resolved_env = match env::prepare_env_and_dirs(env_overrides, ensure_dirs) {
            Ok(env) => env,
            Err(error) => return error,
        };
        let mut argv: Vec<OsString> = prefix_args.iter().map(OsString::from).collect();
        argv.extend(build_argv(template_args, rom));
        if let Err(error) = prepare_stdin(stdin) {
            return error;
        }
        exec_command(program, &argv, &resolved_env)
    }

    pub fn prepare_env_and_dirs_with_home(
        env_overrides: &BTreeMap<String, String>,
        ensure_dirs: &[PathBuf],
        home: Option<&std::ffi::OsStr>,
    ) -> Result<BTreeMap<String, String>, LaunchError> {
        env::prepare_env_and_dirs_with_home(env_overrides, ensure_dirs, home)
    }

    fn resolve_destination(&self, path: &Path) -> Result<Destination, LaunchError> {
        let relative = if path.is_absolute() {
            if let Ok(relative) = path.strip_prefix(&self.dir) {
                relative.to_path_buf()
            } else if let Ok(relative) = path.strip_prefix(&self.canonical_dir) {
                relative.to_path_buf()
            } else {
                return Err(LaunchError::PathEscapes {
                    path: path.to_path_buf(),
                });
            }
        } else {
            path.to_path_buf()
        };
        let mut clean = PathBuf::new();
        for component in relative.components() {
            match component {
                Component::Normal(part) => clean.push(part),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(LaunchError::PathEscapes {
                        path: path.to_path_buf(),
                    });
                }
            }
        }
        if clean.as_os_str().is_empty() {
            return Err(LaunchError::InvalidPath {
                path: path.to_path_buf(),
            });
        }
        let canonical = self.canonical_dir.join(&clean);
        self.check_existing_ancestor(&canonical, path)?;
        Ok(Destination {
            logical: self.dir.join(&clean),
            canonical,
        })
    }

    fn check_existing_ancestor(&self, target: &Path, original: &Path) -> Result<(), LaunchError> {
        let mut ancestor = target;
        loop {
            match fs::symlink_metadata(ancestor) {
                Ok(_) => break,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    let Some(parent) = ancestor.parent() else {
                        return Err(LaunchError::PathEscapes {
                            path: original.to_path_buf(),
                        });
                    };
                    if !parent.starts_with(&self.canonical_dir) {
                        return Err(LaunchError::PathEscapes {
                            path: original.to_path_buf(),
                        });
                    }
                    ancestor = parent;
                }
                Err(error) => {
                    return Err(LaunchError::Io {
                        operation: "inspect",
                        path: ancestor.to_path_buf(),
                        message: error.to_string(),
                    });
                }
            }
        }
        let resolved = fs::canonicalize(ancestor).map_err(|_| LaunchError::PathEscapes {
            path: original.to_path_buf(),
        })?;
        if !resolved.starts_with(&self.canonical_dir) {
            return Err(LaunchError::PathEscapes {
                path: original.to_path_buf(),
            });
        }
        Ok(())
    }

    fn prepare_parent(&self, destination: &Destination) -> Result<PathBuf, LaunchError> {
        let parent = destination
            .canonical
            .parent()
            .ok_or_else(|| LaunchError::InvalidPath {
                path: destination.logical.clone(),
            })?
            .to_path_buf();
        if !parent.exists() {
            fs::create_dir_all(&parent).map_err(|error| LaunchError::Io {
                operation: "create directory",
                path: parent.clone(),
                message: error.to_string(),
            })?;
            let canonical_parent = fs::canonicalize(&parent).map_err(|error| LaunchError::Io {
                operation: "resolve directory",
                path: parent.clone(),
                message: error.to_string(),
            })?;
            if !canonical_parent.starts_with(&self.canonical_dir) {
                return Err(LaunchError::PathEscapes {
                    path: destination.logical.clone(),
                });
            }
        }
        Ok(parent)
    }
}

impl Drop for LaunchRuntime {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.dir) {
            if std::thread::panicking() {
                eprintln!(
                    "nitropod launch runtime cleanup failed at {}: {}",
                    self.dir.display(),
                    error
                );
            } else {
                panic!(
                    "failed to remove launch runtime \"{}\": {}",
                    self.dir.display(),
                    error
                );
            }
        }
    }
}

pub fn build_argv(template_args: &[String], rom: Option<&Path>) -> Vec<OsString> {
    let Some(rom) = rom else {
        return template_args.iter().map(OsString::from).collect();
    };
    #[cfg(unix)]
    {
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        let rom_bytes = rom.as_os_str().as_bytes();
        template_args
            .iter()
            .map(|argument| {
                let bytes = argument.as_bytes();
                let mut output = Vec::with_capacity(bytes.len());
                let mut index = 0usize;
                while index < bytes.len() {
                    if bytes[index..].starts_with(b"%ROM%") {
                        output.extend_from_slice(rom_bytes);
                        index += 5;
                    } else {
                        output.push(bytes[index]);
                        index += 1;
                    }
                }
                OsString::from_vec(output)
            })
            .collect()
    }
    #[cfg(not(unix))]
    {
        let rom = rom.to_string_lossy();
        template_args
            .iter()
            .map(|argument| OsString::from(argument.replace("%ROM%", &rom)))
            .collect()
    }
}

fn write_temporary_file(
    temp_path: &Path,
    file: &mut File,
    content: &[u8],
    mode: Option<u32>,
    destination: &Destination,
) -> Result<(), LaunchError> {
    file.write_all(content).map_err(|error| LaunchError::Io {
        operation: "write temporary file",
        path: temp_path.to_path_buf(),
        message: error.to_string(),
    })?;
    file.flush().map_err(|error| LaunchError::Io {
        operation: "flush temporary file",
        path: temp_path.to_path_buf(),
        message: error.to_string(),
    })?;
    if let Some(mode) = mode {
        set_file_permissions(temp_path, mode).map_err(|error| LaunchError::Io {
            operation: "set file permissions",
            path: temp_path.to_path_buf(),
            message: error.to_string(),
        })?;
    }
    fs::rename(temp_path, &destination.canonical).map_err(|error| LaunchError::Io {
        operation: "replace file",
        path: destination.logical.clone(),
        message: error.to_string(),
    })
}

fn verify_existing_runtime_parent(
    nitropod: &Path,
    base: &Path,
    base_metadata: &fs::Metadata,
) -> Result<(), LaunchError> {
    let metadata = fs::symlink_metadata(nitropod).map_err(|error| LaunchError::RuntimeBase {
        path: base.to_path_buf(),
        message: format!("cannot inspect \"{}\": {}", nitropod.display(), error),
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(LaunchError::RuntimeBase {
            path: base.to_path_buf(),
            message: format!("\"{}\" is not a directory", nitropod.display()),
        });
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let mode = metadata.permissions().mode() & 0o777;
        if metadata.uid() != base_metadata.uid() || mode != 0o700 {
            return Err(LaunchError::RuntimeBase {
                path: base.to_path_buf(),
                message: format!("\"{}\" is not a private directory", nitropod.display()),
            });
        }
    }
    #[cfg(not(unix))]
    let _ = base_metadata;
    Ok(())
}

#[cfg(target_os = "linux")]
fn current_process_start_time() -> Result<u64, String> {
    let stat = fs::read("/proc/self/stat")
        .map_err(|error| format!("cannot read /proc/self/stat: {}", error))?;
    let stat = String::from_utf8_lossy(&stat);
    sweep::parse_proc_stat_start_time(&stat)
        .ok_or_else(|| "cannot parse field 22 from /proc/self/stat".to_string())
}

#[cfg(not(target_os = "linux"))]
fn current_process_start_time() -> Result<u64, String> {
    Ok(0)
}

#[cfg(target_os = "linux")]
mod sweep {
    use super::OWNER_RECORD_FILE;

    use std::fs;
    use std::io::{self, Write};
    use std::os::unix::fs::MetadataExt;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime};

    const MAX_ENTRIES: usize = 64;
    const STALE_AGE: Duration = Duration::from_secs(10 * 60);

    struct OwnerRecord {
        pid: u32,
        start_time: u64,
    }

    enum Liveness {
        Live,
        Gone,
        Error(String),
    }

    pub(super) fn sweep_stale_launches(parent: &Path, prefix: &str) {
        let current_uid = match current_effective_uid() {
            Some(uid) => uid,
            None => {
                report(parent, "cannot determine current effective uid");
                return;
            }
        };
        let entries = match fs::read_dir(parent) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(error) => {
                report(parent, &format!("cannot read directory: {}", error));
                return;
            }
        };
        let now = SystemTime::now();
        let mut handled = 0usize;
        for entry_result in entries {
            let entry = match entry_result {
                Ok(entry) => entry,
                Err(error) => {
                    report(parent, &format!("cannot read directory entry: {}", error));
                    continue;
                }
            };
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };
            if !name.starts_with(prefix) {
                continue;
            }
            handled += 1;
            process_entry(&entry.path(), current_uid, now);
            if handled >= MAX_ENTRIES {
                break;
            }
        }
    }

    fn current_effective_uid() -> Option<u32> {
        let status = fs::read_to_string("/proc/self/status").ok()?;
        status.lines().find_map(|line| {
            let rest = line.strip_prefix("Uid:")?;
            let mut fields = rest.split_whitespace();
            fields.next()?;
            fields.next()?.parse::<u32>().ok()
        })
    }

    fn process_entry(path: &Path, current_uid: u32, now: SystemTime) {
        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(error) => {
                report(path, &format!("cannot inspect entry: {}", error));
                return;
            }
        };
        if !sweep_entry_allowed(
            metadata.is_dir(),
            metadata.file_type().is_symlink(),
            metadata.uid(),
            current_uid,
        ) {
            return;
        }
        let record_path = path.join(OWNER_RECORD_FILE);
        let owner = match fs::read_to_string(&record_path) {
            Ok(contents) => match parse_owner_record(&contents) {
                Ok(record) => Some(record),
                Err(reason) => {
                    report(&record_path, &format!("invalid owner record: {}", reason));
                    None
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                report(&record_path, &format!("invalid owner record: {}", error));
                None
            }
            Err(error) => {
                report(
                    &record_path,
                    &format!("cannot read owner record: {}", error),
                );
                return;
            }
        };
        let removable = match owner {
            Some(record) => match owner_liveness(&record) {
                Liveness::Live => false,
                Liveness::Gone => true,
                Liveness::Error(reason) => {
                    report(path, &reason);
                    false
                }
            },
            None => match metadata.modified() {
                Ok(modified) => match now.duration_since(modified) {
                    Ok(age) => age > STALE_AGE,
                    Err(_) => false,
                },
                Err(error) => {
                    report(path, &format!("cannot read modification time: {}", error));
                    false
                }
            },
        };
        if !removable {
            return;
        }
        if let Err(error) = remove_stale_directory(path) {
            report(
                path,
                &format!("cannot remove stale launch directory: {}", error),
            );
        }
    }

    fn sweep_entry_allowed(
        is_dir: bool,
        is_symlink: bool,
        entry_uid: u32,
        current_uid: u32,
    ) -> bool {
        is_dir && !is_symlink && entry_uid == current_uid
    }

    fn parse_owner_record(contents: &str) -> Result<OwnerRecord, &'static str> {
        let mut fields = contents.split_whitespace();
        let pid = fields
            .next()
            .ok_or("missing pid")?
            .parse::<u32>()
            .map_err(|_| "invalid pid")?;
        let start_time = fields
            .next()
            .ok_or("missing start time")?
            .parse::<u64>()
            .map_err(|_| "invalid start time")?;
        if fields.next().is_some() {
            return Err("unexpected extra fields");
        }
        if pid == 0 {
            return Err("pid must be non-zero");
        }
        Ok(OwnerRecord { pid, start_time })
    }

    pub(super) fn parse_proc_stat_start_time(contents: &str) -> Option<u64> {
        let closing = contents.rfind(')')?;
        let fields = contents.get(closing + 1..)?;
        fields.split_whitespace().nth(19)?.parse::<u64>().ok()
    }

    fn owner_liveness(record: &OwnerRecord) -> Liveness {
        let stat_path = PathBuf::from(format!("/proc/{}/stat", record.pid));
        match fs::read(&stat_path) {
            Ok(contents) => {
                let contents = String::from_utf8_lossy(&contents);
                match parse_proc_stat_start_time(&contents) {
                    Some(actual) if actual == record.start_time => Liveness::Live,
                    Some(_) => Liveness::Gone,
                    None => Liveness::Error(format!(
                        "cannot parse owner process start time from \"{}\"",
                        stat_path.display()
                    )),
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Liveness::Gone,
            Err(error) => Liveness::Error(format!(
                "cannot inspect owner process at \"{}\": {}",
                stat_path.display(),
                error
            )),
        }
    }

    fn remove_stale_directory(path: &Path) -> io::Result<()> {
        match fs::remove_dir_all(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }

    fn report(path: &Path, reason: &str) {
        let mut stderr = io::stderr().lock();
        let _ = writeln!(
            stderr,
            "nitropod launch sweep failed at \"{}\": {}",
            path.display(),
            reason
        );
        let _ = stderr.flush();
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn parse_proc_stat_handles_comm_with_spaces_and_closing_paren() {
            let fields = [
                "R", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15", "16", "17", "18", "987654",
            ];
            let stat = format!("42 (name with ) and spaces) {}\n", fields.join(" "));
            assert_eq!(parse_proc_stat_start_time(&stat), Some(987654));
        }

        #[test]
        fn ownership_predicate_requires_owned_real_directory() {
            assert!(sweep_entry_allowed(true, false, 1000, 1000));
            assert!(!sweep_entry_allowed(true, false, 1001, 1000));
            assert!(!sweep_entry_allowed(false, false, 1000, 1000));
            assert!(!sweep_entry_allowed(true, true, 1000, 1000));
        }

        #[test]
        fn missing_stale_directory_removal_counts_as_success() {
            let missing = std::env::temp_dir().join(format!(
                "nitropod-missing-sweep-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
            ));
            assert!(remove_stale_directory(&missing).is_ok());
        }
    }
}

#[cfg(target_os = "linux")]
fn sweep_stale_launches(parent: &Path, prefix: &str) {
    sweep::sweep_stale_launches(parent, prefix);
}

#[cfg(not(target_os = "linux"))]
fn sweep_stale_launches(_parent: &Path, _prefix: &str) {}

#[cfg(unix)]
mod unix_exec {
    use super::LaunchError;
    use std::collections::BTreeMap;
    use std::ffi::{CString, OsStr, OsString};
    use std::fs::File;
    use std::io;
    use std::os::raw::{c_char, c_int};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::io::AsRawFd;
    use std::path::{Path, PathBuf};

    /// POSIX ENOEXEC: the kernel could not recognize the executable format.
    const EXEC_FORMAT_ERRNO: i32 = 8;
    const F_GETFD: c_int = 1;
    const F_SETFD: c_int = 2;
    const FD_CLOEXEC: c_int = 1;

    unsafe extern "C" {
        fn execv(path: *const c_char, argv: *const *const c_char) -> c_int;
        fn execve(
            path: *const c_char,
            argv: *const *const c_char,
            envp: *const *const c_char,
        ) -> c_int;
        fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
        fn dup2(oldfd: c_int, newfd: c_int) -> c_int;
    }

    pub(super) fn setup_null_stdin() -> Result<(), LaunchError> {
        setup_null_stdin_with(|| File::open("/dev/null"))
    }

    fn setup_null_stdin_with<F>(open: F) -> Result<(), LaunchError>
    where
        F: FnOnce() -> io::Result<File>,
    {
        let file = open().map_err(|error| LaunchError::StdinSetup {
            message: format!("cannot open \"/dev/null\": {}", error),
        })?;
        let fd = file.as_raw_fd();
        if fd == 0 {
            std::mem::forget(file);
            let flags = unsafe { fcntl(0, F_GETFD) };
            if flags < 0 {
                let error = io::Error::last_os_error();
                return Err(LaunchError::StdinSetup {
                    message: format!("cannot read stdin file descriptor flags: {}", error),
                });
            }
            let result = unsafe { fcntl(0, F_SETFD, flags & !FD_CLOEXEC) };
            if result < 0 {
                let error = io::Error::last_os_error();
                return Err(LaunchError::StdinSetup {
                    message: format!("cannot clear stdin close-on-exec: {}", error),
                });
            }
            return Ok(());
        }
        let result = unsafe { dup2(fd, 0) };
        if result < 0 {
            let error = io::Error::last_os_error();
            return Err(LaunchError::StdinSetup {
                message: format!("cannot redirect stdin to \"/dev/null\": {}", error),
            });
        }
        drop(file);
        Ok(())
    }

    fn build_envp(overrides: &BTreeMap<String, String>) -> Result<Vec<CString>, LaunchError> {
        let mut merged: BTreeMap<OsString, OsString> = std::env::vars_os().collect();
        for (key, value) in overrides {
            merged.insert(OsString::from(key), OsString::from(value));
        }
        let mut env_strings = Vec::with_capacity(merged.len());
        for (key, value) in merged {
            let mut entry = Vec::with_capacity(key.as_bytes().len() + 1 + value.as_bytes().len());
            entry.extend_from_slice(key.as_bytes());
            entry.push(b'=');
            entry.extend_from_slice(value.as_bytes());
            let cstring = CString::new(entry).map_err(|error| LaunchError::EnvSetup {
                message: format!("environment entry contains an interior NUL byte: {}", error),
            })?;
            env_strings.push(cstring);
        }
        Ok(env_strings)
    }

    pub(super) fn exec_command(
        program: &str,
        args: &[OsString],
        env_overrides: &BTreeMap<String, String>,
    ) -> LaunchError {
        if program.is_empty() {
            return LaunchError::MissingExecutable {
                program: program.to_string(),
            };
        }
        let mut argv_strings = Vec::with_capacity(args.len() + 1);
        argv_strings.push(match CString::new(program.as_bytes()) {
            Ok(value) => value,
            Err(error) => {
                return LaunchError::ExecFailed {
                    program: program.to_string(),
                    message: format!("invalid program name: {}", error),
                };
            }
        });
        for argument in args {
            argv_strings.push(match CString::new(argument.as_os_str().as_bytes()) {
                Ok(value) => value,
                Err(error) => {
                    return LaunchError::ExecFailed {
                        program: program.to_string(),
                        message: format!("argument contains an interior NUL byte: {}", error),
                    };
                }
            });
        }
        let mut argv: Vec<*const c_char> = argv_strings
            .iter()
            .map(|argument| argument.as_ptr())
            .collect();
        argv.push(std::ptr::null());

        let env_strings = if env_overrides.is_empty() {
            None
        } else {
            match build_envp(env_overrides) {
                Ok(strings) => Some(strings),
                Err(error) => return error,
            }
        };
        let envp: Option<Vec<*const c_char>> = env_strings.as_ref().map(|strings| {
            let mut ptrs: Vec<*const c_char> = strings.iter().map(|entry| entry.as_ptr()).collect();
            ptrs.push(std::ptr::null());
            ptrs
        });

        if program.contains('/') {
            let error = exec_candidate(Path::new(program), &argv, envp.as_deref());
            return classify_direct_exec_error(program, error);
        }

        let path_value = env_overrides
            .get("PATH")
            .map(OsString::from)
            .or_else(|| std::env::var_os("PATH"))
            .unwrap_or_else(|| OsString::from("/bin:/usr/bin"));
        let mut saw_permission_denied = false;
        for directory_bytes in path_value.as_bytes().split(|byte| *byte == b':') {
            let directory = if directory_bytes.is_empty() {
                PathBuf::from(".")
            } else {
                PathBuf::from(OsStr::from_bytes(directory_bytes))
            };
            let candidate = directory.join(program);
            let error = exec_candidate(&candidate, &argv, envp.as_deref());
            if error.raw_os_error() == Some(EXEC_FORMAT_ERRNO) {
                return LaunchError::ExecFormat {
                    program: program.to_string(),
                };
            }
            match error.kind() {
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => {}
                io::ErrorKind::PermissionDenied => saw_permission_denied = true,
                _ => {
                    return LaunchError::ExecFailed {
                        program: program.to_string(),
                        message: error.to_string(),
                    };
                }
            }
        }
        if saw_permission_denied {
            LaunchError::NotExecutable {
                program: program.to_string(),
            }
        } else {
            LaunchError::MissingExecutable {
                program: program.to_string(),
            }
        }
    }

    /// Invokes `execv` (or `execve` when `envp` is supplied) with a NUL-terminated path
    /// and null-terminated pointer arrays whose backing storage outlives this call.
    fn exec_candidate(
        candidate: &Path,
        argv: &[*const c_char],
        envp: Option<&[*const c_char]>,
    ) -> io::Error {
        let path = match CString::new(candidate.as_os_str().as_bytes()) {
            Ok(path) => path,
            Err(error) => return io::Error::new(io::ErrorKind::InvalidInput, error),
        };
        unsafe {
            match envp {
                Some(envp) => execve(path.as_ptr(), argv.as_ptr(), envp.as_ptr()),
                None => execv(path.as_ptr(), argv.as_ptr()),
            };
        }
        io::Error::last_os_error()
    }

    fn classify_direct_exec_error(program: &str, error: io::Error) -> LaunchError {
        if error.raw_os_error() == Some(EXEC_FORMAT_ERRNO) {
            return LaunchError::ExecFormat {
                program: program.to_string(),
            };
        }
        match error.kind() {
            io::ErrorKind::NotFound => LaunchError::MissingExecutable {
                program: program.to_string(),
            },
            io::ErrorKind::PermissionDenied => LaunchError::NotExecutable {
                program: program.to_string(),
            },
            _ => LaunchError::ExecFailed {
                program: program.to_string(),
                message: error.to_string(),
            },
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn setup_open_failure_is_classified() {
            let error = setup_null_stdin_with(|| {
                Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "injected open failure",
                ))
            })
            .expect_err("injected open failure must be reported");
            assert_eq!(
                error,
                LaunchError::StdinSetup {
                    message: "cannot open \"/dev/null\": injected open failure".to_string(),
                }
            );
            assert_eq!(error.code(), "io_error");
            assert_eq!(
                error.to_string(),
                "cannot set up stdin: cannot open \"/dev/null\": injected open failure"
            );
        }
    }
}

#[cfg(unix)]
fn prepare_stdin(policy: StdinPolicy) -> Result<(), LaunchError> {
    match policy {
        StdinPolicy::Inherit => Ok(()),
        StdinPolicy::Null => unix_exec::setup_null_stdin(),
    }
}

#[cfg(not(unix))]
fn prepare_stdin(policy: StdinPolicy) -> Result<(), LaunchError> {
    let _ = policy;
    Ok(())
}

#[cfg(unix)]
pub fn setup_null_stdin() -> Result<(), LaunchError> {
    unix_exec::setup_null_stdin()
}

#[cfg(not(unix))]
pub fn setup_null_stdin() -> Result<(), LaunchError> {
    Ok(())
}

#[cfg(unix)]
fn exec_command(
    program: &str,
    args: &[OsString],
    env_overrides: &BTreeMap<String, String>,
) -> LaunchError {
    unix_exec::exec_command(program, args, env_overrides)
}

#[cfg(not(unix))]
fn exec_command(
    program: &str,
    _args: &[OsString],
    _env_overrides: &BTreeMap<String, String>,
) -> LaunchError {
    LaunchError::ExecFailed {
        program: program.to_string(),
        message: "exec is unsupported on this platform".to_string(),
    }
}

#[cfg(unix)]
fn create_directory_exclusive(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    let mut builder = fs::DirBuilder::new();
    builder.mode(0o700);
    builder.create(path)
}

#[cfg(not(unix))]
fn create_directory_exclusive(path: &Path) -> io::Result<()> {
    fs::create_dir(path)
}

#[cfg(unix)]
fn restrict_directory_permissions(path: &Path) -> io::Result<()> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn restrict_directory_permissions(_path: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn set_file_permissions(path: &Path, mode: u32) -> io::Result<()> {
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn set_file_permissions(_path: &Path, _mode: u32) -> io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn create_symlink(target: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(not(unix))]
fn create_symlink(_target: &Path, _link: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "symlinks are not supported on this platform",
    ))
}
