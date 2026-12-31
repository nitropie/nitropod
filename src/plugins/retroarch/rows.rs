//! Option rows of a RetroArch template for the options document.

use super::{ResolvedCoreExposure, RetroarchCore, RetroarchDistribution, RetroarchTemplate};
use crate::document::{OptionDef, SelectionValue};
use crate::json::Json;
use crate::plugin::{
    enum_choices, row_choice, string_row_value, CatalogView, EffectiveConfig, RowGroupPolicy,
    RowSpec,
};

use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn options_for_template(
    catalog: &dyn CatalogView,
    template: &RetroarchTemplate,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    let distribution_document = effective.distribution.as_ref().and_then(|selection| {
        catalog.entry::<RetroarchDistribution>(&selection.name, &selection.release)
    });
    retroarch_distribution_row(
        catalog,
        template,
        effective,
        explicit_paths,
        distribution_document,
        rows,
        order,
    );
    retroarch_config_rows(
        template,
        effective,
        explicit_paths,
        distribution_document,
        rows,
        order,
    );

    let core_document = effective
        .core
        .as_ref()
        .and_then(|selection| catalog.entry::<RetroarchCore>(&selection.name, &selection.release));
    retroarch_core_row(
        catalog,
        template,
        effective,
        explicit_paths,
        core_document,
        rows,
        order,
    );
    retroarch_core_option_rows(
        template,
        effective,
        explicit_paths,
        core_document,
        rows,
        order,
    );
    retroarch_system_file_rows(catalog, template, effective, explicit_paths, rows, order);
}

fn retroarch_distribution_row(
    catalog: &dyn CatalogView,
    template: &RetroarchTemplate,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    distribution_document: Option<&RetroarchDistribution>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    let distribution_default = template.distribution.default.to_string();
    let distribution_choices = template
        .distribution
        .choices
        .iter()
        .map(|choice| {
            let reference = choice.to_string();
            let label = catalog
                .resolve::<RetroarchDistribution>(&reference)
                .map(|document| document.metadata.distribution_name.clone())
                .unwrap_or_else(|_| reference.clone());
            row_choice(Json::String(reference), label)
        })
        .collect();
    let distribution_path = "distribution".to_string();
    rows.insert(
        distribution_path.clone(),
        RowSpec {
            path: distribution_path.clone(),
            value: SelectionValue::Value(
                effective
                    .text("distribution")
                    .unwrap_or(&distribution_default)
                    .to_string(),
            ),
            default: SelectionValue::Value(distribution_default),
            explicit: explicit_paths.contains(&distribution_path),
            metadata_label: distribution_document
                .map(|document| document.metadata.distribution_name.clone()),
            metadata_category: None,
            group_policy: RowGroupPolicy::Plain,
            choices: distribution_choices,
        },
    );
    order.push(distribution_path);
}

fn retroarch_config_rows(
    template: &RetroarchTemplate,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    distribution_document: Option<&RetroarchDistribution>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    let config_definitions: BTreeMap<&str, &OptionDef> = distribution_document
        .map(|document| {
            document
                .config
                .iter()
                .map(|definition| (definition.key.as_str(), definition))
                .collect()
        })
        .unwrap_or_default();
    for key in &template.config.exposed {
        let Some(definition) = config_definitions.get(key.as_str()) else {
            continue;
        };
        let path = format!("config.{}", key);
        rows.insert(
            path.clone(),
            RowSpec {
                path: path.clone(),
                value: string_row_value(effective, &path, &definition.default),
                default: SelectionValue::Value(definition.default.clone()),
                explicit: explicit_paths.contains(&path),
                metadata_label: Some(definition.metadata.label.clone()),
                metadata_category: definition.metadata.category.clone(),
                group_policy: RowGroupPolicy::Plain,
                choices: enum_choices(definition),
            },
        );
        order.push(path);
    }
}

fn retroarch_core_row(
    catalog: &dyn CatalogView,
    template: &RetroarchTemplate,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    core_document: Option<&RetroarchCore>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    let core_default = template.cores.default.to_string();
    let core_choices = template
        .cores
        .choices
        .iter()
        .map(|choice| {
            let reference = choice.to_string();
            let label = catalog
                .resolve::<RetroarchCore>(&reference)
                .map(|document| document.metadata.display_name.clone())
                .unwrap_or_else(|_| reference.clone());
            row_choice(Json::String(reference), label)
        })
        .collect();
    let core_path = "core".to_string();
    rows.insert(
        core_path.clone(),
        RowSpec {
            path: core_path.clone(),
            value: SelectionValue::Value(
                effective.text("core").unwrap_or(&core_default).to_string(),
            ),
            default: SelectionValue::Value(core_default),
            explicit: explicit_paths.contains(&core_path),
            metadata_label: core_document.map(|document| document.metadata.display_name.clone()),
            metadata_category: None,
            group_policy: RowGroupPolicy::Plain,
            choices: core_choices,
        },
    );
    order.push(core_path);
}

fn retroarch_core_option_rows(
    template: &RetroarchTemplate,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    core_document: Option<&RetroarchCore>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    let selected_core_name = effective
        .core
        .as_ref()
        .map(|selection| selection.name.as_str())
        .unwrap_or(template.cores.default.name.as_str());
    let Some(exposure) = template.cores.per_core.get(selected_core_name) else {
        return;
    };
    let Some(core_document) = core_document else {
        return;
    };
    let core_definitions: BTreeMap<&str, &OptionDef> = core_document
        .options
        .iter()
        .map(|definition| (definition.key.as_str(), definition))
        .collect();
    for entry in ResolvedCoreExposure::new(exposure, core_document).entries() {
        let Some(definition) = core_definitions.get(entry.key) else {
            continue;
        };
        let path = format!("coreOptions.{}.{}", selected_core_name, entry.key);
        rows.insert(
            path.clone(),
            RowSpec {
                path: path.clone(),
                value: string_row_value(effective, &path, entry.effective_default),
                default: SelectionValue::Value(entry.effective_default.to_string()),
                explicit: explicit_paths.contains(&path),
                metadata_label: Some(definition.metadata.label.clone()),
                metadata_category: definition.metadata.category.clone(),
                group_policy: RowGroupPolicy::CoreOption,
                choices: enum_choices(definition),
            },
        );
        order.push(path);
    }
}

fn retroarch_system_file_rows(
    catalog: &dyn CatalogView,
    template: &RetroarchTemplate,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    for slot in &template.system_files {
        let path = format!("systemFiles.{}", slot.slot);
        let default = match &slot.default {
            Some(id) => SelectionValue::Value(id.clone()),
            None => SelectionValue::Null,
        };
        let value = effective
            .values
            .get(&path)
            .cloned()
            .unwrap_or_else(|| default.clone());
        let metadata_label = value
            .as_str()
            .and_then(|id| catalog.system_file(id))
            .map(|file| file.metadata.name.clone());
        let mut choices: Vec<(Json, String)> = slot
            .choices
            .iter()
            .map(|id| {
                let label = catalog
                    .system_file(id)
                    .map(|file| file.metadata.name.clone())
                    .unwrap_or_else(|| id.clone());
                row_choice(Json::String(id.clone()), label)
            })
            .collect();
        if !slot.required {
            choices.push(row_choice(Json::Null, "null".to_string()));
        }
        rows.insert(
            path.clone(),
            RowSpec {
                path: path.clone(),
                value,
                default,
                explicit: explicit_paths.contains(&path),
                metadata_label,
                metadata_category: None,
                group_policy: RowGroupPolicy::SystemFile,
                choices,
            },
        );
        order.push(path);
    }
}
