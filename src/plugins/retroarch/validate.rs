//! Cross-document validation of RetroArch templates against the catalog.

use crate::document::*;
use std::collections::BTreeMap;

use super::{
    CoreExposure, ResolvedCoreExposure, RetroarchCatalog, RetroarchCore,
    RETROARCH_TEMPLATE_SCHEMA_ID,
};
use crate::plugin::CatalogView;

type ResolvedCores<'a> = BTreeMap<String, Vec<&'a RetroarchCore>>;

fn invalid_template(location: &str, message: String) -> DocumentError {
    DocumentError::InvalidDocument {
        location: location.to_string(),
        schema: RETROARCH_TEMPLATE_SCHEMA_ID.to_string(),
        message,
    }
}

fn core_option<'a>(core: &'a RetroarchCore, key: &str) -> Option<&'a OptionDef> {
    core.options.iter().find(|option| option.key == key)
}

fn validate_core_defaults(
    core: &RetroarchCore,
    location: &str,
    exposure: &CoreExposure,
) -> Result<(), DocumentError> {
    let resolved = ResolvedCoreExposure::new(exposure, core);
    let reject = |detail: String| {
        invalid_template(
            location,
            format!(
                "core \"{}@{}\" sets a default for {}",
                core.name, core.release, detail
            ),
        )
    };
    for (key, value) in &exposure.defaults {
        let Some(option) = core_option(core, key) else {
            return Err(reject(format!("unknown option \"{}\"", key)));
        };
        if exposure.fixed.contains_key(key) {
            return Err(reject(format!("fixed option \"{}\"", key)));
        }
        if !resolved.contains(key) {
            return Err(reject(format!("option \"{}\" that is not exposed", key)));
        }
        if !option
            .value_type
            .values()
            .iter()
            .any(|allowed| allowed == value)
        {
            return Err(reject(format!(
                "option \"{}\" with unknown value \"{}\"",
                key, value
            )));
        }
    }
    Ok(())
}

fn validate_per_core_exposure(
    cores: &[&RetroarchCore],
    location: &str,
    exposure: &CoreExposure,
) -> Result<(), DocumentError> {
    for key in &exposure.exposed {
        for core in cores {
            if core_option(core, key).is_none() {
                return Err(invalid_template(
                    location,
                    format!(
                        "core \"{}@{}\" exposes unknown option \"{}\"",
                        core.name, core.release, key
                    ),
                ));
            }
        }
    }
    for (key, value) in &exposure.fixed {
        for core in cores {
            let Some(option) = core_option(core, key) else {
                return Err(invalid_template(
                    location,
                    format!(
                        "core \"{}@{}\" fixes unknown option \"{}\" to value \"{}\"",
                        core.name, core.release, key, value
                    ),
                ));
            };
            if !option
                .value_type
                .values()
                .iter()
                .any(|allowed| allowed == value)
            {
                return Err(invalid_template(
                    location,
                    format!(
                        "core \"{}@{}\" fixes option \"{}\" to unknown value \"{}\"",
                        core.name, core.release, key, value
                    ),
                ));
            }
        }
    }
    for core in cores {
        validate_core_defaults(core, location, exposure)?;
    }
    Ok(())
}

fn validate_rule_core_option(
    grammar: &PathGrammar,
    resolved_cores: &ResolvedCores<'_>,
    location: &str,
    rule_id: &str,
    path: &str,
    equals: Option<&str>,
) -> Result<(), DocumentError> {
    let parsed = SelectionPath::parse(path, grammar).map_err(|error| {
        invalid_template(
            location,
            format!(
                "rule \"{}\" has invalid path \"{}\": {}",
                rule_id, path, error
            ),
        )
    })?;
    if parsed.head() != "coreOptions" {
        return Ok(());
    }
    let [core, key] = parsed.args() else {
        return Ok(());
    };
    let comparison = equals
        .map(|value| format!(" with value \"{}\"", value))
        .unwrap_or_default();
    let Some(cores) = resolved_cores.get(core) else {
        return Err(invalid_template(
            location,
            format!(
                "rule \"{}\" references unknown core \"{}\" in path \"{}\"{}",
                rule_id, core, path, comparison
            ),
        ));
    };
    for resolved_core in cores {
        let Some(option) = core_option(resolved_core, key) else {
            return Err(invalid_template(
                location,
                format!(
                    "rule \"{}\" references unknown option \"{}\" on core \"{}@{}\"{}",
                    rule_id, key, resolved_core.name, resolved_core.release, comparison
                ),
            ));
        };
        if let Some(value) = equals {
            if !option
                .value_type
                .values()
                .iter()
                .any(|allowed| allowed == value)
            {
                return Err(invalid_template(
                    location,
                    format!(
                        "rule \"{}\" compares option \"{}\" on core \"{}@{}\" to unknown value \"{}\"",
                        rule_id, key, resolved_core.name, resolved_core.release, value
                    ),
                ));
            }
        }
    }
    Ok(())
}

fn validate_rule_condition_core_option(
    grammar: &PathGrammar,
    resolved_cores: &ResolvedCores<'_>,
    location: &str,
    rule_id: &str,
    condition: &Condition,
) -> Result<(), DocumentError> {
    validate_rule_core_option(
        grammar,
        resolved_cores,
        location,
        rule_id,
        &condition.path,
        Some(&condition.equals),
    )
}

fn validate_rule_core_options(
    grammar: &PathGrammar,
    resolved_cores: &ResolvedCores<'_>,
    location: &str,
    rule: &Rule,
) -> Result<(), DocumentError> {
    validate_rule_condition_core_option(
        grammar,
        resolved_cores,
        location,
        &rule.id,
        &rule.trigger,
    )?;
    for condition in &rule.when {
        validate_rule_condition_core_option(
            grammar,
            resolved_cores,
            location,
            &rule.id,
            condition,
        )?;
    }
    match &rule.consequence {
        RuleConsequence::RequiresPath(path) => {
            validate_rule_core_option(grammar, resolved_cores, location, &rule.id, path, None)
        }
        RuleConsequence::Implies(condition) => validate_rule_condition_core_option(
            grammar,
            resolved_cores,
            location,
            &rule.id,
            condition,
        ),
        RuleConsequence::RequiresTool(_) => Ok(()),
    }
}

fn require_catalog_ref(
    view: &dyn CatalogView,
    kind: RefKind,
    reference: &CatalogRef,
    location: &str,
) -> Result<(), DocumentError> {
    view.resolve_release(kind, &reference.name, &reference.version, location)
        .map(|_| ())
}

fn resolve_core<'a>(
    catalog: &'a RetroarchCatalog,
    view: &dyn CatalogView,
    reference: &CatalogRef,
    location: &str,
) -> Result<&'a RetroarchCore, DocumentError> {
    let release =
        view.resolve_release(RefKind::Core, &reference.name, &reference.version, location)?;
    catalog
        .cores
        .get(&(reference.name.clone(), release))
        .ok_or_else(|| DocumentError::UnknownRef {
            location: location.to_string(),
            kind: RefKind::Core,
            reference: reference.to_string(),
        })
}

pub(crate) fn validate_templates(
    catalog: &RetroarchCatalog,
    view: &dyn CatalogView,
    grammar: &PathGrammar,
    locations: &BTreeMap<String, String>,
) -> Result<(), DocumentError> {
    for (id, template) in &catalog.templates {
        let location = locations.get(id).cloned().unwrap_or_default();
        for choice in &template.distribution.choices {
            require_catalog_ref(view, RefKind::Distribution, choice, &location)?;
        }
        require_catalog_ref(
            view,
            RefKind::Distribution,
            &template.distribution.default,
            &location,
        )?;
        let mut resolved_cores: ResolvedCores<'_> = BTreeMap::new();
        for choice in &template.cores.choices {
            let core = resolve_core(catalog, view, choice, &location)?;
            resolved_cores
                .entry(core.name.clone())
                .or_default()
                .push(core);
        }
        require_catalog_ref(view, RefKind::Core, &template.cores.default, &location)?;
        for (core_name, exposure) in &template.cores.per_core {
            if let Some(cores) = resolved_cores.get(core_name) {
                validate_per_core_exposure(cores, &location, exposure)?;
            }
        }
        for slot in &template.system_files {
            for choice in &slot.choices {
                if view.system_file(choice).is_none() {
                    return Err(DocumentError::UnknownRef {
                        location,
                        kind: RefKind::SystemFile,
                        reference: choice.clone(),
                    });
                }
            }
            if let Some(default) = &slot.default {
                if view.system_file(default).is_none() {
                    return Err(DocumentError::UnknownRef {
                        location,
                        kind: RefKind::SystemFile,
                        reference: default.clone(),
                    });
                }
            }
        }
        for rule in &template.rules {
            validate_rule_core_options(grammar, &resolved_cores, &location, rule)?;
        }
    }
    Ok(())
}
