//! Option row types that engine plugins fill and the options document renders.

use crate::document::{OptionDef, SelectionValue, TemplateOption};
use crate::json::Json;
use crate::plugin::EffectiveConfig;

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowGroupPolicy {
    Plain,
    CoreOption,
    SystemFile,
}

pub(crate) struct RowSpec {
    pub(crate) path: String,
    pub(crate) value: SelectionValue,
    pub(crate) default: SelectionValue,
    pub(crate) explicit: bool,
    pub(crate) metadata_label: Option<String>,
    pub(crate) metadata_category: Option<String>,
    pub(crate) group_policy: RowGroupPolicy,
    pub(crate) choices: Vec<(Json, String)>,
}

pub(crate) fn string_row_value(
    effective: &EffectiveConfig,
    path: &str,
    default: &str,
) -> SelectionValue {
    match effective.values.get(path) {
        Some(SelectionValue::Value(value)) => SelectionValue::Value(value.clone()),
        _ => SelectionValue::Value(default.to_string()),
    }
}

pub(crate) fn row_choice(value: Json, label: String) -> (Json, String) {
    (value, label)
}

pub(crate) fn enum_choices(definition: &OptionDef) -> Vec<(Json, String)> {
    definition
        .value_type
        .values()
        .iter()
        .map(|value| {
            let label = definition
                .metadata
                .value_labels
                .as_ref()
                .and_then(|labels| labels.get(value))
                .cloned()
                .unwrap_or_else(|| value.clone());
            row_choice(Json::String(value.clone()), label)
        })
        .collect()
}

fn template_option_choices(option: &TemplateOption) -> Vec<(Json, String)> {
    option
        .value_type
        .values()
        .iter()
        .map(|value| {
            let label = option
                .metadata
                .value_labels
                .as_ref()
                .and_then(|labels| labels.get(value))
                .cloned()
                .unwrap_or_else(|| value.clone());
            row_choice(Json::String(value.clone()), label)
        })
        .collect()
}

pub(crate) fn append_template_option_rows(
    options: &BTreeMap<String, TemplateOption>,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    for (name, option) in options {
        let path = format!("options.{}", name);
        rows.insert(
            path.clone(),
            RowSpec {
                path: path.clone(),
                value: string_row_value(effective, &path, &option.default),
                default: SelectionValue::Value(option.default.clone()),
                explicit: explicit_paths.contains(&path),
                metadata_label: Some(option.metadata.label.clone()),
                metadata_category: option.metadata.category.clone(),
                group_policy: RowGroupPolicy::Plain,
                choices: template_option_choices(option),
            },
        );
        order.push(path);
    }
}
