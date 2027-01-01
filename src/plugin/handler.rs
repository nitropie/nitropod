//! Handler seam for composing a launch plan from a validated effective configuration.

use super::{CatalogView, EffectiveConfig};
use crate::document::StdinPolicy;
use crate::game::GameManifest;

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchFile {
    pub path: PathBuf,
    pub content: Vec<u8>,
    pub mode: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchLink {
    pub path: PathBuf,
    pub catalog_path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchPlan {
    pub program: String,
    pub args: Vec<String>,
    pub rom: Option<PathBuf>,
    pub prefix_args: Vec<String>,
    pub files: Vec<LaunchFile>,
    pub links: Vec<LaunchLink>,
    pub stdin: StdinPolicy,
    pub env: BTreeMap<String, String>,
    pub ensure_dirs: Vec<PathBuf>,
    /// Working directory for the launched process, relative to the launch
    /// directory. `None` keeps the current working directory of nitropod.
    pub working_dir: Option<PathBuf>,
    /// Non-fatal notes to print on stderr before launching.
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HandlerError {
    Config { message: String },
    Io { message: String },
}

impl HandlerError {
    pub fn config(message: impl Into<String>) -> Self {
        HandlerError::Config {
            message: message.into(),
        }
    }

    pub fn io(message: impl Into<String>) -> Self {
        HandlerError::Io {
            message: message.into(),
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            HandlerError::Config { .. } => "config_error",
            HandlerError::Io { .. } => "io_error",
        }
    }
}

impl fmt::Display for HandlerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HandlerError::Config { message } | HandlerError::Io { message } => {
                formatter.write_str(message)
            }
        }
    }
}

impl std::error::Error for HandlerError {}

pub trait Handler<T> {
    fn compose(
        &self,
        catalog: &dyn CatalogView,
        template: T,
        effective: &EffectiveConfig,
        content: &Path,
        launch_dir: &Path,
    ) -> Result<LaunchPlan, HandlerError>;

    fn compose_for_game(
        &self,
        catalog: &dyn CatalogView,
        template: T,
        effective: &EffectiveConfig,
        game: &GameManifest,
        launch_dir: &Path,
    ) -> Result<LaunchPlan, HandlerError> {
        self.compose(catalog, template, effective, &game.content, launch_dir)
    }
}
