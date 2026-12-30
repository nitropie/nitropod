//! Option row types that engine plugins fill and the options document renders.

use crate::document::{OptionDef, SelectionValue};
use crate::json::Json;
use crate::plugin::EffectiveConfig;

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
