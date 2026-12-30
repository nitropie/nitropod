//! Shared RetroArch core flavor selection.

use crate::plugin::HandlerError;
use crate::plugins::retroarch::{CoreFlavor, RetroarchCore};

use std::path::Path;

pub(crate) fn select_flavor<'a>(
    core: &'a RetroarchCore,
    engine_id: &str,
    selector_name: &str,
    selector: &str,
) -> Result<(&'a CoreFlavor, String), HandlerError> {
    let flavors = core.flavors.as_ref().ok_or_else(|| {
        HandlerError::config(format!(
            "core \"{}\" has no flavors configured for {} {} \"{}\"",
            core.name, engine_id, selector_name, selector
        ))
    })?;
    let Some(flavor) = flavors.get(selector) else {
        let known = flavors
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        return Err(HandlerError::config(format!(
            "unknown {} {} \"{}\"; known flavors: {}",
            engine_id, selector_name, selector, known
        )));
    };
    let libretro_directory = match &flavor.libretro_directory {
        Some(directory) => directory.clone(),
        None => library_parent_directory(engine_id, selector, &flavor.library)?,
    };
    Ok((flavor, libretro_directory))
}

fn library_parent_directory(
    engine_id: &str,
    selector: &str,
    library: &str,
) -> Result<String, HandlerError> {
    let parent = Path::new(library)
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .ok_or_else(|| {
            HandlerError::config(format!(
                "{} flavor \"{}\" library \"{}\" has no parent directory for libretro_directory",
                engine_id, selector, library
            ))
        })?;
    parent.to_str().map(str::to_string).ok_or_else(|| {
        HandlerError::config(format!(
            "{} flavor \"{}\" library path is not valid UTF-8",
            engine_id, selector
        ))
    })
}
