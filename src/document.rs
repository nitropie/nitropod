//! Nitropod catalog, template, system, preset and presentation documents.

use crate::json::{self, Json};
use crate::schema;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const RETROARCH_DISTRIBUTION_SCHEMA_ID: &str = "nitropod.retroarch.distribution";
pub const RETROARCH_CORE_SCHEMA_ID: &str = "nitropod.retroarch.core";
pub const ALIASES_SCHEMA_ID: &str = "nitropod.aliases";
pub const SYSTEM_FILES_SCHEMA_ID: &str = "nitropod.system-files";
pub const TOOL_SCHEMA_ID: &str = "nitropod.tool";
pub const GENERIC_EXECUTABLE_SCHEMA_ID: &str = "nitropod.generic.executable";
pub const RETROARCH_TEMPLATE_SCHEMA_ID: &str = "nitropod.retroarch.template";
pub const GENERIC_TEMPLATE_SCHEMA_ID: &str = "nitropod.generic.template";
pub const SYSTEM_SCHEMA_ID: &str = "nitropod.system";
pub const PRESET_SCHEMA_ID: &str = "nitropod.preset";
pub const PRESENTATION_SCHEMA_ID: &str = "nitropod.presentation";

pub const SUPPORTED_DOCUMENT_VERSION: i64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentKind {
    RetroarchDistribution,
    RetroarchCore,
    Aliases,
    SystemFiles,
    Tool,
    GenericExecutable,
    RetroarchTemplate,
    GenericTemplate,
    System,
    Preset,
    Presentation,
}

impl DocumentKind {
    pub const ALL: [DocumentKind; 11] = [
        DocumentKind::RetroarchDistribution,
        DocumentKind::RetroarchCore,
        DocumentKind::Aliases,
        DocumentKind::SystemFiles,
        DocumentKind::Tool,
        DocumentKind::GenericExecutable,
        DocumentKind::RetroarchTemplate,
        DocumentKind::GenericTemplate,
        DocumentKind::System,
        DocumentKind::Preset,
        DocumentKind::Presentation,
    ];

    pub fn schema_id(self) -> &'static str {
        match self {
            DocumentKind::RetroarchDistribution => RETROARCH_DISTRIBUTION_SCHEMA_ID,
            DocumentKind::RetroarchCore => RETROARCH_CORE_SCHEMA_ID,
            DocumentKind::Aliases => ALIASES_SCHEMA_ID,
            DocumentKind::SystemFiles => SYSTEM_FILES_SCHEMA_ID,
            DocumentKind::Tool => TOOL_SCHEMA_ID,
            DocumentKind::GenericExecutable => GENERIC_EXECUTABLE_SCHEMA_ID,
            DocumentKind::RetroarchTemplate => RETROARCH_TEMPLATE_SCHEMA_ID,
            DocumentKind::GenericTemplate => GENERIC_TEMPLATE_SCHEMA_ID,
            DocumentKind::System => SYSTEM_SCHEMA_ID,
            DocumentKind::Preset => PRESET_SCHEMA_ID,
            DocumentKind::Presentation => PRESENTATION_SCHEMA_ID,
        }
    }

    pub fn schema_name(self) -> &'static str {
        match self {
            DocumentKind::RetroarchDistribution => "retroarch-distribution",
            DocumentKind::RetroarchCore => "retroarch-core",
            DocumentKind::Aliases => "aliases",
            DocumentKind::SystemFiles => "system-files",
            DocumentKind::Tool => "tool",
            DocumentKind::GenericExecutable => "generic-executable",
            DocumentKind::RetroarchTemplate => "retroarch-template",
            DocumentKind::GenericTemplate => "generic-template",
            DocumentKind::System => "system",
            DocumentKind::Preset => "preset",
            DocumentKind::Presentation => "presentation",
        }
    }

    pub fn from_schema_id(schema_id: &str) -> Option<Self> {
        DocumentKind::ALL
            .into_iter()
            .find(|kind| kind.schema_id() == schema_id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RefKind {
    Distribution,
    Core,
    Executable,
    Tool,
    SystemFile,
    Template,
    Preset,
}

impl RefKind {
    pub fn as_str(self) -> &'static str {
        match self {
            RefKind::Distribution => "distribution",
            RefKind::Core => "core",
            RefKind::Executable => "executable",
            RefKind::Tool => "tool",
            RefKind::SystemFile => "system_file",
            RefKind::Template => "template",
            RefKind::Preset => "preset",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdKind {
    Distribution,
    Core,
    Alias,
    SystemFile,
    Tool,
    Executable,
    Template,
    System,
    Preset,
    Presentation,
    Option,
    Config,
    SystemFileSlot,
    Rule,
    Row,
}

impl IdKind {
    pub fn as_str(self) -> &'static str {
        match self {
            IdKind::Distribution => "distribution",
            IdKind::Core => "core",
            IdKind::Alias => "alias",
            IdKind::SystemFile => "system_file",
            IdKind::Tool => "tool",
            IdKind::Executable => "executable",
            IdKind::Template => "template",
            IdKind::System => "system",
            IdKind::Preset => "preset",
            IdKind::Presentation => "presentation",
            IdKind::Option => "option",
            IdKind::Config => "config",
            IdKind::SystemFileSlot => "system_file_slot",
            IdKind::Rule => "rule",
            IdKind::Row => "row",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocumentError {
    Io {
        path: String,
        message: String,
    },
    MissingDirectory {
        path: String,
    },
    UnknownSchemaId {
        location: String,
        schema: String,
    },
    UnsupportedSchemaVersion {
        location: String,
        schema: String,
        version: i64,
    },
    UnexpectedSchemaId {
        location: String,
        expected: String,
        found: String,
    },
    InvalidDocument {
        location: String,
        schema: String,
        message: String,
    },
    UnknownRef {
        location: String,
        kind: RefKind,
        reference: String,
    },
    DuplicateId {
        location: String,
        kind: IdKind,
        id: String,
    },
}

impl DocumentError {
    pub fn code(&self) -> &'static str {
        match self {
            DocumentError::Io { .. } => "io_error",
            DocumentError::MissingDirectory { .. } => "missing_directory",
            DocumentError::UnknownSchemaId { .. } => "unknown_schema_id",
            DocumentError::UnsupportedSchemaVersion { .. } => "unsupported_schema_version",
            DocumentError::UnexpectedSchemaId { .. } => "unexpected_schema_id",
            DocumentError::InvalidDocument { .. } => "invalid_document",
            DocumentError::UnknownRef { .. } => "unknown_ref",
            DocumentError::DuplicateId { .. } => "duplicate_id",
        }
    }
}

impl fmt::Display for DocumentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DocumentError::Io { path, message } => {
                write!(formatter, "cannot read \"{}\": {}", path, message)
            }
            DocumentError::MissingDirectory { path } => {
                write!(formatter, "missing directory \"{}\"", path)
            }
            DocumentError::UnknownSchemaId { location, schema } => {
                write!(
                    formatter,
                    "unknown schema id \"{}\" at {}",
                    schema, location
                )
            }
            DocumentError::UnsupportedSchemaVersion {
                location,
                schema,
                version,
            } => write!(
                formatter,
                "unsupported schema version {} for \"{}\" at {} (supported {})",
                version, schema, location, SUPPORTED_DOCUMENT_VERSION
            ),
            DocumentError::UnexpectedSchemaId {
                location,
                expected,
                found,
            } => write!(
                formatter,
                "expected schema id \"{}\" at {}, found \"{}\"",
                expected, location, found
            ),
            DocumentError::InvalidDocument {
                location,
                schema,
                message,
            } => write!(
                formatter,
                "invalid \"{}\" document at {}: {}",
                schema, location, message
            ),
            DocumentError::UnknownRef {
                location,
                kind,
                reference,
            } => write!(
                formatter,
                "unknown {} ref \"{}\" at {}",
                kind.as_str(),
                reference,
                location
            ),
            DocumentError::DuplicateId { location, kind, id } => {
                write!(
                    formatter,
                    "duplicate {} id \"{}\" at {}",
                    kind.as_str(),
                    id,
                    location
                )
            }
        }
    }
}

impl std::error::Error for DocumentError {}

pub(crate) fn invalid(location: &str, schema: &str, message: impl Into<String>) -> DocumentError {
    DocumentError::InvalidDocument {
        location: location.to_string(),
        schema: schema.to_string(),
        message: message.into(),
    }
}

pub(crate) fn object_value<'a>(
    value: &'a Json,
    what: &str,
    schema_id: &str,
    location: &str,
) -> Result<&'a BTreeMap<String, Json>, DocumentError> {
    json::require_object(value, what).map_err(|message| invalid(location, schema_id, message))
}

fn array_value<'a>(
    value: &'a Json,
    what: &str,
    schema_id: &str,
    location: &str,
) -> Result<&'a [Json], DocumentError> {
    json::require_array(value, what).map_err(|message| invalid(location, schema_id, message))
}

fn string_value<'a>(
    value: &'a Json,
    what: &str,
    schema_id: &str,
    location: &str,
) -> Result<&'a str, DocumentError> {
    json::require_string(value, what).map_err(|message| invalid(location, schema_id, message))
}

pub(crate) fn string_field<'a>(
    object: &'a BTreeMap<String, Json>,
    key: &str,
    schema_id: &str,
    location: &str,
) -> Result<&'a str, DocumentError> {
    let value = object
        .get(key)
        .ok_or_else(|| invalid(location, schema_id, format!("missing field \"{}\"", key)))?;
    string_value(value, &format!("field \"{}\"", key), schema_id, location)
}

pub(crate) fn optional_string_field(
    object: &BTreeMap<String, Json>,
    key: &str,
    schema_id: &str,
    location: &str,
) -> Result<Option<String>, DocumentError> {
    match object.get(key) {
        None => Ok(None),
        Some(Json::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(invalid(
            location,
            schema_id,
            format!("field \"{}\" must be a string", key),
        )),
    }
}

/// Dots separate the segments of an option path, so no option key contains one. Every option key
/// is checked with this rule, whether it is read from a document or generated from probe output.
pub(crate) fn option_key_has_dots(key: &str) -> bool {
    key.contains('.')
}

/// The stricter rule for keys that probe output and probe specs introduce: such a key also becomes
/// a name in generated paths and so may not carry a path separator or NUL. Option keys read from
/// a catalog document are not held to this rule, which keeps existing documents valid.
pub(crate) fn option_key_is_path_safe(key: &str) -> bool {
    !key.contains(['/', '\\', '\0'])
}

pub(crate) fn validate_config_key_text(key: &str) -> Result<(), String> {
    if key.is_empty() || key.contains(['\0', '\n', '\r', '=']) || key.trim().is_empty() {
        Err(format!("config key \"{}\" is invalid", key))
    } else {
        Ok(())
    }
}

fn string_array(
    value: &Json,
    what: &str,
    schema_id: &str,
    location: &str,
) -> Result<Vec<String>, DocumentError> {
    let mut result = Vec::new();
    for item in array_value(value, what, schema_id, location)? {
        result.push(string_value(item, what, schema_id, location)?.to_string());
    }
    Ok(result)
}

fn check_document_header(
    value: &Json,
    kind: DocumentKind,
    location: &str,
) -> Result<(), DocumentError> {
    let schema_id = kind.schema_id();
    let object = object_value(value, "document", schema_id, location)?;
    let found_schema = match object.get("schema") {
        Some(Json::String(text)) if !text.is_empty() => text,
        Some(_) => {
            return Err(invalid(
                location,
                schema_id,
                "field \"schema\" must be a non-empty string",
            ))
        }
        None => return Err(invalid(location, schema_id, "missing field \"schema\"")),
    };
    if found_schema != schema_id {
        return Err(DocumentError::UnexpectedSchemaId {
            location: location.to_string(),
            expected: schema_id.to_string(),
            found: found_schema.clone(),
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
    schema::validate_schema(schema_id, value).map_err(|error| {
        invalid(
            location,
            schema_id,
            error
                .strip_prefix(&format!("{} schema violation: ", schema_id))
                .unwrap_or(&error)
                .to_string(),
        )
    })
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CatalogRef {
    pub name: String,
    pub version: String,
}

impl CatalogRef {
    pub fn parse(text: &str) -> Result<Self, String> {
        let Some((name, version)) = text.split_once('@') else {
            return Err(format!(
                "invalid catalog ref \"{}\": expected <name>@<version-or-alias>",
                text
            ));
        };
        if name.is_empty() || version.is_empty() || version.contains('@') {
            return Err(format!(
                "invalid catalog ref \"{}\": expected <name>@<version-or-alias>",
                text
            ));
        }
        Ok(CatalogRef {
            name: name.to_string(),
            version: version.to_string(),
        })
    }
}

impl fmt::Display for CatalogRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}@{}", self.name, self.version)
    }
}

pub(crate) fn parse_catalog_ref(
    text: &str,
    schema_id: &str,
    location: &str,
) -> Result<CatalogRef, DocumentError> {
    CatalogRef::parse(text).map_err(|error| invalid(location, schema_id, error))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionOrigin {
    Manual,
    Probe,
}

impl OptionOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            OptionOrigin::Manual => "manual",
            OptionOrigin::Probe => "probe",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValueType {
    Enum(Vec<String>),
}

impl ValueType {
    pub fn values(&self) -> &[String] {
        match self {
            ValueType::Enum(values) => values,
        }
    }
}

fn parse_value_type(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<ValueType, DocumentError> {
    let object = object_value(value, "type", schema_id, location)?;
    let enum_value = object
        .get("enum")
        .ok_or_else(|| invalid(location, schema_id, "type has no enum array"))?;
    let values = string_array(enum_value, "type.enum", schema_id, location)?;
    if values.is_empty() {
        return Err(invalid(location, schema_id, "type.enum must not be empty"));
    }
    let mut seen = BTreeSet::new();
    for item in &values {
        if !seen.insert(item.as_str()) {
            return Err(invalid(
                location,
                schema_id,
                format!("type.enum has duplicate value \"{}\"", item),
            ));
        }
    }
    Ok(ValueType::Enum(values))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionMetadata {
    pub label: String,
    pub description: Option<String>,
    pub category: Option<String>,
    pub value_labels: Option<BTreeMap<String, String>>,
}

impl OptionMetadata {
    pub(crate) fn to_json(&self) -> Json {
        let mut object = Json::object();
        object.insert("label", Json::String(self.label.clone()));
        if let Some(description) = &self.description {
            object.insert("description", Json::String(description.clone()));
        }
        if let Some(category) = &self.category {
            object.insert("category", Json::String(category.clone()));
        }
        if let Some(value_labels) = &self.value_labels {
            let mut labels = Json::object();
            for (value, label) in value_labels {
                labels.insert(value.clone(), Json::String(label.clone()));
            }
            object.insert("valueLabels", labels);
        }
        object
    }
}

fn parse_option_metadata(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<OptionMetadata, DocumentError> {
    let object = object_value(value, "metadata", schema_id, location)?;
    let value_labels = match object.get("valueLabels") {
        None => None,
        Some(value_labels_value) => {
            let labels_object = object_value(
                value_labels_value,
                "metadata.valueLabels",
                schema_id,
                location,
            )?;
            let mut labels = BTreeMap::new();
            for (value, label_value) in labels_object {
                let label = string_value(label_value, "value label", schema_id, location)?;
                labels.insert(value.clone(), label.to_string());
            }
            Some(labels)
        }
    };
    Ok(OptionMetadata {
        label: string_field(object, "label", schema_id, location)?.to_string(),
        description: optional_string_field(object, "description", schema_id, location)?,
        category: optional_string_field(object, "category", schema_id, location)?,
        value_labels,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetKeyTarget {
    Retroarch,
    Core,
}

impl SetKeyTarget {
    pub fn as_str(self) -> &'static str {
        match self {
            SetKeyTarget::Retroarch => "retroarch",
            SetKeyTarget::Core => "core",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    ContentSuffix {
        suffix: String,
    },
    AddArgs {
        args: Vec<String>,
    },
    LinkContent {
        name: String,
    },
    WriteFile {
        name: String,
        template: String,
    },
    SetKey {
        target: SetKeyTarget,
        key: String,
        value: String,
    },
    WrapWith {
        tool: CatalogRef,
    },
}

impl Action {
    pub(crate) fn to_json(&self) -> Json {
        let mut object = Json::object();
        match self {
            Action::ContentSuffix { suffix } => {
                object.insert("action", Json::String("contentSuffix".to_string()));
                object.insert("suffix", Json::String(suffix.clone()));
            }
            Action::AddArgs { args } => {
                object.insert("action", Json::String("addArgs".to_string()));
                object.insert(
                    "args",
                    Json::Array(args.iter().cloned().map(Json::String).collect()),
                );
            }
            Action::LinkContent { name } => {
                object.insert("action", Json::String("linkContent".to_string()));
                object.insert("name", Json::String(name.clone()));
            }
            Action::WriteFile { name, template } => {
                object.insert("action", Json::String("writeFile".to_string()));
                object.insert("name", Json::String(name.clone()));
                object.insert("template", Json::String(template.clone()));
            }
            Action::SetKey { target, key, value } => {
                object.insert("action", Json::String("setKey".to_string()));
                object.insert("target", Json::String(target.as_str().to_string()));
                object.insert("key", Json::String(key.clone()));
                object.insert("value", Json::String(value.clone()));
            }
            Action::WrapWith { tool } => {
                object.insert("action", Json::String("wrapWith".to_string()));
                object.insert("tool", Json::String(tool.to_string()));
            }
        }
        object
    }
}

fn parse_action(value: &Json, schema_id: &str, location: &str) -> Result<Action, DocumentError> {
    let object = object_value(value, "action", schema_id, location)?;
    let action = string_field(object, "action", schema_id, location)?;
    match action {
        "contentSuffix" => Ok(Action::ContentSuffix {
            suffix: string_field(object, "suffix", schema_id, location)?.to_string(),
        }),
        "addArgs" => {
            let args_value = object
                .get("args")
                .ok_or_else(|| invalid(location, schema_id, "addArgs has no args"))?;
            Ok(Action::AddArgs {
                args: string_array(args_value, "args", schema_id, location)?,
            })
        }
        "linkContent" => Ok(Action::LinkContent {
            name: string_field(object, "name", schema_id, location)?.to_string(),
        }),
        "writeFile" => Ok(Action::WriteFile {
            name: string_field(object, "name", schema_id, location)?.to_string(),
            template: string_field(object, "template", schema_id, location)?.to_string(),
        }),
        "setKey" => {
            let target = match string_field(object, "target", schema_id, location)? {
                "retroarch" => SetKeyTarget::Retroarch,
                "core" => SetKeyTarget::Core,
                other => {
                    return Err(invalid(
                        location,
                        schema_id,
                        format!("unknown setKey target \"{}\"", other),
                    ))
                }
            };
            Ok(Action::SetKey {
                target,
                key: string_field(object, "key", schema_id, location)?.to_string(),
                value: string_field(object, "value", schema_id, location)?.to_string(),
            })
        }
        "wrapWith" => Ok(Action::WrapWith {
            tool: parse_catalog_ref(
                string_field(object, "tool", schema_id, location)?,
                schema_id,
                location,
            )?,
        }),
        other => Err(invalid(
            location,
            schema_id,
            format!("unknown action kind \"{}\"", other),
        )),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionDef {
    pub key: String,
    pub origin: OptionOrigin,
    pub value_type: ValueType,
    pub default: String,
    pub metadata: OptionMetadata,
    pub apply: Option<BTreeMap<String, Vec<Action>>>,
}

impl OptionDef {
    pub(crate) fn to_json(&self) -> Json {
        let mut object = Json::object();
        object.insert("key", Json::String(self.key.clone()));
        object.insert("origin", Json::String(self.origin.as_str().to_string()));
        let mut type_object = Json::object();
        type_object.insert(
            "enum",
            Json::Array(
                self.value_type
                    .values()
                    .iter()
                    .cloned()
                    .map(Json::String)
                    .collect(),
            ),
        );
        object.insert("type", type_object);
        object.insert("default", Json::String(self.default.clone()));
        object.insert("metadata", self.metadata.to_json());
        if let Some(apply) = &self.apply {
            let mut apply_object = Json::object();
            for (value, actions) in apply {
                apply_object.insert(
                    value.clone(),
                    Json::Array(actions.iter().map(Action::to_json).collect()),
                );
            }
            object.insert("apply", apply_object);
        }
        object
    }
}

fn parse_option_def(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<OptionDef, DocumentError> {
    let object = object_value(value, "option definition", schema_id, location)?;
    let key = string_field(object, "key", schema_id, location)?.to_string();
    if option_key_has_dots(&key) {
        return Err(invalid(
            location,
            schema_id,
            format!("option key \"{}\" must not contain dots", key),
        ));
    }
    let origin = match string_field(object, "origin", schema_id, location)? {
        "manual" => OptionOrigin::Manual,
        "probe" => OptionOrigin::Probe,
        other => {
            return Err(invalid(
                location,
                schema_id,
                format!("unknown option origin \"{}\"", other),
            ))
        }
    };
    let type_value = object
        .get("type")
        .ok_or_else(|| invalid(location, schema_id, "option has no type"))?;
    let value_type = parse_value_type(type_value, schema_id, location)?;
    let default = string_field(object, "default", schema_id, location)?.to_string();
    if !value_type.values().iter().any(|item| item == &default) {
        return Err(invalid(
            location,
            schema_id,
            format!(
                "option \"{}\" default \"{}\" is not one of its values",
                key, default
            ),
        ));
    }
    let metadata_value = object
        .get("metadata")
        .ok_or_else(|| invalid(location, schema_id, "option has no metadata"))?;
    let metadata = parse_option_metadata(metadata_value, schema_id, location)?;
    if let Some(value_labels) = &metadata.value_labels {
        for (value, label) in value_labels {
            if !value_type.values().iter().any(|item| item == value) {
                return Err(invalid(
                    location,
                    schema_id,
                    format!(
                        "option \"{}\" valueLabels key \"{}\" is not one of its values",
                        key, value
                    ),
                ));
            }
            if label.is_empty() {
                return Err(invalid(
                    location,
                    schema_id,
                    format!(
                        "option \"{}\" valueLabels label for \"{}\" must not be empty",
                        key, value
                    ),
                ));
            }
        }
    }
    let apply = match object.get("apply") {
        None => None,
        Some(apply_value) => Some(parse_option_apply(
            apply_value,
            &key,
            &value_type,
            schema_id,
            location,
        )?),
    };
    Ok(OptionDef {
        key,
        origin,
        value_type,
        default,
        metadata,
        apply,
    })
}

fn parse_option_apply(
    value: &Json,
    key: &str,
    value_type: &ValueType,
    schema_id: &str,
    location: &str,
) -> Result<BTreeMap<String, Vec<Action>>, DocumentError> {
    let apply_object = object_value(value, "apply", schema_id, location)?;
    let mut apply = BTreeMap::new();
    for (option_value, actions_value) in apply_object {
        if !value_type.values().iter().any(|item| item == option_value) {
            return Err(invalid(
                location,
                schema_id,
                format!(
                    "option \"{}\" apply value \"{}\" is not one of its values",
                    key, option_value
                ),
            ));
        }
        let actions_array = array_value(actions_value, "apply actions", schema_id, location)?;
        let mut actions = Vec::new();
        for action_value in actions_array {
            actions.push(parse_action(action_value, schema_id, location)?);
        }
        apply.insert(option_value.clone(), actions);
    }
    Ok(apply)
}

pub(crate) fn parse_core_option_apply(
    key: &str,
    value: &Json,
    value_type: &ValueType,
) -> Result<Option<BTreeMap<String, Vec<Action>>>, DocumentError> {
    let schema_id = RETROARCH_CORE_SCHEMA_ID;
    let location = "<json>";
    schema::validate_core_option_apply_schema(value)
        .map_err(|error| invalid(location, schema_id, error))?;
    parse_option_apply(value, key, value_type, schema_id, location).map(Some)
}

fn parse_option_defs(
    value: &Json,
    field: &str,
    schema_id: &str,
    location: &str,
    duplicate_kind: IdKind,
) -> Result<Vec<OptionDef>, DocumentError> {
    let mut options = Vec::new();
    let mut keys = BTreeSet::new();
    for option_value in array_value(value, field, schema_id, location)? {
        let option = parse_option_def(option_value, schema_id, location)?;
        if !keys.insert(option.key.clone()) {
            return Err(DocumentError::DuplicateId {
                location: location.to_string(),
                kind: duplicate_kind,
                id: option.key.clone(),
            });
        }
        options.push(option);
    }
    Ok(options)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DistributionMetadata {
    pub distribution_name: String,
    pub semver: Option<String>,
    pub released_at: Option<String>,
    pub git_repo: Option<String>,
    pub git_commit_sha1: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigPlacement {
    pub post_include_keys: Vec<String>,
}

fn parse_config_placement(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<ConfigPlacement, DocumentError> {
    let object = object_value(value, "configPlacement", schema_id, location)?;
    let keys_value = object.get("postIncludeKeys").ok_or_else(|| {
        invalid(
            location,
            schema_id,
            "missing field \"configPlacement.postIncludeKeys\"",
        )
    })?;
    let mut keys = Vec::new();
    let mut seen = BTreeSet::new();
    for item in array_value(
        keys_value,
        "configPlacement.postIncludeKeys",
        schema_id,
        location,
    )? {
        let key = string_value(item, "postIncludeKeys entry", schema_id, location)?;
        validate_config_key_text(key).map_err(|message| invalid(location, schema_id, message))?;
        if !seen.insert(key.to_string()) {
            return Err(DocumentError::DuplicateId {
                location: location.to_string(),
                kind: IdKind::Config,
                id: key.to_string(),
            });
        }
        keys.push(key.to_string());
    }
    Ok(ConfigPlacement {
        post_include_keys: keys,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetroarchDistribution {
    pub name: String,
    pub release: String,
    pub metadata: DistributionMetadata,
    pub exec: String,
    pub base_config: String,
    pub config: Vec<OptionDef>,
    pub config_placement: Option<ConfigPlacement>,
}

impl RetroarchDistribution {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, "<json>")
    }

    pub(crate) fn parse_at(value: &Json, location: &str) -> Result<Self, DocumentError> {
        let kind = DocumentKind::RetroarchDistribution;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        let name = string_field(object, "name", schema_id, location)?.to_string();
        let release = string_field(object, "release", schema_id, location)?.to_string();
        let metadata_value = object
            .get("metadata")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"metadata\""))?;
        let metadata_object = object_value(metadata_value, "metadata", schema_id, location)?;
        let metadata = DistributionMetadata {
            distribution_name: string_field(
                metadata_object,
                "distributionName",
                schema_id,
                location,
            )?
            .to_string(),
            semver: optional_string_field(metadata_object, "semver", schema_id, location)?,
            released_at: optional_string_field(metadata_object, "releasedAt", schema_id, location)?,
            git_repo: optional_string_field(metadata_object, "gitRepo", schema_id, location)?,
            git_commit_sha1: optional_string_field(
                metadata_object,
                "gitCommitSha1",
                schema_id,
                location,
            )?,
        };
        let exec = string_field(object, "exec", schema_id, location)?.to_string();
        let base_config = string_field(object, "baseConfig", schema_id, location)?.to_string();
        let config_value = object
            .get("config")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"config\""))?;
        let config =
            parse_option_defs(config_value, "config", schema_id, location, IdKind::Config)?;
        let config_placement = match object.get("configPlacement") {
            None => None,
            Some(value) => Some(parse_config_placement(value, schema_id, location)?),
        };
        Ok(RetroarchDistribution {
            name,
            release,
            metadata,
            exec,
            base_config,
            config,
            config_placement,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreMetadata {
    pub display_name: String,
    pub corename: Option<String>,
    pub license: Option<String>,
    pub authors: Option<Vec<String>>,
    pub description: Option<String>,
    pub git_repo: Option<String>,
    pub git_commit_sha1: Option<String>,
}

impl CoreMetadata {
    pub(crate) fn to_json(&self) -> Json {
        let mut object = Json::object();
        object.insert("displayName", Json::String(self.display_name.clone()));
        if let Some(corename) = &self.corename {
            object.insert("corename", Json::String(corename.clone()));
        }
        if let Some(license) = &self.license {
            object.insert("license", Json::String(license.clone()));
        }
        if let Some(authors) = &self.authors {
            object.insert(
                "authors",
                Json::Array(authors.iter().cloned().map(Json::String).collect()),
            );
        }
        if let Some(description) = &self.description {
            object.insert("description", Json::String(description.clone()));
        }
        if let Some(git_repo) = &self.git_repo {
            object.insert("gitRepo", Json::String(git_repo.clone()));
        }
        if let Some(git_commit_sha1) = &self.git_commit_sha1 {
            object.insert("gitCommitSha1", Json::String(git_commit_sha1.clone()));
        }
        object
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreFlavor {
    pub library: String,
    pub libretro_directory: Option<String>,
}

impl CoreFlavor {
    pub(crate) fn to_json(&self) -> Json {
        let mut object = Json::object();
        object.insert("library", Json::String(self.library.clone()));
        if let Some(libretro_directory) = &self.libretro_directory {
            object.insert(
                "libretroDirectory",
                Json::String(libretro_directory.clone()),
            );
        }
        object
    }
}

fn parse_core_flavors(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<BTreeMap<String, CoreFlavor>, DocumentError> {
    let object = object_value(value, "flavors", schema_id, location)?;
    let mut flavors = BTreeMap::new();
    for (flavor_id, flavor_value) in object {
        if flavor_id.is_empty() {
            return Err(invalid(
                location,
                schema_id,
                "flavors key must not be empty",
            ));
        }
        let flavor_object = object_value(
            flavor_value,
            &format!("flavors.{}", flavor_id),
            schema_id,
            location,
        )?;
        let library = string_field(flavor_object, "library", schema_id, location)?.to_string();
        let libretro_directory =
            optional_string_field(flavor_object, "libretroDirectory", schema_id, location)?;
        flavors.insert(
            flavor_id.clone(),
            CoreFlavor {
                library,
                libretro_directory,
            },
        );
    }
    Ok(flavors)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetroarchCore {
    pub name: String,
    pub release: String,
    pub metadata: CoreMetadata,
    pub library: String,
    pub engine: Option<String>,
    pub flavors: Option<BTreeMap<String, CoreFlavor>>,
    pub supported_extensions: Vec<String>,
    pub options: Vec<OptionDef>,
}

impl RetroarchCore {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, "<json>")
    }

    pub(crate) fn parse_at(value: &Json, location: &str) -> Result<Self, DocumentError> {
        let kind = DocumentKind::RetroarchCore;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        let name = string_field(object, "name", schema_id, location)?.to_string();
        let release = string_field(object, "release", schema_id, location)?.to_string();
        let metadata_value = object
            .get("metadata")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"metadata\""))?;
        let metadata_object = object_value(metadata_value, "metadata", schema_id, location)?;
        let authors = match metadata_object.get("authors") {
            None => None,
            Some(value) => Some(string_array(
                value,
                "metadata.authors",
                schema_id,
                location,
            )?),
        };
        let metadata = CoreMetadata {
            display_name: string_field(metadata_object, "displayName", schema_id, location)?
                .to_string(),
            corename: optional_string_field(metadata_object, "corename", schema_id, location)?,
            license: optional_string_field(metadata_object, "license", schema_id, location)?,
            authors,
            description: optional_string_field(
                metadata_object,
                "description",
                schema_id,
                location,
            )?,
            git_repo: optional_string_field(metadata_object, "gitRepo", schema_id, location)?,
            git_commit_sha1: optional_string_field(
                metadata_object,
                "gitCommitSha1",
                schema_id,
                location,
            )?,
        };
        let library = string_field(object, "library", schema_id, location)?.to_string();
        let engine = optional_string_field(object, "engine", schema_id, location)?;
        let flavors = match object.get("flavors") {
            None => None,
            Some(value) => Some(parse_core_flavors(value, schema_id, location)?),
        };
        let supported_extensions = match object.get("supportedExtensions") {
            None => Vec::new(),
            Some(value) => string_array(value, "supportedExtensions", schema_id, location)?,
        };
        let options_value = object
            .get("options")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"options\""))?;
        let options = parse_option_defs(
            options_value,
            "options",
            schema_id,
            location,
            IdKind::Option,
        )?;
        Ok(RetroarchCore {
            name,
            release,
            metadata,
            library,
            engine,
            flavors,
            supported_extensions,
            options,
        })
    }

    pub fn to_json(&self) -> Json {
        let mut object = Json::object();
        object.insert("schema", Json::String(RETROARCH_CORE_SCHEMA_ID.to_string()));
        object.insert("version", Json::Number(SUPPORTED_DOCUMENT_VERSION));
        object.insert("name", Json::String(self.name.clone()));
        object.insert("release", Json::String(self.release.clone()));
        object.insert("metadata", self.metadata.to_json());
        object.insert("library", Json::String(self.library.clone()));
        if let Some(engine) = &self.engine {
            object.insert("engine", Json::String(engine.clone()));
        }
        if let Some(flavors) = &self.flavors {
            let mut flavors_object = Json::object();
            for (flavor_id, flavor) in flavors {
                flavors_object.insert(flavor_id.clone(), flavor.to_json());
            }
            object.insert("flavors", flavors_object);
        }
        object.insert(
            "supportedExtensions",
            Json::Array(
                self.supported_extensions
                    .iter()
                    .cloned()
                    .map(Json::String)
                    .collect(),
            ),
        );
        object.insert(
            "options",
            Json::Array(self.options.iter().map(OptionDef::to_json).collect()),
        );
        object
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Aliases {
    pub distributions: BTreeMap<String, BTreeMap<String, String>>,
    pub cores: BTreeMap<String, BTreeMap<String, String>>,
    pub executables: BTreeMap<String, BTreeMap<String, String>>,
    pub tools: BTreeMap<String, BTreeMap<String, String>>,
}

fn parse_alias_section(
    object: &BTreeMap<String, Json>,
    key: &str,
    schema_id: &str,
    location: &str,
) -> Result<BTreeMap<String, BTreeMap<String, String>>, DocumentError> {
    let Some(value) = object.get(key) else {
        return Ok(BTreeMap::new());
    };
    let section = object_value(value, key, schema_id, location)?;
    let mut result = BTreeMap::new();
    for (name, table_value) in section {
        if name.is_empty() {
            return Err(invalid(
                location,
                schema_id,
                format!("{} name must not be empty", key),
            ));
        }
        let table = object_value(table_value, key, schema_id, location)?;
        let mut entries = BTreeMap::new();
        for (alias, target_value) in table {
            if alias.is_empty() {
                return Err(invalid(
                    location,
                    schema_id,
                    format!("{} alias must not be empty", key),
                ));
            }
            let target = string_value(target_value, "alias target", schema_id, location)?;
            entries.insert(alias.clone(), target.to_string());
        }
        result.insert(name.clone(), entries);
    }
    Ok(result)
}

impl Aliases {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, "<json>")
    }

    pub(crate) fn parse_at(value: &Json, location: &str) -> Result<Self, DocumentError> {
        let kind = DocumentKind::Aliases;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        Ok(Aliases {
            distributions: parse_alias_section(object, "distributions", schema_id, location)?,
            cores: parse_alias_section(object, "cores", schema_id, location)?,
            executables: parse_alias_section(object, "executables", schema_id, location)?,
            tools: parse_alias_section(object, "tools", schema_id, location)?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemFileMetadata {
    pub name: String,
    pub git_repo: Option<String>,
    pub git_commit_sha1: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemFile {
    pub id: String,
    pub path: String,
    pub metadata: SystemFileMetadata,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemFiles {
    pub files: Vec<SystemFile>,
}

impl SystemFiles {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, "<json>")
    }

    pub(crate) fn parse_at(value: &Json, location: &str) -> Result<Self, DocumentError> {
        let kind = DocumentKind::SystemFiles;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        let files_value = object
            .get("files")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"files\""))?;
        let mut files = Vec::new();
        let mut ids = BTreeSet::new();
        for file_value in array_value(files_value, "files", schema_id, location)? {
            let file_object = object_value(file_value, "system file", schema_id, location)?;
            let id = string_field(file_object, "id", schema_id, location)?.to_string();
            if !ids.insert(id.clone()) {
                return Err(DocumentError::DuplicateId {
                    location: location.to_string(),
                    kind: IdKind::SystemFile,
                    id,
                });
            }
            let path = string_field(file_object, "path", schema_id, location)?.to_string();
            let metadata_value = file_object
                .get("metadata")
                .ok_or_else(|| invalid(location, schema_id, "system file has no metadata"))?;
            let metadata_object = object_value(metadata_value, "metadata", schema_id, location)?;
            let metadata = SystemFileMetadata {
                name: string_field(metadata_object, "name", schema_id, location)?.to_string(),
                git_repo: optional_string_field(metadata_object, "gitRepo", schema_id, location)?,
                git_commit_sha1: optional_string_field(
                    metadata_object,
                    "gitCommitSha1",
                    schema_id,
                    location,
                )?,
            };
            files.push(SystemFile { id, path, metadata });
        }
        Ok(SystemFiles { files })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tool {
    pub name: String,
    pub release: String,
    pub exec: String,
}

impl Tool {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, "<json>")
    }

    pub(crate) fn parse_at(value: &Json, location: &str) -> Result<Self, DocumentError> {
        let kind = DocumentKind::Tool;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        Ok(Tool {
            name: string_field(object, "name", schema_id, location)?.to_string(),
            release: string_field(object, "release", schema_id, location)?.to_string(),
            exec: string_field(object, "exec", schema_id, location)?.to_string(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutableMetadata {
    pub display_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenericExecutable {
    pub name: String,
    pub release: String,
    pub metadata: ExecutableMetadata,
    pub exec: String,
}

impl GenericExecutable {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, "<json>")
    }

    pub(crate) fn parse_at(value: &Json, location: &str) -> Result<Self, DocumentError> {
        let kind = DocumentKind::GenericExecutable;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        let metadata_value = object
            .get("metadata")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"metadata\""))?;
        let metadata_object = object_value(metadata_value, "metadata", schema_id, location)?;
        Ok(GenericExecutable {
            name: string_field(object, "name", schema_id, location)?.to_string(),
            release: string_field(object, "release", schema_id, location)?.to_string(),
            metadata: ExecutableMetadata {
                display_name: string_field(metadata_object, "displayName", schema_id, location)?
                    .to_string(),
            },
            exec: string_field(object, "exec", schema_id, location)?.to_string(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceSet {
    pub choices: Vec<CatalogRef>,
    pub default: CatalogRef,
}

fn parse_choice_set(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<ChoiceSet, DocumentError> {
    let object = object_value(value, "choices", schema_id, location)?;
    let choices_value = object
        .get("choices")
        .ok_or_else(|| invalid(location, schema_id, "missing field \"choices\""))?;
    let mut choices = Vec::new();
    let mut seen = BTreeSet::new();
    for choice in array_value(choices_value, "choices", schema_id, location)? {
        let text = string_value(choice, "choice", schema_id, location)?;
        let reference = parse_catalog_ref(text, schema_id, location)?;
        if !seen.insert(reference.to_string()) {
            return Err(invalid(
                location,
                schema_id,
                format!("duplicate choice ref \"{}\"", reference),
            ));
        }
        choices.push(reference);
    }
    let default_text = string_field(object, "default", schema_id, location)?;
    let default = parse_catalog_ref(default_text, schema_id, location)?;
    if !choices.iter().any(|choice| choice == &default) {
        return Err(invalid(
            location,
            schema_id,
            format!("default ref \"{}\" is not listed in choices", default),
        ));
    }
    Ok(ChoiceSet { choices, default })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigExposure {
    pub exposed: Vec<String>,
    pub fixed: BTreeMap<String, String>,
}

fn parse_config_exposure(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<ConfigExposure, DocumentError> {
    let object = object_value(value, "config", schema_id, location)?;
    let exposed_value = object
        .get("exposed")
        .ok_or_else(|| invalid(location, schema_id, "missing field \"exposed\""))?;
    let mut exposed = Vec::new();
    let mut exposed_keys = BTreeSet::new();
    for item in array_value(exposed_value, "exposed", schema_id, location)? {
        let key = string_value(item, "exposed key", schema_id, location)?.to_string();
        if key.contains('.') {
            return Err(invalid(
                location,
                schema_id,
                format!("config key \"{}\" must not contain dots", key),
            ));
        }
        if !exposed_keys.insert(key.clone()) {
            return Err(DocumentError::DuplicateId {
                location: location.to_string(),
                kind: IdKind::Config,
                id: key,
            });
        }
        exposed.push(key);
    }
    let fixed_value = object
        .get("fixed")
        .ok_or_else(|| invalid(location, schema_id, "missing field \"fixed\""))?;
    let fixed_object = object_value(fixed_value, "fixed", schema_id, location)?;
    let mut fixed = BTreeMap::new();
    for (key, item) in fixed_object {
        if key.contains('.') {
            return Err(invalid(
                location,
                schema_id,
                format!("config key \"{}\" must not contain dots", key),
            ));
        }
        if exposed_keys.contains(key) {
            return Err(invalid(
                location,
                schema_id,
                format!("config key \"{}\" is both exposed and fixed", key),
            ));
        }
        let text = string_value(item, "fixed value", schema_id, location)?;
        fixed.insert(key.clone(), text.to_string());
    }
    Ok(ConfigExposure { exposed, fixed })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreChoices {
    pub choices: Vec<CatalogRef>,
    pub default: CatalogRef,
    pub per_core: BTreeMap<String, ConfigExposure>,
}

fn parse_core_choices(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<CoreChoices, DocumentError> {
    let object = object_value(value, "cores", schema_id, location)?;
    let choices_value = object
        .get("choices")
        .ok_or_else(|| invalid(location, schema_id, "missing field \"choices\""))?;
    let mut choices = Vec::new();
    let mut choice_names = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for choice in array_value(choices_value, "choices", schema_id, location)? {
        let text = string_value(choice, "choice", schema_id, location)?;
        let reference = parse_catalog_ref(text, schema_id, location)?;
        if !seen.insert(reference.to_string()) {
            return Err(invalid(
                location,
                schema_id,
                format!("duplicate core choice ref \"{}\"", reference),
            ));
        }
        choice_names.insert(reference.name.clone());
        choices.push(reference);
    }
    let default_text = string_field(object, "default", schema_id, location)?;
    let default = parse_catalog_ref(default_text, schema_id, location)?;
    if !choices.iter().any(|choice| choice == &default) {
        return Err(invalid(
            location,
            schema_id,
            format!("default core ref \"{}\" is not listed in choices", default),
        ));
    }
    let per_core_value = object
        .get("perCore")
        .ok_or_else(|| invalid(location, schema_id, "missing field \"perCore\""))?;
    let per_core_object = object_value(per_core_value, "perCore", schema_id, location)?;
    let mut per_core = BTreeMap::new();
    for (name, exposure_value) in per_core_object {
        if !choice_names.contains(name) {
            return Err(invalid(
                location,
                schema_id,
                format!("perCore names core \"{}\" which is not in choices", name),
            ));
        }
        per_core.insert(
            name.clone(),
            parse_config_exposure(exposure_value, schema_id, location)?,
        );
    }
    Ok(CoreChoices {
        choices,
        default,
        per_core,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemFileSlot {
    pub slot: String,
    pub link_name: String,
    pub required: bool,
    pub choices: Vec<String>,
    pub default: Option<String>,
}

fn parse_system_file_slot(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<SystemFileSlot, DocumentError> {
    let object = object_value(value, "system-file slot", schema_id, location)?;
    let slot = string_field(object, "slot", schema_id, location)?.to_string();
    if slot.contains('.') {
        return Err(invalid(
            location,
            schema_id,
            format!("system-file slot \"{}\" must not contain dots", slot),
        ));
    }
    let link_name = string_field(object, "linkName", schema_id, location)?.to_string();
    let required = object
        .get("required")
        .and_then(Json::as_bool)
        .ok_or_else(|| invalid(location, schema_id, "field \"required\" must be a boolean"))?;
    let choices_value = object
        .get("choices")
        .ok_or_else(|| invalid(location, schema_id, "missing field \"choices\""))?;
    let choices = string_array(choices_value, "slot choices", schema_id, location)?;
    let mut choice_ids = BTreeSet::new();
    for choice in &choices {
        if !choice_ids.insert(choice.as_str()) {
            return Err(DocumentError::DuplicateId {
                location: location.to_string(),
                kind: IdKind::SystemFile,
                id: choice.clone(),
            });
        }
    }
    let default = match object.get("default") {
        Some(Json::Null) => None,
        Some(Json::String(text)) => Some(text.clone()),
        Some(_) => {
            return Err(invalid(
                location,
                schema_id,
                "slot default must be a string or null",
            ))
        }
        None => return Err(invalid(location, schema_id, "missing field \"default\"")),
    };
    if required && default.is_none() {
        return Err(invalid(
            location,
            schema_id,
            format!(
                "required system-file slot \"{}\" needs a non-null default",
                slot
            ),
        ));
    }
    if let Some(default_id) = &default {
        if !choices.iter().any(|choice| choice == default_id) {
            return Err(invalid(
                location,
                schema_id,
                format!(
                    "system-file slot \"{}\" default \"{}\" is not listed in choices",
                    slot, default_id
                ),
            ));
        }
    }
    Ok(SystemFileSlot {
        slot,
        link_name,
        required,
        choices,
        default,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Condition {
    pub path: String,
    pub equals: String,
}

fn parse_condition(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<Condition, DocumentError> {
    let object = object_value(value, "condition", schema_id, location)?;
    let path = string_field(object, "path", schema_id, location)?.to_string();
    SelectionPath::parse(&path).map_err(|error| {
        invalid(
            location,
            schema_id,
            format!("invalid condition path: {}", error),
        )
    })?;
    Ok(Condition {
        path,
        equals: string_field(object, "equals", schema_id, location)?.to_string(),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleConsequence {
    RequiresPath(String),
    RequiresTool(CatalogRef),
    Implies(Condition),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: String,
    pub trigger: Condition,
    pub when: Vec<Condition>,
    pub consequence: RuleConsequence,
}

pub(crate) fn parse_rules(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<Vec<Rule>, DocumentError> {
    let mut rules = Vec::new();
    let mut ids = BTreeSet::new();
    for rule_value in array_value(value, "rules", schema_id, location)? {
        let rule = parse_rule(rule_value, schema_id, location)?;
        if !ids.insert(rule.id.clone()) {
            return Err(DocumentError::DuplicateId {
                location: location.to_string(),
                kind: IdKind::Rule,
                id: rule.id.clone(),
            });
        }
        rules.push(rule);
    }
    Ok(rules)
}

fn parse_rule(value: &Json, schema_id: &str, location: &str) -> Result<Rule, DocumentError> {
    let object = object_value(value, "rule", schema_id, location)?;
    let id = string_field(object, "id", schema_id, location)?.to_string();
    let trigger_value = object
        .get("if")
        .ok_or_else(|| invalid(location, schema_id, "rule has no if condition"))?;
    let trigger = parse_condition(trigger_value, schema_id, location)?;
    let when = match object.get("when") {
        None => Vec::new(),
        Some(when_value) => {
            let mut conditions = Vec::new();
            for item in array_value(when_value, "rule when", schema_id, location)? {
                conditions.push(parse_condition(item, schema_id, location)?);
            }
            conditions
        }
    };
    let consequence = match (object.get("requires"), object.get("implies")) {
        (Some(requires_value), None) => {
            let requires_object = object_value(requires_value, "requires", schema_id, location)?;
            match (requires_object.get("path"), requires_object.get("tool")) {
                (Some(Json::String(path)), None) => {
                    SelectionPath::parse(path).map_err(|error| {
                        invalid(
                            location,
                            schema_id,
                            format!("invalid required path: {}", error),
                        )
                    })?;
                    RuleConsequence::RequiresPath(path.clone())
                }
                (None, Some(Json::String(tool))) => {
                    RuleConsequence::RequiresTool(parse_catalog_ref(tool, schema_id, location)?)
                }
                _ => {
                    return Err(invalid(
                        location,
                        schema_id,
                        "requires must name exactly one path or tool",
                    ))
                }
            }
        }
        (None, Some(implies_value)) => {
            RuleConsequence::Implies(parse_condition(implies_value, schema_id, location)?)
        }
        _ => {
            return Err(invalid(
                location,
                schema_id,
                "rule must have exactly one of requires or implies",
            ))
        }
    };
    Ok(Rule {
        id,
        trigger,
        when,
        consequence,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StdinPolicy {
    Inherit,
    Null,
}

fn parse_launch_stdin(
    value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<StdinPolicy, DocumentError> {
    let object = object_value(value, "launch", schema_id, location)?;
    if object.len() != 1 || !object.contains_key("stdin") {
        return Err(invalid(
            location,
            schema_id,
            "launch must contain only the stdin field",
        ));
    }
    let stdin = string_field(object, "stdin", schema_id, location)?;
    match stdin {
        "inherit" => Ok(StdinPolicy::Inherit),
        "null" => Ok(StdinPolicy::Null),
        other => Err(invalid(
            location,
            schema_id,
            format!("unknown launch stdin policy \"{}\"", other),
        )),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetroarchTemplate {
    pub id: String,
    pub system: String,
    pub distribution: ChoiceSet,
    pub config: ConfigExposure,
    pub cores: CoreChoices,
    pub system_files: Vec<SystemFileSlot>,
    pub rules: Vec<Rule>,
    pub launch_stdin: StdinPolicy,
}

impl RetroarchTemplate {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, "<json>")
    }

    pub(crate) fn parse_at(value: &Json, location: &str) -> Result<Self, DocumentError> {
        let kind = DocumentKind::RetroarchTemplate;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        let id = string_field(object, "id", schema_id, location)?.to_string();
        if id.contains('@') {
            return Err(invalid(
                location,
                schema_id,
                format!("template id \"{}\" must not contain @", id),
            ));
        }
        let system = string_field(object, "system", schema_id, location)?.to_string();
        let distribution_value = object
            .get("distribution")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"distribution\""))?;
        let distribution = parse_choice_set(distribution_value, schema_id, location)?;
        let config_value = object
            .get("config")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"config\""))?;
        let config = parse_config_exposure(config_value, schema_id, location)?;
        let cores_value = object
            .get("cores")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"cores\""))?;
        let cores = parse_core_choices(cores_value, schema_id, location)?;
        let system_files_value = object
            .get("systemFiles")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"systemFiles\""))?;
        let mut system_files = Vec::new();
        let mut slots = BTreeSet::new();
        for slot_value in array_value(system_files_value, "systemFiles", schema_id, location)? {
            let slot = parse_system_file_slot(slot_value, schema_id, location)?;
            if !slots.insert(slot.slot.clone()) {
                return Err(DocumentError::DuplicateId {
                    location: location.to_string(),
                    kind: IdKind::SystemFileSlot,
                    id: slot.slot.clone(),
                });
            }
            system_files.push(slot);
        }
        let rules_value = object
            .get("rules")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"rules\""))?;
        let rules = parse_rules(rules_value, schema_id, location)?;
        let launch_stdin = match object.get("launch") {
            None => StdinPolicy::Inherit,
            Some(value) => parse_launch_stdin(value, schema_id, location)?,
        };
        Ok(RetroarchTemplate {
            id,
            system,
            distribution,
            config,
            cores,
            system_files,
            rules,
            launch_stdin,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateOption {
    pub value_type: ValueType,
    pub default: String,
    pub metadata: OptionMetadata,
    pub apply: Option<BTreeMap<String, Vec<Action>>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenericTemplate {
    pub id: String,
    pub system: String,
    pub executable: ChoiceSet,
    pub args: Vec<String>,
    pub options: BTreeMap<String, TemplateOption>,
    pub rules: Vec<Rule>,
}

pub(crate) fn parse_template_options(
    options_value: &Json,
    schema_id: &str,
    location: &str,
) -> Result<BTreeMap<String, TemplateOption>, DocumentError> {
    let options_object = object_value(options_value, "options", schema_id, location)?;
    let mut options = BTreeMap::new();
    for (name, option_value) in options_object {
        if name.is_empty() || name.contains('.') {
            return Err(invalid(
                location,
                schema_id,
                format!(
                    "template option \"{}\" must be non-empty without dots",
                    name
                ),
            ));
        }
        let option_object = object_value(option_value, "template option", schema_id, location)?;
        let type_value = option_object
            .get("type")
            .ok_or_else(|| invalid(location, schema_id, "template option has no type"))?;
        let value_type = parse_value_type(type_value, schema_id, location)?;
        let default = string_field(option_object, "default", schema_id, location)?.to_string();
        if !value_type.values().iter().any(|item| item == &default) {
            return Err(invalid(
                location,
                schema_id,
                format!(
                    "template option \"{}\" default \"{}\" is not one of its values",
                    name, default
                ),
            ));
        }
        let metadata_value = option_object
            .get("metadata")
            .ok_or_else(|| invalid(location, schema_id, "template option has no metadata"))?;
        let metadata = parse_option_metadata(metadata_value, schema_id, location)?;
        let apply = match option_object.get("apply") {
            None => None,
            Some(apply_value) => {
                let apply_object = object_value(apply_value, "apply", schema_id, location)?;
                let mut apply = BTreeMap::new();
                for (option_value, actions_value) in apply_object {
                    if !value_type.values().iter().any(|item| item == option_value) {
                        return Err(invalid(
                            location,
                            schema_id,
                            format!(
                                "template option \"{}\" apply value \"{}\" is not one of its values",
                                name, option_value
                            ),
                        ));
                    }
                    let actions_array =
                        array_value(actions_value, "apply actions", schema_id, location)?;
                    let mut actions = Vec::new();
                    for action_value in actions_array {
                        actions.push(parse_action(action_value, schema_id, location)?);
                    }
                    apply.insert(option_value.clone(), actions);
                }
                Some(apply)
            }
        };
        options.insert(
            name.clone(),
            TemplateOption {
                value_type,
                default,
                metadata,
                apply,
            },
        );
    }
    Ok(options)
}

impl GenericTemplate {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, "<json>")
    }

    pub(crate) fn parse_at(value: &Json, location: &str) -> Result<Self, DocumentError> {
        let kind = DocumentKind::GenericTemplate;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        let id = string_field(object, "id", schema_id, location)?.to_string();
        if id.contains('@') {
            return Err(invalid(
                location,
                schema_id,
                format!("template id \"{}\" must not contain @", id),
            ));
        }
        let system = string_field(object, "system", schema_id, location)?.to_string();
        let executable_value = object
            .get("executable")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"executable\""))?;
        let executable = parse_choice_set(executable_value, schema_id, location)?;
        let args_value = object
            .get("args")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"args\""))?;
        let args = string_array(args_value, "args", schema_id, location)?;
        let options_value = object
            .get("options")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"options\""))?;
        let options = parse_template_options(options_value, schema_id, location)?;
        let rules_value = object
            .get("rules")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"rules\""))?;
        let rules = parse_rules(rules_value, schema_id, location)?;
        Ok(GenericTemplate {
            id,
            system,
            executable,
            args,
            options,
            rules,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemIndex {
    pub system: String,
    pub templates: Vec<String>,
    pub presets: Vec<String>,
    pub system_default: String,
}

impl SystemIndex {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, "<json>")
    }

    pub(crate) fn parse_at(value: &Json, location: &str) -> Result<Self, DocumentError> {
        let kind = DocumentKind::System;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        let system = string_field(object, "system", schema_id, location)?.to_string();
        let templates_value = object
            .get("templates")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"templates\""))?;
        let templates = string_array(templates_value, "templates", schema_id, location)?;
        let mut template_ids = BTreeSet::new();
        for template_id in &templates {
            if !template_ids.insert(template_id.as_str()) {
                return Err(DocumentError::DuplicateId {
                    location: location.to_string(),
                    kind: IdKind::Template,
                    id: template_id.clone(),
                });
            }
        }
        let presets_value = object
            .get("presets")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"presets\""))?;
        let presets = string_array(presets_value, "presets", schema_id, location)?;
        let mut preset_ids = BTreeSet::new();
        for preset_id in &presets {
            if !preset_ids.insert(preset_id.as_str()) {
                return Err(DocumentError::DuplicateId {
                    location: location.to_string(),
                    kind: IdKind::Preset,
                    id: preset_id.clone(),
                });
            }
        }
        let system_default =
            string_field(object, "systemDefault", schema_id, location)?.to_string();
        Ok(SystemIndex {
            system,
            templates,
            presets,
            system_default,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectionPath {
    Distribution,
    Core,
    Config(String),
    CoreOption { core: String, key: String },
    SystemFile(String),
    Executable,
    Option(String),
}

impl SelectionPath {
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "distribution" => Ok(SelectionPath::Distribution),
            "core" => Ok(SelectionPath::Core),
            "executable" => Ok(SelectionPath::Executable),
            _ => {
                if let Some(key) = text.strip_prefix("config.") {
                    if key.is_empty() || key.contains('.') {
                        return Err(format!(
                            "invalid selection path \"{}\": expected config.<key>",
                            text
                        ));
                    }
                    Ok(SelectionPath::Config(key.to_string()))
                } else if let Some(rest) = text.strip_prefix("coreOptions.") {
                    let Some((core, key)) = rest.split_once('.') else {
                        return Err(format!(
                            "invalid selection path \"{}\": expected coreOptions.<core>.<key>",
                            text
                        ));
                    };
                    if core.is_empty() || key.is_empty() || core.contains('.') || key.contains('.')
                    {
                        return Err(format!(
                            "invalid selection path \"{}\": expected coreOptions.<core>.<key>",
                            text
                        ));
                    }
                    Ok(SelectionPath::CoreOption {
                        core: core.to_string(),
                        key: key.to_string(),
                    })
                } else if let Some(slot) = text.strip_prefix("systemFiles.") {
                    if slot.is_empty() || slot.contains('.') {
                        return Err(format!(
                            "invalid selection path \"{}\": expected systemFiles.<slot>",
                            text
                        ));
                    }
                    Ok(SelectionPath::SystemFile(slot.to_string()))
                } else if let Some(name) = text.strip_prefix("options.") {
                    if name.is_empty() || name.contains('.') {
                        return Err(format!(
                            "invalid selection path \"{}\": expected options.<name>",
                            text
                        ));
                    }
                    Ok(SelectionPath::Option(name.to_string()))
                } else {
                    Err(format!("unknown selection path \"{}\"", text))
                }
            }
        }
    }

    pub fn as_string(&self) -> String {
        match self {
            SelectionPath::Distribution => "distribution".to_string(),
            SelectionPath::Core => "core".to_string(),
            SelectionPath::Config(key) => format!("config.{}", key),
            SelectionPath::CoreOption { core, key } => {
                format!("coreOptions.{}.{}", core, key)
            }
            SelectionPath::SystemFile(slot) => format!("systemFiles.{}", slot),
            SelectionPath::Executable => "executable".to_string(),
            SelectionPath::Option(name) => format!("options.{}", name),
        }
    }
}

impl fmt::Display for SelectionPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.as_string())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetOrigin {
    Device,
    User,
}

impl PresetOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            PresetOrigin::Device => "device",
            PresetOrigin::User => "user",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectionValue {
    Value(String),
    Null,
}

impl SelectionValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            SelectionValue::Value(value) => Some(value),
            SelectionValue::Null => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preset {
    pub uuid: String,
    pub name: String,
    pub origin: PresetOrigin,
    pub aliases: Option<Vec<String>>,
    pub template: String,
    pub selection: BTreeMap<String, SelectionValue>,
}

impl Preset {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, "<json>")
    }

    pub(crate) fn parse_at(value: &Json, location: &str) -> Result<Self, DocumentError> {
        let kind = DocumentKind::Preset;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        let uuid = string_field(object, "uuid", schema_id, location)?.to_string();
        let name = string_field(object, "name", schema_id, location)?.to_string();
        let origin = match string_field(object, "origin", schema_id, location)? {
            "device" => PresetOrigin::Device,
            "user" => PresetOrigin::User,
            other => {
                return Err(invalid(
                    location,
                    schema_id,
                    format!("unknown preset origin \"{}\"", other),
                ))
            }
        };
        let aliases = match object.get("aliases") {
            None => None,
            Some(aliases_value) => {
                let mut aliases = Vec::new();
                let mut seen = BTreeSet::new();
                for item in array_value(aliases_value, "aliases", schema_id, location)? {
                    let alias = string_value(item, "alias", schema_id, location)?.to_string();
                    if !seen.insert(alias.clone()) {
                        return Err(DocumentError::DuplicateId {
                            location: location.to_string(),
                            kind: IdKind::Alias,
                            id: alias,
                        });
                    }
                    aliases.push(alias);
                }
                Some(aliases)
            }
        };
        let template = string_field(object, "template", schema_id, location)?.to_string();
        if template.contains('@') {
            return Err(invalid(
                location,
                schema_id,
                format!(
                    "preset template \"{}\" must be an id only, not a ref",
                    template
                ),
            ));
        }
        let selection_value = object
            .get("selection")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"selection\""))?;
        let selection_object = object_value(selection_value, "selection", schema_id, location)?;
        let mut selection = BTreeMap::new();
        for (path, value) in selection_object {
            let parsed_path =
                SelectionPath::parse(path).map_err(|error| invalid(location, schema_id, error))?;
            let selection_value = match value {
                Json::Null => SelectionValue::Null,
                Json::String(text) => {
                    if matches!(parsed_path, SelectionPath::SystemFile(_)) && text.is_empty() {
                        return Err(invalid(
                            location,
                            schema_id,
                            format!("system-file selection \"{}\" must not be empty", path),
                        ));
                    }
                    SelectionValue::Value(text.clone())
                }
                _ => {
                    return Err(invalid(
                        location,
                        schema_id,
                        format!("selection value for \"{}\" must be a string or null", path),
                    ))
                }
            };
            selection.insert(path.clone(), selection_value);
        }
        Ok(Preset {
            uuid,
            name,
            origin,
            aliases,
            template,
            selection,
        })
    }

    pub fn to_json(&self) -> Json {
        let mut object = Json::object();
        object.insert("schema", Json::String(PRESET_SCHEMA_ID.to_string()));
        object.insert("version", Json::Number(SUPPORTED_DOCUMENT_VERSION));
        object.insert("uuid", Json::String(self.uuid.clone()));
        object.insert("name", Json::String(self.name.clone()));
        object.insert("origin", Json::String(self.origin.as_str().to_string()));
        if let Some(aliases) = &self.aliases {
            object.insert(
                "aliases",
                Json::Array(
                    aliases
                        .iter()
                        .map(|alias| Json::String(alias.clone()))
                        .collect(),
                ),
            );
        }
        object.insert("template", Json::String(self.template.clone()));
        let mut selection = Json::object();
        for (path, value) in &self.selection {
            selection.insert(
                path,
                match value {
                    SelectionValue::Value(text) => Json::String(text.clone()),
                    SelectionValue::Null => Json::Null,
                },
            );
        }
        object.insert("selection", selection);
        object
    }

    pub fn to_text(&self) -> String {
        format!("{}\n", self.to_json().to_pretty_string())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresentationRow {
    pub path: String,
    pub label: String,
    pub widget: Option<String>,
    pub on: Option<String>,
    pub off: Option<String>,
    pub group: Option<String>,
    pub values: Option<BTreeMap<String, String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presentation {
    pub template: String,
    pub rows: Vec<PresentationRow>,
    pub errors: BTreeMap<String, String>,
}

impl Presentation {
    pub fn from_json(value: &Json) -> Result<Self, DocumentError> {
        Self::parse_at(value, "<json>")
    }

    pub(crate) fn parse_at(value: &Json, location: &str) -> Result<Self, DocumentError> {
        let kind = DocumentKind::Presentation;
        let schema_id = kind.schema_id();
        check_document_header(value, kind, location)?;
        let object = object_value(value, "document", schema_id, location)?;
        let template = string_field(object, "template", schema_id, location)?.to_string();
        if template.contains('@') {
            return Err(invalid(
                location,
                schema_id,
                format!(
                    "presentation template \"{}\" must be an id only, not a ref",
                    template
                ),
            ));
        }
        let rows_value = object
            .get("rows")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"rows\""))?;
        let mut rows = Vec::new();
        let mut row_paths = BTreeSet::new();
        for row_value in array_value(rows_value, "rows", schema_id, location)? {
            let row_object = object_value(row_value, "presentation row", schema_id, location)?;
            let path = string_field(row_object, "path", schema_id, location)?.to_string();
            SelectionPath::parse(&path).map_err(|error| invalid(location, schema_id, error))?;
            if !row_paths.insert(path.clone()) {
                return Err(DocumentError::DuplicateId {
                    location: location.to_string(),
                    kind: IdKind::Row,
                    id: path,
                });
            }
            let label = string_field(row_object, "label", schema_id, location)?.to_string();
            let widget = optional_string_field(row_object, "widget", schema_id, location)?;
            let on = optional_string_field(row_object, "on", schema_id, location)?;
            let off = optional_string_field(row_object, "off", schema_id, location)?;
            if widget.as_deref() == Some("switch") && (on.is_none() || off.is_none()) {
                return Err(invalid(
                    location,
                    schema_id,
                    format!("switch row \"{}\" needs both on and off values", path),
                ));
            }
            let group = optional_string_field(row_object, "group", schema_id, location)?;
            let values = match row_object.get("values") {
                None => None,
                Some(values_value) => {
                    let values_object = object_value(values_value, "values", schema_id, location)?;
                    let mut values = BTreeMap::new();
                    for (key, item) in values_object {
                        let text = string_value(item, "value label", schema_id, location)?;
                        values.insert(key.clone(), text.to_string());
                    }
                    Some(values)
                }
            };
            rows.push(PresentationRow {
                path,
                label,
                widget,
                on,
                off,
                group,
                values,
            });
        }
        let errors_value = object
            .get("errors")
            .ok_or_else(|| invalid(location, schema_id, "missing field \"errors\""))?;
        let errors_object = object_value(errors_value, "errors", schema_id, location)?;
        let mut errors = BTreeMap::new();
        for (key, value) in errors_object {
            if key.is_empty() {
                return Err(invalid(
                    location,
                    schema_id,
                    "error rule id must not be empty",
                ));
            }
            let text = string_value(value, "error message", schema_id, location)?;
            errors.insert(key.clone(), text.to_string());
        }
        Ok(Presentation {
            template,
            rows,
            errors,
        })
    }
}

#[cfg(test)]
mod key_rule_tests {
    use super::*;

    #[test]
    fn document_option_keys_are_only_checked_for_dots() {
        assert!(option_key_has_dots("a.b"));
        assert!(option_key_has_dots("."));
        for key in ["", "plain", "a/b", "a\\b", "a\0b"] {
            assert!(!option_key_has_dots(key), "{:?}", key);
        }
    }

    #[test]
    fn the_path_safe_rule_rejects_separators_and_nul_but_not_dots_or_emptiness() {
        for key in ["a/b", "/", "a\\b", "\\", "a\0b", "\0"] {
            assert!(!option_key_is_path_safe(key), "{:?}", key);
        }
        for key in ["", "plain", "a.b", "with space"] {
            assert!(option_key_is_path_safe(key), "{:?}", key);
        }
    }

    #[test]
    fn accessors_report_the_shared_message_at_the_document_location() {
        let value = Json::Null;

        for (error, expected) in [
            (
                object_value(&value, "entry", "schema", "location").unwrap_err(),
                "entry must be an object",
            ),
            (
                array_value(&value, "entry", "schema", "location").unwrap_err(),
                "entry must be an array",
            ),
            (
                string_value(&value, "entry", "schema", "location").unwrap_err(),
                "entry must be a string",
            ),
        ] {
            assert_eq!(error, invalid("location", "schema", expected));
        }
    }
}
