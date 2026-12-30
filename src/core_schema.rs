//! Engine-neutral JSON schema validator and the core schema table.

use crate::json::{self, Json};

pub const OPTIONS_SCHEMA: &str = include_str!("../schemas/options.schema.json");
pub const PRESETS_SCHEMA: &str = include_str!("../schemas/presets.schema.json");
pub const VALIDATE_RESULT_SCHEMA: &str = include_str!("../schemas/validate-result.schema.json");
pub const ERROR_SCHEMA: &str = include_str!("../schemas/error.schema.json");
pub const ALIASES_SCHEMA: &str = include_str!("../schemas/aliases.schema.json");
pub const SYSTEM_FILES_SCHEMA: &str = include_str!("../schemas/system-files.schema.json");
pub const TOOL_SCHEMA: &str = include_str!("../schemas/tool.schema.json");
pub const SYSTEM_SCHEMA: &str = include_str!("../schemas/system.schema.json");
pub const PRESET_SCHEMA: &str = include_str!("../schemas/preset.schema.json");
pub const PRESENTATION_SCHEMA: &str = include_str!("../schemas/presentation.schema.json");
pub const GAME_SCHEMA: &str = include_str!("../schemas/game.schema.json");

pub(crate) fn core_schema_text(name: &str) -> Option<&'static str> {
    match name {
        "options" | "nitropod.options" => Some(OPTIONS_SCHEMA),
        "presets" | "nitropod.presets" => Some(PRESETS_SCHEMA),
        "validate-result" | "nitropod.validate-result" => Some(VALIDATE_RESULT_SCHEMA),
        "error" | "nitropod.error" => Some(ERROR_SCHEMA),
        "aliases" | "nitropod.aliases" => Some(ALIASES_SCHEMA),
        "system-files" | "nitropod.system-files" => Some(SYSTEM_FILES_SCHEMA),
        "tool" | "nitropod.tool" => Some(TOOL_SCHEMA),
        "system" | "nitropod.system" => Some(SYSTEM_SCHEMA),
        "preset" | "nitropod.preset" => Some(PRESET_SCHEMA),
        "presentation" | "nitropod.presentation" => Some(PRESENTATION_SCHEMA),
        "game" | "nitropod.game" => Some(GAME_SCHEMA),
        _ => None,
    }
}

pub(crate) fn validate_text(name: &str, text: &str, instance: &Json) -> Result<(), String> {
    let schema =
        json::parse(text).map_err(|error| format!("invalid schema {}: {}", name, error))?;
    validate(&schema, instance).map_err(|error| format!("{} schema violation: {}", name, error))
}

pub(crate) fn validate_core_schema(name: &str, instance: &Json) -> Result<(), String> {
    let text = core_schema_text(name).ok_or_else(|| format!("unknown schema name \"{}\"", name))?;
    validate_text(name, text, instance)
}

pub(crate) fn validate_subschema(
    name: &str,
    text: &str,
    property_path: &[&str],
    instance: &Json,
) -> Result<(), String> {
    let schema =
        json::parse(text).map_err(|error| format!("invalid schema {}: {}", name, error))?;
    let mut current = &schema;
    for segment in property_path {
        current = current
            .get(segment)
            .ok_or_else(|| format!("invalid schema {}: missing option apply schema", name))?;
    }
    validate(current, instance).map_err(|error| format!("{} schema violation: {}", name, error))
}

pub fn validate(schema: &Json, instance: &Json) -> Result<(), String> {
    validate_at(schema, instance, "$")
}

fn validate_at(schema: &Json, instance: &Json, path: &str) -> Result<(), String> {
    let Some(object) = schema.as_object() else {
        return Err(format!("{}: schema must be an object", path));
    };

    if let Some(schema_type) = object.get("type") {
        if !matches_type(schema_type, instance) {
            return Err(format!(
                "{}: expected type {}, got {}",
                path,
                schema_type.to_compact_string(),
                type_name(instance)
            ));
        }
    }

    if let Some(constant) = object.get("const") {
        if instance != constant {
            return Err(format!(
                "{}: expected constant {}, got {}",
                path,
                constant.to_compact_string(),
                instance.to_compact_string()
            ));
        }
    }

    if let Some(values) = object.get("enum").and_then(Json::as_array) {
        if !values.iter().any(|value| value == instance) {
            return Err(format!("{}: value is not in enum", path));
        }
    }

    if let Some(one_of) = object.get("oneOf").and_then(Json::as_array) {
        let mut matches = 0usize;
        for option in one_of {
            if validate_at(option, instance, path).is_ok() {
                matches += 1;
            }
        }
        if matches != 1 {
            return Err(format!("{}: expected exactly one oneOf branch", path));
        }
    }

    if let Some(min_length) = object.get("minLength").and_then(Json::as_i64) {
        if let Some(text) = instance.as_str() {
            if (text.chars().count() as i64) < min_length {
                return Err(format!("{}: string is shorter than {}", path, min_length));
            }
        }
    }

    match instance {
        Json::Number(number) => {
            if let Some(minimum) = object.get("minimum").and_then(Json::as_i64) {
                if *number < minimum {
                    return Err(format!("{}: {} is below minimum {}", path, number, minimum));
                }
            }
            if let Some(maximum) = object.get("maximum").and_then(Json::as_i64) {
                if *number > maximum {
                    return Err(format!("{}: {} is above maximum {}", path, number, maximum));
                }
            }
        }
        Json::Array(items) => {
            if let Some(min_items) = object.get("minItems").and_then(Json::as_i64) {
                if (items.len() as i64) < min_items {
                    return Err(format!(
                        "{}: array has fewer than {} items",
                        path, min_items
                    ));
                }
            }
            if let Some(max_items) = object.get("maxItems").and_then(Json::as_i64) {
                if (items.len() as i64) > max_items {
                    return Err(format!("{}: array has more than {} items", path, max_items));
                }
            }
            if let Some(item_schema) = object.get("items") {
                for (index, item) in items.iter().enumerate() {
                    validate_at(item_schema, item, &format!("{}[{}]", path, index))?;
                }
            }
        }
        Json::Object(values) => {
            if let Some(min_properties) = object.get("minProperties").and_then(Json::as_i64) {
                if (values.len() as i64) < min_properties {
                    return Err(format!(
                        "{}: object has fewer than {} properties",
                        path, min_properties
                    ));
                }
            }
            if let Some(property_names) = object.get("propertyNames") {
                for key in values.keys() {
                    validate_at(
                        property_names,
                        &Json::String(key.clone()),
                        &format!("{}.<key:{}>", path, key),
                    )?;
                }
            }
            if let Some(required) = object.get("required").and_then(Json::as_array) {
                for key in required {
                    let Some(key) = key.as_str() else {
                        return Err(format!("{}: required entry is not a string", path));
                    };
                    if !values.contains_key(key) {
                        return Err(format!("{}: missing required property \"{}\"", path, key));
                    }
                }
            }
            if let Some(properties) = object.get("properties").and_then(Json::as_object) {
                for (key, property_schema) in properties {
                    if let Some(value) = values.get(key) {
                        validate_at(property_schema, value, &format!("{}.{}", path, key))?;
                    }
                }
                if let Some(additional) = object.get("additionalProperties") {
                    for (key, value) in values {
                        if properties.contains_key(key) {
                            continue;
                        }
                        match additional {
                            Json::Bool(false) => {
                                return Err(format!("{}: unexpected property \"{}\"", path, key));
                            }
                            Json::Bool(true) => {}
                            schema_value => {
                                validate_at(schema_value, value, &format!("{}.{}", path, key))?
                            }
                        }
                    }
                }
            } else if let Some(additional) = object.get("additionalProperties") {
                match additional {
                    Json::Bool(false) if !values.is_empty() => {
                        return Err(format!("{}: unexpected properties", path));
                    }
                    Json::Bool(true) | Json::Bool(false) => {}
                    schema_value => {
                        for (key, value) in values {
                            validate_at(schema_value, value, &format!("{}.{}", path, key))?;
                        }
                    }
                }
            }
        }
        _ => {}
    }

    Ok(())
}

fn matches_type(expected: &Json, instance: &Json) -> bool {
    match expected {
        Json::String(name) => matches_type_name(name, instance),
        Json::Array(names) => names.iter().any(|name| {
            name.as_str()
                .is_some_and(|text| matches_type_name(text, instance))
        }),
        _ => false,
    }
}

fn matches_type_name(name: &str, instance: &Json) -> bool {
    match name {
        "null" => matches!(instance, Json::Null),
        "boolean" => matches!(instance, Json::Bool(_)),
        "integer" => matches!(instance, Json::Number(_)),
        "number" => matches!(instance, Json::Number(_)),
        "string" => matches!(instance, Json::String(_)),
        "array" => matches!(instance, Json::Array(_)),
        "object" => matches!(instance, Json::Object(_)),
        _ => false,
    }
}

fn type_name(instance: &Json) -> &'static str {
    match instance {
        Json::Null => "null",
        Json::Bool(_) => "boolean",
        Json::Number(_) => "integer",
        Json::String(_) => "string",
        Json::Array(_) => "array",
        Json::Object(_) => "object",
    }
}
