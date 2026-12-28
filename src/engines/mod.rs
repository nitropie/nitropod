//! Core specialization trait and registry for RetroArch launches.

use crate::document::RetroarchCore;
use crate::evaluation::EffectiveConfig;
use crate::handler::{HandlerError, LaunchFile, LaunchLink};
use crate::json::Json;

use std::collections::BTreeMap;
use std::path::Path;

mod flavor;
mod prboom;
mod vice;
mod vitaquake2;

pub struct RetroarchSpecializationContext<'a> {
    pub core: &'a RetroarchCore,
    pub content: &'a Path,
    pub manifest_dir: &'a Path,
    pub engine_config: &'a Json,
    pub launch_dir: &'a Path,
    pub effective: &'a EffectiveConfig,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RetroarchSpecializationOutput {
    pub library_override: Option<String>,
    pub libretro_directory_override: Option<String>,
    pub files: Vec<LaunchFile>,
    pub links: Vec<LaunchLink>,
    pub retroarch_keys: Vec<(String, String)>,
    pub ensure_system_directory: bool,
}

pub trait RetroarchCoreSpecialization {
    fn engine_id(&self) -> &'static str;

    fn apply(
        &self,
        ctx: &RetroarchSpecializationContext<'_>,
        plan: &mut RetroarchSpecializationOutput,
    ) -> Result<(), HandlerError>;
}

#[derive(Default)]
pub struct RetroarchSpecializationRegistry<'a> {
    specializations: BTreeMap<&'static str, &'a dyn RetroarchCoreSpecialization>,
}

impl<'a> RetroarchSpecializationRegistry<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, specialization: &'a dyn RetroarchCoreSpecialization) {
        self.specializations
            .insert(specialization.engine_id(), specialization);
    }

    pub fn get(&self, engine_id: &str) -> Option<&'a dyn RetroarchCoreSpecialization> {
        self.specializations.get(engine_id).copied()
    }
}

pub fn default_registry() -> RetroarchSpecializationRegistry<'static> {
    let mut registry = RetroarchSpecializationRegistry::new();
    registry.register(&prboom::PrboomSpecialization);
    registry.register(&vice::ViceSpecialization);
    registry.register(&vitaquake2::Vitaquake2Specialization);
    registry
}
