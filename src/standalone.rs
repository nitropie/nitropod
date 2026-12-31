//! Shared template parsing, validation, and video-option helpers for standalone engine handlers.

use crate::core_schema;
use crate::document::{
    invalid, object_value, parse_display_section, parse_rules, parse_template_options,
    string_field, DisplayDecl, DocumentError, PathGrammar, Rule, SelectionValue, TemplateOption,
    SUPPORTED_DOCUMENT_VERSION,
};
use crate::game::content_directory_basename;
use crate::json::Json;
use crate::plugin::{EffectiveConfig, HandlerError};

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

pub(crate) struct VideoSettings {
    pub resolution: Option<(u32, u32)>,
    pub renderer: Option<String>,
    pub vsync: Option<&'static str>,
}

pub(crate) struct ParsedStandaloneHeader<'a> {
    pub id: String,
    pub system: String,
    pub object: &'a BTreeMap<String, Json>,
    pub options: BTreeMap<String, TemplateOption>,
    pub rules: Vec<Rule>,
    pub display: Option<DisplayDecl>,
}

pub(crate) fn parse_standalone_template<'a>(
    value: &'a Json,
    schema_id: &str,
    schema_text: &str,
    location: &str,
    grammar: &PathGrammar,
) -> Result<ParsedStandaloneHeader<'a>, DocumentError> {
    let object = object_value(value, "document", schema_id, location)?;
    let found_schema = string_field(object, "schema", schema_id, location)?;
    if found_schema != schema_id {
        return Err(DocumentError::UnexpectedSchemaId {
            location: location.to_string(),
            expected: schema_id.to_string(),
            found: found_schema.to_string(),
        });
    }
    let version = match object.get("version") {
        Some(Json::Number(number)) => *number,
        Some(_) => {
            return Err(invalid(
                location,
                schema_id,
                "field \"version\" must be an integer",
            ))
        }
        None => return Err(invalid(location, schema_id, "missing field \"version\"")),
    };
    if version != SUPPORTED_DOCUMENT_VERSION {
        return Err(DocumentError::UnsupportedSchemaVersion {
            location: location.to_string(),
            schema: schema_id.to_string(),
            version,
        });
    }
    core_schema::validate_text(schema_id, schema_text, value).map_err(|error| {
        invalid(
            location,
            schema_id,
            error
                .strip_prefix(&format!("{} schema violation: ", schema_id))
                .unwrap_or(&error)
                .to_string(),
        )
    })?;
    let id = string_field(object, "id", schema_id, location)?.to_string();
    if id.contains('@') {
        return Err(invalid(
            location,
            schema_id,
            format!("template id \"{}\" must not contain @", id),
        ));
    }
    let system = string_field(object, "system", schema_id, location)?.to_string();
    let options_value = object
        .get("options")
        .ok_or_else(|| invalid(location, schema_id, "missing field \"options\""))?;
    let options = parse_template_options(options_value, schema_id, location)?;
    let rules_value = object
        .get("rules")
        .ok_or_else(|| invalid(location, schema_id, "missing field \"rules\""))?;
    let rules = parse_rules(rules_value, schema_id, location, grammar)?;
    let display = parse_display_section(object, schema_id, location)?;
    Ok(ParsedStandaloneHeader {
        id,
        system,
        object,
        options,
        rules,
        display,
    })
}

pub(crate) fn validate_save_dir(path: &str, context: &str) -> Result<(), String> {
    if path.is_empty() || path.contains('\0') || path.contains('\\') {
        return Err(format!("{} \"{}\" is invalid", context, path));
    }
    let remainder = if path == "~" {
        ""
    } else if let Some(rest) = path.strip_prefix("~/") {
        rest
    } else if let Some(rest) = path.strip_prefix('/') {
        rest
    } else {
        return Err(format!(
            "{} \"{}\" must be an absolute path or start with ~/",
            context, path
        ));
    };
    if remainder.is_empty() {
        return Ok(());
    }
    for component in Path::new(remainder).components() {
        match component {
            Component::Normal(_) => {}
            Component::ParentDir
            | Component::CurDir
            | Component::RootDir
            | Component::Prefix(_) => {
                return Err(format!(
                    "{} \"{}\" must not contain . or .. segments",
                    context, path
                ));
            }
        }
    }
    Ok(())
}

pub(crate) fn validate_relative_subdir(name: &str, context: &str) -> Result<(), String> {
    if name.is_empty()
        || name.contains('\0')
        || name.contains('/')
        || name.contains('\\')
        || name == "."
        || name == ".."
    {
        return Err(format!(
            "{} \"{}\" must be a single relative path segment",
            context, name
        ));
    }
    Ok(())
}

pub(crate) fn resolve_extension(
    engine_config: Option<&Json>,
    engine_id: &str,
    content: &Path,
    default_extension: Option<&str>,
) -> Result<String, HandlerError> {
    if let Some(config) = engine_config {
        let object = config.as_object().ok_or_else(|| {
            HandlerError::config(format!("engines.{} must be a JSON object", engine_id))
        })?;
        for key in object.keys() {
            if key != "extension" {
                return Err(HandlerError::config(format!(
                    "engines.{} has unknown field \"{}\"",
                    engine_id, key
                )));
            }
        }
        if let Some(value) = object.get("extension") {
            let text = value.as_str().ok_or_else(|| {
                HandlerError::config(format!("engines.{}.extension must be a string", engine_id))
            })?;
            validate_relative_subdir(text, &format!("engines.{}.extension", engine_id))
                .map_err(HandlerError::config)?;
            return Ok(text.to_string());
        }
    }
    match content_directory_basename(content, engine_id) {
        Ok(name) => {
            validate_relative_subdir(&name, &format!("{} extension", engine_id))
                .map_err(HandlerError::config)?;
            Ok(name)
        }
        Err(error) => match default_extension {
            Some(default) => Ok(default.to_string()),
            None => Err(HandlerError::config(error)),
        },
    }
}

pub(crate) fn parent_of_game_dir(content: &Path, label: &str) -> Result<PathBuf, HandlerError> {
    let game_dir = if content.is_dir() {
        content
    } else {
        content
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| {
                HandlerError::config(format!(
                    "cannot determine {} data directory from content path \"{}\"",
                    label,
                    content.display()
                ))
            })?
    };
    game_dir
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .ok_or_else(|| {
            HandlerError::config(format!(
                "cannot determine {} data directory parent from content path \"{}\"",
                label,
                content.display()
            ))
        })
}

pub(crate) fn resolve_video_settings(
    options: &BTreeMap<String, TemplateOption>,
    effective: &EffectiveConfig,
) -> Result<VideoSettings, HandlerError> {
    let resolution = match option_string_value(options, effective, "resolution")? {
        Some(raw) => Some(parse_resolution(&raw)?),
        None => None,
    };
    let renderer = match option_string_value(options, effective, "renderer")? {
        Some(raw) => {
            if raw.is_empty() || raw.contains(['\0', '\n', '\r']) {
                return Err(HandlerError::config(format!(
                    "invalid renderer value \"{}\"",
                    raw
                )));
            }
            Some(raw)
        }
        None => None,
    };
    let vsync = match option_string_value(options, effective, "vsync")? {
        Some(raw) => Some(parse_vsync(&raw)?),
        None => None,
    };
    Ok(VideoSettings {
        resolution,
        renderer,
        vsync,
    })
}

pub(crate) fn save_dir_launch_env(save_dir: &str) -> (BTreeMap<String, String>, Vec<PathBuf>) {
    let mut env = BTreeMap::new();
    env.insert("HOME".to_string(), save_dir.to_string());
    (env, vec![PathBuf::from(save_dir)])
}

fn option_string_value(
    options: &BTreeMap<String, TemplateOption>,
    effective: &EffectiveConfig,
    name: &str,
) -> Result<Option<String>, HandlerError> {
    let Some(option) = options.get(name) else {
        return Ok(None);
    };
    let path = format!("options.{}", name);
    match effective.values.get(&path) {
        Some(SelectionValue::Value(value)) => Ok(Some(value.clone())),
        Some(SelectionValue::Null) => Err(HandlerError::config(format!(
            "option \"{}\" has no value",
            path
        ))),
        None => Ok(Some(option.default.clone())),
    }
}

pub(crate) fn parse_resolution(value: &str) -> Result<(u32, u32), HandlerError> {
    let Some((width_str, height_str)) = value.split_once('x') else {
        return Err(HandlerError::config(format!(
            "invalid resolution \"{}\": expected <width>x<height>",
            value
        )));
    };
    if width_str.is_empty()
        || height_str.is_empty()
        || !width_str.bytes().all(|byte| byte.is_ascii_digit())
        || !height_str.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(HandlerError::config(format!(
            "invalid resolution \"{}\": expected positive integer <width>x<height>",
            value
        )));
    }
    let width = width_str
        .parse::<u32>()
        .map_err(|_| HandlerError::config(format!("invalid resolution width in \"{}\"", value)))?;
    let height = height_str
        .parse::<u32>()
        .map_err(|_| HandlerError::config(format!("invalid resolution height in \"{}\"", value)))?;
    if width == 0 || height == 0 {
        return Err(HandlerError::config(format!(
            "invalid resolution \"{}\": dimensions must be positive",
            value
        )));
    }
    Ok((width, height))
}

pub(crate) fn parse_vsync(value: &str) -> Result<&'static str, HandlerError> {
    match value {
        "1" | "true" | "on" | "enabled" => Ok("1"),
        "0" | "false" | "off" | "disabled" => Ok("0"),
        other => Err(HandlerError::config(format!(
            "invalid vsync value \"{}\"",
            other
        ))),
    }
}
