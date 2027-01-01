//! Option row types that engine plugins fill and the options document renders.

use crate::document::{
    ChoiceSet, DisplayDecl, OptionDef, SelectionValue, TemplateOption, DISPLAY_PATH,
};
use crate::json::Json;
use crate::plugin::{CatalogView, EffectiveConfig};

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

/// The row of a template with a `display` section: the device default, then the template's
/// presets. The caller adds the modes the display currently offers.
pub(crate) fn append_display_row(
    decl: &DisplayDecl,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    let mut choices = vec![row_choice(
        Json::String("default".to_string()),
        "Device default".to_string(),
    )];
    choices.extend(
        decl.presets
            .iter()
            .map(|preset| row_choice(Json::String(preset.value.clone()), preset.label.clone())),
    );
    rows.insert(
        DISPLAY_PATH.to_string(),
        RowSpec {
            path: DISPLAY_PATH.to_string(),
            value: string_row_value(effective, DISPLAY_PATH, &decl.default),
            default: SelectionValue::Value(decl.default.clone()),
            explicit: explicit_paths.contains(DISPLAY_PATH),
            metadata_label: Some("Display mode".to_string()),
            metadata_category: None,
            group_policy: RowGroupPolicy::Plain,
            choices,
        },
    );
    order.push(DISPLAY_PATH.to_string());
}

pub(crate) fn append_executable_choice_row(
    catalog: &dyn CatalogView,
    executable: &ChoiceSet,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    let executable_default = executable.default.to_string();
    let executable_label = effective.executable.as_ref().and_then(|selection| {
        catalog
            .executable(&format!("{}@{}", selection.name, selection.release))
            .ok()
            .map(|document| document.display_name)
    });
    let executable_choices = executable
        .choices
        .iter()
        .map(|choice| {
            let reference = choice.to_string();
            let label = catalog
                .executable(&reference)
                .map(|document| document.display_name)
                .unwrap_or_else(|_| reference.clone());
            row_choice(Json::String(reference), label)
        })
        .collect();
    let executable_path = "executable".to_string();
    rows.insert(
        executable_path.clone(),
        RowSpec {
            path: executable_path.clone(),
            value: SelectionValue::Value(
                effective
                    .text("executable")
                    .unwrap_or(&executable_default)
                    .to_string(),
            ),
            default: SelectionValue::Value(executable_default),
            explicit: explicit_paths.contains(&executable_path),
            metadata_label: executable_label,
            metadata_category: None,
            group_policy: RowGroupPolicy::Plain,
            choices: executable_choices,
        },
    );
    order.push(executable_path);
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
