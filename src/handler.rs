//! Handler seam for composing a launch plan from a validated effective configuration.

use crate::document::StdinPolicy;
use crate::evaluation::EffectiveConfig;
use crate::game::GameManifest;
use crate::root::{Root, TemplateRef};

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

pub trait Handler {
    fn compose(
        &self,
        root: &Root,
        template: TemplateRef<'_>,
        effective: &EffectiveConfig,
        content: &Path,
        launch_dir: &Path,
    ) -> Result<LaunchPlan, HandlerError>;

    fn compose_for_game(
        &self,
        root: &Root,
        template: TemplateRef<'_>,
        effective: &EffectiveConfig,
        game: &GameManifest,
        launch_dir: &Path,
    ) -> Result<LaunchPlan, HandlerError> {
        self.compose(root, template, effective, &game.content, launch_dir)
    }
}

pub fn handler_for(template: TemplateRef<'_>) -> &'static dyn Handler {
    match template {
        TemplateRef::Retroarch(_) => &crate::retroarch::RetroarchHandler,
        TemplateRef::Generic(_) => &crate::generic::GenericHandler,
        TemplateRef::Yquake2(_) => &crate::yquake2::Yquake2Handler,
        TemplateRef::Ioquake3(_) => &crate::ioquake3::Ioquake3Handler,
    }
}
