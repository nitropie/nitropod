//! Standalone re3 template document and launch handler for the reversed
//! GTA III and GTA:VC engines.

use crate::document::{
    invalid, parse_catalog_ref, string_field, Action, CatalogRef, DisplayDecl, DocumentError,
    PathGrammar, PathRule, Preset, Rule, SelectionValue, StdinPolicy, TemplateOption, Tool,
};
use crate::game::{content_directory_basename, load_game_manifest, GameManifest};
use crate::json::Json;
use crate::plugin::analysis::{analyze_standalone_template, AnalysisError};
use crate::plugin::{
    append_template_option_rows, CatalogView, EffectiveConfig, Handler, HandlerError, LaunchLink,
    LaunchPlan, Problem, ResolvedSelection, RowSpec,
};
use crate::standalone::{parse_standalone_template, validate_save_dir, validate_wrap_with_rules};

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const RE3_TEMPLATE_SCHEMA_ID: &str = "nitropod.re3.template";
pub const RE3_TEMPLATE_SCHEMA: &str =
    include_str!("../../../schemas/plugins/re3/template.schema.json");

/// The engine reads the save-game folder, its settings files and the converted
/// texture archive from these absolute paths instead of its working
/// directory, so the launch directory stays disposable and the game
/// directory stays read-only.
const ENV_USER_FILES: &str = "RE3_USERFILES";
const ENV_INI: &str = "RE3_INI";
const ENV_SET: &str = "RE3_SET";
const ENV_TXD_IMG: &str = "RE3_TXD_IMG";
const ENV_TXD_DIR: &str = "RE3_TXD_DIR";
const ENV_CAPS_DAT: &str = "RE3_CAPS_DAT";
const ENV_WIDTH: &str = "RE3_WIDTH";
const ENV_HEIGHT: &str = "RE3_HEIGHT";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Re3Template {
    pub id: String,
    pub system: String,
    pub executable: CatalogRef,
    pub save_dir: String,
    pub config_dir: String,
    pub cache_dir: String,
    pub gamefiles: String,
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
    template: &Re3Template,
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
    template: &Re3Template,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    append_template_option_rows(&template.options, effective, explicit_paths, rows, order);
}

impl Re3Template {
    pub(crate) fn parse_at(
        value: &Json,
        location: &str,
        grammar: &PathGrammar,
    ) -> Result<Self, DocumentError> {
        let schema_id = RE3_TEMPLATE_SCHEMA_ID;
        let header =
            parse_standalone_template(value, schema_id, RE3_TEMPLATE_SCHEMA, location, grammar)?;
        let exe_text = string_field(header.object, "executable", schema_id, location)?;
        let executable = parse_catalog_ref(exe_text, schema_id, location)?;
        let save_dir = string_field(header.object, "saveDir", schema_id, location)?.to_string();
        validate_save_dir(&save_dir, "saveDir")
            .map_err(|message| invalid(location, schema_id, message))?;
        let config_dir = string_field(header.object, "configDir", schema_id, location)?.to_string();
        validate_save_dir(&config_dir, "configDir")
            .map_err(|message| invalid(location, schema_id, message))?;
        let cache_dir = string_field(header.object, "cacheDir", schema_id, location)?.to_string();
        validate_save_dir(&cache_dir, "cacheDir")
            .map_err(|message| invalid(location, schema_id, message))?;
        let gamefiles = string_field(header.object, "gamefiles", schema_id, location)?.to_string();
        if !gamefiles.starts_with('/') || gamefiles == "/" {
            return Err(invalid(
                location,
                schema_id,
                "field \"gamefiles\" must be an absolute directory other than \"/\"",
            ));
        }
        validate_wrap_with_rules(&header.options, &header.rules, location, schema_id)?;
        Ok(Re3Template {
            id: header.id,
            system: header.system,
            executable,
            save_dir,
            config_dir,
            cache_dir,
            gamefiles,
            options: header.options,
            rules: header.rules,
            display: header.display,
        })
    }
}

pub(crate) struct Re3Composer;

impl<'a> Handler<&'a Re3Template> for Re3Composer {
    fn compose(
        &self,
        catalog: &dyn CatalogView,
        template: &'a Re3Template,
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
        template: &'a Re3Template,
        effective: &EffectiveConfig,
        game: &GameManifest,
        _launch_dir: &Path,
    ) -> Result<LaunchPlan, HandlerError> {
        compose_re3(catalog, template, effective, game)
    }
}

fn compose_re3(
    catalog: &dyn CatalogView,
    template: &Re3Template,
    effective: &EffectiveConfig,
    game: &GameManifest,
) -> Result<LaunchPlan, HandlerError> {
    if game.content.as_os_str().is_empty() {
        return Err(HandlerError::config("content path must not be empty"));
    }
    let executable_selection = effective.executable.as_ref().ok_or_else(|| {
        HandlerError::config("effective configuration has no selected executable")
    })?;
    let executable = catalog
        .executable(&executable_selection.reference.to_string())
        .map_err(|error| {
            HandlerError::config(format!(
                "cannot resolve re3 executable \"{}\": {}",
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
                        "re3 handler does not support this action on option \"{}\"",
                        path
                    )))
                }
            }
        }
    }
    if !game.content.is_dir() {
        return Err(HandlerError::config(format!(
            "re3 content \"{}\" must be a directory",
            game.content.display()
        )));
    }
    let folder = content_directory_basename(&game.content, "re3").map_err(HandlerError::config)?;
    let save_dir = Path::new(&template.save_dir).join(&folder);
    let config_dir = Path::new(&template.config_dir).join(&folder);
    let cache_dir = Path::new(&template.cache_dir).join(&folder);
    let mut env = BTreeMap::new();
    env.insert(
        ENV_USER_FILES.to_string(),
        save_dir.to_string_lossy().into_owned(),
    );
    env.insert(
        ENV_INI.to_string(),
        config_dir.join("re3.ini").to_string_lossy().into_owned(),
    );
    env.insert(
        ENV_SET.to_string(),
        config_dir.join("gta3.set").to_string_lossy().into_owned(),
    );
    env.insert(
        ENV_TXD_IMG.to_string(),
        cache_dir.join("txd.img").to_string_lossy().into_owned(),
    );
    env.insert(
        ENV_TXD_DIR.to_string(),
        cache_dir.join("txd.dir").to_string_lossy().into_owned(),
    );
    env.insert(
        ENV_CAPS_DAT.to_string(),
        cache_dir.join("CAPS.DAT").to_string_lossy().into_owned(),
    );
    if let Some(resolved) = effective.display.as_ref() {
        env.insert(ENV_WIDTH.to_string(), resolved.mode.width.to_string());
        env.insert(ENV_HEIGHT.to_string(), resolved.mode.height.to_string());
    }
    let links = farm_links(&template.gamefiles, &game.content)?;
    Ok(LaunchPlan {
        program,
        args: Vec::new(),
        rom: None,
        prefix_args,
        files: Vec::new(),
        links,
        stdin: StdinPolicy::Inherit,
        env,
        ensure_dirs: vec![save_dir, config_dir, cache_dir],
        working_dir: Some(PathBuf::from(".")),
    })
}

/// A name taken in the merged launch tree: the spelling linked first and
/// whether it is a directory later sources may merge into.
struct Claim {
    path: PathBuf,
    directory: bool,
}

/// Links the gamefiles payload and the game content directory into the
/// launch directory as one merged tree. Names are compared
/// case-insensitively because the engine resolves paths that way. The
/// first source to provide a name claims it: a file claim hides the same
/// name in later sources, and a directory claim absorbs the entries of a
/// later directory with that name under the first spelling, so the
/// payload's `data` and the game's `DATA` combine into one directory.
/// Symlinks in either source are linked as leaves and never followed.
fn merge_links(
    out: &mut Vec<LaunchLink>,
    claimed: &mut BTreeMap<String, Claim>,
    relative: &Path,
    source: &Path,
    label: &str,
) -> Result<(), HandlerError> {
    let entries = fs::read_dir(source).map_err(|error| {
        HandlerError::io(format!(
            "cannot read the re3 {} at \"{}\": {}",
            label,
            source.display(),
            error
        ))
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            HandlerError::io(format!(
                "cannot read an entry of the re3 {} at \"{}\": {}",
                label,
                source.display(),
                error
            ))
        })?;
        let name = entry.file_name();
        let name = name.to_str().ok_or_else(|| {
            HandlerError::io(format!(
                "an entry name of the re3 {} at \"{}\" is not valid UTF-8",
                label,
                source.display()
            ))
        })?;
        let directory = entry
            .file_type()
            .map_err(|error| {
                HandlerError::io(format!(
                    "cannot inspect an entry of the re3 {} at \"{}\": {}",
                    label,
                    source.display(),
                    error
                ))
            })?
            .is_dir();
        let path = relative.join(name);
        let key = path.to_string_lossy().to_ascii_lowercase();
        let target = entry.path();
        match claimed.get(&key) {
            Some(claim) if claim.directory && directory => {
                let merged = claim.path.clone();
                merge_links(out, claimed, &merged, &target, label)?;
            }
            Some(_) => {}
            None => {
                claimed.insert(
                    key,
                    Claim {
                        path: path.clone(),
                        directory,
                    },
                );
                if directory {
                    merge_links(out, claimed, &path, &target, label)?;
                } else {
                    out.push(LaunchLink {
                        path,
                        catalog_path: target,
                    });
                }
            }
        }
    }
    Ok(())
}

fn farm_links(gamefiles: &str, game_dir: &Path) -> Result<Vec<LaunchLink>, HandlerError> {
    let mut links = Vec::new();
    let mut claimed = BTreeMap::new();
    merge_links(
        &mut links,
        &mut claimed,
        Path::new(""),
        Path::new(gamefiles),
        "gamefiles payload",
    )?;
    merge_links(
        &mut links,
        &mut claimed,
        Path::new(""),
        game_dir,
        "game directory",
    )?;
    Ok(links)
}
