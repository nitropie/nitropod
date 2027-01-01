//! Cross-document validation of generic templates against the catalog.

use super::{GenericCatalog, GENERIC_TEMPLATE_SCHEMA_ID};
use crate::document::{DocumentError, RefKind};
use crate::plugin::CatalogView;

use std::collections::BTreeMap;

pub(crate) fn validate_templates(
    catalog: &GenericCatalog,
    view: &dyn CatalogView,
    locations: &BTreeMap<String, String>,
) -> Result<(), DocumentError> {
    for (id, template) in &catalog.templates {
        let location = locations.get(id).cloned().unwrap_or_default();
        for choice in &template.executable.choices {
            view.resolve_release(
                RefKind::Executable,
                &choice.name,
                &choice.version,
                &location,
            )?;
        }
        view.resolve_release(
            RefKind::Executable,
            &template.executable.default.name,
            &template.executable.default.version,
            &location,
        )?;
        crate::standalone::validate_wrap_with_rules(
            &template.options,
            &template.rules,
            &location,
            GENERIC_TEMPLATE_SCHEMA_ID,
        )?;
    }
    Ok(())
}
