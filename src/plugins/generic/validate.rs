//! Cross-document validation of generic templates against the catalog.

use super::{GenericCatalog, GENERIC_TEMPLATE_SCHEMA_ID};
use crate::document::{Action, DocumentError, RefKind, RuleConsequence};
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
        for (name, option) in &template.options {
            let Some(apply) = &option.apply else {
                continue;
            };
            for (value, actions) in apply {
                for action in actions {
                    let Action::WrapWith { tool } = action else {
                        continue;
                    };
                    let path = format!("options.{}", name);
                    let covered = template.rules.iter().any(|rule| {
                        rule.when.is_empty()
                            && rule.trigger.path.as_str() == path.as_str()
                            && rule.trigger.equals.as_str() == value.as_str()
                            && matches!(
                                &rule.consequence,
                                RuleConsequence::RequiresTool(rule_tool) if rule_tool == tool
                            )
                    });
                    if !covered {
                        return Err(DocumentError::InvalidDocument {
                            location: location.clone(),
                            schema: GENERIC_TEMPLATE_SCHEMA_ID.to_string(),
                            message: format!(
                                "wrapWith tool \"{}\" on option \"{}\" value \"{}\" needs an unconditional matching requires-tool rule",
                                tool, path, value
                            ),
                        });
                    }
                }
            }
        }
    }
    Ok(())
}
