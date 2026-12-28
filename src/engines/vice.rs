//! vice RetroArch core specialization (machine flavor selection).

use crate::engines::flavor::select_flavor;
use crate::engines::{
    RetroarchCoreSpecialization, RetroarchSpecializationContext, RetroarchSpecializationOutput,
};
use crate::handler::HandlerError;
use crate::json::Json;

const DEFAULT_MACHINE: &str = "x64";

pub(crate) struct ViceSpecialization;

impl RetroarchCoreSpecialization for ViceSpecialization {
    fn engine_id(&self) -> &'static str {
        "vice"
    }

    fn apply(
        &self,
        ctx: &RetroarchSpecializationContext<'_>,
        plan: &mut RetroarchSpecializationOutput,
    ) -> Result<(), HandlerError> {
        let manifest_machine = engine_machine(ctx.engine_config)?;
        let option_path = format!("coreOptions.{}.nitropod_vice_machine", ctx.core.name);
        let machine = explicit_machine(ctx.effective.text(&option_path))
            .or(manifest_machine)
            .unwrap_or(DEFAULT_MACHINE);
        let (flavor, libretro_directory) = select_flavor(ctx.core, "vice", "machine", machine)?;
        plan.library_override = Some(flavor.library.clone());
        plan.libretro_directory_override = Some(libretro_directory);
        Ok(())
    }
}

fn engine_machine(engine_config: &Json) -> Result<Option<&str>, HandlerError> {
    let engine_object = engine_config
        .as_object()
        .ok_or_else(|| HandlerError::config("engines.vice must be a JSON object"))?;
    for key in engine_object.keys() {
        if key != "machine" {
            return Err(HandlerError::config(format!(
                "engines.vice has unknown field \"{}\"",
                key
            )));
        }
    }
    match engine_object.get("machine") {
        None => Ok(None),
        Some(value) => {
            let text = value
                .as_str()
                .ok_or_else(|| HandlerError::config("engines.vice.machine must be a string"))?;
            if text.is_empty() {
                return Err(HandlerError::config(
                    "engines.vice.machine must not be empty",
                ));
            }
            Ok(Some(text))
        }
    }
}

fn explicit_machine(option: Option<&str>) -> Option<&str> {
    option.filter(|value| *value != "auto")
}
