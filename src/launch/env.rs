use super::LaunchError;

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn prepare_env_and_dirs(
    env: &BTreeMap<String, String>,
    ensure_dirs: &[PathBuf],
) -> Result<BTreeMap<String, String>, LaunchError> {
    let home = std::env::var_os("HOME");
    prepare_env_and_dirs_with_home(env, ensure_dirs, home.as_deref())
}

pub(crate) fn prepare_env_and_dirs_with_home(
    env: &BTreeMap<String, String>,
    ensure_dirs: &[PathBuf],
    home: Option<&OsStr>,
) -> Result<BTreeMap<String, String>, LaunchError> {
    let mut expanded_dirs = Vec::with_capacity(ensure_dirs.len());
    for dir in ensure_dirs {
        expanded_dirs.push(expand_home_path(dir, home)?);
    }
    let mut expanded_env = BTreeMap::new();
    for (key, value) in env {
        validate_env_entry(key, value)?;
        expanded_env.insert(key.clone(), expand_home_value(value, home)?);
    }
    for dir in &expanded_dirs {
        fs::create_dir_all(dir).map_err(|error| LaunchError::Io {
            operation: "create directory",
            path: dir.clone(),
            message: error.to_string(),
        })?;
    }
    Ok(expanded_env)
}

pub(super) fn expand_home_path(path: &Path, home: Option<&OsStr>) -> Result<PathBuf, LaunchError> {
    if path.as_os_str().is_empty() {
        return Err(LaunchError::EnvSetup {
            message: "ensure_dirs path must not be empty".to_string(),
        });
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        if path.as_os_str().as_bytes().contains(&0) {
            return Err(LaunchError::EnvSetup {
                message: "ensure_dirs path contains a NUL byte".to_string(),
            });
        }
    }
    let Ok(remainder) = path.strip_prefix("~") else {
        return Ok(path.to_path_buf());
    };
    let base = require_absolute_home(home)?;
    if remainder.as_os_str().is_empty() {
        Ok(base)
    } else {
        Ok(base.join(remainder))
    }
}

fn expand_home_value(value: &str, home: Option<&OsStr>) -> Result<String, LaunchError> {
    let suffix = if value == "~" {
        ""
    } else if let Some(rest) = value.strip_prefix("~/") {
        rest
    } else {
        return Ok(value.to_string());
    };
    let base = require_absolute_home(home)?;
    let expanded = if suffix.is_empty() {
        base
    } else {
        base.join(suffix)
    };
    expanded
        .to_str()
        .map(str::to_string)
        .ok_or_else(|| LaunchError::EnvSetup {
            message: "HOME is not valid UTF-8".to_string(),
        })
}

fn require_absolute_home(home: Option<&OsStr>) -> Result<PathBuf, LaunchError> {
    let Some(home) = home.filter(|value| !value.is_empty()) else {
        return Err(LaunchError::EnvSetup {
            message: "HOME must be set to expand a leading ~ path".to_string(),
        });
    };
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        if home.as_bytes().contains(&0) {
            return Err(LaunchError::EnvSetup {
                message: "HOME contains a NUL byte".to_string(),
            });
        }
    }
    let path = PathBuf::from(home);
    if !path.is_absolute() {
        return Err(LaunchError::EnvSetup {
            message: format!(
                "HOME must be an absolute path to expand a leading ~ path, got \"{}\"",
                path.display()
            ),
        });
    }
    Ok(path)
}

fn validate_env_entry(key: &str, value: &str) -> Result<(), LaunchError> {
    if key.is_empty() || key.contains('=') || key.contains('\0') {
        return Err(LaunchError::EnvSetup {
            message: format!("invalid environment variable name \"{}\"", key),
        });
    }
    if value.contains('\0') {
        return Err(LaunchError::EnvSetup {
            message: format!("environment variable \"{}\" contains a NUL byte", key),
        });
    }
    Ok(())
}
