//! RetroArch handler composition.

use crate::document::{Action, OptionDef, RetroarchTemplate, SelectionValue, SetKeyTarget};
use crate::evaluation::EffectiveConfig;
use crate::handler::{Handler, HandlerError, LaunchFile, LaunchLink, LaunchPlan};
use crate::root::{Root, TemplateRef};

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

pub struct RetroarchHandler;

impl Handler for RetroarchHandler {
    fn compose(
        &self,
        root: &Root,
        template: TemplateRef<'_>,
        effective: &EffectiveConfig,
        content: &Path,
        launch_dir: &Path,
    ) -> Result<LaunchPlan, HandlerError> {
        let TemplateRef::Retroarch(template) = template else {
            return Err(HandlerError::config(
                "retroarch handler requires a retroarch template",
            ));
        };
        compose_retroarch(root, template, effective, content, launch_dir)
    }
}

fn compose_retroarch(
    root: &Root,
    template: &RetroarchTemplate,
    effective: &EffectiveConfig,
    content: &Path,
    launch_dir: &Path,
) -> Result<LaunchPlan, HandlerError> {
    if content.as_os_str().is_empty() {
        return Err(HandlerError::config("content path must not be empty"));
    }
    let distribution_selection = effective.distribution.as_ref().ok_or_else(|| {
        HandlerError::config("effective configuration has no selected distribution")
    })?;
    let distribution = root
        .distributions
        .get(&(
            distribution_selection.name.clone(),
            distribution_selection.release.clone(),
        ))
        .ok_or_else(|| {
            HandlerError::config(format!(
                "selected distribution \"{}@{}\" is missing from the catalog",
                distribution_selection.name, distribution_selection.release
            ))
        })?;
    let core_selection = effective
        .core
        .as_ref()
        .ok_or_else(|| HandlerError::config("effective configuration has no selected core"))?;
    let core = root
        .cores
        .get(&(core_selection.name.clone(), core_selection.release.clone()))
        .ok_or_else(|| {
            HandlerError::config(format!(
                "selected core \"{}@{}\" is missing from the catalog",
                core_selection.name, core_selection.release
            ))
        })?;

    let mut retroarch_config = fs::read_to_string(&distribution.base_config).map_err(|error| {
        HandlerError::io(format!(
            "cannot read base retroarch config \"{}\": {}",
            distribution.base_config, error
        ))
    })?;
    let mut core_options_config = String::new();
    let config_definitions: BTreeMap<&str, &OptionDef> = distribution
        .config
        .iter()
        .map(|definition| (definition.key.as_str(), definition))
        .collect();
    let core_definitions: BTreeMap<&str, &OptionDef> = core
        .options
        .iter()
        .map(|definition| (definition.key.as_str(), definition))
        .collect();
    let apply_backed = |definitions: &BTreeMap<&str, &OptionDef>, key: &str| {
        definitions
            .get(key)
            .is_some_and(|definition| definition.apply.is_some())
    };

    for (key, value) in &template.config.fixed {
        if apply_backed(&config_definitions, key) {
            continue;
        }
        set_config_key(&mut retroarch_config, key, value)?;
    }
    for key in &template.config.exposed {
        if apply_backed(&config_definitions, key) {
            continue;
        }
        let path = format!("config.{}", key);
        if let Some(value) = option_value(effective, &path)? {
            set_config_key(&mut retroarch_config, key, &value)?;
        }
    }

    if let Some(exposure) = template.cores.per_core.get(&core.name) {
        for (key, value) in &exposure.fixed {
            if apply_backed(&core_definitions, key) {
                continue;
            }
            set_config_key(&mut core_options_config, key, value)?;
        }
        for key in &exposure.exposed {
            if apply_backed(&core_definitions, key) {
                continue;
            }
            let path = format!("coreOptions.{}.{}", core.name, key);
            if let Some(value) = option_value(effective, &path)? {
                set_config_key(&mut core_options_config, key, &value)?;
            }
        }
    }

    let mut content_argument = content.to_string_lossy().into_owned();
    let mut extra_args = Vec::new();
    let mut action_files = Vec::new();
    let mut action_links = Vec::new();
    let mut definition_values = Vec::new();
    for definition in &distribution.config {
        let path = format!("config.{}", definition.key);
        if let Some(value) = option_value(effective, &path)? {
            definition_values.push((definition, value));
        }
    }
    for definition in &core.options {
        let path = format!("coreOptions.{}.{}", core.name, definition.key);
        if let Some(value) = option_value(effective, &path)? {
            definition_values.push((definition, value));
        }
    }
    for (definition, value) in definition_values {
        let Some(actions) = definition.apply.as_ref().and_then(|map| map.get(&value)) else {
            continue;
        };
        for action in actions {
            apply_action(
                action,
                launch_dir,
                content,
                &mut content_argument,
                &mut extra_args,
                &mut retroarch_config,
                &mut core_options_config,
                &mut action_files,
                &mut action_links,
            )?;
        }
    }

    let retroarch_config_path = launch_dir.join("retroarch.cfg");
    let core_options_path = launch_dir.join("core_options.cfg");
    let mut links: Vec<LaunchLink> = Vec::new();
    for slot in &template.system_files {
        let path = format!("systemFiles.{}", slot.slot);
        match effective.values.get(&path) {
            Some(SelectionValue::Value(id)) => {
                let file = root.system_file(id).ok_or_else(|| {
                    HandlerError::config(format!(
                        "system file \"{}\" for slot \"{}\" is missing from the catalog",
                        id, slot.slot
                    ))
                })?;
                let link_path = confined_path(
                    &launch_dir.join("system"),
                    &slot.link_name,
                    "system file link",
                )?;
                if links.iter().any(|link| link.path == link_path) {
                    return Err(HandlerError::config(format!(
                        "system file link \"{}\" collides with another launch path",
                        slot.link_name
                    )));
                }
                links.push(LaunchLink {
                    path: link_path,
                    catalog_path: PathBuf::from(&file.path),
                });
            }
            Some(SelectionValue::Null) => {
                if slot.required {
                    return Err(HandlerError::config(format!(
                        "required system file slot \"{}\" is not selected",
                        slot.slot
                    )));
                }
            }
            None => {
                return Err(HandlerError::config(format!(
                    "system file slot \"{}\" has no effective value",
                    slot.slot
                )));
            }
        }
    }
    if !links.is_empty() {
        let system_directory = launch_dir.join("system");
        set_config_key(
            &mut retroarch_config,
            "system_directory",
            &system_directory.to_string_lossy(),
        )?;
    }
    set_config_key(
        &mut retroarch_config,
        "core_options_path",
        &core_options_path.to_string_lossy(),
    )?;

    let mut files = vec![
        LaunchFile {
            path: retroarch_config_path.clone(),
            content: retroarch_config.into_bytes(),
            mode: Some(0o644),
        },
        LaunchFile {
            path: core_options_path.clone(),
            content: core_options_config.into_bytes(),
            mode: Some(0o644),
        },
    ];
    for link in action_links {
        if links.iter().any(|existing| existing.path == link.path)
            || files.iter().any(|file| file.path == link.path)
        {
            return Err(HandlerError::config(format!(
                "content link \"{}\" collides with another launch path",
                link.path.display()
            )));
        }
        links.push(link);
    }
    for file in action_files {
        if files.iter().any(|existing| existing.path == file.path)
            || links.iter().any(|link| link.path == file.path)
        {
            return Err(HandlerError::config(format!(
                "written file \"{}\" collides with another launch path",
                file.path.display()
            )));
        }
        files.push(file);
    }

    let mut args = vec![
        "-L".to_string(),
        core.library.clone(),
        "--config".to_string(),
        retroarch_config_path.to_string_lossy().into_owned(),
    ];
    args.extend(extra_args);
    args.push(content_argument);
    Ok(LaunchPlan {
        program: distribution.exec.clone(),
        args,
        rom: None,
        prefix_args: Vec::new(),
        files,
        links,
    })
}

fn option_value(effective: &EffectiveConfig, path: &str) -> Result<Option<String>, HandlerError> {
    match effective.values.get(path) {
        None => Ok(None),
        Some(SelectionValue::Value(value)) => Ok(Some(value.clone())),
        Some(SelectionValue::Null) => Err(HandlerError::config(format!(
            "option \"{}\" has no value",
            path
        ))),
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_action(
    action: &Action,
    launch_dir: &Path,
    content: &Path,
    content_argument: &mut String,
    extra_args: &mut Vec<String>,
    retroarch_config: &mut String,
    core_options_config: &mut String,
    action_files: &mut Vec<LaunchFile>,
    action_links: &mut Vec<LaunchLink>,
) -> Result<(), HandlerError> {
    match action {
        Action::ContentSuffix { suffix } => {
            if suffix.is_empty() || suffix.contains(['\0', '\n', '\r']) {
                return Err(HandlerError::config(
                    "contentSuffix action has an invalid suffix",
                ));
            }
            content_argument.push_str(suffix);
        }
        Action::AddArgs { args } => {
            for argument in args {
                if argument.contains('\0') {
                    return Err(HandlerError::config(
                        "addArgs action contains an invalid argument",
                    ));
                }
            }
            extra_args.extend(args.iter().cloned());
        }
        Action::LinkContent { name } => {
            let path = confined_path(launch_dir, name, "linkContent")?;
            let source = resolve_content_source(content)?;
            action_links.push(LaunchLink {
                path,
                catalog_path: source,
            });
        }
        Action::WriteFile { name, template } => {
            let path = confined_path(launch_dir, name, "writeFile")?;
            action_files.push(LaunchFile {
                path,
                content: template.as_bytes().to_vec(),
                mode: Some(0o644),
            });
        }
        Action::SetKey { target, key, value } => match target {
            SetKeyTarget::Retroarch => set_config_key(retroarch_config, key, value)?,
            SetKeyTarget::Core => set_config_key(core_options_config, key, value)?,
        },
        Action::WrapWith { tool } => {
            return Err(HandlerError::config(format!(
                "wrapWith tool \"{}\" is not supported by the retroarch handler",
                tool
            )));
        }
    }
    Ok(())
}

fn resolve_content_source(content: &Path) -> Result<PathBuf, HandlerError> {
    if content.is_absolute() {
        return Ok(content.to_path_buf());
    }
    std::env::current_dir()
        .map(|cwd| cwd.join(content))
        .map_err(|error| {
            HandlerError::io(format!(
                "cannot resolve content path \"{}\": {}",
                content.display(),
                error
            ))
        })
}

fn confined_path(base: &Path, name: &str, action: &str) -> Result<PathBuf, HandlerError> {
    if name.is_empty() || name.ends_with('/') || name.ends_with('\\') {
        return Err(HandlerError::config(format!(
            "{} path \"{}\" is invalid",
            action, name
        )));
    }
    let relative = Path::new(name);
    if relative.is_absolute() {
        return Err(HandlerError::config(format!(
            "{} path \"{}\" must stay inside the launch directory",
            action, name
        )));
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
                return Err(HandlerError::config(format!(
                    "{} path \"{}\" must stay inside the launch directory",
                    action, name
                )));
            }
        }
    }
    if depth == 0 {
        return Err(HandlerError::config(format!(
            "{} path \"{}\" is invalid",
            action, name
        )));
    }
    Ok(path)
}

fn validate_config_key(key: &str) -> Result<(), HandlerError> {
    if key.is_empty() || key.contains(['\0', '\n', '\r', '=']) || key.trim().is_empty() {
        return Err(HandlerError::config(format!(
            "config key \"{}\" is invalid",
            key
        )));
    }
    Ok(())
}

fn validate_config_value(value: &str) -> Result<(), HandlerError> {
    if value.contains(['\0', '\n', '\r']) {
        return Err(HandlerError::config(
            "config value contains an invalid control character",
        ));
    }
    Ok(())
}

fn set_config_key(content: &mut String, key: &str, value: &str) -> Result<(), HandlerError> {
    validate_config_key(key)?;
    validate_config_value(value)?;
    let replacement = format!("{key} = \"{value}\"");
    let mut lines: Vec<String> = if content.is_empty() {
        Vec::new()
    } else if content.ends_with('\n') {
        content[..content.len() - 1]
            .split('\n')
            .map(str::to_string)
            .collect()
    } else {
        content.split('\n').map(str::to_string).collect()
    };
    let mut replaced = false;
    for line in &mut lines {
        let trimmed = line.trim();
        if trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some((left, _right)) = line.split_once('=') {
            if left.trim() == key {
                *line = replacement.clone();
                replaced = true;
                break;
            }
        }
    }
    if !replaced {
        lines.push(replacement);
    }
    let mut updated = lines.join("\n");
    updated.push('\n');
    *content = updated;
    Ok(())
}
