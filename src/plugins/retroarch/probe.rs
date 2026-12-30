//! Pure mapping and merge logic for libretro core probe output.

use super::{
    parse_core_option_apply, CoreFlavor, CoreMetadata, RetroarchCore, PROBE_OUTPUT_SCHEMA,
    RETROARCH_CORE_SCHEMA, RETROARCH_CORE_SCHEMA_ID,
};
use crate::core_schema;
use crate::document::{
    option_key_has_dots, option_key_is_path_safe, OptionDef, OptionMetadata, OptionOrigin,
    ValueType, SUPPORTED_DOCUMENT_VERSION,
};
use crate::json::{self, Json};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const PROBE_SCHEMA_ID: &str = "nitropod.retroarch.core-probe";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InputKind {
    Probe,
    Spec,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbeError {
    code: &'static str,
    message: String,
    input: InputKind,
}

impl ProbeError {
    pub fn code(&self) -> &'static str {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub(crate) fn input(&self) -> InputKind {
        self.input
    }

    fn invalid(input: InputKind, message: impl Into<String>) -> Self {
        ProbeError {
            code: "invalid_document",
            message: message.into(),
            input,
        }
    }

    fn named(code: &'static str, input: InputKind, message: impl Into<String>) -> Self {
        ProbeError {
            code,
            message: message.into(),
            input,
        }
    }
}

impl fmt::Display for ProbeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for ProbeError {}

fn as_object<'a>(
    value: &'a Json,
    what: &str,
    input: InputKind,
) -> Result<&'a BTreeMap<String, Json>, ProbeError> {
    json::require_object(value, what).map_err(|message| ProbeError::invalid(input, message))
}

fn as_array<'a>(value: &'a Json, what: &str, input: InputKind) -> Result<&'a [Json], ProbeError> {
    json::require_array(value, what).map_err(|message| ProbeError::invalid(input, message))
}

fn as_string<'a>(value: &'a Json, what: &str, input: InputKind) -> Result<&'a str, ProbeError> {
    json::require_string(value, what).map_err(|message| ProbeError::invalid(input, message))
}

fn optional_nullable_string(
    value: Option<&Json>,
    what: &str,
    input: InputKind,
) -> Result<Option<String>, ProbeError> {
    match value {
        None | Some(Json::Null) => Ok(None),
        Some(Json::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(ProbeError::invalid(
            input,
            format!("{} must be a string or null", what),
        )),
    }
}

fn reject_unknown_fields(
    object: &BTreeMap<String, Json>,
    allowed: &[&str],
    what: &str,
    input: InputKind,
) -> Result<(), ProbeError> {
    json::reject_unknown_fields(object, allowed, what)
        .map_err(|message| ProbeError::invalid(input, message))
}

fn validate_option_key(key: &str, context: &str, input: InputKind) -> Result<(), ProbeError> {
    if key.is_empty() {
        return Err(ProbeError::invalid(
            input,
            format!("{} key must not be empty", context),
        ));
    }
    if option_key_has_dots(key) {
        return Err(ProbeError::invalid(
            input,
            format!("{} key \"{}\" must not contain dots", context, key),
        ));
    }
    if !option_key_is_path_safe(key) {
        return Err(ProbeError::invalid(
            input,
            format!("{} key \"{}\" must be a path-safe name", context, key),
        ));
    }
    Ok(())
}

fn first_nonempty(values: &[Option<&str>]) -> Option<String> {
    values
        .iter()
        .flatten()
        .find(|value| !value.is_empty())
        .map(|value| (*value).to_string())
}

fn parse_probe_categories(
    probe_object: &BTreeMap<String, Json>,
    input: InputKind,
) -> Result<BTreeMap<String, Option<String>>, ProbeError> {
    let categories_value = probe_object.get("categories").ok_or_else(|| {
        ProbeError::invalid(input, "probe document is missing categories".to_string())
    })?;
    let mut categories = BTreeMap::new();
    for category_value in as_array(categories_value, "probe categories", input)? {
        let category = as_object(category_value, "probe category", input)?;
        let key = category
            .get("key")
            .ok_or_else(|| ProbeError::invalid(input, "probe category is missing key".to_string()))
            .and_then(|value| as_string(value, "probe category key", input))?
            .to_string();
        let desc = optional_nullable_string(category.get("desc"), "probe category desc", input)?;
        categories.insert(key, desc);
    }
    Ok(categories)
}

fn map_probe_option(
    option_value: &Json,
    categories: &BTreeMap<String, Option<String>>,
    input: InputKind,
) -> Result<OptionDef, ProbeError> {
    let option = as_object(option_value, "probe option", input)?;
    let raw_key = option
        .get("key")
        .ok_or_else(|| ProbeError::invalid(input, "probe option is missing key".to_string()))
        .and_then(|value| as_string(value, "probe option key", input))?;
    validate_option_key(raw_key, "probe option", input)?;
    let key = raw_key.to_string();
    let category_key =
        optional_nullable_string(option.get("categoryKey"), "probe option categoryKey", input)?;
    let (categorized, category) = match category_key.as_deref() {
        Some(category_key) if !category_key.is_empty() => {
            let description = categories
                .get(category_key)
                .and_then(|description| description.as_deref())
                .filter(|description| !description.is_empty());
            let category = description
                .map(str::to_string)
                .unwrap_or_else(|| category_key.to_string());
            (true, Some(category))
        }
        _ => (false, None),
    };
    let desc = optional_nullable_string(option.get("desc"), "probe option desc", input)?;
    let desc_categorized = optional_nullable_string(
        option.get("descCategorized"),
        "probe option descCategorized",
        input,
    )?;
    let info = optional_nullable_string(option.get("info"), "probe option info", input)?;
    let info_categorized = optional_nullable_string(
        option.get("infoCategorized"),
        "probe option infoCategorized",
        input,
    )?;
    let label = if categorized {
        first_nonempty(&[desc_categorized.as_deref(), desc.as_deref(), Some(raw_key)])
    } else {
        first_nonempty(&[desc.as_deref(), Some(raw_key)])
    }
    .unwrap_or_else(|| key.clone());
    let description = if categorized {
        first_nonempty(&[info_categorized.as_deref(), info.as_deref()])
    } else {
        first_nonempty(&[info.as_deref()])
    };
    let values_value = option
        .get("values")
        .ok_or_else(|| ProbeError::invalid(input, "probe option is missing values".to_string()))?;
    let values_items = as_array(values_value, "probe option values", input)?;
    if values_items.is_empty() {
        return Err(ProbeError::invalid(
            input,
            format!("probe option \"{}\" values must not be empty", key),
        ));
    }
    let mut values = Vec::new();
    let mut seen_values = BTreeSet::new();
    let mut value_labels = BTreeMap::new();
    for value_item in values_items {
        let value_object = as_object(value_item, "probe option value", input)?;
        let value = value_object
            .get("value")
            .ok_or_else(|| {
                ProbeError::invalid(input, "probe option value is missing value".to_string())
            })
            .and_then(|item| as_string(item, "probe option value", input))?;
        if value.is_empty() {
            return Err(ProbeError::invalid(
                input,
                format!("probe option \"{}\" has an empty value", key),
            ));
        }
        if !seen_values.insert(value.to_string()) {
            return Err(ProbeError::invalid(
                input,
                format!("probe option \"{}\" has duplicate value \"{}\"", key, value),
            ));
        }
        let value_label =
            optional_nullable_string(value_object.get("label"), "probe option label", input)?;
        if let Some(value_label) = value_label {
            if !value_label.is_empty() && value_label != value {
                value_labels.insert(value.to_string(), value_label);
            }
        }
        values.push(value.to_string());
    }
    let default =
        match optional_nullable_string(option.get("default"), "probe option default", input)? {
            Some(text) if !text.is_empty() => text,
            _ => values.first().cloned().ok_or_else(|| {
                ProbeError::invalid(input, format!("probe option \"{}\" has no values", key))
            })?,
        };
    Ok(OptionDef {
        key,
        origin: OptionOrigin::Probe,
        value_type: ValueType::Enum(values),
        default,
        metadata: OptionMetadata {
            label,
            description,
            category,
            value_labels: if value_labels.is_empty() {
                None
            } else {
                Some(value_labels)
            },
        },
        apply: None,
    })
}

fn map_probe(probe: &Json) -> Result<Vec<OptionDef>, ProbeError> {
    core_schema::validate_text(PROBE_SCHEMA_ID, PROBE_OUTPUT_SCHEMA, probe).map_err(|error| {
        ProbeError::invalid(
            InputKind::Probe,
            format!("invalid probe document: {}", error),
        )
    })?;
    let probe_object = as_object(probe, "probe document", InputKind::Probe)?;
    let categories = parse_probe_categories(probe_object, InputKind::Probe)?;
    let options_value = probe_object.get("options").ok_or_else(|| {
        ProbeError::invalid(
            InputKind::Probe,
            "probe document is missing options".to_string(),
        )
    })?;
    let mut options = Vec::new();
    let mut seen_keys = BTreeSet::new();
    for option_value in as_array(options_value, "probe options", InputKind::Probe)? {
        let option = map_probe_option(option_value, &categories, InputKind::Probe)?;
        if !seen_keys.insert(option.key.clone()) {
            return Err(ProbeError::invalid(
                InputKind::Probe,
                format!("duplicate probed option key \"{}\"", option.key),
            ));
        }
        options.push(option);
    }
    Ok(options)
}

struct PatchEntry {
    replacement_type: Option<Vec<String>>,
    add_values: Option<Vec<String>>,
    default: Option<String>,
    metadata: Option<PatchMetadata>,
    apply: Option<Json>,
}

struct PatchMetadata {
    label: Option<String>,
    description: Option<String>,
    category: Option<String>,
    value_labels: Option<BTreeMap<String, String>>,
}

struct MergeSpec {
    name: String,
    release: String,
    metadata: CoreMetadata,
    library: String,
    engine: Option<String>,
    flavors: Option<BTreeMap<String, CoreFlavor>>,
    supported_extensions: Vec<String>,
    add: Vec<OptionDef>,
    patch: BTreeMap<String, Json>,
}

fn parse_unique_string_list(
    value: &Json,
    what: &str,
    input: InputKind,
    allow_empty_list: bool,
) -> Result<Vec<String>, ProbeError> {
    let items = as_array(value, what, input)?;
    if items.is_empty() && !allow_empty_list {
        return Err(ProbeError::invalid(
            input,
            format!("{} must not be empty", what),
        ));
    }
    let mut seen = BTreeSet::new();
    let mut result = Vec::new();
    for item in items {
        let text = as_string(item, what, input)?;
        if text.is_empty() {
            return Err(ProbeError::invalid(
                input,
                format!("{} entries must not be empty", what),
            ));
        }
        if !seen.insert(text.to_string()) {
            return Err(ProbeError::invalid(
                input,
                format!("{} has duplicate value \"{}\"", what, text),
            ));
        }
        result.push(text.to_string());
    }
    Ok(result)
}

fn parse_patch_type(value: &Json, key: &str) -> Result<Vec<String>, ProbeError> {
    let what = format!("patch entry for option \"{}\" type", key);
    let object = as_object(value, &what, InputKind::Spec)?;
    reject_unknown_fields(object, &["enum"], &what, InputKind::Spec)?;
    let enum_value = object
        .get("enum")
        .ok_or_else(|| ProbeError::invalid(InputKind::Spec, format!("{} has no enum", what)))?;
    parse_unique_string_list(
        enum_value,
        &format!("{} enum", what),
        InputKind::Spec,
        false,
    )
}

fn parse_optional_metadata_string(
    object: &BTreeMap<String, Json>,
    field: &str,
    what: &str,
) -> Result<Option<String>, ProbeError> {
    let Some(value) = object.get(field) else {
        return Ok(None);
    };
    let text = as_string(value, &format!("{} {}", what, field), InputKind::Spec)?;
    if text.is_empty() {
        return Err(ProbeError::invalid(
            InputKind::Spec,
            format!("{} {} must not be empty", what, field),
        ));
    }
    Ok(Some(text.to_string()))
}

fn parse_patch_metadata(value: &Json, key: &str) -> Result<PatchMetadata, ProbeError> {
    let what = format!("patch metadata for option \"{}\"", key);
    let object = as_object(value, &what, InputKind::Spec)?;
    reject_unknown_fields(
        object,
        &["label", "description", "category", "valueLabels"],
        &what,
        InputKind::Spec,
    )?;
    let label = parse_optional_metadata_string(object, "label", &what)?;
    let description = parse_optional_metadata_string(object, "description", &what)?;
    let category = parse_optional_metadata_string(object, "category", &what)?;
    let value_labels = match object.get("valueLabels") {
        None => None,
        Some(labels_value) => {
            let labels_object = as_object(
                labels_value,
                &format!("{} valueLabels", what),
                InputKind::Spec,
            )?;
            let mut labels = BTreeMap::new();
            for (value_key, label_value) in labels_object {
                let label = as_string(
                    label_value,
                    &format!("{} valueLabels entry", what),
                    InputKind::Spec,
                )?;
                if label.is_empty() {
                    return Err(ProbeError::invalid(
                        InputKind::Spec,
                        format!(
                            "{} valueLabels label for \"{}\" must not be empty",
                            what, value_key
                        ),
                    ));
                }
                labels.insert(value_key.clone(), label.to_string());
            }
            Some(labels)
        }
    };
    Ok(PatchMetadata {
        label,
        description,
        category,
        value_labels,
    })
}

fn parse_patch_entry(key: &str, value: &Json) -> Result<PatchEntry, ProbeError> {
    let what = format!("patch entry for option \"{}\"", key);
    let object = as_object(value, &what, InputKind::Spec)?;
    if object.is_empty() {
        return Err(ProbeError::invalid(
            InputKind::Spec,
            format!("{} must not be empty", what),
        ));
    }
    reject_unknown_fields(
        object,
        &["type", "addValues", "default", "metadata", "apply"],
        &what,
        InputKind::Spec,
    )?;
    let replacement_type = match object.get("type") {
        None => None,
        Some(type_value) => Some(parse_patch_type(type_value, key)?),
    };
    let add_values = match object.get("addValues") {
        None => None,
        Some(add_value) => Some(parse_unique_string_list(
            add_value,
            &format!("{} addValues", what),
            InputKind::Spec,
            false,
        )?),
    };
    if replacement_type.is_some() && add_values.is_some() {
        return Err(ProbeError::invalid(
            InputKind::Spec,
            format!("{} cannot set both type and addValues", what),
        ));
    }
    let default = match object.get("default") {
        None => None,
        Some(default_value) => Some(
            as_string(default_value, &format!("{} default", what), InputKind::Spec)?.to_string(),
        ),
    };
    let metadata = match object.get("metadata") {
        None => None,
        Some(metadata_value) => Some(parse_patch_metadata(metadata_value, key)?),
    };
    let apply = object.get("apply").cloned();
    Ok(PatchEntry {
        replacement_type,
        add_values,
        default,
        metadata,
        apply,
    })
}

fn parse_patch_object(value: Option<&Json>) -> Result<BTreeMap<String, Json>, ProbeError> {
    let Some(value) = value else {
        return Ok(BTreeMap::new());
    };
    let patch_object = as_object(value, "merge spec patch", InputKind::Spec)?;
    let mut patch = BTreeMap::new();
    for (key, entry_value) in patch_object {
        validate_option_key(key, "patch", InputKind::Spec)?;
        patch.insert(key.clone(), entry_value.clone());
    }
    Ok(patch)
}

fn parse_spec(spec: &Json) -> Result<MergeSpec, ProbeError> {
    let spec_object = as_object(spec, "merge spec", InputKind::Spec)?;
    reject_unknown_fields(
        spec_object,
        &[
            "name",
            "release",
            "metadata",
            "library",
            "engine",
            "flavors",
            "supportedExtensions",
            "add",
            "patch",
        ],
        "merge spec",
        InputKind::Spec,
    )?;
    let mut synthetic = Json::object();
    synthetic.insert("schema", Json::String(RETROARCH_CORE_SCHEMA_ID.to_string()));
    synthetic.insert("version", Json::Number(SUPPORTED_DOCUMENT_VERSION));
    for key in [
        "name", "release", "metadata", "library", "engine", "flavors",
    ] {
        if let Some(value) = spec_object.get(key) {
            synthetic.insert(key, value.clone());
        }
    }
    synthetic.insert(
        "supportedExtensions",
        spec_object
            .get("supportedExtensions")
            .cloned()
            .unwrap_or_else(|| Json::Array(Vec::new())),
    );
    synthetic.insert(
        "options",
        spec_object
            .get("add")
            .cloned()
            .unwrap_or_else(|| Json::Array(Vec::new())),
    );
    let parsed = RetroarchCore::from_json(&synthetic).map_err(|error| {
        ProbeError::invalid(InputKind::Spec, format!("invalid merge spec: {}", error))
    })?;
    let RetroarchCore {
        name,
        release,
        metadata,
        library,
        engine,
        flavors,
        supported_extensions,
        options,
    } = parsed;
    for option in &options {
        validate_option_key(&option.key, "add option", InputKind::Spec)?;
        if option.origin != OptionOrigin::Manual {
            return Err(ProbeError::invalid(
                InputKind::Spec,
                format!(
                    "add option \"{}\" must have origin \"manual\", found \"{}\"",
                    option.key,
                    option.origin.as_str()
                ),
            ));
        }
    }
    let patch = parse_patch_object(spec_object.get("patch"))?;
    Ok(MergeSpec {
        name,
        release,
        metadata,
        library,
        engine,
        flavors,
        supported_extensions,
        add: options,
        patch,
    })
}

fn apply_patch_option(
    option: &mut OptionDef,
    key: &str,
    entry: PatchEntry,
) -> Result<(), ProbeError> {
    let mut enum_values = option.value_type.values().to_vec();
    if let Some(replacement) = entry.replacement_type {
        enum_values = replacement;
    } else if let Some(add_values) = entry.add_values {
        for value in &add_values {
            if enum_values.iter().any(|existing| existing == value) {
                return Err(ProbeError::named(
                    "redundant_patch_value",
                    InputKind::Spec,
                    format!(
                        "patch for option \"{}\" adds value \"{}\" already in the probed enum",
                        key, value
                    ),
                ));
            }
        }
        enum_values.extend(add_values);
    }
    option.value_type = ValueType::Enum(enum_values.clone());
    if let Some(default) = entry.default {
        option.default = default;
    }
    if let Some(metadata) = entry.metadata {
        if let Some(label) = metadata.label {
            option.metadata.label = label;
        }
        if let Some(description) = metadata.description {
            option.metadata.description = Some(description);
        }
        if let Some(category) = metadata.category {
            option.metadata.category = Some(category);
        }
        if let Some(value_labels) = metadata.value_labels {
            if !value_labels.is_empty() {
                option
                    .metadata
                    .value_labels
                    .get_or_insert_with(BTreeMap::new)
                    .extend(value_labels);
            }
        }
    }
    if let Some(apply_value) = entry.apply {
        let apply =
            parse_core_option_apply(key, &apply_value, &option.value_type).map_err(|error| {
                ProbeError::invalid(
                    InputKind::Spec,
                    format!("invalid apply for patched option \"{}\": {}", key, error),
                )
            })?;
        option.apply = apply;
    }
    Ok(())
}

pub fn merge_core(spec: &Json, probe: &Json) -> Result<Json, ProbeError> {
    let mut options = map_probe(probe)?;
    let MergeSpec {
        name,
        release,
        metadata,
        library,
        engine,
        flavors,
        supported_extensions,
        add,
        patch,
    } = parse_spec(spec)?;
    let mut index_by_key = BTreeMap::new();
    for (index, option) in options.iter().enumerate() {
        index_by_key.insert(option.key.clone(), index);
    }
    let mut checked_patch = Vec::with_capacity(patch.len());
    for (key, entry_value) in patch {
        if add.iter().any(|option| option.key.as_str() == key.as_str()) {
            return Err(ProbeError::invalid(
                InputKind::Spec,
                format!("option \"{}\" appears in both add and patch", key),
            ));
        }
        let Some(index) = index_by_key.get(&key).copied() else {
            return Err(ProbeError::named(
                "stale_patch",
                InputKind::Spec,
                format!("patch references unknown probed option \"{}\"", key),
            ));
        };
        checked_patch.push((key, index, entry_value));
    }
    for (key, index, entry_value) in checked_patch {
        let entry = parse_patch_entry(&key, &entry_value)?;
        apply_patch_option(&mut options[index], &key, entry)?;
    }
    let mut merged = options;
    for add_option in add {
        if index_by_key.contains_key(&add_option.key) {
            return Err(ProbeError::named(
                "redundant_add",
                InputKind::Spec,
                format!(
                    "add option \"{}\" is already reported by the probe",
                    add_option.key
                ),
            ));
        }
        merged.push(add_option);
    }
    let core = RetroarchCore {
        name,
        release,
        metadata,
        library,
        engine,
        flavors,
        supported_extensions,
        options: merged,
    };
    let document = core.to_json();
    core_schema::validate_text(RETROARCH_CORE_SCHEMA_ID, RETROARCH_CORE_SCHEMA, &document)
        .map_err(|error| {
            ProbeError::invalid(
                InputKind::Spec,
                format!("invalid merged core document: {}", error),
            )
        })?;
    RetroarchCore::from_json(&document).map_err(|error| {
        ProbeError::invalid(
            InputKind::Spec,
            format!("invalid merged core document: {}", error),
        )
    })?;
    Ok(document)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rejection(key: &str) -> String {
        validate_option_key(key, "probe option", InputKind::Probe)
            .expect_err("the key must be rejected")
            .message()
            .to_string()
    }

    #[test]
    fn option_keys_pass_the_probe_rule_when_plain() {
        for key in ["plain", "with-dash_and_underscore", "UPPER 9", "é"] {
            assert_eq!(
                validate_option_key(key, "probe option", InputKind::Probe),
                Ok(())
            );
        }
    }

    #[test]
    fn option_keys_are_rejected_with_the_rule_that_applies_first() {
        assert_eq!(rejection(""), "probe option key must not be empty");
        assert_eq!(
            rejection("a.b"),
            "probe option key \"a.b\" must not contain dots"
        );
        for key in ["a/b", "a\\b", "a\0b"] {
            assert_eq!(
                rejection(key),
                format!("probe option key \"{}\" must be a path-safe name", key)
            );
        }
        assert_eq!(
            rejection("a.b/c"),
            "probe option key \"a.b/c\" must not contain dots"
        );
    }

    #[test]
    fn rejections_carry_the_input_kind_and_the_invalid_document_code() {
        let error = validate_option_key("a.b", "patch", InputKind::Spec).unwrap_err();

        assert_eq!(error.code(), "invalid_document");
        assert_eq!(error.input(), InputKind::Spec);
        assert_eq!(error.message(), "patch key \"a.b\" must not contain dots");
    }

    #[test]
    fn accessors_map_the_shared_message_into_a_probe_error() {
        let string = Json::String("text".to_string());

        let error = as_object(&string, "probe", InputKind::Probe).unwrap_err();
        assert_eq!(error.message(), "probe must be an object");
        let error = as_array(&string, "probe", InputKind::Spec).unwrap_err();
        assert_eq!(error.message(), "probe must be an array");
        assert_eq!(error.input(), InputKind::Spec);
        let error = as_string(&Json::Null, "probe", InputKind::Probe).unwrap_err();
        assert_eq!(error.message(), "probe must be a string");
    }

    #[test]
    fn unknown_fields_map_into_a_probe_error() {
        let mut object = BTreeMap::new();
        object.insert("extra".to_string(), Json::Null);

        let error =
            reject_unknown_fields(&object, &["known"], "probe", InputKind::Probe).unwrap_err();

        assert_eq!(error.message(), "probe has unknown field \"extra\"");
    }
}
