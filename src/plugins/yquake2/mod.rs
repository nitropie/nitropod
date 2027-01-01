//! Standalone Yamagi Quake II template document and launch handler.

use crate::document::{
    invalid, object_value, optional_string_field, parse_catalog_ref, string_field, CatalogRef,
    DisplayDecl, DocumentError, PathGrammar, PathRule, Preset, RefKind, Rule, SelectionValue,
    StdinPolicy, TemplateOption,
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

pub const YQUAKE2_TEMPLATE_SCHEMA_ID: &str = "nitropod.yquake2.template";
pub const YQUAKE2_TEMPLATE_SCHEMA: &str =
    include_str!("../../../schemas/plugins/yquake2/template.schema.json");
pub const DEFAULT_YQUAKE2_CFG_DIR: &str = "yquake2";

const DISPLAY_CVARS: DisplayCvars = DisplayCvars {
    fullscreen: "vid_fullscreen",
    refresh: "vid_rate",
    index: Some("vid_displayindex"),
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Yquake2Template {
    pub id: String,
    pub system: String,
    pub executables: BTreeMap<String, CatalogRef>,
    pub default_extension: String,
    pub save_dir: String,
    pub cfg_dir: String,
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
    template: &Yquake2Template,
    values: &mut BTreeMap<String, SelectionValue>,
    selectable: &mut BTreeSet<String>,
    problems: &mut Vec<Problem>,
) -> Result<ResolvedSelection, AnalysisError> {
    let default_ref = template
        .executables
        .get(&template.default_extension)
        .ok_or_else(|| AnalysisError::ResolvedCatalogMissing {
            kind: RefKind::Executable,
            name: template.default_extension.clone(),
            release: template.id.clone(),
        })?;
    analyze_standalone_template(
        view,
        grammar,
        preset,
        default_ref,
        &template.options,
        values,
        selectable,
        problems,
    )
}

pub(crate) fn options_for_template(
    template: &Yquake2Template,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    append_template_option_rows(&template.options, effective, explicit_paths, rows, order);
}

impl Yquake2Template {
    pub(crate) fn parse_at(
        value: &Json,
        location: &str,
        grammar: &PathGrammar,
    ) -> Result<Self, DocumentError> {
        let schema_id = YQUAKE2_TEMPLATE_SCHEMA_ID;
        let header = parse_standalone_template(
            value,
            schema_id,
            YQUAKE2_TEMPLATE_SCHEMA,
            location,
            grammar,
        )?;
        let executables_value = header
            .object
            .get("executables")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"executables\""))?;
        let executables_object =
            object_value(executables_value, "executables", schema_id, location)?;
        if executables_object.is_empty() {
            return Err(invalid(
                location,
                schema_id,
                "field \"executables\" must not be empty",
            ));
        }
        let mut executables = BTreeMap::new();
        for (extension, ref_value) in executables_object {
            validate_relative_subdir(extension, "executables key")
                .map_err(|message| invalid(location, schema_id, message))?;
            let text = ref_value.as_str().ok_or_else(|| {
                invalid(
                    location,
                    schema_id,
                    format!("executables.{} must be a string", extension),
                )
            })?;
            let catalog_ref = parse_catalog_ref(text, schema_id, location)?;
            executables.insert(extension.clone(), catalog_ref);
        }
        let default_extension =
            string_field(header.object, "defaultExtension", schema_id, location)?.to_string();
        validate_relative_subdir(&default_extension, "defaultExtension")
            .map_err(|message| invalid(location, schema_id, message))?;
        if !executables.contains_key(&default_extension) {
            return Err(invalid(
                location,
                schema_id,
                format!(
                    "defaultExtension \"{}\" is not listed in executables",
                    default_extension
                ),
            ));
        }
        let save_dir = string_field(header.object, "saveDir", schema_id, location)?.to_string();
        validate_save_dir(&save_dir, "saveDir")
            .map_err(|message| invalid(location, schema_id, message))?;
        let cfg_dir = optional_string_field(header.object, "cfgDir", schema_id, location)?
            .unwrap_or_else(|| DEFAULT_YQUAKE2_CFG_DIR.to_string());
        validate_relative_subdir(&cfg_dir, "cfgDir")
            .map_err(|message| invalid(location, schema_id, message))?;
        validate_wrap_with_rules(&header.options, &header.rules, location, schema_id)?;
        Ok(Yquake2Template {
            id: header.id,
            system: header.system,
            executables,
            default_extension,
            save_dir,
            cfg_dir,
            options: header.options,
            rules: header.rules,
            display: header.display,
        })
    }
}

pub(crate) struct Yquake2Composer;

impl<'a> Handler<&'a Yquake2Template> for Yquake2Composer {
    fn compose(
        &self,
        catalog: &dyn CatalogView,
        template: &'a Yquake2Template,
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
        template: &'a Yquake2Template,
        effective: &EffectiveConfig,
        game: &GameManifest,
        _launch_dir: &Path,
    ) -> Result<LaunchPlan, HandlerError> {
        compose_yquake2(catalog, template, effective, game)
    }
}

fn compose_yquake2(
    catalog: &dyn CatalogView,
    template: &Yquake2Template,
    effective: &EffectiveConfig,
    game: &GameManifest,
) -> Result<LaunchPlan, HandlerError> {
    if game.content.as_os_str().is_empty() {
        return Err(HandlerError::config("content path must not be empty"));
    }
    let extension = resolve_extension(
        game.engine_config("yquake2"),
        "yquake2",
        &game.content,
        Some(&template.default_extension),
    )?;
    let Some(executable_ref) = template.executables.get(&extension) else {
        let known = template
            .executables
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        return Err(HandlerError::config(format!(
            "unknown yquake2 extension \"{}\"; known extensions: {}",
            extension, known
        )));
    };
    let executable = catalog
        .executable(&executable_ref.to_string())
        .map_err(|error| {
            HandlerError::config(format!(
                "cannot resolve yquake2 executable \"{}\": {}",
                executable_ref, error
            ))
        })?;
    let datadir = parent_of_game_dir(&game.content, "yquake2")?;
    let video = resolve_video_settings(&template.options, effective)?;
    let mut args = vec![
        "-datadir".to_string(),
        datadir.to_string_lossy().into_owned(),
        "-cfgdir".to_string(),
        template.cfg_dir.clone(),
    ];
    args.extend(display_args(effective.display.as_ref(), &DISPLAY_CVARS));
    if let Some(vsync) = video.vsync {
        args.extend(["+set".to_string(), "r_vsync".to_string(), vsync.to_string()]);
    }
    if let Some(renderer) = video.renderer {
        args.extend(["+set".to_string(), "vid_renderer".to_string(), renderer]);
    }
    let (env, ensure_dirs) = save_dir_launch_env(&template.save_dir);
    let (program, prefix_args, notes) = apply_wrap_with_actions(
        catalog,
        &template.options,
        effective,
        executable.exec.clone(),
        "yquake2",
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
