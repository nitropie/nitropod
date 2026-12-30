//! Option rows of a generic template for the options document.

use super::{GenericExecutable, GenericTemplate};
use crate::document::SelectionValue;
use crate::json::Json;
use crate::plugin::{
    append_template_option_rows, row_choice, CatalogView, EffectiveConfig, RowGroupPolicy, RowSpec,
};

use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn options_for_template(
    catalog: &dyn CatalogView,
    template: &GenericTemplate,
    effective: &EffectiveConfig,
    explicit_paths: &BTreeSet<String>,
    rows: &mut BTreeMap<String, RowSpec>,
    order: &mut Vec<String>,
) {
    let executable_default = template.executable.default.to_string();
    let executable_label = effective.executable.as_ref().and_then(|selection| {
        catalog
            .entry::<GenericExecutable>(&selection.name, &selection.release)
            .map(|document| document.metadata.display_name.clone())
    });
    let executable_choices = template
        .executable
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

    append_template_option_rows(&template.options, effective, explicit_paths, rows, order);
}
