//! vitaquake2 RetroArch core specialization (expansion flavor selection).

use crate::engines::{
    RetroarchCoreSpecialization, RetroarchSpecializationContext, RetroarchSpecializationOutput,
};
use crate::handler::HandlerError;

use std::path::Path;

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
            None => content_directory_basename(ctx.content)?,
        };
        let flavors = ctx.core.flavors.as_ref().ok_or_else(|| {
            HandlerError::config(format!(
                "core \"{}\" has no flavors configured for vitaquake2 extension \"{}\"",
                ctx.core.name, extension
            ))
        })?;
        let Some(flavor) = flavors.get(&extension) else {
            let known = flavors
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            return Err(HandlerError::config(format!(
                "unknown vitaquake2 extension \"{}\"; known flavors: {}",
                extension, known
            )));
        };
        let libretro_directory = match &flavor.libretro_directory {
            Some(directory) => directory.clone(),
            None => library_parent_directory(&extension, &flavor.library)?,
        };
        plan.library_override = Some(flavor.library.clone());
        plan.libretro_directory_override = Some(libretro_directory);
        Ok(())
    }
}

fn content_directory_basename(content: &Path) -> Result<String, HandlerError> {
    let dir = if content.is_dir() {
        content
    } else {
        content.parent().ok_or_else(|| {
            HandlerError::config(format!(
                "cannot determine vitaquake2 extension from content path \"{}\"",
                content.display()
            ))
        })?
    };
    let name = dir.file_name().ok_or_else(|| {
        HandlerError::config(format!(
            "cannot determine vitaquake2 extension from content path \"{}\"",
            content.display()
        ))
    })?;
    let text = name.to_str().ok_or_else(|| {
        HandlerError::config(format!(
            "vitaquake2 content directory name in \"{}\" is not valid UTF-8",
            content.display()
        ))
    })?;
    if text.is_empty() {
        return Err(HandlerError::config(format!(
            "cannot determine vitaquake2 extension from content path \"{}\"",
            content.display()
        )));
    }
    Ok(text.to_string())
}

fn library_parent_directory(extension: &str, library: &str) -> Result<String, HandlerError> {
    let parent = Path::new(library)
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .ok_or_else(|| {
            HandlerError::config(format!(
                "vitaquake2 flavor \"{}\" library \"{}\" has no parent directory for libretro_directory",
                extension, library
            ))
        })?;
    parent.to_str().map(str::to_string).ok_or_else(|| {
        HandlerError::config(format!(
            "vitaquake2 flavor \"{}\" library path is not valid UTF-8",
            extension
        ))
    })
}
