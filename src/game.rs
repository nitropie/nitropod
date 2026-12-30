//! Game manifest (`.game`) loading and relative path confinement.

use crate::core_schema;
use crate::json::{self, Json};

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

pub const GAME_SCHEMA_ID: &str = "nitropod.game";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameManifest {
    pub is_manifest: bool,
    pub manifest_dir: PathBuf,
    pub content: PathBuf,
    pub engines: BTreeMap<String, Json>,
}

impl GameManifest {
    pub fn plain(content: &Path) -> Self {
        GameManifest {
            is_manifest: false,
            manifest_dir: parent_dir(content),
            content: content.to_path_buf(),
            engines: BTreeMap::new(),
        }
    }

    pub fn engine_config(&self, engine_id: &str) -> Option<&Json> {
        self.engines.get(engine_id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameError {
    InvalidManifest { path: PathBuf, message: String },
    Io { path: PathBuf, message: String },
}

impl GameError {
    pub fn code(&self) -> &'static str {
        match self {
            GameError::InvalidManifest { .. } => "config_error",
            GameError::Io { .. } => "io_error",
        }
    }

    pub fn path(&self) -> &Path {
        match self {
            GameError::InvalidManifest { path, .. } | GameError::Io { path, .. } => path,
        }
    }
}

impl fmt::Display for GameError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GameError::InvalidManifest { path, message } => {
                write!(
                    formatter,
                    "invalid game manifest \"{}\": {}",
                    path.display(),
                    message
                )
            }
            GameError::Io { path, message } => {
                write!(
                    formatter,
                    "cannot read game manifest \"{}\": {}",
                    path.display(),
                    message
                )
            }
        }
    }
}

impl std::error::Error for GameError {}

pub fn is_game_manifest(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("game"))
}

pub fn load_game_manifest(path: &Path) -> Result<GameManifest, GameError> {
    if !is_game_manifest(path) {
        return Ok(GameManifest::plain(path));
    }
    let text = fs::read_to_string(path).map_err(|error| GameError::Io {
        path: path.to_path_buf(),
        message: error.to_string(),
    })?;
    parse_game_manifest(path, &text)
}

pub fn parse_game_manifest(path: &Path, text: &str) -> Result<GameManifest, GameError> {
    let value = json::parse(text).map_err(|message| GameError::InvalidManifest {
        path: path.to_path_buf(),
        message,
    })?;
    core_schema::validate_core_schema(GAME_SCHEMA_ID, &value).map_err(|message| {
        GameError::InvalidManifest {
            path: path.to_path_buf(),
            message,
        }
    })?;
    let object = value
        .as_object()
        .ok_or_else(|| GameError::InvalidManifest {
            path: path.to_path_buf(),
            message: "manifest must be a JSON object".to_string(),
        })?;
    let manifest_dir = parent_dir(path);
    let content = match object.get("content") {
        None => manifest_dir.clone(),
        Some(value) => {
            let relative = value.as_str().ok_or_else(|| GameError::InvalidManifest {
                path: path.to_path_buf(),
                message: "content must be a string".to_string(),
            })?;
            let resolved = confined_path(&manifest_dir, relative, "game manifest content")
                .map_err(|message| GameError::InvalidManifest {
                    path: path.to_path_buf(),
                    message,
                })?;
            check_existing_confinement(&manifest_dir, &resolved, "game manifest content").map_err(
                |message| GameError::InvalidManifest {
                    path: path.to_path_buf(),
                    message,
                },
            )?;
            resolved
        }
    };
    let mut engines = BTreeMap::new();
    if let Some(engines_value) = object.get("engines") {
        let engines_object =
            engines_value
                .as_object()
                .ok_or_else(|| GameError::InvalidManifest {
                    path: path.to_path_buf(),
                    message: "engines must be a JSON object".to_string(),
                })?;
        for (engine_id, config) in engines_object {
            if engine_id.is_empty() {
                return Err(GameError::InvalidManifest {
                    path: path.to_path_buf(),
                    message: "engine ID must not be empty".to_string(),
                });
            }
            if !matches!(config, Json::Object(_)) {
                return Err(GameError::InvalidManifest {
                    path: path.to_path_buf(),
                    message: format!("engines.{} must be a JSON object", engine_id),
                });
            }
            engines.insert(engine_id.clone(), config.clone());
        }
    }
    Ok(GameManifest {
        is_manifest: true,
        manifest_dir,
        content,
        engines,
    })
}

pub(crate) fn confined_path(base: &Path, name: &str, action: &str) -> Result<PathBuf, String> {
    if name.is_empty() || name.contains('\0') || name.ends_with('/') || name.ends_with('\\') {
        return Err(format!("{} path \"{}\" is invalid", action, name));
    }
    if name.contains('\\') {
        return Err(format!(
            "{} path \"{}\" must stay inside the base directory",
            action, name
        ));
    }
    let relative = Path::new(name);
    if relative.is_absolute() {
        return Err(format!(
            "{} path \"{}\" must stay inside the base directory",
            action, name
        ));
    }
    let mut path = base.to_path_buf();
    let mut depth = 0usize;
    for component in relative.components() {
        match component {
            Component::Normal(part) => {
                path.push(part);
                depth += 1;
            }
            Component::CurDir
            | Component::ParentDir
            | Component::RootDir
            | Component::Prefix(_) => {
                return Err(format!(
                    "{} path \"{}\" must stay inside the base directory",
                    action, name
                ));
            }
        }
    }
    if depth == 0 {
        return Err(format!("{} path \"{}\" is invalid", action, name));
    }
    Ok(path)
}

pub(crate) fn check_existing_confinement(
    base: &Path,
    target: &Path,
    action: &str,
) -> Result<(), String> {
    let canonical_base = match fs::canonicalize(base) {
        Ok(path) => path,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(format!(
                "cannot resolve {} base directory \"{}\": {}",
                action,
                base.display(),
                error
            ));
        }
    };
    let mut ancestor = target;
    loop {
        match fs::symlink_metadata(ancestor) {
            Ok(metadata) => {
                let resolved = fs::canonicalize(ancestor).map_err(|error| {
                    if metadata.file_type().is_symlink() {
                        format!(
                            "{} path \"{}\" is an invalid or escaping symlink: {}",
                            action,
                            target.display(),
                            error
                        )
                    } else {
                        format!(
                            "cannot resolve {} path \"{}\": {}",
                            action,
                            target.display(),
                            error
                        )
                    }
                })?;
                if !resolved.starts_with(&canonical_base) {
                    return Err(format!(
                        "{} path \"{}\" resolves outside the base directory",
                        action,
                        target.display()
                    ));
                }
                return Ok(());
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let Some(parent) = ancestor.parent() else {
                    return Err(format!(
                        "{} path \"{}\" resolves outside the base directory",
                        action,
                        target.display()
                    ));
                };
                if parent == base {
                    return Ok(());
                }
                ancestor = parent;
            }
            Err(error) => {
                return Err(format!(
                    "cannot inspect {} path \"{}\": {}",
                    action,
                    target.display(),
                    error
                ));
            }
        }
    }
}

pub(crate) fn content_directory_basename(content: &Path, label: &str) -> Result<String, String> {
    let dir = if content.is_dir() {
        content
    } else {
        content.parent().ok_or_else(|| {
            format!(
                "cannot determine {} extension from content path \"{}\"",
                label,
                content.display()
            )
        })?
    };
    let name = dir.file_name().ok_or_else(|| {
        format!(
            "cannot determine {} extension from content path \"{}\"",
            label,
            content.display()
        )
    })?;
    let text = name.to_str().ok_or_else(|| {
        format!(
            "{} content directory name in \"{}\" is not valid UTF-8",
            label,
            content.display()
        )
    })?;
    if text.is_empty() {
        return Err(format!(
            "cannot determine {} extension from content path \"{}\"",
            label,
            content.display()
        ));
    }
    Ok(text.to_string())
}

fn parent_dir(path: &Path) -> PathBuf {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    }
}
