//! Generic handler composition.

use crate::document::{
    Action, GenericExecutable, GenericTemplate, SelectionValue, StdinPolicy, Tool,
};
use crate::plugin::{CatalogView, EffectiveConfig, Handler, HandlerError, LaunchPlan};
use crate::root::TemplateRef;

use std::collections::BTreeMap;
use std::path::Path;

pub struct GenericHandler;

impl<'a> Handler<TemplateRef<'a>> for GenericHandler {
    fn compose(
        &self,
        catalog: &dyn CatalogView,
        template: TemplateRef<'a>,
        effective: &EffectiveConfig,
        content: &Path,
        _launch_dir: &Path,
    ) -> Result<LaunchPlan, HandlerError> {
        let TemplateRef::Generic(template) = template else {
            return Err(HandlerError::config(
                "generic handler requires a generic template",
            ));
        };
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
    let mut program = executable.exec.clone();
    let mut prefix_args = Vec::new();
    for (name, option) in &template.options {
        let path = format!("options.{}", name);
        let value = match effective.values.get(&path) {
            Some(SelectionValue::Value(value)) => value.as_str(),
            Some(SelectionValue::Null) => {
                return Err(HandlerError::config(format!(
                    "option \"{}\" has no value",
                    path
                )))
            }
            None => option.default.as_str(),
        };
        let Some(actions) = option.apply.as_ref().and_then(|map| map.get(value)) else {
            continue;
        };
        for action in actions {
            match action {
                Action::WrapWith { tool } => {
                    let resolved = catalog
                        .resolve::<Tool>(&tool.to_string())
                        .map_err(|error| {
                            HandlerError::config(format!(
                                "required tool \"{}\" is unavailable: {}",
                                tool, error
                            ))
                        })?;
                    prefix_args.insert(0, program);
                    program = resolved.exec.clone();
                }
                _ => {
                    return Err(HandlerError::config(format!(
                        "generic handler does not support this action on option \"{}\"",
                        path
                    )))
                }
            }
        }
    }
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
    })
}
