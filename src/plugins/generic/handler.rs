//! Generic handler composition.

use super::{GenericExecutable, GenericTemplate};
use crate::document::StdinPolicy;
use crate::plugin::{CatalogView, EffectiveConfig, Handler, HandlerError, LaunchPlan};
use crate::standalone::apply_wrap_with_actions;

use std::collections::BTreeMap;
use std::path::Path;

pub(crate) struct GenericComposer;

impl<'a> Handler<&'a GenericTemplate> for GenericComposer {
    fn compose(
        &self,
        catalog: &dyn CatalogView,
        template: &'a GenericTemplate,
        effective: &EffectiveConfig,
        content: &Path,
        _launch_dir: &Path,
    ) -> Result<LaunchPlan, HandlerError> {
        compose_generic(catalog, template, effective, content)
    }
}

fn compose_generic(
    catalog: &dyn CatalogView,
    template: &GenericTemplate,
    effective: &EffectiveConfig,
    content: &Path,
) -> Result<LaunchPlan, HandlerError> {
    if content.as_os_str().is_empty() {
        return Err(HandlerError::config("content path must not be empty"));
    }
    let executable_selection = effective.executable.as_ref().ok_or_else(|| {
        HandlerError::config("effective configuration has no selected executable")
    })?;
    let executable = catalog
        .resolve::<GenericExecutable>(&executable_selection.reference)
        .map_err(|error| {
            HandlerError::config(format!(
                "cannot resolve selected executable \"{}\": {}",
                executable_selection.reference, error
            ))
        })?;
    let (program, prefix_args, notes) = apply_wrap_with_actions(
        catalog,
        &template.options,
        effective,
        executable.exec.clone(),
        "generic",
    )?;
    Ok(LaunchPlan {
        program,
        args: template.args.clone(),
        rom: Some(content.to_path_buf()),
        prefix_args,
        files: Vec::new(),
        links: Vec::new(),
        stdin: StdinPolicy::Inherit,
        env: BTreeMap::new(),
        ensure_dirs: Vec::new(),
        working_dir: None,
        notes,
    })
}
