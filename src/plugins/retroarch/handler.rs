//! RetroArch handler composition.

use super::cores::{
    self, RetroarchSpecializationContext, RetroarchSpecializationOutput,
    RetroarchSpecializationRegistry,
};
use super::display::apply_display_keys;
use super::{
    ExposureKind, ResolvedCoreExposure, RetroarchCore, RetroarchDistribution, RetroarchTemplate,
};
use crate::document::{Action, OptionDef, SelectionValue};
use crate::game::{confined_path, load_game_manifest, GameManifest};
use crate::json::Json;
use crate::plugin::{
    CatalogView, EffectiveConfig, Handler, HandlerError, LaunchFile, LaunchLink, LaunchPlan,
};

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::config_layout::set_config_key;

const SET_KEY_TARGET_RETROARCH: &str = "retroarch";
const SET_KEY_TARGET_CORE: &str = "core";

const RETROARCH_GAME_CONFIG_ALLOWLIST: [&str; 4] = [
    "sort_savefiles_enable",
    "sort_savestates_enable",
    "sort_savefiles_by_content_enable",
    "sort_savestates_by_content_enable",
];

pub(crate) struct RetroarchComposer;

impl<'a> Handler<&'a RetroarchTemplate> for RetroarchComposer {
    fn compose(
        &self,
        catalog: &dyn CatalogView,
        template: &'a RetroarchTemplate,
        effective: &EffectiveConfig,
        content: &Path,
        launch_dir: &Path,
    ) -> Result<LaunchPlan, HandlerError> {
        let game =
            load_game_manifest(content).map_err(|error| HandlerError::config(error.to_string()))?;
        self.compose_for_game(catalog, template, effective, &game, launch_dir)
    }

    fn compose_for_game(
        &self,
        catalog: &dyn CatalogView,
        template: &'a RetroarchTemplate,
        effective: &EffectiveConfig,
        game: &GameManifest,
        launch_dir: &Path,
    ) -> Result<LaunchPlan, HandlerError> {
        let registry = cores::default_registry();
        compose_retroarch_with_registry(catalog, template, effective, game, launch_dir, &registry)
    }
}

pub(crate) fn compose_retroarch_with_registry(
    catalog: &dyn CatalogView,
    template: &RetroarchTemplate,
    effective: &EffectiveConfig,
    game: &GameManifest,
    launch_dir: &Path,
    registry: &RetroarchSpecializationRegistry<'_>,
) -> Result<LaunchPlan, HandlerError> {
    let content = game.content.as_path();
    if content.as_os_str().is_empty() {
        return Err(HandlerError::config("content path must not be empty"));
    }
    let distribution_selection = effective.distribution.as_ref().ok_or_else(|| {
        HandlerError::config("effective configuration has no selected distribution")
    })?;
    let distribution = catalog
        .entry::<RetroarchDistribution>(
            &distribution_selection.name,
            &distribution_selection.release,
        )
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
    let core = catalog
        .entry::<RetroarchCore>(&core_selection.name, &core_selection.release)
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
    let post_include_keys = distribution
        .config_placement
        .as_ref()
        .map(|placement| placement.post_include_keys.as_slice());
    let mut core_options_config = String::new();
    apply_configured_keys(
        template,
        distribution,
        core,
        effective,
        &mut retroarch_config,
        &mut core_options_config,
        post_include_keys,
    )?;

    let mut content_argument = content.to_string_lossy().into_owned();
    let mut extra_args = Vec::new();
    let mut action_files = Vec::new();
    let mut action_links = Vec::new();
    apply_definition_actions(
        distribution,
        core,
        effective,
        launch_dir,
        content,
        &mut content_argument,
        &mut extra_args,
        &mut retroarch_config,
        &mut core_options_config,
        &mut action_files,
        &mut action_links,
        post_include_keys,
    )?;

    apply_display_keys(
        &mut retroarch_config,
        effective.display.as_ref(),
        post_include_keys,
    )?;

    let retroarch_config_path = launch_dir.join("retroarch.cfg");
    let core_options_path = launch_dir.join("core_options.cfg");
    let links = resolve_system_file_links(catalog, template, effective, launch_dir)?;
    let specialization = apply_specialization(registry, core, game, effective, launch_dir)?;
    finalize_retroarch_config(
        &mut retroarch_config,
        &core_options_path,
        &links,
        &specialization,
        game,
        post_include_keys,
        launch_dir,
    )?;
    assemble_launch_plan(
        distribution,
        core,
        template,
        retroarch_config_path,
        core_options_path,
        retroarch_config,
        core_options_config,
        links,
        action_links,
        action_files,
        specialization,
        extra_args,
        content_argument,
    )
}

fn apply_configured_keys(
    template: &RetroarchTemplate,
    distribution: &RetroarchDistribution,
    core: &RetroarchCore,
    effective: &EffectiveConfig,
    retroarch_config: &mut String,
    core_options_config: &mut String,
    post_include_keys: Option<&[String]>,
) -> Result<(), HandlerError> {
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
        set_config_key(retroarch_config, key, value, post_include_keys)?;
    }
    for key in &template.config.exposed {
        if apply_backed(&config_definitions, key) {
            continue;
        }
        let path = format!("config.{}", key);
        if let Some(value) = option_value(effective, &path)? {
            set_config_key(retroarch_config, key, &value, post_include_keys)?;
        }
    }
    if let Some(exposure) = template.cores.per_core.get(&core.name) {
        let mut leading: BTreeMap<&str, String> = BTreeMap::new();
        for (key, value) in &exposure.fixed {
            if apply_backed(&core_definitions, key) {
                continue;
            }
            leading.insert(key.as_str(), value.clone());
        }
        let resolved = ResolvedCoreExposure::new(exposure, core);
        let mut explicit: Vec<(&str, String)> = Vec::new();
        let mut trailing: Vec<(&str, String)> = Vec::new();
        for entry in resolved.entries() {
            let Some(definition) = core_definitions.get(entry.key) else {
                continue;
            };
            if definition.apply.is_some() {
                continue;
            }
            let path = format!("coreOptions.{}.{}", core.name, entry.key);
            let Some(value) = option_value(effective, &path)? else {
                continue;
            };
            if entry.kind == ExposureKind::Explicit {
                explicit.push((entry.key, value));
            } else if entry.has_template_default {
                leading.insert(entry.key, value);
            } else if value != definition.default {
                trailing.push((entry.key, value));
            }
        }
        for (key, value) in leading {
            set_config_key(core_options_config, key, &value, None)?;
        }
        for (key, value) in explicit.into_iter().chain(trailing) {
            set_config_key(core_options_config, key, &value, None)?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn apply_definition_actions(
    distribution: &RetroarchDistribution,
    core: &RetroarchCore,
    effective: &EffectiveConfig,
    launch_dir: &Path,
    content: &Path,
    content_argument: &mut String,
    extra_args: &mut Vec<String>,
    retroarch_config: &mut String,
    core_options_config: &mut String,
    action_files: &mut Vec<LaunchFile>,
    action_links: &mut Vec<LaunchLink>,
    post_include_keys: Option<&[String]>,
) -> Result<(), HandlerError> {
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
                content_argument,
                extra_args,
                retroarch_config,
                core_options_config,
                action_files,
                action_links,
                post_include_keys,
            )?;
        }
    }
    Ok(())
}

fn resolve_system_file_links(
    catalog: &dyn CatalogView,
    template: &RetroarchTemplate,
    effective: &EffectiveConfig,
    launch_dir: &Path,
) -> Result<Vec<LaunchLink>, HandlerError> {
    let mut links: Vec<LaunchLink> = Vec::new();
    for slot in &template.system_files {
        let path = format!("systemFiles.{}", slot.slot);
        match effective.values.get(&path) {
            Some(SelectionValue::Value(id)) => {
                let file = catalog.system_file(id).ok_or_else(|| {
                    HandlerError::config(format!(
                        "system file \"{}\" for slot \"{}\" is missing from the catalog",
                        id, slot.slot
                    ))
                })?;
                let link_path = confined_path(
                    &launch_dir.join("system"),
                    &slot.link_name,
                    "system file link",
                )
                .map_err(HandlerError::config)?;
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
    Ok(links)
}

fn finalize_retroarch_config(
    retroarch_config: &mut String,
    core_options_path: &Path,
    links: &[LaunchLink],
    specialization: &RetroarchSpecializationOutput,
    game: &GameManifest,
    post_include_keys: Option<&[String]>,
    launch_dir: &Path,
) -> Result<(), HandlerError> {
    for (key, value) in &specialization.retroarch_keys {
        set_config_key(retroarch_config, key, value, post_include_keys)?;
    }
    if let Some(libretro_directory) = &specialization.libretro_directory_override {
        set_config_key(
            retroarch_config,
            "libretro_directory",
            libretro_directory,
            post_include_keys,
        )?;
    }
    if !links.is_empty() || specialization.ensure_system_directory {
        let system_directory = launch_dir.join("system");
        set_config_key(
            retroarch_config,
            "system_directory",
            &system_directory.to_string_lossy(),
            post_include_keys,
        )?;
    }
    set_config_key(
        retroarch_config,
        "core_options_path",
        &core_options_path.to_string_lossy(),
        post_include_keys,
    )?;
    apply_retroarch_game_config(&game.engines, retroarch_config, post_include_keys)
}

#[allow(clippy::too_many_arguments)]
fn assemble_launch_plan(
    distribution: &RetroarchDistribution,
    core: &RetroarchCore,
    template: &RetroarchTemplate,
    retroarch_config_path: PathBuf,
    core_options_path: PathBuf,
    retroarch_config: String,
    core_options_config: String,
    mut links: Vec<LaunchLink>,
    action_links: Vec<LaunchLink>,
    action_files: Vec<LaunchFile>,
    specialization: RetroarchSpecializationOutput,
    extra_args: Vec<String>,
    content_argument: String,
) -> Result<LaunchPlan, HandlerError> {
    let mut files = vec![
        LaunchFile {
            path: retroarch_config_path.clone(),
            content: retroarch_config.into_bytes(),
            mode: Some(0o644),
        },
        LaunchFile {
            path: core_options_path,
            content: core_options_config.into_bytes(),
            mode: Some(0o644),
        },
    ];
    for link in action_links {
        push_unique_link(&mut links, &files, link, "content link")?;
    }
    for link in specialization.links {
        push_unique_link(&mut links, &files, link, "specialization link")?;
    }
    for file in action_files {
        push_unique_file(&mut files, &links, file, "written file")?;
    }
    for file in specialization.files {
        push_unique_file(&mut files, &links, file, "specialization file")?;
    }
    let library = specialization
        .library_override
        .as_deref()
        .unwrap_or(&core.library);
    let mut args = vec![
        "-L".to_string(),
        library.to_string(),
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
        stdin: template.launch_stdin,
        env: BTreeMap::new(),
        ensure_dirs: Vec::new(),
        working_dir: None,
        notes: Vec::new(),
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
    post_include_keys: Option<&[String]>,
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
            let path =
                confined_path(launch_dir, name, "linkContent").map_err(HandlerError::config)?;
            let source = resolve_content_source(content)?;
            action_links.push(LaunchLink {
                path,
                catalog_path: source,
            });
        }
        Action::WriteFile { name, template } => {
            let path =
                confined_path(launch_dir, name, "writeFile").map_err(HandlerError::config)?;
            action_files.push(LaunchFile {
                path,
                content: template.as_bytes().to_vec(),
                mode: Some(0o644),
            });
        }
        Action::SetKey { target, key, value } => match target.as_str() {
            SET_KEY_TARGET_RETROARCH => {
                set_config_key(retroarch_config, key, value, post_include_keys)?
            }
            SET_KEY_TARGET_CORE => set_config_key(core_options_config, key, value, None)?,
            other => {
                return Err(HandlerError::config(format!(
                    "unknown setKey target \"{}\"",
                    other
                )))
            }
        },
        Action::WrapWith { tool, .. } => {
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

fn apply_specialization(
    registry: &RetroarchSpecializationRegistry<'_>,
    core: &RetroarchCore,
    game: &GameManifest,
    effective: &EffectiveConfig,
    launch_dir: &Path,
) -> Result<RetroarchSpecializationOutput, HandlerError> {
    let engine_id = core.engine.as_deref().unwrap_or(core.name.as_str());
    let mut output = RetroarchSpecializationOutput::default();
    let Some(specialization) = registry.get(engine_id) else {
        return Ok(output);
    };
    let empty = Json::object();
    let engine_config = game.engine_config(engine_id).unwrap_or(&empty);
    let ctx = RetroarchSpecializationContext {
        core,
        manifest_dir: &game.manifest_dir,
        engine_config,
        launch_dir,
        effective,
    };
    specialization.apply(&ctx, &mut output)?;
    Ok(output)
}

fn apply_retroarch_game_config(
    engines: &BTreeMap<String, Json>,
    retroarch_config: &mut String,
    post_include_keys: Option<&[String]>,
) -> Result<(), HandlerError> {
    let Some(retroarch_section) = engines.get("retroarch") else {
        return Ok(());
    };
    let section_object = retroarch_section
        .as_object()
        .ok_or_else(|| HandlerError::config("engines.retroarch must be a JSON object"))?;
    for key in section_object.keys() {
        if key != "config" {
            return Err(HandlerError::config(format!(
                "engines.retroarch has unknown field \"{}\"",
                key
            )));
        }
    }
    let Some(config_value) = section_object.get("config") else {
        return Ok(());
    };
    let config_object = config_value
        .as_object()
        .ok_or_else(|| HandlerError::config("engines.retroarch.config must be a JSON object"))?;
    for (key, value) in config_object {
        if !RETROARCH_GAME_CONFIG_ALLOWLIST.contains(&key.as_str()) {
            return Err(HandlerError::config(format!(
                "engines.retroarch.config key \"{}\" is not allowed",
                key
            )));
        }
        let text = value.as_str().ok_or_else(|| {
            HandlerError::config(format!(
                "engines.retroarch.config.{} must be \"true\" or \"false\"",
                key
            ))
        })?;
        if text != "true" && text != "false" {
            return Err(HandlerError::config(format!(
                "engines.retroarch.config.{} must be \"true\" or \"false\", got \"{}\"",
                key, text
            )));
        }
        set_config_key(retroarch_config, key, text, post_include_keys)?;
    }
    Ok(())
}

fn push_unique_link(
    links: &mut Vec<LaunchLink>,
    files: &[LaunchFile],
    link: LaunchLink,
    label: &str,
) -> Result<(), HandlerError> {
    if links.iter().any(|existing| existing.path == link.path)
        || files.iter().any(|file| file.path == link.path)
    {
        return Err(HandlerError::config(format!(
            "{} \"{}\" collides with another launch path",
            label,
            link.path.display()
        )));
    }
    links.push(link);
    Ok(())
}

fn push_unique_file(
    files: &mut Vec<LaunchFile>,
    links: &[LaunchLink],
    file: LaunchFile,
    label: &str,
) -> Result<(), HandlerError> {
    if files.iter().any(|existing| existing.path == file.path)
        || links.iter().any(|link| link.path == file.path)
    {
        return Err(HandlerError::config(format!(
            "{} \"{}\" collides with another launch path",
            label,
            file.path.display()
        )));
    }
    files.push(file);
    Ok(())
}
