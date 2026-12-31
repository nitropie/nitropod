//! Merging core-options documents with a core specification.

use super::core_options::map_core_options;
use super::merge_error::{
    as_array, as_object, as_string, reject_unknown_fields, validate_option_key, InputKind,
    MergeCoreError,
};
use super::{
    parse_core_option_apply, CoreFlavor, CoreMetadata, RetroarchCore, RETROARCH_CORE_SCHEMA,
    RETROARCH_CORE_SCHEMA_ID,
};
use crate::core_schema;
use crate::document::{OptionDef, OptionOrigin, ValueType, SUPPORTED_DOCUMENT_VERSION};
use crate::json::Json;

use std::collections::{BTreeMap, BTreeSet};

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
) -> Result<Vec<String>, MergeCoreError> {
    let items = as_array(value, what, input)?;
    if items.is_empty() && !allow_empty_list {
        return Err(MergeCoreError::invalid(
            input,
            format!("{} must not be empty", what),
        ));
    }
    let mut seen = BTreeSet::new();
    let mut result = Vec::new();
    for item in items {
        let text = as_string(item, what, input)?;
        if text.is_empty() {
            return Err(MergeCoreError::invalid(
                input,
                format!("{} entries must not be empty", what),
            ));
        }
        if !seen.insert(text.to_string()) {
            return Err(MergeCoreError::invalid(
                input,
                format!("{} has duplicate value \"{}\"", what, text),
            ));
        }
        result.push(text.to_string());
    }
    Ok(result)
}

fn parse_patch_type(value: &Json, key: &str) -> Result<Vec<String>, MergeCoreError> {
    let what = format!("patch entry for option \"{}\" type", key);
    let object = as_object(value, &what, InputKind::Spec)?;
    reject_unknown_fields(object, &["enum"], &what, InputKind::Spec)?;
    let enum_value = object
        .get("enum")
        .ok_or_else(|| MergeCoreError::invalid(InputKind::Spec, format!("{} has no enum", what)))?;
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
) -> Result<Option<String>, MergeCoreError> {
    let Some(value) = object.get(field) else {
        return Ok(None);
    };
    let text = as_string(value, &format!("{} {}", what, field), InputKind::Spec)?;
    if text.is_empty() {
        return Err(MergeCoreError::invalid(
            InputKind::Spec,
            format!("{} {} must not be empty", what, field),
        ));
    }
    Ok(Some(text.to_string()))
}

fn parse_patch_metadata(value: &Json, key: &str) -> Result<PatchMetadata, MergeCoreError> {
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
                    return Err(MergeCoreError::invalid(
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

fn parse_patch_entry(key: &str, value: &Json) -> Result<PatchEntry, MergeCoreError> {
    let what = format!("patch entry for option \"{}\"", key);
    let object = as_object(value, &what, InputKind::Spec)?;
    if object.is_empty() {
        return Err(MergeCoreError::invalid(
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
        return Err(MergeCoreError::invalid(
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

fn parse_patch_object(value: Option<&Json>) -> Result<BTreeMap<String, Json>, MergeCoreError> {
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

fn parse_spec(spec: &Json) -> Result<MergeSpec, MergeCoreError> {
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
        MergeCoreError::invalid(InputKind::Spec, format!("invalid merge spec: {}", error))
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
            return Err(MergeCoreError::invalid(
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
) -> Result<(), MergeCoreError> {
    let mut enum_values = option.value_type.values().to_vec();
    if let Some(replacement) = entry.replacement_type {
        enum_values = replacement;
    } else if let Some(add_values) = entry.add_values {
        for value in &add_values {
            if enum_values.iter().any(|existing| existing == value) {
                return Err(MergeCoreError::named(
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
                MergeCoreError::invalid(
                    InputKind::Spec,
                    format!("invalid apply for patched option \"{}\": {}", key, error),
                )
            })?;
        option.apply = apply;
    }
    Ok(())
}

pub fn merge_core(spec: &Json, core_options: &[Json]) -> Result<Json, MergeCoreError> {
    merge_core_with_notes(spec, core_options).map(|(document, _)| document)
}

pub(crate) fn merge_core_with_notes(
    spec: &Json,
    core_options: &[Json],
) -> Result<(Json, Vec<String>), MergeCoreError> {
    let (mut options, resolutions) = map_core_options(core_options)?;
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
            return Err(MergeCoreError::invalid(
                InputKind::Spec,
                format!("option \"{}\" appears in both add and patch", key),
            ));
        }
        let Some(index) = index_by_key.get(&key).copied() else {
            return Err(MergeCoreError::named(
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
            return Err(MergeCoreError::named(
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
    let core_name = name.clone();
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
            MergeCoreError::invalid(
                InputKind::Spec,
                format!("invalid merged core document: {}", error),
            )
        })?;
    RetroarchCore::from_json(&document).map_err(|error| {
        MergeCoreError::invalid(
            InputKind::Spec,
            format!("invalid merged core document: {}", error),
        )
    })?;
    let notes = resolutions
        .into_iter()
        .map(|resolution| {
            let declared = match resolution.declared {
                Some(text) => format!("\"{}\"", text),
                None => "null".to_string(),
            };
            format!(
                "note: core \"{}\" option \"{}\" declared default {} is not among its values; using \"{}\"",
                core_name, resolution.key, declared, resolution.chosen
            )
        })
        .collect();
    Ok((document, notes))
}
