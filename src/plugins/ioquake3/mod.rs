//! Standalone ioquake3 template document and launch handler.

use crate::document::{
    optional_string_field, parse_catalog_ref, string_field, CatalogRef, DisplayDecl, DocumentError,
    PathGrammar, PathRule, Preset, Rule, SelectionValue, StdinPolicy, TemplateOption,
};
use crate::game::{load_game_manifest, GameManifest};
use crate::json::Json;
use crate::plugin::analysis::{analyze_standalone_template, AnalysisError};
use crate::plugin::{
    append_template_option_rows, CatalogView, EffectiveConfig, Handler, HandlerError, LaunchPlan,
    Problem, ResolvedSelection, RowSpec,
};
use crate::standalone::{
    apply_wrap_with_actions, display_args, parent_of_game_dir, parse_standalone_template,
    resolve_extension, resolve_video_settings, save_dir_launch_env, validate_relative_subdir,
    validate_save_dir, validate_wrap_with_rules, DisplayCvars,
};

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const IOQUAKE3_TEMPLATE_SCHEMA_ID: &str = "nitropod.ioquake3.template";
pub const IOQUAKE3_TEMPLATE_SCHEMA: &str =
    include_str!("../../../schemas/plugins/ioquake3/template.schema.json");
pub const DEFAULT_IOQUAKE3_HOME_PATH: &str = "ioquake3";
const BASE_GAME: &str = "baseq3";

/// ioquake3 has no cvar that selects an output, so only the mode is passed.
const DISPLAY_CVARS: DisplayCvars = DisplayCvars {
    fullscreen: "r_fullscreen",
    refresh: "r_displayRefresh",
    index: None,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ioquake3Template {
    pub id: String,
    pub system: String,
    pub executable: CatalogRef,
    pub save_dir: String,
    pub home_path: String,
    pub options: BTreeMap<String, TemplateOption>,
    pub rules: Vec<Rule>,
    pub display: Option<DisplayDecl>,
}

pub(crate) const PATH_RULES: [PathRule; 1] = [PathRule {
    head: "options",
    params: &["name"],
}];

pub(crate) fn analyze_template(
    view: &dyn CatalogView,
    grammar: &PathGrammar,
    preset: &Preset,
    template: &Ioquake3Template,
    values: &mut BTreeMap<String, SelectionValue>,
    selectable: &mut BTreeSet<String>,
    problems: &mut Vec<Problem>,
) -> Result<ResolvedSelection, AnalysisError> {
    analyze_standalone_template(
        view,
        grammar,
        preset,
        &template.executable,
        &template.options,
        values,
        selectable,
        problems,
    )
}

pub(crate) fn options_for_template(
    template: &Ioquake3Template,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    append_template_option_rows(&template.options, effective, explicit_paths, rows, order);
}

impl Ioquake3Template {
    pub(crate) fn parse_at(
        value: &Json,
        location: &str,
        grammar: &PathGrammar,
    ) -> Result<Self, DocumentError> {
        let schema_id = IOQUAKE3_TEMPLATE_SCHEMA_ID;
        let header = parse_standalone_template(
            value,
            schema_id,
            IOQUAKE3_TEMPLATE_SCHEMA,
            location,
            grammar,
        )?;
        let exe_text = string_field(header.object, "executable", schema_id, location)?;
        let executable = parse_catalog_ref(exe_text, schema_id, location)?;
        let save_dir = string_field(header.object, "saveDir", schema_id, location)?.to_string();
        validate_save_dir(&save_dir, "saveDir")
            .map_err(|message| crate::document::invalid(location, schema_id, message))?;
        let home_path = optional_string_field(header.object, "homePath", schema_id, location)?
            .unwrap_or_else(|| DEFAULT_IOQUAKE3_HOME_PATH.to_string());
        validate_relative_subdir(&home_path, "homePath")
            .map_err(|message| crate::document::invalid(location, schema_id, message))?;
        validate_wrap_with_rules(&header.options, &header.rules, location, schema_id)?;
        Ok(Ioquake3Template {
            id: header.id,
            system: header.system,
            executable,
            save_dir,
            home_path,
            options: header.options,
            rules: header.rules,
            display: header.display,
        })
    }
}

pub(crate) struct Ioquake3Composer;

impl<'a> Handler<&'a Ioquake3Template> for Ioquake3Composer {
    fn compose(
        &self,
        catalog: &dyn CatalogView,
        template: &'a Ioquake3Template,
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
        template: &'a Ioquake3Template,
        effective: &EffectiveConfig,
        game: &GameManifest,
        _launch_dir: &Path,
    ) -> Result<LaunchPlan, HandlerError> {
        compose_ioquake3(catalog, template, effective, game)
    }
}

fn compose_ioquake3(
    catalog: &dyn CatalogView,
    template: &Ioquake3Template,
    effective: &EffectiveConfig,
    game: &GameManifest,
) -> Result<LaunchPlan, HandlerError> {
    if game.content.as_os_str().is_empty() {
        return Err(HandlerError::config("content path must not be empty"));
    }
    let executable = catalog
        .executable(&template.executable.to_string())
        .map_err(|error| {
            HandlerError::config(format!(
                "cannot resolve ioquake3 executable \"{}\": {}",
                template.executable, error
            ))
        })?;
    let fs_basepath = parent_of_game_dir(&game.content, "ioquake3")?;
    let game_mod = resolve_extension(
        game.engine_config("ioquake3"),
        "ioquake3",
        &game.content,
        Some(BASE_GAME),
    )?;
    let video = resolve_video_settings(&template.options, effective)?;
    let mut args = vec![
        "+set".to_string(),
        "fs_basepath".to_string(),
        fs_basepath.to_string_lossy().into_owned(),
        "+set".to_string(),
        "com_homepath".to_string(),
        template.home_path.clone(),
    ];
    if game_mod != BASE_GAME {
        args.extend(["+set".to_string(), "fs_game".to_string(), game_mod]);
    }
    if let Some(renderer) = video.renderer {
        args.extend(["+set".to_string(), "cl_renderer".to_string(), renderer]);
    }
    args.extend([
        "+set".to_string(),
        "r_preferOpenGLES".to_string(),
        "1".to_string(),
    ]);
    args.extend(display_args(effective.display.as_ref(), &DISPLAY_CVARS));
    if let Some(vsync) = video.vsync {
        args.extend([
            "+set".to_string(),
            "r_swapInterval".to_string(),
            vsync.to_string(),
        ]);
    }
    let (env, ensure_dirs) = save_dir_launch_env(&template.save_dir);
    let (program, prefix_args, notes) = apply_wrap_with_actions(
        catalog,
        &template.options,
        effective,
        executable.exec.clone(),
        "ioquake3",
    )?;
    Ok(LaunchPlan {
        program,
        args,
        rom: None,
        prefix_args,
        files: Vec::new(),
        links: Vec::new(),
        stdin: StdinPolicy::Inherit,
        env,
        ensure_dirs,
        working_dir: None,
        notes,
    })
}
