//! Reading and merging core-options documents into option definitions.

use super::merge_error::{
    as_array, as_object, as_string, optional_nullable_string, validate_option_key, InputKind,
    MergeCoreError,
};
use super::RETROARCH_CORE_OPTIONS_SCHEMA;
use crate::core_schema;
use crate::document::{OptionDef, OptionMetadata, OptionOrigin, ValueType};
use crate::json::Json;

use std::collections::{BTreeMap, BTreeSet};

const CORE_OPTIONS_SCHEMA_ID: &str = "nitropod.retroarch.core-options";
const SUPPORTED_EXTRACTION: &str = "probe";

fn first_nonempty(values: &[Option<&str>]) -> Option<String> {
    values
        .iter()
        .flatten()
        .find(|value| !value.is_empty())
        .map(|value| (*value).to_string())
}

pub(super) struct DefaultResolution {
    pub(super) key: String,
    pub(super) declared: Option<String>,
    pub(super) chosen: String,
}

fn map_option(
    option_value: &Json,
    categories: &BTreeMap<String, Option<String>>,
    input: InputKind,
    resolutions: &mut Vec<DefaultResolution>,
) -> Result<OptionDef, MergeCoreError> {
    let option = as_object(option_value, "option", input)?;
    let raw_key = option
        .get("key")
        .ok_or_else(|| MergeCoreError::invalid(input, "option is missing key".to_string()))
        .and_then(|value| as_string(value, "option key", input))?;
    validate_option_key(raw_key, "option", input)?;
    let key = raw_key.to_string();
    let category_key =
        optional_nullable_string(option.get("categoryKey"), "option categoryKey", input)?;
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
    let desc = optional_nullable_string(option.get("desc"), "option desc", input)?;
    let desc_categorized = optional_nullable_string(
        option.get("descCategorized"),
        "option descCategorized",
        input,
    )?;
    let info = optional_nullable_string(option.get("info"), "option info", input)?;
    let info_categorized = optional_nullable_string(
        option.get("infoCategorized"),
        "option infoCategorized",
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
        .ok_or_else(|| MergeCoreError::invalid(input, "option is missing values".to_string()))?;
    let values_items = as_array(values_value, "option values", input)?;
    if values_items.is_empty() {
        return Err(MergeCoreError::invalid(
            input,
            format!("option \"{}\" values must not be empty", key),
        ));
    }
    let mut values = Vec::new();
    let mut seen_values = BTreeSet::new();
    let mut value_labels = BTreeMap::new();
    for value_item in values_items {
        let value_object = as_object(value_item, "option value", input)?;
        let value = value_object
            .get("value")
            .ok_or_else(|| {
                MergeCoreError::invalid(input, "option value is missing value".to_string())
            })
            .and_then(|item| as_string(item, "option value", input))?;
        if value.is_empty() {
            return Err(MergeCoreError::invalid(
                input,
                format!("option \"{}\" has an empty value", key),
            ));
        }
        if !seen_values.insert(value.to_string()) {
            return Err(MergeCoreError::invalid(
                input,
                format!("option \"{}\" has duplicate value \"{}\"", key, value),
            ));
        }
        let value_label =
            optional_nullable_string(value_object.get("label"), "option label", input)?;
        if let Some(value_label) = value_label {
            if !value_label.is_empty() && value_label != value {
                value_labels.insert(value.to_string(), value_label);
            }
        }
        values.push(value.to_string());
    }
    let declared = optional_nullable_string(option.get("default"), "option default", input)?;
    let default = match declared.as_deref() {
        Some(text) if values.iter().any(|value| value == text) => text.to_string(),
        _ => {
            let chosen = values[0].clone();
            resolutions.push(DefaultResolution {
                key: key.clone(),
                declared,
                chosen: chosen.clone(),
            });
            chosen
        }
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

fn validate_document(document: &Json, input: InputKind) -> Result<(), MergeCoreError> {
    core_schema::validate_text(
        CORE_OPTIONS_SCHEMA_ID,
        RETROARCH_CORE_OPTIONS_SCHEMA,
        document,
    )
    .map_err(|error| {
        MergeCoreError::invalid(input, format!("invalid core-options document: {}", error))
    })?;
    let object = as_object(document, "core-options document", input)?;
    let metadata = object.get("metadata").ok_or_else(|| {
        MergeCoreError::invalid(input, "core-options document is missing metadata")
    })?;
    let extraction = as_object(metadata, "core-options metadata", input)?
        .get("extraction")
        .ok_or_else(|| {
            MergeCoreError::invalid(input, "core-options metadata is missing extraction")
        })
        .and_then(|value| as_string(value, "core-options metadata extraction", input))?;
    if extraction != SUPPORTED_EXTRACTION {
        return Err(MergeCoreError::invalid(
            input,
            format!(
                "core-options metadata extraction \"{}\" is not supported, expected \"{}\"",
                extraction, SUPPORTED_EXTRACTION
            ),
        ));
    }
    Ok(())
}

fn conflict(kind: &str, key: &str, first: usize, second: usize) -> MergeCoreError {
    MergeCoreError::named(
        "conflicting_option",
        InputKind::CoreOptions(second),
        format!(
            "{} \"{}\" is defined differently by core-options inputs {} and {}",
            kind,
            key,
            first + 1,
            second + 1
        ),
    )
}

fn union_entries<'a>(
    documents: &'a [Json],
    field: &str,
    kind: &str,
    reject_local_duplicates: bool,
) -> Result<Vec<(usize, &'a Json)>, MergeCoreError> {
    let mut seen: BTreeMap<String, (usize, &'a Json)> = BTreeMap::new();
    let mut entries = Vec::new();
    for (index, document) in documents.iter().enumerate() {
        let input = InputKind::CoreOptions(index);
        let object = as_object(document, "core-options document", input)?;
        let items = object.get(field).ok_or_else(|| {
            MergeCoreError::invalid(input, format!("core-options document is missing {}", field))
        })?;
        let mut local = BTreeSet::new();
        for item in as_array(items, &format!("core-options {}", field), input)? {
            let key = as_object(item, &format!("core-options {}", kind), input)?
                .get("key")
                .ok_or_else(|| {
                    MergeCoreError::invalid(input, format!("core-options {} is missing key", kind))
                })
                .and_then(|value| as_string(value, &format!("core-options {} key", kind), input))?
                .to_string();
            if reject_local_duplicates && !local.insert(key.clone()) {
                return Err(MergeCoreError::invalid(
                    input,
                    format!("duplicate probed {} key \"{}\"", kind, key),
                ));
            }
            match seen.get(&key) {
                Some((_, existing)) if *existing == item => {}
                Some((first, _)) if *first != index => {
                    return Err(conflict(kind, &key, *first, index))
                }
                Some(_) => {}
                None => {
                    seen.insert(key, (index, item));
                    entries.push((index, item));
                }
            }
        }
    }
    Ok(entries)
}

fn union_categories(
    documents: &[Json],
) -> Result<BTreeMap<String, Option<String>>, MergeCoreError> {
    let mut categories = BTreeMap::new();
    for (index, category_value) in union_entries(documents, "categories", "category", false)? {
        let input = InputKind::CoreOptions(index);
        let category = as_object(category_value, "core-options category", input)?;
        let key = as_string(&category["key"], "core-options category key", input)?;
        let desc =
            optional_nullable_string(category.get("desc"), "core-options category desc", input)?;
        categories.insert(key.to_string(), desc);
    }
    Ok(categories)
}

pub(super) fn map_core_options(
    documents: &[Json],
) -> Result<(Vec<OptionDef>, Vec<DefaultResolution>), MergeCoreError> {
    for (index, document) in documents.iter().enumerate() {
        validate_document(document, InputKind::CoreOptions(index))?;
    }
    let categories = union_categories(documents)?;
    let mut options = Vec::new();
    let mut resolutions = Vec::new();
    for (index, option_value) in union_entries(documents, "options", "option", true)? {
        options.push(map_option(
            option_value,
            &categories,
            InputKind::CoreOptions(index),
            &mut resolutions,
        )?);
    }
    Ok((options, resolutions))
}
