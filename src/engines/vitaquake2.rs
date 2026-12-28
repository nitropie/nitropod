//! vitaquake2 RetroArch core specialization (expansion flavor selection).

use crate::engines::flavor::select_flavor;
use crate::engines::{
    RetroarchCoreSpecialization, RetroarchSpecializationContext, RetroarchSpecializationOutput,
};
use crate::game::content_directory_basename;
use crate::handler::HandlerError;

pub(crate) struct Vitaquake2Specialization;

impl RetroarchCoreSpecialization for Vitaquake2Specialization {
    fn engine_id(&self) -> &'static str {
        "vitaquake2"
    }

    fn apply(
        &self,
        ctx: &RetroarchSpecializationContext<'_>,
        plan: &mut RetroarchSpecializationOutput,
    ) -> Result<(), HandlerError> {
        let engine_object = ctx
            .engine_config
            .as_object()
            .ok_or_else(|| HandlerError::config("engines.vitaquake2 must be a JSON object"))?;
        for key in engine_object.keys() {
            if key != "extension" {
                return Err(HandlerError::config(format!(
                    "engines.vitaquake2 has unknown field \"{}\"",
                    key
                )));
            }
        }
        let extension = match engine_object.get("extension") {
            Some(value) => {
                let text = value.as_str().ok_or_else(|| {
                    HandlerError::config("engines.vitaquake2.extension must be a string")
                })?;
                if text.is_empty() {
                    return Err(HandlerError::config(
                        "engines.vitaquake2.extension must not be empty",
                    ));
                }
                text.to_string()
            }
            None => content_directory_basename(ctx.content, "vitaquake2")
                .map_err(HandlerError::config)?,
        };
        let (flavor, libretro_directory) =
            select_flavor(ctx.core, "vitaquake2", "extension", &extension)?;
        plan.library_override = Some(flavor.library.clone());
        plan.libretro_directory_override = Some(libretro_directory);
        Ok(())
    }
}
