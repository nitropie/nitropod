//! Option rows of a generic template for the options document.

use super::GenericTemplate;
use crate::plugin::{
    append_executable_choice_row, append_template_option_rows, CatalogView, EffectiveConfig,
    RowSpec,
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
    append_executable_choice_row(
        catalog,
        &template.executable,
        effective,
        explicit_paths,
        rows,
        order,
    );
    append_template_option_rows(&template.options, effective, explicit_paths, rows, order);
}
